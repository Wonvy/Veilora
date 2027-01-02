//! The whole server: database, rules of the shop, web pages. Used by the desktop program and by
//! `veilora-server`, which runs the same thing without a window.
pub mod app;
mod auth;
mod backup;
mod customers;
pub mod db;
mod excel;
mod fittings;
mod goods;
mod http;
mod merge;
mod orders;
mod partners;
mod photos;
mod pinyin;
mod remote;
mod reports;
pub mod updates;
pub mod util;

use std::io::BufRead;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

pub use http::{Request, serve};
pub use updates::tell;

pub const VERSION: &str = env!("VEILORA_VERSION");

/// Runs until told to stop. With `shell` the program window is at the other end of stdin and
/// stdout, one JSON message per line; when it goes away, so does the server.
pub fn run(data: &Path, port: u16, shell: bool) -> ! {
    let give_up = |code: &str, text: String| -> ! {
        eprintln!("{text}");
        if shell {
            tell(json!({ "type": "failed", "code": code }));
        }
        std::process::exit(1)
    };
    let rt = tokio::runtime::Runtime::new().expect("a runtime");
    // Before the data is touched: a second copy must not work on the same files.
    let listener = match rt.block_on(tokio::net::TcpListener::bind(("0.0.0.0", port))) {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => give_up("port", format!("端口 {port} 已被占用，系统可能已经在运行。 / Port {port} is in use; the system may already be running.")),
        Err(e) => give_up("error", e.to_string()),
    };
    let app = match app::App::new(data, port, shell) {
        Ok(a) => Arc::new(a),
        Err(e) => give_up("error", format!("{}: {}", e.code, e.cause)),
    };
    eprintln!("\n  Veilora {VERSION}\n  本机 / This computer:  http://localhost:{port}");
    for ip in app::lan_addresses() {
        eprintln!("  局域网 / Network:      http://{ip}:{port}");
    }
    let a = app.clone();
    std::thread::spawn(move || {
        a.remote.start();
        std::thread::sleep(Duration::from_secs(5));
        loop {
            a.tick();
            std::thread::sleep(Duration::from_secs(600));
        }
    });
    if shell {
        let a = app.clone();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                let m: Value = serde_json::from_str(&line).unwrap_or_default();
                match m["type"].as_str() {
                    Some("rejected") => a.updates.rejected(m["code"].as_str().unwrap_or("update_failed")),
                    Some("installer_opened") => a.updates.installer_opened(),
                    Some("stop") => break,
                    _ => {}
                }
            }
            a.stop()
        });
    }
    let a = app.clone();
    rt.spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            tokio::task::spawn_blocking(move || a.stop());
        }
    });
    if shell {
        tell(json!({ "type": "ready" }));
    }
    let e = rt.block_on(serve(app, listener, |_, ip| ip));
    give_up("error", format!("{e:?}"))
}
