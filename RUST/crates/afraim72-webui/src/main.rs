//! afraim72-webui binary — a thin entry point.
//!
//! The serve surface lives in the library (src/lib.rs) so the desktop shell
//! (crates/afraim72-ui) can run it IN-PROCESS and point its WebView2 window at
//! the address it returns. This binary keeps the standalone/headless behaviour
//! identical: same flags, same serve.pid contract, same ExitRequested path.

fn main() {
    std::process::exit(afraim72_webui::run());
}
