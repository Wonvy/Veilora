fn main() {
    // The web pages are built into the program; an empty folder keeps `cargo check` working before they exist.
    let _ = std::fs::create_dir_all("../web/dist");
    println!("cargo:rerun-if-changed=../web/dist");
    println!("cargo:rerun-if-changed=../package.json");
    let pkg = std::fs::read_to_string("../package.json").expect("package.json");
    let read = |key: &str| pkg.split(&format!("\"{key}\": \"")).nth(1).and_then(|s| s.split('"').next()).unwrap_or("").to_string();
    // The one place where the version is written down. The variable is for trying out updates.
    println!("cargo:rerun-if-env-changed=VEILORA_VERSION");
    println!("cargo:rustc-env=VEILORA_VERSION={}", std::env::var("VEILORA_VERSION").unwrap_or_else(|_| read("version")));
    // "updates": "https://..." is the public address of the R2 folder.
    println!("cargo:rustc-env=VEILORA_UPDATES_BASE={}", read("updates").trim_end_matches('/'));
}
