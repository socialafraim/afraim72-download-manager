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

    // 3c. The two things the window cannot do itself are the shell's: touch the registry.
    //     A request is answered on its own thread, so a slow or blocked registry write can
    //     never stall the UI thread, and a refusal is said on the tray as well as stderr:
    //     the settings row would otherwise show a change that did not happen.
    let (req_tx, req_rx) = std::sync::mpsc::channel::<afraim72_native_ui::ShellRequest>();
    std::thread::spawn(move || {
        for req in req_rx {
            let afraim72_native_ui::ShellRequest::SetAutostart(on) = req;
            match crate::autostart::set_enabled(on) {
                Ok(()) => eprintln!(
                    "afraim72: start with Windows {}",
                    if on { "enabled" } else { "disabled" }
                ),
                Err(e) => {
                    eprintln!("afraim72: the Run key was not written: {e}");
                    crate::tray::notify(
                        "AFRAIM72",
                        &format!("لم يُكتب إعداد البدء مع Windows: {e}"),
                    );
                }
            }
        }
    });

    // 4. The engine, in this process.
    let torrents = Arc::new(TorrentManager::new(16));
    let (engine, boot_error) = match DownloadEngine::new(data_dir.clone(), events.clone()) {
        Ok(e) => (Some(Arc::new(Mutex::new(e))), None),
        Err(e) => (None, Some(e)),
    };
    torrents.set_events(events);

    // 5. What the engine remembers about language and theme, then the window.
    let (lang, theme, start_with_windows) = match &engine {
        Some(e) => {
            let g = e.lock().unwrap();
            (
                g.settings.language.clone(),
                g.settings.theme.clone(),
                g.settings.start_with_windows,
            )
        }
        None => ("en".to_string(), "dark".to_string(), false),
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

    // The registry follows the engine's stored setting, once, at boot: the setting is the
    // one source of truth and HKCU is what has to match it. The shell never writes the
    // setting back; it owns the registry, the engine owns the boolean.
    match crate::autostart::set_enabled(start_with_windows) {
        Ok(()) => eprintln!(
            "afraim72: start with Windows is {} (matched to the stored setting)",
            if start_with_windows { "on" } else { "off" }
        ),
        Err(e) => {
            eprintln!("afraim72: the Run key was not matched to the stored setting: {e}");
            crate::tray::notify("AFRAIM72", &format!("لم يُطابق إعداد البدء مع Windows: {e}"));
        }
    }

    let result = run_window(engine, torrents, catalog, lang, theme, prefs, rx, req_tx);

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

/// `--autostart` is what `autostart::set_enabled` writes into the HKCU Run value, and
/// `--hidden` is the same request typed by hand. Either one means: come up in the tray
/// with no window on screen. Without this the app would open a window at every login.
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
