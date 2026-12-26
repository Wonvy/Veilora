fn main() {
    // MinGW adds a manifest of its own, and only its own linker puts up with two of them.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        println!("cargo:rustc-link-arg=-fuse-ld=bfd");
    }
    tauri_build::build()
}
