use std::collections::{BTreeMap, HashSet};

use serde_json::{Value, json};

use crate::auth::User;
use crate::db::{Sql, Store};
use crate::{p, partners};
use crate::pinyin::{name_key, name_span, pinyin_query};
use crate::util::*;

pub const STAGES: [&str; 6] = ["new", "following", "appointed", "visited", "won", "lost"];
const RELATIONS: [&str; 6] = ["partner", "family", "friend", "bestie", "colleague", "other"];

const SELECT: &str = "
  SELECT c.id,c.name,c.phone,c.wechat,c.partner_name,c.wedding_date,c.stage,c.source_id,c.referrer_id,c.partner_id,c.partner_staff_id,c.owner_id,c.category_id,
    c.notes,c.version,c.created_at,c.updated_at,c.deleted_at,
    s.name AS source_name, s.code AS source_code, r.name AS referrer_name, pt.name AS partner_staff_name, pn.name AS partner_shop, u.name AS owner_name, cu.name AS creator_name,
    (SELECT COUNT(*) FROM customers x WHERE x.referrer_id=c.id AND x.deleted_at IS NULL) AS referral_count,
    (SELECT group_concat(tag_id) FROM customer_tags t WHERE t.customer_id=c.id) AS tag_ids
  FROM customers c LEFT JOIN sources s ON s.id=c.source_id LEFT JOIN customers r ON r.id=c.referrer_id
  LEFT JOIN partner_staff pt ON pt.id=c.partner_staff_id LEFT JOIN partners pn ON pn.id=c.partner_id LEFT JOIN users u ON u.id=c.owner_id LEFT JOIN users cu ON cu.id=c.created_by";

#[derive(Default, Clone)]
pub struct CustomerData {
    pub name: String,
    pub phone: String,
    pub wechat: String,
    pub partner_name: String,
    pub wedding_date: Option<String>,
    pub stage: String,
    pub source_id: Option<i64>,
    pub referrer_id: Option<i64>,
    /// The shop that sent them, and the person there if known. The person never belongs to another shop.
    pub partner_id: Option<i64>,
    pub partner_staff_id: Option<i64>,
    pub owner_id: Option<i64>,
    pub category_id: Option<i64>,
    pub tag_ids: Vec<i64>,
    pub notes: String,
}

pub fn stages(s: &Store) -> Res<Vec<Row>> {
    s.all("SELECT id,code,builtin,translated,name,color,active,sort FROM stages ORDER BY sort,id", p![])
}
pub fn valid_stage(s: &Store, v: &Value, allow: Option<&str>) -> Res<String> {
    let code = v.as_str().map(trim).unwrap_or("");
    let ok = !code.is_empty() && s.exists("SELECT 1 FROM stages WHERE code=? AND (active=1 OR code=?)", p![code, allow.unwrap_or("")])?;
    if ok { Ok(code.into()) } else { Err(field("invalid_field", "stage")) }
}

pub fn can_see(u: &User, c: &Row) -> bool {
    u.may("customers.view") && (!u.own_only() || c.id("owner_id") == Some(u.id))
}
fn tag_ids(c: &Row) -> Vec<i64> {
    c.s("tag_ids").split(',').filter_map(|t| t.parse().ok()).collect()
}
pub fn phones_hidden(s: &Store, u: &User) -> Res<bool> {
    Ok(!u.may("customers.phone") || (u.own_only() && s.setting("mask_phone")? == true))
}
fn present(s: &Store, u: &User, mut c: Row) -> Res<Row> {
    let masked = !c.s("phone").is_empty() && phones_hidden(s, u)?;
    if masked {
        c.insert("phone".into(), mask_phone(c.s("phone")).into());
    }
    c.insert("tag_ids".into(), json!(tag_ids(&c)));
    c.insert("phone_masked".into(), masked.into());
    Ok(c)
}

/// Loads a customer this user may open, or fails the same way whether it is hidden or missing.
pub fn load(s: &Store, u: &User, id: i64, deleted: bool) -> Res<Row> {
    s.get(&format!("{SELECT} WHERE c.id=?"), p![id])?.filter(|c| can_see(u, c) && (deleted || c.at("deleted_at").is_null())).ok_or_else(not_found)
}

/// `owner`: only this user's customers.
pub fn filter(u: &User, owner: Option<i64>, q: &Row) -> Res<(String, Vec<Sql>)> {
    let mut w: Vec<String> = vec![if q.s("deleted") == "1" && u.may("customers.delete") { "c.deleted_at IS NOT NULL" } else { "c.deleted_at IS NULL" }.into()];
    let mut p = p![];
    if let Some(id) = owner {
        w.push("c.owner_id=?".into());
        p.extend(p![id]);
    }
    let q_text = text(q, "q", 60)?;
    if !q_text.is_empty() {
        let l = like(&q_text);
        let mut parts = vec!["c.name LIKE ? ESCAPE '\\'", "c.partner_name LIKE ? ESCAPE '\\'", "c.wechat LIKE ? ESCAPE '\\'"];
        p.extend(p![&l, &l, &l]);
        let digits = normalize_phone(&q_text);
        if is_number(&digits, 1, 60) {
            let (part, value) = phone_match(u, &digits);
            parts.push(part);
            p.extend(p![value]);
        }
        let py = pinyin_query(&q_text);
        if !py.is_empty() {
            parts.extend(["pymatch(c.name_key,?)", "pymatch(c.partner_key,?)"]);
            p.extend(p![&py, &py]);
        }
        w.push(format!("({})", parts.join(" OR ")));
    }
    if q.truthy("stage") {
        w.push("c.stage=?".into());
        p.extend(p![text(q, "stage", 30)?]);
    }
    for (key, col) in [("source", "source_id"), ("owner", "owner_id"), ("category", "category_id"), ("creator", "created_by"), ("partner", "partner_id"), ("partner_staff", "partner_staff_id")] {
        if q.s(key) == "none" {
            w.push(format!("c.{col} IS NULL"));
        } else if q.truthy(key) {
            w.push(format!("c.{col}=?"));
            p.extend(p![id_of(q, key)?]);
        }
    }
    for t in text(q, "tags", 200)?.split(',').filter(|t| !t.is_empty()) {
        w.push("EXISTS (SELECT 1 FROM customer_tags t WHERE t.customer_id=c.id AND t.tag_id=?)".into());
        p.extend(p![id_value(&t.into(), "tags")?]);
    }
    // The month or year they were entered in, by the clock on the wall, and the one they marry in.
    for (key, date) in [("month", "strftime('%Y-%m',c.created_at,'localtime')"), ("wedding", "c.wedding_date")] {
        let period = period(q, key)?;
        if !period.is_empty() {
            w.push(format!("substr({date},1,{})=?", period.len()));
            p.extend(p![period]);
        }
    }
    Ok((w.join(" AND "), p))
}
/// How digits typed into a search find a phone number. Whoever may not see numbers has to know the whole one,
/// or they could be worked out piece by piece.
pub fn phone_match(u: &User, digits: &str) -> (&'static str, String) {
    if u.may("customers.phone") { ("c.phone LIKE ?", format!("%{digits}%")) } else { ("c.phone=?", digits.into()) }
}
pub fn own(u: &User) -> Option<i64> {
    u.own_only().then_some(u.id)
}
fn with(mut a: Vec<Sql>, b: Vec<Sql>) -> Vec<Sql> {
    a.extend(b);
    a
}

fn sorting(q: &Row) -> String {
    let (col, down) = match q.s("sort") {
        "name" => ("c.name_key", false),
        "source" => ("s.sort*1000000+s.id", false),
        "owner" => ("u.name", false),
        "wedding" => ("c.wedding_date", false),
        "referrals" => ("referral_count", true),
        "added" => ("c.created_at", true),
        _ => ("c.updated_at", true),
    };
    let down = match q.s("dir") {
        "asc" => false,
        "desc" => true,
        _ => down,
    };
    // Clients without a value stay at the end either way.
    format!("{col} {} NULLS LAST, c.id DESC", if down { "DESC" } else { "ASC" })
}

pub fn list(s: &Store, u: &User, q: &Row) -> Res {
    let (w, p) = filter(u, own(u), q)?;
    let (size, page, sort) = (30, page(q), sorting(q));
    let total = s.number(&format!("SELECT COUNT(*) FROM customers c WHERE {w}"), p.clone())?;
    let mut items = vec![];
    for c in s.all(&format!("{SELECT} WHERE {w} ORDER BY {sort} LIMIT ? OFFSET ?"), with(p, p![size, (page - 1) * size]))? {
        let mut c = present(s, u, c)?;
        // Where a pinyin search matched; plain text matches are found by the page itself.
        for (key, col) in [("span", "name"), ("partner_span", "partner_name")] {
            if let Some(at) = name_span(c.s(col), q.s("q")) {
                c.insert(key.into(), json!(at));
            }
        }
        items.push(c);
    }
    Ok(json!({ "total": total, "page": page, "size": size, "items": items }))
}

/// Most clients that can be chosen at once.
const CHOSEN: i64 = 500;

/// Everyone in a filtered list, beyond the page being shown, in the same order.
pub fn ids(s: &Store, u: &User, q: &Row) -> Res {
    let (w, p) = filter(u, own(u), q)?;
    // The sorting may use any column of the list.
    Ok(s.all(&format!("{SELECT} WHERE {w} ORDER BY {} LIMIT {CHOSEN}", sorting(q)), p)?.iter().map(|c| c.at("id").clone()).collect())
}

/// The chosen clients with their orders, in the order given. Whoever has been deleted meanwhile is left out.
pub fn printout(s: &Store, u: &User, body: &Value) -> Res {
    let ids = obj(body)?.at("ids").as_array().filter(|l| !l.is_empty() && l.len() as i64 <= CHOSEN).ok_or_else(|| fail("invalid_input"))?;
    let mut items: Vec<Row> = vec![];
    for id in ids {
        let id = id_value(id, "ids")?.ok_or_else(|| fail("invalid_input"))?;
        let c = match load(s, u, id, false) {
            Err(e) if e.code == "not_found" => continue,
            c => c?,
        };
        items.push(merged(&present(s, u, c)?, &crate::orders::for_customer(s, u, id)?));
    }
    s.audit(Some(u.id), "customer.print", &items.len().to_string())?;
    Ok(json!(items))
}

/// Everyone may attribute a referral to any customer, so this shows names of others' customers but masks phones.
pub fn lookup(s: &Store, u: &User, q: &Row) -> Res {
    let t = text(q, "q", 60)?;
    if t.is_empty() {
        return Ok(json!([]));
    }
    let only = Row::from_iter([("q".to_string(), Value::from(t.as_str()))]);
    let number = normalize_phone(&t);
    let rows = if u.own_only() && q.s("mine") != "1" && t.trim_start_matches('+').chars().all(|c| c.is_ascii_digit() || c.is_whitespace() || c == '-') {
        // Phone fragments would let sales confirm hidden numbers digit by digit; require a whole number from them.
        s.all(&format!("{SELECT} WHERE c.deleted_at IS NULL AND ((c.phone=? AND c.phone<>'') OR (?=1 AND c.owner_id=? AND c.phone LIKE ?)) LIMIT 12"), p![&number, u.may("customers.phone"), u.id, like(&number)])?
    } else {
        let (w, p) = filter(u, if q.s("mine") == "1" { own(u) } else { None }, &only)?;
        s.all(&format!("{SELECT} WHERE {w} ORDER BY c.updated_at DESC LIMIT 12"), p)?
    };
    Ok(rows.iter().map(|c| json!({ "id": c.i("id"), "name": c.s("name"), "phone": mask_phone(c.s("phone")), "wedding_date": c.at("wedding_date"), "span": name_span(c.s("name"), &t) })).collect())
}

pub fn detail(s: &Store, u: &User, id: i64) -> Res<Row> {
    let c = load(s, u, id, u.may("customers.delete"))?;
    let see = |r: Row| {
        let open = can_see(u, &r);
        let mut r = without(r, &["owner_id"]);
        r.insert("open".into(), open.into());
        r
    };
    let referrer_open = match c.id("referrer_id") {
        Some(r) => s.get("SELECT owner_id FROM customers WHERE id=?", p![r])?.is_some_and(|r| can_see(u, &r)),
        None => false,
    };
    let mut c = present(s, u, c)?;
    let relations = s.all("SELECT r.id,r.type,r.note,c.id AS customer_id,c.name,c.stage,c.owner_id FROM relations r
        JOIN customers c ON c.id=CASE WHEN r.a_id=?1 THEN r.b_id ELSE r.a_id END
        WHERE (r.a_id=?1 OR r.b_id=?1) AND c.deleted_at IS NULL ORDER BY r.id", p![id])?;
    let referrals = s.all("SELECT id AS customer_id,name,stage,created_at,owner_id FROM customers WHERE referrer_id=? AND deleted_at IS NULL ORDER BY id DESC", p![id])?;
    let from = s.get("SELECT f.date FROM customers c JOIN fittings f ON f.id=c.from_fitting_id WHERE c.id=?", p![id])?;
    c.insert("from_date".into(), from.map_or(Value::Null, |f| f.at("date").clone()));
    c.insert("relations".into(), relations.into_iter().map(see).collect());
    c.insert("referrals".into(), referrals.into_iter().map(see).collect());
    c.insert("referrer_open".into(), referrer_open.into());
    Ok(c)
}

pub fn parse(s: &Store, u: &User, input: &Value, old: Option<&Row>) -> Res<CustomerData> {
    let mut b = old.cloned().unwrap_or_default();
    if let Some(o) = old {
        b.insert("tag_ids".into(), json!(tag_ids(o)));
    }
    let b = merged(&b, obj(input)?);
    let empty = json!([]);
    let tags = if b.at("tag_ids").is_null() { &empty } else { b.at("tag_ids") };
    let tags = tags.as_array().filter(|t| t.len() <= 30).ok_or_else(|| field("invalid_field", "tag_ids"))?;
    let mut d = CustomerData {
        name: required(&b, "name", 60)?,
        phone: normalize_phone(&text(&b, "phone", 30)?),
        wechat: text(&b, "wechat", 60)?,
        partner_name: text(&b, "partner_name", 60)?,
        wedding_date: date_of(&b, "wedding_date")?,
        stage: valid_stage(s, &b.or("stage", "new"), old.map(|o| o.s("stage")))?,
        source_id: id_of(&b, "source_id")?,
        referrer_id: id_of(&b, "referrer_id")?,
        partner_id: id_of(&b, "partner_id")?,
        partner_staff_id: id_of(&b, "partner_staff_id")?,
        owner_id: if u.own_only() { Some(u.id) } else { id_of(&b, "owner_id")? },
        category_id: id_of(&b, "category_id")?,
        tag_ids: vec![],
        notes: text(&b, "notes", 5000)?,
    };
    for t in tags {
        let t = id_value(t, "tag_ids")?.ok_or_else(|| field("invalid_field", "tag_ids"))?;
        if !d.tag_ids.contains(&t) {
            d.tag_ids.push(t);
        }
    }
    check_phone(&d.phone)?;
    for (id, kind) in d.category_id.iter().map(|c| (*c, "category")).chain(d.tag_ids.iter().map(|t| (*t, "tag"))) {
        if !s.exists("SELECT 1 FROM labels WHERE id=? AND kind=?", p![id, kind])? {
            return Err(field("invalid_field", kind));
        }
    }
    let source = match d.source_id {
        Some(id) => s.get("SELECT * FROM sources WHERE id=?", p![id])?.ok_or_else(|| field("invalid_field", "source_id"))?,
        None => Row::new(),
    };
    if !source.truthy("is_partner") {
        (d.partner_id, d.partner_staff_id) = (None, None);
    }
    partners::settle(s, obj(input)?, &mut d)?;
    if !source.truthy("is_referral") {
        d.referrer_id = None;
    } else if d.referrer_id.is_none() {
        return Err(field("required_field", "referrer_id"));
    }
    let was = |key: &str| old.and_then(|o| o.id(key));
    if let Some(r) = d.referrer_id.filter(|r| Some(*r) != was("referrer_id")) {
        check_referrer(s, was("id"), r)?;
    }
    partners::check(s, old, &d)?;
    if let Some(o) = d.owner_id.filter(|o| Some(*o) != was("owner_id")) {
        if !s.exists("SELECT 1 FROM users WHERE id=? AND active=1", p![o])? {
            return Err(field("invalid_field", "owner_id"));
        }
    }
    Ok(d)
}

/// The chain of introductions must stay a tree: nobody introduces themselves, directly or through others.
pub fn check_referrer(s: &Store, id: Option<i64>, referrer: i64) -> Res<()> {
    let chain = s.all("WITH RECURSIVE up(id) AS (SELECT ? UNION SELECT c.referrer_id FROM customers c JOIN up ON c.id=up.id
      WHERE c.referrer_id IS NOT NULL) SELECT id FROM up", p![referrer])?;
    if id.is_some() && chain.iter().any(|r| r.id("id") == id) {
        return Err(fail("referrer_loop"));
    }
    if !s.exists("SELECT 1 FROM customers WHERE id=? AND deleted_at IS NULL", p![referrer])? {
        return Err(field("invalid_field", "referrer_id"));
    }
    Ok(())
}

/// Clients who may be the same person as the one being typed in, and why. A phone number or WeChat ID belongs to
/// one person; a shared name proves nothing, so the page only shows these next to each other for staff to compare.
pub fn similar(s: &Store, u: &User, body: &Value) -> Res {
    let b = obj(body)?;
    let (name, partner, wechat) = (text(b, "name", 60)?, text(b, "partner_name", 60)?, text(b, "wechat", 60)?);
    let phone = normalize_phone(&text(b, "phone", 30)?);
    let rows = s.all(&format!("SELECT * FROM ({SELECT} WHERE c.deleted_at IS NULL AND c.id<>?5) d JOIN (SELECT id AS same_id, CASE
          WHEN ?1<>'' AND phone=?1 THEN 1 WHEN ?2<>'' AND wechat=?2 COLLATE NOCASE THEN 2
          WHEN ?3<>'' AND name=?3 COLLATE NOCASE THEN 3
          WHEN (?3<>'' AND partner_name=?3 COLLATE NOCASE) OR (?4<>'' AND name=?4 COLLATE NOCASE) THEN 4 END AS why FROM customers) w ON w.same_id=d.id
        WHERE w.why IS NOT NULL ORDER BY w.why, d.updated_at DESC LIMIT 5"),
        p![&phone, &wechat, &name, &partner, id_of(b, "id")?.unwrap_or(0)])?;
    Ok(rows.iter().map(|c| {
        let why = ["phone", "wechat", "name", "couple"][(c.i("why") - 1) as usize];
        json!({ "id": can_see(u, c).then(|| c.i("id")), "name": c.s("name"), "phone": mask_phone(c.s("phone")), "partner_name": c.s("partner_name"),
            "wedding_date": c.at("wedding_date"), "owner": c.s("owner_name"), "created_at": c.at("created_at"), "why": why })
    }).collect())
}

fn check_duplicate(s: &Store, u: &User, phone: &str, me: i64, allow: bool) -> Res<()> {
    if phone.is_empty() || (allow && !u.own_only()) {
        return Ok(());
    }
    let Some(d) = s.get(&format!("{SELECT} WHERE c.phone=? AND c.id<>? AND c.deleted_at IS NULL"), p![phone, me])? else { return Ok(()) };
    let id = can_see(u, &d).then(|| d.i("id"));
    Err(fail("duplicate_phone").status(409).with(json!({ "name": d.s("name"), "owner": d.s("owner_name"), "id": id, "can_override": !u.own_only() })))
}

fn columns(d: &CustomerData) -> Vec<Sql> {
    p![&d.name, name_key(&d.name), &d.phone, &d.wechat, &d.partner_name, name_key(&d.partner_name), &d.wedding_date, &d.stage, d.source_id,
        d.referrer_id, d.partner_id, d.partner_staff_id, d.owner_id, d.category_id, &d.notes]
}
pub fn insert(s: &Store, u: &User, d: &CustomerData) -> Res<i64> {
    let t = now();
    let id = s.insert("INSERT INTO customers (name,name_key,phone,wechat,partner_name,partner_key,wedding_date,stage,source_id,
      referrer_id,partner_id,partner_staff_id,owner_id,category_id,notes,created_by,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", with(columns(d), p![u.id, &t, &t]))?;
    set_tags(s, id, &d.tag_ids)?;
    partners::sync(s, id)?;
    Ok(id)
}
fn set_tags(s: &Store, id: i64, tags: &[i64]) -> Res<()> {
    s.run("DELETE FROM customer_tags WHERE customer_id=?", p![id])?;
    for t in tags {
        s.run("INSERT INTO customer_tags VALUES (?,?)", p![id, *t])?;
    }
    Ok(())
}
pub fn save(s: &Store, id: i64, d: &CustomerData) -> Res<()> {
    s.run("UPDATE customers SET name=?,name_key=?,phone=?,wechat=?,partner_name=?,partner_key=?,wedding_date=?,stage=?,
      source_id=?,referrer_id=?,partner_id=?,partner_staff_id=?,owner_id=?,category_id=?,notes=?,updated_at=?,version=version+1 WHERE id=?", with(columns(d), p![now(), id]))?;
    set_tags(s, id, &d.tag_ids)?;
    partners::sync(s, id)
}

/// Sets the day a client was added, when staff enter it themselves. An unpaid lead commission counts for that day too.
fn set_added(s: &Store, id: i64, b: &Row) -> Res<()> {
    let Some(date) = date_of(b, "added_on")? else { return Ok(()) };
    if date > today() {
        return Err(field("invalid_field", "added_on"));
    }
    let was = s.get("SELECT created_at FROM customers WHERE id=?", p![id])?.ok_or_else(not_found)?;
    if local_time(was.s("created_at")).starts_with(&date) {
        return Ok(());
    }
    let at = on_day(was.s("created_at"), &date).ok_or_else(|| field("invalid_field", "added_on"))?;
    s.run("UPDATE customers SET created_at=? WHERE id=?", p![at, id])?;
    s.run("UPDATE commissions SET day=? WHERE customer_id=? AND kind='lead' AND paid_at IS NULL", p![date, id])?;
    Ok(())
}

pub fn create(s: &Store, u: &User, body: &Value) -> Res {
    s.tx(|| {
        let d = parse(s, u, body, None)?;
        check_duplicate(s, u, &d.phone, 0, obj(body)?.is_true("allow_duplicate"))?;
        let id = insert(s, u, &d)?;
        set_added(s, id, obj(body)?)?;
        // Only where they came from: the two records stay apart.
        if let Some(f) = id_of(obj(body)?, "from_fitting_id")? {
            if !u.may("fittings.view") {
                return Err(fail("forbidden").status(403));
            }
            crate::fittings::load(s, u, f)?;
            s.run("UPDATE customers SET from_fitting_id=? WHERE id=?", p![f, id])?;
        }
        s.audit(Some(u.id), "customer.create", &d.name)?;
        Ok(json!({ "id": id }))
    })
}

pub fn update(s: &Store, u: &User, id: i64, body: &Value) -> Res {
    s.tx(|| {
        let old = load(s, u, id, false)?;
        let b = obj(body)?;
        if int(b.at("version")) != old.id("version") {
            return Err(fail("changed_by_other").status(409));
        }
        let d = parse(s, u, body, Some(&old))?;
        if d.phone != old.s("phone") {
            check_duplicate(s, u, &d.phone, id, b.is_true("allow_duplicate"))?;
        }
        save(s, id, &d)?;
        set_added(s, id, b)?;
        s.audit(Some(u.id), "customer.update", &d.name)?;
        Ok(json!({ "id": id }))
    })
}

pub fn remove(s: &Store, u: &User, id: i64, deleted: bool) -> Res<()> {
    s.tx(|| {
        let c = load(s, u, id, true)?;
        if deleted && s.exists("SELECT 1 FROM orders WHERE customer_id=? AND (status IN ('booked','out','settle') OR paid<>due OR held<>0)", p![id])? {
            return Err(fail("has_orders").status(409));
        }
        s.run("UPDATE customers SET deleted_at=?,updated_at=?,version=version+1 WHERE id=?", p![deleted.then(now), now(), id])?;
        partners::sync(s, id)?;
        s.audit(Some(u.id), if deleted { "customer.delete" } else { "customer.restore" }, c.s("name"))
    })
}

pub fn reveal(s: &Store, u: &User, id: i64) -> Res {
    let c = load(s, u, id, false)?;
    if u.own_only() {
        s.audit(Some(u.id), "customer.reveal", c.s("name"))?;
    }
    Ok(json!({ "phone": c.s("phone") }))
}

pub fn relate(s: &Store, u: &User, id: i64, body: &Value) -> Res<()> {
    let b = obj(body)?;
    let other = id_of(b, "customer_id")?.unwrap_or(0);
    load(s, u, id, false)?;
    if other == id || !s.exists("SELECT 1 FROM customers WHERE id=? AND deleted_at IS NULL", p![other])? {
        return Err(field("invalid_field", "customer_id"));
    }
    s.run("INSERT INTO relations (a_id,b_id,type,note,created_at) VALUES (?,?,?,?,?) ON CONFLICT(a_id,b_id,type) DO UPDATE SET note=excluded.note",
        p![id.min(other), id.max(other), one_of(b.at("type"), &RELATIONS, "type")?, text(b, "note", 200)?, now()])?;
    Ok(())
}

pub fn unrelate(s: &Store, u: &User, relation: i64) -> Res<()> {
    let r = s.get("SELECT * FROM relations WHERE id=?", p![relation])?.ok_or_else(not_found)?;
    let sides = s.all("SELECT owner_id FROM customers WHERE id IN (?,?)", p![r.i("a_id"), r.i("b_id")])?;
    if !sides.iter().any(|c| can_see(u, c)) {
        return Err(not_found());
    }
    s.run("DELETE FROM relations WHERE id=?", p![relation])?;
    Ok(())
}

/// Whole network, or the part within two steps of one customer. Sales get their customers plus direct neighbours.
pub fn graph(s: &Store, u: &User, focus: Option<i64>) -> Res {
    if let Some(f) = focus {
        load(s, u, f, false)?;
    }
    let people: BTreeMap<i64, Row> = s.all("SELECT c.id,c.name,c.stage,c.owner_id,
      (SELECT COUNT(*) FROM customers x WHERE x.referrer_id=c.id AND x.deleted_at IS NULL) AS referrals,
      (SELECT COUNT(*) FROM customers x WHERE x.referrer_id=c.id AND x.deleted_at IS NULL AND x.stage='won') AS won
      FROM customers c WHERE c.deleted_at IS NULL", p![])?.into_iter().map(|c| (c.i("id"), c)).collect();
    let mut edges = s.all("SELECT referrer_id AS a,id AS b,'referral' AS type FROM customers WHERE referrer_id IS NOT NULL", p![])?;
    edges.extend(s.all("SELECT a_id AS a,b_id AS b,type FROM relations", p![])?);
    edges.retain(|e| match (people.get(&e.i("a")), people.get(&e.i("b"))) {
        (Some(a), Some(b)) => can_see(u, a) || can_see(u, b),
        _ => false,
    });
    if let Some(f) = focus {
        let mut near = HashSet::from([f]);
        for _ in 0..2 {
            let more: Vec<i64> = edges.iter().filter(|e| near.contains(&e.i("a")) || near.contains(&e.i("b"))).flat_map(|e| [e.i("a"), e.i("b")]).collect();
            near.extend(more);
        }
        edges.retain(|e| near.contains(&e.i("a")) && near.contains(&e.i("b")));
    }
    let mut seen = HashSet::new();
    let mut ids: Vec<i64> = edges.iter().flat_map(|e| [e.i("a"), e.i("b")]).chain(focus).filter(|id| seen.insert(*id)).collect();
    let max = 600;
    let truncated = ids.len() > max;
    ids.sort_by_key(|id| (Some(*id) != focus, -people[id].i("referrals")));
    ids.truncate(max);
    let kept: HashSet<i64> = ids.iter().copied().collect();
    edges.retain(|e| kept.contains(&e.i("a")) && kept.contains(&e.i("b")));
    let nodes: Vec<Value> = ids.iter().map(|id| {
        let c = &people[id];
        if can_see(u, c) {
            json!({ "id": id, "name": c.s("name"), "open": true, "stage": c.s("stage"), "referrals": c.i("referrals"), "won": c.i("won") })
        } else {
            json!({ "id": id, "name": c.s("name"), "open": false, "stage": null, "referrals": 0, "won": 0 })
        }
    }).collect();
    Ok(json!({ "truncated": truncated, "nodes": nodes, "edges": edges }))
}

pub fn home(s: &Store, u: &User) -> Res<Row> {
    let (w, p) = filter(u, own(u), &Row::new())?;
    let pick = |cond: &str, order: &str, limit: i64, more: Vec<Sql>| -> Res<Value> {
        let rows = s.all(&format!("{SELECT} WHERE {w} AND {cond} ORDER BY {order} LIMIT {limit}"), with(p.clone(), more))?;
        Ok(rows.into_iter().map(|c| present(s, u, c)).collect::<Res<Vec<_>>>()?.into())
    };
    let t = today();
    Ok(Row::from_iter([
        ("weddings".to_string(), pick("c.wedding_date BETWEEN ? AND ? AND c.stage<>'lost'", "c.wedding_date", 20, p![&t, add_days(&t, 45)])?),
        ("recent".to_string(), pick("1=1", "c.created_at DESC, c.id DESC", 8, p![])?),
        ("today".to_string(), t.into()),
    ]))
}

pub fn calendar(s: &Store, u: &User, from: &str, to: &str) -> Res<Vec<Row>> {
    let (w, p) = filter(u, own(u), &Row::new())?;
    s.all(&format!("SELECT c.id,c.name,c.stage,c.wedding_date AS date,'wedding' AS type FROM customers c WHERE {w} AND c.wedding_date BETWEEN ? AND ? ORDER BY c.wedding_date,c.id"), with(p, p![from, to]))
}

pub fn export_rows(s: &Store) -> Res<Vec<Row>> {
    s.all(&format!("{SELECT} WHERE c.deleted_at IS NULL ORDER BY c.id"), p![])
}

/// Clients matching the current list filters and order, respecting who may see phone numbers.
pub fn export_filtered(s: &Store, u: &User, q: &Row) -> Res<Vec<Row>> {
    let (w, p) = filter(u, own(u), q)?;
    let hide = phones_hidden(s, u)?;
    let mut rows = s.all(&format!("{SELECT} WHERE {w} ORDER BY {}", sorting(q)), p)?;
    if hide {
        for c in &mut rows {
            if !c.s("phone").is_empty() {
                c.insert("phone".into(), mask_phone(c.s("phone")).into());
            }
        }
    }
    Ok(rows)
}
