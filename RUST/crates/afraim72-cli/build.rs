//! v2.18.3 — the logo has to live INSIDE the executable.
//!
//! Until this file existed no binary in the tree carried a Windows icon resource, so
//! Explorer, the Start-menu shortcut, the taskbar button and the uninstall entry all
//! fell back to the generic blank-page icon even though the installer and the tray had
//! the logo. `winresource` compiles `installer/assets/afraim72.ico` into the exe's
//! resource section, which is the one place Windows reads it from.
//!
//! Windows-only on purpose: the crate still builds (as its honest stub) on Linux.

fn main() {
    println!("cargo:rerun-if-changed=../../installer/assets/afraim72.ico");
    println!("cargo:rerun-if-changed=../../installer/app.manifest");
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../installer/assets/afraim72.ico");
        // audit item 10: longPathAware, so >260-char download paths are legal
        res.set_manifest_file("../../installer/app.manifest");
        res.set("ProductName", "AFRAIM72 Download Manager");
        res.set("FileDescription", "AFRAIM72 Download Manager");
        res.set("LegalCopyright", "AFRAIM72");
        res.compile()
            .expect("embedding installer/assets/afraim72.ico into the binary failed");
    }
}
