use std::path::{Path, PathBuf};

use rusqlite::{Connection, functions::FunctionFlags, params_from_iter, types::ValueRef};
use serde_json::{Value, json};

use crate::pinyin::key_match;
use crate::util::*;

pub use rusqlite::types::Value as Sql;

/// Append new steps at the end; never change one that has been released.
const MIGRATIONS: [&str; 9] = [include_str!("../data/schema-1.sql"), include_str!("../data/schema-2.sql"), include_str!("../data/schema-3.sql"), include_str!("../data/schema-4.sql"),
    include_str!("../data/schema-5.sql"), include_str!("../data/schema-6.sql"), include_str!("../data/schema-7.sql"), include_str!("../data/schema-8.sql"), include_str!("../data/schema-9.sql")];
pub const SCHEMA_VERSION: i64 = MIGRATIONS.len() as i64;
/// Marks a file as ours, so that restore can refuse unrelated SQLite files.
pub const APPLICATION_ID: i64 = 0x5645494c;

/// Anything that can be passed to a query.
pub trait IntoSql {
    fn sql(self) -> Sql;
}
macro_rules! into_sql {
    ($($t:ty),*) => { $(impl IntoSql for $t { fn sql(self) -> Sql { self.into() } })* };
}
into_sql!(i64, f64, String, bool, Vec<u8>, Option<i64>, Option<String>);
impl IntoSql for &str {
    fn sql(self) -> Sql {
        Sql::Text(self.to_string())
    }
}
impl IntoSql for &String {
    fn sql(self) -> Sql {
        self.as_str().sql()
    }
}
impl IntoSql for &Option<String> {
    fn sql(self) -> Sql {
        self.clone().into()
    }
}
impl IntoSql for Option<&str> {
    fn sql(self) -> Sql {
        self.map(str::to_string).into()
    }
}
impl IntoSql for &Value {
    fn sql(self) -> Sql {
        match self {
            Value::Null => Sql::Null,
            Value::Bool(b) => (*b).into(),
            Value::Number(n) => n.as_i64().map_or_else(|| Sql::Real(n.as_f64().unwrap_or(0.0)), Sql::Integer),
            Value::String(s) => s.sql(),
            v => Sql::Text(v.to_string()),
        }
    }
}
/// Parameters for a query: `p![id, name]`.
#[macro_export]
macro_rules! p {
    ($($x:expr),* $(,)?) => { vec![$($crate::db::IntoSql::sql($x)),*] };
}

pub struct Store {
    pub dir: PathBuf,
    pub file: PathBuf,
    conn: Connection,
}

impl Store {
    pub fn new(dir: &Path) -> Res<Self> {
        std::fs::create_dir_all(dir)?;
        let mut s = Store { dir: dir.into(), file: dir.join("veilora.db"), conn: Connection::open_in_memory()? };
        s.open()?;
        Ok(s)
    }

    pub fn open(&mut self) -> Res<()> {
        self.conn = Connection::open(&self.file)?;
        self.conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
        self.conn.create_scalar_function("pymatch", 2, FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC, |c| {
            Ok(key_match(c.get_raw(0).as_str().unwrap_or(""), c.get_raw(1).as_str().unwrap_or("")))
        })?;
        let v = self.number("PRAGMA user_version", p![])?;
        if v > SCHEMA_VERSION {
            return Err(AppError::internal(format!("Database is from a newer version ({v} > {SCHEMA_VERSION})")));
        }
        if v > 0 && v < SCHEMA_VERSION {
            let dir = self.dir.join("backups");
            std::fs::create_dir_all(&dir)?;
            let copy = dir.join(format!("veilora-{}-000-before-update.db", chrono::Local::now().format("%Y%m%d-%H%M%S")));
            if !copy.exists() {
                self.run("VACUUM INTO ?", p![copy.to_string_lossy().into_owned()])?;
            }
        }
        for i in v..SCHEMA_VERSION {
            self.tx(|| {
                self.conn.execute_batch(MIGRATIONS[i as usize])?;
                self.conn.execute_batch(&format!("PRAGMA user_version={}; PRAGMA application_id={APPLICATION_ID}", i + 1))?;
                Ok(())
            })?;
        }
        // Staff from before there was an introduction know their way around.
        if self.setting("toured")?.is_null() {
            let ids: Vec<i64> = self.all("SELECT id FROM users", p![])?.iter().map(|u| u.i("id")).collect();
            self.set_setting("toured", &serde_json::json!(ids))?;
        }
        Ok(())
    }

    /// Lets go of the file, so that it can be replaced.
    pub fn close(&mut self) -> Res<()> {
        self.conn = Connection::open_in_memory()?;
        Ok(())
    }

    pub fn all(&self, sql: &str, p: Vec<Sql>) -> Res<Vec<Row>> {
        let mut st = self.conn.prepare_cached(sql)?;
        let names: Vec<String> = st.column_names().map(str::to_string).collect();
        let mut rows = st.query(params_from_iter(p))?;
        let mut out = vec![];
        while let Some(r) = rows.next()? {
            let mut row = Row::new();
            for (i, n) in names.iter().enumerate() {
                let v = match r.get_ref(i)? {
                    ValueRef::Integer(n) => n.into(),
                    ValueRef::Real(f) => json!(f),
                    ValueRef::Text(t) => String::from_utf8_lossy(t).into(),
                    // Pictures are read with `blob`.
                    ValueRef::Null | ValueRef::Blob(_) => Value::Null,
                };
                row.insert(n.clone(), v);
            }
            out.push(row);
        }
        Ok(out)
    }
    pub fn get(&self, sql: &str, p: Vec<Sql>) -> Res<Option<Row>> {
        Ok(self.all(sql, p)?.into_iter().next())
    }
    pub fn exists(&self, sql: &str, p: Vec<Sql>) -> Res<bool> {
        Ok(self.get(sql, p)?.is_some())
    }
    /// The first column of the first row.
    pub fn number(&self, sql: &str, p: Vec<Sql>) -> Res<i64> {
        Ok(self.get(sql, p)?.and_then(|r| r.values().next().and_then(Value::as_i64)).unwrap_or(0))
    }
    /// A picture: its type and content.
    pub fn blob(&self, sql: &str, p: Vec<Sql>) -> Res<Option<(String, Vec<u8>)>> {
        let mut st = self.conn.prepare(sql)?;
        let mut rows = st.query(params_from_iter(p))?;
        Ok(match rows.next()? {
            Some(r) => Some((r.get(0)?, r.get(1)?)),
            None => None,
        })
    }
    /// Returns how many rows changed.
    pub fn run(&self, sql: &str, p: Vec<Sql>) -> Res<usize> {
        Ok(self.conn.prepare_cached(sql)?.execute(params_from_iter(p))?)
    }
    /// Returns the id of the new row.
    pub fn insert(&self, sql: &str, p: Vec<Sql>) -> Res<i64> {
        self.run(sql, p)?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn tx<T>(&self, f: impl FnOnce() -> Res<T>) -> Res<T> {
        self.tx_or_not(true, f)
    }
    /// Everything or nothing. With `keep` false the work is done and then undone, for previews.
    pub fn tx_or_not<T>(&self, keep: bool, f: impl FnOnce() -> Res<T>) -> Res<T> {
        /// Undoes the work on every way out except the good one, a crash in `f` included.
        struct Undo<'a>(&'a Connection);
        impl Drop for Undo<'_> {
            fn drop(&mut self) {
                if !self.0.is_autocommit() {
                    let _ = self.0.execute_batch("ROLLBACK");
                }
            }
        }
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        let _undo = Undo(&self.conn);
        let r = f()?;
        if keep {
            self.conn.execute_batch("COMMIT")?;
        }
        Ok(r)
    }

    pub fn setting(&self, key: &str) -> Res<Value> {
        let r = self.get("SELECT value FROM settings WHERE key=?", p![key])?;
        Ok(r.and_then(|r| serde_json::from_str(r.s("value")).ok()).unwrap_or(Value::Null))
    }
    /// A stored group of settings on top of its defaults.
    pub fn settings(&self, key: &str, defaults: Value) -> Res<Row> {
        let d = defaults.as_object().cloned().unwrap_or_default();
        Ok(self.setting(key)?.as_object().map_or(d.clone(), |s| merged(&d, s)))
    }
    pub fn set_setting(&self, key: &str, value: &Value) -> Res<()> {
        self.run("INSERT INTO settings VALUES (?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value", p![key, value.to_string()])?;
        Ok(())
    }
    /// Who has already seen the introduction.
    pub fn toured(&self) -> Res<Vec<i64>> {
        Ok(serde_json::from_value(self.setting("toured")?).unwrap_or_default())
    }
    pub fn set_toured(&self, user: i64) -> Res<()> {
        let mut ids = self.toured()?;
        if !ids.contains(&user) {
            ids.push(user);
            self.set_setting("toured", &serde_json::json!(ids))?;
        }
        Ok(())
    }
    pub fn audit(&self, user: Option<i64>, action: &str, target: &str) -> Res<()> {
        self.run("INSERT INTO audit (user_id,action,target,created_at) VALUES (?,?,?,?)", p![user, action, target, now()])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_1_data_is_upgraded_with_a_copy_kept_first() {
        let dir = std::env::temp_dir().join(format!("veilora-v1-{}", hex(&random::<6>())));
        std::fs::create_dir_all(&dir).unwrap();
        let old = Connection::open(dir.join("veilora.db")).unwrap();
        old.execute_batch(MIGRATIONS[0]).unwrap();
        old.execute_batch(&format!("PRAGMA user_version=1; PRAGMA application_id={APPLICATION_ID}; INSERT INTO customers (name,name_key,created_at,updated_at) VALUES ('旧客户','','',''); INSERT INTO users (username,name,role,password_hash,created_at) VALUES ('boss','','owner','',''),('ann','','sales','',''); INSERT INTO settings VALUES ('branding','{{\"name\":\"店\",\"color\":\"#695a3b\"}}')")).unwrap();
        drop(old);
        let s = Store::new(&dir).unwrap();
        assert_eq!(s.number("PRAGMA user_version", p![]).unwrap(), SCHEMA_VERSION);
        assert_eq!(s.get("SELECT name FROM customers", p![]).unwrap().unwrap().s("name"), "旧客户");
        assert!(s.all("SELECT * FROM orders", p![]).unwrap().is_empty());
        let codes: Vec<String> = s.all("SELECT r.code FROM users u JOIN roles r ON r.id=u.role_id ORDER BY u.id", p![]).unwrap().iter().map(|r| r.s("code").to_string()).collect();
        assert_eq!(codes, ["owner", "sales"]);
        assert!(s.exists("SELECT 1 FROM sources WHERE code='crossover' AND is_partner=1", p![]).unwrap());
        assert_eq!(s.setting("branding").unwrap(), json!({ "name": "店", "color": "#c2c0bc" }));
        assert!(std::fs::read_dir(dir.join("backups")).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().ends_with("before-update.db")));
        drop(s);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_work_leaves_nothing_behind() {
        let dir = std::env::temp_dir().join(format!("veilora-tx-{}", hex(&random::<6>())));
        let s = Store::new(&dir).unwrap();
        let add = || s.insert("INSERT INTO sources (name) VALUES ('x')", p![]);
        let n = || s.number("SELECT COUNT(*) FROM sources WHERE name='x'", p![]).unwrap();
        assert!(s.tx(|| { add()?; Err::<(), _>(fail("no_items")) }).is_err());
        assert_eq!(n(), 0);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.tx(|| { add()?; panic!("on purpose"); #[allow(unreachable_code)] Ok(()) }))).is_err());
        assert_eq!(n(), 0);
        s.tx_or_not(false, add).unwrap();
        assert_eq!(n(), 0);
        s.tx(add).unwrap();
        assert_eq!(n(), 1);
        assert_eq!(add().unwrap_err().code, "name_taken");
        drop(s);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
