//! Neighbouring shops that send clients, their sales staff, and the commission each of them earns.
use serde_json::{Value, json};

use crate::auth::User;
use crate::customers::{self, CustomerData};
use crate::db::{Sql, Store};
use crate::p;
use crate::util::*;

/// Everyone may pick who brought a client; only managers see the rates.
pub fn all(s: &Store, u: &User) -> Res {
    let staff = s.all("SELECT * FROM partner_staff ORDER BY active DESC,id", p![])?;
    Ok(s.all("SELECT * FROM partners ORDER BY active DESC,id", p![])?.into_iter().map(|p| {
        let mine: Vec<&Row> = staff.iter().filter(|x| x.i("partner_id") == p.i("id")).collect();
        let mut p = if u.may("partners") { p.clone() } else { without(p.clone(), &["lead_fee"]) };
        p.insert("staff".into(), json!(mine));
        p
    }).collect())
}

/// The rate is for valid leads; deals are typed in one by one. New rates apply from now on; amounts already recorded stay as they are.
pub fn save(s: &Store, u: &User, id: Option<i64>, body: &Value) -> Res {
    let old = match id {
        Some(id) => s.get("SELECT * FROM partners WHERE id=?", p![id])?.ok_or_else(not_found)?,
        None => Row::from_iter([("active".to_string(), json!(1))]),
    };
    let b = merged(&old, obj(body)?);
    let (name, lead, active) = (required(&b, "name", 30)?, cents(b.at("lead_fee"), "lead_fee")?, b.truthy("active"));
    let id = match id {
        Some(id) => {
            s.run("UPDATE partners SET name=?,lead_fee=?,active=? WHERE id=?", p![&name, lead, active, id])?;
            id
        }
        None => s.insert("INSERT INTO partners (name,lead_fee,active) VALUES (?,?,?)", p![&name, lead, active])?,
    };
    s.audit(Some(u.id), "partner.save", &name)?;
    Ok(json!({ "id": id }))
}
/// Adds one person by `name`, or a whole list of `names`, where those already there are passed over.
pub fn add_staff(s: &Store, partner: i64, body: &Value) -> Res {
    if !s.exists("SELECT 1 FROM partners WHERE id=?", p![partner])? {
        return Err(not_found());
    }
    let b = obj(body)?;
    if b.at("names").is_null() {
        return Ok(json!({ "id": s.insert("INSERT INTO partner_staff (partner_id,name) VALUES (?,?)", p![partner, required(b, "name", 30)?])? }));
    }
    let names = b.at("names").as_array().filter(|l| !l.is_empty() && l.len() <= 200).ok_or_else(|| fail("invalid_input"))?;
    s.tx(|| {
        let mut added = 0;
        for n in names {
            added += s.run("INSERT INTO partner_staff (partner_id,name) VALUES (?,?) ON CONFLICT(partner_id,name) DO NOTHING", p![partner, text_of(n, "name", 30, true)?])?;
        }
        Ok(json!({ "added": added }))
    })
}
pub fn save_staff(s: &Store, id: i64, body: &Value) -> Res<()> {
    let old = s.get("SELECT * FROM partner_staff WHERE id=?", p![id])?.ok_or_else(not_found)?;
    let b = merged(&old, obj(body)?);
    s.run("UPDATE partner_staff SET name=?,active=? WHERE id=?", p![required(&b, "name", 30)?, b.truthy("active"), id])?;
    Ok(())
}
/// Only for mistakes: whoever has brought a client can be disabled, not deleted.
pub fn remove_staff(s: &Store, id: i64) -> Res<()> {
    if s.exists("SELECT 1 FROM customers WHERE partner_staff_id=?1 UNION ALL SELECT 1 FROM commissions WHERE staff_id=?1", p![id])? {
        return Err(fail("partner_in_use").status(409));
    }
    if s.run("DELETE FROM partner_staff WHERE id=?", p![id])? == 0 { Err(not_found()) } else { Ok(()) }
}
pub fn remove(s: &Store, id: i64) -> Res<()> {
    if s.exists("SELECT 1 FROM partner_staff WHERE partner_id=?1 UNION ALL SELECT 1 FROM customers WHERE partner_id=?1", p![id])? {
        return Err(fail("partner_in_use").status(409));
    }
    if s.run("DELETE FROM partners WHERE id=?", p![id])? == 0 { Err(not_found()) } else { Ok(()) }
}

/// Makes shop and person agree. A person says which shop it is; choosing only another shop leaves the person open.
pub fn settle(s: &Store, sent: &Row, d: &mut CustomerData) -> Res<()> {
    let Some(staff) = d.partner_staff_id else { return Ok(()) };
    let wrong = || field("invalid_field", "partner_staff_id");
    let shop = s.get("SELECT partner_id FROM partner_staff WHERE id=?", p![staff])?.ok_or_else(wrong)?.id("partner_id");
    if sent.contains_key("partner_id") && d.partner_id != shop {
        if !sent.contains_key("partner_staff_id") {
            d.partner_staff_id = None;
            return Ok(());
        }
        if d.partner_id.is_some() {
            return Err(wrong());
        }
    }
    d.partner_id = shop;
    Ok(())
}

/// Checks a newly chosen shop or person. Once money was paid for a client, who brought them is settled.
pub fn check(s: &Store, old: Option<&Row>, d: &CustomerData) -> Res<()> {
    let was = |key: &str| old.and_then(|o| o.id(key));
    let staff = d.partner_staff_id;
    if let Some(shop) = d.partner_id.filter(|id| Some(*id) != was("partner_id")) {
        if !s.exists("SELECT 1 FROM partners WHERE id=? AND active=1", p![shop])? {
            return Err(field("invalid_field", "partner_id"));
        }
    }
    if staff == was("partner_staff_id") {
        return Ok(());
    }
    if let Some(id) = staff {
        if !s.exists("SELECT 1 FROM partner_staff t JOIN partners p ON p.id=t.partner_id WHERE t.id=? AND t.active=1 AND p.active=1", p![id])? {
            return Err(field("invalid_field", "partner_staff_id"));
        }
    }
    if s.exists("SELECT 1 FROM commissions WHERE customer_id=? AND paid_at IS NOT NULL", p![was("id")])? {
        return Err(fail("commission_paid").status(409));
    }
    Ok(())
}

/// Brings a client's commissions in line with who brought them and whether they ordered. Called after every
/// change to the client or their orders. Paid entries keep their person and amount and can only be revoked.
pub fn sync(s: &Store, customer: i64) -> Res<()> {
    let c = s.get("SELECT c.partner_staff_id,c.deleted_at,t.partner_id,p.lead_fee FROM customers c
        LEFT JOIN partner_staff t ON t.id=c.partner_staff_id LEFT JOIN partners p ON p.id=t.partner_id WHERE c.id=?", p![customer])?.ok_or_else(not_found)?;
    let staff = c.id("partner_staff_id");
    let lead = staff.is_some() && !c.truthy("deleted_at");
    let deal = lead && s.exists("SELECT 1 FROM orders o JOIN order_items i ON i.order_id=o.id
        WHERE o.customer_id=? AND o.cancelled_at IS NULL AND i.status NOT IN ('cancelled','refunded') AND i.price>0", p![customer])?;
    for (kind, earned, fee) in [("lead", lead, c.id("lead_fee")), ("deal", deal, None)] {
        let old = s.get("SELECT m.*,t.partner_id FROM commissions m JOIN partner_staff t ON t.id=m.staff_id WHERE customer_id=? AND kind=?", p![customer, kind])?;
        let Some(old) = old else {
            if earned {
                s.run("INSERT INTO commissions (staff_id,customer_id,kind,amount,day) VALUES (?,?,?,?,?)", p![staff, customer, kind, fee, today()])?;
            }
            continue;
        };
        let revoked = if earned { None } else { Some(old.opt("revoked_at").unwrap_or_else(now)) };
        let (mut who, mut amount) = (old.i("staff_id"), old.id("amount"));
        if let Some(id) = staff.filter(|_| !old.truthy("paid_at")) {
            who = id;
            if kind == "lead" && old.id("partner_id") != c.id("partner_id") {
                amount = fee;
            }
        }
        s.run("UPDATE commissions SET staff_id=?,amount=?,revoked_at=? WHERE id=?", p![who, amount, revoked, old.i("id")])?;
    }
    Ok(())
}

pub fn commissions(s: &Store, q: &Row) -> Res<Vec<Row>> {
    let mut w = match q.s("show") {
        "paid" => "m.paid_at IS NOT NULL AND m.revoked_at IS NULL",
        "reclaim" => "m.paid_at IS NOT NULL AND m.revoked_at IS NOT NULL",
        "all" => "1=1",
        _ => "m.paid_at IS NULL AND m.revoked_at IS NULL AND m.skipped_at IS NULL",
    }.to_string();
    let mut p: Vec<Sql> = p![];
    let month = text(q, "month", 7)?;
    if !month.is_empty() {
        if day(&format!("{month}-01")).is_none() {
            return Err(fail("invalid_input"));
        }
        w += " AND substr(m.day,1,7)=?";
        p = p![month];
    }
    let rows = s.all(&format!("SELECT m.*,t.name AS staff_name,t.partner_id,p.name AS partner_name,c.name AS customer_name,c.phone AS customer_phone,
      CASE m.kind WHEN 'deal' THEN (SELECT group_concat(g.name,'、') FROM orders o JOIN order_items i ON i.order_id=o.id JOIN products g ON g.id=i.product_id
        WHERE o.customer_id=c.id AND o.cancelled_at IS NULL AND i.status NOT IN ('cancelled','refunded')) END AS goods FROM commissions m
      JOIN partner_staff t ON t.id=m.staff_id JOIN partners p ON p.id=t.partner_id JOIN customers c ON c.id=m.customer_id
      WHERE {w} ORDER BY p.id,t.id,m.day DESC,m.id DESC"), p)?;
    // These lists are handed to people outside the shop, so the whole number never leaves the server.
    Ok(rows.into_iter().map(|mut r| {
        r.insert("customer_phone".into(), mask_phone(r.s("customer_phone")).into());
        r
    }).collect())
}

/// Fills in or changes the amount, or leaves an entry out.
pub fn edit(s: &Store, u: &User, id: i64, body: &Value) -> Res<()> {
    let b = obj(body)?;
    s.tx(|| {
        let m = s.get("SELECT m.*,c.name FROM commissions m JOIN customers c ON c.id=m.customer_id WHERE m.id=?", p![id])?.ok_or_else(not_found)?;
        if m.truthy("paid_at") {
            return Err(fail("commission_paid").status(409));
        }
        let b = merged(&m, b);
        let skipped = if b.is_true("skipped") { Some(now()) } else if b.at("skipped") == false { None } else { m.opt("skipped_at") };
        let amount = if b.at("amount").is_null() && m.s("kind") == "deal" { None } else { Some(cents(b.at("amount"), "amount")?) };
        s.run("UPDATE commissions SET amount=?,skipped_at=? WHERE id=?", p![amount, skipped, id])?;
        s.audit(Some(u.id), "commission.edit", m.s("name"))
    })
}

/// Marks exactly the entries the manager was looking at. If any changed meanwhile, nothing is marked.
pub fn pay(s: &Store, u: &User, body: &Value) -> Res<()> {
    let b = obj(body)?;
    let ids = b.at("ids").as_array().filter(|l| !l.is_empty()).ok_or_else(|| fail("invalid_input"))?;
    s.tx(|| {
        let (mut total, mut names) = (0, vec![]);
        for id in ids {
            let m = s.get("SELECT m.amount,t.name FROM commissions m JOIN partner_staff t ON t.id=m.staff_id
                WHERE m.id=? AND m.amount IS NOT NULL AND m.paid_at IS NULL AND m.revoked_at IS NULL AND m.skipped_at IS NULL", p![id_value(id, "ids")?])?
                .ok_or_else(|| fail("commission_changed").status(409))?;
            total += m.i("amount");
            if !names.contains(&m.s("name").to_string()) {
                names.push(m.s("name").to_string());
            }
            s.run("UPDATE commissions SET paid_at=?,paid_by=? WHERE id=?", p![now(), u.id, id_value(id, "ids")?])?;
        }
        if int(b.at("total")) != Some(total) {
            return Err(fail("commission_changed").status(409));
        }
        s.audit(Some(u.id), "commission.pay", &format!("{} ¥{}", names.join("、"), total as f64 / 100.0))
    })
}

/// What each shop and each of its people brought. Clients count in the month they were entered; their orders and
/// commissions count with them whenever those came, so a row always describes one group of clients.
pub fn report(s: &Store, u: &User, q: &Row) -> Res {
    let (w, p) = customers::filter(u, None, &Row::from_iter([("month".to_string(), q.at("month").clone())]))?;
    let owed = |cond: &str, what: &str| format!("COALESCE(SUM((SELECT {what} FROM commissions m WHERE m.customer_id=c.id AND m.revoked_at IS NULL AND {cond})),0)");
    const DUE: &str = "m.paid_at IS NULL AND m.skipped_at IS NULL";
    let rows = s.all(&format!("SELECT c.partner_id,c.partner_staff_id AS id,t.name,COUNT(*) AS n,SUM(c.stage='won') AS won,
        COALESCE(SUM((SELECT SUM(o.due) FROM orders o WHERE o.customer_id=c.id AND o.status<>'cancelled')),0) AS amount,
        {} AS due,{} AS blank,{} AS paid
        FROM customers c LEFT JOIN partner_staff t ON t.id=c.partner_staff_id WHERE {w} AND c.partner_id IS NOT NULL
        GROUP BY c.partner_id,c.partner_staff_id ORDER BY c.partner_staff_id IS NULL,n DESC,won DESC,t.id",
        owed(DUE, "SUM(m.amount)"), owed(&format!("{DUE} AND m.amount IS NULL"), "COUNT(*)"), owed("m.paid_at IS NOT NULL", "SUM(m.amount)")), p)?;
    let mut shops = vec![];
    for shop in s.all("SELECT id,name,active FROM partners ORDER BY id", p![])? {
        let mine: Vec<&Row> = rows.iter().filter(|r| r.i("partner_id") == shop.i("id")).collect();
        if mine.is_empty() && !shop.truthy("active") {
            continue;
        }
        let mut shop = shop.clone();
        for key in ["n", "won", "amount", "due", "blank", "paid"] {
            shop.insert(key.into(), mine.iter().map(|r| r.i(key)).sum::<i64>().into());
        }
        shop.insert("staff".into(), json!(mine));
        shops.push(shop);
    }
    shops.sort_by_key(|x| (-x.i("n"), -x.i("won")));
    Ok(json!(shops))
}

/// Finds a shop and one of its people by name, for imports. People may be written with the shop in front, which also
/// tells the shop if that is not given. A shop alone is returned when the person is unknown there.
pub fn find(s: &Store, shop: &str, person: &str) -> Res<Option<(i64, Option<i64>)>> {
    let shops = s.all("SELECT id,name FROM partners WHERE active=1", p![])?;
    let staff = s.all("SELECT id,partner_id,name FROM partner_staff WHERE active=1", p![])?;
    let at = |shop: &Row, name: &str| staff.iter().find(|x| x.i("partner_id") == shop.i("id") && x.s("name").to_lowercase() == name.to_lowercase()).map(|x| x.i("id"));
    let short = |shop: &Row| person.strip_prefix(shop.s("name")).map(|n| n.trim_start_matches([' ', '·', '-']).to_string());
    if !shop.is_empty() {
        let hit = shops.iter().find(|x| x.s("name").to_lowercase() == shop.to_lowercase());
        return Ok(hit.map(|x| (x.i("id"), at(x, person).or_else(|| at(x, &short(x)?)))));
    }
    let named: Vec<_> = shops.iter().filter_map(|x| Some((x.i("id"), at(x, &short(x)?)))).collect();
    if let Some(hit) = named.iter().find(|x| x.1.is_some()) {
        return Ok(Some(*hit));
    }
    let same: Vec<_> = shops.iter().filter_map(|x| Some((x.i("id"), Some(at(x, person)?)))).collect();
    Ok(match (&same[..], &named[..]) {
        ([one], _) | ([], [one]) => Some(*one),
        _ => None,
    })
}
