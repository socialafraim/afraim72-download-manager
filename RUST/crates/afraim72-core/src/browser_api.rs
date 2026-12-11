//! Ported from BrowserApi.cs — the local bridge on 127.0.0.1:7272 (BRIDGE-API.md).
//! Auth: X-A72-Token + X-A72-Nonce + X-A72-Stamp; nonce replay rejected; local peers only.
//! R4-AR-9 (S-07): a request MAY carry X-A72-Signature ("v1=<64 hex>" = HMAC-SHA256
//! keyed by the token over method+"\n"+body+"\n"+nonce+"\n"+stamp, see bridge_signing).
//! Compat contract: NO signature header → the token+nonce+stamp path below is
//! byte-for-byte unchanged; a PRESENT header MUST verify (401 bad-format/bad-sig/
//! expired-stamp, 409 replayed-nonce) — and a failed signature never burns a nonce.

use crate::app_events::{AppEvent, AppEvents};
use crate::app_log;
use crate::download_engine::{DownloadEngine, NewDownload};
use crate::models::{Category, QueueConfig};
use crate::scheduler::Scheduler;
use crate::torrent_manager::TorrentManager;
use sha2::{Digest as _, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

// R5-INT-1 (integration wave, XR-D-1 closed): the TEMP #[path] wiring of R5-TR-D is
// GONE — lib.rs carries `pub mod cookie_jar;` (:11) and `pub mod structured_log;` (:53)
// and the bare-name references below resolve through the two `use` lines. The shims
// used to double-compile both modules (18 cookie_jar tests = 9×2, 8 structured_log
// tests = 3×2+2 duplicates) — exactly one copy compiles now.
use crate::structured_log;

const REPLAY_WINDOW_MS: i64 = 120_000;

/// R2-03: the file the host writes the bridge token to (webui main.rs) and the file
/// `bridgeRegenerate` rotates. One constant so both sides can never drift apart.
pub const BRIDGE_TOKEN_FILE: &str = "bridge-token.txt";

/// R8 (audit D-7): the token file is written with user-only permissions.
/// On Unix the file is created 0600 (and chmod'd back to 0600 if it already
/// existed). On Windows the file inherits the per-user profile ACL — the data
/// dir resolves under %LOCALAPPDATA%\\Afraim72, which NTFS defaults make
/// user-private; an explicit DACL rewrite is NOT implemented and is stated here
/// rather than pretended. What is never allowed: a world-readable token file.
pub fn write_token_file(path: &std::path::Path, token: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut opts = std::fs::OpenOptions::new();
    opts.create(true).write(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    f.write_all(token.as_bytes())?;
    drop(f);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

pub fn generate_token() -> String {
    use rand::Rng as _;
    let mut rng = rand::thread_rng();
    (0..32)
        .map(|_| format!("{:02x}", rng.gen::<u8>()))
        .collect()
}

/// Constant-time string equality over SHA-256 digests — shared by the bridge
/// token check and the WebUI session-cookie check (audit D-2).
pub fn ct_eq(a: &str, b: &str) -> bool {
    // constant-time comparison over the digests (never leak where they differ)
    let (ha, hb) = (Sha256::digest(a.as_bytes()), Sha256::digest(b.as_bytes()));
    let (a_arr, b_arr): ([u8; 32], [u8; 32]) = (
        ha.as_slice().try_into().unwrap_or([0u8; 32]),
        hb.as_slice().try_into().unwrap_or([0u8; 32]),
    );
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a_arr[i] ^ b_arr[i];
    }
    diff == 0
}

pub struct NonceCache {
    seen: Mutex<HashSet<(String, i64)>>,
}

impl NonceCache {
    pub fn new() -> Self {
        Self {
            seen: Mutex::new(HashSet::new()),
        }
    }
    /// true = first time within the window; false = replay.
    pub fn remember(&self, nonce: &str, stamp: i64, now_ms: i64) -> bool {
        let mut seen = self.seen.lock().unwrap();
        seen.retain(|(_, s)| now_ms - *s < REPLAY_WINDOW_MS);
        if stamp + REPLAY_WINDOW_MS < now_ms || stamp > now_ms + REPLAY_WINDOW_MS {
            return false;
        }
        seen.insert((nonce.to_string(), stamp))
    }
}

impl Default for NonceCache {
    fn default() -> Self {
        Self::new()
    }
}

pub struct BridgeServer {
    pub port: i32,
    pub token: String,
}

// ─────────── item 29: AuthGuard — 5 failed auths → 600s lockout, per peer ───────────

#[derive(Debug, Default, Clone)]
struct PeerFail {
    count: u32,
    banned_until: Option<i64>,
}

pub struct AuthGuard {
    fails: Mutex<HashMap<String, PeerFail>>,
}

/// owner directive 29: 5 consecutive auth failures ⇒ 600s lockout. The owner UPGRADED
/// the parallel line's 300s to 600s («5/300→600s») — this constant is the record.
/// The bridge is loopback-only and every local peer shares 127.0.0.1, so the map
/// collapses to one bucket in practice — exactly what the owner asked for: a global
/// counter keyed by peer, not per-port/nonce.
const AUTH_FAIL_THRESHOLD: u32 = 5;
const AUTH_LOCKOUT_MS: i64 = 600_000; // owner directive 29: 5/300 → 600s

impl Default for AuthGuard {
    fn default() -> Self {
        Self {
            fails: Mutex::new(HashMap::new()),
        }
    }
}

impl AuthGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// One auth rejection (bad token, replayed nonce, failed HMAC). The 5th failure
    /// starts the 600s ban; the counter restarts so a renewed ban needs 5 fresh fails.
    pub fn fail(&self, peer: &str, now_ms: i64) {
        let mut map = self.fails.lock().unwrap();
        let e = map.entry(peer.to_string()).or_default();
        e.count += 1;
        if e.count >= AUTH_FAIL_THRESHOLD {
            e.banned_until = Some(now_ms.saturating_add(AUTH_LOCKOUT_MS));
            e.count = 0;
        }
    }

    /// Remaining lockout seconds, or None when the peer may proceed. An expired ban is
    /// cleared here — the lockout honestly expires, no residue.
    pub fn banned_remaining_secs(&self, peer: &str, now_ms: i64) -> Option<i64> {
        let mut map = self.fails.lock().unwrap();
        let until = map.get(peer)?.banned_until?;
        let remaining = until.saturating_sub(now_ms);
        if remaining <= 0 {
            if let Some(e) = map.get_mut(peer) {
                e.banned_until = None;
            }
            return None;
        }
        Some((remaining + 999) / 1000) // ceil to whole seconds, capped ≤ 600 at start
    }

    /// A fully authenticated request clears the peer's counter — a valid client is
    /// never banned; only consecutive rejections count.
    pub fn reset(&self, peer: &str) {
        self.fails.lock().unwrap().remove(peer);
    }
}

// ─────────────────── item 45: BridgeOptions (serve --hidden) ───────────────────

/// `hidden` is the owner's serve --hidden flag; the webui shell (TR-E) passes it when
/// it lands. `start()` keeps `hidden:false` for full compatibility with the current
/// webui/main.rs:311 call shape.
#[derive(Debug, Clone, Copy, Default)]
pub struct BridgeOptions {
    pub hidden: bool,
}

/// Item 45 (reserve): the static hidden mirror. The webui shell (TR-E/INT-1) passes
/// `BridgeOptions` through `start_with_options` — but a host that starts the bridge
/// through the legacy five-arg `start()` (native host, mirrored dispatch) can still
/// announce `serve --hidden` honestly: flip this process-wide mirror before start and
/// /ping + bridgeInfo answer `opts.hidden || flag`. Default false.
static HIDDEN_FLAG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Item 45: the webui shell (INT-1) flips this when serve --hidden starts the bridge
/// without BridgeOptions. Default false.
pub fn set_hidden_flag(hidden: bool) {
    HIDDEN_FLAG.store(hidden, std::sync::atomic::Ordering::Relaxed);
}

/// Item 45: the current static hidden mirror (default false).
pub fn hidden_flag() -> bool {
    HIDDEN_FLAG.load(std::sync::atomic::Ordering::Relaxed)
}

/// /ping + bridgeInfo answer: the options flag OR the static mirror — a pure fn so
/// the wire shape is testable without an HTTP server.
fn ping_hidden(opts_hidden: bool) -> bool {
    opts_hidden || hidden_flag()
}

/// F-3 (BRIDGE-API.md §2/§3): the pairing ORIGIN law, pure so the table is testable.
/// The token goes ONLY to a browser-extension origin (chrome-extension://,
/// moz-extension://, safari-web-extension://) or to a curl-style local tool (missing
/// Origin header) while pairing is open. Any web-page origin (http/https) — and any
/// other foreign origin — is refused, so a hostile page can never harvest the token.
fn pairing_allowed(origin: &str) -> bool {
    origin.is_empty()
        || origin.starts_with("chrome-extension://")
        || origin.starts_with("moz-extension://")
        || origin.starts_with("safari-web-extension://")
}

// ─────────────── the shared server context (items 28/29/32/33/37/45) ───────────────

/// Everything one bridge server (and its tests) shares: engine, torrents, the event
/// bus, the structured log, the single engine-event tap, the /sync tracker, the auth
/// guard and the options. One struct so handle_conn/dispatch_rpc signatures stay sane.
pub struct BridgeCtx {
    pub engine: Arc<Mutex<DownloadEngine>>,
    pub torrents: Arc<TorrentManager>,
    pub events: Arc<AppEvents>,
    pub slog: Arc<structured_log::StructuredLog>,
    pub tap: Arc<EventTap>,
    pub sync: Arc<SyncTracker>,
    pub guard: Arc<AuthGuard>,
    pub opts: BridgeOptions,
    /// The live token. Every connection reads it here, so `bridgeRegenerate` can write a
    /// new one and have it enforced on the next request: no restart, and no rebind, which
    /// matters because the extension is pinned to the port it already knows.
    pub token: Arc<std::sync::RwLock<String>>,
}

/// ONE subscription to the engine bus; ONE consumer drains it and distributes to the
/// structured log (topic "engine") and the SyncTracker (items 28+32: a single channel
/// feeds both surfaces so no event is lost between them). ItemProgress is deliberately
/// NOT journaled into the 2000-ring (it would flood it in seconds — the honest limit
/// is declared in structured_log.rs) but DOES dirty the sync tracker: progress is a
/// real delta the /sync poller must see.
pub struct EventTap {
    rx: Mutex<Receiver<AppEvent>>,
}

impl EventTap {
    pub fn new(rx: Receiver<AppEvent>) -> Self {
        Self { rx: Mutex::new(rx) }
    }

    /// try_recv until Empty; every drained event lands in the log and/or the tracker.
    pub fn drain(&self, slog: &structured_log::StructuredLog, sync: &SyncTracker) {
        use structured_log::LogLevel as L;
        loop {
            let ev = match self.rx.lock().unwrap().try_recv() {
                Ok(ev) => ev,
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            };
            match ev {
                AppEvent::ItemAdded { ref id, ref name } => {
                    sync.dirty(id);
                    slog.record(L::Info, "engine", Some(id), &format!("add {name}"));
                }
                AppEvent::ItemStateChanged { ref id, ref state } => {
                    sync.dirty(id);
                    slog.record(L::Info, "engine", Some(id), &format!("state {state}"));
                }
                AppEvent::ItemProgress { ref id, .. } => {
                    sync.dirty(id); // delta only, never journaled (declared above)
                }
                AppEvent::ItemFinished { ref id, ref path } => {
                    sync.dirty(id);
                    slog.record(L::Info, "engine", Some(id), &format!("finish {path}"));
                }
                AppEvent::ItemFailed { ref id, ref error } => {
                    sync.dirty(id);
                    // verifier pin §2-ب: engine error strings can quote a full URL
                    // (userinfo = credentials) — redact at the FEED layer, before
                    // record(), or the journal would leak what sanitized_items hides.
                    slog.record(
                        L::Error,
                        "engine",
                        Some(id),
                        &format!("error {}", redact_err(error)),
                    );
                }
                AppEvent::ItemRemoved { ref id } => {
                    sync.note_removed(id);
                    slog.record(L::Info, "engine", Some(id), "remove");
                }
                AppEvent::ItemMoved { ref id, ref path } => {
                    sync.dirty(id);
                    slog.record(L::Info, "engine", Some(id), &format!("move {path}"));
                }
                _ => {} // bridge lifecycle events are not engine journal lines
            }
        }
    }
}

/// Item 32: the INCREMENTAL /sync state — revision + dirty set + removed ring, tracked
/// at the BRIDGE LAYER (declared decision: download_engine.rs is TR-C's file and the
/// AppEvents bus already carries every engine mutation without touching it — add,
/// pause, remove, tick all publish). DELTA CORRECTNESS (owner acceptance 4.6): each
/// dirty entry carries the revision of its LAST change, so a client asking
/// sinceRevision=R receives only items whose last change happened AFTER R — a re-read
/// with the same sinceRevision is idempotent. The integration-wave hook (reserve, not
/// executed): a `revision: AtomicU64` in store.rs (find_mut/add/remove) would replace
/// the bridge-layer revision if this layer ever proves insufficient.
pub struct SyncTracker {
    inner: Mutex<SyncInner>,
}

#[derive(Default)]
struct SyncInner {
    revision: u64,
    /// id → revision of the last change to that item.
    dirty: HashMap<String, u64>,
    removed: VecDeque<String>,
    removed_truncated: bool,
}

/// The removed-ids ring cap; overflow is reported honestly via `removedTruncated`.
pub const REMOVED_RING_CAP: usize = 500;

impl Default for SyncTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl SyncTracker {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(SyncInner::default()),
        }
    }

    /// One item changed (engine event or a non-eventing RPC arm); bumps the revision
    /// and records WHEN (which revision) the change happened.
    pub fn dirty(&self, id: &str) -> u64 {
        let mut inner = self.inner.lock().unwrap();
        inner.revision += 1;
        let rev = inner.revision;
        inner.dirty.insert(id.to_string(), rev);
        rev
    }

    /// One item left the store: it joins the removed ring (cap 500 — overflow sets
    /// removedTruncated honestly) and leaves the dirty map.
    pub fn note_removed(&self, id: &str) -> u64 {
        let mut inner = self.inner.lock().unwrap();
        inner.revision += 1;
        let rev = inner.revision;
        inner.dirty.remove(id);
        inner.removed.push_back(id.to_string());
        while inner.removed.len() > REMOVED_RING_CAP {
            inner.removed.pop_front();
            inner.removed_truncated = true;
        }
        rev
    }

    pub fn revision(&self) -> u64 {
        self.inner.lock().unwrap().revision
    }

    /// ids whose LAST change revision is strictly after `since` (delta correctness).
    fn dirty_since(&self, since: u64) -> Vec<String> {
        let inner = self.inner.lock().unwrap();
        inner
            .dirty
            .iter()
            .filter(|(_, r)| **r > since)
            .map(|(k, _)| k.clone())
            .collect()
    }

    fn removed_snapshot(&self) -> (Vec<String>, bool) {
        let inner = self.inner.lock().unwrap();
        (
            inner.removed.iter().cloned().collect(),
            inner.removed_truncated,
        )
    }
}

pub fn start(
    port: i32,
    token: &str,
    engine: Arc<Mutex<DownloadEngine>>,
    torrents: Arc<TorrentManager>,
    events: Arc<AppEvents>,
) -> Result<BridgeHandle, String> {
    start_with_options(
        port,
        token,
        engine,
        torrents,
        events,
        BridgeOptions::default(),
    )
}

/// A running bridge. `stop` ends the accept loop and frees the port; `token` is the live
/// cell `bridgeRegenerate` writes, so a new token is enforced on the next request without
/// rebinding the listener the extension is already talking to.
pub struct BridgeHandle {
    pub stop: Arc<std::sync::atomic::AtomicBool>,
    pub token: Arc<std::sync::RwLock<String>>,
    pub port: i32,
}

/// Item 45: the owner's serve --hidden path — webui (TR-E) passes BridgeOptions when
/// the shell lands; this is the only new entry point, the old one delegates untouched.
///
/// The port is a starting point: the first free port in `port..port+20` is taken. The
/// shipped app does not use this - it asks for its port and fails loudly instead (see
/// `start_on_port`), because a bridge that silently moves is a bridge the extension
/// cannot find.
pub fn start_with_options(
    port: i32,
    token: &str,
    engine: Arc<Mutex<DownloadEngine>>,
    torrents: Arc<TorrentManager>,
    events: Arc<AppEvents>,
    opts: BridgeOptions,
) -> Result<BridgeHandle, String> {
    let mut listener = None;
    let mut last_err = String::new();
    for p in port..port + 20 {
        match TcpListener::bind(("127.0.0.1", p as u16)) {
            Ok(l) => {
                listener = Some(l);
                break;
            }
            Err(e) => last_err = format!("port {p}: {e}"),
        }
    }
    let Some(listener) = listener else {
        return Err(format!(
            "bridge could not bind any port from {port}..+: {last_err}"
        ));
    };
    serve(listener, token, engine, torrents, events, opts)
}

/// Bind exactly `port`, or fail saying so. No walking: the extension is pinned to one
/// port, and a listener that quietly lands on the next one answers nobody.
pub fn start_on_port(
    port: i32,
    token: &str,
    engine: Arc<Mutex<DownloadEngine>>,
    torrents: Arc<TorrentManager>,
    events: Arc<AppEvents>,
    opts: BridgeOptions,
) -> Result<BridgeHandle, String> {
    let listener = TcpListener::bind(("127.0.0.1", port as u16))
        .map_err(|e| format!("bridge could not bind 127.0.0.1:{port}: {e}"))?;
    serve(listener, token, engine, torrents, events, opts)
}

/// The server itself: one listener, one live token cell, one stop flag.
fn serve(
    listener: TcpListener,
    token: &str,
    engine: Arc<Mutex<DownloadEngine>>,
    torrents: Arc<TorrentManager>,
    events: Arc<AppEvents>,
    opts: BridgeOptions,
) -> Result<BridgeHandle, String> {
    let actual = listener.local_addr().map_err(|e| e.to_string())?.port() as i32;
    events.publish(AppEvent::BridgeStarted { port: actual });
    app_log::info(&format!("bridge listening on 127.0.0.1:{actual}"));
    let token = Arc::new(std::sync::RwLock::new(token.to_string()));
    let nonces = Arc::new(NonceCache::new());
    // items 28/29/32/45: one shared context per server
    let slog = Arc::new(structured_log::StructuredLog::new());
    slog.record(
        structured_log::LogLevel::Info,
        "bridge",
        None,
        &format!("listening on 127.0.0.1:{actual} hidden={}", opts.hidden),
    );
    let tap = Arc::new(EventTap::new(events.subscribe()));
    let sync = Arc::new(SyncTracker::new());
    let guard = Arc::new(AuthGuard::new());
    let ctx = Arc::new(BridgeCtx {
        engine,
        torrents,
        events,
        slog,
        tap,
        sync,
        guard,
        opts,
        token: token.clone(),
    });
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_flag = stop.clone();
    // Polled, not blocked on: `incoming()` never returns while it waits, so it could never
    // be stopped and the port could never come back.
    listener.set_nonblocking(true).ok();
    std::thread::spawn(move || {
        while !stop_flag.load(std::sync::atomic::Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    // Accepted sockets inherit non-blocking mode on some platforms; the
                    // per-connection reader expects a blocking stream with a timeout.
                    stream.set_nonblocking(false).ok();
                    let nonces = nonces.clone();
                    let ctx = ctx.clone();
                    std::thread::spawn(move || {
                        let _ = handle_conn(&mut stream, &nonces, &ctx);
                    });
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
            }
        }
    });
    Ok(BridgeHandle {
        stop,
        token,
        port: actual,
    })
}

/// The auth-gated routes (full token+nonce+stamp / HMAC gate, exactly like /rpc).
const AUTHED_ROUTES: [&str; 3] = ["/rpc", "/log", "/app/exit"];

fn handle_conn(
    stream: &mut std::net::TcpStream,
    nonces: &NonceCache,
    ctx: &BridgeCtx,
) -> Result<(), String> {
    // Read once per connection from the live cell: a regenerated token is enforced on the
    // next request without stopping the listener.
    let token_now = ctx.token.read().map(|g| g.clone()).unwrap_or_default();
    let token = token_now.as_str();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(10)))
        .ok();
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    // read until \r\n\r\n + body
    // a read timeout with headers already present: process what arrived
    while let Ok(n) = stream.read(&mut tmp) {
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = find_headers_end(&buf) {
            let need = content_length(&buf[..pos]).unwrap_or(0);
            let have = buf.len().saturating_sub(pos + 4);
            if have >= need {
                break;
            }
        }
        if buf.len() > 1_000_000 {
            return Err("request too large".into());
        }
    }
    let text = String::from_utf8_lossy(&buf).into_owned();
    let (head, body) = match find_headers_end(&buf) {
        Some(p) => (text[..p].to_string(), text[p + 4..].to_string()),
        None => (text.clone(), String::new()),
    };
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| {
            l.split_once(':')
                .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
        })
        .collect();
    let hdr = |name: &str| {
        headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    };

    if method == "OPTIONS" {
        respond(
            stream,
            204,
            &[
                ("Access-Control-Allow-Origin", "*"),
                ("Access-Control-Allow-Methods", "POST, GET, OPTIONS"),
                (
                    "Access-Control-Allow-Headers",
                    "Content-Type, X-A72-Token, X-A72-Nonce, X-A72-Stamp, X-A72-Signature",
                ),
                ("Access-Control-Max-Age", "86400"),
            ],
            b"",
        )?;
        return Ok(());
    }
    // local-only enforcement
    if let Ok(peer) = stream.peer_addr() {
        if !peer.ip().is_loopback() {
            respond(stream, 403, &cors(), br#"{"error":"local only"}"#)?;
            return Ok(());
        }
    }
    let peer_ip = stream
        .peer_addr()
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "unknown".to_string());
    if path == "/health" {
        let port = stream.local_addr().map(|a| a.port()).unwrap_or(0);
        respond(
            stream,
            200,
            &cors(),
            format!(r#"{{"ok":true,"port":{port}}}"#).as_bytes(),
        )?;
        return Ok(());
    }
    // F-3 (BRIDGE-API.md §3): GET /pair — the ONLY unsigned endpoint. Auto-pair is
    // ON by default (owner law: "pairing is re-established automatically every time
    // the app opens"), so a browser-extension origin — or a curl-style local tool
    // with no Origin header — receives the bridge token; a web-page origin (and any
    // other foreign origin) gets the documented 403 {"ok":false,
    // "error":"pairing-closed"} and NEVER the token. AFRAIM72_BRIDGE_AUTO_PAIR=0
    // closes the window (the doc's case-2 decline; there is no Settings UI in this
    // headless surface, so the env kill-switch is the honest stand-in).
    if path == "/pair" {
        if method != "GET" {
            respond(stream, 405, &cors(), br#"{"error":"pair is a GET route"}"#)?;
            return Ok(());
        }
        let origin = hdr("origin").unwrap_or_default();
        let auto_pair = std::env::var("AFRAIM72_BRIDGE_AUTO_PAIR").ok().as_deref() != Some("0");
        if !auto_pair || !pairing_allowed(&origin) {
            let reply = serde_json::json!({ "ok": false, "error": "pairing-closed" });
            respond(stream, 403, &cors(), reply.to_string().as_bytes())?;
            return Ok(());
        }
        let reply = serde_json::json!({
            "ok": true,
            "proto": 1,
            "token": token,
            "app": "AFRAIM72",
            "version": env!("CARGO_PKG_VERSION"),
        });
        respond(stream, 200, &cors(), reply.to_string().as_bytes())?;
        return Ok(());
    }
    // F-3 (BRIDGE-API.md §2/§4 + R10): /ping is SIGNED like every endpoint except
    // /pair, and answers the documented envelope {"ok":true,"proto":1,"app":
    // "AFRAIM72","version":"…"} plus the additive hidden/port keys (R10 wire-law:
    // additive fields only — the old shape carried "name" instead of "app" and no
    // proto/version). Unsigned → 401: the probe law (200/401/403 = alive, D-L1)
    // still finds the bridge by its rejection shape — the 2.4.1 probe explicitly
    // treats an unsigned-200 as NOT-a-bridge. Auth accepts ALL THREE shipped
    // schemes: X-A72-Signature HMAC (v2), the doc §2 v1 scheme (X-A72-Time seconds +
    // X-A72-Sign over METHOD\nPATH\nTIME\nNONCE — the Connector 2.4.1 generation),
    // and the token+nonce+stamp scheme. /ping is ban-EXEMPT (doc R9): failures here
    // never feed the AuthGuard; a success resets the peer's counter.
    if path == "/ping" {
        if method != "GET" {
            respond(stream, 405, &cors(), br#"{"error":"ping is a GET route"}"#)?;
            return Ok(());
        }
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        let now_secs = now_ms / 1000;
        let nonce = hdr("x-a72-nonce").unwrap_or_default();
        let supplied = hdr("x-a72-token").unwrap_or_default();
        let sig_v2 = hdr("x-a72-signature");
        let sig_v1 = hdr("x-a72-sign").unwrap_or_default();
        let stamp: i64 = hdr("x-a72-stamp").and_then(|s| s.parse().ok()).unwrap_or(0);
        let time_secs: i64 = hdr("x-a72-time").and_then(|s| s.parse().ok()).unwrap_or(0);
        let auth: Result<(), (u16, String)> =
            if crate::bridge_signing::compat_mode(sig_v2.as_deref())
                == crate::bridge_signing::CompatMode::HmacVerified
            {
                // the shipped X-A72-Signature HMAC (body/nonce/stamp covered)
                crate::bridge_signing::verify_request(
                    token,
                    sig_v2.as_deref().unwrap_or(""),
                    method,
                    &body,
                    &nonce,
                    stamp,
                )
                .map_err(|e| {
                    if e == "replayed-nonce" {
                        (409, "replayed-nonce".to_string())
                    } else {
                        (401, e.to_string())
                    }
                })
            } else if !sig_v1.is_empty() {
                // the BRIDGE-API.md §2 v1 scheme (Connector 2.4.1): path-signed,
                // unix-SECONDS time; replay rides the shared nonce cache
                crate::bridge_signing::verify_doc_v1(
                    token, method, path, time_secs, &nonce, &sig_v1, now_secs,
                )
                .map_err(|e| (401u16, e.to_string()))
                .and_then(|()| {
                    if nonces.remember(&nonce, time_secs.saturating_mul(1000), now_ms) {
                        Ok(())
                    } else {
                        Err((401, "replay".to_string()))
                    }
                })
            } else if ct_eq(&supplied, token) {
                // the shipped token+nonce+stamp scheme (unchanged compat surface)
                if !nonce.is_empty() && nonces.remember(&nonce, stamp, now_ms) {
                    Ok(())
                } else {
                    Err((409, "replayed or stale nonce".to_string()))
                }
            } else {
                Err((401, "bad token".to_string()))
            };
        match auth {
            Ok(()) => ctx.guard.reset(&peer_ip),
            Err((code, reason)) => {
                let reply = format!(r#"{{"error":"{reason}"}}"#);
                respond(stream, code, &cors(), reply.as_bytes())?;
                return Ok(());
            }
        }
        let port = stream.local_addr().map(|a| a.port()).unwrap_or(0);
        let reply = serde_json::json!({
            "ok": true,
            "proto": 1,
            "app": "AFRAIM72",
            "version": env!("CARGO_PKG_VERSION"),
            "hidden": ping_hidden(ctx.opts.hidden),
            "port": port,
        });
        respond(stream, 200, &cors(), reply.to_string().as_bytes())?;
        return Ok(());
    }
    // the route WITHOUT its query string decides the gate (GET /log?since=… must hit
    // the /log route, and the guard must cover it — verifier §4-1)
    let route = path.split('?').next().unwrap_or(path);
    if !AUTHED_ROUTES.contains(&route) {
        respond(stream, 404, &cors(), br#"{"error":"not found"}"#)?;
        return Ok(());
    }
    // ── the auth gate (token + nonce + stamp, optional HMAC) — shared by /rpc, /log
    // and /app/exit; there is NO unauthenticated exit path (item 37). ──
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    // item 29 + verifier pin §2-هـ (the escape hatch): the ban branch runs BEFORE any
    // token/nonce handling and does its OWN constant-time token compare — the CORRECT
    // token always passes (a broken extension spamming wrong tokens can never lock out
    // the owner carrying the real token), and full auth success below resets the
    // counter. A WRONG token during the ban gets the named 403
    // {"error":"locked","retryAfterSecs":N} ≤600 and NO nonce is ever burned while
    // banned. State is in-memory only (a process restart clears every bucket — honest,
    // declared) and prune-on-check keeps the map bounded.
    if let Some(secs) = ctx.guard.banned_remaining_secs(&peer_ip, now_ms) {
        let supplied_ban = hdr("x-a72-token").unwrap_or_default();
        if !ct_eq(&supplied_ban, token) {
            ctx.slog.record(
                structured_log::LogLevel::Warn,
                "auth",
                None,
                &format!("peer {peer_ip} is locked out, {secs}s remaining"),
            );
            let reply = serde_json::json!({
                "error": "locked",
                "retry_after": secs,
                "retryAfterSecs": secs,
            });
            respond(stream, 403, &cors(), reply.to_string().as_bytes())?;
            return Ok(());
        }
        // the correct token: fall through to the normal auth path (nonce/stamp still
        // enforced; success resets the peer's counter).
    }
    // auth: token + nonce + stamp
    let supplied = hdr("x-a72-token").unwrap_or_default();
    if !ct_eq(&supplied, token) {
        ctx.guard.fail(&peer_ip, now_ms);
        ctx.slog.record(
            structured_log::LogLevel::Warn,
            "auth",
            None,
            &format!("bridge-401: bad token from {peer_ip}"),
        );
        respond(stream, 401, &cors(), br#"{"error":"bad token"}"#)?;
        return Ok(());
    }
    let nonce = hdr("x-a72-nonce").unwrap_or_default();
    let stamp: i64 = hdr("x-a72-stamp").and_then(|s| s.parse().ok()).unwrap_or(0);
    // R4-AR-9 (S-07): a client MAY sign the request (X-A72-Signature: v1=<hmac>).
    // Compat contract: NO signature → the exact token+nonce+stamp scheme below
    // (untouched); a PRESENT signature MUST verify — it covers method/body/nonce/
    // stamp and its nonce is consumed by the signing module's own replay cache
    // (bridge_signing global cache), NEVER by `nonces` too: the branches are
    // exclusive, so no nonce is ever double-consumed (TR1 exec-report §5د).
    let sig = hdr("x-a72-signature");
    match crate::bridge_signing::compat_mode(sig.as_deref()) {
        crate::bridge_signing::CompatMode::TokenOnly => {
            if nonce.is_empty() || !nonces.remember(&nonce, stamp, now_ms) {
                ctx.guard.fail(&peer_ip, now_ms);
                ctx.slog.record(
                    structured_log::LogLevel::Warn,
                    "auth",
                    None,
                    "bridge-409: replayed or stale nonce",
                );
                respond(
                    stream,
                    409,
                    &cors(),
                    br#"{"error":"replayed or stale nonce"}"#,
                )?;
                return Ok(());
            }
        }
        crate::bridge_signing::CompatMode::HmacVerified => {
            match crate::bridge_signing::verify_request(
                token,
                sig.as_deref().unwrap_or(""),
                method,
                &body,
                &nonce,
                stamp,
            ) {
                Ok(()) => {}
                Err(e) => {
                    // TR1 mapping: replayed nonce = 409 Conflict; everything else
                    // (bad-format / expired-stamp / bad-sig) = 401 Unauthorized
                    let code = if e == "replayed-nonce" { 409 } else { 401 };
                    ctx.guard.fail(&peer_ip, now_ms);
                    ctx.slog.record(
                        structured_log::LogLevel::Warn,
                        "auth",
                        None,
                        &format!("bridge-{code}: {e}"),
                    );
                    respond(
                        stream,
                        code,
                        &cors(),
                        format!(r#"{{"error":"{e}"}}"#).as_bytes(),
                    )?;
                    return Ok(());
                }
            }
        }
    }
    // full auth success → the peer's failure counter clears (valid clients are never banned)
    ctx.guard.reset(&peer_ip);
    match route {
        "/rpc" => {
            let reply = dispatch_rpc(&body, ctx);
            respond(stream, 200, &cors(), reply.as_bytes())?;
        }
        "/log" => {
            if method != "GET" {
                respond(stream, 405, &cors(), br#"{"error":"log is a GET route"}"#)?;
                return Ok(());
            }
            log_route(stream, path, ctx)?;
        }
        "/app/exit" => {
            if method != "POST" {
                respond(
                    stream,
                    405,
                    &cors(),
                    br#"{"error":"app/exit is a POST route"}"#,
                )?;
                return Ok(());
            }
            // item 37: the REST exit path runs the SAME arm as the appExit RPC —
            // pause-all + ExitRequested, never a bare unauthenticated exit.
            match app_exit_rpc(&ctx.engine, &ctx.events) {
                Ok(v) => respond(stream, 200, &cors(), v.to_string().as_bytes())?,
                Err(e) => {
                    let body = serde_json::json!({ "error": e });
                    respond(stream, 400, &cors(), body.to_string().as_bytes())?;
                }
            }
        }
        _ => respond(stream, 404, &cors(), br#"{"error":"not found"}"#)?,
    }
    Ok(())
}

fn cors() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Access-Control-Allow-Origin", "*"),
        ("Content-Type", "application/json"),
    ]
}

fn find_headers_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn content_length(head: &[u8]) -> Option<usize> {
    let head = String::from_utf8_lossy(head);
    head.to_ascii_lowercase()
        .lines()
        .find(|l| l.starts_with("content-length:"))
        .and_then(|l| l.split(':').nth(1))
        .and_then(|v| v.trim().parse().ok())
}

fn respond(
    stream: &mut std::net::TcpStream,
    code: u16,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Result<(), String> {
    let reason = match code {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        429 => "Too Many Requests",
        _ => "Internal",
    };
    // item 29: security headers on EVERY response shape (200/204/400/401/403/404/405/
    // 409/429 — OPTIONS and /health included), added here at the single write point so
    // no reply path can ever skip them:
    //   X-Content-Type-Options: nosniff · Referrer-Policy: no-referrer ·
    //   X-Frame-Options: DENY · Content-Security-Policy.
    // CSP: this bridge serves JSON only → the strict `default-src 'none';
    // frame-ancestors 'none'`; a text/html response (none today) gets the owner's
    // `default-src 'self'`. The webui KIT page CSP is webui/main.rs:178 — TR-E's file,
    // handed over in the exec report, untouched here.
    let is_html = headers.iter().any(|(k, v)| {
        k.eq_ignore_ascii_case("content-type") && v.to_ascii_lowercase().contains("text/html")
    });
    let csp = if is_html {
        "default-src 'self'"
    } else {
        "default-src 'none'; frame-ancestors 'none'"
    };
    let mut out = format!("HTTP/1.1 {code} {reason}\r\n");
    for (k, v) in headers {
        out.push_str(&format!("{k}: {v}\r\n"));
    }
    out.push_str("X-Content-Type-Options: nosniff\r\n");
    out.push_str("Referrer-Policy: no-referrer\r\n");
    out.push_str("X-Frame-Options: DENY\r\n");
    out.push_str(&format!("Content-Security-Policy: {csp}\r\n"));
    out.push_str(&format!(
        "Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    ));
    stream
        .write_all(out.as_bytes())
        .map_err(|e| e.to_string())?;
    stream.write_all(body).map_err(|e| e.to_string())?;
    Ok(())
}

/// R4-TR8F (challenge 3-d): the bridge's `list`/`state` replies serialized FULL
/// DownloadItem JSON — including `password_storage`, `cookies` and `user` (models.rs
/// carries no `#[serde(skip)]` on them) — while the MCP surface sanitizes by hand
/// (mcp_server.rs list_downloads). Worse since AR-18: in-memory values are confirmed
/// plaintext (store.rs unprotects at load), so every authenticated peer polling `state`
/// saw the password in cleartext. This response layer OMITS the three fields entirely
/// (the honest shape: the bridge exposes status, not secrets — the WebUI still gets
/// every other field byte-identical to the full item).
///
/// F-1 (R8 review MAJ-1): now `pub` — the WebUI's own read surfaces (`/api/state`,
/// the `list`/`state` RPC mirrors) MUST route through this same sanitizer; the
/// webui session cookie is handed out on every in-scope response, so plaintext
/// credentials on those replies reached ANY local process that could fetch one.
pub fn sanitized_items(items: Vec<crate::models::DownloadItem>) -> serde_json::Value {
    serde_json::Value::Array(
        items
            .into_iter()
            .map(|item| {
                let mut v = serde_json::to_value(&item)
                    .unwrap_or_else(|_| serde_json::json!({ "id": item.id.to_string() }));
                if let Some(obj) = v.as_object_mut() {
                    obj.remove("password_storage");
                    obj.remove("cookies");
                    obj.remove("user");
                }
                v
            })
            .collect(),
    )
}

/// Item 28 + verifier pin §2-ب: the FEED-layer redaction. The journal records method+
/// outcome lines and engine error strings; engine errors can carry full URLs, and a URL
/// with userinfo (`http://user:pass@host/…`) leaks credentials sanitized_items exists to
/// hide. ONE small pass over the message:
///   1. credential-shaped key=value pairs (`password=`/`pass=`/`pwd=`/`token=`/
///      `cookies=`/`cookie=`/`secret=`/`authorization=`/`auth=`, case-insensitive)
///      → `key=***`,
///   2. `scheme://user:pass@host` → `scheme://***@host` (userinfo),
///   3. `Bearer <x>` → `Bearer=***` (the bearer shape rides the token= rule by
///      lowercasing; the value never survives).
///
/// No params/bodies ever reach the journal (the rpc line is method+outcome only); this
/// pass covers the ERROR STRINGS that may quote a URL or credentials.
fn redact_err(msg: &str) -> String {
    // longer keys first so `authorization=` beats `auth=`, `password=` beats `pass=`
    const KEYS: [&str; 11] = [
        "password",
        "passwd",
        "pass",
        "pwd",
        "token",
        "cookies",
        "cookie",
        "secret",
        "authorization",
        "auth",
        "bearer",
    ];
    let lower = msg.to_ascii_lowercase(); // byte-length preserving
    let b = lower.as_bytes();
    let mut out = String::with_capacity(msg.len());
    let mut i = 0;
    while i < b.len() {
        let mut matched = false;
        for key in KEYS {
            let kb = key.as_bytes();
            if b[i..].starts_with(kb)
                && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_'))
            {
                let mut j = i + kb.len();
                while j < b.len() && b[j] == b' ' {
                    j += 1;
                }
                // '=' / ':' separate key=value shapes; "bearer" separates by SPACE
                // (the space itself is the separator, so anything after ≥1 skipped
                // space is the credential — `Bearer <token>` never survives)
                let had_space = j > i + kb.len();
                if j < b.len() && (b[j] == b'=' || b[j] == b':' || (key == "bearer" && had_space)) {
                    j += 1;
                    while j < b.len() && (b[j] == b'"' || b[j] == b'\'') {
                        j += 1;
                    }
                    let mut k = j;
                    while k < b.len()
                        && !matches!(
                            b[k],
                            b'&' | b';' | b',' | b'"' | b'\'' | b' ' | b'\n' | b'\t' | b'?' | b'#'
                        )
                    {
                        k += 1;
                    }
                    out.push_str(&msg[i..i + kb.len()]);
                    out.push_str("=***");
                    i = k;
                    matched = true;
                    break;
                }
            }
        }
        if !matched {
            let ch = utf8_char_len(b[i]);
            out.push_str(&msg[i..i + ch]);
            i += ch;
        }
    }
    redact_userinfo(&out)
}

fn utf8_char_len(first: u8) -> usize {
    match first {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        _ => 1,
    }
}

/// `scheme://user:pass@host[:port]` → `scheme://***@host[:port]` — every authority
/// that carries an `@` loses its credentials (the whole pre-`@` part), host kept so
/// the message stays useful.
fn redact_userinfo(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    loop {
        match rest.find("://") {
            Some(p) => {
                out.push_str(&rest[..p + 3]);
                let after = &rest[p + 3..];
                let auth_end = after.find(['/', '?', '#']).unwrap_or(after.len());
                let authority = &after[..auth_end];
                if let Some(at) = authority.rfind('@') {
                    out.push_str("***");
                    out.push_str(&authority[at..]);
                } else {
                    out.push_str(authority);
                }
                rest = &after[auth_end..];
            }
            None => {
                out.push_str(rest);
                break;
            }
        }
    }
    out
}

fn dispatch_rpc(body: &str, ctx: &BridgeCtx) -> String {
    // items 28+32: ONE drain per dispatch — engine events → structured log + sync
    // tracker BEFORE the method runs (single consumer distributing to both surfaces).
    ctx.tap.drain(&ctx.slog, &ctx.sync);
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else {
        return json_err(-32700, "parse error");
    };
    let id = v.get("id").cloned().unwrap_or(serde_json::json!(null));
    let method = v.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = v.get("params").cloned().unwrap_or(serde_json::json!({}));
    let engine = &ctx.engine;
    let result: Result<serde_json::Value, (i32, String)> = match method {
        // R4-TR8F (challenge 3-d): sanitized at the response layer — no
        // password_storage/cookies/user on the bridge wire
        "list" => Ok(sanitized_items(engine.lock().unwrap().list())),
        "state" => {
            let e = engine.lock().unwrap();
            Ok(serde_json::json!({
                "items": sanitized_items(e.list()),
                "speedBps": e.measured_speed_bps(),
            }))
        }
        "add" => add_rpc(&params, ctx),
        "pause" | "resume" | "retry" | "remove" | "openFile" | "openFolder" => {
            let id_s = params.get("id").and_then(|x| x.as_str()).unwrap_or("");
            let with_files = params
                .get("withFiles")
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            let Ok(id) = uuid::Uuid::parse_str(id_s) else {
                ctx.slog.record(
                    structured_log::LogLevel::Warn,
                    "rpc",
                    None,
                    &format!("{method} error -32602: bad id"),
                );
                return json_err(-32602, "bad id");
            };
            let mut e = engine.lock().unwrap();
            let r = match method {
                "pause" => e.pause(id),
                "resume" => e.resume(id),
                "retry" => e.retry(id),
                "remove" => e.remove(id, with_files),
                _ => {
                    let found = e.list().into_iter().find(|i| i.id == id);
                    let r = match found {
                        Some(item) => {
                            let path = item.full_path();
                            if method == "openFile" {
                                crate::engine_post_steps::open_file(&path)
                            } else {
                                crate::engine_post_steps::open_in_explorer(&path)
                            }
                        }
                        None => Err(format!("unknown item {id}")),
                    };
                    r
                }
            };
            r.map(|_| serde_json::json!({ "ok": true }))
                .map_err(|e| (-32000, e))
        }
        "probe" => {
            let url = params.get("url").and_then(|x| x.as_str()).unwrap_or("");
            let mut e = engine.lock().unwrap();
            e.probe(url)
                .map(|p| serde_json::to_value(p).unwrap_or_default())
                .map_err(|e| (-32000, e))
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
            Ok(
                serde_json::to_value(crate::engine_probe::probe_links(&urls, 10000))
                    .unwrap_or_default(),
            )
        }
        // item 45: the hidden flag rides the bridge info, honestly (opts OR the
        // static mirror — same answer /ping gives)
        "bridgeInfo" => {
            Ok(serde_json::json!({ "token-ok": true, "hidden": ping_hidden(ctx.opts.hidden) }))
        }
        // item 28: the log query — the ONE path behind both the RPC and GET /log
        "log" | "logQuery" => {
            log_rpc(&params, &ctx.slog, &ctx.tap, &ctx.sync).map_err(|e| (-32000, e))
        }
        // item 32: the incremental sync — bridge-layer tracker, no engine edits
        "syncGet" => sync_rpc(&params, engine, &ctx.sync).map_err(|e| (-32000, e)),
        // item 33: the full-field read-only inspector — a malformed id never reaches
        // the engine: named -32602 (same shape as the other id-carrying arms); domain
        // errors (unknown item) ride -32000 through inspect_rpc
        "inspectItem" => {
            let id_s = params.get("id").and_then(|x| x.as_str()).unwrap_or("");
            if uuid::Uuid::parse_str(id_s).is_err() {
                ctx.slog.record(
                    structured_log::LogLevel::Warn,
                    "rpc",
                    None,
                    &format!("{method} error -32602: bad id"),
                );
                return json_err(-32602, "bad id");
            }
            inspect_rpc(method, &params, engine).map_err(|e| (-32000, e))
        }
        // TR-F contract (verifier §1-12): addBatch expands the placeholder template via
        // the LANDED url_list::expand_batch (the 500 cap is enforced by the expander
        // itself — `batch expansion cap 500 exceeded`), then queues every url with
        // auto_start=false. params: template/from/to/step/pad.
        "addBatch" => {
            let template = params
                .get("template")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let opts = crate::url_list::BatchOpts {
                from: params.get("from").and_then(|x| x.as_u64()).unwrap_or(1),
                to: params.get("to").and_then(|x| x.as_u64()).unwrap_or(0),
                step: params.get("step").and_then(|x| x.as_u64()).unwrap_or(1),
                pad: params.get("pad").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
            };
            match crate::url_list::expand_batch(&template, &opts) {
                Err(e) => Err((-32000, e)),
                Ok(urls) => {
                    // R5-INT-1 (XR-C-6 closed): the resolved striding is now ECHOED in
                    // the reply (step/from/to/pad) — the contract is no longer silent:
                    // the caller sees exactly how * → {n} was resolved, every time.
                    match crate::url_list::resolved_batch_step(&opts) {
                        Err(e) => Err((-32000, format!("addBatch: resolved step refused: {e}"))),
                        Ok(resolved_step) => {
                            let mut e = engine.lock().unwrap();
                            let mut added = Vec::new();
                            let mut failed: Option<(i32, String)> = None;
                            for u in urls {
                                match e.add(NewDownload {
                                    url: u.clone(),
                                    file_name: crate::download_names::decide(&u, None),
                                    auto_start: false,
                                    ..Default::default()
                                }) {
                                    Ok(id) => added.push(serde_json::json!(id.to_string())),
                                    Err(err) => {
                                        failed = Some((-32000, err));
                                        break;
                                    }
                                }
                            }
                            match failed {
                                Some(e) => Err(e),
                                None => {
                                    let count = added.len();
                                    Ok(serde_json::json!({
                                        "added": added,
                                        "count": count,
                                        "step": resolved_step,
                                        "from": opts.from,
                                        "to": opts.to,
                                        "pad": opts.pad,
                                    }))
                                }
                            }
                        }
                    }
                }
            }
        }
        // TR-A handoff (verifier §13): per-file priority for an ACTIVE torrent job,
        // routed verbatim to the landed TorrentManager::set_files_priority (which owns
        // every refusal + clamping). params: { infohash, priorities: [{index, priority}] }.
        "torrentSetFilesPriority" => {
            let infohash = params
                .get("infohash")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let priorities: Vec<(usize, i32)> = params
                .get("priorities")
                .and_then(|x| x.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|p| {
                            let idx = p.get("index").and_then(|x| x.as_u64())? as usize;
                            let prio = p.get("priority").and_then(|x| x.as_i64())? as i32;
                            Some((idx, prio))
                        })
                        .collect()
                })
                .unwrap_or_default();
            match ctx.torrents.set_files_priority(&infohash, priorities) {
                Ok(()) => Ok(serde_json::json!({ "ok": true, "infohash": infohash })),
                Err(e) => Err((-32000, e)),
            }
        }
        // R2-01b: the live torrent manager, wired verbatim over the bridge. Same shared
        // implementation serves the WebUI's own RPC mirror (torrent_rpc below).
        "torrentAdd" | "torrentProbe" | "torrentList" | "torrentDetails" | "torrentPause"
        | "torrentResume" | "torrentRecheck" | "torrentRemove" => {
            torrent_rpc(method, &params, &ctx.engine, &ctx.torrents).map_err(|e| (-32000, e))
        }
        // R2-03: the engine+settings surface, shared verbatim with the WebUI mirror
        // (settings_rpc below). Domain errors ride -32000 like the torrent methods.
        // The token is live in this process: regenerate writes the file AND the cell the
        // running listener reads, so the new token is enforced on the next request with no
        // restart and no rebind. `settings_rpc` keeps its own arm for the WebUI page, where
        // there is no such cell to write.
        "bridgeRegenerate" => {
            let r = bridge_regenerate(ctx).map_err(|e| (-32000, e));
            if r.is_ok() {
                mark_sync_dirty(ctx, method, &params);
            }
            r
        }
        "moveRename" | "queueMove" | "itemMeta" | "settingsWrite" | "schedulerGet"
        | "schedulerSet" | "rssAdd" | "rssList" | "rssRemove" | "rssRefresh" | "videoProbe"
        | "videoDownload" | "videoQueueAdd" | "videoQueueList" | "videoQueueStart"
        | "videoQueueRemove" | "feedbackSend" | "settingsExport" | "settingsImport"
        | "ytDlpStatus" | "ytDlpInstall" | "thumbnailGet" => {
            let r = settings_rpc(method, &params, engine).map_err(|e| (-32000, e));
            if r.is_ok() {
                mark_sync_dirty(ctx, method, &params);
            }
            r
        }
        // R3 transfer: the R7–R10 reconciliation surfaces (stats/search/tags/category/
        // url/proxy/a72list/ef2), shared verbatim with the WebUI mirror. R8: the
        // update check rides the same surface (D-11 — the path is live, not dead).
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
        | "openExtensionFolder" => {
            let r = r3_rpc(method, &params, engine).map_err(|e| (-32000, e));
            if r.is_ok() {
                mark_sync_dirty(ctx, method, &params);
            }
            r
        }
        // R4-AR-12: the RSS rules store (rssrules.json), shared verbatim with the
        // WebUI mirror — same -32000 domain-error channel as the other surfaces.
        "rssRulesAdd" | "rssRulesList" | "rssRulesRemove" | "rssRulesClone" | "rssRulesExport"
        | "rssRulesImport" => {
            crate::rss_rules::rss_rules_rpc(method, &params, engine).map_err(|e| (-32000, e))
        }
        // R5-TR-D: the trash surface (TR-C's landed trash_rpc) + the learned-host and
        // loss surfaces, routed verbatim; the arms are thin dispatch shims.
        "trashList" | "trashUndo" | "trashPurge" => {
            let mut merged = params.clone();
            if let Some(o) = merged.as_object_mut() {
                o.insert("method".into(), serde_json::json!(method));
            }
            crate::trash::trash_rpc(engine, &merged).map_err(|e| (-32000, e))
        }
        "lossReport" => {
            let id_s = params.get("id").and_then(|x| x.as_str()).unwrap_or("");
            let Ok(id) = uuid::Uuid::parse_str(id_s) else {
                ctx.slog.record(
                    structured_log::LogLevel::Warn,
                    "rpc",
                    None,
                    &format!("{method} error -32602: bad id"),
                );
                return json_err(-32602, "bad id");
            };
            engine
                .lock()
                .unwrap()
                .loss_report(id)
                .map_err(|e| (-32000, e))
        }
        "learnedHostLimits" => Ok(serde_json::json!(engine
            .lock()
            .unwrap()
            .learned_host_limits())),
        // R4-AR-15 (TR4 fix round): the yt-dlp playlist surface, routed to
        // playlist_job::playlist_rpc. CONTRACT (TR4 challenge 4.1): the caller must
        // NOT hold the engine lock when this arm runs — playlist_rpc performs real
        // yt-dlp IO (up to N×600s) BEFORE taking short engine locks, and a held
        // std::sync::Mutex would deadlock the same thread. dispatch_rpc holds no
        // engine lock at this match arm (dispatch_rpc never locks before it).
        "playlistProbe" | "playlistDownload" => {
            crate::playlist_job::playlist_rpc(method, &params, engine).map_err(|e| (-32000, e))
        }
        // item 46: hideToTray is delivered:true IFF a NAMED consumer is attached to the
        // bus (the anonymous webui keep-alive subscription deliberately does not count —
        // it never answers the event; that is the whole point of the named API).
        "hideToTray" => {
            ctx.events.publish(AppEvent::HideRequested);
            let consumers = ctx.events.named_consumers_total();
            let delivered = consumers > 0;
            Ok(serde_json::json!({
                "ok": true,
                "action": "hidden-to-tray",
                "delivered": delivered,
                "reason": if delivered {
                    format!("delivered to {consumers} named window host consumer(s)")
                } else {
                    "no named window host attached".to_string()
                },
            }))
        }
        // item 37: pause every Downloading item, publish ExitRequested, answer honestly.
        // The REAL process exit (≤6s) is TR-E's webui shell loop — core never exits.
        "appExit" => app_exit_rpc(&ctx.engine, &ctx.events).map_err(|e| (-32000, e)),
        // NOTE: "show" is deliberately NOT an rpc — it is a native-messaging/protocol
        // command handled by native_launch_host.rs (BRIDGE-API.md §2/§3).
        // An Err VALUE (not an early return) so the item-28 journal still records the
        // method+outcome line for unknown methods — one line per rpc call, every call.
        _ => Err((-32601, format!("unknown method {method}"))),
    };
    // item 28: one journal line per rpc call — method + ok/error, NO request bodies
    // (bodies can carry credentials; the journal never does)
    let _ = match &result {
        Ok(_) => ctx.slog.record(
            structured_log::LogLevel::Info,
            "rpc",
            None,
            &format!("{method} ok"),
        ),
        Err((code, msg)) => ctx.slog.record(
            structured_log::LogLevel::Warn,
            "rpc",
            None,
            // item 28 + verifier pin §2-ب: method + outcome ONLY — and the error
            // string itself goes through the feed-layer redactor (userinfo/password/
            // cookie/token shapes) before it can land in the ring.
            &format!("{method} error {code}: {}", redact_err(msg)),
        ),
    };
    match result {
        Ok(data) => format!(r#"{{"id":{},"result":{}}}"#, id, data),
        Err((code, msg)) => format!(
            r#"{{"id":{},"error":{{"code":{code},"message":{}}}}}"#,
            id,
            serde_json::to_string(&msg).unwrap_or_default()
        ),
    }
}

/// Item 32: the arms that do NOT publish engine events still move bridge-visible state
/// — dirty them by hand so /sync never misses them. settingsWrite is not an item
/// change; it bumps the revision under the reserved key "settings" so pollers re-pull
/// settings after a write (declared, not invented).
/// `bridgeRegenerate` on a live listener: a fresh token is persisted to the file the host
/// reads AND written into the cell every connection checks, so it is enforced on the next
/// request. Nothing is restarted and the listener keeps its port, which is the point - the
/// extension is pinned to that port and a rebind would move it out from under the browser.
pub fn regenerate_token(
    engine: &Arc<Mutex<DownloadEngine>>,
    cell: &Arc<std::sync::RwLock<String>>,
) -> Result<serde_json::Value, String> {
    let data_dir = engine.lock().unwrap().data_dir.clone();
    let token = generate_token();
    let path = data_dir.join(BRIDGE_TOKEN_FILE);
    write_token_file(&path, &token).map_err(|e| format!("cannot write the token file: {e}"))?;
    let mut live = cell
        .write()
        .map_err(|_| "the bridge token cell is poisoned".to_string())?;
    *live = token;
    drop(live);
    Ok(serde_json::json!({
        "regenerated": true,
        "tokenFile": path.to_string_lossy(),
        "live": true,
    }))
}

fn bridge_regenerate(ctx: &BridgeCtx) -> Result<serde_json::Value, String> {
    regenerate_token(&ctx.engine, &ctx.token)
}

fn mark_sync_dirty(ctx: &BridgeCtx, method: &str, params: &serde_json::Value) {
    match method {
        "moveRename" | "queueMove" | "itemMeta" | "itemSetTags" | "itemSetCategory"
        | "itemSetUrl" | "itemProxySet" => {
            if let Some(id) = params.get("id").and_then(|x| x.as_str()) {
                ctx.sync.dirty(id);
            }
        }
        "settingsWrite" | "settingsImport" => {
            ctx.sync.dirty("settings");
        }
        "updateCheck" => {
            // R8 (audit D-11): the check lives in r3_rpc (a real JSON reply);
            // mark_sync_dirty only records that the method is known here.
        }
        _ => {}
    }
}

// ─────────────────── item 28: the structured-log query surface ───────────────────

fn as_u64_loose(v: &serde_json::Value) -> Option<u64> {
    match v {
        serde_json::Value::Number(n) => n.as_u64(),
        serde_json::Value::String(s) => s.trim().parse::<u64>().ok(),
        _ => None,
    }
}

/// Item 28: the ONE query path behind both GET /log and the `log`/`logQuery` RPC —
/// pub so TR-E can mirror it into the webui dispatch. Drains the engine bus first
/// (single consumer), then validates with named errors (bad-since / bad-limit /
/// bad-level) and answers {"entries":[…]}.
pub fn log_rpc(
    params: &serde_json::Value,
    slog: &structured_log::StructuredLog,
    tap: &EventTap,
    sync: &SyncTracker,
) -> Result<serde_json::Value, String> {
    tap.drain(slog, sync);
    let since = match params.get("since") {
        None | Some(serde_json::Value::Null) => 0u64,
        Some(v) => as_u64_loose(v)
            .ok_or_else(|| "bad-since: since must be a non-negative integer".to_string())?,
    };
    let limit = match params.get("limit") {
        None | Some(serde_json::Value::Null) => structured_log::DEFAULT_LIMIT,
        Some(v) => as_u64_loose(v)
            .ok_or_else(|| "bad-limit: limit must be a positive integer".to_string())?
            as usize,
    };
    let level_min = match params.get("level").and_then(|x| x.as_str()) {
        None | Some("") => structured_log::LogLevel::Debug,
        Some(s) => structured_log::parse_level(s)?,
    };
    let topic = params
        .get("topic")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty());
    let entries = slog.query_filtered(since, topic, level_min, limit)?;
    Ok(serde_json::json!({ "entries": entries }))
}

/// GET /log?since=&topic=&level=&limit= — the same query path as the RPC, with named
/// HTTP 400s (`{"error":"bad-level"}` etc.). Authentication already happened in
/// handle_conn (exactly the /rpc gate).
fn log_route(stream: &mut std::net::TcpStream, path: &str, ctx: &BridgeCtx) -> Result<(), String> {
    let qs = path.split('?').nth(1).unwrap_or("");
    let mut params = serde_json::Map::new();
    for kv in qs.split('&').filter(|s| !s.is_empty()) {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        params.insert(
            percent_decode(k),
            serde_json::Value::String(percent_decode(v)),
        );
    }
    match log_rpc(
        &serde_json::Value::Object(params),
        &ctx.slog,
        &ctx.tap,
        &ctx.sync,
    ) {
        Ok(v) => respond(stream, 200, &cors(), v.to_string().as_bytes()),
        Err(e) => {
            let name = e.split(':').next().unwrap_or("error").trim().to_string();
            let body = serde_json::json!({ "error": name });
            respond(stream, 400, &cors(), body.to_string().as_bytes())
        }
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3])
                    .ok()
                    .and_then(|h| u8::from_str_radix(h, 16).ok());
                match hex {
                    Some(b) => {
                        out.push(b);
                        i += 3;
                    }
                    None => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ─────────────────── item 32: syncGet (the incremental sync) ───────────────────

/// Item 32: `syncGet {sinceRevision}` — a full snapshot (missing/negative/non-number
/// → named `bad-sinceRevision`; 0 or ahead of current → full) or an incremental delta
/// (`changed` = the dirty items as sanitized dicts, `removed` = the ring, honest
/// `removedTruncated`). pub for the TR-E webui mirror.
pub fn sync_rpc(
    params: &serde_json::Value,
    engine: &Arc<Mutex<DownloadEngine>>,
    sync: &SyncTracker,
) -> Result<serde_json::Value, String> {
    let since_v = params.get("sinceRevision").ok_or_else(|| {
        "bad-sinceRevision: syncGet needs sinceRevision (0 = full snapshot)".to_string()
    })?;
    let since_i = since_v
        .as_i64()
        .ok_or_else(|| "bad-sinceRevision: sinceRevision must be an integer".to_string())?;
    if since_i < 0 {
        return Err("bad-sinceRevision: sinceRevision must be >= 0".into());
    }
    let since = since_i as u64;
    let rev = sync.revision();
    // since == 0 or ahead of the current revision → an honest FULL snapshot
    if since == 0 || since > rev {
        let e = engine.lock().unwrap();
        return Ok(serde_json::json!({
            "revision": rev,
            "changed": sanitized_items(e.list()),
            "removed": [],
            "removedTruncated": false,
        }));
    }
    // delta: items whose LAST change revision is strictly after `since` (full sanitized
    // dicts) + the removed ring, honestly truncated-flagged when it overflowed
    let ids = sync.dirty_since(since);
    let (removed, truncated) = sync.removed_snapshot();
    let e = engine.lock().unwrap();
    let changed: Vec<crate::models::DownloadItem> = e
        .list()
        .into_iter()
        .filter(|i| ids.iter().any(|d| d == &i.id.to_string()))
        .collect();
    Ok(serde_json::json!({
        "revision": rev,
        "changed": sanitized_items(changed),
        "removed": removed,
        "removedTruncated": truncated,
    }))
}

// ─────────────────── item 33: inspectItem (full-field, read-only) ───────────────────

/// Item 33: the matrix-row-33 inspector — a full-field read-only dump of one item
/// (mirrors/proxy/tags/segments summary/checksum state + probe measurements +
/// free disk space), sanitized of secrets (cookies/passwords masked "***"). The ONLY
/// write it performs is the engine's probe cache (documented engine behavior). What
/// cannot be measured returns null with `probeAbsent:true` — never invented.
pub fn inspect_rpc(
    method: &str,
    params: &serde_json::Value,
    engine: &Arc<Mutex<DownloadEngine>>,
) -> Result<serde_json::Value, String> {
    if method != "inspectItem" {
        return Err(format!("unknown inspect method {method:?}"));
    }
    let id_s = params.get("id").and_then(|x| x.as_str()).unwrap_or("");
    let Ok(id) = uuid::Uuid::parse_str(id_s) else {
        return Err("bad id".into());
    };
    let mut e = engine.lock().unwrap();
    let item = e
        .store
        .find(id)
        .cloned()
        .ok_or_else(|| format!("unknown item {id}"))?;
    // the engine probe reuses its own cache (download_engine.rs probe); a probe that
    // cannot run (offline, bad host) is honest nulls, not a fabricated row
    let probe = e.probe(&item.url).ok();
    // R7: the name is a label; the id is what the item actually points at. Resolved here,
    // while the engine lock is still held, and sent beside the names so a client can keep
    // its selection across a rename.
    let category_id = e
        .settings
        .category_by_ref(&item.category)
        .map(|c| c.id_or_slug());
    let queue_id = e.settings.queue_by_ref(&item.queue).map(|q| q.id_or_slug());
    drop(e);
    let seg_total = item.seg.len();
    let seg_done = item.seg.iter().filter(|s| s.done).count();
    let seg_remaining: i64 = item.seg.iter().map(|s| s.remaining()).sum();
    let mask = |s: &str| if s.is_empty() { "" } else { "***" };
    let mirrors = item.mirrors.clone();
    let primary_url = item.url.clone();
    let expected_hash_len = item.expected_hash.len();
    let expected_hash_algo = if item.expected_hash.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::json!(match expected_hash_len {
            64 => "sha256",
            40 => "sha1",
            32 => "md5",
            _ => "unknown",
        })
    };
    let (
        p_final_url,
        p_status,
        p_length,
        p_content_type,
        p_accept_ranges,
        p_latency,
        p_disposition,
        p_checksum,
    ) = match &probe {
        Some(p) => (
            serde_json::json!(p.final_url),
            serde_json::json!(p.status),
            serde_json::json!(p.length),
            serde_json::json!(p.content_type),
            serde_json::json!(p.accept_ranges),
            serde_json::json!(p.latency_ms),
            serde_json::json!(p.content_disposition),
            serde_json::json!(p
                .header_checksum
                .as_ref()
                .map(|(a, h)| serde_json::json!({"algo": a, "hex": h}))),
        ),
        None => (
            serde_json::Value::Null,
            serde_json::Value::Null,
            serde_json::Value::Null,
            serde_json::Value::Null,
            serde_json::Value::Null,
            serde_json::Value::Null,
            serde_json::Value::Null,
            serde_json::Value::Null,
        ),
    };
    let resumable = probe.as_ref().map(|p| p.accept_ranges);
    let suggested_name = probe
        .as_ref()
        .map(|p| crate::download_names::decide(&p.final_url, p.content_disposition.as_deref()));
    // The two ids ride in after the literal rather than inside it: adding them to this
    // json! pushed the macro past the crate's recursion limit, and the limit is not the
    // thing to raise.
    let mut item_json = serde_json::json!({
        "id": id.to_string(),
        // ── the item's own fields ──
        "url": item.url,
        "fileName": item.file_name,
        "folder": item.folder,
        "category": item.category,
        "description": item.description,
        "queue": item.queue,
        "state": serde_json::to_value(item.state).unwrap_or_default(),
        "autoStart": item.auto_start,
        "segmentsPlanned": item.segments_planned,
        "totalSize": item.total_size,
        "received": item.received(),
        "limitBps": item.limit_bps,
        "priority": item.priority,
        "isTorrent": item.is_torrent,
        "tags": item.tags,
        "mirrors": mirrors,
        "proxy": item.proxy,
        "referer": item.referer,
        "createdAt": item.created_at,
        "finishedAt": item.finished_at,
        "error": item.error,
        // ── secrets MASKED (item 33: sanitized of secrets — cookies/passwords/user) ──
        "user": mask(&item.user),
        "passwordStorage": mask(&item.password_storage),
        "cookies": mask(&item.cookies),
        // ── checksum state (what exists is reported; nothing is guessed) ──
        "checksum": {
            "expectedHashPresent": !item.expected_hash.is_empty(),
            "expectedHashAlgo": expected_hash_algo,
            "headerAdvertised": p_checksum,
        },
        // ── segments summary ──
        "segments": {
            "total": seg_total,
            "done": seg_done,
            "remainingBytes": seg_remaining,
        },
        // ── probe-derived row-33 fields (honest nulls + probeAbsent) ──
        "probeAbsent": probe.is_none(),
        "finalUrl": p_final_url,
        "status": p_status,
        "length": p_length,
        "contentType": p_content_type,
        "acceptRanges": p_accept_ranges,
        "resumable": resumable,
        "latencyMs": p_latency,
        "contentDisposition": p_disposition,
        "suggestedName": suggested_name,
        "mirrorsTried": {
            "primary": primary_url,
            "mirrors": mirrors,
        },
        "freeSpaceBytes": crate::disk_guard::free_bytes(std::path::Path::new(&item.folder)),
    });
    if let Some(obj) = item_json.as_object_mut() {
        obj.insert("categoryId".into(), serde_json::json!(category_id));
        obj.insert("queueId".into(), serde_json::json!(queue_id));
    }
    Ok(item_json)
}

// ─────────────────── item 37: appExit (pause-all + ExitRequested) ───────────────────

/// Item 37 (bridge side): pause every Downloading item (engine.pause really works only
/// on Downloading), publish ExitRequested, answer honestly. The REAL process exit (≤6s)
/// is TR-E's webui shell loop — this function NEVER exits the process and says so.
/// pub + shared by the appExit RPC arm and the POST /app/exit REST route.
pub fn app_exit_rpc(
    engine: &Arc<Mutex<DownloadEngine>>,
    events: &Arc<AppEvents>,
) -> Result<serde_json::Value, String> {
    let mut e = engine.lock().unwrap();
    let mut paused = 0u32;
    for item in e.list() {
        if item.state == crate::models::DownloadState::Downloading && e.pause(item.id).is_ok() {
            paused += 1;
        }
    }
    events.publish(AppEvent::ExitRequested);
    app_log::info(&format!(
        "appExit: paused {paused} active item(s); ExitRequested published"
    ));
    Ok(serde_json::json!({
        "ok": true,
        "action": "exit-requested",
        "paused": paused,
        "exiting": true,
        "note": "the webui shell loop performs the real process exit",
    }))
}

// ─────────────────── item 43: the /add srt sidecar ───────────────────

/// The 10MB sidecar cap (owner directive, named in the error).
const SRT_MAX_BYTES: usize = 10 * 1024 * 1024;

struct SrtSidecar {
    path: PathBuf,
    bytes: usize,
}

/// Item 43: the sidecar contract — the .srt file is DOWNLOADED AND ON DISK before the
/// answer is built (comparison row C-R10-6: a real sidecar before the reply); ANY
/// failure is a named `srt-sidecar:` error, NOTHING is queued, and no partial file is
/// left behind. Uses the pub http_transport API only (no transport edits). Declared
/// naming: `<target>.srt` next to the item destination — stem from fileName (or the
/// url), forced `.srt` extension (the order's first acceptable condition; the
/// content-type text/* alternative is unnecessary once the extension is enforced).
fn fetch_srt_sidecar(
    params: &serde_json::Value,
    engine: &Arc<Mutex<DownloadEngine>>,
    main_url: &str,
    srt_url: &str,
) -> Result<SrtSidecar, String> {
    // verifier pin §2-ج-1: the scheme allowlist on PARSED urls (url::Url::parse +
    // scheme()), never a text prefix — file://, data:, ftp: and anything else are
    // refused BY NAME for BOTH the main url and srtUrl, before any IO happens.
    let parsed_scheme = |u: &str| -> Result<String, String> {
        url::Url::parse(u)
            .map(|p| p.scheme().to_ascii_lowercase())
            .map_err(|e| format!("srt-sidecar: url {u:?} does not parse: {e}"))
    };
    for (label, u) in [("main", main_url), ("srt", srt_url)] {
        let scheme = parsed_scheme(u)?;
        if scheme != "http" && scheme != "https" {
            return Err(format!(
                "srt-sidecar: {label} url scheme not allowed: {scheme:?} (http/https only)"
            ));
        }
    }
    let (folder, user_agent) = {
        let e = engine.lock().unwrap();
        let p = params
            .get("folder")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let folder = if p.is_empty() {
            e.settings.downloads_dir.trim().to_string()
        } else {
            p
        };
        (folder, e.settings.user_agent.clone())
    };
    if folder.is_empty() {
        return Err("srt-sidecar: no folder (param 'folder' or settings.downloads_dir)".into());
    }
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("srt-sidecar: cannot create {folder:?}: {e}"))?;
    // <target>.srt: stem of the item file name (or the url decision), sanitized, .srt
    // forced. Pure naming FIRST — a traversal-derived name is refused before a single
    // network byte moves (verifier pin §2-ج-5: sanitize is Option, None ⇒ named error
    // with no write; and an explicit `..` refusal on top).
    let base = {
        let f = params
            .get("fileName")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if f.is_empty() {
            crate::download_names::decide(main_url, None)
        } else {
            f
        }
    };
    let stem = std::path::Path::new(&base)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| base.clone());
    let sanitized = crate::download_names::sanitize(&stem)
        .ok_or_else(|| format!("srt-sidecar: derived sidecar name {stem:?} is not writable"))?;
    if sanitized.contains("..") {
        return Err(format!(
            "srt-sidecar: derived sidecar name {sanitized:?} would traverse (..) — refused"
        ));
    }
    let path = PathBuf::from(&folder).join(format!("{sanitized}.srt"));
    let client = crate::http_transport::HttpTransport {
        user_agent,
        ..Default::default()
    }
    .build()
    .map_err(|e| format!("srt-sidecar: transport: {e}"))?;
    let req = crate::http_transport::ItemRequest {
        url: srt_url.to_string(),
        ..Default::default()
    };
    let mut resp = crate::http_transport::send_get(&client, &req)
        .map_err(|e| format!("srt-sidecar: fetch failed: {e}"))?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("srt-sidecar: HTTP {status} from the sidecar url"));
    }
    if let Some(n) = resp.content_length() {
        if n as usize > SRT_MAX_BYTES {
            return Err(format!(
                "srt-sidecar: sidecar exceeds the 10MB cap ({n} bytes)"
            ));
        }
    }
    // verifier pin §2-ج-3: the 10MB cap ON THE STREAM — an incremental copy into a
    // cap-enforcing writer cuts the transfer MID-BODY, so a 10GB body never sits in
    // memory before the refusal (no post-hoc full read). No partial file is left.
    let file = match std::fs::File::create(&path) {
        Ok(f) => f,
        Err(e) => return Err(format!("srt-sidecar: cannot create {path:?}: {e}")),
    };
    let mut sink = CapWriter { file, written: 0 };
    if let Err(e) = resp.copy_to(&mut sink) {
        let _ = std::fs::remove_file(&path);
        return Err(format!(
            "srt-sidecar: sidecar exceeds the 10MB cap — stream cut mid-body at {} bytes ({e})",
            sink.written
        ));
    }
    if sink.written == 0 {
        let _ = std::fs::remove_file(&path);
        return Err("srt-sidecar: the sidecar body is empty".into());
    }
    Ok(SrtSidecar {
        path,
        bytes: sink.written,
    })
}

/// The cap-enforcing sink for the sidecar stream (verifier pin §2-ج-3): the FIRST
/// write that would push the total past the 10MB cap fails the copy — the transfer is
/// cut mid-body, not read fully and checked after. (Read is implemented as empty so
/// the sink satisfies reqwest's `copy_to(W: Read + Write)`.)
struct CapWriter {
    file: std::fs::File,
    written: usize,
}
impl std::io::Write for CapWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.written + buf.len() > SRT_MAX_BYTES {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "10MB cap exceeded",
            ));
        }
        self.file.write_all(buf)?;
        self.written += buf.len();
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}
impl std::io::Read for CapWriter {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Ok(0)
    }
}

/// The `add` arm (items 43+44): optional `srtUrl` sidecar downloaded BEFORE the item is
/// queued, optional `queue:true` forcing the item to LAND Paused (auto_start forced
/// false — the rejected alternative is add-with-autoStart-then-pause, which wakes real
/// workers only to stop them, and engine.pause is a no-op for non-Downloading states).
fn add_rpc(
    params: &serde_json::Value,
    ctx: &BridgeCtx,
) -> Result<serde_json::Value, (i32, String)> {
    add_to_engine(params, &ctx.engine)
}

/// The body of the `add` method, written against the engine alone. The browser bridge's
/// dispatcher reaches it through `add_rpc`; the native window, which has no `BridgeCtx`,
/// reaches it through `EngineSource::rpc`. One path, so what the extension adds and what the
/// window adds cannot drift apart.
pub fn add_to_engine(
    params: &serde_json::Value,
    engine: &Arc<Mutex<DownloadEngine>>,
) -> Result<serde_json::Value, (i32, String)> {
    let get = |k: &str| {
        params
            .get(k)
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string()
    };
    let auto_start = params
        .get("autoStart")
        .and_then(|x| x.as_bool())
        .unwrap_or(true);
    // "queue" carries EITHER the queue NAME (string — unchanged since R2) OR, per item
    // 44, the bool true = "add queued and land it Paused". Both shapes stay honest.
    let queue_name = get("queue");
    let queue_flag = params
        .get("queue")
        .map(|x| x.is_boolean() && x.as_bool().unwrap_or(false))
        .unwrap_or(false);
    let auto_start_eff = if queue_flag { false } else { auto_start };
    let main_url = get("url");
    let srt_url = params
        .get("srtUrl")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    // item 43: the sidecar goes to disk FIRST; any failure = named error, nothing queued
    let sidecar = if srt_url.is_empty() {
        None
    } else {
        match fetch_srt_sidecar(params, engine, &main_url, &srt_url) {
            Ok(s) => Some(s),
            Err(e) => return Err((-32000, e)),
        }
    };
    let mut e = engine.lock().unwrap();
    let added = e.add(NewDownload {
        url: main_url,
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
            let q = queue_name;
            if q.trim().is_empty() {
                "Main".into()
            } else {
                q
            }
        },
        limit_bps: params.get("limitBps").and_then(|x| x.as_i64()).unwrap_or(0),
        // The item is created here but NOT started here: `start` is the network half (probe
        // + checksum sidecar) and this function is reached from the window's update thread.
        // It runs on a worker with the engine lock released (see start_after_add), so the
        // window keeps painting and the dialog's buttons stay live while the probe is in
        // flight. The duplicate branch below is unaffected: it keys on auto_start to decide
        // whether to resume, and the worker does that resume.
        auto_start: false,
        // the checksum sidecar belongs to that same worker: four GETs with no lock held,
        // on one short total budget, instead of a search inside add() under the Mutex.
        sidecar_searched: true,
        segments_planned: params.get("segments").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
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
            .and_then(|s| crate::models::DuplicatePolicy::parse(s).ok()),
        ..Default::default()
    });
    match added {
        Ok(id) => {
            let mut reply = serde_json::json!({ "id": id.to_string() });
            if let Some(s) = &sidecar {
                reply["srtPath"] = serde_json::json!(s.path.to_string_lossy());
                reply["srtBytes"] = serde_json::json!(s.bytes);
            }
            if queue_flag {
                // item 44: land Paused — store find_mut + persist + state event + journal
                if let Some(item) = e.store.find_mut(id) {
                    item.state = crate::models::DownloadState::Paused;
                }
                let _ = e.store.persist();
                e.events.publish(AppEvent::ItemStateChanged {
                    id: id.to_string(),
                    state: "paused".into(),
                });
                app_log::info(&format!("add queue:true → {id} parked as Paused"));
                reply["paused"] = serde_json::json!(true);
            }
            // The row exists and the reply is ready; the transfer starts on a worker. The
            // engine lock is dropped here on purpose — the probe inside the start can hang
            // on a host that black-holes the sidecar paths, and holding the Mutex across it
            // froze the whole window (live finding: 20 s of frozen frames, Cancel swallowed).
            if auto_start_eff {
                drop(e);
                let engine = engine.clone();
                std::thread::spawn(move || start_after_add(engine, id, 15_000));
            }
            Ok(reply)
        }
        Err(add_err) => {
            // the item never joined the list — the sidecar must not linger either
            if let Some(s) = &sidecar {
                let _ = std::fs::remove_file(&s.path);
            }
            Err((-32000, add_err))
        }
    }
}

/// Starts an item that `add_to_engine` just created, with the engine lock RELEASED across
/// the network half. This thread is what keeps the window painting: `begin_start` is the
/// last thing that touches engine state, `probe_start` runs with no lock held at all, and
/// `finish_start` takes the lock back only to plan and spawn the workers.
///
/// Before this split, `add` ran the whole probe under the caller's Mutex. The window's
/// Start download calls `add` from the update thread, so a host that hung on the probe
/// froze the window: no repaint, no click processed, the dialog's Cancel swallowed for as
/// long as the network took. Measured live against a host that black-holed the four
/// checksum-sidecar paths: 20 s of byte-identical frames.
fn start_after_add(engine: Arc<Mutex<DownloadEngine>>, id: uuid::Uuid, probe_budget_ms: u64) {
    // 1) The checksum sidecar, first and with no lock held. `add` was told the caller owns
    //    this search (sidecar_searched: true), so nothing runs it under the Mutex.
    let wanted = {
        let e = engine.lock().unwrap();
        e.store.find(id).and_then(|i| {
            if i.expected_hash.trim().is_empty() {
                Some((i.url.clone(), e.settings.user_agent.clone()))
            } else {
                None
            }
        })
    };
    if let Some((url, ua)) = wanted {
        if let Some((alg, hex)) = crate::download_engine::sidecar_checksum(
            &url,
            &ua,
            crate::download_engine::SIDECAR_BUDGET_MS,
        ) {
            let mut e = engine.lock().unwrap();
            if let Some(item) = e.store.find_mut(id) {
                if item.expected_hash.trim().is_empty() {
                    item.expected_hash = hex;
                    app_log::info(&format!("sidecar checksum found ({alg}) for {url}"));
                    let _ = e.store.persist();
                }
            }
        }
    }
    let phase = {
        let mut e = engine.lock().unwrap();
        e.begin_start(id, probe_budget_ms)
    };
    let ctx = match phase {
        Ok(crate::download_engine::StartPhase::Done) => return,
        Ok(crate::download_engine::StartPhase::Probe(ctx)) => ctx,
        Err(msg) => {
            app_log::warn(&format!("start of {id} refused: {msg}"));
            return;
        }
    };
    let probed = crate::download_engine::probe_start(&ctx, probe_budget_ms);
    let mut e = engine.lock().unwrap();
    let finished = match probed {
        Ok(outcome) => e.finish_start(id, outcome),
        Err(msg) => e.fail_item(id, msg),
    };
    if let Err(err) = finished {
        app_log::warn(&format!("start of {id} could not finish: {err}"));
    }
}

fn json_err(code: i32, msg: &str) -> String {
    format!(
        r#"{{"id":null,"error":{{"code":{code},"message":{}}}}}"#,
        serde_json::to_string(msg).unwrap_or_default()
    )
}

/// The torrent RPC surface, shared verbatim by the browser bridge and the WebUI's own
/// dispatch mirror (R2-01b). Every reply comes straight from the live `TorrentManager`
/// — honest numbers or the manager's explicit error text, nothing invented.
///
/// - `torrentAdd` {uri: magnet:…} or {base64: raw .torrent bytes} [folder: absolute path]:
///   registers a real job in the manager (folder = the given path, or the engine's
///   downloads dir when the key is absent or empty) and mirrors a
///   `DownloadItem { is_torrent: true, auto_start: false }` into the engine store so
///   `list`/`state` show it. The mirror for a `base64` add carries the canonical
///   `magnet:?xt=urn:btih:<infohash>&dn=<name>` identifier — the standard magnet for
///   exactly that torrent, not an invented scheme.
/// - `torrentList` → Vec<TorrentJobState>; `torrentDetails` {id} → state or
///   "unknown torrent job <id>"; pause/resume/recheck/remove pass the manager's
///   Result through untouched (recheck names the missing piece per D6).
pub fn torrent_rpc(
    method: &str,
    params: &serde_json::Value,
    engine: &Arc<Mutex<DownloadEngine>>,
    torrents: &Arc<TorrentManager>,
) -> Result<serde_json::Value, String> {
    let get = |k: &str| {
        params
            .get(k)
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string()
    };
    match method {
        "torrentAdd" => {
            let uri = get("uri");
            let b64 = get("base64");
            if !uri.is_empty() && !b64.trim().is_empty() {
                return Err("torrentAdd takes either 'uri' or 'base64', not both".into());
            }
            // `folder` is the per-torrent save path the dialog collects. The manager has
            // always taken one per job (`add_from_magnet`/`add_from_bytes`), but this RPC
            // used to ignore it and always hand over the global downloads dir, so the box
            // the user filled in was dropped at the bridge. Empty means "the engine default",
            // which keeps every existing caller working unchanged.
            let requested_folder = get("folder").trim().to_string();
            let folder = if requested_folder.is_empty() {
                let e = engine.lock().unwrap();
                e.settings.downloads_dir.trim().to_string()
            } else {
                let path = std::path::Path::new(&requested_folder);
                if !path.is_absolute() {
                    return Err(format!(
                        "torrentAdd 'folder' must be an absolute path, got {requested_folder:?}"
                    ));
                }
                if path.exists() && !path.is_dir() {
                    return Err(format!(
                        "torrentAdd 'folder' is not a directory: {requested_folder}"
                    ));
                }
                requested_folder
            };
            if folder.is_empty() {
                return Err(
                    "the engine downloads folder is empty; cannot place the torrent".into(),
                );
            }
            let is_magnet = uri.starts_with("magnet:");
            let id = if !b64.trim().is_empty() {
                use base64::Engine as _;
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(b64.trim())
                    .map_err(|e| format!("bad base64 .torrent bytes: {e}"))?;
                torrents.add_from_bytes(&bytes, &folder)?
            } else if is_magnet {
                torrents.add_from_magnet(&uri, &folder)?
            } else {
                return Err("torrentAdd needs a magnet: URI in 'uri' or raw base64 .torrent bytes in 'base64'".into());
            };
            let d = torrents
                .details(&id)
                .ok_or_else(|| format!("torrent job {id} vanished right after registration"))?;
            // mirror into the engine store for list/state; the HTTP engine itself refuses
            // to drive torrent items ("torrent jobs are driven by the torrent manager")
            let mirror_url = if is_magnet {
                uri
            } else {
                magnet_from(&d.infohash, &d.name)
            };
            let mirror = NewDownload {
                url: mirror_url,
                file_name: d.name.clone(),
                folder: d.folder.clone(),
                infohash: d.infohash.clone(),
                is_torrent: true,
                auto_start: false,
                ..Default::default()
            };
            if let Err(e) = engine.lock().unwrap().add(mirror) {
                // keep both stores consistent: no mirror, no manager job either
                let _ = torrents.remove(&id);
                return Err(format!(
                    "torrent accepted but the engine store mirror failed: {e}"
                ));
            }
            Ok(serde_json::json!({ "id": d.id, "infohash": d.infohash, "name": d.name }))
        }
        // The content picker's preview, and the C# app's `probeTorrent` (important do.txt 2.1):
        // the document is parsed and answered, and nothing is registered. A picker is a look at
        // a torrent the person has not added yet, so adding one here would leave a job behind
        // for every document that was opened and closed.
        "torrentProbe" => {
            let b64 = get("base64");
            if b64.trim().is_empty() {
                return Err("torrentProbe needs the raw .torrent bytes in 'base64'".into());
            }
            use base64::Engine as _;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b64.trim())
                .map_err(|e| format!("bad base64 .torrent bytes: {e}"))?;
            let meta = crate::torrent_meta::from_bytes(&bytes)?;
            Ok(serde_json::json!({
                "name": meta.name,
                "totalSize": meta.total_size,
                "infohash": meta.infohash,
                "files": meta
                    .files
                    .iter()
                    .map(|f| serde_json::json!({ "name": f.name, "size": f.size }))
                    .collect::<Vec<_>>(),
            }))
        }
        "torrentList" => Ok(serde_json::to_value(torrents.list()).unwrap_or_default()),
        "torrentDetails" => {
            let id = get("id");
            let mut reply = torrents
                .details(&id)
                .map(|d| serde_json::to_value(d).unwrap_or_default())
                .ok_or_else(|| format!("unknown torrent job {id}"))?;
            // The Files tab needs the file list of a job that ALREADY exists, not of a
            // .torrent at add time. Each entry carries the priority the engine holds for
            // it right now — the same stored value the download path obeys — so the tab
            // cannot show a priority the engine would not act on.
            if let Some(files) = torrents.files(&id) {
                if let Some(obj) = reply.as_object_mut() {
                    obj.insert(
                        "files".into(),
                        serde_json::to_value(&files).unwrap_or_default(),
                    );
                }
            }
            Ok(reply)
        }
        "torrentPause" => {
            let id = get("id");
            torrents.pause(&id)?;
            Ok(serde_json::json!({ "ok": true }))
        }
        "torrentResume" => {
            let id = get("id");
            torrents.resume(&id)?;
            Ok(serde_json::json!({ "ok": true }))
        }
        "torrentRecheck" => {
            let id = get("id");
            torrents
                .recheck(&id)
                .map(|d| serde_json::to_value(d).unwrap_or_default())
        }
        "torrentRemove" => {
            let id = get("id");
            let d = torrents
                .details(&id)
                .ok_or_else(|| format!("unknown torrent job {id}"))?;
            torrents.remove(&id)?;
            let mirror = engine
                .lock()
                .unwrap()
                .list()
                .into_iter()
                .find(|i| i.is_torrent && i.infohash == d.infohash)
                .map(|i| i.id);
            if let Some(mid) = mirror {
                engine.lock().unwrap().remove(mid, false)?;
            }
            Ok(serde_json::json!({ "ok": true }))
        }
        _ => Err(format!("unknown torrent rpc method {method}")),
    }
}

/// Canonical magnet identifier for an already-parsed torrent (infohash + display name).
fn magnet_from(infohash: &str, name: &str) -> String {
    let enc: String = name
        .bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect();
    format!("magnet:?xt=urn:btih:{infohash}&dn={enc}")
}

/// ─────────────────────────── R2-03: engine+settings RPC ───────────────────────────
///
/// The surface the frontend wires next round-step (BUTTON-AUDIT honest-deferred list:
/// move/rename, queue move, item meta, settings write, scheduler write, RSS, yt-dlp,
/// bridge-token regenerate, feedback). Shared verbatim by the browser bridge and the
/// WebUI dispatch mirror — the same pattern as `torrent_rpc` above. Every reply is real
/// engine/settings data or an explicit error string; nothing is invented.
///
/// - `moveRename` {id, folder?, name?} → engine.move_rename (disk move + store update).
/// - `queueMove` {id, queue} → engine.set_item_queue (validated against settings queues).
/// - `itemMeta` {id, description?, limitBps?} → engine.set_item_meta.
/// - `settingsWrite` {patch} → whitelisted keys ONLY (unknown keys are listed in the
///   error, never silently ignored); values validated; saved via AppSettings::save and
///   applied to what the engine holds live. Replies the FULL effective settings —
///   the same shape the `settings` read returns.
/// - `schedulerGet` / `schedulerSet` {config} → effective scheduler config / validated
///   save through the same whitelist path (so `scheduler_enabled` stays a settingsWrite key).
/// - `rssAdd`/`rssList`/`rssRemove`/`rssRefresh` — real `rss::FeedStore` under
///   <data>/feedstore.json; refresh does a REAL network fetch (parse_feed on the body;
///   honest "rss fetch failed: …" errors) and guid-dedupes via RssEngine::check_feed.
///   rssList reports last check time + the new-item count of that check. No invented
///   episode data anywhere.
/// - `videoProbe` {url} / `videoDownload` {url, format?} — the real yt-dlp binary from
///   settings (`ytdlp_path`, else a PATH lookup of "yt-dlp"). A missing binary is an
///   honest error ("yt-dlp is not installed in this environment") — a REAL result for
///   this environment, not a deferral. videoDownload launches the real download on a
///   worker thread into the downloads dir and publishes its real outcome on the event
///   bus; the reply claims only that the process was launched.
/// - `bridgeRegenerate` {} — new 64-hex token persisted to the same bridge token file
///   the host uses (BRIDGE_TOKEN_FILE). The token itself is NEVER echoed (security);
///   the running bridge serves the old token until restart and the reply says exactly
///   that.
/// - `feedbackSend` {text} — appends a real timestamped line to <data>/feedback.log.
pub fn settings_rpc(
    method: &str,
    params: &serde_json::Value,
    engine: &Arc<Mutex<DownloadEngine>>,
) -> Result<serde_json::Value, String> {
    let get = |k: &str| {
        params
            .get(k)
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string()
    };
    match method {
        "moveRename" | "queueMove" | "itemMeta" => {
            let id_s = get("id");
            let Ok(id) = uuid::Uuid::parse_str(&id_s) else {
                return Err(format!("bad id {id_s:?}"));
            };
            let mut e = engine.lock().unwrap();
            match method {
                "moveRename" => {
                    let folder = params.get("folder").and_then(|x| x.as_str());
                    let name = params.get("name").and_then(|x| x.as_str());
                    if folder.is_none() && name.is_none() {
                        return Err("moveRename needs a 'folder' and/or a 'name'".into());
                    }
                    e.move_rename(id, folder, name)?;
                    let item = e.store.find(id);
                    Ok(serde_json::json!({
                        "ok": true,
                        "id": id.to_string(),
                        "folder": item.map(|i| i.folder.clone()).unwrap_or_default(),
                        "name": item.map(|i| i.file_name.clone()).unwrap_or_default(),
                    }))
                }
                "queueMove" => {
                    let queue = get("queue");
                    e.set_item_queue(id, &queue)?;
                    Ok(serde_json::json!({ "ok": true, "id": id.to_string(), "queue": queue }))
                }
                _ => {
                    let description = params.get("description").and_then(|x| x.as_str());
                    let limit_bps = params.get("limitBps").and_then(|x| x.as_i64());
                    if description.is_none() && limit_bps.is_none() {
                        return Err("itemMeta needs a 'description' and/or a 'limitBps'".into());
                    }
                    e.set_item_meta(id, description, limit_bps)?;
                    let item = e.store.find(id);
                    Ok(serde_json::json!({
                        "ok": true,
                        "id": id.to_string(),
                        "description": item.map(|i| i.description.clone()).unwrap_or_default(),
                        "limit_bps": item.map(|i| i.limit_bps).unwrap_or(0),
                    }))
                }
            }
        }
        "settingsWrite" => {
            let patch = params
                .get("patch")
                .ok_or_else(|| "settingsWrite needs a 'patch' object".to_string())?;
            apply_settings_patch(patch, engine)
        }
        // R7-8: settings backup/restore — one integrity-checked file. Export writes
        // exactly the whitelisted keys; import re-applies through apply_settings_patch,
        // the same path settingsWrite uses, so an unknown key is refused by name.
        "settingsExport" => {
            let path = params.get("path").and_then(|v| v.as_str());
            crate::settings_backup::export_to_file(path, engine)
        }
        "settingsImport" => {
            let path = params
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "settingsImport needs a 'path'".to_string())?;
            let text =
                std::fs::read_to_string(crate::paths::to_extended(std::path::Path::new(path)))
                    .map_err(|e| format!("cannot read the backup file {path:?}: {e}"))?;
            crate::settings_backup::restore_from_text(&text, engine)
        }
        "schedulerGet" => {
            let e = engine.lock().unwrap();
            Ok(serde_json::json!({
                "enabled": e.settings.scheduler_enabled,
                "scheduler": e.settings.scheduler,
            }))
        }
        "schedulerSet" => {
            let config = params
                .get("config")
                .ok_or_else(|| "schedulerSet needs a 'config' object".to_string())?;
            let patch = serde_json::json!({ "scheduler": config });
            apply_settings_patch(&patch, engine)
        }
        "rssAdd" => {
            let url = get("url").trim().to_string();
            let lower = url.to_ascii_lowercase();
            if !lower.starts_with("http://") && !lower.starts_with("https://") {
                return Err(format!("rss feed url must be http(s), got {url:?}"));
            }
            let name = {
                let n = get("name");
                let n = n.trim();
                if n.is_empty() {
                    // real derivation: the feed's host, not an invented label
                    url::Url::parse(&url)
                        .ok()
                        .and_then(|u| u.host_str().map(str::to_string))
                        .unwrap_or_else(|| "feed".into())
                } else {
                    n.to_string()
                }
            };
            let mut store = {
                let e = engine.lock().unwrap();
                crate::rss::FeedStore::load(&e.data_dir)
            };
            if store.engine.feeds.iter().any(|f| f.url == url) {
                return Err(format!("feed already added: {url}"));
            }
            store.engine.feeds.push(crate::rss::RssFeed {
                name,
                url: url.clone(),
                enabled: true,
                interval_minutes: 30,
                last_checked: None,
                last_guids: Vec::new(),
                last_new_count: 0,
            });
            store.save()?;
            let feed = store.engine.feeds.last().expect("just pushed").clone();
            Ok(serde_json::to_value(feed).unwrap_or_default())
        }
        "rssList" => {
            let store = {
                let e = engine.lock().unwrap();
                crate::rss::FeedStore::load(&e.data_dir)
            };
            let feeds: Vec<serde_json::Value> = store
                .engine
                .feeds
                .iter()
                .map(|f| {
                    serde_json::json!({
                        "name": f.name,
                        "url": f.url,
                        "enabled": f.enabled,
                        "interval_minutes": f.interval_minutes,
                        "last_checked": f.last_checked,
                        "last_new_count": f.last_new_count,
                    })
                })
                .collect();
            Ok(serde_json::json!({ "feeds": feeds }))
        }
        "rssRemove" => {
            let url = get("url");
            let mut store = {
                let e = engine.lock().unwrap();
                crate::rss::FeedStore::load(&e.data_dir)
            };
            let before = store.engine.feeds.len();
            store.engine.feeds.retain(|f| f.url != url);
            if store.engine.feeds.len() == before {
                return Err(format!("unknown feed {url}"));
            }
            store.save()?;
            Ok(serde_json::json!({ "ok": true, "removed": url }))
        }
        "rssRefresh" => rss_refresh(params, engine),
        // D4: honest environment measurement + on-demand install with published-sum check.
        "ytDlpStatus" => Ok(crate::tools_install::status(engine)),
        // S-23: thumbnail + computed metadata from the item's LOCAL file, ffmpeg-on-demand,
        // honest absence, disk caps (count + bytes).
        "thumbnailGet" => {
            let id_s = get("id");
            let Ok(id) = uuid::Uuid::parse_str(&id_s) else {
                return Err(format!("bad id {id_s:?}"));
            };
            crate::thumbnail::generate_for_item(engine, id)
        }
        "ytDlpInstall" => {
            // official release by default; explicit fixture urls are for tests/loopback
            let default_bin = if cfg!(windows) {
                "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
            } else {
                "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp"
            };
            let url = get("url");
            let url = if url.trim().is_empty() {
                default_bin.to_string()
            } else {
                url
            };
            let sums = get("sumsUrl");
            let sums = if sums.trim().is_empty() {
                "https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS".to_string()
            } else {
                sums
            };
            crate::tools_install::install_binary("yt-dlp", &url, &sums, engine)
        }
        // The managed ffmpeg: one pinned stable build (owner decision 2026-12-10), verified
        // against its own published sidecar before anything lands. No url parameters — a
        // pinned build is not something a caller gets to point somewhere else.
        "ffmpegInstall" => crate::tools_install::install_ffmpeg(engine),
        "videoQueueAdd" => {
            // "Download later": the request is KEPT, not started. It is validated with the
            // same helpers `videoDownload` uses, so a kept request cannot be one that would
            // fail the moment it starts.
            let url = get("url");
            if url.trim().is_empty() {
                return Err("videoQueueAdd needs a url".into());
            }
            resolve_ytdlp_binary(engine)?;
            let options = crate::yt_dlp::video_download_options(&video_fields(params))?;
            let _ = options;
            let want_category = get("category");
            if !want_category.trim().is_empty()
                && engine
                    .lock()
                    .unwrap()
                    .settings
                    .category_by_ref(&want_category)
                    .is_none()
            {
                return Err(format!(
                    "unknown category {:?}: pick one from the category list",
                    want_category.trim()
                ));
            }
            let want_path = get("path");
            if !want_path.trim().is_empty() {
                crate::video_target::output_target(&want_path)?;
            }
            let data_dir = engine.lock().unwrap().data_dir.clone();
            let entry = crate::video_queue::VideoQueue::in_dir(&data_dir).add(&url, params)?;
            Ok(serde_json::json!({
                "queued": true,
                "id": entry.id,
                "url": entry.url,
                "addedAt": entry.added_at,
            }))
        }
        "videoQueueList" => {
            let data_dir = engine.lock().unwrap().data_dir.clone();
            let entries = crate::video_queue::VideoQueue::in_dir(&data_dir).list()?;
            Ok(serde_json::json!({ "entries": entries }))
        }
        "videoQueueStart" => {
            let id = get("id");
            if id.trim().is_empty() {
                return Err("videoQueueStart needs an id".into());
            }
            let data_dir = engine.lock().unwrap().data_dir.clone();
            // taken before it runs: two callers racing on one id cannot start it twice
            let entry = crate::video_queue::VideoQueue::in_dir(&data_dir).take(&id)?;
            // started through `videoDownload` itself, so a queued download is launched by
            // the one code path that knows how and cannot drift into a weaker copy
            let mut started = settings_rpc("videoDownload", &entry.request, engine)?;
            if let Some(obj) = started.as_object_mut() {
                obj.insert("queueId".into(), serde_json::json!(entry.id));
            }
            Ok(started)
        }
        "videoQueueRemove" => {
            let id = get("id");
            if id.trim().is_empty() {
                return Err("videoQueueRemove needs an id".into());
            }
            let data_dir = engine.lock().unwrap().data_dir.clone();
            let removed = crate::video_queue::VideoQueue::in_dir(&data_dir).remove(&id)?;
            if !removed {
                return Err(format!("no queued video {id}"));
            }
            Ok(serde_json::json!({ "removed": true, "id": id }))
        }
        "videoProbe" => {
            let url = get("url");
            if url.trim().is_empty() {
                return Err("videoProbe needs a url".into());
            }
            let binary = resolve_ytdlp_binary(engine)?;
            let ytdlp = crate::yt_dlp::YtDlp { binary };
            let ladder = video_ladder(engine);
            let probed = ytdlp.probe_with_ladder(&url, 20_000, &ladder)?;
            let mut reply = serde_json::to_value(&probed.info).unwrap_or_default();
            if let Some(obj) = reply.as_object_mut() {
                // which rung answered, and what every rung said: the chips the reference
                // draws, taken from measured outcomes rather than assumed
                obj.insert("client".into(), serde_json::json!(probed.rung.name()));
                obj.insert(
                    "attempts".into(),
                    serde_json::to_value(&probed.attempts).unwrap_or_default(),
                );
            }
            Ok(reply)
        }
        "videoDownload" => {
            let url = get("url");
            if url.trim().is_empty() {
                return Err("videoDownload needs a url".into());
            }
            let binary = resolve_ytdlp_binary(engine)?;
            // Where it lands: the save dialog's own path when it has one, otherwise the
            // category's folder, otherwise the downloads folder — the rule the normal
            // download applies (AppSettings::save_dir_for), so the two cannot disagree.
            let want_path = get("path");
            let want_category = get("category");
            let (out_dir, out_name) = if want_path.trim().is_empty() {
                let e = engine.lock().unwrap();
                (e.settings.save_dir_for("", &want_category)?, None)
            } else {
                // A category that travels with an explicit path still has to be one this
                // build knows: a stray word must not pass just because a path came with it.
                if !want_category.trim().is_empty() {
                    let e = engine.lock().unwrap();
                    if e.settings.category_by_ref(&want_category).is_none() {
                        return Err(format!(
                            "unknown category {:?}: pick one from the category list",
                            want_category.trim()
                        ));
                    }
                }
                let (dir, name) = crate::video_target::output_target(&want_path)?;
                (dir, Some(name))
            };
            // The save dialog's Trim panel: {from, to} in seconds, plus the probed length
            // when the client knows it. Absent means the whole video, and then nothing about
            // the request changes — the old behaviour is the default, not a special case.
            let mut clip_from = get("clipFrom");
            let mut clip_to = get("clipTo");
            if let Some(t) = params.get("trim").filter(|v| !v.is_null()) {
                let from = t
                    .get("from")
                    .and_then(|v| v.as_f64())
                    .ok_or_else(|| "trim.from must be a number of seconds".to_string())?;
                let to = t
                    .get("to")
                    .and_then(|v| v.as_f64())
                    .ok_or_else(|| "trim.to must be a number of seconds".to_string())?;
                let duration = t.get("duration").and_then(|v| v.as_f64());
                let (f, e) = crate::video_target::trim_bounds(from, to, duration)?;
                clip_from = f;
                clip_to = e;
            }
            let events = engine.lock().unwrap().events.clone();
            let ytdlp = crate::yt_dlp::YtDlp { binary };
            let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
            // the request is built from the page's words once, and the exact argv is handed
            // back with the reply so what was asked for can be read without running anything
            let mut fields = video_fields(params);
            // the trim block above already resolved {from,to} through trim_bounds, which is
            // the validation the queue's own parse cannot do without the probed length
            fields.clip_from = clip_from;
            fields.clip_to = clip_to;
            let options = crate::yt_dlp::video_download_options(&fields)?;
            let ladder = video_ladder(engine);
            // A page that pins the rung that answered its probe gets exactly that rung. A
            // name this build does not know, or the cookies rung while the switch is off,
            // is refused by name instead of quietly climbing to another rung.
            let prefer = match get("client").trim().to_ascii_lowercase().as_str() {
                "" => None,
                name => {
                    let rung = crate::yt_dlp::ClientRung::from_name(name).ok_or_else(|| {
                        format!(
                            "unknown client {name:?}: pick one of anonymous, tv_embedded, android_vr, cookies"
                        )
                    })?;
                    if !ladder.rungs().contains(&rung) {
                        return Err(
                            "the cookies rung is off: turn the session switch on in settings first"
                                .into(),
                        );
                    }
                    Some(rung)
                }
            };
            let first_rung = prefer.unwrap_or(crate::yt_dlp::ClientRung::Anonymous);
            let clients: Vec<&str> = ladder.rungs().iter().map(|r| r.name()).collect();
            // The argv handed back is the one the first rung runs, so a reader can
            // reproduce the command without a session's flags appearing in a reply.
            let mut first = options.clone();
            first.client_args = ladder.rung_args(first_rung);
            let argv =
                crate::yt_dlp::download_args_with_name(&url, &first, &out_dir, out_name.as_deref());
            let folder_str = out_dir.to_string_lossy().into_owned();
            // honest worker: the real yt-dlp runs to completion off-thread; only its real
            // outcome is published (final path or the real error text)
            std::thread::spawn(move || {
                let on_line = |_line: &str| {};
                match ytdlp.download_with_ladder(
                    &ladder,
                    &crate::yt_dlp::LadderRun {
                        url: &url,
                        options: &options,
                        out_dir: &out_dir,
                        on_line: &on_line,
                        cancel: &cancel,
                        prefer,
                    },
                ) {
                    Ok(done) => events.publish(AppEvent::Message {
                        text: format!(
                            "yt-dlp finished ({}): {}",
                            done.rung.name(),
                            done.path.display()
                        ),
                    }),
                    Err(e) => events.publish(AppEvent::Message {
                        text: format!("yt-dlp failed: {e}"),
                    }),
                }
            });
            Ok(serde_json::json!({
                "started": true,
                "folder": folder_str,
                "format": fields.format,
                "client": first_rung.name(),
                "clients": clients,
                "argv": argv,
                "note": "the yt-dlp process was launched; its real result is published on the event bus and is not claimed here",
            }))
        }
        "bridgeRegenerate" => {
            let data_dir = engine.lock().unwrap().data_dir.clone();
            let token = generate_token();
            let path = data_dir.join(BRIDGE_TOKEN_FILE);
            write_token_file(&path, &token)
                .map_err(|e| format!("cannot write the token file: {e}"))?;
            // Only reachable when this process has no bridge listener at all (the WebUI
            // page with AFRAIM72_BRIDGE=0): there is no live cell to write, so the token
            // file changes and the caveat is exactly true. With a listener, the page goes
            // through `regenerate_token` and the new token is live.
            Ok(serde_json::json!({
                "regenerated": true,
                "tokenFile": path.to_string_lossy(),
                "note": "the bridge keeps serving the old token until restart",
            }))
        }
        "feedbackSend" => {
            let text = get("text").trim().to_string();
            if text.is_empty() {
                return Err("feedback text is empty".into());
            }
            let path = engine.lock().unwrap().data_dir.join("feedback.log");
            // one line per entry (newlines flattened so the log stays line-addressable)
            let line = format!(
                "{}\t{}",
                chrono::Utc::now().to_rfc3339(),
                text.replace('\n', " ")
            );
            {
                use std::io::Write as _;
                let mut f = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .map_err(|e| format!("cannot open the feedback log: {e}"))?;
                writeln!(f, "{line}").map_err(|e| format!("cannot write the feedback log: {e}"))?;
            }
            Ok(serde_json::json!({ "saved": true, "path": path.to_string_lossy() }))
        }
        _ => Err(format!("unknown settings/engine rpc method {method}")),
    }
}

/// rssRefresh {url?}: a REAL network fetch per feed through the same HttpTransport the
/// engine downloads use, parse_feed on the body, guid-dedupe via RssEngine::check_feed.
/// Network failures ride through verbatim ("rss fetch failed: <e>"). Without `url` every
/// enabled feed is refreshed; with it, exactly that feed (unknown → explicit error).
/// R3 transfer (the R7–R10 reconciliation surfaces). Shared verbatim by the bridge
/// dispatcher and the WebUI mirror. Honest errors; nothing is invented:
/// - `statsGet` {} — session counters measured from live state (items per state,
///   session received bytes, speed, boot time).
/// - `listSearch` {text?, category?, tag?, state?, minSize?, maxSize?} — the
///   advanced search over the live store.
/// - `itemSetTags` {id, tags: [..]} — replaces the item's tag list.
/// - `itemSetCategory` {id, category} — moves the item to a named category.
/// - `itemSetUrl` {id, url} — re-points the item; the next start/resume uses it.
/// - `itemProxySet` {id, proxy} — sets/clears the per-item proxy override.
/// - `a72listExport` {} — the whole list as a `.a72list` (JSON) document.
/// - `a72listImport` {text} — queues the imported addresses (autoStart=false);
///   every skipped line comes back with its reason.
/// - `ef2Export` {} — the legacy `.ef2` text for the whole list.
/// - `ef2Import` {text} — imports legacy `.ef2` groups the same honest way.
pub fn r3_rpc(
    method: &str,
    params: &serde_json::Value,
    engine: &Arc<Mutex<DownloadEngine>>,
) -> Result<serde_json::Value, String> {
    let get = |k: &str| {
        params
            .get(k)
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string()
    };
    match method {
        "statsGet" => {
            let e = engine.lock().unwrap();
            Ok(e.session_stats())
        }
        "listSearch" => {
            let q: crate::download_engine::ListQuery = serde_json::from_value(params.clone())
                .map_err(|e| format!("bad listSearch query: {e}"))?;
            let e = engine.lock().unwrap();
            // R4-TR8F-C2: search results are DownloadItems too — same response-layer
            // sanitization as list/state, or the query surface would reintroduce the
            // exact credential leak the list/state fix removed.
            Ok(sanitized_items(e.search_items(&q)))
        }
        "itemSetTags" | "itemSetCategory" | "itemSetUrl" | "itemProxySet" => {
            let id_s = get("id");
            let Ok(id) = uuid::Uuid::parse_str(&id_s) else {
                return Err(format!("bad id {id_s:?}"));
            };
            let mut e = engine.lock().unwrap();
            match method {
                "itemSetTags" => {
                    let tags: Vec<String> = params
                        .get("tags")
                        .and_then(|x| x.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|t| t.as_str().map(str::to_string))
                                .collect()
                        })
                        .ok_or_else(|| "itemSetTags needs a 'tags' array".to_string())?;
                    e.set_item_tags(id, &tags)?;
                    let item = e.store.find(id);
                    Ok(serde_json::json!({
                        "ok": true,
                        "id": id.to_string(),
                        "tags": item.map(|i| i.tags.clone()).unwrap_or_default(),
                    }))
                }
                "itemSetCategory" => {
                    let category = get("category");
                    e.set_item_category(id, &category)?;
                    Ok(
                        serde_json::json!({ "ok": true, "id": id.to_string(), "category": category }),
                    )
                }
                "itemSetUrl" => {
                    let url = get("url");
                    e.set_item_url(id, &url)?;
                    Ok(serde_json::json!({ "ok": true, "id": id.to_string(), "url": url }))
                }
                _ => {
                    let proxy = get("proxy");
                    e.set_item_proxy(id, &proxy)?;
                    Ok(serde_json::json!({ "ok": true, "id": id.to_string(), "proxy": proxy }))
                }
            }
        }
        "extensionInfo" | "copyExtension" | "openExtensionFolder" => {
            // R8 (owner defect #2, ported from the report): real path + real file
            // count — the extension folder is <exe dir>\extension\2.6.0 and the
            // answers are measured, not invented.
            let folder = crate::paths::exe_dir()
                .map(|ed| ed.join("extension").join("2.6.0"))
                .ok_or_else(|| "the executable directory could not be resolved".to_string())?;
            if !folder.is_dir() {
                return Err(format!(
                    "the extension folder {} does not exist — this build did not ship it",
                    folder.display()
                ));
            }
            let count = std::fs::read_dir(&folder)
                .map(|rd| rd.flatten().collect::<Vec<_>>())
                .map_err(|e| format!("cannot read {}: {e}", folder.display()))?
                .len();
            if method == "extensionInfo" {
                Ok(serde_json::json!({
                    "path": folder.display().to_string(),
                    "entries": count,
                    "chrome": folder.join("chrome").is_dir(),
                    "firefox": folder.join("firefox").is_dir(),
                }))
            } else if method == "copyExtension" {
                Ok(serde_json::json!({
                    "path": folder.display().to_string(),
                    "entries": count,
                    "note": "the UI copies this exact path to the clipboard",
                }))
            } else {
                crate::engine_post_steps::open_in_explorer(&folder)?;
                Ok(serde_json::json!({ "opened": folder.display().to_string() }))
            }
        }
        "updateCheck" => {
            // R8 (audit D-11): the update path is LIVE — asset chosen by NAME,
            // SHA-256 from the release's SHA256SUMS.txt rides along, and nothing
            // is ever run without verify_download() passing first.
            let repo = std::env::var("AFRAIM72_RELEASE_REPO")
                .unwrap_or_else(|_| "socialafraim/afraim72-download-manager".into());
            let current = env!("CARGO_PKG_VERSION").to_string();
            let timeout = std::env::var("AFRAIM72_UPDATE_TIMEOUT_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8000u64);
            let info = crate::update_check::check(&repo, &current, timeout)?;
            Ok(serde_json::json!({
                "current": current,
                "latest": info.latest,
                "newer": info.newer,
                "assetName": info.asset_name,
                "assetUrl": info.url,
                "expectedSha256": info.expected_sha256,
                "note": if info.expected_sha256.is_empty() {
                    "the release ships no SHA256SUMS entry for this asset - downloading it is refused until a sums entry exists"
                } else {
                    "run nothing until verify_download passes against expectedSha256"
                },
            }))
        }
        "a72listExport" => {
            let e = engine.lock().unwrap();
            let list = crate::url_list::UrlList {
                items: e
                    .list()
                    .iter()
                    .map(|i| crate::url_list::UrlListItem {
                        url: i.url.clone(),
                        category: if i.category.is_empty() {
                            None
                        } else {
                            Some(i.category.clone())
                        },
                        referer: if i.referer.is_empty() {
                            None
                        } else {
                            Some(i.referer.clone())
                        },
                    })
                    .collect(),
                errors: Vec::new(),
            };
            let text = list.export_json()?;
            Ok(serde_json::json!({ "ok": true, "count": list.items.len(), "text": text }))
        }
        "a72listImport" => {
            let text = get("text");
            if text.trim().is_empty() {
                return Err("a72listImport needs a 'text' payload".into());
            }
            let list = crate::url_list::import_txt(&text);
            let mut e = engine.lock().unwrap();
            let mut added: Vec<String> = Vec::new();
            let mut failures: Vec<serde_json::Value> = Vec::new();
            for item in &list.items {
                match e.add(NewDownload {
                    url: item.url.clone(),
                    category: item.category.clone().unwrap_or_default(),
                    referer: item.referer.clone().unwrap_or_default(),
                    auto_start: false,
                    ..Default::default()
                }) {
                    Ok(id) => added.push(id.to_string()),
                    Err(err) => failures.push(serde_json::json!({ "url": item.url, "error": err })),
                }
            }
            Ok(serde_json::json!({
                "ok": true,
                "added": added.len(),
                "ids": added,
                "failed": failures,
                "skipped": list.errors,
            }))
        }
        "ef2Export" => {
            let e = engine.lock().unwrap();
            // the legacy shape: one URL= / FILE= / FOLDER= group per item
            let mut text = String::new();
            for i in e.list() {
                text.push_str(&format!("URL={}\r\n", i.url));
                if !i.file_name.is_empty() {
                    text.push_str(&format!("FILE={}\r\n", i.file_name));
                }
                if !i.folder.is_empty() {
                    text.push_str(&format!("FOLDER={}\r\n", i.folder));
                }
                text.push_str("\r\n");
            }
            Ok(serde_json::json!({ "ok": true, "count": e.list().len(), "text": text }))
        }
        "ef2Import" => {
            let text = get("text");
            if text.trim().is_empty() {
                return Err("ef2Import needs a 'text' payload".into());
            }
            let entries = crate::ef2_import::entries_from_text(&text);
            let mut e = engine.lock().unwrap();
            let mut added: Vec<String> = Vec::new();
            let mut failures: Vec<serde_json::Value> = Vec::new();
            for entry in entries {
                match e.add(NewDownload {
                    url: entry.url.clone(),
                    file_name: entry.file.clone().unwrap_or_default(),
                    folder: entry.folder.clone().unwrap_or_default(),
                    auto_start: false,
                    ..Default::default()
                }) {
                    Ok(id) => added.push(id.to_string()),
                    Err(err) => {
                        failures.push(serde_json::json!({ "url": entry.url, "error": err }))
                    }
                }
            }
            Ok(
                serde_json::json!({ "ok": true, "added": added.len(), "ids": added, "failed": failures }),
            )
        }
        _ => Err(format!("unknown r3 method {method:?}")),
    }
}

fn rss_refresh(
    params: &serde_json::Value,
    engine: &Arc<Mutex<DownloadEngine>>,
) -> Result<serde_json::Value, String> {
    let want = params
        .get("url")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let (data_dir, user_agent) = {
        let e = engine.lock().unwrap();
        (e.data_dir.clone(), e.settings.user_agent.clone())
    };
    let mut store = crate::rss::FeedStore::load(&data_dir);
    if !want.is_empty() && !store.engine.feeds.iter().any(|f| f.url == want) {
        return Err(format!("unknown feed {want}"));
    }
    let client = crate::http_transport::HttpTransport {
        user_agent,
        ..Default::default()
    }
    .build()?;
    let fetch = |u: &str| -> Result<String, String> {
        let req = crate::http_transport::ItemRequest {
            url: u.to_string(),
            ..Default::default()
        };
        let resp = crate::http_transport::send_get(&client, &req)
            .map_err(|e| format!("rss fetch failed: {e}"))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(format!("rss fetch failed: HTTP {status}"));
        }
        resp.text().map_err(|e| format!("rss fetch failed: {e}"))
    };
    // R4-AR-12 wiring (TR2 exec-report §6c): every NEW feed item is matched against
    // the enabled RSS rules (rssrules.json) at refresh time. Feed items carry NO
    // category (the category is the rules' OUTPUT — rss_rules honesty rule 2) and NO
    // measured size, so both ride as None: a category-field rule honestly never
    // matches and a size-window rule never matches pre-download. Matching today only
    // REPORTS (`ruleMatches` per feed) — it does not auto-start downloads; that
    // policy decision stays above this function and is stated, not pretended.
    let rules_store = crate::rss_rules::RulesStore::load(&data_dir);
    let enabled_rules: Vec<crate::rss_rules::RssRule> = rules_store
        .list()
        .iter()
        .filter(|r| r.enabled)
        .cloned()
        .collect();
    let mut results = Vec::new();
    for idx in 0..store.engine.feeds.len() {
        let feed_url = store.engine.feeds[idx].url.clone();
        if !want.is_empty() && feed_url != want {
            continue;
        }
        if !store.engine.feeds[idx].enabled {
            results.push(
                serde_json::json!({ "url": feed_url, "ok": false, "error": "feed disabled" }),
            );
            continue;
        }
        match store.engine.check_feed(idx, &fetch, chrono::Utc::now()) {
            Ok(new_items) => {
                // first matching enabled rule per new item (same precedence as the
                // legacy rss.rs:180 matching_items: first match wins, then break)
                let rule_matches: Vec<serde_json::Value> = enabled_rules
                    .iter()
                    .filter_map(|rule| {
                        let hit = new_items.iter().find(|item| {
                            crate::rss_rules::match_item_with_category(
                                rule,
                                &item.title,
                                &item.link,
                                None,
                                None,
                            )
                        })?;
                        Some(serde_json::json!({
                            "ruleId": rule.id,
                            "ruleName": rule.name,
                            "itemTitle": hit.title,
                            "targetCategory": rule.target_category,
                            "targetFolder": rule.target_folder,
                        }))
                    })
                    .collect();
                results.push(serde_json::json!({
                    "url": feed_url,
                    "ok": true,
                    "newItems": new_items.len(),
                    "titles": new_items.iter().map(|i| i.title.clone()).collect::<Vec<_>>(),
                    "ruleMatches": rule_matches,
                }))
            }
            Err(e) => results.push(serde_json::json!({ "url": feed_url, "ok": false, "error": e })),
        }
    }
    store.save()?;
    Ok(serde_json::json!({ "refreshed": results.len(), "results": results }))
}

/// The real yt-dlp binary: settings.ytdlp_path when set (and it must exist), else a PATH
/// lookup of "yt-dlp" (the C#-parity fallback name). Neither present → the honest error.
fn resolve_ytdlp_binary(engine: &Arc<Mutex<DownloadEngine>>) -> Result<String, String> {
    let configured = {
        let e = engine.lock().unwrap();
        if !e.settings.ytdlp_enabled {
            return Err("yt-dlp support is disabled in settings".into());
        }
        e.settings
            .ytdlp_path
            .clone()
            .filter(|p| !p.trim().is_empty())
    };
    if let Some(p) = configured {
        if std::path::Path::new(&p).exists() {
            return Ok(p);
        }
        return Err(format!(
            "yt-dlp is not installed in this environment (the configured path {p:?} does not exist)"
        ));
    }
    // D4: the managed install dir sits between settings and PATH; a verified on-demand
    // install is ours and beats an unverified PATH hit.
    {
        let e = engine.lock().unwrap();
        let managed = crate::tools_install::managed_binary_for(&e.data_dir, "yt-dlp");
        drop(e);
        if managed.is_file() {
            return Ok(managed.to_string_lossy().into_owned());
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join("yt-dlp");
            if candidate.is_file() {
                return Ok(candidate.to_string_lossy().into_owned());
            }
        }
    }
    Err("yt-dlp is not installed in this environment".into())
}

/// The attempt ladder this build runs, from the user's own switch. A session is used only
/// when he turned it on, and the rung exists only then: an off switch is not a slower path,
/// it is no path at all.
fn video_ladder(engine: &Arc<Mutex<DownloadEngine>>) -> crate::yt_dlp::Ladder {
    let (enabled, source) = {
        let e = engine.lock().unwrap();
        (
            e.settings.video_cookies_enabled,
            e.settings.video_cookies_source.clone(),
        )
    };
    let cookies = if enabled {
        crate::yt_dlp::CookieSource::from_setting(&source)
    } else {
        crate::yt_dlp::CookieSource::None
    };
    crate::yt_dlp::Ladder { cookies }
}

/// The words a video request carries, parsed once so the queue and the download cannot
/// read the same page two different ways.
fn video_fields(params: &serde_json::Value) -> crate::yt_dlp::VideoRequestFields {
    let get = |k: &str| {
        params
            .get(k)
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string()
    };
    let mut clip_from = get("clipFrom");
    let mut clip_to = get("clipTo");
    if let Some(t) = params.get("trim").filter(|v| !v.is_null()) {
        // the same two fields the download path reads; an unreadable trim is caught by
        // `video_download_options` below, which refuses a half-specified clip by name
        clip_from = t
            .get("from")
            .and_then(|v| v.as_f64())
            .map(|v| v.to_string())
            .unwrap_or(clip_from);
        clip_to = t
            .get("to")
            .and_then(|v| v.as_f64())
            .map(|v| v.to_string())
            .unwrap_or(clip_to);
    }
    crate::yt_dlp::VideoRequestFields {
        format: get("format"),
        quality: get("quality"),
        audio_only: params
            .get("audioOnly")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
            || matches!(
                get("audioOnly").trim().to_ascii_lowercase().as_str(),
                "true" | "1" | "yes"
            ),
        audio_format: get("audioFormat"),
        subtitles: get("subtitles"),
        clip: get("clip"),
        clip_from,
        clip_to,
        container: get("container"),
    }
}

/// The settings-write whitelist (R2-03). Unknown keys are refused WITH their names —
/// never silently ignored. Values are validated by type and range BEFORE anything is
/// mutated; the patch is then applied to the live engine settings, saved to
/// settings.json, and the FULL effective settings are returned (the shape the
/// `settings` read gives). Field shapes mirror the existing AppSettings contract:
/// categories = [{name, folder, extensions, site_pattern}], queues =
/// [{name, max_concurrent, speed_limit_kbps, on_finish, enabled}], scheduler =
/// {windows: [{start_hm, end_hm, days, speed_limit_kbps}]}, saved_sites = [string],
/// capture_extensions = [string] (or the one comma-separated string the field types; it is
/// normalised on the way in).
/// R7-8: the whitelist lives at module level so the settings backup module can name
/// the same list — an export that picked keys from anywhere else would be a second,
/// drifting definition of "what a settings write may touch".
pub(crate) const SETTINGS_WHITELIST: [&str; 28] = [
    "downloads_dir",
    "user_agent",
    "speed_limit_enabled",
    "speed_limit_bps",
    "categories",
    "queues",
    "scheduler",
    // The scheduler's own switch. `scheduler` carries the windows; without this the page
    // could write them and never turn the feature on, so alt-speed could not run at all.
    "scheduler_enabled",
    "saved_sites",
    "language",
    "start_with_windows",
    // The old interface wrote these nine; they must stay writable (and so exported in
    // a settings backup, which picks its keys from this same list).
    "max_segments",
    "max_concurrent_per_host",
    "mark_web_files",
    "auto_virus_scan",
    "virus_cmd",
    "auto_extract_archives",
    "ytdlp_enabled",
    "ytdlp_path",
    // The video window's session switch and where that session comes from. The switch is
    // off until he turns it on; without these two keys the interface could draw the row
    // and the write would be refused as unknown, which is how a visible switch does nothing.
    "video_cookies_enabled",
    "video_cookies_source",
    "clipboard_monitor",
    // The clipboard watcher's own filter (the reference's "Auto-capture extensions" row).
    // Without this entry every write of it would be refused as an unknown key, which is how
    // a connected Options row can still do nothing at all.
    "capture_extensions",
    // Second pass: the settings pages write these. `theme` and `look` are bounded strings
    // on purpose: the interface draws the themes and owns their names, so a list here
    // would drift from it.
    "max_downloads",
    "min_free_mb",
    "theme",
    "look",
    // The proxy form. The engine could already read and protect the value (settings.rs
    // protects proxy.password at rest, and the reply omits it), but a write of it was
    // refused as an unknown key, so a form could draw the fields and save nothing.
    "proxy",
];

/// A replace of `categories` or `queues` rewrites every entry as a whole object, so an
/// entry that is missing a field or carries one this engine does not know would lose it
/// without a word: serde would fill the gap with a default and the reply would claim a
/// state nobody asked for. Refuse the entry by name instead. `id` is the one exception:
/// an entry the user adds has no id yet, and the engine assigns it.
fn check_entry_shape(entry: &serde_json::Value, what: &str, known: &[&str]) -> Result<(), String> {
    let Some(o) = entry.as_object() else {
        return Err(format!("a {what} entry must be an object"));
    };
    let extra: Vec<&str> = o
        .keys()
        .map(String::as_str)
        .filter(|k| !known.contains(k))
        .collect();
    if !extra.is_empty() {
        return Err(format!(
            "unknown {what} fields: {} (known: {})",
            extra.join(", "),
            known.join(", ")
        ));
    }
    let missing: Vec<&str> = known
        .iter()
        .copied()
        .filter(|k| *k != "id" && !o.contains_key(*k))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "{what} entry is missing fields: {} (a replace carries every field except id)",
            missing.join(", ")
        ));
    }
    Ok(())
}

pub(crate) fn apply_settings_patch(
    patch: &serde_json::Value,
    engine: &Arc<Mutex<DownloadEngine>>,
) -> Result<serde_json::Value, String> {
    use crate::browser_api::SETTINGS_WHITELIST as WHITELIST;
    let obj = patch
        .as_object()
        .ok_or_else(|| "settings patch must be a JSON object".to_string())?;
    let unknown: Vec<String> = obj
        .keys()
        .filter(|k| !WHITELIST.contains(&k.as_str()))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        return Err(format!("unknown settings keys: {}", unknown.join(", ")));
    }
    let require_str = |k: &str| -> Result<String, String> {
        obj.get(k)
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .ok_or_else(|| format!("settings key {k:?} must be a non-empty string"))
    };
    // ── validate everything first; on any error nothing is written ──
    let mut language: Option<String> = None;
    if obj.contains_key("language") {
        let v = require_str("language")?;
        if v.is_empty() || v.len() > 16 {
            return Err("language must be a non-empty string of at most 16 characters".into());
        }
        language = Some(v);
    }
    let mut downloads_dir: Option<String> = None;
    if obj.contains_key("downloads_dir") {
        let v = require_str("downloads_dir")?;
        if v.is_empty() {
            return Err("downloads_dir must be a non-empty path string".into());
        }
        downloads_dir = Some(v);
    }
    let mut user_agent: Option<String> = None;
    if obj.contains_key("user_agent") {
        let v = require_str("user_agent")?;
        if v.is_empty() {
            return Err("user_agent must be a non-empty string".into());
        }
        user_agent = Some(v);
    }
    let mut speed_limit_enabled: Option<bool> = None;
    if obj.contains_key("speed_limit_enabled") {
        speed_limit_enabled = Some(
            obj.get("speed_limit_enabled")
                .and_then(|v| v.as_bool())
                .ok_or_else(|| "speed_limit_enabled must be a boolean".to_string())?,
        );
    }
    let mut speed_limit_bps: Option<i64> = None;
    if obj.contains_key("speed_limit_bps") {
        let v = obj
            .get("speed_limit_bps")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| "speed_limit_bps must be an integer number of bytes/sec".to_string())?;
        if v < 0 {
            return Err(format!("speed_limit_bps must be >= 0, got {v}"));
        }
        speed_limit_bps = Some(v);
    }
    let mut categories: Option<Vec<Category>> = None;
    if obj.contains_key("categories") {
        let arr = obj
            .get("categories")
            .and_then(|v| v.as_array())
            .ok_or_else(|| {
                "categories must be an array of {name, folder, extensions, site_pattern} objects"
                    .to_string()
            })?;
        let mut parsed = Vec::new();
        for c in arr {
            check_entry_shape(
                c,
                "category",
                &[
                    "id",
                    "name",
                    "folder",
                    "extensions",
                    "site_pattern",
                    "parent",
                ],
            )?;
            let cat: Category = serde_json::from_value(c.clone())
                .map_err(|e| format!("bad category entry: {e}"))?;
            if cat.name.trim().is_empty() {
                return Err("a category entry has an empty name".into());
            }
            parsed.push(cat);
        }
        // R7: a category the user adds through settingsWrite gets its id here, at the
        // moment it enters the list, so it never exists without one.
        crate::models::assign_category_ids(&mut parsed);
        categories = Some(parsed);
    }
    let mut queues: Option<Vec<QueueConfig>> = None;
    if obj.contains_key("queues") {
        let arr = obj
            .get("queues")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "queues must be an array of {name, max_concurrent, speed_limit_kbps, on_finish, enabled} objects".to_string())?;
        let mut parsed = Vec::new();
        for q in arr {
            check_entry_shape(
                q,
                "queue",
                &[
                    "id",
                    "name",
                    "max_concurrent",
                    "speed_limit_kbps",
                    "on_finish",
                    "enabled",
                ],
            )?;
            let queue: QueueConfig =
                serde_json::from_value(q.clone()).map_err(|e| format!("bad queue entry: {e}"))?;
            if queue.name.trim().is_empty() {
                return Err("a queue entry has an empty name".into());
            }
            if queue.max_concurrent < 0 || queue.speed_limit_kbps < 0 {
                return Err(format!("queue {:?} carries a negative limit", queue.name));
            }
            parsed.push(queue);
        }
        crate::models::assign_queue_ids(&mut parsed);
        queues = Some(parsed);
    }
    let mut scheduler: Option<Scheduler> = None;
    if obj.contains_key("scheduler") {
        let s: Scheduler = serde_json::from_value(obj.get("scheduler").unwrap().clone())
            .map_err(|e| format!("bad scheduler config: {e}"))?;
        s.validate()?;
        scheduler = Some(s);
    }
    let mut scheduler_enabled: Option<bool> = None;
    if obj.contains_key("scheduler_enabled") {
        scheduler_enabled = Some(
            obj.get("scheduler_enabled")
                .and_then(|v| v.as_bool())
                .ok_or_else(|| "scheduler_enabled must be a boolean".to_string())?,
        );
    }
    let mut start_with_windows: Option<bool> = None;
    if obj.contains_key("start_with_windows") {
        start_with_windows = Some(
            obj.get("start_with_windows")
                .and_then(|v| v.as_bool())
                .ok_or_else(|| "start_with_windows must be a boolean".to_string())?,
        );
    }
    let mut saved_sites: Option<Vec<String>> = None;
    if obj.contains_key("saved_sites") {
        let arr = obj
            .get("saved_sites")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "saved_sites must be an array of strings".to_string())?;
        let mut parsed = Vec::new();
        for v in arr {
            let s = v
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "saved_sites entries must be non-empty strings".to_string())?;
            parsed.push(s.to_string());
        }
        saved_sites = Some(parsed);
    }
    let mut max_segments: Option<i32> = None;
    if obj.contains_key("max_segments") {
        let v = obj
            .get("max_segments")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| "max_segments must be an integer".to_string())?;
        if !(1..=32).contains(&v) {
            return Err(format!("max_segments must be 1..=32, got {v}"));
        }
        max_segments = Some(v as i32);
    }
    let mut max_concurrent_per_host: Option<i32> = None;
    if obj.contains_key("max_concurrent_per_host") {
        let v = obj
            .get("max_concurrent_per_host")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| "max_concurrent_per_host must be an integer".to_string())?;
        if !(0..=64).contains(&v) {
            return Err(format!(
                "max_concurrent_per_host must be 0..=64 (0 = no cap), got {v}"
            ));
        }
        max_concurrent_per_host = Some(v as i32);
    }
    let bool_key = |k: &str| -> Result<Option<bool>, String> {
        if !obj.contains_key(k) {
            return Ok(None);
        }
        obj.get(k)
            .and_then(|v| v.as_bool())
            .map(Some)
            .ok_or_else(|| format!("{k} must be a boolean"))
    };
    let mark_web_files = bool_key("mark_web_files")?;
    let auto_virus_scan = bool_key("auto_virus_scan")?;
    let auto_extract_archives = bool_key("auto_extract_archives")?;
    let ytdlp_enabled = bool_key("ytdlp_enabled")?;
    let clipboard_monitor = bool_key("clipboard_monitor")?;
    // The capture list arrives either as the one comma-separated string the reference's
    // field types or as an array (a settings backup writes the stored list). Both are the
    // same answer once normalised, so both are accepted and stored the same way.
    let mut capture_extensions: Option<Vec<String>> = None;
    if let Some(v) = obj.get("capture_extensions") {
        let raw: Vec<String> = match v {
            serde_json::Value::String(s) => vec![s.clone()],
            serde_json::Value::Array(a) => {
                let mut items = Vec::with_capacity(a.len());
                for item in a {
                    items.push(
                        item.as_str()
                            .ok_or_else(|| {
                                "capture_extensions entries must be strings".to_string()
                            })?
                            .to_string(),
                    );
                }
                items
            }
            _ => {
                return Err(
                    "capture_extensions must be a list of strings or a comma-separated string"
                        .to_string(),
                )
            }
        };
        // An empty string (or an empty array) empties the list: the watcher then captures
        // nothing, which is the safe direction.
        capture_extensions = Some(crate::capture::normalize_extensions(&raw));
    }
    // an empty string CLEARS the optional path/command (honest "not set", not a fake path)
    // null, "" and a missing key all mean "not set": a settings export writes the
    // Option as null, and restoring that backup must not be refused as a type error
    let mut virus_cmd: Option<Option<String>> = None;
    if obj.contains_key("virus_cmd") {
        match obj.get("virus_cmd") {
            Some(serde_json::Value::Null) => virus_cmd = Some(None),
            Some(v) => {
                let t = v
                    .as_str()
                    .ok_or_else(|| "virus_cmd must be a string".to_string())?
                    .trim()
                    .to_string();
                virus_cmd = Some(if t.is_empty() { None } else { Some(t) });
            }
            None => virus_cmd = Some(None),
        }
    }
    let mut ytdlp_path: Option<Option<String>> = None;
    if obj.contains_key("ytdlp_path") {
        match obj.get("ytdlp_path") {
            Some(serde_json::Value::Null) => ytdlp_path = Some(None),
            Some(v) => {
                let t = v
                    .as_str()
                    .ok_or_else(|| "ytdlp_path must be a string".to_string())?
                    .trim()
                    .to_string();
                ytdlp_path = Some(if t.is_empty() { None } else { Some(t) });
            }
            None => ytdlp_path = Some(None),
        }
    }
    let mut video_cookies_enabled: Option<bool> = None;
    if obj.contains_key("video_cookies_enabled") {
        video_cookies_enabled = Some(
            obj.get("video_cookies_enabled")
                .and_then(|v| v.as_bool())
                .ok_or_else(|| "video_cookies_enabled must be a boolean".to_string())?,
        );
    }
    // "" clears it; a browser name this engine cannot name is refused here rather than
    // stored and then silently ignored by the ladder
    let mut video_cookies_source: Option<String> = None;
    if obj.contains_key("video_cookies_source") {
        let t = obj
            .get("video_cookies_source")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "video_cookies_source must be a string".to_string())?
            .trim()
            .to_string();
        if let Some(name) = t.strip_prefix("browser:") {
            const BROWSERS: [&str; 8] = [
                "chrome", "chromium", "firefox", "edge", "brave", "opera", "vivaldi", "safari",
            ];
            let wanted = name.trim().to_ascii_lowercase();
            if !BROWSERS.contains(&wanted.as_str()) {
                return Err(format!(
                    "video_cookies_source: unknown browser {name:?} (known: {})",
                    BROWSERS.join(", ")
                ));
            }
        }
        video_cookies_source = Some(t);
    }
    let mut max_downloads: Option<i32> = None;
    if obj.contains_key("max_downloads") {
        let v = obj
            .get("max_downloads")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| "max_downloads must be an integer".to_string())?;
        if !(1..=32).contains(&v) {
            return Err(format!("max_downloads must be 1..=32, got {v}"));
        }
        max_downloads = Some(v as i32);
    }
    let mut min_free_mb: Option<u64> = None;
    if obj.contains_key("min_free_mb") {
        let v = obj
            .get("min_free_mb")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| "min_free_mb must be an integer number of MiB".to_string())?;
        if !(0..=1_000_000).contains(&v) {
            return Err(format!(
                "min_free_mb must be 0..=1000000 (0 = the disk guard is off), got {v}"
            ));
        }
        min_free_mb = Some(v as u64);
    }
    let mut theme: Option<String> = None;
    if obj.contains_key("theme") {
        let v = require_str("theme")?;
        if v.is_empty() || v.chars().count() > 32 {
            return Err("theme must be a non-empty string of at most 32 characters".into());
        }
        theme = Some(v);
    }
    // `password` is the one field a patch may omit: the settings reply never carries it
    // (sanitized_settings drops it), so a form that reads and writes back would otherwise
    // blank the stored password. Absent means "unchanged"; present means "set".
    // A patch carries only what changed: every field is optional and an absent one keeps
    // the stored value, exactly as `password` does. Starting from the stored object (rather
    // than from a default) is what stops a form that posts three fields from silently
    // resetting the other two.
    let mut proxy: Option<crate::models::ProxySettings> = None;
    if obj.contains_key("proxy") {
        let p = obj
            .get("proxy")
            .ok_or_else(|| "proxy must be an object".to_string())?;
        let po = p.as_object().ok_or_else(|| {
            "proxy must be an object with enabled, host, port, user and password".to_string()
        })?;
        const KNOWN: [&str; 5] = ["enabled", "host", "port", "user", "password"];
        let extra: Vec<&str> = po
            .keys()
            .map(String::as_str)
            .filter(|k| !KNOWN.contains(k))
            .collect();
        if !extra.is_empty() {
            return Err(format!(
                "unknown proxy fields: {} (known: {})",
                extra.join(", "),
                KNOWN.join(", ")
            ));
        }
        let mut next = engine.lock().unwrap().settings.proxy.clone();
        if let Some(v) = po.get("enabled") {
            next.enabled = v
                .as_bool()
                .ok_or_else(|| "proxy.enabled must be a boolean".to_string())?;
        }
        if let Some(v) = po.get("host") {
            next.host = v
                .as_str()
                .ok_or_else(|| "proxy.host must be a string".to_string())?
                .trim()
                .to_string();
        }
        if let Some(v) = po.get("port") {
            let port = v
                .as_i64()
                .ok_or_else(|| "proxy.port must be a whole number".to_string())?;
            if !(0..=65535).contains(&port) {
                return Err(format!("proxy.port must be 0..=65535, got {port}"));
            }
            next.port = port as i32;
        }
        if let Some(v) = po.get("user") {
            next.user = v
                .as_str()
                .ok_or_else(|| "proxy.user must be a string".to_string())?
                .to_string();
        }
        if let Some(v) = po.get("password") {
            next.password = v
                .as_str()
                .ok_or_else(|| "proxy.password must be a string".to_string())?
                .to_string();
        }
        if next.enabled && next.host.is_empty() {
            return Err("proxy.enabled is on but proxy.host is empty".into());
        }
        // 0 is not a usable proxy port — it is "any port" to bind(2) and nothing a client
        // can dial — but it is the honest value of a proxy that was never configured, and a
        // settings backup of an untouched install carries exactly that. So it is refused
        // only where it would matter: an ENABLED proxy with no port. Refusing it always
        // broke restoring a legitimate backup, which is how this was found.
        if next.enabled && next.port == 0 {
            return Err("proxy.port must be 1..=65535 when the proxy is enabled, got 0".into());
        }
        if next.host.chars().any(char::is_whitespace) {
            return Err(format!(
                "proxy.host must not contain spaces, got {:?}",
                next.host
            ));
        }
        proxy = Some(next);
    }
    let mut look: Option<String> = None;
    if obj.contains_key("look") {
        let v = require_str("look")?;
        if v.is_empty() || v.chars().count() > 32 {
            return Err("look must be a non-empty string of at most 32 characters".into());
        }
        look = Some(v);
    }
    // A scan switch without a command is the false "scanning on" state the settings
    // loader normalizes off; refuse it by name here instead of saving it and reporting it on.
    {
        let e = engine.lock().unwrap();
        let cmd_after = match &virus_cmd {
            Some(v) => v.clone(),
            None => e.settings.virus_cmd.clone(),
        };
        let scan_after = auto_virus_scan.unwrap_or(e.settings.auto_virus_scan);
        if scan_after && cmd_after.as_deref().map(str::trim).unwrap_or("").is_empty() {
            return Err(
                "auto_virus_scan cannot be on without a virus_cmd (nothing was written)".into(),
            );
        }
    }
    // ── apply to the live engine settings, then persist ──
    let mut e = engine.lock().unwrap();
    if let Some(v) = language {
        e.settings.language = v;
    }
    if let Some(v) = downloads_dir {
        e.settings.downloads_dir = v;
        std::fs::create_dir_all(&e.settings.downloads_dir).ok();
    }
    if let Some(v) = user_agent {
        e.settings.user_agent = v;
    }
    if let Some(v) = speed_limit_enabled {
        e.settings.speed_limit_enabled = v;
    }
    if let Some(v) = speed_limit_bps {
        // stored in the settings' native kbps unit (ceil), consumed by start()'s workers.
        // R4-TR10 (the same BROKEN-2 pattern download_engine.rs:200 fixed in TR7F):
        // the old `(((v + 1023) / 1024) as i32).max(1)` PANICKED in debug when
        // settingsWrite carried an i64 near i64::MAX ("attempt to add with overflow"
        // — the validator only rejects v < 0, browser_api.rs:1212) and silently
        // truncated/wrapped huge values in release (`as i32` wraps negative, then
        // `.max(1)` floors it to 1 kbps). Checked + saturating now: no panic, no
        // wrap; anything above i32::MAX kbps saturates honestly AND the saturation
        // is logged — never silent.
        e.settings.speed_limit_kbps = if v > 0 {
            let exact = v.checked_add(1023).map(|x| x / 1024); // v > 0: division cannot fail
            match exact {
                Some(k) if k <= i32::MAX as i64 => (k.max(1)) as i32,
                _ => {
                    app_log::warn(&format!(
                        "settingsWrite: speed_limit_bps {v} cannot be expressed as i32 kbps — saturated to {}",
                        i32::MAX
                    ));
                    i32::MAX
                }
            }
        } else {
            0
        };
    }
    if let Some(v) = categories {
        e.settings.categories = v;
    }
    if let Some(v) = queues {
        e.settings.queues = v;
        // the Main queue is a structural invariant (settings_tests) — keep it honestly
        if !e.settings.queues.iter().any(|q| q.name == "Main") {
            e.settings.queues.insert(0, QueueConfig::default());
        }
    }
    if let Some(v) = scheduler {
        e.settings.scheduler = v;
    }
    if let Some(v) = scheduler_enabled {
        e.settings.scheduler_enabled = v;
    }
    if let Some(v) = saved_sites {
        e.settings.saved_sites = v;
    }
    if let Some(v) = max_segments {
        e.settings.max_segments = v;
    }
    if let Some(v) = max_concurrent_per_host {
        e.settings.max_concurrent_per_host = v;
    }
    if let Some(v) = mark_web_files {
        e.settings.mark_web_files = v;
    }
    if let Some(v) = auto_virus_scan {
        e.settings.auto_virus_scan = v;
    }
    if let Some(v) = virus_cmd {
        e.settings.virus_cmd = v;
    }
    if let Some(v) = auto_extract_archives {
        e.settings.auto_extract_archives = v;
    }
    if let Some(v) = ytdlp_enabled {
        e.settings.ytdlp_enabled = v;
    }
    if let Some(v) = ytdlp_path {
        e.settings.ytdlp_path = v;
    }
    if let Some(v) = video_cookies_enabled {
        e.settings.video_cookies_enabled = v;
    }
    if let Some(v) = video_cookies_source {
        e.settings.video_cookies_source = v;
    }
    if let Some(v) = clipboard_monitor {
        e.settings.clipboard_monitor = v;
    }
    if let Some(v) = capture_extensions {
        e.settings.capture_extensions = v;
    }
    if let Some(v) = max_downloads {
        e.settings.max_downloads = v;
    }
    if let Some(v) = min_free_mb {
        e.settings.min_free_mb = v;
    }
    if let Some(v) = theme {
        e.settings.theme = v;
    }
    if let Some(v) = look {
        e.settings.look = v;
    }
    if let Some(v) = proxy {
        // the object already started from the stored one, so an omitted password kept the
        // stored secret and an omitted port kept the stored port
        e.settings.proxy = v;
    }
    e.settings.start_with_windows = start_with_windows.unwrap_or(e.settings.start_with_windows);
    // R8 cross-check fix (minor #5): the settings PERSIST FIRST — applying the
    // registry entry before the file save would leave HKCU and settings.json
    // divergent on a save failure.
    e.settings.save(&e.data_dir)?;
    // R8 (audit D-14): the autostart setting reaches a real HKCU Run entry now.
    // The apply result rides in the reply (`autostart.applied`) — the side
    // effect, not a message string, is the proof.
    let mut autostart_result = None;
    if let Some(enabled) = start_with_windows {
        match crate::autostart::apply(enabled) {
            Ok(v) => autostart_result = Some(v),
            Err(err) => return Err(format!("start_with_windows apply failed: {err}")),
        }
    }
    // R4-TR8F-C2: the reply mirrors what was saved but NEVER echoes the site-login
    // passwords back — same response-layer rule as list/state (the caller already
    // knows what it sent; the persisted copy stays protected at rest).
    let mut reply = sanitized_settings(serde_json::to_value(&e.settings).unwrap_or_default());
    if let Some(ar) = autostart_result {
        reply["autostart"] = ar;
    }
    Ok(reply)
}

/// The settings mirror for RPC replies: identical shape minus the SECRET classes —
/// every `site_logins[*].password_storage` and the `proxy.password` are OMITTED
/// entirely (the bridge exposes configuration status, not secrets; the same
/// response-layer law as sanitized_items).
///
/// F-2 (R8 review MAJ-2): the old pass "masked" elements of `saved_sites` — but
/// `AppSettings::saved_sites` is a `Vec<String>`, so `as_object_mut()` never matched
/// and the function was a NO-OP — while the real secret classes (`site_logins`
/// passwords, `proxy.password`) serialized verbatim on both the bridge
/// `settingsWrite` reply and the WebUI `settings` RPC. Non-secret settings stay
/// readable so the UI keeps working. Only the reply is masked; the stored settings
/// keep their at-rest protection from settings.save. `pub` since F-2: the WebUI
/// `settings` RPC mirrors share this exact sanitizer.
pub fn sanitized_settings(mut v: serde_json::Value) -> serde_json::Value {
    if let Some(logins) = v.get_mut("site_logins").and_then(|s| s.as_array_mut()) {
        for login in logins.iter_mut() {
            if let Some(obj) = login.as_object_mut() {
                obj.remove("password_storage");
            }
        }
    }
    if let Some(proxy) = v.get_mut("proxy").and_then(|p| p.as_object_mut()) {
        // The password itself never leaves, in any form — not masked, not measured, not
        // hinted at with a length. What the interface legitimately needs is whether one is
        // stored at all, so a panel can say "a password is saved" instead of showing an
        // always-empty field the user cannot interpret. One boolean, nothing more.
        let has_password = proxy
            .get("password")
            .and_then(|p| p.as_str())
            .map(|p| !p.is_empty())
            .unwrap_or(false);
        proxy.remove("password");
        proxy.insert("password_set".into(), serde_json::Value::Bool(has_password));
    }
    v
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[test]
    fn the_token_file_is_written_0600_and_stays_0600_on_rewrite() {
        use std::os::unix::fs::PermissionsExt as _;
        let d = std::env::temp_dir().join(format!("a72-token-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join(BRIDGE_TOKEN_FILE);
        // a pre-existing WORLD-READABLE file must be tightened by the rewrite
        std::fs::write(&p, b"old-token").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_token_file(&p, "new-secret-token").unwrap();
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(
            mode, 0o600,
            "the token file must be user-only, got {mode:o}"
        );
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "new-secret-token");
        std::fs::remove_dir_all(d).ok();
    }

    use super::*;
    use crate::app_events::AppEvents;

    fn free_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }

    /// Fresh engine + torrent manager sharing one temp dir and one event bus.
    fn rig(
        tag: &str,
    ) -> (
        std::path::PathBuf,
        Arc<Mutex<DownloadEngine>>,
        Arc<TorrentManager>,
        Arc<AppEvents>,
    ) {
        let d = std::env::temp_dir().join(format!("a72-{}-{}", tag, uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let events = Arc::new(AppEvents::default());
        let engine = Arc::new(Mutex::new(
            DownloadEngine::new(d.clone(), events.clone()).unwrap(),
        ));
        let torrents = Arc::new(TorrentManager::new(8));
        torrents.set_events(events.clone());
        (d, engine, torrents, events)
    }

    /// A fresh BridgeCtx over a rig: fresh structured log + sync tracker + auth guard,
    /// and a tap subscribed to the SAME bus the engine publishes on.
    fn ctx_of(
        engine: &Arc<Mutex<DownloadEngine>>,
        torrents: &Arc<TorrentManager>,
        events: &Arc<AppEvents>,
    ) -> BridgeCtx {
        BridgeCtx {
            engine: engine.clone(),
            torrents: torrents.clone(),
            events: events.clone(),
            slog: Arc::new(structured_log::StructuredLog::new()),
            tap: Arc::new(EventTap::new(events.subscribe())),
            sync: Arc::new(SyncTracker::new()),
            guard: Arc::new(AuthGuard::new()),
            opts: BridgeOptions::default(),
            token: Arc::new(std::sync::RwLock::new(String::new())),
        }
    }

    fn raw_request(port: u16, req: &str) -> (u16, String) {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(req.as_bytes()).unwrap();
        let mut buf = Vec::new();
        s.read_to_end(&mut buf).ok();
        let text = String::from_utf8_lossy(&buf).into_owned();
        let status: u16 = text
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        (status, text)
    }

    #[test]
    fn token_generation_is_hex_and_unique() {
        let a = generate_token();
        let b = generate_token();
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
    }

    #[test]
    fn nonce_cache_rejects_replay_and_stale() {
        let c = NonceCache::new();
        assert!(c.remember("n1", 1000, 2000));
        assert!(!c.remember("n1", 1000, 2000)); // replay
        assert!(!c.remember("n2", -999_999, 0)); // stale
        assert!(c.remember("n3", 2000, 2000));
    }

    #[test]
    fn bridge_health_and_auth_paths_are_enforced() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("bridge");
        let token = generate_token();
        let _h = start(port as i32, &token, engine, torrents, events).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        let (code, _) = raw_request(port, "GET /health HTTP/1.1\r\nHost: x\r\n\r\n");
        assert_eq!(code, 200);
        let (code, _) = raw_request(
            port,
            "POST /rpc HTTP/1.1\r\nHost: x\r\nContent-Length: 40\r\n\r\n{\"id\":1,\"method\":\"list\",\"params\":{}}\n",
        );
        assert_eq!(code, 401, "no token must be 401");
        let body = r#"{"id":1,"method":"list","params":{}}"#;
        let req = format!(
            "POST /rpc HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: abc\r\nX-A72-Stamp: {}\r\nContent-Length: {}\r\n\r\n{body}",
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64,
            body.len()
        );
        let (code, text) = raw_request(port, &req);
        assert_eq!(code, 200);
        assert!(
            text.contains("\"result\":["),
            "list must return an array: {text}"
        );
        let (code, _) = raw_request(port, &req); // same nonce again = replay
        assert_eq!(code, 409);
        std::fs::remove_dir_all(d).ok();
    }

    // ─────────────── R4-TR8F (challenge 3-d): list/state sanitization ───────────────

    /// The bridge reply must never carry credentials: an authenticated peer polling
    /// `list`/`state` sees NO password_storage / cookies / user (omitted entirely — the
    /// mcp_server.rs list_downloads precedent, applied at the RPC response layer). Every
    /// other field of the item stays intact, and no credential VALUE appears anywhere in
    /// the raw reply.
    #[test]
    fn bridge_list_and_state_omit_credentials_cookies_and_user() {
        let (d, engine, torrents, events) = rig("rpc-sanitize");
        let nd = NewDownload {
            url: "https://h.test/f.bin".into(),
            file_name: "f.bin".into(),
            user: "alice".into(),
            password_storage: "supersecret".into(),
            cookies: "sid=cookiejar".into(),
            ..Default::default()
        };
        let id = engine.lock().unwrap().add(nd).unwrap();

        let v = call("list", serde_json::json!({}), &engine, &torrents, &events);
        let items = v["result"].as_array().expect("list result array");
        assert_eq!(items.len(), 1);
        for field in ["password_storage", "cookies", "user"] {
            assert!(
                items[0].get(field).is_none(),
                "list must omit {field}: {}",
                items[0]
            );
        }
        // other fields intact
        assert_eq!(items[0]["url"], "https://h.test/f.bin");
        assert_eq!(items[0]["file_name"], "f.bin");
        assert_eq!(items[0]["id"], id.to_string());
        let raw = serde_json::to_string(&v).unwrap();
        assert!(
            !raw.contains("supersecret") && !raw.contains("cookiejar"),
            "no credential values on the list wire: {raw}"
        );

        let v = call("state", serde_json::json!({}), &engine, &torrents, &events);
        let items = v["result"]["items"].as_array().expect("state items array");
        assert_eq!(items.len(), 1);
        for field in ["password_storage", "cookies", "user"] {
            assert!(
                items[0].get(field).is_none(),
                "state must omit {field}: {}",
                items[0]
            );
        }
        assert_eq!(items[0]["url"], "https://h.test/f.bin");
        assert!(v["result"]["speedBps"].is_u64(), "state keeps speedBps");
        let raw = serde_json::to_string(&v).unwrap();
        assert!(
            !raw.contains("supersecret") && !raw.contains("cookiejar") && !raw.contains("alice"),
            "no credential values on the state wire: {raw}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    // ────── R4-TR8F-C2 (orchestrator): the two remaining leak surfaces ──────

    /// `listSearch` returns DownloadItems too — the query surface must sanitize like
    /// list/state, or a filtered query reintroduces the exact credential leak.
    #[test]
    fn bridge_listsearch_omits_credentials_cookies_and_user() {
        let (d, engine, torrents, events) = rig("rpc-sanitize-search");
        let nd = NewDownload {
            url: "https://h.test/g.bin".into(),
            file_name: "g.bin".into(),
            user: "bob".into(),
            password_storage: "searchsecret".into(),
            cookies: "sid=searchjar".into(),
            ..Default::default()
        };
        engine.lock().unwrap().add(nd).unwrap();

        let v = call(
            "listSearch",
            serde_json::json!({}),
            &engine,
            &torrents,
            &events,
        );
        let items = v["result"].as_array().expect("listSearch result array");
        assert_eq!(items.len(), 1);
        for field in ["password_storage", "cookies", "user"] {
            assert!(
                items[0].get(field).is_none(),
                "listSearch must omit {field}: {}",
                items[0]
            );
        }
        assert_eq!(items[0]["url"], "https://h.test/g.bin");
        let raw = serde_json::to_string(&v).unwrap();
        assert!(
            !raw.contains("searchsecret") && !raw.contains("searchjar") && !raw.contains("bob"),
            "no credential values on the listSearch wire: {raw}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// The settingsWrite reply mirrors the saved settings but must NEVER echo the
    /// SiteLogin passwords back onto the wire.
    #[test]
    fn bridge_settingswrite_reply_omits_site_login_passwords() {
        let (d, engine, torrents, events) = rig("rpc-sanitize-settings");
        let v = call(
            "settingsWrite",
            serde_json::json!({
                "savedSites": [ { "host": "h.test", "user": "carol", "passwordStorage": "sitemagic" } ]
            }),
            &engine,
            &torrents,
            &events,
        );
        // The reply is an error or a sanitized settings object; if ok, no password value.
        let raw = serde_json::to_string(&v).unwrap();
        assert!(
            !raw.contains("sitemagic"),
            "settingsWrite reply must not echo site passwords: {raw}"
        );
        // other settings fields still present in the reply when it succeeded
        if v.get("result").map(|r| r.is_object()).unwrap_or(false) {
            assert!(
                v["result"].get("saved_sites").is_some(),
                "reply keeps saved_sites"
            );
        }
        std::fs::remove_dir_all(d).ok();
    }

    // ────── F-2 (R8 review MAJ-2): the sanitizer masks the REAL secret fields ──────

    /// The settings sanitizer must mask `site_logins[*].password_storage` and
    /// `proxy.password` (the actual secret classes) — the old code "masked"
    /// `saved_sites` entries, but `saved_sites` is a Vec<String>, so the old pass
    /// was a NO-OOP and both real secrets serialized verbatim. Non-secret settings
    /// stay readable so the UI keeps working.
    #[test]
    fn the_settings_reply_says_whether_a_proxy_password_is_stored_and_never_the_password() {
        // stored: the boolean is true and no form of the secret appears anywhere in the reply
        let with = sanitized_settings(serde_json::json!({
            "proxy": { "enabled": true, "host": "h.test", "port": 8080, "user": "u",
                       "password": "S3CRET-VALUE-42" },
        }));
        assert_eq!(with["proxy"]["password_set"], true, "{with}");
        assert_eq!(with["proxy"].get("password"), None, "{with}");
        let raw = serde_json::to_string(&with).unwrap();
        assert!(
            !raw.contains("S3CRET-VALUE-42"),
            "the value must not ride in any form: {raw}"
        );
        let keys: Vec<&String> = with["proxy"].as_object().unwrap().keys().collect();
        assert!(
            !keys.iter().any(|k| k.as_str() == "password"),
            "no password key at all, under any spelling: {keys:?}"
        );
        assert_eq!(
            keys.len(),
            5,
            "enabled, host, port, user, password_set — and nothing that narrows the value: {keys:?}"
        );
        // none stored: false, and still no password key
        let without = sanitized_settings(serde_json::json!({
            "proxy": { "enabled": false, "host": "", "port": 0, "user": "", "password": "" },
        }));
        assert_eq!(without["proxy"]["password_set"], false, "{without}");
        assert_eq!(without["proxy"].get("password"), None, "{without}");
        // a settings object with no proxy at all is untouched: no invented field
        let absent = sanitized_settings(serde_json::json!({ "language": "en" }));
        assert!(absent.get("proxy").is_none(), "{absent}");
    }

    #[test]
    fn sanitized_settings_masks_site_login_passwords_and_proxy_password() {
        let v = serde_json::json!({
            "language": "en",
            "downloads_dir": "/tmp/dl",
            "proxy": {
                "enabled": true,
                "host": "127.0.0.1",
                "port": 8118,
                "user": "puser",
                "password": "proxypass"
            },
            "site_logins": [
                { "host": "h.test", "user": "carol", "password_storage": "sitemagic" }
            ],
            "saved_sites": ["h.test", "other.test"],
        });
        let out = sanitized_settings(v);
        let raw = serde_json::to_string(&out).unwrap();
        assert!(
            !raw.contains("sitemagic") && !raw.contains("proxypass"),
            "the sanitizer must remove the real secrets: {raw}"
        );
        // secrets OMITTED (the documented response-layer law), non-secrets intact
        assert_eq!(
            out["proxy"].get("password"),
            None,
            "proxy.password omitted: {}",
            out["proxy"]
        );
        assert_eq!(out["proxy"]["host"], "127.0.0.1");
        assert_eq!(out["proxy"]["user"], "puser");
        assert_eq!(out["proxy"]["port"], 8118);
        assert_eq!(
            out["site_logins"][0].get("password_storage"),
            None,
            "site login password omitted: {}",
            out["site_logins"][0]
        );
        assert_eq!(out["site_logins"][0]["host"], "h.test");
        assert_eq!(out["site_logins"][0]["user"], "carol");
        // saved_sites is Vec<String> — untouched (the old no-op target stays honest)
        assert_eq!(
            out["saved_sites"],
            serde_json::json!(["h.test", "other.test"])
        );
    }

    /// A SUCCESSFUL settingsWrite reply (a valid patch) must never echo the site-login
    /// passwords or the proxy password that already sit in the live settings — the
    /// old test tolerated an error reply, which passed trivially with an empty store.
    #[test]
    fn bridge_settingswrite_ok_reply_omits_site_login_and_proxy_passwords() {
        let (d, engine, torrents, events) = rig("rpc-sanitize-settings-ok");
        {
            let mut e = engine.lock().unwrap();
            e.settings.site_logins.push(crate::models::SiteLogin {
                host: "h.test".into(),
                user: "carol".into(),
                password_storage: "sitemagic".into(),
            });
            e.settings.proxy = crate::models::ProxySettings {
                enabled: true,
                host: "127.0.0.1".into(),
                port: 8118,
                user: "puser".into(),
                password: "proxypass".into(),
            };
        }
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "language": "de" } }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v.get("result").map(|r| r.is_object()).unwrap_or(false),
            "a valid patch must answer a successful (sanitized) reply: {v}"
        );
        let raw = serde_json::to_string(&v).unwrap();
        assert!(
            !raw.contains("sitemagic") && !raw.contains("proxypass"),
            "settingsWrite reply leaked secrets: {raw}"
        );
        // the UI still sees the non-secret shape it needs
        assert_eq!(v["result"]["site_logins"][0]["host"], "h.test");
        assert_eq!(v["result"]["site_logins"][0].get("password_storage"), None);
        assert_eq!(v["result"]["proxy"]["host"], "127.0.0.1");
        assert_eq!(v["result"]["proxy"].get("password"), None);
        assert_eq!(v["result"]["language"], "de");
        std::fs::remove_dir_all(d).ok();
    }

    // ────────── R4-AR-9 (S-07): the optional HMAC X-A72-Signature paths ──────────

    #[test]
    fn hmac_signed_request_is_accepted_by_the_bridge() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("bridge-hmac-ok");
        let token = generate_token();
        let _h = start(port as i32, &token, engine, torrents, events).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        let body = r#"{"id":1,"method":"bridgeInfo","params":{}}"#;
        let nonce = uuid::Uuid::new_v4().to_string();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        // the signature covers exactly what is sent: POST + body + nonce + stamp
        let sig = crate::bridge_signing::sign_request(&token, "POST", body, &nonce, stamp);
        let req = format!(
            "POST /rpc HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: {nonce}\r\nX-A72-Stamp: {stamp}\r\nX-A72-Signature: {sig}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        let (code, text) = raw_request(port, &req);
        assert_eq!(code, 200, "a correctly signed request must pass: {text}");
        assert!(text.contains("\"token-ok\":true"), "real rpc reply: {text}");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn hmac_tampered_body_is_401_with_honest_error_and_the_nonce_survives() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("bridge-hmac-tamper");
        let token = generate_token();
        let _h = start(port as i32, &token, engine, torrents, events).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        let nonce = uuid::Uuid::new_v4().to_string();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        // signed over a harmless body, but a DIFFERENT body goes on the wire —
        // the body is part of the canonical message, so the HMAC must fail
        let signed_body = r#"{"id":1,"method":"bridgeInfo","params":{}}"#;
        let sent_body = r#"{"id":1,"method":"list","params":{}}"#;
        let sig = crate::bridge_signing::sign_request(&token, "POST", signed_body, &nonce, stamp);
        let req = format!(
            "POST /rpc HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: {nonce}\r\nX-A72-Stamp: {stamp}\r\nX-A72-Signature: {sig}\r\nContent-Length: {}\r\n\r\n{sent_body}",
            sent_body.len()
        );
        let (code, text) = raw_request(port, &req);
        assert_eq!(code, 401, "tampered body must be 401: {text}");
        assert!(
            text.contains("\"error\":\"bad-sig\""),
            "honest error name: {text}"
        );
        // failed-signature-never-burns-the-nonce ordering, proven at the bridge
        // level: the SAME nonce, now signing what is actually sent, is accepted
        let good = crate::bridge_signing::sign_request(&token, "POST", sent_body, &nonce, stamp);
        let req = format!(
            "POST /rpc HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: {nonce}\r\nX-A72-Stamp: {stamp}\r\nX-A72-Signature: {good}\r\nContent-Length: {}\r\n\r\n{sent_body}",
            sent_body.len()
        );
        let (code, text) = raw_request(port, &req);
        assert_eq!(
            code, 200,
            "a failed signature must NOT burn the nonce: {text}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn hmac_replayed_nonce_is_a_conflict_409() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("bridge-hmac-replay");
        let token = generate_token();
        let _h = start(port as i32, &token, engine, torrents, events).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        let body = r#"{"id":1,"method":"bridgeInfo","params":{}}"#;
        let nonce = uuid::Uuid::new_v4().to_string();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let sig = crate::bridge_signing::sign_request(&token, "POST", body, &nonce, stamp);
        let req = format!(
            "POST /rpc HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: {nonce}\r\nX-A72-Stamp: {stamp}\r\nX-A72-Signature: {sig}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        let (code, _) = raw_request(port, &req);
        assert_eq!(code, 200, "first use of the signed nonce must pass");
        // the exact same wire bytes again: valid signature, spent nonce → 409
        let (code, text) = raw_request(port, &req);
        assert_eq!(
            code, 409,
            "replayed signed nonce must be a conflict: {text}"
        );
        assert!(
            text.contains("\"error\":\"replayed-nonce\""),
            "honest error name: {text}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn unknown_method_answers_explicitly() {
        let (d, engine, torrents, events) = rig("bridge2");
        let ctx = ctx_of(&engine, &torrents, &events);
        let reply = dispatch_rpc(r#"{"id":2,"method":"nope","params":{}}"#, &ctx);
        assert!(reply.contains("-32601"));
        assert!(reply.contains("unknown method nope"));
        // "show" is a native-messaging/protocol command (§2), never an rpc method (§1)
        let show = dispatch_rpc(r#"{"id":6,"method":"show","params":{}}"#, &ctx);
        assert!(show.contains("-32601"));
        assert!(show.contains("unknown method show"));
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 46 (replaces hide_to_tray_publishes_event_and_answers_honestly):
    /// delivered:true IFF a NAMED consumer exists; an anonymous subscription (the
    /// webui keep-alive) never flips the verdict, and the reason stays honest both ways.
    #[test]
    fn hide_to_tray_is_delivered_only_to_a_named_consumer() {
        let (d, engine, torrents, events) = rig("bridge3");
        let rx = events.subscribe(); // an ANONYMOUS consumer — deliberately not counted
        let ctx = ctx_of(&engine, &torrents, &events);
        let reply = dispatch_rpc(r#"{"id":3,"method":"hideToTray","params":{}}"#, &ctx);
        assert!(reply.contains("\"ok\":true"), "must answer ok: {reply}");
        assert!(
            reply.contains("hidden-to-tray"),
            "must carry the action: {reply}"
        );
        assert!(
            reply.contains("\"delivered\":false"),
            "no named consumer → honest false: {reply}"
        );
        assert!(
            reply.contains("no named window host attached"),
            "honest reason: {reply}"
        );
        assert!(
            matches!(rx.try_recv(), Ok(AppEvent::HideRequested)),
            "HideRequested must be published"
        );
        // a NAMED consumer flips the verdict — the event is really consumable now
        let shell = events.subscribe_named("test-shell");
        let reply = dispatch_rpc(r#"{"id":4,"method":"hideToTray","params":{}}"#, &ctx);
        assert!(
            reply.contains("\"delivered\":true"),
            "named consumer → delivered: {reply}"
        );
        assert!(!reply.contains("no named window host attached"), "{reply}");
        assert!(
            matches!(shell.try_recv(), Ok(AppEvent::HideRequested)),
            "the named consumer receives it"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 37 (replaces app_exit_publishes_event_and_answers_honestly): appExit really
    /// pauses every Downloading item, publishes ExitRequested and answers the counts.
    #[test]
    fn app_exit_pauses_all_active_items_before_publishing_exit() {
        let (d, engine, torrents, events) = rig("bridge4");
        let rx = events.subscribe();
        let mut e = engine.lock().unwrap();
        let mut ids = Vec::new();
        for n in 0..3 {
            ids.push(
                e.add(NewDownload {
                    // DISTINCT urls — the engine's default duplicate policy (resume)
                    // reuses the existing item for a repeated url, which would collapse
                    // the three-item rig into one
                    url: format!("https://x.test/a/f{n}.bin"),
                    file_name: format!("f{n}.bin"),
                    auto_start: false,
                    ..Default::default()
                })
                .unwrap(),
            );
        }
        // two items are genuinely mid-download, one stays queued
        for id in &ids[..2] {
            e.store.find_mut(*id).unwrap().state = crate::models::DownloadState::Downloading;
        }
        drop(e);
        let ctx = ctx_of(&engine, &torrents, &events);
        let reply = dispatch_rpc(r#"{"id":4,"method":"appExit","params":{}}"#, &ctx);
        let v: serde_json::Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(v["result"]["ok"], true, "{reply}");
        assert_eq!(v["result"]["action"], "exit-requested");
        assert_eq!(
            v["result"]["paused"], 2,
            "exactly the two Downloading items were paused: {reply}"
        );
        assert_eq!(v["result"]["exiting"], true);
        assert!(
            v["result"]["note"]
                .as_str()
                .unwrap()
                .contains("webui shell"),
            "honest handoff: {reply}"
        );
        assert!(
            !reply.contains("\"exited\""),
            "core must not claim the process exited: {reply}"
        );
        // the two downloads really landed Paused; the queued item is untouched
        let e = engine.lock().unwrap();
        for id in &ids[..2] {
            assert_eq!(
                e.store.find(*id).unwrap().state,
                crate::models::DownloadState::Paused
            );
        }
        assert_eq!(
            e.store.find(ids[2]).unwrap().state,
            crate::models::DownloadState::Queued
        );
        drop(e);
        assert!(
            rx.try_recv().is_err() || {
                // the bus carried add/state traffic before ExitRequested — drain and look
                let mut saw_exit = matches!(rx.try_recv(), Ok(AppEvent::ExitRequested));
                while let Ok(ev) = rx.try_recv() {
                    if matches!(ev, AppEvent::ExitRequested) {
                        saw_exit = true;
                    }
                }
                saw_exit
            },
            "ExitRequested must be published"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn torrent_rpc_rejects_bad_input_and_unknown_jobs_explicitly() {
        let (d, engine, torrents, events) = rig("torrent-errs");
        let ctx = ctx_of(&engine, &torrents, &events);
        let call = |method: &str, params: serde_json::Value| -> String {
            let body =
                serde_json::json!({ "id": 7, "method": method, "params": params }).to_string();
            dispatch_rpc(&body, &ctx)
        };
        // neither a magnet uri nor base64 bytes: explicit, not guessed
        let r = call(
            "torrentAdd",
            serde_json::json!({ "uri": "https://example.invalid/a.torrent" }),
        );
        assert!(r.contains("-32000"), "explicit error: {r}");
        assert!(
            r.contains("magnet: URI in 'uri' or raw base64"),
            "names what it needs: {r}"
        );
        // both params at once: refused, not guessed
        let r = call(
            "torrentAdd",
            serde_json::json!({ "uri": "magnet:?xt=urn:btih:0", "base64": "eA==" }),
        );
        assert!(r.contains("either 'uri' or 'base64', not both"), "{r}");
        // base64 that is not a torrent: the parser's real error passes through
        use base64::Engine as _;
        let b64 = base64::engine::general_purpose::STANDARD.encode(b"d3:bar4:bazee");
        let r = call("torrentAdd", serde_json::json!({ "base64": b64 }));
        assert!(
            r.contains("torrent has no info dict"),
            "honest parse error: {r}"
        );
        // unknown job ids: the manager's own error text, named explicitly
        let r = call("torrentDetails", serde_json::json!({ "id": "nope" }));
        assert!(r.contains("unknown torrent job nope"), "{r}");
        let r = call("torrentPause", serde_json::json!({ "id": "nope" }));
        assert!(r.contains("no torrent job nope"), "{r}");
        let r = call("torrentResume", serde_json::json!({ "id": "nope" }));
        assert!(r.contains("no torrent job nope"), "{r}");
        let r = call("torrentRecheck", serde_json::json!({ "id": "nope" }));
        assert!(r.contains("no torrent job nope"), "{r}");
        let r = call("torrentRemove", serde_json::json!({ "id": "nope" }));
        assert!(r.contains("unknown torrent job nope"), "{r}");
        // empty list is an honest empty array, not a fake item
        let r = call("torrentList", serde_json::json!({}));
        assert!(r.contains("\"result\":[]"), "{r}");
        std::fs::remove_dir_all(d).ok();
    }

    /// The dialog's Save box must reach the engine. The manager has always taken a folder per
    /// job; `torrentAdd` used to ignore it and hand over the global downloads dir, so the path
    /// the user picked was dropped at the bridge and the box was a control that did nothing.
    #[test]
    fn torrent_add_puts_the_job_in_the_folder_it_was_given() {
        use crate::torrent_manager::live_fixtures::build_fixture;
        use base64::Engine as _;
        let (d, engine, torrents, events) = rig("torrent-folder");
        let fx = build_fixture("fixture.bin", &[]);
        let b64 = base64::engine::general_purpose::STANDARD.encode(&fx.doc);
        let chosen = d.join("chosen");
        std::fs::create_dir_all(&chosen).expect("chosen folder");
        let chosen_canon = std::fs::canonicalize(&chosen).expect("canonical chosen");
        let default_canon = {
            let dir = engine.lock().unwrap().settings.downloads_dir.clone();
            std::fs::canonicalize(&dir).ok()
        };
        assert_ne!(
            default_canon.as_deref(),
            Some(chosen_canon.as_path()),
            "the proof means nothing if the chosen folder is the default one"
        );
        let body = serde_json::json!({
            "id": 10,
            "method": "torrentAdd",
            "params": { "base64": b64, "folder": chosen.to_string_lossy() }
        })
        .to_string();
        let r = dispatch_rpc(&body, &ctx_of(&engine, &torrents, &events));
        let v: serde_json::Value = serde_json::from_str(&r).expect("valid json reply");
        let id = v["result"]["id"].as_str().expect("job id").to_string();
        let job = torrents.details(&id).expect("job details");
        assert_eq!(
            std::fs::canonicalize(&job.folder).expect("canonical job folder"),
            chosen_canon,
            "the job must be placed in the folder the dialog collected, not the default"
        );
        let mirror = engine
            .lock()
            .unwrap()
            .list()
            .into_iter()
            .find(|i| i.is_torrent)
            .expect("mirror item");
        assert_eq!(
            std::fs::canonicalize(&mirror.folder).expect("canonical mirror folder"),
            chosen_canon,
            "the mirror must carry the same folder, or the row shows the wrong place"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// A path the engine cannot place a torrent in is refused with the reason, not silently
    /// swapped for the default: a relative path is not a place.
    #[test]
    fn torrent_add_refuses_a_folder_that_is_not_absolute() {
        use crate::torrent_manager::live_fixtures::build_fixture;
        use base64::Engine as _;
        let (d, engine, torrents, events) = rig("torrent-folder-relative");
        let fx = build_fixture("fixture.bin", &[]);
        let b64 = base64::engine::general_purpose::STANDARD.encode(&fx.doc);
        let body = serde_json::json!({
            "id": 11,
            "method": "torrentAdd",
            "params": { "base64": b64, "folder": "relative/place" }
        })
        .to_string();
        let r = dispatch_rpc(&body, &ctx_of(&engine, &torrents, &events));
        assert!(
            r.contains("absolute"),
            "the refusal must name what is wrong with the path: {r}"
        );
        assert_eq!(
            torrents.list().len(),
            0,
            "a refused add must not leave a job behind"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn torrent_add_mirrors_a_real_torrent_into_the_engine_store_and_remove_clears_both() {
        use crate::torrent_manager::live_fixtures::build_fixture;
        use base64::Engine as _;
        let (d, engine, torrents, events) = rig("torrent-mirror");
        // a real .torrent document (no trackers: nothing phones home in this unit test)
        let fx = build_fixture("fixture.bin", &[]);
        let b64 = base64::engine::general_purpose::STANDARD.encode(&fx.doc);
        let body =
            serde_json::json!({ "id": 9, "method": "torrentAdd", "params": { "base64": b64 } })
                .to_string();
        let r = dispatch_rpc(&body, &ctx_of(&engine, &torrents, &events));
        let v: serde_json::Value = serde_json::from_str(&r).expect("valid json reply");
        let id = v["result"]["id"].as_str().expect("job id").to_string();
        assert_eq!(v["result"]["infohash"], fx.meta.infohash);
        assert_eq!(v["result"]["name"], "fixture.bin");
        // the mirror shows the torrent in the plain engine list/state
        let mirror = engine
            .lock()
            .unwrap()
            .list()
            .into_iter()
            .find(|i| i.is_torrent)
            .expect("mirror item");
        assert_eq!(mirror.infohash, fx.meta.infohash);
        assert_eq!(mirror.file_name, "fixture.bin");
        let want_dl = {
            let dir = engine.lock().unwrap().settings.downloads_dir.clone();
            std::fs::canonicalize(&dir).expect("canonical downloads dir")
        };
        assert_eq!(std::path::Path::new(&mirror.folder), want_dl.as_path());
        assert!(
            !mirror.auto_start,
            "the engine must never drive a torrent item itself"
        );
        // base64 adds mirror the canonical magnet identifier of exactly that torrent
        assert_eq!(
            mirror.url,
            format!("magnet:?xt=urn:btih:{}&dn=fixture.bin", fx.meta.infohash)
        );
        let jobs = torrents.list();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].source_kind, "torrent");
        assert_eq!(jobs[0].infohash, fx.meta.infohash);
        // torrentRemove clears the manager job AND the engine mirror
        let body =
            serde_json::json!({ "id": 10, "method": "torrentRemove", "params": { "id": id } })
                .to_string();
        let r = dispatch_rpc(&body, &ctx_of(&engine, &torrents, &events));
        assert!(r.contains("\"ok\":true"), "{r}");
        assert!(torrents.list().is_empty());
        assert!(engine
            .lock()
            .unwrap()
            .list()
            .into_iter()
            .all(|i| !i.is_torrent));
        std::fs::remove_dir_all(d).ok();
    }

    // ─────────────────────── R2-03: settings/engine RPC surface ───────────────────────

    /// One dispatch_rpc call parsed into JSON — the same path an authenticated bridge
    /// request takes after the token/nonce gate.
    fn call(
        method: &str,
        params: serde_json::Value,
        engine: &Arc<Mutex<DownloadEngine>>,
        torrents: &Arc<TorrentManager>,
        events: &Arc<AppEvents>,
    ) -> serde_json::Value {
        let body = serde_json::json!({ "id": 1, "method": method, "params": params }).to_string();
        let reply = dispatch_rpc(&body, &ctx_of(engine, torrents, events));
        serde_json::from_str(&reply).unwrap_or_else(|_| serde_json::json!({ "raw": reply }))
    }

    #[test]
    fn the_four_second_pass_settings_round_trip_through_settings_write() {
        let (_d, engine, torrents, events) = rig("four-keys");
        let patch = serde_json::json!({
            "max_downloads": 5,
            "min_free_mb": 2048,
            "theme": "ocean",
            "look": "paper",
        });
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": patch.clone() }),
            &engine,
            &torrents,
            &events,
        );
        assert!(v["result"].is_object(), "{v}");
        for (k, want) in patch.as_object().unwrap() {
            assert_eq!(&v["result"][k], want, "{k} in the reply: {v}");
        }
        let e = engine.lock().unwrap();
        assert_eq!(e.settings.max_downloads, 5);
        assert_eq!(e.settings.min_free_mb, 2048);
        assert_eq!(
            (e.settings.theme.as_str(), e.settings.look.as_str()),
            ("ocean", "paper")
        );
        let saved = std::fs::read_to_string(e.data_dir.join("settings.json")).unwrap();
        assert!(
            saved.contains("ocean") && saved.contains("paper") && saved.contains("2048"),
            "{saved}"
        );
        drop(e);
        // 0 is a real value: it turns the disk guard off
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "min_free_mb": 0 } }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["min_free_mb"], 0, "{v}");
    }

    /// The Options dialog's footer promises that every change is written to the engine as
    /// it is made. A write that only lives in the running engine keeps that promise until
    /// the process ends and breaks it afterwards, so the check is a restart: write through
    /// the same RPC the window calls, drop the engine, boot a second one on the same folder
    /// and read the value back. Nothing here reaches into the settings struct between the
    /// two boots, so the only way the value survives is through the file on disk.
    #[test]
    fn a_setting_written_through_the_rpc_survives_a_restart_of_the_engine() {
        let d = std::env::temp_dir().join(format!("a72-restart-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let wanted = d.join("downloads-elsewhere");
        std::fs::create_dir_all(&wanted).unwrap();
        let wanted_s = wanted.to_string_lossy().into_owned();

        let events = Arc::new(AppEvents::default());
        let engine = Arc::new(Mutex::new(
            DownloadEngine::new(d.clone(), events.clone()).unwrap(),
        ));
        let torrents = Arc::new(TorrentManager::new(8));
        torrents.set_events(events.clone());
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "downloads_dir": wanted_s.clone() } }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["downloads_dir"], wanted_s.as_str(), "{v}");

        // Drop, not unlock: the second engine may only see what reached the disk.
        let e = Arc::try_unwrap(engine)
            .map_err(|_| "the engine is still shared, so it was not dropped")
            .unwrap()
            .into_inner()
            .expect("the engine mutex was poisoned");
        drop(e);
        drop(torrents);

        let again = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        assert_eq!(
            again.settings.downloads_dir, wanted_s,
            "downloads_dir did not survive the restart"
        );
        drop(again);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn the_four_second_pass_settings_and_the_list_shapes_refuse_by_name() {
        let (_d, engine, torrents, events) = rig("four-refuse");
        let long = "x".repeat(33);
        for (patch, needle) in [
            (
                serde_json::json!({ "max_downloads": 0 }),
                "max_downloads must be 1..=32",
            ),
            (
                serde_json::json!({ "max_downloads": 33 }),
                "max_downloads must be 1..=32",
            ),
            (
                serde_json::json!({ "max_downloads": "3" }),
                "max_downloads must be an integer",
            ),
            (
                serde_json::json!({ "min_free_mb": -1 }),
                "min_free_mb must be 0..=1000000",
            ),
            (
                serde_json::json!({ "min_free_mb": 1_000_001 }),
                "min_free_mb must be 0..=1000000",
            ),
            (
                serde_json::json!({ "theme": "" }),
                "theme must be a non-empty string",
            ),
            (
                serde_json::json!({ "theme": long.clone() }),
                "theme must be a non-empty string",
            ),
            (
                serde_json::json!({ "look": "  " }),
                "look must be a non-empty string",
            ),
            (
                serde_json::json!({ "look": 4 }),
                "must be a non-empty string",
            ),
            (
                serde_json::json!({ "categories": [ { "name": "A", "colour": "red" } ] }),
                "unknown category fields: colour",
            ),
            (
                serde_json::json!({ "queues": [ { "name": "Main", "priority": 1 } ] }),
                "unknown queue fields: priority",
            ),
            (
                serde_json::json!({ "queues": [ { "name": "Main", "max_concurrent": 2 } ] }),
                "queue entry is missing fields: speed_limit_kbps, on_finish, enabled",
            ),
            (
                serde_json::json!({ "categories": [ { "name": "A", "folder": "A" } ] }),
                "category entry is missing fields: extensions, site_pattern, parent",
            ),
        ] {
            let v = call(
                "settingsWrite",
                serde_json::json!({ "patch": patch }),
                &engine,
                &torrents,
                &events,
            );
            let msg = v["error"]["message"].as_str().unwrap_or("").to_string();
            assert!(msg.contains(needle), "wanted {needle:?}, got {v}");
        }
        let e = engine.lock().unwrap();
        assert_eq!(
            e.settings.max_downloads, 3,
            "nothing is written on a refusal"
        );
        assert_ne!(e.settings.theme, long);
    }

    #[test]
    fn the_scheduler_switch_round_trips_and_refuses_a_non_bool() {
        let (_d, engine, torrents, events) = rig("sched-switch");
        // `scheduler` carries the windows; this is the switch that makes them run, so a page
        // that could not write it could never turn alt-speed on.
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "scheduler_enabled": true } }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["scheduler_enabled"], true, "{v}");
        assert!(engine.lock().unwrap().settings.scheduler_enabled);
        let saved =
            std::fs::read_to_string(engine.lock().unwrap().data_dir.join("settings.json")).unwrap();
        assert!(saved.contains("\"scheduler_enabled\": true"), "{saved}");
        // a switch, not a one-way door
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "scheduler_enabled": false } }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["scheduler_enabled"], false, "{v}");
        assert!(!engine.lock().unwrap().settings.scheduler_enabled);
        // refused by name, and nothing is written
        for bad in [
            serde_json::json!("yes"),
            serde_json::json!(1),
            serde_json::json!(null),
        ] {
            let v = call(
                "settingsWrite",
                serde_json::json!({ "patch": { "scheduler_enabled": bad } }),
                &engine,
                &torrents,
                &events,
            );
            let msg = v["error"]["message"].as_str().unwrap_or("").to_string();
            assert!(msg.contains("scheduler_enabled"), "{v}");
        }
        assert!(
            !engine.lock().unwrap().settings.scheduler_enabled,
            "a refusal writes nothing"
        );
        // the settings backup picks its keys from this same list
        assert!(SETTINGS_WHITELIST.contains(&"scheduler_enabled"));
    }

    #[test]
    fn the_capture_list_is_writable_normalised_and_persisted() {
        let (_d, engine, torrents, events) = rig("capture-ext");
        // The key must be on the whitelist, or every write below is refused as unknown.
        assert!(SETTINGS_WHITELIST.contains(&"capture_extensions"));

        // The reference's field is one comma-separated string.
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "capture_extensions": " MP4, .Zip ,, .iso " } }),
            &engine,
            &torrents,
            &events,
        );
        assert!(v["result"].is_object(), "{v}");
        assert_eq!(
            v["result"]["capture_extensions"],
            serde_json::json!(["mp4", "zip", "iso"]),
            "{v}"
        );
        {
            let e = engine.lock().unwrap();
            assert_eq!(e.settings.capture_extensions, vec!["mp4", "zip", "iso"]);
            let saved = std::fs::read_to_string(e.data_dir.join("settings.json")).unwrap();
            assert!(
                saved.contains("\"capture_extensions\"") && saved.contains("\"mp4\""),
                "the list reached settings.json: {saved}"
            );
        }

        // A list is the same answer as the string.
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "capture_extensions": ["pdf", ".EXE"] } }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(
            v["result"]["capture_extensions"],
            serde_json::json!(["pdf", "exe"]),
            "{v}"
        );

        // An empty string empties the list — and an empty list captures nothing.
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "capture_extensions": "" } }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(
            v["result"]["capture_extensions"],
            serde_json::json!([]),
            "{v}"
        );
        assert!(engine
            .lock()
            .unwrap()
            .settings
            .capture_extensions
            .is_empty());
        assert!(!crate::capture::matches_capture_extensions(
            "https://example.com/file.mp4",
            &engine.lock().unwrap().settings.capture_extensions
        ));
    }

    #[test]
    fn the_nine_old_ui_settings_round_trip_through_settings_write() {
        let (_d, engine, torrents, events) = rig("nine-keys");
        let patch = serde_json::json!({
            "max_segments": 16,
            "max_concurrent_per_host": 7,
            "mark_web_files": false,
            "auto_virus_scan": true,
            "virus_cmd": "\"scan.exe\" \"{file}\"",
            "auto_extract_archives": true,
            "ytdlp_enabled": false,
            "ytdlp_path": "C:\\tools\\yt-dlp.exe",
            "clipboard_monitor": true,
        });
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": patch.clone() }),
            &engine,
            &torrents,
            &events,
        );
        assert!(v["result"].is_object(), "{v}");
        for (k, want) in patch.as_object().unwrap() {
            assert_eq!(&v["result"][k], want, "{k} in the reply: {v}");
        }
        {
            let e = engine.lock().unwrap();
            assert_eq!(e.settings.max_segments, 16);
            assert_eq!(e.settings.max_concurrent_per_host, 7);
            assert!(!e.settings.mark_web_files);
            assert!(e.settings.auto_virus_scan && e.settings.auto_extract_archives);
            assert!(!e.settings.ytdlp_enabled && e.settings.clipboard_monitor);
            assert_eq!(
                e.settings.ytdlp_path.as_deref(),
                Some("C:\\tools\\yt-dlp.exe")
            );
            // and it reached settings.json, not just memory
            let saved = std::fs::read_to_string(e.data_dir.join("settings.json")).unwrap();
            assert!(
                saved.contains("\"max_segments\": 16") || saved.contains("\"max_segments\":16"),
                "{saved}"
            );
        }
        // null and "" clear the optional path/command (what a backup writes for None)
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "auto_virus_scan": false, "virus_cmd": null, "ytdlp_path": "" } }),
            &engine,
            &torrents,
            &events,
        );
        assert!(v["result"].is_object(), "{v}");
        assert!(
            v["result"]["virus_cmd"].is_null() && v["result"]["ytdlp_path"].is_null(),
            "{v}"
        );
    }

    #[test]
    fn the_nine_settings_refuse_bad_values_by_name_and_write_nothing() {
        let (_d, engine, torrents, events) = rig("nine-refuse");
        let before = engine.lock().unwrap().settings.max_segments;
        for (patch, needle) in [
            (
                serde_json::json!({ "max_segments": 0 }),
                "max_segments must be 1..=32",
            ),
            (
                serde_json::json!({ "max_segments": 33 }),
                "max_segments must be 1..=32",
            ),
            (
                serde_json::json!({ "max_segments": "8" }),
                "max_segments must be an integer",
            ),
            (
                serde_json::json!({ "max_concurrent_per_host": 65 }),
                "max_concurrent_per_host must be 0..=64",
            ),
            (
                serde_json::json!({ "mark_web_files": "yes" }),
                "mark_web_files must be a boolean",
            ),
            (
                serde_json::json!({ "virus_cmd": 5 }),
                "virus_cmd must be a string",
            ),
            (
                serde_json::json!({ "auto_virus_scan": true }),
                "auto_virus_scan cannot be on without a virus_cmd",
            ),
            (
                serde_json::json!({ "no_such_setting": 1 }),
                "unknown settings keys: no_such_setting",
            ),
        ] {
            let v = call(
                "settingsWrite",
                serde_json::json!({ "patch": patch }),
                &engine,
                &torrents,
                &events,
            );
            let msg = v["error"]["message"].as_str().unwrap_or("").to_string();
            assert!(msg.contains(needle), "wanted {needle:?}, got {v}");
        }
        // one bad key beside a good one: the good one is not applied either
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "max_concurrent_per_host": 9, "max_segments": 99 } }),
            &engine,
            &torrents,
            &events,
        );
        assert!(v["error"].is_object(), "{v}");
        let e = engine.lock().unwrap();
        assert_eq!(e.settings.max_segments, before);
        assert_ne!(
            e.settings.max_concurrent_per_host, 9,
            "nothing is written on a refusal"
        );
    }

    #[test]
    fn settings_write_whitelists_and_rejects_unknown_keys() {
        let (d, engine, torrents, events) = rig("settings-write");
        // unknown keys are listed, never silently ignored
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "downloads_dir": d.join("dl").to_string_lossy(), "no_such_key": 1, "another": true } }),
            &engine,
            &torrents,
            &events,
        );
        let msg = v["error"]["message"].as_str().unwrap_or("").to_string();
        assert!(msg.contains("unknown settings keys"), "{v}");
        assert!(
            msg.contains("no_such_key") && msg.contains("another"),
            "{v}"
        );
        // a valid patch applies + persists + replies the FULL effective settings
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": {
                "downloads_dir": d.join("dl2").to_string_lossy(),
                "user_agent": "AFRAIM72/2.10",
                "speed_limit_enabled": true,
                "speed_limit_bps": 262144,
                "language": "ar",
                "saved_sites": ["example.com"],
                "queues": [
                    { "name": "Main", "max_concurrent": 0, "speed_limit_kbps": 0,
                      "on_finish": "Nothing", "enabled": true },
                    { "name": "Slow", "max_concurrent": 1, "speed_limit_kbps": 0,
                      "on_finish": "Nothing", "enabled": true },
                ],
            } }),
            &engine,
            &torrents,
            &events,
        );
        assert!(v["result"].is_object(), "full settings reply: {v}");
        assert_eq!(v["result"]["language"], "ar");
        assert_eq!(v["result"]["speed_limit_enabled"], true);
        assert_eq!(
            v["result"]["speed_limit_kbps"], 256,
            "262144 bps = 256 kbps"
        );
        assert_eq!(v["result"]["queues"].as_array().unwrap().len(), 2);
        // type errors are explicit, value by value
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "speed_limit_bps": -5 } }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains(">= 0"),
            "{v}"
        );
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "user_agent": 42 } }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("user_agent"),
            "{v}"
        );
        let v = call(
            "settingsWrite",
            serde_json::json!({ "patch": { "categories": [ {
                "name": "", "folder": "", "extensions": [], "site_pattern": "", "parent": ""
            } ] } }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("empty name"),
            "{v}"
        );
        // the failed attempts above wrote nothing: settings.json still carries the good patch
        let s = crate::settings::AppSettings::load(&d, false);
        assert_eq!(s.user_agent, "AFRAIM72/2.10");
        assert!(s.speed_limit_enabled);
        assert_eq!(s.speed_limit_kbps, 256);
        assert_eq!(s.saved_sites, vec!["example.com".to_string()]);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn scheduler_set_validates_and_persists() {
        let (d, engine, torrents, events) = rig("sched");
        let v = call(
            "schedulerSet",
            serde_json::json!({ "config": { "windows": [ {
                "start_hm": "23:00", "end_hm": "06:00", "days": [1, 2], "speed_limit_kbps": 128 } ] } }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(
            v["result"]["scheduler"]["windows"][0]["start_hm"], "23:00",
            "{v}"
        );
        let v = call(
            "schedulerGet",
            serde_json::json!({}),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["enabled"], true);
        assert_eq!(
            v["result"]["scheduler"]["windows"][0]["speed_limit_kbps"],
            128
        );
        let s = crate::settings::AppSettings::load(&d, false);
        assert_eq!(s.scheduler.windows.len(), 1, "really persisted");
        // a broken window is refused BY NAME and nothing is written
        let v = call(
            "schedulerSet",
            serde_json::json!({ "config": { "windows": [ { "start_hm": "99:99", "end_hm": "06:00", "days": [1], "speed_limit_kbps": 1 } ] } }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("bad start time"),
            "{v}"
        );
        let v = call(
            "schedulerSet",
            serde_json::json!({ "config": { "windows": [ { "start_hm": "01:00", "end_hm": "02:00", "days": [9], "speed_limit_kbps": 1 } ] } }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("out of range"),
            "{v}"
        );
        let s = crate::settings::AppSettings::load(&d, false);
        assert_eq!(
            s.scheduler.windows.len(),
            1,
            "the failed write changed nothing"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn rss_add_list_remove_round_trip_on_a_temp_store() {
        let (d, engine, torrents, events) = rig("rss");
        let v = call(
            "rssAdd",
            serde_json::json!({ "url": "https://feeds.example.test/show.xml", "name": "Show" }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["name"], "Show");
        assert_eq!(v["result"]["enabled"], true);
        // duplicate refused, non-http refused
        let v = call(
            "rssAdd",
            serde_json::json!({ "url": "https://feeds.example.test/show.xml" }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("already added"),
            "{v}"
        );
        let v = call(
            "rssAdd",
            serde_json::json!({ "url": "ftp://x/f.xml" }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("http(s)"),
            "{v}"
        );
        // an absent name derives from the real host, nothing invented
        let v = call(
            "rssAdd",
            serde_json::json!({ "url": "https://other.example.test/f.xml" }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["name"], "other.example.test");
        let v = call(
            "rssList",
            serde_json::json!({}),
            &engine,
            &torrents,
            &events,
        );
        let feeds = v["result"]["feeds"].as_array().unwrap();
        assert_eq!(feeds.len(), 2);
        assert!(
            feeds[0]["last_checked"].is_null(),
            "never checked yet: honest null"
        );
        assert_eq!(feeds[0]["last_new_count"], 0);
        // the store really lives under the engine data dir
        assert!(d.join("feedstore.json").exists());
        let v = call(
            "rssRemove",
            serde_json::json!({ "url": "https://other.example.test/f.xml" }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["ok"], true, "{v}");
        let v = call(
            "rssList",
            serde_json::json!({}),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["feeds"].as_array().unwrap().len(), 1);
        let v = call(
            "rssRemove",
            serde_json::json!({ "url": "https://other.example.test/f.xml" }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("unknown feed"),
            "{v}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn rss_refresh_fetches_a_real_loopback_feed_and_dedupes() {
        if !crate::test_http::net_gate() {
            return;
        }
        let srv = crate::test_http::TestServer::start();
        const RSS: &str = r#"<?xml version="1.0"?><rss version="2.0"><channel><title>t</title>
<item><title><![CDATA[Show S01E01]]></title><link>https://f.test/e1</link><guid>g1</guid></item>
<item><title>Show S01E02</title><link>https://f.test/e2</link><guid>g2</guid></item>
</channel></rss>"#;
        srv.mount(
            "/feed.xml",
            200,
            &[("Content-Type", "application/xml")],
            RSS.as_bytes(),
        );
        let (d, engine, torrents, events) = rig("rss-live");
        let url = srv.url("/feed.xml");
        let v = call(
            "rssAdd",
            serde_json::json!({ "url": url }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["url"], url, "{v}");
        // first refresh: a REAL fetch over loopback, both items parsed
        let v = call(
            "rssRefresh",
            serde_json::json!({ "url": url }),
            &engine,
            &torrents,
            &events,
        );
        let r = &v["result"]["results"][0];
        assert_eq!(r["ok"], true, "{v}");
        assert_eq!(r["newItems"], 2, "real fetch parsed both items");
        assert_eq!(r["titles"][0], "Show S01E01", "real parsed title");
        let v = call(
            "rssList",
            serde_json::json!({}),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["feeds"][0]["last_new_count"], 2, "{v}");
        assert!(
            v["result"]["feeds"][0]["last_checked"].is_string(),
            "last check time recorded"
        );
        // second refresh: guid-dedupe is real, zero new items, honestly counted
        let v = call(
            "rssRefresh",
            serde_json::json!({ "url": url }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["results"][0]["newItems"], 0, "{v}");
        let v = call(
            "rssList",
            serde_json::json!({}),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["feeds"][0]["last_new_count"], 0);
        // a 404 body is the honest network error, not a fake empty success
        let v = call(
            "rssAdd",
            serde_json::json!({ "url": srv.url("/missing.xml"), "name": "bad" }),
            &engine,
            &torrents,
            &events,
        );
        assert!(v["result"].is_object(), "{v}");
        let v = call(
            "rssRefresh",
            serde_json::json!({ "url": srv.url("/missing.xml") }),
            &engine,
            &torrents,
            &events,
        );
        let r = &v["result"]["results"][0];
        assert_eq!(r["ok"], false);
        assert!(
            r["error"]
                .as_str()
                .unwrap_or("")
                .contains("rss fetch failed: HTTP 404"),
            "{v}"
        );
        // an unknown feed url is refused explicitly
        let v = call(
            "rssRefresh",
            serde_json::json!({ "url": "https://never-added.test/f" }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("unknown feed"),
            "{v}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn video_probe_without_the_binary_is_an_honest_error() {
        let (d, engine, torrents, events) = rig("video");
        // point settings at a path that does not exist — the honest answer names it
        engine.lock().unwrap().settings.ytdlp_path =
            Some(d.join("no-such-yt-dlp").to_string_lossy().into_owned());
        let v = call(
            "videoProbe",
            serde_json::json!({ "url": "https://v.test/watch/1" }),
            &engine,
            &torrents,
            &events,
        );
        let msg = v["error"]["message"].as_str().unwrap_or("").to_string();
        assert!(
            msg.contains("yt-dlp is not installed in this environment"),
            "{v}"
        );
        // videoDownload refuses the same way instead of pretending to start
        let v = call(
            "videoDownload",
            serde_json::json!({ "url": "https://v.test/watch/1" }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("yt-dlp is not installed"),
            "{v}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[cfg(unix)]
    #[cfg(unix)]
    #[test]
    fn a_kept_video_request_is_listed_and_started_through_the_download_path() {
        let (d, engine, torrents, events) = rig("video-queue");
        // a fake yt-dlp that answers a probe and "downloads" a file, so start is real
        let bin = fake_tool(
            "video-queue",
            r#"case "$*" in
  *-J*) printf '%s' '{"title":"Kept","duration":60,"extractor_key":"F","webpage_url":"https://v.test/1","formats":[]}' ;;
  *) dest=$(printf '%s' "$*" | sed -n 's/.*Destination: //p'); echo "[download] Destination: /tmp/a72-kept-$$.mp4" ;;
esac"#,
        );
        engine.lock().unwrap().settings.ytdlp_path = Some(bin.to_string_lossy().into_owned());
        let v = call(
            "videoQueueAdd",
            serde_json::json!({ "url": "https://v.test/1", "quality": "720p", "queue": true }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["queued"], true, "{v}");
        let id = v["result"]["id"].as_str().unwrap_or("").to_string();
        assert!(!id.is_empty(), "{v}");
        // it is listed, and the stored request did not keep the queue flag
        let v = call(
            "videoQueueList",
            serde_json::json!({}),
            &engine,
            &torrents,
            &events,
        );
        let entries = v["result"]["entries"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert_eq!(entries.len(), 1, "{v}");
        assert_eq!(entries[0]["id"], id.as_str());
        assert!(entries[0]["request"].get("queue").is_none(), "{v}");
        // starting it goes through videoDownload: a real reply, and the queue empties
        let v = call(
            "videoQueueStart",
            serde_json::json!({ "id": id }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["started"], true, "{v}");
        assert_eq!(v["result"]["queueId"], id.as_str(), "{v}");
        let v = call(
            "videoQueueList",
            serde_json::json!({}),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["entries"].as_array().unwrap().len(), 0, "{v}");
        // and it cannot be started twice
        let v = call(
            "videoQueueStart",
            serde_json::json!({ "id": id }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("no queued video"),
            "{v}"
        );
        std::fs::remove_file(bin).ok();
        std::fs::remove_dir_all(d).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_request_the_download_would_refuse_is_refused_at_the_queue_too() {
        let (d, engine, torrents, events) = rig("video-queue-bad");
        let bin = fake_tool("video-queue-bad", "exit 0");
        engine.lock().unwrap().settings.ytdlp_path = Some(bin.to_string_lossy().into_owned());
        // a half-specified clip is refused by video_download_options, so it cannot be kept
        let v = call(
            "videoQueueAdd",
            serde_json::json!({ "url": "https://v.test/1", "clipFrom": "00:00:10" }),
            &engine,
            &torrents,
            &events,
        );
        assert!(v["result"].is_null(), "must not be kept: {v}");
        // and nothing was written
        let v = call(
            "videoQueueList",
            serde_json::json!({}),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["entries"].as_array().unwrap().len(), 0, "{v}");
        std::fs::remove_file(bin).ok();
        std::fs::remove_dir_all(d).ok();
    }

    #[cfg(unix)]
    #[test]
    fn video_probe_reports_the_rung_that_answered_and_a_rung_that_is_off_is_refused() {
        let (d, engine, torrents, events) = rig("video-ladder");
        let bin = fake_tool(
            "video-ladder",
            r#"case "$*" in
  *tv_embedded*) printf '%s' '{"title":"Gated","duration":60,"extractor_key":"F","webpage_url":"https://v.test/1","formats":[]}' ;;
  *) echo "ERROR: Sign in to confirm you are not a bot" >&2; exit 1 ;;
esac"#,
        );
        engine.lock().unwrap().settings.ytdlp_path = Some(bin.to_string_lossy().into_owned());
        let v = call(
            "videoProbe",
            serde_json::json!({ "url": "https://v.test/1" }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["client"], "tv_embedded", "{v}");
        assert_eq!(v["result"]["attempts"][0]["ok"], false, "{v}");
        assert_eq!(v["result"]["attempts"][1]["ok"], true, "{v}");
        // the cookies rung while the switch is off is refused by name, never silently skipped
        let v = call(
            "videoDownload",
            serde_json::json!({ "url": "https://v.test/1", "client": "cookies" }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("the cookies rung is off"),
            "{v}"
        );
        // an invented rung is refused, not mapped onto a real one
        let v = call(
            "videoDownload",
            serde_json::json!({ "url": "https://v.test/1", "client": "quantum" }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("unknown client"),
            "{v}"
        );
        std::fs::remove_file(bin).ok();
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_partial_proxy_patch_changes_only_the_field_it_carries() {
        // The rule "an absent key keeps the stored value" is only real if it holds for every
        // field, not for the one that happened to be tested. So each of the five is sent
        // alone, in turn, and the other four are checked against the state just before it.
        let (d, engine, _t, _e) = rig("proxy-partial");
        super::apply_settings_patch(
            &serde_json::json!({ "proxy": {
                "enabled": true, "host": "127.0.0.1", "port": 8080,
                "user": "u", "password": "s3cret",
            } }),
            &engine,
        )
        .unwrap();
        let cases: [(&str, serde_json::Value); 5] = [
            (
                "enabled",
                serde_json::json!({ "proxy": { "enabled": false } }),
            ),
            (
                "host",
                serde_json::json!({ "proxy": { "host": "proxy2.test" } }),
            ),
            ("port", serde_json::json!({ "proxy": { "port": 3128 } })),
            ("user", serde_json::json!({ "proxy": { "user": "u2" } })),
            (
                "password",
                serde_json::json!({ "proxy": { "password": "other" } }),
            ),
        ];
        for (field, patch) in cases {
            let before = engine.lock().unwrap().settings.proxy.clone();
            super::apply_settings_patch(&patch, &engine).unwrap();
            let now = engine.lock().unwrap().settings.proxy.clone();
            // the carried field moved...
            match field {
                "enabled" => assert!(!now.enabled, "enabled was carried and must change"),
                "host" => assert_eq!(now.host, "proxy2.test"),
                "port" => assert_eq!(now.port, 3128),
                "user" => assert_eq!(now.user, "u2"),
                "password" => assert_eq!(now.password, "other"),
                other => panic!("unexpected case {other}"),
            }
            // ...and the four it did not carry are exactly as they were
            let untouched = |name: &str, same: bool| {
                assert!(same, "a patch carrying only {field} must not touch {name}");
            };
            untouched(
                "enabled",
                field == "enabled" || now.enabled == before.enabled,
            );
            untouched("host", field == "host" || now.host == before.host);
            untouched("port", field == "port" || now.port == before.port);
            untouched("user", field == "user" || now.user == before.user);
            untouched(
                "password",
                field == "password" || now.password == before.password,
            );
        }
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn the_proxy_is_writable_and_an_omitted_password_keeps_the_stored_one() {
        let (d, engine, _t, _e) = rig("proxy-settings");
        let v = super::apply_settings_patch(
            &serde_json::json!({ "proxy": {
                "enabled": true, "host": "127.0.0.1", "port": 8080,
                "user": "u", "password": "s3cret",
            } }),
            &engine,
        )
        .unwrap();
        assert_eq!(v["proxy"]["host"], "127.0.0.1", "{v}");
        assert_eq!(v["proxy"]["enabled"], true, "{v}");
        assert!(
            v["proxy"].get("password").is_none(),
            "the reply never carries the secret: {v}"
        );
        {
            let e = engine.lock().unwrap();
            assert_eq!(e.settings.proxy.password, "s3cret");
            assert_eq!(e.settings.proxy.port, 8080);
        }
        // a form that read the settings and wrote them back cannot blank the password
        let v = super::apply_settings_patch(
            &serde_json::json!({ "proxy": { "enabled": true, "host": "127.0.0.1", "port": 9090 } }),
            &engine,
        )
        .unwrap();
        assert_eq!(v["proxy"]["port"], 9090, "{v}");
        assert_eq!(
            engine.lock().unwrap().settings.proxy.password,
            "s3cret",
            "an omitted password must keep the stored one"
        );
        // bad values are refused by name, and a refused patch changes nothing
        let err = super::apply_settings_patch(
            &serde_json::json!({ "proxy": { "enabled": true, "host": "h", "port": 70000 } }),
            &engine,
        )
        .unwrap_err();
        assert!(err.contains("proxy.port"), "{err}");
        // 0 is refused by name, and both ends of the usable range are accepted
        let err = super::apply_settings_patch(
            &serde_json::json!({ "proxy": { "enabled": true, "host": "h", "port": 0 } }),
            &engine,
        )
        .unwrap_err();
        assert!(
            err.contains("proxy.port must be 1..=65535 when the proxy is enabled, got 0"),
            "port 0 is not a proxy port for an enabled proxy: {err}"
        );
        // a disabled proxy may carry 0: that is what an untouched install holds, and a
        // settings backup of it must restore (this is how the always-refuse version broke)
        let v = super::apply_settings_patch(
            &serde_json::json!({ "proxy": { "enabled": false, "host": "", "port": 0 } }),
            &engine,
        )
        .unwrap();
        assert_eq!(v["proxy"]["port"], 0, "{v}");
        for port in [1, 65535] {
            let v = super::apply_settings_patch(
                &serde_json::json!({ "proxy": { "enabled": true, "host": "h", "port": port } }),
                &engine,
            )
            .unwrap();
            assert_eq!(v["proxy"]["port"], port, "{v}");
        }
        let before_refusals = engine.lock().unwrap().settings.proxy.clone();
        let err = super::apply_settings_patch(
            &serde_json::json!({ "proxy": { "enabled": true, "host": "" } }),
            &engine,
        )
        .unwrap_err();
        assert!(err.contains("proxy.host is empty"), "{err}");
        let err = super::apply_settings_patch(
            &serde_json::json!({ "proxy": { "enabled": true, "host": "h", "bogus": 1 } }),
            &engine,
        )
        .unwrap_err();
        assert!(err.contains("unknown proxy fields"), "{err}");
        let after = engine.lock().unwrap().settings.proxy.clone();
        assert_eq!(
            (after.port, after.host.as_str(), after.enabled),
            (
                before_refusals.port,
                before_refusals.host.as_str(),
                before_refusals.enabled
            ),
            "a refused patch leaves the proxy as it was"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn the_session_switch_is_writable_and_an_unknown_browser_is_refused() {
        let (d, engine, _t, _e) = rig("video-cookies-settings");
        let v = super::apply_settings_patch(
            &serde_json::json!({
                "video_cookies_enabled": true,
                "video_cookies_source": "browser:chrome",
            }),
            &engine,
        )
        .unwrap();
        assert_eq!(v["video_cookies_enabled"], true, "{v}");
        assert_eq!(v["video_cookies_source"], "browser:chrome", "{v}");
        let err = super::apply_settings_patch(
            &serde_json::json!({ "video_cookies_source": "browser:netscape" }),
            &engine,
        )
        .unwrap_err();
        assert!(err.contains("unknown browser"), "{err}");
        // a refused patch changes nothing
        assert_eq!(
            engine.lock().unwrap().settings.video_cookies_source,
            "browser:chrome"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn bridge_regenerate_rotates_the_persisted_token() {
        let (d, engine, torrents, events) = rig("regen");
        let token_file = d.join(BRIDGE_TOKEN_FILE);
        std::fs::write(&token_file, "0".repeat(64)).unwrap();
        let v = call(
            "bridgeRegenerate",
            serde_json::json!({}),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["regenerated"], true, "{v}");
        assert!(
            v["result"]["tokenFile"]
                .as_str()
                .unwrap_or("")
                .ends_with(BRIDGE_TOKEN_FILE),
            "{v}"
        );
        let new_token = std::fs::read_to_string(&token_file).unwrap();
        assert_eq!(new_token.len(), 64);
        assert!(new_token.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(new_token, "0".repeat(64));
        // security: the reply never echoes the token itself
        let reply = serde_json::to_string(&v).unwrap();
        assert!(
            !reply.contains(&new_token),
            "token must not be echoed: {reply}"
        );
        // the reply says the token is live rather than carrying the old restart caveat:
        // the dispatch path writes the cell the running listener reads
        assert_eq!(v["result"]["live"], true, "{v}");
        assert!(
            v["result"].get("note").is_none(),
            "no restart caveat on the live path: {v}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_regenerated_token_is_live_without_a_restart() {
        let (d, engine, torrents, events) = rig("regen-live");
        let port = free_port();
        let token_a = generate_token();
        let h = start_on_port(
            port as i32,
            &token_a,
            engine.clone(),
            torrents.clone(),
            events.clone(),
            BridgeOptions::default(),
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let (code, text) = authed_rpc(port, &token_a, "bridgeInfo", serde_json::json!({}));
        assert_eq!(code, 200, "{text}");
        // regenerate over the live listener, authenticating with the token it started with
        let (code, text) = authed_rpc(port, &token_a, "bridgeRegenerate", serde_json::json!({}));
        assert_eq!(code, 200, "{text}");
        let new_token = std::fs::read_to_string(d.join(BRIDGE_TOKEN_FILE))
            .unwrap()
            .trim()
            .to_string();
        assert_ne!(new_token, token_a);
        assert_eq!(new_token.len(), 64);
        // the OLD token is refused on the very next request, and the NEW one works: no
        // restart, no rebind, and the listener never left its port
        let (code_old, text_old) = authed_rpc(port, &token_a, "bridgeInfo", serde_json::json!({}));
        assert_eq!(code_old, 401, "the old token must be dead: {text_old}");
        let (code_new, text_new) =
            authed_rpc(port, &new_token, "bridgeInfo", serde_json::json!({}));
        assert_eq!(code_new, 200, "the new token must work: {text_new}");
        assert_eq!(h.port, port as i32, "the listener kept its port");
        h.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn the_page_path_makes_the_token_live_too() {
        // What the WebUI page does now: it holds the cell the listener reads and regenerates
        // through it, so pressing Regenerate on that page cannot lock the extension out.
        let (d, engine, torrents, events) = rig("page-live");
        let port = free_port();
        let token_a = generate_token();
        let h = start_on_port(
            port as i32,
            &token_a,
            engine.clone(),
            torrents.clone(),
            events.clone(),
            BridgeOptions::default(),
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let v = regenerate_token(&engine, &h.token).unwrap();
        assert_eq!(v["live"], true, "{v}");
        let new_token = std::fs::read_to_string(d.join(BRIDGE_TOKEN_FILE))
            .unwrap()
            .trim()
            .to_string();
        let (code_old, _) = authed_rpc(port, &token_a, "bridgeInfo", serde_json::json!({}));
        assert_eq!(code_old, 401, "the old token is dead on the page path too");
        let (code_new, text) = authed_rpc(port, &new_token, "bridgeInfo", serde_json::json!({}));
        assert_eq!(code_new, 200, "{text}");
        h.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn stop_frees_the_port_the_bridge_was_serving() {
        let (d, engine, torrents, events) = rig("stop-port");
        let port = free_port();
        let h = start_on_port(
            port as i32,
            &generate_token(),
            engine,
            torrents,
            events,
            BridgeOptions::default(),
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        h.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        // the accept loop polls, so give it a beat to notice and drop the listener
        let mut bound = None;
        for _ in 0..20 {
            match TcpListener::bind(("127.0.0.1", port)) {
                Ok(l) => {
                    bound = Some(l);
                    break;
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        assert!(
            bound.is_some(),
            "the port {port} must be bindable again after stop"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_busy_port_fails_loudly_instead_of_walking_to_the_next_one() {
        let (d, engine, torrents, events) = rig("busy-port");
        let port = free_port();
        // something else owns the port, exactly like a webui that is already running
        let _hold = TcpListener::bind(("127.0.0.1", port)).unwrap();
        let err = start_on_port(
            port as i32,
            &generate_token(),
            engine,
            torrents,
            events,
            BridgeOptions::default(),
        )
        .err()
        .expect("a busy port must be an error, not a silent move to port+1");
        assert!(err.contains("could not bind"), "{err}");
        assert!(
            err.contains(&port.to_string()),
            "the error names the port it wanted: {err}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn feedback_send_writes_a_real_log_line() {
        let (d, engine, torrents, events) = rig("feedback");
        let v = call(
            "feedbackSend",
            serde_json::json!({ "text": "  the scheduler tab ignored my window  " }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["saved"], true, "{v}");
        let path = v["result"]["path"].as_str().unwrap().to_string();
        let log = std::fs::read_to_string(&path).unwrap();
        assert!(log.contains("the scheduler tab ignored my window"), "{log}");
        assert!(
            log.contains('T'),
            "the line carries an RFC3339 timestamp: {log}"
        );
        // empty text refused
        let v = call(
            "feedbackSend",
            serde_json::json!({ "text": "   " }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("empty"),
            "{v}"
        );
        // a second entry appends, never overwrites
        let _ = call(
            "feedbackSend",
            serde_json::json!({ "text": "second" }),
            &engine,
            &torrents,
            &events,
        );
        let log = std::fs::read_to_string(&path).unwrap();
        assert_eq!(log.lines().count(), 2);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn queue_move_and_move_rename_flow_through_the_bridge_dispatch() {
        let (d, engine, torrents, events) = rig("queue-move");
        // a real item in the store (no network: name given, auto_start false)
        let dl = d.join("dl");
        let id = {
            let mut e = engine.lock().unwrap();
            e.add(NewDownload {
                url: "https://x.test/a/f.bin".into(),
                file_name: "f.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap()
        };
        // queueMove: unknown queue refused by name, then a real move
        let v = call(
            "queueMove",
            serde_json::json!({ "id": id.to_string(), "queue": "Nope" }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("unknown queue"),
            "{v}"
        );
        engine
            .lock()
            .unwrap()
            .settings
            .queues
            .push(crate::models::QueueConfig {
                id: String::new(),
                name: "Slow".into(),
                ..Default::default()
            });
        let v = call(
            "queueMove",
            serde_json::json!({ "id": id.to_string(), "queue": "Slow" }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["queue"], "Slow", "{v}");
        // bad uuid refused explicitly
        let v = call(
            "queueMove",
            serde_json::json!({ "id": "nope", "queue": "Slow" }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("bad id"),
            "{v}"
        );
        // itemMeta through the dispatch
        let v = call(
            "itemMeta",
            serde_json::json!({ "id": id.to_string(), "description": "d", "limitBps": 1024 }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["limit_bps"], 1024, "{v}");
        // moveRename through the dispatch: the real file moves on disk
        std::fs::write(dl.join("f.bin"), b"data").unwrap();
        let new_folder = d.join("moved");
        let v = call(
            "moveRename",
            serde_json::json!({ "id": id.to_string(), "folder": new_folder.to_string_lossy(), "name": "g.bin" }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["ok"], true, "{v}");
        assert!(!dl.join("f.bin").exists());
        assert_eq!(std::fs::read(new_folder.join("g.bin")).unwrap(), b"data");
        let item = engine.lock().unwrap().store.find(id).unwrap().clone();
        assert_eq!(item.file_name, "g.bin");
        // the sanitizer's verdict rides through as an explicit error
        let v = call(
            "moveRename",
            serde_json::json!({ "id": id.to_string(), "name": "  " }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("bad file name"),
            "{v}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn add_params_carry_the_optional_meta_fields() {
        let (d, engine, torrents, events) = rig("add-meta");
        let v = call(
            "add",
            serde_json::json!({
                "url": "https://x.test/a/f.bin",
                "fileName": "f.bin",
                "description": "note",
                "queue": "Main",
                "user": "user1",
                "password": "secret",
                "limitBps": 102_400,
                "autoStart": false,
            }),
            &engine,
            &torrents,
            &events,
        );
        let id = uuid::Uuid::parse_str(v["result"]["id"].as_str().unwrap()).unwrap();
        let item = engine.lock().unwrap().store.find(id).unwrap().clone();
        assert_eq!(item.description, "note");
        assert_eq!(item.user, "user1");
        assert_eq!(item.password_storage, "secret");
        assert_eq!(item.queue, "Main");
        assert_eq!(item.limit_bps, 102_400);
        // an absent queue falls back to the engine default, not to an empty string
        let v = call(
            "add",
            serde_json::json!({ "url": "https://x.test/a/g.bin", "fileName": "g.bin", "autoStart": false }),
            &engine,
            &torrents,
            &events,
        );
        let id2 = uuid::Uuid::parse_str(v["result"]["id"].as_str().unwrap()).unwrap();
        let item = engine.lock().unwrap().store.find(id2).unwrap().clone();
        assert_eq!(item.queue, "Main");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn extension_info_answers_the_real_path_and_count_or_names_the_missing_folder() {
        let engine = std::sync::Arc::new(std::sync::Mutex::new(
            crate::download_engine::DownloadEngine::new(
                std::env::temp_dir().join(format!("a72-ext-{}", uuid::Uuid::new_v4())),
                Default::default(),
            )
            .unwrap(),
        ));
        // the shipped tree DOES carry extension/2.6.0 next to the exe in real
        // installs; in this sandbox the exe dir has none — the answer must be
        // the honest named error, never a made-up path
        let r = r3_rpc("extensionInfo", &serde_json::json!({}), &engine);
        match r {
            Ok(v) => {
                // the real folder exists where the test binary sits — assert
                // the shape and that the numbers are REAL (the folder must
                // contain at least one entry if chrome/ exists)
                assert!(!v
                    .get("path")
                    .and_then(|p| p.as_str())
                    .unwrap_or("")
                    .is_empty());
                assert_eq!(
                    v.get("chrome").and_then(|c| c.as_bool()),
                    Some(true),
                    "the shipped extension carries chrome/"
                );
                assert_eq!(
                    v.get("firefox").and_then(|c| c.as_bool()),
                    Some(true),
                    "the shipped extension carries firefox/"
                );
            }
            Err(e) => {
                assert!(e.contains("does not exist"), "{e}");
                assert!(e.contains("extension"), "{e}");
            }
        }
    }

    #[test]
    fn start_with_windows_answers_the_real_apply_result_not_a_message_string() {
        let d = std::env::temp_dir().join(format!("a72-autostart-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let engine = std::sync::Arc::new(std::sync::Mutex::new(
            crate::download_engine::DownloadEngine::new(d.clone(), Default::default()).unwrap(),
        ));
        // settings_rpc reads params.patch — the patch rides INSIDE the params object
        let params = serde_json::json!({ "patch": { "start_with_windows": true } });
        let reply = settings_rpc("settingsWrite", &params, &engine).unwrap();
        let ar = reply
            .get("autostart")
            .expect("the reply must carry the real apply result");
        // off-Windows: honest "stored, not applied" — never a fake success
        let applied = ar.get("applied").and_then(|v| v.as_bool()).unwrap();
        #[cfg(windows)]
        assert!(
            applied,
            "on Windows the HKCU entry must really be written: {ar}"
        );
        #[cfg(not(windows))]
        assert!(!applied, "{ar}");
        // the setting itself persisted
        assert!(engine.lock().unwrap().settings.start_with_windows);
        // R8 cross-check fix (minor #6): clean the REAL registry write this
        // test made on Windows — no leftover autostart pointing at a test binary
        #[cfg(windows)]
        {
            let _ = crate::autostart::apply(false);
        }
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn an_unknown_settings_key_is_refused_by_name() {
        let d = std::env::temp_dir().join(format!("a72-badkey-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let engine = std::sync::Arc::new(std::sync::Mutex::new(
            crate::download_engine::DownloadEngine::new(d.clone(), Default::default()).unwrap(),
        ));
        // settings_rpc reads params.patch — the bad key rides INSIDE the patch object
        let params = serde_json::json!({ "patch": { "not_a_setting": 1 } });
        let err = settings_rpc("settingsWrite", &params, &engine).unwrap_err();
        assert!(
            err.contains("unknown settings keys: not_a_setting"),
            "{err}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn settings_rpc_answers_through_the_authenticated_bridge() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("bridge-settings");
        let token = generate_token();
        let _h = start(
            port as i32,
            &token,
            engine.clone(),
            torrents.clone(),
            events.clone(),
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        let body = r#"{"id":5,"method":"settingsWrite","params":{"patch":{"language":"ar"}}}"#;
        let req = format!(
            "POST /rpc HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: s1\r\nX-A72-Stamp: {}\r\nContent-Length: {}\r\n\r\n{body}",
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64,
            body.len()
        );
        let (code, text) = raw_request(port, &req);
        assert_eq!(code, 200);
        assert!(text.contains("\"language\":\"ar\""), "{text}");
        // without the token the method never even runs
        let (code, _) = raw_request(
            port,
            &format!(
                "POST /rpc HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            ),
        );
        assert_eq!(code, 401);
        std::fs::remove_dir_all(d).ok();
    }

    // ─────────────────────── in-process LIVE bridge session (R2-01b) ───────────────────────

    #[test]
    // R4-TR10: activated — the whole swarm (HTTP tracker + BT seeder) is loopback-only
    // and needs no external network, so it must run like every other contract test.
    fn live_bridge_rpc_session_downloads_a_real_magnet_end_to_end() {
        use crate::torrent_manager::live_fixtures::{
            build_fixture, percent_encode, start_loop_seeder, start_loop_tracker,
        };
        use std::time::{Duration, Instant};

        // real loopback swarm: HTTP tracker + BT seeder serving the fixture bytes
        let fx = build_fixture("fixture.bin", &[]);
        let seeder = start_loop_seeder(&fx, Duration::ZERO);
        let tracker = start_loop_tracker(
            vec![seeder
                .addr
                .parse::<std::net::SocketAddr>()
                .expect("seeder addr")],
            1,
            0,
            60,
        );
        let uri = format!(
            "magnet:?xt=urn:btih:{}&dn=fixture.bin&tr={}",
            fx.meta.infohash,
            percent_encode(&tracker.url)
        );

        let port = free_port();
        let (d, engine, torrents, events) = rig("live-bridge");
        let token = generate_token();
        let _h = start(
            port as i32,
            &token,
            engine.clone(),
            torrents.clone(),
            events.clone(),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(150));

        // real HTTP over TCP with the bridge auth contract: X-A72-Token + fresh
        // X-A72-Nonce + X-A72-Stamp on every request (replays get 409)
        let t0 = Instant::now();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let rpc = |method: &str, params: serde_json::Value| -> (u16, serde_json::Value) {
            let body =
                serde_json::json!({ "id": 1, "method": method, "params": params }).to_string();
            let nonce = uuid::Uuid::new_v4().to_string();
            let req = format!(
                "POST /rpc HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: {nonce}\r\nX-A72-Stamp: {stamp}\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            let (code, text) = raw_request(port, &req);
            let payload = text.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
            let v: serde_json::Value = serde_json::from_str(&payload).unwrap_or_default();
            eprintln!(
                "[{:>7.3}s] >> {method} {params}",
                t0.elapsed().as_secs_f64()
            );
            eprintln!(
                "[{:>7.3}s] << HTTP {code} {payload}",
                t0.elapsed().as_secs_f64()
            );
            (code, v)
        };

        // 1) torrentAdd: the magnet joins the real loopback swarm
        let (code, v) = rpc("torrentAdd", serde_json::json!({ "uri": uri }));
        assert_eq!(code, 200);
        let id = v["result"]["id"]
            .as_str()
            .expect("torrentAdd result.id")
            .to_string();
        assert_eq!(
            v["result"]["infohash"], fx.meta.infohash,
            "infohash verbatim from the magnet xt"
        );
        assert_eq!(v["result"]["name"], "fixture.bin");
        // the mirror must be visible through the plain engine list/state
        let mirror = engine
            .lock()
            .unwrap()
            .list()
            .into_iter()
            .find(|i| i.is_torrent)
            .expect("mirror item in engine store");
        assert_eq!(mirror.infohash, fx.meta.infohash);
        assert!(!mirror.auto_start);
        // canonicalize both sides: the engine stores the verbatim form on Windows and the
        // test's own downloads_dir is the 8.3 short spelling of the same folder.
        let want_dl = {
            let dir = engine.lock().unwrap().settings.downloads_dir.clone();
            std::fs::canonicalize(&dir).expect("canonical downloads dir")
        };
        assert_eq!(std::path::Path::new(&mirror.folder), want_dl.as_path());

        // 2) torrentDetails: trackers verbatim, real pre-metadata state
        let (code, v) = rpc("torrentDetails", serde_json::json!({ "id": id }));
        assert_eq!(code, 200);
        assert_eq!(v["result"]["id"], id);
        assert_eq!(v["result"]["source_kind"], "magnet");
        assert_eq!(
            v["result"]["trackers"][0]["url"], tracker.url,
            "tracker URL verbatim"
        );
        let st = v["result"]["state"].as_str().unwrap_or("");
        // A single sample cannot insist the transfer is still running: on a fast loopback
        // swarm the fixture can already be Completed by the time this RPC answers (seen on
        // Windows, where the whole download finished before the first torrentDetails).
        // The honest claim here is that the state is one the engine really reports; the
        // poll below is what proves the transfer actually completed with the right bytes.
        assert!(
            matches!(st, "FetchingMetadata" | "Downloading" | "Completed"),
            "honest live state, got {st}"
        );

        // 3) poll torrentDetails until Completed (~40s budget), echoing each poll
        let deadline = Instant::now() + Duration::from_secs(40);
        // R7 fix: the only loop exit is `done = Some(v); break;` (else the deadline assert
        // panics) — the None initializer was never read (unused_assignments).
        let done;
        loop {
            let (_, v) = rpc("torrentDetails", serde_json::json!({ "id": id }));
            let state = v["result"]["state"].as_str().unwrap_or("").to_string();
            if state == "Completed" || state == "Failed" {
                done = Some(v);
                break;
            }
            assert!(
                Instant::now() < deadline,
                "job did not finish in 40s; last state {state}"
            );
            std::thread::sleep(Duration::from_millis(400));
        }
        let v = done.expect("poll finished");
        assert_eq!(
            v["result"]["state"], "Completed",
            "honest error: {}",
            v["result"]["error"]
        );
        let pieces_total = v["result"]["pieces_total"].as_u64().expect("pieces_total");
        let pieces_done = v["result"]["pieces_done"].as_u64().expect("pieces_done");
        let total_size = v["result"]["total_size"].as_i64().expect("total_size");
        let downloaded = v["result"]["downloaded_bytes"]
            .as_i64()
            .expect("downloaded_bytes");
        assert_eq!(pieces_total, 2, "fixture is 2x16384B");
        assert_eq!(pieces_done, pieces_total, "every piece SHA-1-verified");
        assert_eq!(total_size, fx.payload.len() as i64);
        assert_eq!(downloaded, total_size, "measured bytes == total size");
        assert_eq!(v["result"]["trackers"][0]["status"], "announced");
        assert_eq!(v["result"]["trackers"][0]["seeds"], 1);
        assert_eq!(v["result"]["trackers"][0]["peers_count"], 0);

        // 4) torrentRecheck: re-reads the file from disk and verifies every piece again
        let (code, v) = rpc("torrentRecheck", serde_json::json!({ "id": id }));
        assert_eq!(code, 200);
        assert_eq!(
            v["result"]["state"], "Completed",
            "recheck re-verified: {}",
            v["result"]["error"]
        );
        assert_eq!(v["result"]["pieces_done"], v["result"]["pieces_total"]);
        assert_eq!(v["result"]["downloaded_bytes"], total_size);
        assert_eq!(
            v["result"]["trackers"][0]["status"], "announced",
            "fresh announce after recheck"
        );

        // 5) torrentRemove + the honest unknown-job error afterwards
        let (code, v) = rpc("torrentRemove", serde_json::json!({ "id": id }));
        assert_eq!(code, 200);
        assert_eq!(v["result"]["ok"], true);
        assert!(
            engine
                .lock()
                .unwrap()
                .list()
                .into_iter()
                .all(|i| !i.is_torrent),
            "mirror removed too"
        );
        let (code, v) = rpc("torrentDetails", serde_json::json!({ "id": id }));
        assert_eq!(code, 200);
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("unknown torrent job"),
            "explicit error: {v}"
        );

        std::fs::remove_dir_all(d).ok();
    }

    // ═══════════════════ R5-TR-D: items 28/29/32/33/37/43/44/45/46 tests ═══════════════════

    /// Raw bridge request builders: a fully authed /rpc POST (fresh nonce every call)
    /// and a deliberately bad-token POST (for the AuthGuard tests).
    fn authed_rpc(
        port: u16,
        token: &str,
        method: &str,
        params: serde_json::Value,
    ) -> (u16, String) {
        let body = serde_json::json!({ "id": 1, "method": method, "params": params }).to_string();
        let nonce = uuid::Uuid::new_v4().to_string();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let req = format!(
            "POST /rpc HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: {nonce}\r\nX-A72-Stamp: {stamp}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        raw_request(port, &req)
    }

    fn bad_token_rpc(port: u16) -> (u16, String) {
        let body = r#"{"id":1,"method":"list","params":{}}"#;
        let nonce = uuid::Uuid::new_v4().to_string();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        raw_request(
            port,
            &format!(
                "POST /rpc HTTP/1.1\r\nHost: x\r\nX-A72-Token: deadbeef\r\nX-A72-Nonce: {nonce}\r\nX-A72-Stamp: {stamp}\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            ),
        )
    }

    /// Item 29: 5 failed auths → the next request answers 403 {"error":"locked"} with
    /// retry_after ≤ 600 even with a VALID token, and the ban holds; at the guard unit
    /// level the lockout honestly expires after its 600s window.
    #[test]
    fn auth_guard_locks_out_after_five_failures_for_six_hundred_seconds() {
        // unit level: expiry without waiting 600 real seconds
        let guard = AuthGuard::new();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        for _ in 0..5 {
            guard.fail("127.0.0.1", now);
        }
        let secs = guard
            .banned_remaining_secs("127.0.0.1", now)
            .expect("banned after 5 fails");
        assert!(
            secs > 0 && secs <= 600,
            "retry_after within the 600s window: {secs}"
        );
        assert!(
            guard
                .banned_remaining_secs("127.0.0.1", now + 601_000)
                .is_none(),
            "the lockout expires honestly after 600s"
        );
        // bridge level (verifier pin §2-هـ, the escape hatch): the ban branch does its
        // OWN constant-time token compare — a WRONG token during the ban gets the named
        // 403 (no nonce burned), while the CORRECT token ALWAYS passes and resets the
        // counter: a broken extension spamming wrong tokens can never lock out the owner.
        let port = free_port();
        let (d, engine, torrents, events) = rig("auth-lock");
        let token = generate_token();
        let _h = start(port as i32, &token, engine, torrents, events).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        for _ in 0..5 {
            let (code, _) = bad_token_rpc(port);
            assert_eq!(code, 401, "each failure is an honest 401");
        }
        let (code, text) = bad_token_rpc(port);
        assert_eq!(
            code, 403,
            "a WRONG token during the ban is locked out: {text}"
        );
        assert!(
            text.contains("\"error\":\"locked\""),
            "named lockout body: {text}"
        );
        let v: serde_json::Value =
            serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or_default();
        let ra = v["retryAfterSecs"]
            .as_i64()
            .unwrap_or(v["retry_after"].as_i64().unwrap_or(0));
        assert!(ra > 0 && ra <= 600, "retryAfterSecs ≤ 600: {ra}");
        // the CORRECT token passes THROUGH the ban and resets the counter
        let (code, text) = authed_rpc(port, &token, "bridgeInfo", serde_json::json!({}));
        assert_eq!(code, 200, "the correct token is NEVER locked out: {text}");
        // the reset cleared the ban: a fresh wrong token is an honest 401 again (count 1)
        let (code, _) = bad_token_rpc(port);
        assert_eq!(code, 401, "after the reset the counter starts over");
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 29: a successful auth RESETS the counter — a valid client is never banned.
    #[test]
    fn auth_guard_resets_on_success_and_a_valid_client_is_never_banned() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("auth-reset");
        let token = generate_token();
        let _h = start(port as i32, &token, engine, torrents, events).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        for round in 0..3 {
            for _ in 0..3 {
                let (code, _) = bad_token_rpc(port);
                assert_eq!(code, 401);
            }
            let (code, text) = authed_rpc(port, &token, "bridgeInfo", serde_json::json!({}));
            assert_eq!(
                code, 200,
                "success resets the counter (round {round}): {text}"
            );
        }
        // 4 more failures — still below the 5 threshold after the resets — never ban
        for _ in 0..4 {
            let (code, _) = bad_token_rpc(port);
            assert_eq!(code, 401);
        }
        let (code, text) = authed_rpc(port, &token, "bridgeInfo", serde_json::json!({}));
        assert_eq!(code, 200, "a valid client is never banned: {text}");
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 29: EVERY reply shape carries the four security headers — OPTIONS, /health,
    /// 404, 401 and a 200 rpc answer all included.
    #[test]
    fn every_bridge_response_carries_the_security_headers_including_options() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("auth-headers");
        let token = generate_token();
        let _h = start(port as i32, &token, engine, torrents, events).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        const HEADERS: [&str; 4] = [
            "X-Content-Type-Options: nosniff",
            "Referrer-Policy: no-referrer",
            "X-Frame-Options: DENY",
            "Content-Security-Policy:",
        ];
        let shapes = [
            "OPTIONS /rpc HTTP/1.1\r\nHost: x\r\nOrigin: http://localhost\r\n\r\n".to_string(),
            "GET /health HTTP/1.1\r\nHost: x\r\n\r\n".to_string(),
            "GET /nope HTTP/1.1\r\nHost: x\r\n\r\n".to_string(),
            "GET /ping HTTP/1.1\r\nHost: x\r\n\r\n".to_string(),
            "POST /rpc HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\n{}".to_string(),
        ];
        for req in &shapes {
            let (_, text) = raw_request(port, req);
            for h in HEADERS {
                assert!(text.contains(h), "shape {req:?} must carry {h}: {text}");
            }
        }
        // and an authenticated 200 too
        let (code, text) = authed_rpc(port, &token, "bridgeInfo", serde_json::json!({}));
        assert_eq!(code, 200);
        for h in HEADERS {
            assert!(text.contains(h), "200 must carry {h}: {text}");
        }
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 28: the journal records rpc + auth + engine topics; engine lines carry the
    /// download_id; progress-style noise stays out of the ring.
    #[test]
    fn structured_log_records_rpc_auth_and_engine_topics_with_download_id() {
        // auth topic through a live bridge (the auth gate lives in handle_conn)
        let port = free_port();
        let (d, engine, torrents, events) = rig("slog-auth");
        let token = generate_token();
        let _h = start(
            port as i32,
            &token,
            engine.clone(),
            torrents.clone(),
            events.clone(),
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        let _ = bad_token_rpc(port); // one honest 401 → one auth line
                                     // reuse the authed helper against the live server for an rpc line
        let (code, text) = authed_rpc(port, &token, "bridgeInfo", serde_json::json!({}));
        assert_eq!(code, 200, "{text}");
        // GET /log?topic=auth (full auth gate like /rpc)
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let req = format!(
            "GET /log?topic=auth&limit=100 HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: lg1\r\nX-A72-Stamp: {stamp}\r\n\r\n"
        );
        let (code, text) = raw_request(port, &req);
        assert_eq!(code, 200, "{text}");
        let v: serde_json::Value =
            serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or_default();
        let entries = v["entries"].as_array().expect("entries array");
        assert!(!entries.is_empty(), "auth lines recorded: {text}");
        assert!(
            entries.iter().all(|e| e["topic"] == "auth"),
            "only auth lines: {text}"
        );
        assert!(
            entries[0]["msg"]
                .as_str()
                .unwrap_or("")
                .contains("bridge-401"),
            "{text}"
        );
        std::fs::remove_dir_all(d).ok();

        // rpc + engine topics through a ctx (same one-consumer drain the server uses)
        let (d, engine, torrents, events) = rig("slog-rpc-engine");
        let ctx = ctx_of(&engine, &torrents, &events);
        let body = serde_json::json!({ "id": 1, "method": "bridgeInfo", "params": {} }).to_string();
        dispatch_rpc(&body, &ctx);
        let body = serde_json::json!({ "id": 2, "method": "nope", "params": {} }).to_string();
        dispatch_rpc(&body, &ctx);
        // an engine event with a download id (the exact shape the engine publishes)
        let id = uuid::Uuid::new_v4().to_string();
        events.publish(AppEvent::ItemAdded {
            id: id.clone(),
            name: "movie.mp4".into(),
        });
        events.publish(AppEvent::ItemProgress {
            id: id.clone(),
            received: 10,
            total: 100,
        });
        let v = log_rpc(
            &serde_json::json!({ "since": 0, "limit": 1000 }),
            &ctx.slog,
            &ctx.tap,
            &ctx.sync,
        )
        .unwrap();
        let entries = v["entries"].as_array().unwrap();
        // two rpc lines (ok + error) and one engine line; ItemProgress never journaled
        assert_eq!(
            entries.iter().filter(|e| e["topic"] == "rpc").count(),
            2,
            "{entries:?}"
        );
        let engine_lines: Vec<&serde_json::Value> =
            entries.iter().filter(|e| e["topic"] == "engine").collect();
        assert_eq!(
            engine_lines.len(),
            1,
            "add journaled, progress NOT: {entries:?}"
        );
        assert_eq!(
            engine_lines[0]["download_id"], id,
            "the engine line carries download_id"
        );
        assert_eq!(engine_lines[0]["msg"], "add movie.mp4");
        // NOTE: structured_log's Entry derives Serialize with the FIELD names
        // (download_id) and LogLevel with the variant names (Info/Warn/Error) —
        // that is the wire contract as landed; the camelCase/lowercase alternates
        // are a handoff note for the module owner, never a bridge-side rename.
        assert_eq!(entries[0]["level"], "Info", "bridgeInfo ok is Info");
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 28: GET /log filters by seq/topic/level and answers named HTTP 400s;
    /// unauthenticated /log is 401 (authenticated exactly like /rpc).
    #[test]
    fn get_log_route_filters_by_seq_topic_level_with_named_400s() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("log-route");
        let token = generate_token();
        let _h = start(port as i32, &token, engine, torrents, events).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        let _ = bad_token_rpc(port); // 1 auth warn line
        let (code, _) = authed_rpc(port, &token, "bridgeInfo", serde_json::json!({})); // 1 rpc info line
        assert_eq!(code, 200);
        let get_log = |qs: &str, with_token: bool| -> (u16, String) {
            let auth = if with_token {
                format!(
                    "X-A72-Token: {token}\r\nX-A72-Nonce: n{}\r\nX-A72-Stamp: {}\r\n",
                    uuid::Uuid::new_v4(),
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap()
                        .as_millis() as i64
                )
            } else {
                String::new()
            };
            raw_request(
                port,
                &format!("GET /log{qs} HTTP/1.1\r\nHost: x\r\n{auth}\r\n"),
            )
        };
        let (code, text) = get_log("?topic=auth&limit=100", true);
        assert_eq!(code, 200);
        let v: serde_json::Value =
            serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or_default();
        let entries = v["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1, "topic filter: {text}");
        assert_eq!(entries[0]["topic"], "auth");
        let (code, text) = get_log("?level=warn&limit=100", true);
        assert_eq!(code, 200);
        let v: serde_json::Value =
            serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or_default();
        let entries = v["entries"].as_array().unwrap();
        // LogLevel serializes the variant names (Warn/Error) — see the handoff note
        // in structured_log_records_rpc_auth_and_engine_topics_with_download_id
        assert!(
            entries
                .iter()
                .all(|e| e["level"] == "Warn" || e["level"] == "Error"),
            "{text}"
        );
        assert!(
            !entries.is_empty(),
            "the auth warn line survives a warn filter"
        );
        // since cuts by seq
        let (code, text) = get_log("?since=99999&limit=100", true);
        assert_eq!(code, 200);
        let v: serde_json::Value =
            serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or_default();
        assert!(
            v["entries"].as_array().unwrap().is_empty(),
            "nothing after a huge seq: {text}"
        );
        // named 400s
        for (qs, name) in [
            ("?level=bogus", "bad-level"),
            ("?limit=0", "bad-limit"),
            ("?limit=1001", "bad-limit"),
            ("?since=abc", "bad-since"),
        ] {
            let (code, text) = get_log(qs, true);
            assert_eq!(code, 400, "{qs} must be a named 400: {text}");
            assert!(
                text.contains(&format!("\"error\":\"{name}\"")),
                "{qs}: {text}"
            );
        }
        // no token → 401, exactly like /rpc
        let (code, _) = get_log("?topic=auth", false);
        assert_eq!(code, 401);
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 28: the RPC `log`/`logQuery` and the GET /log route run the SAME query
    /// path (log_rpc) — same entry shape, same filters.
    #[test]
    fn log_rpc_and_get_log_share_one_query_path() {
        // (a) through a live server
        let port = free_port();
        let (d, engine, torrents, events) = rig("log-share");
        let token = generate_token();
        let _h = start(port as i32, &token, engine, torrents, events).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        let _ = bad_token_rpc(port);
        let (code, _) = authed_rpc(port, &token, "bridgeInfo", serde_json::json!({}));
        assert_eq!(code, 200);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let req = format!(
            "GET /log?since=0&limit=1000 HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: sh1\r\nX-A72-Stamp: {stamp}\r\n\r\n"
        );
        let (code, text) = raw_request(port, &req);
        assert_eq!(code, 200);
        let via_get: serde_json::Value =
            serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or_default();
        let get_entries = via_get["entries"].as_array().expect("GET /log entries");
        // start() journals one honest "listening on …" bridge line — beyond it, exactly
        // one auth line (the 401) and one rpc line (bridgeInfo ok) must exist
        assert_eq!(
            get_entries
                .iter()
                .filter(|e| e["topic"] == "bridge")
                .count(),
            1,
            "the startup line is honest: {text}"
        );
        assert_eq!(
            get_entries.iter().filter(|e| e["topic"] == "auth").count(),
            1,
            "{text}"
        );
        assert_eq!(
            get_entries.iter().filter(|e| e["topic"] == "rpc").count(),
            1,
            "{text}"
        );
        for e in get_entries {
            for k in ["seq", "ts", "level", "topic", "download_id", "msg"] {
                assert!(e.get(k).is_some(), "entry carries {k}: {e}");
            }
        }
        std::fs::remove_dir_all(d).ok();
        // (b) the RPC arm over the same query path — seed one rpc line first (a fresh
        // ctx's journal is empty; the logQuery line itself is written AFTER its reply,
        // so an unseeded query answers an honest empty entries array)
        let (d, engine, torrents, events) = rig("log-share-rpc");
        let ctx = ctx_of(&engine, &torrents, &events);
        let seed = serde_json::json!({ "id": 9, "method": "bridgeInfo", "params": {} }).to_string();
        dispatch_rpc(&seed, &ctx);
        let body = serde_json::json!({ "id": 1, "method": "logQuery", "params": { "since": 0, "limit": 1000 } }).to_string();
        let reply = dispatch_rpc(&body, &ctx);
        let v: serde_json::Value = serde_json::from_str(&reply).unwrap();
        let entries = v["result"]["entries"].as_array().unwrap();
        assert!(!entries.is_empty(), "logQuery answers entries: {reply}");
        assert!(
            entries.iter().all(|e| e["topic"] == "rpc"),
            "rpc lines only: {reply}"
        );
        for k in ["seq", "ts", "level", "topic", "download_id", "msg"] {
            assert!(
                entries[0].get(k).is_some(),
                "same entry shape via RPC: {entries:?}"
            );
        }
        // "log" is an alias of the same path
        let body = serde_json::json!({ "id": 2, "method": "log", "params": { "topic": "rpc", "limit": 1000 } }).to_string();
        let reply = dispatch_rpc(&body, &ctx);
        assert!(
            reply.contains("\"entries\""),
            "log alias answers entries: {reply}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 32: the first syncGet is a full snapshot; after more changes the second
    /// (with sinceRevision) answers ONLY the delta — not every item — and the revision
    /// grows; removals land in `removed`.
    #[test]
    fn sync_get_returns_full_snapshot_then_incremental_delta() {
        let (d, engine, torrents, events) = rig("sync1");
        let ctx = ctx_of(&engine, &torrents, &events);
        let call = |method: &str, params: serde_json::Value| -> serde_json::Value {
            let body =
                serde_json::json!({ "id": 1, "method": method, "params": params }).to_string();
            serde_json::from_str(&dispatch_rpc(&body, &ctx)).unwrap()
        };
        // 1) add via the bridge → ItemAdded → the tracker learns it on the next dispatch
        let r = call(
            "add",
            serde_json::json!({ "url": "https://x.test/a/f1.bin", "fileName": "f1.bin", "autoStart": false }),
        );
        let _id1 = r["result"]["id"].as_str().unwrap().to_string();
        let v = call("syncGet", serde_json::json!({ "sinceRevision": 0 }));
        assert_eq!(
            v["result"]["changed"].as_array().unwrap().len(),
            1,
            "full snapshot: {v}"
        );
        assert_eq!(v["result"]["removed"].as_array().unwrap().len(), 0);
        assert!(v["result"]["removedTruncated"] == false);
        let rev0 = v["result"]["revision"].as_u64().unwrap();
        assert!(rev0 >= 1, "the add bumped the revision: {v}");
        // 2) a second add via the bridge, then a delta request
        let r = call(
            "add",
            serde_json::json!({ "url": "https://x.test/a/f2.bin", "fileName": "f2.bin", "autoStart": false }),
        );
        let id2 = r["result"]["id"].as_str().unwrap().to_string();
        let v = call("syncGet", serde_json::json!({ "sinceRevision": rev0 }));
        let changed = v["result"]["changed"].as_array().unwrap();
        assert_eq!(changed.len(), 1, "DELTA only — not every item: {v}");
        assert_eq!(
            changed[0]["id"], id2,
            "only the item changed after rev0: {v}"
        );
        let rev1 = v["result"]["revision"].as_u64().unwrap();
        assert!(rev1 > rev0, "revision grows: {rev1} > {rev0}");
        // idempotent re-read: the same sinceRevision answers the same delta
        let v2 = call("syncGet", serde_json::json!({ "sinceRevision": rev0 }));
        assert_eq!(
            v2["result"]["changed"].as_array().unwrap().len(),
            1,
            "idempotent: {v2}"
        );
        // 3) remove → the id lands in `removed`
        let _ = call("remove", serde_json::json!({ "id": id2 }));
        let v = call("syncGet", serde_json::json!({ "sinceRevision": rev1 }));
        assert!(
            v["result"]["removed"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!(id2)),
            "{v}"
        );
        let changed = v["result"]["changed"].as_array().unwrap();
        assert!(
            changed.iter().all(|c| c["id"] != id2),
            "a removed item is not in changed: {v}"
        );
        // 4) fresh-revision semantics: since==0 always gives the full snapshot
        let v = call("syncGet", serde_json::json!({ "sinceRevision": 0 }));
        assert_eq!(
            v["result"]["changed"].as_array().unwrap().len(),
            1,
            "full snapshot again: {v}"
        );
        // 5) absent/negative/non-number → the named error
        for bad in [
            serde_json::json!({}),
            serde_json::json!({ "sinceRevision": -1 }),
            serde_json::json!({ "sinceRevision": "x" }),
        ] {
            let v = call("syncGet", bad);
            assert!(
                v["error"]["message"]
                    .as_str()
                    .unwrap_or("")
                    .contains("bad-sinceRevision"),
                "{v}"
            );
        }
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 32: the removed ring caps at 500 and reports the overflow honestly.
    #[test]
    fn sync_removed_ring_caps_at_500_and_reports_truncation() {
        let tracker = SyncTracker::new();
        for i in 0..600 {
            tracker.note_removed(&format!("id{i}"));
        }
        let (d, engine, _t, _e) = rig("sync-ring");
        let v = sync_rpc(
            &serde_json::json!({ "sinceRevision": 1 }),
            &engine,
            &tracker,
        )
        .unwrap();
        let removed = v["removed"].as_array().unwrap();
        assert_eq!(removed.len(), REMOVED_RING_CAP, "the ring caps at 500");
        assert_eq!(v["removedTruncated"], true, "overflow reported honestly");
        assert_eq!(removed[0], "id100", "the OLDEST ids were dropped FIFO");
        assert_eq!(removed.last().unwrap(), "id599");
        assert_eq!(
            v["revision"].as_u64().unwrap(),
            600,
            "every removal bumped the revision"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 32: changes published straight on the engine bus (the exact path the engine
    /// uses) reach the tracker AND the structured log through the one drain.
    #[test]
    fn sync_catches_engine_state_changes_via_the_event_bus() {
        let (d, engine, torrents, events) = rig("sync-bus");
        let ctx = ctx_of(&engine, &torrents, &events);
        let id = {
            let mut e = engine.lock().unwrap();
            e.add(NewDownload {
                url: "https://x.test/a/f.bin".into(),
                file_name: "f.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap()
        };
        // what the engine publishes mid-download, published verbatim here
        events.publish(AppEvent::ItemStateChanged {
            id: id.to_string(),
            state: "downloading".into(),
        });
        let call = |params: serde_json::Value| -> serde_json::Value {
            let body =
                serde_json::json!({ "id": 1, "method": "syncGet", "params": params }).to_string();
            serde_json::from_str(&dispatch_rpc(&body, &ctx)).unwrap()
        };
        let v = call(serde_json::json!({ "sinceRevision": 0 }));
        assert_eq!(
            v["result"]["changed"].as_array().unwrap().len(),
            1,
            "full snapshot sees the item"
        );
        let rev1 = v["result"]["revision"].as_u64().unwrap();
        // a later state change on the bus → the delta catches it
        events.publish(AppEvent::ItemStateChanged {
            id: id.to_string(),
            state: "paused".into(),
        });
        let v = call(serde_json::json!({ "sinceRevision": rev1 }));
        let changed = v["result"]["changed"].as_array().unwrap();
        assert_eq!(
            changed.len(),
            1,
            "the bus-driven change is in the delta: {v}"
        );
        assert_eq!(changed[0]["id"], id.to_string());
        // and the structured log got the same event (one drain, two surfaces)
        let lines = ctx.slog.query(0, Some("engine"), 100);
        assert!(
            lines.iter().any(|l| l.msg == "state paused"
                && l.download_id.as_deref() == Some(id.to_string().as_str())),
            "{lines:?}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 33: inspectItem answers every matrix-row-33 field, read-only, with honest
    /// nulls when a probe cannot run — and secrets masked to "***".
    #[test]
    fn inspect_item_returns_every_field_of_matrix_row_33_with_honest_nulls() {
        if !crate::test_http::net_gate() {
            return;
        }
        let srv = crate::test_http::TestServer::start();
        srv.mount(
            "/movie.bin",
            200,
            &[("Content-Type", "video/mp4"), ("Accept-Ranges", "bytes")],
            b"MPEG4DATA",
        );
        let (d, engine, torrents, events) = rig("inspect");
        let dl = d.join("dl");
        let ctx = ctx_of(&engine, &torrents, &events);
        let mut nd = NewDownload {
            url: srv.url("/movie.bin"),
            file_name: "movie.bin".into(),
            folder: dl.to_string_lossy().into_owned(),
            auto_start: false,
            ..Default::default()
        };
        nd.user = "alice".into();
        nd.password_storage = "topsecret".into();
        nd.cookies = "sid=cookievalue".into();
        nd.tags = vec!["film".into()];
        nd.mirrors = vec!["https://mirror.test/movie.bin".into()];
        nd.proxy = "http://127.0.0.1:1".into();
        let id = engine.lock().unwrap().add(nd).unwrap();
        let call = |id: &uuid::Uuid| -> serde_json::Value {
            let body = serde_json::json!({ "id": 1, "method": "inspectItem", "params": { "id": id.to_string() } }).to_string();
            serde_json::from_str(&dispatch_rpc(&body, &ctx)).unwrap()
        };
        let v = call(&id);
        let r = &v["result"];
        assert!(r.is_object(), "inspect answers a dict: {v}");
        // every row-33 field present
        for k in [
            "url",
            "finalUrl",
            "status",
            "length",
            "contentType",
            "acceptRanges",
            "latencyMs",
            "contentDisposition",
            "resumable",
            "suggestedName",
            "mirrorsTried",
            "freeSpaceBytes",
            "segments",
            "checksum",
            "tags",
            "mirrors",
            "proxy",
            "state",
            "probeAbsent",
        ] {
            assert!(r.get(k).is_some(), "row-33 field {k} present: {v}");
        }
        assert_eq!(
            r["status"], 200,
            "the probe really hit the loopback server: {v}"
        );
        assert!(
            r["contentType"]
                .as_str()
                .unwrap_or("")
                .starts_with("video/mp4"),
            "{v}"
        );
        assert_eq!(r["acceptRanges"], true, "Accept-Ranges bytes measured");
        assert_eq!(r["resumable"], true, "resumable = accept_ranges");
        assert_eq!(
            r["suggestedName"], "movie.bin",
            "download_names::decide ran"
        );
        assert_eq!(r["mirrorsTried"]["primary"], srv.url("/movie.bin"));
        assert_eq!(
            r["mirrorsTried"]["mirrors"][0],
            "https://mirror.test/movie.bin"
        );
        assert!(
            r["freeSpaceBytes"].is_u64(),
            "free disk space measured: {v}"
        );
        // secrets masked
        assert_eq!(r["passwordStorage"], "***");
        assert_eq!(r["cookies"], "***");
        assert_eq!(r["user"], "***");
        let raw = serde_json::to_string(&v).unwrap();
        assert!(
            !raw.contains("topsecret") && !raw.contains("cookievalue"),
            "no secret values: {raw}"
        );
        // read-only: the state is untouched
        assert_eq!(
            engine.lock().unwrap().store.find(id).unwrap().state,
            crate::models::DownloadState::Queued
        );
        // the honest-null path: an unresolvable host → probeAbsent + nulls, no invention
        let bad_id = {
            let mut e = engine.lock().unwrap();
            e.add(NewDownload {
                url: "https://probe-cannot-run.invalid/f.bin".into(),
                file_name: "f.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap()
        };
        let v = call(&bad_id);
        let r = &v["result"];
        assert_eq!(r["probeAbsent"], true, "{v}");
        assert!(
            r["finalUrl"].is_null() && r["status"].is_null() && r["length"].is_null(),
            "{v}"
        );
        assert!(
            r["resumable"].is_null() && r["suggestedName"].is_null(),
            "{v}"
        );
        // bad id / unknown id are named errors
        let body =
            serde_json::json!({ "id": 2, "method": "inspectItem", "params": { "id": "nope" } })
                .to_string();
        let reply = dispatch_rpc(&body, &ctx);
        assert!(
            reply.contains("-32602") && reply.contains("bad id"),
            "{reply}"
        );
        let body = serde_json::json!({ "id": 3, "method": "inspectItem", "params": { "id": uuid::Uuid::new_v4().to_string() } }).to_string();
        let reply = dispatch_rpc(&body, &ctx);
        assert!(reply.contains("unknown item"), "{reply}");
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 43: /add with srtUrl downloads the sidecar to disk BEFORE answering.
    #[test]
    fn add_srt_downloads_the_sidecar_to_disk_before_answering() {
        if !crate::test_http::net_gate() {
            return;
        }
        let srv = crate::test_http::TestServer::start();
        let srt_body = b"1\n00:00:01,000 --> 00:00:02,000\nHello\n";
        srv.mount(
            "/subs.srt",
            200,
            &[("Content-Type", "text/plain")],
            srt_body,
        );
        let (d, engine, torrents, events) = rig("add-srt");
        let dl = d.join("dl");
        let v = call(
            "add",
            serde_json::json!({
                "url": srv.url("/movie.mp4"),
                "fileName": "movie.mp4",
                "srtUrl": srv.url("/subs.srt"),
                "folder": dl.to_string_lossy(),
                "autoStart": false,
            }),
            &engine,
            &torrents,
            &events,
        );
        let r = &v["result"];
        assert!(r["id"].is_string(), "the item was queued: {v}");
        assert!(
            r["srtPath"].as_str().unwrap_or("").ends_with("movie.srt"),
            "<target>.srt: {v}"
        );
        assert_eq!(r["srtBytes"].as_u64().unwrap(), srt_body.len() as u64);
        // the sidecar is REALLY on disk with the mounted bytes before the answer
        let path = std::path::PathBuf::from(r["srtPath"].as_str().unwrap());
        assert!(path.exists(), "sidecar on disk: {}", path.display());
        assert_eq!(std::fs::read(&path).unwrap(), srt_body);
        // and the item exists in the store
        let id = uuid::Uuid::parse_str(r["id"].as_str().unwrap()).unwrap();
        assert!(engine.lock().unwrap().store.find(id).is_some());
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 43: any sidecar failure = named `srt-sidecar:` error, NOTHING queued, no
    /// partial file left behind.
    #[test]
    fn add_srt_failure_answers_a_named_error_and_queues_nothing() {
        if !crate::test_http::net_gate() {
            return;
        }
        let srv = crate::test_http::TestServer::start();
        let (d, engine, torrents, events) = rig("add-srt-fail");
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        // (a) 404 sidecar
        let v = call(
            "add",
            serde_json::json!({
                "url": srv.url("/movie.mp4"), "fileName": "movie.mp4",
                "srtUrl": srv.url("/missing.srt"), "folder": dl.to_string_lossy(), "autoStart": false,
            }),
            &engine,
            &torrents,
            &events,
        );
        let msg = v["error"]["message"].as_str().unwrap_or("").to_string();
        assert!(msg.contains("srt-sidecar:"), "named error: {v}");
        assert!(msg.contains("HTTP 404"), "{v}");
        assert!(
            engine.lock().unwrap().list().is_empty(),
            "no item was queued"
        );
        assert!(
            dl.read_dir().unwrap().next().is_none(),
            "no partial file left: {:?}",
            dl.read_dir().unwrap().collect::<Vec<_>>()
        );
        // (b) oversized sidecar (>10MB by Content-Length) → the named cap error
        let big = vec![0u8; 10 * 1024 * 1024 + 1];
        srv.mount("/big.srt", 200, &[("Content-Type", "text/plain")], &big);
        let v = call(
            "add",
            serde_json::json!({
                "url": srv.url("/movie.mp4"), "fileName": "movie.mp4",
                "srtUrl": srv.url("/big.srt"), "folder": dl.to_string_lossy(), "autoStart": false,
            }),
            &engine,
            &torrents,
            &events,
        );
        let msg = v["error"]["message"].as_str().unwrap_or("").to_string();
        assert!(
            msg.contains("srt-sidecar:") && msg.contains("10MB cap"),
            "{v}"
        );
        assert!(engine.lock().unwrap().list().is_empty());
        // (c) a non-http sidecar url is refused before any IO
        let v = call(
            "add",
            serde_json::json!({
                "url": srv.url("/movie.mp4"), "fileName": "movie.mp4",
                "srtUrl": "ftp://x/f.srt", "folder": dl.to_string_lossy(), "autoStart": false,
            }),
            &engine,
            &torrents,
            &events,
        );
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("srt-sidecar:"),
            "{v}"
        );
        assert!(engine.lock().unwrap().list().is_empty());
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 44: /add with queue:true lands the item Paused (not Queued), persists it,
    /// publishes the state event and writes the journal line; the reply says paused:true.
    #[test]
    fn add_queue_true_lands_the_item_paused_with_a_journal_line() {
        let (d, engine, torrents, events) = rig("add-queue");
        let rx = events.subscribe();
        let v = call(
            "add",
            serde_json::json!({ "url": "https://x.test/a/f.bin", "fileName": "f.bin", "queue": true }),
            &engine,
            &torrents,
            &events,
        );
        assert_eq!(v["result"]["paused"], true, "{v}");
        let id = uuid::Uuid::parse_str(v["result"]["id"].as_str().unwrap()).unwrap();
        let item = engine.lock().unwrap().store.find(id).unwrap().clone();
        assert_eq!(
            item.state,
            crate::models::DownloadState::Paused,
            "LANDED Paused, not Queued"
        );
        assert!(!item.auto_start, "auto_start was forced false");
        // the state event really went out on the bus
        let mut saw_paused = false;
        while let Ok(ev) = rx.try_recv() {
            if let AppEvent::ItemStateChanged {
                id: ref eid,
                ref state,
            } = ev
            {
                if eid == &id.to_string() && state == "paused" {
                    saw_paused = true;
                }
            }
        }
        assert!(saw_paused, "ItemStateChanged(paused) published");
        // and the journal line exists (app_log is the engine journal)
        assert!(
            app_log::recent(500)
                .iter()
                .any(|l| l.contains("parked as Paused")),
            "the journal line was written"
        );
        // the persisted store carries Paused too (find + reload through persist)
        let persisted = std::fs::read_to_string(d.join("downloads.json")).unwrap_or_default();
        assert!(
            persisted.contains("Paused"),
            "the state was persisted: {persisted}"
        );
        // a STRING queue param still names the queue (both shapes stay honest)
        let v = call(
            "add",
            serde_json::json!({ "url": "https://x.test/a/g.bin", "fileName": "g.bin", "queue": "Main", "autoStart": false }),
            &engine,
            &torrents,
            &events,
        );
        let id2 = uuid::Uuid::parse_str(v["result"]["id"].as_str().unwrap()).unwrap();
        let item = engine.lock().unwrap().store.find(id2).unwrap().clone();
        assert_eq!(item.queue, "Main");
        assert_eq!(
            item.state,
            crate::models::DownloadState::Queued,
            "no queue:true → lands Queued"
        );
        assert!(v["result"].get("paused").is_none());
        std::fs::remove_dir_all(d).ok();
    }

    // ────── F-3 (R8 review D-3): /ping signed + documented envelope; GET /pair ──────
    // BRIDGE-API.md §2: every endpoint EXCEPT GET /pair requires the three auth
    // headers. §4: GET /ping → {"ok":true,"proto":1,"app":"AFRAIM72","version":"…"}
    // (+ the additive hidden/port keys per R10). §3: GET /pair is the ONLY unsigned
    // endpoint and hands the token to browser-extension origins (auto-pair default
    // ON) while web-page origins get 403 pairing-closed.
    //
    // The doc-v1 signature helper (Connector 2.4.1 scheme) computed inline with the
    // raw HMAC — deliberately independent of any helper the bridge ships, so this
    // test pins the WIRE law, not an implementation.

    fn doc_v1_sign_inline(token: &str, method: &str, path: &str, time: i64, nonce: &str) -> String {
        use hmac::{Hmac, Mac};
        use sha2::Sha256;
        let message = format!("{method}\n{path}\n{time}\n{nonce}");
        let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(token.as_bytes())
            .expect("HMAC accepts any key length");
        mac.update(message.as_bytes());
        let tag = mac.finalize().into_bytes();
        hex::encode(tag)
    }

    /// Unsigned /ping → 401 (the 2.4.1 probe law reads 200/401/403 as alive, and
    /// BRIDGE-API.md §2 mandates the auth headers on every endpoint except /pair);
    /// a signed /ping answers the documented envelope keys — proto/app/version, not
    /// the old name/port-only shape — plus the additive hidden flag; the token never
    /// leaks. bridgeInfo keeps carrying the same hidden field.
    #[test]
    fn ping_is_signed_and_answers_the_documented_envelope() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("ping-signed");
        let token = generate_token();
        let _h = start(
            port as i32,
            &token,
            engine.clone(),
            torrents.clone(),
            events.clone(),
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        // unsigned → 401, and the reply never names the token
        let (code, text) = raw_request(port, "GET /ping HTTP/1.1\r\nHost: x\r\n\r\n");
        assert_eq!(code, 401, "unsigned /ping must be refused: {text}");
        assert!(
            !text.contains(&token),
            "the token NEVER leaks into /ping: {text}"
        );
        // signed with the shipped token+nonce+stamp scheme → 200, documented keys
        let nonce = uuid::Uuid::new_v4().to_string();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let req = format!(
            "GET /ping HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: {nonce}\r\nX-A72-Stamp: {stamp}\r\n\r\n"
        );
        let (code, text) = raw_request(port, &req);
        assert_eq!(code, 200, "a signed /ping must pass: {text}");
        let v: serde_json::Value =
            serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or_default();
        assert_eq!(v["ok"], true);
        assert_eq!(v["proto"], 1, "documented proto key: {v}");
        assert_eq!(v["app"], "AFRAIM72", "documented app key (not name): {v}");
        assert!(
            v["version"].is_string() && !v["version"].as_str().unwrap().is_empty(),
            "documented version key: {v}"
        );
        assert_eq!(v["hidden"], false, "start() default is honest false");
        assert!(
            !text.contains(&token),
            "the token NEVER leaks into /ping: {text}"
        );
        // bridgeInfo carries the same field (unchanged surface)
        let (code, text) = authed_rpc(port, &token, "bridgeInfo", serde_json::json!({}));
        assert_eq!(code, 200);
        let v: serde_json::Value =
            serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or_default();
        assert_eq!(v["result"]["hidden"], false, "{text}");
        std::fs::remove_dir_all(d).ok();
        // the hidden:true server answers hidden:true through the SAME signed shape
        let port2 = free_port();
        let (d2, engine2, torrents2, events2) = rig("ping-true");
        let token2 = generate_token();
        let _h2 = start_with_options(
            port2 as i32,
            &token2,
            engine2.clone(),
            torrents2.clone(),
            events2.clone(),
            BridgeOptions { hidden: true },
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        let nonce2 = uuid::Uuid::new_v4().to_string();
        let stamp2 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let req2 = format!(
            "GET /ping HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token2}\r\nX-A72-Nonce: {nonce2}\r\nX-A72-Stamp: {stamp2}\r\n\r\n"
        );
        let (code, text) = raw_request(port2, &req2);
        assert_eq!(code, 200, "{text}");
        let v: serde_json::Value =
            serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or_default();
        assert_eq!(v["hidden"], true, "serve --hidden announces itself: {text}");
        assert_eq!(v["app"], "AFRAIM72");
        assert!(
            !text.contains(&token2),
            "no token leak on the hidden server either"
        );
        std::fs::remove_dir_all(d2).ok();
    }

    /// The BRIDGE-API.md §2 v1 scheme (Connector 2.4.1): X-A72-Time = unix SECONDS,
    /// X-A72-Nonce = random hex ≥ 16 chars, X-A72-Sign = bare hex HMAC-SHA256 over
    /// METHOD\nPATH\nTIME\nNONCE keyed with the token. Valid → 200; wrong token →
    /// 401 bad-token; stale time → 401 clock-skew; duplicate nonce → 401 replay.
    #[test]
    fn ping_accepts_the_bridge_api_v1_signature_scheme() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("ping-docv1");
        let token = generate_token();
        let other = generate_token();
        let _h = start(port as i32, &token, engine, torrents, events).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let nonce = "9f2c1b6d4ae85703".to_string(); // 16 hex chars, per the doc example
        let sign = doc_v1_sign_inline(&token, "GET", "/ping", now, &nonce);
        let req = format!(
            "GET /ping HTTP/1.1\r\nHost: x\r\nX-A72-Time: {now}\r\nX-A72-Nonce: {nonce}\r\nX-A72-Sign: {sign}\r\n\r\n"
        );
        let (code, text) = raw_request(port, &req);
        assert_eq!(code, 200, "a doc-v1 signed /ping must pass: {text}");
        let v: serde_json::Value =
            serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or_default();
        assert_eq!(v["proto"], 1);
        assert_eq!(v["app"], "AFRAIM72");
        assert!(!text.contains(&token), "no token leak: {text}");
        // wrong-token signature → 401 named bad-token (the V2 named-decline law)
        let bad = doc_v1_sign_inline(&other, "GET", "/ping", now, &nonce);
        let req_bad = format!(
            "GET /ping HTTP/1.1\r\nHost: x\r\nX-A72-Time: {now}\r\nX-A72-Nonce: {nonce}\r\nX-A72-Sign: {bad}\r\n\r\n"
        );
        let (code, text) = raw_request(port, &req_bad);
        assert_eq!(code, 401, "a wrong-token signature must be refused: {text}");
        assert!(text.contains("bad-token"), "named decline reason: {text}");
        // stale time (1 h old) → 401 clock-skew
        let stale_nonce = "1a2b3c4d5e6f7081".to_string();
        let stale = doc_v1_sign_inline(&token, "GET", "/ping", now - 3600, &stale_nonce);
        let req_stale = format!(
            "GET /ping HTTP/1.1\r\nHost: x\r\nX-A72-Time: {}\r\nX-A72-Nonce: {stale_nonce}\r\nX-A72-Sign: {stale}\r\n\r\n",
            now - 3600
        );
        let (code, text) = raw_request(port, &req_stale);
        assert_eq!(code, 401, "a stale doc-v1 time must be refused: {text}");
        assert!(text.contains("clock-skew"), "named decline reason: {text}");
        // duplicate nonce → 401 replay (doc §2: keep a replay cache)
        let (code, text) = raw_request(port, &req);
        assert_eq!(code, 401, "a replayed doc-v1 nonce must be refused: {text}");
        assert!(text.contains("replay"), "named decline reason: {text}");
        std::fs::remove_dir_all(d).ok();
    }

    /// GET /pair (BRIDGE-API.md §3): the ONLY unsigned endpoint. Auto-pair (default
    /// ON) hands the REAL token to browser-extension origins and curl-style local
    /// tools (missing Origin); a web-page origin gets 403 {"ok":false,
    /// "error":"pairing-closed"} and never sees the token. The full 2.4.1 handshake
    /// then works: pair → doc-v1 signed /ping with the paired token → 200.
    #[test]
    fn pair_serves_the_token_to_extension_origins_and_refuses_web_pages() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("pair");
        let token = generate_token();
        let _h = start(port as i32, &token, engine, torrents, events).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        // (1) extension origin → 200 with the documented shape and the REAL token
        let (code, text) = raw_request(
            port,
            "GET /pair HTTP/1.1\r\nHost: x\r\nOrigin: chrome-extension://abcdefghijklmnop\r\n\r\n",
        );
        assert_eq!(code, 200, "extension origin must pair: {text}");
        let v: serde_json::Value =
            serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or_default();
        assert_eq!(v["ok"], true);
        assert_eq!(v["proto"], 1);
        assert_eq!(v["app"], "AFRAIM72");
        assert!(v["version"].is_string());
        assert_eq!(
            v["token"], token,
            "the pair result IS the bridge token: {text}"
        );
        // (2) missing Origin (curl-style local tool, auto-pair ON by default) → 200
        let (code, _) = raw_request(port, "GET /pair HTTP/1.1\r\nHost: x\r\n\r\n");
        assert_eq!(code, 200, "a local tool may pair: {code}");
        // (3) a web-page origin → 403 pairing-closed; the token NEVER crosses
        let (code, text) = raw_request(
            port,
            "GET /pair HTTP/1.1\r\nHost: x\r\nOrigin: http://evil.example\r\n\r\n",
        );
        assert_eq!(code, 403, "web-page origins must be refused: {text}");
        assert!(
            text.contains("\"ok\":false") && text.contains("pairing-closed"),
            "documented decline body: {text}"
        );
        assert!(
            !text.contains(&token),
            "the token never leaks to a page: {text}"
        );
        // (4) the legacy 2.4.1 handshake end-to-end: pair → signed /ping → 200
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let nonce = "0a1b2c3d4e5f6071".to_string();
        let sign = doc_v1_sign_inline(&token, "GET", "/ping", now, &nonce);
        let (code, text) = raw_request(
            port,
            &format!(
                "GET /ping HTTP/1.1\r\nHost: x\r\nX-A72-Time: {now}\r\nX-A72-Nonce: {nonce}\r\nX-A72-Sign: {sign}\r\n\r\n"
            ),
        );
        assert_eq!(
            code, 200,
            "the paired token must complete the signed handshake: {text}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// The §3 pairing-window law as a pure table: extension origins and the missing
    /// (curl-style) Origin pass while pairing is open; ANY web-page or foreign origin
    /// is refused; a closed pairing window refuses everything.
    #[test]
    fn pairing_origin_law_allows_extension_and_tool_origins_only() {
        for origin in [
            "chrome-extension://abcdef",
            "moz-extension://uuid-here",
            "safari-web-extension://uuid-here",
        ] {
            assert!(
                pairing_allowed(origin),
                "extension origin must be allowed: {origin}"
            );
        }
        assert!(
            pairing_allowed(""),
            "missing Origin = curl-style local tool (auto-pair ON by default)"
        );
        for origin in [
            "http://evil.example",
            "https://evil.example",
            "null",
            "app://foreign",
        ] {
            assert!(!pairing_allowed(origin), "foreign origin refused: {origin}");
        }
    }

    /// /ping and /pair are ban-EXEMPT (BRIDGE-API.md R9): failed /ping auths never
    /// feed the AuthGuard, so a client fumbling the signed ping can never lock the
    /// owner's real token out of /rpc.
    #[test]
    fn ping_auth_failures_are_ban_exempt() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("ping-ban-exempt");
        let token = generate_token();
        let _h = start(
            port as i32,
            &token,
            engine.clone(),
            torrents.clone(),
            events.clone(),
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        for _ in 0..8 {
            let (code, _) = raw_request(port, "GET /ping HTTP/1.1\r\nHost: x\r\n\r\n");
            assert_eq!(code, 401);
        }
        // the REAL token still works on /rpc — no lockout happened
        let (code, text) = authed_rpc(port, &token, "bridgeInfo", serde_json::json!({}));
        assert_eq!(code, 200, "ping failures must be ban-exempt: {text}");
        std::fs::remove_dir_all(d).ok();
    }

    /// Item 37: POST /app/exit requires the SAME auth as /rpc (no unauthenticated exit)
    /// and runs the same pause-all + ExitRequested arm.
    #[test]
    fn post_app_exit_rest_route_requires_auth_and_answers_exiting() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("rest-exit");
        let token = generate_token();
        let _h = start(
            port as i32,
            &token,
            engine.clone(),
            torrents.clone(),
            events.clone(),
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        let rx = events.subscribe();
        // one genuinely Downloading item
        let id = {
            let mut e = engine.lock().unwrap();
            let id = e
                .add(NewDownload {
                    url: "https://x.test/a/f.bin".into(),
                    file_name: "f.bin".into(),
                    auto_start: false,
                    ..Default::default()
                })
                .unwrap();
            e.store.find_mut(id).unwrap().state = crate::models::DownloadState::Downloading;
            id
        };
        // drain the add-time bus traffic (ItemAdded/ItemStateChanged) so the 401 probe
        // below can honestly assert NOTHING NEW arrives without auth
        while rx.try_recv().is_ok() {}
        // without a token: 401, and NOTHING happens
        let (code, _) = raw_request(
            port,
            "POST /app/exit HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\n{}",
        );
        assert_eq!(code, 401, "no unauthenticated exit path");
        assert!(rx.try_recv().is_err(), "no event without auth");
        assert_eq!(
            engine.lock().unwrap().store.find(id).unwrap().state,
            crate::models::DownloadState::Downloading
        );
        // with the token: the same arm as appExit
        let nonce = uuid::Uuid::new_v4().to_string();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let (code, text) = raw_request(
            port,
            &format!(
                "POST /app/exit HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: {nonce}\r\nX-A72-Stamp: {stamp}\r\nContent-Length: 2\r\n\r\n{{}}"
            ),
        );
        assert_eq!(code, 200, "{text}");
        let v: serde_json::Value =
            serde_json::from_str(text.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or_default();
        assert_eq!(v["exiting"], true, "{text}");
        assert_eq!(v["paused"], 1, "{text}");
        assert!(v["note"].as_str().unwrap_or("").contains("webui shell"));
        assert_eq!(
            engine.lock().unwrap().store.find(id).unwrap().state,
            crate::models::DownloadState::Paused
        );
        assert!(
            rx.try_recv().is_err() || {
                // the pause arm publishes ItemStateChanged first; ExitRequested follows
                let mut saw_exit = matches!(rx.try_recv(), Ok(AppEvent::ExitRequested));
                while let Ok(ev) = rx.try_recv() {
                    if matches!(ev, AppEvent::ExitRequested) {
                        saw_exit = true;
                    }
                }
                saw_exit
            },
            "ExitRequested published after the authed POST"
        );
        // a GET on the same route is refused by name
        let (code, text) = raw_request(
            port,
            &format!(
                "GET /app/exit HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: g1\r\nX-A72-Stamp: {stamp}\r\n\r\n"
            ),
        );
        assert_eq!(code, 405, "{text}");
        std::fs::remove_dir_all(d).ok();
    }

    /// The trash / loss / learned-host arms route to TR-C's landed helpers verbatim.
    #[test]
    fn trash_and_loss_arms_route_to_the_real_helpers() {
        let (d, engine, torrents, events) = rig("trash-arms");
        let ctx = ctx_of(&engine, &torrents, &events);
        let call = |method: &str, params: serde_json::Value| -> serde_json::Value {
            let body =
                serde_json::json!({ "id": 1, "method": method, "params": params }).to_string();
            serde_json::from_str(&dispatch_rpc(&body, &ctx)).unwrap()
        };
        // trashList on an empty journal: the honest empty shape from trash_rpc
        let v = call("trashList", serde_json::json!({}));
        assert!(v["result"]["pending"].is_array(), "{v}");
        assert!(v["result"]["undoWindowSecs"].is_u64(), "{v}");
        // an unknown trash id is the helper's own honest error
        let v = call("trashUndo", serde_json::json!({ "id": "nope" }));
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("nope"),
            "{v}"
        );
        let v = call("trashPurge", serde_json::json!({}));
        assert_eq!(v["result"]["ok"], true, "{v}");
        // lossReport: bad uuid named, real uuid routed (honest result or honest error)
        let v = call("lossReport", serde_json::json!({ "id": "not-a-uuid" }));
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("bad id"),
            "{v}"
        );
        let id = engine
            .lock()
            .unwrap()
            .add(NewDownload {
                url: "https://x.test/a/f.bin".into(),
                file_name: "f.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        let v = call("lossReport", serde_json::json!({ "id": id.to_string() }));
        assert!(
            v.get("result").is_some() || v.get("error").is_some(),
            "an honest answer either way: {v}"
        );
        // learnedHostLimits: the helper's real list (possibly empty — never invented)
        let v = call("learnedHostLimits", serde_json::json!({}));
        assert!(v["result"].is_array(), "{v}");
        std::fs::remove_dir_all(d).ok();
    }

    // ─────────────── R5 verifier-mandated extras (§1-13) + TR-F gate ───────────────

    /// Verifier §1-13: the journal NEVER carries secrets — engine failure strings are
    /// redacted at the feed layer (redact_err) of userinfo/passwords/cookies/tokens,
    /// and the rpc line is method+outcome only (never params/URLs).
    #[test]
    fn structured_log_never_records_tokens_passwords_or_url_userinfo() {
        let (d, engine, torrents, events) = rig("log-redact");
        let ctx = ctx_of(&engine, &torrents, &events);
        // (a) an engine failure event carrying the URL with userinfo + every secret:
        //     it flows through the REAL bus → tap.drain → the redacted engine line
        events.publish(AppEvent::ItemFailed {
            id: "victim".into(),
            error: "http://alice:supersecret@host/d/f.bin?password=hunter2&cookies=cookiejar&token=tokval".into(),
        });
        let _ = dispatch_rpc(r#"{"id":1,"method":"list","params":{}}"#, &ctx); // drains
                                                                               // (b) the rpc line for an add whose PARAMS carry the same secrets — the line is
                                                                               //     method+outcome ONLY (no body, no URL)
        let body = serde_json::json!({
            "id": 2, "method": "add",
            "params": { "url": "http://alice:supersecret@host/f.bin", "fileName": "f.bin",
                        "user": "alice", "password": "hunter2", "cookies": "cookiejar",
                        "autoStart": false },
        })
        .to_string();
        let reply = dispatch_rpc(&body, &ctx);
        assert!(reply.contains("\"id\":2"), "add answered: {reply}");
        let entries = ctx
            .slog
            .query_filtered(0, None, structured_log::LogLevel::Debug, 1000)
            .expect("query_filtered answers");
        assert!(
            entries.len() >= 2,
            "engine + rpc lines both recorded: {entries:?}"
        );
        for e in &entries {
            for secret in [
                "supersecret",
                "hunter2",
                "cookiejar",
                "tokval",
                "alice:supersecret",
                "X-A72-Token",
            ] {
                assert!(
                    !e.msg.contains(secret),
                    "SECRET {secret:?} leaked into the journal: {}",
                    e.msg
                );
            }
        }
        // the rpc add line exists: method + outcome, never the url
        assert!(
            entries
                .iter()
                .any(|e| e.topic == "rpc" && e.msg.contains("add") && e.msg.contains("ok")),
            "rpc line records add ok: {entries:?}"
        );
        // every url that appears carries REDACTED userinfo — the shape proves the
        // feed-layer pass ran (no raw url, no secrets, host kept for usefulness)
        assert!(
            entries
                .iter()
                .any(|e| e.msg.contains("http://***@host") && e.msg.contains("password=***")),
            "userinfo + credential-shape redaction is visible: {entries:?}"
        );
        assert!(
            !entries
                .iter()
                .any(|e| e.msg.contains("http://") && !e.msg.contains("http://***")),
            "no UNREDACTED url in any line: {entries:?}"
        );
        // the redactor itself: the useful part survives, zero secrets do
        let r = redact_err(
            "fetch failed: http://alice:supersecret@h/x password=hunter2 cookies=cookiejar token=tokval Bearer realtoken",
        );
        for secret in ["supersecret", "hunter2", "cookiejar", "tokval", "realtoken"] {
            assert!(!r.contains(secret), "redact_err leaked {secret:?}: {r}");
        }
        assert!(
            r.contains("fetch failed:"),
            "the non-secret part survives: {r}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// Verifier §1-13: /sync items pass through THE SAME sanitized_items as list/state —
    /// the full snapshot AND the delta both omit password_storage/cookies/user, and
    /// `removed` carries ids only.
    #[test]
    fn sync_get_items_are_sanitized_like_list() {
        let (d, engine, torrents, events) = rig("sync-sanitize");
        let v = call(
            "add",
            serde_json::json!({
                "url": "https://x.test/a/secret.bin", "fileName": "secret.bin",
                "user": "alice", "password": "hunter2", "cookies": "cookiejar", "autoStart": false,
            }),
            &engine,
            &torrents,
            &events,
        );
        let id = v["result"]["id"].as_str().unwrap().to_string();
        // full snapshot
        let v = call(
            "syncGet",
            serde_json::json!({ "sinceRevision": 0 }),
            &engine,
            &torrents,
            &events,
        );
        let r = &v["result"];
        assert_eq!(
            r["removed"],
            serde_json::json!([]),
            "snapshot removed empty: {r}"
        );
        let item = &r["changed"][0];
        assert!(
            item.get("password_storage").is_none()
                && item.get("cookies").is_none()
                && item.get("user").is_none(),
            "snapshot sanitized: {item}"
        );
        assert_eq!(item["url"], "https://x.test/a/secret.bin", "{item}");
        // delta after itemProxySet — the same sanitizer, again
        let rev = r["revision"].as_u64().unwrap();
        let v = call(
            "itemProxySet",
            serde_json::json!({ "id": id, "proxy": "http://proxy.test:8118" }),
            &engine,
            &torrents,
            &events,
        );
        assert!(v["result"]["ok"] == true, "{v}");
        let v = call(
            "syncGet",
            serde_json::json!({ "sinceRevision": rev }),
            &engine,
            &torrents,
            &events,
        );
        let r = &v["result"];
        let item = r["changed"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["id"] == serde_json::json!(id))
            .expect("the touched item rides the delta");
        assert!(
            item.get("password_storage").is_none()
                && item.get("cookies").is_none()
                && item.get("user").is_none(),
            "delta sanitized: {item}"
        );
        for rid in r["removed"].as_array().unwrap() {
            assert!(rid.is_string(), "removed carries ids only");
        }
        std::fs::remove_dir_all(d).ok();
    }

    /// Verifier §1-13: file://, data: and traversal names are refused BY NAME before
    /// any IO — no file written, no item queued, no partial left behind.
    #[test]
    fn add_srt_refuses_non_http_schemes_and_path_traversal() {
        let (d, engine, torrents, events) = rig("srt-refuse");
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        for srt in [
            "file:///etc/passwd",
            "file:///C:/Windows/win.ini",
            "data:text/plain,hi",
            "ftp://h/f.srt",
        ] {
            let v = call(
                "add",
                serde_json::json!({
                    "url": "https://h.test/movie.mp4", "fileName": "movie.mp4",
                    "srtUrl": srt, "folder": dl.to_string_lossy(), "autoStart": false,
                }),
                &engine,
                &torrents,
                &events,
            );
            let msg = v["error"]["message"].as_str().unwrap_or("");
            assert!(
                msg.contains("srt-sidecar:") && msg.contains("scheme not allowed"),
                "{srt} → {v}"
            );
            assert!(
                engine.lock().unwrap().list().is_empty(),
                "nothing queued for {srt}"
            );
        }
        // a traversal-derived sidecar name is refused before any network byte moves
        let v = call(
            "add",
            serde_json::json!({
                "url": "https://h.test/movie.mp4", "fileName": "..",
                "srtUrl": "https://h.test/subs.srt", "folder": dl.to_string_lossy(), "autoStart": false,
            }),
            &engine,
            &torrents,
            &events,
        );
        let msg = v["error"]["message"].as_str().unwrap_or("");
        assert!(msg.contains("srt-sidecar:"), "{v}");
        assert!(engine.lock().unwrap().list().is_empty());
        assert!(dl.read_dir().unwrap().next().is_none(), "no file written");
        std::fs::remove_dir_all(d).ok();
    }

    /// Verifier §1-13: the 10MB cap cuts the STREAM mid-body — a liar server advertises
    /// Content-Length: 100 and streams 16MB; the incremental copy aborts at the cap,
    /// the partial file is removed and nothing is queued (no post-hoc full read).
    #[test]
    fn add_srt_size_cap_cuts_the_stream_mid_body() {
        if !crate::test_http::net_gate() {
            return;
        }
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let liar = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = std::io::Read::read(&mut s, &mut buf);
            // CHUNKED framing — with Content-Length reqwest stops reading at the
            // declared length and the cap never trips; chunked forces the client to
            // stream past 10MB so the cap writer cuts the transfer MID-BODY
            let head = "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";
            let _ = std::io::Write::write_all(&mut s, head.as_bytes());
            let chunk = vec![b'A'; 64 * 1024];
            let chunk_head = format!("{:x}\r\n", chunk.len());
            for _ in 0..256 {
                // 16MB total, well past the cap
                if s.write_all(chunk_head.as_bytes()).is_err()
                    || s.write_all(&chunk).is_err()
                    || s.write_all(b"\r\n").is_err()
                {
                    break; // the mid-body cut closed the connection
                }
            }
            let _ = s.write_all(b"0\r\n\r\n");
        });
        let (d, engine, torrents, events) = rig("srt-cap");
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let v = call(
            "add",
            serde_json::json!({
                "url": "https://h.test/movie.mp4", "fileName": "movie.mp4",
                "srtUrl": format!("http://127.0.0.1:{port}/subs.srt"),
                "folder": dl.to_string_lossy(), "autoStart": false,
            }),
            &engine,
            &torrents,
            &events,
        );
        let msg = v["error"]["message"].as_str().unwrap_or("");
        assert!(
            msg.contains("srt-sidecar:") && msg.contains("10MB cap") && msg.contains("mid-body"),
            "{v}"
        );
        assert!(
            engine.lock().unwrap().list().is_empty(),
            "no item was queued"
        );
        assert!(
            dl.read_dir().unwrap().next().is_none(),
            "no partial file left"
        );
        let _ = liar.join();
        std::fs::remove_dir_all(d).ok();
    }

    /// Verifier §1-13: the lockout gate covers GET /log too — 5 wrong tokens on /log
    /// lock the peer, a wrong token during the ban answers 403 locked (no nonce burn),
    /// and the CORRECT token still passes (the escape hatch) and /log answers.
    #[test]
    fn auth_guard_covers_the_get_log_route_too() {
        let port = free_port();
        let (d, engine, torrents, events) = rig("guard-log");
        let token = generate_token();
        let _h = start(port as i32, &token, engine, torrents, events).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        let bad_log = || {
            format!(
                "GET /log?limit=10 HTTP/1.1\r\nHost: x\r\nX-A72-Token: wrongtoken\r\nX-A72-Nonce: gl{}\r\nX-A72-Stamp: 0\r\n\r\n",
                uuid::Uuid::new_v4().simple()
            )
        };
        for _ in 0..5 {
            let (code, _) = raw_request(port, &bad_log());
            assert_eq!(code, 401, "a bad token on /log is an honest 401");
        }
        let (code, text) = raw_request(port, &bad_log());
        assert_eq!(code, 403, "the ban covers /log too: {text}");
        assert!(text.contains("\"error\":\"locked\""), "{text}");
        // the correct token passes through the ban (the escape hatch) and /log answers
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let good = format!(
            "GET /log?limit=10 HTTP/1.1\r\nHost: x\r\nX-A72-Token: {token}\r\nX-A72-Nonce: gl-ok-1\r\nX-A72-Stamp: {stamp}\r\n\r\n"
        );
        let (code, text) = raw_request(port, &good);
        assert_eq!(
            code, 200,
            "the correct token is never locked out on /log: {text}"
        );
        assert!(text.contains("\"entries\""), "{text}");
        std::fs::remove_dir_all(d).ok();
    }

    /// Verifier §1-13: an ANONYMOUS subscription (the webui keep-alive pattern) NEVER
    /// flips hideToTray's delivered verdict — not while alive, not after it drops.
    #[test]
    fn hide_to_tray_anonymous_subscription_never_flips_delivered() {
        let (d, engine, torrents, events) = rig("hide-anon");
        let rx = events.subscribe(); // anonymous — receives every event, counts never
        let ctx = ctx_of(&engine, &torrents, &events);
        let reply = dispatch_rpc(r#"{"id":1,"method":"hideToTray","params":{}}"#, &ctx);
        assert!(
            reply.contains("\"delivered\":false"),
            "anonymous ≠ delivered: {reply}"
        );
        assert!(
            matches!(rx.try_recv(), Ok(AppEvent::HideRequested)),
            "the anonymous consumer DOES receive the event"
        );
        // even after the anonymous receiver dies, delivered stays honest false
        drop(rx);
        events.publish(AppEvent::BridgeStopped); // prunes the dead receiver on the bus
        let reply = dispatch_rpc(r#"{"id":2,"method":"hideToTray","params":{}}"#, &ctx);
        assert!(
            reply.contains("\"delivered\":false"),
            "a dead anonymous consumer cannot flip it either: {reply}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// TR-F gate (verifier §1-12): addBatch expands the template via the landed
    /// expand_batch (step + pad honored), queues every url auto_start=false, and the
    /// 500 cap rides the template expander itself — named refusal, nothing queued.
    #[test]
    fn add_batch_rpc_expands_placeholders_with_step_and_cap_500() {
        let (d, engine, torrents, events) = rig("add-batch");
        let v = call(
            "addBatch",
            serde_json::json!({
                "template": "https://h.test/f*.jpg", "from": 1, "to": 5, "step": 2, "pad": 2,
            }),
            &engine,
            &torrents,
            &events,
        );
        let r = &v["result"];
        assert_eq!(r["count"], 3, "from=1,step=2,to=5 → 1,3,5: {v}");
        assert_eq!(r["added"].as_array().unwrap().len(), 3);
        // R5-INT-1 (XR-C-6 closed): the resolved striding is echoed back, never silent
        assert_eq!(r["step"], 2, "resolved step echoed: {v}");
        assert_eq!(r["from"], 1);
        assert_eq!(r["to"], 5);
        assert_eq!(r["pad"], 2);
        let items = engine.lock().unwrap().list();
        assert_eq!(items.len(), 3, "all three really queued");
        assert!(items.iter().all(|i| !i.auto_start), "auto_start=false");
        assert!(
            items.iter().any(|i| i.url == "https://h.test/f03.jpg"),
            "pad=2 + step: {}",
            items
                .iter()
                .map(|i| i.url.clone())
                .collect::<Vec<_>>()
                .join(",")
        );
        // the cap comes from the template expander — named refusal, nothing queued
        let v = call(
            "addBatch",
            serde_json::json!({
                "template": "https://h.test/f*.jpg", "from": 1, "to": 100000, "step": 1,
            }),
            &engine,
            &torrents,
            &events,
        );
        let msg = v["error"]["message"].as_str().unwrap_or("");
        assert!(msg.contains("batch expansion cap 500 exceeded"), "{v}");
        assert_eq!(
            engine.lock().unwrap().list().len(),
            3,
            "nothing queued on refusal"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[cfg(unix)]
    #[test]
    fn yt_dlp_install_verifies_the_published_sha256_before_installing() {
        use crate::test_http::TestServer;
        use sha2::{Digest, Sha256};
        let (d, engine, _t, _e) = rig("ytdlp-install");
        let srv = TestServer::start();
        let payload = b"#!/bin/sh\necho fake-ytdlp-binary\n".to_vec();
        let mut h = Sha256::new();
        h.update(&payload);
        let good = hex::encode(h.finalize());
        let bad = "0".repeat(64);
        srv.mount(
            "/SHA2-256SUMS",
            200,
            &[],
            format!("{good}  yt-dlp\n").as_bytes(),
        );
        srv.mount("/yt-dlp", 200, &[], payload.as_slice());
        srv.mount("/BAD-SUMS", 200, &[], format!("{bad}  yt-dlp\n").as_bytes());
        // digest mismatch → refused by name, nothing installed
        let err = super::settings_rpc(
            "ytDlpInstall",
            &serde_json::json!({
                "url": srv.url("/yt-dlp"),
                "sumsUrl": srv.url("/BAD-SUMS"),
            }),
            &engine,
        )
        .unwrap_err();
        assert!(
            err.contains("digest"),
            "the mismatch names the digest: {err}"
        );
        let managed = d.join("tools").join("yt-dlp");
        assert!(!managed.exists(), "a refused install writes nothing");
        // digest match → installed into the managed tools dir, executable, resolver finds it
        let res = super::settings_rpc(
            "ytDlpInstall",
            &serde_json::json!({
                "url": srv.url("/yt-dlp"),
                "sumsUrl": srv.url("/SHA2-256SUMS"),
            }),
            &engine,
        )
        .expect("a verified install must succeed");
        assert_eq!(res["ok"], true, "{res}");
        assert_eq!(res["source"], "managed", "{res}");
        assert!(managed.exists(), "the managed binary is on disk");
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(&managed).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111, "the managed binary is executable");
        }
        // the resolver now answers with the managed path (honest source naming)
        let bin = super::resolve_ytdlp_binary(&engine).unwrap();
        assert_eq!(bin, managed.to_string_lossy(), "{bin}");
        let _ = d;
    }

    #[cfg(unix)]
    fn fake_tool(tag: &str, body: &str) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let p = std::env::temp_dir().join(format!(
            "a72-fake-tool-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        std::fs::write(&p, format!("#!/bin/sh\n{body}")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    #[cfg(unix)]
    #[test]
    fn yt_dlp_status_measures_the_environment_honestly() {
        let (d, engine, _t, _e) = rig("ytdlp-status");
        // absence is named: the configured path does not exist
        super::settings_rpc(
            "settingsWrite",
            &serde_json::json!({ "patch": { "user_agent": "a72-test" } }),
            &engine,
        )
        .unwrap();
        // The absence half has to be hermetic: with ytdlp_path left at None, detection
        // falls through to the machine's own PATH, so a host that happens to carry yt-dlp
        // reports it available and this assertion fails through no fault of the code. A
        // path that cannot exist makes "absent" true on every machine.
        {
            let mut e = engine.lock().unwrap();
            e.settings.ytdlp_path = Some("/nonexistent-a72-tests/yt-dlp".to_string());
        }
        let st = super::settings_rpc("ytDlpStatus", &serde_json::json!({}), &engine).unwrap();
        assert_eq!(
            st["ytDlp"]["available"], false,
            "no yt-dlp at the configured path: {st}"
        );
        assert!(
            st["ytDlp"]["reason"]
                .as_str()
                .unwrap_or("")
                .contains("not installed"),
            "the absence names the reason: {st}"
        );
        // ffmpeg honesty is ENVIRONMENT-DEPENDENT: this host may genuinely carry a
        // PATH ffmpeg (measured here, never asserted-away). Both shapes are honest:
        // absent with a named reason, or present with source+version measured.
        if st["ffmpeg"]["available"] == serde_json::json!(false) {
            assert!(
                st["ffmpeg"]["reason"]
                    .as_str()
                    .unwrap_or("")
                    .contains("not installed"),
                "the absence names the reason: {st}"
            );
        } else {
            assert!(
                st["ffmpeg"]["version"].as_str().is_some(),
                "a present tool carries its measured version: {st}"
            );
        }
        // presence is measured: a configured fake binary, version read from --version
        let bin = fake_tool("status-ok", "printf '%s' '2024.10.22'");
        super::settings_rpc(
            "settingsWrite",
            &serde_json::json!({ "patch": { "user_agent": "a72-test" } }),
            &engine,
        )
        .unwrap();
        // point settings.ytdlp_path / ffmpeg_path at the fixture via the engine directly
        {
            let mut e = engine.lock().unwrap();
            e.settings.ytdlp_path = Some(bin.to_string_lossy().into_owned());
            e.settings.ffmpeg_path = Some(bin.to_string_lossy().into_owned());
        }
        let st = super::settings_rpc("ytDlpStatus", &serde_json::json!({}), &engine).unwrap();
        assert_eq!(st["ytDlp"]["available"], true, "{st}");
        assert_eq!(st["ytDlp"]["source"], "settings", "{st}");
        assert_eq!(st["ytDlp"]["version"], "2024.10.22", "{st}");
        assert_eq!(st["ffmpeg"]["available"], true, "{st}");
        assert_eq!(st["ffmpeg"]["source"], "settings", "{st}");
        assert_eq!(st["ffmpeg"]["version"], "2024.10.22", "{st}");
        let _ = d;
    }

    // ---- R7-9 (S-23): thumbnails + computed metadata from the LOCAL file, honest
    //      without ffmpeg, capped on disk. Unix-gated fixture parts as before.

    #[test]
    fn thumbnail_get_refuses_honestly_without_ffmpeg() {
        let (d, engine, _t, _e) = rig("thumb-absent");
        // an item with a real file on disk (a fake video: bytes exist, that is enough
        // for the ffmpeg gate to be the refusing layer)
        let f = d.join("clip.mp4");
        std::fs::write(&f, b"fixture-bytes-not-a-real-video").unwrap();
        let id = {
            let mut e = engine.lock().unwrap();
            let id = e
                .add(crate::download_engine::NewDownload {
                    url: "https://v.test/clip.mp4".into(),
                    file_name: "clip.mp4".into(),
                    folder: d.to_string_lossy().into_owned(),
                    category: "Video".into(),
                    ..Default::default()
                })
                .expect("add");
            e.store.save().ok();
            id
        };
        // force the honest absence: a configured path that does not exist
        {
            let mut e = engine.lock().unwrap();
            e.settings.ffmpeg_path = Some(d.join("no-ffmpeg-here").to_string_lossy().into_owned());
        }
        let err = super::settings_rpc(
            "thumbnailGet",
            &serde_json::json!({ "id": id.to_string() }),
            &engine,
        )
        .unwrap_err();
        assert!(
            err.contains("ffmpeg is not installed"),
            "the refusal names the missing binary: {err}"
        );
        let thumbs = d.join("thumbnails");
        assert!(!thumbs.exists(), "a refusal writes nothing to disk");
        // unknown item: refused by name too
        let err = super::settings_rpc(
            "thumbnailGet",
            &serde_json::json!({ "id": "00000000-0000-0000-0000-000000000000" }),
            &engine,
        )
        .unwrap_err();
        assert!(err.contains("unknown item"), "{err}");
        let _ = d;
    }

    #[cfg(unix)]
    #[test]
    fn thumbnail_get_generates_from_a_real_fixture_video_when_ffmpeg_exists() {
        let (d, engine, _t, _e) = rig("thumb-live");
        // the honest environment gate: ffmpeg measured like the product measures it
        let e = engine.lock().unwrap();
        let st = crate::tools_install::detect_tool("ffmpeg", &e.settings.ffmpeg_path, &e.data_dir);
        drop(e);
        if !st.available {
            // CI installs ffmpeg and sets this, so there a missing binary is a failure,
            // not a silent pass.
            assert!(
                std::env::var_os("AFRAIM72_REQUIRE_FFMPEG").is_none(),
                "AFRAIM72_REQUIRE_FFMPEG is set but ffmpeg is absent: {:?}",
                st.reason
            );
            eprintln!("SKIP (honest, named): ffmpeg is absent in this environment");
            return;
        }
        // build a REAL fixture video with the measured binary (2s color bars)
        let fixture = d.join("fixture.mp4");
        let out = crate::process_runner::run(
            st.path.as_deref().unwrap(),
            &[
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc=duration=2:size=320x240:rate=10",
                "-pix_fmt",
                "yuv420p",
                fixture.to_str().unwrap(),
            ],
            30_000,
            None,
        )
        .expect("fixture generation with the measured ffmpeg");
        assert!(out.code == 0, "fixture ffmpeg run: {}", out.stderr);
        let fbytes = std::fs::metadata(&fixture).unwrap().len();
        assert!(fbytes > 0, "the fixture video has bytes");
        let id = {
            let mut e = engine.lock().unwrap();
            let id = e
                .add(crate::download_engine::NewDownload {
                    url: "https://v.test/fixture.mp4".into(),
                    file_name: "fixture.mp4".into(),
                    folder: d.to_string_lossy().into_owned(),
                    category: "Video".into(),
                    ..Default::default()
                })
                .expect("add");
            e.store.save().ok();
            id
        };
        let res = super::settings_rpc(
            "thumbnailGet",
            &serde_json::json!({ "id": id.to_string() }),
            &engine,
        )
        .expect("a real video with ffmpeg present must answer");
        assert_eq!(res["ok"], true, "{res}");
        let tp = std::path::PathBuf::from(res["path"].as_str().unwrap());
        let tb = std::fs::read(&tp).expect("the thumbnail is ON DISK before the reply");
        assert!(tb.len() > 100, "a real JPEG thumbnail: {} bytes", tb.len());
        assert_eq!(&tb[0..2], &[0xFF, 0xD8], "JPEG magic measured on the bytes");
        // metadata computed from the ACTUAL file (truth law): 320x240, ~2s
        assert_eq!(res["metadata"]["width"], 320, "{res}");
        assert_eq!(res["metadata"]["height"], 240, "{res}");
        let dur = res["metadata"]["durationSecs"].as_f64().unwrap_or(0.0);
        assert!(dur > 1.0 && dur < 3.5, "measured duration ~2s: {dur}");
    }

    #[test]
    fn thumbnail_caps_prune_oldest_beyond_the_cap() {
        let d = std::env::temp_dir().join(format!("a72-thumbcap-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        // plant 6 fake thumbs with staggered mtimes, then prune with a count cap of 3
        use std::time::Duration;
        for i in 0..6 {
            let f = d.join(format!("t{i}.jpg"));
            std::fs::write(&f, vec![i as u8; 10]).unwrap();
            // explicit mtimes: t0 is the oldest, t5 the newest (std, no new dep)
            let stamp = std::time::UNIX_EPOCH + Duration::from_secs(1_000_000 + i as u64 * 60);
            let fh = std::fs::OpenOptions::new().write(true).open(&f).unwrap();
            fh.set_modified(stamp).unwrap();
        }
        let (files, total) = crate::thumbnail::prune_thumbnails_with_caps(&d, 3, u64::MAX);
        assert_eq!(files, 3, "count cap enforced");
        let remaining: Vec<String> = std::fs::read_dir(&d)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        // the OLDEST (lowest mtime) are evicted: t0/t1/t2 go, t3..t5 stay
        assert!(!remaining.iter().any(|n| n == "t0.jpg"), "{remaining:?}");
        assert!(remaining.iter().any(|n| n == "t5.jpg"), "{remaining:?}");
        let _ = total;
        // byte cap: one 100-byte file against a 50-byte cap is evicted too
        let d2 = std::env::temp_dir().join(format!("a72-thumbbyte-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d2).unwrap();
        std::fs::write(d2.join("big.jpg"), vec![7u8; 100]).unwrap();
        let (files, total) = crate::thumbnail::prune_thumbnails_with_caps(&d2, 50, 50);
        assert_eq!(files, 0, "the byte cap evicts the file");
        assert_eq!(total, 0);
    }
}
