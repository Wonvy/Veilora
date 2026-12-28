//! Clients who are on file twice: finding them, and turning two records into one.
use std::collections::{BTreeMap, HashMap};

use serde_json::{Value, json};

use crate::auth::User;
use crate::db::Store;
use crate::util::*;
use crate::{customers, p, partners};

/// Pairs that may be one person, the surest first. Pairs marked as different people stay away.
pub fn pairs(s: &Store) -> Res {
    let all = s.all("SELECT c.id,c.name,c.phone,c.wechat,c.partner_name,c.wedding_date,c.created_at,u.name AS owner FROM customers c
        LEFT JOIN users u ON u.id=c.owner_id WHERE c.deleted_at IS NULL ORDER BY c.id", p![])?;
    let different = different(s)?;
    let mut found: BTreeMap<(i64, i64), usize> = BTreeMap::new();
    let mut add = |a: usize, b: usize, why: usize| {
        let (a, b) = (a.min(b), a.max(b));
        let key = (all[a].i("id"), all[b].i("id"));
        if a != b && !different.contains(&key) {
            let e = found.entry(key).or_insert(why);
            *e = why.min(*e);
        }
    };
    let mut names: HashMap<String, Vec<usize>> = HashMap::new();
    for (why, key) in ["phone", "wechat", "name"].into_iter().enumerate() {
        let mut seen: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, c) in all.iter().enumerate().filter(|(_, c)| !c.s(key).is_empty()) {
            let same = seen.entry(c.s(key).to_lowercase()).or_default();
            same.iter().for_each(|&j| add(i, j, why));
            same.push(i);
        }
        names = seen;
    }
    // Both halves of a couple, each entered as a client.
    for (i, c) in all.iter().enumerate().filter(|(_, c)| !c.s("partner_name").is_empty()) {
        names.get(&c.s("partner_name").to_lowercase()).into_iter().flatten().for_each(|&j| add(i, j, 3));
    }
    let by_id: HashMap<i64, &Row> = all.iter().map(|c| (c.i("id"), c)).collect();
    let mut list: Vec<_> = found.into_iter().collect();
    list.sort_by_key(|(ids, why)| (*why, *ids));
    let total = list.len();
    const WHY: [&str; 4] = ["phone", "wechat", "name", "couple"];
    let items: Vec<Value> = list.iter().take(200).map(|((a, b), why)| json!({ "a": by_id[a], "b": by_id[b], "why": WHY[*why] })).collect();
    Ok(json!({ "total": total, "items": items }))
}

fn different(s: &Store) -> Res<Vec<(i64, i64)>> {
    Ok(serde_json::from_value(s.setting("different_people")?).unwrap_or_default())
}

/// Two people after all.
pub fn dismiss(s: &Store, body: &Value) -> Res<()> {
    let b = obj(body)?;
    let (Some(a), Some(c)) = (id_of(b, "a")?, id_of(b, "b")?) else { return Err(fail("invalid_input")) };
    s.tx(|| {
        let mut list = different(s)?;
        let pair = (a.min(c), a.max(c));
        if !list.contains(&pair) {
            list.push(pair);
            s.set_setting("different_people", &json!(list))?;
        }
        Ok(())
    })
}

/// Moves everything of client `other` to client `id` and puts the emptied record among the deleted ones.
/// The body holds the details to keep, as chosen from the two.
pub fn merge(s: &Store, u: &User, id: i64, body: &Value) -> Res {
    let b = obj(body)?;
    s.tx(|| {
        let keep = customers::load(s, u, id, false)?;
        let gone = customers::load(s, u, id_of(b, "other")?.unwrap_or(0), false)?;
        let from = gone.i("id");
        if from == id {
            return Err(field("invalid_field", "customer_id"));
        }
        if int(b.at("version")) != keep.id("version") || int(b.at("other_version")) != gone.id("version") {
            return Err(fail("changed_by_other").status(409));
        }
        // What either record already had is not questioned again, such as someone who no longer works here.
        let mut known = keep.clone();
        for key in ["owner_id", "referrer_id", "partner_id", "partner_staff_id"] {
            if id_of(b, key)? == gone.id(key) {
                known.insert(key.into(), gone.at(key).clone());
            }
        }
        let d = customers::parse(s, u, body, Some(&known))?;

        for sql in ["UPDATE orders SET customer_id=?1 WHERE customer_id=?2", "UPDATE appointments SET customer_id=?1 WHERE customer_id=?2",
            "UPDATE follow_ups SET customer_id=?1 WHERE customer_id=?2", "UPDATE rewards SET customer_id=?1 WHERE customer_id=?2",
            "UPDATE rewards SET referrer_id=?1 WHERE referrer_id=?2", "UPDATE fittings SET customer_id=?1 WHERE customer_id=?2",
            "UPDATE customers SET from_fitting_id=COALESCE(from_fitting_id,(SELECT from_fitting_id FROM customers WHERE id=?2)) WHERE id=?1", "UPDATE customers SET referrer_id=?1 WHERE referrer_id=?2 AND id<>?1"] {
            s.run(sql, p![id, from])?;
        }
        // If one had introduced the other, nobody is owed anything for that.
        s.run("DELETE FROM rewards WHERE customer_id=referrer_id AND paid_at IS NULL", p![])?;
        s.run("UPDATE rewards SET revoked_at=COALESCE(revoked_at,?) WHERE customer_id=referrer_id", p![now()])?;
        for r in s.all("SELECT * FROM relations WHERE a_id=?1 OR b_id=?1", p![from])? {
            let other = if r.i("a_id") == from { r.i("b_id") } else { r.i("a_id") };
            s.run("DELETE FROM relations WHERE id=?", p![r.i("id")])?;
            if other != id {
                s.run("INSERT OR IGNORE INTO relations (a_id,b_id,type,note,created_at) VALUES (?,?,?,?,?)", p![id.min(other), id.max(other), r.s("type"), r.s("note"), r.s("created_at")])?;
            }
        }
        // One client earns a partner shop one commission of each kind. A paid one goes before an unpaid one; if both
        // were paid, the second stays with the deleted record, where it shows up as money to ask back.
        for m in s.all("SELECT * FROM commissions WHERE customer_id=?", p![from])? {
            let mine = s.get("SELECT * FROM commissions WHERE customer_id=? AND kind=?", p![id, m.s("kind")])?;
            if let Some(mine) = &mine {
                if mine.truthy("paid_at") || !m.truthy("paid_at") {
                    continue;
                }
                s.run("DELETE FROM commissions WHERE id=?", p![mine.i("id")])?;
            }
            s.run("UPDATE commissions SET customer_id=? WHERE id=?", p![id, m.i("id")])?;
        }

        customers::save(s, id, &d)?;
        if let Some(r) = d.referrer_id {
            let up = s.all("WITH RECURSIVE up(id) AS (SELECT ? UNION SELECT c.referrer_id FROM customers c JOIN up ON c.id=up.id
                WHERE c.referrer_id IS NOT NULL) SELECT id FROM up", p![s.get("SELECT referrer_id FROM customers WHERE id=?", p![r])?.and_then(|c| c.id("referrer_id"))])?;
            if r == id || r == from || up.iter().any(|c| c.id("id") == Some(id)) {
                return Err(fail("referrer_loop"));
            }
        }
        // They have been a client since the first of the two entries, and whoever made that one brought them in.
        s.run("UPDATE customers SET (created_at,created_by)=(SELECT created_at,created_by FROM customers WHERE id IN (?1,?2) ORDER BY created_at,id LIMIT 1) WHERE id=?1", p![id, from])?;
        s.run("UPDATE customers SET deleted_at=?1,updated_at=?1,version=version+1 WHERE id=?2", p![now(), from])?;
        partners::sync(s, from)?;
        partners::sync(s, id)?;
        s.audit(Some(u.id), "customer.merge", &format!("{} → {}", gone.s("name"), d.name))?;
        Ok(json!({ "id": id }))
    })
}
