//! commit_gate — the settings commit law (cycle-2, reviewer debt): EVERY
//! settings-mutating route commits through clone → validate → persist →
//! bridge copy → engine snapshot. A persist failure is a 500 `settings-save-
//! failed` and NOTHING mutated anywhere — the bridge settings copy AND the
//! engine snapshot stay exactly as they were (memory follows disk, never
//! leads it). This file proves the law for the legacy `/categories/*`
//! routes, which previously kept the tree in memory after a failed save.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use afraim72_core::bridge::{self, BridgeState};
use afraim72_core::engine::Engine;
use afraim72_core::settings::{Settings, Store};

fn req(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, String)],
    body: &[u8],
) -> (u16, serde_json::Value) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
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

fn signed(
    port: u16,
    state: &Arc<BridgeState>,
    method: &str,
    path: &str,
    body: serde_json::Value,
) -> (u16, serde_json::Value) {
    let t = bridge::now_secs().to_string();
    let n = bridge::make_nonce();
    let sig = bridge::sign_v1(&state.token, method, path, &t, &n);
    let headers = vec![
        ("Origin", "chrome-extension://abcdef-test".to_string()),
        ("X-A72-Time", t),
        ("X-A72-Nonce", n),
        ("X-A72-Sign", sig),
    ];
    let body_txt = body.to_string();
    req(port, method, path, &headers, body_txt.as_bytes())
}

fn spawn(store: Option<Store>) -> (Arc<BridgeState>, u16, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let state = Arc::new(BridgeState::new_with_settings(
        engine,
        Settings::default(),
        store,
    ));
    let server = bridge::bind(&state).unwrap();
    let port = server.port;
    let st = Arc::clone(&state);
    std::thread::spawn(move || server.serve(st));
    std::thread::sleep(Duration::from_millis(80));
    (state, port, dir)
}

fn bridge_cats(state: &Arc<BridgeState>) -> Vec<String> {
    state
        .settings
        .lock()
        .unwrap()
        .categories
        .iter()
        .map(|c| c.name.clone())
        .collect()
}

fn engine_cats(state: &Arc<BridgeState>) -> Vec<String> {
    state
        .engine
        .settings_snapshot
        .lock()
        .unwrap()
        .categories
        .iter()
        .map(|c| c.name.clone())
        .collect()
}

#[test]
fn categories_routes_honor_the_commit_law_on_persist_failure() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, b"x").unwrap();
    let broken = Store::at(blocker.join("deep/settings.json"));
    let (state, port, _keep) = spawn(Some(broken));
    let before = bridge_cats(&state);
    assert_eq!(before, engine_cats(&state), "holders start in sync");
    assert!(before.contains(&"Video".to_string()));

    // add → 500 + BOTH holders unchanged.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/categories/add",
        serde_json::json!({"name": "Gate", "save_path": "gate"}),
    );
    assert_eq!(code, 500, "{body}");
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("settings-save-failed"),
        "{body}"
    );
    assert_eq!(bridge_cats(&state), before, "bridge copy unchanged");
    assert_eq!(engine_cats(&state), before, "engine snapshot unchanged");

    // update an existing category → 500 + nothing changed anywhere.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/categories/update",
        serde_json::json!({"name": "Video", "save_path": "vids", "auto_tmm": true}),
    );
    assert_eq!(code, 500, "{body}");
    let s = state.settings.lock().unwrap();
    let video = s.categories.iter().find(|c| c.name == "Video").unwrap();
    assert!(
        video.save_path.is_none(),
        "update not applied: {:?}",
        video.save_path
    );
    assert!(!video.auto_tmm);
    drop(s);
    assert_eq!(engine_cats(&state), before);

    // remove an existing category → 500 + tree intact.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/categories/remove",
        serde_json::json!({"name": "Video"}),
    );
    assert_eq!(code, 500, "{body}");
    assert_eq!(
        bridge_cats(&state),
        before,
        "tree intact after failed remove"
    );
    assert_eq!(engine_cats(&state), before);

    // Cycle-1 validation semantics are untouched (they run BEFORE persist):
    // duplicate name → 400, unknown name → 404, empty name → 400.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/categories/add",
        serde_json::json!({"name": "Video"}),
    );
    assert_eq!(code, 400, "{body}");
    assert_eq!(body["error"], "duplicate-category");
    let (code, _) = signed(
        port,
        &state,
        "POST",
        "/categories/remove",
        serde_json::json!({"name": "Ghost"}),
    );
    assert_eq!(code, 404);
    let (code, _) = signed(
        port,
        &state,
        "POST",
        "/categories/update",
        serde_json::json!({"name": "Ghost", "auto_tmm": true}),
    );
    assert_eq!(code, 404);
}

#[test]
fn categories_commit_updates_both_holders_on_success() {
    // Memory-only bridge (no store): the commit always succeeds and must
    // reach BOTH holders — including the engine snapshot (the law's point).
    let (state, port, _keep) = spawn(None);
    let base = bridge_cats(&state);

    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/categories/add",
        serde_json::json!({"name": "Gate", "save_path": "gate", "auto_tmm": true}),
    );
    assert_eq!(code, 200, "{body}");
    assert_eq!(bridge_cats(&state).len(), base.len() + 1);
    assert_eq!(engine_cats(&state), bridge_cats(&state), "engine pushed");
    {
        let s = state.settings.lock().unwrap();
        let cfg = s.categories.iter().find(|c| c.name == "Gate").unwrap();
        assert_eq!(cfg.save_path.as_deref(), Some("gate"));
        assert!(cfg.auto_tmm);
    }
    // Duplicate name still refused with the cycle-1 code.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/categories/add",
        serde_json::json!({"name": "Gate"}),
    );
    assert_eq!(code, 400, "{body}");
    assert_eq!(body["error"], "duplicate-category");

    // Update → engine snapshot mirrors it.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/categories/update",
        serde_json::json!({"name": "Gate", "auto_tmm": false}),
    );
    assert_eq!(code, 200, "{body}");
    let engine_gate = state
        .engine
        .settings_snapshot
        .lock()
        .unwrap()
        .categories
        .iter()
        .find(|c| c.name == "Gate")
        .unwrap()
        .clone();
    assert!(!engine_gate.auto_tmm);

    // Remove → gone from BOTH holders; removing again is 404.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/categories/remove",
        serde_json::json!({"name": "Gate"}),
    );
    assert_eq!(code, 200, "{body}");
    assert_eq!(engine_cats(&state), base);
    let (code, _) = signed(
        port,
        &state,
        "POST",
        "/categories/remove",
        serde_json::json!({"name": "Gate"}),
    );
    assert_eq!(code, 404);
}

#[test]
fn categories_force_remove_still_uncarries_items_only_after_commit() {
    // Cycle-1 H-6 semantics kept: remove with items needs force, and the
    // labels are wiped only after the commit succeeded.
    let (state, port, _keep) = spawn(None);
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/add",
        serde_json::json!({"url": "http://127.0.0.1:1/x.bin"}),
    );
    assert_eq!(code, 200, "{body}");
    let id = body["id"].as_str().unwrap().to_string();
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/items/category",
        serde_json::json!({"id": id, "category": "Music"}),
    );
    assert_eq!(code, 200, "{body}");
    // Without force → 409 carrying the carrier count.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/categories/remove",
        serde_json::json!({"name": "Music"}),
    );
    assert_eq!(code, 409, "{body}");
    assert_eq!(body["error"], "category-has-items");
    assert_eq!(body["count"], 1);
    // With force → the label is wiped.
    let (code, body) = signed(
        port,
        &state,
        "POST",
        "/categories/remove",
        serde_json::json!({"name": "Music", "force": true}),
    );
    assert_eq!(code, 200, "{body}");
    assert_eq!(body["uncategorized"], 1);
    let items = state.engine.items.lock().unwrap();
    assert_eq!(items[0].category, None, "carrier unlabelled");
}
