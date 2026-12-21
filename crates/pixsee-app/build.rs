fn main() {
    let icon =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons/pixsee.ico");
    println!("cargo:rerun-if-changed={}", icon.display());

    // Embed the Windows PE icon so Explorer / taskbar / Alt-Tab show PixSee branding.
    // `packager.toml` icons only apply to installers — cargo build needs this resource step.
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon(icon.to_str().expect("icon path must be UTF-8"));
        res.set("ProductName", "PixSee");
        res.set("FileDescription", "PixSee Image Viewer");
        res.set("LegalCopyright", "PixSee Contributors");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winres failed to embed icon: {err}");
        }
    }
}
