//! bridge — the BRIDGE-API loopback server (wire contract verbatim from
//! 7-EXTENSIONS-PACKAGE/BRIDGE-API.md): loopback-only bind on 7272 with honest
//! fallback to the lowest free port in 7273..7290 (never ephemeral; the hop is
//! ANNOUNCED — D19, no silent jumps; R13 swimmer detection), HMAC-SHA256 v1
//! (`method\npath\ntime\nonce`) and v2 (`method\npath\ntime\nonce\nsha256(body-or-url)`),
//! X-A72-Time ±120s (v2 names clock-skew at ±60s), nonce replay cache 5 min,
//! origin allow-list, /pair unsigned with the 10-minute auto-pair window.
//! Endpoints: /ping · /pair · /queue (optional O-8 search params q, category,
//! tag, min_size, max_size, state) · /add · /pause-all · /resume-all · /adopt ·
//! /rss/check · /remove/{id}?scope= · /categories · /categories/add ·
//! /categories/update · /categories/remove (H-6 confirm on non-empty) ·
//! /items/category (H-6 ask/move law) · /items/tags · /a72list GET+POST (O-3).
//! Cycle-2 additions (all inside the same HMAC gate): RSS auto-rules
//! (H-8: /rss/rules CRUD+export/import/check — the bridge owns the rules
//! store), trash undo (H-1: /trash, /trash/restore), watched folders
//! (D14: /watched, /watched/add, /watched/remove, /watched/scan-now) and
//! alt-speed (GET /speed, /speed/windows/add, /speed/windows/remove).
//! Cycle-3 additions (all inside the same HMAC gate): O-10 loss report
//! (GET /items/loss?id= — partial-loss bytes/spans for a paused/failed item,
//! named 404/409 mappings) and O-9 maintenance sweep (POST
//! /maintenance/sweep-empty-dirs — confirm:true required, removed count
//! returned honestly). POST /add additionally accepts optional "mirrors",
//! "username", "password" (O-10 failover + HTTP auth). Credentials ride the
//! local signed bridge ONLY: they are handed to the downloader in memory,
//! NEVER logged, and NEVER echoed in any response (no-echo law — pinned by
//! tests/honesty_gate.rs).
//! Cycle-4 additions (R8, same HMAC gate): /add speaks the duplicate policy
//! (settings `duplicate_policy`, optional body "policy" override — unknown
//! words are named 400s; a refused duplicate is a 409 carrying the engine
//! refusal's Serialize shape {code:"duplicate",existing_id,policy}),
//! /add-batch expands a numbered template inside ONE deliberate-Allow pass,
//! GET /stats serves the engine's raw session+list numbers, /items/name and
//! /items/url reach set_name/request_url_change, and /a72list gains ef2
//! interop (GET ?format=ef2 — URL-only export, no referer/cookie/user-agent
//! is invented — and POST /a72list/import-ef2 with an honest
//! headers_dropped disclosure).
//! R9 cycle-2 bridge exposure (same HMAC gate): /queue gains the O-8
//! sort/dir/limit/offset/ids params (all optional — with ALL absent the
//! legacy response shape is byte-identical), GET /sync rides the R9-5
//! delta surface verbatim, POST /inspect is the R9-9 read-only probe,
//! the R9-1 shared cookie jar is served (GET /cookies — engine-masked
//! values —, POST /cookies/add, POST /cookies/remove), and POST /add
//! accepts optional per-download "headers" (object) + "cookies" (array)
//! through add_checked_with. Per-download extras ride the local signed
//! bridge ONLY: they are handed to the downloader in memory, never echoed
//! in any response or log line (no-echo law).
//! Settings-mutating cycle-2 routes commit through ONE ordered write path
//! (clone → persist → bridge copy → engine snapshot; on persist failure
//! nothing is mutated — memory stays consistent with disk).
//! R9 cycle-3 proxy exposure (same HMAC gate): GET/POST /settings/proxy
//! manage the engine-held default proxy (null clears it; a value is
//! validated by the engine's named law, then persisted through the ordered
//! settings write path so a restart keeps it), and POST /add accepts an
//! optional per-download "proxy_url" override that is validated BEFORE the
//! item is created — a bad proxy never enters the queue. Proxy URLs with
//! userinfo are accepted but NEVER echoed: every response masks the
//! credentials (no-echo law, pinned by tests/bridge_gate.rs
//! proxy_no_echo_wire).
//! Every new route sits inside the same HMAC gate as the rest of the API.

use rand::RngCore;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::engine::{
    AddRefusal, Dir, DuplicatePolicy, Engine, RemoveScope, SearchQuery, SortKey, State,
};
use crate::httpdl::DownloadOptions;
use crate::settings::{Settings, Store};
use crate::{
    BRIDGE_PORT_DEFAULT, BRIDGE_PORT_RANGE, BRIDGE_PROTO, HMAC_TIME_WINDOW_SECS, NONCE_REPLAY_SECS,
};

pub struct BridgeState {
    pub token: String,     // 64-hex (32 random bytes)
    pub pair_code: String, // 6-digit wizard code — generated ONCE per bridge
    // (review-X fix: comparing against a fresh random per
    // request made every submitted code fail)
    pub engine: Arc<Engine>,
    pub replays: Mutex<Vec<(String, u64)>>, // (nonce, seen_unix)
    pub auto_pair: AtomicBool,              // §3: ON by default
    pub pair_until: Mutex<u64>,             // explicit pair window
    pub announced_hop: Mutex<Option<String>>, // D19: any port hop is announced
    pub ext_allow: Mutex<Vec<String>>,      // R-4: pinned extension ids (empty = all)
    /// Live settings (schema v4: typed categories, save_roots, watched
    /// folders, alt-speed windows). Mutating routes update this and persist
    /// through `store` atomically (cycle-2 routes via `commit_settings`).
    pub settings: Mutex<Settings>,
    /// Durable settings store; `None` → memory-only (tests).
    pub store: Option<Store>,
    /// RSS auto-rules store (H-8) — `<dl-dir>/rss-rules.json` in serve.
    /// `None` → the rules routes answer with a named error (memory-only).
    pub rules_store: Option<crate::rssrules::RulesStore>,
    /// R9-8: per-peer auth-failure guard (ban after repeated failed
    /// authentications). In-memory only — a restart clears every ban
    /// (documented recovery), see [`AuthGuard`].
    pub auth: AuthGuard,
    /// R10: graceful-exit switch — the signed `/app/exit` route sets it and
    /// the serve-side main loop (CLI) observes it and shuts down cleanly
    /// (pause_all → bridge stop → process exit 0). Memory-only by design:
    /// a restart always comes back fresh.
    pub exit_req: std::sync::atomic::AtomicBool,
    /// R10: hidden/tray start state (`serve --tray`). Surfaced in `/ping` so
    /// the extension popup can honestly say "running hidden in the tray".
    pub tray_hidden: std::sync::atomic::AtomicBool,
}

impl BridgeState {
    pub fn new(engine: Arc<Engine>) -> BridgeState {
        Self::new_with_settings(engine, Settings::default(), None)
    }

    pub fn new_with_settings(
        engine: Arc<Engine>,
        settings: Settings,
        store: Option<Store>,
    ) -> BridgeState {
        let mut b = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut b);
        let mut c = [0u8; 4];
        rand::thread_rng().fill_bytes(&mut c);
        let code_n = u32::from_be_bytes(c) % 1_000_000;
        BridgeState {
            token: hex::encode(b),
            pair_code: format!("{code_n:06}"),
            engine,
            replays: Mutex::new(Vec::new()),
            auto_pair: AtomicBool::new(true),
            pair_until: Mutex::new(0),
            announced_hop: Mutex::new(None),
            ext_allow: Mutex::new(Vec::new()),
            settings: Mutex::new(settings),
            store,
            rules_store: None,
            auth: AuthGuard::new(),
            exit_req: std::sync::atomic::AtomicBool::new(false),
            tray_hidden: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// R10: the EXIT contract — `/app/exit` flips this; the CLI main loop
    /// polls it and performs the graceful shutdown sequence.
    pub fn request_exit(&self) {
        self.exit_req
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// R10: read the exit switch (main loop cadence).
    pub fn exit_requested(&self) -> bool {
        self.exit_req.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// R10: mark the running instance as started hidden (tray mode) — a
    /// one-way latch used by `/ping` and the wake/native-host path.
    pub fn set_tray_hidden(&self, v: bool) {
        self.tray_hidden
            .store(v, std::sync::atomic::Ordering::SeqCst);
    }

    /// Attach the RSS rules store (serve wiring). Builder form so the
    /// existing constructor signatures keep working for tests.
    pub fn with_rules_store(mut self, store: crate::rssrules::RulesStore) -> BridgeState {
        self.rules_store = Some(store);
        self
    }

    /// R9-8 builder form: swap in a custom [`AuthGuard`] (tests inject a
    /// deterministic clock to exercise ban expiry). Same builder pattern as
    /// `with_rules_store`, so the existing constructor signatures keep working.
    pub fn with_auth_guard(mut self, guard: AuthGuard) -> BridgeState {
        self.auth = guard;
        self
    }

    /// Single ordered write path for every cycle-2 settings-mutating route:
    /// (1) the caller prepares the mutation on a CLONE, (2) the clone is
    /// persisted through the store, (3) only then is it committed to the
    /// bridge copy AND pushed to the engine snapshot. On persist failure
    /// NOTHING is mutated — memory stays consistent with disk (a settings
    /// change that failed to save must not pretend to be live).
    ///
    /// Two-holder design, documented honestly: the bridge keeps its own
    /// Settings Mutex for serving routes (reads + the next clone), while the
    /// engine holds the snapshot the download workers read. The engine copy
    /// is written ONLY here, so workers never observe a half-applied route
    /// edit, and the disk document is the commit point between the two.
    fn commit_settings(&self, next: Settings) -> Result<(), String> {
        if let Some(store) = &self.store {
            store
                .save(&next)
                .map_err(|e| format!("settings-save-failed: {e}"))?;
        }
        *self.settings.lock().unwrap() = next.clone();
        self.engine.update_settings(next);
        Ok(())
    }

    pub fn open_pair_window(&self, secs: u64) {
        *self.pair_until.lock().unwrap() = now_secs() + secs;
    }

    fn prune_replays(&self) {
        let mut r = self.replays.lock().unwrap();
        let cutoff = now_secs().saturating_sub(NONCE_REPLAY_SECS);
        r.retain(|(_, t)| *t >= cutoff);
    }

    fn nonce_seen(&self, nonce: &str) -> bool {
        self.prune_replays();
        let mut r = self.replays.lock().unwrap();
        if r.iter().any(|(n, _)| n == nonce) {
            return true;
        }
        r.push((nonce.to_string(), now_secs()));
        false
    }
}

// ---------------------------------------------------------------------------
// R9-8 — serve-mode auth hardening: per-peer ban after repeated auth failures.
// ---------------------------------------------------------------------------

/// Auth failures within one window that trigger a peer ban (R9-8).
pub const BAN_AFTER_FAILED_AUTHS: u32 = 5;
/// Window (seconds) in which [`BAN_AFTER_FAILED_AUTHS`] failures count toward
/// a ban; an older failure outside the window starts a fresh count.
pub const FAIL_WINDOW_SECS: u64 = 300;
/// Ban duration (seconds) once the failure threshold is reached. Ban expiry
/// unblocks the peer naturally — no unban route exists.
pub const BAN_DURATION_SECS: u64 = 600;

/// Per-peer auth-failure guard (R9-8): counts failed HMAC verifications per
/// peer key and bans a peer that reaches [`BAN_AFTER_FAILED_AUTHS`] failures
/// inside [`FAIL_WINDOW_SECS`] for [`BAN_DURATION_SECS`] seconds.
///
/// Recovery law: the failure and ban tables are IN-MEMORY ONLY — a daemon
/// restart clears every ban and counter. That is the documented recovery for
/// an operator who locked themselves out (bans are a ride-through brake,
/// deliberately not persisted).
///
/// Exemptions (documented law): GET /pair — the pairing window — is exempt
/// from ban counting (a client that lost its token must keep a path back),
/// and /ping stays open and never counts, so monitoring can tell "process
/// alive" from "auth broken". Only failed HMAC verification, missing auth,
/// bad timestamps and garbage signatures on the remaining gated routes count;
/// a successful authentication resets the peer's failure counter.
///
/// Peer identity: the TCP peer IP string (host only — no port, so a ban
/// survives a reconnect from a fresh ephemeral port). `X-Forwarded-For` is
/// NEVER consulted — the bridge serves loopback and trusts only the socket.
/// Because loopback tests all share 127.0.0.1, tests pin distinct peers
/// through [`AuthGuard::set_peer_key_override_for_test`] and drive ban/expiry
/// deterministically via the injectable clock on `now_unix`.
pub struct AuthGuard {
    /// Injectable clock (unix seconds). Production wires `now_secs`; tests
    /// inject a deterministic clock so ban expiry needs no sleeping.
    pub now_unix: Box<dyn Fn() -> u64 + Send + Sync>,
    /// peer → (failure count, window-start unix). Cleared on successful auth
    /// and when a ban is issued.
    failures: Mutex<HashMap<String, (u32, u64)>>,
    /// peer → banned-until unix. Pruned on read; expiry unblocks naturally.
    bans: Mutex<HashMap<String, u64>>,
    /// Test seam: when set, EVERY request is accounted under this key
    /// regardless of the socket address (loopback tests share 127.0.0.1).
    /// Always `None` in production.
    peer_override: Mutex<Option<String>>,
}

impl AuthGuard {
    /// Production guard on the real clock.
    pub fn new() -> AuthGuard {
        AuthGuard::auth_guard_for_test(Box::new(now_secs))
    }

    /// Test constructor (R9-8): an AuthGuard with an injectable clock so the
    /// tests can advance time deterministically (ban expiry) without sleeping.
    pub fn auth_guard_for_test(clock: Box<dyn Fn() -> u64 + Send + Sync>) -> AuthGuard {
        AuthGuard {
            now_unix: clock,
            failures: Mutex::new(HashMap::new()),
            bans: Mutex::new(HashMap::new()),
            peer_override: Mutex::new(None),
        }
    }

    /// Test seam (R9-8): force the peer key used for ban accounting. `None`
    /// restores the real TCP-derived key. Public (not `#[cfg(test)]`) because
    /// the gate tests are integration tests and cannot see test-only items.
    pub fn set_peer_key_override_for_test(&self, key: Option<&str>) {
        *self.peer_override.lock().unwrap() = key.map(str::to_string);
    }

    /// Effective peer key for a request from `tcp_peer` (the socket peer IP
    /// string): the override seam wins when set, else the socket identity.
    fn key_for(&self, tcp_peer: &str) -> String {
        match self.peer_override.lock().unwrap().as_ref() {
            Some(k) => k.clone(),
            None => tcp_peer.to_string(),
        }
    }

    /// Record one failed authentication for `peer`. Failures outside the
    /// window restart the count; reaching the threshold bans the peer until
    /// now + [`BAN_DURATION_SECS`] and clears the failure counter.
    pub fn record_failure(&self, peer: &str) {
        let now = (self.now_unix)();
        let mut failures = self.failures.lock().unwrap();
        let (count, start) = match failures.get(peer) {
            Some((c, s)) if now.saturating_sub(*s) < FAIL_WINDOW_SECS => (*c + 1, *s),
            _ => (1, now),
        };
        if count >= BAN_AFTER_FAILED_AUTHS {
            failures.remove(peer);
            drop(failures);
            self.bans
                .lock()
                .unwrap()
                .insert(peer.to_string(), now + BAN_DURATION_SECS);
        } else {
            failures.insert(peer.to_string(), (count, start));
        }
    }

    /// A successful authentication resets the peer's failure counter.
    pub fn record_success(&self, peer: &str) {
        self.failures.lock().unwrap().remove(peer);
    }

    /// `Some(secs)` while `peer` is banned (`secs` = remaining ban time);
    /// expired bans are pruned here, so expiry unblocks naturally.
    pub fn is_banned(&self, peer: &str) -> Option<u64> {
        let now = (self.now_unix)();
        let mut bans = self.bans.lock().unwrap();
        bans.retain(|_, until| *until > now);
        bans.get(peer).map(|until| until.saturating_sub(now))
    }

    /// Current in-window failure count for `peer` (introspection helper —
    /// lets the gate tests prove that non-auth errors never moved the counter).
    pub fn failures_for_peer(&self, peer: &str) -> u32 {
        let now = (self.now_unix)();
        match self.failures.lock().unwrap().get(peer) {
            Some((c, s)) if now.saturating_sub(*s) < FAIL_WINDOW_SECS => *c,
            _ => 0,
        }
    }
}

impl Default for AuthGuard {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug)]
pub struct BridgeServer {
    pub port: u16,
    listener: TcpListener,
    stop: Arc<AtomicBool>,
}

/// Bind the bridge: 7272 first, else the lowest free port in 7273..7290.
/// Returns (server, hop_announcement).
pub fn bind(state: &Arc<BridgeState>) -> Result<BridgeServer, String> {
    let stop = Arc::new(AtomicBool::new(false));
    match TcpListener::bind(("127.0.0.1", BRIDGE_PORT_DEFAULT)) {
        Ok(l) => {
            *state.announced_hop.lock().unwrap() = None;
            Ok(BridgeServer {
                port: BRIDGE_PORT_DEFAULT,
                listener: l,
                stop,
            })
        }
        Err(_) => {
            for p in BRIDGE_PORT_RANGE {
                if let Ok(l) = TcpListener::bind(("127.0.0.1", p)) {
                    let msg = format!(
                        "Port 7272 taken — bridge moved to {p} (announced, never silent — D19)"
                    );
                    *state.announced_hop.lock().unwrap() = Some(msg.clone());
                    return Ok(BridgeServer {
                        port: p,
                        listener: l,
                        stop,
                    });
                }
            }
            Err(format!(
                "no free bridge port in {}..={}",
                BRIDGE_PORT_RANGE.start(),
                BRIDGE_PORT_RANGE.end()
            ))
        }
    }
}

impl BridgeServer {
    /// Serve until stop; thread-per-connection is fine for a local loopback bridge
    /// (H-20 budget applies to the full Windows build, not this sandbox demo).
    pub fn serve(&self, state: Arc<BridgeState>) {
        // R9-3 idle watchdog (review D1): auto-resume must not depend on
        // download progress events — when every item is already paused there
        // is no activity to tick. A 30s serve-side tick drives the same
        // single-reading watchdog (one provider reading per tick, no busy
        // loop) and exits with the server via the shared stop flag.
        {
            let st = Arc::clone(&state);
            let stop_flag = Arc::clone(&self.stop);
            std::thread::spawn(move || {
                while !stop_flag.load(Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_secs(30));
                    if stop_flag.load(Ordering::SeqCst) {
                        break;
                    }
                    st.engine.disk_watchdog_tick();
                }
            });
        }
        for stream in self.listener.incoming() {
            if self.stop.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = stream else { continue };
            let st = Arc::clone(&state);
            std::thread::spawn(move || {
                let _ = handle_conn(stream, st);
            });
        }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// Shareable stop switch for callers that park `serve` on its own thread
    /// and need the bridge port BACK afterwards (the test suite parks one
    /// server per test and 7272..7290 is a tight budget). The blocking
    /// `incoming()` loop observes the flag after the next accepted
    /// connection — set the flag, then open one throwaway connection to wake
    /// it, and the server exits and drops its listener.
    pub fn stop_switch(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.stop)
    }
}

struct Req {
    method: String,
    path: String,
    query: String,
    headers: HashMap<String, String>, // lower-cased keys
    body: Vec<u8>,
}

/// R9-8: security headers injected into EVERY response the bridge writes.
/// There is exactly ONE response writer (`handle_conn`) — success, named
/// errors, 401 gate rejections, 403 banned/origin, 404 and /ping all flow
/// through it — so injecting here covers every path and none can forget them.
const SECURITY_HEADERS: &str = "X-Frame-Options: DENY\r\n\
                               X-Content-Type-Options: nosniff\r\n\
                               Referrer-Policy: no-referrer\r\n";

fn handle_conn(mut stream: TcpStream, state: Arc<BridgeState>) -> Result<(), String> {
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;
    // R9-8 peer identity for the auth ban: the socket peer IP only (host, no
    // port — a ban must survive a reconnect from a fresh ephemeral port).
    // X-Forwarded-For is NEVER consulted: the bridge serves loopback and
    // trusts only the socket (pinned by a gate test).
    let tcp_peer = stream
        .peer_addr()
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "unknown-peer".to_string());
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut req_line = String::new();
    reader.read_line(&mut req_line).map_err(|e| e.to_string())?;
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_uppercase();
    let target = parts.next().unwrap_or("/").to_string();
    if method.is_empty() {
        return Err("bad request line".into());
    }
    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).map_err(|e| e.to_string())?;
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let mut body = Vec::new();
    if let Some(len) = headers
        .get("content-length")
        .and_then(|v| v.parse::<usize>().ok())
    {
        body.resize(len.min(4 * 1024 * 1024), 0);
        reader.read_exact(&mut body).map_err(|e| e.to_string())?;
    }
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.clone(), String::new()),
    };
    let req = Req {
        method,
        path,
        query,
        headers,
        body,
    };

    let (code, payload) = route(&req, &state, &tcp_peer);
    let body_bytes = serde_json::to_vec(&payload).unwrap_or_default();
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        500 => "Internal Server Error",
        _ => "Error",
    };
    let resp = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json\r\n{SECURITY_HEADERS}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body_bytes.len()
    );
    stream
        .write_all(resp.as_bytes())
        .map_err(|e| e.to_string())?;
    stream.write_all(&body_bytes).map_err(|e| e.to_string())?;
    Ok(())
}

fn route(req: &Req, state: &Arc<BridgeState>, tcp_peer: &str) -> (u16, Value) {
    // R9-8: effective peer key for ban accounting (the test override seam may
    // pin it; otherwise this is the socket peer IP string).
    let peer = state.auth.key_for(tcp_peer);

    // ---- origin gate (all requests) ----
    let origin = req.headers.get("origin").cloned().unwrap_or_default();
    let origin_ok = origin.is_empty() // local tools (curl) — only /pair accepts this
        || origin.starts_with("chrome-extension://")
        || origin.starts_with("moz-extension://")
        || origin.starts_with("safari-web-extension://");

    if req.path == "/pair" && req.method == "GET" {
        if !origin_ok {
            return (
                403,
                serde_json::json!({"ok": false, "error": "origin-denied"}),
            );
        }
        let auto = state.auto_pair.load(Ordering::SeqCst);
        let window_open = *state.pair_until.lock().unwrap() > now_secs();
        let extension_origin = !origin.is_empty();
        let allowed = (auto && extension_origin) || window_open;
        if !allowed {
            return (
                403,
                serde_json::json!({"ok": false, "error": "pairing-closed"}),
            );
        }
        // Optional pairing code (v2 additive): /pair?code=NNNNNN
        if let Some(code) = get_query(&req.query, "code") {
            if code != state.pair_code {
                return (403, serde_json::json!({"ok": false, "error": "wrong-code"}));
            }
        }
        return (
            200,
            serde_json::json!({
                "ok": true,
                "proto": BRIDGE_PROTO,
                "token": state.token,
                "app": crate::APP_NAME,
                "version": crate::APP_VERSION,
            }),
        );
    }

    if !origin_ok {
        return (
            403,
            serde_json::json!({"ok": false, "error": "origin-denied"}),
        );
    }
    // Pinned extension IDs (R-4): a non-empty allow-list restricts which
    // extension ids may talk to this bridge.
    {
        let allow = state.ext_allow.lock().unwrap();
        if !allow.is_empty() {
            if let Some(id) = origin
                .strip_prefix("chrome-extension://")
                .or_else(|| origin.strip_prefix("moz-extension://"))
                .or_else(|| origin.strip_prefix("safari-web-extension://"))
            {
                let id = id.split('/').next().unwrap_or("");
                if !allow.iter().any(|a| a == id) {
                    return (
                        403,
                        serde_json::json!({"ok": false, "error": "origin-denied"}),
                    );
                }
            }
        }
    }
    // Empty Origin is accepted ONLY for local tools during the pairing window
    // (BRIDGE-API §2 origin law) — never for the signed API surface.
    if origin.is_empty() && *state.pair_until.lock().unwrap() <= now_secs() {
        return (
            403,
            serde_json::json!({"ok": false, "error": "origin-denied"}),
        );
    }

    // ---- R9-8 ban gate (auth hardening) ----
    // A peer that reached BAN_AFTER_FAILED_AUTHS auth failures inside
    // FAIL_WINDOW_SECS is banned for BAN_DURATION_SECS: every gated request
    // answers 403 with the named "banned" body until the ban expires
    // naturally. Exemptions: GET /pair never reaches this point (handled
    // above, pairing must stay reachable) and /ping stays OPEN — monitoring
    // must be able to tell "process alive" from "auth broken".
    if req.path != "/ping" {
        if let Some(retry) = state.auth.is_banned(&peer) {
            return (
                403,
                serde_json::json!({
                    "ok": false,
                    "error": "banned",
                    "retry_after_secs": retry,
                }),
            );
        }
    }

    // ---- HMAC gate (everything except GET /pair) ----
    // R9-8: every auth failure on a gated route records one peer failure
    // (missing auth, bad time, bad nonce, replay, skew, bad signature);
    // /ping NEVER counts (documented exemption — it stays open).
    let counts = req.path != "/ping";
    let auth_fail = |msg: &'static str| -> (u16, Value) {
        if counts {
            state.auth.record_failure(&peer);
            // R9-4 × R9-8 (review D10): auth failures surface in the
            // structured log at Warning/Auth — the /log?level=warning poller
            // sees ban-relevant activity. Text carries the named cause and
            // the socket peer only — never tokens, headers, or signatures.
            state.engine.log_event(
                "sys",
                crate::engine::Level::Warning,
                crate::engine::Topic::Auth,
                None,
                &format!("auth failure: {msg} (peer {peer})"),
            );
        }
        (401, serde_json::json!({ "ok": false, "error": msg }))
    };
    let time_h = req.headers.get("x-a72-time").cloned();
    let nonce_h = req.headers.get("x-a72-nonce").cloned();
    let sign_h = req.headers.get("x-a72-sign").cloned();
    let (Some(t), Some(n), Some(s)) = (time_h, nonce_h, sign_h) else {
        return auth_fail("missing-auth-headers");
    };
    let Ok(ts) = t.parse::<i64>() else {
        return auth_fail("bad-time");
    };
    let delta = (now_secs() as i64 - ts).abs();
    if delta > HMAC_TIME_WINDOW_SECS {
        return auth_fail("bad-time");
    }
    if n.len() < 16 || !n.chars().all(|c| c.is_ascii_hexdigit()) {
        return auth_fail("bad-nonce");
    }
    if state.nonce_seen(&n) {
        return auth_fail("replay");
    }
    // v2: sha256(body-or-url) appended to the string-to-sign (body bytes when
    // present, otherwise the path+query as the URL payload).
    let body_or_url = if req.body.is_empty() {
        let target = if req.query.is_empty() {
            req.path.clone()
        } else {
            format!("{}?{}", req.path, req.query)
        };
        hex::encode(Sha256::digest(target.as_bytes()))
    } else {
        hex::encode(Sha256::digest(&req.body))
    };
    let v1 = format!("{}\n{}\n{}\n{}", req.method, req.path, t, n);
    let v2 = format!("{}\n{}", v1, body_or_url);
    let sig_v1 = hex::encode(hmac_sha256(state.token.as_bytes(), v1.as_bytes()));
    let sig_v2 = hex::encode(hmac_sha256(state.token.as_bytes(), v2.as_bytes()));
    if s == sig_v1 {
        // v1 accepted with the ±120s window already enforced above.
    } else if s == sig_v2 {
        // v2 is stricter: outside ±60s the rejection NAMES the cause
        // (BRIDGE-API v2 wire notes — clock-skew).
        if delta > crate::HMAC_SKEW_V2_SECS {
            return auth_fail("clock-skew");
        }
    } else {
        // Signature mismatch with fresh time+nonce: the token defines the
        // signature, so the contract's named cause is bad-token.
        return auth_fail("bad-token");
    }
    // R9-8: a successful authentication resets the peer's failure counter —
    // only consecutive failures within the window escalate to a ban.
    if counts {
        state.auth.record_success(&peer);
    }

    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/ping") => (
            200,
            serde_json::json!({
                "ok": true,
                "proto": BRIDGE_PROTO,
                "app": crate::APP_NAME,
                "version": crate::APP_VERSION,
                // R10: honest hidden/tray state — the extension popup reads
                // this to distinguish "running" from "running hidden".
                "hidden": state
                    .tray_hidden
                    .load(std::sync::atomic::Ordering::SeqCst),
            }),
        ),
        ("GET", "/queue") => {
            // O-8: optional search params over the same queue shape. Malformed
            // numeric params are named 400s; an unknown state value simply
            // matches nothing (the vocabulary is the queue's own state strings).
            let mut q = SearchQuery::default();
            let mut bad: Option<&'static str> = None;
            if let Some(x) = get_query(&req.query, "q") {
                let x = percent_decode(&x);
                if !x.is_empty() {
                    q.q = Some(x);
                }
            }
            if let Some(x) = get_query(&req.query, "category") {
                let x = percent_decode(&x);
                if !x.is_empty() {
                    q.category = Some(x);
                }
            }
            if let Some(x) = get_query(&req.query, "tag") {
                let x = percent_decode(&x);
                if !x.is_empty() {
                    q.tag = Some(x);
                }
            }
            if let Some(x) = get_query(&req.query, "min_size") {
                if !x.is_empty() {
                    match x.parse::<u64>() {
                        Ok(n) => q.min_size = Some(n),
                        Err(_) => bad = Some("bad-min-size"),
                    }
                }
            }
            if bad.is_none() {
                if let Some(x) = get_query(&req.query, "max_size") {
                    if !x.is_empty() {
                        match x.parse::<u64>() {
                            Ok(n) => q.max_size = Some(n),
                            Err(_) => bad = Some("bad-max-size"),
                        }
                    }
                }
            }
            if let Some(x) = get_query(&req.query, "state") {
                let x = percent_decode(&x);
                if !x.is_empty() {
                    q.state = Some(x.to_ascii_lowercase());
                }
            }
            // R9 cycle-2: the additive O-8 surface — sort/dir/limit/offset/
            // ids. Every param is optional; when ALL of them are absent the
            // query below carries None for each new field, so the engine
            // answers exactly the legacy shape (same envelope, same item
            // order — pinned by tests/bridge_gate.rs queue_legacy_shape_
            // unchanged). Unknown sort/dir words and malformed numbers are
            // named 400s; ids is the pipe-separated multi-id list whose
            // given order the engine preserves verbatim.
            if bad.is_none() {
                if let Some(x) = get_query(&req.query, "sort") {
                    let x = x.to_ascii_lowercase();
                    if !x.is_empty() {
                        q.sort = match x.as_str() {
                            "name" => Some(SortKey::Name),
                            "state" => Some(SortKey::State),
                            "size" => Some(SortKey::Size),
                            "progress" => Some(SortKey::Progress),
                            "speed" => Some(SortKey::Speed),
                            "position" => Some(SortKey::Position),
                            _ => {
                                bad = Some("bad-sort");
                                None
                            }
                        };
                    }
                }
            }
            if bad.is_none() {
                if let Some(x) = get_query(&req.query, "dir") {
                    let x = x.to_ascii_lowercase();
                    if !x.is_empty() {
                        q.dir = match x.as_str() {
                            "asc" => Some(Dir::Asc),
                            "desc" => Some(Dir::Desc),
                            _ => {
                                bad = Some("bad-dir");
                                None
                            }
                        };
                    }
                }
            }
            if bad.is_none() {
                if let Some(x) = get_query(&req.query, "limit") {
                    if !x.is_empty() {
                        match x.parse::<usize>() {
                            Ok(n) => q.limit = Some(n),
                            Err(_) => bad = Some("bad-limit"),
                        }
                    }
                }
            }
            if bad.is_none() {
                if let Some(x) = get_query(&req.query, "offset") {
                    if !x.is_empty() {
                        match x.parse::<usize>() {
                            Ok(n) => q.offset = Some(n),
                            Err(_) => bad = Some("bad-offset"),
                        }
                    }
                }
            }
            if bad.is_none() {
                if let Some(x) = get_query(&req.query, "ids") {
                    let x = percent_decode(&x);
                    if !x.is_empty() {
                        let ids: Vec<String> = x
                            .split('|')
                            .filter(|s| !s.is_empty())
                            .map(String::from)
                            .collect();
                        if !ids.is_empty() {
                            q.ids = Some(ids);
                        }
                    }
                }
            }
            if let Some(name) = bad {
                return (400, jerr(name));
            }
            (200, state.engine.queue_json_filtered(Some(&q)))
        }
        ("POST", "/add") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(url) = v.get("url").and_then(|x| x.as_str()) else {
                return (
                    400,
                    serde_json::json!({"ok": false, "error": "missing-url"}),
                );
            };
            let kind = v.get("kind").and_then(|x| x.as_str()).unwrap_or("link");
            if !matches!(kind, "link" | "video" | "torrent" | "magnet" | "page") {
                return (
                    409,
                    serde_json::json!({"ok": false, "error": "unsupported-kind"}),
                );
            }
            // R8: the duplicate policy — an explicit body "policy" wins over
            // the live settings value; both go through DuplicatePolicy::parse
            // so an unknown word is a named 400 (never a silent allow).
            let policy = match route_policy(state, v.get("policy")) {
                Ok(p) => p,
                Err((code, body)) => return (code, body),
            };
            // Bridge-level in-flight guard (pre-R8 wire law, still pinned by
            // bridge_gate): an ACTIVE twin is ALWAYS a 409 conflict. The
            // policy decides the fate of every other twin state through
            // add_checked below (ask refuses, resume reuses a Done twin,
            // numbered/allow add).
            {
                let items = state.engine.items.lock().unwrap();
                if items
                    .iter()
                    .any(|i| i.url == url && i.state == State::Active)
                {
                    return (
                        409,
                        serde_json::json!({"ok": false, "error": "already-in-queue"}),
                    );
                }
            }
            let name = v
                .get("name")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string());
            // O-10 additive optional keys (cycle-3): "mirrors" (failover
            // chain, tried after the primary), "username"/"password" (HTTP
            // auth). Credentials ride the local signed bridge ONLY — they
            // live in DownloadOptions in memory and are handed to the
            // downloader; the bridge MUST NOT echo the password in any
            // response or log line (no-echo law — pinned by a wire test in
            // tests/honesty_gate.rs). The response below carries id/position
            // only, and engine events log ids — never bodies, never secrets.
            let mirrors = v
                .get("mirrors")
                .and_then(|x| x.as_array())
                .map(|a| str_vec(a))
                .unwrap_or_default();
            let username = v.get("username").and_then(|x| x.as_str()).map(String::from);
            let password = v.get("password").and_then(|x| x.as_str()).map(String::from);
            // R8-2 wiring: optional "stop_keep": true opts this item into the
            // engine's OnStop::FinalizePartial — meaningful only for unknown-
            // length single streams (the engine names the ignored case in the
            // attempt trail for ranged/known-size downloads).
            let on_stop = if v.get("stop_keep").and_then(|x| x.as_bool()) == Some(true) {
                crate::httpdl::OnStop::FinalizePartial
            } else {
                crate::httpdl::OnStop::ResumeDefault
            };
            // R9 cycle-2: optional per-download extras. "headers" is an
            // object of name→value strings; "cookies" is the cookie-entry
            // array (same wire shape as /cookies/add). They ride the engine's
            // add_checked_with path — stored per item and stamped into every
            // spawn/resume of THIS download only (the shared jar is untouched,
            // the queue JSON never echoes them — no-echo law). Absent keys add
            // nothing; wrong shapes are named 400s, never guessed around.
            let headers = match v.get("headers") {
                None | Some(Value::Null) => Vec::new(),
                Some(Value::Object(m)) => {
                    let mut out: Vec<(String, String)> = Vec::with_capacity(m.len());
                    for (k, val) in m {
                        match val.as_str() {
                            Some(s) => out.push((k.clone(), s.to_string())),
                            None => {
                                return (400, jerr("bad-headers (object of name→value strings)"))
                            }
                        }
                    }
                    out
                }
                Some(_) => return (400, jerr("bad-headers (object of name→value strings)")),
            };
            let cookies = match v.get("cookies") {
                None | Some(Value::Null) => Vec::new(),
                Some(Value::Array(a)) => match cookie_entries_from_json(a) {
                    Some(c) => c,
                    None => return (400, jerr("bad-cookie-entry")),
                },
                Some(_) => return (400, jerr("bad-cookie-entry")),
            };
            // R9 cycle-3: optional per-download "proxy_url" override. Absent
            // or null = the engine's own default (the per-add proxy path
            // treats None as engine-default); a string is validated HERE —
            // BEFORE the item is created, so a bad proxy never enters the
            // queue (named 400 bad-proxy, no echo of the URL). The value is
            // handed to the downloader in memory only: the response and the
            // queue JSON never carry it (no-echo law).
            let proxy_url = match v.get("proxy_url") {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) => match proxy_override_err(s) {
                    Some(e) => return (400, jerr(&e)),
                    None => Some(s.clone()),
                },
                Some(_) => return (400, jerr("bad-proxy (expected a string or null)")),
            };
            // R9-2 wire law (live-run L51 defect fix): "allow_html": true is
            // the documented opt-in that bypasses the web-page guard for THIS
            // download — the route never parsed it and the guard refused even
            // WITH the opt-in. The flag rides the DownloadOptions to the
            // spawn (and is stamped per item for resumes, the same law as the
            // per-item headers/cookies). Absent/false = the guard stays armed.
            let allow_html = v
                .get("allow_html")
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            // R10: "queue": true = add WITHOUT starting (the popup's "Add to
            // queue" button becomes real — the item lands paused instead of
            // silently running like a plain add). Implemented via the
            // engine's pause_one so the worker exits through its own stop
            // flag and the item settles in Paused with its journal intact.
            let start_paused = v.get("queue").and_then(|x| x.as_bool()).unwrap_or(false);
            // R10: optional "srt" sidecar — {"name": str, "content": str}.
            // The extension reads the real subtitle file and sends its
            // CONTENT; the engine writes it beside the downloads BEFORE the
            // response is sent. Wrong shape = named 400 (never a silent
            // drop — the old filename-only behavior was a dead end).
            let srt = match v.get("srt") {
                None | Some(Value::Null) => None,
                Some(s) => {
                    let name = s.get("name").and_then(|x| x.as_str()).unwrap_or("subtitle");
                    let content = match s.get("content").and_then(|x| x.as_str()) {
                        Some(c) => c,
                        None => {
                            return (
                                400,
                                jerr("bad-srt (expected {\"name\": str, \"content\": str})"),
                            )
                        }
                    };
                    Some((name.to_string(), content.to_string()))
                }
            };
            let opts = DownloadOptions {
                mirrors,
                username,
                password,
                on_stop,
                allow_html,
                ..DownloadOptions::default()
            };
            match state.engine.add_checked_with_proxy(
                url.to_string(),
                name,
                "main".into(),
                opts,
                policy,
                headers,
                cookies,
                proxy_url,
            ) {
                Ok(id) => {
                    // R10: the .srt sidecar is written BEFORE the response —
                    // a failed write is a named 400 (the caller knows the
                    // subtitle did NOT land on disk; no fake ok).
                    let srt_path = match &srt {
                        Some((n, c)) => match state.engine.write_sidecar_srt(n, c) {
                            Ok(p) => Some(p),
                            Err(e) => {
                                let _ = state.engine.pause_one(&id); // don't start a download whose companion write failed
                                return (400, jerr(&e));
                            }
                        },
                        None => None,
                    };
                    // R10: queue:true — pause the fresh item (paused:true is
                    // echoed so the caller can render the honest state).
                    let paused = if start_paused {
                        state.engine.pause_one(&id).is_ok()
                    } else {
                        false
                    };
                    let position = {
                        let items = state.engine.items.lock().unwrap();
                        items
                            .iter()
                            .position(|i| i.id == id)
                            .map(|p| p + 1)
                            .unwrap_or(0)
                    };
                    (
                        200,
                        serde_json::json!({
                            "ok": true,
                            "id": id,
                            "position": position,
                            "paused": paused,
                            "srt": srt_path,
                        }),
                    )
                }
                // R8: a refused duplicate is a real 409 whose body is the
                // engine refusal's own Serialize shape
                // ({code:"duplicate",existing_id,policy}) plus the bridge's
                // standard ok:false marker.
                Err(refusal) => refusal_response(&refusal),
            }
        }
        ("POST", "/add-batch") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(template) = v.get("url_template").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-url-template"));
            };
            let placeholder = match v.get("placeholder").and_then(|x| x.as_str()) {
                None => return (400, jerr("missing-placeholder (expected * | n | a)")),
                Some("*") => crate::batch::Placeholder::Asterisk,
                Some("n") => crate::batch::Placeholder::NumBraces,
                Some("a") => crate::batch::Placeholder::AlphaBraces,
                Some(other) => {
                    return (
                        400,
                        jerr(&format!(
                            "unknown-placeholder: {other} (expected * | n | a)"
                        )),
                    )
                }
            };
            let Some(from) = v.get("from").and_then(|x| x.as_u64()) else {
                return (400, jerr("bad-from (unsigned integer)"));
            };
            let Some(to) = v.get("to").and_then(|x| x.as_u64()) else {
                return (400, jerr("bad-to (unsigned integer)"));
            };
            let step = v.get("step").and_then(|x| x.as_u64()).unwrap_or(1);
            let pad_width = match v.get("pad_width") {
                None | Some(Value::Null) => 0usize,
                Some(x) => match x.as_u64() {
                    Some(n) => n as usize,
                    None => return (400, jerr("bad-pad-width (unsigned integer)")),
                },
            };
            // BatchSpec carries no Default by design (a hidden default could
            // hide a step of 0) — every field is built explicitly here.
            let spec = crate::batch::BatchSpec {
                template: template.to_string(),
                placeholder,
                from,
                to,
                step,
                pad_width,
            };
            let urls = match crate::batch::expand(&spec) {
                Ok(u) => u,
                // Named expansion refusals (cap, inverted range, step 0, no
                // placeholder) ride verbatim — they already name the numbers.
                Err(e) => return (400, jerr(&e)),
            };
            // Deliberate Allow: one expansion may legitimately repeat a URL,
            // so the settings policy does not apply inside a batch. Display
            // names come from the URL's last path segment (the engine falls
            // back to its own probe name when a segment is empty).
            let mut ids = Vec::with_capacity(urls.len());
            for u in urls {
                let name = derive_url_name(&u);
                match state.engine.add_checked(
                    u,
                    name,
                    "main".into(),
                    DownloadOptions::default(),
                    DuplicatePolicy::Allow,
                ) {
                    Ok(id) => ids.push(id),
                    // Allow never refuses (engine contract); reaching this
                    // arm would break that contract — named, never swallowed.
                    Err(refusal) => return refusal_response(&refusal),
                }
            }
            let count = ids.len();
            (
                200,
                serde_json::json!({"ok": true, "ids": ids, "count": count}),
            )
        }
        ("GET", "/stats") => {
            // R8-4: the engine's raw stats — REAL session outcomes plus a
            // LIVE list breakdown. No ok-wrapper, no invented keys.
            (200, state.engine.stats_json())
        }
        ("GET", "/log") => {
            // R9-4: incremental structured-log surface over the engine's
            // event ring. `since` = last seen seq (default 0 = everything in
            // the ring); `level` = minimum severity filter
            // (debug|info|warning|critical, unknown is a named 400);
            // `limit` caps the response to the most recent matches
            // (default 200). Values never include secrets (no-echo law).
            let mut since: u64 = 0;
            let mut level_min: Option<crate::engine::Level> = None;
            let mut limit: usize = 200;
            let mut bad: Option<&'static str> = None;
            if let Some(x) = get_query(&req.query, "since") {
                if !x.is_empty() {
                    match x.parse::<u64>() {
                        Ok(n) => since = n,
                        Err(_) => bad = Some("bad-since"),
                    }
                }
            }
            if bad.is_none() {
                if let Some(x) = get_query(&req.query, "level") {
                    let x = x.to_ascii_lowercase();
                    if !x.is_empty() {
                        level_min = match x.as_str() {
                            "debug" => Some(crate::engine::Level::Debug),
                            "info" => Some(crate::engine::Level::Info),
                            "warning" => Some(crate::engine::Level::Warning),
                            "critical" => Some(crate::engine::Level::Critical),
                            _ => None,
                        };
                        if level_min.is_none() {
                            bad = Some("bad-level");
                        }
                    }
                }
            }
            if bad.is_none() {
                if let Some(x) = get_query(&req.query, "limit") {
                    if !x.is_empty() {
                        match x.parse::<usize>() {
                            Ok(n) => limit = n,
                            Err(_) => bad = Some("bad-limit"),
                        }
                    }
                }
            }
            if let Some(b) = bad {
                return (400, serde_json::json!({"ok": false, "error": b}));
            }
            let events = state.engine.log_since(since, level_min, limit);
            (
                200,
                serde_json::json!({
                    "ok": true,
                    "events": events,
                }),
            )
        }
        ("GET", "/sync") => {
            // R9-5 delta surface: `rid` = the client's cursor (default 0 = a
            // joining client → the honest FULL fallback). The engine's own
            // JSON rides VERBATIM (rid/full/items/removed/server_state) — the
            // bridge adds nothing, invents nothing.
            let mut rid: u64 = 0;
            if let Some(x) = get_query(&req.query, "rid") {
                if !x.is_empty() {
                    match x.parse::<u64>() {
                        Ok(n) => rid = n,
                        Err(_) => return (400, jerr("bad-rid")),
                    }
                }
            }
            (200, state.engine.sync_delta(rid))
        }
        ("POST", "/inspect") => {
            // R9-9 read-only probe of a URL — never writes files, never
            // creates staging/journals, never spawns workers. The url is
            // required non-empty; on probe failure the engine's honest
            // probe-ladder error text rides verbatim as the named 400.
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(url) = v
                .get("url")
                .and_then(|x| x.as_str())
                .filter(|s| !s.is_empty())
            else {
                return (400, jerr("missing-url"));
            };
            match state.engine.inspect(url) {
                Ok(info) => (200, info),
                Err(e) => (400, jerr(&e)),
            }
        }
        ("GET", "/cookies") => {
            // R9-1 shared persistent jar read. The engine masks every value
            // with the fixed "***" (no-echo law) — the response rides
            // verbatim; the bridge adds nothing.
            (200, state.engine.cookies_list())
        }
        ("POST", "/cookies/add") => {
            // R9-1 jar push. The entries array is required and non-empty;
            // each entry needs name/value/domain/path (expires_unix/frozen
            // optional) — anything else is a named 400, never a silent
            // partial add. Values never appear in responses or log lines
            // (no-echo law).
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(entries) = v
                .get("cookies")
                .and_then(|x| x.as_array())
                .filter(|a| !a.is_empty())
            else {
                return (400, jerr("missing-cookies"));
            };
            let Some(parsed) = cookie_entries_from_json(entries) else {
                return (400, jerr("bad-cookie-entry"));
            };
            (200, state.engine.cookies_add(parsed))
        }
        ("POST", "/cookies/remove") => {
            // R9-1 jar remove: every (name, domain) entry goes. Both keys are
            // required and named individually when missing.
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(name) = v.get("name").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-name"));
            };
            let Some(domain) = v.get("domain").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-domain"));
            };
            (200, state.engine.cookies_remove(name, domain))
        }
        ("POST", "/pause-all") => {
            state.engine.pause_all();
            (200, serde_json::json!({"ok": true}))
        }
        // R10: the extension popup's EXIT button — the signed graceful exit.
        // Order matters and is the law: (1) every live worker is signalled
        // through pause_all so mid-flight items land Paused with their
        // journals intact (the R9-11 checkpoint discipline), (2) the exit
        // switch is set, (3) the CLI main loop (which owns the server)
        // observes it, closes the listener and exits 0. This route NEVER
        // kills the process itself — killing is the main loop's job.
        ("POST", "/app/exit") => {
            state.engine.pause_all();
            state.engine.log_event(
                "sys",
                crate::engine::Level::Info,
                crate::engine::Topic::Engine,
                None,
                "/app/exit — graceful shutdown requested by the bridge",
            );
            state.request_exit();
            (200, serde_json::json!({"ok": true, "exiting": true}))
        }
        ("POST", "/resume-all") => {
            state.engine.resume_all();
            (200, serde_json::json!({"ok": true}))
        }
        ("POST", "/adopt") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let path = v.get("path").and_then(|x| x.as_str()).unwrap_or("");
            if path.is_empty() {
                return (
                    400,
                    serde_json::json!({"ok": false, "error": "missing-path"}),
                );
            }
            let src = v
                .get("sourceUrl")
                .and_then(|x| x.as_str())
                .map(|st| st.to_string());
            match state.engine.adopt(path, src) {
                Ok(id) => (200, serde_json::json!({"ok": true, "id": id})),
                Err(e) => (404, serde_json::json!({"ok": false, "error": e})),
            }
        }
        ("GET", "/rss/check") => {
            // The kit UI's real call (app.js:1010). Truth law: this baseline has
            // NO RSS feed store yet — the endpoint is wired and answers, and the
            // answer names exactly what is missing (Phase 3 lands the store).
            (
                200,
                serde_json::json!({
                    "ok": true,
                    "engine": crate::APP_VERSION,
                    "checked": true,
                    "rss_feeds_registered": 0,
                    "note": "endpoint wired; RSS feed store not built in this baseline (Phase 3) — the fetch+parse engine paths exist and are test-covered",
                }),
            )
        }
        ("POST", p) if p.starts_with("/remove/") => {
            let id = path_only_after(p, "/remove/");
            let scope = get_query(&req.query, "scope").unwrap_or_else(|| "both".into());
            let sc = match scope.as_str() {
                "list" => RemoveScope::ListOnly,
                "files" => RemoveScope::FilesOnly,
                _ => RemoveScope::Both,
            };
            match state.engine.remove(&id, sc) {
                Ok(()) => (200, serde_json::json!({"ok": true})),
                Err(e) => (404, serde_json::json!({"ok": false, "error": e})),
            }
        }
        ("GET", "/categories") => {
            let s = state.settings.lock().unwrap();
            let cats: Vec<Value> = s
                .categories
                .iter()
                .map(|c| {
                    serde_json::json!({
                        "name": c.name,
                        "parent": c.parent,
                        "save_path": c.save_path,
                        "auto_tmm": c.auto_tmm,
                    })
                })
                .collect();
            (
                200,
                serde_json::json!({
                    "ok": true,
                    "categories": cats,
                    "save_roots": s.save_roots,
                }),
            )
        }
        ("POST", "/categories/add") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(name) = v
                .get("name")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string())
            else {
                return (400, jerr("missing-name"));
            };
            if let Err(e) = crate::organize::validate_category_name(&name) {
                return (400, jerr(&e));
            }
            let parent = v
                .get("parent")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string());
            let save_path = v
                .get("save_path")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string());
            let auto_tmm = v.get("auto_tmm").and_then(|x| x.as_bool()).unwrap_or(false);
            let cfg = crate::settings::CategoryCfg {
                name: name.clone(),
                parent,
                save_path,
                auto_tmm,
            };
            let mut next = state.settings.lock().unwrap().clone();
            // Uniqueness mirrors the tree rules: exact (case-sensitive) names.
            if next.categories.iter().any(|c| c.name == cfg.name) {
                return (400, jerr("duplicate-category"));
            }
            // Validate over the NEW set before committing (no half-mutation).
            let mut new_set = next.categories.clone();
            new_set.push(cfg.clone());
            if let Err(e) = crate::organize::validate_category_tree(&new_set) {
                return (400, jerr(&e));
            }
            if cfg.save_path.is_some() {
                if let Err(e) = crate::organize::validate_save_path(&cfg, &next) {
                    return (400, jerr(&e));
                }
            }
            next.categories = new_set;
            // Commit law (cycle-2, reviewer debt): clone → validate (above) →
            // persist → bridge copy → engine snapshot. A persist failure is a
            // 500 and NOTHING mutated anywhere — memory follows disk, never
            // leads it (the old code kept the tree in memory after a failed
            // save; proven-unchanged now in tests/commit_gate.rs).
            if let Err(e) = state.commit_settings(next) {
                return (500, jerr(&e));
            }
            state.engine.log("sys", &format!("category added: {name}"));
            (200, serde_json::json!({"ok": true}))
        }
        ("POST", "/categories/update") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(name) = v.get("name").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-name"));
            };
            let mut next = state.settings.lock().unwrap().clone();
            let mut new_cats = next.categories.clone();
            // Apply the field updates in a scoped block so the mutable borrow
            // ends before the whole-tree validation below.
            let (needs_path_check, cfg_check) = {
                let Some(cfg) = new_cats.iter_mut().find(|c| c.name == name) else {
                    return (404, jerr("category-not-found"));
                };
                // Absent key = keep current; present null = clear (honest
                // mirror of the add route's optionality).
                if let Some(sp) = v.get("save_path") {
                    cfg.save_path = sp.as_str().map(|s| s.to_string());
                }
                if let Some(at) = v.get("auto_tmm") {
                    if let Some(b) = at.as_bool() {
                        cfg.auto_tmm = b;
                    }
                }
                (cfg.save_path.is_some(), cfg.clone())
            };
            if let Err(e) = crate::organize::validate_category_tree(&new_cats) {
                return (400, jerr(&e));
            }
            if needs_path_check {
                if let Err(e) = crate::organize::validate_save_path(&cfg_check, &next) {
                    return (400, jerr(&e));
                }
            }
            next.categories = new_cats;
            // Commit law (cycle-2, reviewer debt): nothing mutates unless the
            // persist succeeded (see /categories/add).
            if let Err(e) = state.commit_settings(next) {
                return (500, jerr(&e));
            }
            state
                .engine
                .log("sys", &format!("category updated: {name}"));
            (200, serde_json::json!({"ok": true}))
        }
        ("POST", "/categories/remove") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(name) = v.get("name").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-name"));
            };
            let force = v.get("force").and_then(|x| x.as_bool()).unwrap_or(false);
            {
                let s = state.settings.lock().unwrap();
                if crate::organize::find_category(&s.categories, name).is_none() {
                    return (404, jerr("category-not-found"));
                }
            }
            // Items carrying this category (exact label match — labels are set
            // only through the validated /items/category route).
            let carriers: Vec<String> = {
                let items = state.engine.items.lock().unwrap();
                items
                    .iter()
                    .filter(|i| i.category.as_deref() == Some(name))
                    .map(|i| i.id.clone())
                    .collect()
            };
            if !carriers.is_empty() && !force {
                // H-6 confirm law: a category that still carries items is never
                // deleted silently — the caller must send force=true.
                return (
                    409,
                    serde_json::json!({
                        "ok": false,
                        "error": "category-has-items",
                        "count": carriers.len(),
                    }),
                );
            }
            // Validate the POST-REMOVAL tree on a CLONE before touching anything:
            // removing a parent that still has children is refused with the tree
            // intact (reviewer MAJOR fix — see the commit block below).
            let mut next = state.settings.lock().unwrap().clone();
            let new_set = {
                match next.categories.iter().position(|c| c.name == name) {
                    Some(pos) => {
                        let mut set = next.categories.clone();
                        set.remove(pos);
                        set
                    }
                    None => return (404, jerr("category-not-found")),
                }
            };
            if let Err(e) = crate::organize::validate_category_tree(&new_set) {
                return (400, jerr(&e));
            }
            // Validation passed on the CLONE — only now may anything mutate.
            // (Reviewer MAJOR fix: the old order wiped labels and removed from
            // the live tree BEFORE validating, so a child-references-removed-
            // parent failure half-mutated and bricked the tree until restart.)
            // Commit law (cycle-2, reviewer debt): the disk document is the
            // commit point — the item labels are wiped only AFTER a successful
            // persist+commit, so a save failure leaves EVERYTHING unchanged.
            next.categories = new_set;
            if let Err(e) = state.commit_settings(next) {
                return (500, jerr(&e));
            }
            if force {
                let mut items = state.engine.items.lock().unwrap();
                for i in items.iter_mut() {
                    if i.category.as_deref() == Some(name) {
                        i.category = None;
                    }
                }
            }
            state.engine.log(
                "sys",
                &format!(
                    "category removed: {name} (force={force}, uncategorized {})",
                    carriers.len()
                ),
            );
            (
                200,
                serde_json::json!({
                    "ok": true,
                    "uncategorized": if force { carriers.len() } else { 0 },
                }),
            )
        }
        ("POST", "/items/category") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(id) = v.get("id").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-id"));
            };
            // "category" absent or null both mean: uncategorize (honest).
            let category = v
                .get("category")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string());
            let snap = state.settings.lock().unwrap().clone();
            let outcome = match state.engine.set_category(id, category, &snap) {
                Ok(o) => o,
                Err(e) => return (named_err_code(&e), jerr(&e)),
            };
            if outcome.ask_move && v.get("move").and_then(|x| x.as_bool()).unwrap_or(false) {
                return match state.engine.move_item_file(id, &snap) {
                    Ok(Some(new_dest)) => (
                        200,
                        serde_json::json!({"ok": true, "ask_move": true, "moved_to": new_dest}),
                    ),
                    // Honest nothing-to-move: the relabel stands, no fake path.
                    Ok(None) => (
                        200,
                        serde_json::json!({"ok": true, "ask_move": true, "moved": false}),
                    ),
                    // The relabel stands; only the move failed — named honestly.
                    Err(e) => (500, jerr(&e)),
                };
            }
            (
                200,
                serde_json::json!({"ok": true, "ask_move": outcome.ask_move}),
            )
        }
        ("POST", "/items/tags") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(id) = v.get("id").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-id"));
            };
            // Both arrays must carry plain strings: a non-string entry would be
            // silently dropped, so the route refuses with a named 400 instead
            // and the reported counts stay honest (reviewer fix).
            let read_tags = |key: &str| -> Result<Option<Vec<String>>, ()> {
                match v.get(key) {
                    None => Ok(None),
                    Some(Value::Array(entries)) => {
                        let mut out = Vec::with_capacity(entries.len());
                        for t in entries {
                            out.push(t.as_str().ok_or(())?.to_string());
                        }
                        Ok(Some(out))
                    }
                    Some(_) => Err(()), // present but not an array
                }
            };
            let (add, remove) = match (read_tags("add"), read_tags("remove")) {
                (Ok(a), Ok(r)) => (a, r),
                _ => return (400, jerr("bad-tags-payload")),
            };
            if add.is_none() && remove.is_none() {
                return (400, jerr("missing-tags"));
            }
            let mut added = 0usize;
            let mut removed = 0usize;
            if let Some(list) = add {
                match state.engine.add_tags(id, &list) {
                    Ok(n) => added = n,
                    Err(e) => return (named_err_code(&e), jerr(&e)),
                }
            }
            if let Some(list) = remove {
                match state.engine.remove_tags(id, &list) {
                    Ok(n) => removed = n,
                    Err(e) => return (named_err_code(&e), jerr(&e)),
                }
            }
            (
                200,
                serde_json::json!({"ok": true, "added": added, "removed": removed}),
            )
        }
        ("POST", "/items/url") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(id) = v.get("id").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-id"));
            };
            let Some(url) = v.get("url").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-url"));
            };
            // R8-8: an ACTIVE item keeps its URL on the list (its worker owns
            // it) and the change parks in the live mailbox; any other state
            // is rewritten in place. Engine named errors map like every other
            // engine-backed route (404 id / 400 validation).
            match state.engine.request_url_change(id, url) {
                Ok(()) => (200, serde_json::json!({"ok": true, "id": id})),
                Err(e) => (named_err_code(&e), jerr(&e)),
            }
        }
        ("POST", "/items/name") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(id) = v.get("id").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-id"));
            };
            let Some(name) = v.get("name").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-name"));
            };
            // R8-6: display-name rename ONLY — files on disk are untouched.
            match state.engine.set_name(id, name) {
                Ok(()) => (200, serde_json::json!({"ok": true, "id": id})),
                Err(e) => (named_err_code(&e), jerr(&e)),
            }
        }
        ("POST", "/items/remove") => {
            // The #dlg-delete contract over the wire: three honest scopes.
            // ListOnly drops the record (it lands in the 5s trash, H-1);
            // FilesOnly deletes the file and keeps the record as Missing;
            // Both deletes the file AND the record (trash keeps it for undo).
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(id) = v.get("id").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-id"));
            };
            let scope = match v.get("scope").and_then(|x| x.as_str()) {
                Some("list-only") | None => crate::engine::RemoveScope::ListOnly,
                Some("files-only") => crate::engine::RemoveScope::FilesOnly,
                Some("both") => crate::engine::RemoveScope::Both,
                Some(other) => {
                    return (
                        400,
                        jerr(&format!(
                            "bad-scope: {other} (expected list-only | files-only | both)"
                        )),
                    )
                }
            };
            let now = now_secs();
            match state.engine.remove(id, scope) {
                Ok(()) => {
                    let trash = state.engine.trash_list(now);
                    let scope_name = match scope {
                        crate::engine::RemoveScope::ListOnly => "list-only",
                        crate::engine::RemoveScope::FilesOnly => "files-only",
                        crate::engine::RemoveScope::Both => "both",
                    };
                    (
                        200,
                        serde_json::json!({
                            "ok": true,
                            "scope": scope_name,
                            "trash_size": trash.len(),
                        }),
                    )
                }
                Err(e) => (named_err_code(&e), jerr(&e)),
            }
        }
        ("GET", "/a72list") => {
            // R8 ef2 interop: ?format=ef2 exports the same list as minimal
            // .ef2 blocks. Honest limits, documented: A72 records carry no
            // referer/cookie/user-agent, so none is invented (URL-only), and
            // every state is exported as-is (an adopted item without a
            // sourceUrl yields an empty url line whose re-import is refused
            // by name — never silently repaired here).
            if let Some(fmt) = get_query(&req.query, "format").filter(|s| !s.is_empty()) {
                if fmt != "ef2" {
                    return (400, jerr(&format!("unknown-format: {fmt} (expected ef2)")));
                }
                let urls: Vec<String> = {
                    let items = state.engine.items.lock().unwrap();
                    items.iter().map(|i| i.url.clone()).collect()
                };
                let count = urls.len();
                let document = crate::ef2::export_ef2(&urls);
                return (
                    200,
                    serde_json::json!({
                        "ok": true,
                        "format": "ef2",
                        "count": count,
                        // The bridge's one wire style is JSON, so the ef2
                        // text rides as a string field — honest about the type.
                        "document": document,
                    }),
                );
            }
            // O-3 export. The document rides inside the standard ok-wrapper as
            // `document` (verbatim a72list JSON) plus its version and item count.
            let count = state.engine.items.lock().unwrap().len();
            match state.engine.export_a72list() {
                Ok(doc) => match serde_json::from_str::<Value>(&doc) {
                    Ok(document) => (
                        200,
                        serde_json::json!({
                            "ok": true,
                            "version": crate::listio::A72LIST_VERSION,
                            "count": count,
                            "document": document,
                        }),
                    ),
                    Err(_) => (500, jerr("export-encode-failed")),
                },
                Err(e) => (500, jerr(&e)),
            }
        }
        ("POST", "/a72list") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(list) = v.get("list").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-list"));
            };
            let replace = v.get("replace").and_then(|x| x.as_bool()).unwrap_or(false);
            match state.engine.import_a72list(list, replace) {
                Ok((imported, skipped)) => (
                    200,
                    serde_json::json!({"ok": true, "imported": imported, "skipped": skipped}),
                ),
                Err(e) => (400, jerr(&e)),
            }
        }
        ("POST", "/a72list/import-ef2") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(text) = v.get("text").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-text"));
            };
            // Named import refusals carry line numbers — ride verbatim.
            let entries = match crate::ef2::import_ef2(text) {
                Ok(e) => e,
                Err(e) => return (400, jerr(&e)),
            };
            let policy = match route_policy(state, None) {
                Ok(p) => p,
                Err((code, body)) => return (code, body),
            };
            let mut added: Vec<String> = Vec::with_capacity(entries.len());
            let mut refused: Vec<Value> = Vec::new();
            let mut headers_dropped = 0usize;
            for entry in entries {
                // Truth law (explicit disclosure): the add path carries no
                // referer/cookie/user-agent yet, so an entry that brought one
                // has those headers DROPPED — counted per entry and named in
                // the response, never silently discarded.
                if entry.referer.is_some() || entry.cookie.is_some() || entry.user_agent.is_some() {
                    headers_dropped += 1;
                }
                // filename (when present) becomes the display name.
                match state.engine.add_checked(
                    entry.url,
                    entry.filename,
                    "main".into(),
                    DownloadOptions::default(),
                    policy,
                ) {
                    Ok(id) => added.push(id),
                    Err(refusal) => refused.push(
                        serde_json::to_value(&refusal)
                            .unwrap_or_else(|_| serde_json::json!({"code": "duplicate"})),
                    ),
                }
            }
            let count = added.len();
            let mut body = serde_json::json!({
                "ok": true,
                "added": added,
                "count": count,
                "headers_dropped": headers_dropped,
                "note": "AFRAIM72 add does not carry referer/cookie/user-agent headers yet — imported URL-only",
            });
            // Refusals appear ONLY when the live settings policy actually
            // refused one (ask on a duplicate twin) — the same
            // keys-only-when-real law as the queue provenance fields.
            if !refused.is_empty() {
                body["refused"] = Value::Array(refused);
            }
            (200, body)
        }
        // ---- RSS auto-rules (H-8) — the bridge owns the rules store ----
        ("GET", "/rss/rules") => {
            let Some(store) = &state.rules_store else {
                return (500, jerr("rss-rules-store-not-configured"));
            };
            let rules = match store.load() {
                Ok(r) => r,
                Err(e) => return (500, jerr(&e)),
            };
            let out: Vec<Value> = rules
                .iter()
                .map(|r| {
                    serde_json::json!({
                        "name": r.name,
                        "feed_url": r.feed_url,
                        "season": r.season,
                        "episode": r.episode,
                        "must_contain": r.must_contain,
                        "must_not_contain": r.must_not_contain,
                        "category": r.category,
                        "queue": r.queue,
                        "save_path": r.save_path,
                        "enabled": r.enabled,
                        // Seen COUNT only — the full link list stays on disk,
                        // not on the wire; the cap is part of the contract.
                        "seen_count": r.seen.len(),
                        "seen_cap": crate::rssrules::SEEN_CAP,
                    })
                })
                .collect();
            (200, serde_json::json!({ "ok": true, "rules": out }))
        }
        ("POST", "/rss/rules/add") => {
            let Some(store) = &state.rules_store else {
                return (500, jerr("rss-rules-store-not-configured"));
            };
            let mut rules = match store.load() {
                Ok(r) => r,
                Err(e) => return (500, jerr(&e)),
            };
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(name) = v.get("name").and_then(|x| x.as_str()).map(String::from) else {
                return (400, jerr("missing-name"));
            };
            let rule = match rule_from_json(&v, name) {
                Ok(r) => r,
                Err(e) => return (400, jerr(&e)),
            };
            let snap = state.settings.lock().unwrap().clone();
            if let Err(e) = validate_rule_for_bridge(&rule, &rules, &snap, None) {
                return (rule_err_code(&e), jerr(&e));
            }
            rules.push(rule);
            if let Err(e) = store.save(&rules) {
                return (500, jerr(&format!("rss-rules-save-failed: {e}")));
            }
            (200, serde_json::json!({"ok": true}))
        }
        ("POST", "/rss/rules/update") => {
            let Some(store) = &state.rules_store else {
                return (500, jerr("rss-rules-store-not-configured"));
            };
            let mut rules = match store.load() {
                Ok(r) => r,
                Err(e) => return (500, jerr(&e)),
            };
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(name) = v.get("name").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-name"));
            };
            let pos = match rules.iter().position(|r| r.name == name) {
                Some(p) => p,
                None => return (404, jerr("rule-not-found")),
            };
            {
                // Absent key = keep current; present null = clear (the same
                // optionality the categories/update route offers).
                let mut rule = rules[pos].clone();
                if let Some(x) = v.get("feed_url").and_then(|x| x.as_str()) {
                    rule.feed_url = x.to_string();
                }
                // Season/episode law (reviewer debt): absent = keep current,
                // null = clear, present-but-invalid ("-1", "1.5", "x") = a
                // named 400 — never a silent clear.
                if let Some(x) = v.get("season") {
                    rule.season = match u32_field_value(x, "season") {
                        Ok(n) => n,
                        Err(e) => return (400, jerr(&e)),
                    };
                }
                if let Some(x) = v.get("episode") {
                    rule.episode = match u32_field_value(x, "episode") {
                        Ok(n) => n,
                        Err(e) => return (400, jerr(&e)),
                    };
                }
                if let Some(a) = v.get("must_contain").and_then(|x| x.as_array()) {
                    rule.must_contain = str_vec(a);
                }
                if let Some(a) = v.get("must_not_contain").and_then(|x| x.as_array()) {
                    rule.must_not_contain = str_vec(a);
                }
                if let Some(x) = v.get("category") {
                    rule.category = x.as_str().map(String::from);
                }
                if let Some(x) = v.get("queue").and_then(|x| x.as_str()) {
                    rule.queue = x.to_string();
                }
                if let Some(x) = v.get("save_path") {
                    rule.save_path = x.as_str().map(String::from);
                }
                if let Some(b) = v.get("enabled").and_then(|x| x.as_bool()) {
                    rule.enabled = b;
                }
                rules[pos] = rule;
            }
            let snap = state.settings.lock().unwrap().clone();
            if let Err(e) = validate_rule_for_bridge(&rules[pos], &rules, &snap, Some(name)) {
                return (rule_err_code(&e), jerr(&e));
            }
            if let Err(e) = store.save(&rules) {
                return (500, jerr(&format!("rss-rules-save-failed: {e}")));
            }
            state
                .engine
                .log("sys", &format!("rss rule updated: {name}"));
            (200, serde_json::json!({"ok": true}))
        }
        ("POST", "/rss/rules/remove") => {
            let Some(store) = &state.rules_store else {
                return (500, jerr("rss-rules-store-not-configured"));
            };
            let mut rules = match store.load() {
                Ok(r) => r,
                Err(e) => return (500, jerr(&e)),
            };
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(name) = v.get("name").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-name"));
            };
            let pos = match rules.iter().position(|r| r.name == name) {
                Some(p) => p,
                None => return (404, jerr("rule-not-found")),
            };
            rules.remove(pos);
            if let Err(e) = store.save(&rules) {
                return (500, jerr(&format!("rss-rules-save-failed: {e}")));
            }
            state
                .engine
                .log("sys", &format!("rss rule removed: {name}"));
            (200, serde_json::json!({"ok": true}))
        }
        ("POST", "/rss/rules/clone") => {
            let Some(store) = &state.rules_store else {
                return (500, jerr("rss-rules-store-not-configured"));
            };
            let mut rules = match store.load() {
                Ok(r) => r,
                Err(e) => return (500, jerr(&e)),
            };
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(name) = v.get("name").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-name"));
            };
            let Some(new_name) = v.get("new_name").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-new-name"));
            };
            let cloned = match crate::rssrules::clone_rule(&rules, name, new_name) {
                Ok(c) => c,
                Err(e) => return (rule_err_code(&e), jerr(&e)),
            };
            rules.push(cloned);
            if let Err(e) = store.save(&rules) {
                return (500, jerr(&format!("rss-rules-save-failed: {e}")));
            }
            state
                .engine
                .log("sys", &format!("rss rule cloned: {name} → {new_name}"));
            (200, serde_json::json!({"ok": true, "name": new_name}))
        }
        ("GET", "/rss/rules/export") => {
            let Some(store) = &state.rules_store else {
                return (500, jerr("rss-rules-store-not-configured"));
            };
            let rules = match store.load() {
                Ok(r) => r,
                Err(e) => return (500, jerr(&e)),
            };
            match crate::rssrules::export_rules(&rules) {
                Ok(document) => (200, serde_json::json!({"ok": true, "document": document})),
                Err(e) => (500, jerr(&e)),
            }
        }
        ("POST", "/rss/rules/import") => {
            let Some(store) = &state.rules_store else {
                return (500, jerr("rss-rules-store-not-configured"));
            };
            let mut rules = match store.load() {
                Ok(r) => r,
                Err(e) => return (500, jerr(&e)),
            };
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(list) = v.get("list").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-list"));
            };
            let replace = v.get("replace").and_then(|x| x.as_bool()).unwrap_or(false);
            let imported = match crate::rssrules::import_rules(list) {
                Ok(r) => r,
                Err(e) => return (400, jerr(&e)),
            };
            if replace {
                rules.clear();
            }
            let mut added = 0usize;
            for r in imported {
                if rules.iter().any(|e| e.name == r.name) {
                    return (409, jerr(&format!("duplicate rule name: {}", r.name)));
                }
                rules.push(r);
                added += 1;
            }
            if let Err(e) = store.save(&rules) {
                return (500, jerr(&format!("rss-rules-save-failed: {e}")));
            }
            state.engine.log(
                "sys",
                &format!("rss rules imported: {added} (replace={replace})"),
            );
            (200, serde_json::json!({"ok": true, "imported": added}))
        }
        ("POST", "/rss/rules/check") => {
            let Some(store) = &state.rules_store else {
                return (500, jerr("rss-rules-store-not-configured"));
            };
            let mut rules = match store.load() {
                Ok(r) => r,
                Err(e) => return (500, jerr(&e)),
            };
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let wanted = v.get("name").and_then(|x| x.as_str());
            if let Some(w) = wanted {
                if !rules.iter().any(|r| r.name == w) {
                    return (404, jerr("rule-not-found"));
                }
            }
            let settings = state.settings.lock().unwrap().clone();
            let targets: Vec<usize> = rules
                .iter()
                .enumerate()
                .filter(|(_, r)| match wanted {
                    // An explicit ask runs even when disabled; the batch pass
                    // checks only enabled rules.
                    Some(w) => r.name == w,
                    None => r.enabled,
                })
                .map(|(i, _)| i)
                .collect();
            let mut results: Vec<Value> = Vec::new();
            let mut changed = false;
            for i in targets {
                let rname = rules[i].name.clone();
                let mut rule = rules[i].clone();
                let mut errors: Vec<String> = Vec::new();
                let mut matched = 0usize;
                let mut enqueued = 0usize;
                match crate::rss::fetch(&rule.feed_url) {
                    Err(e) => {
                        // Fetch failure: named per-rule error, the rule is
                        // skipped, seen untouched — never a fake check.
                        errors.push(e);
                    }
                    Ok(feed) => {
                        let items = crate::rssrules::apply_rule(&rule, &feed);
                        matched = items.len();
                        let mut new_links: Vec<String> = Vec::new();
                        for item in items {
                            let opts = DownloadOptions {
                                speed_limit_kbps: state.engine.effective_limit_kbps(&settings),
                                ..Default::default()
                            };
                            let id = state.engine.add(
                                item.link.clone(),
                                Some(item.title.clone()),
                                rule.queue.clone(),
                                opts,
                            );
                            if let Some(cat) = &rule.category {
                                // The category may have been deleted since the
                                // rule was written — a named per-item note;
                                // the download itself stays enqueued.
                                if let Err(e) =
                                    state.engine.set_category(&id, Some(cat.clone()), &settings)
                                {
                                    errors.push(format!("{id}: {e}"));
                                }
                            }
                            new_links.push(item.link);
                        }
                        enqueued = new_links.len();
                        if !new_links.is_empty() {
                            crate::rssrules::record_seen(&mut rule, &new_links);
                            rules[i] = rule;
                            changed = true;
                        }
                    }
                }
                results.push(serde_json::json!({
                    "name": rname,
                    "matched": matched,
                    "enqueued": enqueued,
                    "errors": errors,
                }));
            }
            if changed {
                if let Err(e) = store.save(&rules) {
                    return (500, jerr(&format!("rss-rules-save-failed: {e}")));
                }
            }
            (200, serde_json::json!({"ok": true, "results": results}))
        }
        // ---- trash undo (H-1) ----
        ("GET", "/trash") => (
            200,
            serde_json::json!({"ok": true, "items": state.engine.trash_list(now_secs())}),
        ),
        ("POST", "/trash/restore") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(id) = v.get("id").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-id"));
            };
            match state.engine.trash_restore(id, now_secs()) {
                Ok(restored) => (200, serde_json::json!({"ok": true, "restored": restored})),
                Err(e) => (404, jerr(&e)),
            }
        }
        // ---- O-10 loss report (partial-loss honesty) ----
        // Wire mappings for the engine's named errors: unknown id → 404
        // ("id not found"), wrong state → 409 (the engine error is exactly
        // "no partial journal: item is <state>" — matched by its "item is"
        // marker so it never collides with httpdl's journal-missing error,
        // which names the missing FILE and maps to 404 like any other
        // not-found resource).
        ("GET", "/items/loss") => {
            let Some(id) = get_query(&req.query, "id").filter(|s| !s.is_empty()) else {
                return (400, jerr("missing-id"));
            };
            match state.engine.loss_report(&id) {
                Ok(v) => (200, v),
                Err(e) => {
                    let code = if e.starts_with("id not found") {
                        404
                    } else if e.contains("item is") {
                        409
                    } else {
                        404
                    };
                    (code, jerr(&e))
                }
            }
        }
        // ---- O-9 maintenance sweep (destructive-ish op law) ----
        // Requires an explicit "confirm": true (missing confirm → named 400).
        // DECISION (documented): ANY existing root may be swept — the removed
        // count is returned HONESTLY so ops see exactly what happened, and
        // the engine logs the event with the count. Root absent in the body
        // = the engine's downloads_dir. The ROOT itself is never removed.
        ("POST", "/maintenance/sweep-empty-dirs") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let confirm = v.get("confirm").and_then(|x| x.as_bool()).unwrap_or(false);
            if !confirm {
                return (400, jerr("sweep requires confirm"));
            }
            let root = match v.get("root").and_then(|x| x.as_str()) {
                None | Some("") => state.engine.downloads_dir.lock().unwrap().clone(),
                Some(r) => PathBuf::from(r),
            };
            match state.engine.sweep_empty_dirs(&root) {
                Ok(removed) => (
                    200,
                    serde_json::json!({
                        "ok": true,
                        "removed": removed,
                        "root": root.display().to_string(),
                    }),
                ),
                Err(e) => (404, jerr(&e)), // named "sweep: root not found …"
            }
        }
        // ---- watched folders (D14 + O-3) ----
        ("GET", "/watched") => {
            let s = state.settings.lock().unwrap();
            let folders: Vec<Value> = s
                .watched_folders
                .iter()
                .map(|f| serde_json::json!({"path": f.path, "exts": f.exts}))
                .collect();
            (
                200,
                serde_json::json!({
                    "ok": true,
                    "folders": folders,
                    "interval_secs": s.watch_interval_secs,
                }),
            )
        }
        ("POST", "/watched/add") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(path) = v.get("path").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-path"));
            };
            // Decision (documented honestly): any ABSOLUTE path is accepted —
            // a watched folder is an input drop-box the operator points at,
            // not a download destination, so the save-roots guard (which
            // protects where files are WRITTEN by downloads) does not apply.
            // Relative paths are refused by name: the scanner runs
            // daemon-side and a relative path would silently resolve against
            // the daemon's working directory.
            if !std::path::Path::new(path).is_absolute() {
                return (400, jerr("watched-path-must-be-absolute"));
            }
            let exts = match v.get("exts") {
                None => crate::settings::default_watch_exts(),
                Some(a) => match a.as_array() {
                    Some(entries) => str_vec(entries),
                    None => return (400, jerr("bad-exts")),
                },
            };
            let mut next = state.settings.lock().unwrap().clone();
            if next.watched_folders.iter().any(|f| f.path == path) {
                return (
                    409,
                    jerr("duplicate watched path: watch it once per folder"),
                );
            }
            next.watched_folders
                .push(crate::settings::WatchedFolderCfg {
                    path: path.to_string(),
                    exts,
                });
            if let Err(e) = state.commit_settings(next) {
                return (500, jerr(&e));
            }
            state
                .engine
                .log("sys", &format!("watched folder added: {path}"));
            (200, serde_json::json!({"ok": true}))
        }
        ("POST", "/watched/remove") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let Some(path) = v.get("path").and_then(|x| x.as_str()) else {
                return (400, jerr("missing-path"));
            };
            let mut next = state.settings.lock().unwrap().clone();
            let before = next.watched_folders.len();
            next.watched_folders.retain(|f| f.path != path);
            if next.watched_folders.len() == before {
                return (404, jerr("watched-path-not-found"));
            }
            if let Err(e) = state.commit_settings(next) {
                return (500, jerr(&e));
            }
            state
                .engine
                .log("sys", &format!("watched folder removed: {path}"));
            (200, serde_json::json!({"ok": true}))
        }
        ("POST", "/watched/scan-now") => {
            let settings = state.settings.lock().unwrap().clone();
            let report = crate::watched::scan(&state.engine, &settings);
            (
                200,
                serde_json::json!({
                    "ok": true,
                    "scanned": report.scanned,
                    "imported_lists": report.imported_lists,
                    "imported_urls": report.imported_urls,
                    "errors": report.errors,
                }),
            )
        }
        // ---- alt-speed (manual limit wins over windows; H-5 civil time) ----
        ("GET", "/speed") => {
            let s = state.settings.lock().unwrap();
            let effective = state.engine.effective_limit_kbps(&s);
            let windows: Vec<Value> = s
                .alt_speed_windows
                .iter()
                .map(|w| {
                    serde_json::json!({
                        "days": w.days,
                        "from_hhmm": w.from_hhmm,
                        "to_hhmm": w.to_hhmm,
                        "kbps_limit": w.kbps_limit,
                    })
                })
                .collect();
            (
                200,
                serde_json::json!({
                    "ok": true,
                    "manual_kbps": s.speed_limit_kbps,
                    "windows": windows,
                    // Honest now-view: computed with civil_from_unix over the
                    // engine's configured UTC offset — never invented.
                    "effective_kbps_now": effective,
                    "utc_offset_mins": state.engine.civil_offset_mins.load(Ordering::SeqCst),
                }),
            )
        }
        ("POST", "/speed/windows/add") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let days: Vec<u8> = v
                .get("days")
                .and_then(|x| x.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|e| e.as_u64().map(|n| n as u8))
                        .collect()
                })
                .unwrap_or_default();
            if days.is_empty() || days.iter().any(|d| *d > 6) {
                return (400, jerr("bad-days (must be a non-empty subset of 0..=6)"));
            }
            let from = match v.get("from_hhmm").and_then(|x| x.as_u64()) {
                Some(n) if n <= 2359 => n as u32,
                _ => return (400, jerr("bad-from-hhmm (0..=2359)")),
            };
            let to = match v.get("to_hhmm").and_then(|x| x.as_u64()) {
                Some(n) if n <= 2359 => n as u32,
                _ => return (400, jerr("bad-to-hhmm (0..=2359)")),
            };
            if from == to {
                return (
                    400,
                    jerr("from-equals-to (an empty window is not a window)"),
                );
            }
            let kbps = match v.get("kbps_limit").and_then(|x| x.as_u64()) {
                Some(k) if k > 0 => k,
                _ => return (400, jerr("bad-kbps-limit (must be > 0)")),
            };
            let mut next = state.settings.lock().unwrap().clone();
            next.alt_speed_windows.push(crate::sched::AltSpeedWindow {
                days,
                from_hhmm: from,
                to_hhmm: to,
                kbps_limit: kbps,
            });
            let windows = next.alt_speed_windows.len();
            if let Err(e) = state.commit_settings(next) {
                return (500, jerr(&e));
            }
            state
                .engine
                .log("sys", &format!("alt-speed window added ({windows} total)"));
            (200, serde_json::json!({"ok": true, "windows": windows}))
        }
        ("POST", "/settings/duplicate-policy") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let policy = match v.get("policy").and_then(|x| x.as_str()) {
                Some(p) => p,
                None => {
                    return (
                        400,
                        jerr("bad-policy (expected \"ask\"|\"numbered\"|\"resume\"|\"allow\")"),
                    )
                }
            };
            // Named validation through the SAME law the store applies on load
            // (settings::validate_duplicate_policy) — a runtime change can never
            // drift from what a restart would accept.
            if let Err(e) = crate::settings::validate_duplicate_policy(policy) {
                return (400, jerr(&e));
            }
            let mut next = state.settings.lock().unwrap().clone();
            next.duplicate_policy = policy.to_string();
            if let Err(e) = state.commit_settings(next) {
                return (500, jerr(&e));
            }
            state
                .engine
                .log("sys", &format!("duplicate-policy set to {policy}"));
            (
                200,
                serde_json::json!({"ok": true, "duplicate_policy": policy}),
            )
        }
        ("POST", "/settings/on-complete") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            // null = OFF (the engine hook reads the snapshot each fire and is
            // silent when None). A present value must be a non-empty bounded
            // string — the engine spawns it shell-less, tokens split on spaces
            // with double quotes, placeholders {path}{name}{url}{sha256}{category}.
            let cmd = match v.get("command") {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) => {
                    if s.is_empty() {
                        return (
                            400,
                            jerr("bad-command (empty string — send null to turn OFF)"),
                        );
                    }
                    if s.len() > 1000 {
                        return (400, jerr("bad-command (over 1000 chars)"));
                    }
                    Some(s.clone())
                }
                Some(_) => return (400, jerr("bad-command (expected a string or null)")),
            };
            let mut next = state.settings.lock().unwrap().clone();
            next.on_complete_command = cmd.clone();
            if let Err(e) = state.commit_settings(next) {
                return (500, jerr(&e));
            }
            state.engine.log(
                "sys",
                &match &cmd {
                    Some(c) => format!("on-complete command set ({c} chars)", c = c.len()),
                    None => "on-complete command cleared".to_string(),
                },
            );
            (200, serde_json::json!({"ok": true, "command": cmd}))
        }
        ("GET", "/settings/proxy") => {
            // The engine holds the live value (the read side of the pinned
            // set_proxy_url/proxy_url pair). The echo is MASKED: userinfo
            // credentials never cross the wire (no-echo law).
            let masked = state.engine.proxy_url().map(|p| mask_proxy_url(&p));
            (200, serde_json::json!({"ok": true, "proxy_url": masked}))
        }
        ("POST", "/settings/proxy") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            // Absent key vs explicit null are DIFFERENT commands: null is the
            // OFF command (clears the proxy), an absent key is a named 400 —
            // never a silent clear. Unknown extra keys are tolerated (the
            // existing body style).
            let Some(pv) = v.get("proxy_url") else {
                return (400, jerr("missing-proxy-url"));
            };
            let val = match pv {
                Value::Null => None,
                Value::String(s) => Some(s.clone()),
                _ => return (400, jerr("bad-proxy-url (expected a string or null)")),
            };
            // The engine is the single validator + holder (pinned): its named
            // refusals (bad-proxy-url / bad-proxy) ride verbatim as 400s
            // BEFORE anything is persisted — a refused value mutates nothing.
            if let Err(e) = state.engine.set_proxy_url(val.clone()) {
                return (400, jerr(&e));
            }
            // Persist through the ONE ordered write path so a restart keeps
            // the value: the store document is the commit point between the
            // bridge copy and the engine snapshot. (The engine's own holder
            // was already set above; this syncs the settings document and the
            // bridge copy to the same value.)
            let mut next = state.settings.lock().unwrap().clone();
            next.proxy_url = val;
            if let Err(e) = state.commit_settings(next) {
                return (500, jerr(&e));
            }
            // Log the MASKED form only — the raw URL (and any userinfo) never
            // reaches a log line (no-echo law).
            let effective = state.engine.proxy_url().map(|p| mask_proxy_url(&p));
            state.engine.log(
                "sys",
                &match &effective {
                    Some(m) => format!("proxy set to {m}"),
                    None => "proxy cleared".to_string(),
                },
            );
            (200, serde_json::json!({"ok": true, "proxy_url": effective}))
        }
        ("POST", "/speed/windows/remove") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let mut next = state.settings.lock().unwrap().clone();
            match v.get("index").and_then(|x| x.as_u64()) {
                Some(i) if (i as usize) < next.alt_speed_windows.len() => {
                    next.alt_speed_windows.remove(i as usize);
                }
                _ => return (404, jerr("window-not-found")),
            }
            if let Err(e) = state.commit_settings(next) {
                return (500, jerr(&e));
            }
            (200, serde_json::json!({"ok": true}))
        }
        _ => (404, serde_json::json!({"ok": false, "error": "not-found"})),
    }
}

fn path_only_after(p: &str, prefix: &str) -> String {
    p.trim_start_matches(prefix)
        .split('/')
        .next()
        .unwrap_or("")
        .to_string()
}

/// String list from a JSON array (non-string entries silently dropped —
/// callers validate the results against their own rules afterwards).
fn str_vec(entries: &[Value]) -> Vec<String> {
    entries
        .iter()
        .filter_map(|e| e.as_str().map(String::from))
        .collect()
}

/// One PRESENT rule-field value → `Option<u32>`: null clears; anything that
/// is not a non-negative integer (negative, fractional, string) is the named
/// error — silent coercion is how an update quietly loses its season.
fn u32_field_value(x: &Value, key: &str) -> Result<Option<u32>, String> {
    match x {
        Value::Null => Ok(None),
        other => match other.as_u64() {
            Some(n) if n <= u32::MAX as u64 => Ok(Some(n as u32)),
            _ => Err(format!("{key}-must-be-non-negative-integer")),
        },
    }
}

/// Optional u32 rule field for the ADD route: absent or null = None; a
/// present-but-invalid value is the named error — never a silent omit.
fn opt_u32_field_strict(v: &Value, key: &str) -> Result<Option<u32>, String> {
    match v.get(key) {
        None => Ok(None),
        Some(x) => u32_field_value(x, key),
    }
}

/// Build an `RssRule` from a route body (add route). Absent optional fields
/// keep the struct defaults; `seen` starts empty — only /rss/rules/check
/// earns seen links, never a route edit.
fn rule_from_json(v: &Value, name: String) -> Result<crate::rssrules::RssRule, String> {
    Ok(crate::rssrules::RssRule {
        name,
        feed_url: v
            .get("feed_url")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        season: opt_u32_field_strict(v, "season")?,
        episode: opt_u32_field_strict(v, "episode")?,
        must_contain: v
            .get("must_contain")
            .and_then(|x| x.as_array())
            .map(|a| str_vec(a))
            .unwrap_or_default(),
        must_not_contain: v
            .get("must_not_contain")
            .and_then(|x| x.as_array())
            .map(|a| str_vec(a))
            .unwrap_or_default(),
        category: v.get("category").and_then(|x| x.as_str()).map(String::from),
        queue: v
            .get("queue")
            .and_then(|x| x.as_str())
            .unwrap_or("main")
            .to_string(),
        save_path: v
            .get("save_path")
            .and_then(|x| x.as_str())
            .map(String::from),
        enabled: v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true),
        seen: Vec::new(),
    })
}

/// H-6 save-path guard for a rule (add/update): when the rule carries a
/// save_path it must land inside the configured save roots. Reuses the same
/// resolution the category routes use (organize::category_save_path over a
/// CategoryCfg-shaped probe) so the law cannot drift between the surfaces.
fn validate_rule_save_path(
    rule: &crate::rssrules::RssRule,
    settings: &Settings,
) -> Result<(), String> {
    match &rule.save_path {
        None => Ok(()),
        Some(_) => {
            let probe = crate::settings::CategoryCfg {
                name: rule.name.clone(),
                parent: None,
                save_path: rule.save_path.clone(),
                auto_tmm: false,
            };
            crate::organize::validate_save_path(&probe, settings)
        }
    }
}

/// Validations shared by add/update: C's validate_rule, unique name
/// (`skip_name` exempts the rule being updated from its own collision), and
/// the save-path guard.
fn validate_rule_for_bridge(
    rule: &crate::rssrules::RssRule,
    rules: &[crate::rssrules::RssRule],
    settings: &Settings,
    skip_name: Option<&str>,
) -> Result<(), String> {
    crate::rssrules::validate_rule(rule)?;
    if rules
        .iter()
        .any(|r| r.name == rule.name && Some(r.name.as_str()) != skip_name)
    {
        return Err(format!("duplicate rule name: {}", rule.name));
    }
    validate_rule_save_path(rule, settings)
}

/// HTTP code for rssrules named errors: duplicate names are 409 conflicts,
/// missing rules 404, everything else a 400 validation error.
fn rule_err_code(e: &str) -> u16 {
    if e.contains("duplicate") {
        409
    } else if e.contains("not found") {
        404
    } else {
        400
    }
}

/// One cookie entry from its wire shape ({name,value,domain,path,
/// expires_unix?,frozen?}): the four string fields are REQUIRED, expiry and
/// the frozen pin are optional (absent/null expiry = session cookie, absent
/// frozen = false). `None` = bad entry shape — the caller names the 400.
/// Values never leave this function except into the engine's jar/downloader
/// (no-echo law).
fn cookie_entry_from_json(v: &Value) -> Option<crate::httpdl::CookieEntry> {
    let name = v.get("name")?.as_str()?.to_string();
    let value = v.get("value")?.as_str()?.to_string();
    let domain = v.get("domain")?.as_str()?.to_string();
    let path = v.get("path")?.as_str()?.to_string();
    let expires_unix = match v.get("expires_unix") {
        None | Some(Value::Null) => None,
        Some(x) => Some(x.as_u64()?),
    };
    let frozen = v.get("frozen").and_then(|x| x.as_bool()).unwrap_or(false);
    Some(crate::httpdl::CookieEntry {
        name,
        value,
        domain,
        path,
        expires_unix,
        frozen,
    })
}

/// A whole "cookies" array from the wire (POST /cookies/add and the POST /add
/// per-download "cookies" key). `None` the moment ONE entry is malformed —
/// the caller refuses the whole request (never a silent partial add).
fn cookie_entries_from_json(entries: &[Value]) -> Option<Vec<crate::httpdl::CookieEntry>> {
    let mut out = Vec::with_capacity(entries.len());
    for e in entries {
        out.push(cookie_entry_from_json(e)?);
    }
    Some(out)
}

/// Named refusal for the POST /add "proxy_url" override, through the SAME
/// structural rule the settings store applies on load and the engine
/// re-checks at add-time (`settings::proxy_url_reason` — one law, three
/// gates, no drift). The name is "bad-proxy" per the /add wire contract; a
/// reason never quotes the URL itself (no-echo law — it may carry userinfo).
fn proxy_override_err(url: &str) -> Option<String> {
    crate::settings::proxy_url_reason(url)
        .err()
        .map(|why| format!("bad-proxy ({why})"))
}

/// Mask userinfo credentials in a proxy URL before it is echoed in ANY
/// response body (GET /settings/proxy, the POST effective-value echo): the
/// scheme and host stay readable for the operator, the password is replaced
/// by "***" — the secret never leaves the process (no-echo law, pinned by
/// proxy_no_echo_wire). A URL without credentials round-trips unchanged.
fn mask_proxy_url(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    match rest.split_once('@') {
        None => url.to_string(),
        Some((userinfo, host)) => {
            let masked_userinfo = match userinfo.split_once(':') {
                Some((user, _)) => format!("{user}:***"),
                // user-only userinfo carries no password — nothing to mask.
                None => userinfo.to_string(),
            };
            format!("{scheme}://{masked_userinfo}@{host}")
        }
    }
}

/// Named-error JSON body — the bridge's one error style.
fn jerr(e: &str) -> Value {
    serde_json::json!({ "ok": false, "error": e })
}

/// Map engine named errors to HTTP codes: a missing id is 404, every other
/// rejection is a request/validation error (400).
fn named_err_code(e: &str) -> u16 {
    if e.starts_with("id not found") {
        404
    } else {
        400
    }
}

/// Resolve the duplicate policy for the add-style routes: an explicit body
/// override wins; the fallback is the live settings value. Unknown words are
/// named 400s. A settings value that fails DuplicatePolicy::parse is a named
/// 500 — the store validates at load, so reaching this means memory drifted
/// from disk (never silently treated as allow).
fn route_policy(
    state: &BridgeState,
    body_override: Option<&Value>,
) -> Result<DuplicatePolicy, (u16, Value)> {
    match body_override {
        None | Some(Value::Null) => {
            let s = state.settings.lock().unwrap();
            DuplicatePolicy::parse(&s.duplicate_policy).ok_or_else(|| {
                (
                    500,
                    jerr(&format!(
                        "settings duplicate_policy invalid: {:?} (expected ask|numbered|resume|allow)",
                        s.duplicate_policy
                    )),
                )
            })
        }
        Some(Value::String(word)) => DuplicatePolicy::parse(word).ok_or_else(|| {
            (
                400,
                jerr(&format!(
                    "unknown-policy: {word} (expected ask|numbered|resume|allow)"
                )),
            )
        }),
        Some(_) => Err((400, jerr("policy-must-be-string"))),
    }
}

/// The refused duplicate on the wire: 409 Conflict with the refusal's own
/// Serialize shape ({code:"duplicate", existing_id, policy}) plus the
/// bridge's standard ok:false marker.
fn refusal_response(refusal: &AddRefusal) -> (u16, Value) {
    let mut body =
        serde_json::to_value(refusal).unwrap_or_else(|_| serde_json::json!({"code": "duplicate"}));
    body["ok"] = Value::Bool(false);
    (409, body)
}

/// Last path segment of a URL as a display name (query/fragment stripped).
/// Unified with `httpdl::file_name_from_url` (now pub; cross-review I-4 note
/// #1: the last-path-segment derivation existed in three places and could
/// drift). `None` (empty segment) lets the engine fall back to its own probe
/// name instead of inventing a filler word here.
fn derive_url_name(url: &str) -> Option<String> {
    crate::httpdl::file_name_from_url(url)
}

/// Percent-decode a query value (%XX only; '+' stays literal — raw query
/// encoding, not form encoding).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0usize;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hi = (b[i + 1] as char).to_digit(16);
            let lo = (b[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push(((h * 16) + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn get_query(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|kv| {
        let mut it = kv.splitn(2, '=');
        let k = it.next()?;
        if k == key {
            Some(it.next().unwrap_or("").to_string())
        } else {
            None
        }
    })
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    use hmac::{Hmac, Mac};
    let mut mac = <Hmac<sha2::Sha256> as Mac>::new_from_slice(key).expect("hmac key");
    mac.update(msg);
    let out = mac.finalize().into_bytes();
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&out);
    arr
}

/// Sign a request exactly as the extension does (test client + live-run helper).
pub fn sign_v1(token: &str, method: &str, path: &str, time: &str, nonce: &str) -> String {
    let s = format!("{method}\n{path}\n{time}\n{nonce}");
    hex::encode(hmac_sha256(token.as_bytes(), s.as_bytes()))
}

pub fn sign_v2(
    token: &str,
    method: &str,
    path: &str,
    time: &str,
    nonce: &str,
    body_or_url: &str,
) -> String {
    let s = format!("{method}\n{path}\n{time}\n{nonce}\n{body_or_url}");
    hex::encode(hmac_sha256(token.as_bytes(), s.as_bytes()))
}

pub fn make_nonce() -> String {
    let mut b = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut b);
    hex::encode(b) // 24 hex chars ≥ 16
}

// ---------------------------------------------------------------------------
// instance — single-instance enforcement (BRIDGE-API §1: "نسخة تطبيق واحدة
// فقط"). A PID lock file in the system temp dir; a stale lock (dead PID) is
// reclaimed. Windows build swaps the liveness probe for its own API
// (documented in PORTING-MAP) — the contract behavior is identical.
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct InstanceLock {
    path: std::path::PathBuf,
}

impl InstanceLock {
    /// Acquire or fail with a named reason. A stale lock (PID no longer alive)
    /// is reclaimed automatically.
    pub fn acquire() -> Result<InstanceLock, String> {
        let path = std::env::temp_dir().join("afraim72-bridge.lock");
        match fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
        {
            Ok(mut f) => {
                use std::io::Write;
                let _ = write!(f, "{}", std::process::id());
                Ok(InstanceLock { path })
            }
            Err(_) => {
                let pid = fs::read_to_string(&path)
                    .ok()
                    .and_then(|t| t.trim().parse::<u32>().ok());
                let alive = pid.map(process_alive).unwrap_or(false);
                if alive {
                    Err(format!(
                        "another AFRAIM72 instance is already running (pid {}) — single-instance law (BRIDGE-API §1)",
                        pid.unwrap_or(0)
                    ))
                } else {
                    let _ = fs::remove_file(&path);
                    let mut f = fs::OpenOptions::new()
                        .create_new(true)
                        .write(true)
                        .open(&path)
                        .map_err(|e| format!("lock reclaim failed: {e}"))?;
                    use std::io::Write;
                    let _ = write!(f, "{}", std::process::id());
                    Ok(InstanceLock { path })
                }
            }
        }
    }
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn process_alive(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        false
    }
}
