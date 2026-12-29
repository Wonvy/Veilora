fn main() {
    // MinGW adds a manifest of its own, and only its own linker puts up with two of them.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        println!("cargo:rustc-link-arg=-fuse-ld=bfd");
    }
    let commands = tauri_build::AppManifest::new().commands(&["autostart"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands)).expect("the build script of Tauri");
}
