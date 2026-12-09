//! R10 language conversion: library core of the former non-Rust project tools.
//!
//! The four bins in this crate are thin CLIs over what lives here or in their own
//! bin module (kept beside `main` where only the CLI needs it):
//! - `a72-gen-strings`           → port of `tools/gen_strings.py` (logic + tests in the bin)
//! - `a72-lt-loopback-multifile` → port of `crates/tools/lt_loopback_multifile.py`
//!   (logic + tests in the bin; it runs the workspace's OWN engine `afraim72-core`)
//! - `a72-build-windows`         → port of `installer/BUILD-ON-WINDOWS.ps1` ([`build_steps`])
//! - `a72-webview2-check`        → port of the `[Code]` section of `installer/AFRAIM72-Setup.iss`
//!   ([`webview2`]; the `.iss` itself stays the Inno Setup config — it now has a tested
//!   Rust mirror here)
//!
//! Shared logic lives in the library so the bins stay thin and the unit tests can run
//! without spawning a process.

pub mod build_steps;
pub mod webview2;
