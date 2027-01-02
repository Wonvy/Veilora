use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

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

const INSTALLER_EXT: &str = if cfg!(windows) { ".exe" } else if cfg!(target_os = "macos") { ".dmg" } else { "" };

#[derive(Clone)]
struct Release {
    version: String,
    notes: String,
    page: String,
    installer_name: String,
    file: String,
    size: u64,
}
struct State {
    found: Option<Release>,
    state: &'static str,
    mode: &'static str,
    progress: u64,
    downloaded: u64,
    total: u64,
    speed: u64,
    installer_path: Option<PathBuf>,
    error: String,
    /// When this run of the server last got an answer.
    looked: Option<Instant>,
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
        Updates {
            base: base.trim_end_matches('/').into(),
            shell,
            state: Arc::new(Mutex::new(State {
                found: None,
                state: "idle",
                mode: "",
                progress: 0,
                downloaded: 0,
                total: 0,
                speed: 0,
                installer_path: None,
                error: String::new(),
                looked: None,
            })),
        }
    }
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn found(&self) -> Option<String> {
        self.lock().found.as_ref().map(|f| f.version.clone())
    }
    /// The new version to point out, unless the owner chose to skip it.
    pub fn news(&self, store: &Store) -> Res<Option<String>> {
        let skipped = store.setting("update_skipped")?;
        Ok(self.found().filter(|v| skipped != v.as_str()))
    }
    /// The window refused the downloaded file or could not start the installer.
    pub fn rejected(&self, code: &str) {
        let mut s = self.lock();
        (s.state, s.speed, s.error) = ("idle", 0, code.into());
    }
    /// The desktop shell opened the downloaded installer (e.g. mounted a macOS .dmg).
    pub fn installer_opened(&self) {
        let mut s = self.lock();
        s.state = "ready";
        s.progress = 100;
        s.speed = 0;
    }

    pub fn info(&self, store: &Store) -> Res {
        let (auto, checked) = (store.setting("update_check")? != false, store.setting("update_checked")?);
        let skipped = store.setting("update_skipped")?;
        let s = self.lock();
        let f = s.found.as_ref();
        let can_installer = self.shell && !INSTALLER_EXT.is_empty() && f.is_some_and(|f| !f.page.is_empty() && f.installer_name.ends_with(INSTALLER_EXT));
        Ok(json!({
            "version": VERSION,
            "auto": auto,
            "checked_at": checked,
            "page": f.map_or("", |f| &f.page),
            "found": f.map(|f| json!({ "version": f.version, "notes": f.notes })),
            "can_install": self.shell && f.is_some_and(|f| !f.file.is_empty()),
            "can_download_installer": can_installer,
            "skipped": f.is_some_and(|f| skipped == f.version.as_str()),
            "state": s.state,
            "mode": s.mode,
            "progress": s.progress,
            "downloaded": s.downloaded,
            "total": s.total,
            "speed": s.speed,
            "error": s.error,
            "failed": std::env::var("VEILORA_UPDATE_FAILED").unwrap_or_default(),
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
        let found = self.read(&r);
        let mut s = self.lock();
        if found.as_ref().map(|x| &x.version) != s.found.as_ref().map(|x| &x.version) {
            s.installer_path = None;
            if s.state == "ready" {
                s.state = "idle";
            }
        }
        (s.found, s.looked) = (found, Some(Instant::now()));
        Ok(())
    }

    fn read(&self, r: &Value) -> Option<Release> {
        let version = r["version"].as_str().filter(|v| newer(v, VERSION))?;
        // File names only: whatever latest.json says, downloads stay on our own address.
        fn safe(v: &Value) -> &str {
            v.as_str().filter(|n| !n.is_empty() && !n.contains("..") && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))).unwrap_or("")
        }
        let url = |n: &str| if n.is_empty() { String::new() } else { format!("{}/{n}", self.base) };
        let f = &r["updates"][TARGET];
        let installer_name = safe(&r["installers"][TARGET]);
        let update_name = safe(&f["file"]);
        Some(Release {
            version: version.into(),
            notes: r["notes"].as_str().unwrap_or("").chars().take(5000).collect(),
            page: url(installer_name),
            installer_name: installer_name.into(),
            file: url(update_name),
            size: f["size"].as_u64().unwrap_or(0),
        })
    }

    /// Runs in the background; the page follows along through info().
    pub fn install(&self) -> Res<()> {
        let mut s = self.lock();
        let f = s.found.clone().filter(|f| self.shell && !f.file.is_empty()).ok_or_else(|| fail("update_unavailable"))?;
        if s.state != "idle" {
            return Ok(());
        }
        (s.state, s.mode, s.progress, s.downloaded, s.total, s.speed, s.error) = ("downloading", "update", 0, 0, f.size, 0, String::new());
        drop(s);
        let me = self.clone();
        std::thread::spawn(move || match me.download_file(&f.file, "download.tmp", f.size, false) {
            Ok(file) => {
                {
                    let mut s = me.lock();
                    s.state = "installing";
                    s.progress = 100;
                    s.speed = 0;
                }
                tell(json!({ "type": "install", "file": file }));
            }
            Err(e) => {
                eprintln!("update download: {e}");
                let mut s = me.lock();
                (s.state, s.speed, s.error) = ("idle", 0, "update_offline".into());
            }
        });
        Ok(())
    }

    /// Downloads the native installer with real-time progress and asks the desktop host to launch it directly.
    pub fn download_installer(&self) -> Res<()> {
        let mut s = self.lock();
        if s.state == "downloading" || s.state == "installing" {
            return Ok(());
        }
        let f = s
            .found
            .clone()
            .filter(|f| self.shell && !INSTALLER_EXT.is_empty() && !f.page.is_empty() && f.installer_name.ends_with(INSTALLER_EXT))
            .ok_or_else(|| fail("update_unavailable"))?;
        if let Some(path) = s.installer_path.clone().filter(|p| p.is_file()) {
            s.state = "installing";
            s.mode = "installer";
            s.progress = 100;
            s.speed = 0;
            s.error.clear();
            drop(s);
            tell(json!({ "type": "run_installer", "file": path }));
            return Ok(());
        }
        (s.state, s.mode, s.progress, s.downloaded, s.total, s.speed, s.error) = ("downloading", "installer", 0, 0, 0, 0, String::new());
        drop(s);
        let me = self.clone();
        std::thread::spawn(move || match me.download_file(&f.page, &f.installer_name, 0, true) {
            Ok(file) => {
                {
                    let mut s = me.lock();
                    s.state = "installing";
                    s.progress = 100;
                    s.speed = 0;
                    s.installer_path = Some(file.clone());
                }
                // Give the UI one short beat to render 100% / launching before the desktop host exits on Windows.
                std::thread::sleep(Duration::from_millis(450));
                tell(json!({ "type": "run_installer", "file": file }));
            }
            Err(e) => {
                eprintln!("installer download: {e}");
                let mut s = me.lock();
                (s.state, s.speed, s.error) = ("idle", 0, "update_offline".into());
            }
        });
        Ok(())
    }

    fn download_file(&self, url: &str, name: &str, hint_size: u64, atomic: bool) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let dir = PathBuf::from(std::env::var("VEILORA_UPDATES_DIR")?);
        std::fs::create_dir_all(&dir)?;
        let final_path = dir.join(name);
        let write_path = if atomic { dir.join(format!("{name}.part")) } else { final_path.clone() };
        let mut file = std::fs::File::create(&write_path)?;
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20 * 60))).build().into();
        let resp = agent.get(url).call()?;
        let header_size = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let total = if header_size > 0 { header_size } else { hint_size };
        if total > 0 {
            self.lock().total = total;
        }
        let mut body = resp.into_body().into_reader();
        let (mut buf, mut got) = (vec![0; 64 * 1024], 0u64);
        let (mut sample_at, mut sample_bytes) = (Instant::now(), 0u64);
        let started = sample_at;
        loop {
            let n = body.read(&mut buf)?;
            if n == 0 {
                break;
            }
            got += n as u64;
            if got > 200_000_000 {
                drop(file);
                let _ = std::fs::remove_file(&write_path);
                return Err("too large".into());
            }
            file.write_all(&buf[..n])?;
            let now = Instant::now();
            let dt = now.duration_since(sample_at);
            let mut s = self.lock();
            s.downloaded = got;
            if total > 0 {
                s.total = total;
                s.progress = (got * 100 / total).min(99);
            }
            if dt >= Duration::from_millis(250) {
                s.speed = ((got - sample_bytes) as f64 / dt.as_secs_f64()) as u64;
                sample_at = now;
                sample_bytes = got;
            } else if s.speed == 0 {
                let total_dt = now.duration_since(started).as_secs_f64();
                if total_dt > 0.05 {
                    s.speed = (got as f64 / total_dt) as u64;
                }
            }
        }
        if got == 0 || (header_size > 0 && got != header_size) {
            drop(file);
            let _ = std::fs::remove_file(&write_path);
            return Err("incomplete download".into());
        }
        file.sync_all()?;
        drop(file);
        if atomic {
            let _ = std::fs::remove_file(&final_path);
            std::fs::rename(&write_path, &final_path)?;
        }
        let mut s = self.lock();
        s.downloaded = got;
        s.total = got;
        Ok(final_path)
    }

    /// Whether it is time for the daily look. What was found is not kept, so a restart looks again;
    /// and a version found earlier, perhaps skipped, must not hide the one after it.
    pub fn due(&self, store: &Store) -> Res<bool> {
        let s = self.lock();
        Ok(!self.base.is_empty() && store.setting("update_check")? != false && s.state == "idle" && s.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(86_400)))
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
    fn a_skipped_version_is_quiet_until_the_next_one() {
        let dir = std::env::temp_dir().join(format!("veilora-skip-{}", std::process::id()));
        let store = Store::new(&dir).unwrap();
        let mut u = Updates::new(true);
        u.base = "https://example.test/x".into();
        let publish = |v: &str| u.lock().found = u.read(&json!({ "version": v }));
        publish("99.0.0");
        assert_eq!(u.news(&store).unwrap().as_deref(), Some("99.0.0"));
        store.set_setting("update_skipped", &"99.0.0".into()).unwrap();
        assert_eq!(u.news(&store).unwrap(), None);
        let info = u.info(&store).unwrap();
        assert!(info["skipped"] == true && info["found"]["version"] == "99.0.0");
        publish("99.0.1");
        assert_eq!(u.news(&store).unwrap().as_deref(), Some("99.0.1"));
        assert_eq!(u.info(&store).unwrap()["skipped"], false);
        // A check that already happened does not repeat at once, whatever it found.
        assert!(u.due(&store).unwrap());
        u.lock().looked = Some(Instant::now());
        assert!(!u.due(&store).unwrap());
        drop(store);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn downloads_stay_on_our_own_address() {
        let mut u = Updates::new(true);
        u.base = "https://example.test/x".into();
        let r = u.read(&json!({ "version": "99.0.0", "updates": { TARGET: { "file": "https://evil.test/a", "size": 1 } }, "installers": { TARGET: "../a" } })).unwrap();
        assert_eq!((r.file.as_str(), r.page.as_str()), ("", ""));
        let r = u.read(&json!({ "version": "99.0.0", "updates": { TARGET: { "file": "a-1.update", "size": 1 } }, "installers": { TARGET: "Veilora-99.0.0-windows-setup.exe" } })).unwrap();
        assert_eq!(r.file, "https://example.test/x/a-1.update");
        assert_eq!(r.page, "https://example.test/x/Veilora-99.0.0-windows-setup.exe");
        assert_eq!(r.installer_name, "Veilora-99.0.0-windows-setup.exe");
        assert!(u.read(&json!({ "version": "0.0.1" })).is_none());
    }

    #[test]
    fn installer_download_tracks_bytes_and_renames_atomically() {
        use std::net::TcpListener;
        let payload = vec![b'V'; 256 * 1024];
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let body = payload.clone();
        let srv = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut req = [0u8; 1024];
            let _ = sock.read(&mut req);
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            sock.write_all(head.as_bytes()).unwrap();
            sock.write_all(&body).unwrap();
        });
        let dir = std::env::temp_dir().join(format!("veilora-dl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // SAFETY: isolated unit test setting test temp directory.
        unsafe { std::env::set_var("VEILORA_UPDATES_DIR", &dir) };
        let u = Updates::new(true);
        let url = format!("http://127.0.0.1:{port}/Veilora-99.0.0-windows-setup.exe");
        let path = u.download_file(&url, "Veilora-99.0.0-windows-setup.exe", 0, true).unwrap();
        srv.join().unwrap();
        assert_eq!(path, dir.join("Veilora-99.0.0-windows-setup.exe"));
        assert!(path.is_file());
        assert!(!dir.join("Veilora-99.0.0-windows-setup.exe.part").exists());
        assert_eq!(std::fs::read(&path).unwrap().len(), payload.len());
        let s = u.lock();
        assert_eq!(s.downloaded, payload.len() as u64);
        assert_eq!(s.total, payload.len() as u64);
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
