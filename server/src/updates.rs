use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::{Value, json};

use crate::VERSION;
use crate::db::Store;
use crate::util::*;

/// Which update file fits this computer.
pub const TARGET: &str = if cfg!(target_os = "macos") {
    if cfg!(target_arch = "aarch64") { "mac-arm64" } else { "mac-x64" }
} else if cfg!(windows) {
    "windows"
} else {
    "linux"
};

#[derive(Clone)]
struct Release {
    version: String,
    notes: String,
    page: String,
    file: String,
    size: u64,
}
struct State {
    found: Option<Release>,
    state: &'static str,
    progress: u64,
    error: String,
}
/// Finds and downloads new versions. The program window that runs this server checks the
/// signature and switches versions; without it, updates are only announced.
#[derive(Clone)]
pub struct Updates {
    base: String,
    shell: bool,
    state: Arc<Mutex<State>>,
}

/// True if a is a later version than b.
pub fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Option<Vec<u32>> { v.split('.').map(|n| n.parse().ok()).collect::<Option<Vec<_>>>().filter(|p| p.len() == 3) };
    matches!((parts(a), parts(b)), (Some(a), Some(b)) if a > b)
}
/// One line to the program window.
pub fn tell(message: Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{message}").and_then(|_| out.flush());
}

impl Updates {
    pub fn new(shell: bool) -> Self {
        let base = std::env::var("VEILORA_UPDATE_URL").unwrap_or_else(|_| env!("VEILORA_UPDATES_BASE").into());
        Updates { base: base.trim_end_matches('/').into(), shell, state: Arc::new(Mutex::new(State { found: None, state: "idle", progress: 0, error: String::new() })) }
    }
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn found(&self) -> Option<String> {
        self.lock().found.as_ref().map(|f| f.version.clone())
    }
    /// The window refused the downloaded file.
    pub fn rejected(&self, code: &str) {
        let mut s = self.lock();
        (s.state, s.error) = ("idle", code.into());
    }

    pub fn info(&self, store: &Store) -> Res {
        let (auto, checked) = (store.setting("update_check")? != false, store.setting("update_checked")?);
        let s = self.lock();
        let f = s.found.as_ref();
        Ok(json!({
            "version": VERSION, "auto": auto, "checked_at": checked, "page": f.map_or("", |f| &f.page),
            "found": f.map(|f| json!({ "version": f.version, "notes": f.notes })), "can_install": self.shell && f.is_some_and(|f| !f.file.is_empty()),
            "state": s.state, "progress": s.progress, "error": s.error, "failed": std::env::var("VEILORA_UPDATE_FAILED").unwrap_or_default(),
        }))
    }

    /// Returns when it was checked, for the caller to store.
    pub fn check(&self) -> Res<()> {
        if self.base.is_empty() {
            return Err(fail("update_not_set"));
        }
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).build().into();
        let r: Value = match agent.get(format!("{}/latest.json", self.base)).header("Cache-Control", "no-cache").call() {
            Ok(mut r) => r.body_mut().read_to_string().ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| fail("update_offline").status(502))?,
            // Nothing published yet.
            Err(ureq::Error::StatusCode(404)) => json!({}),
            Err(e) => {
                eprintln!("update check: {e}");
                return Err(fail("update_offline").status(502));
            }
        };
        self.lock().found = self.read(&r);
        Ok(())
    }

    fn read(&self, r: &Value) -> Option<Release> {
        let version = r["version"].as_str().filter(|v| newer(v, VERSION))?;
        // File names only: whatever latest.json says, downloads stay on our own address.
        let url = |v: &Value| v.as_str().filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))).map_or(String::new(), |n| format!("{}/{n}", self.base));
        let f = &r["updates"][TARGET];
        Some(Release {
            version: version.into(), notes: r["notes"].as_str().unwrap_or("").chars().take(5000).collect(),
            page: url(&r["installers"][TARGET]), file: url(&f["file"]), size: f["size"].as_u64().unwrap_or(0),
        })
    }

    /// Runs in the background; the page follows along through info().
    pub fn install(&self) -> Res<()> {
        let mut s = self.lock();
        let f = s.found.clone().filter(|f| self.shell && !f.file.is_empty()).ok_or_else(|| fail("update_unavailable"))?;
        if s.state != "idle" {
            return Ok(());
        }
        (s.state, s.progress, s.error) = ("downloading", 0, String::new());
        drop(s);
        let me = self.clone();
        std::thread::spawn(move || match me.download(&f) {
            Ok(file) => {
                me.lock().state = "installing";
                tell(json!({ "type": "install", "file": file }));
            }
            Err(e) => {
                eprintln!("update download: {e}");
                let mut s = me.lock();
                (s.state, s.error) = ("idle", "update_offline".into());
            }
        });
        Ok(())
    }

    fn download(&self, f: &Release) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let dir = PathBuf::from(std::env::var("VEILORA_UPDATES_DIR")?);
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("download.tmp");
        let mut file = std::fs::File::create(&path)?;
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20 * 60))).build().into();
        let mut body = agent.get(&f.file).call()?.into_body().into_reader();
        let (mut buf, mut got) = (vec![0; 64 * 1024], 0u64);
        loop {
            let n = body.read(&mut buf)?;
            if n == 0 {
                break;
            }
            got += n as u64;
            if got > 200_000_000 {
                return Err("too large".into());
            }
            file.write_all(&buf[..n])?;
            self.lock().progress = (got * 100).checked_div(f.size).unwrap_or(0).min(99);
        }
        file.sync_all()?;
        Ok(path)
    }

    /// Whether it is time for the daily look.
    pub fn due(&self, store: &Store) -> Res<bool> {
        let last = store.setting("update_checked")?;
        let waited = chrono::Utc::now().timestamp_millis() - millis(last.as_str().unwrap_or(""));
        let s = self.lock();
        Ok(!self.base.is_empty() && store.setting("update_check")? != false && s.state == "idle" && (last.is_null() || (s.found.is_none() && waited > 86_400_000)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("1.10.0", "1.9.9") && newer("2.0.0", "1.9.9"));
        for (a, b) in [("1.0.0", "1.0.0"), ("1.0.0", "1.0.1"), ("junk", "1.0.0"), ("1.9.9", "2.0.0"), ("2.0", "1.0.0"), ("2.0.0-x", "1.0.0")] {
            assert!(!newer(a, b), "{a} {b}");
        }
    }

    #[test]
    fn downloads_stay_on_our_own_address() {
        let mut u = Updates::new(true);
        u.base = "https://example.test/x".into();
        let r = u.read(&json!({ "version": "99.0.0", "updates": { TARGET: { "file": "https://evil.test/a", "size": 1 } }, "installers": { TARGET: "../a" } })).unwrap();
        assert_eq!((r.file.as_str(), r.page.as_str()), ("", ""));
        let r = u.read(&json!({ "version": "99.0.0", "updates": { TARGET: { "file": "a-1.update", "size": 1 } } })).unwrap();
        assert_eq!(r.file, "https://example.test/x/a-1.update");
        assert!(u.read(&json!({ "version": "0.0.1" })).is_none());
    }
}
