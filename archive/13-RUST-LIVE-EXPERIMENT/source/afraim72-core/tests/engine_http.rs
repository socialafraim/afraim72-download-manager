//! engine_gate tests — red/green pairs for the HTTP core contract
//! (01-MASTER §2 + STAGE 10 items 1/2). Each test names the contract it guards.

mod common;
use common::{Mode, TestServer};
use std::sync::atomic::AtomicBool;

use afraim72_core::httpdl::{DlError, DownloadOptions, Downloader, OnChanged};

fn opts() -> DownloadOptions {
    DownloadOptions {
        connections: 8,
        retries: 2,
        ..Default::default()
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(bytes);
    hex::encode(h.finalize())
}

#[test]
fn probe_reads_size_ranges_and_etag() {
    let body = vec![7u8; 1_000_000];
    let srv = TestServer::start(body);
    let info = Downloader::probe(&srv.url, 1).unwrap();
    assert_eq!(info.size, Some(1_000_000), "size from HEAD");
    assert!(info.accept_ranges, "server announces ranges");
    assert!(info.etag.is_some());
    assert!(info.resumable);
}

#[test]
fn head_blocked_falls_back_to_get_range_named() {
    let body = vec![1u8; 512_000];
    let srv = TestServer::start(body);
    srv.set_mode(Mode::NeverHead);
    let info = Downloader::probe(&srv.url, 1).unwrap();
    assert!(info.accept_ranges, "Content-Range total from GET 0-0 probe");
    assert_eq!(info.size, Some(512_000));
    assert_eq!(info.status, 405, "the HEAD verdict is remembered honestly");
}

#[test]
fn download_completes_with_correct_sha256_across_8_connections() {
    let body: Vec<u8> = (0..1_000_000u32).map(|i| (i % 251) as u8).collect();
    let srv = TestServer::start(body.clone());
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        connections: 8,
        expected_sha256: Some(sha256_hex(&body)),
        ..opts()
    };
    let (path, sha, bytes) =
        Downloader::download(&srv.url, dir.path(), &o, &stop, &|_| {}).unwrap();
    assert_eq!(bytes, body.len() as u64);
    assert_eq!(sha, sha256_hex(&body));
    let on_disk = std::fs::read(&path).unwrap();
    assert_eq!(on_disk, body, "assembled bytes identical to source");
}

#[test]
fn resume_after_interrupt_keeps_bytes_and_never_restarts_from_zero() {
    let body: Vec<u8> = (0..2_000_000u32).map(|i| (i % 253) as u8).collect();
    let srv = TestServer::start(body.clone());
    let dir = tempfile::tempdir().unwrap();
    // 1) interrupt: the two middle segments can never complete (deterministic
    //    dead range) while the healthy six keep going — the file-level budget
    //    then aborts with a persisted journal.
    srv.set_mode(Mode::KillRange(1_000_000, 1_500_000));
    let stop = AtomicBool::new(false);
    let r = Downloader::download(&srv.url, dir.path(), &opts(), &stop, &|_| {});
    assert!(r.is_err(), "interrupted download must surface an error");
    // staging part + journal must exist
    let entries: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().collect();
    let part = entries
        .iter()
        .find(|e| e.path().extension().is_some_and(|x| x == "a72part"));
    assert!(part.is_some(), "staging part persists for resume");
    let journal = entries
        .iter()
        .find(|e| e.path().to_string_lossy().contains(".a72part.journal"))
        .expect("journal persisted");
    let j: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(journal.path()).unwrap()).unwrap();
    let done_so_far: u64 = j["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["pos"].as_u64().unwrap_or(0) - s["start"].as_u64().unwrap_or(0))
        .sum();
    assert!(
        done_so_far > 0 && done_so_far < body.len() as u64,
        "mid-progress journal: {done_so_far}"
    );

    // 2) resume: server healthy again — same entry point completes without a
    //    full restart (written watermark starts above 0).
    srv.set_mode(Mode::Normal);
    srv.keep_same_etag(body.clone());
    let before_if_range = srv.if_range_hits();
    let _ = &srv;
    use std::sync::atomic::AtomicU64;
    let first_progress = AtomicU64::new(0);
    let (path, sha, bytes) = Downloader::download(&srv.url, dir.path(), &opts(), &stop, &|p| {
        if p.downloaded > 0 {
            let _ = first_progress.compare_exchange(
                0,
                p.downloaded,
                std::sync::atomic::Ordering::SeqCst,
                std::sync::atomic::Ordering::SeqCst,
            );
        }
    })
    .unwrap();
    assert_eq!(bytes, body.len() as u64);
    assert_eq!(sha, sha256_hex(&body));
    let first = first_progress.load(std::sync::atomic::Ordering::SeqCst);
    assert!(
        first > done_so_far / 2,
        "resume starts from the watermark, not from zero (first snapshot {first} vs watermark {done_so_far})"
    );
    assert!(
        srv.if_range_hits() > before_if_range,
        "resume requests carry If-Range (direct coverage — review-X item 16)"
    );
    let on_disk = std::fs::read(&path).unwrap();
    if on_disk != body {
        let diff = on_disk
            .iter()
            .zip(body.iter())
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        panic!(
            "BYTES DIFFER at offset {diff} (of {}): on_disk={:?} expected={:?}",
            body.len(),
            &on_disk[diff.saturating_sub(16)..(diff + 16).min(on_disk.len())],
            &body[diff.saturating_sub(16)..(diff + 16).min(body.len())]
        );
    }
    assert!(!journal.path().exists(), "journal removed after finalize");
}

#[test]
fn changed_file_on_server_is_detected_via_if_range_never_pasted() {
    let body = vec![1u8; 800_000];
    let srv = TestServer::start(body.clone());
    let dir = tempfile::tempdir().unwrap();
    // A dead middle range forces the abort (journal persists).
    srv.set_mode(Mode::KillRange(300_000, 400_000));
    let stop = AtomicBool::new(false);
    assert!(Downloader::download(&srv.url, dir.path(), &opts(), &stop, &|_| {}).is_err());
    // the server now serves DIFFERENT bytes (new ETag) and is healthy again
    let body2 = vec![9u8; 800_000];
    srv.set_body(body2.clone());
    srv.set_mode(Mode::Normal);
    let o = DownloadOptions {
        on_changed: OnChanged::KeepPartial,
        ..opts()
    };
    match Downloader::download(&srv.url, dir.path(), &o, &stop, &|_| {}) {
        Err(DlError::ChangedOnServer { snapshot, current }) => {
            assert!(!snapshot.is_empty());
            assert_ne!(snapshot, current, "identity mismatch named honestly");
        }
        other => panic!("expected ChangedOnServer, got {other:?}"),
    }
    // Restart policy: wipes staging and redownloads the new bytes cleanly.
    let o2 = DownloadOptions {
        on_changed: OnChanged::Restart,
        expected_sha256: Some(sha256_hex(&body2)),
        ..opts()
    };
    let (path, sha, _) = Downloader::download(&srv.url, dir.path(), &o2, &stop, &|_| {}).unwrap();
    assert_eq!(sha, sha256_hex(&body2));
    assert_eq!(std::fs::read(&path).unwrap(), body2);
}

#[test]
fn server_without_ranges_downloads_single_stream() {
    let body = vec![3u8; 300_000];
    let srv = TestServer::start(body.clone());
    srv.set_mode(Mode::NoRanges);
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let (path, sha, bytes) =
        Downloader::download(&srv.url, dir.path(), &opts(), &stop, &|_| {}).unwrap();
    assert_eq!(bytes, body.len() as u64);
    assert_eq!(sha, sha256_hex(&body));
    assert_eq!(std::fs::read(&path).unwrap(), body);
}

#[test]
fn rate_limited_429_climbs_the_retry_ladder_then_succeeds() {
    let body = vec![5u8; 100_000];
    let srv = TestServer::start(body.clone());
    srv.set_mode(Mode::RateLimitFirst(1)); // first probe → 429, ladder waits, retry OK
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let t0 = std::time::Instant::now();
    let (path, sha, _) =
        Downloader::download(&srv.url, dir.path(), &opts(), &stop, &|_| {}).unwrap();
    assert_eq!(sha, sha256_hex(&body));
    assert!(
        t0.elapsed().as_secs() >= 1,
        "ladder waited ≥1s before retry"
    );
    let _ = path;
}

#[test]
fn sha256_mismatch_is_reported_never_passed_silently() {
    let body = vec![2u8; 50_000];
    let srv = TestServer::start(body);
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        expected_sha256: Some("deadbeef".repeat(4)),
        ..opts()
    };
    match Downloader::download(&srv.url, dir.path(), &o, &stop, &|_| {}) {
        Err(DlError::HashMismatch { expected, actual }) => {
            assert!(expected.contains("deadbeef"));
            assert_ne!(actual, expected);
        }
        other => panic!("expected HashMismatch, got {other:?}"),
    }
}

#[test]
fn never_overwrite_numbers_the_second_download() {
    let body = vec![4u8; 20_000];
    let srv = TestServer::start(body);
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = opts();
    let (p1, _, _) = Downloader::download(&srv.url, dir.path(), &o, &stop, &|_| {}).unwrap();
    let (p2, _, _) = Downloader::download(&srv.url, dir.path(), &o, &stop, &|_| {}).unwrap();
    assert_ne!(p1, p2, "second download must not overwrite the first");
    assert!(
        p2.to_string_lossy().contains(" (1)"),
        "Save-with-number: {}",
        p2.display()
    );
}

#[test]
fn disk_gate_refuses_when_free_below_needed_and_proceeds_on_unknown() {
    // The decision function is pure and directly tested (review-X item 14):
    use afraim72_core::httpdl::{disk_gate, DlError};
    assert!(disk_gate(Some(1_000_000), 2_000_000).is_err());
    match disk_gate(Some(500), 1_000_000) {
        Err(DlError::NotEnoughDiskSpace { needed, free }) => {
            assert_eq!(needed, 1_000_000);
            assert_eq!(free, 500);
        }
        other => panic!("expected NotEnoughDiskSpace, got {other:?}"),
    }
    assert!(disk_gate(Some(2_000_000), 1_000_000).is_ok(), "enough free");
    assert!(
        disk_gate(None, 999_999_999).is_ok(),
        "unsupported platform → ENOSPC at write, named in PORTING-MAP"
    );
    assert!(disk_gate(Some(1), 0).is_ok(), "zero-size needs no gate");
    // and the real probe returns a sane value on Linux
    if let Some(free) = afraim72_core::httpdl::free_space(std::path::Path::new("/tmp")) {
        assert!(free > 0);
    }
}

#[test]
fn speed_accounting_is_zero_on_stall_not_faked() {
    // The 2s-window definition is exercised by RateWin indirectly here:
    let body = vec![1u8; 200_000];
    let srv = TestServer::start(body.clone());
    srv.set_mode(Mode::SlowBytes(10_000, 100_000)); // ~100ms per 10KB → ~2s total
    let _ = &srv;
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    use std::sync::atomic::{AtomicBool as AB, Ordering as O};
    let saw_rate = AB::new(false);
    let saw_zero_ok = AB::new(false);
    let o = DownloadOptions {
        connections: 2,
        expected_sha256: Some(sha256_hex(&body)),
        ..opts()
    };
    let _ = Downloader::download(&srv.url, dir.path(), &o, &stop, &|p| {
        if p.bytes_per_sec > 0 {
            saw_rate.store(true, O::SeqCst);
        }
        if p.done && p.bytes_per_sec == 0 {
            saw_zero_ok.store(true, O::SeqCst); // after completion the rate honestly drops to 0
        }
    });
    assert!(saw_rate.load(O::SeqCst), "progress carried a measured rate");
    assert!(saw_zero_ok.load(O::SeqCst), "final snapshot honestly 0 B/s");
}

#[test]
fn progress_never_exceeds_total_when_chunks_are_requeued() {
    // v2.10-R6 live catch (L21, the 100MB run displayed 102.0%): on chunk
    // failure the claim pointer rolled back BELOW ranges other workers had
    // already completed, so those ranges were re-fetched and `written` counted
    // them twice. Contract (01-MASTER §2 + truth law): the progress number is
    // the unique on-disk watermark — it can never pass total, not even by one
    // re-fetched byte.
    let body: Vec<u8> = (0..3_000_000u32).map(|i| (i % 249) as u8).collect();
    let srv = TestServer::start(body.clone());
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    // Segment 0 (0..1.5M) chunk-1 starts at 262_144 — dead forever. While its
    // worker climbs the retry ladder (~31s), the other worker finishes segment
    // 1 and then completes chunk-1's siblings — their STARTS all fall outside
    // the 2-byte kill window [262_144, 262_145) — exactly the shape that made
    // claim-rollback re-fetch completed ranges and push the counter past total.
    srv.set_mode(Mode::KillRange(262_144, 262_145));
    use std::sync::atomic::{AtomicU64 as AU64, Ordering as O};
    let max_seen = AU64::new(0);
    let o = DownloadOptions {
        connections: 2,
        retries: 2,
        ..Default::default()
    };
    let r = Downloader::download(&srv.url, dir.path(), &o, &stop, &|p| {
        max_seen.fetch_max(p.downloaded, O::SeqCst);
    });
    assert!(
        r.is_err(),
        "dead chunk aborts with a persisted journal (budget)"
    );
    let m = max_seen.load(O::SeqCst);
    assert!(
        m <= body.len() as u64,
        "progress exceeded total: {m} > {} (double-counted re-fetch)",
        body.len()
    );
    // Resume healthy: completes with identical bytes and a matching SHA.
    srv.set_mode(Mode::Normal);
    srv.keep_same_etag(body.clone());
    let o2 = DownloadOptions {
        connections: 2,
        expected_sha256: Some(sha256_hex(&body)),
        ..Default::default()
    };
    let (path, sha, _) = Downloader::download(&srv.url, dir.path(), &o2, &stop, &|_| {}).unwrap();
    assert_eq!(sha, sha256_hex(&body));
    assert_eq!(std::fs::read(&path).unwrap(), body);
}

#[test]
fn resume_after_intra_segment_hole_never_skips_bytes() {
    // v2.10-R6 (found re-deriving the live 100MB failure): `pos` advanced past
    // not-yet-completed chunks via max() — a journal saved in that state
    // records a hole BEHIND the watermark, and resume continues from the
    // watermark, silently skipping the hole and assembling corrupt bytes that
    // still pass the size check. Contract: `pos` is CONTIGUOUS — it advances
    // only over bytes actually on disk, in order.
    let body: Vec<u8> = (0..2_000_000u32).map(|i| (i % 251) as u8).collect();
    let srv = TestServer::start(body.clone());
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    // 2 connections → 2 segments of 1,000,000B → 4 chunks of 256KB each.
    // KillRange(1_000_000 .. 1_262_143) kills ONLY segment-1 chunk-0 (starts
    // at 1_000_000) forever, while its siblings (1_262_144+) complete —
    // exactly the shape that made the old max() rule jump pos past the hole.
    srv.set_mode(Mode::KillRange(1_000_000, 1_262_143));
    let o = DownloadOptions {
        connections: 2,
        retries: 1,
        ..Default::default()
    };
    let r = Downloader::download(&srv.url, dir.path(), &o, &stop, &|_| {});
    assert!(r.is_err(), "dead chunk must abort with a persisted journal");
    let jpath = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .find(|e| e.path().to_string_lossy().contains(".a72part.journal"))
        .expect("journal persisted")
        .path();
    let j: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&jpath).unwrap()).unwrap();
    let pos = j["segments"][1]["pos"].as_u64().unwrap();
    assert_eq!(
        pos, 1_000_000,
        "segment-1 watermark must sit AT the hole, never past it (pos={pos})"
    );
    // Resume healthy: the hole (and everything after it) is re-fetched —
    // assembled bytes must be identical, SHA green, journal gone.
    srv.set_mode(Mode::Normal);
    srv.keep_same_etag(body.clone());
    let o2 = DownloadOptions {
        connections: 2,
        retries: 2,
        expected_sha256: Some(sha256_hex(&body)),
        ..Default::default()
    };
    let (path, sha, _) = Downloader::download(&srv.url, dir.path(), &o2, &stop, &|_| {}).unwrap();
    assert_eq!(sha, sha256_hex(&body));
    assert_eq!(std::fs::read(&path).unwrap(), body);
}

#[test]
fn legacy_v1_journal_is_refused_named_not_resumed() {
    // v2.10-R6 closure (review-X MAJOR): journals saved by the pre-R6 binary
    // (journal version < 2) may carry a watermark sitting PAST an unfinished
    // intra-segment hole — resuming one would silently skip the hole and
    // assemble corrupt bytes. The engine must REFUSE with a named error
    // instead of trusting the possibly-poisoned watermark.
    let body = vec![9u8; 400_000];
    let srv = TestServer::start(body);
    let dir = tempfile::tempdir().unwrap();
    // The staging name comes from the URL's file name (file_name_from_url) —
    // the test server serves /file.bin, so the journal must sit beside
    // file.bin.a72part for download() to even find it.
    let name = "file.bin";
    let staged = dir.path().join(format!("{name}.a72part"));
    std::fs::write(&staged, vec![9u8; 100_000]).unwrap();
    // Hand-written v1 journal (version 1 = pre-R6): pos=300_000 sits past the
    // 100_000 bytes actually on disk — the poisoned shape, verbatim.
    let j = r#"{"url":"X","etag":null,"last_modified":null,"size":400000,"segments":[{"start":0,"end":399999,"pos":300000}],"version":1}"#;
    std::fs::write(dir.path().join(format!("{name}.a72part.journal")), j).unwrap();
    let stop = AtomicBool::new(false);
    let err = Downloader::download(&srv.url, dir.path(), &opts(), &stop, &|_| {}).unwrap_err();
    let msg = format!("{err}");
    assert!(
        msg.contains("v1"),
        "refusal must name the legacy journal version: {msg}"
    );
    assert!(
        msg.contains("hole"),
        "refusal must name the hole risk: {msg}"
    );
}

// ---------------------------------------------------------------------------
// R8 cycle additions (pair I-1): header checksum soft state (R8-1), stop-keep
// (R8-2), learned 403/reset discipline (R8-3), mid-flight URL updates (R8-4).
// The shared TestServer cannot express custom headers / unknown-length
// streams / raw resets, so these tests carry their own tiny thread +
// TcpListener harness in the same pattern as tests/common/mod.rs.
// ---------------------------------------------------------------------------

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use afraim72_core::httpdl::{download_with_report, ChecksumNotice, HostLimiter, OnStop};

/// Test-side standard-alphabet base64 encoder (to BUILD headers; decoding is
/// exercised inside httpdl's own unit tests).
fn b64e(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | (*c.get(2).unwrap_or(&0) as u32);
        out.push(A[(n >> 18) as usize & 63] as char);
        out.push(A[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            A[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            A[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Read the request head (through the blank line) and return it verbatim —
/// every raw handler below dispatches on it before writing a response.
fn read_request_head(s: &mut TcpStream) -> String {
    let mut buf = [0u8; 4096];
    let mut raw = Vec::new();
    while !raw.windows(4).any(|w| w == b"\r\n\r\n") {
        match s.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
        }
    }
    String::from_utf8_lossy(&raw).into_owned()
}

struct RawServerGuard {
    shutdown: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Drop for RawServerGuard {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// Bind 127.0.0.1:0, accept in a loop, one handler thread per connection —
/// the handler closure decides EVERY response (headers, lengths, resets).
fn raw_server(handler: Arc<dyn Fn(TcpStream) + Send + Sync>) -> (String, RawServerGuard) {
    use std::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let shutdown = Arc::new(AtomicBool::new(false));
    let sd = Arc::clone(&shutdown);
    let handle = std::thread::spawn(move || {
        listener.set_nonblocking(true).unwrap();
        for stream in listener.incoming() {
            if sd.load(Ordering::SeqCst) {
                break;
            }
            match stream {
                Ok(s) => {
                    let h = Arc::clone(&handler);
                    std::thread::spawn(move || h(s));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    });
    (
        format!("http://127.0.0.1:{port}/file.bin"),
        RawServerGuard {
            shutdown,
            handle: Some(handle),
        },
    )
}

/// Request-line dispatch shared by the raw handlers: (method, path).
fn request_line(head: &str) -> (String, String) {
    let first = head.lines().next().unwrap_or("");
    let mut it = first.split_whitespace();
    (
        it.next().unwrap_or("GET").to_string(),
        it.next().unwrap_or("/").to_string(),
    )
}

#[test]
fn header_checksum_warning_soft_state() {
    // R8-1: the server's OWN Content-MD5 is cross-checked against the
    // assembled bytes AFTER a successful download. A mismatch is a SOFT
    // state: the download completes and ChecksumNotice names the doubt; a
    // match stays silent (trail line only, checksum_warning None).
    let body: Vec<u8> = (0..120_000u32).map(|i| (i % 251) as u8).collect();
    let mut h = afraim72_core::md5::Md5::new();
    h.update(&body);
    let good_b64 = b64e(&h.finalize());
    let bad_b64 = "AAAAAAAAAAAAAAAAAAAAAA==".to_string();

    for (served, expect_warning) in [(bad_b64.clone(), true), (good_b64.clone(), false)] {
        let body_arc = Arc::new(body.clone());
        let served = Arc::new(served);
        let handler: Arc<dyn Fn(TcpStream) + Send + Sync> = Arc::new(move |mut s: TcpStream| {
            let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
            let head = read_request_head(&mut s);
            let (method, path) = request_line(&head);
            if path != "/file.bin" {
                // sidecar probing (U+".sha256", SHA256SUMS) — absent here
                let resp =
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            if method == "HEAD" {
                let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nETag: \"md5srv\"\r\nLast-Modified: Mon, 23 Nov 2026 10:00:00 GMT\r\nContent-MD5: {}\r\nConnection: close\r\n\r\n",
                        body_arc.len(),
                        served
                    );
                let _ = s.write_all(resp.as_bytes());
                return;
            }
            let range = head.to_ascii_lowercase().lines().find_map(|l| {
                l.strip_prefix("range:")
                    .map(|v| v.trim().trim_start_matches("bytes=").to_string())
            });
            match range {
                Some(spec) => {
                    let mut parts = spec.splitn(2, '-');
                    let start: usize = parts.next().unwrap_or("0").parse().unwrap_or(0);
                    let end_v: Option<u64> = parts.next().and_then(|e| e.trim().parse().ok());
                    let end = end_v
                        .map(|e| (e as usize).min(body_arc.len() - 1))
                        .unwrap_or(body_arc.len() - 1);
                    if start > end {
                        let resp = "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                        let _ = s.write_all(resp.as_bytes());
                        return;
                    }
                    let resp = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nETag: \"md5srv\"\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                            end + 1 - start,
                            start,
                            end,
                            body_arc.len()
                        );
                    let _ = s.write_all(resp.as_bytes());
                    let _ = s.write_all(&body_arc[start..=end]);
                }
                None => {
                    let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: \"md5srv\"\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                            body_arc.len()
                        );
                    let _ = s.write_all(resp.as_bytes());
                    let _ = s.write_all(&body_arc);
                }
            }
        });
        let (url, _guard) = raw_server(handler);
        let dir = tempfile::tempdir().unwrap();
        let stop = AtomicBool::new(false);
        let o = DownloadOptions {
            connections: 2,
            ..opts()
        };
        let rep = download_with_report(&url, dir.path(), &o, &stop, &|_| {})
            .expect("a lying checksum header must NOT fail the download (MDM soft state)");
        // The download completed normally either way.
        assert_eq!(rep.bytes, body.len() as u64);
        assert_eq!(std::fs::read(&rep.path).unwrap(), body);
        if expect_warning {
            assert_eq!(
                rep.checksum_warning,
                Some(ChecksumNotice {
                    source: "content-md5".to_string(),
                    expected: bad_b64.clone(),
                    actual: good_b64.clone(),
                }),
                "the notice carries the header b64 verbatim and the computed b64"
            );
            assert!(
                rep.attempts
                    .iter()
                    .any(|a| a.contains("server checksum header: content-md5 → warning")),
                "trail names the warning: {:?}",
                rep.attempts
            );
        } else {
            assert_eq!(
                rep.checksum_warning, None,
                "a matched header stays silent in the report"
            );
            assert!(
                rep.attempts
                    .iter()
                    .any(|a| a.contains("server checksum header: content-md5 → matched")),
                "trail names the match: {:?}",
                rep.attempts
            );
        }
    }
}

#[test]
fn stop_keep_finalizes_unknown_length() {
    // R8-2: an UNKNOWN-length single stream (no Content-Length, no ranges),
    // stopped mid-stream with bytes already on disk. OnStop::FinalizePartial
    // turns the partial into the final file — honestly unverified (no length
    // ⇒ empty sha256), no journal, staging renamed away.
    let body: Vec<u8> = (0..2_000_000u32).map(|i| (i % 241) as u8).collect();
    let body_arc = Arc::new(body.clone());
    let handler: Arc<dyn Fn(TcpStream) + Send + Sync> = Arc::new(move |mut s: TcpStream| {
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let head = read_request_head(&mut s);
        let (method, path) = request_line(&head);
        if path != "/file.bin" {
            let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = s.write_all(resp.as_bytes());
            return;
        }
        if method == "HEAD" {
            // unknown length: no Content-Length, no Accept-Ranges
            let resp =
                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n";
            let _ = s.write_all(resp.as_bytes());
            return;
        }
        let resp =
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n";
        let _ = s.write_all(resp.as_bytes());
        let mut off = 0usize;
        while off < body_arc.len() {
            if s.write_all(&body_arc[off..(off + 4096).min(body_arc.len())])
                .is_err()
            {
                return; // the engine stopped — client socket gone
            }
            let _ = s.flush();
            off += 4096;
            std::thread::sleep(Duration::from_millis(10));
        }
        // An endless stream: never close on purpose.
        std::thread::sleep(Duration::from_secs(60));
    });
    let (url, _guard) = raw_server(handler);
    let dir = tempfile::tempdir().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_cb = Arc::clone(&stop);
    let o = DownloadOptions {
        on_stop: OnStop::FinalizePartial,
        ..opts()
    };
    let rep = download_with_report(&url, dir.path(), &o, &stop, &move |p| {
        if p.downloaded > 0 {
            stop_cb.store(true, Ordering::SeqCst);
        }
    })
    .expect("stop-keep finalizes the partial as an Ok report");
    assert!(rep.bytes > 0, "bytes were on disk before the stop");
    assert!(
        rep.bytes < body.len() as u64,
        "stopped mid-stream: {} of {}",
        rep.bytes,
        body.len()
    );
    assert!(
        rep.sha256.is_empty(),
        "no length ⇒ no SHA/size verification is possible"
    );
    let on_disk = std::fs::read(&rep.path).unwrap();
    assert_eq!(
        on_disk.len() as u64,
        rep.bytes,
        "file has the received size"
    );
    assert_eq!(
        &on_disk[..],
        &body[..rep.bytes as usize],
        "the finalized partial IS the streamed prefix"
    );
    for e in std::fs::read_dir(dir.path()).unwrap().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        assert!(!n.contains(".journal"), "no journal after stop-keep: {n}");
        assert!(!n.ends_with(".a72part"), "staging renamed away: {n}");
    }
    assert!(
        rep.attempts
            .iter()
            .any(|a| a.contains("stop-keep: finalized partial stream as complete")),
        "trail names the honest no-verification finalize: {:?}",
        rep.attempts
    );
}

#[test]
fn stop_keep_ignored_on_segmented() {
    // R8-2 scope: a ranged/known-size download keeps the DEFAULT stop
    // semantics (named fatal, staging + journal kept) even under
    // FinalizePartial; the ignored opt-in is named in the attempt trail
    // (observable on the resume that completes Ok).
    let body: Vec<u8> = (0..200_000u32).map(|i| (i % 249) as u8).collect();
    let srv = TestServer::start(body.clone());
    srv.set_mode(Mode::SlowBytes(10_000, 200_000)); // chunks outlive the stop
    let dir = tempfile::tempdir().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_cb = Arc::clone(&stop);
    let o = DownloadOptions {
        on_stop: OnStop::FinalizePartial,
        connections: 2,
        ..opts()
    };
    let r = download_with_report(&srv.url, dir.path(), &o, &stop, &move |p| {
        // The segmented watermark advances only at WHOLE-chunk granularity
        // (pos folds after a chunk completes, one chunk per segment here —
        // ~2s at this pace), so the stop is armed on the FIRST progress tick
        // to land mid-download while the in-flight chunks are still fetched.
        let _ = p;
        stop_cb.store(true, Ordering::SeqCst);
    });
    match r {
        Err(DlError::Fatal(m)) => {
            assert!(
                m.contains("stopped by request"),
                "default stop semantics: {m}"
            );
        }
        other => panic!("ranged download must keep the default stop, got {other:?}"),
    }
    // The staging part persists (never removed on a stop). The journal file
    // itself only exists once the 2s cadence (or a worker error) has saved
    // it — a stop inside the first 2s legitimately finds none; that is the
    // pre-R8 stop behavior this test guards, unchanged.
    assert!(
        std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .any(|e| e.path().extension().is_some_and(|x| x == "a72part")),
        "staging part persists across the stop for resume"
    );
    // Resume healthy — FinalizePartial again pushes the named ignored note
    // pre-run; a completing run carries it in the Ok report's trail.
    srv.set_mode(Mode::Normal);
    srv.keep_same_etag(body.clone());
    let stop2 = AtomicBool::new(false);
    let rep = download_with_report(&srv.url, dir.path(), &o, &stop2, &|_| {}).unwrap();
    assert!(
        rep.attempts.iter().any(|a| a.contains(
            "stop-keep ignored: applies to unknown-length single streams only"
        )),
        "trail names the ignored opt-in: {:?}",
        rep.attempts
    );
    assert_eq!(rep.bytes, body.len() as u64);
    assert_eq!(rep.sha256, sha256_hex(&body));
    assert_eq!(rep.checksum_warning, None);
}

#[test]
fn forbidden_learned_only_after_success() {
    // R8-3: a 403 AFTER a previous success on the host is learned protection
    // (halve the cap); a 403 with NO prior success may be the link's own
    // answer — nothing is learned. record_soft_limit halves unconditionally.
    let l = HostLimiter::new();
    l.record_forbidden("a");
    assert_eq!(
        l.learned_cap("a"),
        usize::MAX,
        "403 before any success: cap untouched"
    );
    l.record_success("a");
    l.record_forbidden("a");
    assert_eq!(
        l.learned_cap("a"),
        usize::MAX / 2,
        "403 after a success: halved"
    );
    // Seeded caps participate: 2 → success heals to 3 → forbidden → 1.
    l.seed_cap("b", 2);
    l.record_success("b");
    l.record_forbidden("b");
    assert_eq!(l.learned_cap("b"), 1);
    // A reset (soft limit) halves with or without a prior success.
    l.record_soft_limit("c");
    assert_eq!(l.learned_cap("c"), usize::MAX / 2);
    l.record_soft_limit("c");
    assert_eq!(l.learned_cap("c"), usize::MAX / 4);
}

#[test]
fn soft_limit_on_reset() {
    // R8-3: a connection accepted, then the socket torn down with the
    // request UNREAD in the receive queue — on Linux a close with unread
    // data sends RST, not FIN (the std-only equivalent of SO_LINGER 0,
    // which is not stable here). ureq surfaces the ECONNRESET as a
    // transport error whose message names the reset — the probe halves the
    // learned cap (soft limit) and opens NO backoff.
    let handler: Arc<dyn Fn(TcpStream) + Send + Sync> = Arc::new(|mut s: TcpStream| {
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        // Consume exactly ONE byte — the rest of the request stays unread,
        // so dropping the socket now produces a genuine RST.
        let mut one = [0u8; 1];
        let _ = s.read(&mut one);
        drop(s);
    });
    let (url, _guard) = raw_server(handler);
    let limiter = Arc::new(HostLimiter::new());
    let o = DownloadOptions {
        host_limiter: Some(Arc::clone(&limiter)),
        ..opts()
    };
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let host = url
        .split("://")
        .nth(1)
        .unwrap()
        .split('/')
        .next()
        .unwrap()
        .to_string();
    let r = download_with_report(&url, dir.path(), &o, &stop, &|_| {});
    assert!(r.is_err(), "the reset surfaces as a named probe failure");
    assert_eq!(
        limiter.learned_cap(&host),
        usize::MAX / 2,
        "reset before any byte halves the cap"
    );
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!(
        limiter.can_probe(&host, now + 30).is_ok(),
        "a soft limit opens NO backoff (a real throttle would still be active)"
    );
}

#[test]
fn url_update_applied_midflight() {
    // R8-4: two servers serving the SAME bytes under the SAME identity. The
    // caller swaps the URL through the channel mid-flight; the remaining
    // fetches AND the journal identity follow the NEW url, so the resume
    // against the new url is consistent (never a fabricated mismatch).
    let body: Vec<u8> = (0..200_000u32).map(|i| (i % 253) as u8).collect();
    let srv1 = TestServer::start(body.clone());
    let srv2 = TestServer::start(body.clone());
    srv2.set_etag(Some(format!("\"srv-{}\"", srv1.port()))); // identical identity
                                                             // The chunk starting at 100_000 dies on BOTH servers, so run 1 ends
                                                             // through the budget-exhausted path that persists the journal.
    srv1.set_mode(Mode::KillRange(100_000, 100_001));
    srv2.set_mode(Mode::KillRange(100_000, 100_001));
    let dir = tempfile::tempdir().unwrap();
    let channel: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let ch_cb = Arc::clone(&channel);
    let once = std::sync::atomic::AtomicBool::new(false);
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        connections: 2,
        retries: 1,
        url_update: Some(Arc::clone(&channel)),
        ..opts()
    };
    let r = download_with_report(&srv1.url, dir.path(), &o, &stop, &|p| {
        if p.downloaded > 0 && !once.swap(true, Ordering::SeqCst) {
            *ch_cb.lock().unwrap() = Some(srv2.url.clone());
        }
    });
    assert!(
        r.is_err(),
        "the dead chunk still exhausts the budget (failover classification unchanged)"
    );
    // THE contract point: the journal identity follows the CURRENT url.
    let jpath = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .find(|e| e.path().to_string_lossy().contains(".a72part.journal"))
        .expect("error journal persisted")
        .path();
    let j: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&jpath).unwrap()).unwrap();
    assert_eq!(
        j["url"].as_str(),
        Some(srv2.url.as_str()),
        "journal url = the mid-flight updated url"
    );
    // Resume against the NEW url: identity matches, completes cleanly.
    srv2.set_mode(Mode::Normal);
    let stop2 = AtomicBool::new(false);
    let o2 = DownloadOptions {
        connections: 2,
        ..opts()
    };
    let rep = download_with_report(&srv2.url, dir.path(), &o2, &stop2, &|_| {}).unwrap();
    assert_eq!(rep.final_url, srv2.url);
    assert_eq!(rep.bytes, body.len() as u64);
    assert_eq!(rep.sha256, sha256_hex(&body));
    assert_eq!(std::fs::read(&rep.path).unwrap(), body);
}

// R8 live-found defect (L49, cycle-3): a single stream that goes SILENT
// (server stalls, no close) blocked the reader up to the 300s timeout, so
// pause could not reach the worker while no bytes were flowing. The fix is a
// 1s read timeout on the single-stream agent: a silent stream now checks the
// stop flag once per second. Red-before-green: this test failed before the fix.
#[test]
fn single_stream_pause_reaches_worker_while_server_is_silent() {
    use std::io::Write as _;
    use std::sync::atomic::{AtomicBool, Ordering};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = std::thread::spawn(move || {
        // the probe (HEAD) and the opening GET are separate connections —
        // accept in a loop, answer once per connection, then go SILENT with
        // the socket left OPEN (that silence is the defect scenario).
        for i in 0..4 {
            let (mut sock, _) = match listener.accept() {
                Ok(s) => s,
                Err(_) => return,
            };
            let mut scratch = [0u8; 8192];
            let rn = sock.read(&mut scratch).unwrap_or(0); // request head (best-effort)
            println!(
                "[srv#{i}] read {rn} bytes: {}",
                String::from_utf8_lossy(&scratch[..rn.min(60)])
                    .lines()
                    .next()
                    .unwrap_or("")
            );
            let _ = sock.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
            );
            let _ = sock.write_all(&[0xC3u8; 4096]);
            let _ = sock.flush();
            println!("[srv#{i}] answered with burst");
            // go silent WITHOUT closing — the SLEEPING THREAD OWNS the socket
            // so it stays open (dropping it here would close the connection
            // and turn the scenario into a normal EOF completion)
            std::thread::spawn(move || {
                let _keep_open = sock;
                std::thread::sleep(std::time::Duration::from_secs(600));
            });
        }
    });
    let dir = std::env::temp_dir().join(format!("a72r8silent-{}", std::process::id()));
    let dest = dir.join("silent.bin"); // download_with_report takes the DEST DIR
    std::fs::create_dir_all(&dest).unwrap();
    let opts = afraim72_core::httpdl::DownloadOptions::default();
    let stop = std::sync::Arc::new(AtomicBool::new(false));
    let stop2 = std::sync::Arc::clone(&stop);
    let (tx, rx) = std::sync::mpsc::channel();
    let seen_atomic = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let seen_w = std::sync::Arc::clone(&seen_atomic);
    std::thread::spawn(move || {
        let r = afraim72_core::httpdl::download_with_report(
            &format!("http://{addr}/silent.bin"),
            &dest,
            &opts,
            &stop2,
            &|p| {
                println!("[worker] progress {} bytes", p.downloaded);
                seen_w.store(p.downloaded, std::sync::atomic::Ordering::SeqCst)
            },
        );
        println!(
            "[worker] finished: {:?}",
            r.as_ref().map(|_| "ok").map_err(|e| e.to_string())
        );
        let _ = tx.send(r);
    });
    // wait until bytes are actually flowing, then pause while the server is
    // already SILENT (its burst landed long before this sleep ends)
    let mut seen = 0u64;
    for _ in 0..50 {
        seen = seen_atomic.load(std::sync::atomic::Ordering::SeqCst);
        if seen >= 4096 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if seen < 4096 {
        if let Ok(quick) = rx.try_recv() {
            println!(
                "[worker] already finished early: {:?}",
                quick.map(|r| r.bytes).map_err(|e| e.to_string())
            );
        }
    }
    assert!(seen >= 4096, "burst never landed (seen={seen})");
    std::thread::sleep(std::time::Duration::from_millis(2500)); // server is silent now
    stop.store(true, Ordering::SeqCst);
    let verdict = rx
        .recv_timeout(std::time::Duration::from_secs(6))
        .expect("PAUSE NEVER REACHED THE SILENT STREAM (defect unfixed)");
    match verdict {
        Err(e) => assert!(
            e.to_string().contains("stopped by request"),
            "expected the named stop: {e}"
        ),
        Ok(rep) => panic!(
            "a stopped silent stream must not finalize as success (path={:?} bytes={} sha={} attempts={:?})",
            rep.path, rep.bytes, rep.sha256, rep.attempts
        ),
    }
    let _ = std::fs::remove_dir_all(&dir);
    drop(srv);
}

// ---------------------------------------------------------------------------
// R9 cycle (pair R9-A): the content-type guard (R9-2). A server that answers
// with a WEB PAGE where a file was expected must be refused NAMED
// (web-page-instead-of-file), leaving ZERO bytes on disk. Bypasses: the
// allow_html opt-in and a caller-supplied expected checksum (checksum match
// ⇒ intended file). Red/green: tests 1-2 failed before the guard existed.
// ---------------------------------------------------------------------------

use std::path::Path;

/// Raw server that serves ONE fixed body with a fixed Content-Type on every
/// answer (HEAD + GET, ranged or not). `ct` = None omits the header entirely;
/// `ranged` = false withholds Accept-Ranges (forces the single-stream path).
fn ct_server(
    body: Arc<Vec<u8>>,
    ct: Option<&'static str>,
    ranged: bool,
) -> (String, RawServerGuard) {
    let handler: Arc<dyn Fn(TcpStream) + Send + Sync> = Arc::new(move |mut s: TcpStream| {
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let head = read_request_head(&mut s);
        let (method, path) = request_line(&head);
        if path != "/file.bin" {
            // sidecar probing (U+".sha256", SHA256SUMS) — absent here
            let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = s.write_all(resp.as_bytes());
            return;
        }
        let ct_hdr = ct
            .map(|c| format!("Content-Type: {c}\r\n"))
            .unwrap_or_default();
        let ranges_hdr = if ranged {
            "Accept-Ranges: bytes\r\n"
        } else {
            ""
        };
        if method == "HEAD" {
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n{ranges_hdr}{ct_hdr}ETag: \"ctsrv\"\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes());
            return;
        }
        if ranged {
            if let Some(spec) = head.to_ascii_lowercase().lines().find_map(|l| {
                l.strip_prefix("range:")
                    .map(|v| v.trim().trim_start_matches("bytes=").to_string())
            }) {
                let mut parts = spec.splitn(2, '-');
                let start: usize = parts.next().unwrap_or("0").parse().unwrap_or(0);
                let end_v: Option<usize> = parts.next().and_then(|e| e.trim().parse().ok());
                let end = end_v
                    .map(|e| e.min(body.len() - 1))
                    .unwrap_or(body.len() - 1);
                let resp = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\n{ct_hdr}ETag: \"ctsrv\"\r\nConnection: close\r\n\r\n",
                    end + 1 - start,
                    start,
                    end,
                    body.len()
                );
                let _ = s.write_all(resp.as_bytes());
                let _ = s.write_all(&body[start..=end]);
                return;
            }
        }
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n{ranges_hdr}{ct_hdr}ETag: \"ctsrv\"\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = s.write_all(resp.as_bytes());
        let _ = s.write_all(&body);
    });
    raw_server(handler)
}

/// An HTML page padded past one chunk so the default segmented path is in
/// play (known size + ranges).
fn html_body(marker: &str) -> Vec<u8> {
    let mut body = format!(
        "<!doctype html><html><head><title>{marker}</title></head><body>{marker}</body></html>"
    )
    .into_bytes();
    body.extend(std::iter::repeat_n(b'x', 100_000));
    body
}

fn no_leftovers(dir: &Path, what: &str) {
    let leftovers: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        leftovers.is_empty(),
        "{what}: refusal must leave ZERO bytes on disk, found {leftovers:?}"
    );
}

#[test]
fn html_200_refused_web_page_instead_of_file() {
    // R9-2 #1: a 200 text/html answer is a WEB PAGE, not the file — refused
    // named, with the advice sentence, and the target dir stays empty.
    let body = html_body("login required");
    let body_arc = Arc::new(body.clone());
    let (url, _guard) = ct_server(body_arc, Some("text/html; charset=utf-8"), true);
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let r = download_with_report(&url, dir.path(), &opts(), &stop, &|_| {});
    match r {
        Err(DlError::WebPageInsteadOfFile { content_type }) => {
            assert_eq!(
                content_type.as_deref(),
                Some("text/html; charset=utf-8"),
                "the refusal carries the offending content-type"
            );
        }
        Err(e) => panic!("expected WebPageInsteadOfFile, got {e}"),
        Ok(rep) => panic!(
            "an HTML page must never be saved as a file (saved {:?})",
            rep.path
        ),
    }
    assert!(
        std::fs::read_dir(dir.path()).unwrap().flatten().count() == 0,
        "header-stage refusal happens before staging exists"
    );
    no_leftovers(dir.path(), "html refused");
}

#[test]
fn html_as_octet_stream_sniffed() {
    // R9-2 #2: application/octet-stream is NOT decisive — the first body
    // chunk is sniffed; confident HTML markup refuses with the named error
    // and the created staging is removed (zero bytes kept).
    let mut body =
        b"<html><head><title>error page</title></head><body>not a file</body></html>".to_vec();
    body.extend(std::iter::repeat_n(b'x', 100_000));
    let body_arc = Arc::new(body.clone());
    let (url, _guard) = ct_server(body_arc, Some("application/octet-stream"), true);
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let r = download_with_report(&url, dir.path(), &opts(), &stop, &|_| {});
    match r {
        Err(DlError::WebPageInsteadOfFile { content_type }) => {
            assert_eq!(
                content_type.as_deref(),
                Some("application/octet-stream"),
                "the sniff refusal names the sniffed-from content-type"
            );
        }
        Err(e) => panic!("expected WebPageInsteadOfFile, got {e}"),
        Ok(rep) => panic!(
            "octet-stream markup must be sniffed and refused (saved {:?})",
            rep.path
        ),
    }
    no_leftovers(dir.path(), "octet-stream sniffed");
}

#[test]
fn binary_missing_content_type_passes() {
    // R9-2 #3: no Content-Type + bytes that do NOT look like markup → a real
    // file; the guard must NOT refuse (single-stream path, sniff passes).
    let mut body = vec![0x89u8, 0x50];
    body.extend((0..62u32).map(|i| (i * 7 + 3) as u8));
    let body_arc = Arc::new(body.clone());
    let (url, _guard) = ct_server(body_arc, None, false); // no ct, no ranges
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let rep = download_with_report(&url, dir.path(), &opts(), &stop, &|_| {})
        .expect("binary bytes without a content-type are a file, not a page");
    assert_eq!(rep.bytes, body.len() as u64);
    assert_eq!(std::fs::read(&rep.path).unwrap(), body);
    assert_eq!(rep.sha256, sha256_hex(&body));
}

#[test]
fn allow_html_override_saves_page() {
    // R9-2 #4: allow_html=true bypasses the guard entirely — the page is
    // saved byte-exact.
    let body = html_body("keep me");
    let body_arc = Arc::new(body.clone());
    let (url, _guard) = ct_server(body_arc, Some("text/html; charset=utf-8"), true);
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        allow_html: true,
        ..opts()
    };
    let rep = download_with_report(&url, dir.path(), &o, &stop, &|_| {})
        .expect("allow_html bypasses the web-page guard");
    assert_eq!(std::fs::read(&rep.path).unwrap(), body, "content matches");
    assert_eq!(rep.bytes, body.len() as u64);
}

#[test]
fn expected_checksum_bypasses_guard() {
    // R9-2 #5: a caller-supplied expected checksum means the caller KNOWS the
    // payload — the guard is bypassed and the hard SHA verification passes.
    let body = html_body("intended");
    let body_arc = Arc::new(body.clone());
    let (url, _guard) = ct_server(body_arc, Some("text/html; charset=utf-8"), true);
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        expected_sha256: Some(sha256_hex(&body)),
        ..opts()
    };
    let rep = download_with_report(&url, dir.path(), &o, &stop, &|_| {})
        .expect("an expected checksum bypasses the web-page guard");
    assert_eq!(rep.sha256, sha256_hex(&body), "sha verification passed");
    assert_eq!(std::fs::read(&rep.path).unwrap(), body, "content matches");
}

// ---------------------------------------------------------------------------
// R9-C2-A cycle-2 additions: R9-1 custom headers + cookie scope/absorb and
// the R9-3 free-disk seam. The echo/set-cookie servers below follow the raw
// harness pattern above (hand-rolled TcpListener, zero extra deps); the
// shared TestServer covers the segmented (ranged) paths.
// ---------------------------------------------------------------------------

use afraim72_core::httpdl::{CookieEntry, CookieJar};

/// The R9-3 provider seam type, aliased for the tests (the option field
/// itself carries the contract-pinned literal type).
type FsProvider = Arc<dyn Fn(&std::path::Path) -> Option<u64> + Send + Sync>;

fn cookie(name: &str, value: &str, domain: &str) -> CookieEntry {
    CookieEntry {
        name: name.into(),
        value: value.into(),
        domain: domain.into(),
        path: "/".into(),
        expires_unix: None,
        frozen: false,
    }
}

/// Header-echo server: every request head's header lines are appended to
/// `saw` verbatim; HEAD answers lengthless + rangeless (the probe reports an
/// unknown-size resource → the download runs the SINGLE-STREAM path); GET
/// answers 200 with the header lines seen so far as the body (the "file"
/// IS the echo — its content only needs to not sniff as markup).
fn echo_server(saw: Arc<Mutex<Vec<String>>>) -> (String, RawServerGuard) {
    let handler: Arc<dyn Fn(TcpStream) + Send + Sync> = Arc::new(move |mut s: TcpStream| {
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let head = read_request_head(&mut s);
        let lines: Vec<String> = head
            .lines()
            .skip(1) // the request line is not a header
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect();
        saw.lock().unwrap().extend(lines);
        let (method, path) = request_line(&head);
        if path != "/file.bin" {
            let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = s.write_all(resp.as_bytes());
            return;
        }
        if method == "HEAD" {
            let resp = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n";
            let _ = s.write_all(resp.as_bytes());
            return;
        }
        let body = saw.lock().unwrap().join("\n").into_bytes();
        let resp = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n";
        let _ = s.write_all(resp.as_bytes());
        let _ = s.write_all(&body);
        let _ = s.flush();
    });
    raw_server(handler)
}

fn saw_has(saw: &Arc<Mutex<Vec<String>>>, needle: &str) -> bool {
    saw.lock().unwrap().iter().any(|l| {
        l.to_ascii_lowercase()
            .contains(&needle.to_ascii_lowercase())
    })
}

#[test]
fn custom_headers_reach_server() {
    // R9-1: per-download extra headers ride the download's GET — the server
    // echoes every header line it saw, X-Test must be among them.
    let saw = Arc::new(Mutex::new(Vec::new()));
    let (url, _guard) = echo_server(Arc::clone(&saw));
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        headers: vec![("X-Test".to_string(), "1".to_string())],
        ..opts()
    };
    let rep = download_with_report(&url, dir.path(), &o, &stop, &|_| {})
        .expect("a plain download with an extra header completes");
    assert!(rep.path.exists(), "the echo \"file\" was saved");
    assert!(
        saw_has(&saw, "X-Test: 1"),
        "the server must have seen X-Test: 1, saw: {:?}",
        saw.lock().unwrap()
    );
}

#[test]
fn cookie_jar_applied_on_request() {
    // R9-1: a shared-jar entry scoped to the local host travels as a Cookie
    // header on the download's request.
    let saw = Arc::new(Mutex::new(Vec::new()));
    let (url, _guard) = echo_server(Arc::clone(&saw));
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let mut jar = CookieJar::default();
    jar.push_entry(cookie("k", "v", "127.0.0.1"));
    let o = DownloadOptions {
        cookie_jar: Some(Arc::new(Mutex::new(jar))),
        ..opts()
    };
    download_with_report(&url, dir.path(), &o, &stop, &|_| {})
        .expect("a plain download with a scoped jar cookie completes");
    assert!(
        saw_has(&saw, "Cookie: k=v"),
        "the server must have seen Cookie: k=v, saw: {:?}",
        saw.lock().unwrap()
    );
}

#[test]
fn cookies_never_sent_cross_host() {
    // R9-1 scope law: a jar entry for example.com must NEVER travel to a
    // 127.0.0.1 server — the request carries no Cookie header at all.
    let saw = Arc::new(Mutex::new(Vec::new()));
    let (url, _guard) = echo_server(Arc::clone(&saw));
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let mut jar = CookieJar::default();
    jar.push_entry(cookie("k", "v", "example.com"));
    let o = DownloadOptions {
        cookie_jar: Some(Arc::new(Mutex::new(jar))),
        ..opts()
    };
    download_with_report(&url, dir.path(), &o, &stop, &|_| {})
        .expect("the download itself completes");
    let any_cookie = saw
        .lock()
        .unwrap()
        .iter()
        .any(|l| l.to_ascii_lowercase().starts_with("cookie:"));
    assert!(
        !any_cookie,
        "cross-host cookies must never be sent, saw: {:?}",
        saw.lock().unwrap()
    );
}

#[test]
fn set_cookie_refresh_updates_jar() {
    // R9-1 absorb: the server answers Set-Cookie: s=1 then s=2 on two
    // sequential downloads. After the second, the jar holds EXACTLY one
    // entry for (s, host, /) carrying s=2 — and the second request carried
    // the first value (the jar was applied), the third never happens.
    let saw = Arc::new(Mutex::new(Vec::new()));
    let counter = Arc::new(Mutex::new(0u64));
    let saw_h = Arc::clone(&saw);
    let counter_h = Arc::clone(&counter);
    let handler: Arc<dyn Fn(TcpStream) + Send + Sync> = Arc::new(move |mut s: TcpStream| {
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let head = read_request_head(&mut s);
        let lines: Vec<String> = head
            .lines()
            .skip(1)
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect();
        saw_h.lock().unwrap().extend(lines);
        let (method, path) = request_line(&head);
        if path != "/file.bin" {
            let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = s.write_all(resp.as_bytes());
            return;
        }
        if method == "HEAD" {
            let resp = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n";
            let _ = s.write_all(resp.as_bytes());
            return;
        }
        let n = {
            let mut c = counter_h.lock().unwrap();
            *c += 1;
            *c
        };
        let resp = format!("HTTP/1.1 200 OK\r\nSet-Cookie: s={n}\r\nConnection: close\r\n\r\n");
        let _ = s.write_all(resp.as_bytes());
        let _ = s.write_all(b"ok");
        let _ = s.flush();
    });
    let (url, _guard) = raw_server(handler);
    let dir = tempfile::tempdir().unwrap();
    let jar = Arc::new(Mutex::new(CookieJar::default()));

    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        cookie_jar: Some(Arc::clone(&jar)),
        ..opts()
    };
    download_with_report(&url, dir.path(), &o, &stop, &|_| {}).expect("first download completes");
    assert_eq!(*counter.lock().unwrap(), 1);
    {
        let j = jar.lock().unwrap();
        assert_eq!(j.entries().len(), 1, "absorbed s=1");
        assert_eq!(j.entries()[0].value, "1");
        assert_eq!(j.entries()[0].domain, "127.0.0.1", "default = request host");
    }
    download_with_report(&url, dir.path(), &o, &stop, &|_| {}).expect("second download completes");
    assert_eq!(*counter.lock().unwrap(), 2);
    assert!(
        saw_has(&saw, "Cookie: s=1"),
        "the second request carried the absorbed value, saw: {:?}",
        saw.lock().unwrap()
    );
    let j = jar.lock().unwrap();
    let s_entries: Vec<&CookieEntry> = j.entries().iter().filter(|e| e.name == "s").collect();
    assert_eq!(
        s_entries.len(),
        1,
        "exactly one entry for (s, domain, path) after the refresh"
    );
    assert_eq!(s_entries[0].value, "2", "absorb replaced the value");
    assert_eq!(s_entries[0].path, "/");
    assert!(!saw_has(&saw, "Cookie: s=2"), "s=2 was never sent");
}

#[test]
fn explicit_cookie_header_overrides_jar() {
    // R9-1 override path: an explicit "Cookie" header travels VERBATIM and
    // silences the jar merge — the server sees exactly "Cookie: k=h", never
    // the jar's k=j.
    let saw = Arc::new(Mutex::new(Vec::new()));
    let (url, _guard) = echo_server(Arc::clone(&saw));
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let mut jar = CookieJar::default();
    jar.push_entry(cookie("k", "j", "127.0.0.1"));
    let o = DownloadOptions {
        headers: vec![("Cookie".to_string(), "k=h".to_string())],
        cookie_jar: Some(Arc::new(Mutex::new(jar))),
        ..opts()
    };
    download_with_report(&url, dir.path(), &o, &stop, &|_| {})
        .expect("the download completes with the explicit cookie");
    let cookie_lines: Vec<String> = saw
        .lock()
        .unwrap()
        .iter()
        .filter(|l| l.to_ascii_lowercase().starts_with("cookie:"))
        .cloned()
        .collect();
    assert_eq!(
        cookie_lines,
        ["Cookie: k=h"],
        "exactly the explicit value travels, saw: {cookie_lines:?}"
    );
    assert!(
        !saw_has(&saw, "k=j"),
        "the jar value must be silenced by the explicit header"
    );
}

#[test]
fn disk_full_named_error_mid_flight() {
    // R9-3: the provider reports 1MB free (below the 64MB watermark) — the
    // download aborts with the NAMED DiskFull error, staging + journal are
    // kept for resume (the journal carries the exact watermark), and a
    // resume with a healthy provider completes byte-exact.
    let body: Vec<u8> = (0..200_000u32).map(|i| (i % 241) as u8).collect();
    let srv = TestServer::start(body.clone());
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let provider: FsProvider = Arc::new(|_| Some(1_000_000));
    let o = DownloadOptions {
        connections: 2,
        free_space: Some(provider),
        ..opts()
    };
    match download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {}) {
        Err(DlError::DiskFull { free_bytes }) => {
            assert_eq!(free_bytes, 1_000_000, "the reading travels named");
        }
        Err(e) => panic!("expected DiskFull, got {e}"),
        Ok(rep) => panic!("a disk-full download must not succeed: {:?}", rep.path),
    }
    assert!(
        srv.requests() > 0,
        "the abort happened mid-download, not before it"
    );
    // The attempt trail names the abort, but an Err return carries no
    // report — the resume-safe handling is asserted through the on-disk
    // journal + watermark below and the successful resume at the end.
    // Resume-safe state: staging AND journal are both still on disk.
    let dir_entries: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        dir_entries.iter().any(|n| n.ends_with(".a72part")),
        "staging kept for resume: {dir_entries:?}"
    );
    let jpath = dir_entries
        .iter()
        .find(|n| n.ends_with(".a72part.journal"))
        .expect("resume journal persisted on the DiskFull abort");
    let j: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join(jpath)).unwrap()).unwrap();
    let watermark: u64 = j["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            s["pos"]
                .as_u64()
                .unwrap_or(0)
                .saturating_sub(s["start"].as_u64().unwrap_or(0))
        })
        .sum();
    assert!(
        watermark <= body.len() as u64,
        "the journal watermark stays within the real bytes ({watermark})"
    );
    // NOTE: with 2 workers one may finish its in-flight chunk between the
    // refusing worker's gate call and the refused flag — the journal then
    // carries THAT honest watermark (never past a written byte). The
    // integrity proof is the resume below: a watermark inconsistent with
    // the staged bytes would assemble zeros and fail the SHA check.
    assert_eq!(j["version"].as_u64(), Some(2), "resumeable v2 journal");
    // Resume with a healthy provider: completes byte-exact (the resume-safety
    // proof), and the trail of THAT attempt names the seam note (none here —
    // healthy readings never note).
    let stop2 = AtomicBool::new(false);
    let healthy: FsProvider = Arc::new(|_| Some(u64::MAX / 2));
    let o2 = DownloadOptions {
        connections: 2,
        free_space: Some(healthy),
        ..opts()
    };
    let rep = download_with_report(&srv.url, dir.path(), &o2, &stop2, &|_| {})
        .expect("resume after disk-full completes");
    assert_eq!(rep.bytes, body.len() as u64);
    assert_eq!(rep.sha256, sha256_hex(&body));
    assert_eq!(std::fs::read(&rep.path).unwrap(), body);
    assert!(
        !rep.attempts
            .iter()
            .any(|a| a.contains("free-space-unknown")),
        "a healthy provider never notes unknown: {:?}",
        rep.attempts
    );
}

#[test]
fn unknown_free_space_warns_once_continues() {
    // R9-3: an unmeasurable answer (None) NEVER fails the download — it
    // warns ONCE per download ("free-space-unknown" note) and the transfer
    // completes byte-exact.
    let body: Vec<u8> = (0..300_000u32).map(|i| (i % 253) as u8).collect();
    let srv = TestServer::start(body.clone());
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let provider: FsProvider = Arc::new(|_| None);
    let o = DownloadOptions {
        connections: 2,
        free_space: Some(provider),
        ..opts()
    };
    let rep = download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {})
        .expect("an unknown free-space reading never fails the download");
    assert_eq!(rep.bytes, body.len() as u64);
    assert_eq!(rep.sha256, sha256_hex(&body));
    let notes = rep
        .attempts
        .iter()
        .filter(|a| a.contains("free-space-unknown"))
        .count();
    assert_eq!(
        notes, 1,
        "exactly ONE free-space-unknown note per download: {:?}",
        rep.attempts
    );
}

#[test]
fn bad_header_rejected() {
    // R9-1 early gate: a CR/LF-carrying header value is refused NAMED before
    // anything starts — no request reaches the server, no staging is created.
    let body = vec![5u8; 100_000];
    let srv = TestServer::start(body);
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        headers: vec![("X-Evil".to_string(), "value\r\ninjected".to_string())],
        ..opts()
    };
    match download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {}) {
        Err(DlError::BadHeader { name }) => assert_eq!(name, "X-Evil"),
        Err(e) => panic!("expected BadHeader, got {e}"),
        Ok(rep) => panic!(
            "an injected header must never start a download: {:?}",
            rep.path
        ),
    }
    assert_eq!(
        srv.requests(),
        0,
        "nothing started — not even the probe reached the server"
    );
    assert!(
        std::fs::read_dir(dir.path()).unwrap().flatten().count() == 0,
        "no staging file was created"
    );
}

// ---------------------------------------------------------------------------
// R9-C3-A cycle-3 additions: R9-7 per-download proxy support and the R9-11
// checkpoint ordering invariant (fsync before journal persist + journal-load
// hardening). The local CONNECT/relay proxy below is a minimal raw std-only
// implementation in the same harness spirit as the servers above. NOTE on
// ureq 2.12.1 behavior (verified in the vendored sources): an http:// origin
// through an HTTP proxy is relayed in ABSOLUTE-FORM request targets (unit.rs
// send_prelude), and CONNECT is issued only for https:// origins (stream.rs).
// The proxy implements BOTH branches; the http:// download exercises the
// absolute-form relay, which is the plain-HTTP analogue of "the proxy
// observed a request naming the origin's host:port".
// ---------------------------------------------------------------------------

/// Minimal raw HTTP proxy handler (test-only, std-only): CONNECT tunneling
/// (https origins) + absolute-form relay (http origins). Records every
/// authority it was asked to reach.
fn handle_proxy_connection(mut client: TcpStream, targets: &Mutex<Vec<String>>) {
    let _ = client.set_read_timeout(Some(Duration::from_secs(10)));
    let head = read_request_head(&mut client);
    let first = head.lines().next().unwrap_or("").to_string();
    let mut it = first.split_whitespace();
    let method = it.next().unwrap_or("").to_string();
    let target = it.next().unwrap_or("").to_string();
    let version = it.next().unwrap_or("HTTP/1.1").to_string();
    if method == "CONNECT" {
        // tunnel branch: acknowledge, dial, then copy both directions
        targets.lock().unwrap().push(target.clone());
        let _ = client.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n");
        let _ = client.flush();
        if let Ok(origin) = TcpStream::connect(target.as_str()) {
            pipe_bidirectional(client, origin);
        }
        return;
    }
    // absolute-form relay branch (http:// origins)
    let Some(rest) = target.strip_prefix("http://") else {
        return;
    };
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    targets.lock().unwrap().push(authority.to_string());
    // rewrite ONLY the request line to origin form; headers travel verbatim
    let head_rest = head.split_once("\r\n").map(|(_, r)| r).unwrap_or("");
    let rewritten = format!("{method} {path} {version}\r\n{head_rest}");
    let Ok(mut origin) = TcpStream::connect(authority) else {
        return;
    };
    if origin.write_all(rewritten.as_bytes()).is_err() {
        return;
    }
    let _ = origin.flush();
    // relay the response back until the origin closes (the test origin
    // always answers Connection: close)
    let mut buf = [0u8; 16384];
    loop {
        match origin.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if client.write_all(&buf[..n]).is_err() {
                    break;
                }
            }
        }
    }
}

/// Bidirectional copy for CONNECT tunnels (two std copy threads).
fn pipe_bidirectional(client: TcpStream, origin: TcpStream) {
    let Ok(mut c2) = client.try_clone() else {
        return;
    };
    let Ok(mut o2) = origin.try_clone() else {
        return;
    };
    let up = std::thread::spawn(move || {
        let _ = std::io::copy(&mut c2, &mut o2);
    });
    let mut client = client;
    let mut origin = origin;
    let _ = std::io::copy(&mut origin, &mut client);
    let _ = up.join();
}

#[test]
fn download_through_local_connect_proxy() {
    // R9-7: the download rides a local raw proxy. The proxy records every
    // authority it was asked for; the assertions prove the proxy was the
    // ONLY route (it observed the origin's host:port and nothing else) and
    // the download itself is byte-exact (probe + chunk GETs all proxied).
    let body: Vec<u8> = (0..300_000u32).map(|i| (i % 249) as u8).collect();
    let (origin_url, _origin_guard) = ct_server(
        Arc::new(body.clone()),
        Some("application/octet-stream"),
        true,
    );
    let origin_authority = origin_url
        .trim_start_matches("http://")
        .trim_end_matches("/file.bin")
        .to_string();

    let targets = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = Arc::clone(&targets);
    let handler: Arc<dyn Fn(TcpStream) + Send + Sync> = Arc::new(move |s: TcpStream| {
        handle_proxy_connection(s, &seen);
    });
    let (listener_url, _proxy_guard) = raw_server(handler);
    let proxy_addr = listener_url.trim_end_matches("/file.bin").to_string();

    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    // expected_sha256: some → no sidecar fetches; the route sees only the
    // origin (probe + chunk GETs).
    let o = DownloadOptions {
        connections: 2,
        proxy_url: Some(proxy_addr),
        expected_sha256: Some(sha256_hex(&body)),
        ..opts()
    };
    let rep = download_with_report(&origin_url, dir.path(), &o, &stop, &|_| {})
        .expect("the download completes through the local proxy");
    assert_eq!(rep.bytes, body.len() as u64);
    assert_eq!(rep.sha256, sha256_hex(&body));
    assert_eq!(
        std::fs::read(&rep.path).unwrap(),
        body,
        "byte-exact through the proxy"
    );
    let observed = targets.lock().unwrap().clone();
    assert!(
        observed.iter().any(|t| t == &origin_authority),
        "the proxy observed the origin's host:port, saw: {observed:?}"
    );
    assert!(
        observed.iter().all(|t| t == &origin_authority),
        "the proxy was the ONLY route (no direct origin contact, no other host), saw: {observed:?}"
    );
}

#[test]
fn proxy_unreachable_fails_fast_named() {
    // R9-7 failure classification: a dead proxy surfaces as
    // "proxy-unreachable" — distinct from origin failures — and fails FAST
    // (the probe's transport branch returns immediately; the proxy error
    // counts toward the retry ladder normally, but a dead proxy never gets
    // a long climb). The origin is never contacted.
    let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let dead_port = dead.local_addr().unwrap().port();
    drop(dead); // the bound port is now dead
    let body = vec![7u8; 1000];
    let srv = TestServer::start(body);
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        proxy_url: Some(format!("http://127.0.0.1:{dead_port}")),
        ..opts()
    };
    let t0 = std::time::Instant::now();
    match download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {}) {
        Err(DlError::Fatal(m)) => {
            assert!(m.contains("proxy-unreachable"), "named failure: {m}");
        }
        Err(e) => panic!("expected Fatal naming proxy-unreachable, got {e}"),
        Ok(rep) => panic!("a dead proxy must not complete: {:?}", rep.path),
    }
    let elapsed = t0.elapsed();
    assert!(elapsed < Duration::from_secs(10), "fails fast: {elapsed:?}");
    assert_eq!(srv.requests(), 0, "the origin was never contacted");
    assert!(
        std::fs::read_dir(dir.path()).unwrap().flatten().count() == 0,
        "no staging was created"
    );
}

#[test]
fn socks_scheme_rejected_named() {
    // R9-7 scheme gate: socks is NOT supported (the socks-proxy feature is
    // not enabled) — refused NAMED before any request (no probe, no
    // staging, no bytes).
    let body = vec![3u8; 50_000];
    let srv = TestServer::start(body);
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        proxy_url: Some("socks5://127.0.0.1:1080".to_string()),
        ..opts()
    };
    match download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {}) {
        Err(DlError::BadProxy { reason }) => {
            assert!(reason.contains("socks"), "named refusal: {reason}");
        }
        Err(e) => panic!("expected BadProxy, got {e}"),
        Ok(rep) => panic!("socks must be refused before any request: {:?}", rep.path),
    }
    assert_eq!(srv.requests(), 0, "nothing started — not even the probe");
    assert!(
        std::fs::read_dir(dir.path()).unwrap().flatten().count() == 0,
        "no staging was created"
    );
}

#[test]
fn proxy_none_default_unchanged() {
    // R9-7 zero-behavior-change law: proxy_url None is the pre-proxy path —
    // a plain download works identically (direct route, byte-exact).
    let body: Vec<u8> = (0..150_000u32).map(|i| (i % 251) as u8).collect();
    let srv = TestServer::start(body.clone());
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    assert!(
        DownloadOptions::default().proxy_url.is_none(),
        "the default is None"
    );
    let o = DownloadOptions {
        proxy_url: None,
        expected_sha256: Some(sha256_hex(&body)),
        ..opts()
    };
    let rep = download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {})
        .expect("proxy_url None keeps the default behavior");
    assert_eq!(rep.bytes, body.len() as u64);
    assert_eq!(rep.sha256, sha256_hex(&body));
    assert_eq!(std::fs::read(&rep.path).unwrap(), body);
}

#[test]
fn journal_tail_beyond_data_ignored_on_load() {
    // R9-11 load-path hardening: a journal whose watermark claims bytes
    // BEYOND the real staged data is truncated to the disk truth with the
    // "journal-tail-beyond-data" attempt-trail note (honest — never
    // silently accepted), and the resume completes byte-exact.
    let body: Vec<u8> = (0..400_000u32).map(|i| (i % 253) as u8).collect();
    let srv = TestServer::start(body.clone());
    let dir = tempfile::tempdir().unwrap();
    // The staged file holds only the FIRST 100_000 bytes; the journal
    // claims pos=150_000 — 50_000 bytes beyond the disk truth.
    let staged = dir.path().join("file.bin.a72part");
    std::fs::write(&staged, &body[..100_000]).unwrap();
    let j = serde_json::json!({
        "url": srv.url,
        "etag": format!("\"srv-{}\"", srv.port()),
        "last_modified": "Mon, 23 Nov 2026 10:00:00 GMT",
        "size": 400000,
        "segments": [{"start": 0, "end": 399999, "pos": 150000}],
        "version": 2
    });
    std::fs::write(dir.path().join("file.bin.a72part.journal"), j.to_string()).unwrap();
    let stop = AtomicBool::new(false);
    let rep = download_with_report(&srv.url, dir.path(), &opts(), &stop, &|_| {})
        .expect("resume after the tail clamp completes");
    assert!(
        rep.attempts
            .iter()
            .any(|a| a.contains("journal-tail-beyond-data")),
        "trail names the truncated tail: {:?}",
        rep.attempts
    );
    assert_eq!(rep.bytes, body.len() as u64);
    assert_eq!(rep.sha256, sha256_hex(&body));
    assert_eq!(
        std::fs::read(&rep.path).unwrap(),
        body,
        "no byte skipped, none fabricated"
    );
}

// ---------------------------------------------------------------------------
// LIVE-RUN L51 finding (R9): /add name must reach the DISK. The display name
// was metadata-only; the file took the URL-derived name. Contract fix: the
// explicit name is the disk name (sanitized like any other file name).
// ---------------------------------------------------------------------------
#[test]
fn explicit_name_becomes_disk_name() {
    // LIVE-RUN L51 finding (R9): /add name must reach the DISK. The display
    // name was metadata-only; the file took the URL-derived name. Contract
    // fix: the explicit name IS the disk name (sanitized like any other).
    let dir = tempfile::tempdir().unwrap();
    let body: Vec<u8> = (0..2048u32).map(|i| (i % 249) as u8).collect();
    let srv = TestServer::start(body.clone());
    let mut o = opts();
    o.expected_sha256 = Some(sha256_hex(&body));
    // Deliberately DIFFERENT from the URL-derived name (TestServer serves
    // /file.bin).
    o.disk_name = Some("user-choice (1).bin".to_string());
    let rep =
        download_with_report(&srv.url, dir.path(), &o, &AtomicBool::new(false), &|_| {}).unwrap();
    assert_eq!(rep.sha256, sha256_hex(&body));
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert!(
        names.iter().any(|n| n == "user-choice (1).bin"),
        "the explicit name must be the on-disk name: {names:?}"
    );
    assert!(
        !names.iter().any(|n| n == "file.bin"),
        "no silent second file under the URL name: {names:?}"
    );
}
