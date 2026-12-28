use std::collections::HashSet;

use serde_json::{Value, json};

use crate::auth::User;
use crate::db::{Sql, Store};
use crate::goods::{self, rules};
use crate::pinyin::{name_span, pinyin_query};
use crate::util::*;
use crate::{customers, p, partners};

const PAY_TYPES: [&str; 5] = ["pay", "refund", "deposit_in", "deposit_out", "deposit_keep"];
const METHODS: [&str; 5] = ["cash", "wechat", "alipay", "card", "other"];
const CHARGES: [&str; 5] = ["late", "damage", "cleaning", "penalty", "other"];
const APPOINTMENTS: [&str; 4] = ["fitting", "alteration", "consult", "other"];
const ORDER_STATES: [&str; 5] = ["booked", "out", "settle", "done", "cancelled"];

fn locked() -> AppError {
    fail("order_locked").status(409)
}
fn conflict(code: &'static str, p: &Row) -> AppError {
    fail(code).status(409).with(json!({ "name": p.s("name") }))
}

fn load(s: &Store, u: &User, id: i64) -> Res<Row> {
    s.get("SELECT o.*,c.name AS customer_name,c.owner_id,c.deleted_at FROM orders o JOIN customers c ON c.id=o.customer_id WHERE o.id=?", p![id])?
        .filter(|o| customers::can_see(u, o)).ok_or_else(not_found)
}
fn items(s: &Store, id: i64) -> Res<Vec<Row>> {
    s.all("SELECT * FROM order_items WHERE order_id=? ORDER BY id", p![id])
}

/// Money is kept in cents. Payments and charges are never edited or removed, only voided, and an
/// order's totals and status are always recomputed from them here. Returns what is paid and held.
fn settle(s: &Store, id: i64) -> Res<(i64, i64)> {
    let o = s.get("SELECT * FROM orders WHERE id=?", p![id])?.ok_or_else(not_found)?;
    let items = items(s, id)?;
    let live: Vec<&Row> = items.iter().filter(|i| !["cancelled", "refunded"].contains(&i.s("status"))).collect();
    let goods: i64 = live.iter().map(|i| i.i("price") * i.i("qty")).sum();
    // A discount never exceeds what is left, so returning goods cannot turn it into money owed to the customer.
    let net = goods - o.i("discount").min(goods);
    let due = net + s.number("SELECT COALESCE(SUM(amount),0) FROM charges WHERE order_id=? AND voided_at IS NULL", p![id])?;
    let pay = s.all("SELECT type,SUM(amount) n FROM payments WHERE order_id=? AND voided_at IS NULL GROUP BY type", p![id])?;
    let sum = |k: &str| pay.iter().find(|r| r.s("type") == k).map_or(0, |r| r.i("n"));
    let paid = sum("pay") - sum("refund") + sum("deposit_keep");
    let held = sum("deposit_in") - sum("deposit_out") - sum("deposit_keep");
    let any = |status: &str| live.iter().any(|i| i.s("status") == status);
    let status = if o.truthy("cancelled_at") {
        "cancelled"
    } else if any("out") {
        "out"
    } else if any("booked") {
        "booked"
    } else if paid == due && held == 0 {
        "done"
    } else {
        "settle"
    };
    s.run("UPDATE orders SET due=?,paid=?,held=?,status=?,updated_at=?,version=version+1 WHERE id=?", p![due, paid, held, status, now(), id])?;
    reward(s, &o, net, status != "cancelled" && net > 0 && paid >= due)?;
    partners::sync(s, o.i("customer_id"))?;
    Ok((paid, held))
}

/// Only the direct introducer earns a reward, once the introduced customer's order is paid in full.
fn reward(s: &Store, o: &Row, net: i64, earned: bool) -> Res<()> {
    let r = rules(s)?;
    let percent = |rate: f64| ((net as f64 * rate) / 100.0 + 0.5).floor() as i64;
    if let Some(old) = s.get("SELECT * FROM rewards WHERE order_id=?", p![o.i("id")])? {
        let recount = earned && old.s("mode") == "percent" && !old.truthy("paid_at");
        let amount = if recount { percent(old.at("rate").as_f64().unwrap_or(0.0)) } else { old.i("amount") };
        let revoked = if earned { None } else { Some(old.opt("revoked_at").unwrap_or_else(now)) };
        s.run("UPDATE rewards SET revoked_at=?,amount=? WHERE id=?", p![revoked, amount, old.i("id")])?;
        return Ok(());
    }
    let (customer, mode) = (o.i("customer_id"), r.s("reward_mode"));
    let referrer = s.get("SELECT referrer_id FROM customers WHERE id=?", p![customer])?.and_then(|c| c.id("referrer_id"));
    let Some(referrer) = referrer.filter(|_| earned && mode != "off") else { return Ok(()) };
    if r.truthy("first_only") && s.exists("SELECT 1 FROM rewards WHERE customer_id=? AND (revoked_at IS NULL OR paid_at IS NOT NULL)", p![customer])? {
        return Ok(());
    }
    let value = r.at("reward_value").as_f64().unwrap_or(0.0);
    let amount = if mode == "percent" { percent(value) } else { value as i64 };
    if amount > 0 {
        s.run("INSERT INTO rewards (order_id,customer_id,referrer_id,mode,rate,amount,created_at) VALUES (?,?,?,?,?,?,?)", p![o.i("id"), customer, referrer, mode, value, amount, now()])?;
    }
    Ok(())
}

fn change(s: &Store, u: &User, id: i64, action: &str, body: &Value, f: impl FnOnce(&Row, &Row) -> Res<()>) -> Res {
    s.tx(|| {
        let o = load(s, u, id)?;
        let empty = Row::new();
        let b = if body.is_null() { &empty } else { obj(body)? };
        if !b.at("version").is_null() && int(b.at("version")) != o.id("version") {
            return Err(fail("changed_by_other").status(409));
        }
        f(&o, b)?;
        settle(s, id)?;
        s.audit(Some(u.id), action, o.s("no"))?;
        Ok(json!({ "ok": true }))
    })
}

struct Header {
    event: Option<String>,
    pickup: Option<String>,
    back: Option<String>,
    deposit: i64,
    discount: i64,
    notes: String,
}
fn header(b: &Row, lines: &[&Row]) -> Res<Header> {
    let h = Header {
        event: date_of(b, "event_date")?, pickup: date_of(b, "pickup_date")?, back: date_of(b, "return_date")?,
        deposit: cents_or_0(b, "deposit")?, discount: cents_or_0(b, "discount")?, notes: text(b, "notes", 2000)?,
    };
    if lines.iter().any(|x| x.s("mode") == "rent") {
        let pickup = h.pickup.as_ref().ok_or_else(|| field("required_field", "pickup_date"))?;
        if pickup > h.back.as_ref().ok_or_else(|| field("required_field", "return_date"))? {
            return Err(fail("bad_dates"));
        }
    }
    Ok(h)
}
fn lines(b: &Row) -> Res<Vec<&Row>> {
    b.at("items").as_array().filter(|l| (1..=50).contains(&l.len())).ok_or_else(|| fail("no_items"))?.iter().map(obj).collect()
}

fn add_items(s: &Store, u: &User, id: i64, list: &[&Row], h: &Header) -> Res<()> {
    let r = rules(s)?;
    for x in list {
        let p = goods::load(s, id_of(x, "product_id")?.unwrap_or(0))?;
        let mode = one_of(x.at("mode"), &["rent", "sale"], "mode")?;
        let qty = if p.s("kind") == "single" { 1 } else { count(&x.or("qty", 1), "qty", 1, 100000)? };
        let price = cents(x.at("price"), "price")?;
        if p.s("state") == "retired" || !p.truthy(if mode == "rent" { "rentable" } else { "sellable" }) {
            return Err(conflict("not_offered", &p));
        }
        let (mut from, mut to) = (None, None);
        if mode == "rent" {
            let (a, b) = (add_days(h.pickup.as_deref().unwrap_or(""), -r.i("before")), add_days(h.back.as_deref().unwrap_or(""), r.i("after")));
            goods::require_free(s, &p, &a, &b, qty, 0)?;
            (from, to) = (Some(a), Some(b));
        } else {
            if p.s("state") == "maintenance" {
                return Err(conflict("in_maintenance", &p));
            }
            goods::move_stock(s, &p, -qty, "sale", u.id, Some(id), "")?;
        }
        s.run("INSERT INTO order_items (order_id,product_id,mode,qty,price,status,block_from,block_to) VALUES (?,?,?,?,?,'booked',?,?)", p![id, p.i("id"), mode, qty, price, from, to])?;
    }
    Ok(())
}
fn restock(s: &Store, u: &User, item: &Row, reason: &str) -> Res<()> {
    goods::move_stock(s, &goods::load(s, item.i("product_id"))?, item.i("qty"), reason, u.id, item.id("order_id"), "")
}

pub fn create(s: &Store, u: &User, body: &Value) -> Res {
    s.tx(|| {
        let b = obj(body)?;
        let c = customers::load(s, u, id_of(b, "customer_id")?.unwrap_or(0), false)?;
        let list = lines(b)?;
        let h = header(b, &list)?;
        let day = today().replace('-', "");
        let last = s.get("SELECT no FROM orders WHERE no LIKE ? ORDER BY id DESC LIMIT 1", p![format!("{day}-%")])?;
        let last = last.and_then(|o| o.s("no").get(9..)?.parse::<i64>().ok()).unwrap_or(0);
        let no = format!("{day}-{:03}", last + 1);
        let t = now();
        let id = s.insert("INSERT INTO orders (no,customer_id,event_date,pickup_date,return_date,deposit,discount,notes,created_by,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?)",
            p![&no, c.i("id"), &h.event, &h.pickup, &h.back, h.deposit, h.discount, &h.notes, u.id, &t, &t])?;
        add_items(s, u, id, &list, &h)?;
        settle(s, id)?;
        if c.s("stage") != "won" {
            s.run("UPDATE customers SET stage='won',updated_at=?,version=version+1 WHERE id=?", p![&t, c.i("id")])?;
        }
        s.audit(Some(u.id), "order.create", &no)?;
        Ok(json!({ "id": id }))
    })
}

/// Free editing ends once anything has left the shop; later changes are recorded as separate steps.
pub fn update(s: &Store, u: &User, id: i64, body: &Value) -> Res {
    change(s, u, id, "order.update", body, |o, b| {
        let items = items(s, id)?;
        if o.truthy("cancelled_at") || items.iter().any(|i| i.s("status") != "booked") {
            return Err(locked());
        }
        if b.at("version").is_null() {
            return Err(fail("invalid_input"));
        }
        let list = lines(b)?;
        let h = header(b, &list)?;
        for i in items.iter().filter(|i| i.s("mode") == "sale") {
            restock(s, u, i, "order_edit")?;
        }
        s.run("DELETE FROM order_items WHERE order_id=?", p![id])?;
        add_items(s, u, id, &list, &h)?;
        s.run("UPDATE orders SET event_date=?,pickup_date=?,return_date=?,deposit=?,discount=?,notes=? WHERE id=?", p![&h.event, &h.pickup, &h.back, h.deposit, h.discount, &h.notes, id])?;
        Ok(())
    })
}

pub fn handover(s: &Store, u: &User, id: i64, body: &Value) -> Res {
    change(s, u, id, "order.handover", body, |o, b| {
        let items: Vec<Row> = items(s, id)?.into_iter().filter(|i| i.s("status") == "booked").collect();
        if items.is_empty() || o.truthy("cancelled_at") {
            return Err(locked());
        }
        let (balance, deposit) = (o.i("due") - o.i("paid"), o.i("deposit") - o.i("held"));
        if !b.is_true("force") && (balance > 0 || deposit > 0) {
            return Err(fail("unpaid").status(409).with(json!({ "balance": balance.max(0), "deposit": deposit.max(0) })));
        }
        let t = today();
        for i in items {
            let p = goods::load(s, i.i("product_id"))?;
            if p.s("state") == "maintenance" {
                return Err(conflict("in_maintenance", &p));
            }
            let (mut from, mut to) = (i.opt("block_from"), i.opt("block_to"));
            let rent = i.s("mode") == "rent";
            if rent {
                // Collecting early takes the goods from today, which another customer may still be using.
                if t.as_str() < o.s("pickup_date") {
                    goods::require_free(s, &p, &t, i.s("block_to"), i.i("qty"), id)?;
                }
                let others = s.number("SELECT COALESCE(SUM(qty),0) FROM order_items WHERE product_id=? AND mode='rent' AND status='out'", p![p.i("id")])?;
                if others + i.i("qty") > p.i("qty") {
                    return Err(conflict("still_out", &p));
                }
                if t.as_str() < i.s("block_from") {
                    from = Some(t.clone());
                }
                if t.as_str() > o.s("return_date") {
                    to = Some(goods::ready_again(s)?);
                }
            }
            s.run("UPDATE order_items SET status=?,out_at=?,block_from=?,block_to=? WHERE id=?", p![if rent { "out" } else { "delivered" }, &t, from, to, i.i("id")])?;
        }
        Ok(())
    })
}

pub fn extend(s: &Store, u: &User, id: i64, body: &Value) -> Res {
    change(s, u, id, "order.extend", body, |o, b| {
        let to = date_of(b, "return_date")?;
        let items: Vec<Row> = items(s, id)?.into_iter().filter(|i| i.s("mode") == "rent" && ["out", "booked"].contains(&i.s("status"))).collect();
        if items.is_empty() || o.truthy("cancelled_at") {
            return Err(locked());
        }
        let to = to.filter(|t| t.as_str() >= o.s("pickup_date")).ok_or_else(|| fail("bad_dates"))?;
        let block = add_days(&to, rules(s)?.i("after"));
        for i in items {
            goods::require_free(s, &goods::load(s, i.i("product_id"))?, i.s("block_from"), &block, i.i("qty"), id)?;
            s.run("UPDATE order_items SET block_to=? WHERE id=?", p![&block, i.i("id")])?;
        }
        s.run("UPDATE orders SET return_date=? WHERE id=?", p![to, id])?;
        Ok(())
    })
}

pub fn take_back(s: &Store, u: &User, id: i64, body: &Value) -> Res {
    change(s, u, id, "order.return", body, |_, b| {
        let list = b.at("items").as_array().filter(|l| !l.is_empty()).ok_or_else(|| fail("no_items"))?;
        let mut mine = items(s, id)?;
        for x in list {
            let x = obj(x)?;
            let item = id_of(x, "id")?;
            let i = mine.iter_mut().find(|i| i.id("id") == item && i.s("status") == "out").ok_or_else(locked)?;
            let condition = one_of(x.at("condition"), &["good", "dirty", "damaged"], "condition")?;
            s.run("UPDATE order_items SET status='returned',returned_at=?,condition=?,return_note=?,block_to=? WHERE id=?",
                p![today(), condition, text(x, "note", 500)?, goods::ready_again(s)?, item])?;
            i.insert("status".into(), "returned".into());
            if x.is_true("maintenance") {
                s.run("UPDATE products SET state='maintenance',updated_at=?,version=version+1 WHERE id=? AND kind='single'", p![now(), i.i("product_id")])?;
            }
        }
        for kind in ["late", "damage"] {
            if b.truthy(kind) {
                add_charge(s, u, id, kind, cents(b.at(kind), "amount")?, "")?;
            }
        }
        Ok(())
    })
}

fn add_charge(s: &Store, u: &User, id: i64, kind: &str, amount: i64, note: &str) -> Res<()> {
    if amount == 0 {
        return Err(field("invalid_field", "amount"));
    }
    s.run("INSERT INTO charges (order_id,type,amount,note,user_id,created_at) VALUES (?,?,?,?,?,?)", p![id, kind, amount, note, u.id, now()])?;
    Ok(())
}
pub fn charge(s: &Store, u: &User, id: i64, body: &Value) -> Res {
    change(s, u, id, "order.charge", body, |_, b| add_charge(s, u, id, one_of(b.at("type"), &CHARGES, "type")?, cents(b.at("amount"), "amount")?, &text(b, "note", 200)?))
}

pub fn pay(s: &Store, u: &User, id: i64, body: &Value) -> Res {
    change(s, u, id, "order.pay", body, |o, b| {
        let kind = one_of(b.at("type"), &PAY_TYPES, "pay_type")?;
        let amount = cents(b.at("amount"), "amount")?;
        if amount == 0 {
            return Err(field("invalid_field", "amount"));
        }
        if kind == "refund" && !u.may("orders.refund") {
            return Err(fail("forbidden").status(403));
        }
        let max = match kind {
            "refund" => o.i("paid"),
            "deposit_out" => o.i("held"),
            "deposit_keep" => o.i("held").min((o.i("due") - o.i("paid")).max(0)),
            _ => i64::MAX,
        };
        if amount > max {
            return Err(fail("amount_too_large").with(json!({ "max": max as f64 / 100.0 })));
        }
        let method = if kind == "deposit_keep" { "other" } else { one_of(b.at("method"), &METHODS, "method")? };
        s.run("INSERT INTO payments (order_id,type,amount,method,note,user_id,created_at) VALUES (?,?,?,?,?,?,?)", p![id, kind, amount, method, text(b, "note", 200)?, u.id, now()])?;
        Ok(())
    })
}

/// `table` is payments or charges.
pub fn void_entry(s: &Store, u: &User, table: &'static str, entry: i64) -> Res {
    let x = s.get(&format!("SELECT * FROM {table} WHERE id=? AND voided_at IS NULL"), p![entry])?.ok_or_else(not_found)?;
    s.tx(|| {
        let o = load(s, u, x.i("order_id"))?;
        s.run(&format!("UPDATE {table} SET voided_at=?,voided_by=? WHERE id=?"), p![now(), u.id, entry])?;
        let (paid, held) = settle(s, o.i("id"))?;
        if held < 0 || paid < 0 {
            return Err(fail("void_order"));
        }
        s.audit(Some(u.id), "order.void", o.s("no"))?;
        Ok(json!({ "ok": true }))
    })
}

pub fn refund_item(s: &Store, u: &User, id: i64, item: i64) -> Res {
    change(s, u, id, "order.sale_return", &Value::Null, |_, _| {
        let i = items(s, id)?.into_iter().find(|i| i.i("id") == item && i.s("mode") == "sale" && i.s("status") == "delivered").ok_or_else(locked)?;
        s.run("UPDATE order_items SET status='refunded',returned_at=? WHERE id=?", p![today(), item])?;
        restock(s, u, &i, "sale_return")
    })
}

pub fn cancel(s: &Store, u: &User, id: i64, body: &Value) -> Res {
    change(s, u, id, "order.cancel", body, |o, b| {
        let items = items(s, id)?;
        if o.truthy("cancelled_at") || items.iter().any(|i| ["out", "delivered", "returned"].contains(&i.s("status"))) {
            return Err(locked());
        }
        for i in items.iter().filter(|i| i.s("mode") == "sale" && i.s("status") == "booked") {
            restock(s, u, i, "order_cancel")?;
        }
        s.run("UPDATE order_items SET status='cancelled' WHERE order_id=? AND status='booked'", p![id])?;
        s.run("UPDATE orders SET cancelled_at=? WHERE id=?", p![now(), id])?;
        if b.truthy("penalty") {
            add_charge(s, u, id, "penalty", cents(b.at("penalty"), "penalty")?, "")?;
        }
        Ok(())
    })
}

/// The digits typed into the search, when they may be part of a phone number.
fn digits(t: &str) -> Option<String> {
    Some(normalize_phone(t)).filter(|d| is_number(d, 1, 60))
}
pub fn filter(u: &User, q: &Row) -> Res<(String, Vec<Sql>)> {
    let (mut w, mut p) = (vec!["1=1".to_string()], p![]);
    if u.own_only() {
        w.push("c.owner_id=?".into());
        p.extend(p![u.id]);
    }
    let t = text(q, "q", 60)?;
    if !t.is_empty() {
        let l = like(&t);
        let mut parts = vec!["o.no LIKE ? ESCAPE '\\'", "c.name LIKE ? ESCAPE '\\'",
            "EXISTS (SELECT 1 FROM order_items i JOIN products g ON g.id=i.product_id WHERE i.order_id=o.id AND (g.code LIKE ? ESCAPE '\\' OR g.name LIKE ? ESCAPE '\\'))"];
        p.extend(p![&l, &l, &l, &l]);
        if let Some(d) = digits(&t) {
            let (part, value) = customers::phone_match(u, &d);
            parts.push(part);
            p.extend(p![value]);
        }
        let py = pinyin_query(&t);
        if !py.is_empty() && py.bytes().all(|b| b.is_ascii_lowercase()) {
            parts.push("pymatch(c.name_key,?)");
            p.extend(p![py]);
        }
        w.push(format!("({})", parts.join(" OR ")));
    }
    if q.truthy("customer") {
        w.push("o.customer_id=?".into());
        p.extend(p![id_of(q, "customer")?]);
    }
    if q.truthy("status") {
        w.push("o.status=?".into());
        p.extend(p![one_of(q.at("status"), &ORDER_STATES, "status")?]);
    }
    // The month or year the order was made in, by the clock on the wall.
    let month = period(q, "month")?;
    if !month.is_empty() {
        w.push(format!("substr(strftime('%Y-%m',o.created_at,'localtime'),1,{})=?", month.len()));
        p.extend(p![month]);
    }
    match q.s("show") {
        "live" => w.push("o.status<>'cancelled'".into()),
        "unpaid" => w.push("o.paid<>o.due".into()),
        "held" => w.push("o.held>0".into()),
        "late" => {
            w.push("o.status='out' AND o.return_date<?".into());
            p.extend(p![today()]);
        }
        _ => {}
    }
    Ok((w.join(" AND "), p))
}

pub fn list(s: &Store, u: &User, q: &Row) -> Res {
    let (w, mut p) = filter(u, q)?;
    let t = text(q, "q", 60)?;
    let (digits, masked) = (digits(&t), customers::phones_hidden(s, u)?);
    let (size, page) = (30, page(q));
    let order = match q.s("sort") {
        "pickup" => "o.pickup_date IS NULL,o.pickup_date",
        "return" => "o.return_date IS NULL,o.return_date",
        _ => "o.id DESC",
    };
    let total = s.number(&format!("SELECT COUNT(*) FROM orders o JOIN customers c ON c.id=o.customer_id WHERE {w}"), p.clone())?;
    p.extend(p![size, (page - 1) * size]);
    let rows = s.all(&format!("SELECT o.id,o.no,o.status,o.pickup_date,o.return_date,o.event_date,o.due,o.paid,o.held,o.deposit,o.created_at,c.id AS customer_id,c.name AS customer_name,c.phone,
      (SELECT group_concat(g.name || CASE WHEN g.code<>'' THEN ' '||g.code ELSE '' END,'、') FROM order_items i JOIN products g ON g.id=i.product_id WHERE i.order_id=o.id) AS goods
      FROM orders o JOIN customers c ON c.id=o.customer_id WHERE {w} ORDER BY {order},o.id DESC LIMIT ? OFFSET ?"), p)?;
    let items: Vec<Row> = rows.into_iter().map(|o| {
        // The phone only comes along when it is the reason for the match.
        let phone = digits.as_ref().filter(|d| o.s("phone").contains(d.as_str())).map(|_| if masked { mask_phone(o.s("phone")) } else { o.s("phone").to_string() });
        let mut o = without(o, &["phone"]);
        if let Some(at) = name_span(o.s("customer_name"), &t) {
            o.insert("span".into(), json!(at));
        }
        if let Some(phone) = phone {
            o.insert("phone".into(), phone.into());
        }
        o
    }).collect();
    Ok(json!({ "total": total, "page": page, "size": size, "today": today(), "items": items }))
}

pub fn detail(s: &Store, u: &User, id: i64) -> Res {
    let mut o = without(load(s, u, id)?, &["owner_id", "deleted_at"]);
    let entries = |table: &str| s.all(&format!("SELECT x.*,u.name AS user_name FROM {table} x LEFT JOIN users u ON u.id=x.user_id WHERE order_id=? ORDER BY x.id"), p![id]);
    let items = s.all("SELECT i.*,p.name,p.code,p.size,p.kind,p.state AS product_state,(SELECT f.id FROM photos f WHERE f.product_id=p.id ORDER BY f.sort,f.id LIMIT 1) AS photo,
      (SELECT MIN(o2.pickup_date) FROM order_items i2 JOIN orders o2 ON o2.id=i2.order_id WHERE i.mode='rent' AND p.kind='single' AND i2.product_id=i.product_id
        AND i2.order_id<>i.order_id AND i2.status='booked' AND i2.block_from>=i.block_from) AS next_pickup
      FROM order_items i JOIN products p ON p.id=i.product_id WHERE i.order_id=? ORDER BY i.id", p![id])?;
    let reward = s.get("SELECT r.*,c.name AS referrer_name FROM rewards r JOIN customers c ON c.id=r.referrer_id WHERE r.order_id=?", p![id])?;
    for (k, v) in [("today", today().into()), ("late_fee", rules(s)?.at("late_fee").clone()), ("items", json!(items)),
        ("payments", json!(entries("payments")?)), ("charges", json!(entries("charges")?)), ("reward", json!(reward))] {
        o.insert(k.into(), v);
    }
    Ok(o.into())
}

// ---- appointments ----
pub fn appoint(s: &Store, u: &User, body: &Value, id: Option<i64>) -> Res<()> {
    s.tx(|| {
        let b = obj(body)?;
        let old = match id {
            Some(id) => Some(s.get("SELECT * FROM appointments WHERE id=?", p![id])?.ok_or_else(not_found)?),
            None => None,
        };
        let customer = match &old {
            Some(o) => o.i("customer_id"),
            None => id_of(b, "customer_id")?.unwrap_or(0),
        };
        let c = customers::load(s, u, customer, false)?;
        let x = merged(&old.clone().unwrap_or_default(), b);
        let date = date_of(&x, "date")?.ok_or_else(|| field("required_field", "date"))?;
        let time = text(&x, "time", 5)?;
        if !time.is_empty() && !(time.len() == 5 && chrono::NaiveTime::parse_from_str(&time, "%H:%M").is_ok()) {
            return Err(field("invalid_field", "time"));
        }
        let status = one_of(&x.or("status", "booked"), &["booked", "done", "cancelled"], "status")?;
        let mut v = p![one_of(x.at("type"), &APPOINTMENTS, "type")?, date, time, text(&x, "note", 300)?, status];
        if let Some(o) = &old {
            v.extend(p![o.i("id")]);
            s.run("UPDATE appointments SET type=?,date=?,time=?,note=?,status=? WHERE id=?", v)?;
        } else {
            v.extend(p![customer, u.id, now()]);
            s.run("INSERT INTO appointments (type,date,time,note,status,customer_id,user_id,created_at) VALUES (?,?,?,?,?,?,?,?)", v)?;
        }
        // Move the customer forward only; an appointment never pulls back someone who already visited or ordered.
        let stage = match (status, c.s("stage")) {
            ("done", "new" | "following" | "appointed") => "visited",
            ("booked", "new" | "following") => "appointed",
            _ => return Ok(()),
        };
        s.run("UPDATE customers SET stage=?,updated_at=?,version=version+1 WHERE id=?", p![stage, now(), customer])?;
        Ok(())
    })
}

pub fn for_customer(s: &Store, u: &User, id: i64) -> Res<Row> {
    let of_orders = |sql: &str| if u.may("orders.view") { s.all(sql, p![id]) } else { Ok(vec![]) };
    Ok(Row::from_iter([
        ("orders".to_string(), json!(of_orders("SELECT id,no,status,pickup_date,return_date,due,paid,held FROM orders WHERE customer_id=? ORDER BY id DESC")?)),
        ("appointments".to_string(), json!(s.all("SELECT * FROM appointments WHERE customer_id=? ORDER BY date DESC,time DESC", p![id])?)),
        ("rewards".to_string(), json!(of_orders("SELECT r.*,c.name AS customer_name FROM rewards r JOIN customers c ON c.id=r.customer_id WHERE r.referrer_id=? ORDER BY r.id DESC")?)),
    ]))
}

pub fn calendar(s: &Store, u: &User, from: &str, to: &str) -> Res<Vec<Row>> {
    let mine = if u.own_only() { "AND c.owner_id=?" } else { "" };
    let p = || -> Vec<Sql> { if u.own_only() { p![from, to, u.id] } else { p![from, to] } };
    let mut all = s.all(&format!("SELECT c.id,c.name,a.date,a.time,a.type AS appointment,'appointment' AS type,c.stage FROM appointments a JOIN customers c ON c.id=a.customer_id
      WHERE a.status='booked' AND c.deleted_at IS NULL AND a.date BETWEEN ? AND ? {mine} ORDER BY a.date,a.time"), p())?;
    if !u.may("orders.view") {
        return Ok(all);
    }
    for (kind, col, states) in [("pickup", "pickup_date", "'booked'"), ("return", "return_date", "'booked','out'")] {
        all.extend(s.all(&format!("SELECT o.id,c.name,o.{col} AS date,'{kind}' AS type,1 AS is_order FROM orders o JOIN customers c ON c.id=o.customer_id
          WHERE o.status IN ({states}) AND o.{col} BETWEEN ? AND ? {mine}
          AND EXISTS (SELECT 1 FROM order_items i WHERE i.order_id=o.id AND i.mode='rent') ORDER BY o.{col},o.id"), p())?);
    }
    Ok(all)
}

/// What the shop has to do: today's visits, handovers up to tomorrow, and everything due back or late.
pub fn tasks(s: &Store, u: &User) -> Res<Vec<Row>> {
    let t = today();
    let mut all = calendar(s, u, "1900-01-01", &add_days(&t, 1))?;
    let out: HashSet<i64> = s.all("SELECT id FROM orders WHERE status='out'", p![])?.iter().map(|o| o.i("id")).collect();
    all.retain(|e| match e.s("type") {
        "return" => out.contains(&e.i("id")),
        "pickup" => true,
        _ => e.s("date") <= t.as_str(),
    });
    all.sort_by(|a, b| a.s("date").cmp(b.s("date")));
    Ok(all)
}

pub fn rewards(s: &Store, q: &Row) -> Res {
    let w = match q.s("show") {
        "due" => "r.paid_at IS NULL AND r.revoked_at IS NULL",
        "paid" => "r.paid_at IS NOT NULL AND r.revoked_at IS NULL",
        "reclaim" => "r.paid_at IS NOT NULL AND r.revoked_at IS NOT NULL",
        _ => "1=1",
    };
    Ok(json!(s.all(&format!("SELECT r.*,a.name AS referrer_name,b.name AS customer_name,o.no FROM rewards r JOIN customers a ON a.id=r.referrer_id
      JOIN customers b ON b.id=r.customer_id JOIN orders o ON o.id=r.order_id WHERE {w} ORDER BY r.id DESC LIMIT 500"), p![])?))
}
pub fn pay_reward(s: &Store, u: &User, id: i64) -> Res<()> {
    if s.run("UPDATE rewards SET paid_at=?,paid_by=? WHERE id=? AND paid_at IS NULL AND revoked_at IS NULL", p![now(), u.id, id])? == 0 {
        return Err(not_found());
    }
    s.audit(Some(u.id), "reward.pay", &id.to_string())
}

pub fn set_rules(s: &Store, body: &Value) -> Res<()> {
    let b = obj(body)?;
    let mode = one_of(b.at("reward_mode"), &["off", "fixed", "percent", "points"], "reward_mode")?;
    let v = b.at("reward_value");
    let bad = || field("invalid_field", "reward_value");
    let value = match mode {
        "off" => json!(0),
        "fixed" => json!(cents(v, "reward_value")?),
        "points" => json!(int(v).ok_or_else(bad)?),
        _ => json!(v.as_f64().filter(|n| *n <= 100.0).ok_or_else(bad)?),
    };
    if mode != "off" && value.as_f64().unwrap_or(0.0) <= 0.0 {
        return Err(bad());
    }
    s.set_setting("rental", &json!({
        "before": count(b.at("before"), "before", 0, 30)?, "after": count(b.at("after"), "after", 0, 30)?, "late_fee": cents_or_0(b, "late_fee")?,
        "reward_mode": mode, "reward_value": value, "first_only": b.at("first_only") != false,
    }))
}
