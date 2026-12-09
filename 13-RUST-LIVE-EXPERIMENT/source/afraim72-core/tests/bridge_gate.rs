//! bridge gate tests — BRIDGE-API wire contract verbatim:
//! signatures (v1+v2), time window, nonce replay, origin gate, /pair rules,
//! /queue shape, /add rules, and the R13 swimmer (port hop is announced).

mod common;

use afraim72_core::bridge::{self, BridgeState};
use afraim72_core::engine::Engine;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

/// Gives a parked test server its bridge port BACK at test end: sets the
/// stop switch, then opens one throwaway connection to wake the blocking
/// accept loop (the serve loop breaks before handling that stray connection
/// — it is never answered). 7272..7290 is a tight budget; a suite that parks
/// one server per test must release them, or later binds fail with
/// "no free bridge port".
struct StopGuard(Arc<std::sync::atomic::AtomicBool>, u16);

impl Drop for StopGuard {
    fn drop(&mut self) {
        use std::sync::atomic::Ordering;
        self.0.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", self.1));
    }
}

fn spawn_bridge() -> (Arc<BridgeState>, u16, std::path::PathBuf, StopGuard) {
    let dir = tempfile::tempdir().unwrap().keep();
    let engine = Arc::new(Engine::new(dir.join("dl")));
    let state = Arc::new(BridgeState::new(engine));
    let server = bridge::bind(&state).unwrap();
    let port = server.port;
    let guard = StopGuard(server.stop_switch(), port);
    let state2 = Arc::clone(&state);
    std::thread::spawn(move || server.serve(state2));
    std::thread::sleep(Duration::from_millis(80));
    (state, port, dir, guard)
}

fn req(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, String)],
    body: &[u8],
) -> (u16, serde_json::Value) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n");
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str(&format!(
        "Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    ));
    s.write_all(head.as_bytes()).unwrap();
    s.write_all(body).unwrap();
    let mut resp = Vec::new();
    let _ = s.read_to_end(&mut resp);
    let txt = String::from_utf8_lossy(&resp);
    let status: u16 = txt
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let payload = txt
        .split("\r\n\r\n")
        .nth(1)
        .and_then(|b| serde_json::from_str::<serde_json::Value>(b).ok())
        .unwrap_or(serde_json::Value::Null);
    (status, payload)
}

fn signed_headers(
    token: &str,
    method: &str,
    path: &str,
    body_or_url: &str,
    v2: bool,
) -> Vec<(&'static str, String)> {
    let t = bridge::now_secs().to_string();
    let n = bridge::make_nonce();
    let sig = if v2 {
        bridge::sign_v2(token, method, path, &t, &n, body_or_url)
    } else {
        bridge::sign_v1(token, method, path, &t, &n)
    };
    vec![
        ("Origin", "chrome-extension://abcdef-test".to_string()),
        ("X-A72-Time", t),
        ("X-A72-Nonce", n),
        ("X-A72-Sign", sig),
    ]
}

#[test]
fn ping_without_signature_is_rejected_401() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let (code, body) = req(
        port,
        "GET",
        "/ping",
        &[("Origin", "chrome-extension://abc".to_string())],
        b"",
    );
    assert_eq!(code, 401);
    assert_eq!(body["error"], "missing-auth-headers");
    assert!(!state.token.is_empty());
}

#[test]
fn ping_with_v1_signature_from_extension_origin_answers() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let hs = hdrs(signed_headers(&state.token, "GET", "/ping", "", false));
    let (code, body) = req(port, "GET", "/ping", &hs, b"");
    assert_eq!(code, 200, "{body}");
    assert_eq!(body["ok"], true);
    assert_eq!(body["proto"], 1);
    assert_eq!(body["app"], "AFRAIM72");
}

#[test]
fn replayed_nonce_is_rejected() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let t = bridge::now_secs().to_string();
    let n = bridge::make_nonce();
    let sig = bridge::sign_v1(&state.token, "GET", "/ping", &t, &n);
    let h = vec![
        ("Origin", "chrome-extension://x".to_string()),
        ("X-A72-Time", t.clone()),
        ("X-A72-Nonce", n.clone()),
        ("X-A72-Sign", sig.clone()),
    ];
    let (c1, _) = req(port, "GET", "/ping", &h, b"");
    assert_eq!(c1, 200);
    let (c2, body2) = req(port, "GET", "/ping", &h, b"");
    assert_eq!(c2, 401);
    assert_eq!(
        body2["error"], "replay",
        "5-minute nonce cache rejects replay"
    );
}

#[test]
fn stale_time_is_rejected() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let t = (bridge::now_secs() - 1000).to_string(); // outside ±120
    let n = bridge::make_nonce();
    let sig = bridge::sign_v1(&state.token, "GET", "/ping", &t, &n);
    let h = vec![
        ("Origin", "chrome-extension://x".to_string()),
        ("X-A72-Time", t),
        ("X-A72-Nonce", n),
        ("X-A72-Sign", sig),
    ];
    let (code, body) = req(port, "GET", "/ping", &h, b"");
    assert_eq!(code, 401);
    assert_eq!(body["error"], "bad-time");
}

#[test]
fn wrong_token_signature_is_rejected() {
    let (_state, port, _dir, _srv) = spawn_bridge();
    let fake = "00".repeat(32);
    let hs = hdrs(signed_headers(&fake, "GET", "/ping", "", false));
    let (code, body) = req(port, "GET", "/ping", &hs, b"");
    assert_eq!(code, 401);
    assert_eq!(
        body["error"], "bad-token",
        "the token defines the signature — the contract names the cause bad-token"
    );
}

#[test]
fn web_page_origin_is_denied_403() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let t = bridge::now_secs().to_string();
    let n = bridge::make_nonce();
    let sig = bridge::sign_v1(&state.token, "GET", "/ping", &t, &n);
    let h = vec![
        ("Origin", "https://evil.example.com".to_string()),
        ("X-A72-Time", t),
        ("X-A72-Nonce", n),
        ("X-A72-Sign", sig),
    ];
    let (code, body) = req(port, "GET", "/ping", &h, b"");
    assert_eq!(code, 403);
    assert_eq!(body["error"], "origin-denied");
}

#[test]
fn pair_flow_auto_pair_on_extension_origin_then_wrong_code_rejected() {
    let (state, port, _dir, _srv) = spawn_bridge();
    // auto-pair ON (default) + extension origin → token granted
    let (c1, b1) = req(
        port,
        "GET",
        "/pair",
        &[("Origin", "chrome-extension://abc".to_string())],
        b"",
    );
    assert_eq!(c1, 200, "{b1}");
    assert_eq!(b1["ok"], true);
    let token = b1["token"].as_str().unwrap().to_string();
    assert_eq!(token.len(), 64, "token = 32 random bytes as 64-hex");
    assert_eq!(b1["proto"], 1);
    // pairing code path (v2 additive): wrong code → 403 wrong-code
    let (c2, b2) = req(
        port,
        "GET",
        "/pair?code=000000",
        &[("Origin", "chrome-extension://abc".to_string())],
        b"",
    );
    assert_eq!(c2, 403);
    assert_eq!(b2["error"], "wrong-code");
    // signed /ping with the PAIRED token works (handshake measures RTT)
    let hs = hdrs(signed_headers(&token, "GET", "/ping", "", false));
    let (c3, _) = req(port, "GET", "/ping", &hs, b"");
    assert_eq!(c3, 200);
    let _ = state;
}

#[test]
fn pair_from_web_origin_is_origin_denied() {
    let (_state, port, _dir, _srv) = spawn_bridge();
    let (code, body) = req(
        port,
        "GET",
        "/pair",
        &[("Origin", "https://evil.example.com".to_string())],
        b"",
    );
    assert_eq!(code, 403);
    assert_eq!(
        body["error"], "origin-denied",
        "web pages never reach the token"
    );
}

#[test]
fn add_duplicate_active_url_conflicts_409() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let port2 = port;
    // local HTTP test server to serve real bytes for the /add engine
    let srv = common::TestServer::start(vec![7u8; 50_000]);
    let body = format!(r#"{{"url":"{}","kind":"link","name":"test.bin"}}"#, srv.url);
    let hs = hdrs(signed_headers(
        &state.token,
        "POST",
        "/add",
        &sha_hex(body.as_bytes()),
        true,
    ));
    let (c1, b1) = req(port2, "POST", "/add", &hs, body.as_bytes());
    assert_eq!(c1, 200, "{b1}");
    assert_eq!(b1["ok"], true);
    assert!(b1["id"].as_str().unwrap().starts_with("d-"));
    // duplicate while active → 409 already-in-queue
    let n2 = bridge::make_nonce();
    let t2 = bridge::now_secs().to_string();
    let sig2 = bridge::sign_v2(
        &state.token,
        "POST",
        "/add",
        &t2,
        &n2,
        &sha_hex(body.as_bytes()),
    );
    let h2 = vec![
        ("Origin", "chrome-extension://abc".to_string()),
        ("X-A72-Time", t2),
        ("X-A72-Nonce", n2),
        ("X-A72-Sign", sig2),
    ];
    let (c2, b2) = req(port2, "POST", "/add", &h2, body.as_bytes());
    assert_eq!(c2, 409);
    assert_eq!(b2["error"], "already-in-queue");
}

fn sha_hex(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(b))
}

#[test]
fn add_unsupported_kind_409() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let body = br#"{"url":"https://example.org/x","kind":"email"}"#;
    let n = bridge::make_nonce();
    let t = bridge::now_secs().to_string();
    let sig = bridge::sign_v2(&state.token, "POST", "/add", &t, &n, &sha_hex(body));
    let h = vec![
        ("Origin", "chrome-extension://abc".to_string()),
        ("X-A72-Time", t),
        ("X-A72-Nonce", n),
        ("X-A72-Sign", sig),
    ];
    let (code, b) = req(port, "POST", "/add", &h, body);
    assert_eq!(code, 409);
    assert_eq!(b["error"], "unsupported-kind");
}

#[test]
fn queue_shape_honest_empty_then_populated() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let hs = hdrs(signed_headers(&state.token, "GET", "/queue", "", false));
    let (c, b) = req(port, "GET", "/queue", &hs, b"");
    assert_eq!(c, 200);
    assert_eq!(b["ok"], true);
    assert_eq!(
        b["items"].as_array().unwrap().len(),
        0,
        "honest empty queue"
    );
}

#[test]
fn pause_all_and_resume_all_answer_ok() {
    let (state, port, _dir, _srv) = spawn_bridge();
    for path in ["/pause-all", "/resume-all"] {
        let hs = hdrs(signed_headers(
            &state.token,
            "POST",
            path,
            &sha_hex(b"{}"),
            true,
        ));
        let (c, b) = req(port, "POST", path, &hs, b"{}");
        assert_eq!(c, 200, "{path}");
        assert_eq!(b["ok"], true);
    }
}

#[test]
fn port_hop_is_announced_never_silent_d19() {
    // Occupy the default port, then bind — the hop must be recorded in state.
    // Tolerant occupy: a sibling test's bridge may already hold 7272, which is
    // itself the "taken" condition for the hop.
    let occupier =
        std::net::TcpListener::bind(("127.0.0.1", afraim72_core::BRIDGE_PORT_DEFAULT)).ok();
    let dir = tempfile::tempdir().unwrap().keep();
    let engine = Arc::new(Engine::new(dir.join("dl")));
    let state = Arc::new(BridgeState::new(engine));
    let server = bridge::bind(&state).unwrap();
    assert_ne!(
        server.port,
        afraim72_core::BRIDGE_PORT_DEFAULT,
        "fell back honestly"
    );
    assert!(
        (afraim72_core::BRIDGE_PORT_RANGE).contains(&server.port),
        "fallback stayed inside the documented scan range (extension scans 7272..7290)"
    );
    let hop = state.announced_hop.lock().unwrap().clone();
    assert!(
        hop.is_some(),
        "the hop is ANNOUNCED (D19 — no silent jumps)"
    );
    assert!(hop.unwrap().contains("announced"));
    drop(occupier);
}

fn hdrs(v: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    v
}

#[test]
fn v2_signature_outside_60s_names_clock_skew() {
    let (state, port, _dir, _srv) = spawn_bridge();
    // v2-signed with a timestamp 100s old: within ±120 (v1 window) but outside
    // the v2 ±60 contract → the named clock-skew rejection.
    let hs = signed_headers(&state.token, "GET", "/ping", "", true);
    let t_old = (bridge::now_secs() - 100).to_string();
    let n = bridge::make_nonce();
    let payload = sha_hex(b"/ping"); // v2 payload for GET = sha256(path)
    let sig = bridge::sign_v2(&state.token, "GET", "/ping", &t_old, &n, &payload);
    let h = vec![
        ("Origin", "chrome-extension://x".to_string()),
        ("X-A72-Time", t_old),
        ("X-A72-Nonce", n),
        ("X-A72-Sign", sig),
    ];
    let _ = hs;
    let (code, body) = req(port, "GET", "/ping", &h, b"");
    assert_eq!(code, 401);
    assert_eq!(body["error"], "clock-skew");
}

#[test]
fn pair_with_the_stored_wizard_code_is_accepted() {
    let (state, port, _dir, _srv) = spawn_bridge();
    state.open_pair_window(600);
    let code = state.pair_code.clone();
    let (c, b) = req(
        port,
        "GET",
        &format!("/pair?code={code}"),
        &[("Origin", "chrome-extension://abc".to_string())],
        b"",
    );
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["ok"], true);
    // and the code is stable (stored, not regenerated per request)
    assert_eq!(state.pair_code, code);
}

#[test]
fn adopt_registers_a_real_done_item_or_names_the_missing_path() {
    let (state, port, dir, _srv) = spawn_bridge();
    let file = dir.join("browser-download.zip");
    std::fs::write(&file, b"adopted-bytes").unwrap();
    let body = format!(
        r#"{{"path":"{}","sourceUrl":"https://example.org/a.zip"}}"#,
        file.display()
    );
    let hs = signed_headers(
        &state.token,
        "POST",
        "/adopt",
        &sha_hex(body.as_bytes()),
        true,
    );
    let (c1, b1) = req(port, "POST", "/adopt", &hs, body.as_bytes());
    assert_eq!(c1, 200, "{b1}");
    // the adopted file is REALLY in the queue as done
    let hs = signed_headers(&state.token, "GET", "/queue", "", false);
    let (_c, b) = req(port, "GET", "/queue", &hs, b"");
    let items = b["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["state"], "done");
    // missing path → 404 named (never a fake ok)
    let bad = r#"{"path":"/definitely/not/here.bin"}"#;
    let hs = signed_headers(
        &state.token,
        "POST",
        "/adopt",
        &sha_hex(bad.as_bytes()),
        true,
    );
    let (c2, b2) = req(port, "POST", "/adopt", &hs, bad.as_bytes());
    assert_eq!(c2, 404);
    assert!(b2["error"].as_str().unwrap().contains("path not found"));
}

#[test]
fn pinned_extension_ids_reject_foreign_origins_when_configured() {
    let (state, port, _dir, _srv) = spawn_bridge();
    state.ext_allow.lock().unwrap().push("trusted-id-42".into());
    let t = bridge::now_secs().to_string();
    let n = bridge::make_nonce();
    let sig = bridge::sign_v1(&state.token, "GET", "/ping", &t, &n);
    let h = vec![
        ("Origin", "chrome-extension://imposter-id".to_string()),
        ("X-A72-Time", t),
        ("X-A72-Nonce", n),
        ("X-A72-Sign", sig),
    ];
    let (code, body) = req(port, "GET", "/ping", &h, b"");
    assert_eq!(code, 403);
    assert_eq!(body["error"], "origin-denied");
}

#[test]
fn empty_origin_is_rejected_outside_the_pair_window() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let t = bridge::now_secs().to_string();
    let n = bridge::make_nonce();
    let sig = bridge::sign_v1(&state.token, "GET", "/ping", &t, &n);
    let h = vec![
        ("X-A72-Time", t.to_string()),
        ("X-A72-Nonce", n),
        ("X-A72-Sign", sig),
    ];
    let (code, body) = req(port, "GET", "/ping", &h, b"");
    assert_eq!(
        code, 403,
        "local tools without Origin only pass during pairing"
    );
    assert_eq!(body["error"], "origin-denied");
    // inside the pairing window the same request passes
    state.open_pair_window(60);
    let n2 = bridge::make_nonce();
    let sig2 = bridge::sign_v1(&state.token, "GET", "/ping", &t, &n2);
    let h2 = vec![("X-A72-Time", t), ("X-A72-Nonce", n2), ("X-A72-Sign", sig2)];
    let (c2, _) = req(port, "GET", "/ping", &h2, b"");
    assert_eq!(c2, 200);
}

// ---- single-instance law (BRIDGE-API §1) — via the bridge module lock ----

static INST_SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn instance_lock_is_exclusive_and_names_the_law() {
    let _g = INST_SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let a = afraim72_core::bridge::InstanceLock::acquire().expect("first acquire");
    let err = afraim72_core::bridge::InstanceLock::acquire().unwrap_err();
    assert!(err.contains("another AFRAIM72 instance"), "{err}");
    assert!(err.contains("single-instance law"), "{err}");
    drop(a);
    let b = afraim72_core::bridge::InstanceLock::acquire().expect("re-acquire after release");
    drop(b);
}

#[test]
fn stale_pid_lock_is_reclaimed() {
    let _g = INST_SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let path = std::env::temp_dir().join("afraim72-bridge.lock");
    std::fs::write(&path, b"999999999").unwrap();
    let l = afraim72_core::bridge::InstanceLock::acquire().expect("stale reclaimed");
    drop(l);
    let _ = std::fs::remove_file(&path);
}

// ---------------------------------------------------------------------------
// R8 bridge routes: duplicate-policy /add · /add-batch · /stats ·
// /items/name · /items/url · ef2 interop on /a72list — all inside the same
// HMAC gate, same wire style as the tests above.
// ---------------------------------------------------------------------------

use afraim72_core::settings::Settings;

fn spawn_bridge_with_settings(
    settings: Settings,
) -> (Arc<BridgeState>, u16, std::path::PathBuf, StopGuard) {
    let dir = tempfile::tempdir().unwrap().keep();
    let engine = Arc::new(Engine::new(dir.join("dl")));
    let state = Arc::new(BridgeState::new_with_settings(engine, settings, None));
    let server = bridge::bind(&state).unwrap();
    let port = server.port;
    let guard = StopGuard(server.stop_switch(), port);
    let state2 = Arc::clone(&state);
    std::thread::spawn(move || server.serve(state2));
    std::thread::sleep(Duration::from_millis(80));
    (state, port, dir, guard)
}

fn ask_settings() -> Settings {
    Settings {
        duplicate_policy: "ask".into(),
        ..Settings::default()
    }
}

/// Signed round-trip: v1 for empty-body calls, v2 over the body hash for
/// POSTs — the same wire dance the tests above spell out inline.
fn call(
    state: &BridgeState,
    port: u16,
    method: &str,
    path: &str,
    body: &str,
) -> (u16, serde_json::Value) {
    if body.is_empty() {
        let hs = hdrs(signed_headers(&state.token, method, path, "", false));
        req(port, method, path, &hs, b"")
    } else {
        let hs = hdrs(signed_headers(
            &state.token,
            method,
            path,
            &sha_hex(body.as_bytes()),
            true,
        ));
        req(port, method, path, &hs, body.as_bytes())
    }
}

/// Register a real file as a genuinely Done item with a source URL — a
/// deterministic Done twin (no network, no race with any worker).
fn adopt_done(
    state: &BridgeState,
    port: u16,
    dir: &std::path::Path,
    name: &str,
    source_url: &str,
) -> String {
    let file = dir.join(name);
    std::fs::write(&file, b"adopted-bytes").unwrap();
    let body = format!(
        r#"{{"path":"{}","sourceUrl":"{source_url}"}}"#,
        file.display()
    );
    let (c, b) = call(state, port, "POST", "/adopt", &body);
    assert_eq!(c, 200, "{b}");
    b["id"].as_str().unwrap().to_string()
}

/// Poll /queue until some item reaches `want` (named panic on deadline).
fn wait_for_state(state: &BridgeState, port: u16, want: &str) {
    for _ in 0..250 {
        let hs = hdrs(signed_headers(&state.token, "GET", "/queue", "", false));
        let (_c, b) = req(port, "GET", "/queue", &hs, b"");
        let hit = b["items"]
            .as_array()
            .map(|a| a.iter().any(|i| i["state"] == want))
            .unwrap_or(false);
        if hit {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("queue never reached state {want:?} within the deadline");
}

fn queue_items(state: &BridgeState, port: u16) -> Vec<serde_json::Value> {
    let hs = hdrs(signed_headers(&state.token, "GET", "/queue", "", false));
    let (_c, b) = req(port, "GET", "/queue", &hs, b"");
    b["items"].as_array().cloned().unwrap_or_default()
}

#[test]
fn add_with_settings_ask_refuses_a_done_twin_by_name() {
    let (state, port, dir, _srv) = spawn_bridge_with_settings(ask_settings());
    let existing = adopt_done(
        &state,
        port,
        &dir,
        "twin.bin",
        "https://example.org/twin.bin",
    );
    let body = r#"{"url":"https://example.org/twin.bin","kind":"link"}"#;
    let (c, b) = call(&state, port, "POST", "/add", body);
    assert_eq!(c, 409, "{b}");
    assert_eq!(
        b["code"], "duplicate",
        "the engine refusal's Serialize shape"
    );
    assert_eq!(b["existing_id"], existing.as_str());
    assert_eq!(b["policy"], "ask");
    // and the queue still holds exactly the twin — nothing was added
    assert_eq!(queue_items(&state, port).len(), 1);
}

#[test]
fn add_body_policy_allow_overrides_ask_settings_and_adds_a_new_item() {
    let (state, port, dir, _srv) = spawn_bridge_with_settings(ask_settings());
    let srv = common::TestServer::start(vec![7u8; 50_000]);
    let existing = adopt_done(&state, port, &dir, "twin2.bin", &srv.url);
    let body = format!(r#"{{"url":"{}","kind":"link","policy":"allow"}}"#, srv.url);
    let (c, b) = call(&state, port, "POST", "/add", &body);
    assert_eq!(c, 200, "{b}");
    let fresh = b["id"].as_str().unwrap().to_string();
    assert_ne!(fresh, existing, "allow adds a NEW item over the Done twin");
    assert_eq!(queue_items(&state, port).len(), 2);
}

#[test]
fn add_body_policy_resume_reuses_the_done_twin_id() {
    let (state, port, dir, _srv) = spawn_bridge();
    let existing = adopt_done(
        &state,
        port,
        &dir,
        "twin3.bin",
        "https://example.org/twin3.bin",
    );
    let body = r#"{"url":"https://example.org/twin3.bin","kind":"link","policy":"resume"}"#;
    let (c, b) = call(&state, port, "POST", "/add", body);
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["id"], existing.as_str(), "resume REUSES the twin id");
    assert_eq!(
        queue_items(&state, port).len(),
        1,
        "nothing was added — the twin was reused"
    );
}

#[test]
fn add_policy_numbered_bumps_the_display_name() {
    let (state, port, dir, _srv) = spawn_bridge();
    let srv = common::TestServer::start(vec![3u8; 20_000]);
    let existing = adopt_done(&state, port, &dir, "num.bin", &srv.url);
    let body = format!(
        r#"{{"url":"{}","kind":"link","name":"num.bin","policy":"numbered"}}"#,
        srv.url
    );
    let (c, b) = call(&state, port, "POST", "/add", &body);
    assert_eq!(c, 200, "{b}");
    assert_ne!(b["id"].as_str().unwrap(), existing.as_str());
    let names: Vec<String> = queue_items(&state, port)
        .iter()
        .map(|i| i["name"].as_str().unwrap_or_default().to_string())
        .collect();
    assert!(
        names.contains(&"num.bin".to_string()) && names.contains(&"num (2).bin".to_string()),
        "numbered bumped the display name: {names:?}"
    );
}

#[test]
fn add_unknown_policy_is_a_named_400() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let body = r#"{"url":"https://example.org/x.bin","kind":"link","policy":"yolo"}"#;
    let (c, b) = call(&state, port, "POST", "/add", body);
    assert_eq!(c, 400, "{b}");
    let err = b["error"].as_str().unwrap();
    assert!(
        err.contains("yolo") && err.contains("ask|numbered|resume|allow"),
        "{err}"
    );
}

#[test]
fn items_name_renames_in_queue_and_refuses_empty_and_unknown() {
    let (state, port, dir, _srv) = spawn_bridge();
    let id = adopt_done(&state, port, &dir, "r.bin", "https://example.org/r.bin");
    let body = format!(r#"{{"id":"{id}","name":"renamed.bin"}}"#);
    let (c, b) = call(&state, port, "POST", "/items/name", &body);
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["ok"], true);
    // the new display name is visible in /queue
    let items = queue_items(&state, port);
    assert_eq!(items[0]["name"], "renamed.bin");
    // whitespace-only name → named 400
    let body = format!(r#"{{"id":"{id}","name":"   "}}"#);
    let (c2, b2) = call(&state, port, "POST", "/items/name", &body);
    assert_eq!(c2, 400);
    assert!(b2["error"].as_str().unwrap().contains("empty"), "{b2}");
    // unknown id → the engine's 404 mapping (same as the other item routes)
    let (c3, b3) = call(
        &state,
        port,
        "POST",
        "/items/name",
        r#"{"id":"d-99999","name":"z.bin"}"#,
    );
    assert_eq!(c3, 404);
    assert_eq!(b3["error"], "id not found");
}

#[test]
fn items_url_rewrites_a_paused_item_in_place() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let srv = common::TestServer::start(vec![0u8; 8_000_000]);
    // stretched transfer so the pause lands mid-flight, not after completion
    srv.set_mode(common::Mode::SlowBytes(1024, 2000));
    let body = format!(r#"{{"url":"{}","kind":"link","name":"slow.bin"}}"#, srv.url);
    let (c1, b1) = call(&state, port, "POST", "/add", &body);
    assert_eq!(c1, 200, "{b1}");
    let id = b1["id"].as_str().unwrap().to_string();
    let (c2, b2) = call(&state, port, "POST", "/pause-all", "{}");
    assert_eq!(c2, 200, "{b2}");
    wait_for_state(&state, port, "paused");
    let new_url = "https://example.org/moved.bin";
    let body = format!(r#"{{"id":"{id}","url":"{new_url}"}}"#);
    let (c3, b3) = call(&state, port, "POST", "/items/url", &body);
    assert_eq!(c3, 200, "{b3}");
    assert_eq!(b3["ok"], true);
    // honest in-place rewrite: the engine item's url IS the new one
    let items = state.engine.items.lock().unwrap();
    assert_eq!(items.iter().find(|i| i.id == id).unwrap().url, new_url);
}

#[test]
fn items_url_parks_for_a_live_active_worker_and_answers_ok() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let srv = common::TestServer::start(vec![0u8; 8_000_000]);
    // stretched transfer so the worker is still mid-flight on the next hop
    srv.set_mode(common::Mode::SlowBytes(1024, 2000));
    let body = format!(r#"{{"url":"{}","kind":"link","name":"live.bin"}}"#, srv.url);
    let (c1, b1) = call(&state, port, "POST", "/add", &body);
    assert_eq!(c1, 200, "{b1}");
    let id = b1["id"].as_str().unwrap().to_string();
    let new_url = "https://example.org/live-new.bin";
    let body = format!(r#"{{"id":"{id}","url":"{new_url}"}}"#);
    let (c2, b2) = call(&state, port, "POST", "/items/url", &body);
    assert_eq!(c2, 200, "{b2}");
    assert_eq!(b2["ok"], true);
    // the ACTIVE item keeps its own url on the list (the worker owns it —
    // the change rides the live mailbox instead)
    let items = state.engine.items.lock().unwrap();
    assert_eq!(items.iter().find(|i| i.id == id).unwrap().url, srv.url);
    drop(items);
    let _ = call(&state, port, "POST", "/pause-all", "{}"); // stop the worker
}

#[test]
fn stats_matches_the_list_after_one_real_done_add() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let srv = common::TestServer::start(vec![7u8; 50_000]);
    let body = format!(r#"{{"url":"{}","kind":"link"}}"#, srv.url);
    let (c1, b1) = call(&state, port, "POST", "/add", &body);
    assert_eq!(c1, 200, "{b1}");
    wait_for_state(&state, port, "done");
    let hs = hdrs(signed_headers(&state.token, "GET", "/stats", "", false));
    let (c2, s) = req(port, "GET", "/stats", &hs, b"");
    assert_eq!(c2, 200);
    assert!(
        s["session"]["completed"].as_u64().unwrap_or(0) >= 1,
        "a real completed download is counted: {s}"
    );
    // numbers consistent with the live list
    assert_eq!(s["list"]["total"].as_u64(), Some(1));
    assert_eq!(s["list"]["by_state"]["done"].as_u64(), Some(1));
    assert_eq!(s["list"]["bytes_total_sum"].as_u64(), Some(50_000));
    assert_eq!(s["list"]["bytes_done_sum"].as_u64(), Some(50_000));
}

#[test]
fn add_batch_expands_the_range_into_queue_items() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let srv = common::TestServer::start(vec![1u8; 10_000]);
    let tmpl = format!("http://127.0.0.1:{}/f{{n}}.bin", srv.port());
    let body = serde_json::json!({
        "url_template": tmpl,
        "placeholder": "n",
        "from": 1,
        "to": 3,
    })
    .to_string();
    let (c1, b1) = call(&state, port, "POST", "/add-batch", &body);
    assert_eq!(c1, 200, "{b1}");
    assert_eq!(b1["count"].as_u64(), Some(3));
    let ids = b1["ids"].as_array().unwrap();
    assert_eq!(ids.len(), 3);
    let uniq: std::collections::HashSet<&str> = ids.iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(uniq.len(), 3, "three distinct ids");
    // the asterisk placeholder renders too (2 more items)
    let tmpl2 = format!("http://127.0.0.1:{}/g*.bin", srv.port());
    let body = serde_json::json!({
        "url_template": tmpl2,
        "placeholder": "*",
        "from": 1,
        "to": 2,
    })
    .to_string();
    let (c2, b2) = call(&state, port, "POST", "/add-batch", &body);
    assert_eq!(c2, 200, "{b2}");
    assert_eq!(b2["count"].as_u64(), Some(2));
    assert_eq!(
        queue_items(&state, port).len(),
        5,
        "all five landed in the queue"
    );
}

#[test]
fn add_batch_unknown_placeholder_is_a_named_400() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let body = serde_json::json!({
        "url_template": "http://127.0.0.1:9/f{n}.bin",
        "placeholder": "z",
        "from": 1,
        "to": 3,
    })
    .to_string();
    let (c, b) = call(&state, port, "POST", "/add-batch", &body);
    assert_eq!(c, 400, "{b}");
    let err = b["error"].as_str().unwrap();
    assert!(err.contains("z") && err.contains("* | n | a"), "{err}");
}

#[test]
fn add_batch_over_cap_refuses_with_the_cap_numbers() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let body = serde_json::json!({
        "url_template": "http://127.0.0.1:9/f{n}.bin",
        "placeholder": "n",
        "from": 1,
        "to": 501,
    })
    .to_string();
    let (c, b) = call(&state, port, "POST", "/add-batch", &body);
    assert_eq!(c, 400, "{b}");
    let err = b["error"].as_str().unwrap();
    assert!(
        err.contains("501") && err.contains("500"),
        "cap refusal names both numbers: {err}"
    );
    // the refusal happened before any spawn — nothing landed
    assert_eq!(queue_items(&state, port).len(), 0);
}

#[test]
fn a72list_format_ef2_exports_url_only_blocks() {
    let (state, port, dir, _srv) = spawn_bridge();
    adopt_done(&state, port, &dir, "one.bin", "https://example.org/one.bin");
    adopt_done(&state, port, &dir, "two.bin", "https://example.org/two.bin");
    // v1 signs the query-stripped path — the query itself rides unsigned
    let hs = hdrs(signed_headers(&state.token, "GET", "/a72list", "", false));
    let (c, b) = req(port, "GET", "/a72list?format=ef2", &hs, b"");
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["format"], "ef2");
    assert_eq!(b["count"].as_u64(), Some(2));
    let doc = b["document"].as_str().unwrap();
    assert!(doc.contains('<') && doc.contains('>'), "ef2 blocks: {doc}");
    assert!(doc.contains("https://example.org/one.bin"));
    assert!(doc.contains("https://example.org/two.bin"));
    // unknown format → named 400
    let h = hdrs(signed_headers(&state.token, "GET", "/a72list", "", false));
    let (c2, b2) = req(port, "GET", "/a72list?format=csv", &h, b"");
    assert_eq!(c2, 400);
    assert!(b2["error"].as_str().unwrap().contains("csv"), "{b2}");
    // the default (query-less) export is untouched: JSON document wrapper
    let hs = hdrs(signed_headers(&state.token, "GET", "/a72list", "", false));
    let (c3, b3) = req(port, "GET", "/a72list", &hs, b"");
    assert_eq!(c3, 200);
    assert_eq!(b3["ok"], true);
    assert!(b3["document"].is_object(), "a72list JSON export unchanged");
}

#[test]
fn a72list_import_ef2_adds_and_discloses_dropped_headers() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let text = "<\nhttps://example.org/alpha.zip\nreferer: https://example.org/\nfilename: alpha.zip\n>\n<\nhttps://example.org/beta.zip\n>\n";
    let body = serde_json::json!({ "text": text }).to_string();
    let (c, b) = call(&state, port, "POST", "/a72list/import-ef2", &body);
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["ok"], true);
    assert_eq!(b["count"].as_u64(), Some(2));
    assert_eq!(b["added"].as_array().unwrap().len(), 2);
    assert_eq!(
        b["headers_dropped"].as_u64(),
        Some(1),
        "the referer entry is counted, dropped, and disclosed"
    );
    assert!(
        b["note"]
            .as_str()
            .unwrap()
            .contains("referer/cookie/user-agent"),
        "{b}"
    );
    // the ef2 filename became the display name; the bare URL derived its own
    let names: Vec<String> = queue_items(&state, port)
        .iter()
        .map(|i| i["name"].as_str().unwrap_or_default().to_string())
        .collect();
    assert!(names.contains(&"alpha.zip".to_string()), "{names:?}");
    assert!(names.contains(&"beta.zip".to_string()), "{names:?}");
}

#[test]
fn a72list_import_ef2_refuses_bad_text_with_the_line_number() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let text = "https://x/1.iso\n<\nhttps://x/2.iso\nport: 9\n>\n";
    let body = serde_json::json!({ "text": text }).to_string();
    let (c, b) = call(&state, port, "POST", "/a72list/import-ef2", &body);
    assert_eq!(c, 400, "{b}");
    let err = b["error"].as_str().unwrap();
    assert!(err.contains("line 4") && err.contains("port"), "{err}");
    // nothing landed
    assert_eq!(queue_items(&state, port).len(), 0);
}

#[test]
fn settings_duplicate_policy_runtime_change_then_named_refusal() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let done_url = "https://example.org/twin.bin";
    {
        let d = &_dir;
        adopt_done(&state, port, d, "twin.bin", done_url);
    }
    // NOTE: a live ACTIVE twin would be caught earlier by the pre-R8 wire law
    // (409 already-in-queue) — this test pins the POLICY refusal on a DONE
    // twin, which reaches add_checked.
    // runtime change ask → the NEXT add refuses by name
    let (c1, b1) = call(
        &state,
        port,
        "POST",
        "/settings/duplicate-policy",
        r#"{"policy":"ask"}"#,
    );
    assert_eq!(c1, 200, "{b1}");
    assert_eq!(b1["duplicate_policy"], "ask");
    let (c2, b2) = call(
        &state,
        port,
        "POST",
        "/add",
        &serde_json::json!({"url": done_url}).to_string(),
    );
    assert_eq!(c2, 409, "{b2}");
    assert_eq!(b2["code"], "duplicate");
    // unknown value refused by the SAME law the store validates on load
    let (c3, b3) = call(
        &state,
        port,
        "POST",
        "/settings/duplicate-policy",
        r#"{"policy":"strict"}"#,
    );
    assert_eq!(c3, 400);
    assert!(b3["error"].as_str().unwrap().contains("strict"), "{b3}");
}

#[test]
fn settings_on_complete_set_clear_and_named_rejections() {
    let (state, port, _dir, _srv) = spawn_bridge();
    // set
    let (c1, b1) = call(
        &state,
        port,
        "POST",
        "/settings/on-complete",
        r#"{"command":"/usr/bin/true {path}"}"#,
    );
    assert_eq!(c1, 200, "{b1}");
    assert_eq!(b1["command"].as_str(), Some("/usr/bin/true {path}"));
    // empty string is a named refusal (null is the OFF command)
    let (c2, b2) = call(
        &state,
        port,
        "POST",
        "/settings/on-complete",
        r#"{"command":""}"#,
    );
    assert_eq!(c2, 400);
    assert!(b2["error"].as_str().unwrap().contains("null"), "{b2}");
    // clear
    let (c3, b3) = call(
        &state,
        port,
        "POST",
        "/settings/on-complete",
        r#"{"command":null}"#,
    );
    assert_eq!(c3, 200, "{b3}");
    assert!(b3["command"].is_null());
    // wrong type
    let (c4, b4) = call(
        &state,
        port,
        "POST",
        "/settings/on-complete",
        r#"{"command":5}"#,
    );
    assert_eq!(c4, 400);
    assert!(
        b4["error"]
            .as_str()
            .unwrap()
            .contains("expected a string or null"),
        "{b4}"
    );
}

#[test]
fn add_stop_keep_wires_finalize_partial_for_unknown_length_stream() {
    // A server that streams bytes with NO Content-Length and never closes:
    // the only honest way to finish it is the R8-2 "stop and keep" opt-in.
    use std::io::Write as _;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let lport = listener.local_addr().unwrap().port();
    let srv = std::thread::spawn(move || loop {
        let (mut sock, _) = match listener.accept() {
            Ok(s) => s,
            Err(_) => return,
        };
        let _ = std::thread::spawn(move || {
            let chunk = [0xA7u8; 4096];
            // header WITHOUT Content-Length, then an endless body
            let _ = sock
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\n\r\n");
            for _ in 0..64 {
                if sock.write_all(&chunk).is_err() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            std::thread::sleep(std::time::Duration::from_secs(600));
        });
    });
    let (state, port, _dir, _srv) = spawn_bridge();
    let body = serde_json::json!({
        "url": format!("http://127.0.0.1:{lport}/live-stream.bin"),
        "stop_keep": true,
    })
    .to_string();
    let (c, b) = call(&state, port, "POST", "/add", &body);
    assert_eq!(c, 200, "{b}");
    let id = b["id"].as_str().unwrap().to_string();
    // wait until bytes are actually flowing
    let mut seen = 0u64;
    for _ in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let items = state.engine.items.lock().unwrap();
        seen = items
            .iter()
            .find(|i| i.id == id)
            .map(|i| i.bytes_done)
            .unwrap_or(0);
        if seen > 8192 {
            break;
        }
    }
    assert!(seen > 8192, "stream never produced bytes (seen={seen})");
    // pause → FinalizePartial turns the stop into a Done item with a real file
    let (c2, b2) = call(&state, port, "POST", "/pause-all", "{}");
    assert_eq!(c2, 200, "{b2}");
    // the worker finalizes within a second of the stop
    let mut done = false;
    let mut dest_path = String::new();
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let items = state.engine.items.lock().unwrap();
        if let Some(it) = items.iter().find(|i| i.id == id) {
            if matches!(it.state, afraim72_core::engine::State::Done) {
                done = true;
                dest_path = it.dest.clone().unwrap_or_default();
                break;
            }
        }
    }
    assert!(done, "stop_keep item never finalized to Done");
    let meta = std::fs::metadata(&dest_path);
    assert!(meta.is_ok(), "finalized file missing at {dest_path}");
    assert!(meta.unwrap().len() > 0, "finalized file is empty");
    drop(srv);
}

// ---------------------------------------------------------------------------
// R9-8 — serve-mode auth hardening: ban after N failed auths (5 in a 300s
// window → 600s ban) + security headers on EVERY response. The AuthGuard is
// in-memory only (a restart clears every ban — documented recovery), counts
// only real auth failures on gated routes (never /ping, never GET /pair),
// resets on successful auth, and keys peers by TCP peer IP — never by
// X-Forwarded-For. Loopback tests all share 127.0.0.1, so distinct peers are
// simulated through the AuthGuard's public test seam and ban/expiry is driven
// deterministically through its injectable clock (no real sockets per IP).
// ---------------------------------------------------------------------------

use afraim72_core::bridge::{AuthGuard, BAN_AFTER_FAILED_AUTHS, BAN_DURATION_SECS};
use std::collections::HashMap;

/// Raw wire round-trip returning the response HEAD (status + lower-cased
/// headers) as well as the JSON body — the R9-8 header assertions need the
/// actual response head, which the plain `req` helper above discards.
fn req_raw(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, String)],
    body: &[u8],
) -> (u16, HashMap<String, String>, serde_json::Value) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n");
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str(&format!(
        "Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    ));
    s.write_all(head.as_bytes()).unwrap();
    s.write_all(body).unwrap();
    let mut resp = Vec::new();
    let _ = s.read_to_end(&mut resp);
    let txt = String::from_utf8_lossy(&resp);
    let status: u16 = txt
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let (head_txt, body_txt) = match txt.split_once("\r\n\r\n") {
        Some((h, b)) => (h, b),
        None => (txt.as_ref(), ""),
    };
    let mut resp_headers = HashMap::new();
    for line in head_txt.lines().skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            resp_headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let payload =
        serde_json::from_str::<serde_json::Value>(body_txt).unwrap_or(serde_json::Value::Null);
    (status, resp_headers, payload)
}

/// Bridge whose AuthGuard the test controls (injectable clock / peer seam).
fn spawn_bridge_with_auth(
    auth: AuthGuard,
) -> (Arc<BridgeState>, u16, std::path::PathBuf, StopGuard) {
    let dir = tempfile::tempdir().unwrap().keep();
    let engine = Arc::new(Engine::new(dir.join("dl")));
    let state = Arc::new(BridgeState::new(engine).with_auth_guard(auth));
    let server = bridge::bind(&state).unwrap();
    let port = server.port;
    let guard = StopGuard(server.stop_switch(), port);
    let state2 = Arc::clone(&state);
    std::thread::spawn(move || server.serve(state2));
    std::thread::sleep(Duration::from_millis(80));
    (state, port, dir, guard)
}

/// Valid-shape auth headers carrying a GARBAGE signature: the wire law names
/// this bad-token, and under R9-8 each one on a gated route is a counted
/// auth failure. (Origin is a valid extension origin so the failure reaches
/// the HMAC gate — origin denials are a different, uncounted error.)
fn garbage_signed_headers() -> Vec<(&'static str, String)> {
    let t = bridge::now_secs().to_string();
    let n = bridge::make_nonce();
    let sig = "deadbeef".repeat(8); // 64 hex chars — well-formed, wrong
    vec![
        ("Origin", "chrome-extension://abcdef-test".to_string()),
        ("X-A72-Time", t),
        ("X-A72-Nonce", n),
        ("X-A72-Sign", sig),
    ]
}

/// Append extra headers to a signed-header set (used to pin the
/// X-Forwarded-For absence law).
fn hdrs_with(
    mut base: Vec<(&'static str, String)>,
    extra: &[(&'static str, String)],
) -> Vec<(&'static str, String)> {
    base.extend_from_slice(extra);
    base
}

fn assert_security_headers(h: &HashMap<String, String>) {
    assert_eq!(
        h.get("x-frame-options").map(String::as_str),
        Some("DENY"),
        "{h:?}"
    );
    assert_eq!(
        h.get("x-content-type-options").map(String::as_str),
        Some("nosniff"),
        "{h:?}"
    );
    assert_eq!(
        h.get("referrer-policy").map(String::as_str),
        Some("no-referrer"),
        "{h:?}"
    );
}

#[test]
fn ban_after_n_failed_signatures() {
    let (state, port, _dir, _srv) = spawn_bridge();
    // Exactly BAN_AFTER_FAILED_AUTHS garbage-signature requests on the gated
    // /queue route: each one is still a plain named 401 while counting.
    for i in 0..BAN_AFTER_FAILED_AUTHS {
        let hs = hdrs(garbage_signed_headers());
        let (c, b) = req(port, "GET", "/queue", &hs, b"");
        assert_eq!(c, 401, "failure #{i} is a normal auth error yet: {b}");
        assert_eq!(b["error"], "bad-token");
    }
    assert!(
        state.auth.is_banned("127.0.0.1").is_some(),
        "the 5th failure inside the window bans the peer"
    );
    assert_eq!(
        state.auth.failures_for_peer("127.0.0.1"),
        0,
        "the failure counter cleared when the ban issued"
    );
    // The 6th request — even with a VALID signature — is blocked by the ban.
    let hs = hdrs(signed_headers(&state.token, "GET", "/queue", "", false));
    let (c, b) = req(port, "GET", "/queue", &hs, b"");
    assert_eq!(c, 403, "{b}");
    assert_eq!(b["ok"], false);
    assert_eq!(b["error"], "banned");
    let retry = b["retry_after_secs"].as_u64().unwrap_or(0);
    assert!(
        retry > 0 && retry <= BAN_DURATION_SECS,
        "the ban names the remaining wait: {b}"
    );
}

#[test]
fn ban_expires_after_window() {
    // Injectable clock: ban at t, advance past BAN_DURATION_SECS → valid
    // signed requests succeed again. No sleeping, no real sockets per IP.
    let t = Arc::new(std::sync::atomic::AtomicU64::new(1_000_000));
    let tc = Arc::clone(&t);
    let auth = AuthGuard::auth_guard_for_test(Box::new(move || {
        tc.load(std::sync::atomic::Ordering::SeqCst)
    }));
    let (state, port, _dir, _srv) = spawn_bridge_with_auth(auth);
    // Ban the loopback peer through the real request path (5 garbage auths).
    for _ in 0..BAN_AFTER_FAILED_AUTHS {
        let hs = hdrs(garbage_signed_headers());
        let (c, _b) = req(port, "GET", "/queue", &hs, b"");
        assert_eq!(c, 401);
    }
    // 100s before expiry: still banned, and the body names the exact wait.
    t.store(
        1_000_000 + BAN_DURATION_SECS - 100,
        std::sync::atomic::Ordering::SeqCst,
    );
    let hs = hdrs(signed_headers(&state.token, "GET", "/queue", "", false));
    let (c, b) = req(port, "GET", "/queue", &hs, b"");
    assert_eq!(c, 403, "{b}");
    assert_eq!(b["error"], "banned");
    assert_eq!(b["retry_after_secs"].as_u64(), Some(100));
    // Past the ban duration the expiry unblocks the peer naturally: the same
    // peer with a valid signature goes through the normal gate again.
    t.store(
        1_000_000 + BAN_DURATION_SECS + 1,
        std::sync::atomic::Ordering::SeqCst,
    );
    let hs = hdrs(signed_headers(&state.token, "GET", "/queue", "", false));
    let (c, b) = req(port, "GET", "/queue", &hs, b"");
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["ok"], true);
}

#[test]
fn security_headers_on_every_response() {
    let (state, port, _dir, _srv) = spawn_bridge();
    // Success path (/queue).
    let hs = hdrs(signed_headers(&state.token, "GET", "/queue", "", false));
    let (c, h, b) = req_raw(port, "GET", "/queue", &hs, b"");
    assert_eq!(c, 200, "{b}");
    assert_security_headers(&h);
    // Error path: 404 unknown route (with valid auth).
    let hs = hdrs(signed_headers(
        &state.token,
        "GET",
        "/no-such-route",
        "",
        false,
    ));
    let (c, h, b) = req_raw(port, "GET", "/no-such-route", &hs, b"");
    assert_eq!(c, 404, "{b}");
    assert_eq!(b["error"], "not-found");
    assert_security_headers(&h);
    // /ping — the open route gets them too.
    let hs = hdrs(signed_headers(&state.token, "GET", "/ping", "", false));
    let (c, h, b) = req_raw(port, "GET", "/ping", &hs, b"");
    assert_eq!(c, 200, "{b}");
    assert_security_headers(&h);
}

#[test]
fn pair_route_exempt_from_ban() {
    let (state, port, _dir, _srv) = spawn_bridge();
    // Hammer GET /pair 10× with garbage signatures: the pairing route is
    // unsigned and EXEMPT from ban counting — every answer is the normal
    // pairing response (auto-pair window + extension origin), never a 401
    // that feeds the counter.
    for _ in 0..10 {
        let hs = hdrs(garbage_signed_headers());
        let (c, b) = req(port, "GET", "/pair", &hs, b"");
        assert_eq!(c, 200, "pairing stays open and unsigned: {b}");
        assert_eq!(b["ok"], true);
    }
    // A wrong wizard code (computed to actually differ) is the route's own
    // 403 — also not an auth failure.
    let code = if state.pair_code == "000000" {
        "111111"
    } else {
        "000000"
    };
    let hs = hdrs(garbage_signed_headers());
    let (c, b) = req(port, "GET", &format!("/pair?code={code}"), &hs, b"");
    assert_eq!(c, 403);
    assert_eq!(b["error"], "wrong-code");
    // Nothing counted, and a gated route still behaves normally for valid
    // auth after the hammering.
    assert_eq!(state.auth.failures_for_peer("127.0.0.1"), 0);
    let hs = hdrs(signed_headers(&state.token, "GET", "/queue", "", false));
    let (c, b) = req(port, "GET", "/queue", &hs, b"");
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["ok"], true);
}

#[test]
fn good_auth_unaffected_while_other_peer_banned() {
    let (state, port, _dir, _srv) = spawn_bridge();
    // Simulate a DIFFERENT peer being banned via the test seam: loopback
    // tests all share 127.0.0.1, so the override pins the ban key.
    state
        .auth
        .set_peer_key_override_for_test(Some("attacker-peer"));
    for _ in 0..BAN_AFTER_FAILED_AUTHS {
        let hs = hdrs(garbage_signed_headers());
        let (c, _b) = req(port, "GET", "/queue", &hs, b"");
        assert_eq!(c, 401);
    }
    assert!(
        state.auth.is_banned("attacker-peer").is_some(),
        "the simulated peer is banned"
    );
    // Back to real socket-derived keys: a DIFFERENT peer with valid auth is
    // completely unaffected by the other peer's ban.
    state.auth.set_peer_key_override_for_test(None);
    let hs = hdrs(signed_headers(&state.token, "GET", "/queue", "", false));
    let (c, b) = req(port, "GET", "/queue", &hs, b"");
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["ok"], true);
    // And the banned peer stays banned even presenting a VALID signature.
    state
        .auth
        .set_peer_key_override_for_test(Some("attacker-peer"));
    let hs = hdrs(signed_headers(&state.token, "GET", "/queue", "", false));
    let (c, b) = req(port, "GET", "/queue", &hs, b"");
    assert_eq!(c, 403, "{b}");
    assert_eq!(b["error"], "banned");
    state.auth.set_peer_key_override_for_test(None);
}

#[test]
fn ban_counts_only_auth_failures() {
    let (state, port, _dir, _srv) = spawn_bridge();
    // Non-auth errors with VALID auth must never move the counter: a 404
    // unknown route ...
    for _ in 0..3 {
        let hs = hdrs(signed_headers(
            &state.token,
            "GET",
            "/definitely-not-a-route",
            "",
            false,
        ));
        let (c, b) = req(port, "GET", "/definitely-not-a-route", &hs, b"");
        assert_eq!(c, 404, "{b}");
        assert_eq!(b["error"], "not-found");
    }
    // ... and a route-level 400 (named validation refusal).
    let body = serde_json::json!({
        "url_template": "http://127.0.0.1:9/f{n}.bin",
        "placeholder": "z",
        "from": 1,
        "to": 2,
    })
    .to_string();
    let (c, b) = call(&state, port, "POST", "/add-batch", &body);
    assert_eq!(c, 400, "{b}");
    assert!(b["error"].as_str().unwrap().contains("z"), "{b}");
    assert_eq!(
        state.auth.failures_for_peer("127.0.0.1"),
        0,
        "non-auth errors never count"
    );
    // Four REAL auth failures — one below the ban threshold.
    for _ in 0..(BAN_AFTER_FAILED_AUTHS - 1) {
        let hs = hdrs(garbage_signed_headers());
        let (c, _b) = req(port, "GET", "/queue", &hs, b"");
        assert_eq!(c, 401);
    }
    assert_eq!(
        state.auth.failures_for_peer("127.0.0.1"),
        BAN_AFTER_FAILED_AUTHS - 1,
        "exactly the four real failures counted — nothing else"
    );
    assert!(
        state.auth.is_banned("127.0.0.1").is_none(),
        "not banned yet"
    );
    // A valid request still goes through — and resets the counter.
    let hs = hdrs(signed_headers(&state.token, "GET", "/queue", "", false));
    let (c, b) = req(port, "GET", "/queue", &hs, b"");
    assert_eq!(c, 200, "{b}");
    assert_eq!(state.auth.failures_for_peer("127.0.0.1"), 0);
}

#[test]
fn forwarded_header_never_consulted() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let xff = (
        "X-Forwarded-For",
        "9.9.9.9, 10.10.10.10".to_string(), // claimed client chain
    );
    // Garbage signatures carrying a spoofed X-Forwarded-For: the failures
    // MUST land on the real socket peer (127.0.0.1), never on the spoofed
    // identity — the bridge trusts only the socket.
    for _ in 0..BAN_AFTER_FAILED_AUTHS {
        let hs = hdrs_with(garbage_signed_headers(), std::slice::from_ref(&xff));
        let (c, _b) = req(port, "GET", "/queue", &hs, b"");
        assert_eq!(c, 401);
    }
    assert!(
        state.auth.is_banned("127.0.0.1").is_some(),
        "ban decision unchanged: the real peer is banned despite the spoofed header"
    );
    assert!(state.auth.is_banned("9.9.9.9").is_none());
    assert_eq!(state.auth.failures_for_peer("9.9.9.9"), 0);
    // The spoofed value cannot buy the real peer out either: still banned.
    let hs = hdrs_with(
        signed_headers(&state.token, "GET", "/queue", "", false),
        std::slice::from_ref(&xff),
    );
    let (c, b) = req(port, "GET", "/queue", &hs, b"");
    assert_eq!(c, 403, "{b}");
    assert_eq!(b["error"], "banned");
    // And on the success path responses behave IDENTICALLY with and without
    // the header (pinned absence — no lookup, no influence, ever).
    let hs = hdrs(signed_headers(&state.token, "GET", "/ping", "", false));
    let (c1, _h1, b1) = req_raw(port, "GET", "/ping", &hs, b"");
    let hs = hdrs_with(
        signed_headers(&state.token, "GET", "/ping", "", false),
        &[xff],
    );
    let (c2, _h2, b2) = req_raw(port, "GET", "/ping", &hs, b"");
    assert_eq!((c1, &b1), (c2, &b2), "XFF must not change any response");
}

// ---------------------------------------------------------------------------
// R9-4: the structured-log surface. The bridge must expose the engine's
// event ring incrementally: `since` returns only newer entries, `level`
// filters by minimum severity, malformed params are named 400s.
// ---------------------------------------------------------------------------

#[test]
fn log_route_since_wire() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let hs = hdrs(signed_headers(&state.token, "GET", "/log", "", false));

    // Baseline: the ring already holds session events (bind/serve). Snapshot
    // the newest seq, then poll incrementally.
    let (c, b) = req(port, "GET", "/log", &hs, b"");
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["ok"], true);
    let events = b["events"].as_array().cloned().unwrap_or_default();
    let newest = events
        .last()
        .map(|e| e["seq"].as_u64().unwrap())
        .unwrap_or(0);
    // Ascending order, no duplicates (whatever the session logged so far).
    for w in events.windows(2) {
        assert!(w[0]["seq"].as_u64().unwrap() < w[1]["seq"].as_u64().unwrap());
    }

    // since=newest → empty (nothing new yet). NOTE: the v1 signature covers
    // the path only — the query rides the URL but not the string-to-sign.
    let q = format!("/log?since={newest}");
    // Fresh signature per request — nonces are single-use (replay law).
    let mk = || hdrs(signed_headers(&state.token, "GET", "/log", "", false));
    let (c, b) = req(port, "GET", &q, &mk(), b"");
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["events"].as_array().unwrap().len(), 0);

    // Trigger engine activity → since poll returns exactly the new entries.
    let hs_add = hdrs(signed_headers(&state.token, "POST", "/add", "", false));
    let body = serde_json::json!({
        "url": "http://127.0.0.1:9/log-probe.bin",
        "path": _dir.join("dl").to_string_lossy(),
    })
    .to_string()
    .into_bytes();
    let (c, b) = req(port, "POST", "/add", &hs_add, &body);
    assert_eq!(c, 200, "{b}");
    let (c, b) = req(port, "GET", &q, &mk(), b"");
    assert_eq!(c, 200, "{b}");
    let new_events = b["events"].as_array().unwrap();
    assert!(
        !new_events.is_empty(),
        "engine activity after the snapshot must surface through /log?since"
    );
    for e in new_events {
        assert!(e["seq"].as_u64().unwrap() > newest);
    }

    // Level filter: warning-only polling never returns info-level entries.
    let hs3 = hdrs(signed_headers(&state.token, "GET", "/log", "", false));
    let (c, b) = req(port, "GET", "/log?level=warning", &hs3, b"");
    assert_eq!(c, 200, "{b}");
    assert_eq!(c, 200, "{b}");
    for e in b["events"].as_array().unwrap() {
        let lv = e["level"].as_str().unwrap();
        assert!(lv == "warning" || lv == "critical", "got {lv}");
    }

    // Malformed params are named 400s.
    for (q, err) in [
        ("/log?since=x", "bad-since"),
        ("/log?level=loud", "bad-level"),
        ("/log?limit=y", "bad-limit"),
    ] {
        let hsq = hdrs(signed_headers(&state.token, "GET", "/log", "", false));
        let (c, b) = req(port, "GET", q, &hsq, b"");
        assert_eq!(c, 400, "{q}: {b}");
        assert_eq!(b["error"], err);
    }
}

// ---------------------------------------------------------------------------
// R9 cycle-2 bridge exposure: /queue O-8 upgrade (sort/dir/limit/offset/ids),
// GET /sync, POST /inspect, the R9-1 cookie-jar routes, POST /add per-download
// headers+cookies, /stats disk line. Same wire law as above: v1 covers the
// PATH ONLY (queries ride the URL unsigned), fresh headers per request.
// ---------------------------------------------------------------------------

/// Signed round-trip to `path_with_query`: the signature covers the bare PATH
/// only, the query rides the URL (the same law the /log tests pin inline).
fn call_q(
    state: &BridgeState,
    port: u16,
    method: &str,
    path_with_query: &str,
    body: &str,
) -> (u16, serde_json::Value) {
    let path = path_with_query.split('?').next().unwrap_or(path_with_query);
    if body.is_empty() {
        let hs = hdrs(signed_headers(&state.token, method, path, "", false));
        req(port, method, path_with_query, &hs, b"")
    } else {
        let hs = hdrs(signed_headers(
            &state.token,
            method,
            path,
            &sha_hex(body.as_bytes()),
            true,
        ));
        req(port, method, path_with_query, &hs, body.as_bytes())
    }
}

/// A guaranteed-closed local port for dead-URL adds (bind-and-drop): the add
/// registers instantly and its worker fails fast — the items just sit in the
/// queue, exactly what the sort/ids wires need.
fn dead_local_port() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let p = l.local_addr().unwrap().port();
    drop(l);
    p
}

/// Register one queue item via POST /add with a dead local URL and a fixed
/// display name — no server, no worker to race, the item just sits in queue.
fn add_dead_named(state: &BridgeState, port: u16, name: &str) -> String {
    let dead = dead_local_port();
    let body =
        format!(r#"{{"url":"http://127.0.0.1:{dead}/{name}","kind":"link","name":"{name}"}}"#);
    let (c, b) = call(state, port, "POST", "/add", &body);
    assert_eq!(c, 200, "{b}");
    b["id"].as_str().unwrap().to_string()
}

#[test]
fn queue_sort_wire() {
    let (state, port, _dir, _srv) = spawn_bridge();
    // Insertion order z, a, m — sort by name must reorder them.
    let z = add_dead_named(&state, port, "z-queue.bin");
    let a = add_dead_named(&state, port, "a-queue.bin");
    let m = add_dead_named(&state, port, "m-queue.bin");
    let ids_of = |b: &serde_json::Value| -> Vec<String> {
        b["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["id"].as_str().unwrap().to_string())
            .collect()
    };
    // ASC by name.
    let (c, b) = call_q(&state, port, "GET", "/queue?sort=name&dir=asc", "");
    assert_eq!(c, 200, "{b}");
    assert_eq!(
        b["ok"], true,
        "the filtered response keeps the queue envelope"
    );
    assert_eq!(ids_of(&b), vec![a.clone(), m.clone(), z.clone()]);
    // DESC reverses it.
    let (c, b) = call_q(&state, port, "GET", "/queue?sort=name&dir=desc", "");
    assert_eq!(c, 200, "{b}");
    assert_eq!(ids_of(&b), vec![z, m, a]);
    // limit/offset ride the same filtered path.
    let (c, b) = call_q(&state, port, "GET", "/queue?sort=name&limit=2", "");
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["items"].as_array().unwrap().len(), 2);
    // Unknown sort/dir words and malformed numbers are named 400s.
    for (q, err) in [
        ("/queue?sort=price", "bad-sort"),
        ("/queue?dir=sideways", "bad-dir"),
        ("/queue?limit=many", "bad-limit"),
        ("/queue?offset=soon", "bad-offset"),
    ] {
        let (c, b) = call_q(&state, port, "GET", q, "");
        assert_eq!(c, 400, "{q}: {b}");
        assert_eq!(b["error"], err);
    }
}

#[test]
fn queue_ids_wire() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let id1 = add_dead_named(&state, port, "first.bin");
    let _id2 = add_dead_named(&state, port, "second.bin");
    let id3 = add_dead_named(&state, port, "third.bin");
    // Pipe-separated multi-id → EXACTLY those two, in the GIVEN order
    // (insertion order here is 1,2,3 — the request asks 1 then 3).
    let (c, b) = call_q(&state, port, "GET", &format!("/queue?ids={id1}|{id3}"), "");
    assert_eq!(c, 200, "{b}");
    let items = b["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{b}");
    assert_eq!(items[0]["id"], id1.as_str());
    assert_eq!(items[1]["id"], id3.as_str());
    // Reversed request order → reversed response (order is the caller's law).
    let (c, b) = call_q(&state, port, "GET", &format!("/queue?ids={id3}|{id1}"), "");
    assert_eq!(c, 200, "{b}");
    let items = b["items"].as_array().unwrap();
    assert_eq!(items[0]["id"], id3.as_str());
    assert_eq!(items[1]["id"], id1.as_str());
    // Unknown ids simply match nothing — never silently reordered/filled.
    let (c, b) = call_q(&state, port, "GET", "/queue?ids=d-99999", "");
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["items"].as_array().unwrap().len(), 0);
}

#[test]
fn queue_legacy_shape_unchanged() {
    let (state, port, dir, _srv) = spawn_bridge();
    // One deterministic Done item so the envelope is exercised populated.
    let _id = adopt_done(
        &state,
        port,
        &dir,
        "legacy.bin",
        "https://example.org/legacy.bin",
    );
    // No new params at all → the envelope is exactly what the route served
    // before the upgrade: top-level keys {ok, items} and nothing else.
    let (c, b) = call_q(&state, port, "GET", "/queue", "");
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["ok"], true);
    let mut keys: Vec<&str> = b.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, vec!["items", "ok"], "legacy envelope unchanged");
    assert_eq!(b["items"].as_array().unwrap().len(), 1);
    // Legacy search params alone (no sort/dir/limit/offset/ids) keep the same
    // envelope too — the upgrade is purely additive.
    let (c, b) = call_q(&state, port, "GET", "/queue?state=done", "");
    assert_eq!(c, 200, "{b}");
    let mut keys: Vec<&str> = b.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, vec!["items", "ok"]);
    assert_eq!(b["items"].as_array().unwrap().len(), 1);
}

#[test]
fn sync_route_wire() {
    let (state, port, _dir, _srv) = spawn_bridge();
    // Joining client: rid absent (=0) → the honest FULL snapshot with a rid.
    let (c, b) = call_q(&state, port, "GET", "/sync", "");
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["full"], true);
    assert!(b["rid"].as_u64().unwrap() >= 1);
    assert!(b.get("items").is_some() && b.get("removed").is_some());
    let rid0 = b["rid"].as_u64().unwrap();
    // A real mutation after the cursor: add (slow server) + pause-all — the
    // pause transition is revision-stamped, so the delta must list it.
    let srv = common::TestServer::start(vec![0u8; 4_000_000]);
    srv.set_mode(common::Mode::SlowBytes(1024, 2000));
    let body = format!(r#"{{"url":"{}","kind":"link","name":"sync.bin"}}"#, srv.url);
    let (c1, b1) = call(&state, port, "POST", "/add", &body);
    assert_eq!(c1, 200, "{b1}");
    let id = b1["id"].as_str().unwrap().to_string();
    let (c2, _b2) = call(&state, port, "POST", "/pause-all", "{}");
    assert_eq!(c2, 200);
    wait_for_state(&state, port, "paused");
    let (c3, b3) = call_q(&state, port, "GET", &format!("/sync?rid={rid0}"), "");
    assert_eq!(c3, 200, "{b3}");
    assert_eq!(b3["full"], false, "a valid cursor gets the delta shape");
    let items = b3["items"].as_array().unwrap();
    assert!(
        items.iter().any(|i| i["id"] == id.as_str()),
        "the paused item travels as full item JSON: {b3}"
    );
    assert!(items.iter().all(|i| i["state"] == "paused"));
    assert!(b3["rid"].as_u64().unwrap() > rid0, "the cursor advanced");
    // A FUTURE cursor (an older session's rid) is stale → full fallback.
    let fut = b3["rid"].as_u64().unwrap() + 1000;
    let (c4, b4) = call_q(&state, port, "GET", &format!("/sync?rid={fut}"), "");
    assert_eq!(c4, 200, "{b4}");
    assert_eq!(b4["full"], true);
    // Malformed rid is a named 400.
    let (c5, b5) = call_q(&state, port, "GET", "/sync?rid=x", "");
    assert_eq!(c5, 400);
    assert_eq!(b5["error"], "bad-rid");
}

#[test]
fn inspect_route_wire() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let srv = common::TestServer::start(vec![9u8; 12345]);
    let body = format!(r#"{{"url":"{}"}}"#, srv.url);
    let (c, b) = call(&state, port, "POST", "/inspect", &body);
    assert_eq!(c, 200, "{b}");
    assert_eq!(b["ok"], true, "inspect rides the ok-wrapped shape");
    assert_eq!(b["status"], 200);
    assert_eq!(b["size_bytes"], 12345, "the probe's honest Content-Length");
    assert_eq!(b["final_url"], srv.url.as_str());
    assert_eq!(b["suggested_name"], "file.bin");
    // Missing url — absent AND empty are the same named refusal.
    let (c2, b2) = call(&state, port, "POST", "/inspect", "{}");
    assert_eq!(c2, 400);
    assert_eq!(b2["error"], "missing-url");
    let (c3, b3) = call(&state, port, "POST", "/inspect", r#"{"url":""}"#);
    assert_eq!(c3, 400);
    assert_eq!(b3["error"], "missing-url");
    // A dead URL: the engine's probe-ladder failure rides as the named 400.
    let dead = dead_local_port();
    let body = format!(r#"{{"url":"http://127.0.0.1:{dead}/gone.bin"}}"#);
    let (c4, b4) = call(&state, port, "POST", "/inspect", &body);
    assert_eq!(c4, 400, "{b4}");
    assert!(
        b4["error"].as_str().unwrap().contains("probe"),
        "the honest probe-ladder error text: {b4}"
    );
}

#[test]
fn cookies_wire() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let body =
        r#"{"cookies":[{"name":"sid","value":"sekret-value","domain":"example.com","path":"/"}]}"#;
    let (c1, b1) = call(&state, port, "POST", "/cookies/add", body);
    assert_eq!(c1, 200, "{b1}");
    assert_eq!(b1["ok"], true);
    assert_eq!(b1["count"], 1);
    // The jar read shows the entry with its value MASKED — never the truth.
    let (c2, b2) = call(&state, port, "GET", "/cookies", "");
    assert_eq!(c2, 200, "{b2}");
    let cookies = b2["cookies"].as_array().unwrap();
    let hit = cookies
        .iter()
        .find(|e| e["name"] == "sid" && e["domain"] == "example.com")
        .expect("the added entry is listed");
    assert_eq!(
        hit["value"], "***",
        "values never leave the engine (no-echo law)"
    );
    assert!(
        !b2.to_string().contains("sekret-value"),
        "the raw value must not leak anywhere in the response"
    );
    // Remove → really gone.
    let (c3, b3) = call(
        &state,
        port,
        "POST",
        "/cookies/remove",
        r#"{"name":"sid","domain":"example.com"}"#,
    );
    assert_eq!(c3, 200, "{b3}");
    assert_eq!(b3["removed"], 1);
    let (_c4, b4) = call(&state, port, "GET", "/cookies", "");
    assert!(
        !b4["cookies"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["name"] == "sid"),
        "the entry is really removed"
    );
    // Named refusals: absent/empty cookies array, missing name/domain keys,
    // and a malformed entry shape.
    let (c5, b5) = call(&state, port, "POST", "/cookies/add", "{}");
    assert_eq!(c5, 400);
    assert_eq!(b5["error"], "missing-cookies");
    let (c6, b6) = call(&state, port, "POST", "/cookies/add", r#"{"cookies":[]}"#);
    assert_eq!(c6, 400);
    assert_eq!(b6["error"], "missing-cookies");
    let (c7, b7) = call(&state, port, "POST", "/cookies/remove", r#"{"domain":"d"}"#);
    assert_eq!(c7, 400);
    assert_eq!(b7["error"], "missing-name");
    let (c8, b8) = call(&state, port, "POST", "/cookies/remove", r#"{"name":"sid"}"#);
    assert_eq!(c8, 400);
    assert_eq!(b8["error"], "missing-domain");
    let (c9, b9) = call(
        &state,
        port,
        "POST",
        "/cookies/add",
        r#"{"cookies":[{"name":"x"}]}"#,
    );
    assert_eq!(c9, 400);
    assert_eq!(b9["error"], "bad-cookie-entry");
}

#[test]
fn add_headers_cookies_wire() {
    let (state, port, _dir, _srv) = spawn_bridge();
    // A raw server that captures the headers each request REALLY carried,
    // so the per-download extras are proven end-to-end on the wire.
    let raw = HeaderCaptureServer::start(vec![7u8; 4096]);
    let body = format!(
        r#"{{"url":"{}","kind":"link","name":"hc.bin","headers":{{"X-Probe":"1"}},"cookies":[{{"name":"hc","value":"hcval","domain":"127.0.0.1","path":"/"}}]}}"#,
        raw.url
    );
    let (c, b) = call(&state, port, "POST", "/add", &body);
    assert_eq!(c, 200, "{b}");
    // The downloader REALLY carried both extras (poll until the GET shows up;
    // the custom-header fact is matched case-insensitively, the cookie value
    // is exact).
    let got = raw.wait_for_get_with("x-probe", "1", "hc=hcval");
    assert!(
        got,
        "the GET carried X-Probe: 1 AND Cookie hc=hcval: {:?}",
        raw.requests()
    );
    // Per-download cookies are NOT the shared jar: the jar read shows nothing.
    let (_c2, b2) = call(&state, port, "GET", "/cookies", "");
    assert!(
        !b2["cookies"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["name"] == "hc"),
        "per-download cookies never leak into the shared jar"
    );
    // No-echo law: the queue JSON never carries the extras' values.
    let (_c3, b3) = call_q(&state, port, "GET", "/queue", "");
    let full = b3.to_string();
    assert!(
        !full.contains("X-Probe") && !full.contains("hcval"),
        "the wire carries ids/names only — extras never echo: {full}"
    );
    // Wrong shapes are named 400s (never guessed around).
    let (c4, b4) = call(
        &state,
        port,
        "POST",
        "/add",
        r#"{"url":"https://example.org/h.bin","kind":"link","headers":"X-Probe: 1"}"#,
    );
    assert_eq!(c4, 400);
    assert!(b4["error"].as_str().unwrap().starts_with("bad-headers"));
    let (c5, b5) = call(
        &state,
        port,
        "POST",
        "/add",
        r#"{"url":"https://example.org/h.bin","kind":"link","cookies":[{"name":"x"}]}"#,
    );
    assert_eq!(c5, 400);
    assert_eq!(b5["error"], "bad-cookie-entry");
}

#[test]
fn stats_disk_free_wire() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let (c, b) = call(&state, port, "GET", "/stats", "");
    assert_eq!(c, 200, "{b}");
    // When present it is a real reading — never an invented number. When the
    // provider cannot measure, the key is ABSENT (honest, contract D2).
    if let Some(dfb) = b.get("disk_free_bytes") {
        assert!(
            dfb.is_number(),
            "when present it is a real reading — never an invented number: {dfb}"
        );
    }
}

// ---------------------------------------------------------------------------
// Header-capture raw server for add_headers_cookies_wire: serves ONE fixed
// resource /file.bin (honest HEAD + full-body GET) and records every
// request's method + Cookie + X-Probe headers. Hand-rolled over TcpListener
// (zero extra deps), same pattern as the r9_gate raw server.
// ---------------------------------------------------------------------------

struct HeaderCaptureServer {
    url: String,
    requests: Arc<std::sync::Mutex<Vec<(String, String)>>>,
    shutdown: Arc<std::sync::atomic::AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl HeaderCaptureServer {
    fn start(body: Vec<u8>) -> HeaderCaptureServer {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(std::sync::Mutex::new(Vec::new()));
        let shutdown = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let sd = Arc::clone(&shutdown);
        let rq = Arc::clone(&requests);
        let handle = std::thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            for stream in listener.incoming() {
                if sd.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                match stream {
                    Ok(s) => hc_handle(s, Arc::clone(&rq), &body),
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        HeaderCaptureServer {
            url: format!("http://127.0.0.1:{port}/file.bin"),
            requests,
            shutdown,
            handle: Some(handle),
        }
    }

    fn requests(&self) -> Vec<(String, String)> {
        self.requests.lock().unwrap().clone()
    }

    /// Poll until a GET carrying BOTH header facts arrives (deadline-bound).
    /// The header-name fact is matched case-insensitively (wire case is the
    /// downloader's choice); the cookie fragment is exact.
    fn wait_for_get_with(&self, h1: &str, v1: &str, cookie_contains: &str) -> bool {
        for _ in 0..250 {
            let hit = self.requests().iter().any(|(m, hdrs)| {
                m == "GET"
                    && hdrs.to_ascii_lowercase().contains(&format!("{h1}: {v1}"))
                    && hdrs.contains(cookie_contains)
            });
            if hit {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

impl Drop for HeaderCaptureServer {
    fn drop(&mut self) {
        self.shutdown
            .store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn hc_handle(s: TcpStream, requests: Arc<std::sync::Mutex<Vec<(String, String)>>>, body: &[u8]) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = [0u8; 8192];
    let mut raw = Vec::new();
    let mut stream = s;
    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                raw.extend_from_slice(&buf[..n]);
                if raw.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&raw);
    let mut lines = text.lines();
    let req_line = lines.next().unwrap_or("");
    let method = req_line
        .split_whitespace()
        .next()
        .unwrap_or("GET")
        .to_string();
    // The captured header facts ride as one string: "Name: value" lines.
    let mut facts = String::new();
    for l in lines {
        let lower = l.to_ascii_lowercase();
        if lower.starts_with("cookie:") || lower.starts_with("x-probe:") {
            facts.push_str(l.trim());
            facts.push('\n');
        }
    }
    requests.lock().unwrap().push((method.clone(), facts));
    let mut head = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\n",
        body.len()
    );
    if method == "HEAD" || method == "GET" {
        head.push_str("Accept-Ranges: bytes\r\n");
    }
    head.push_str("ETag: \"hc-1\"\r\nConnection: close\r\n\r\n");
    let _ = stream.write_all(head.as_bytes());
    if method != "HEAD" {
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
}

// ---------------------------------------------------------------------------
// R9 cycle-3 proxy wire: GET/POST /settings/proxy (engine-held default
// proxy, persisted through the ordered settings write path) and the POST
// /add per-download "proxy_url" override. Same wire law as above: v1 covers
// the PATH only, v2 the body hash, fresh signed headers per request.
// ---------------------------------------------------------------------------

use afraim72_core::settings::Store;

/// The proxy route round-trips the value the caller sent (masked only when
/// userinfo credentials ride along — proxy_no_echo_wire pins that case).
#[test]
fn settings_proxy_route_wire() {
    let (state, port, _dir, _srv) = spawn_bridge();
    // Fresh state: the proxy is null (never an invented value).
    let (c0, b0) = call(&state, port, "GET", "/settings/proxy", "");
    assert_eq!(c0, 200, "{b0}");
    assert_eq!(b0["ok"], true);
    assert!(
        b0["proxy_url"].is_null(),
        "a fresh bridge carries no proxy: {b0}"
    );
    // Set — the response echoes the effective value.
    let (c1, b1) = call(
        &state,
        port,
        "POST",
        "/settings/proxy",
        r#"{"proxy_url":"http://127.0.0.1:9/"}"#,
    );
    assert_eq!(c1, 200, "{b1}");
    assert_eq!(b1["ok"], true);
    assert_eq!(b1["proxy_url"], "http://127.0.0.1:9/");
    // GET returns it.
    let (c2, b2) = call(&state, port, "GET", "/settings/proxy", "");
    assert_eq!(c2, 200, "{b2}");
    assert_eq!(b2["proxy_url"], "http://127.0.0.1:9/");
    // A bad scheme is a NAMED 400 — the engine's law rides verbatim.
    let (c3, b3) = call(
        &state,
        port,
        "POST",
        "/settings/proxy",
        r#"{"proxy_url":"ftp://x"}"#,
    );
    assert_eq!(c3, 400);
    assert!(
        b3["error"].as_str().unwrap().contains("bad-proxy"),
        "the refusal names the proxy law: {b3}"
    );
    // A missing key is its own named 400 — never a silent clear.
    let (c4, b4) = call(
        &state,
        port,
        "POST",
        "/settings/proxy",
        r#"{"something":"else"}"#,
    );
    assert_eq!(c4, 400);
    assert_eq!(b4["error"], "missing-proxy-url");
    // A wrong-typed value is named too.
    let (c5, b5) = call(
        &state,
        port,
        "POST",
        "/settings/proxy",
        r#"{"proxy_url":7}"#,
    );
    assert_eq!(c5, 400);
    assert!(b5["error"].as_str().unwrap().contains("bad-proxy"), "{b5}");
    // Explicit null clears (unknown extra keys tolerated), and GET is honest
    // about the cleared state afterwards.
    let (c6, b6) = call(
        &state,
        port,
        "POST",
        "/settings/proxy",
        r#"{"proxy_url":null,"unknown":1}"#,
    );
    assert_eq!(c6, 200, "{b6}");
    assert!(b6["proxy_url"].is_null());
    let (_c7, b7) = call(&state, port, "GET", "/settings/proxy", "");
    assert!(b7["proxy_url"].is_null(), "the clear really landed: {b7}");
}

/// The store document is the commit point: a proxy set through the route
/// survives a restart with the same settings dir (production wiring — load
/// the store, push the snapshot into the engine, hand both to the bridge).
#[test]
fn settings_proxy_persists_across_restart() {
    let dir = tempfile::tempdir().unwrap().keep();
    let settings_path = dir.join("settings.json");
    // FIRST RUN.
    let store = Store::at(&settings_path);
    let s1 = store.load().unwrap();
    let engine1 = Arc::new(Engine::new(dir.join("dl1")));
    engine1.update_settings(s1.clone());
    let state1 = Arc::new(BridgeState::new_with_settings(
        engine1,
        s1,
        Some(Store::at(&settings_path)),
    ));
    let server = bridge::bind(&state1).unwrap();
    let port1 = server.port;
    let guard1 = StopGuard(server.stop_switch(), port1);
    let st1 = Arc::clone(&state1);
    std::thread::spawn(move || server.serve(st1));
    std::thread::sleep(Duration::from_millis(80));
    let (c1, b1) = call(
        &state1,
        port1,
        "POST",
        "/settings/proxy",
        r#"{"proxy_url":"http://127.0.0.1:9/"}"#,
    );
    assert_eq!(c1, 200, "{b1}");
    // RESTART: fresh engine + bridge over the SAME settings dir. (The
    // StopGuard drop wakes the first accept loop and frees the port.)
    drop(guard1);
    let s2 = Store::at(&settings_path).load().unwrap();
    assert_eq!(
        s2.proxy_url.as_deref(),
        Some("http://127.0.0.1:9/"),
        "the store document carries the proxy"
    );
    let engine2 = Arc::new(Engine::new(dir.join("dl2")));
    engine2.update_settings(s2.clone());
    let state2 = Arc::new(BridgeState::new_with_settings(
        engine2,
        s2,
        Some(Store::at(&settings_path)),
    ));
    let server2 = bridge::bind(&state2).unwrap();
    let port2 = server2.port;
    // Lives to the end of the test — its Drop frees the port at teardown.
    let _guard2 = StopGuard(server2.stop_switch(), port2);
    let st2 = Arc::clone(&state2);
    std::thread::spawn(move || server2.serve(st2));
    std::thread::sleep(Duration::from_millis(80));
    let (c2, b2) = call(&state2, port2, "GET", "/settings/proxy", "");
    assert_eq!(c2, 200, "{b2}");
    assert_eq!(
        b2["proxy_url"], "http://127.0.0.1:9/",
        "the proxy survived the restart"
    );
}

/// A per-download proxy override really rides the add: with a dead local
/// proxy the item fails and its trail names proxy-unreachable (a proxy
/// transport failure — distinct from an origin failure); a bad proxy value
/// is refused BEFORE the item exists.
#[test]
fn add_proxy_override_wire() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let dead = dead_local_port();
    let dead_proxy = dead_local_port();
    let body = format!(
        r#"{{"url":"http://127.0.0.1:{dead}/origin.bin","kind":"link","name":"proxied.bin","proxy_url":"http://127.0.0.1:{dead_proxy}"}}"#
    );
    let (c1, b1) = call(&state, port, "POST", "/add", &body);
    assert_eq!(c1, 200, "{b1}");
    assert_eq!(b1["ok"], true);
    let id = b1["id"].as_str().unwrap().to_string();
    // Poll the item to its Failed state; the trail must name the proxy
    // failure, not an origin failure (the origin here is irrelevant — every
    // TCP connect targeted the dead proxy).
    let mut err = String::new();
    for _ in 0..750 {
        std::thread::sleep(Duration::from_millis(20));
        let items = state.engine.items.lock().unwrap();
        if let Some(it) = items.iter().find(|i| i.id == id) {
            if matches!(it.state, afraim72_core::engine::State::Failed) {
                err = it.error.clone().unwrap_or_default();
                break;
            }
        }
    }
    assert!(
        err.contains("proxy-unreachable"),
        "the failed item's trail names the unreachable proxy: {err:?}"
    );
    // A bad proxy value never creates an item (named 400 BEFORE the add).
    let count_before = queue_items(&state, port).len();
    let (c2, b2) = call(
        &state,
        port,
        "POST",
        "/add",
        r#"{"url":"http://127.0.0.1:1/bad.bin","kind":"link","proxy_url":"ftp://x"}"#,
    );
    assert_eq!(c2, 400);
    assert!(b2["error"].as_str().unwrap().contains("bad-proxy"), "{b2}");
    assert_eq!(
        queue_items(&state, port).len(),
        count_before,
        "no item was created for the refused proxy"
    );
    // Wrong-typed value: named, still no item.
    let (c3, b3) = call(
        &state,
        port,
        "POST",
        "/add",
        r#"{"url":"http://127.0.0.1:1/typed.bin","kind":"link","proxy_url":5}"#,
    );
    assert_eq!(c3, 400);
    assert!(b3["error"].as_str().unwrap().contains("bad-proxy"), "{b3}");
    assert_eq!(queue_items(&state, port).len(), count_before);
}

/// Credentials ride the local signed bridge only: a proxy URL with userinfo
/// is accepted (set + per-download add) but the password NEVER appears in
/// any response body — the GET/masked echo, the add response, and the queue
/// JSON (failure trail included) all mask it (no-echo law).
#[test]
fn proxy_no_echo_wire() {
    let (state, port, _dir, _srv) = spawn_bridge();
    const SECRET: &str = "sekretpass";
    let proxied = format!("http://user:{SECRET}@127.0.0.1:9");
    // Set through the settings route: accepted…
    let (c1, b1) = call(
        &state,
        port,
        "POST",
        "/settings/proxy",
        &serde_json::json!({ "proxy_url": proxied }).to_string(),
    );
    assert_eq!(c1, 200, "{b1}");
    // …and the effective echo is MASKED (username readable, password gone).
    let eff = b1["proxy_url"].as_str().unwrap().to_string();
    assert!(eff.contains("***"), "the echo is masked: {eff}");
    assert!(!eff.contains(SECRET), "{eff}");
    // GET answers the same masked form.
    let (c2, b2) = call(&state, port, "GET", "/settings/proxy", "");
    assert_eq!(c2, 200, "{b2}");
    assert!(!b2.to_string().contains(SECRET), "{b2}");
    assert_eq!(b2["proxy_url"].as_str().unwrap(), eff);
    // A per-download add with the userinfo proxy is accepted too…
    let dead = dead_local_port();
    let add_body = serde_json::json!({
        "url": format!("http://127.0.0.1:{dead}/noecho.bin"),
        "kind": "link",
        "name": "noecho.bin",
        "proxy_url": proxied,
    })
    .to_string();
    let (c3, b3) = call(&state, port, "POST", "/add", &add_body);
    assert_eq!(c3, 200, "{b3}");
    assert!(
        !b3.to_string().contains(SECRET),
        "the add response never echoes credentials: {b3}"
    );
    // …and once the item fails through the dead proxy, the queue JSON —
    // error trail included — still never carries the password.
    for _ in 0..750 {
        std::thread::sleep(Duration::from_millis(20));
        let failed = state.engine.items.lock().unwrap().iter().any(|i| {
            i.name == "noecho.bin" && matches!(i.state, afraim72_core::engine::State::Failed)
        });
        if failed {
            break;
        }
    }
    let (_c4, b4) = call_q(&state, port, "GET", "/queue", "");
    let full = b4.to_string();
    assert!(
        !full.contains(SECRET),
        "the queue wire never carries the password: {full}"
    );
}
