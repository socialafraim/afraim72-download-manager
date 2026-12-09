//! R10 gate — the wake/exit/tray/sidecar contracts, pinned on the wire:
//!   G1  /app/exit is HMAC-gated (unsigned = 401, the gate never loosened)
//!   G2  signed /app/exit → 200 {ok,exiting} + exit_req set + active worker
//!       lands Paused (graceful, journal intact)
//!   G3  /add {queue:true} → paused:true on the wire AND the item settles
//!       in "paused" (the popup's "Add to queue" is no longer a fake)
//!   G4  /add {srt} → real sidecar file with the exact bytes; wrong shape =
//!       named 400 (never a silent drop — the old filename-only dead end)
//!   G5  /ping reports the honest hidden/tray flag
//!   G6  the wake probe answers "running" for a parked bridge (the rejection
//!       shape IS the AFRAIM72 signature — no bare-200 impostor confusion)

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use afraim72_core::bridge::{self, BridgeState};
use afraim72_core::engine::{Engine, State};
use afraim72_core::nativehost;
use sha2::{Digest, Sha256};

mod common;
#[allow(unused_imports)]
use common::TestServer;

/// Park one bridge (same shape as bridge_gate::spawn_bridge).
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

use std::sync::Arc;

struct StopGuard(Arc<AtomicBool>, u16);
impl Drop for StopGuard {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", self.1));
    }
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
) -> Vec<(&'static str, String)> {
    let t = bridge::now_secs().to_string();
    let n = bridge::make_nonce();
    let sig = bridge::sign_v2(token, method, path, &t, &n, body_or_url);
    vec![
        ("Origin", "chrome-extension://abcdef-test".to_string()),
        ("X-A72-Time", t),
        ("X-A72-Nonce", n),
        ("X-A72-Sign", sig),
    ]
}

fn wait_state(state: &Arc<BridgeState>, id: &str, want: State, secs: u64) -> bool {
    let t0 = std::time::Instant::now();
    while t0.elapsed() < Duration::from_secs(secs) {
        let items = state.engine.items.lock().unwrap();
        if let Some(i) = items.iter().find(|i| i.id == id) {
            if i.state == want {
                return true;
            }
        }
        drop(items);
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// G1: unsigned /app/exit is refused exactly like every gated POST.
#[test]
fn r10_app_exit_unsigned_is_401() {
    let (_state, port, _dir, _srv) = spawn_bridge();
    let (code, body) = req(
        port,
        "POST",
        "/app/exit",
        &[("Origin", "chrome-extension://abc".to_string())],
        b"",
    );
    assert_eq!(code, 401, "{body}");
    assert_eq!(body["error"], "missing-auth-headers");
}

/// G2: the signed EXIT contract — 200 + switch set + worker lands Paused.
#[test]
fn r10_app_exit_is_graceful() {
    let srv = TestServer::start(vec![7u8; 64 * 1024]);
    let (state, port, _dir, _srv) = spawn_bridge();
    let body = serde_json::json!({ "url": srv.url }).to_string();
    let hs = signed_headers(&state.token, "POST", "/add", &sha_hex(body.as_bytes()));
    let (code, v) = req(port, "POST", "/add", &hs, body.as_bytes());
    assert_eq!(code, 200, "{v}");
    let id = v["id"].as_str().unwrap().to_string();
    assert!(
        wait_state(&state, &id, State::Active, 5),
        "worker must go active"
    );

    let he = signed_headers(
        &state.token,
        "POST",
        "/app/exit",
        &sha_hex(b"/app/exit"), // v2 law: EMPTY body → sha256(path+query) is the payload
    );
    let (code, v) = req(port, "POST", "/app/exit", &he, b"");
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["ok"], true);
    assert_eq!(v["exiting"], true);
    assert!(state.exit_requested(), "exit switch must be set");
    assert!(
        wait_state(&state, &id, State::Paused, 5),
        "the active worker must land Paused (graceful), not stay active"
    );
}

/// G3: queue:true — the real "add paused".
#[test]
fn r10_add_queue_true_lands_paused() {
    let srv = TestServer::start(vec![9u8; 32 * 1024]);
    let (state, port, _dir, _srv) = spawn_bridge();
    let body = serde_json::json!({ "url": srv.url, "queue": true }).to_string();
    let hs = signed_headers(&state.token, "POST", "/add", &sha_hex(body.as_bytes()));
    let (code, v) = req(port, "POST", "/add", &hs, body.as_bytes());
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["paused"], true, "the wire must echo paused:true");
    let id = v["id"].as_str().unwrap().to_string();
    assert!(wait_state(&state, &id, State::Paused, 5), "{v}");
    // and the plain add (no queue) still starts — the two behaviors diverge
    let body2 = serde_json::json!({ "url": srv.url }).to_string();
    let hs2 = signed_headers(&state.token, "POST", "/add", &sha_hex(body2.as_bytes()));
    let (code2, v2) = req(port, "POST", "/add", &hs2, body2.as_bytes());
    assert_eq!(code2, 200, "{v2}");
    assert_eq!(v2["paused"], false);
    let id2 = v2["id"].as_str().unwrap().to_string();
    assert!(wait_state(&state, &id2, State::Active, 5));
}

/// G4: the SRT sidecar is REAL — exact bytes on disk, named errors for junk.
#[test]
fn r10_add_srt_sidecar_is_written() {
    let srv = TestServer::start(vec![3u8; 16 * 1024]);
    let (state, port, _dir, _srv) = spawn_bridge();
    let srt_content = "1\n00:00:01,000 --> 00:00:02,000\nAFRAIM72 sidecar test\n";
    let body = serde_json::json!({
        "url": srv.url,
        "name": "movie-one",
        "srt": { "name": "movie-one.srt", "content": srt_content }
    })
    .to_string();
    let hs = signed_headers(&state.token, "POST", "/add", &sha_hex(body.as_bytes()));
    let (code, v) = req(port, "POST", "/add", &hs, body.as_bytes());
    assert_eq!(code, 200, "{v}");
    let written = v["srt"].as_str().expect("srt path echoed");
    let got = std::fs::read_to_string(written).expect("sidecar must exist on disk");
    assert_eq!(got, srt_content, "exact bytes — no rewriting, no loss");

    // wrong shape → named 400 (never a silent drop) — a DIFFERENT url so the
    // in-flight guard cannot answer first
    let body_bad = serde_json::json!({
        "url": format!("{}?bad=1", srv.url),
        "srt": { "name": "x.srt" }
    })
    .to_string();
    let hs_bad = signed_headers(&state.token, "POST", "/add", &sha_hex(body_bad.as_bytes()));
    let (code_bad, v_bad) = req(port, "POST", "/add", &hs_bad, body_bad.as_bytes());
    assert_eq!(code_bad, 400, "{v_bad}");
    assert!(v_bad["error"].as_str().unwrap().starts_with("bad-srt"));
}

/// G5: /ping carries the honest hidden flag (off by default, latched by
/// set_tray_hidden — the wake path reads it).
#[test]
fn r10_ping_reports_hidden() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let hs = signed_headers(&state.token, "GET", "/ping", &sha_hex(b"/ping"));
    let (code, v) = req(port, "GET", "/ping", &hs, b"");
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["hidden"], false);
    state.set_tray_hidden(true);
    let hs2 = signed_headers(&state.token, "GET", "/ping", &sha_hex(b"/ping"));
    let (_c, v2) = req(port, "GET", "/ping", &hs2, b"");
    assert_eq!(v2["hidden"], true, "{v2}");
}

/// G6: the wake probe finds a parked bridge (rejection shape = signature).
#[test]
fn r10_wake_probe_finds_the_parked_bridge() {
    let (_state, port, _dir, _srv) = spawn_bridge();
    let found = nativehost::probe_running();
    assert!(found.is_some(), "probe must find the parked bridge");
    assert!(
        (7272..=7290).contains(&found.unwrap()),
        "the probe only trusts the documented port range"
    );
    let _ = port;
}

/// G7: pause_one — named error for an unknown id, no silent success.
#[test]
fn r10_pause_one_unknown_id_is_named_error() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::new(dir.path().join("dl"));
    let err = engine.pause_one("no-such-id").unwrap_err();
    assert!(err.contains("no-such-id"));
}

/// G8: state vocabulary untouched — the serde wire names stay stable.
#[test]
fn r10_state_strings_stable() {
    // the queue_json wire name is serde-driven — re-serialize and compare
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::new(dir.path().join("dl"));
    let _ = engine;
    let paused_json = serde_json::to_string(&State::Paused).unwrap();
    assert_eq!(paused_json, "\"paused\"");
    let queued_json = serde_json::to_string(&State::Queued).unwrap();
    assert_eq!(queued_json, "\"queued\"");
}

/* ---------------- helpers (sha2/hex ride core's own [dependencies]) ------- */

fn sha_hex(b: &[u8]) -> String {
    hex::encode(Sha256::digest(b))
}
