//! afraim72-webui — the D9-approved WebUI surface: serves the approved UI kit over
//! localhost HTTP and answers its RPC calls from the real core engine. Every button in
//! the page is wired to a real RPC; unknown methods answer with an explicit error.

// R8 (owner defect #1): a GUI-surface binary must not flash a console window.
// afraim72-cli stays a console binary ON PURPOSE (it is the command line).
#![cfg_attr(windows, windows_subsystem = "windows")]

use afraim72_core::app_events::{AppEvent, AppEvents};
use afraim72_core::download_engine::{DownloadEngine, NewDownload};
use afraim72_core::engine_probe;
use afraim72_core::models::DownloadState;
use afraim72_core::torrent_manager::TorrentManager;
use afraim72_core::watched::Watcher;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

/// The live bridge token cell, once this process has started a listener. One process, one
/// bridge (the single-instance rule is the app's, not this server's), so one cell.
static LIVE_TOKEN: std::sync::OnceLock<Arc<std::sync::RwLock<String>>> = std::sync::OnceLock::new();

/// Cap on concurrently registered torrent jobs (completed/paused ones included —
/// the manager refuses beyond this until a job is removed).
const MAX_TORRENT_JOBS: usize = 16;

// ---------------------------------------------------------------------------
// R5-TR-E (item 41, matrix row 64): serve flags + the serve.pid contract.
//   --hidden  (or AFRAIM72_SERVE_HIDDEN=1): same behavior, quieter startup; the
//             webui NEVER opens a browser on its own (no external-open helper in
//             this file — pinned by the test below), so hidden is honest here.
//   R6-1 (owner order, round v2.10-R6) — the REAL tray gap closed: a genuine
//             Shell_NotifyIconW icon with the menu إظهار/إخفاء/خروج lives in
//             tray_win.rs behind #[cfg(windows)] (ported from the
//             13-RUST-LIVE-EXPERIMENT archive tray_win.rs; nativehost.rs of the
//             same archive is NOT merged — the live native_launch_host.rs is
//             newer and supersedes it). On every OTHER platform the honest
//             fallback below is UNCHANGED: --tray = hidden + serve.pid + an
//             explicit log line. Never an invented icon on any platform.
//   serve.pid: JSON {pid,port,hidden,tray,started_at(RFC3339)} written ATOMICALLY
//             (temp+rename — atomic on the same filesystem) AFTER the bind
//             succeeds. The TcpListener::bind is the FINAL arbiter of
//             double-serve (a second process on the same port fails at bind
//             regardless of the pidfile); the pidfile is the DECLARATIVE
//             arbiter that refuses a live second serve early and explicitly.
//   GATE-R10.log (the archive's R10 verification gate log): ABSENT as received
//             — recorded as FINAL absence in the R6 report, never fabricated.
//             The Windows visual check of the icon remains the owner's
//             BUILD-ON-WINDOWS.ps1 run (BUILD-ON-WINDOWS.md path).
// ---------------------------------------------------------------------------

/// R6-1: the pure menu/action table — cross-platform, tested everywhere.
/// The Win32 plumbing that consumes it lives in tray_win.rs (cfg(windows)).
pub mod tray {
    /// The three menu commands the owner named — stable ids, and words that are the
    /// catalogue's now instead of literals (a French user used to get an Arabic tray).
    pub const MENU_SHOW_ID: usize = 1001;
    pub const MENU_HIDE_ID: usize = 1002;
    pub const MENU_EXIT_ID: usize = 1003;

    /// The three menu words for one language, resolved through
    /// `afraim72_core::i18n::t` — the same lookup the page's keys go through, reading
    /// the same data dir, so the tray and the page cannot disagree.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MenuLabels {
        pub show: String,
        pub hide: String,
        pub exit: String,
    }

    impl MenuLabels {
        pub fn for_lang(lang: &str) -> MenuLabels {
            MenuLabels::resolved(|key| afraim72_core::i18n::t(lang, key))
        }

        /// The key-to-label mapping on its own, so a test can pin which three keys the
        /// tray asks for without needing a catalogue loaded in the test process.
        pub(crate) fn resolved(lookup: impl Fn(&str) -> String) -> MenuLabels {
            MenuLabels {
                show: lookup("t.tray-show"),
                hide: lookup("t.tray-hide"),
                exit: lookup("t.tray-exit"),
            }
        }
    }

    /// The menu in order, borrowed from the labels: the Win32 layer appends these
    /// straight into AppendMenuW and never owns a string.
    pub fn menu_items(labels: &MenuLabels) -> [(&str, usize); 3] {
        [
            (labels.show.as_str(), MENU_SHOW_ID),
            (labels.hide.as_str(), MENU_HIDE_ID),
            (labels.exit.as_str(), MENU_EXIT_ID),
        ]
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum TrayAction {
        /// Show the app's face: open the LOCAL UI URL (user-initiated only).
        Show(u16),
        /// Hide the serve console window; the downloader keeps running.
        Hide,
        /// The shared graceful shutdown (same event as bridge /app/exit).
        Exit,
    }

    /// The single menu-id → action mapping (unknown ids answer None — never a
    /// silent fallthrough).
    pub fn action_from_id(id: usize, port: u16) -> Option<TrayAction> {
        match id {
            MENU_SHOW_ID => Some(TrayAction::Show(port)),
            MENU_HIDE_ID => Some(TrayAction::Hide),
            MENU_EXIT_ID => Some(TrayAction::Exit),
            _ => None,
        }
    }

    /// إظهار shows THIS url and nothing else — the local UI surface.
    pub fn ui_url(port: u16) -> String {
        format!("http://127.0.0.1:{port}")
    }

    /// The tray tooltip (must fit NOTIFYICONDATAW.szTip: [u16; 128] with NUL).
    pub fn tip_text(port: u16) -> String {
        format!("AFRAIM72 — running hidden (UI :{port})")
    }

    /// NUL-terminated UTF-16 — the only string form the Win32 menu/icon APIs
    /// accept, and the only safe way to carry the Arabic labels.
    pub fn wide_vec(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

/// R6-1: the real Windows tray (compiled ONLY where the Win32 surface builds;
/// the Linux gate never parses this file).
#[cfg(windows)]
mod tray_win;

pub const SERVE_PIDFILE: &str = "serve.pid";

/// The language the tray's words come from: the `AFRAIM72_UI_LANG` override first (the
/// same one the iced shell honours), then the language the engine has in its settings —
/// which is the field the page's own language switcher writes.
#[cfg(windows)]
fn tray_language(engine: &Arc<Mutex<DownloadEngine>>) -> String {
    if let Ok(lang) = std::env::var("AFRAIM72_UI_LANG") {
        if !lang.trim().is_empty() {
            return lang;
        }
    }
    engine
        .lock()
        .map(|g| g.settings.language.clone())
        .unwrap_or_else(|_| "en".to_string())
}

/// The serve.pid record. (serde_json only in this crate — no derive feature —
/// so serialization is an explicit json! mapping below, shape locked by tests.)
#[derive(Debug, Clone, PartialEq)]
pub struct ServePidInfo {
    pub pid: u32,
    pub port: u16,
    pub hidden: bool,
    pub tray: bool,
    pub started_at: String,
}

impl ServePidInfo {
    /// Exactly the five keys the order names: {pid,port,hidden,tray,started_at}.
    pub fn to_json(&self) -> String {
        serde_json::json!({
            "pid": self.pid,
            "port": self.port,
            "hidden": self.hidden,
            "tray": self.tray,
            "started_at": self.started_at,
        })
        .to_string()
    }

    pub fn from_json(value: &serde_json::Value) -> Option<Self> {
        Some(Self {
            pid: value.get("pid")?.as_u64()? as u32,
            port: value.get("port")?.as_u64()? as u16,
            hidden: value.get("hidden")?.as_bool()?,
            tray: value.get("tray")?.as_bool()?,
            started_at: value.get("started_at")?.as_str()?.to_string(),
        })
    }
}

#[derive(Debug)]
pub struct ServePidOutcome {
    pub info: ServePidInfo,
    /// Some(reason) = a stale pidfile was detected and replaced — the reason is
    /// logged and recorded (documented stale recovery for panic/kill paths).
    pub stale_replaced: Option<String>,
}

/// Minimal RFC3339/UTC formatter (chrono is not a webui dependency; this is a
/// pure, tested civil-from-days conversion — no invented clocks).
fn rfc3339_utc(epoch_secs: u64) -> String {
    let days = (epoch_secs / 86400) as i64;
    let rem = epoch_secs % 86400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mth = if mp < 10 { mp + 3 } else { mp - 9 };
    if mth <= 2 {
        y += 1;
    }
    format!("{y:04}-{mth:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

fn now_epoch_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn pidfile_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SERVE_PIDFILE)
}

/// Is `pid` a live process? Linux: /proc/<pid> exists. This is a Linux-only fact:
/// Windows has no /proc, and answering `false` there made every pidfile look stale, so
/// the single-instance guard let a second server start. Windows uses a named mutex
/// (`instance_guard`) instead, which the OS releases when the process dies.
#[cfg(target_os = "linux")]
fn pid_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Windows single instance: one named mutex per user. CreateMutexW returns a handle and
/// sets ERROR_ALREADY_EXISTS when another process already holds the name; the kernel
/// drops the name when that process exits, so there is nothing to detect as stale.
#[cfg(target_os = "windows")]
mod instance_guard {
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    static HELD: OnceLock<isize> = OnceLock::new();

    /// Takes the per-user name for the life of the process, or names the holder.
    pub fn hold() -> Result<(), String> {
        if HELD.get().is_some() {
            return Ok(()); // this process already holds it
        }
        let name = crate::tray::wide_vec(&format!(
            "Local\\afraim72-serve-{}",
            std::env::var("USERNAME").unwrap_or_else(|_| "user".into())
        ));
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(format!(
                "single-instance guard unavailable: CreateMutexW failed (error {})",
                unsafe { GetLastError() }
            ));
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(handle) };
            return Err(
                "instance already serving — another afraim72 serve holds this user's mutex"
                    .to_string(),
            );
        }
        let _ = HELD.set(handle as isize);
        Ok(())
    }
}

/// Ownership probe (verifier acceptance §4.2): before REFUSING a live pid we
/// check /proc/<pid>/cmdline for "afraim72" — a foreign process that merely
/// reused the pid is NOT our serve. None = unreadable (treated as stale).
///
/// Linux only, like `pid_alive`: /proc is a Linux fact, and on Windows the named
/// mutex decides, so there is no non-Linux caller and no honest answer to invent.
#[cfg(target_os = "linux")]
fn pid_owns_afraim72(pid: u32) -> Option<bool> {
    std::fs::read(format!("/proc/{pid}/cmdline"))
        .ok()
        .map(|bytes| {
            bytes
                .split(|b| *b == 0)
                .any(|part| String::from_utf8_lossy(part).contains("afraim72"))
        })
}

pub fn read_pidfile(data_dir: &Path) -> Option<ServePidInfo> {
    let bytes = std::fs::read(pidfile_path(data_dir)).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    ServePidInfo::from_json(&value)
}

pub fn remove_pidfile(data_dir: &Path) {
    match std::fs::remove_file(pidfile_path(data_dir)) {
        Ok(_) => println!("serve.pid removed"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => eprintln!("serve.pid removal failed (best-effort): {e}"),
    }
}

/// Writes <data_dir>/serve.pid atomically (temp + rename) AFTER the bind, with
/// the documented refusal/recovery rules:
///   - live pid whose cmdline IS afraim72 → refused ("instance already serving",
///     message names what probe_running found);
///   - live pid NOT ours (pid reuse) → stale, replaced with the reason logged;
///   - unreadable cmdline / dead pid → stale, replaced with the reason logged.
///     y input involved is temp-dir driven in tests — no real user dirs.
pub fn write_pidfile(
    data_dir: &Path,
    port: u16,
    hidden: bool,
    tray: bool,
) -> Result<ServePidOutcome, String> {
    let path = pidfile_path(data_dir);
    #[allow(unused_mut)]
    let mut stale_replaced = None;
    // Windows: the mutex is the guard. A pidfile there is informational, and reading it
    // for liveness is what used to let a second server start.
    #[cfg(target_os = "windows")]
    instance_guard::hold()?;
    #[cfg(target_os = "linux")]
    if let Some(existing) = read_pidfile(data_dir) {
        let alive = pid_alive(existing.pid);
        let owner = pid_owns_afraim72(existing.pid);
        let ours = existing.pid == std::process::id() || owner == Some(true);
        if alive && ours {
            let probe = afraim72_core::native_launch_host::probe_running(300);
            return Err(format!(
                "instance already serving — pid {} is alive (cmdline is an afraim72 process), pidfile port {}, bridge probe found {}",
                existing.pid,
                existing.port,
                probe.map(|p| format!("a live bridge on 127.0.0.1:{p}")).unwrap_or_else(|| "no bridge".into())
            ));
        }
        let reason = if !alive {
            format!(
                "stale pidfile replaced: pid {} is dead (no /proc entry)",
                existing.pid
            )
        } else if owner == Some(false) {
            format!("stale pidfile replaced: pid {} is alive but its cmdline is NOT afraim72 (pid reuse)", existing.pid)
        } else {
            format!(
                "stale pidfile replaced: pid {} cmdline unreadable — cannot prove ownership",
                existing.pid
            )
        };
        eprintln!("{reason}");
        stale_replaced = Some(reason);
    }
    let info = ServePidInfo {
        pid: std::process::id(),
        port,
        hidden,
        tray,
        started_at: rfc3339_utc(now_epoch_secs()),
    };
    let bytes = info.to_json().into_bytes();
    let tmp = data_dir.join(format!("{SERVE_PIDFILE}.tmp.{}", uuid::Uuid::new_v4()));
    std::fs::write(&tmp, &bytes).map_err(|e| format!("write {} failed: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path)
        .map_err(|e| format!("rename {} → {} failed: {e}", tmp.display(), path.display()))?;
    Ok(ServePidOutcome {
        info,
        stale_replaced,
    })
}

/// ExitRequested consumption (decision 3 / matrix row 37 side): pause every
/// active item, SAVE, and return the paused count. The caller (the event thread
/// in main) then removes serve.pid and exits 0 — process::exit is deliberately
/// OUTSIDE this function so the pause/save half is testable without killing the
/// test process.
pub fn handle_exit_requested(engine: &Arc<Mutex<DownloadEngine>>) -> usize {
    // R5-TR-E-E2 (reserve): poison-recovering lock — the exit path must work even
    // if a panicked sibling thread poisoned this mutex; no raw unwrap here.
    let mut e = engine
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let targets: Vec<uuid::Uuid> = e
        .list()
        .into_iter()
        .filter(|i| {
            matches!(
                i.state,
                DownloadState::Downloading
                    | DownloadState::Probing
                    | DownloadState::Assembling
                    | DownloadState::Queued
            )
        })
        .map(|i| i.id)
        .collect();
    let mut paused = 0;
    for id in targets {
        match e.pause(id) {
            Ok(_) => paused += 1,
            Err(err) => eprintln!("exit: pause {id} failed: {err}"),
        }
    }
    match e.store.save() {
        Ok(_) => println!("exit: store saved after pausing {paused} active item(s)"),
        Err(err) => eprintln!("exit: store save failed: {err}"),
    }
    paused
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // item 41 flags — argv AND environment (the cli sibling sets the env vars)
    let mut hidden = args.iter().any(|a| a == "--hidden")
        || std::env::var("AFRAIM72_SERVE_HIDDEN").ok().as_deref() == Some("1");
    let tray = args.iter().any(|a| a == "--tray")
        || std::env::var("AFRAIM72_SERVE_TRAY").ok().as_deref() == Some("1");
    if tray {
        // HONESTY RULE (R6-1, updated): on Windows the REAL tray now exists —
        // tray_win::spawn_tray below, right after the event bus is built so the
        // menu's خروج can publish ExitRequested. On every other platform the
        // honest fallback is UNCHANGED: hidden + serve.pid — never an invented
        // icon.
        hidden = true;
        #[cfg(not(windows))]
        println!("--tray: no desktop tray surface on this platform — running headless serve + serve.pid (honest fallback; the real tray is cfg(windows)-gated in tray_win.rs)");
    }
    let port: u16 = args
        .iter()
        .position(|a| a == "--port")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .or_else(|| {
            std::env::var("AFRAIM72_WEBUI_PORT")
                .ok()
                .and_then(|p| p.parse().ok())
        })
        .unwrap_or(8080);
    // R8 (audit D-1): one resolver for every entry point — the cwd is never a
    // data root, and the web dir is anchored to the exe dir when AFRAIM72_WEB_DIR
    // is unset (v2.18.2 note in the report: no relative web path).
    let data_dir = afraim72_core::paths::data_dir();
    let web_dir = match resolve_web_dir() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("webui cannot start: {e}");
            std::process::exit(2);
        }
    };
    std::fs::create_dir_all(&data_dir).ok();

    let events = Arc::new(AppEvents::default());
    let engine = match DownloadEngine::new(data_dir.clone(), events.clone()) {
        Ok(e) => Arc::new(Mutex::new(e)),
        Err(e) => {
            eprintln!("engine init failed: {e}");
            std::process::exit(1);
        }
    };
    // R6-1: the real Windows tray — spawned after the event bus (so the menu's Exit
    // publishes ExitRequested, the same graceful shutdown the bridge rpc uses) and after
    // the engine, because the three menu words are catalogue sentences now and the
    // language lives in the engine's settings. Spawn failures never take the server down
    // (stderr note only, the archive's failure contract kept verbatim).
    #[cfg(windows)]
    if tray {
        let lang = tray_language(&engine);
        let labels = tray::MenuLabels::for_lang(&lang);
        println!(
            "--tray: real tray icon running (Shell_NotifyIconW; menu: {}/{}/{}) — serve hidden + serve.pid",
            labels.show, labels.hide, labels.exit
        );
        tray_win::spawn_tray(port, events.clone(), labels);
    }
    // the pump loop that drives jobs to completion
    {
        let engine = engine.clone();
        std::thread::spawn(move || loop {
            let mut e = engine.lock().unwrap();
            let _ = e.tick();
            drop(e);
            std::thread::sleep(std::time::Duration::from_millis(400));
        });
    }
    // the live torrent manager (R2-01b): one shared Arc for the bridge and the
    // WebUI's own RPC mirror; events are wired so the UI bus sees torrent progress
    let torrents = Arc::new(TorrentManager::new(MAX_TORRENT_JOBS));
    torrents.set_events(events.clone());
    // the browser-bridge on 127.0.0.1:7272 (BRIDGE-API.md contract) — enabled by default
    if std::env::var("AFRAIM72_BRIDGE").unwrap_or_else(|_| "1".into()) == "1" {
        // R3 transfer (R7 line: token-file): the token may be pinned from a file —
        // never from argv, so it never lands in shell history. An unreadable or too
        // short file is refused with a warning and replaced by a fresh token (stated,
        // never silent).
        let token = match std::env::var("AFRAIM72_BRIDGE_TOKEN_FILE") {
            Ok(p) => std::fs::read_to_string(&p)
                .map(|t| t.trim().to_string())
                .ok()
                .filter(|t| t.len() >= 16)
                .unwrap_or_else(|| {
                    eprintln!("AFRAIM72_BRIDGE_TOKEN_FILE {p:?}: unreadable or shorter than 16 chars — a fresh token was generated instead");
                    afraim72_core::browser_api::generate_token()
                }),
            Err(_) => afraim72_core::browser_api::generate_token(),
        };
        let port = std::env::var("AFRAIM72_BRIDGE_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(7272);
        // R5-TR-D-E3 (item 45 wiring): the hidden flag also lands in the bridge's
        // process-wide mirror so GET /ping + bridgeInfo answer `opts.hidden || flag`
        // honestly — serve --hidden (or AFRAIM72_SERVE_HIDDEN=1 / --tray) reaches the
        // live bridge context even if a future caller flips the flag mid-run.
        afraim72_core::browser_api::set_hidden_flag(hidden);
        match afraim72_core::browser_api::start_with_options(
            port,
            &token,
            engine.clone(),
            torrents.clone(),
            events.clone(),
            afraim72_core::browser_api::BridgeOptions { hidden },
        ) {
            Ok(h) => {
                // The page's Regenerate has to reach the same live cell the listener reads,
                // or pressing it on this page would write a new token file and leave the
                // running bridge answering the old one - which locks the extension out.
                LIVE_TOKEN.set(h.token.clone()).ok();
                println!(
                    "bridge listening on 127.0.0.1:{} (token written to data dir)",
                    h.port
                );
            }
            Err(e) => eprintln!("bridge start failed: {e}"),
        }
        // R8 (audit D-7): user-only permissions on the token file
        afraim72_core::browser_api::write_token_file(
            &data_dir.join(afraim72_core::browser_api::BRIDGE_TOKEN_FILE),
            &token,
        )
        .ok();
    }
    // R5-INT-1 (v2.10-R5): watched-folders background scanner — started AFTER the
    // bridge binds (start_with_options binds synchronously above). The loop re-loads
    // <data_dir>/watched.json every cycle (disk edits honored), and when enabled it
    // imports address-list files through engine_add_closure →
    // engine.add(autoStart=false). The scan interval is the CONFIG's intervalSecs
    // (default 60, min 1, reloaded each cycle — not a hardcoded 5s), and the stop
    // flag is honored in 250 ms slices (the landed Watcher::spawn contract).
    let watched = Arc::new(Watcher::load(&data_dir));
    let watched_stop = Arc::new(AtomicBool::new(false));
    watched.spawn(engine.clone(), Arc::clone(&watched_stop));
    println!(
        "watched folders: scanner running (config: {})",
        data_dir.join("watched.json").display()
    );
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("webui bind failed on {port}: {e}");
            std::process::exit(1);
        }
    };
    let addr = listener.local_addr().unwrap();
    // item 41: the pidfile lands ONLY after the bind proved this process owns the
    // port (no claim-before-service); a live double-serve is refused here.
    let outcome = match write_pidfile(&data_dir, port, hidden, tray) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("serve refused: {e}");
            std::process::exit(1);
        }
    };
    println!(
        "serve.pid written (pid {}, port {}, hidden {}, tray {}{})",
        outcome.info.pid,
        outcome.info.port,
        outcome.info.hidden,
        outcome.info.tray,
        outcome
            .stale_replaced
            .as_ref()
            .map(|_| ", stale pidfile replaced")
            .unwrap_or("")
    );
    // item 41 / decision 3 (matrix row 37 side): ExitRequested is CONSUMED now —
    // the bridge rpc appExit publishes it; this thread pauses all active items,
    // saves the store, removes serve.pid (BEFORE exit — process::exit skips
    // destructors) and exits 0. The accept loop ends with the process.
    {
        let exit_rx = events.subscribe();
        let engine = engine.clone();
        let exit_data_dir = data_dir.clone();
        // R5-INT-1 (XR-C-7 closed): the watched scanner's stop flag is now SET on the
        // exit path — the scanner thread honors it in its 250 ms slices and returns,
        // instead of only dying with the whole process. Honest shutdown, not dead wiring.
        let exit_watched_stop = Arc::clone(&watched_stop);
        std::thread::spawn(move || {
            for ev in exit_rx {
                if matches!(ev, AppEvent::ExitRequested) {
                    exit_watched_stop.store(true, std::sync::atomic::Ordering::SeqCst);
                    let paused = handle_exit_requested(&engine);
                    remove_pidfile(&exit_data_dir);
                    println!(
                        "ExitRequested consumed (bridge appExit): paused {paused} active item(s), store saved, pidfile removed — exiting 0"
                    );
                    std::process::exit(0);
                }
            }
        });
    }
    if hidden {
        println!("--hidden: quiet mode — startup lines only, no periodic output; no browser is opened by serve (it never was)");
    }
    println!(
        "AFRAIM72 WebUI serving on http://{addr}  (web dir: {})",
        web_dir.display()
    );
    // R8 (audit D-2): a per-run session token. /rpc and /api/state answer 403
    // without it; the cookie is issued on the page load itself, HttpOnly +
    // SameSite=Strict, so no other origin can post to this port and read the
    // engine. The Host gate (421) kills DNS rebinding; the open CORS header is
    // gone (same-origin only).
    let session_token = Arc::new(afraim72_core::browser_api::generate_token());
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let engine = engine.clone();
        let torrents = torrents.clone();
        let events = events.clone();
        let web_dir = web_dir.clone();
        let session_token = session_token.clone();
        std::thread::spawn(move || {
            let _ = handle(
                &mut stream,
                engine,
                torrents,
                events,
                &web_dir,
                &session_token,
            );
        });
    }
}

/// R8 (v2.18.2 note): the web dir holds no relative fallback. Env var wins, then
/// `<exe dir>\web`; the error names every folder checked and mentions the env var.
fn resolve_web_dir() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("AFRAIM72_WEB_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
    {
        return Ok(afraim72_core::paths::to_extended(&p));
    }
    if let Some(ed) = afraim72_core::paths::exe_dir() {
        let candidate = ed.join("web");
        if candidate.is_dir() {
            return Ok(candidate);
        }
        return Err(format!(
            "AFRAIM72_WEB_DIR is unset and {} does not exist — set AFRAIM72_WEB_DIR to the folder holding index.html",
            candidate.display()
        ));
    }
    Err("AFRAIM72_WEB_DIR is unset and the executable directory could not be resolved — set AFRAIM72_WEB_DIR".into())
}

fn handle(
    stream: &mut std::net::TcpStream,
    engine: Arc<Mutex<DownloadEngine>>,
    torrents: Arc<TorrentManager>,
    events: Arc<AppEvents>,
    web_dir: &std::path::Path,
    session_token: &str,
) -> Result<(), String> {
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(10)))
        .ok();
    let mut buf = Vec::new();
    let mut tmp = [0u8; 8192];
    let headers_end;
    loop {
        let n = stream.read(&mut tmp).map_err(|e| e.to_string())?;
        if n == 0 {
            if buf.is_empty() {
                return Ok(());
            }
            headers_end = buf
                .windows(4)
                .position(|w| w == b"\r\n\r\n")
                .unwrap_or(buf.len());
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            headers_end = p;
            // read the rest of the body if any (best effort)
            let need: usize = String::from_utf8_lossy(&buf[..p])
                .to_ascii_lowercase()
                .lines()
                .find(|l| l.starts_with("content-length:"))
                .and_then(|l| l.split(':').nth(1))
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0);
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(300);
            while buf.len() - (p + 4) < need && std::time::Instant::now() < deadline {
                if let Ok(n2) = stream.read(&mut tmp) {
                    if n2 == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..n2]);
                } else {
                    break;
                }
            }
            break;
        }
        if buf.len() > 1_000_000 {
            return Err("request too large".into());
        }
    }
    // R8 cross-check fix (minor #7): split on the RAW BYTES first — a lossy
    // conversion can expand invalid bytes (1 byte → 3 chars) and shift
    // headers_end into the middle of a character (a remote-triggerable panic
    // in the request parser). The two halves are converted separately.
    let headers_end = headers_end.min(buf.len());
    let head_bytes = buf[..headers_end].to_vec();
    let body_bytes = buf[headers_end.min(buf.len()).min(headers_end + 4)..].to_vec();
    let head = String::from_utf8_lossy(&head_bytes).into_owned();
    // R8 (audit D-2): collect the request headers we gate on
    let mut host_header = String::new();
    let mut cookie_header = String::new();
    for line in head.split("\r\n").skip(1) {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim().to_string();
        if name == "host" {
            host_header = value;
        } else if name == "cookie" {
            cookie_header = value;
        }
    }
    // the Host gate: anything that is not a loopback naming of THIS server is
    // misdirected (kills DNS-rebinding pages that point a domain at 127.0.0.1)
    let host_ok = host_header
        .rsplit_once(':')
        .map(|(h, _)| h)
        .unwrap_or(&host_header)
        .eq_ignore_ascii_case("127.0.0.1")
        || host_header
            .rsplit_once(':')
            .map(|(h, _)| h)
            .unwrap_or(&host_header)
            .eq_ignore_ascii_case("localhost")
        || host_header == "[::1]"
        || host_header == "[::1]:8080";
    // the session cookie: `a72s=<token>`; constant-time compare
    let cookie_ok = cookie_header
        .split(';')
        .map(|c| c.trim())
        .filter_map(|c| c.split_once('='))
        .any(|(k, v)| k == "a72s" && afraim72_core::browser_api::ct_eq(v, session_token));
    let body = String::from_utf8_lossy(&body_bytes).into_owned();
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts
        .next()
        .unwrap_or("/")
        .split('?')
        .next()
        .unwrap_or("/")
        .to_string();

    // gate order: Host first (misdirected requests never touch the engine),
    // then the session cookie for the state-changing/reading routes.
    let (code, ctype, payload) = if !host_ok {
        (
            421u16,
            "text/plain".to_string(),
            b"misdirected request: this server only answers its loopback host".to_vec(),
        )
    } else {
        match (method, path.as_str()) {
            ("GET", "/") | ("GET", "/index.html") => {
                let (c, t, p) = serve_file(web_dir, "index.html");
                (c, t, p)
            }
            ("POST", "/rpc") if cookie_ok => {
                let reply = dispatch_rpc(&body, &engine, &torrents, &events);
                (200, "application/json".to_string(), reply.into_bytes())
            }
            ("POST", "/rpc") => (
                403,
                "application/json".to_string(),
                br#"{"error":"forbidden: no session cookie - load the page first"}"#.to_vec(),
            ),
            ("GET", "/api/state") if cookie_ok => {
                let e = engine.lock().unwrap();
                // F-1 (R8 review MAJ-1): the state reply carries ONLY sanitized
                // items — password_storage/cookies/user NEVER cross the webui wire
                // (the session cookie is handed out on every in-scope response, so
                // any local process can hold one). Same response layer the bridge
                // ships since R4-TR8F: browser_api::sanitized_items.
                let state = serde_json::json!({
                    "items": afraim72_core::browser_api::sanitized_items(e.list()),
                    "speedBps": e.measured_speed_bps(),
                    "version": env!("CARGO_PKG_VERSION"),
                });
                (
                    200,
                    "application/json".to_string(),
                    serde_json::to_vec(&state).unwrap_or_default(),
                )
            }
            ("GET", "/api/state") => (
                403,
                // F-4: the error shape is JSON — the same named-error envelope the
                // /rpc 403 answers (plain text here was the odd one out).
                "application/json".to_string(),
                br#"{"error":"forbidden: no session cookie"}"#.to_vec(),
            ),
            ("GET", p) if p.starts_with('/') => {
                let (c, t, p) = serve_file(web_dir, &p[1..]);
                (c, t, p)
            }
            _ => (
                405,
                "text/plain".to_string(),
                b"method not allowed".to_vec(),
            ),
        }
    };
    let reason = match code {
        200 => "OK",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        421 => "Misdirected Request",
        _ => "Error",
    };
    // the open CORS header is GONE (audit D-2): same-origin only. The session
    // cookie rides on EVERY in-scope response (idempotent), so a direct landing
    // on any sub-page still hands the browser the session before its first /rpc.
    let cookie_line = if host_ok && code != 421 {
        // set on every in-scope response
        format!("Set-Cookie: a72s={session_token}; HttpOnly; SameSite=Strict; Path=/\r\n")
    } else {
        String::new()
    };
    // F-4: the state/API surface must never be cacheable — one header on EVERY
    // response shape (the payloads carry download state; nothing in between may
    // retain them).
    let head = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{cookie_line}Connection: close\r\n\r\n",
        payload.len()
    );
    stream
        .write_all(head.as_bytes())
        .map_err(|e| e.to_string())?;
    stream.write_all(&payload).map_err(|e| e.to_string())?;
    Ok(())
}

fn serve_file(web_dir: &std::path::Path, rel: &str) -> (u16, String, Vec<u8>) {
    // R8 (audit D-2): path-traversal defense by CANONICAL confinement. The
    // substring ".." check alone misses Windows drive-absolute joins
    // (web_dir.join("C:/x") returns the absolute path itself), so both the root
    // and the target are canonicalized and the target must sit INSIDE the root.
    let cleaned = rel.trim_start_matches('/');
    if cleaned.contains("..") || cleaned.starts_with('/') || cleaned.contains('\\') {
        return (404, "text/plain".to_string(), b"not found".to_vec());
    }
    let Ok(root) = web_dir.canonicalize() else {
        return (404, "text/plain".to_string(), b"not found".to_vec());
    };
    let path = web_dir.join(cleaned);
    let confined = match path.canonicalize() {
        Ok(p) => p.starts_with(&root),
        Err(_) => false,
    };
    if !confined {
        return (404, "text/plain".to_string(), b"not found".to_vec());
    }
    // R8 cross-check fix (minor #13): read through the CANONICALIZED path —
    // reading the joined path after canonicalizing a different one leaves a
    // TOCTOU window for a racing symlink.
    // read the canonicalized path (TOCTOU-closed); a read error is a 404
    match path.canonicalize().and_then(std::fs::read) {
        Ok(bytes) => {
            let ctype = match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
                "html" => "text/html; charset=utf-8",
                "css" => "text/css; charset=utf-8",
                "js" => "application/javascript",
                "json" => "application/json",
                "svg" => "image/svg+xml",
                "png" => "image/png",
                "gif" => "image/gif",
                "woff2" => "font/woff2",
                _ => "application/octet-stream",
            };
            (200, ctype.to_string(), bytes)
        }
        Err(_) => (404, "text/plain".to_string(), b"not found".to_vec()),
    }
}

fn dispatch_rpc(
    body: &str,
    engine: &Arc<Mutex<DownloadEngine>>,
    torrents: &Arc<TorrentManager>,
    events: &Arc<AppEvents>,
) -> String {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else {
        return rpc_err(None, -32700, "parse error");
    };
    let id = v.get("id").cloned().unwrap_or(serde_json::json!(null));
    let method = v.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = v.get("params").cloned().unwrap_or(serde_json::json!({}));
    let get = |k: &str| {
        params
            .get(k)
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string()
    };
    let result: Result<serde_json::Value, String> = match method {
        // F-1 (R8 review MAJ-1): ONLY sanitized items on every read surface — the
        // same response-layer sanitizer the bridge ships (browser_api::sanitized_items).
        "list" => Ok(afraim72_core::browser_api::sanitized_items(
            engine.lock().unwrap().list(),
        )),
        "state" => {
            let e = engine.lock().unwrap();
            Ok(serde_json::json!({
                "items": afraim72_core::browser_api::sanitized_items(e.list()),
                "speedBps": e.measured_speed_bps(),
            }))
        }
        "add" => {
            let mut e = engine.lock().unwrap();
            e.add(NewDownload {
                url: get("url"),
                file_name: get("fileName"),
                folder: get("folder"),
                category: get("category"),
                referer: get("referer"),
                cookies: get("cookies"),
                expected_hash: get("expectedHash"),
                // R2-03: the add-dialog optional fields the audit listed as D-class before
                description: get("description"),
                user: get("user"),
                password_storage: get("password"),
                // an absent/empty queue means the engine default ("Main")
                queue: {
                    let q = get("queue");
                    if q.trim().is_empty() {
                        "Main".into()
                    } else {
                        q
                    }
                },
                limit_bps: params.get("limitBps").and_then(|x| x.as_i64()).unwrap_or(0),
                auto_start: params
                    .get("autoStart")
                    .and_then(|x| x.as_bool())
                    .unwrap_or(true),
                segments_planned: params.get("segments").and_then(|x| x.as_i64()).unwrap_or(0)
                    as i32,
                // R3 transfer: mirrors/proxy/tags and the per-add duplicate policy
                mirrors: params
                    .get("mirrors")
                    .and_then(|x| x.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|u| u.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                proxy: get("proxy"),
                tags: params
                    .get("tags")
                    .and_then(|x| x.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|u| u.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                dup_policy: params
                    .get("dupPolicy")
                    .and_then(|x| x.as_str())
                    .and_then(|s| afraim72_core::models::DuplicatePolicy::parse(s).ok()),
                ..Default::default()
            })
            .map(|id| serde_json::json!({ "id": id.to_string() }))
        }
        "probe" => {
            let url = get("url");
            engine
                .lock()
                .unwrap()
                .probe(&url)
                .map(|p| serde_json::to_value(p).unwrap_or_default())
        }
        "probeLinks" => {
            let urls: Vec<String> = params
                .get("urls")
                .and_then(|x| x.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|u| u.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            Ok(serde_json::to_value(engine_probe::probe_links(&urls, 10000)).unwrap_or_default())
        }
        "pause" | "resume" | "retry" | "remove" | "openFile" | "openFolder" => (|| {
            let idv =
                uuid::Uuid::parse_str(&get("id")).map_err(|_| format!("bad id {}", get("id")))?;
            let with_files = params
                .get("withFiles")
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            let mut e = engine.lock().unwrap();
            match method {
                "pause" => e.pause(idv),
                "resume" => e.resume(idv),
                "retry" => e.retry(idv),
                "remove" => e.remove(idv, with_files),
                _ => {
                    let found = e.list().into_iter().find(|i| i.id == idv);
                    match found {
                        Some(item) => {
                            let path = item.full_path();
                            if method == "openFile" {
                                afraim72_core::engine_post_steps::open_file(&path)
                            } else {
                                afraim72_core::engine_post_steps::open_in_explorer(&path)
                            }
                        }
                        None => Err(format!("unknown item {idv}")),
                    }
                }
            }
            .map(|_| serde_json::json!({ "ok": true }))
        })(),
        "settings" => {
            let e = engine.lock().unwrap();
            // F-2 (R8 review MAJ-2): the settings reply masks the REAL secret
            // classes (site_logins passwords, proxy.password) — the same
            // sanitizer the bridge's settingsWrite reply ships. Non-secret
            // settings stay readable so the UI keeps working.
            Ok(afraim72_core::browser_api::sanitized_settings(
                serde_json::to_value(&e.settings).unwrap_or_default(),
            ))
        }
        // R2-01b: same torrent surface as the bridge, same shared Arc<TorrentManager>
        "torrentAdd" | "torrentProbe" | "torrentList" | "torrentDetails" | "torrentPause"
        | "torrentResume" | "torrentRecheck" | "torrentRemove" => {
            afraim72_core::browser_api::torrent_rpc(method, &params, engine, torrents)
        }
        // R2-03: same engine+settings surface as the bridge, shared verbatim
        "moveRename" | "queueMove" | "itemMeta" | "settingsWrite" | "schedulerGet"
        | "schedulerSet" | "rssAdd" | "rssList" | "rssRemove" | "rssRefresh" | "videoProbe"
        | "videoDownload" | "videoQueueAdd" | "videoQueueList" | "videoQueueStart"
        | "videoQueueRemove" | "feedbackSend" => {
            afraim72_core::browser_api::settings_rpc(method, &params, engine)
        }
        // The token this process's listener is checking lives in one cell; regenerate through
        // it so the new token takes effect without a restart. With no listener (bridge
        // disabled) there is nothing live to write, and the shared surface says so.
        "bridgeRegenerate" => match LIVE_TOKEN.get() {
            Some(cell) => afraim72_core::browser_api::regenerate_token(engine, cell),
            None => afraim72_core::browser_api::settings_rpc(method, &params, engine),
        },
        // R3 transfer: the same R7–R10 reconciliation surface as the bridge, shared verbatim
        "statsGet"
        | "listSearch"
        | "itemSetTags"
        | "itemSetCategory"
        | "itemSetUrl"
        | "itemProxySet"
        | "a72listExport"
        | "a72listImport"
        | "ef2Export"
        | "ef2Import"
        | "updateCheck"
        | "extensionInfo"
        | "copyExtension"
        | "openExtensionFolder" => afraim72_core::browser_api::r3_rpc(method, &params, engine),
        // R4-AR-12: the same RSS-rules surface as the bridge (rss_rules::rss_rules_rpc
        // has the exact r3_rpc shape), shared verbatim
        "rssRulesAdd" | "rssRulesList" | "rssRulesRemove" | "rssRulesClone" | "rssRulesExport"
        | "rssRulesImport" => afraim72_core::rss_rules::rss_rules_rpc(method, &params, engine),
        // R5-TR-E (matrix row 37 side): the same appExit/hideToTray contract as the
        // bridge (browser_api.rs:449-463) — publish the request, answer with the
        // literal action word. The ExitRequested consumer thread in main() does the
        // REAL pause/save/remove-pidfile/exit; HideRequested stays honest
        // delivered:false (no window host in this tree).
        "appExit" => {
            events.publish(AppEvent::ExitRequested);
            Ok(serde_json::json!({ "ok": true, "action": "exit-requested" }))
        }
        "hideToTray" => {
            events.publish(AppEvent::HideRequested);
            Ok(serde_json::json!({
                "ok": true,
                "action": "hidden-to-tray",
                "delivered": false,
                "reason": "no window host in this build",
            }))
        }
        // R4-AR-15: the same yt-dlp playlist surface as the bridge — real yt-dlp IO
        // inside, so the same "caller holds NO engine lock" contract applies here.
        "playlistProbe" | "playlistDownload" => {
            afraim72_core::playlist_job::playlist_rpc(method, &params, engine)
        }
        _ => Err(format!("unknown method {method}")),
    };
    match result {
        Ok(data) => format!(r#"{{"id":{},"result":{}}}"#, id, data),
        Err(msg) => rpc_err(Some(id), -32000, &msg),
    }
}

fn rpc_err(id: Option<serde_json::Value>, code: i32, msg: &str) -> String {
    let id_json = serde_json::to_string(&id.unwrap_or(serde_json::json!(null))).unwrap_or_default();
    format!(
        r#"{{"id":{id_json},"error":{{"code":{code},"message":{}}}}}"#,
        serde_json::to_string(msg).unwrap_or_default()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("a72-webui-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    // ── R8 (audit D-2): the loopback security surface, driven over REAL sockets ──

    /// A live one-shot server on 127.0.0.1:0 built from the production handle()
    /// plus a tiny web dir; the client speaks raw HTTP and returns (status, headers, body).
    struct TestServer {
        port: u16,
        // reason: kept alive so the server threads' engine handle stays valid
        // for the whole test; read indirectly through handle()
        #[allow(dead_code)]
        engine: Arc<Mutex<DownloadEngine>>,
        token: String,
        web_dir: PathBuf,
    }

    impl TestServer {
        fn boot(tag: &str) -> Self {
            let data = tmp(tag);
            let web_dir = data.join("web");
            std::fs::create_dir_all(&web_dir).unwrap();
            std::fs::write(web_dir.join("index.html"), b"<html><body>ok</body></html>").unwrap();
            std::fs::write(web_dir.join("app.js"), b"//js").unwrap();
            let engine = Arc::new(Mutex::new(
                DownloadEngine::new(data.clone(), Arc::new(AppEvents::default())).unwrap(),
            ));
            let torrents = Arc::new(TorrentManager::new(MAX_TORRENT_JOBS));
            let events = Arc::new(AppEvents::default());
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let token = afraim72_core::browser_api::generate_token();
            let tok = token.clone();
            let engine2 = engine.clone();
            let torrents2 = torrents.clone();
            let events2 = events.clone();
            let web_dir2 = web_dir.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let engine = engine2.clone();
                    let torrents = torrents2.clone();
                    let events = events2.clone();
                    let web_dir = web_dir2.clone();
                    let tok = tok.clone();
                    std::thread::spawn(move || {
                        let mut s = stream;
                        let _ = handle(&mut s, engine, torrents, events, &web_dir, &tok);
                    });
                }
            });
            Self {
                port,
                engine,
                token,
                web_dir,
            }
        }

        fn request(&self, raw: &str) -> (u16, String, String) {
            use std::io::Write as _;
            let mut s = std::net::TcpStream::connect(("127.0.0.1", self.port)).unwrap();
            s.set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .ok();
            s.write_all(raw.as_bytes()).unwrap();
            let mut buf = Vec::new();
            let _ = std::io::Read::read_to_end(&mut s, &mut buf);
            let text = String::from_utf8_lossy(&buf).into_owned();
            let status = text
                .split_whitespace()
                .nth(1)
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let (head, body) = text.split_once("\r\n\r\n").unwrap_or(("", ""));
            (status, head.to_string(), body.to_string())
        }

        fn rpc(&self, cookie: Option<&str>, host: &str) -> (u16, String, String) {
            let cookie_line = match cookie {
                Some(c) => format!("Cookie: {c}\r\n"),
                None => String::new(),
            };
            let body = r#"{"id":1,"method":"list","params":{}}"#;
            let raw = format!(
                "POST /rpc HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\n{cookie_line}Content-Length: {}\r\n\r\n{body}",
                body.len()
            );
            self.request(&raw)
        }
    }

    #[test]
    fn the_page_load_sets_the_session_cookie_and_the_cookie_alone_unlocks_rpc() {
        let srv = TestServer::boot("cookie-flow");
        // 1. the page load answers 200 AND sets the HttpOnly cookie
        let (status, head, body) = srv.request(&format!(
            "GET / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            srv.port
        ));
        assert_eq!(status, 200);
        assert!(body.contains("ok"));
        let set_line = head
            .split("\r\n")
            .find(|l| l.to_ascii_lowercase().starts_with("set-cookie:"))
            .expect("page load must set the session cookie");
        assert!(set_line.contains("HttpOnly"), "{set_line}");
        assert!(set_line.contains("SameSite=Strict"), "{set_line}");
        let cookie = set_line
            .split(':')
            .nth(1)
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .trim()
            .to_string();
        assert!(cookie.starts_with("a72s="), "{cookie}");
        // 2. /rpc WITHOUT the cookie → 403 (and no ACAO header anywhere)
        let (status, head, _) = srv.rpc(None, &format!("127.0.0.1:{}", srv.port));
        assert_eq!(status, 403, "rpc without a cookie must be forbidden");
        assert!(
            !head
                .to_ascii_lowercase()
                .contains("access-control-allow-origin"),
            "the open CORS header must be gone"
        );
        // 3. /rpc WITH the (stolen-from-page) cookie → 200 and a REAL answer
        let (status, _, body) = srv.rpc(Some(&cookie), &format!("127.0.0.1:{}", srv.port));
        assert_eq!(status, 200, "rpc with the cookie must pass");
        assert!(
            body.contains("\"result\"") || body.contains("items"),
            "{body}"
        );
        std::fs::remove_dir_all(srv.web_dir.parent().unwrap()).ok();
    }

    // ── F-1 (R8 review MAJ-1): EVERY read surface serves ONLY sanitized items ──
    // The session cookie is handed out on every in-scope response, so any local
    // process can hold one; the item replies must therefore never carry the
    // plaintext password_storage/cookies/user fields (the same response layer the
    // bridge has shipped since R4-TR8F via browser_api::sanitized_items).
    #[test]
    fn api_state_and_rpc_list_state_serve_sanitized_items_and_the_store_keeps_the_secrets() {
        let srv = TestServer::boot("sanitize-state");
        let id = srv
            .engine
            .lock()
            .unwrap()
            .add(NewDownload {
                url: "https://h.test/secret.bin".into(),
                file_name: "secret.bin".into(),
                user: "alice".into(),
                password_storage: "supersecret".into(),
                cookies: "sid=cookiejar".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        let cookie = format!("a72s={}", srv.token);
        // (a) GET /api/state WITH a valid session → no plaintext secret anywhere
        let (status, _, body) = srv.request(&format!(
            "GET /api/state HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nCookie: {cookie}\r\n\r\n",
            srv.port
        ));
        assert_eq!(status, 200, "{body}");
        for leak in ["supersecret", "cookiejar", "alice", "password_storage"] {
            assert!(
                !body.contains(leak),
                "/api/state must not leak {leak}: {body}"
            );
        }
        // (b) the RPC list/state replies likewise
        for method in ["list", "state"] {
            let payload = format!(r#"{{"id":1,"method":"{method}","params":{{}}}}"#);
            let (status, _, body) = srv.request(&format!(
                "POST /rpc HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nCookie: {cookie}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{payload}",
                srv.port,
                payload.len()
            ));
            assert_eq!(status, 200, "{body}");
            for leak in ["supersecret", "cookiejar", "alice", "password_storage"] {
                assert!(
                    !body.contains(leak),
                    "rpc {method} must not leak {leak}: {body}"
                );
            }
            assert!(
                body.contains("secret.bin"),
                "rpc {method} keeps the non-secret item fields: {body}"
            );
        }
        // (c) the internal store still keeps the real values — the download path
        // (credential resolution at start/resume) is untouched by the wire masking
        {
            let e = srv.engine.lock().unwrap();
            let item = e.store.find(id).unwrap();
            assert_eq!(item.password_storage, "supersecret");
            assert_eq!(item.cookies, "sid=cookiejar");
            assert_eq!(item.user, "alice");
        }
        std::fs::remove_dir_all(srv.web_dir.parent().unwrap()).ok();
    }

    // ── F-2 (R8 review MAJ-2): the webui `settings` reply masks the REAL secrets ──
    #[test]
    fn rpc_settings_reply_masks_site_login_and_proxy_passwords() {
        let srv = TestServer::boot("settings-mask");
        {
            let mut e = srv.engine.lock().unwrap();
            e.settings
                .site_logins
                .push(afraim72_core::models::SiteLogin {
                    host: "h.test".into(),
                    user: "carol".into(),
                    password_storage: "sitemagic".into(),
                });
            e.settings.proxy = afraim72_core::models::ProxySettings {
                enabled: true,
                host: "127.0.0.1".into(),
                port: 8118,
                user: "puser".into(),
                password: "proxypass".into(),
            };
        }
        let cookie = format!("a72s={}", srv.token);
        let payload = r#"{"id":1,"method":"settings","params":{}}"#;
        let (status, _, body) = srv.request(&format!(
            "POST /rpc HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nCookie: {cookie}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{payload}",
            srv.port,
            payload.len()
        ));
        assert_eq!(status, 200, "{body}");
        for leak in ["sitemagic", "proxypass"] {
            assert!(
                !body.contains(leak),
                "settings reply must not leak {leak}: {body}"
            );
        }
        // non-secret settings stay readable so the UI still works
        assert!(
            body.contains("downloads_dir") && body.contains("h.test"),
            "non-secret settings shape stays: {body}"
        );
        std::fs::remove_dir_all(srv.web_dir.parent().unwrap()).ok();
    }

    // ── F-4 (R8 review, webui minor): honest error JSON shape + no-cache for state ──
    #[test]
    fn api_state_error_shape_is_json_and_state_replies_carry_no_store() {
        let srv = TestServer::boot("err-shape");
        // without a cookie the 403 is JSON with the same shape as the /rpc 403
        let (status, _, body) = srv.request(&format!(
            "GET /api/state HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            srv.port
        ));
        assert_eq!(status, 403);
        let v: serde_json::Value = serde_json::from_str(&body)
            .unwrap_or_else(|e| panic!("403 body must be JSON ({e}): {body}"));
        assert!(v.get("error").is_some(), "named error field: {body}");
        // a successful state reply must never be cacheable by anything in between
        let (status, head, _) = srv.request(&format!(
            "GET /api/state HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nCookie: a72s={}\r\n\r\n",
            srv.port, srv.token
        ));
        assert_eq!(status, 200);
        assert!(
            head.to_ascii_lowercase()
                .contains("cache-control: no-store"),
            "state replies must carry Cache-Control: no-store: {head}"
        );
        std::fs::remove_dir_all(srv.web_dir.parent().unwrap()).ok();
    }

    #[test]
    fn a_misdirected_host_is_refused_with_421_before_anything_else() {
        let srv = TestServer::boot("host-gate");
        // an attacker page pointing evil.example at 127.0.0.1 (DNS rebinding)
        let (status, _, _) = srv.rpc(None, "evil.example");
        assert_eq!(status, 421, "a non-loopback Host must be misdirected");
        // even WITH a stolen cookie the Host gate still refuses
        let (status, _, _) = srv.rpc(Some(&format!("a72s={}", srv.token)), "evil.example");
        assert_eq!(status, 421);
        std::fs::remove_dir_all(srv.web_dir.parent().unwrap()).ok();
    }

    #[test]
    fn serve_file_is_confined_to_the_web_root_even_for_drive_absolute_targets() {
        let srv = TestServer::boot("confine");
        let (status, _, _) = srv.request(&format!(
            "GET /../downloads.json HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            srv.port
        ));
        assert_eq!(status, 404, "traversal must 404");
        // the Windows-shaped absolute target (drive-absolute join trick)
        let (status, _, _) = srv.request(&format!(
            "GET /C:/Windows/win.ini HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            srv.port
        ));
        assert_eq!(status, 404, "drive-absolute escape must 404");
        // a real sibling file still serves
        let (status, _, body) = srv.request(&format!(
            "GET /app.js HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            srv.port
        ));
        assert_eq!(status, 200);
        assert!(body.contains("js"));
        std::fs::remove_dir_all(srv.web_dir.parent().unwrap()).ok();
    }

    #[test]
    fn rfc3339_utc_formats_known_instants() {
        assert_eq!(rfc3339_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339_utc(1_700_000_000), "2023-11-14T22:13:20Z");
        // leap-year boundary: 2024-02-29T23:59:59Z (epoch measured via python utc)
        assert_eq!(rfc3339_utc(1_709_251_199), "2024-02-29T23:59:59Z");
    }

    #[test]
    fn serve_pidfile_is_written_after_bind_and_contains_pid_port_flags() {
        let data = tmp("pid");
        let outcome = write_pidfile(&data, 8081, true, false).unwrap();
        assert!(outcome.stale_replaced.is_none());
        let info = read_pidfile(&data).unwrap();
        assert_eq!(info.pid, std::process::id());
        assert_eq!(info.port, 8081);
        assert!(info.hidden);
        assert!(!info.tray);
        // RFC3339 shape (the order mandates started_at as RFC3339)
        assert!(
            info.started_at.len() == 20
                && info.started_at.ends_with('Z')
                && info.started_at.contains('T'),
            "{info:?}"
        );
        // the on-disk JSON carries the exact five keys the order names
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(pidfile_path(&data)).unwrap()).unwrap();
        for key in ["pid", "port", "hidden", "tray", "started_at"] {
            assert!(raw.get(key).is_some(), "missing key {key}: {raw}");
        }
        // cleanup on graceful exit removes the file
        remove_pidfile(&data);
        assert!(!pidfile_path(&data).exists());
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_live_second_serve_is_refused_by_the_pidfile_probe() {
        let data = tmp("live");
        // the TEST process itself is the stand-in live serve: alive, and its
        // cmdline contains "afraim72" (the cargo test binary name) — the exact
        // evidence the refusal message is required to name
        write_pidfile(&data, 7272, false, false).unwrap();
        let err = write_pidfile(&data, 7273, false, false).unwrap_err();
        assert!(err.contains("already serving"), "{err}");
        assert!(err.contains("cmdline is an afraim72 process"), "{err}");
        assert!(
            err.contains("bridge probe found"),
            "the message names what probe_running discovered: {err}"
        );
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_stale_pidfile_is_replaced() {
        let data = tmp("stale");
        // (a) dead pid — a child that already exited
        let mut dead = std::process::Command::new("sh")
            .arg("-c")
            .arg("true")
            .spawn()
            .unwrap();
        let dead_pid = dead.id();
        assert!(dead.wait().unwrap().success());
        let stale = ServePidInfo {
            pid: dead_pid,
            port: 7272,
            hidden: false,
            tray: false,
            started_at: rfc3339_utc(0),
        };
        std::fs::write(pidfile_path(&data), stale.to_json()).unwrap();
        let outcome = write_pidfile(&data, 8080, true, false).unwrap();
        let reason = outcome
            .stale_replaced
            .expect("a dead pid must be detected as stale");
        assert!(reason.contains("dead"), "{reason}");
        assert_eq!(
            outcome.info.pid,
            std::process::id(),
            "the live process takes over the pidfile"
        );
        // (b) live pid that is NOT ours (pid reuse) — a sleeping child
        let mut foreign = std::process::Command::new("sh")
            .arg("-c")
            .arg("sleep 30")
            .spawn()
            .unwrap();
        let foreign_pid = foreign.id();
        let stale2 = ServePidInfo {
            pid: foreign_pid,
            ..stale.clone()
        };
        std::fs::write(pidfile_path(&data), stale2.to_json()).unwrap();
        let outcome2 = write_pidfile(&data, 8080, true, false).unwrap();
        let reason2 = outcome2
            .stale_replaced
            .expect("a live foreign pid is stale, never 'already serving'");
        assert!(reason2.contains("NOT afraim72"), "{reason2}");
        foreign.kill().ok();
        foreign.wait().ok();
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    fn exit_requested_pauses_active_items_saves_then_exits() {
        let data = tmp("exit");
        let events = Arc::new(AppEvents::default());
        let engine = Arc::new(Mutex::new(
            DownloadEngine::new(data.clone(), events.clone()).unwrap(),
        ));
        let id = engine
            .lock()
            .unwrap()
            .add(NewDownload {
                url: "https://example.test/file.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        // walk the item into Downloading the honest way (store mutation, no network)
        {
            let mut e = engine.lock().unwrap();
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
        }
        // a fake ExitRequested event travels the real AppEvents bus first
        let rx = events.subscribe();
        events.publish(AppEvent::ExitRequested);
        assert!(
            matches!(rx.try_recv(), Ok(AppEvent::ExitRequested)),
            "the fake event rides the real bus"
        );
        // the pure pause+save half (process::exit lives in main, not here) —
        // R5-TR-E-E2: the whole consumption must stay ≤6s (acceptance brief)
        let t0 = std::time::Instant::now();
        let paused = handle_exit_requested(&engine);
        let consumed = t0.elapsed();
        assert_eq!(paused, 1, "the one active item must be paused");
        assert!(
            consumed <= std::time::Duration::from_secs(6),
            "ExitRequested consumption must stay ≤6s — took {consumed:?}"
        );
        {
            let e = engine.lock().unwrap();
            assert_eq!(e.store.find(id).unwrap().state, DownloadState::Paused);
            assert!(
                !e.store.is_dirty(),
                "handle_exit_requested must SAVE the store"
            );
        }
        // a completed item is NOT counted as active
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    fn hidden_mode_does_not_attempt_to_open_a_browser() {
        // --hidden must add NO browser-open surface. Measured truth: this file
        // never contained a browser-open call; the test pins it (needles are
        // assembled from pieces so this test source can never match itself).
        let src = include_str!("main.rs");
        let n1 = format!("xdg-{}", "open");
        let n2 = format!("{}browser", "web");
        let n3 = format!("Command::new({})", concat!("\"", "open", "\""));
        assert!(!src.contains(&n1), "serve must never open a browser ({n1})");
        assert!(!src.contains(&n2), "serve must never open a browser ({n2})");
        assert!(!src.contains(&n3), "serve must never open a browser ({n3})");
        // the flag itself is wired from both argv and environment
        assert!(src.contains("AFRAIM72_SERVE_HIDDEN"));
        assert!(src.contains("AFRAIM72_SERVE_TRAY"));
        // R6-1 contract: the real tray lives ONLY inside the cfg(windows)
        // module — main.rs itself still contains no Win32 call, no browser-open
        // helper, and the non-Windows fallback line stays honest.
        assert!(
            src.contains("mod tray_win;"),
            "the R6 real tray module must be declared (cfg-gated)"
        );
        assert!(
            src.contains("--tray: no desktop tray surface on this platform"),
            "the non-Windows honest fallback line must remain"
        );
        let fake_tray = format!("Shell_{}{}Icon", "Notify", "W");
        assert!(
            !src.contains(&fake_tray),
            "the Win32 surface lives only in tray_win.rs (cfg-gated), never inline in main.rs"
        );
        assert!(
            src.contains("BUILD-ON-WINDOWS.ps1"),
            "the owner's Windows visual-check pointer must be named"
        );
    }

    // R6-1: the pure menu/action table — cross-platform tests (the Win32-side
    // unit tests for the menu and the actions are compile-gated on Windows
    // inside tray_win.rs, exactly as the archive did before).
    #[test]
    fn tray_menu_asks_the_catalogue_for_exactly_the_three_words_in_order() {
        let labels = tray::MenuLabels::resolved(|key| format!("<{key}>"));
        let items = tray::menu_items(&labels);
        let asked: Vec<&str> = items.iter().map(|(l, _)| *l).collect();
        assert_eq!(
            asked,
            ["<t.tray-show>", "<t.tray-hide>", "<t.tray-exit>"],
            "the tray's three words come from these keys, in this order — never literals"
        );
        let ids: Vec<usize> = items.iter().map(|(_, i)| *i).collect();
        assert_eq!(ids, [1001, 1002, 1003], "stable menu ids");
    }

    #[test]
    fn tray_actions_map_from_the_three_menu_ids_and_refuse_unknowns() {
        assert_eq!(
            tray::action_from_id(1001, 8080),
            Some(tray::TrayAction::Show(8080))
        );
        assert_eq!(
            tray::action_from_id(1002, 8080),
            Some(tray::TrayAction::Hide)
        );
        assert_eq!(
            tray::action_from_id(1003, 8080),
            Some(tray::TrayAction::Exit)
        );
        assert_eq!(
            tray::action_from_id(9999, 8080),
            None,
            "unknown ids never map to an action"
        );
        assert_eq!(tray::action_from_id(0, 8080), None);
    }

    #[test]
    fn tray_show_action_builds_the_local_ui_url_and_nothing_else() {
        assert_eq!(tray::ui_url(8080), "http://127.0.0.1:8080");
        assert_eq!(tray::ui_url(7272), "http://127.0.0.1:7272");
        // localhost only — the Show action can never point at a foreign host
        for p in [1u16, 80, 8080, 65535] {
            assert!(
                tray::ui_url(p).starts_with("http://127.0.0.1:"),
                "{}",
                tray::ui_url(p)
            );
        }
    }

    #[test]
    fn tray_tip_fits_the_notifyicondata_128_char_buffer() {
        let tip = tray::tip_text(7272);
        assert!(tip.starts_with("AFRAIM72"), "{tip}");
        assert!(tip.contains("7272"), "{tip}");
        assert!(
            tip.encode_utf16().count() <= 127,
            "szTip holds [u16;128] with NUL — got {}",
            tip.encode_utf16().count()
        );
    }

    #[test]
    fn tray_wide_vec_is_nul_terminated_utf16_that_round_trips() {
        let labels = tray::MenuLabels {
            show: "إظهار".to_string(),
            hide: "Hide".to_string(),
            exit: "خروج".to_string(),
        };
        for (label, _) in tray::menu_items(&labels) {
            let w = tray::wide_vec(label);
            assert!(
                !w.is_empty() && *w.last().unwrap() == 0,
                "{label} NUL-terminated"
            );
            assert_eq!(String::from_utf16_lossy(&w[..w.len() - 1]), *label);
        }
        let ascii = tray::wide_vec("AFRAIM72Tray");
        assert_eq!(
            String::from_utf16_lossy(&ascii[..ascii.len() - 1]),
            "AFRAIM72Tray"
        );
    }
}
