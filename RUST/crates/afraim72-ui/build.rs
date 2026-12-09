//! R8: one Windows resource per binary — the product icon (owner defect #7: the
//! icon must live INSIDE the exe, which every shortcut and the uninstall entry
//! read) and the application manifest (longPathAware + UTF-8 code page, audit
//! D-10). Best-effort by design: when the resource toolchain is absent the
//! build prints a warning and continues — never a hard failure from tooling.

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // absolute paths: the resource script is written into the build OUT_DIR, so
    // a relative icon path would resolve there and miss the file
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let icon = root.join("../../installer/assets/afraim72.ico");
    let manifest = root.join("../../installer/assets/app.manifest");
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed={}", manifest.display());
    let mut res = winresource::WindowsResource::new();
    if icon.exists() {
        res.set_icon(icon.to_string_lossy().as_ref());
    } else {
        println!(
            "cargo:warning=icon not found at {}; the exe carries no icon this build",
            icon.display()
        );
    }
    if manifest.exists() {
        res.set_manifest_file(manifest.to_string_lossy().as_ref());
    } else {
        println!(
            "cargo:warning=manifest not found at {}; long paths stay code-only this build",
            manifest.display()
        );
    }
    if let Err(e) = res.compile() {
        println!("cargo:warning=Windows resource embedding skipped ({e}) — icon/manifest not embedded this build");
    }
}
