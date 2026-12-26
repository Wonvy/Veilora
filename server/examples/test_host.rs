//! The real server with handles for the tests in server/test. Never part of an installer:
//! a request may name its own sender address here, and commands arrive on stdin.
use std::io::BufRead;
use std::sync::Arc;

use serde_json::json;
use veilora_server::{app, serve, tell};

fn main() {
    let dir = std::env::args().nth(1).expect("a data folder");
    let rt = tokio::runtime::Runtime::new().unwrap();
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let app = Arc::new(app::App::new(dir.as_ref(), 5210, false).unwrap());
    let routes: Vec<String> = app::ROUTES.iter().map(|r| format!("{} {}", r.method, r.path)).collect();
    tell(json!({ "port": listener.local_addr().unwrap().port(), "routes": routes }));
    let a = app.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            match line.as_str() {
                "tick" => a.tick(),
                "backup" => drop(a.backup_now()),
                "remote on" => a.remote.pretend_enabled(true),
                "remote off" => a.remote.pretend_enabled(false),
                _ => break,
            }
            tell(json!({ "done": line }));
        }
        a.stop()
    });
    rt.block_on(serve(app, listener, |h, ip| h.get("x-test-ip").and_then(|v| v.to_str().ok()?.parse().ok()).unwrap_or(ip))).unwrap();
}
