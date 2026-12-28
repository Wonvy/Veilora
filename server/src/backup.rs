use std::fs;
use std::path::{Path, PathBuf};

use regex_lite::Regex;
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::db::{APPLICATION_ID, SCHEMA_VERSION, Store};
use crate::excel;
use crate::p;
use crate::photos;
use crate::util::*;

fn is_backup(name: &str) -> bool {
    static NAME: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| Regex::new(r"^veilora-\d{8}-\d{6}-\d{3}(-before-restore|-before-update)?\.(db|xlsx)$").expect("valid pattern"));
    NAME.is_match(name)
}
pub fn names(dir: &Path) -> Res<Vec<String>> {
    let mut all: Vec<String> = fs::read_dir(dir)?.filter_map(|f| f.ok()?.file_name().into_string().ok()).filter(|n| is_backup(n)).collect();
    all.sort_by(|a, b| b.cmp(a));
    Ok(all)
}
fn dir(s: &Store) -> Res<PathBuf> {
    let d = s.dir.join("backups");
    fs::create_dir_all(&d)?;
    Ok(d)
}

pub fn config(s: &Store) -> Res<Row> {
    s.settings("backup", json!({ "hours": 24, "keep": 30, "excel": true, "dir": "" }))
}
pub fn status(s: &Store) -> Res<Value> {
    s.setting("backup_status")
}

pub fn set_config(s: &Store, body: &Value) -> Res<()> {
    let b = obj(body)?;
    let hours = int(b.at("hours")).or_else(|| b.s("hours").parse().ok()).filter(|h| [0, 6, 12, 24, 168].contains(h)).ok_or_else(|| field("invalid_field", "hours"))?;
    let keep = b.at("keep").as_f64().or_else(|| b.s("keep").parse().ok()).map(|k| k as i64).filter(|k| (3..=365).contains(k)).ok_or_else(|| field("invalid_field", "keep"))?;
    let target = text(b, "dir", 400)?;
    if !target.is_empty() {
        let d = Path::new(&target);
        let probe = d.join(".veilora-write-test");
        if !d.is_absolute() || !d.is_dir() || fs::write(&probe, "").and_then(|_| fs::remove_file(&probe)).is_err() {
            return Err(fail("bad_backup_dir"));
        }
    }
    s.set_setting("backup", &json!({ "hours": hours, "keep": keep, "excel": b.is_true("excel"), "dir": target }))
}

pub fn list(s: &Store) -> Res<Vec<Value>> {
    let d = dir(s)?;
    names(&d)?.into_iter().map(|name| {
        let m = fs::metadata(d.join(&name))?;
        let at = chrono::DateTime::<chrono::Utc>::from(m.modified()?).to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        Ok(json!({ "name": name, "size": m.len(), "at": at }))
    }).collect()
}
pub fn path(s: &Store, name: &str) -> Res<PathBuf> {
    // The pattern allows no slashes, so nothing outside the folder can be named.
    Some(dir(s)?.join(name)).filter(|p| is_backup(name) && p.is_file()).ok_or_else(not_found)
}

/// Always leaves a status behind, also when it fails.
pub fn create(s: &Store, suffix: &str) -> Res {
    let mut status = json!({ "at": now(), "ok": true, "copy": "none" });
    let base = format!("veilora-{}{suffix}", chrono::Local::now().format("%Y%m%d-%H%M%S-%3f"));
    match make(s, &base) {
        Ok(None) => {}
        Ok(Some(Ok(()))) => status["copy"] = "ok".into(),
        Ok(Some(Err(e))) => {
            status["copy"] = "failed".into();
            status["error"] = e.cause.into();
        }
        Err(e) => {
            status["ok"] = false.into();
            status["error"] = e.cause.into();
        }
    }
    s.set_setting("backup_status", &status)?;
    Ok(status)
}

/// The inner result is about the copy to a second place, which may fail on its own.
fn make(s: &Store, base: &str) -> Res<Option<Res<()>>> {
    let (c, d) = (config(s)?, dir(s)?);
    let keep = c.i("keep") as usize;
    let mut files = vec![format!("{base}.db")];
    // Written under a temporary name first: a crash must not leave a half file that looks like a backup.
    let tmp = d.join("partial.tmp");
    let _ = fs::remove_file(&tmp);
    s.run("VACUUM INTO ?", p![tmp.to_string_lossy().into_owned()])?;
    fs::rename(&tmp, d.join(&files[0]))?;
    if c.is_true("excel") {
        files.push(format!("{base}.xlsx"));
        fs::write(&tmp, excel::workbook(s, true)?)?;
        fs::rename(&tmp, d.join(&files[1]))?;
    }
    prune(&d, keep)?;
    // The backup is good without this; what is left over is looked at again next time.
    if let Err(e) = photos::tidy(s, &d) {
        eprintln!("photos: {}", e.cause);
    }
    if c.s("dir").is_empty() {
        return Ok(None);
    }
    let to = Path::new(c.s("dir"));
    Ok(Some((|| {
        for f in &files {
            fs::copy(d.join(f), to.join(f))?;
        }
        prune(to, keep)
    })()))
}

fn prune(dir: &Path, keep: usize) -> Res<()> {
    let stem = |n: &str| n.rsplit_once('.').map_or(String::new(), |x| x.0.to_string());
    let all = names(dir)?;
    let mut stems: Vec<String> = all.iter().map(|n| stem(n)).collect();
    stems.sort_by(|a, b| b.cmp(a));
    stems.dedup();
    for n in all.iter().filter(|n| stems.iter().skip(keep).any(|s| *s == stem(n))) {
        fs::remove_file(dir.join(n))?;
    }
    Ok(())
}

/// Tells whether a backup was made.
pub fn tick(s: &Store) -> Res<bool> {
    let hours = config(s)?.i("hours");
    let last = status(s)?;
    let waited = chrono::Utc::now().timestamp_millis() - millis(last["at"].as_str().unwrap_or(""));
    // A failed run is retried on the next tick rather than after the whole interval.
    let due = hours > 0 && (last["ok"] != true || waited >= hours * 3_600_000);
    if due {
        create(s, "")?;
    }
    Ok(due)
}

pub const OWNERS: &str = "SELECT COUNT(*) FROM users u JOIN roles r ON r.id=u.role_id WHERE r.code='owner' AND u.active=1";

/// Refuses anything that is not a complete Veilora database with an owner who can sign in.
fn check(file: &Path) -> Res<()> {
    let bad = |_| fail("bad_backup");
    let db = Connection::open(file).map_err(bad)?;
    let number = |q: &str| db.query_row(q, [], |r| r.get::<_, i64>(0)).map_err(bad);
    let whole = db.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0)).map_err(bad)? == "ok";
    if number("PRAGMA application_id")? != APPLICATION_ID || !whole {
        return Err(fail("bad_backup"));
    }
    if number("PRAGMA user_version")? > SCHEMA_VERSION {
        return Err(fail("backup_newer"));
    }
    let owners = if number("PRAGMA user_version")? < 6 { "SELECT COUNT(*) FROM users WHERE role='owner' AND active=1" } else { OWNERS };
    if number(owners)? == 0 {
        return Err(fail("bad_backup"));
    }
    Ok(())
}

pub fn restore(s: &mut Store, source: &Path, user: &str) -> Res<()> {
    let incoming = s.dir.join("restore.tmp");
    let drop_incoming = |e: AppError| {
        let _ = fs::remove_file(&incoming);
        e
    };
    fs::copy(source, &incoming)?;
    check(&incoming).map_err(drop_incoming)?;
    let safety = create(s, "-before-restore")?;
    if safety["ok"] != true {
        return Err(drop_incoming(fail("backup_failed").status(500)));
    }
    let config = config(s)?;
    let with = |end: &str| PathBuf::from(format!("{}{end}", s.file.display()));
    let (old, rest) = (with(".old"), [with("-wal"), with("-shm")]);
    s.close()?;
    for f in &rest {
        let _ = fs::remove_file(f);
    }
    let file = s.file.clone();
    fs::rename(&file, &old).or_else(|e| s.open().and(Err(e.into())))?;
    let swapped = fs::rename(&incoming, &file).map_err(AppError::from).and_then(|_| s.open());
    if let Err(e) = swapped {
        s.close()?;
        for f in rest.iter().chain([&file]) {
            let _ = fs::remove_file(f);
        }
        fs::rename(&old, &file)?;
        s.open()?;
        return Err(e);
    }
    let _ = fs::remove_file(&old);
    // This machine's backup destination stays; sign-ins from the old data must not come back to life.
    s.set_setting("backup", &config.into())?;
    s.set_setting("backup_status", &safety)?;
    s.run("DELETE FROM sessions", p![])?;
    s.audit(None, "backup.restore", user)
}
