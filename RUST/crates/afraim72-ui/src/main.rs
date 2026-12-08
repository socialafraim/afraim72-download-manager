// v2.18.3: a Windows GUI subsystem binary. Without this the executable is a
// console app, so Windows opens a CMD window every time it starts (desktop shell,
// autostart, the afraim72:// handler, or the webui host the CLI spawns).
#![cfg_attr(windows, windows_subsystem = "windows")]

//! afraim72-ui — the desktop shell (tao window + WebView2 through wry).
//!
//! What this binary is: a real Windows program that owns the window, the tray,
//! the single-instance guard, autostart, the clipboard watcher, the completion
//! notifications and the native file/folder dialogs — and hosts the approved UI
//! kit inside a WebView2 window. The page it loads is served by
//! `afraim72-webui` running IN-PROCESS (see `afraim72_webui::serve`), so every
//! control in the window reaches the same `POST /rpc` dispatcher the browser
//! surface uses. No download logic, no settings logic and no torrent logic lives
//! in this crate.
//!
//! What this binary is NOT: a reimplementation of the engine, and not a second
//! process manager. There is one process, one engine, one serve.pid.
//!
//! Honesty note (Section 25): the shell sources are compile-verified for
//! `x86_64-pc-windows-msvc` but the visual/behavioural check of a real window is
//! a Windows run (BUILD-ON-WINDOWS.md). The non-Windows build stays the honest
//! stub it always was.

fn main() {
    #[cfg(windows)]
    {
        std::process::exit(desktop::run());
    }
    #[cfg(not(windows))]
    {
        eprintln!(
            "afraim72-ui desktop shell: Windows-only surface (tao + wry + WebView2).\n\
             On this platform use afraim72-webui (browser UI) or afraim72-cli (headless)."
        );
        std::process::exit(3);
    }
}

#[cfg(windows)]
mod autostart;
#[cfg(windows)]
mod clipboard;
#[cfg(windows)]
mod config;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod dialogs;
#[cfg(windows)]
mod single_instance;
#[cfg(windows)]
mod tray;
