//! Pictures of clients in gowns. They are files beside the database: each is copied once to the second backup place,
//! and one that was deleted stays until no kept backup needs it any more, so that an older state can be restored whole.
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use regex_lite::Regex;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};

use crate::auth::User;
use crate::backup;
use crate::db::Store;
use crate::fittings;
use crate::p;
use crate::util::*;

const MOST: i64 = 30;
/// The first version of the database that knows of these pictures.
const SINCE: i64 = 8;
const AWAY: &str = "veilora-photos";

fn is_photo(name: &str) -> bool {
    static NAME: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| Regex::new(r"^[0-9a-f]{32}(-s)?\.(jpg|png|webp)$").expect("valid pattern"));
    NAME.is_match(name)
}
fn small(file: &str) -> String {
    file.replacen('.', "-s.", 1)
}
fn folder(s: &Store) -> Res<PathBuf> {
    let d = s.dir.join("photos");
    fs::create_dir_all(&d)?;
    Ok(d)
}
/// Under a temporary name first: half a file must not pass for a whole one.
fn put(dir: &Path, name: &str, write: impl FnOnce(&Path) -> std::io::Result<()>) -> Res<()> {
    let tmp = dir.join(format!("{name}.tmp"));
    write(&tmp).and_then(|_| fs::rename(&tmp, dir.join(name))).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.into()
    })
}

pub fn add(s: &Store, u: &User, fitting: i64, body: &Value) -> Res<()> {
    let b = obj(body)?;
    let f = fittings::to_change(s, u, fitting)?;
    let (full, thumb) = (from_base64(b.at("full")), from_base64(b.at("thumb")));
    let mime = image_type(&full).filter(|m| image_type(&thumb) == Some(m)).ok_or_else(|| fail("bad_image"))?;
    if full.len() > 2_000_000 || thumb.len() > 200_000 {
        return Err(fail("file_too_large").status(413));
    }
    if s.number("SELECT COUNT(*) FROM fitting_photos WHERE fitting_id=?", p![fitting])? >= MOST {
        return Err(fail("too_many_fitting_photos").with(json!({ "max": MOST })));
    }
    let file = format!("{}.{}", hex(&random::<16>()), mime.trim_start_matches("image/").replace("jpeg", "jpg"));
    let d = folder(s)?;
    let done = put(&d, &file, |p| fs::write(p, &full)).and_then(|_| put(&d, &small(&file), |p| fs::write(p, &thumb)))
        .and_then(|_| s.run("INSERT INTO fitting_photos (fitting_id,file,mime,created_by,created_at) VALUES (?,?,?,?,?)", p![f.i("id"), &file, mime, u.id, now()]));
    if done.is_err() {
        for n in [small(&file), file] {
            let _ = fs::remove_file(d.join(n));
        }
    }
    done.map(|_| ())
}
fn load(s: &Store, u: &User, id: i64) -> Res<Row> {
    let x = s.get("SELECT * FROM fitting_photos WHERE id=?", p![id])?.ok_or_else(not_found)?;
    fittings::load(s, u, x.i("fitting_id"))?;
    Ok(x)
}
pub fn path(s: &Store, u: &User, id: i64, full: bool) -> Res<(String, PathBuf)> {
    let x = load(s, u, id)?;
    let name = if full { x.s("file").to_string() } else { small(x.s("file")) };
    Some(folder(s)?.join(name)).filter(|p| p.is_file()).map(|p| (x.s("mime").to_string(), p)).ok_or_else(not_found)
}
fn removable(u: &User, x: &Row) -> bool {
    u.may("fittings.delete") || (u.may("fittings.edit") && x.id("created_by") == Some(u.id))
}
pub fn list(s: &Store, u: &User, fitting: i64) -> Res<Vec<Value>> {
    Ok(s.all("SELECT p.id,p.created_at,p.created_by,x.name AS by_name FROM fitting_photos p LEFT JOIN users x ON x.id=p.created_by WHERE p.fitting_id=? ORDER BY p.id", p![fitting])?
        .iter().map(|x| json!({ "id": x.at("id"), "at": x.at("created_at"), "by": x.at("by_name"), "removable": removable(u, x) })).collect())
}
/// The file itself goes with the next backup that no longer needs it.
pub fn remove(s: &Store, u: &User, id: i64) -> Res<()> {
    let x = load(s, u, id)?;
    if !removable(u, &x) {
        return Err(fail("forbidden").status(403));
    }
    s.run("DELETE FROM fitting_photos WHERE id=?", p![id])?;
    let f = fittings::load(s, u, x.i("fitting_id"))?;
    s.audit(Some(u.id), "fitting.photo_delete", &format!("{} {}", f.s("date"), f.s("name")))
}

// ---- keeping and copying ----

fn needed(s: &Store) -> Res<HashSet<String>> {
    Ok(s.all("SELECT file FROM fitting_photos", p![])?.iter().flat_map(|x| [x.s("file").to_string(), small(x.s("file"))]).collect())
}
fn files(dir: &Path) -> Res<HashSet<String>> {
    Ok(fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?.into_iter().filter_map(|f| f.file_name().into_string().ok()).filter(|n| is_photo(n)).collect())
}
fn needed_by(db: &Path) -> rusqlite::Result<Vec<String>> {
    let c = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    if c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? < SINCE {
        return Ok(vec![]);
    }
    c.prepare("SELECT file FROM fitting_photos")?.query_map([], |r| r.get(0))?.collect()
}
/// Removes what neither the data nor any backup beside it needs. If a backup cannot be read, everything stays.
fn sweep(photos: &Path, backups: &Path, needed: &HashSet<String>) -> Res<()> {
    let mut loose: HashSet<String> = files(photos)?.difference(needed).cloned().collect();
    if loose.is_empty() {
        return Ok(());
    }
    for name in backup::names(backups)?.iter().filter(|n| n.ends_with(".db")) {
        for f in needed_by(&backups.join(name)).map_err(AppError::internal)? {
            loose.remove(&small(&f));
            loose.remove(&f);
        }
    }
    for n in loose {
        fs::remove_file(photos.join(n))?;
    }
    Ok(())
}
pub fn tidy(s: &Store, backups: &Path) -> Res<()> {
    sweep(&folder(s)?, backups, &needed(s)?)
}

/// Copies between the host and the second place, away from the database so that nobody has to wait for a slow drive.
#[derive(Default, Clone)]
pub struct Copier {
    state: Arc<Mutex<(usize, String)>>,
    turn: Arc<Mutex<()>>,
}
fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
impl Copier {
    pub fn start(&self, s: &Store) -> Res<()> {
        let (config, here, needed) = (backup::config(s)?, folder(s)?, needed(s)?);
        if config.s("dir").is_empty() {
            hold(&self.state).1.clear();
            return Ok(());
        }
        let (me, to) = (self.clone(), PathBuf::from(config.s("dir")));
        hold(&me.state).0 += 1;
        std::thread::spawn(move || {
            let done = {
                let _turn = hold(&me.turn);
                sync(&here, &to, &needed)
            };
            let mut st = hold(&me.state);
            st.0 -= 1;
            st.1 = done.err().map_or(String::new(), |e| e.cause);
        });
        Ok(())
    }
    pub fn status(&self, s: &Store) -> Res<Value> {
        let (needed, have) = (needed(s)?, files(&folder(s)?)?);
        let st = hold(&self.state);
        Ok(json!({ "count": needed.len() / 2, "missing": needed.iter().filter(|n| !n.contains("-s.") && !have.contains(*n)).count(), "copying": st.0 > 0, "error": st.1 }))
    }
}
/// Both ways: a new host whose data was restored gets its pictures back from the second place.
fn sync(here: &Path, to: &Path, needed: &HashSet<String>) -> Res<()> {
    let there = to.join(AWAY);
    if needed.is_empty() && !there.is_dir() {
        return Ok(());
    }
    // Only the last folder is made: a drive that is not plugged in must not turn into a folder on this one.
    if !there.is_dir() {
        fs::create_dir(&there)?;
    }
    let (a, b) = (files(here)?, files(&there)?);
    for n in needed {
        match (a.contains(n), b.contains(n)) {
            (true, false) => put(&there, n, |p| fs::copy(here.join(n), p).map(|_| ()))?,
            (false, true) => put(here, n, |p| fs::copy(there.join(n), p).map(|_| ()))?,
            _ => {}
        }
    }
    sweep(&there, to, needed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_files_are_ever_touched() {
        let id = "0123456789abcdef0123456789abcdef";
        assert!(is_photo(&format!("{id}.jpg")) && is_photo(&small(&format!("{id}.webp"))));
        for n in ["holiday.jpg", "../x.jpg", &format!("{id}.jpg.tmp"), &format!("{id}.db")] {
            assert!(!is_photo(n), "{n}");
        }
    }
}
