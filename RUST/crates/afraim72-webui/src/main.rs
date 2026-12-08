// v2.18.3: a Windows GUI subsystem binary. Without this the executable is a
// console app, so Windows opens a CMD window every time it starts (desktop shell,
// autostart, the afraim72:// handler, or the webui host the CLI spawns).
#![cfg_attr(windows, windows_subsystem = "windows")]

//! afraim72-webui binary — a thin entry point.
//!
//! The serve surface lives in the library (src/lib.rs) so the desktop shell
//! (crates/afraim72-ui) can run it IN-PROCESS and point its WebView2 window at
//! the address it returns. This binary keeps the standalone/headless behaviour
//! identical: same flags, same serve.pid contract, same ExitRequested path.

fn main() {
    std::process::exit(afraim72_webui::run());
}
