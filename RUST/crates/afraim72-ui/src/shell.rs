//! The shell body: one instance, one engine, one window.
//!
//! Order matters here and is the whole design:
//!   1. the single-instance guard decides whether this process owns the app;
//!   2. the channel is created before any thread that posts on it;
//!   3. the tray, the activation watcher and the clipboard watcher start as threads —
//!      none of them owns an event loop;
//!   4. the engine boots once, in this process;
//!   5. the iced interface is handed the engine handle and the receiving end of the
//!      channel, and it owns the loop from there;
//!   6. when it returns, the tray icon is put away and the shell's own preferences are
//!      written.
//!
//! Nothing in this file draws a screen: every screen belongs to `afraim72-native-ui`.

use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use afraim72_core::app_events::{AppEvent, AppEvents};
use afraim72_core::download_engine::DownloadEngine;
use afraim72_core::torrent_manager::TorrentManager;
use afraim72_native_ui::i18n::Catalog;
use afraim72_native_ui::{run_window, ShellEvent, ShellPrefs};

use crate::config::DesktopConfig;

pub fn run() -> i32 {
    // 1. One instance, one engine over one data dir. The second launch raises the first
    //    window and leaves; it must not start a second engine.
    let _guard = match crate::single_instance::acquire() {
        crate::single_instance::Acquired::Already => {
            crate::single_instance::signal_activation();
            return 0;
        }
        crate::single_instance::Acquired::First(guard) => guard,
    };

    // 2. Data folder, and the preferences the ENGINE has no key for (desktop.json).
    let data_dir = std::env::var_os("AFRAIM72_DATA_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(afraim72_core::paths::data_dir);
    let config = DesktopConfig::load(&data_dir);

    // 3. The one channel every shell thread talks to the window through.
    let (tx, rx) = std::sync::mpsc::channel::<ShellEvent>();

    crate::tray::spawn(tx.clone());
    {
        let tx = tx.clone();
        crate::single_instance::watch_activation(move || {
            let _ = tx.send(ShellEvent::Show);
        });
    }
    crate::clipboard::start(
        tx.clone(),
        Arc::new(AtomicBool::new(config.clipboard_monitor)),
    );

    // 3b. The engine's own event bus, subscribed BEFORE the engine exists so that no
    //     event published during boot is missed. This is the same bus the page's shell
    //     read: hide-to-tray and exit requests become window commands, and a finished or
    //     failed download raises the tray balloon the user asked for.
    let events = Arc::new(AppEvents::default());
    watch_engine_events(events.clone(), tx.clone(), config.notify_on_complete);

    // The window owns the receiving end; dropping our copy here means the channel closes
    // when the window is done with it, not a moment later.
    drop(tx);

    // 4. The engine, in this process.
    let torrents = Arc::new(TorrentManager::new(16));
    let (engine, boot_error) = match DownloadEngine::new(data_dir.clone(), events.clone()) {
        Ok(e) => (Some(Arc::new(Mutex::new(e))), None),
        Err(e) => (None, Some(e)),
    };
    torrents.set_events(events);

    // 5. What the engine remembers about language and theme, then the window.
    let (lang, theme) = match &engine {
        Some(e) => {
            let g = e.lock().unwrap();
            (g.settings.language.clone(), g.settings.theme.clone())
        }
        None => ("en".to_string(), "dark".to_string()),
    };
    let lang = std::env::var("AFRAIM72_UI_LANG")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if lang.is_empty() {
                "en".to_string()
            } else {
                lang
            }
        });
    let theme = if theme.is_empty() {
        "dark".to_string()
    } else {
        theme
    };

    let mut catalog = Catalog::default();
    catalog.load_into(&data_dir.join("lang"));

    let prefs = ShellPrefs {
        close_to_tray: config.close_to_tray,
        notify_on_complete: config.notify_on_complete,
        start_hidden: launched_hidden(),
    };

    // An engine that did not start is said out loud twice: on stderr for a console run,
    // and on the tray so a user who started the app by double-click sees it. The reason
    // itself never becomes a number on a screen.
    if let Some(err) = &boot_error {
        eprintln!("afraim72: the engine did not start: {err}");
        crate::tray::notify("AFRAIM72", &format!("المحرك لم يبدأ: {err}"));
    }

    let result = run_window(engine, torrents, catalog, lang, theme, prefs, rx);

    // 6. Put the icon away and persist what the shell owns.
    crate::tray::remove();
    if let Err(e) = config.save() {
        eprintln!("afraim72: desktop.json was not written: {e}");
    }

    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("afraim72: the window did not open: {e}");
            1
        }
    }
}

/// `--autostart` is the switch a Run entry would pass, and `--hidden` is the same request
/// typed by hand. Either one means: come up in the tray with no window on screen. The
/// engine's autostart writer (`afraim72_core::autostart::apply`) currently writes the
/// command line WITHOUT this switch, so today a login opens a window; that is shipped
/// behaviour, not this function's bug.
fn launched_hidden() -> bool {
    std::env::args().any(|a| a == "--autostart" || a == "--hidden")
}

/// Engine events → window commands and tray balloons.
///
/// A plain thread, not a second event loop: `AppEvents` hands out an `mpsc` receiver and
/// this thread only maps one queue onto another. Every branch below is a request the
/// engine publishes and cannot serve itself — it owns no window and no tray icon.
fn watch_engine_events(events: Arc<AppEvents>, tx: Sender<ShellEvent>, notify_on_complete: bool) {
    let rx = events.subscribe();
    std::thread::spawn(move || {
        for ev in rx {
            match ev {
                // The page asked for these two through the same bus (extension
                // "hideToTray" / "exitApp"). The window honours them as commands.
                AppEvent::HideRequested => {
                    let _ = tx.send(ShellEvent::Hide);
                }
                AppEvent::ExitRequested => {
                    let _ = tx.send(ShellEvent::Quit);
                }
                AppEvent::ItemFinished { path, .. } => {
                    if !notify_on_complete {
                        continue;
                    }
                    let name = std::path::Path::new(&path)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.clone());
                    crate::tray::notify("اكتمل التنزيل", &name);
                }
                // The failed event carries the item id, not a file name: the id is what
                // the engine knows, so the balloon names it rather than inventing a name
                // that may never have existed.
                AppEvent::ItemFailed { id, .. } => {
                    if !notify_on_complete {
                        continue;
                    }
                    crate::tray::notify("فشل التنزيل", &id);
                }
                _ => {}
            }
        }
    });
}
