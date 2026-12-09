#![cfg_attr(windows, windows_subsystem = "windows")]

//! afraim72-native — the interface on its own, without the Windows shell.
//!
//! The shipped application is `afraim72.exe` (crate `afraim72-ui`): it owns the process,
//! boots the engine, keeps one instance, registers autostart, watches the clipboard, puts
//! the tray icon in the notification area and then calls `run_window` in this crate.
//!
//! This binary exists for the work in between: the screens can be run alone, with their
//! own engine, without a tray icon and without a shell. The channel it hands over is
//! created and dropped here, so nothing can arrive on it — which is exactly the truth
//! about a window with no shell behind it. It must not grow a second copy of the boot
//! sequence: if this file starts to look like `afraim72-ui/src/shell.rs`, one of the two
//! is wrong.

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use afraim72_core::app_events::AppEvents;
use afraim72_core::download_engine::DownloadEngine;
use afraim72_core::torrent_manager::TorrentManager;
use afraim72_native_ui::i18n::Catalog;
use afraim72_native_ui::{run_window, ShellPrefs};

fn main() -> Result<(), String> {
    let data_dir = std::env::var_os("AFRAIM72_DATA_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(afraim72_core::paths::data_dir);

    let events = Arc::new(AppEvents::default());
    let torrents = Arc::new(TorrentManager::new(16));
    let (engine, boot_error) = match DownloadEngine::new(data_dir.clone(), events.clone()) {
        Ok(e) => (Some(Arc::new(Mutex::new(e))), None),
        Err(e) => (None, Some(e)),
    };
    torrents.set_events(events);

    let (lang, theme_name) = match &engine {
        Some(e) => {
            let g = e.lock().unwrap();
            (g.settings.language.clone(), g.settings.theme.clone())
        }
        None => ("en".to_string(), "dark".to_string()),
    };

    // The interface has one place for an engine that did not start: `engine_online`.
    // The reason itself has no field on the trait, so it goes to the log instead of
    // being dropped or invented into a screen.
    if let Some(err) = &boot_error {
        eprintln!("afraim72: engine did not start: {err}");
    }

    let lang = std::env::var("AFRAIM72_UI_LANG").unwrap_or(lang);
    let lang = if lang.is_empty() {
        "en".to_string()
    } else {
        lang
    };

    // The crate keeps assets/en.json as a dev fixture only; it is deliberately not
    // compiled into the binary. The shipped strings come from the core catalogue.
    let mut catalog = Catalog::default();
    catalog.load_into(&data_dir.join("lang"));

    let theme_name = if theme_name.is_empty() {
        "dark".to_string()
    } else {
        theme_name
    };

    // No shell in this binary: the sending half is dropped before the window opens, so
    // the window's shell channel is closed from its first frame and it has to cope.
    let (_shell_tx, shell_rx) = channel();
    // This binary has no shell either: the request receiver is dropped, so every
    // autostart request is refused and the settings row puts its stored value back
    // instead of showing a registry change that did not happen.
    let (req_tx, _req_rx) = channel();

    run_window(
        engine,
        torrents,
        catalog,
        lang,
        theme_name,
        ShellPrefs::default(),
        shell_rx,
        req_tx,
    )
}
