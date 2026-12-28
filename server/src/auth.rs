use std::collections::HashMap;
use std::sync::Mutex;

use base64::Engine;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::db::Store;
use crate::p;
use crate::util::*;

pub const SESSION_DAYS: i64 = 30;

/// Everything a position can be allowed to do, and what else that takes. The owner may do all of it, and is the
/// only one who gets to accounts, backups and system settings.
pub const PERMS: [(&str, &[&str]); 26] = [
    ("customers.view", &[]),
    ("customers.edit", &["customers.view"]),
    ("customers.all", &["customers.view"]),
    ("customers.phone", &["customers.view"]),
    ("customers.delete", &["customers.edit"]),
    ("customers.merge", &["customers.all", "customers.phone", "customers.delete"]),
    ("products.view", &[]),
    ("products.cost", &["products.view"]),
    // The form for products has the cost in it.
    ("products.edit", &["products.cost"]),
    ("orders.view", &["customers.view", "products.view"]),
    ("orders.edit", &["orders.view"]),
    ("orders.refund", &["orders.edit"]),
    ("board", &["orders.view"]),
    ("partners", &["customers.all"]),
    ("rewards", &["customers.all", "orders.view"]),
    ("fittings.view", &[]),
    ("fittings.edit", &["fittings.view"]),
    ("fittings.all", &["fittings.view"]),
    ("fittings.phone", &["fittings.view"]),
    ("fittings.body", &["fittings.view"]),
    ("fittings.photos", &["fittings.view"]),
    ("fittings.delete", &["fittings.edit"]),
    ("fittings.turns", &["fittings.all", "fittings.edit"]),
    ("lists", &[]),
    ("import", &["customers.all", "customers.edit"]),
    // The file holds everything there is.
    ("export", &["customers.phone", "products.cost", "partners", "rewards"]),
];
/// The chosen permissions together with all they take, in the order of the list.
pub fn complete(chosen: &[&str]) -> Vec<&'static str> {
    let mut on: Vec<&str> = chosen.to_vec();
    let mut i = 0;
    while i < on.len() {
        if let Some((_, needs)) = PERMS.iter().find(|p| p.0 == on[i]) {
            on.extend(needs.iter().filter(|n| !on.contains(n)).copied().collect::<Vec<_>>());
        }
        i += 1;
    }
    PERMS.iter().map(|p| p.0).filter(|k| on.contains(k)).collect()
}

/// What it takes to use an address.
#[derive(Clone, Copy)]
pub enum Need {
    /// Nothing: everyone on the network.
    Open,
    SignedIn,
    May(&'static str),
    /// Either of two.
    Any(&'static str, &'static str),
    Owner,
}

#[derive(Clone)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub name: String,
    pub owner: bool,
    role: Value,
    role_name: String,
    perms: Vec<String>,
}
const WHO: &str = "SELECT u.id,u.username,u.name,u.password_hash,r.code,r.name AS role_name,r.perms FROM users u LEFT JOIN roles r ON r.id=u.role_id";
impl User {
    fn from(r: &Row) -> Self {
        let owner = r.s("code") == "owner";
        let perms = if owner { PERMS.iter().map(|p| p.0.to_string()).collect() } else { serde_json::from_str(r.s("perms")).unwrap_or_default() };
        User { id: r.i("id"), username: r.s("username").into(), name: r.s("name").into(), owner, role: r.at("code").clone(), role_name: r.s("role_name").into(), perms }
    }
    pub fn may(&self, perm: &str) -> bool {
        debug_assert!(PERMS.iter().any(|p| p.0 == perm), "{perm}");
        self.perms.iter().any(|p| p == perm)
    }
    pub fn allowed(&self, need: Need) -> bool {
        match need {
            Need::Open | Need::SignedIn => true,
            Need::May(perm) => self.may(perm),
            Need::Any(a, b) => self.may(a) || self.may(b),
            Need::Owner => self.owner,
        }
    }
    /// Sees only the clients they are in charge of.
    pub fn own_only(&self) -> bool {
        !self.may("customers.all")
    }
    pub fn json(&self) -> Value {
        json!({ "id": self.id, "username": self.username, "name": self.name, "owner": self.owner, "role": self.role, "role_name": self.role_name, "perms": self.perms })
    }
}

fn sha(s: &str) -> String {
    hex(&Sha256::digest(s.as_bytes()))
}
fn derive(pw: &str, salt: &[u8]) -> [u8; 32] {
    let mut out = [0; 32];
    let cost = scrypt::Params::new(14, 8, 1).expect("fixed parameters");
    scrypt::scrypt(pw.as_bytes(), salt, &cost, &mut out).expect("fixed length");
    out
}
pub fn check_password(v: &Value) -> Res<&str> {
    v.as_str().filter(|s| (8..=200).contains(&len16(s))).ok_or_else(|| fail("weak_password"))
}
pub fn hash_password(pw: &str) -> String {
    let salt = random::<16>();
    format!("{}:{}", hex(&salt), hex(&derive(pw, &salt)))
}
pub fn verify_password(pw: &str, stored: &str) -> bool {
    let bytes = |s: &str| (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap_or(0)).collect::<Vec<_>>();
    let (salt, hash) = stored.split_once(':').unwrap_or(("", ""));
    let (a, b) = (derive(pw, &bytes(salt)), bytes(hash));
    // Compares every byte, so that the time taken says nothing about how much was right.
    a.len() == b.len() && a.iter().zip(&b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

struct Fails {
    n: u32,
    until: i64,
}
#[derive(Default)]
pub struct Auth {
    fails: Mutex<HashMap<String, Fails>>,
}

impl Auth {
    fn fails(&self) -> std::sync::MutexGuard<'_, HashMap<String, Fails>> {
        self.fails.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `store` is only held for moments, so that slow password checks do not make others wait.
    pub fn login<'a>(&self, store: impl Fn() -> std::sync::MutexGuard<'a, Store>, username: &str, password: &str, ip: &str, remote: bool) -> Res<(String, User)> {
        let name = username.to_lowercase();
        let (key, shared) = (format!("{ip}|{name}"), format!("remote|{name}"));
        self.attempt(&key, 5)?;
        // From the internet, guesses can come from many addresses, so they also share one limit per account.
        if remote {
            self.attempt(&shared, 30)?;
        }
        let u = store().get(&format!("{WHO} WHERE u.username=? AND u.active=1"), p![username])?;
        // Unknown names take just as long as known ones.
        let dummy = format!("{}:{}", "00".repeat(16), "00".repeat(32));
        let ok = verify_password(password, u.as_ref().map_or(&dummy, |u| u.s("password_hash")));
        let Some(u) = u.filter(|_| ok) else { return Err(fail("bad_login").status(401)) };
        let mut f = self.fails();
        f.remove(&key);
        f.remove(&shared);
        drop(f);
        let user = User::from(&u);
        Ok((create_session(&store(), user.id)?, user))
    }

    /// Counts before the slow hash runs, so parallel guesses cannot slip under the limit.
    fn attempt(&self, key: &str, max: u32) -> Res<()> {
        let t = chrono::Utc::now().timestamp_millis();
        let mut f = self.fails();
        if f.len() > 5000 {
            f.retain(|_, v| v.until >= t);
        }
        let live = f.get(key).filter(|f| f.until > t);
        if let Some(l) = live.filter(|l| l.n >= max) {
            return Err(fail("locked").status(429).with(json!({ "minutes": (l.until - t + 59999) / 60000 })));
        }
        let n = live.map_or(0, |l| l.n) + 1;
        f.insert(key.into(), Fails { n, until: t + 15 * 60000 });
        Ok(())
    }
}

pub fn create_session(store: &Store, user: i64) -> Res<String> {
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random::<32>());
    let exp = (chrono::Utc::now() + chrono::Duration::days(SESSION_DAYS)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    store.run("DELETE FROM sessions WHERE expires_at<?", p![now()])?;
    store.run("INSERT INTO sessions VALUES (?,?,?,?)", p![sha(&token), user, now(), exp])?;
    Ok(token)
}
pub fn user(store: &Store, token: &str) -> Res<Option<User>> {
    if token.is_empty() {
        return Ok(None);
    }
    let r = store.get(&format!("{WHO} JOIN sessions s ON s.user_id=u.id WHERE s.token_hash=? AND s.expires_at>? AND u.active=1"), p![sha(token), now()])?;
    Ok(r.as_ref().map(User::from))
}
pub fn logout(store: &Store, token: &str) -> Res<()> {
    store.run("DELETE FROM sessions WHERE token_hash=?", p![sha(token)])?;
    Ok(())
}
/// Signs a user out everywhere, except on the device that asked.
pub fn kick(store: &Store, user: i64, except: &str) -> Res<()> {
    store.run("DELETE FROM sessions WHERE user_id=? AND token_hash<>?", p![user, sha(except)])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permissions_bring_along_what_they_take() {
        assert_eq!(complete(&["orders.edit"]), ["customers.view", "products.view", "orders.view", "orders.edit"]);
        assert!(complete(&["export"]).contains(&"customers.view"));
        for (key, needs) in PERMS {
            assert!(needs.iter().all(|n| PERMS.iter().any(|p| p.0 == *n)), "{key}");
        }
        for r in crate::app::ROUTES {
            if let Need::May(perm) = r.need {
                assert!(PERMS.iter().any(|p| p.0 == perm), "{} {}", r.path, perm);
            }
        }
    }

    #[test]
    fn passwords_from_the_earlier_version_still_work() {
        // Made with Node's crypto.scrypt, which version 0.1 used.
        let old = include_str!("../data/old-password.txt").trim();
        assert!(verify_password("test-only-password", old));
        assert!(!verify_password("test-only-passwore", old));
        assert!(verify_password("密码密码密码密码", &hash_password("密码密码密码密码")));
        assert!(!verify_password("x", ""));
    }
}
