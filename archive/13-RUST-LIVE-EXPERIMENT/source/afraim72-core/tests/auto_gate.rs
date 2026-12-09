//! auto_gate — cycle-2 automation wiring gate (Agent D):
//! H-1 trash undo · H-8 RSS auto-rules over the wire · D14 watched folders ·
//! alt-speed effective limit with H-5 civil time · httpdl pacer (opt-in
//! speed_limit_kbps) · settings-mutation commit law (memory follows disk).
//! Every timing bound is tolerant: lower bounds honest, upper bounds
//! generous (20s) to stay green on slow CI.

mod common;

use common::TestServer;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use afraim72_core::bridge::{self, BridgeState};
use afraim72_core::engine::{Engine, RemoveScope, State};
use afraim72_core::httpdl::{DownloadOptions, Downloader};
use afraim72_core::rssrules::RulesStore;
use afraim72_core::sched::{civil_from_unix, AltSpeedWindow, CivilTime};
use afraim72_core::settings::{Settings, Store};

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(bytes);
    hex::encode(h.finalize())
}

fn patterned_body(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

fn wait_done(engine: &Arc<Engine>, id: &str, max_secs: u64) -> State {
    for _ in 0..max_secs * 20 {
        std::thread::sleep(Duration::from_millis(50));
        let items = engine.items.lock().unwrap();
        if let Some(it) = items.iter().find(|i| i.id == id) {
            if matches!(it.state, State::Done | State::Failed) {
                return it.state;
            }
        }
    }
    panic!("download {id} never finished within {max_secs}s");
}

// ---------------------------------------------------------------------------
// httpdl pacer (opt-in speed limit)
// ---------------------------------------------------------------------------

#[test]
fn throttled_download_enforces_limit_and_stays_correct() {
    let body = patterned_body(200 * 1024); // ~200 KB at 100 kbps ≈ ≥11s paced
    let expected_sha = sha256_hex(&body);
    let srv = TestServer::start(body.clone());
    let dir = tempfile::tempdir().unwrap();
    let opts = DownloadOptions {
        connections: 4,
        speed_limit_kbps: Some(100), // 100 kbps = 12.5 KB/s
        ..Default::default()
    };
    let stop = std::sync::atomic::AtomicBool::new(false);
    let t0 = Instant::now();
    let (path, sha, written) =
        Downloader::download(&srv.url, dir.path(), &opts, &stop, &|_| {}).unwrap();
    let elapsed = t0.elapsed();
    assert_eq!(written as usize, body.len());
    assert_eq!(
        sha, expected_sha,
        "paced bytes must assemble to the same SHA"
    );
    assert!(Path::new(&path).exists());
    assert!(
        elapsed.as_secs_f64() >= 1.2,
        "100 kbps over ~200KB must take ≥1.2s (took {:.2}s)",
        elapsed.as_secs_f64()
    );
    assert!(
        elapsed < Duration::from_secs(20),
        "generous CI upper bound (took {:.2}s)",
        elapsed.as_secs_f64()
    );
}

#[test]
fn unlimited_control_is_fast_and_correct() {
    let body = patterned_body(200 * 1024);
    let expected_sha = sha256_hex(&body);
    let srv = TestServer::start(body.clone());
    let dir = tempfile::tempdir().unwrap();
    let opts = DownloadOptions {
        connections: 4,
        ..Default::default() // speed_limit_kbps: None — zero behavior change
    };
    let stop = std::sync::atomic::AtomicBool::new(false);
    let t0 = Instant::now();
    let (_path, sha, written) =
        Downloader::download(&srv.url, dir.path(), &opts, &stop, &|_| {}).unwrap();
    let elapsed = t0.elapsed();
    assert_eq!(written as usize, body.len());
    assert_eq!(sha, expected_sha);
    assert!(
        elapsed < Duration::from_millis(1200),
        "unlimited loopback control must stay under 1.2s (took {:.2}s)",
        elapsed.as_secs_f64()
    );
}

// ---------------------------------------------------------------------------
// H-1 trash undo (engine level)
// ---------------------------------------------------------------------------

fn fresh_engine() -> (Arc<Engine>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    (Arc::new(Engine::new(dir.path().join("dl"))), dir)
}

fn add_done_fixture(engine: &Arc<Engine>, srv: &TestServer) -> String {
    let id = engine.add(
        srv.url.clone(),
        None,
        "main".into(),
        DownloadOptions::default(),
    );
    assert_eq!(wait_done(engine, &id, 10), State::Done);
    id
}

#[test]
fn trash_roundtrip_both_scope_restores_honest_missing() {
    let (engine, _dir) = fresh_engine();
    let srv = TestServer::start(vec![7u8; 2048]);
    let id = add_done_fixture(&engine, &srv);
    let dest = engine.items.lock().unwrap()[0].dest.clone().unwrap();

    engine.remove(&id, RemoveScope::Both).unwrap();
    // List empty, trash carries the record with the honest files verdict.
    assert!(engine.items.lock().unwrap().is_empty());
    let now = bridge::now_secs();
    let view = engine.trash_list(now);
    assert_eq!(view.len(), 1);
    assert_eq!(view[0]["id"], id.as_str());
    assert_eq!(view[0]["files_removed"], true);
    assert_eq!(view[0]["state"], "done");
    let expires = view[0]["expires_in_secs"].as_u64().unwrap();
    assert!(expires <= 5, "default retention is 5s (got {expires})");
    // Files really gone.
    assert!(!Path::new(&dest).exists());

    // Restore: the record comes back, honestly Missing (bytes were deleted).
    let restored = engine.trash_restore(&id, bridge::now_secs()).unwrap();
    assert_eq!(restored, id);
    let items = engine.items.lock().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].state, State::Missing);
    assert_eq!(items[0].dest, None, "dest cleared: the file is gone");
    drop(items);
    assert!(engine.trash_list(bridge::now_secs()).is_empty());
    assert!(
        engine
            .events
            .lock()
            .unwrap()
            .iter()
            .any(|e| e.text.contains(&format!("restored {id}"))),
        "restore is a logged real event"
    );
}

#[test]
fn trash_list_only_restore_keeps_done_state() {
    let (engine, _dir) = fresh_engine();
    let srv = TestServer::start(vec![9u8; 1024]);
    let id = add_done_fixture(&engine, &srv);
    let dest = engine.items.lock().unwrap()[0].dest.clone().unwrap();

    engine.remove(&id, RemoveScope::ListOnly).unwrap();
    let view = engine.trash_list(bridge::now_secs());
    assert_eq!(view.len(), 1);
    assert_eq!(
        view[0]["files_removed"], false,
        "list-only never touches files"
    );
    engine.trash_restore(&id, bridge::now_secs()).unwrap();
    let items = engine.items.lock().unwrap();
    assert_eq!(
        items[0].state,
        State::Done,
        "files untouched → state stays done"
    );
    assert_eq!(items[0].dest.as_deref(), Some(dest.as_str()));
}

#[test]
fn trash_files_only_makes_no_record_and_clears_dest() {
    let (engine, _dir) = fresh_engine();
    let srv = TestServer::start(vec![3u8; 512]);
    let id = add_done_fixture(&engine, &srv);
    engine.remove(&id, RemoveScope::FilesOnly).unwrap();
    // The entry stays in the list (honest Missing); nothing left the list,
    // so there is no undo record to make.
    assert_eq!(engine.items.lock().unwrap()[0].state, State::Missing);
    // Reviewer debt fix: the dest pointer is CLEARED — it named a deleted
    // file, and a later list-only remove would otherwise record a trash
    // entry claiming files_removed=false with a dead destination.
    assert_eq!(engine.items.lock().unwrap()[0].dest, None);
    assert!(engine.trash_list(bridge::now_secs()).is_empty());
    // And the follow-up list-only remove now records an honest entry whose
    // restore does NOT resurrect a dead pointer.
    engine.remove(&id, RemoveScope::ListOnly).unwrap();
    let view = engine.trash_list(bridge::now_secs());
    assert_eq!(view.len(), 1);
    assert_eq!(view[0]["files_removed"], false);
    engine.trash_restore(&id, bridge::now_secs()).unwrap();
    let items = engine.items.lock().unwrap();
    assert_eq!(items[0].state, State::Missing);
    assert_eq!(items[0].dest, None, "restore never invents a destination");
}

#[test]
fn trash_expiry_is_real_purge_and_zero_retention_is_immediate() {
    let (engine, _dir) = fresh_engine();
    let srv = TestServer::start(vec![5u8; 512]);
    let id = add_done_fixture(&engine, &srv);
    // Future-now expiry: purged records are GONE (not hidden), and the
    // restore refuses by name.
    engine.remove(&id, RemoveScope::Both).unwrap();
    assert!(engine.trash_list(bridge::now_secs() + 60).is_empty());
    let err = engine.trash_restore(&id, bridge::now_secs()).unwrap_err();
    assert!(err.contains("trash entry not found or expired"), "{err}");

    // Zero retention: expiry on the very next list pass.
    let id2 = add_done_fixture(&engine, &srv);
    engine.set_trash_retention(0);
    engine.remove(&id2, RemoveScope::Both).unwrap();
    assert!(engine.trash_list(bridge::now_secs()).is_empty());
    assert!(engine.trash_restore(&id2, bridge::now_secs()).is_err());
}

// ---------------------------------------------------------------------------
// Effective speed limit (manual wins; alt windows in civil time, H-5)
// ---------------------------------------------------------------------------

#[test]
fn effective_limit_manual_wins_window_applies_offset_participates() {
    let (engine, _dir) = fresh_engine();
    let mut s = Settings {
        speed_limit_kbps: Some(77),
        alt_speed_windows: vec![AltSpeedWindow {
            days: vec![0, 1, 2, 3, 4, 5, 6],
            from_hhmm: 0,
            to_hhmm: 2359,
            kbps_limit: 99,
        }],
        ..Default::default()
    };
    // Manual setting wins over even an always-matching window.
    assert_eq!(engine.effective_limit_kbps(&s), Some(77));
    // Manual unset → the first matching window applies.
    s.speed_limit_kbps = None;
    assert_eq!(engine.effective_limit_kbps(&s), Some(99));
    s.alt_speed_windows.clear();
    assert_eq!(
        engine.effective_limit_kbps(&s),
        None,
        "no manual, no window"
    );

    // Civil offset participates (H-5): a minute-wide window built from
    // civil_from_unix(now, +717) matches ONLY when the engine uses that
    // offset. A 717-minute shift can never preserve the minute, so the
    // mismatch cases are deterministic without sleeping.
    let now = bridge::now_secs();
    let CivilTime::Day(d717, m717) = civil_from_unix(now, 717);
    s.alt_speed_windows = vec![AltSpeedWindow {
        days: vec![d717],
        from_hhmm: m717,
        to_hhmm: m717,
        kbps_limit: 500,
    }];
    engine.civil_offset_mins.store(717, Ordering::SeqCst);
    assert_eq!(
        engine.effective_limit_kbps(&s),
        Some(500),
        "offset-aware match"
    );
    engine.civil_offset_mins.store(0, Ordering::SeqCst);
    assert_eq!(
        engine.effective_limit_kbps(&s),
        None,
        "offset ignored → minute differs"
    );
    // And symmetric: window built for UTC does not match under offset 717.
    let CivilTime::Day(d0, m0) = civil_from_unix(now, 0);
    s.alt_speed_windows = vec![AltSpeedWindow {
        days: vec![d0],
        from_hhmm: m0,
        to_hhmm: m0,
        kbps_limit: 500,
    }];
    engine.civil_offset_mins.store(717, Ordering::SeqCst);
    assert_eq!(engine.effective_limit_kbps(&s), None);
    engine.civil_offset_mins.store(0, Ordering::SeqCst);
    assert_eq!(engine.effective_limit_kbps(&s), Some(500));
}

// ---------------------------------------------------------------------------
// Pacer overflow hardening (reviewer debt)
// ---------------------------------------------------------------------------

#[test]
fn pacer_huge_kbps_saturates_never_panics() {
    let stop = std::sync::atomic::AtomicBool::new(false);
    // kbps·1000/8 would overflow for huge kbps — the saturated rate must
    // construct cleanly and pace without panic or sleep.
    let p = afraim72_core::httpdl::Pacer::new(Some(u64::MAX));
    assert!(
        p.is_some(),
        "u64::MAX kbps is a real (absurd) limit, not None"
    );
    let t0 = Instant::now();
    p.unwrap().pace(4096, &stop);
    assert!(
        t0.elapsed() < Duration::from_secs(1),
        "saturated rate is effectively unlimited — no deficit sleep"
    );
    assert!(afraim72_core::httpdl::Pacer::new(Some(0)).is_none());
}

// ---------------------------------------------------------------------------
// Rule season/episode field law (reviewer debt): absent/null/invalid
// ---------------------------------------------------------------------------

#[test]
fn rss_rules_season_episode_fields_refuse_garbage_named() {
    let (state, port, _dir) = spawn_with_rules();
    // add: present-invalid refused by name — never a silent omit.
    let bad: [(&str, serde_json::Value); 4] = [
        ("season", serde_json::json!("-1")),
        ("season", serde_json::json!(1.5)),
        ("episode", serde_json::json!("x")),
        ("episode", serde_json::json!(-3)),
    ];
    for (key, val) in bad {
        let payload = serde_json::json!({"name": "r", "feed_url": "http://x/f", key: val});
        let (code, body) = signed(port, &state, "POST", "/rss/rules/add", payload);
        assert_eq!(code, 400, "{key}={val}: {body}");
        assert_eq!(
            body["error"],
            format!("{key}-must-be-non-negative-integer"),
            "{body}"
        );
    }
    // add: explicit null behaves like absent (season stays unset).
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/add",
        serde_json::json!({"name": "r", "feed_url": "http://x/f", "season": null, "episode": null}),
    );
    assert_eq!(code, 200, "{body}");
    let (_, body) = signed(port, &state, "GET", "/rss/rules", serde_json::json!({}));
    assert!(body["rules"][0]["season"].is_null());

    // Valid pair set via update.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/update",
        serde_json::json!({"name": "r", "season": 1, "episode": 2}),
    );
    assert_eq!(code, 200, "{body}");
    let (_, body) = signed(port, &state, "GET", "/rss/rules", serde_json::json!({}));
    assert_eq!(body["rules"][0]["season"], 1);
    assert_eq!(body["rules"][0]["episode"], 2);

    // update: present-invalid → named 400 AND the old value SURVIVES
    // (the old code silently cleared it).
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/update",
        serde_json::json!({"name": "r", "season": "1.5"}),
    );
    assert_eq!(code, 400, "{body}");
    assert_eq!(body["error"], "season-must-be-non-negative-integer");
    let (_, body) = signed(port, &state, "GET", "/rss/rules", serde_json::json!({}));
    assert_eq!(body["rules"][0]["season"], 1, "invalid update never clears");

    // update: absent key keeps, null clears (validate allows both unset).
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/update",
        serde_json::json!({"name": "r", "season": 3, "episode": 4}),
    );
    assert_eq!(code, 200, "{body}");
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/update",
        serde_json::json!({"name": "r", "enabled": true}),
    );
    assert_eq!(code, 200, "{body}");
    let (_, body) = signed(port, &state, "GET", "/rss/rules", serde_json::json!({}));
    assert_eq!(
        body["rules"][0]["season"], 3,
        "absent season key keeps the value"
    );
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/update",
        serde_json::json!({"name": "r", "season": null, "episode": null}),
    );
    assert_eq!(code, 200, "{body}");
    let (_, body) = signed(port, &state, "GET", "/rss/rules", serde_json::json!({}));
    assert!(body["rules"][0]["season"].is_null(), "explicit null clears");
}

// ---------------------------------------------------------------------------
// D14 watched folders (engine level scan)
// ---------------------------------------------------------------------------

#[test]
fn watched_scan_imports_a72list_and_consumes_the_drop() {
    let (engine, dir) = fresh_engine();
    let drops = dir.path().join("drops");
    std::fs::create_dir_all(&drops).unwrap();
    let rec = afraim72_core::listio::A72Record {
        id: "d-7001".into(),
        url: "https://example.org/a.iso".into(),
        name: "a.iso".into(),
        category: Some("Programs".into()),
        tags: vec![],
        queue: "main".into(),
        state: "done".into(),
        bytes_total: 10,
        bytes_done: 10,
        dest: None,
        sha256: None,
    };
    let doc = afraim72_core::listio::export(&[rec]).unwrap();
    let drop = drops.join("sync.a72list");
    std::fs::write(&drop, doc).unwrap();
    // A broken drop that must NOT be consumed.
    std::fs::write(drops.join("broken.a72list"), "{\"schema\":\"other\"}").unwrap();

    let mut settings = Settings::default();
    settings.watched_folders = vec![afraim72_core::settings::WatchedFolderCfg {
        path: drops.display().to_string(),
        exts: afraim72_core::settings::default_watch_exts(),
    }];

    let report = afraim72_core::watched::scan(&engine, &settings);
    assert_eq!(report.imported_lists, 1, "the good drop imports");
    assert!(
        !report.errors.is_empty() && report.errors.iter().any(|e| e.contains("broken.a72list")),
        "the broken drop is a named error: {:?}",
        report.errors
    );
    assert!(
        drops.join("sync.a72list.imported").exists() && !drop.exists(),
        "consumed drop renamed visible .imported"
    );
    assert!(
        drops.join("broken.a72list").exists(),
        "failed import keeps the original for inspection"
    );
    assert!(engine
        .items
        .lock()
        .unwrap()
        .iter()
        .any(|i| i.id == "d-7001"));
    // Second scan: the consumed drop is never re-processed; only the broken
    // drop (kept for inspection) is scanned again.
    let again = afraim72_core::watched::scan(&engine, &settings);
    assert_eq!(again.imported_lists, 0);
    assert!(
        again.scanned.len() == 1 && again.scanned[0].contains("broken.a72list"),
        "{:?}",
        again.scanned
    );
}

#[test]
fn watched_scan_txt_urls_with_loopback_fixture() {
    let (engine, dir) = fresh_engine();
    let srv = TestServer::start(vec![1u8; 2048]);
    let drops = dir.path().join("drops");
    std::fs::create_dir_all(&drops).unwrap();
    let body = format!("{}\n\n   \nnot-a-url\n{}\n", srv.url, srv.url);
    std::fs::write(drops.join("links.txt"), body).unwrap();

    let mut settings = Settings::default();
    settings.watched_folders = vec![afraim72_core::settings::WatchedFolderCfg {
        path: drops.display().to_string(),
        exts: vec![".txt".to_string()],
    }];
    let report = afraim72_core::watched::scan(&engine, &settings);
    assert_eq!(report.imported_urls, 2, "two http URLs added");
    assert_eq!(
        report.errors.len(),
        1,
        "the invalid line is one named error"
    );
    assert!(
        report.errors[0].contains("line 4") && report.errors[0].contains("not-a-url"),
        "error names the line number: {:?}",
        report.errors
    );
    assert!(drops.join("links.txt.imported").exists());
    assert!(!drops.join("links.txt").exists());
    // Real loopback downloads are live in the engine.
    let items = engine.items.lock().unwrap();
    assert_eq!(items.len(), 2);
    for it in items.iter() {
        assert_eq!(it.state, State::Active, "spawns a live download");
    }
    drop(items);
    // Missing watched dir → named error, no panic.
    settings.watched_folders[0].path = drops.join("nope").display().to_string();
    let miss = afraim72_core::watched::scan(&engine, &settings);
    assert!(miss
        .errors
        .iter()
        .any(|e| e.contains("watched folder missing")));
}

// ---------------------------------------------------------------------------
// Bridge routes — helpers (same wire conventions as bridge_gate)
// ---------------------------------------------------------------------------

fn spawn_bridge(state: Arc<BridgeState>) -> u16 {
    let server = bridge::bind(&state).unwrap();
    let port = server.port;
    let st = Arc::clone(&state);
    std::thread::spawn(move || server.serve(st));
    std::thread::sleep(Duration::from_millis(80));
    port
}

fn spawn_with_rules() -> (Arc<BridgeState>, u16, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let rules = RulesStore::at(dir.path().join("rss-rules.json"));
    let state = Arc::new(BridgeState::new(engine).with_rules_store(rules));
    let port = spawn_bridge(Arc::clone(&state));
    (state, port, dir)
}

fn spawn_with_settings_store(store: Option<Store>) -> (Arc<BridgeState>, u16, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let state = Arc::new(BridgeState::new_with_settings(
        engine,
        Settings::default(),
        store,
    ));
    let port = spawn_bridge(Arc::clone(&state));
    (state, port, dir)
}

fn req(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, String)],
    body: &[u8],
) -> (u16, serde_json::Value) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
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

fn signed_headers(token: &str, method: &str, path: &str) -> Vec<(&'static str, String)> {
    // v1 signs the BARE path (no query) — the same convention /queue uses.
    let t = bridge::now_secs().to_string();
    let n = bridge::make_nonce();
    let sig = bridge::sign_v1(token, method, path, &t, &n);
    vec![
        ("Origin", "chrome-extension://abcdef-test".to_string()),
        ("X-A72-Time", t),
        ("X-A72-Nonce", n),
        ("X-A72-Sign", sig),
    ]
}

fn signed(
    port: u16,
    state: &Arc<BridgeState>,
    method: &str,
    path: &str,
    body: serde_json::Value,
) -> (u16, serde_json::Value) {
    let body_txt = body.to_string();
    let hs = signed_headers(&state.token, method, path);
    req(port, method, path, &hs, body_txt.as_bytes())
}

fn feed_xml(item_link: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<rss version="2.0"><channel>
  <title>Gate Feed</title>
  <item><title>Show S01E02 720p</title><link>{item_link}</link></item>
  <item><title>Show S01E03 720p</title><link>{item_link}3</link></item>
</channel></rss>"#
    )
}

// ---------------------------------------------------------------------------
// Bridge routes — RSS auto-rules (H-8)
// ---------------------------------------------------------------------------

#[test]
fn rss_rules_crud_export_import_over_the_wire() {
    let (state, port, _dir) = spawn_with_rules();
    let base = serde_json::json!({
        "name": "tv",
        "feed_url": "http://127.0.0.1:1/feed",
        "must_contain": ["show"],
        "queue": "main",
    });
    let (code, body) = signed(port, &state, "POST", "/rss/rules/add", base.clone());
    assert_eq!(code, 200, "{body}");
    // Wire shape: config + seen COUNT only (never the full seen list).
    let (code, body) = signed(port, &state, "GET", "/rss/rules", serde_json::json!({}));
    assert_eq!(code, 200, "{body}");
    assert_eq!(body["rules"][0]["name"], "tv");
    assert_eq!(body["rules"][0]["seen_count"], 0);
    assert_eq!(body["rules"][0]["seen_cap"], 500);
    assert_eq!(body["rules"][0]["enabled"], true);
    assert!(
        body["rules"][0].get("seen").is_none(),
        "seen list stays off the wire"
    );
    // Duplicate name refused (409).
    let (code, body) = signed(port, &state, "POST", "/rss/rules/add", base.clone());
    assert_eq!(code, 409, "{body}");
    // Save-path guard: a rule save_path escaping the save roots is refused.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/add",
        serde_json::json!({"name": "esc", "feed_url": "http://x/f", "save_path": "../../etc"}),
    );
    assert_eq!(code, 400, "{body}");
    // Update: existing only.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/update",
        serde_json::json!({"name": "ghost", "enabled": false}),
    );
    assert_eq!(code, 404, "{body}");
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/update",
        serde_json::json!({"name": "tv", "enabled": false, "must_contain": ["show", "720p"]}),
    );
    assert_eq!(code, 200, "{body}");
    let (_, body) = signed(port, &state, "GET", "/rss/rules", serde_json::json!({}));
    assert_eq!(body["rules"][0]["enabled"], false);
    assert_eq!(body["rules"][0]["must_contain"][1], "720p");
    // Clone: fresh seen, new name; duplicate clone refused.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/clone",
        serde_json::json!({"name": "tv", "new_name": "tv2"}),
    );
    assert_eq!(code, 200, "{body}");
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/clone",
        serde_json::json!({"name": "tv", "new_name": "tv2"}),
    );
    assert_eq!(code, 409, "{body}");
    // Export → document.
    let (code, body) = signed(
        port,
        &state,
        "GET",
        "/rss/rules/export",
        serde_json::json!({}),
    );
    assert_eq!(code, 200, "{body}");
    let doc = body["document"].as_str().unwrap().to_string();
    assert!(doc.contains("\"tv\"") && doc.contains("a72rss-rules"));
    // Import: conflict without replace, clean with replace.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/import",
        serde_json::json!({"list": doc}),
    );
    assert_eq!(code, 409, "{body}");
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/import",
        serde_json::json!({"list": doc, "replace": true}),
    );
    assert_eq!(code, 200, "{body}");
    assert_eq!(body["imported"], 2);
    // Corrupt import refused by name.
    let (code, _) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/import",
        serde_json::json!({"list": "{ not json"}),
    );
    assert_eq!(code, 400);
    // Remove: exists only.
    let (code, _) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/remove",
        serde_json::json!({"name": "tv"}),
    );
    assert_eq!(code, 200);
    let (code, _) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/remove",
        serde_json::json!({"name": "tv"}),
    );
    assert_eq!(code, 404);
}

#[test]
fn rss_check_enqueues_matches_records_seen_and_names_fetch_failures() {
    let (state, port, _dir) = spawn_with_rules();
    let srv = TestServer::start(feed_xml("placeholder").into_bytes());
    // Point every feed item at the (already running) server so engine.add
    // performs a REAL loopback download.
    let link = srv.url.clone();
    srv.set_body(feed_xml(&link).into_bytes());

    let rule = serde_json::json!({
        "name": "auto",
        "feed_url": srv.url,
        "must_contain": ["Show S01E02"],
        "category": "Video",
        "queue": "main",
    });
    let (code, body) = signed(port, &state, "POST", "/rss/rules/add", rule);
    assert_eq!(code, 200, "{body}");

    // First check: one item matches, is enqueued, categorized, seen recorded.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/check",
        serde_json::json!({}),
    );
    assert_eq!(code, 200, "{body}");
    let r0 = &body["results"][0];
    assert_eq!(r0["name"], "auto");
    assert_eq!(r0["matched"], 1, "must_contain filters S01E03 out");
    assert_eq!(r0["enqueued"], 1);
    assert!(
        r0["errors"].as_array().unwrap().is_empty(),
        "{}",
        r0["errors"]
    );
    // The item is live in the queue with its feed title.
    let items = state.engine.items.lock().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "Show S01E02 720p");
    assert_eq!(items[0].category.as_deref(), Some("Video"));
    drop(items);
    // Seen was persisted in the store.
    let (_, body) = signed(port, &state, "GET", "/rss/rules", serde_json::json!({}));
    assert_eq!(body["rules"][0]["seen_count"], 1);

    // Second check: seen memory prevents a re-download.
    let (_, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/check",
        serde_json::json!({}),
    );
    assert_eq!(body["results"][0]["matched"], 0);
    assert_eq!(body["results"][0]["enqueued"], 0);

    // Fetch failure on a named rule: per-rule error, seen untouched.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/add",
        serde_json::json!({"name": "dead", "feed_url": "http://127.0.0.1:1/feed"}),
    );
    assert_eq!(code, 200, "{body}");
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/check",
        serde_json::json!({"name": "dead"}),
    );
    assert_eq!(code, 200, "{body}");
    assert!(
        !body["results"][0]["errors"].as_array().unwrap().is_empty(),
        "fetch failure is a named per-rule error: {}",
        body["results"][0]["errors"]
    );
    let (_, body) = signed(port, &state, "GET", "/rss/rules", serde_json::json!({}));
    let dead = body["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "dead")
        .unwrap();
    assert_eq!(dead["seen_count"], 0, "no seen mutation on a failed fetch");
    // Unknown rule name → 404.
    let (code, _) = signed(
        port,
        &state,
        "POST",
        "/rss/rules/check",
        serde_json::json!({"name": "nope"}),
    );
    assert_eq!(code, 404);
}

#[test]
fn rss_rules_routes_without_store_answer_named() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let state = Arc::new(BridgeState::new(engine));
    let port = spawn_bridge(Arc::clone(&state));
    let (code, body) = signed(port, &state, "GET", "/rss/rules", serde_json::json!({}));
    assert_eq!(code, 500);
    assert_eq!(body["error"], "rss-rules-store-not-configured");
}

// ---------------------------------------------------------------------------
// Bridge routes — trash (H-1) over the wire
// ---------------------------------------------------------------------------

#[test]
fn trash_routes_undo_after_delete_over_the_wire() {
    let (state, port, _dir) = spawn_with_rules();
    let srv = TestServer::start(vec![8u8; 1024]);
    // Real download via /add, then delete with the existing /remove route.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/add",
        serde_json::json!({"url": srv.url}),
    );
    assert_eq!(code, 200, "{body}");
    let id = body["id"].as_str().unwrap().to_string();
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(50));
        let done = state
            .engine
            .items
            .lock()
            .unwrap()
            .iter()
            .any(|i| i.id == id && i.state == State::Done);
        if done {
            break;
        }
    }
    let (code, _) = signed(
        port,
        &state,
        "POST",
        &format!("/remove/{id}"),
        serde_json::json!({}),
    );
    assert_eq!(code, 200);
    let (code, body) = signed(port, &state, "GET", "/trash", serde_json::json!({}));
    assert_eq!(code, 200, "{body}");
    assert_eq!(body["items"][0]["id"], id.as_str());
    assert_eq!(body["items"][0]["files_removed"], true);
    // Restore over the wire → item back, honestly missing.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/trash/restore",
        serde_json::json!({"id": id}),
    );
    assert_eq!(code, 200, "{body}");
    assert_eq!(body["restored"], id.as_str());
    let (_, body) = signed(port, &state, "GET", "/queue", serde_json::json!({}));
    assert_eq!(body["items"][0]["state"], "missing");
    // Unknown restore → 404 named.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/trash/restore",
        serde_json::json!({"id": "d-999999"}),
    );
    assert_eq!(code, 404);
    assert!(body["error"]
        .as_str()
        .unwrap()
        .contains("trash entry not found or expired"));
}

// ---------------------------------------------------------------------------
// Bridge routes — watched folders (D14)
// ---------------------------------------------------------------------------

#[test]
fn watched_routes_add_scan_remove() {
    let (state, port, dir) = spawn_with_rules();
    let drops = dir.path().join("drops");
    std::fs::create_dir_all(&drops).unwrap();
    let srv = TestServer::start(vec![4u8; 2048]);
    // Relative path refused by name.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/watched/add",
        serde_json::json!({"path": "relative/path"}),
    );
    assert_eq!(code, 400, "{body}");
    assert_eq!(body["error"], "watched-path-must-be-absolute");
    // Absolute path accepted.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/watched/add",
        serde_json::json!({"path": drops.display().to_string()}),
    );
    assert_eq!(code, 200, "{body}");
    let (code, body) = signed(port, &state, "GET", "/watched", serde_json::json!({}));
    assert_eq!(code, 200, "{body}");
    assert_eq!(body["folders"][0]["path"], drops.display().to_string());
    assert_eq!(
        body["folders"][0]["exts"],
        serde_json::json!([".a72list", ".txt"])
    );
    // Duplicate watch refused.
    let (code, _) = signed(
        port,
        &state,
        "POST",
        "/watched/add",
        serde_json::json!({"path": drops.display().to_string()}),
    );
    assert_eq!(code, 409);
    // Drop a URL list (one good line, one bad line) and scan NOW.
    std::fs::write(drops.join("gate.txt"), format!("{}\nnot-a-url\n", srv.url)).unwrap();
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/watched/scan-now",
        serde_json::json!({}),
    );
    assert_eq!(code, 200, "{body}");
    assert_eq!(body["imported_urls"], 1);
    assert_eq!(body["imported_lists"], 0);
    assert_eq!(
        body["errors"].as_array().unwrap().len(),
        1,
        "{}",
        body["errors"]
    );
    assert!(drops.join("gate.txt.imported").exists());
    assert_eq!(state.engine.items.lock().unwrap().len(), 1);
    // The engine snapshot was updated through commit_settings (two-holder
    // design: bridge copy → persist → engine).
    assert_eq!(
        state
            .engine
            .settings_snapshot
            .lock()
            .unwrap()
            .watched_folders
            .len(),
        1
    );
    // Remove; removing again is a named 404.
    let (code, _) = signed(
        port,
        &state,
        "POST",
        "/watched/remove",
        serde_json::json!({"path": drops.display().to_string()}),
    );
    assert_eq!(code, 200);
    let (code, _) = signed(
        port,
        &state,
        "POST",
        "/watched/remove",
        serde_json::json!({"path": drops.display().to_string()}),
    );
    assert_eq!(code, 404);
}

// ---------------------------------------------------------------------------
// Bridge routes — alt-speed + commit law
// ---------------------------------------------------------------------------

#[test]
fn speed_routes_windows_crud_and_effective_now() {
    let (state, port, _dir) = spawn_with_rules();
    // A window that surely contains civil(now, 0): built from the same
    // civil helper the engine uses (from = minute, to = minute+1 — a
    // minute-wide window is refused by the API's from!=to guard, so widen).
    let now = bridge::now_secs();
    let CivilTime::Day(day, mins) = civil_from_unix(now, 0);
    let (from, to) = if mins >= 1438 {
        (1438u32, 2359u32)
    } else {
        (mins, mins + 1)
    };
    let win = serde_json::json!({
        "days": [day],
        "from_hhmm": from,
        "to_hhmm": to,
        "kbps_limit": 444,
    });
    // Invalid windows refused by name.
    for bad in [
        serde_json::json!({"days": [day], "from_hhmm": 800, "to_hhmm": 800, "kbps_limit": 10}),
        serde_json::json!({"days": [day], "from_hhmm": 800, "to_hhmm": 900, "kbps_limit": 0}),
        serde_json::json!({"days": [7], "from_hhmm": 800, "to_hhmm": 900, "kbps_limit": 10}),
        serde_json::json!({"days": [], "from_hhmm": 800, "to_hhmm": 900, "kbps_limit": 10}),
    ] {
        let (code, _) = signed(port, &state, "POST", "/speed/windows/add", bad);
        assert_eq!(code, 400);
    }
    let (code, body) = signed(port, &state, "POST", "/speed/windows/add", win);
    assert_eq!(code, 200, "{body}");
    // Effective now = the window's cap (manual unset).
    let (code, body) = signed(port, &state, "GET", "/speed", serde_json::json!({}));
    assert_eq!(code, 200, "{body}");
    assert_eq!(body["manual_kbps"], serde_json::Value::Null);
    assert_eq!(body["effective_kbps_now"], 444);
    assert_eq!(body["windows"].as_array().unwrap().len(), 1);
    assert_eq!(body["utc_offset_mins"], 0);
    // commit_settings pushed the window into the engine snapshot too.
    assert_eq!(
        state
            .engine
            .settings_snapshot
            .lock()
            .unwrap()
            .alt_speed_windows
            .len(),
        1
    );
    // Remove: exists only.
    let (code, _) = signed(
        port,
        &state,
        "POST",
        "/speed/windows/remove",
        serde_json::json!({"index": 0}),
    );
    assert_eq!(code, 200);
    let (code, _) = signed(
        port,
        &state,
        "POST",
        "/speed/windows/remove",
        serde_json::json!({"index": 5}),
    );
    assert_eq!(code, 404);
    let (_, body) = signed(port, &state, "GET", "/speed", serde_json::json!({}));
    assert_eq!(body["effective_kbps_now"], serde_json::Value::Null);
}

#[test]
fn failed_settings_persist_keeps_memory_unchanged() {
    // A settings store whose save always fails (sibling path blocked by a
    // regular file) — the route must return 500 settings-save-failed AND
    // leave both memory holders untouched (memory follows disk, never leads).
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, b"x").unwrap();
    let broken = Store::at(blocker.join("deep/settings.json"));
    let (state, port, _keep) = spawn_with_settings_store(Some(broken));
    let drops = dir.path().join("drops");
    std::fs::create_dir_all(&drops).unwrap();
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/watched/add",
        serde_json::json!({"path": drops.display().to_string()}),
    );
    assert_eq!(code, 500, "{body}");
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("settings-save-failed"),
        "{body}"
    );
    let (code, body) = signed(port, &state, "GET", "/watched", serde_json::json!({}));
    assert_eq!(code, 200);
    assert!(
        body["folders"].as_array().unwrap().is_empty(),
        "memory unchanged"
    );
    assert_eq!(
        state
            .engine
            .settings_snapshot
            .lock()
            .unwrap()
            .watched_folders
            .len(),
        0,
        "engine holder unchanged on persist failure"
    );
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/speed/windows/add",
        serde_json::json!({"days": [1], "from_hhmm": 800, "to_hhmm": 900, "kbps_limit": 10}),
    );
    assert_eq!(code, 500, "{body}");
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("settings-save-failed"),
        "{body}"
    );
    let (_, body) = signed(port, &state, "GET", "/speed", serde_json::json!({}));
    assert_eq!(body["windows"].as_array().unwrap().len(), 0);
}
