use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use regex_lite::Regex;
use serde_json::{Value, json};

use crate::util::*;

/// Runs Cloudflare's own `cloudflared` client. The settings live in their own file, not in the
/// database, so that the tunnel token never ends up inside backups.
#[derive(Clone)]
pub struct Remote {
    file: PathBuf,
    port: u16,
    state: Arc<Mutex<State>>,
}
struct State {
    config: Row,
    state: &'static str,
    url: String,
    error: String,
    child: Option<Child>,
    /// Counts starts and stops, so that news from an earlier run is ignored.
    run: u64,
    delay: u64,
}

fn binary() -> Option<String> {
    let mut list = vec![
        "cloudflared", "C:\\Program Files (x86)\\cloudflared\\cloudflared.exe", "C:\\Program Files\\cloudflared\\cloudflared.exe",
        "/opt/homebrew/bin/cloudflared", "/usr/local/bin/cloudflared",
    ];
    let set = std::env::var("VEILORA_CLOUDFLARED").unwrap_or_default();
    if !set.is_empty() {
        list.insert(0, &set);
    }
    let works = |b: &&str| quiet(Command::new(b).arg("--version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())).status().is_ok_and(|s| s.success());
    list.into_iter().find(works).map(str::to_string)
}

/// Whether Cloudflare refused a temporary address because too many were requested.
fn refused(line: &str) -> bool {
    let low = line.to_lowercase();
    low.contains("too many requests") || low.contains("status 429") || low.contains("status_code=\"429")
}
/// Seconds until the next try, and until the one after that. Asking again soon would only prolong a refusal.
fn waits(delay: u64, busy: bool) -> (u64, u64) {
    if busy { (delay.max(600), (delay.max(600) * 2).min(3600)) } else { (delay, (delay * 2).min(300)) }
}

impl Remote {
    pub fn new(dir: &Path, port: u16) -> Self {
        let file = dir.join("remote.json");
        let saved: Option<Value> = fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok());
        let mut config = json!({ "enabled": false, "mode": "quick", "hostname": "", "token": "" }).as_object().cloned().unwrap_or_default();
        if let Some(s) = saved.as_ref().and_then(Value::as_object) {
            config = merged(&config, s);
        }
        let state = State { config, state: "off", url: String::new(), error: String::new(), child: None, run: 0, delay: 5 };
        Remote { file, port, state: Arc::new(Mutex::new(state)) }
    }
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn enabled(&self) -> bool {
        self.lock().config.is_true("enabled")
    }
    pub fn url(&self) -> String {
        self.lock().url.clone()
    }
    #[doc(hidden)]
    pub fn pretend_enabled(&self, on: bool) {
        self.lock().config.insert("enabled".into(), on.into());
    }

    pub fn info(&self) -> Value {
        let installed = binary().is_some();
        let s = self.lock();
        json!({
            "service": format!("http://localhost:{}", self.port), "enabled": s.config.is_true("enabled"), "mode": s.config.s("mode"), "hostname": s.config.s("hostname"),
            "has_token": !s.config.s("token").is_empty(), "installed": installed, "state": s.state, "url": s.url, "error": s.error,
        })
    }

    pub fn configure(&self, body: &Value) -> Res<()> {
        let b = obj(body)?;
        let mode = one_of(b.at("mode"), &["quick", "named"], "mode")?;
        let hostname = text(b, "hostname", 200)?.to_lowercase();
        let hostname = hostname.trim_start_matches("https://").trim_start_matches("http://").split('/').next().unwrap_or("").to_string();
        // People paste the whole "cloudflared service install eyJ..." line; the token is its last word.
        let pasted = text(b, "token", 4000)?;
        let token = pasted.split_whitespace().last().map_or_else(|| self.lock().config.s("token").to_string(), str::to_string);
        let enabled = b.is_true("enabled");
        if enabled && mode == "named" {
            let host = Regex::new(r"^([a-z0-9-]+\.)+[a-z]{2,}$").map_err(AppError::internal)?;
            if !host.is_match(&hostname) {
                return Err(field("invalid_field", "hostname"));
            }
            if token.is_empty() {
                return Err(field("required_field", "token"));
            }
        }
        if enabled && binary().is_none() {
            return Err(fail("no_cloudflared"));
        }
        let config = json!({ "enabled": enabled, "mode": mode, "hostname": hostname, "token": token });
        let mut open = fs::OpenOptions::new();
        open.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
        std::io::Write::write_all(&mut open.open(&self.file)?, config.to_string().as_bytes())?;
        self.stop();
        let mut s = self.lock();
        s.config = config.as_object().cloned().unwrap_or_default();
        s.delay = 5;
        drop(s);
        self.start();
        Ok(())
    }

    pub fn start(&self) {
        if !self.enabled() {
            return;
        }
        let bin = binary();
        let mut s = self.lock();
        if !s.config.is_true("enabled") || s.child.is_some() {
            return;
        }
        s.run += 1;
        (s.url, s.error) = Default::default();
        let Some(bin) = bin else {
            (s.state, s.error) = ("error", "cloudflared".into());
            return;
        };
        let named = s.config.s("mode") == "named";
        let mut cmd = Command::new(bin);
        cmd.args(["tunnel", "--no-autoupdate"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        if named {
            cmd.arg("run").env("TUNNEL_TOKEN", s.config.s("token"));
        } else {
            cmd.args(["--url", &format!("http://127.0.0.1:{}", self.port)]);
        }
        s.state = "starting";
        match quiet(&mut cmd).spawn() {
            Ok(mut child) => {
                let out = child.stderr.take();
                s.child = Some(child);
                let (me, run) = (self.clone(), s.run);
                std::thread::spawn(move || me.follow(run, named, out));
            }
            Err(e) => {
                let run = s.run;
                drop(s);
                self.ended(run, e.to_string());
            }
        }
    }

    /// Reads what cloudflared reports until it ends.
    fn follow(&self, run: u64, named: bool, out: Option<std::process::ChildStderr>) {
        let quick = Regex::new(r"https://[a-z0-9-]+\.trycloudflare\.com").expect("valid pattern");
        let (mut problem, mut connected) = ("exited".to_string(), false);
        for line in out.into_iter().flat_map(|o| BufReader::new(o).split(b'\n')).map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line);
            let low = line.to_lowercase();
            if !named && refused(&line) {
                problem = "busy".into();
            } else if problem != "busy" && (line.contains("ERR") || low.contains("error") || low.contains("failed")) {
                // Without the time at the start of the line.
                problem = line.split_once("Z ").map_or(line.as_ref(), |x| x.1).trim().to_string();
            }
            connected |= low.contains("registered tunnel connection");
            let mut s = self.lock();
            if s.run != run {
                return;
            }
            if !named && s.url.is_empty() {
                s.url = quick.find(&line).map_or(String::new(), |m| m.as_str().to_string());
            }
            if connected && s.state != "online" {
                if named {
                    s.url = format!("https://{}", s.config.s("hostname"));
                }
                if !s.url.is_empty() {
                    (s.state, s.delay) = ("online", 5);
                }
            }
        }
        self.ended(run, problem);
    }

    fn ended(&self, run: u64, problem: String) {
        let mut s = self.lock();
        if s.run != run {
            return;
        }
        if let Some(mut c) = s.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        (s.state, s.url, s.error) = ("error", String::new(), problem.chars().take(300).collect());
        let (wait, next) = waits(s.delay, problem == "busy");
        s.delay = next;
        drop(s);
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(wait));
            if me.lock().run == run {
                me.start();
            }
        });
    }

    pub fn stop(&self) {
        let mut s = self.lock();
        s.run += 1;
        if let Some(mut c) = s.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        (s.state, s.url, s.error) = ("off", String::new(), String::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_waits_longer_than_a_lost_connection() {
        assert!(refused("ERR quick tunnel provisioning failed with status 429"));
        assert!(refused("ERR Error unmarshaling QuickTunnel response status_code=\"429 Too Many Requests\""));
        assert!(!refused("ERR failed to dial port 4290"));
        assert_eq!(waits(5, false), (5, 10));
        assert_eq!(waits(300, false), (300, 300));
        assert_eq!(waits(5, true), (600, 1200));
        assert_eq!(waits(3600, true), (3600, 3600));
    }
}
