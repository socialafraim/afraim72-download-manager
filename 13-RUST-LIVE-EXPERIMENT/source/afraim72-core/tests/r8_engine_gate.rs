//! r8_engine_gate — R8-5/6/7/8 engine gates on the REAL Engine surface:
//! settings v5 migration (a v4 file opens at the CURRENT schema with
//! defaults — the current schema moved to v6 in R9 cycle-3), the
//! duplicate-URL policy (Ask/Numbered/Resume/Allow against the real list,
//! plus the wire shape of AddRefusal), display rename laws, session stats
//! counted from REAL local downloads (one live done + one closed-port
//! failed — no invented numbers), the shell-less post-completion hook (a
//! real executable script writing a file), and the live URL-change mailbox
//! law. No external network: tests/common TestServer + closed ports only.

mod common;

use afraim72_core::engine::{numbered_name, AddRefusal, DuplicatePolicy, Engine, State};
use afraim72_core::httpdl::DownloadOptions;
use afraim72_core::settings::{validate_duplicate_policy, Store};
use common::{Mode, TestServer};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::time::{Duration, Instant};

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

fn opts() -> DownloadOptions {
    DownloadOptions {
        connections: 8,
        ..Default::default()
    }
}

/// A port that is (practically) guaranteed to be closed: bind, read the port,
/// drop — nothing listens there when the client dials it. Transport failure
/// is INSTANT at the probe (no retry ladder for refused connections), so a
/// doomed add lands in Failed fast without any sleep tricks.
fn closed_port_url() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    drop(l);
    format!("http://127.0.0.1:{port}/file.bin")
}

fn state_of(engine: &Engine, id: &str) -> State {
    engine
        .items
        .lock()
        .unwrap()
        .iter()
        .find(|i| i.id == id)
        .map(|i| i.state)
        .expect("id in list")
}

fn name_of(engine: &Engine, id: &str) -> String {
    engine
        .items
        .lock()
        .unwrap()
        .iter()
        .find(|i| i.id == id)
        .map(|i| i.name.clone())
        .expect("id in list")
}

fn log_has(engine: &Engine, needle: &str) -> bool {
    engine
        .events
        .lock()
        .unwrap()
        .iter()
        .any(|e| e.text.contains(needle))
}

// ---- settings v4 → v5 (R8-5 migration) ----

#[test]
fn settings_v4_file_opens_at_current_schema_with_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("settings.json");
    // A real v4 document (schema v4 keys, watched folder + window) — the new
    // v5 keys do not exist in it.
    std::fs::write(
        &p,
        r#"{"schema_version":4,"downloads_dir":"dl","max_connections":64,"retries_per_file":3,"speed_limit_kbps":null,"clipboard_exts":[],"queues":[],"categories":[],"save_roots":["dl"],"watched_folders":[{"path":"/data/drops","exts":[".a72list"]}],"alt_speed_windows":[],"watch_interval_secs":30,"bridge_token":null,"auto_pair_window_open_until":null,"language":"en"}"#,
    )
    .unwrap();
    let s = Store::at(&p).load().unwrap();
    // R9 cycle-3 bumped the current schema to v6 (the optional proxy_url); a
    // v4 file still opens at the CURRENT schema with every later default.
    assert_eq!(s.schema_version, 6, "a v4 file opens at the current schema");
    assert_eq!(
        s.duplicate_policy, "allow",
        "v4→v5 default: allow (no new gate)"
    );
    assert_eq!(s.on_complete_command, None, "v4→v5 default: hook silent");
    assert_eq!(
        s.watched_folders[0].path, "/data/drops",
        "v4 values kept verbatim"
    );
    assert_eq!(s.watch_interval_secs, 30, "v4 values kept verbatim");
}

#[test]
fn unknown_duplicate_policy_is_refused_by_name() {
    // The four lawful values pass validation and parse round-trip.
    for lawful in ["ask", "numbered", "resume", "allow"] {
        assert!(
            validate_duplicate_policy(lawful).is_ok(),
            "{lawful} is lawful"
        );
        assert!(DuplicatePolicy::parse(lawful).is_some(), "{lawful} parses");
    }
    // An unknown value is a NAMED refusal at validation…
    let err = validate_duplicate_policy("yolo").unwrap_err();
    assert!(
        err.contains("duplicate_policy") && err.contains("yolo"),
        "{err}"
    );
    // …and at load time (a hand-edited v5 file never silently coerces).
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("settings.json");
    std::fs::write(
        &p,
        r#"{"schema_version":5,"downloads_dir":"dl","max_connections":64,"retries_per_file":3,"speed_limit_kbps":null,"clipboard_exts":[],"queues":[],"categories":[],"save_roots":["dl"],"watched_folders":[],"alt_speed_windows":[],"watch_interval_secs":60,"duplicate_policy":"yolo","on_complete_command":null,"bridge_token":null,"auto_pair_window_open_until":null,"language":"en"}"#,
    )
    .unwrap();
    let err = Store::at(&p).load().unwrap_err();
    assert!(
        err.to_string().contains("duplicate_policy"),
        "load refusal names the offending key: {err}"
    );
    assert_eq!(
        DuplicatePolicy::parse("yolo"),
        None,
        "engine parse refuses too"
    );
}

// ---- duplicate policy on the real list (R8-5) ----

#[test]
fn numbered_name_bumps_before_the_extension() {
    let taken = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(numbered_name("a.zip", &taken(&["a.zip"])), "a (2).zip");
    assert_eq!(
        numbered_name("a.zip", &taken(&["a.zip", "a (2).zip"])),
        "a (3).zip"
    );
    assert_eq!(
        numbered_name("noext", &taken(&["noext", "noext (2)"])),
        "noext (3)"
    );
    assert_eq!(numbered_name("free.bin", &taken(&["a.zip"])), "free.bin");
}

#[test]
fn add_checked_ask_refuses_a_duplicate_url_with_the_existing_id() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let url = closed_port_url(); // instant transport failure — no ladder
    let first = engine.add(url.clone(), Some("x.bin".into()), "main".into(), opts());
    let before = engine.items.lock().unwrap().len();
    match engine.add_checked(
        url.clone(),
        None,
        "main".into(),
        opts(),
        DuplicatePolicy::Ask,
    ) {
        Err(AddRefusal::Duplicate {
            existing_id,
            policy,
        }) => {
            assert_eq!(existing_id, first, "refusal names the EXISTING id");
            assert_eq!(policy, DuplicatePolicy::Ask);
        }
        other => panic!("expected a Duplicate refusal, got {other:?}"),
    }
    assert_eq!(
        engine.items.lock().unwrap().len(),
        before,
        "Ask adds nothing"
    );
    // Wire shape law: {"code":"duplicate","existing_id":..,"policy":..}.
    let j = serde_json::to_value(AddRefusal::Duplicate {
        existing_id: first.clone(),
        policy: DuplicatePolicy::Ask,
    })
    .unwrap();
    assert_eq!(j["code"], "duplicate");
    assert_eq!(j["existing_id"], first.as_str());
    assert_eq!(j["policy"], "ask");
}

#[test]
fn add_checked_allow_adds_a_second_item_like_the_legacy_add() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let url = closed_port_url();
    let first = engine.add(url.clone(), Some("x.bin".into()), "main".into(), opts());
    let second = engine
        .add_checked(
            url.clone(),
            None,
            "main".into(),
            opts(),
            DuplicatePolicy::Allow,
        )
        .expect("Allow never refuses");
    assert_ne!(first, second);
    assert_eq!(engine.items.lock().unwrap().len(), 2, "Allow adds a twin");
    assert_eq!(
        name_of(&engine, &second),
        "file.bin",
        "no renaming under Allow"
    );
}

#[test]
fn add_checked_numbered_adds_with_bumped_display_names() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let url = closed_port_url();
    let _first = engine.add(url.clone(), Some("a.zip".into()), "main".into(), opts());
    let second = engine
        .add_checked(
            url.clone(),
            None,
            "main".into(),
            opts(),
            DuplicatePolicy::Numbered,
        )
        .expect("Numbered always adds");
    assert_eq!(name_of(&engine, &second), "a (2).zip");
    let third = engine
        .add_checked(url, None, "main".into(), opts(), DuplicatePolicy::Numbered)
        .expect("Numbered always adds");
    assert_eq!(name_of(&engine, &third), "a (3).zip");
    assert_eq!(engine.items.lock().unwrap().len(), 3);
}

#[test]
fn add_checked_resume_reuses_a_done_twin_and_refuses_a_paused_one() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    // A REAL Done twin: one small live download.
    let srv = TestServer::start(vec![7u8; 4096]);
    let done_id = engine.add(
        srv.url.clone(),
        Some("done.bin".into()),
        "main".into(),
        opts(),
    );
    assert!(
        wait_for(15, || state_of(&engine, &done_id) == State::Done),
        "live download reaches Done"
    );
    let before = engine.items.lock().unwrap().len();
    let reused = engine
        .add_checked(
            srv.url.clone(),
            None,
            "main".into(),
            opts(),
            DuplicatePolicy::Resume,
        )
        .expect("a Done twin is reused");
    assert_eq!(reused, done_id, "Resume returns the existing id");
    assert_eq!(
        engine.items.lock().unwrap().len(),
        before,
        "Resume adds nothing for a Done twin"
    );
    assert!(
        log_has(&engine, &format!("duplicate-resume: reusing {done_id}")),
        "the reuse is a REAL log line"
    );

    // A mid-flight twin paused through the REAL pause path refuses like Ask.
    // 12MB @ ~5MB/s (8 conns) ≈ 2.3s of transfer — the pause always lands
    // mid-flight (progress is polled within ~50ms).
    let slow = TestServer::start(vec![9u8; 12_000_000]);
    slow.set_mode(Mode::SlowBytes(16_384, 25_000));
    let paused_id = engine.add(
        slow.url.clone(),
        Some("big.bin".into()),
        "main".into(),
        opts(),
    );
    assert!(
        wait_for(20, || {
            engine
                .items
                .lock()
                .unwrap()
                .iter()
                .any(|i| i.id == paused_id && i.bytes_done > 0)
        }),
        "mid-flight progress is real"
    );
    engine.pause_all();
    assert!(
        wait_for(20, || state_of(&engine, &paused_id) == State::Paused),
        "a real pause lands Paused"
    );
    match engine.add_checked(
        slow.url.clone(),
        None,
        "main".into(),
        opts(),
        DuplicatePolicy::Resume,
    ) {
        Err(AddRefusal::Duplicate { existing_id, .. }) => assert_eq!(existing_id, paused_id),
        other => panic!("expected a Duplicate refusal for the paused twin, got {other:?}"),
    }
    assert_eq!(
        engine.items.lock().unwrap().len(),
        before + 1,
        "refusal adds nothing"
    );
}

// ---- display rename (R8-6) ----

#[test]
fn set_name_renames_display_only_and_refuses_bad_names() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("movie.bin");
    std::fs::write(&f, b"abc").unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let id = engine
        .adopt(f.to_str().unwrap(), None)
        .expect("adopt registers the file");
    // Success: the display name changes, the dest pointer does not.
    engine.set_name(&id, "renamed.bin").expect("legal rename");
    assert_eq!(name_of(&engine, &id), "renamed.bin");
    let dest = engine
        .items
        .lock()
        .unwrap()
        .iter()
        .find(|i| i.id == id)
        .map(|i| i.dest.clone())
        .unwrap();
    assert_eq!(
        dest.as_deref(),
        Some(f.to_str().unwrap()),
        "display name only — dest/files untouched"
    );
    // Empty / whitespace-only refused by name.
    for bad in ["", "   "] {
        let err = engine.set_name(&id, bad).unwrap_err();
        assert!(err.contains("empty"), "refusal names emptiness: {err}");
    }
    // Exactly 200 chars OK, 201 refused by name (chars, not bytes).
    let ok200 = "x".repeat(200);
    engine.set_name(&id, &ok200).expect("200 chars are legal");
    let bad201 = "y".repeat(201);
    let err = engine.set_name(&id, &bad201).unwrap_err();
    assert!(err.contains("200"), "refusal names the limit: {err}");
    // 150 multibyte chars = 300 bytes — chars law, legal.
    let multibyte = "é".repeat(150);
    engine.set_name(&id, &multibyte).expect("chars, not bytes");
    // Unknown id refused with the file's named error.
    assert_eq!(
        engine.set_name("d-99999", "z").unwrap_err(),
        "id not found".to_string()
    );
}

// ---- session + list stats (R8-4), counted from REAL local downloads ----

#[test]
fn stats_json_counts_one_real_done_and_one_real_failed() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    let s0 = engine.stats_json();
    assert_eq!(s0["session"]["completed"], 0u64);
    assert_eq!(s0["session"]["failed"], 0u64);
    assert_eq!(s0["session"]["bytes"], 0u64);
    assert!(s0["session"]["started_unix"].as_u64().unwrap() > 0);
    assert_eq!(s0["list"]["total"], 0u64);

    // One REAL Done: a small live download.
    let body = vec![5u8; 4096];
    let srv = TestServer::start(body);
    let done_id = engine.add(
        srv.url.clone(),
        Some("ok.bin".into()),
        "main".into(),
        opts(),
    );
    assert!(wait_for(15, || state_of(&engine, &done_id) == State::Done));
    // One REAL Failed: a closed port (instant transport refusal).
    let failed_id = engine.add(
        closed_port_url(),
        Some("no.bin".into()),
        "main".into(),
        opts(),
    );
    assert!(wait_for(15, || state_of(&engine, &failed_id) == State::Failed));

    let s = engine.stats_json();
    assert_eq!(s["session"]["completed"], 1u64, "exactly one real Done");
    assert_eq!(s["session"]["failed"], 1u64, "exactly one real Failed");
    assert_eq!(
        s["session"]["bytes"], 4096u64,
        "bytes from the real transfer"
    );
    assert_eq!(s["list"]["total"], 2u64);
    let by = &s["list"]["by_state"];
    assert_eq!(by["done"], 1u64);
    assert_eq!(by["failed"], 1u64);
    assert_eq!(by["active"], 0u64);
    assert_eq!(by["paused"], 0u64);
    assert_eq!(by["queued"], 0u64);
    assert_eq!(by["missing"], 0u64);
    assert_eq!(s["list"]["bytes_total_sum"], 4096u64);
    assert_eq!(s["list"]["bytes_done_sum"], 4096u64);
}

// ---- post-completion hook (R8-7): a REAL executable, NO shell ----

#[test]
fn post_completion_hook_runs_a_real_script_and_logs_spawn_failures() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("hook-out.txt");
    let script = dir.path().join("hook.sh");
    // The hook writes its FIRST ARGUMENT (the substituted {path}) to a fixed
    // file — a real executable script, invoked by absolute path, no shell.
    std::fs::write(
        &script,
        format!("#!/bin/sh\nprintf '%s' \"$1\" > {}\n", out.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    engine.set_on_complete_command(Some(format!("{} {{path}}", script.display())));
    let srv = TestServer::start(vec![1u8; 2048]);
    let id = engine.add(
        srv.url.clone(),
        Some("hook.bin".into()),
        "main".into(),
        opts(),
    );
    assert!(wait_for(15, || state_of(&engine, &id) == State::Done));
    let dest = engine
        .items
        .lock()
        .unwrap()
        .iter()
        .find(|i| i.id == id)
        .map(|i| i.dest.clone().expect("done item has a dest"))
        .unwrap();
    assert!(
        wait_for(10, || out.exists()),
        "the hook really ran after Done"
    );
    assert_eq!(
        std::fs::read_to_string(&out).unwrap(),
        dest,
        "the substituted path placeholder was the item's real dest at fire time"
    );
    assert!(log_has(&engine, "on-complete"), "the hook result is logged");

    // A spawn failure is a NAMED LOG ERROR and never touches item state:
    // the next real download still lands Done.
    engine.set_on_complete_command(Some("/definitely/not/a/real/binary {name}".into()));
    let id2 = engine.add(
        srv.url.clone(),
        Some("hook2.bin".into()),
        "main".into(),
        opts(),
    );
    assert!(wait_for(15, || state_of(&engine, &id2) == State::Done));
    assert!(
        wait_for(10, || log_has(&engine, "spawn failed")),
        "spawn failure named in the log"
    );
    assert_eq!(
        state_of(&engine, &id2),
        State::Done,
        "hook failure never touches state"
    );
    // A None command is total silence (no crash, no log noise):
    engine.set_on_complete_command(None);
    assert!(!log_has(&engine, "on-complete: empty"), "None stays silent");
}

// ---- live URL change (R8-8) ----

#[test]
fn request_url_change_laws_named_refusals_mailbox_and_inplace() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Engine::new(dir.path().join("dl")));
    // Unknown id refused by name.
    let err = engine
        .request_url_change("d-nope", "http://127.0.0.1:9/x.bin")
        .unwrap_err();
    assert!(err.contains("not found"), "named id refusal: {err}");
    // A real Done item (adopt — no worker at all) for the scheme law.
    let f = dir.path().join("f.bin");
    std::fs::write(&f, b"abc").unwrap();
    let done_id = engine.adopt(f.to_str().unwrap(), None).unwrap();
    let err = engine
        .request_url_change(&done_id, "ftp://127.0.0.1:9/y.bin")
        .unwrap_err();
    assert!(err.contains("http"), "named scheme refusal: {err}");

    // PAUSED item (real pause path) → the url is rewritten IN PLACE.
    // 12MB @ ~5MB/s (8 conns) — the pause lands mid-flight, never at Done.
    let slow = TestServer::start(vec![9u8; 12_000_000]);
    slow.set_mode(Mode::SlowBytes(16_384, 25_000));
    let paused_id = engine.add(
        slow.url.clone(),
        Some("big.bin".into()),
        "main".into(),
        opts(),
    );
    assert!(wait_for(20, || {
        engine
            .items
            .lock()
            .unwrap()
            .iter()
            .any(|i| i.id == paused_id && i.bytes_done > 0)
    }));
    engine.pause_all();
    assert!(wait_for(20, || state_of(&engine, &paused_id) == State::Paused));
    engine
        .request_url_change(&paused_id, "http://127.0.0.1:9/other.bin")
        .expect("a paused item accepts a url change");
    let url_now = engine
        .items
        .lock()
        .unwrap()
        .iter()
        .find(|i| i.id == paused_id)
        .map(|i| i.url.clone())
        .unwrap();
    assert_eq!(url_now, "http://127.0.0.1:9/other.bin", "in-place rewrite");

    // ACTIVE item → parked in the LIVE mailbox, item url untouched.
    let live = TestServer::start(vec![7u8; 12_000_000]);
    live.set_mode(Mode::SlowBytes(16_384, 25_000));
    let active_id = engine.add(
        live.url.clone(),
        Some("live.bin".into()),
        "main".into(),
        opts(),
    );
    let ch_before = engine.url_update_channel(&active_id);
    assert!(
        ch_before.lock().unwrap().is_none(),
        "a fresh mailbox starts empty"
    );
    engine
        .request_url_change(&active_id, "http://127.0.0.1:9/replaced.bin")
        .expect("an active item parks the url");
    let url_now = engine
        .items
        .lock()
        .unwrap()
        .iter()
        .find(|i| i.id == active_id)
        .map(|i| i.url.clone())
        .unwrap();
    assert_eq!(url_now, live.url, "the active item keeps fetching old url");
    let ch = engine.url_update_channel(&active_id);
    assert!(
        Arc::ptr_eq(&ch, &ch_before),
        "url_update_channel returns the SAME Arc every call"
    );
    assert_eq!(
        *ch.lock().unwrap(),
        Some("http://127.0.0.1:9/replaced.bin".to_string()),
        "the parked url sits in the worker's mailbox"
    );
    engine.pause_all(); // no dangling live workers past the test
}
