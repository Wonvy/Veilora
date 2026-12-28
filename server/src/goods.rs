use std::collections::HashMap;

use serde_json::{Value, json};

use crate::auth::User;
use crate::customers::can_see;
use crate::db::{Sql, Store};
use crate::p;
use crate::pinyin::{name_key, name_span, pinyin_query};
use crate::util::*;

const TYPES: [&str; 8] = ["gown", "dress", "suit", "veil", "jewelry", "shoes", "gloves", "other"];
const STATES: [&str; 3] = ["active", "maintenance", "retired"];
const FAR: &str = "9999-12-31";
const MAX_PHOTOS: i64 = 6;

/// Bookings that hold goods. Something still out past its return date keeps holding them until it comes back.
const HOLDS: &str = "SELECT i.product_id,i.qty,i.order_id,i.status,i.block_from,
  CASE WHEN i.status='out' THEN max(i.block_to,?) ELSE i.block_to END AS block_to
  FROM order_items i WHERE i.mode='rent' AND i.status IN ('booked','out','returned')";

/// The shop's rental settings: before, after (days), late_fee, reward_mode, reward_value, first_only.
pub fn rules(s: &Store) -> Res<Row> {
    s.settings("rental", json!({ "before": 1, "after": 2, "late_fee": 0, "reward_mode": "off", "reward_value": 0, "first_only": true }))
}
/// The day until which something returned today stays blocked.
pub fn ready_again(s: &Store) -> Res<String> {
    Ok(add_days(&today(), rules(s)?.i("after")))
}

fn holds(s: &Store, cond: &str, more: Vec<Sql>) -> Res<Vec<Row>> {
    let mut p = p![ready_again(s)?];
    p.extend(more);
    s.all(&format!("SELECT * FROM ({HOLDS}) WHERE {cond}"), p)
}

/// Most units in use on any single day of the period, per product. `product` 0 means all.
pub fn peaks(s: &Store, from: &str, to: &str, except_order: i64, product: i64) -> Res<HashMap<i64, i64>> {
    let rows = holds(s, "block_from<=? AND block_to>=? AND order_id<>? AND (?=0 OR product_id=?)", p![to, from, except_order, product, product])?;
    let mut by: HashMap<i64, Vec<&Row>> = HashMap::new();
    for r in &rows {
        by.entry(r.i("product_id")).or_default().push(r);
    }
    Ok(by.into_iter().map(|(id, list)| {
        // Usage only rises on a day when some booking starts, so checking those days is enough.
        let used = |d: &str| list.iter().filter(|r| r.s("block_from") <= d && r.s("block_to") >= d).map(|r| r.i("qty")).sum::<i64>();
        (id, list.iter().map(|r| used(r.s("block_from").max(from))).max().unwrap_or(0))
    }).collect())
}
fn peak(s: &Store, p: &Row, from: &str, to: &str, except_order: i64) -> Res<i64> {
    Ok(peaks(s, from, to, except_order, p.i("id"))?.get(&p.i("id")).copied().unwrap_or(0))
}

pub fn require_free(s: &Store, p: &Row, from: &str, to: &str, qty: i64, except_order: i64) -> Res<()> {
    if p.i("qty") - peak(s, p, from, to, except_order)? >= qty {
        return Ok(());
    }
    let hit = holds(s, "product_id=? AND block_from<=? AND block_to>=? AND order_id<>?", p![p.i("id"), to, from, except_order])?.into_iter().next();
    let Some(h) = hit else { return Err(fail("out_of_stock").status(409).with(json!({ "name": p.s("name"), "no": "", "from": "", "to": "" }))) };
    let no = s.get("SELECT no FROM orders WHERE id=?", p![h.i("order_id")])?.unwrap_or_default();
    Err(fail("not_available").status(409).with(json!({ "name": p.s("name"), "no": no.s("no"), "from": h.s("block_from"), "to": h.s("block_to") })))
}

/// Every stock change goes through here, is logged, and may never break an existing rental booking.
pub fn move_stock(s: &Store, p: &Row, delta: i64, reason: &str, user: i64, order: Option<i64>, note: &str) -> Res<()> {
    let left = p.i("qty") + delta;
    if left < 0 {
        return Err(fail("out_of_stock").status(409).with(json!({ "name": p.s("name") })));
    }
    if delta < 0 && left < peak(s, p, &today(), FAR, 0)? {
        return Err(fail("has_bookings").status(409).with(json!({ "name": p.s("name") })));
    }
    s.run("UPDATE products SET qty=?,updated_at=? WHERE id=?", p![left, now(), p.i("id")])?;
    s.run("INSERT INTO stock_moves (product_id,delta,reason,order_id,user_id,note,created_at) VALUES (?,?,?,?,?,?,?)", p![p.i("id"), delta, reason, order, user, note, now()])?;
    Ok(())
}

pub fn load(s: &Store, id: i64) -> Res<Row> {
    s.get("SELECT * FROM products WHERE id=?", p![id])?.ok_or_else(not_found)
}
fn present(u: &User, p: Row) -> Row {
    without(p, if u.may("products.cost") { &["name_key"] } else { &["name_key", "cost"] })
}

pub fn list(s: &Store, u: &User, q: &Row) -> Res {
    let (mut w, mut p) = (vec!["1=1".to_string()], p![]);
    let t = text(q, "q", 60)?;
    if !t.is_empty() {
        let mut parts = vec!["p.name LIKE ? ESCAPE '\\'", "p.code LIKE ? ESCAPE '\\'"];
        p.extend(p![like(&t), like(&t)]);
        let py = pinyin_query(&t);
        if !py.is_empty() {
            parts.push("pymatch(p.name_key,?)");
            p.extend(p![py]);
        }
        w.push(format!("({})", parts.join(" OR ")));
    }
    if q.truthy("type") {
        w.push("p.type=?".into());
        p.extend(p![one_of(q.at("type"), &TYPES, "type")?]);
    }
    if q.truthy("size") {
        w.push("p.size=? COLLATE NOCASE".into());
        p.extend(p![text(q, "size", 20)?]);
    }
    match q.s("use") {
        "rent" => w.push("p.rentable=1".into()),
        "sale" => w.push("p.sellable=1".into()),
        _ => {}
    }
    if q.s("low") == "1" {
        w.push("p.kind='stock' AND p.qty<=p.low_stock AND p.state='active'".into());
    }
    match q.s("state") {
        "sold" => w.push("p.kind='single' AND p.qty=0".into()),
        "" => w.push("p.state<>'retired' AND (p.qty>0 OR p.kind='stock')".into()),
        _ => {
            w.push("p.state=?".into());
            p.extend(p![one_of(q.at("state"), &STATES, "state")?]);
        }
    }
    let mut rows = s.all(&format!("SELECT p.*,(SELECT id FROM photos f WHERE f.product_id=p.id ORDER BY f.sort,f.id LIMIT 1) AS photo
      FROM products p WHERE {} ORDER BY p.updated_at DESC,p.id DESC", w.join(" AND ")), p)?;
    let from = date_of(q, "from")?;
    let to = date_of(q, "to")?.or_else(|| from.clone());
    if let (Some(from), Some(to)) = (from, to) {
        if from > to {
            return Err(fail("bad_dates"));
        }
        let r = rules(s)?;
        let peaks = peaks(s, &add_days(&from, -r.i("before")), &add_days(&to, r.i("after")), id_of(q, "except")?.unwrap_or(0), 0)?;
        for x in &mut rows {
            let free = (x.i("qty") - peaks.get(&x.i("id")).unwrap_or(&0)).max(0);
            x.insert("free".into(), free.into());
        }
        if q.s("free") == "1" {
            rows.retain(|x| x.i("free") > 0);
        }
    }
    let (size, page, total) = (24, page(q), rows.len());
    let items: Vec<Row> = rows.into_iter().skip(((page - 1) * size) as usize).take(size as usize).map(|x| {
        let mut x = present(u, x);
        if let Some(at) = name_span(x.s("name"), &t) {
            x.insert("span".into(), json!(at));
        }
        x
    }).collect();
    Ok(json!({ "total": total, "page": page, "size": size, "items": items }))
}

pub fn detail(s: &Store, u: &User, id: i64) -> Res {
    let mut p = present(u, load(s, id)?);
    let photos: Vec<i64> = s.all("SELECT id FROM photos WHERE product_id=? ORDER BY sort,id", p![id])?.iter().map(|f| f.i("id")).collect();
    let bookings: Vec<Row> = s.all(&format!("SELECT i.qty,i.status,i.block_from,h.block_to,o.id AS order_id,o.no,o.pickup_date,o.return_date,c.name,c.owner_id
      FROM ({HOLDS}) h JOIN order_items i ON i.order_id=h.order_id AND i.product_id=h.product_id AND i.mode='rent' AND i.status=h.status AND i.block_from=h.block_from
      JOIN orders o ON o.id=i.order_id JOIN customers c ON c.id=o.customer_id
      WHERE i.product_id=? AND h.block_to>=? GROUP BY i.id ORDER BY i.block_from"), p![ready_again(s)?, id, add_days(&today(), -31)])?
        .into_iter().map(|b| if u.may("orders.view") && can_see(u, &b) { without(b, &["owner_id"]) } else { without(b, &["owner_id", "name", "order_id", "no"]) }).collect();
    let moves = if !u.may("products.edit") { vec![] } else {
        s.all("SELECT m.*,u.name AS user_name,o.no FROM stock_moves m LEFT JOIN users u ON u.id=m.user_id
          LEFT JOIN orders o ON o.id=m.order_id WHERE m.product_id=? ORDER BY m.id DESC LIMIT 50", p![id])?
    };
    p.insert("photos".into(), json!(photos));
    p.insert("bookings".into(), json!(bookings));
    p.insert("moves".into(), json!(moves));
    Ok(p.into())
}

struct ProductData {
    kind: &'static str,
    code: Option<String>,
    name: String,
    state: &'static str,
    rentable: bool,
    /// Everything that is stored, except kind, in the order of COLUMNS.
    values: Vec<Sql>,
}
const COLUMNS: &str = "type,code,name,name_key,size,color,rentable,sellable,rent_price,sale_price,deposit,cost,low_stock,state,notes";

fn parse(body: &Value, old: Option<&Row>) -> Res<ProductData> {
    let b = merged(&old.cloned().unwrap_or_default(), obj(body)?);
    let kind = one_of(old.map_or(b.at("kind"), |o| o.at("kind")), &["single", "stock"], "kind")?;
    let kind_of = one_of(b.at("type"), &TYPES, "type")?;
    let code = Some(text_of(b.at("code"), "code", 30, kind == "single")?).filter(|c| !c.is_empty());
    let name = required(&b, "name", 60)?;
    let (rentable, sellable) = (b.truthy("rentable"), b.truthy("sellable"));
    let state = one_of(&b.or("state", "active"), &STATES, "state")?;
    let values = p![kind_of, &code, &name, name_key(&name), text(&b, "size", 20)?, text(&b, "color", 20)?, rentable, sellable,
        cents_or_0(&b, "rent_price")?, cents_or_0(&b, "sale_price")?, cents_or_0(&b, "deposit")?, cents_or_0(&b, "cost")?,
        count(&b.or("low_stock", 0), "low_stock", 0, 100000)?, state, text(&b, "notes", 2000)?];
    if !rentable && !sellable {
        return Err(fail("no_use"));
    }
    Ok(ProductData { kind, code, name, state, rentable, values })
}

pub fn create(s: &Store, u: &User, body: &Value) -> Res {
    s.tx(|| {
        let mut d = parse(body, None)?;
        d.values.extend(p![d.kind, now(), now()]);
        let id = s.insert(&format!("INSERT INTO products ({COLUMNS},kind,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)"), d.values)?;
        let qty = if d.kind == "single" { 1 } else { count(&obj(body)?.or("qty", 0), "qty", 0, 100000)? };
        if qty > 0 {
            move_stock(s, &load(s, id)?, qty, "initial", u.id, None, "")?;
        }
        s.audit(Some(u.id), "product.create", d.code.as_ref().unwrap_or(&d.name))?;
        Ok(json!({ "id": id }))
    })
}

pub fn update(s: &Store, u: &User, id: i64, body: &Value) -> Res {
    s.tx(|| {
        let old = load(s, id)?;
        if int(obj(body)?.at("version")) != old.id("version") {
            return Err(fail("changed_by_other").status(409));
        }
        let mut d = parse(body, Some(&old))?;
        if ((d.state == "retired" && old.s("state") != "retired") || !d.rentable) && !peaks(s, &today(), FAR, 0, id)?.is_empty() {
            return Err(fail("has_bookings").status(409).with(json!({ "name": old.s("name") })));
        }
        d.values.extend(p![now(), id]);
        s.run(&format!("UPDATE products SET {}=?,updated_at=?,version=version+1 WHERE id=?", COLUMNS.replace(',', "=?,")), d.values)?;
        s.audit(Some(u.id), "product.update", d.code.as_ref().unwrap_or(&d.name))?;
        Ok(json!({ "id": id }))
    })
}

pub fn adjust(s: &Store, u: &User, id: i64, body: &Value) -> Res<()> {
    let b = obj(body)?;
    s.tx(|| {
        let p = load(s, id)?;
        if p.s("kind") != "stock" {
            return Err(fail("invalid_input"));
        }
        let delta = int(b.at("delta")).filter(|d| *d != 0 && d.abs() <= 100000).ok_or_else(|| field("invalid_field", "delta"))?;
        move_stock(s, &p, delta, "adjust", u.id, None, &text(b, "note", 200)?)
    })
}

pub fn add_photo(s: &Store, id: i64, body: &Value) -> Res<()> {
    let b = obj(body)?;
    load(s, id)?;
    let (full, thumb) = (from_base64(b.at("full")), from_base64(b.at("thumb")));
    let mime = image_type(&full).filter(|m| image_type(&thumb) == Some(m)).ok_or_else(|| fail("bad_image"))?;
    if full.len() > 1_500_000 || thumb.len() > 200_000 {
        return Err(fail("file_too_large").status(413));
    }
    if s.number("SELECT COUNT(*) FROM photos WHERE product_id=?", p![id])? >= MAX_PHOTOS {
        return Err(fail("too_many_photos").with(json!({ "max": MAX_PHOTOS })));
    }
    s.run("INSERT INTO photos (product_id,mime,full,thumb,sort) VALUES (?,?,?,?,1)", p![id, mime, full, thumb])?;
    s.run("UPDATE products SET updated_at=? WHERE id=?", p![now(), id])?;
    Ok(())
}
pub fn cover_photo(s: &Store, photo: i64) -> Res<()> {
    let f = s.get("SELECT product_id FROM photos WHERE id=?", p![photo])?.ok_or_else(not_found)?;
    s.run("UPDATE photos SET sort=(id<>?) WHERE product_id=?", p![photo, f.i("product_id")])?;
    Ok(())
}
pub fn remove_photo(s: &Store, photo: i64) -> Res<()> {
    s.run("DELETE FROM photos WHERE id=?", p![photo])?;
    Ok(())
}
