//! honesty gate — cycle-3 honesty wiring (Agent F):
//! O-10 loss report (live partial-loss numbers match the bytes actually on
//! disk — journal watermark AND staging preallocation), named refusals for
//! done items / unknown ids, O-9 sweep-empty-dirs (nested tree collapses,
//! non-empty dirs survive, root kept, missing root refused by name),
//! provenance keys in queue_json only when a failover really happened,
//! H-19-adjacent credential no-echo law on the signed bridge, and the new
//! /items/loss + /maintenance/sweep-empty-dirs routes.

mod common;

use afraim72_core::bridge::{self, BridgeState};
use afraim72_core::engine::{Engine, Item, State};
use afraim72_core::httpdl::DownloadOptions;
use common::{Mode, TestServer};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

// ---- shared signed-bridge harness (same wire law as bridge_gate.rs) ----

fn spawn_bridge() -> (Arc<BridgeState>, u16, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap().keep();
    let engine = Arc::new(Engine::new(dir.join("dl")));
    let state = Arc::new(BridgeState::new(engine));
    let server = bridge::bind(&state).unwrap();
    let port = server.port;
    let state2 = Arc::clone(&state);
    std::thread::spawn(move || server.serve(state2));
    std::thread::sleep(Duration::from_millis(80));
    (state, port, dir)
}

fn req(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, String)],
    body: &[u8],
) -> (u16, String, serde_json::Value) {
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
    let txt = String::from_utf8_lossy(&resp).into_owned();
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
    (status, txt, payload)
}

fn sha_hex(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(b))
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

fn wait_for<F>(secs: u64, mut cond: F) -> bool
where
    F: FnMut() -> bool,
{
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(secs) {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    cond()
}

// ---- O-10: loss report numbers match the bytes actually on disk ----

#[test]
fn loss_report_matches_disk_for_a_paused_item() {
    let dir = tempfile::tempdir().unwrap();
    let dl = dir.path().join("dl");
    let engine = Arc::new(Engine::new(dl.clone()));
    // Big + slow: the transfer stays mid-flight long enough for the periodic
    // journal save (every 2s) to land, so a REAL partial journal exists.
    let total: u64 = 12_000_000;
    let srv = TestServer::start(vec![9u8; total as usize]);
    // ≈200KB/s per connection → the 12MB transfer needs ~7s wall time even
    // across 8 connections: the 2s journal cadence REALLY fires mid-flight.
    srv.set_mode(Mode::SlowBytes(8_192, 40_000));
    let id = engine.add(
        srv.url.clone(),
        Some("slow.bin".into()),
        "main".into(),
        DownloadOptions {
            connections: 8,
            ..Default::default()
        },
    );
    // Wait for real progress, then for the journal the 2s loop persisted.
    assert!(
        wait_for(20, || {
            engine
                .items
                .lock()
                .unwrap()
                .iter()
                .any(|i| i.id == id && i.bytes_done > 0)
        }),
        "download never made progress"
    );
    // LIVE-RUN L51 fix: the journal is keyed by the ITEM's decided name
    // ("slow.bin" — the explicit /add name), NOT the URL-derived "file.bin".
    let staged = dl.join("slow.bin.a72part");
    let journal = dl.join("slow.bin.a72part.journal");
    assert!(
        wait_for(20, || staged.exists() && journal.exists()),
        "partial journal never persisted (staging + .journal)"
    );
    engine.pause_all();
    assert!(
        wait_for(10, || engine
            .items
            .lock()
            .unwrap()
            .iter()
            .any(|i| i.id == id && i.state == State::Paused)),
        "item never landed in Paused"
    );
    std::thread::sleep(Duration::from_millis(150)); // let the worker fully exit

    let rep = engine.loss_report(&id).expect("paused item → loss report");
    assert_eq!(rep["id"], id);
    assert_eq!(rep["state"], "paused");
    assert_eq!(
        rep["total_bytes"].as_u64().unwrap(),
        total,
        "total comes from the journal/server size, not invented"
    );
    // Cross-check #1: have_bytes equals the watermark actually written into
    // the journal on disk (the contiguous per-segment watermark sum).
    let j: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&journal).unwrap()).unwrap();
    let disk_watermark: u64 = j["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["pos"].as_u64().unwrap_or(0) - s["start"].as_u64().unwrap_or(0))
        .sum();
    assert_eq!(
        rep["have_bytes"].as_u64().unwrap(),
        disk_watermark,
        "have_bytes must be the journal watermark, not a guess"
    );
    assert!(disk_watermark > 0 && disk_watermark < total);
    // Cross-check #2: the staging file is preallocated to the FULL size —
    // its len pins total_bytes (the staged-file-size cross-check).
    let staged_len = std::fs::metadata(&staged).unwrap().len();
    assert_eq!(staged_len, total, "staging is preallocated to total");
    // Arithmetic honesty: missing = total - have, spans ≥ 1, percent sane.
    let have = rep["have_bytes"].as_u64().unwrap();
    let missing = rep["missing_bytes"].as_u64().unwrap();
    assert_eq!(have + missing, total);
    assert_eq!(
        rep["percent"].as_f64().unwrap(),
        have as f64 / total as f64 * 100.0
    );
    // Exact span pin (review-Q): spans = unfinished segments in the SAME
    // journal re-parse — an impl that always reported 1 fails this.
    let exact_spans: u64 = j["segments"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["pos"].as_u64().unwrap_or(0) <= s["end"].as_u64().unwrap_or(0))
        .count() as u64;
    assert_eq!(
        rep["missing_spans"].as_u64().unwrap(),
        exact_spans,
        "spans come from the journal, not a constant"
    );
    assert!(
        exact_spans >= 1,
        "a partial single-file download has at least one missing span"
    );
    engine.pause_all(); // no-op on paused; keeps flags tidy
}

#[test]
fn loss_report_refuses_done_item_by_name_and_unknown_id() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let body = vec![5u8; 50_000];
    let srv = TestServer::start(body);
    let id = engine.add(
        srv.url.clone(),
        Some("quick.bin".into()),
        "main".into(),
        DownloadOptions::default(),
    );
    assert!(
        wait_for(20, || engine
            .items
            .lock()
            .unwrap()
            .iter()
            .any(|i| i.id == id && i.state == State::Done)),
        "small download never completed"
    );
    let err = engine.loss_report(&id).unwrap_err();
    assert!(
        err.contains("no partial journal") && err.contains("done"),
        "the refusal must NAME the current state: {err}"
    );
    // Unknown id → the exact named error the bridge maps to 404.
    let err2 = engine.loss_report("d-nope").unwrap_err();
    assert_eq!(err2, "id not found");
}

#[test]
fn provenance_keys_appear_only_when_a_failover_really_happened() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let mk = |chain: Vec<&str>| Item {
        id: format!("d-{}", chain[0]),
        url: chain[0].to_string(),
        name: "n".into(),
        category: None,
        tags: Vec::new(),
        queue: "main".into(),
        state: State::Done,
        bytes_done: 1,
        bytes_total: 1,
        bps: 0,
        conns: 0,
        error: None,
        dest: None,
        sha256: None,
        final_url: Some(chain[chain.len() - 1].to_string()),
        source_chain: chain.iter().map(|s| s.to_string()).collect(),
    };
    engine.items.lock().unwrap().push(mk(vec!["http://a/f"]));
    engine.items.lock().unwrap().push(mk(vec![
        "http://primary/f",
        "http://mirror1/f",
        "http://mirror2/f",
    ]));
    let q = engine.queue_json();
    let items = q["items"].as_array().unwrap();
    let single = items.iter().find(|i| i["id"] == "d-http://a/f").unwrap();
    assert!(
        single.get("via").is_none() && single.get("attempts").is_none(),
        "single-URL download → NO provenance keys (wire shape unchanged)"
    );
    let failover = items
        .iter()
        .find(|i| i["id"] == "d-http://primary/f")
        .unwrap();
    assert_eq!(failover["via"], "http://mirror2/f", "via = final_url");
    assert_eq!(failover["attempts"], 3, "attempts = chain length");
}

// ---- O-9: sweep-empty-dirs ----

#[test]
fn sweep_removes_nested_empty_tree_keeps_root_and_skips_non_empty() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let root = dir.path().join("sweep-root");
    std::fs::create_dir_all(root.join("a/b/c")).unwrap();
    std::fs::create_dir_all(root.join("empty1")).unwrap();
    std::fs::create_dir_all(root.join("keep")).unwrap();
    std::fs::write(root.join("keep/data.bin"), b"x").unwrap();
    std::fs::write(root.join("loose.txt"), b"y").unwrap();
    // a + b + c + empty1 = 4 removed; root, keep (non-empty), files untouched.
    let removed = engine.sweep_empty_dirs(&root).unwrap();
    assert_eq!(removed, 4, "a/b/c collapses bottom-up + empty1");
    assert!(root.is_dir(), "the ROOT is never removed");
    assert!(root.join("keep").is_dir(), "non-empty dir skipped");
    assert_eq!(std::fs::read(root.join("keep/data.bin")).unwrap(), b"x");
    assert_eq!(std::fs::read(root.join("loose.txt")).unwrap(), b"y");
    assert!(!root.join("a").exists(), "empty tree really gone");
    assert!(!root.join("empty1").exists());
    // The sweep logs a real sys event with the count (9-GUI-9).
    {
        // Guard scoped: a live MutexGuard here would deadlock the second
        // sweep call below (log() takes the same lock) — classic Rust
        // guard-lifetime trap (this test hung on it before the fix).
        let events = engine.events.lock().unwrap();
        assert!(
            events.iter().any(|e| e.kind == "sys"
                && e.text.contains("sweep-empty-dirs")
                && e.text.contains("4")),
            "sweep logged with the honest count: {:?}",
            events.last().map(|e| &e.text)
        );
    }
    // Idempotent second pass: nothing left to remove.
    assert_eq!(engine.sweep_empty_dirs(&root).unwrap(), 0);
}

#[test]
fn sweep_missing_root_is_a_named_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let err = engine
        .sweep_empty_dirs(Path::new("/definitely/not/here-dir"))
        .unwrap_err();
    assert!(
        err.contains("sweep: root not found"),
        "named refusal: {err}"
    );
}

#[test]
fn sweep_never_touches_items_or_trash() {
    // Trash interplay: NONE — sweeping the downloads dir leaves the item list
    // and the trash ring completely untouched (documented law, pinned here).
    let dir = tempfile::tempdir().unwrap();
    let dl = dir.path().join("dl");
    let engine = Arc::new(Engine::new(dl.clone()));
    let body = vec![3u8; 30_000];
    let srv = TestServer::start(body);
    let id = engine.add(
        srv.url.clone(),
        Some("sweep.bin".into()),
        "main".into(),
        DownloadOptions::default(),
    );
    assert!(wait_for(20, || engine
        .items
        .lock()
        .unwrap()
        .iter()
        .any(|i| i.id == id && i.state == State::Done)));
    engine
        .remove(&id, afraim72_core::engine::RemoveScope::Both)
        .unwrap();
    let removed = engine.sweep_empty_dirs(&dl).unwrap();
    let _ = removed; // the empty sweep is allowed to remove nothing
    assert!(
        engine.trash_list(bridge::now_secs()).len() == 1,
        "trash untouched"
    );
    assert!(engine.items.lock().unwrap().is_empty(), "items untouched");
}

// ---- bridge routes: /items/loss + /maintenance/sweep-empty-dirs ----

#[test]
fn bridge_loss_route_maps_named_errors() {
    let (state, port, dir) = spawn_bridge();
    // missing id → 400 named
    let hs = signed_headers(&state.token, "GET", "/items/loss", &sha_hex(b"/items/loss"));
    let (code, _, body) = req(port, "GET", "/items/loss", &hs, b"");
    assert_eq!(code, 400);
    assert_eq!(body["error"], "missing-id");
    // unknown id → 404 named "id not found"
    // v2 wire law (bridge verify): the PATH field is bare (no query) and the
    // URL digest covers the full "path?query" — sign exactly that.
    let target = "/items/loss?id=d-nope";
    let hs = signed_headers(
        &state.token,
        "GET",
        "/items/loss",
        &sha_hex(target.as_bytes()),
    );
    let (code, _, body) = req(port, "GET", target, &hs, b"");
    assert_eq!(code, 404, "{body}");
    assert_eq!(body["error"], "id not found");
    // wrong state → 409 NAMING the current state (adopt = instant Done item)
    let f = dir.join("done-file.bin");
    std::fs::write(&f, b"bytes").unwrap();
    let id = state
        .engine
        .adopt(f.to_string_lossy().as_ref(), None)
        .unwrap();
    let target = format!("/items/loss?id={id}");
    let hs = signed_headers(
        &state.token,
        "GET",
        "/items/loss",
        &sha_hex(target.as_bytes()),
    );
    let (code, _, body) = req(port, "GET", &target, &hs, b"");
    assert_eq!(code, 409, "{body}");
    let err = body["error"].as_str().unwrap();
    assert!(
        err.contains("no partial journal") && err.contains("done"),
        "{err}"
    );
}

#[test]
fn bridge_sweep_route_requires_confirm_and_reports_the_count_honestly() {
    let (state, port, _dir) = spawn_bridge();
    // missing confirm → 400 named (destructive-ish op law)
    let hs = signed_headers(
        &state.token,
        "POST",
        "/maintenance/sweep-empty-dirs",
        &sha_hex(b"{}"),
    );
    let (code, _, body) = req(port, "POST", "/maintenance/sweep-empty-dirs", &hs, b"{}");
    assert_eq!(code, 400, "{body}");
    assert_eq!(body["error"], "sweep requires confirm");
    // confirmed sweep over a tree with an empty nested chain
    let root = tempfile::tempdir().unwrap().keep();
    std::fs::create_dir_all(root.join("x/y/z")).unwrap();
    let body = format!(r#"{{"confirm":true,"root":"{}"}}"#, root.display());
    let hs = signed_headers(
        &state.token,
        "POST",
        "/maintenance/sweep-empty-dirs",
        &sha_hex(body.as_bytes()),
    );
    let (code, _, body) = req(
        port,
        "POST",
        "/maintenance/sweep-empty-dirs",
        &hs,
        body.as_bytes(),
    );
    assert_eq!(code, 200, "{body}");
    assert_eq!(body["ok"], true);
    assert_eq!(body["removed"], 3, "x + y + z removed, root kept");
    assert!(root.is_dir(), "root stays");
    // missing root → 404 named
    let bad = r#"{"confirm":true,"root":"/definitely/not/here-dir"}"#;
    let hs = signed_headers(
        &state.token,
        "POST",
        "/maintenance/sweep-empty-dirs",
        &sha_hex(bad.as_bytes()),
    );
    let (code, _, body) = req(
        port,
        "POST",
        "/maintenance/sweep-empty-dirs",
        &hs,
        bad.as_bytes(),
    );
    assert_eq!(code, 404, "{body}");
    assert!(body["error"].as_str().unwrap().contains("root not found"));
}

// ---- no-echo law: credentials over the signed bridge never surface ----

#[test]
fn bridge_add_with_credentials_never_echoes_the_password() {
    let (state, port, _dir) = spawn_bridge();
    let srv = TestServer::start(vec![1u8; 120_000]);
    const SECRET: &str = "S3cret-NoEcho-9f2";
    let body = format!(
        r#"{{"url":"{}","kind":"link","name":"auth.bin","mirrors":["http://mirror-a/m1","http://mirror-b/m2"],"username":"alice","password":"{SECRET}"}}"#,
        srv.url
    );
    let hs = signed_headers(&state.token, "POST", "/add", &sha_hex(body.as_bytes()));
    let (code, raw, body) = req(port, "POST", "/add", &hs, body.as_bytes());
    assert_eq!(code, 200, "{body}");
    // 1) the raw wire response carries no echo of the secret
    assert!(
        !raw.contains(SECRET),
        "password leaked in the /add response body"
    );
    // 2) no engine event line carries it (log law)
    let events = state.engine.events.lock().unwrap();
    assert!(
        !events.iter().any(|e| e.text.contains(SECRET)),
        "password leaked into engine events"
    );
    drop(events);
    // 3) the queue surface carries no echo either
    let hs = signed_headers(&state.token, "GET", "/queue", &sha_hex(b"/queue"));
    let (_, raw_q, _) = req(port, "GET", "/queue", &hs, b"");
    assert!(!raw_q.contains(SECRET), "password leaked into /queue");
}

#[test]
fn bridge_add_mirrors_and_defaults_still_work_without_credentials() {
    let (state, port, _dir) = spawn_bridge();
    let srv = TestServer::start(vec![2u8; 40_000]);
    let body = format!(r#"{{"url":"{}","kind":"link"}}"#, srv.url);
    let hs = signed_headers(&state.token, "POST", "/add", &sha_hex(body.as_bytes()));
    let (code, _, body) = req(port, "POST", "/add", &hs, body.as_bytes());
    assert_eq!(code, 200, "{body}");
    assert!(body["id"].as_str().unwrap().starts_with("d-"));
    assert!(
        body.get("mirrors").is_none() && body.get("username").is_none(),
        "response shape unchanged for the plain add path"
    );
}

// ---- review-Q Q3: /add-supplied mirrors really reach the downloader ----

#[test]
fn bridge_add_mirror_failover_provenance_is_real_on_the_wire() {
    let (state, port, _dir) = spawn_bridge();
    let mirror = TestServer::start(vec![9u8; 60_000]);
    // a port that refuses: the dead primary
    let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let dead_port = dead.local_addr().unwrap().port();
    drop(dead);
    let body = format!(
        r#"{{"url":"http://127.0.0.1:{dead_port}/f.bin","kind":"link","name":"f.bin","mirrors":["{}"]}}"#,
        mirror.url
    );
    let hs = signed_headers(&state.token, "POST", "/add", &sha_hex(body.as_bytes()));
    let (code, _, b) = req(port, "POST", "/add", &hs, body.as_bytes());
    assert_eq!(code, 200, "{b}");
    let id = b["id"].as_str().unwrap().to_string();
    // wait for the failover download to actually complete via the mirror
    assert!(
        wait_for(30, || state
            .engine
            .items
            .lock()
            .unwrap()
            .iter()
            .any(|i| i.id == id && i.state == State::Done)),
        "mirror failover never completed"
    );
    let hs = signed_headers(&state.token, "GET", "/queue", &sha_hex(b"/queue"));
    let (_, _, q) = req(port, "GET", "/queue", &hs, b"");
    let item = q["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id.as_str())
        .unwrap()
        .clone();
    assert_eq!(item["state"], "done");
    // attempts >= 2 (the dead primary enters the trail at least once — the
    // transport ladder may log its retry too — and the mirror wins). A
    // no-failover impl would sit at attempts==1 in state failed.
    assert!(
        item["attempts"].as_u64().unwrap() >= 2,
        "attempts: {}",
        item["attempts"]
    );
    assert_eq!(item["via"], mirror.url, "via = the mirror that served");
}
