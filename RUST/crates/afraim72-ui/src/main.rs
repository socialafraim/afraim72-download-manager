//! afraim72-ui — the desktop shell (tao + wry + tray).
//!
//! STATUS (honest, per Section 25 of the master directive): PREPARED – NOT VERIFIED in
//! this sandbox. The full desktop shell sources live in the owner's tree (gate PASS with
//! 4 UI tests on Windows); this sandbox has no display and no GTK/WebKit system
//! libraries, so the shell binary here is an honest stub that explains how to build the
//! real one. The WebUI (afraim72-webui) is the verified live surface in this environment.

// R8 (owner defect #1): the desktop surface is a GUI binary — no console flash.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    {
        desktop::run();
    }
    #[cfg(not(windows))]
    {
        eprintln!(
            "afraim72-ui desktop shell: PREPARED – NOT VERIFIED on this platform.\n\
             The full tao+wry+tray shell builds where the GUI stack exists\n\
             (Windows 10/11 primary per owner decision D11). Use afraim72-webui\n\
             for the live browser surface, or afraim72-cli for headless runs."
        );
        std::process::exit(3);
    }
}

#[cfg(windows)]
mod desktop {
    // The real shell body is restored here when building on Windows with the GUI stack;
    // see the owner's tree (123456/RUST) and the a72:// asset contract in
    // AFRAIM72-ALL-IN-ONE-V2-RUST.md. This keeps the crate compilable and the surface
    // honest instead of shipping a broken window.
    pub fn run() {
        eprintln!(
            "desktop shell: restore the full tao+wry body from the owner tree before shipping"
        );
        std::process::exit(3);
    }
}
