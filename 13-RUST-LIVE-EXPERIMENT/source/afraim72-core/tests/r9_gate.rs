//! R9-4 gate — the structured log pipeline (engine side):
//! per-engine monotonic event seq starting at 1, log_since cursor/level/limit
//! semantics (most-recent cap, ascending order), topic + download_id
//! classification on real events, the ring bounded at 2000 with the newest
//! retained, the no-echo law for the bridge token across the whole log
//! surface, and the R8 numbered-name law still intact.

mod common;

use afraim72_core::bridge::{self, BridgeState};
use afraim72_core::engine::{
    numbered_name, AddRefusal, Dir, DuplicatePolicy, Engine, Item, Level, RemoveScope, SearchQuery,
    SortKey, State, Topic,
};
use afraim72_core::httpdl::{
    download_with_report, file_name_from_url, CookieEntry, CookieJar, DownloadOptions,
};
use afraim72_core::settings::{Settings, Store};
use common::TestServer;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{atomic::AtomicBool, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ---- shared helpers (mirroring the other gate suites' harnesses) ----

fn fresh_engine() -> (Arc<Engine>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    (Arc::new(Engine::new(dir.path().join("dl"))), dir)
}

/// A port that refuses connections: a download there fails fast with a REAL
/// error (no server thread, no sleeping in the gate).
fn dead_port() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let p = l.local_addr().unwrap().port();
    drop(l);
    p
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

// ---- 1. seq law ----

#[test]
fn events_have_monotonic_seq() {
    let (engine, _dir) = fresh_engine();
    // Several real operations: a log push, an add (worker fails on a dead
    // port), pause-all, resume-all.
    engine.log("sys", "bootstrap");
    let dead = dead_port();
    let id = engine.add(
        format!("http://127.0.0.1:{dead}/f.bin"),
        Some("f.bin".into()),
        "main".into(),
        DownloadOptions::default(),
    );
    assert!(
        wait_for(10, || engine
            .items
            .lock()
            .unwrap()
            .iter()
            .any(|i| i.id == id && i.state == State::Failed)),
        "the dead-port download really failed"
    );
    engine.pause_all();
    engine.resume_all();
    let seqs: Vec<u64> = engine
        .events
        .lock()
        .unwrap()
        .iter()
        .map(|e| e.seq)
        .collect();
    assert!(seqs.len() >= 5, "several operations logged: {seqs:?}");
    assert_eq!(seqs[0], 1, "the first event of a session is seq 1");
    for w in seqs.windows(2) {
        assert_eq!(w[1], w[0] + 1, "seq strictly +1 per push: {seqs:?}");
    }
}

// ---- 2. log_since cursor law ----

#[test]
fn log_since_returns_only_new() {
    let (engine, _dir) = fresh_engine();
    engine.log("sys", "old-1");
    engine.log("sys", "old-2");
    let cursor = engine.log_since(0, None, 100).last().unwrap().seq;
    assert_eq!(cursor, 2);
    // Three NEW events after the snapshot.
    engine.pause_all();
    engine.log("sys", "new-marker");
    engine.resume_all();
    let fresh = engine.log_since(cursor, None, 100);
    assert_eq!(fresh.len(), 3, "exactly the new events: {fresh:?}");
    assert!(fresh.iter().all(|e| e.seq > cursor), "none of the old ones");
    assert_eq!(fresh[0].seq, cursor + 1, "ascending from cursor+1");
    assert!(fresh.windows(2).all(|w| w[1].seq > w[0].seq), "ascending");
    assert!(
        fresh.iter().all(|e| e.text != "old-1" && e.text != "old-2"),
        "old texts never come back"
    );
    assert!(fresh.iter().any(|e| e.text == "new-marker"));
}

// ---- 3. level filter law (Debug < Info < Warning < Critical) ----

#[test]
fn log_level_filter() {
    let (engine, _dir) = fresh_engine();
    // Info: a real lifecycle push.
    engine.log("sys", "info-marker");
    // Warning: the structured push shape the bridge's auth gate reports
    // token failures with (Warning + Auth) — engine-side contract exercise.
    engine.log_event(
        "err",
        Level::Warning,
        Topic::Auth,
        None,
        "warn-marker: bad-token",
    );
    // Critical: a real download failure (kind "err" → Critical + Engine).
    let dead = dead_port();
    let id = engine.add(
        format!("http://127.0.0.1:{dead}/f.bin"),
        Some("f.bin".into()),
        "main".into(),
        DownloadOptions::default(),
    );
    assert!(wait_for(10, || engine
        .items
        .lock()
        .unwrap()
        .iter()
        .any(|i| i.id == id && i.state == State::Failed)));
    let filtered = engine.log_since(0, Some(Level::Warning), 100);
    assert_eq!(
        filtered.len(),
        2,
        "only Warning+Critical survive: {filtered:?}"
    );
    assert_eq!(filtered[0].level, Level::Warning);
    assert_eq!(filtered[1].level, Level::Critical);
    assert!(filtered.iter().all(|e| e.level >= Level::Warning));
    // The unfiltered view still carries the Info event, and the level order
    // is Debug < Info < Warning < Critical by derivation order.
    let all = engine.log_since(0, None, 100);
    assert!(all
        .iter()
        .any(|e| e.text == "info-marker" && e.level == Level::Info));
    assert!(Level::Debug < Level::Info && Level::Info < Level::Warning);
    assert!(Level::Warning < Level::Critical);
}

// ---- 4. topic + download_id classification ----

#[test]
fn log_topic_and_download_id() {
    let (engine, _dir) = fresh_engine();
    let srv = TestServer::start(vec![7u8; 2048]);
    let id = engine.add(
        srv.url.clone(),
        Some("topic.bin".into()),
        "main".into(),
        DownloadOptions::default(),
    );
    assert!(wait_for(20, || engine
        .items
        .lock()
        .unwrap()
        .iter()
        .any(|i| i.id == id && i.state == State::Done)));
    let evs = engine.log_since(0, None, 100);
    // Download-scoped events carry Topic::Engine + Some(download_id).
    let added = evs
        .iter()
        .find(|e| e.text == format!("added {id}"))
        .expect("the added event exists");
    assert_eq!(added.topic, Topic::Engine);
    assert_eq!(added.level, Level::Info);
    assert_eq!(added.download_id.as_deref(), Some(id.as_str()));
    let done = evs
        .iter()
        .find(|e| e.text.contains("completed"))
        .expect("the completed event exists");
    assert_eq!(done.topic, Topic::Engine);
    assert_eq!(done.download_id.as_deref(), Some(id.as_str()));
    // An auth-failure event (the bridge gate's push shape) is Warning + Auth
    // with NO item context.
    engine.log_event(
        "err",
        Level::Warning,
        Topic::Auth,
        None,
        "auth failed: bad-token",
    );
    let auth = engine
        .log_since(0, None, 100)
        .into_iter()
        .find(|e| e.topic == Topic::Auth)
        .expect("the auth-failure event exists");
    assert_eq!(auth.level, Level::Warning);
    assert_eq!(auth.download_id, None);
}

// ---- 5. ring bounded at 2000, newest retained ----

#[test]
fn events_ring_cap_bounded_2000() {
    let (engine, _dir) = fresh_engine();
    for i in 1..=2100u64 {
        engine.log("sys", &format!("ring filler {i}"));
    }
    {
        let evs = engine.events.lock().unwrap();
        assert!(evs.len() <= 2000, "the ring stays bounded");
        assert_eq!(evs.len(), 2000);
        assert!(evs.iter().any(|e| e.seq == 2100), "the newest is retained");
        assert!(!evs.iter().any(|e| e.seq == 1), "the oldest is evicted");
    }
    // The read surface agrees with the ring: 2000 entries ascending, ending
    // at seq 2100; the most-recent cap keeps the LAST matches.
    let all = engine.log_since(0, None, 5000);
    assert_eq!(all.len(), 2000);
    assert_eq!(all.first().unwrap().seq, 101);
    assert_eq!(all.last().unwrap().seq, 2100);
    let tail = engine.log_since(0, None, 3);
    assert_eq!(
        tail.iter().map(|e| e.seq).collect::<Vec<_>>(),
        vec![2098, 2099, 2100]
    );
}

// ---- 6. no-echo law across the log surface ----

fn sha_hex(s: &str) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(s.as_bytes()))
}

/// Releases the parked bridge port at test end (7272..7290 is a tight budget).
struct StopGuard(Arc<AtomicBool>, u16);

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

#[test]
fn no_secrets_in_events() {
    let (state, port, _dir, _srv) = spawn_bridge();
    let token = state.token.clone();
    // Auth FAILURE: a request signed with a wrong token — the HMAC gate must
    // refuse it, and nothing about the real token may ever surface.
    let hs = signed_headers(&"f".repeat(64), "GET", "/ping", &sha_hex("/ping"));
    let (code, _) = req(port, "GET", "/ping", &hs, b"");
    assert_eq!(code, 401, "the bad-token attempt is really refused");
    // Successful serve: a signed /add — the engine logs the real lifecycle.
    let srv = TestServer::start(vec![3u8; 8192]);
    let body = format!(r#"{{"url":"{}","kind":"link","name":"auth.bin"}}"#, srv.url);
    let hs = signed_headers(&token, "POST", "/add", &sha_hex(&body));
    let (code, b) = req(port, "POST", "/add", &hs, body.as_bytes());
    assert_eq!(code, 200, "{b}");
    assert!(wait_for(20, || state
        .engine
        .items
        .lock()
        .unwrap()
        .iter()
        .any(|i| i.state == State::Done)));
    // log_since over EVERYTHING: no entry may echo the token value.
    let entries = state.engine.log_since(0, None, 100_000);
    assert!(!entries.is_empty(), "the serve really logged events");
    assert!(
        entries.iter().all(|e| !e.text.contains(&token)),
        "the token value must never appear in a log entry"
    );
    // And the raw ring agrees (the same texts, one source of truth).
    let ring = state.engine.events.lock().unwrap();
    assert!(!ring.iter().any(|e| e.text.contains(&token)));
}

// ---- 7. R8 numbered-name law still intact ----

#[test]
fn numbered_name_still_bumps() {
    // Pure helper law: a free name is returned as-is; a taken name bumps
    // past every taken variant ("a.zip" → "a (2).zip" → "a (3).zip").
    let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(numbered_name("a.zip", &names(&["a.zip"])), "a (2).zip");
    assert_eq!(
        numbered_name("a.zip", &names(&["a.zip", "a (2).zip"])),
        "a (3).zip"
    );
    assert_eq!(
        numbered_name("free.zip", &names(&["other.zip"])),
        "free.zip"
    );
    // Engine-level: successive Numbered adds of the same URL keep bumping.
    let (engine, _dir) = fresh_engine();
    let dead = dead_port();
    let url = format!("http://127.0.0.1:{dead}/a.zip");
    let id1 = engine
        .add_checked(
            url.clone(),
            Some("a.zip".into()),
            "main".into(),
            DownloadOptions::default(),
            DuplicatePolicy::Numbered,
        )
        .unwrap();
    let id2 = engine
        .add_checked(
            url.clone(),
            Some("a.zip".into()),
            "main".into(),
            DownloadOptions::default(),
            DuplicatePolicy::Numbered,
        )
        .unwrap();
    let id3 = engine
        .add_checked(
            url,
            Some("a.zip".into()),
            "main".into(),
            DownloadOptions::default(),
            DuplicatePolicy::Numbered,
        )
        .unwrap();
    let name = |i: &str| {
        engine
            .items
            .lock()
            .unwrap()
            .iter()
            .find(|x| x.id == i)
            .unwrap()
            .name
            .clone()
    };
    assert_eq!(name(&id1), "a.zip");
    assert_eq!(name(&id2), "a (2).zip");
    assert_eq!(name(&id3), "a (3).zip");
}

// ============================================================
// R9 cycle-2 gate (R9-C2-B2) — pinning the engine C2 surface:
// R9-6 queue query model (sort/dir/limit/offset/ids + additive wire
// fields), R9-5 revision + snapshot/delta sync, R9-3 disk-full guard,
// R9-9 read-only inspect, R9-1 persistent cookie jar. Each test pins
// one law of the C2 contract against the live engine surface.
// ============================================================

// ---- C2 helpers ----

/// Direct item registration (test rig only). The engine's parallel per-item
/// maps stay empty for such items (rev 0, no probe knowledge) — exactly the
/// documented behavior for items that never passed a real mutation, so the
/// queue reads below exercise the pure query model deterministically.
#[allow(clippy::too_many_arguments)]
fn push_item(
    e: &Engine,
    id: &str,
    url: &str,
    name: &str,
    state: State,
    total: u64,
    done: u64,
    bps: u64,
) {
    e.items.lock().unwrap().push(Item {
        id: id.to_string(),
        url: url.to_string(),
        name: name.to_string(),
        category: None,
        queue: "main".into(),
        state,
        bytes_done: done,
        bytes_total: total,
        bps,
        conns: 0,
        error: None,
        dest: None,
        sha256: None,
        tags: Vec::new(),
        final_url: None,
        source_chain: Vec::new(),
    });
}

/// In-place patch of one directly-pushed item (error text, dest, ...).
fn patch_item(e: &Engine, id: &str, f: impl FnOnce(&mut Item)) {
    let mut items = e.items.lock().unwrap();
    let it = items.iter_mut().find(|i| i.id == id).unwrap();
    f(it);
}

/// The id order the queue read returns for a query.
fn order_of(e: &Engine, q: &SearchQuery) -> Vec<String> {
    e.queue_json_filtered(q)["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap().to_string())
        .collect()
}

fn find_item(e: &Engine, id: &str) -> Item {
    e.items
        .lock()
        .unwrap()
        .iter()
        .find(|i| i.id == id)
        .cloned()
        .expect("item exists")
}

fn wait_state(e: &Arc<Engine>, id: &str, state: State, secs: u64) -> bool {
    wait_for(secs, || {
        e.items
            .lock()
            .unwrap()
            .iter()
            .any(|i| i.id == id && i.state == state)
    })
}

/// A REAL item that has settled: a dead-port add whose probe fails fast and
/// whose failure transition is a revision-stamped mutation — so the R9-5
/// delta surface sees this item honestly (directly-pushed items carry rev 0
/// and are invisible to deltas by contract).
fn add_settled_failed(e: &Arc<Engine>, dead: u16, name: &str) -> String {
    let id = e.add(
        format!("http://127.0.0.1:{dead}/{name}"),
        Some(name.to_string()),
        "main".into(),
        DownloadOptions::default(),
    );
    assert!(
        wait_for(10, || e
            .items
            .lock()
            .unwrap()
            .iter()
            .any(|i| i.id == id && i.state == State::Failed)),
        "the dead-port item settled failed: {name}"
    );
    id
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Minimal raw HTTP file server for the C2 engine tests (inspect probe,
/// cookie-carrying downloads). Hand-rolled over TcpListener — zero extra
/// deps — serving ONE fixed resource `/file.bin` with an honest HEAD answer
/// and a full-body GET answer, capturing every request's Cookie header.
struct RawState {
    body: Vec<u8>,
    content_type: String,
    accept_ranges: bool,
    set_cookie: Option<String>,
    /// (method, Cookie header value) per served request.
    requests: Mutex<Vec<(String, Option<String>)>>,
}

struct RawFileServer {
    url: String,
    st: Arc<RawState>,
    shutdown: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl RawFileServer {
    fn start(
        body: Vec<u8>,
        content_type: &str,
        accept_ranges: bool,
        set_cookie: Option<&str>,
    ) -> RawFileServer {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let st = Arc::new(RawState {
            body,
            content_type: content_type.to_string(),
            accept_ranges,
            set_cookie: set_cookie.map(|s| s.to_string()),
            requests: Mutex::new(Vec::new()),
        });
        let shutdown = Arc::new(AtomicBool::new(false));
        let sd = Arc::clone(&shutdown);
        let st2 = Arc::clone(&st);
        let handle = std::thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            for stream in listener.incoming() {
                if sd.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                match stream {
                    Ok(s) => {
                        let st3 = Arc::clone(&st2);
                        std::thread::spawn(move || raw_handle(s, st3));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        RawFileServer {
            url: format!("http://127.0.0.1:{port}/file.bin"),
            st,
            shutdown,
            handle: Some(handle),
        }
    }

    /// Every Cookie header value the server REALLY received.
    fn cookies_seen(&self) -> Vec<String> {
        self.st
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter_map(|(_, c)| c.clone())
            .collect()
    }
}

impl Drop for RawFileServer {
    fn drop(&mut self) {
        self.shutdown
            .store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn raw_handle(mut s: TcpStream, st: Arc<RawState>) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = [0u8; 8192];
    let mut raw = Vec::new();
    loop {
        match s.read(&mut buf) {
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
    let mut it = req_line.split_whitespace();
    let method = it.next().unwrap_or("GET").to_string();
    let cookie = lines.find_map(|l| {
        let lower = l.to_ascii_lowercase();
        if lower.starts_with("cookie:") {
            Some(l[7..].trim().to_string())
        } else {
            None
        }
    });
    st.requests.lock().unwrap().push((method.clone(), cookie));

    let mut head = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: {}\r\n",
        st.body.len(),
        st.content_type
    );
    if st.accept_ranges {
        head.push_str("Accept-Ranges: bytes\r\n");
    }
    if method != "HEAD" {
        if let Some(sc) = &st.set_cookie {
            head.push_str(&format!("Set-Cookie: {sc}\r\n"));
        }
    }
    head.push_str("ETag: \"raw-1\"\r\nConnection: close\r\n\r\n");
    let _ = s.write_all(head.as_bytes());
    if method != "HEAD" {
        let _ = s.write_all(&st.body);
    }
    let _ = s.flush();
}

// ---- 8. R9-6 queue query model: sort keys ----

/// The shared five-item rig: insertion order i1..i5 with a DISTINCT value per
/// sort key (i1/i5 deliberately tie on progress to pin the stable-sort law).
fn push_sort_rig(e: &Engine) {
    push_item(
        e,
        "t-i1",
        "http://q.test/echo",
        "ECHO.txt",
        State::Failed,
        400,
        100,
        500,
    );
    push_item(
        e,
        "t-i2",
        "http://q.test/alpha",
        "alpha.txt",
        State::Active,
        200,
        100,
        900,
    );
    push_item(
        e,
        "t-i3",
        "http://q.test/charlie",
        "charlie.txt",
        State::Done,
        100,
        100,
        100,
    );
    push_item(
        e,
        "t-i4",
        "http://q.test/bravo",
        "bravo.txt",
        State::Paused,
        0,
        0,
        700,
    );
    push_item(
        e,
        "t-i5",
        "http://q.test/delta",
        "delta.txt",
        State::Queued,
        800,
        200,
        300,
    );
}

#[test]
fn queue_sort_each_key() {
    let (engine, _dir) = fresh_engine();
    push_sort_rig(&engine);
    let asc = |k: SortKey| SearchQuery {
        sort: Some(k),
        dir: Some(Dir::Asc),
        ..Default::default()
    };
    // Name: case-insensitive byte compare ("ECHO.txt" sorts as "echo.txt").
    assert_eq!(
        order_of(&engine, &asc(SortKey::Name)),
        ["t-i2", "t-i4", "t-i3", "t-i5", "t-i1"]
    );
    // State: by WIRE state name (active < done < failed < paused < queued).
    assert_eq!(
        order_of(&engine, &asc(SortKey::State)),
        ["t-i2", "t-i3", "t-i1", "t-i4", "t-i5"]
    );
    // Size: bytes_total.
    assert_eq!(
        order_of(&engine, &asc(SortKey::Size)),
        ["t-i4", "t-i3", "t-i2", "t-i1", "t-i5"]
    );
    // Progress: the real fraction; an unknown total is 0; the 0.25 tie keeps
    // the stable insertion order (t-i1 before t-i5).
    assert_eq!(
        order_of(&engine, &asc(SortKey::Progress)),
        ["t-i4", "t-i1", "t-i5", "t-i2", "t-i3"]
    );
    // Speed: current bps.
    assert_eq!(
        order_of(&engine, &asc(SortKey::Speed)),
        ["t-i3", "t-i5", "t-i1", "t-i4", "t-i2"]
    );
    // Position: the insertion order itself.
    assert_eq!(
        order_of(&engine, &asc(SortKey::Position)),
        ["t-i1", "t-i2", "t-i3", "t-i4", "t-i5"]
    );
}

#[test]
fn queue_sort_dir_desc() {
    let (engine, _dir) = fresh_engine();
    push_sort_rig(&engine);
    let desc = |k: SortKey| SearchQuery {
        sort: Some(k),
        dir: Some(Dir::Desc),
        ..Default::default()
    };
    assert_eq!(
        order_of(&engine, &desc(SortKey::Name)),
        ["t-i1", "t-i5", "t-i3", "t-i4", "t-i2"]
    );
    assert_eq!(
        order_of(&engine, &desc(SortKey::State)),
        ["t-i5", "t-i4", "t-i1", "t-i3", "t-i2"]
    );
    assert_eq!(
        order_of(&engine, &desc(SortKey::Size)),
        ["t-i5", "t-i1", "t-i2", "t-i3", "t-i4"]
    );
    // Desc with a tie STILL keeps the stable INSERTION order (t-i1 was
    // inserted before t-i5, so the 0.25 tie pair stays [t-i1, t-i5]).
    assert_eq!(
        order_of(&engine, &desc(SortKey::Progress)),
        ["t-i3", "t-i2", "t-i1", "t-i5", "t-i4"]
    );
    // The Size DEFAULT direction law: dir omitted → largest first.
    assert_eq!(
        order_of(
            &engine,
            &SearchQuery {
                sort: Some(SortKey::Size),
                ..Default::default()
            }
        ),
        ["t-i5", "t-i1", "t-i2", "t-i3", "t-i4"]
    );
}

// ---- 9. R9-6 pagination + ids precedence ----

#[test]
fn queue_limit_offset_stable_pagination() {
    let (engine, _dir) = fresh_engine();
    for i in 1..=5u64 {
        push_item(
            &engine,
            &format!("p-{i}"),
            &format!("http://q.test/f{i}"),
            &format!("f{i}.bin"),
            State::Queued,
            100 * i,
            0,
            0,
        );
    }
    let q = SearchQuery {
        limit: Some(2),
        offset: Some(2),
        ..Default::default()
    };
    let page = engine.queue_json_filtered(&q);
    let ids: Vec<&str> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["p-3", "p-4"], "offset skips, then limit caps");
    // Deterministic while nothing mutates: a repeat call is byte-identical.
    assert_eq!(page, engine.queue_json_filtered(&q), "stable pagination");
    // An honest empty page: limit=0 caps to nothing.
    let zero = engine.queue_json_filtered(&SearchQuery {
        limit: Some(0),
        ..Default::default()
    });
    assert_eq!(zero["items"].as_array().unwrap().len(), 0);
    // Offset past the end → empty, never a wrap-around.
    let far = engine.queue_json_filtered(&SearchQuery {
        offset: Some(50),
        ..Default::default()
    });
    assert_eq!(far["items"].as_array().unwrap().len(), 0);
}

#[test]
fn queue_ids_precedence_over_filters() {
    let (engine, _dir) = fresh_engine();
    push_sort_rig(&engine);
    // A filter combination that excludes EVERY item in the list.
    let excluding = |ids: Option<Vec<String>>| SearchQuery {
        ids,
        q: Some("zzz-absent-substring".into()),
        state: Some("done".into()),
        min_size: Some(1_000_000),
        ..Default::default()
    };
    assert!(
        order_of(&engine, &excluding(None)).is_empty(),
        "the filters alone really exclude everything"
    );
    // ids WIN and keep the GIVEN order (not the queue order).
    assert_eq!(
        order_of(
            &engine,
            &excluding(Some(vec!["t-i3".into(), "t-i1".into()]))
        ),
        ["t-i3", "t-i1"],
        "ids take precedence over every other filter, order as given"
    );
    assert_eq!(
        order_of(
            &engine,
            &excluding(Some(vec!["t-i5".into(), "t-i2".into()]))
        ),
        ["t-i5", "t-i2"],
        "the caller's order is the law, not the queue's"
    );
    // Unknown ids simply match nothing — never silently reordered.
    assert_eq!(
        order_of(
            &engine,
            &SearchQuery {
                ids: Some(vec!["t-i2".into(), "t-nope".into()]),
                ..Default::default()
            }
        ),
        ["t-i2"]
    );
}

// ---- 10. R9-6 additive wire fields on every item ----

#[test]
fn queue_new_fields_additive() {
    let (engine, _dir) = fresh_engine();
    let srv = RawFileServer::start(vec![0xB7u8; 4096], "application/octet-stream", true, None);
    push_item(
        &engine,
        "n-plain",
        &srv.url,
        "plain.bin",
        State::Queued,
        0,
        0,
        0,
    );
    push_item(
        &engine,
        "n-err",
        "http://elsewhere.test/x.bin",
        "err.bin",
        State::Failed,
        0,
        0,
        0,
    );
    patch_item(&engine, "n-err", |i| i.error = Some("boom".into()));
    push_item(
        &engine,
        "n-done",
        "http://elsewhere.test/y.bin",
        "done.bin",
        State::Done,
        4096,
        4096,
        0,
    );
    patch_item(&engine, "n-done", |i| i.dest = Some("/tmp/keep.bin".into()));

    let arr = engine.queue_json()["items"].as_array().unwrap().clone();
    assert_eq!(arr.len(), 3);
    // The additive fields ride on EVERY item; dest is always present (null
    // until a real destination exists — never invented).
    for it in &arr {
        for key in ["bytes_done", "bytes_total", "url", "dest"] {
            assert!(it.get(key).is_some(), "additive key {key} missing: {it}");
        }
    }
    let get = |id: &str, src: &[serde_json::Value]| {
        src.iter()
            .find(|i| i["id"] == id)
            .cloned()
            .expect("item on the wire")
    };
    let plain = get("n-plain", &arr);
    let errored = get("n-err", &arr);
    let done = get("n-done", &arr);
    assert_eq!(plain["dest"], serde_json::Value::Null);
    assert_eq!(done["dest"], "/tmp/keep.bin");
    assert_eq!(plain["bytes_total"], 0);
    assert_eq!(done["bytes_total"], 4096);
    // Conditional `error`: present ONLY for the errored item.
    assert_eq!(errored["error"], "boom");
    assert!(plain.get("error").is_none());
    assert!(done.get("error").is_none());
    // Conditional `resumable`: omitted without REAL probe knowledge.
    assert!(plain.get("resumable").is_none());
    assert!(errored.get("resumable").is_none());
    assert!(done.get("resumable").is_none());
    // inspect() grants probe knowledge ONLY to items with the probed URL —
    // and the key appears on exactly that item.
    let info = engine.inspect(&srv.url).expect("the probe succeeds");
    assert_eq!(
        info["resumable"], true,
        "the server announced Accept-Ranges"
    );
    let arr2 = engine.queue_json()["items"].as_array().unwrap().clone();
    assert_eq!(get("n-plain", &arr2)["resumable"], true);
    assert!(get("n-err", &arr2).get("resumable").is_none());
    assert!(get("n-done", &arr2).get("resumable").is_none());
}

// ---- 11. R9-5 revision + snapshot/delta sync ----

#[test]
fn sync_full_snapshot_returns_rid() {
    let (engine, _dir) = fresh_engine();
    let dead = dead_port();
    let id = add_settled_failed(&engine, dead, "snap.bin");
    let (rid, snap) = engine.sync_snapshot();
    assert!(rid >= 1, "the revision starts at 1");
    assert_eq!(snap["ok"], true);
    let items = snap["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "the full payload carries every item");
    assert_eq!(items[0]["id"], id.as_str());
    // Same wire shape as the queue read (additive fields included).
    assert!(items[0].get("bytes_done").is_some());
    assert!(items[0].get("url").is_some());
}

#[test]
fn sync_delta_only_changed_items() {
    let (engine, _dir) = fresh_engine();
    let dead = dead_port();
    let a = add_settled_failed(&engine, dead, "a.bin");
    let b = add_settled_failed(&engine, dead, "b.bin");
    let _c = add_settled_failed(&engine, dead, "c.bin");
    let (rid0, _) = engine.sync_snapshot();
    // ONE real mutation: rename exactly one item.
    engine.set_name(&b, "renamed.bin").unwrap();
    let d = engine.sync_delta(rid0);
    assert_eq!(d["full"], false, "a valid cursor gets the delta shape");
    let items = d["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "only the mutated item travels: {d}");
    assert_eq!(items[0]["id"], b.as_str());
    assert_eq!(items[0]["name"], "renamed.bin");
    assert!(d["removed"].as_array().unwrap().is_empty());
    assert!(d["rid"].as_u64().unwrap() > rid0, "the cursor advanced");
    assert!(d.get("server_state").is_some(), "deltas carry server_state");
    let _ = a;
}

#[test]
fn sync_removed_listed_on_delete() {
    let (engine, _dir) = fresh_engine();
    let dead = dead_port();
    let a = add_settled_failed(&engine, dead, "gone.bin");
    let _b = add_settled_failed(&engine, dead, "stays.bin");
    let (rid0, _) = engine.sync_snapshot();
    engine.remove(&a, RemoveScope::ListOnly).unwrap();
    let d = engine.sync_delta(rid0);
    assert_eq!(d["full"], false);
    assert_eq!(
        d["removed"],
        serde_json::json!([a.as_str()]),
        "the deleted id is listed in removed"
    );
    assert!(
        d["items"].as_array().unwrap().is_empty(),
        "no other item mutated"
    );
}

#[test]
fn sync_stale_rid_returns_full() {
    let (engine, _dir) = fresh_engine();
    let dead = dead_port();
    let _a = add_settled_failed(&engine, dead, "s1.bin");
    let _b = add_settled_failed(&engine, dead, "s2.bin");
    let (rid, _) = engine.sync_snapshot();
    // since=0 — the joining-client cursor → the honest FULL fallback.
    let d0 = engine.sync_delta(0);
    assert_eq!(d0["full"], true);
    assert_eq!(d0["items"].as_array().unwrap().len(), 2);
    assert!(d0["removed"].as_array().unwrap().is_empty());
    // A future cursor (an older engine session) is stale too — full fallback,
    // never a negative delta.
    let dfut = engine.sync_delta(rid + 1000);
    assert_eq!(dfut["full"], true, "a future cursor is stale → full");
    assert_eq!(dfut["items"].as_array().unwrap().len(), 2);
    assert!(dfut["removed"].as_array().unwrap().is_empty());
}

#[test]
fn sync_two_clients_interleave_rids() {
    let (engine, _dir) = fresh_engine();
    let dead = dead_port();
    let a = add_settled_failed(&engine, dead, "i-a.bin");
    let b = add_settled_failed(&engine, dead, "i-b.bin");
    let c = add_settled_failed(&engine, dead, "i-c.bin");
    // Client A joins, then a mutation, then client B joins, then more mutations.
    let (rid_a, _) = engine.sync_snapshot();
    engine.set_name(&b, "b-renamed.bin").unwrap();
    let (rid_b, _) = engine.sync_snapshot();
    engine.set_name(&c, "c-renamed.bin").unwrap();
    engine.remove(&a, RemoveScope::ListOnly).unwrap();
    let da = engine.sync_delta(rid_a);
    let db = engine.sync_delta(rid_b);
    let final_rid = engine.sync_snapshot().0;
    // Both clients see the SAME monotonic revision.
    assert!(rid_a < rid_b, "the revision moved between the joins");
    assert_eq!(da["rid"].as_u64().unwrap(), final_rid);
    assert_eq!(db["rid"].as_u64().unwrap(), final_rid);
    // A: everything that changed after ITS cursor.
    let mut ids_a: Vec<&str> = da["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    ids_a.sort();
    assert_eq!(ids_a, [b.as_str(), c.as_str()]);
    assert_eq!(da["removed"], serde_json::json!([a.as_str()]));
    // B: only the change after ITS cursor — and the removal is NEVER missed.
    let ids_b: Vec<&str> = db["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids_b, [c.as_str()]);
    assert_eq!(db["removed"], serde_json::json!([a.as_str()]));
}

#[test]
fn sync_unchanged_state_tiny_response() {
    let (engine, _dir) = fresh_engine();
    let dead = dead_port();
    let _a = add_settled_failed(&engine, dead, "t1.bin");
    let _b = add_settled_failed(&engine, dead, "t2.bin");
    let (rid, _) = engine.sync_snapshot();
    let d = engine.sync_delta(rid);
    assert_eq!(d["full"], false);
    assert!(d["items"].as_array().unwrap().is_empty(), "nothing changed");
    assert!(d["removed"].as_array().unwrap().is_empty());
    assert_eq!(d["rid"].as_u64().unwrap(), rid);
    assert!(d.get("server_state").is_some());
}

// ---- 12. R9-3 disk-full guard ----

/// The disk-full rig: a real server download whose injected provider measures
/// BELOW the low watermark. The httpdl DiskFree seam aborts with DiskFull and
/// the engine maps it to Paused with the honest short error (never Failed).
fn disk_full_parked(body_len: usize) -> (Arc<Engine>, tempfile::TempDir, TestServer, String) {
    let (engine, dir) = fresh_engine();
    let srv = TestServer::start(vec![7u8; body_len]);
    engine.set_disk_provider(Some(Arc::new(|_p: &std::path::Path| Some(1024u64))));
    let id = engine.add(
        srv.url.clone(),
        Some("df.bin".into()),
        "main".into(),
        DownloadOptions::default(),
    );
    assert!(
        wait_for(20, || {
            engine.items.lock().unwrap().iter().any(|i| {
                i.id == id && i.state == State::Paused && i.error.as_deref() == Some("disk-full")
            })
        }),
        "the disk-full abort parked the item paused"
    );
    (engine, dir, srv, id)
}

#[test]
fn disk_full_item_pauses_not_fails() {
    let (engine, _dir, _srv, id) = disk_full_parked(65_536);
    let it = find_item(&engine, &id);
    assert_eq!(
        it.state,
        State::Paused,
        "DiskFull is a PAUSE, never a failure"
    );
    assert_eq!(
        it.error.as_deref(),
        Some("disk-full"),
        "the exact honest short error"
    );
    // A pause is not a failure: the session stats stay clean of it.
    assert_eq!(engine.stats_json()["session"]["failed"], 0);
}

#[test]
fn disk_full_auto_resumes_when_space_recovers() {
    let (engine, _dir, _srv, id) = disk_full_parked(65_536);
    // Space "recovers": far above watermark + FREE_SPACE_RESUME_MARGIN_BYTES.
    engine.set_disk_provider(Some(Arc::new(|_p: &std::path::Path| {
        Some(512u64 * 1024 * 1024)
    })));
    engine.disk_watchdog_tick();
    assert!(
        wait_state(&engine, &id, State::Done, 20),
        "the watchdog auto-resumed the parked item"
    );
    let it = find_item(&engine, &id);
    assert_eq!(it.error, None, "the disk-full reason leaves with the pause");
    assert_eq!(engine.stats_json()["session"]["failed"], 0);
}

#[test]
fn stats_reports_disk_free_line() {
    let (engine, _dir) = fresh_engine();
    // A measuring provider: the stats line carries the REAL number verbatim.
    engine.set_disk_provider(Some(Arc::new(|_p: &std::path::Path| Some(123_456u64))));
    assert_eq!(engine.stats_json()["disk_free_bytes"], 123_456);
    // An unmeasurable provider: the KEY IS ABSENT (contract) — never null,
    // never invented (review D2: null implied knowledge of zero).
    engine.set_disk_provider(None);
    assert!(
        engine.stats_json().get("disk_free_bytes").is_none(),
        "disk_free_bytes must be absent when the provider cannot measure"
    );
}

// ---- 13. R9-1 cookie jar ----

#[test]
fn cookie_jar_expiry_prunes_entries() {
    let (engine, _dir) = fresh_engine();
    let expired = CookieEntry {
        name: "stale".into(),
        value: "v1".into(),
        domain: "example.com".into(),
        path: "/".into(),
        expires_unix: Some(unix_now() - 60),
        frozen: false,
    };
    let live = CookieEntry {
        name: "live".into(),
        value: "v2".into(),
        domain: "example.com".into(),
        path: "/".into(),
        expires_unix: None, // session cookie — never expires
        frozen: false,
    };
    let res = engine.cookies_add(vec![expired, live]);
    assert_eq!(res["ok"], true);
    assert_eq!(res["count"], 2);
    // cookies_list is the engine's prune point: expired entries are REALLY
    // gone, session entries stay.
    let arr = engine.cookies_list()["cookies"].as_array().unwrap().clone();
    assert_eq!(arr.len(), 1, "the expired entry was pruned: {arr:?}");
    assert_eq!(arr[0]["name"], "live");
    assert_eq!(arr[0]["value"], "***");
}

#[test]
fn cookie_jar_subdomain_match() {
    let mut jar = CookieJar::default();
    jar.push_entry(CookieEntry {
        name: "sess".into(),
        value: "v".into(),
        domain: "example.com".into(),
        path: "/".into(),
        expires_unix: None,
        frozen: false,
    });
    assert_eq!(
        jar.match_for("http://cdn.example.com/x").len(),
        1,
        "subdomains match the registrable domain"
    );
    assert_eq!(
        jar.match_for("http://example.com/x").len(),
        1,
        "the exact host matches itself"
    );
    assert_eq!(
        jar.match_for("http://notexample.com/x").len(),
        0,
        "dot-boundary law: look-alike hosts never match"
    );
}

#[test]
fn cookie_jar_persists_via_secretstore() {
    let secret_dir = tempfile::tempdir().unwrap();
    let dl_a = tempfile::tempdir().unwrap();
    let eng_a = Arc::new(Engine::new(dl_a.path().join("dl")));
    eng_a.set_secret_dir(secret_dir.path().to_path_buf());
    eng_a.cookies_add(vec![CookieEntry {
        name: "sid".into(),
        value: "SECRETVALUE123".into(),
        domain: "127.0.0.1".into(),
        path: "/".into(),
        expires_unix: None,
        frozen: false,
    }]);
    drop(eng_a);

    // Engine B on the SAME secret dir, fresh memory: the jar loads lazily on
    // first cookie use and the entry really survived the restart.
    let dl_b = tempfile::tempdir().unwrap();
    let eng_b = Arc::new(Engine::new(dl_b.path().join("dl")));
    eng_b.set_secret_dir(secret_dir.path().to_path_buf());
    let arr = eng_b.cookies_list()["cookies"].as_array().unwrap().clone();
    assert_eq!(arr.len(), 1, "the persisted entry was restored");
    assert_eq!(arr[0]["name"], "sid");
    assert_eq!(arr[0]["value"], "***", "values never leave the engine");

    // The restored value is REALLY usable internally: a download on engine B
    // carries it to the server (the probe carries none — the GET does).
    let srv = RawFileServer::start(vec![0x5Au8; 4096], "application/octet-stream", false, None);
    let id = eng_b.add(
        srv.url.clone(),
        Some("persisted.bin".into()),
        "main".into(),
        DownloadOptions::default(),
    );
    assert!(wait_state(&eng_b, &id, State::Done, 20));
    assert!(
        srv.cookies_seen()
            .iter()
            .any(|c| c.contains("sid=SECRETVALUE123")),
        "the jar value reached the request build: {:?}",
        srv.cookies_seen()
    );
}

#[test]
fn no_cookie_values_in_events() {
    let (engine, _dir) = fresh_engine();
    // A server that Set-Cookie's ANOTHER value mid-download.
    let srv = RawFileServer::start(
        vec![0x11u8; 4096],
        "application/octet-stream",
        false,
        Some("served=SERVEDCOOKIE456; Path=/"),
    );
    engine.cookies_add(vec![CookieEntry {
        name: "preset".into(),
        value: "SECRETVALUE123".into(),
        domain: "127.0.0.1".into(),
        path: "/".into(),
        expires_unix: None,
        frozen: false,
    }]);
    let id = engine.add(
        srv.url.clone(),
        Some("events.bin".into()),
        "main".into(),
        DownloadOptions::default(),
    );
    assert!(
        wait_state(&engine, &id, State::Done, 20),
        "the download ran"
    );
    // The whole log surface: no preset value, no server-set value — the
    // absorbed Set-Cookie never echoes either.
    let entries = engine.log_since(0, None, 10_000);
    assert!(!entries.is_empty(), "the run really logged events");
    for e in &entries {
        assert!(
            !e.text.contains("SECRETVALUE123"),
            "preset value echoed: {}",
            e.text
        );
        assert!(
            !e.text.contains("SERVEDCOOKIE456"),
            "server-set value echoed: {}",
            e.text
        );
    }
    // The raw ring agrees (same texts, one source of truth).
    {
        let ring = engine.events.lock().unwrap();
        for e in ring.iter() {
            assert!(!e.text.contains("SECRETVALUE123"));
            assert!(!e.text.contains("SERVEDCOOKIE456"));
        }
    }
    // The jar absorbed the server-set entry — masked like every other.
    let arr = engine.cookies_list()["cookies"].as_array().unwrap().clone();
    assert_eq!(arr.len(), 2, "preset + absorbed Set-Cookie");
    for c in &arr {
        assert_eq!(c["value"], "***");
    }
}

// ---- 14. R9-9 inspect ----

#[test]
fn inspect_never_writes_files() {
    let (engine, dir) = fresh_engine();
    let dl = dir.path().join("dl");
    std::fs::create_dir_all(&dl).unwrap();
    let srv = RawFileServer::start(vec![0xA5u8; 8192], "application/octet-stream", true, None);
    let (rid_before, _) = engine.sync_snapshot();
    let info = engine
        .inspect(&srv.url)
        .expect("the probe succeeds on the local server");
    assert_eq!(info["ok"], true, "inspect rides the ok-wrapped shape");
    // The honest inspect wire shape.
    for key in [
        "final_url",
        "status",
        "size_bytes",
        "accept_ranges",
        "content_type",
        "suggested_name",
    ] {
        assert!(info.get(key).is_some(), "inspect key {key} missing: {info}");
    }
    // NOTHING was written: the downloads dir stays empty (no staging, no
    // journal, no file).
    let entries: Vec<_> = std::fs::read_dir(&dl).unwrap().flatten().collect();
    assert!(
        entries.is_empty(),
        "inspect must never write files: {:?}",
        entries.iter().map(|e| e.path()).collect::<Vec<_>>()
    );
    // And inspect is a READ: the mutation revision never moved.
    let (rid_after, _) = engine.sync_snapshot();
    assert_eq!(rid_after, rid_before, "inspect never bumps the revision");
}

#[test]
fn inspect_includes_suggested_name_and_free_space() {
    let (engine, dir) = fresh_engine();
    let dl = dir.path().join("dl");
    std::fs::create_dir_all(&dl).unwrap();
    let srv = RawFileServer::start(vec![0xA5u8; 4096], "application/octet-stream", true, None);
    let info = engine.inspect(&srv.url).unwrap();
    assert_eq!(info["ok"], true, "inspect rides the ok-wrapped shape");
    // suggested_name: the SAME naming rule the download path uses.
    assert_eq!(
        info["suggested_name"],
        file_name_from_url(&srv.url).unwrap()
    );
    assert_eq!(info["final_url"], srv.url.as_str());
    assert_eq!(info["status"], 200);
    assert_eq!(info["size_bytes"], 4096);
    assert_eq!(info["accept_ranges"], true);
    assert_eq!(info["content_type"], "application/octet-stream");
    // With the REAL provider on an existing dir the reading is real (Linux).
    #[cfg(target_os = "linux")]
    assert!(
        info["free_space_bytes"].is_u64(),
        "the real provider measures the downloads root: {info}"
    );
    // With no provider at all the key is null — never an invented number.
    engine.set_disk_provider(None);
    let info2 = engine.inspect(&srv.url).unwrap();
    assert_eq!(info2["free_space_bytes"], serde_json::Value::Null);
}

// ---- 15. R9 cycle-3: the download proxy (settings v6 + engine side) ----

/// A full v5 document (the pre-proxy schema) — no `proxy_url` key at all.
const V5_FIXTURE: &str = r#"{"schema_version":5,"downloads_dir":"dl","max_connections":64,"retries_per_file":3,"speed_limit_kbps":null,"clipboard_exts":[],"queues":[],"categories":[],"save_roots":["dl"],"watched_folders":[],"alt_speed_windows":[],"watch_interval_secs":60,"duplicate_policy":"allow","on_complete_command":null,"bridge_token":null,"auto_pair_window_open_until":null,"language":"en"}"#;

#[test]
fn settings_migration_v5_to_v6_adds_proxy_url() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("settings.json");
    std::fs::write(&p, V5_FIXTURE).unwrap();
    let store = Store::at(&p);
    let s = store.load().unwrap();
    assert_eq!(s.schema_version, 6, "v5 lands at the current schema (v6)");
    assert_eq!(
        s.proxy_url, None,
        "the v5→v6 migration injects null — direct connections is the honest default"
    );
    // Round-trip: a set value persists through save/load at v6.
    let mut s2 = s;
    s2.proxy_url = Some("http://127.0.0.1:8080".to_string());
    store.save(&s2).unwrap();
    let s3 = store.load().unwrap();
    assert_eq!(s3, s2, "the proxy URL survives a save/load roundtrip");
    assert_eq!(s3.schema_version, 6, "still v6 after the roundtrip");
}

#[test]
fn settings_proxy_url_validation_named() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("settings.json");
    let store = Store::at(&p);
    // ftp:// is refused BY NAME at load (the same rule the runtime setter
    // applies — a hand-edited file can never land a value a restart would
    // refuse).
    let s = Settings {
        proxy_url: Some("ftp://x".to_string()),
        ..Settings::default()
    };
    store.save(&s).unwrap();
    let err = store.load().unwrap_err();
    assert!(
        err.to_string().contains("bad-proxy-url"),
        "load refusal names the offending key: {err}"
    );
    // The lawful value loads fine and is kept verbatim.
    let ok = Settings {
        proxy_url: Some("http://127.0.0.1:8080".to_string()),
        ..Settings::default()
    };
    let p2 = dir.path().join("ok.json");
    let store2 = Store::at(&p2);
    store2.save(&ok).unwrap();
    let loaded = store2.load().unwrap();
    assert_eq!(
        loaded.proxy_url.as_deref(),
        Some("http://127.0.0.1:8080"),
        "the lawful proxy loads"
    );
    // null stays lawful (direct connections).
    let p3 = dir.path().join("null.json");
    let store3 = Store::at(&p3);
    store3.save(&Settings::default()).unwrap();
    assert_eq!(store3.load().unwrap().proxy_url, None);
}

#[test]
fn settings_v7_refused_named() {
    // The refuse-newer law holds at the NEW ceiling: a v7 document (one past
    // the current schema v6) is refused by name — one-way migrations only.
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("settings.json");
    std::fs::write(&p, r#"{"schema_version":7}"#).unwrap();
    let err = Store::at(&p).load().unwrap_err();
    assert!(
        err.to_string().contains("newer version"),
        "refusal names the newer-version reason: {err}"
    );
}

#[test]
fn engine_proxy_stamp_flows() {
    let (engine, _dir) = fresh_engine();
    let proxy_port = dead_port();
    let proxy = format!("http://127.0.0.1:{proxy_port}");
    // The getter reflects the effective value the stamping site reads.
    engine.set_proxy_url(Some(proxy.clone())).unwrap();
    assert_eq!(engine.proxy_url(), Some(proxy.clone()));

    // End-to-end pin of the stamp: with a proxy configured, every TCP connect
    // targets the PROXY — a dead proxy fails the probe with httpdl's named
    // "proxy-unreachable" classification, a text that only ever appears when
    // a proxy actually rode the DownloadOptions.
    let target_port = dead_port();
    let id = engine.add(
        format!("http://127.0.0.1:{target_port}/f.bin"),
        Some("f.bin".into()),
        "main".into(),
        DownloadOptions::default(),
    );
    assert!(
        wait_state(&engine, &id, State::Failed, 20),
        "settles failed"
    );
    let item = find_item(&engine, &id);
    assert!(
        item.error
            .as_deref()
            .unwrap_or("")
            .contains("proxy-unreachable"),
        "the proxy stamp really rode the DownloadOptions: {:?}",
        item.error
    );

    // The per-add override (add_checked_with_proxy) flows the same way on an
    // engine with NO global proxy.
    let (engine2, _dir2) = fresh_engine();
    assert_eq!(engine2.proxy_url(), None, "no global proxy here");
    let over_proxy = format!("http://127.0.0.1:{}", dead_port());
    let id2 = engine2
        .add_checked_with_proxy(
            format!("http://127.0.0.1:{target_port}/g.bin"),
            Some("g.bin".into()),
            "main".into(),
            DownloadOptions::default(),
            DuplicatePolicy::Allow,
            Vec::new(),
            Vec::new(),
            Some(over_proxy),
        )
        .unwrap();
    assert!(
        wait_state(&engine2, &id2, State::Failed, 20),
        "settles failed"
    );
    let it2 = find_item(&engine2, &id2);
    assert!(
        it2.error
            .as_deref()
            .unwrap_or("")
            .contains("proxy-unreachable"),
        "the per-add override rode the options: {:?}",
        it2.error
    );
    // Control: a plain add on the same engine carries NO proxy — the same
    // dead target fails with the plain transport text, never the proxy one.
    let id3 = engine2.add(
        format!("http://127.0.0.1:{target_port}/h.bin"),
        Some("h.bin".into()),
        "main".into(),
        DownloadOptions::default(),
    );
    assert!(
        wait_state(&engine2, &id3, State::Failed, 20),
        "settles failed"
    );
    let msg = find_item(&engine2, &id3).error.unwrap_or_default();
    assert!(
        !msg.contains("proxy-unreachable"),
        "no global proxy, no override → no proxy route: {msg}"
    );
}

#[test]
fn engine_proxy_commit_law() {
    // Mirror of commit_gate's law at the engine level: set_proxy_url persists
    // through the attached settings store BEFORE the snapshot moves (memory
    // follows disk, never leads it) — a reload from the same settings dir
    // sees the value, and a FAILED persist mutates NOTHING.
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let (engine, _edir) = fresh_engine();
    engine.set_settings_store(Store::at(&settings_path));

    engine
        .set_proxy_url(Some("http://127.0.0.1:8080".to_string()))
        .unwrap();
    assert_eq!(
        engine.proxy_url(),
        Some("http://127.0.0.1:8080".to_string())
    );
    // A reload from the SAME settings dir sees the committed value.
    let reloaded = Store::at(&settings_path).load().unwrap();
    assert_eq!(
        reloaded.proxy_url.as_deref(),
        Some("http://127.0.0.1:8080"),
        "the commit reached disk"
    );
    // Clearing persists too.
    engine.set_proxy_url(None).unwrap();
    assert_eq!(
        Store::at(&settings_path).load().unwrap().proxy_url,
        None,
        "the clear reached disk"
    );

    // The failure arm: an unsaveable store (a regular FILE blocks the path —
    // the same breaker commit_gate uses) → named error, snapshot untouched.
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, b"x").unwrap();
    let (engine2, _edir2) = fresh_engine();
    engine2.set_settings_store(Store::at(blocker.join("deep/settings.json")));
    let err = engine2
        .set_proxy_url(Some("http://127.0.0.1:8080".to_string()))
        .unwrap_err();
    assert!(
        err.contains("settings-save-failed"),
        "persist failure is named: {err}"
    );
    assert_eq!(
        engine2.proxy_url(),
        None,
        "memory follows disk — a failed persist mutates nothing"
    );
    // Validation precedes persistence: a structurally bad value on the
    // BROKEN store refuses with the validation name, not the save one.
    let err2 = engine2
        .set_proxy_url(Some("socks5://x".to_string()))
        .unwrap_err();
    assert!(
        err2.contains("bad-proxy-url"),
        "validation runs before any persist: {err2}"
    );
}

#[test]
fn engine_set_proxy_url_rejects_named() {
    let (engine, _dir) = fresh_engine();
    for bad in ["socks5://x", "ftp://y", "http://", "not a url", ""] {
        let err = engine.set_proxy_url(Some(bad.to_string())).unwrap_err();
        assert!(
            err.contains("bad-proxy-url"),
            "set refusal names the fault: {err}"
        );
        assert_eq!(
            engine.proxy_url(),
            None,
            "a refused value never lands in the snapshot"
        );
    }
    // The lawful value goes through; None always valid — clears.
    engine
        .set_proxy_url(Some("http://127.0.0.1:8080".to_string()))
        .unwrap();
    assert_eq!(
        engine.proxy_url(),
        Some("http://127.0.0.1:8080".to_string())
    );
    engine.set_proxy_url(None).unwrap();
    assert_eq!(engine.proxy_url(), None);
}

#[test]
fn engine_add_proxy_override_rejects_named() {
    // The per-add gate refuses BEFORE the twin scan: a structurally bad proxy
    // never registers a doomed item, and the refusal never echoes the URL.
    let (engine, _dir) = fresh_engine();
    let before = engine.items.lock().unwrap().len();
    let r = engine.add_checked_with_proxy(
        "http://127.0.0.1:1/x.bin".to_string(),
        None,
        "main".into(),
        DownloadOptions::default(),
        DuplicatePolicy::Allow,
        Vec::new(),
        Vec::new(),
        Some("socks5://x".to_string()),
    );
    match r {
        Err(AddRefusal::BadProxy { reason }) => {
            assert!(
                reason.contains("socks"),
                "the reason names the socks fault: {reason}"
            );
            assert!(
                !reason.contains("socks5://x"),
                "no URL echo (no-echo law): {reason}"
            );
        }
        other => panic!("expected a BadProxy refusal, got {other:?}"),
    }
    assert_eq!(
        engine.items.lock().unwrap().len(),
        before,
        "a structurally bad proxy never registers an item"
    );
}

// ---- 17. R9 LIVE-RUN red→green (defects caught on the wire, L51/L52) ----

/// Deterministic range server: ANY path answers 200 (or 206 for a Range) with
/// the exact slice of the fixed pattern `(i*7+3)%256` over `total` bytes — the
/// minimal honest wire shape the segmented downloader needs (mirrors
/// tools/live_servers_r9.py files_handler: hand-rolled, Connection: close).
struct RangeServer {
    port: u16,
    shutdown: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

const RANGE_TOTAL: usize = 65536;

fn range_byte(i: usize) -> u8 {
    ((i * 7 + 3) % 256) as u8
}

impl RangeServer {
    fn start() -> RangeServer {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let shutdown = Arc::new(AtomicBool::new(false));
        let sd = Arc::clone(&shutdown);
        let handle = std::thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            for stream in listener.incoming() {
                if sd.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                match stream {
                    Ok(s) => {
                        std::thread::spawn(move || range_handle(s));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                };
            }
        });
        RangeServer {
            port,
            shutdown,
            handle: Some(handle),
        }
    }
}

impl Drop for RangeServer {
    fn drop(&mut self) {
        self.shutdown
            .store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn range_handle(mut s: TcpStream) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = [0u8; 8192];
    let mut raw = Vec::new();
    loop {
        match s.read(&mut buf) {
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
    let mut it = req_line.split_whitespace();
    let method = it.next().unwrap_or("GET").to_string();
    let mut range: Option<(usize, usize)> = None;
    for l in lines {
        let lower = l.to_ascii_lowercase();
        if let Some(v) = lower.strip_prefix("range:") {
            let spec = v.trim().trim_start_matches("bytes=");
            let mut parts = spec.splitn(2, '-');
            let a = parts.next().unwrap_or("0").trim().parse().unwrap_or(0);
            let b = parts
                .next()
                .unwrap_or("")
                .trim()
                .parse()
                .unwrap_or(RANGE_TOTAL - 1);
            range = Some((a, b.min(RANGE_TOTAL - 1)));
        }
    }
    let mut head = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {RANGE_TOTAL}\r\nAccept-Ranges: bytes\r\nETag: \"range-1\"\r\nConnection: close\r\n\r\n"
    );
    let mut body: Vec<u8> = (0..RANGE_TOTAL).map(range_byte).collect();
    if let Some((a, b)) = range {
        let len = b - a + 1;
        head = format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Length: {len}\r\nContent-Range: bytes {a}-{b}/{}\r\nAccept-Ranges: bytes\r\nETag: \"range-1\"\r\nConnection: close\r\n\r\n",
            RANGE_TOTAL
        );
        body = (a..=b).map(range_byte).collect();
    }
    let _ = s.write_all(head.as_bytes());
    if method != "HEAD" {
        let _ = s.write_all(&body);
    }
}

/// The slow text/html twin of RangeServer (throttled single-write chunks, 206
/// capable) — a REAL mid-flight pause window for the resume red test.
struct SlowHtmlServer {
    port: u16,
    shutdown: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl SlowHtmlServer {
    fn start(total: usize) -> SlowHtmlServer {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let shutdown = Arc::new(AtomicBool::new(false));
        let sd = Arc::clone(&shutdown);
        let handle = std::thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            for stream in listener.incoming() {
                if sd.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                match stream {
                    Ok(s) => {
                        std::thread::spawn(move || slow_html_handle(s, total));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                };
            }
        });
        SlowHtmlServer {
            port,
            shutdown,
            handle: Some(handle),
        }
    }

    fn url(&self) -> String {
        format!("http://127.0.0.1:{}/slow-page.bin", self.port)
    }
}

impl Drop for SlowHtmlServer {
    fn drop(&mut self) {
        self.shutdown
            .store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn slow_html_handle(mut s: TcpStream, total: usize) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(20)));
    let mut buf = [0u8; 8192];
    let mut raw = Vec::new();
    loop {
        match s.read(&mut buf) {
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
    let mut it = req_line.split_whitespace();
    let method = it.next().unwrap_or("GET").to_string();
    let mut range: Option<(usize, usize)> = None;
    for l in lines {
        let lower = l.to_ascii_lowercase();
        if let Some(v) = lower.strip_prefix("range:") {
            let spec = v.trim().trim_start_matches("bytes=");
            let mut parts = spec.splitn(2, '-');
            let a = parts.next().unwrap_or("0").trim().parse().unwrap_or(0);
            let b = parts
                .next()
                .unwrap_or("")
                .trim()
                .parse()
                .unwrap_or(total - 1);
            range = Some((a, b.min(total - 1)));
        }
    }
    let (start, end) = range.unwrap_or((0, total - 1));
    let len = end - start + 1;
    let head = if range.is_some() {
        format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Length: {len}\r\nContent-Range: bytes {start}-{end}/{total}\r\nAccept-Ranges: bytes\r\nETag: \"slow-html-1\"\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n"
        )
    } else {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nAccept-Ranges: bytes\r\nETag: \"slow-html-1\"\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n"
        )
    };
    let _ = s.write_all(head.as_bytes());
    if method != "HEAD" {
        // Throttled: 1 KiB slices, 8 ms apart — a real pause window.
        for i in (start..=end).step_by(1024) {
            let hi = (i + 1023).min(end);
            let chunk: Vec<u8> = (i..=hi).map(|j| (j % 251) as u8).collect();
            if s.write_all(&chunk).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
    }
}

#[test]
fn over_255_byte_url_name_downloads_and_final_name_stays_capped() {
    // RED (live-run L52): a 300-byte URL name produced
    // "fatal: open staging: File name too long (os error 36)" —
    // file_name_from_url capped the FINAL name at 255 bytes but the STAGING
    // pair (".a72part" + ".journal" suffixes) pushed the on-disk name past
    // the filesystem's 255-byte limit before any byte was written.
    let long = format!("{}.bin", "L".repeat(300));
    assert!(long.len() > 255, "the URL name is really over the fs limit");
    let srv = RangeServer::start();
    let url = format!("http://127.0.0.1:{}/{}", srv.port, long);
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let rep = download_with_report(
        &url,
        dir.path(),
        &DownloadOptions::default(),
        &stop,
        &|_| {},
    )
    .expect("the staging suffix must never push a capped name past 255 bytes");
    let final_name = rep.path.file_name().unwrap().to_string_lossy().to_string();
    assert!(
        final_name.len() <= 255,
        "final name ≤255 bytes (got {}): {final_name}",
        final_name.len()
    );
    assert!(
        final_name.ends_with(".bin"),
        "extension preserved: {final_name}"
    );
    let on_disk = std::fs::read(&rep.path).unwrap();
    assert_eq!(on_disk.len(), RANGE_TOTAL);
    assert_eq!(on_disk[0], range_byte(0));
    assert_eq!(on_disk[12345], range_byte(12345));
    let leftovers: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.contains("a72part"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "staging pair cleaned up: {leftovers:?}"
    );
}

#[test]
fn staging_base_name_keeps_the_pair_within_255_bytes() {
    // The staging base must leave room for BOTH suffixes (".a72part" and
    // ".journal") so every on-disk name the tool creates stays ≤255.
    let long = format!("{}.bin", "L".repeat(300));
    let base = afraim72_core::httpdl::staging_base_name(&long);
    assert!(base.ends_with(".bin"), "extension preserved when possible");
    assert!(
        format!("{base}.a72part").len() <= 255,
        "the staged name fits: {}",
        format!("{base}.a72part").len()
    );
    assert!(
        format!("{base}.a72part.journal").len() <= 255,
        "the journal name fits"
    );
    // Extension-less names cap too; short names pass through unchanged.
    let base2 = afraim72_core::httpdl::staging_base_name(&"M".repeat(400));
    assert!(format!("{base2}.a72part.journal").len() <= 255);
    assert_eq!(
        afraim72_core::httpdl::staging_base_name("normal-name.bin"),
        "normal-name.bin",
        "a lawful name is never touched"
    );
}

#[test]
fn bridge_add_allow_html_saves_the_page_and_the_default_still_refuses() {
    // RED (live-run L51): the bridge /add route never parsed "allow_html" —
    // the documented bypass was silently ignored and the guard refused a
    // text/html add EVEN WITH the opt-in. The default refusal (zero bytes on
    // disk) stays the law; the opt-in must really save the page.
    let (state, port, dir, _g) = spawn_bridge();
    let token = state.token.clone();
    let html: Vec<u8> = b"<!doctype html><html><body>r9-live red test page</body></html>".to_vec();
    let srv = RawFileServer::start(html.clone(), "text/html; charset=utf-8", false, None);
    // 1) the DEFAULT still refuses (guard armed) — zero bytes on disk.
    let body = format!(r#"{{"url":"{}"}}"#, srv.url);
    let hs = signed_headers(&token, "POST", "/add", &sha_hex(&body));
    let (code, b) = req(port, "POST", "/add", &hs, body.as_bytes());
    assert_eq!(code, 200, "{b}");
    let id1 = b["id"].as_str().unwrap().to_string();
    assert!(
        wait_for(20, || {
            state
                .engine
                .items
                .lock()
                .unwrap()
                .iter()
                .find(|i| i.id == id1)
                .map(|i| i.state == State::Failed)
                .unwrap_or(false)
        }),
        "the web-page guard refuses a text/html add by default"
    );
    let dl = dir.join("dl");
    // A REFUSAL never creates the downloads dir (zero staging work is the
    // law) — create it for the listing probe.
    std::fs::create_dir_all(&dl).unwrap();
    let entries: Vec<String> = std::fs::read_dir(&dl)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert!(
        entries
            .iter()
            .all(|n| !n.contains("file.bin") && !n.contains("a72part")),
        "ZERO bytes on disk after the refusal: {entries:?}"
    );
    // 2) allow_html:true bypasses the guard — the page IS saved, bytes match.
    let body2 = format!(r#"{{"url":"{}","allow_html":true}}"#, srv.url);
    let hs2 = signed_headers(&token, "POST", "/add", &sha_hex(&body2));
    let (code2, b2) = req(port, "POST", "/add", &hs2, body2.as_bytes());
    assert_eq!(code2, 200, "{b2}");
    let id2 = b2["id"].as_str().unwrap().to_string();
    assert!(
        wait_for(20, || {
            state
                .engine
                .items
                .lock()
                .unwrap()
                .iter()
                .find(|i| i.id == id2)
                .map(|i| i.state == State::Done)
                .unwrap_or(false)
        }),
        "allow_html:true must bypass the guard and complete"
    );
    let saved = dl.join("file.bin");
    let listing: Vec<String> = std::fs::read_dir(&dl)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    let dest = state
        .engine
        .items
        .lock()
        .unwrap()
        .iter()
        .find(|i| i.id == id2)
        .map(|i| i.dest.clone())
        .unwrap_or_default();
    assert!(
        saved.exists(),
        "the page really saved; listing={listing:?} dest={dest:?} engine_dir={:?}",
        state.engine.downloads_dir.lock().unwrap()
    );
    assert_eq!(
        std::fs::read(&saved).unwrap(),
        html,
        "the saved file is the EXACT page bytes"
    );
}

#[test]
fn allow_html_survives_pause_and_resume() {
    // RED (live-run L51 follow-up): spawn_resume_worker rebuilt the options
    // with the DEFAULT guard state — a paused allow_html download re-refused
    // on resume. The opt-in must stick to the item (the same law as the
    // per-item headers/cookies stamping).
    let (engine, dir) = fresh_engine();
    let dl = dir.path().join("dl");
    std::fs::create_dir_all(&dl).unwrap();
    let slow = SlowHtmlServer::start(256 * 1024);
    let id = engine.add(
        slow.url(),
        Some("page.bin".into()),
        "main".into(),
        DownloadOptions {
            allow_html: true,
            ..Default::default()
        },
    );
    std::thread::sleep(Duration::from_millis(300));
    engine.pause_all();
    assert!(
        wait_for(15, || {
            engine
                .items
                .lock()
                .unwrap()
                .iter()
                .find(|i| i.id == id)
                .map(|i| i.state == State::Paused)
                .unwrap_or(false)
        }),
        "the item really paused mid-flight"
    );
    engine.resume_all();
    assert!(
        wait_state(&engine, &id, State::Done, 45),
        "the resumed download must bypass the guard (same decision as the first run)"
    );
    let it = engine
        .items
        .lock()
        .unwrap()
        .iter()
        .find(|i| i.id == id)
        .cloned()
        .unwrap();
    assert_eq!(it.state, State::Done);
    // The on-disk name follows the URL (the same naming rule as any download;
    // the item name override does not rename the file).
    let p = std::path::PathBuf::from(it.dest.clone().unwrap());
    assert_eq!(
        std::fs::metadata(&p).unwrap().len(),
        256 * 1024,
        "the resumed download really wrote every byte of the page"
    );
}
