fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    // Gate on the *target*, not the host: this also runs when a Windows binary
    // is cross-compiled from Linux, where `cfg(windows)` would be false.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_manifest_file("app.manifest");
    res.set("ProductName", "StretchLab");
    res.set(
        "FileDescription",
        "StretchLab - resolution & refresh manager",
    );
    res.set("CompanyName", "StretchLab");
    res.set("LegalCopyright", "MIT licensed");
    if std::path::Path::new("assets/icon.ico").exists() {
        res.set_icon("assets/icon.ico");
    }
    // A missing rc.exe/windres must not break the build: the app self-elevates
    // at runtime, so the manifest is a convenience, not a requirement.
    if let Err(err) = res.compile() {
        println!("cargo:warning=skipped win32 resources ({err})");
    }
}
