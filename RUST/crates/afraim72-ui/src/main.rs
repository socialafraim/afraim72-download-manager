//! afraim72-ui — the Windows shell around the iced interface.
//!
//! What this binary is: the shipped desktop program (`afraim72.exe`). It owns the
//! single-instance guard, the tray icon, autostart, the clipboard watcher and the
//! window lifetime — and it boots the engine once, in this process, handing the same
//! handle to the iced interface that `afraim72-native-ui` builds.
//!
//! What it is NOT, since the switchover (owner decision Dec 9 2026, 08:55):
//!   * not a WebView2 host — the wry window and the `shell.js` IPC bridge are gone;
//!   * not an HTTP client — the interface calls the engine in process, through the
//!     same `browser_api` functions the page's dispatcher answered;
//!   * not a second copy of the screens — every screen belongs to `afraim72-native-ui`.
//!
//! Event loop (the one design decision this shell makes): iced owns the loop, because
//! its window and its winit loop must live on the main thread. Nothing here tries to
//! own a loop of its own:
//!   * the tray runs on its own thread with a hidden window and its own message pump
//!     (that is what `Shell_NotifyIconW` needs), and posts `ShellEvent`s;
//!   * the single-instance activation watcher waits on a named event and posts
//!     `ShellEvent::Show`;
//!   * the clipboard watcher polls and posts `ShellEvent::ClipboardUrl`.
//!
//! All three talk to the window over one `std::sync::mpsc` channel that the iced
//! application receives as a subscription. The shell never blocks on the window and the
//! window never reaches into the shell's threads.
//!
//! Honesty note: these sources are compile-verified for `x86_64-pc-windows-msvc` only by
//! the Windows CI job; this sandbox has no Rust toolchain and no Windows, so the shell is
//! NOT built or run here. The visual/behavioural check of the real window is
//! BUILD-ON-WINDOWS.md, gate G3.

#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    {
        std::process::exit(shell::run());
    }
    #[cfg(not(windows))]
    {
        eprintln!(
            "afraim72-ui desktop shell: Windows-only surface (tray, single instance, autostart,\n\
             clipboard watcher). The window is the iced interface from afraim72-native-ui.\n\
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
mod shell;
#[cfg(windows)]
mod single_instance;
#[cfg(windows)]
mod tray;
