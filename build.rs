fn main() {
    winresource::WindowsResource::new().set_icon("icon.ico").compile().unwrap();
    // chime.mp3 is optional (see README): when present it is built into the exe.
    println!("cargo:rerun-if-changed=chime.mp3");
    println!("cargo:rustc-check-cfg=cfg(has_chime)");
    if std::path::Path::new("chime.mp3").exists() {
        println!("cargo:rustc-cfg=has_chime");
    }
}
