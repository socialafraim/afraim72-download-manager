//! The desktop shell body: one process, one engine, one window.
//!
//! Startup order matters and is deliberate:
//!   1. single-instance guard (a second launch pokes the first and exits),
//!   2. paths resolved from the exe (portable installs have no registry),
//!   3. the serve surface started IN-PROCESS (same RPC dispatcher as the browser),
//!   4. the frameless window + WebView2 pointed at that server,
//!   5. tray, clipboard watcher, event bridge, activation watch.
//!
//! Shutdown is the same path the bridge's `appExit` uses: publishing
//! `AppEvent::ExitRequested` makes the serve thread pause every active item,
//! save the store, remove serve.pid and exit 0. The tray's خروج and the window's
//! X (when "close to tray" is off) both publish it, so there is exactly one
//! shutdown implementation in the product.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{ResizeDirection, WindowBuilder};
use wry::WebViewBuilder;

use crate::config::DesktopConfig;
use crate::{autostart, clipboard, dialogs, single_instance, tray};

/// Everything that can happen to the window from off the UI thread.
pub enum UserEvent {
    Show,
    Hide,
    Quit,
    Minimize,
    ToggleMaximize,
    Drag,
    Resize(ResizeDirection),
    /// Run this JS in the page (results of native calls, toasts).
    Js(String),
    /// Drain the queue filled by IPC handlers.
    Flush,
    /// A download link the clipboard watcher found.
    ClipboardUrl(String),
}

const SHELL_JS: &str = include_str!("shell.js");

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// A free loopback port: try the preferred one, then walk up. The listener is
/// dropped immediately; `serve()` binds it for real and reports failure.
fn pick_port(preferred: u16) -> u16 {
    for p in preferred..preferred.saturating_add(20) {
        if std::net::TcpListener::bind(("127.0.0.1", p)).is_ok() {
            return p;
        }
    }
    preferred
}

fn show_error(msg: &str) {
    eprintln!("afraim72-ui: {msg}");
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
        let text = wide(msg);
        let cap = wide("AFRAIM72");
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            cap.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

pub fn run() -> i32 {
    // 1 — one instance.
    let _guard = match single_instance::acquire() {
        single_instance::Acquired::First(g) => g,
        single_instance::Acquired::Already => {
            single_instance::signal_activation();
            return 0;
        }
    };

    // 2 — paths. Every one of them comes from afraim72_core::paths, and every failure is
    // reported here: a relative fallback would put the window's data (or the web kit) in a
    // folder nobody looks at, which is exactly how the browser surface used to 404.
    // Same folder as the web server and the CLI, otherwise the window would show an empty
    // list next to a server that already has the downloads.
    let data_dir = match afraim72_core::paths::data_dir() {
        Ok(d) => d,
        Err(e) => {
            show_error(&e);
            return 2;
        }
    };
    let web_dir = match afraim72_core::paths::web_dir() {
        Ok(d) => d,
        Err(e) => {
            show_error(&format!(
                "{e}\n\nThe installer must place index.html and bridge-real.js in the app's web folder."
            ));
            return 2;
        }
    };
    let cfg = DesktopConfig::load(&data_dir);
    let start_hidden = std::env::args().any(|a| a == "--autostart" || a == "--hidden");

    // 3 — the server, in this process.
    let port = pick_port(8080);
    let handle = match afraim72_webui::serve(afraim72_webui::Options {
        hidden: true,
        tray: true,
        own_tray: false, // the shell owns the tray; its menu drives this window
        port,
        data_dir: data_dir.clone(),
        web_dir: web_dir.clone(),
        bridge: true,
        exit_on_request: true,
    }) {
        Ok(h) => h,
        Err(e) => {
            show_error(&format!(
                "AFRAIM72 could not start its local UI server:\n{e}"
            ));
            return 2;
        }
    };
    let events = handle.events.clone();
    let url = format!("http://127.0.0.1:{}/index.html", handle.port);

    // 4 — the window.
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = match WindowBuilder::new()
        .with_title("AFRAIM72 Download Manager")
        .with_inner_size(LogicalSize::new(1500.0, 942.0))
        .with_min_inner_size(LogicalSize::new(1180.0, 720.0))
        .with_decorations(false) // the kit draws its own title bar and winctl row
        .with_resizable(true)
        .with_visible(false) // shown once the page is up — no white flash
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(e) => {
            show_error(&format!("window could not be created:\n{e}"));
            return 2;
        }
    };

    let cfg = Arc::new(Mutex::new(cfg));
    let pending: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let ipc_pending = pending.clone();
    let ipc_proxy = proxy.clone();
    let ipc_cfg = cfg.clone();
    let webview = match WebViewBuilder::new()
        .with_url(url)
        .with_initialization_script(SHELL_JS)
        .with_ipc_handler(move |req: wry::http::Request<String>| {
            if let Some(js) = handle_native(req.body(), &ipc_proxy, &ipc_cfg) {
                if let Ok(mut q) = ipc_pending.lock() {
                    q.push(js);
                }
            }
            let _ = ipc_proxy.send_event(UserEvent::Flush);
        })
        .build(&window)
    {
        Ok(w) => w,
        Err(e) => {
            show_error(&format!(
                "WebView2 could not start:\n{e}\n\nInstall the Microsoft Edge WebView2 runtime."
            ));
            return 2;
        }
    };

    // 5 — tray, activation, clipboard, engine events.
    tray::spawn(proxy.clone());
    {
        let p = proxy.clone();
        single_instance::watch_activation(move || {
            let _ = p.send_event(UserEvent::Show);
        });
    }
    let clipboard_on = Arc::new(AtomicBool::new(
        cfg.lock().map(|c| c.clipboard_monitor).unwrap_or(true),
    ));
    clipboard::start(proxy.clone(), clipboard_on.clone());
    {
        // Engine events → window: hide-to-tray, completion balloons, toasts.
        let p = proxy.clone();
        let notify_on = cfg.clone();
        let rx = events.subscribe();
        std::thread::spawn(move || {
            for ev in rx {
                match ev {
                    afraim72_webui::AppEvent::HideRequested => {
                        let _ = p.send_event(UserEvent::Hide);
                    }
                    afraim72_webui::AppEvent::ItemFinished { path, .. } => {
                        let name = std::path::Path::new(&path)
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| path.clone());
                        let wants = notify_on
                            .lock()
                            .map(|c| c.notify_on_complete)
                            .unwrap_or(true);
                        if wants {
                            tray::notify("اكتمل التنزيل", &name);
                            let _ = p.send_event(UserEvent::Js(format!(
                                "window.__a72shellToast && window.__a72shellToast('اكتمل التنزيل: {}', 'g')",
                                js_escape(&name)
                            )));
                        }
                    }
                    afraim72_webui::AppEvent::ItemFailed { id, error } => {
                        // The failed event carries the item id, not a file name: the id is
                        // what the engine knows, so the balloon names it rather than
                        // inventing a file name that may never have existed.
                        let name = id;
                        let wants = notify_on
                            .lock()
                            .map(|c| c.notify_on_complete)
                            .unwrap_or(true);
                        if wants {
                            tray::notify("فشل التنزيل", &name);
                            let _ = p.send_event(UserEvent::Js(format!(
                                "window.__a72shellToast && window.__a72shellToast('فشل {} — {}', 'err')",
                                js_escape(&name),
                                js_escape(&error)
                            )));
                        }
                    }
                    _ => {}
                }
            }
        });
    }
    // First show: after the page has had a moment to paint.
    if !start_hidden {
        let p = proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(450));
            let _ = p.send_event(UserEvent::Show);
        });
    }

    let window = window;
    let webview = Some(webview);
    let cfg_loop = cfg.clone();

    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Flush) => {
                if let Some(wv) = webview.as_ref() {
                    if let Ok(mut q) = pending.lock() {
                        for js in q.drain(..) {
                            let _ = wv.evaluate_script(&js);
                        }
                    }
                }
            }
            Event::UserEvent(UserEvent::Js(js)) => {
                if let Some(wv) = webview.as_ref() {
                    let _ = wv.evaluate_script(&js);
                }
            }
            Event::UserEvent(UserEvent::Show) => {
                window.set_visible(true);
                window.set_minimized(false);
                window.set_focus();
            }
            Event::UserEvent(UserEvent::Hide) => window.set_visible(false),
            Event::UserEvent(UserEvent::Quit) => {
                events.publish(afraim72_webui::AppEvent::ExitRequested);
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::Minimize) => window.set_minimized(true),
            Event::UserEvent(UserEvent::ToggleMaximize) => {
                window.set_maximized(!window.is_maximized());
            }
            Event::UserEvent(UserEvent::Drag) => {
                let _ = window.drag_window();
            }
            Event::UserEvent(UserEvent::Resize(dir)) => {
                let _ = window.drag_resize_window(dir);
            }
            Event::UserEvent(UserEvent::ClipboardUrl(u)) => {
                if let Some(wv) = webview.as_ref() {
                    let js = format!(
                        "window.__a72shell && window.__a72shell.clipboard({})",
                        serde_json::to_string(&u).unwrap_or_else(|_| "\"\"".into())
                    );
                    let _ = wv.evaluate_script(&js);
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                let to_tray = cfg_loop.lock().map(|c| c.close_to_tray).unwrap_or(true);
                if to_tray {
                    window.set_visible(false);
                } else {
                    events.publish(afraim72_webui::AppEvent::ExitRequested);
                    *control_flow = ControlFlow::Exit;
                }
            }
            _ => {}
        }
    })
}

fn js_escape(s: &str) -> String {
    serde_json::to_string(s)
        .unwrap_or_else(|_| "\"\"".into())
        .trim_matches('"')
        .replace('\\', "")
}

/// Native commands from the page (`window.__a72shell.call`). Each returns the
/// JSON value the page's promise resolves with.
fn handle_native(
    body: &str,
    proxy: &tao::event_loop::EventLoopProxy<UserEvent>,
    cfg: &Arc<Mutex<DesktopConfig>>,
) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let id = v
        .get("id")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let cmd = v
        .get("cmd")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let args = v.get("args").cloned().unwrap_or(serde_json::Value::Null);
    let sarg = |k: &str| {
        args.get(k)
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
    };

    use serde_json::json;
    let result: serde_json::Value = match cmd.as_str() {
        "win.min" => {
            let _ = proxy.send_event(UserEvent::Minimize);
            json!(true)
        }
        "win.max" => {
            let _ = proxy.send_event(UserEvent::ToggleMaximize);
            json!(true)
        }
        "win.close" => {
            let _ = proxy.send_event(UserEvent::Quit);
            json!(true)
        }
        "win.drag" => {
            let _ = proxy.send_event(UserEvent::Drag);
            json!(true)
        }
        "win.resize" => {
            let dir = match args.get("dir").and_then(|x| x.as_str()).unwrap_or("") {
                "n" => Some(ResizeDirection::North),
                "s" => Some(ResizeDirection::South),
                "e" => Some(ResizeDirection::East),
                "w" => Some(ResizeDirection::West),
                "ne" => Some(ResizeDirection::NorthEast),
                "nw" => Some(ResizeDirection::NorthWest),
                "se" => Some(ResizeDirection::SouthEast),
                "sw" => Some(ResizeDirection::SouthWest),
                _ => None,
            };
            if let Some(d) = dir {
                let _ = proxy.send_event(UserEvent::Resize(d));
                json!(true)
            } else {
                json!(false)
            }
        }
        "dialog.openFiles" => {
            let filters = dialogs::parse_filters(args.get("filters"));
            let multiple = args
                .get("multiple")
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            json!(dialogs::open_files(&filters, sarg("start"), multiple))
        }
        "dialog.openFolder" => json!(dialogs::open_folder(sarg("start"))),
        "dialog.saveFile" => {
            let filters = dialogs::parse_filters(args.get("filters"));
            json!(dialogs::save_file(
                &filters,
                sarg("start"),
                sarg("defaultName")
            ))
        }
        "shell.config" => {
            let c = cfg.lock().ok()?;
            json!({
                "clipboard_monitor": c.clipboard_monitor,
                "notify_on_complete": c.notify_on_complete,
                "close_to_tray": c.close_to_tray,
                "autostart": autostart::enabled(),
                "config_path": c.path.to_string_lossy(),
            })
        }
        "shell.setConfig" => {
            let mut c = cfg.lock().ok()?;
            if let Some(b) = args.get("clipboard_monitor").and_then(|x| x.as_bool()) {
                c.clipboard_monitor = b;
            }
            if let Some(b) = args.get("notify_on_complete").and_then(|x| x.as_bool()) {
                c.notify_on_complete = b;
            }
            if let Some(b) = args.get("close_to_tray").and_then(|x| x.as_bool()) {
                c.close_to_tray = b;
            }
            match c.save() {
                Ok(_) => json!({"ok": true, "config": {
                    "clipboard_monitor": c.clipboard_monitor,
                    "notify_on_complete": c.notify_on_complete,
                    "close_to_tray": c.close_to_tray,
                    "autostart": autostart::enabled(),
                }}),
                Err(e) => json!({"ok": false, "error": e}),
            }
        }
        "autostart.set" => {
            let on = args.get("on").and_then(|x| x.as_bool()).unwrap_or(false);
            match autostart::set_enabled(on) {
                Ok(_) => json!({"ok": true, "autostart": autostart::enabled()}),
                Err(e) => json!({"ok": false, "error": e}),
            }
        }
        other => json!({"ok": false, "error": format!("unknown native command: {other}")}),
    };

    Some(format!(
        "window.__a72shell && window.__a72shell.resolve({}, {});",
        serde_json::to_string(&id).ok()?,
        result
    ))
}
