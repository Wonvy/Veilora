//! Keeps the server running: starts it, restarts it after a crash, and switches versions.
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::updates::Versions;

pub fn log(home: &Path, text: &str) {
    let file = home.join("veilora.log");
    if fs::metadata(&file).is_ok_and(|m| m.len() > 2_000_000) {
        let _ = fs::remove_file(&file);
    }
    // A full disk must not stop the program.
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(f, "{} {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), text.trim_end());
    }
}

struct Server {
    child: Child,
    stdin: ChildStdin,
}
/// The part that is shared with the window, which has to be able to end the server at any time.
#[derive(Clone, Default)]
pub struct Handle {
    server: Arc<Mutex<Option<Server>>>,
    quitting: Arc<AtomicBool>,
}
impl Handle {
    fn lock(&self) -> MutexGuard<'_, Option<Server>> {
        self.server.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn tell(&self, message: Value) {
        if let Some(s) = self.lock().as_mut() {
            let _ = writeln!(s.stdin, "{message}");
        }
    }
    pub fn quitting(&self) -> bool {
        self.quitting.load(Ordering::SeqCst)
    }
    pub fn quit(&self) {
        self.quitting.store(true, Ordering::SeqCst);
        self.stop();
    }
    /// Asks the server to finish, and insists after a while.
    fn stop(&self) {
        self.tell(json!({ "type": "stop" }));
        let end = Instant::now() + Duration::from_secs(8);
        let mut server = self.lock();
        if let Some(s) = server.as_mut() {
            while Instant::now() < end && matches!(s.child.try_wait(), Ok(None)) {
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = s.child.kill();
            let _ = s.child.wait();
        }
        *server = None;
    }
}

enum Event {
    Ready,
    Failed(String),
    Install(PathBuf),
    RunInstaller(PathBuf),
    Exit,
}
pub struct Host {
    home: PathBuf,
    port: u16,
    versions: Versions,
    failed_update: String,
    handle: Handle,
    /// Counts starts, so that news from an earlier server is ignored.
    run: u64,
    sender: Sender<(u64, Event)>,
    events: Receiver<(u64, Event)>,
    crashes: Vec<Instant>,
}

impl Host {
    pub fn new(home: &Path, port: u16, versions: Versions, handle: Handle) -> Self {
        let (sender, events) = channel();
        Host { home: home.into(), port, failed_update: versions.undone.clone(), versions, handle, run: 0, sender, events, crashes: vec![] }
    }

    /// Starts the server and returns once it answers, or says why it does not.
    pub fn start(&mut self) -> Result<(), String> {
        let (version, exe) = self.versions.prepare().map_err(|e| e.to_string())?;
        log(&self.home, &format!("start {version}"));
        self.run += 1;
        let run = self.run;
        let mut child = veilora_server::util::quiet(Command::new(&exe).arg("--shell"))
            .env("PORT", self.port.to_string()).env("VEILORA_DATA", self.versions.data()).env("VEILORA_UPDATES_DIR", self.versions.dir()).env("VEILORA_UPDATE_FAILED", &self.failed_update)
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let Some(stdin) = stdin else { return Err("no pipe".into()) };
        {
            let mut server = self.handle.lock();
            // Quit may have been chosen just now.
            if self.handle.quitting() {
                let _ = child.kill();
                return Err("quit".into());
            }
            *server = Some(Server { child, stdin });
        }
        self.listen(run, stdout, stderr);

        let end = Instant::now() + Duration::from_secs(90);
        let mut reason = "exit".to_string();
        while let Ok((n, event)) = self.events.recv_timeout(end.saturating_duration_since(Instant::now())) {
            match event {
                _ if n != run => {}
                Event::Failed(code) => reason = code,
                Event::Exit => return Err(reason),
                // Listening is not enough: the pages have to load too, from the version that was asked for.
                Event::Ready if self.answers(&version) => return Ok(()),
                Event::Ready => {
                    self.handle.stop();
                    return Err("no answer".into());
                }
                Event::Install(_) | Event::RunInstaller(_) => {}
            }
        }
        self.handle.stop();
        Err("timeout".into())
    }

    fn listen(&self, run: u64, stdout: Option<impl Read + Send + 'static>, stderr: Option<impl Read + Send + 'static>) {
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            for line in stdout.into_iter().flat_map(|o| BufReader::new(o).lines()).map_while(Result::ok) {
                let m: Value = serde_json::from_str(&line).unwrap_or_default();
                let text = |k: &str| m[k].as_str().unwrap_or("").to_string();
                let event = match m["type"].as_str() {
                    Some("ready") => Event::Ready,
                    Some("failed") => Event::Failed(text("code")),
                    Some("install") => Event::Install(text("file").into()),
                    Some("run_installer") => Event::RunInstaller(text("file").into()),
                    _ => continue,
                };
                let _ = sender.send((run, event));
            }
        });
        let home = self.home.clone();
        std::thread::spawn(move || {
            for line in stderr.into_iter().flat_map(|o| BufReader::new(o).split(b'\n')).map_while(Result::ok) {
                let line = String::from_utf8_lossy(&line);
                if !line.trim().is_empty() {
                    log(&home, &line);
                }
            }
        });
        // The end is noticed by asking, not by the pipes closing: a tunnel started by the server may still hold them.
        let (handle, sender) = (self.handle.clone(), self.sender.clone());
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(200));
                match handle.lock().as_mut().map(|s| s.child.try_wait()) {
                    Some(Ok(None)) => {}
                    _ => break,
                }
            }
            // Whatever it said last is read first.
            std::thread::sleep(Duration::from_millis(100));
            let _ = sender.send((run, Event::Exit));
        });
    }

    fn answers(&self, version: &str) -> bool {
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).build().into();
        let get = |path: &str| agent.get(format!("http://127.0.0.1:{}{path}", self.port)).call().ok()?.body_mut().read_to_string().ok();
        get("/").is_some() && get("/api/boot").and_then(|b| serde_json::from_str::<Value>(&b).ok()).is_some_and(|b| b["version"] == version)
    }

    /// Watches over the running server. Calls `restarted` when pages should be loaded again,
    /// and `exit_app` when an external Windows installer takes over to replace this binary.
    pub fn watch(&mut self, restarted: impl Fn(), exit_app: impl Fn()) -> String {
        while let Ok((run, event)) = self.events.recv() {
            if self.handle.quitting() {
                break;
            }
            let done = match event {
                _ if run != self.run => continue,
                Event::Exit => self.recover(),
                Event::Install(file) => self.install(&file),
                Event::RunInstaller(file) => self.run_installer(&file, &exit_app),
                _ => continue,
            };
            match done {
                Ok(true) => restarted(),
                Ok(false) => {}
                Err(code) => return code,
            }
        }
        "quit".into()
    }

    fn recover(&mut self) -> Result<bool, String> {
        log(&self.home, "server ended");
        self.crashes.retain(|t| t.elapsed() < Duration::from_secs(300));
        self.crashes.push(Instant::now());
        if self.crashes.len() > 5 {
            return Err("crash".into());
        }
        std::thread::sleep(Duration::from_millis(1500));
        self.start().map(|_| true)
    }

    fn run_installer(&mut self, file: &Path, exit_app: &impl Fn()) -> Result<bool, String> {
        let dir = self.versions.dir();
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let valid_ext = if cfg!(windows) { name.ends_with(".exe") } else if cfg!(target_os = "macos") { name.ends_with(".dmg") } else { false };
        if file.parent() != Some(dir.as_path()) || !file.is_file() || !name.starts_with("Veilora-") || !valid_ext {
            log(&self.home, &format!("refused installer path: {}", file.display()));
            self.handle.tell(json!({ "type": "rejected", "code": "update_untrusted" }));
            return Ok(false);
        }
        log(&self.home, &format!("launch installer {}", file.display()));
        #[cfg(windows)]
        let launched = Command::new(file).spawn();
        #[cfg(target_os = "macos")]
        let launched = Command::new("open").arg(file).spawn();
        #[cfg(not(any(windows, target_os = "macos")))]
        let launched: std::io::Result<Child> = Err(std::io::Error::other("unsupported"));
        match launched {
            Ok(_) => {
                #[cfg(windows)]
                {
                    // Stop the server and exit so NSIS can upgrade in-place and automatically relaunch Veilora.
                    self.handle.quit();
                    exit_app();
                    return Err("quit".into());
                }
                #[cfg(not(windows))]
                {
                    let _ = exit_app;
                    self.handle.tell(json!({ "type": "installer_opened" }));
                    Ok(false)
                }
            }
            Err(e) => {
                log(&self.home, &format!("launch installer failed: {e}"));
                self.handle.tell(json!({ "type": "rejected", "code": "update_failed" }));
                Ok(false)
            }
        }
    }

    fn install(&mut self, file: &Path) -> Result<bool, String> {
        let version = match self.versions.unpack(file) {
            Ok(v) => v,
            Err(e) => {
                log(&self.home, &format!("update rejected: {} {}", e.code, e.cause));
                self.handle.tell(json!({ "type": "rejected", "code": e.code }));
                return Ok(false);
            }
        };
        log(&self.home, &format!("update to {version}"));
        self.handle.stop();
        self.failed_update.clear();
        let tried = self.versions.begin(&version).map_err(|e| e.to_string()).and_then(|_| self.start()).and_then(|_| self.versions.confirm().map_err(|e| e.to_string()));
        if let Err(e) = tried {
            if self.handle.quitting() {
                return Err("quit".into());
            }
            log(&self.home, &format!("update failed: {e}"));
            self.handle.stop();
            self.versions.rollback().map_err(|e| e.to_string())?;
            self.failed_update = version;
            self.start()?;
        }
        Ok(true)
    }
}
