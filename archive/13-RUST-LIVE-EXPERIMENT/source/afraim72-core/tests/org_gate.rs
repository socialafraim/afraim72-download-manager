//! org gate tests — cycle-1 organizational harvest over the real HMAC-gated
//! bridge routes: category tree CRUD (D14-1/2), item tags (D14-1), advanced
//! queue search (O-8), .a72list export/import roundtrip (O-3), and the H-6
//! laws: Auto-TMM always asks before a file moves, and a category that still
//! carries items is never deleted without an explicit force.

use afraim72_core::bridge::{self, BridgeState};
use afraim72_core::engine::{Engine, Item, State};
use afraim72_core::settings::{CategoryCfg, Settings, Store};
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

// ---- wire helpers (same signing shapes as bridge_gate.rs) ----

fn req(
    port: u16,
    method: &str,
    target: &str,
    headers: &[(&str, String)],
    body: &[u8],
) -> (u16, serde_json::Value) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut head = format!("{method} {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n");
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

fn hdrs(v: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    v
}

fn sha_hex(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(b))
}

/// Signed POST with a JSON body (v2 — body hash in the signature).
fn post_json(
    state: &Arc<BridgeState>,
    port: u16,
    path: &str,
    body: serde_json::Value,
) -> (u16, serde_json::Value) {
    let raw = serde_json::to_vec(&body).unwrap();
    let hs = hdrs(signed_headers(
        &state.token,
        "POST",
        path,
        &sha_hex(&raw),
        true,
    ));
    req(port, "POST", path, &hs, &raw)
}

/// Signed GET. v1 signs the bare path (the server strips the query), so the
/// full target may carry `?params` while the signature covers the path only.
fn get(state: &Arc<BridgeState>, port: u16, target: &str) -> (u16, serde_json::Value) {
    let path = target.split('?').next().unwrap_or(target);
    let hs = hdrs(signed_headers(&state.token, "GET", path, "", false));
    req(port, "GET", target, &hs, b"")
}

// ---- fixtures ----

struct OrgBridge {
    state: Arc<BridgeState>,
    port: u16,
    #[allow(dead_code)] // held so the engine dir outlives the test body
    dir: tempfile::TempDir,
}

fn spawn_org(settings: Settings, store: Option<Store>) -> OrgBridge {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let state = Arc::new(BridgeState::new_with_settings(engine, settings, store));
    let server = bridge::bind(&state).unwrap();
    let port = server.port;
    let s2 = Arc::clone(&state);
    std::thread::spawn(move || server.serve(s2));
    std::thread::sleep(Duration::from_millis(80));
    OrgBridge { state, port, dir }
}

/// Standard org-test layout: one storage root that bounds every save path.
fn test_settings(root: &Path) -> Settings {
    Settings {
        downloads_dir: root.join("dl").to_string_lossy().into_owned(),
        save_roots: vec![root.to_string_lossy().into_owned()],
        ..Settings::default()
    }
}

fn item(
    id: &str,
    name: &str,
    url: &str,
    category: Option<&str>,
    tags: &[&str],
    total: u64,
    state: State,
) -> Item {
    Item {
        id: id.to_string(),
        url: url.to_string(),
        name: name.to_string(),
        category: category.map(|c| c.to_string()),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        queue: "main".to_string(),
        state,
        bytes_done: total,
        bytes_total: total,
        bps: 0,
        conns: 0,
        error: None,
        dest: None,
        sha256: None,
        final_url: None,
        source_chain: Vec::new(),
    }
}

fn queue_ids(b: &OrgBridge, target: &str) -> Vec<String> {
    let (c, body) = get(&b.state, b.port, target);
    assert_eq!(c, 200, "{target}: {body}");
    body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap().to_string())
        .collect()
}

// ---- 1. category add → list → persisted; duplicates/invalid named 400s ----

#[test]
fn category_add_list_persist_and_named_rejections() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("storage");
    std::fs::create_dir_all(&root).unwrap();
    let settings_path = dir.path().join("settings.json");
    let b = spawn_org(test_settings(&root), Some(Store::at(&settings_path)));

    let save = root.join("movies");
    let save_s = save.to_string_lossy().into_owned();
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/add",
        json!({
            "name": "Movies",
            "parent": "Video",
            "save_path": save.to_string_lossy(),
            "auto_tmm": true,
        }),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["ok"], true);

    // GET /categories shows the new row verbatim plus the save roots.
    let (c, body) = get(&b.state, b.port, "/categories");
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["ok"], true);
    let row = body["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "Movies")
        .expect("Movies listed");
    assert_eq!(row["parent"], "Video");
    assert_eq!(row["save_path"], save_s);
    assert_eq!(row["auto_tmm"], true);
    let root_s = root.to_string_lossy().into_owned();
    assert!(
        body["save_roots"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r.as_str() == Some(root_s.as_str())),
        "save_roots reported"
    );

    // The mutating route persisted through the atomic store.
    let s2 = Store::at(&settings_path).load().unwrap();
    let stored = s2.categories.iter().find(|c| c.name == "Movies").unwrap();
    assert_eq!(stored.parent.as_deref(), Some("Video"));
    assert!(stored.auto_tmm);

    // Duplicate → 400 with a named cause.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/add",
        json!({"name": "Movies"}),
    );
    assert_eq!(c, 400);
    assert_eq!(body["error"], "duplicate-category");

    // Invalid names → 400, each naming the rule.
    for (name, frag) in [("", "empty"), ("a/b", "forbidden character")] {
        let (c, body) = post_json(&b.state, b.port, "/categories/add", json!({"name": name}));
        assert_eq!(c, 400, "{name}: {body}");
        assert!(
            body["error"].as_str().unwrap().contains(frag),
            "{name}: {body}"
        );
    }
    let (c, body) = post_json(&b.state, b.port, "/categories/add", json!({}));
    assert_eq!(c, 400);
    assert_eq!(body["error"], "missing-name");

    // Missing parent reference → 400 named by the tree validation.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/add",
        json!({"name": "Orphan", "parent": "Ghost"}),
    );
    assert_eq!(c, 400, "{body}");
    assert!(
        body["error"].as_str().unwrap().contains("missing parent"),
        "{body}"
    );
}

// ---- 2. save_path escaping the roots → 400 (H-6 path guard) ----

#[test]
fn save_path_outside_roots_is_refused_named() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("storage");
    std::fs::create_dir_all(&root).unwrap();
    let b = spawn_org(test_settings(&root), None);

    // Absolute path outside the configured root.
    let outside = dir.path().join("outside");
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/add",
        json!({"name": "Sneak", "save_path": outside.to_string_lossy()}),
    );
    assert_eq!(c, 400, "{body}");
    assert!(
        body["error"].as_str().unwrap().contains("save root"),
        "{body}"
    );
    // Relative traversal out of downloads_dir → resolves outside the root.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/add",
        json!({"name": "Sneak2", "save_path": "../../outside"}),
    );
    assert_eq!(c, 400, "{body}");
    // Nothing was half-added by the refused attempts.
    let (_, body) = get(&b.state, b.port, "/categories");
    assert!(
        body["categories"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| !r["name"].as_str().unwrap().starts_with("Sneak")),
        "{body}"
    );
}

// ---- 3. remove-with-items 409 named + force uncategorizes (H-6) ----

#[test]
fn category_remove_needs_force_when_items_carry_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("storage");
    std::fs::create_dir_all(&root).unwrap();
    let b = spawn_org(test_settings(&root), None);

    let (c, body) = post_json(&b.state, b.port, "/categories/add", json!({"name": "Work"}));
    assert_eq!(c, 200, "{body}");
    b.state.engine.items.lock().unwrap().push(item(
        "d-w",
        "w.bin",
        "http://x/w.bin",
        Some("Work"),
        &[],
        10,
        State::Done,
    ));

    // Without force: 409 naming the conflict and the count — never silent.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/remove",
        json!({"name": "Work"}),
    );
    assert_eq!(c, 409);
    assert_eq!(body["error"], "category-has-items");
    assert_eq!(body["count"], 1);
    // the label survived the refusal
    let (_, q) = get(&b.state, b.port, "/queue");
    assert_eq!(q["items"][0]["category"], "Work");

    // Unknown category → 404 named.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/remove",
        json!({"name": "Ghost"}),
    );
    assert_eq!(c, 404);
    assert_eq!(body["error"], "category-not-found");

    // Force: items are uncategorized, the category disappears.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/remove",
        json!({"name": "Work", "force": true}),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["uncategorized"], 1);
    let (_, q) = get(&b.state, b.port, "/queue");
    assert!(q["items"][0]["category"].is_null(), "{q}");
    let (_, cats) = get(&b.state, b.port, "/categories");
    assert!(
        cats["categories"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["name"] != "Work"),
        "{cats}"
    );
}

// ---- 4. tags: add/remove counts, dedupe, visible in /queue ----

#[test]
fn tags_add_remove_dedupe_and_queue_visibility() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("storage");
    std::fs::create_dir_all(&root).unwrap();
    let b = spawn_org(test_settings(&root), None);
    b.state.engine.items.lock().unwrap().push(item(
        "d-t",
        "t.bin",
        "http://x/t.bin",
        None,
        &[],
        5,
        State::Done,
    ));

    // alpha added; beta added; ALPHA deduped case-insensitively; blanks skipped.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/tags",
        json!({"id": "d-t", "add": ["alpha", "beta", "ALPHA", "   "]}),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["added"], 2);
    assert_eq!(body["removed"], 0);

    let (_, q) = get(&b.state, b.port, "/queue");
    let row = q["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == "d-t")
        .unwrap();
    let tags = row["tags"].as_array().unwrap();
    assert_eq!(tags.len(), 2, "{row}");
    assert!(
        tags.iter()
            .any(|t| t.as_str().unwrap().to_lowercase() == "alpha")
            && tags
                .iter()
                .any(|t| t.as_str().unwrap().to_lowercase() == "beta"),
        "{row}"
    );

    // Removal is case-insensitive and counted honestly.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/tags",
        json!({"id": "d-t", "remove": ["ALPHA"]}),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["removed"], 1);
    let (_, q) = get(&b.state, b.port, "/queue");
    let row = q["items"].as_array().unwrap().last().unwrap();
    assert_eq!(row["tags"].as_array().unwrap().len(), 1, "{row}");

    // Neither add nor remove → 400 named; unknown id → 404 named.
    let (c, body) = post_json(&b.state, b.port, "/items/tags", json!({"id": "d-t"}));
    assert_eq!(c, 400);
    assert_eq!(body["error"], "missing-tags");
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/tags",
        json!({"id": "d-nope", "add": ["x"]}),
    );
    assert_eq!(c, 404);
    assert_eq!(body["error"], "id not found");

    // Non-string entries (or a non-array value) are refused, never silently
    // dropped — the item's tags are untouched by the refused payloads.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/tags",
        json!({"id": "d-t", "add": ["ok", 5]}),
    );
    assert_eq!(c, 400, "{body}");
    assert_eq!(body["error"], "bad-tags-payload");
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/tags",
        json!({"id": "d-t", "add": "not-an-array", "remove": ["beta"]}),
    );
    assert_eq!(c, 400, "{body}");
    assert_eq!(body["error"], "bad-tags-payload");
    let (_, q) = get(&b.state, b.port, "/queue");
    let row = q["items"].as_array().unwrap().last().unwrap();
    assert_eq!(
        row["tags"].as_array().unwrap().len(),
        1,
        "refused, not applied"
    );

    // Empty add array with a real remove: counts still honest.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/tags",
        json!({"id": "d-t", "add": [], "remove": ["beta"]}),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["added"], 0);
    assert_eq!(body["removed"], 1);
}

// ---- 5. O-8 search over GET /queue params ----

#[test]
fn queue_search_by_q_category_tag_size_and_state() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("storage");
    std::fs::create_dir_all(&root).unwrap();
    let b = spawn_org(test_settings(&root), None);
    {
        let mut items = b.state.engine.items.lock().unwrap();
        items.push(item(
            "d-a",
            "Big Movie.mkv",
            "http://srv/a.mkv",
            Some("Movies"),
            &["film"],
            5_000_000,
            State::Done,
        ));
        items.push(item(
            "d-b",
            "tiny doc.pdf",
            "http://srv/b.pdf",
            Some("Documents"),
            &[],
            1_200,
            State::Paused,
        ));
        items.push(item(
            "d-c",
            "zero.bin",
            "http://srv/c.bin",
            None,
            &[],
            0,
            State::Active,
        ));
    }

    assert_eq!(queue_ids(&b, "/queue?q=movie"), vec!["d-a"]);
    // category and tag filters are case-insensitive label matches
    assert_eq!(queue_ids(&b, "/queue?category=movies"), vec!["d-a"]);
    assert_eq!(queue_ids(&b, "/queue?tag=FILM"), vec!["d-a"]);
    // size range against bytes_total; the 0-total item is excluded by min>0
    assert_eq!(
        queue_ids(&b, "/queue?min_size=1000&max_size=2000"),
        vec!["d-b"]
    );
    assert_eq!(queue_ids(&b, "/queue?min_size=1000"), vec!["d-a", "d-b"]);
    assert_eq!(queue_ids(&b, "/queue?max_size=2000"), vec!["d-b", "d-c"]);
    // min_size=0 explicitly includes the unknown-total item
    let mut all = queue_ids(&b, "/queue?min_size=0");
    all.sort();
    assert_eq!(all, vec!["d-a", "d-b", "d-c"]);
    // state filter + composition (and the param is percent-decoded like q)
    assert_eq!(queue_ids(&b, "/queue?state=paused"), vec!["d-b"]);
    assert_eq!(queue_ids(&b, "/queue?state=%70aused"), vec!["d-b"]);
    assert_eq!(queue_ids(&b, "/queue?q=doc&state=paused"), vec!["d-b"]);
    // q is percent-decoded too (%6D = 'm')
    assert_eq!(queue_ids(&b, "/queue?q=%6Dovie"), vec!["d-a"]);
    // honest empty result for a no-match query
    assert!(queue_ids(&b, "/queue?q=zzznothing").is_empty());
    // malformed numeric params → named 400s
    let (c, body) = get(&b.state, b.port, "/queue?min_size=abc");
    assert_eq!(c, 400);
    assert_eq!(body["error"], "bad-min-size");
    let (c, body) = get(&b.state, b.port, "/queue?max_size=xyz");
    assert_eq!(c, 400);
    assert_eq!(body["error"], "bad-max-size");
}

// ---- 6. H-6 ask/move law: ask first, move only on explicit confirm ----

#[test]
fn category_ask_move_then_confirmed_move_physically_relocates() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("storage");
    std::fs::create_dir_all(&root).unwrap();
    let b = spawn_org(test_settings(&root), None);

    let movies = root.join("movies");
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/add",
        json!({"name": "Movies", "save_path": movies.to_string_lossy(), "auto_tmm": true}),
    );
    assert_eq!(c, 200, "{body}");

    let inbox = root.join("inbox");
    std::fs::create_dir_all(&inbox).unwrap();
    let file = inbox.join("movie.bin");
    std::fs::write(&file, b"movie-bytes-42").unwrap();
    let id = b.state.engine.adopt(file.to_str().unwrap(), None).unwrap();

    // Ask (no move flag): relabeled, file NOT moved, ask_move=true.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": id, "category": "Movies"}),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["ok"], true);
    assert_eq!(body["ask_move"], true);
    assert!(file.exists(), "H-6: no silent move on relabel");

    // Confirm: the file physically lands in the category's save path.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": id, "category": "Movies", "move": true}),
    );
    assert_eq!(c, 200, "{body}");
    let moved_to = Path::new(body["moved_to"].as_str().unwrap());
    assert_eq!(moved_to, movies.join("movie.bin").as_path());
    assert!(!file.exists(), "old location emptied by the real move");
    assert_eq!(
        std::fs::read(moved_to).unwrap(),
        b"movie-bytes-42",
        "bytes identical after the move"
    );
    let (_, q) = get(&b.state, b.port, "/queue");
    let row = q["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .unwrap();
    assert_eq!(row["category"], "Movies");

    // Already in place: ask_move honestly turns false (nothing left to move).
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": id, "category": "Movies", "move": true}),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["ask_move"], false);

    // File vanished between ask and confirm → honest moved:false, no fake path.
    let file2 = inbox.join("gone.bin");
    std::fs::write(&file2, b"x").unwrap();
    let id2 = b.state.engine.adopt(file2.to_str().unwrap(), None).unwrap();
    let (_, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": id2, "category": "Movies"}),
    );
    assert_eq!(body["ask_move"], true, "{body}");
    std::fs::remove_file(&file2).unwrap();
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": id2, "category": "Movies", "move": true}),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["moved"], false);
    assert!(body["moved_to"].is_null(), "no fake destination: {body}");

    // A manual (non-Auto-TMM) category NEVER suggests a move.
    let manual = root.join("manual");
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/add",
        json!({"name": "Manual", "save_path": manual.to_string_lossy()}),
    );
    assert_eq!(c, 200, "{body}");
    let file3 = inbox.join("thing.bin");
    std::fs::write(&file3, b"y").unwrap();
    let id3 = b.state.engine.adopt(file3.to_str().unwrap(), None).unwrap();
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": id3, "category": "Manual", "move": true}),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["ask_move"], false, "auto_tmm off → never asks");
    assert!(file3.exists(), "manual category moved nothing");

    // Unknown category → 400 named; unknown id → 404 named.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": id, "category": "Ghost"}),
    );
    assert_eq!(c, 400);
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("category-not-found"),
        "{body}"
    );
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": "d-99999", "category": null}),
    );
    assert_eq!(c, 404);
    assert_eq!(body["error"], "id not found");
}

// ---- 7. O-3: .a72list export → import roundtrip over the two routes ----

#[test]
fn a72list_roundtrip_over_the_routes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("storage");
    std::fs::create_dir_all(&root).unwrap();
    let b = spawn_org(test_settings(&root), None);

    let f = root.join("a.iso");
    std::fs::write(&f, b"aaa").unwrap();
    let f_s = f.to_string_lossy().into_owned();
    let adopted = b.state.engine.adopt(f.to_str().unwrap(), None).unwrap();
    b.state.engine.items.lock().unwrap().push(item(
        "d-manual",
        "manual.zip",
        "http://x/manual.zip",
        Some("Movies"),
        &["film", "pick"],
        4_000,
        State::Paused,
    ));

    // Export: document rides in the ok-wrapper with version + count.
    let (c, body) = get(&b.state, b.port, "/a72list");
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["ok"], true);
    assert_eq!(body["version"], afraim72_core::listio::A72LIST_VERSION);
    assert_eq!(body["count"], 2);
    let doc_items = body["document"]["items"].as_array().unwrap();
    assert_eq!(doc_items.len(), 2);
    let adopted_rec = doc_items
        .iter()
        .find(|r| r["id"] == adopted.as_str())
        .unwrap();
    assert_eq!(adopted_rec["state"], "done");
    assert_eq!(adopted_rec["dest"], f_s);
    let doc_str = serde_json::to_string(&body["document"]).unwrap();

    // Merge import: same ids → all skipped, nothing duplicated.
    let (c, body) = post_json(&b.state, b.port, "/a72list", json!({"list": doc_str}));
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["imported"], 0);
    assert_eq!(body["skipped"], 2);
    let (_, q) = get(&b.state, b.port, "/queue");
    assert_eq!(q["items"].as_array().unwrap().len(), 2);

    // Replace import: the list is rebuilt from the document, states carried.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/a72list",
        json!({"list": doc_str, "replace": true}),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["imported"], 2);
    assert_eq!(body["skipped"], 0);
    let (_, q) = get(&b.state, b.port, "/queue");
    let rows = q["items"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    let manual = rows.iter().find(|r| r["id"] == "d-manual").unwrap();
    assert_eq!(manual["state"], "paused", "recorded state lands verbatim");
    assert_eq!(manual["category"], "Movies");
    let tags = manual["tags"].as_array().unwrap();
    assert_eq!(tags.len(), 2, "{manual}");
    assert_eq!(tags[0], "film");
}

// ---- 8. import refusals are named: newer version, wrong schema, no list ----

#[test]
fn a72list_import_refusals_are_named() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("storage");
    std::fs::create_dir_all(&root).unwrap();
    let b = spawn_org(test_settings(&root), None);

    let doc = format!(
        r#"{{"schema":"a72list","version":{},"items":[]}}"#,
        afraim72_core::listio::A72LIST_VERSION + 1
    );
    let (c, body) = post_json(&b.state, b.port, "/a72list", json!({"list": doc}));
    assert_eq!(c, 400);
    assert!(
        body["error"].as_str().unwrap().contains("newer version"),
        "{body}"
    );

    let (c, body) = post_json(
        &b.state,
        b.port,
        "/a72list",
        json!({"list": r#"{"schema":"otherlist","version":1,"items":[]}"#}),
    );
    assert_eq!(c, 400);
    assert!(
        body["error"].as_str().unwrap().contains("not an a72list"),
        "{body}"
    );

    let (c, body) = post_json(&b.state, b.port, "/a72list", json!({"replace": true}));
    assert_eq!(c, 400);
    assert_eq!(body["error"], "missing-list");
}

// ---- 9. force-remove validates the REMAINING tree before any mutation ----

#[test]
fn force_remove_validates_remaining_tree_before_any_mutation() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("storage");
    std::fs::create_dir_all(&root).unwrap();
    // Hand-built tree (the settings.json shape): P with child C(parent=P).
    let mut settings = test_settings(&root);
    settings.categories.push(CategoryCfg {
        name: "P".into(),
        parent: None,
        save_path: None,
        auto_tmm: false,
    });
    settings.categories.push(CategoryCfg {
        name: "C".into(),
        parent: Some("P".into()),
        save_path: None,
        auto_tmm: false,
    });
    let b = spawn_org(settings, None);
    b.state.engine.items.lock().unwrap().push(item(
        "d-p",
        "p.bin",
        "http://x/p.bin",
        Some("P"),
        &[],
        1,
        State::Done,
    ));

    // Force-removing P would leave C pointing at a missing parent: the route
    // must refuse with the named tree error — before ANY mutation.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/remove",
        json!({"name": "P", "force": true}),
    );
    assert_eq!(c, 400, "{body}");
    assert!(
        body["error"].as_str().unwrap().contains("missing parent"),
        "{body}"
    );

    // Nothing half-mutated: both rows survive, the child still points at P,
    // and the item's label survived the refusal.
    let (_, cats) = get(&b.state, b.port, "/categories");
    let rows = cats["categories"].as_array().unwrap();
    assert!(rows.iter().any(|r| r["name"] == "P"), "P kept: {cats}");
    let c_row = rows.iter().find(|r| r["name"] == "C").expect("C kept");
    assert_eq!(c_row["parent"], "P", "child reference intact");
    let (_, q) = get(&b.state, b.port, "/queue");
    let row = q["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == "d-p")
        .unwrap();
    assert_eq!(row["category"], "P", "label untouched by the refused force");

    // The tree is not bricked: a normal add still validates and lands.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/add",
        json!({"name": "Fresh"}),
    );
    assert_eq!(c, 200, "{body}");
    let (_, cats) = get(&b.state, b.port, "/categories");
    assert!(
        cats["categories"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["name"] == "Fresh"),
        "{cats}"
    );

    // And the honest order works: remove the child first, then the parent.
    let (c, body) = post_json(&b.state, b.port, "/categories/remove", json!({"name": "C"}));
    assert_eq!(c, 200, "{body}");
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/remove",
        json!({"name": "P", "force": true}),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["uncategorized"], 1);
    let (_, q) = get(&b.state, b.port, "/queue");
    assert!(q["items"][0]["category"].is_null(), "{q}");
}

// ---- 10. move edge: pre-created target refuses, nothing changes ----

#[test]
fn move_to_pre_existing_target_is_refused_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("storage");
    std::fs::create_dir_all(&root).unwrap();
    let b = spawn_org(test_settings(&root), None);
    let movies = root.join("movies");
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/add",
        json!({"name": "Movies", "save_path": movies.to_string_lossy(), "auto_tmm": true}),
    );
    assert_eq!(c, 200, "{body}");

    let inbox = root.join("inbox");
    std::fs::create_dir_all(&inbox).unwrap();
    let file = inbox.join("movie.bin");
    std::fs::write(&file, b"payload-a").unwrap();
    let id = b.state.engine.adopt(file.to_str().unwrap(), None).unwrap();
    // A blocker already sits at the destination.
    std::fs::create_dir_all(&movies).unwrap();
    let blocker = movies.join("movie.bin");
    std::fs::write(&blocker, b"blocker-bytes").unwrap();

    let (_, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": id, "category": "Movies"}),
    );
    assert_eq!(body["ask_move"], true, "{body}");
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": id, "category": "Movies", "move": true}),
    );
    assert_eq!(c, 500, "{body}");
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("move refused — target already exists"),
        "{body}"
    );
    // Source AND blocker untouched; the relabel stands honestly.
    assert!(file.exists(), "source kept");
    assert_eq!(std::fs::read(&file).unwrap(), b"payload-a");
    assert_eq!(std::fs::read(&blocker).unwrap(), b"blocker-bytes");
    let (_, q) = get(&b.state, b.port, "/queue");
    let row = q["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .unwrap();
    assert_eq!(row["category"], "Movies");
}

// ---- 11. move edge: hand-written save_path outside the roots refuses ----

#[test]
fn move_to_save_path_outside_roots_is_refused_named() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("storage");
    std::fs::create_dir_all(&root).unwrap();
    // Hand-written settings (as a hand-edited settings.json could hold):
    // "Wild" carries a save_path OUTSIDE the configured root.
    let outside = dir.path().join("outside");
    let mut settings = test_settings(&root);
    settings.categories.push(CategoryCfg {
        name: "Wild".into(),
        parent: None,
        save_path: Some(outside.to_string_lossy().into_owned()),
        auto_tmm: true,
    });
    let b = spawn_org(settings, None);

    let inbox = root.join("inbox");
    std::fs::create_dir_all(&inbox).unwrap();
    let file = inbox.join("wild.bin");
    std::fs::write(&file, b"stay-put").unwrap();
    let id = b.state.engine.adopt(file.to_str().unwrap(), None).unwrap();

    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": id, "category": "Wild"}),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["ask_move"], true, "{body}");
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": id, "category": "Wild", "move": true}),
    );
    assert_eq!(c, 500, "{body}");
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("escapes the save roots"),
        "{body}"
    );
    // The escape was refused at the root guard: file untouched, label kept.
    assert!(file.exists());
    assert_eq!(std::fs::read(&file).unwrap(), b"stay-put");
    let (_, q) = get(&b.state, b.port, "/queue");
    let row = q["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .unwrap();
    assert_eq!(row["category"], "Wild");
}

// ---- 12. relabel FROM an Auto-TMM category TO null never asks ----

#[test]
fn relabel_from_autotmm_category_to_null_never_asks() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("storage");
    std::fs::create_dir_all(&root).unwrap();
    let b = spawn_org(test_settings(&root), None);
    let movies = root.join("movies");
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/categories/add",
        json!({"name": "Movies", "save_path": movies.to_string_lossy(), "auto_tmm": true}),
    );
    assert_eq!(c, 200, "{body}");

    let inbox = root.join("inbox");
    std::fs::create_dir_all(&inbox).unwrap();
    let file = inbox.join("keep.bin");
    std::fs::write(&file, b"here").unwrap();
    let id = b.state.engine.adopt(file.to_str().unwrap(), None).unwrap();
    let (_, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": id, "category": "Movies"}),
    );
    assert_eq!(body["ask_move"], true, "{body}");

    // Uncategorize: the NEW category is null (Auto-TMM off) — never a move.
    let (c, body) = post_json(
        &b.state,
        b.port,
        "/items/category",
        json!({"id": id, "category": null}),
    );
    assert_eq!(c, 200, "{body}");
    assert_eq!(body["ask_move"], false, "null target → no move suggestion");
    assert!(file.exists(), "file untouched");
    let (_, q) = get(&b.state, b.port, "/queue");
    let row = q["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .unwrap();
    assert!(row["category"].is_null(), "{row}");
}

// ---- 13. store save failure: named 500, NOTHING mutated anywhere (the
// cycle-2 commit law — memory follows disk, never leads it; full proof
// suite: tests/commit_gate.rs) ----

#[test]
fn store_save_failure_is_named_and_memory_stays_honest() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("storage");
    std::fs::create_dir_all(&root).unwrap();
    // A regular FILE where the settings directory would go → save() fails
    // (same blocker pattern as the settings store unit test).
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, b"x").unwrap();
    let store = Store::at(blocker.join("deep/settings.json"));
    let b = spawn_org(test_settings(&root), Some(store));

    let (c, body) = post_json(&b.state, b.port, "/categories/add", json!({"name": "Mem"}));
    assert_eq!(c, 500, "{body}");
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .starts_with("settings-save-failed"),
        "{body}"
    );
    // Commit law (cycle-2, reviewer debt): the refused add is visible NOWHERE
    // — not in the bridge copy, not in the engine snapshot. The old behavior
    // (tree kept in memory after a failed save) was deliberately inverted.
    let (_, cats) = get(&b.state, b.port, "/categories");
    assert!(
        !cats["categories"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["name"] == "Mem"),
        "{cats}"
    );
    assert_eq!(cats["categories"].as_array().unwrap().len(), 5);
}
