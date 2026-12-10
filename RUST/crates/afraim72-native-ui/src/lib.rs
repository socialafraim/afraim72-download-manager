//! afraim72-native-ui — the interface, in Rust, as a library the desktop shell hosts.
//!
//! Owner decision (Dec 9 2026, 08:55): the interface is Rust. It replaces the WebView2
//! page, not the engine: every call goes through `afraim72_core::browser_api`, the same
//! functions `afraim72-webui`'s HTTP dispatcher answers.
//!
//! Since the switchover this crate is a LIBRARY as well as a binary:
//!   * `afraim72.exe` (crate `afraim72-ui`) boots the engine and the shell, then calls
//!     `run_window` here and hands over the engine handle and the shell's event channel;
//!   * `afraim72-native.exe` still exists so the interface can be run on its own while
//!     the screens are being finished — it boots its own engine and passes a channel
//!     nobody writes to, which is exactly what a window without a shell is.
//!
//! The screens, their message type and their element type live in `view.rs`; the engine
//! adapter that answers them lives in `engine_source.rs`. This file is the seam.

pub use afraim72_core::i18n;
mod engine_source;
mod view;

pub use engine_source::{host_of, progress_of, state_name, EngineSource};

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use afraim72_core::download_engine::DownloadEngine;
use afraim72_core::torrent_manager::TorrentManager;

use crate::i18n::Catalog;

/// The version the About row shows. Read from the crate metadata that the workspace
/// version feeds (0.1.0), never typed into the source.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub use crate::view::{ShellEvent, ShellPrefs};

/// Open the window on the engine the shell booted, and stay until it closes.
///
/// `engine` is `None` when the engine refused to start: the interface has one place for
/// that (`Source::engine_online`), and it must show the app as offline rather than
/// pretend. `events` is the shell's channel; the application subscribes to it.
/// Drive the engine: collect finished segments, publish progress, assemble, move queues on.
///
/// `DownloadEngine::tick` is the engine's pump and its documentation says the host loop calls
/// it every few hundred milliseconds. `afraim72-webui` has that loop; the native window did
/// not, so a download added from it opened its connections and wrote bytes to disk while the
/// engine's own counters stayed at 0: the row sat at 0 %, never reached Assembling or
/// Completed, and the file was never put together. The window refreshes what it paints from
/// `items()` every second, but reading is not pumping. One thread, started with the window,
/// at the same 400 ms the web host uses.
pub fn spawn_engine_pump(engine: Arc<Mutex<DownloadEngine>>) {
    std::thread::Builder::new()
        .name("engine-pump".into())
        .spawn(move || loop {
            {
                // A poisoned lock is still a lock: the pump keeps the engine moving rather
                // than leaving every row frozen because one caller panicked.
                let mut e = engine.lock().unwrap_or_else(|p| p.into_inner());
                let _ = e.tick();
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
        })
        .expect("the engine pump thread starts");
}

pub fn run_window(
    engine: Option<Arc<Mutex<DownloadEngine>>>,
    torrents: Arc<TorrentManager>,
    catalog: Catalog,
    lang: String,
    theme: String,
    prefs: ShellPrefs,
    events: Receiver<ShellEvent>,
) -> Result<(), String> {
    if let Some(e) = &engine {
        spawn_engine_pump(e.clone());
    }
    view::run(
        Box::new(EngineSource::new(engine, torrents)),
        catalog,
        lang,
        theme,
        prefs,
        events,
    )
    .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Tests — the rules that keep the panel honest
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use afraim72_core::models::{DownloadItem, DownloadState};

    #[test]
    fn the_version_is_read_not_typed() {
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
        assert!(VERSION.starts_with("0.1"), "workspace version is 0.1.0");
    }

    #[test]
    fn every_engine_state_has_the_word_the_view_compares() {
        // The view matches on these exact words for its filter tabs and its row action.
        for (state, word) in [
            (DownloadState::Queued, "Queued"),
            (DownloadState::Probing, "Probing"),
            (DownloadState::Downloading, "Downloading"),
            (DownloadState::Assembling, "Assembling"),
            (DownloadState::Paused, "Paused"),
            (DownloadState::Completed, "Completed"),
            (DownloadState::Failed, "Failed"),
            (DownloadState::Missing, "Missing"),
        ] {
            assert_eq!(state_name(state), word);
            assert!(view::action_for(word).is_some() || word == "Assembling");
        }
    }

    #[test]
    fn a_row_host_comes_from_the_url_or_nowhere() {
        assert_eq!(
            host_of("https://cdn.example.com/a/b.bin"),
            "cdn.example.com"
        );
        assert_eq!(
            host_of("http://user:pw@host.example:8080/x"),
            "host.example"
        );
        // No authority, so no host: the row shows the source kind. The trailing colon
        // is dropped because a lone `magnet:` reads as a typo, not as a host.
        assert_eq!(host_of("magnet:?xt=urn:btih:abc"), "magnet");
        assert_eq!(host_of("https://cdn.example.com:8080/x"), "cdn.example.com");
        assert_eq!(host_of("ftp://host/file"), "host");
        assert_eq!(host_of(""), "");
    }

    #[test]
    fn progress_is_zero_until_the_engine_reports_a_size() {
        let mut item: DownloadItem = serde_json::from_value(serde_json::json!({
            "id": "00000000-0000-0000-0000-000000000001",
            "file_name": "a.bin"
        }))
        .expect("a minimal item loads");
        assert_eq!(progress_of(&item), 0.0);
        item.total_size = 100;
        assert_eq!(progress_of(&item), 0.0);
    }
}
