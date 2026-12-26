//! The server as a program. The window program starts it with `--shell`; without that it can be
//! run by hand, for development and from source.
fn main() {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let port = env("PORT").and_then(|p| p.parse().ok()).unwrap_or(5210);
    let shell = std::env::args().any(|a| a == "--shell");
    veilora_server::run(env("VEILORA_DATA").unwrap_or_else(|| "data".into()).as_ref(), port, shell)
}
