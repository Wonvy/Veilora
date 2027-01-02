//! Every address the server answers, and who may use it.
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

use crate::auth::{self, Auth, Need, PERMS, SESSION_DAYS, check_password, hash_password, verify_password};
use crate::db::Store;
use crate::http::{Content, Reply, Request};
use crate::remote::Remote;
use crate::updates::Updates;
use crate::util::*;
use crate::{VERSION, backup, customers, excel, fittings, goods, merge, orders, p, partners, photos, reports};

pub const COOKIE: &str = "veilora_session";
const COLORS: [&str; 8] = ["red", "orange", "amber", "green", "teal", "blue", "pink", "gray"];
const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

pub struct App {
    store: Mutex<Store>,
    auth: Auth,
    pub remote: Remote,
    pub updates: Updates,
    copier: photos::Copier,
    port: u16,
}

impl App {
    pub fn new(data: &Path, port: u16, shell: bool) -> Res<Self> {
        Ok(App { store: Mutex::new(Store::new(data)?), auth: Auth::default(), remote: Remote::new(data, port), updates: Updates::new(shell), copier: Default::default(), port })
    }
    /// The database, one user at a time. A crash while it was held has already been undone by the transaction.
    pub fn db(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Regular work: backups and the daily look for updates.
    pub fn tick(&self) {
        let due = {
            let s = self.db();
            if let Err(e) = backup::tick(&s).and_then(|made| if made { self.copier.start(&s) } else { Ok(()) }) {
                eprintln!("backup: {}", e.cause);
            }
            self.updates.due(&s).unwrap_or(false)
        };
        if due {
            let _ = check_updates(self);
        }
    }
    pub fn stop(&self) -> ! {
        self.remote.stop();
        // Waits for whoever is still writing, then closes the file properly.
        let _ = self.db().close();
        std::process::exit(0)
    }
    pub fn backup_now(&self) -> Res {
        let s = self.db();
        let r = backup::create(&s, "")?;
        self.copier.start(&s)?;
        Ok(r)
    }
}

type Run = fn(&App, &Request) -> Res<Reply>;
pub struct Route {
    pub method: &'static str,
    pub path: &'static str,
    pub need: Need,
    /// Most bytes that may be sent.
    pub limit: usize,
    pub run: Run,
}
const MB: usize = 1024 * 1024;
const fn route(method: &'static str, path: &'static str, need: Need, run: Run) -> Route {
    Route { method, path, need, limit: 12 * MB, run }
}
const OPEN: Need = Need::Open;
const SIGNED_IN: Need = Need::SignedIn;
const OWNER: Need = Need::Owner;
const fn may(perm: &'static str) -> Need {
    Need::May(perm)
}

fn ok(_: ()) -> Reply {
    json!({ "ok": true }).into()
}
fn file(name: &str, mime: &str, bytes: Vec<u8>) -> Reply {
    Reply::new(mime, bytes).download(name)
}

pub static ROUTES: &[Route] = &[
    // ---- session ----
    route("GET", "/api/boot", OPEN, boot),
    route("POST", "/api/setup", OPEN, setup),
    route("POST", "/api/login", OPEN, login),
    route("POST", "/api/logout", OPEN, |a, r| {
        auth::logout(&a.db(), &r.token)?;
        Ok(ok(()).header("Set-Cookie", format!("{COOKIE}=; Max-Age=0; Path=/; HttpOnly; SameSite=Strict")))
    }),
    route("POST", "/api/me/password", SIGNED_IN, change_password),
    route("POST", "/api/me/toured", SIGNED_IN, |a, r| a.db().set_toured(r.me()?.id).map(ok)),
    route("PUT", "/api/me/avatar", SIGNED_IN, |a, r| set_avatar(&a.db(), r.me()?.id, r)),
    route("DELETE", "/api/me/avatar", SIGNED_IN, |a, r| drop_avatar(&a.db(), r.me()?.id)),
    route("GET", "/api/avatars/:id", SIGNED_IN, |a, r| {
        let (mime, data) = a.db().blob("SELECT mime,data FROM avatars WHERE user_id=?", p![r.id()?])?.ok_or_else(not_found)?;
        // The address changes together with the picture.
        Ok(Reply::new(&mime, data).header("Cache-Control", "private, max-age=2592000".into()))
    }),
    // ---- users ----
    route("GET", "/api/users", OWNER, |a, _| {
        Ok(json!(a.db().all("SELECT id,username,name,role_id,active,created_at,(SELECT COUNT(*) FROM sessions s WHERE s.user_id=users.id AND expires_at>?) AS devices FROM users ORDER BY active DESC,id", p![now()])?).into())
    }),
    route("POST", "/api/users", OWNER, create_user),
    route("PATCH", "/api/users/:id", OWNER, update_user),
    route("POST", "/api/users/:id/kick", OWNER, |a, r| {
        let s = a.db();
        auth::kick(&s, r.id()?, &r.token)?;
        s.audit(Some(r.me()?.id), "user.kick", r.param("id")).map(ok)
    }),
    route("PUT", "/api/users/:id/avatar", OWNER, |a, r| set_avatar(&a.db(), r.id()?, r)),
    route("DELETE", "/api/users/:id/avatar", OWNER, |a, r| drop_avatar(&a.db(), r.id()?)),
    // ---- positions ----
    route("GET", "/api/roles", OWNER, |a, _| {
        let mut items = a.db().all("SELECT id,code,name,perms,(SELECT COUNT(*) FROM users u WHERE u.role_id=roles.id) AS users FROM roles ORDER BY id", p![])?;
        for x in &mut items {
            let perms = serde_json::from_str(x.s("perms"))?;
            x.insert("perms".into(), perms);
        }
        let perms: Vec<Value> = PERMS.iter().map(|(key, _)| json!({ "key": key, "needs": auth::complete(&[key]) })).collect();
        Ok(json!({ "items": items, "perms": perms }).into())
    }),
    route("POST", "/api/roles", OWNER, |a, r| save_role(a, r, None)),
    route("PATCH", "/api/roles/:id", OWNER, |a, r| save_role(a, r, Some(r.id()?))),
    route("DELETE", "/api/roles/:id", OWNER, |a, r| {
        let s = a.db();
        let old = role(&s, r.id()?)?;
        let n = s.number("SELECT COUNT(*) FROM users WHERE role_id=?", p![old.i("id")])?;
        if n > 0 {
            return Err(fail("role_in_use").status(409).with(json!({ "n": n })));
        }
        s.run("DELETE FROM roles WHERE id=?", p![old.i("id")])?;
        s.audit(Some(r.me()?.id), "role.delete", old.s("name")).map(ok)
    }),
    // ---- sources and labels ----
    route("POST", "/api/sources", may("lists"), |a, r| {
        let b = obj(&r.body)?;
        let id = a.db().insert("INSERT INTO sources (name,is_referral,sort) VALUES (?,?,50)", p![required(b, "name", 30)?, b.truthy("is_referral")])?;
        Ok(json!({ "id": id }).into())
    }),
    route("PATCH", "/api/sources/:id", may("lists"), |a, r| {
        let (b, db) = (obj(&r.body)?, a.db());
        let s = db.get("SELECT * FROM sources WHERE id=?", p![r.id()?])?.ok_or_else(not_found)?;
        let b = merged(&s, b);
        let name = required(&b, "name", 30)?;
        // A renamed built-in source loses its code, so the interface stops translating it.
        let code = s.opt("code").filter(|_| name == s.s("name"));
        db.run("UPDATE sources SET name=?,code=?,active=? WHERE id=?", p![name, code, b.truthy("active"), s.i("id")])?;
        Ok(ok(()))
    }),
    route("DELETE", "/api/sources/:id", may("lists"), |a, r| {
        let (id, db) = (r.id()?, a.db());
        // Deleted clients count too, because they can be restored.
        let n = db.number("SELECT COUNT(*) FROM customers WHERE source_id=?", p![id])?;
        if n > 0 {
            return Err(fail("source_in_use").status(409).with(json!({ "n": n })));
        }
        if db.run("DELETE FROM sources WHERE id=? AND is_referral=0 AND is_partner=0", p![id])? == 0 { Err(not_found()) } else { Ok(ok(())) }
    }),
    route("POST", "/api/labels", may("lists"), |a, r| {
        let b = obj(&r.body)?;
        let id = a.db().insert("INSERT INTO labels (kind,name,color) VALUES (?,?,?)", p![one_of(b.at("kind"), &["category", "tag"], "kind")?, required(b, "name", 20)?, one_of(b.at("color"), &COLORS, "color")?])?;
        Ok(json!({ "id": id }).into())
    }),
    route("PATCH", "/api/labels/:id", may("lists"), |a, r| {
        let b = obj(&r.body)?;
        let n = a.db().run("UPDATE labels SET name=?,color=? WHERE id=?", p![required(b, "name", 20)?, one_of(b.at("color"), &COLORS, "color")?, r.id()?])?;
        if n == 0 { Err(not_found()) } else { Ok(ok(())) }
    }),
    route("DELETE", "/api/labels/:id", may("lists"), |a, r| {
        a.db().run("DELETE FROM labels WHERE id=?", p![r.id()?])?;
        Ok(ok(()))
    }),
    route("POST", "/api/stages", may("lists"), |a, r| {
        let b = obj(&r.body)?;
        let code = format!("s_{}", hex(&random::<4>()));
        let id = a.db().insert("INSERT INTO stages (code,name,color,sort) VALUES (?,?,?,50)",
            p![&code, required(b, "name", 20)?, one_of(b.at("color"), &COLORS, "color")?])?;
        Ok(json!({ "id": id, "code": code }).into())
    }),
    route("PATCH", "/api/stages/:id", may("lists"), |a, r| {
        let (b, db) = (obj(&r.body)?, a.db());
        let old = db.get("SELECT * FROM stages WHERE id=?", p![r.id()?])?.ok_or_else(not_found)?;
        let b = merged(&old, b);
        let name = required(&b, "name", 20)?;
        let color = one_of(b.at("color"), &COLORS, "color")?;
        let translated = old.truthy("translated") && name == old.s("name");
        // Core stages stay active because new clients, orders and weddings rely on them.
        let active = ["new", "won", "lost"].contains(&old.s("code")) || b.truthy("active");
        db.run("UPDATE stages SET name=?,color=?,translated=?,active=? WHERE id=?", p![name, color, translated, active, old.i("id")])?;
        Ok(ok(()))
    }),
    route("DELETE", "/api/stages/:id", may("lists"), |a, r| {
        let (id, db) = (r.id()?, a.db());
        let old = db.get("SELECT * FROM stages WHERE id=? AND builtin=0", p![id])?.ok_or_else(not_found)?;
        let n = db.number("SELECT COUNT(*) FROM customers WHERE stage=?", p![old.s("code")])?;
        if n > 0 {
            return Err(fail("stage_in_use").status(409).with(json!({ "n": n })));
        }
        db.run("DELETE FROM stages WHERE id=?", p![id])?;
        Ok(ok(()))
    }),
    // ---- partner shops ----
    route("POST", "/api/partners", may("partners"), |a, r| Ok(partners::save(&a.db(), r.me()?, None, &r.body)?.into())),
    route("PATCH", "/api/partners/:id", may("partners"), |a, r| Ok(partners::save(&a.db(), r.me()?, Some(r.id()?), &r.body)?.into())),
    route("DELETE", "/api/partners/:id", may("partners"), |a, r| partners::remove(&a.db(), r.id()?).map(ok)),
    route("POST", "/api/partners/:id/staff", may("partners"), |a, r| Ok(partners::add_staff(&a.db(), r.id()?, &r.body)?.into())),
    route("PATCH", "/api/partner-staff/:id", may("partners"), |a, r| partners::save_staff(&a.db(), r.id()?, &r.body).map(ok)),
    route("DELETE", "/api/partner-staff/:id", may("partners"), |a, r| partners::remove_staff(&a.db(), r.id()?).map(ok)),
    route("GET", "/api/partners/report", may("partners"), |a, r| Ok(partners::report(&a.db(), r.me()?, &r.query)?.into())),
    route("GET", "/api/commissions", may("partners"), |a, r| Ok(json!(partners::commissions(&a.db(), &r.query)?).into())),
    route("GET", "/api/commissions/export", may("partners"), |a, r| {
        let s = a.db();
        s.audit(Some(r.me()?.id), "commission.export", r.query.s("month"))?;
        Ok(file(&format!("veilora-commissions-{}.xlsx", today()), XLSX, excel::commission_file(&s, &r.query)?))
    }),
    route("POST", "/api/commissions/pay", may("partners"), |a, r| partners::pay(&a.db(), r.me()?, &r.body).map(ok)),
    route("PATCH", "/api/commissions/:id", may("partners"), |a, r| partners::edit(&a.db(), r.me()?, r.id()?, &r.body).map(ok)),
    // ---- fittings ----
    route("GET", "/api/fittings", may("fittings.view"), |a, r| Ok(fittings::list(&a.db(), r.me()?, &r.query)?.into())),
    route("GET", "/api/fittings/mine", may("fittings.view"), |a, r| Ok(fittings::agenda(&a.db(), r.me()?)?.into())),
    route("GET", "/api/fittings/before", may("fittings.edit"), |a, r| Ok(fittings::before(&a.db(), &r.query)?.into())),
    route("POST", "/api/fittings", may("fittings.edit"), |a, r| Ok(fittings::save(&a.db(), r.me()?, None, &r.body)?.into())),
    route("GET", "/api/fittings/:id", may("fittings.view"), |a, r| Ok(fittings::detail(&a.db(), r.me()?, r.id()?)?.into())),
    route("PATCH", "/api/fittings/:id/sizes", may("fittings.body"), |a, r| fittings::set_sizes(&a.db(), r.me()?, r.id()?, &r.body).map(ok)),
    route("POST", "/api/fittings/:id/photos", may("fittings.photos"), |a, r| photos::add(&a.db(), r.me()?, r.id()?, &r.body).map(ok)),
    route("GET", "/api/fittings/photos/:id", may("fittings.photos"), |a, r| {
        let (mime, path) = photos::path(&a.db(), r.me()?, r.id()?, r.query.s("size") == "full")?;
        let mut reply = Reply::new(&mime, vec![]);
        reply.content = Content::File(path);
        Ok(reply)
    }),
    route("DELETE", "/api/fittings/photos/:id", may("fittings.photos"), |a, r| photos::remove(&a.db(), r.me()?, r.id()?).map(ok)),
    route("PATCH", "/api/fittings/:id", may("fittings.edit"), |a, r| Ok(fittings::save(&a.db(), r.me()?, Some(r.id()?), &r.body)?.into())),
    route("DELETE", "/api/fittings/:id", may("fittings.delete"), |a, r| fittings::remove(&a.db(), r.me()?, r.id()?).map(ok)),
    route("POST", "/api/fittings/:id/seen", may("fittings.view"), |a, r| fittings::see(&a.db(), r.me()?, r.id()?).map(ok)),
    route("POST", "/api/fittings/import", may("fittings.turns"), |a, r| {
        let lines = excel::read_fittings(sent_file(r)?)?;
        Ok(fittings::import(&a.db(), r.me()?, &lines, r.query.s("go").is_empty())?.into())
    }),
    route("GET", "/api/fittings/export", may("fittings.all"), |a, r| {
        let (s, u, month) = (a.db(), r.me()?, period(&r.query, "month")?);
        s.audit(Some(u.id), "fitting.export", &month)?;
        Ok(file(&format!("veilora-fittings-{}.xlsx", if month.is_empty() { today() } else { month.clone() }), XLSX, excel::fitting_file(fittings::export_rows(&s, u, &month)?)?))
    }),
    route("GET", "/api/turns", may("fittings.view"), |a, r| {
        let date = date_of(&r.query, "date")?.unwrap_or_else(today);
        let time = fittings::read_time(&text(&r.query, "time", 20)?).unwrap_or_default();
        let s = a.db();
        Ok(json!({ "turns": fittings::queue(&s, &date, &time, id_of(&r.query, "except")?.unwrap_or(0))?, "people": fittings::people(&s)? }).into())
    }),
    route("PUT", "/api/turns", may("fittings.turns"), |a, r| fittings::set_turns(&a.db(), r.me()?, &r.body).map(ok)),
    route("PUT", "/api/turns/off", may("fittings.turns"), |a, r| fittings::set_off(&a.db(), &r.body).map(ok)),
    // ---- customers ----
    route("GET", "/api/home", may("customers.view"), |a, r| {
        let (s, u) = (a.db(), r.me()?);
        let mut h = customers::home(&s, u)?;
        h.insert("tasks".into(), json!(orders::tasks(&s, u)?));
        Ok(json!(h).into())
    }),
    route("GET", "/api/calendar", Need::Any("customers.view", "fittings.view"), |a, r| {
        let (s, u) = (a.db(), r.me()?);
        let (from, to) = (date_of(&r.query, "from")?, date_of(&r.query, "to")?);
        let (Some(from), Some(to)) = (from, to) else { return Err(fail("invalid_input")) };
        if add_days(&from, 62) < to {
            return Err(fail("invalid_input"));
        }
        let mut events = vec![];
        if u.may("fittings.view") {
            events.extend(fittings::calendar(&s, u, &from, &to)?);
        }
        if u.may("customers.view") {
            events.extend(orders::calendar(&s, u, &from, &to)?);
            events.extend(customers::calendar(&s, u, &from, &to)?);
        }
        Ok(json!({ "today": today(), "events": events }).into())
    }),
    route("GET", "/api/board", may("board"), |a, r| Ok(reports::board(&a.db(), r.me()?, &r.query)?.into())),
    route("GET", "/api/graph", may("customers.view"), |a, r| Ok(customers::graph(&a.db(), r.me()?, id_of(&r.query, "focus")?)?.into())),
    route("GET", "/api/customers", may("customers.view"), |a, r| Ok(customers::list(&a.db(), r.me()?, &r.query)?.into())),
    route("GET", "/api/customers/ids", may("customers.view"), |a, r| Ok(customers::ids(&a.db(), r.me()?, &r.query)?.into())),
    route("GET", "/api/customers/export", may("export"), |a, r| {
        let (s, u) = (a.db(), r.me()?);
        let m = period(&r.query, "month")?;
        s.audit(Some(u.id), "export", &m)?;
        Ok(file(&format!("veilora-customers-{}.xlsx", if m.is_empty() { today() } else { m }), XLSX, excel::customer_file(&s, customers::export_filtered(&s, u, &r.query)?)?))
    }),
    route("POST", "/api/customers/print", may("customers.view"), |a, r| Ok(customers::printout(&a.db(), r.me()?, &r.body)?.into())),
    route("GET", "/api/customers/lookup", may("customers.view"), |a, r| Ok(customers::lookup(&a.db(), r.me()?, &r.query)?.into())),
    route("POST", "/api/customers", may("customers.edit"), |a, r| Ok(customers::create(&a.db(), r.me()?, &r.body)?.into())),
    route("POST", "/api/customers/similar", may("customers.edit"), |a, r| Ok(customers::similar(&a.db(), r.me()?, &r.body)?.into())),
    route("POST", "/api/customers/:id/merge", may("customers.merge"), |a, r| Ok(merge::merge(&a.db(), r.me()?, r.id()?, &r.body)?.into())),
    route("GET", "/api/duplicates", may("customers.merge"), |a, _| Ok(merge::pairs(&a.db())?.into())),
    route("POST", "/api/duplicates/dismiss", may("customers.merge"), |a, r| merge::dismiss(&a.db(), &r.body).map(ok)),
    route("GET", "/api/customers/:id", may("customers.view"), |a, r| {
        let s = a.db();
        Ok(json!(merged(&customers::detail(&s, r.me()?, r.id()?)?, &orders::for_customer(&s, r.me()?, r.id()?)?)).into())
    }),
    route("PATCH", "/api/customers/:id", may("customers.edit"), |a, r| Ok(customers::update(&a.db(), r.me()?, r.id()?, &r.body)?.into())),
    route("DELETE", "/api/customers/:id", may("customers.delete"), |a, r| customers::remove(&a.db(), r.me()?, r.id()?, true).map(ok)),
    route("POST", "/api/customers/:id/restore", may("customers.delete"), |a, r| customers::remove(&a.db(), r.me()?, r.id()?, false).map(ok)),
    route("POST", "/api/customers/:id/reveal", may("customers.phone"), |a, r| Ok(customers::reveal(&a.db(), r.me()?, r.id()?)?.into())),
    route("POST", "/api/customers/:id/relations", may("customers.edit"), |a, r| customers::relate(&a.db(), r.me()?, r.id()?, &r.body).map(ok)),
    route("DELETE", "/api/relations/:id", may("customers.edit"), |a, r| customers::unrelate(&a.db(), r.me()?, r.id()?).map(ok)),
    // ---- products ----
    route("GET", "/api/products", may("products.view"), |a, r| Ok(goods::list(&a.db(), r.me()?, &r.query)?.into())),
    route("POST", "/api/products", may("products.edit"), |a, r| Ok(goods::create(&a.db(), r.me()?, &r.body)?.into())),
    route("GET", "/api/products/:id", may("products.view"), |a, r| Ok(goods::detail(&a.db(), r.me()?, r.id()?)?.into())),
    route("PATCH", "/api/products/:id", may("products.edit"), |a, r| Ok(goods::update(&a.db(), r.me()?, r.id()?, &r.body)?.into())),
    route("POST", "/api/products/:id/stock", may("products.edit"), |a, r| goods::adjust(&a.db(), r.me()?, r.id()?, &r.body).map(ok)),
    route("POST", "/api/products/:id/photos", may("products.edit"), |a, r| goods::add_photo(&a.db(), r.id()?, &r.body).map(ok)),
    route("POST", "/api/photos/:id/cover", may("products.edit"), |a, r| goods::cover_photo(&a.db(), r.id()?).map(ok)),
    route("DELETE", "/api/photos/:id", may("products.edit"), |a, r| goods::remove_photo(&a.db(), r.id()?).map(ok)),
    route("GET", "/api/photos/:id", may("products.view"), |a, r| {
        let col = if r.query.s("size") == "full" { "full" } else { "thumb" };
        let (mime, data) = a.db().blob(&format!("SELECT mime,{col} FROM photos WHERE id=?"), p![r.id()?])?.ok_or_else(not_found)?;
        Ok(Reply::new(&mime, data).header("Cache-Control", "private, max-age=86400".into()))
    }),
    // ---- orders ----
    route("GET", "/api/orders", may("orders.view"), |a, r| Ok(orders::list(&a.db(), r.me()?, &r.query)?.into())),
    route("POST", "/api/orders", may("orders.edit"), |a, r| Ok(orders::create(&a.db(), r.me()?, &r.body)?.into())),
    route("GET", "/api/orders/:id", may("orders.view"), |a, r| Ok(orders::detail(&a.db(), r.me()?, r.id()?)?.into())),
    route("PATCH", "/api/orders/:id", may("orders.edit"), |a, r| Ok(orders::update(&a.db(), r.me()?, r.id()?, &r.body)?.into())),
    route("POST", "/api/orders/:id/handover", may("orders.edit"), |a, r| Ok(orders::handover(&a.db(), r.me()?, r.id()?, &r.body)?.into())),
    route("POST", "/api/orders/:id/extend", may("orders.edit"), |a, r| Ok(orders::extend(&a.db(), r.me()?, r.id()?, &r.body)?.into())),
    route("POST", "/api/orders/:id/return", may("orders.edit"), |a, r| Ok(orders::take_back(&a.db(), r.me()?, r.id()?, &r.body)?.into())),
    route("POST", "/api/orders/:id/payments", may("orders.edit"), |a, r| Ok(orders::pay(&a.db(), r.me()?, r.id()?, &r.body)?.into())),
    route("POST", "/api/orders/:id/charges", may("orders.edit"), |a, r| Ok(orders::charge(&a.db(), r.me()?, r.id()?, &r.body)?.into())),
    route("POST", "/api/orders/:id/cancel", may("orders.edit"), |a, r| Ok(orders::cancel(&a.db(), r.me()?, r.id()?, &r.body)?.into())),
    route("POST", "/api/orders/:id/items/:item/refund", may("orders.refund"), |a, r| Ok(orders::refund_item(&a.db(), r.me()?, r.id()?, r.param("item").parse().unwrap_or(0))?.into())),
    route("POST", "/api/payments/:id/void", may("orders.refund"), |a, r| Ok(orders::void_entry(&a.db(), r.me()?, "payments", r.id()?)?.into())),
    route("POST", "/api/charges/:id/void", may("orders.refund"), |a, r| Ok(orders::void_entry(&a.db(), r.me()?, "charges", r.id()?)?.into())),
    route("POST", "/api/appointments", may("customers.edit"), |a, r| orders::appoint(&a.db(), r.me()?, &r.body, None).map(ok)),
    route("PATCH", "/api/appointments/:id", may("customers.edit"), |a, r| orders::appoint(&a.db(), r.me()?, &r.body, Some(r.id()?)).map(ok)),
    route("GET", "/api/rewards", may("rewards"), |a, r| Ok(orders::rewards(&a.db(), &r.query)?.into())),
    route("POST", "/api/rewards/:id/pay", may("rewards"), |a, r| orders::pay_reward(&a.db(), r.me()?, r.id()?).map(ok)),
    route("GET", "/api/rental", may("orders.view"), |a, _| Ok(json!(goods::rules(&a.db())?).into())),
    route("PUT", "/api/rental", OWNER, |a, r| orders::set_rules(&a.db(), &r.body).map(ok)),
    // ---- import and export ----
    route("GET", "/api/import/template", may("import"), |_, _| Ok(file("veilora-template.xlsx", XLSX, excel::template()?))),
    route("POST", "/api/import/read", may("import"), |_, r| Ok(excel::read_sheet(sent_file(r)?)?.into())),
    route("POST", "/api/import/run", may("import"), |a, r| Ok(excel::import_rows(&a.db(), r.me()?, &r.body)?.into())),
    route("GET", "/api/export", may("export"), |a, r| {
        let (s, u) = (a.db(), r.me()?);
        s.audit(Some(u.id), "export", "")?;
        Ok(file(&format!("veilora-customers-{}.xlsx", today()), XLSX, excel::workbook(&s, u.may("fittings.all") && u.may("fittings.phone"))?))
    }),
    // ---- branding ----
    route("PUT", "/api/branding", OWNER, |a, r| {
        let b = obj(&r.body)?;
        let color = required(b, "color", 7)?;
        if color.len() != 7 || !color.starts_with('#') || !color[1..].bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(field("invalid_field", "color"));
        }
        a.db().set_setting("branding", &json!({ "name": required(b, "name", 30)?, "color": color })).map(ok)
    }),
    route("PUT", "/api/branding/logo", OWNER, |a, r| {
        let data = sent_file(r)?;
        let mime = image_type(data).ok_or_else(|| fail("bad_image"))?;
        if data.len() > 2 * MB {
            return Err(fail("file_too_large").status(413));
        }
        a.db().run("INSERT INTO assets VALUES ('logo',?,?,?) ON CONFLICT(key) DO UPDATE SET mime=excluded.mime,data=excluded.data,updated_at=excluded.updated_at", p![mime, data.to_vec(), now()])?;
        Ok(ok(()))
    }),
    route("DELETE", "/api/branding/logo", OWNER, |a, _| {
        a.db().run("DELETE FROM assets WHERE key='logo'", p![])?;
        Ok(ok(()))
    }),
    route("GET", "/api/branding/logo", OPEN, |a, _| {
        let (mime, data) = a.db().blob("SELECT mime,data FROM assets WHERE key='logo'", p![])?.ok_or_else(not_found)?;
        Ok(Reply::new(&mime, data))
    }),
    route("GET", "/manifest.webmanifest", OPEN, |a, _| {
        let b = branding(&a.db())?;
        let src = if b.s("logo").is_empty() { "/icon.svg".to_string() } else { format!("/api/branding/logo?v={}", b.s("logo").replace(':', "%3A")) };
        let m = json!({ "name": b.s("name"), "short_name": b.s("name"), "start_url": "/", "display": "standalone", "theme_color": b.s("color"), "background_color": "#f8f8f8", "icons": [{ "src": src, "sizes": "any" }] });
        Ok(Reply::new("application/manifest+json", m.to_string().into_bytes()))
    }),
    // ---- languages ----
    route("GET", "/api/languages/:code", OPEN, |a, r| {
        let mut l = a.db().get("SELECT code,name,messages FROM languages WHERE code=?", p![r.param("code")])?.ok_or_else(not_found)?;
        let messages = serde_json::from_str(l.s("messages"))?;
        l.insert("messages".into(), messages);
        Ok(json!(l).into())
    }),
    route("POST", "/api/languages", OWNER, |a, r| {
        let b = obj(&r.body)?;
        if b.s("format") != "veilora-language" {
            return Err(fail("bad_language"));
        }
        let code = required(b, "code", 20)?;
        let part = |(i, p): (usize, &str)| p.bytes().all(|c| c.is_ascii_alphanumeric()) && if i == 0 { (2..=3).contains(&p.len()) && p.bytes().all(|c| c.is_ascii_alphabetic()) } else { (2..=8).contains(&p.len()) };
        if !code.split('-').enumerate().all(part) {
            return Err(field("invalid_field", "code"));
        }
        let m = obj(b.at("messages"))?;
        if m.is_empty() || m.len() > 5000 || m.iter().any(|(k, v)| len16(k) > 100 || v.as_str().is_none_or(|v| len16(v) > 5000)) {
            return Err(fail("bad_language"));
        }
        a.db().run("INSERT INTO languages VALUES (?,?,?,?) ON CONFLICT(code) DO UPDATE SET name=excluded.name,messages=excluded.messages,updated_at=excluded.updated_at",
            p![code, required(b, "name", 40)?, json!(m).to_string(), now()])?;
        Ok(ok(()))
    }),
    route("DELETE", "/api/languages/:code", OWNER, |a, r| {
        a.db().run("DELETE FROM languages WHERE code=?", p![r.param("code")])?;
        Ok(ok(()))
    }),
    // ---- system ----
    route("GET", "/api/settings", OWNER, |a, _| Ok(json!({ "mask_phone": a.db().setting("mask_phone")? == true }).into())),
    route("PUT", "/api/settings", OWNER, |a, r| a.db().set_setting("mask_phone", &obj(&r.body)?.is_true("mask_phone").into()).map(ok)),
    route("GET", "/api/lan", SIGNED_IN, |a, _| {
        let lan: Vec<String> = lan_addresses().iter().map(|ip| format!("http://{ip}:{}", a.port)).collect();
        Ok(json!({ "lan": lan, "remote": a.remote.url() }).into())
    }),
    route("GET", "/api/remote", OWNER, |a, _| Ok(a.remote.info().into())),
    route("PUT", "/api/remote", OWNER, |a, r| {
        a.remote.configure(&r.body)?;
        a.db().audit(Some(r.me()?.id), if a.remote.enabled() { "remote.on" } else { "remote.off" }, "")?;
        Ok(a.remote.info().into())
    }),
    route("GET", "/api/update", OWNER, |a, _| Ok(a.updates.info(&a.db())?.into())),
    route("PUT", "/api/update", OWNER, |a, r| {
        let s = a.db();
        s.set_setting("update_check", &obj(&r.body)?.is_true("auto").into())?;
        Ok(a.updates.info(&s)?.into())
    }),
    route("POST", "/api/update/check", OWNER, |a, _| {
        check_updates(a)?;
        Ok(a.updates.info(&a.db())?.into())
    }),
    route("POST", "/api/update/skip", OWNER, |a, r| {
        let s = a.db();
        s.set_setting("update_skipped", &required(obj(&r.body)?, "version", 20)?.into())?;
        Ok(a.updates.info(&s)?.into())
    }),
    route("POST", "/api/update/install", OWNER, |a, r| {
        a.updates.install()?;
        let s = a.db();
        s.audit(Some(r.me()?.id), "update.install", &a.updates.found().unwrap_or_default())?;
        Ok(a.updates.info(&s)?.into())
    }),
    route("POST", "/api/update/installer", OWNER, |a, r| {
        a.updates.download_installer()?;
        let s = a.db();
        s.audit(Some(r.me()?.id), "update.install", &a.updates.found().unwrap_or_default())?;
        Ok(a.updates.info(&s)?.into())
    }),
    route("GET", "/api/audit", OWNER, |a, _| {
        Ok(json!(a.db().all("SELECT a.id,a.action,a.target,a.created_at,u.name AS user_name FROM audit a LEFT JOIN users u ON u.id=a.user_id ORDER BY a.id DESC LIMIT 200", p![])?).into())
    }),
    // ---- backups ----
    route("GET", "/api/backups", OWNER, |a, _| {
        let s = a.db();
        Ok(json!({ "config": backup::config(&s)?, "status": backup::status(&s)?, "files": backup::list(&s)?, "photos": a.copier.status(&s)? }).into())
    }),
    route("PUT", "/api/backups/config", OWNER, |a, r| {
        let s = a.db();
        backup::set_config(&s, &r.body)?;
        a.copier.start(&s).map(ok)
    }),
    route("POST", "/api/backups", OWNER, |a, _| {
        let s = a.backup_now()?;
        if s["ok"] == true { Ok(s.into()) } else { Err(AppError { cause: s["error"].to_string(), ..fail("backup_failed").status(500) }) }
    }),
    route("GET", "/api/backups/:name", OWNER, |a, r| {
        let (s, name) = (a.db(), r.param("name"));
        let path = backup::path(&s, name)?;
        s.audit(Some(r.me()?.id), "backup.download", name)?;
        let mut reply = file(name, if name.ends_with(".xlsx") { XLSX } else { "application/octet-stream" }, vec![]);
        reply.content = Content::File(path);
        Ok(reply)
    }),
    route("POST", "/api/backups/:name/restore", OWNER, |a, r| {
        let (mut s, name) = (a.db(), r.param("name"));
        if !name.ends_with(".db") {
            return Err(fail("bad_backup"));
        }
        let path = backup::path(&s, name)?;
        backup::restore(&mut s, &path, &r.me()?.name)?;
        a.copier.start(&s).map(ok)
    }),
    Route { limit: 300 * MB, ..route("POST", "/api/backups/upload", OWNER, |a, r| {
        let mut s = a.db();
        let tmp = s.dir.join("upload.tmp");
        let done = std::fs::write(&tmp, sent_file(r)?).map_err(AppError::from).and_then(|_| backup::restore(&mut s, &tmp, &r.me()?.name));
        let _ = std::fs::remove_file(&tmp);
        done?;
        a.copier.start(&s).map(ok)
    }) },
];

fn sent_file(r: &Request) -> Res<&[u8]> {
    if r.file.is_empty() { Err(fail("bad_file")) } else { Ok(&r.file) }
}
fn has_users(s: &Store) -> Res<bool> {
    s.exists("SELECT 1 FROM users LIMIT 1", p![])
}
fn branding(s: &Store) -> Res<Row> {
    let mut b = s.settings("branding", json!({ "name": "Veilora", "color": "#c2c0bc" }))?;
    let logo = s.get("SELECT updated_at FROM assets WHERE key='logo'", p![])?.map_or(Value::Null, |a| a.at("updated_at").clone());
    b.insert("logo".into(), logo);
    Ok(b)
}
fn session_cookie(r: &Request, token: &str) -> String {
    let secure = if r.from.tunnel { " Secure;" } else { "" };
    format!("{COOKIE}={token}; Max-Age={}; Path=/; HttpOnly;{secure} SameSite=Strict", SESSION_DAYS * 86400)
}

fn boot(a: &App, r: &Request) -> Res<Reply> {
    let s = a.db();
    let mut b = json!({
        "version": VERSION, "branding": branding(&s)?, "user": r.user.as_ref().map(auth::User::json), "needs_setup": !has_users(&s)?, "can_setup": r.from.here,
        "languages": s.all("SELECT code,name,updated_at FROM languages ORDER BY code", p![])?,
    });
    if let Some(u) = &r.user {
        b["toured"] = s.toured()?.contains(&u.id).into();
        b["sources"] = json!(s.all("SELECT * FROM sources ORDER BY sort,id", p![])?);
        b["labels"] = json!(s.all("SELECT * FROM labels ORDER BY kind,id", p![])?);
        b["stages"] = json!(customers::stages(&s)?);
        b["partners"] = if u.may("customers.view") { partners::all(&s, u)? } else { json!([]) };
        b["users"] = if u.own_only() { json!([]) } else { json!(s.all("SELECT id,name FROM users WHERE active=1 ORDER BY name", p![])?) };
        // When each picture was last changed.
        b["avatars"] = json!(s.all("SELECT user_id,updated_at FROM avatars", p![])?.iter().map(|x| (x.i("user_id").to_string(), x.at("updated_at").clone())).collect::<Row>());
        if let Some(v) = a.updates.news(&s)?.filter(|_| u.owner) {
            b["update"] = v.into();
        }
    }
    Ok(b.into())
}
/// The page cuts and shrinks a picture before it is sent, so anything large did not come from there.
fn set_avatar(s: &Store, user: i64, r: &Request) -> Res<Reply> {
    let data = sent_file(r)?;
    let mime = image_type(data).ok_or_else(|| fail("bad_image"))?;
    if data.len() > 200_000 {
        return Err(fail("file_too_large").status(413));
    }
    if !s.exists("SELECT 1 FROM users WHERE id=?", p![user])? {
        return Err(not_found());
    }
    s.run("INSERT INTO avatars VALUES (?,?,?,?) ON CONFLICT(user_id) DO UPDATE SET mime=excluded.mime,data=excluded.data,updated_at=excluded.updated_at", p![user, mime, data.to_vec(), now()]).map(|_| ok(()))
}
fn drop_avatar(s: &Store, user: i64) -> Res<Reply> {
    s.run("DELETE FROM avatars WHERE user_id=?", p![user]).map(|_| ok(()))
}
/// Only from the host computer, so nobody else on the Wi-Fi can claim a fresh installation.
fn setup(a: &App, r: &Request) -> Res<Reply> {
    if !r.from.here {
        return Err(fail("setup_local_only").status(403));
    }
    let b = obj(&r.body)?;
    let (username, name) = (required(b, "username", 40)?, required(b, "name", 40)?);
    let hash = hash_password(check_password(b.at("password"))?);
    let s = a.db();
    if has_users(&s)? {
        return Err(fail("forbidden").status(403));
    }
    let id = s.insert("INSERT INTO users (username,name,role_id,password_hash,created_at) VALUES (?,?,(SELECT id FROM roles WHERE code='owner'),?,?)", p![username, name, hash, now()])?;
    let token = auth::create_session(&s, id)?;
    Ok(ok(()).header("Set-Cookie", session_cookie(r, &token)))
}
fn login(a: &App, r: &Request) -> Res<Reply> {
    let b = obj(&r.body)?;
    let password: String = b.s("password").chars().take(200).collect();
    let (token, user) = a.auth.login(|| a.db(), &required(b, "username", 40)?, &password, &r.from.ip, r.from.tunnel)?;
    a.db().audit(Some(user.id), "login", &r.from.ip)?;
    Ok(ok(()).header("Set-Cookie", session_cookie(r, &token)))
}
fn change_password(a: &App, r: &Request) -> Res<Reply> {
    let (u, b) = (r.me()?, obj(&r.body)?);
    let row = a.db().get("SELECT password_hash FROM users WHERE id=?", p![u.id])?.ok_or_else(not_found)?;
    if !verify_password(&b.s("current").chars().take(200).collect::<String>(), row.s("password_hash")) {
        return Err(fail("wrong_password"));
    }
    let hash = hash_password(check_password(b.at("password"))?);
    let s = a.db();
    s.run("UPDATE users SET password_hash=? WHERE id=?", p![hash, u.id])?;
    auth::kick(&s, u.id, &r.token).map(ok)
}
/// A position that can be changed: any but the owner's.
fn role(s: &Store, id: i64) -> Res<Row> {
    let r = s.get("SELECT * FROM roles WHERE id=?", p![id])?.ok_or_else(not_found)?;
    if r.s("code") == "owner" { Err(fail("forbidden").status(403)) } else { Ok(r) }
}
/// The position chosen for an account.
fn role_of(s: &Store, b: &Row) -> Res<i64> {
    let id = id_of(b, "role_id")?.ok_or_else(|| field("required_field", "role"))?;
    if s.exists("SELECT 1 FROM roles WHERE id=?", p![id])? { Ok(id) } else { Err(field("invalid_field", "role")) }
}
fn save_role(a: &App, r: &Request, id: Option<i64>) -> Res<Reply> {
    let (b, s) = (obj(&r.body)?, a.db());
    let old = id.map(|id| role(&s, id)).transpose()?;
    let name = required(b, "name", 20)?;
    let bad = || field("invalid_field", "perms");
    let chosen = b.at("perms").as_array().ok_or_else(bad)?.iter().map(|v| v.as_str().filter(|k| PERMS.iter().any(|p| p.0 == *k)).ok_or_else(bad)).collect::<Res<Vec<_>>>()?;
    let perms = json!(auth::complete(&chosen)).to_string();
    let id = match &old {
        Some(o) => {
            // Like a renamed source: without its code the interface stops translating it.
            let code = o.opt("code").filter(|_| name == o.s("name"));
            s.run("UPDATE roles SET name=?,code=?,perms=? WHERE id=?", p![&name, code, perms, o.i("id")])?;
            o.i("id")
        }
        None => s.insert("INSERT INTO roles (name,perms) VALUES (?,?)", p![&name, perms])?,
    };
    s.audit(Some(r.me()?.id), if old.is_some() { "role.update" } else { "role.create" }, &name)?;
    Ok(json!({ "id": id }).into())
}
fn create_user(a: &App, r: &Request) -> Res<Reply> {
    let b = obj(&r.body)?;
    let (username, name) = (required(b, "username", 40)?, required(b, "name", 40)?);
    let hash = hash_password(check_password(b.at("password"))?);
    let s = a.db();
    s.run("INSERT INTO users (username,name,role_id,password_hash,created_at) VALUES (?,?,?,?,?)", p![&username, name, role_of(&s, b)?, hash, now()])?;
    s.audit(Some(r.me()?.id), "user.create", &username).map(ok)
}
fn update_user(a: &App, r: &Request) -> Res<Reply> {
    let b = obj(&r.body)?;
    let hash = if b.truthy("password") { Some(hash_password(check_password(b.at("password"))?)) } else { None };
    let s = a.db();
    s.tx(|| {
        let t = s.get("SELECT * FROM users WHERE id=?", p![r.id()?])?.ok_or_else(not_found)?;
        let b = merged(&t, b);
        let active = b.truthy("active");
        s.run("UPDATE users SET name=?,role_id=?,active=?,password_hash=? WHERE id=?",
            p![required(&b, "name", 40)?, role_of(&s, &b)?, active, hash.as_deref().unwrap_or(t.s("password_hash")), t.i("id")])?;
        if s.number(backup::OWNERS, p![])? == 0 {
            return Err(fail("last_owner"));
        }
        if hash.is_some() || !active {
            auth::kick(&s, t.i("id"), &r.token)?;
        }
        s.audit(Some(r.me()?.id), "user.update", t.s("username"))
    }).map(ok)
}
fn check_updates(a: &App) -> Res<()> {
    // The database is not held while waiting for the network.
    a.updates.check()?;
    a.db().set_setting("update_checked", &now().into())
}

pub fn lan_addresses() -> Vec<String> {
    let own = ["vethernet", "virtual", "vmware", "vbox", "docker", "wsl", "tailscale", "zerotier", "utun", "tun", "tap", "bridge"];
    let mut all: Vec<(bool, String)> = if_addrs::get_if_addrs().unwrap_or_default().iter().filter_map(|i| match i.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_link_local() => {
            let name = i.name.to_lowercase();
            Some((own.iter().any(|v| name.contains(v)), ip.to_string()))
        }
        _ => None,
    }).collect();
    // Virtual adapters go last: phones cannot reach those addresses.
    all.sort_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}
