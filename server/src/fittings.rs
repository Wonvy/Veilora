//! Visits to try on gowns, and whose turn it is to receive the next one.
use std::collections::HashMap;

use serde_json::{Value, json};

use crate::auth::User;
use crate::customers;
use crate::db::{Sql, Store};
use crate::p;
use crate::photos;
use crate::pinyin::{name_key, pinyin_query};
use crate::util::*;

/// booked; done: came, with nothing more to say about it; won: ordered; tried: tried on without ordering; left: only had a look; noshow: a new day is to be found; cancelled.
const RESULTS: [&str; 7] = ["booked", "done", "won", "tried", "left", "noshow", "cancelled"];
const WORDS: [(&str, &[&str]); 4] = [("am", &["上午", "早上"]), ("noon", &["中午"]), ("pm", &["下午"]), ("eve", &["晚上", "傍晚"])];
/// Once everyone who takes turns has had this many, they are taken off everybody's count.
const ROUND: i64 = 10;
/// Two visits closer together than this cannot be received by the same person.
const APART: i64 = 60;

const SELECT: &str = "SELECT f.*,r.name AS reporter,s.name AS stylist,c.name AS customer_name,g.date AS from_date FROM fittings f
  LEFT JOIN users r ON r.id=f.reporter_id LEFT JOIN users s ON s.id=f.stylist_id LEFT JOIN customers c ON c.id=f.customer_id AND c.deleted_at IS NULL LEFT JOIN fittings g ON g.id=f.from_id";
const ORDER: &str = "f.date,CASE f.time WHEN 'am' THEN '11:59' WHEN 'noon' THEN '12:30' WHEN 'pm' THEN '17:59' WHEN 'eve' THEN '23:59' WHEN '' THEN '99' ELSE f.time END,f.id";

/// 14:30, 14点半, 下午. None if it is no time at all.
pub fn read_time(s: &str) -> Option<String> {
    let s = trim(s).replace(['：', '点', '.'], ":").replace("半", "30").replace(['分', '整'], "");
    if s.is_empty() || WORDS.iter().any(|w| w.0 == s) {
        return Some(s);
    }
    if let Some(w) = WORDS.iter().find(|w| w.1.contains(&s.as_str())) {
        return Some(w.0.into());
    }
    let (h, m) = s.split_once(':')?;
    let digits = |x: &str| x.len() <= 2 && x.bytes().all(|b| b.is_ascii_digit());
    if h.is_empty() || !digits(h) || !digits(m) {
        return None;
    }
    let (h, m) = (h.parse::<u32>().ok()?, if m.is_empty() { 0 } else { m.parse::<u32>().ok()? });
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}
/// The way it is written in Excel files.
pub fn time_word(s: &str) -> &str {
    WORDS.iter().find(|w| w.0 == s).map_or(s, |w| w.1[0])
}
fn minutes(s: &str) -> Option<i64> {
    let (h, m) = s.split_once(':')?;
    Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?)
}

fn mine(u: &User, f: &Row) -> bool {
    [f.id("reporter_id"), f.id("stylist_id"), f.id("created_by")].contains(&Some(u.id))
}
pub fn load(s: &Store, u: &User, id: i64) -> Res<Row> {
    s.get(&format!("{SELECT} WHERE f.id=?"), p![id])?.filter(|f| u.may("fittings.all") || mine(u, f)).ok_or_else(not_found)
}
/// For those who may write as well as look.
pub fn to_change(s: &Store, u: &User, id: i64) -> Res<Row> {
    if !u.may("fittings.edit") {
        return Err(fail("forbidden").status(403));
    }
    load(s, u, id)
}
/// Whoever entered a visit knows the number anyway.
fn present(u: &User, mut f: Row) -> Row {
    let open = u.may("fittings.phone") || f.id("reporter_id") == Some(u.id) || f.id("created_by") == Some(u.id);
    let masked = !open && !f.s("phone").is_empty();
    if masked {
        f.insert("phone".into(), mask_phone(f.s("phone")).into());
    }
    f.insert("phone_masked".into(), masked.into());
    if !u.may("customers.view") {
        f.insert("customer_name".into(), Value::Null);
    }
    without(f, &["name_key", "created_at", "updated_at"])
}
fn scope(u: &User) -> (String, Vec<Sql>) {
    if u.may("fittings.all") { ("1=1".into(), p![]) } else { ("(f.reporter_id=? OR f.stylist_id=? OR f.created_by=?)".into(), p![u.id, u.id, u.id]) }
}

pub fn people(s: &Store) -> Res<Vec<Row>> {
    s.all("SELECT id,name,active FROM users ORDER BY active DESC,id", p![])
}
/// One month, or whatever a search finds in any month.
pub fn list(s: &Store, u: &User, q: &Row) -> Res {
    let (mut w, mut p) = scope(u);
    let t = text(q, "q", 60)?;
    let order = if t.is_empty() {
        let month = period(q, "month")?;
        w += " AND substr(f.date,1,7)=?";
        p.extend(p![if month.is_empty() { today()[..7].to_string() } else { month }]);
        format!("{ORDER} LIMIT 3000")
    } else {
        let mut parts = vec!["f.name LIKE ? ESCAPE '\\'", "f.note LIKE ? ESCAPE '\\'"];
        p.extend(p![like(&t), like(&t)]);
        let digits = normalize_phone(&t);
        if is_number(&digits, 1, 20) {
            if u.may("fittings.phone") {
                parts.push("f.phone LIKE ?");
                p.extend(p![like(&digits)]);
            } else {
                parts.push("f.phone=?");
                p.extend(p![digits]);
            }
        }
        let py = pinyin_query(&t);
        if !py.is_empty() {
            parts.push("pymatch(f.name_key,?)");
            p.extend(p![py]);
        }
        w += &format!(" AND ({})", parts.join(" OR "));
        "f.date DESC,f.id DESC LIMIT 200".into()
    };
    let items: Vec<Row> = s.all(&format!("{SELECT} WHERE {w} ORDER BY {order}"), p)?.into_iter().map(|f| present(u, f)).collect();
    let order: Vec<i64> = s.all("SELECT user_id FROM turns ORDER BY sort", p![])?.iter().map(|t| t.i("user_id")).collect();
    Ok(json!({ "today": today(), "items": items, "people": people(s)?, "turns": queue(s, &today(), "", 0)?, "order": order }))
}

const SIZES: [&str; 7] = ["height", "weight", "bust", "waist", "hips", "shoulder", "shoe"];
const SIZE_FIELDS: &str = "z.height,z.weight,z.bust,z.waist,z.hips,z.shoulder,z.shoe,z.note";
/// One visit with everything this person may see of it.
pub fn detail(s: &Store, u: &User, id: i64) -> Res {
    let f = load(s, u, id)?;
    let mut out = json!({});
    if u.may("fittings.body") {
        out["sizes"] = json!(s.get(&format!("SELECT {SIZE_FIELDS} FROM sizes z WHERE z.fitting_id=?"), p![id])?);
        // The same client's last visit, by where this one was copied from or by the number.
        let (w, mut p) = scope(u);
        p.extend(p![id, f.id("from_id"), f.id("customer_id"), f.s("phone"), f.s("phone")]);
        out["before"] = json!(s.get(&format!("SELECT f.date,{SIZE_FIELDS} FROM sizes z JOIN fittings f ON f.id=z.fitting_id
            WHERE {w} AND f.id<>? AND (f.id=? OR f.customer_id=? OR (?<>'' AND f.phone=?)) ORDER BY f.date DESC,f.id DESC LIMIT 1"), p)?);
    }
    if u.may("fittings.photos") {
        out["photos"] = photos::list(s, u, id)?.into();
    }
    out["item"] = json!(present(u, f));
    Ok(out)
}
/// Only the fields that are sent, so that two people can fill in one sheet.
pub fn set_sizes(s: &Store, u: &User, id: i64, body: &Value) -> Res<()> {
    let b = obj(body)?;
    to_change(s, u, id)?;
    s.tx(|| {
        s.run("INSERT OR IGNORE INTO sizes (fitting_id,updated_at) VALUES (?,?)", p![id, now()])?;
        for k in SIZES.iter().filter(|k| b.contains_key(**k)) {
            let v = b.at(k);
            let n = v.as_f64().or_else(|| trim(v.as_str().unwrap_or("")).parse().ok());
            let empty = v.is_null() || v.as_str().is_some_and(|x| trim(x).is_empty());
            if !empty && !n.is_some_and(|n| (1.0..=400.0).contains(&n)) {
                return Err(field("invalid_field", k));
            }
            s.run(&format!("UPDATE sizes SET {k}=? WHERE fitting_id=?"), vec![n.map_or(Sql::Null, |n| Sql::Real((n * 10.0).round() / 10.0)), id.into()])?;
        }
        if b.contains_key("note") {
            s.run("UPDATE sizes SET note=? WHERE fitting_id=?", p![text(b, "note", 300)?, id])?;
        }
        s.run("UPDATE sizes SET updated_by=?,updated_at=? WHERE fitting_id=?", p![u.id, now(), id])?;
        // An emptied sheet is no sheet.
        s.run("DELETE FROM sizes WHERE fitting_id=? AND note='' AND COALESCE(height,weight,bust,waist,hips,shoulder,shoe) IS NULL", p![id])?;
        Ok(())
    })
}

/// What the person signed in receives or has entered, from today on, and what still waits for a result or a new day.
pub fn agenda(s: &Store, u: &User) -> Res {
    let items: Vec<Row> = s.all(&format!("{SELECT} WHERE (f.stylist_id=?1 OR (f.reporter_id=?1 AND f.name<>'')) AND f.result<>'cancelled'
        AND (f.date>=?2 OR (f.result IN ('booked','noshow') AND f.date>=?3)) ORDER BY {ORDER} LIMIT 500"), p![u.id, today(), add_days(&today(), -30)])?.into_iter().map(|f| present(u, f)).collect();
    Ok(json!({ "today": today(), "items": items }))
}

pub fn calendar(s: &Store, u: &User, from: &str, to: &str) -> Res<Vec<Row>> {
    let (w, mut p) = scope(u);
    p.extend(p![from, to]);
    s.all(&format!("SELECT f.id,CASE f.name WHEN '' THEN f.note ELSE f.name END AS name,f.date,f.time,'fitting' AS type,f.note,f.stylist_id,x.name AS stylist,f.result,1 AS is_fitting
      FROM fittings f LEFT JOIN users x ON x.id=f.stylist_id WHERE {w} AND f.result<>'cancelled' AND f.date BETWEEN ? AND ? ORDER BY {ORDER}"), p)
}

/// Who received this client before. They usually do so again, without a turn.
pub fn before(s: &Store, q: &Row) -> Res {
    let (phone, name) = (normalize_phone(&text(q, "phone", 30)?), text(q, "name", 60)?);
    let r = s.get("SELECT f.stylist_id,u.name AS stylist,f.date FROM fittings f JOIN users u ON u.id=f.stylist_id AND u.active=1
      WHERE f.id<>?3 AND f.result<>'cancelled' AND ((?1<>'' AND f.phone=?1) OR (?2<>'' AND f.name=?2 COLLATE NOCASE AND (?1='' OR f.phone=''))) ORDER BY f.date DESC,f.id DESC LIMIT 1",
        p![phone, name, id_of(q, "except")?.unwrap_or(0)])?;
    Ok(json!(r))
}

// ---- taking turns ----

/// Everyone who takes turns, the next one first, with what keeps them from this visit.
pub fn queue(s: &Store, date: &str, time: &str, except: i64) -> Res<Vec<Row>> {
    let mut all = s.all("SELECT t.user_id,u.name,t.sort,t.count,EXISTS(SELECT 1 FROM turn_offs o WHERE o.user_id=t.user_id AND o.date=?) AS off
      FROM turns t JOIN users u ON u.id=t.user_id AND u.active=1 ORDER BY t.count,t.sort", p![date])?;
    let day = s.all("SELECT stylist_id,time FROM fittings WHERE date=? AND id<>? AND result='booked' AND stylist_id IS NOT NULL", p![date, except])?;
    for t in &mut all {
        let theirs = || day.iter().filter(|f| f.id("stylist_id") == t.id("user_id"));
        let clash = minutes(time).and_then(|at| theirs().find(|f| minutes(f.s("time")).is_some_and(|x| (x - at).abs() < APART)));
        let (n, busy) = (theirs().count(), clash.map_or(Value::Null, |f| f.at("time").clone()));
        t.insert("day".into(), n.into());
        t.insert("busy".into(), busy);
    }
    Ok(all)
}
fn pick(s: &Store, date: &str, time: &str, except: i64, skip: &[i64]) -> Res<i64> {
    queue(s, date, time, except)?.iter().find(|t| !t.truthy("off") && t.at("busy").is_null() && !skip.contains(&t.i("user_id"))).map(|t| t.i("user_id"))
        .ok_or_else(|| fail("no_one_free").status(409))
}
/// Whose count a visit is on. One that did not take place yet stays there: a client who comes another day is no new turn.
fn holder(f: &Row) -> Option<i64> {
    f.id("stylist_id").filter(|_| f.truthy("turn") && f.s("result") != "cancelled")
}
fn recount(s: &Store, old: Option<i64>, new: Option<i64>) -> Res<()> {
    if old == new {
        return Ok(());
    }
    for (who, by) in [(old, -1), (new, 1)] {
        s.run("UPDATE turns SET count=count+? WHERE user_id=?", p![by, who])?;
    }
    settle(s)
}
fn settle(s: &Store) -> Res<()> {
    const ACTIVE: &str = "user_id IN (SELECT id FROM users WHERE active=1)";
    while s.number(&format!("SELECT MIN(count) FROM turns WHERE {ACTIVE}"), p![])? >= ROUND {
        s.run(&format!("UPDATE turns SET count=count-? WHERE {ACTIVE}"), p![ROUND])?;
    }
    Ok(())
}
fn takes_turns(s: &Store, user: Option<i64>) -> Res<bool> {
    s.exists("SELECT 1 FROM turns WHERE user_id=?", p![user])
}

/// The whole list in its new order. A count is only sent along when it was corrected by hand.
pub fn set_turns(s: &Store, u: &User, body: &Value) -> Res<()> {
    let items = obj(body)?.at("items").as_array().filter(|l| l.len() <= 50).ok_or_else(|| fail("invalid_input"))?;
    s.tx(|| {
        let was: HashMap<i64, i64> = s.all("SELECT * FROM turns", p![])?.iter().map(|t| (t.i("user_id"), t.i("count"))).collect();
        // Someone new starts level with whoever has had the fewest, not with everything the others already did.
        let least = was.values().min().copied().unwrap_or(0);
        s.run("DELETE FROM turns", p![])?;
        for (i, x) in items.iter().enumerate() {
            let x = obj(x)?;
            let id = id_of(x, "user_id")?.ok_or_else(|| fail("invalid_input"))?;
            if !s.exists("SELECT 1 FROM users WHERE id=? AND active=1", p![id])? {
                return Err(fail("invalid_input"));
            }
            let n = if x.at("count").is_null() { was.get(&id).copied().unwrap_or(least) } else { count(x.at("count"), "count", -99, 999)? };
            s.run("INSERT INTO turns VALUES (?,?,?)", p![id, i as i64, n])?;
        }
        settle(s)?;
        s.audit(Some(u.id), "turns.update", "")
    })
}
pub fn set_off(s: &Store, body: &Value) -> Res<()> {
    let b = obj(body)?;
    let (user, date) = (id_of(b, "user_id")?, date_of(b, "date")?.ok_or_else(|| field("required_field", "date"))?);
    if !takes_turns(s, user)? {
        return Err(not_found());
    }
    s.run(if b.is_true("off") { "INSERT OR IGNORE INTO turn_offs VALUES (?,?)" } else { "DELETE FROM turn_offs WHERE user_id=? AND date=?" }, p![user, date])?;
    Ok(())
}

// ---- entering and changing ----

/// Creates a visit, or changes the fields that are sent. `assign`: "turn" lets whoever is next receive the client,
/// passing over those in `skip`; "person" is for a client of the stylist's own, which is no turn.
pub fn save(s: &Store, u: &User, id: Option<i64>, body: &Value) -> Res {
    let b = obj(body)?;
    s.tx(|| {
        let old = id.map(|id| load(s, u, id)).transpose()?;
        if let Some(o) = &old {
            if int(b.at("version")) != o.id("version") {
                return Err(fail("changed_by_other").status(409));
            }
        }
        let base = old.clone().unwrap_or_else(|| Row::from_iter([("reporter_id".to_string(), json!(u.id)), ("result".to_string(), json!("booked"))]));
        let x = merged(&base, b);
        let date = date_of(&x, "date")?.ok_or_else(|| field("required_field", "date"))?;
        let time = read_time(&text(&x, "time", 20)?).ok_or_else(|| field("invalid_field", "time"))?;
        let (name, note) = (text(&x, "name", 60)?, text(&x, "note", 500)?);
        if name.is_empty() && note.is_empty() {
            return Err(field("required_field", "name"));
        }
        let phone = normalize_phone(&text(&x, "phone", 30)?);
        check_phone(&phone)?;
        let wedding = date_of(&x, "wedding_date")?;
        let tbd = wedding.is_none() && x.truthy("wedding_tbd");
        let mut result = one_of(x.at("result"), &RESULTS, "result")?;
        // Someone who did not come has a visit again as soon as there is a new day for it.
        if result == "noshow" && b.at("result").is_null() && old.as_ref().is_some_and(|o| o.s("date") != date) {
            result = "booked";
        }
        let known = |key: &str| -> Res<Option<i64>> {
            let id = id_of(&x, key)?;
            if id.is_some() && id != old.as_ref().and_then(|o| o.id(key)) && !s.exists("SELECT 1 FROM users WHERE id=? AND active=1", p![id])? {
                return Err(field("invalid_field", key));
            }
            Ok(id)
        };
        let reporter = known("reporter_id")?;
        if reporter != base.id("reporter_id") && !u.may("fittings.all") {
            return Err(fail("forbidden").status(403));
        }
        let customer = id_of(&x, "customer_id")?;
        let from = id_of(&x, "from_id")?;
        let mut phone = phone;
        // Copied from a client or an earlier visit. What they may not see there does not come along either.
        if let Some(c) = customer.filter(|_| customer != base.id("customer_id")) {
            let c = customers::load(s, u, c, false)?;
            if phone.is_empty() && !customers::phones_hidden(s, u)? {
                phone = c.s("phone").into();
            }
        }
        if let Some(f) = from.filter(|_| from != base.id("from_id")) {
            if Some(f) == id {
                return Err(fail("invalid_input"));
            }
            load(s, u, f)?;
        }
        let (stylist, turn) = match b.s("assign") {
            "turn" => {
                let empty = vec![];
                let skip: Vec<i64> = b.at("skip").as_array().unwrap_or(&empty).iter().filter_map(Value::as_i64).collect();
                (Some(pick(s, &date, &time, id.unwrap_or(0), &skip)?), true)
            }
            "person" => (known("stylist_id")?, false),
            // Swapped with a colleague: the turn goes along, if they take turns at all.
            _ => {
                let to = known("stylist_id")?;
                (to, x.truthy("turn") && old.is_some() && takes_turns(s, to)?)
            }
        };
        // The one who receives the client is told, unless they did it themselves.
        let seen = if stylist == base.id("stylist_id") && old.is_some() { base.truthy("seen") } else { stylist.is_none() || stylist == Some(u.id) };
        let reporter_name = if reporter.is_some() { String::new() } else { text(&base, "reporter_name", 60)? };
        let mut v = p![&date, time, &name, name_key(&name), phone, wedding, tbd, text(&x, "channel", 30)?, note, reporter, reporter_name, stylist, turn, seen, result, customer, from, now()];
        let id = match id {
            Some(id) => {
                v.extend(p![id]);
                s.run("UPDATE fittings SET date=?,time=?,name=?,name_key=?,phone=?,wedding_date=?,wedding_tbd=?,channel=?,note=?,reporter_id=?,reporter_name=?,stylist_id=?,turn=?,seen=?,result=?,customer_id=?,from_id=?,updated_at=?,version=version+1 WHERE id=?", v)?;
                id
            }
            None => {
                v.extend(p![u.id, now()]);
                s.insert("INSERT INTO fittings (date,time,name,name_key,phone,wedding_date,wedding_tbd,channel,note,reporter_id,reporter_name,stylist_id,turn,seen,result,customer_id,from_id,updated_at,created_by,created_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", v)?
            }
        };
        let new = load(s, u, id).or_else(|_| s.get(&format!("{SELECT} WHERE f.id=?"), p![id])?.ok_or_else(not_found))?;
        recount(s, old.as_ref().and_then(holder), holder(&new))?;
        s.audit(Some(u.id), if old.is_some() { "fitting.update" } else { "fitting.create" }, &format!("{date} {name}"))?;
        Ok(json!({ "id": id, "stylist_id": stylist, "stylist": new.at("stylist"), "turn": turn }))
    })
}
pub fn remove(s: &Store, u: &User, id: i64) -> Res<()> {
    s.tx(|| {
        let f = load(s, u, id)?;
        s.run("DELETE FROM fittings WHERE id=?", p![id])?;
        recount(s, holder(&f), None)?;
        s.audit(Some(u.id), "fitting.delete", &format!("{} {}", f.s("date"), f.s("name")))
    })
}
pub fn see(s: &Store, u: &User, id: i64) -> Res<()> {
    s.run("UPDATE fittings SET seen=1 WHERE id=? AND stylist_id=?", p![id, u.id])?;
    Ok(())
}

/// One month, or everything.
pub fn export_rows(s: &Store, u: &User, month: &str) -> Res<Vec<Row>> {
    Ok(all_rows(s, month)?.into_iter().map(|f| present(u, f)).collect())
}
pub fn all_rows(s: &Store, month: &str) -> Res<Vec<Row>> {
    s.all(&format!("{SELECT} WHERE ?1='' OR substr(f.date,1,7)=?1 ORDER BY {ORDER}"), p![month])
}

/// One line of an old file.
pub struct Old {
    pub date: String,
    pub time: String,
    pub name: String,
    pub phone: String,
    pub wedding: Option<String>,
    pub tbd: bool,
    pub channel: String,
    pub reporter: String,
    pub stylist: String,
    pub note: String,
    pub result: &'static str,
}
/// Adds the lines that are not there yet. With `dry` it only says what would happen.
pub fn import(s: &Store, u: &User, lines: &[Old], dry: bool) -> Res {
    let users: HashMap<String, i64> = s.all("SELECT id,name FROM users ORDER BY active,id DESC", p![])?.iter().map(|x| (x.s("name").to_lowercase(), x.i("id"))).collect();
    let find = |n: &str| users.get(&n.to_lowercase()).copied();
    let receives: Vec<i64> = s.all("SELECT u.id FROM users u JOIN roles r ON r.id=u.role_id WHERE r.code='fitter' OR u.id IN (SELECT user_id FROM turns)", p![])?.iter().map(|x| x.i("id")).collect();
    let (mut create, mut skip, mut unknown) = (0, 0, vec![]);
    s.tx_or_not(!dry, || {
        for l in lines {
            if s.exists("SELECT 1 FROM fittings WHERE date=? AND name=? AND time=? AND (name<>'' OR note=?)", p![&l.date, &l.name, &l.time, &l.note])? {
                skip += 1;
                continue;
            }
            for n in [&l.reporter, &l.stylist] {
                if !n.is_empty() && find(n).is_none() && !unknown.contains(n) {
                    unknown.push(n.clone());
                }
            }
            let reporter = find(&l.reporter);
            // The old table has one column for both: a stylist who entered a client also received them.
            let stylist = if l.stylist.is_empty() { reporter.filter(|r| receives.contains(r)) } else { find(&l.stylist) };
            s.run("INSERT INTO fittings (date,time,name,name_key,phone,wedding_date,wedding_tbd,channel,note,reporter_id,reporter_name,stylist_id,result,created_by,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                p![&l.date, &l.time, &l.name, name_key(&l.name), &l.phone, &l.wedding, l.tbd, &l.channel, &l.note, reporter, if reporter.is_some() { "" } else { &l.reporter }, stylist, l.result, u.id, now(), now()])?;
            create += 1;
        }
        if !dry {
            s.audit(Some(u.id), "fitting.import", &create.to_string())?;
        }
        Ok(())
    })?;
    Ok(json!({ "create": create, "skip": skip, "unknown": unknown }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_as_people_write_them() {
        for (a, b) in [("14:30", "14:30"), ("9：05", "09:05"), ("10点", "10:00"), ("10点半", "10:30"), ("下午", "pm"), (" 晚上 ", "eve"), ("", ""), ("eve", "eve")] {
            assert_eq!(read_time(a).as_deref(), Some(b), "{a}");
        }
        for bad in ["25:00", "14:61", "再约", "14", ":30"] {
            assert_eq!(read_time(bad), None, "{bad}");
        }
    }
}
