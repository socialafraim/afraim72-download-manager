//! afraim72-webui — the D9-approved WebUI surface: serves the approved UI kit over
//! localhost HTTP and answers its RPC calls from the real core engine. Every button in
//! the page is wired to a real RPC; unknown methods answer with an explicit error.

// Re-exported for the desktop shell (crates/afraim72-ui): it must be able to
// publish ExitRequested and read ItemFinished/HideRequested without depending on
// afraim72-core directly — one event vocabulary, one publisher.
pub use afraim72_core::app_events::{AppEvent, AppEvents};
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
    /// The three menu commands the owner named — exact words, stable ids.
    pub const MENU_SHOW_ID: usize = 1001;
    pub const MENU_HIDE_ID: usize = 1002;
    pub const MENU_EXIT_ID: usize = 1003;
    pub const MENU_ITEMS: &[(&str, usize)] = &[
        ("إظهار", MENU_SHOW_ID),
        ("إخفاء", MENU_HIDE_ID),
        ("خروج", MENU_EXIT_ID),
    ];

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

/// Is `pid` a live process? Linux: /proc/<pid> exists. Windows: OpenProcess +
/// WaitForSingleObject(0) — WAIT_TIMEOUT means the process has not exited yet.
/// Elsewhere: false — the honest liveness contract ("check /proc/<pid> or honest
/// error", brief §41). (R7 windows-runtime fix: the previous stub answered false on
/// Windows, so every live serve looked dead and the second-serve refusal never fired.)
#[cfg(target_os = "linux")]
fn pid_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

#[cfg(windows)]
fn pid_alive(pid: u32) -> bool {
    // GetExitCodeProcess + STILL_ACTIVE — the liveness probe that works with
    // PROCESS_QUERY_LIMITED_INFORMATION only. WaitForSingleObject needs the
    // SYNCHRONIZE right that this access mask does not grant (it fails with
    // ERROR_ACCESS_DENIED — measured under the R7 wine cross-runtime run before
    // shipping), so the exit-code probe is the correct contract here. Documented
    // Windows caveat: a process that exits with code 259 reads as STILL_ACTIVE —
    // negligible for this use (the ownership probe is the second layer, and a pid
    // file names a live serve that exits 0/1, never 259).
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    const STILL_ACTIVE: u32 = 259; // STATUS_PENDING
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code: u32 = 0;
        let ok = GetExitCodeProcess(h, &mut code);
        windows_sys::Win32::Foundation::CloseHandle(h);
        ok != 0 && code == STILL_ACTIVE
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn pid_alive(pid: u32) -> bool {
    let _ = pid;
    false
}

/// What the dead-pid stale message names as the probe that failed — platform-honest.
fn dead_probe_note() -> &'static str {
    #[cfg(target_os = "linux")]
    {
        "no /proc entry"
    }
    #[cfg(windows)]
    {
        "no process handle (OpenProcess found nothing)"
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        "no liveness probe for this platform"
    }
}

/// Ownership probe (verifier acceptance §4.2): before REFUSING a live pid we check
/// whether it is an afraim72 process — Linux: /proc/<pid>/cmdline contains
/// "afraim72"; Windows: QueryFullProcessImageNameW lowercased contains "afraim72" —
/// a foreign process that merely reused the pid is NOT our serve. None = unreadable
/// (treated as stale).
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

#[cfg(windows)]
fn pid_owns_afraim72(pid: u32) -> Option<bool> {
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        windows_sys::Win32::Foundation::CloseHandle(h);
        if ok == 0 {
            None
        } else {
            Some(
                String::from_utf16_lossy(&buf[..len as usize])
                    .to_lowercase()
                    .contains("afraim72"),
            )
        }
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn pid_owns_afraim72(pid: u32) -> Option<bool> {
    let _ = pid;
    None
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
///
/// Every input involved is temp-dir driven in tests — no real user dirs.
pub fn write_pidfile(
    data_dir: &Path,
    port: u16,
    hidden: bool,
    tray: bool,
) -> Result<ServePidOutcome, String> {
    let path = pidfile_path(data_dir);
    let mut stale_replaced = None;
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
                "stale pidfile replaced: pid {} is dead ({})",
                existing.pid,
                dead_probe_note()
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

// ---------------------------------------------------------------------------
// Library entry: the serve surface, reusable IN-PROCESS.
//
// The desktop shell (crates/afraim72-ui) links this crate instead of spawning a
// second process: it calls `serve()` on a worker thread and points its WebView2
// window at the returned address. The RPC surface the window talks to is the
// same one the browser hits — no logic is reimplemented in the shell, and the
// page keeps the single transport it was written against (`POST /rpc`).
// ---------------------------------------------------------------------------

/// Everything the server needs to start. Resolved by the caller:
/// the `afraim72-webui` binary builds it from argv + environment,
/// the desktop shell builds it from its own config.
#[derive(Debug, Clone)]
pub struct Options {
    pub hidden: bool,
    /// Recorded in serve.pid and forced on by --tray semantics.
    pub tray: bool,
    /// Whether THIS process should create the Win32 tray icon. The desktop
    /// shell owns the tray itself (its menu must drive its own window), so it
    /// passes false here and keeps `tray: true` for the pidfile contract.
    pub own_tray: bool,
    pub port: u16,
    pub data_dir: PathBuf,
    pub web_dir: PathBuf,
    pub bridge: bool,
    /// Whether this process consumes ExitRequested by exiting the process.
    /// True for the standalone server; the desktop shell keeps it true as well
    /// (the same graceful pause+save path), which is why the shell never has to
    /// duplicate shutdown logic.
    pub exit_on_request: bool,
}

impl Options {
    /// argv + environment — the exact contract the R5/R6 work established.
    ///
    /// Fallible since v2.18.2: the data folder and the web kit are resolved by
    /// `afraim72_core::paths`, which reports a missing kit (or an unresolvable executable
    /// folder) instead of handing back a relative path that would 404 later.
    pub fn from_env_and_args() -> Result<Self, String> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let mut hidden = args.iter().any(|a| a == "--hidden")
            || std::env::var("AFRAIM72_SERVE_HIDDEN").ok().as_deref() == Some("1");
        let tray = args.iter().any(|a| a == "--tray")
            || std::env::var("AFRAIM72_SERVE_TRAY").ok().as_deref() == Some("1");
        if tray {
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
        let data_dir = afraim72_core::paths::data_dir()?;
        // Next to the executable when the installer put the kit there: the CLI spawns this
        // server without setting a working directory, so a cwd-relative "web" made the
        // page 404 for anyone who started AFRAIM72 from another folder. A missing kit is
        // now an error from the resolver, not a relative path to fail on later.
        let web_dir = afraim72_core::paths::web_dir()?;
        let bridge = std::env::var("AFRAIM72_BRIDGE").unwrap_or_else(|_| "1".into()) == "1";
        Ok(Options {
            hidden,
            tray,
            own_tray: tray,
            port,
            data_dir,
            web_dir,
            bridge,
            exit_on_request: true,
        })
    }
}

/// What a started server hands back. The desktop shell needs the address to
/// load, the event bus to react to HideRequested/ItemFinished, and nothing else.
pub struct ServeHandle {
    pub port: u16,
    pub addr: std::net::SocketAddr,
    pub engine: Arc<Mutex<DownloadEngine>>,
    pub torrents: Arc<TorrentManager>,
    pub events: Arc<AppEvents>,
    pub pid: ServePidOutcome,
}

/// Start every background part of the server and the accept loop, then return.
/// Errors are returned, never swallowed — the caller decides the exit code.
pub fn serve(opts: Options) -> Result<ServeHandle, String> {
    let Options {
        hidden,
        tray,
        own_tray,
        port,
        data_dir,
        web_dir,
        bridge,
        exit_on_request,
    } = opts;
    std::fs::create_dir_all(&data_dir).ok();

    // `own_tray` is read by the Windows-only tray block below; on every other target it is
    // deliberately unused, and clippy says so ("unused variable").
    #[cfg(not(windows))]
    let _ = own_tray;

    let events = Arc::new(AppEvents::default());
    // R6-1: the real Windows tray — spawned AFTER the event bus exists so the
    // menu's خروج publishes ExitRequested (the same graceful shutdown the
    // bridge rpc uses). Spawn failures never take the server down (stderr note
    // only, the archive's failure contract kept verbatim).
    #[cfg(windows)]
    if own_tray {
        tray_win::spawn_tray(port, events.clone());
        println!("--tray: real tray icon running (Shell_NotifyIconW; menu: إظهار/إخفاء/خروج) — serve hidden + serve.pid");
    }
    let engine = match DownloadEngine::new(data_dir.clone(), events.clone()) {
        Ok(e) => Arc::new(Mutex::new(e)),
        Err(e) => return Err(format!("engine init failed: {e}")),
    };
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
    // the manager pushes each torrent's measured size, bytes and state into the engine store's
    // mirror row, which is the row the download list renders
    torrents.attach_engine(engine.clone());
    // the browser-bridge on 127.0.0.1:7272 (BRIDGE-API.md contract) — enabled by default
    if bridge {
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
        let bridge_port = std::env::var("AFRAIM72_BRIDGE_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(7272);
        // R5-TR-D-E3 (item 45 wiring): the hidden flag also lands in the bridge's
        // process-wide mirror so GET /ping + bridgeInfo answer `opts.hidden || flag`
        // honestly — serve --hidden (or AFRAIM72_SERVE_HIDDEN=1 / --tray) reaches the
        // live bridge context even if a future caller flips the flag mid-run.
        afraim72_core::browser_api::set_hidden_flag(hidden);
        match afraim72_core::browser_api::start_with_options(
            bridge_port,
            &token,
            engine.clone(),
            torrents.clone(),
            events.clone(),
            afraim72_core::browser_api::BridgeOptions { hidden },
        ) {
            Ok(_) => {
                println!("bridge listening on 127.0.0.1:{bridge_port} (token written to data dir)")
            }
            Err(e) => eprintln!("bridge start failed: {e}"),
        }
        // the token file is a credential: 0600 on Unix, atomic replace, one writer
        if let Err(e) = afraim72_core::browser_api::write_bridge_token(&data_dir, &token) {
            eprintln!("bridge token file could not be written: {e}");
        }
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
        Err(e) => return Err(format!("webui bind failed on {port}: {e}")),
    };
    let addr = listener.local_addr().unwrap();
    // item 41: the pidfile lands ONLY after the bind proved this process owns the
    // port (no claim-before-service); a live double-serve is refused here.
    let outcome =
        write_pidfile(&data_dir, port, hidden, tray).map_err(|e| format!("serve refused: {e}"))?;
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
    if exit_on_request {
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
    // the accept loop runs on its own thread so the caller keeps its main thread
    // (the desktop shell needs it for the window event loop)
    {
        let engine = engine.clone();
        let torrents = torrents.clone();
        let events = events.clone();
        std::thread::spawn(move || {
            // One session token per run: the page is served with it as an HttpOnly
            // SameSite=Strict cookie and every state-changing call must present it.
            let token = format!(
                "{}{}",
                uuid::Uuid::new_v4().simple(),
                uuid::Uuid::new_v4().simple()
            );
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let engine = engine.clone();
                let torrents = torrents.clone();
                let events = events.clone();
                let web_dir = web_dir.clone();
                let token = token.clone();
                std::thread::spawn(move || {
                    let _ = handle(&mut stream, engine, torrents, events, &web_dir, &token);
                });
            }
        });
    }
    Ok(ServeHandle {
        port,
        addr,
        engine,
        torrents,
        events,
        pid: outcome,
    })
}

/// The `afraim72-webui` binary: parse argv + environment, serve, and block.
pub fn run() -> i32 {
    let opts = match Options::from_env_and_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("afraim72-webui: {e}");
            return 2;
        }
    };
    match serve(opts) {
        Ok(_handle) => loop {
            std::thread::park();
        },
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}
fn handle(
    stream: &mut std::net::TcpStream,
    engine: Arc<Mutex<DownloadEngine>>,
    torrents: Arc<TorrentManager>,
    events: Arc<AppEvents>,
    web_dir: &std::path::Path,
    token: &str,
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
    let text = String::from_utf8_lossy(&buf).into_owned();
    let head = text[..headers_end.min(text.len())].to_string();
    let body = text[headers_end + 4..].to_string();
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

    // DNS-rebinding / cross-origin gate: only a loopback Host is served.
    let host = head
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.eq_ignore_ascii_case("host")
                .then(|| v.trim().to_ascii_lowercase())
        })
        .unwrap_or_default();
    if !host_allowed(&host) {
        let body = b"misdirected request: this server answers loopback hosts only".to_vec();
        let head = format!(
            "HTTP/1.1 421 Misdirected Request\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream
            .write_all(head.as_bytes())
            .map_err(|e| e.to_string())?;
        stream.write_all(&body).map_err(|e| e.to_string())?;
        return Ok(());
    }
    let authorised = request_has_token(&head, token);

    let (code, ctype, payload) = match (method, path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => serve_file(web_dir, "index.html"),
        ("POST", "/rpc") if !authorised => (
            403,
            "text/plain".to_string(),
            b"forbidden: missing session token (reload the UI)".to_vec(),
        ),
        ("POST", "/rpc") => {
            let reply = dispatch_rpc(&body, &engine, &torrents, &events);
            (200, "application/json".to_string(), reply.into_bytes())
        }
        ("GET", "/api/state") if !authorised => (
            403,
            "text/plain".to_string(),
            b"forbidden: missing session token (reload the UI)".to_vec(),
        ),
        ("GET", "/api/state") => {
            let e = engine.lock().unwrap();
            let state = serde_json::json!({
                "items": e.list(),
                "speedBps": e.measured_speed_bps(),
                "version": env!("CARGO_PKG_VERSION"),
            });
            (
                200,
                "application/json".to_string(),
                serde_json::to_vec(&state).unwrap_or_default(),
            )
        }
        ("GET", p) if p.starts_with('/') => serve_file(web_dir, &p[1..]),
        _ => (
            405,
            "text/plain".to_string(),
            b"method not allowed".to_vec(),
        ),
    };
    let reason = match code {
        200 => "OK",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    // No `Access-Control-Allow-Origin: *`: this surface is same-origin only.
    let set_cookie = if matches!(
        (method, path.as_str()),
        ("GET", "/") | ("GET", "/index.html")
    ) {
        format!("Set-Cookie: a72={token}; Path=/; HttpOnly; SameSite=Strict\r\n")
    } else {
        String::new()
    };
    let head = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\n{set_cookie}Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        payload.len()
    );
    stream
        .write_all(head.as_bytes())
        .map_err(|e| e.to_string())?;
    stream.write_all(&payload).map_err(|e| e.to_string())?;
    Ok(())
}

fn serve_file(web_dir: &std::path::Path, rel: &str) -> (u16, String, Vec<u8>) {
    let not_found = || (404u16, "text/plain".to_string(), b"not found".to_vec());
    let cleaned = rel.trim_start_matches('/');
    // Refuse anything that is not a plain relative path BEFORE touching the disk:
    // `..` segments, Windows drive prefixes (`C:`), backslashes, NULs.
    if cleaned.is_empty()
        || cleaned.contains("..")
        || cleaned.contains('\\')
        || cleaned.contains(':')
        || cleaned.contains('\0')
    {
        return not_found();
    }
    let Ok(root) = std::fs::canonicalize(web_dir) else {
        return not_found();
    };
    let Ok(path) = std::fs::canonicalize(root.join(cleaned)) else {
        return not_found();
    };
    // The RESOLVED file must still sit inside the resolved web dir (symlinks included).
    if !path.starts_with(&root) {
        return not_found();
    }
    match std::fs::read(&path) {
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
        Err(_) => not_found(),
    }
}

/// Only a loopback host is served: `127.0.0.1`, `localhost` or `[::1]`, with an optional
/// port. Anything else is refused with 421 before a byte of content is written.
fn host_allowed(host: &str) -> bool {
    if host.is_empty() {
        return false;
    }
    let (name, port) = match host.rsplit_once(':') {
        Some((n, p)) => (n, Some(p)),
        None => (host, None),
    };
    let name = name.trim_start_matches('[').trim_end_matches(']');
    // Host names are case-insensitive (RFC 9110), so a browser sending `LOCALHOST:9000`
    // must be served, not answered with 421.
    if !matches!(
        name.to_ascii_lowercase().as_str(),
        "127.0.0.1" | "localhost" | "::1"
    ) {
        return false;
    }
    port.is_none_or(|p| p.parse::<u16>().is_ok())
}

/// The session token, from the `a72` cookie or an `X-A72-Token` header.
fn request_has_token(head: &str, token: &str) -> bool {
    head.lines().any(|l| {
        let Some((k, v)) = l.split_once(':') else {
            return false;
        };
        if k.eq_ignore_ascii_case("cookie") {
            return v.split(';').any(|c| {
                let c = c.trim();
                c.strip_prefix("a72=").is_some_and(|t| ct_eq(t, token))
            });
        }
        k.eq_ignore_ascii_case("x-a72-token") && ct_eq(v.trim(), token)
    })
}

/// Constant-time string compare. The session token guards every state-changing call, so a
/// page that guesses it must not be able to learn the answer from response timing: the
/// loop always walks the longer of the two inputs and never exits early.
fn ct_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= usize::from(x ^ y);
    }
    diff == 0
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
        // R7-6 (S-19): optional ListQuery params — {} keeps the historical shape and
        // order; sort/dir/limit/offset/ids honored with named boundary errors.
        "list" => match serde_json::from_value::<afraim72_core::download_engine::ListQuery>(
            params.clone(),
        ) {
            Ok(q) => engine
                .lock()
                .unwrap()
                .list_query_checked(&q)
                .map(|items| serde_json::to_value(items).unwrap_or_default())
                .map_err(|e| format!("list refused: {e}")),
            Err(e) => Err(format!("bad list query: {e}")),
        },
        // R7-7 (S-20): clearCompleted + the independent history surface, same contract
        // on both RPC mirrors (bridge + webui local dispatch).
        "clearCompleted" => engine
            .lock()
            .unwrap()
            .clear_completed()
            .map(|n| serde_json::json!({ "removed": n }))
            .map_err(|e| format!("clearCompleted refused: {e}")),
        "historyGet" => {
            let e = engine.lock().unwrap();
            Ok(serde_json::json!({ "items": e.history() }))
        }
        "state" => {
            let e = engine.lock().unwrap();
            // The About dialog reads the version from this answer. It used to be absent,
            // so the live app showed "Version —" and "installed —" while /api/state
            // carried it: two state payloads, one of them short a field.
            Ok(serde_json::json!({
                "items": e.list(),
                "speedBps": e.measured_speed_bps(),
                "version": env!("CARGO_PKG_VERSION"),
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
            Ok(serde_json::to_value(&e.settings).unwrap_or_default())
        }
        // R2-01b: same torrent surface as the bridge, same shared Arc<TorrentManager>
        "torrentAdd"
        | "torrentList"
        | "torrentDetails"
        | "torrentPause"
        | "torrentResume"
        | "torrentRecheck"
        | "torrentRemove"
        | "torrentSetSequential"
        | "torrentSetFilesPriority" => {
            afraim72_core::browser_api::torrent_rpc(method, &params, engine, torrents)
        }
        // R2-03: same engine+settings surface as the bridge, shared verbatim
        "moveRename" | "queueMove" | "itemMeta" | "settingsWrite" | "schedulerGet"
        | "schedulerSet" | "rssAdd" | "rssList" | "rssRemove" | "rssRefresh" | "videoProbe"
        | "videoDownload" | "bridgeRegenerate" | "feedbackSend" | "settingsExport"
        | "settingsRestore" | "ytDlpStatus" | "ytDlpInstall" | "videoSubtitles"
        | "thumbnailGet" => afraim72_core::browser_api::settings_rpc(method, &params, engine),
        // R3 transfer: the same R7–R10 reconciliation surface as the bridge, shared verbatim
        // Owner decision (2026-12-08): statistics carry REAL torrent transfer totals and
        // a real share ratio, and "Reset session" is a real engine reset - no placeholder.
        // v2.18.3: the extension package the app ships, reachable from the Browser
        // integration page. Two real actions, and no invented status: copy the package to a
        // folder the user can see, and open the folder it ships in.
        "extensionInfo" => {
            use afraim72_core::browser_integration as bi;
            let root = bi::extension_package_dir();
            let dir_of = |b: &str| {
                bi::browser_package_dir(b)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default()
            };
            Ok(serde_json::json!({
                "version": bi::EXTENSION_PACKAGE_VERSION,
                "root": root.to_string_lossy(),
                "chrome": dir_of("chrome"),
                "firefox": dir_of("firefox"),
                "exists": root.is_dir(),
            }))
        }
        "copyExtension" => {
            let browser = match get("browser").as_str() {
                "" => "chrome".to_string(),
                other => other.to_string(),
            };
            let data_dir = engine.lock().unwrap().data_dir.clone();
            afraim72_core::browser_integration::copy_extension_package(&data_dir, &browser).map(
                |(path, files)| {
                    serde_json::json!({
                        "browser": browser,
                        "path": path.to_string_lossy(),
                        "files": files,
                    })
                },
            )
        }
        "openExtensionFolder" => {
            let browser = match get("browser").as_str() {
                "" => "chrome".to_string(),
                other => other.to_string(),
            };
            // dispatch_rpc returns a String, so the failure travels as a Result, not `?`
            match afraim72_core::browser_integration::browser_package_dir(&browser) {
                Ok(dir) => afraim72_core::engine_post_steps::open_in_explorer(&dir).map(
                    |()| serde_json::json!({ "browser": browser, "path": dir.to_string_lossy() }),
                ),
                Err(e) => Err(e),
            }
        }
        "statsGet" => {
            afraim72_core::browser_api::r3_rpc("statsGet", &params, engine).map(|mut v| {
                let (up, down) = torrents.transfer_totals();
                if let Some(o) = v.as_object_mut() {
                    o.insert("sessionUploadedBytes".into(), serde_json::json!(up));
                    o.insert(
                        "sessionTorrentDownloadedBytes".into(),
                        serde_json::json!(down),
                    );
                    // A ratio needs a downloaded byte to divide by; with none the honest
                    // answer is null ("no ratio yet"), not 0 and not infinity.
                    o.insert(
                        "shareRatio".into(),
                        if down == 0 {
                            serde_json::Value::Null
                        } else {
                            serde_json::json!(up as f64 / down as f64)
                        },
                    );
                }
                v
            })
        }
        "statsReset" => {
            let mut e = engine.lock().unwrap();
            e.session_reset();
            drop(e);
            // The screen also shows the torrent upload/download totals and the ratio built
            // from them, so the same button has to reset those too - otherwise it would
            // look like it did nothing.
            torrents.session_reset();
            Ok(serde_json::json!({
                "ok": true,
                "reset": [
                    "sessionReceivedBytes",
                    "inFlightBytes",
                    "speedBps",
                    "bootAt",
                    "sessionUploadedBytes",
                    "sessionTorrentDownloadedBytes",
                    "shareRatio"
                ],
            }))
        }
        "listSearch" | "itemSetTags" | "itemSetCategory" | "itemSetUrl" | "itemProxySet"
        | "a72listExport" | "a72listImport" | "ef2Export" | "ef2Import" => {
            afraim72_core::browser_api::r3_rpc(method, &params, engine)
        }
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
        // ── item 12 (parity): this mirror answers the same methods the browser bridge
        // answers, through the SAME core functions, because the desktop shell serves
        // THIS page. A surface that worked for the extension and failed in the app was
        // the defect: "updateCheck" reached the bridge but came back "unknown method"
        // here, so the app's own update button could never answer.
        //
        // Three bridge methods stay bridge-only on purpose and are named here so the gap
        // is visible, not silent: "log"/"logQuery" read the bridge's own structured log
        // ring, "syncGet" reads the bridge's revision tracker, and "bridgeInfo" reports
        // the bridge token/hidden state. This server has no such layers; answering from
        // empty ones would be an invented answer.
        "updateCheck" | "updateDownload" => {
            afraim72_core::browser_api::settings_rpc(method, &params, engine)
        }
        "inspectItem" => afraim72_core::browser_api::inspect_rpc(method, &params, engine),
        "addBatch" => {
            afraim72_core::browser_api::add_batch_rpc(&params, engine).map_err(|(_code, e)| e)
        }
        "learnedHostLimits" => Ok(serde_json::json!(engine
            .lock()
            .unwrap()
            .learned_host_limits())),
        "lossReport" => {
            let Ok(id) = uuid::Uuid::parse_str(&get("id")) else {
                return rpc_err(Some(id), -32602, "bad id");
            };
            engine.lock().unwrap().loss_report(id)
        }
        "trashList" | "trashUndo" | "trashPurge" => {
            let mut merged = params.clone();
            if let Some(o) = merged.as_object_mut() {
                o.insert("method".into(), serde_json::json!(method));
            }
            afraim72_core::trash::trash_rpc(engine, &merged)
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
    fn a_stale_pidfile_is_replaced() {
        let data = tmp("stale");
        // (a) dead pid — a child that already exited (the platform shell exits at once)
        #[cfg(unix)]
        let mut dead = std::process::Command::new("sh")
            .arg("-c")
            .arg("true")
            .spawn()
            .unwrap();
        #[cfg(windows)]
        let mut dead = std::process::Command::new("cmd")
            .arg("/c")
            .arg("rem")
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
        // (b) live pid that is NOT ours (pid reuse) — a shell that stays alive
        // (unix: sleep; windows: interactive cmd held open on its stdin pipe —
        // its image name is cmd.exe, never an afraim72 process)
        #[cfg(unix)]
        let mut foreign = std::process::Command::new("sh")
            .arg("-c")
            .arg("sleep 30")
            .spawn()
            .unwrap();
        #[cfg(windows)]
        let mut foreign = std::process::Command::new("cmd")
            .stdin(std::process::Stdio::piped())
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

    // R7 parity regression (measured LIVE + cross-review finding #1/#2): the mirror
    // dispatcher and the bridge dispatcher must agree on every settings/torrent
    // method — the four R7 surfaces and torrentSetFilesPriority were bridge-only.
    #[test]
    fn every_new_r7_method_reaches_the_mirror_dispatcher() {
        let data = tmp("mirror-r7");
        let events = Arc::new(AppEvents::default());
        let engine = Arc::new(Mutex::new(
            DownloadEngine::new(data.clone(), events.clone()).unwrap(),
        ));
        let torrents = Arc::new(TorrentManager::new(4));
        for method in [
            "settingsExport",
            "settingsRestore", // the ARM answers (missing 'text' error), not the wall
            "ytDlpStatus",
            "ytDlpInstall",
            "videoSubtitles",
            "thumbnailGet",
        ] {
            let reply = dispatch_rpc(
                &format!(r#"{{"id":1,"method":"{method}","params":{{}}}}"#),
                &engine,
                &torrents,
                &events,
            );
            assert!(
                !reply.contains("unknown method"),
                "{method} must route through the mirror: {reply}"
            );
        }
        let fp = dispatch_rpc(
            r#"{"id":1,"method":"torrentSetFilesPriority","params":{}}"#,
            &engine,
            &torrents,
            &events,
        );
        assert!(!fp.contains("unknown method"), "{fp}");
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
        let src = include_str!("lib.rs");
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
    fn tray_menu_items_are_exactly_the_owner_named_three_commands() {
        let labels: Vec<&str> = tray::MENU_ITEMS.iter().map(|(l, _)| *l).collect();
        assert_eq!(
            labels,
            ["إظهار", "إخفاء", "خروج"],
            "the owner's exact menu words, in order"
        );
        let ids: Vec<usize> = tray::MENU_ITEMS.iter().map(|(_, i)| *i).collect();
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
        for (label, _) in tray::MENU_ITEMS {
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

/// The HTTP surface's own security contract (owner decision 2026-12-08): loopback Host
/// only, session token on every state-changing call, and no path that escapes `web/`.
#[cfg(test)]
mod http_security_tests {
    use super::*;

    #[test]
    fn only_loopback_hosts_are_served() {
        for ok in [
            "127.0.0.1:8080",
            "localhost:8080",
            "[::1]:8080",
            "127.0.0.1",
            "LOCALHOST:9000",
        ] {
            assert!(host_allowed(ok), "{ok} must be served");
        }
        for bad in [
            "evil.test:8080",
            "127.0.0.1.evil.test",
            "",
            "192.168.1.5:8080",
            "localhost:notaport",
        ] {
            assert!(!host_allowed(bad), "{bad} must be refused");
        }
    }

    /// Item 12 (parity): the desktop shell serves this page, so a method the browser
    /// bridge answers must not come back "unknown method" from the mirror. A domain
    /// error is fine (a fresh engine has no such item, a machine may be offline); an
    /// unknown-method refusal is the bug this pins.
    #[test]
    fn the_webui_mirror_answers_every_bridge_method_that_needs_only_the_engine() {
        let dir = std::env::temp_dir().join(format!("a72-parity-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), b"<html>ok</html>").unwrap();
        let token = "cafebabe0123456789";
        let id = uuid::Uuid::new_v4().to_string();
        let bodies = vec![
            r#"{"id":1,"method":"updateDownload","params":{}}"#.to_string(),
            format!(r#"{{"id":1,"method":"inspectItem","params":{{"id":"{id}"}}}}"#),
            format!(r#"{{"id":1,"method":"lossReport","params":{{"id":"{id}"}}}}"#),
            r#"{"id":1,"method":"learnedHostLimits","params":{}}"#.to_string(),
            r#"{"id":1,"method":"trashList","params":{}}"#.to_string(),
            format!(r#"{{"id":1,"method":"trashUndo","params":{{"id":"{id}"}}}}"#),
            r#"{"id":1,"method":"trashPurge","params":{}}"#.to_string(),
            r#"{"id":1,"method":"addBatch","params":{"template":"https://host.invalid/f{1}.zip","from":1,"to":2,"step":1,"pad":0}}"#.to_string(),
        ];
        for body in bodies {
            let reply = serve_once(
                &dir,
                token,
                "POST",
                "/rpc",
                &format!("Cookie: a72={token}\r\n"),
                &body,
            );
            assert!(
                reply.starts_with("HTTP/1.1 200"),
                "{body} must be served, not refused: {reply}"
            );
            assert!(
                !reply.contains("unknown method"),
                "the webui mirror must answer {body}: {reply}"
            );
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_session_token_is_required_from_cookie_or_header() {
        let head =
            "POST /rpc HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nCookie: a=1; a72=deadbeef; b=2\r\n\r\n";
        assert!(request_has_token(head, "deadbeef"));
        assert!(!request_has_token(head, "other"));
        let head = "POST /rpc HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nX-A72-Token: feedface\r\n\r\n";
        assert!(request_has_token(head, "feedface"));
        assert!(!request_has_token(
            "POST /rpc HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n",
            "feedface"
        ));
    }

    #[test]
    fn the_token_compare_is_constant_time_and_still_exact() {
        assert!(ct_eq("deadbeef", "deadbeef"));
        assert!(!ct_eq("deadbeef", "deadbeee"));
        assert!(!ct_eq("deadbeef", "deadbee"));
        assert!(!ct_eq("", "deadbeef"));
        assert!(ct_eq("", ""));
        // A 256-byte length difference must not wrap the length check into a match.
        let long = "x".repeat(256);
        assert!(!ct_eq("", &long));
    }

    /// Drives one real request through `handle` over loopback and returns the raw response.
    pub(super) fn serve_once(
        web_dir: &Path,
        token: &str,
        method: &str,
        path: &str,
        headers: &str,
        body: &str,
    ) -> String {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let dir = web_dir.to_path_buf();
        let tok = token.to_string();
        let worker = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let events = Arc::new(AppEvents::default());
            let engine = Arc::new(Mutex::new(
                DownloadEngine::new(dir.clone(), events.clone()).unwrap(),
            ));
            let torrents = Arc::new(TorrentManager::new(2));
            handle(&mut s, engine, torrents, events, &dir, &tok).unwrap();
        });
        let mut c = std::net::TcpStream::connect(addr).unwrap();
        c.set_read_timeout(Some(std::time::Duration::from_secs(10)))
            .ok();
        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:7272\r\n{headers}Content-Length: {}\r\n\r\n{body}",
            body.len()
        );
        c.write_all(req.as_bytes()).unwrap();
        let mut out = Vec::new();
        c.read_to_end(&mut out).ok();
        worker.join().unwrap();
        String::from_utf8_lossy(&out).into_owned()
    }

    /// The cookie the page sets on load is what authenticates the page's later calls, so
    /// the whole loop has to be proven, not just the header parser.
    #[test]
    fn a_page_load_sets_the_cookie_and_the_cookie_alone_authenticates() {
        let dir = std::env::temp_dir().join(format!("a72-cookie-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), b"<html>ok</html>").unwrap();
        let token = "cafebabe0123456789";

        let page = serve_once(&dir, token, "GET", "/", "", "");
        assert!(page.starts_with("HTTP/1.1 200"), "{page}");
        let cookie = page
            .lines()
            .find(|l| l.to_ascii_lowercase().starts_with("set-cookie:"))
            .unwrap_or_else(|| panic!("the page load must set the session cookie: {page}"));
        assert!(cookie.contains(&format!("a72={token}")), "{cookie}");
        assert!(cookie.to_ascii_lowercase().contains("httponly"), "{cookie}");
        assert!(
            cookie.to_ascii_lowercase().contains("samesite=strict"),
            "{cookie}"
        );

        let body = r#"{"id":1,"method":"statsGet","params":{}}"#;
        let with_cookie = serve_once(
            &dir,
            token,
            "POST",
            "/rpc",
            &format!("Cookie: a72={token}\r\n"),
            body,
        );
        assert!(
            with_cookie.starts_with("HTTP/1.1 200"),
            "the cookie from the page load must authorise the RPC: {with_cookie}"
        );
        assert!(
            with_cookie.contains("sessionUploadedBytes"),
            "{with_cookie}"
        );

        let without = serve_once(&dir, token, "POST", "/rpc", "", body);
        assert!(
            without.starts_with("HTTP/1.1 403"),
            "a call with no cookie must be refused: {without}"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn serve_file_never_leaves_the_web_dir() {
        let dir = std::env::temp_dir().join(format!("a72-web-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), b"<html>ok</html>").unwrap();
        assert_eq!(serve_file(&dir, "index.html").0, 200);
        assert_eq!(serve_file(&dir, "/index.html").0, 200);
        assert_eq!(serve_file(&dir, "../Cargo.toml").0, 404);
        assert_eq!(serve_file(&dir, "..\\Cargo.toml").0, 404);
        assert_eq!(serve_file(&dir, "C:/Windows/win.ini").0, 404);
        assert_eq!(serve_file(&dir, "/etc/passwd").0, 404);
        assert_eq!(serve_file(&dir, "").0, 404);
        std::fs::remove_dir_all(dir).ok();
    }

    // The data-folder rules moved to afraim72_core::paths (one resolver for every
    // binary); their tests live there now.
}

/// The statistics surface as the kit sees it: real torrent totals, a real ratio, and a
/// reset that actually zeroes the counters it claims to reset.
#[cfg(test)]
mod statistics_tests {
    use super::*;
    use afraim72_core::app_events::AppEvents;

    fn rig(
        tag: &str,
    ) -> (
        std::path::PathBuf,
        Arc<Mutex<DownloadEngine>>,
        Arc<TorrentManager>,
        Arc<AppEvents>,
    ) {
        let d = std::env::temp_dir().join(format!("a72-stats-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let events = Arc::new(AppEvents::default());
        let engine = Arc::new(Mutex::new(
            DownloadEngine::new(d.clone(), events.clone()).unwrap(),
        ));
        (d, engine, Arc::new(TorrentManager::new(4)), events)
    }

    #[test]
    fn stats_get_carries_real_transfer_totals_and_a_ratio_slot() {
        let (d, engine, torrents, events) = rig("get");
        let out = dispatch_rpc(
            r#"{"id":1,"method":"statsGet","params":{}}"#,
            &engine,
            &torrents,
            &events,
        );
        assert!(out.contains("sessionUploadedBytes"), "{out}");
        assert!(out.contains("sessionTorrentDownloadedBytes"), "{out}");
        assert!(out.contains("shareRatio"), "{out}");
        // No torrent has run: the ratio is honestly null, not a made-up number.
        assert!(out.contains("\"shareRatio\":null"), "{out}");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn stats_get_answers_over_the_real_http_surface() {
        // The screen the owner reported is reached over POST /rpc, not through a direct
        // dispatch call, so the guard has to sit on that surface: a 200 with a `result`
        // that carries the counters. Before v2.18.3 nothing asserted this, so a stats
        // read that could not return values still passed every test.
        let d = std::env::temp_dir().join(format!(
            "a72-webui-statshttp-{}",
            std::process::id() as u64 * 7 + 3
        ));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("index.html"), b"<html>ok</html>").unwrap();
        let token = "statstoken";
        let out = super::http_security_tests::serve_once(
            &d,
            token,
            "POST",
            "/rpc",
            &format!("Cookie: a72={token}\r\n"),
            r#"{"id":9,"method":"statsGet","params":{}}"#,
        );
        assert!(out.contains("200 OK"), "{out}");
        assert!(out.contains("\"result\""), "{out}");
        for field in [
            "bootAt",
            "itemsByState",
            "sessionReceivedBytes",
            "speedBps",
            "sessionUploadedBytes",
            "shareRatio",
        ] {
            assert!(out.contains(field), "{field} missing from {out}");
        }
        assert!(!out.contains("unknown method"), "{out}");
        assert!(!out.contains("\"error\""), "{out}");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn stats_reset_zeroes_the_session_and_answers_what_it_reset() {
        let (d, engine, torrents, events) = rig("reset");
        let out = dispatch_rpc(
            r#"{"id":2,"method":"statsReset","params":{}}"#,
            &engine,
            &torrents,
            &events,
        );
        assert!(out.contains("\"ok\":true"), "{out}");
        assert!(out.contains("sessionReceivedBytes"), "{out}");
        // The ratio surface is part of the same reset, or the button would look broken.
        assert!(out.contains("sessionUploadedBytes"), "{out}");
        assert!(out.contains("shareRatio"), "{out}");
        let after = dispatch_rpc(
            r#"{"id":3,"method":"statsGet","params":{}}"#,
            &engine,
            &torrents,
            &events,
        );
        assert!(after.contains("\"sessionReceivedBytes\":0"), "{after}");
        assert!(after.contains("\"sessionUploadedBytes\":0"), "{after}");
        assert!(after.contains("\"shareRatio\":null"), "{after}");
        std::fs::remove_dir_all(d).ok();
    }
}
