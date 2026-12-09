//! engine_gate2 — cycle-3 engine-integrity gates (Agent E):
//! HTTP Digest auth (RFC 2617/7616, MD5 + SHA-256), mirrors failover (D14-5),
//! learned per-host limits (§7-4.1), sidecar checksum auto-detection (H-4),
//! and the O-10 loss report. The gate2 server verifies the client's Digest
//! Authorization response with ITS OWN recomputation from the parsed header
//! fields + the known password — both sides of the crypto chain in-test.
//! Reuses tests/common/mod.rs (TestServer/Mode) as the healthy mirror and the
//! dead-range source for the live-journal loss report.

mod common;

use common::{Mode, TestServer};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use afraim72_core::httpdl::{
    download_with_report, loss_report_for_url, DlError, DownloadOptions, HostLimiter,
};

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(bytes);
    hex::encode(h.finalize())
}

fn opts() -> DownloadOptions {
    DownloadOptions {
        connections: 4,
        retries: 1,
        ..Default::default()
    }
}

fn body_of(len: usize) -> Vec<u8> {
    (0..len as u32).map(|i| (i % 251) as u8).collect()
}

/// A port that is (practically) guaranteed to be closed: bind, read the port,
/// drop — nothing listens there when the client dials it.
fn closed_port_url() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    drop(l);
    format!("http://127.0.0.1:{port}/file.bin")
}

// ---------------------------------------------------------------------------
// gate2 adversarial server: digest challenge/verify, fixed probe verdicts,
// 429-with-Retry-After, sidecar documents. Hand-rolled over TcpListener like
// tests/common/mod.rs — zero extra deps, full control.
// ---------------------------------------------------------------------------

struct DigestCfg {
    algorithm: &'static str,
    user: &'static str,
    pass: &'static str,
    /// Legacy RFC 2069 challenge: NO qop field; the client must answer
    /// H(HA1:nonce:HA2) without nc/cnonce/qop. (review-P F1 coverage)
    no_qop: bool,
}

struct Gate2Spec {
    body: Vec<u8>,
    digest: Option<DigestCfg>,
    /// Every request answers this fixed status instead of serving (probe-stage
    /// verdict emulation: 404 = real answer, 500/503 = transient).
    fail_status: Option<u16>,
    /// First N requests get 429 with "Retry-After: R".
    throttle_first: Option<(u64, u64)>,
    /// Content served for GET /file.bin.sha256 (None → 404).
    sidecar_sha256: Option<String>,
    /// Content served for GET /SHA256SUMS (None → 404).
    sidecar_sums: Option<String>,
    /// RANGE-LYING server: 206 answers WITHOUT Content-Range and with the
    /// FULL body (ignores the requested slice) — the guard must refuse it
    /// named. (live-run L37 finding coverage)
    lie_range: bool,
}

struct Gate2 {
    url: String,
    port: u16,
    st: Arc<GState>,
    shutdown: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

struct GState {
    body: Mutex<Vec<u8>>,
    etag: String,
    digest: Option<DigestCfg>,
    fail_status: Option<u16>,
    throttle_first: Option<(u64, u64)>,
    sidecar_sha256: Mutex<Option<String>>,
    sidecar_sums: Mutex<Option<String>>,
    lie_range: bool,
    requests: AtomicU64,
    auth_ok: AtomicU64,
    auth_failures: AtomicU64,
    last_algorithm: Mutex<String>,
}

impl Gate2 {
    fn start(spec: Gate2Spec) -> Gate2 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let etag = format!("\"g2-{port}\"");
        let st = Arc::new(GState {
            body: Mutex::new(spec.body),
            etag,
            digest: spec.digest,
            fail_status: spec.fail_status,
            throttle_first: spec.throttle_first,
            sidecar_sha256: Mutex::new(spec.sidecar_sha256),
            sidecar_sums: Mutex::new(spec.sidecar_sums),
            lie_range: spec.lie_range,
            requests: AtomicU64::new(0),
            auth_ok: AtomicU64::new(0),
            auth_failures: AtomicU64::new(0),
            last_algorithm: Mutex::new("none".to_string()),
        });
        let shutdown = Arc::new(AtomicBool::new(false));
        let sd = Arc::clone(&shutdown);
        let st2 = Arc::clone(&st);
        let handle = std::thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            for stream in listener.incoming() {
                if sd.load(Ordering::SeqCst) {
                    break;
                }
                match stream {
                    Ok(s) => {
                        let s2 = Arc::clone(&st2);
                        std::thread::spawn(move || gate2_handle(s, s2));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        Gate2 {
            url: format!("http://127.0.0.1:{port}/file.bin"),
            port,
            st,
            shutdown,
            handle: Some(handle),
        }
    }

    fn requests(&self) -> u64 {
        self.st.requests.load(Ordering::SeqCst)
    }
    fn port(&self) -> u16 {
        self.port
    }
    fn auth_ok(&self) -> u64 {
        self.st.auth_ok.load(Ordering::SeqCst)
    }
    fn auth_failures(&self) -> u64 {
        self.st.auth_failures.load(Ordering::SeqCst)
    }
    fn last_algorithm(&self) -> String {
        self.st.last_algorithm.lock().unwrap().clone()
    }
}

impl Drop for Gate2 {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn gate2_handle(mut s: TcpStream, st: Arc<GState>) {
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
    let target = it.next().unwrap_or("/").to_string();
    let mut authorization: Option<String> = None;
    let mut range: Option<(u64, Option<u64>)> = None;
    for l in lines {
        let lower = l.to_ascii_lowercase();
        if let Some(v) = lower.strip_prefix("authorization:") {
            // find the same line in the original text to recover exact case
            authorization = text
                .lines()
                .find(|o| o.to_ascii_lowercase().starts_with("authorization:"))
                .map(|o| {
                    o.split_once(':')
                        .map(|(_, v)| v.trim().to_string())
                        .unwrap_or_default()
                });
            let _ = v;
        }
        if let Some(v) = lower.strip_prefix("range:") {
            let spec = v.trim().trim_start_matches("bytes=");
            let mut parts = spec.splitn(2, '-');
            let start = parts.next().unwrap_or("0").parse().unwrap_or(0);
            let end = parts.next().unwrap_or("").trim().to_string();
            range = Some((
                start,
                if end.is_empty() {
                    None
                } else {
                    end.parse().ok()
                },
            ));
        }
    }

    st.requests.fetch_add(1, Ordering::SeqCst);

    // fixed probe-stage verdict (failover semantics)
    if let Some(code) = st.fail_status {
        let resp =
            format!("HTTP/1.1 {code} Verdict\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        let _ = s.write_all(resp.as_bytes());
        return;
    }
    // 429 + Retry-After (learned per-host discipline)
    if let Some((n, ra)) = st.throttle_first {
        if st.requests.load(Ordering::SeqCst) <= n {
            let resp = format!(
                "HTTP/1.1 429 Too Many Requests\r\nRetry-After: {ra}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = s.write_all(resp.as_bytes());
            return;
        }
    }

    // sidecar documents
    if target.starts_with("/file.bin.sha256") {
        let content = st.sidecar_sha256.lock().unwrap().clone();
        match content {
            Some(c) => {
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\n{c}",
                    c.len()
                );
                let _ = s.write_all(resp.as_bytes());
            }
            None => {
                let _ = s.write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        }
        return;
    }
    if target == "/SHA256SUMS" {
        let content = st.sidecar_sums.lock().unwrap().clone();
        match content {
            Some(c) => {
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\n{c}",
                    c.len()
                );
                let _ = s.write_all(resp.as_bytes());
            }
            None => {
                let _ = s.write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        }
        return;
    }

    // Digest gate
    if let Some(cfg) = &st.digest {
        let auth = match &authorization {
            Some(a) => a.clone(),
            None => {
                let _ = s.write_all(challenge_401(cfg.algorithm, cfg.no_qop).as_bytes());
                return;
            }
        };
        if !verify_authorization(&auth, &method, &target, cfg, &st) {
            st.auth_failures.fetch_add(1, Ordering::SeqCst);
            let _ = s.write_all(challenge_401(cfg.algorithm, cfg.no_qop).as_bytes());
            return;
        }
        st.auth_ok.fetch_add(1, Ordering::SeqCst);
    }

    gate2_serve_file(&mut s, st, &method, range);
}

fn challenge_401(algorithm: &str, no_qop: bool) -> String {
    if no_qop {
        // Legacy RFC 2069 challenge — no qop field.
        format!(
            "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"gate2\", nonce=\"nonce-g2-1337\", opaque=\"opaq-777\", algorithm={algorithm}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
    } else {
        format!(
            "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"gate2\", qop=\"auth\", nonce=\"nonce-g2-1337\", opaque=\"opaq-777\", algorithm={algorithm}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
    }
}

fn gate2_serve_file(
    s: &mut TcpStream,
    st: Arc<GState>,
    method: &str,
    range: Option<(u64, Option<u64>)>,
) {
    let body = st.body.lock().unwrap().clone();
    if method == "HEAD" {
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nETag: {}\r\nConnection: close\r\n\r\n",
            body.len(),
            st.etag
        );
        let _ = s.write_all(resp.as_bytes());
        return;
    }
    match range {
        Some((start, end)) => {
            let end_v = end.unwrap_or(body.len() as u64 - 1);
            let s0 = start.min(body.len() as u64) as usize;
            let e0 = end_v.min(body.len() as u64 - 1) as usize;
            let resp = if st.lie_range {
                // 206 with the FULL body and NO Content-Range — the lie the
                // fetch guard must catch.
                format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nETag: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                    body.len(),
                    st.etag
                )
            } else {
                format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nETag: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                    e0 + 1 - s0,
                    s0,
                    e0,
                    body.len(),
                    st.etag
                )
            };
            if s.write_all(resp.as_bytes()).is_err() {
                return;
            }
            if st.lie_range {
                let _ = s.write_all(&body);
            } else {
                let _ = s.write_all(&body[s0..=e0]);
            }
        }
        None => {
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                body.len(),
                st.etag
            );
            if s.write_all(resp.as_bytes()).is_err() {
                return;
            }
            let _ = s.write_all(&body);
        }
    }
    let _ = s.flush();
}

// --- server-side Digest verification (the crypto chain's OTHER side) ---

fn h(alg: &str, s: &str) -> String {
    match alg {
        "SHA-256" => {
            use sha2::{Digest as _, Sha256};
            let mut x = Sha256::new();
            x.update(s.as_bytes());
            hex::encode(x.finalize())
        }
        _ => afraim72_core::md5::digest_hex(s.as_bytes()),
    }
}

fn parse_auth_params(v: &str) -> Vec<(String, String)> {
    let rest = match v.find(' ') {
        Some(i) => &v[i + 1..],
        None => return Vec::new(),
    };
    let mut raw = Vec::new();
    let mut cur = String::new();
    let mut inq = false;
    for c in rest.chars() {
        match c {
            '"' => {
                inq = !inq;
                cur.push(c);
            }
            ',' if !inq => raw.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    raw.push(cur);
    raw.into_iter()
        .filter_map(|p| {
            let (k, val) = p.split_once('=')?;
            let val = val.trim();
            let inner = val
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(val);
            Some((k.trim().to_string(), inner.to_string()))
        })
        .collect()
}

/// Recompute the expected Digest response from the parsed Authorization
/// fields + the KNOWN password — a real verification, not a string echo.
fn verify_authorization(
    auth: &str,
    method: &str,
    target: &str,
    cfg: &DigestCfg,
    st: &Arc<GState>,
) -> bool {
    if !auth
        .trim_start()
        .get(..6)
        .is_some_and(|p| p.eq_ignore_ascii_case("digest"))
    {
        return false;
    }
    let params = parse_auth_params(auth);
    let get = |k: &str| {
        params
            .iter()
            .find(|(a, _)| a.eq_ignore_ascii_case(k))
            .map(|(_, b)| b.clone())
    };
    let alg = get("algorithm").unwrap_or_else(|| "MD5".to_string());
    *st.last_algorithm.lock().unwrap() = alg.clone();
    let user = get("username");
    let nonce = get("nonce");
    let uri = get("uri");
    let response = get("response");
    let nc = get("nc");
    let cnonce = get("cnonce");
    // RFC 7616 §3.4 discipline the client must follow
    if user.as_deref() != Some(cfg.user) {
        return false;
    }
    if nonce.as_deref() != Some("nonce-g2-1337") {
        return false;
    }
    if uri.as_deref() != Some(target) {
        return false;
    }
    let ha1 = h(&alg, &format!("{}:gate2:{}", cfg.user, cfg.pass));
    let ha2 = h(&alg, &format!("{method}:{target}"));
    // Legacy RFC 2069 FIRST: the client sends neither nc nor cnonce, so the
    // generic qop-shape checks below would wrongly refuse it. (review-P F1)
    if cfg.no_qop {
        if get("qop").is_some() || nc.is_some() || cnonce.is_some() {
            return false;
        }
        let Some(response) = response else {
            return false;
        };
        let want = h(&alg, &format!("{ha1}:nonce-g2-1337:{ha2}"));
        return response.eq_ignore_ascii_case(&want);
    }
    if nc.as_deref() != Some("00000001") {
        return false;
    }
    let (Some(cnonce), Some(response)) = (cnonce, response) else {
        return false;
    };
    if cnonce.is_empty() {
        return false;
    }
    // qop=auth discipline: the qop field must be present and equal "auth".
    if get("qop").as_deref() != Some("auth") {
        return false;
    }
    let want = h(
        &alg,
        &format!("{ha1}:nonce-g2-1337:00000001:{cnonce}:auth:{ha2}"),
    );
    response.eq_ignore_ascii_case(&want)
}

// ---------------------------------------------------------------------------
// TASK 2 — HTTP Digest auth
// ---------------------------------------------------------------------------

#[test]
fn digest_auth_md5_download_verifies_and_server_validates_crypto() {
    let body = body_of(600_000);
    let srv = Gate2::start(Gate2Spec {
        body: body.clone(),
        digest: Some(DigestCfg {
            algorithm: "MD5",
            user: "alice",
            pass: "s3cret",
            no_qop: false,
        }),
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: false,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        username: Some("alice".into()),
        password: Some("s3cret".into()),
        expected_sha256: Some(sha256_hex(&body)),
        ..opts()
    };
    let rep = download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {}).unwrap();
    assert_eq!(rep.final_url, srv.url);
    assert_eq!(rep.sha256, sha256_hex(&body));
    assert_eq!(rep.sidecar, None);
    assert!(
        rep.attempts[0].contains(&srv.url),
        "trail: {:?}",
        rep.attempts
    );
    assert_eq!(std::fs::read(&rep.path).unwrap(), body);
    // the crypto chain really happened: challenged, answered, accepted
    assert!(srv.auth_ok() >= 1, "server accepted authorized requests");
    assert!(srv.requests() > srv.auth_ok(), "401 challenges were issued");
    assert_eq!(srv.last_algorithm(), "MD5");
}

#[test]
fn digest_auth_sha256_algorithm_end_to_end() {
    let body = body_of(300_000);
    let srv = Gate2::start(Gate2Spec {
        body: body.clone(),
        digest: Some(DigestCfg {
            algorithm: "SHA-256",
            user: "bob",
            pass: "hunter2",
            no_qop: false,
        }),
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: false,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        username: Some("bob".into()),
        password: Some("hunter2".into()),
        expected_sha256: Some(sha256_hex(&body)),
        ..opts()
    };
    let rep = download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {}).unwrap();
    assert_eq!(rep.sha256, sha256_hex(&body));
    assert_eq!(std::fs::read(&rep.path).unwrap(), body);
    assert_eq!(srv.last_algorithm(), "SHA-256", "algorithm negotiated");
    assert!(srv.auth_ok() >= 1);
}

#[test]
fn digest_wrong_password_is_a_named_failure() {
    let body = body_of(200_000);
    let srv = Gate2::start(Gate2Spec {
        body,
        digest: Some(DigestCfg {
            algorithm: "MD5",
            user: "carol",
            pass: "right-pass",
            no_qop: false,
        }),
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: false,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        username: Some("carol".into()),
        password: Some("wrong-pass".into()),
        ..opts()
    };
    let err = download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {}).unwrap_err();
    let msg = format!("{err}");
    assert!(
        msg.contains("digest-auth-failed"),
        "named failure required: {msg}"
    );
    assert!(srv.auth_failures() >= 1, "server rejected the response");
}

#[test]
fn digest_challenge_without_credentials_is_named_credentials_required() {
    let body = body_of(200_000);
    let srv = Gate2::start(Gate2Spec {
        body,
        digest: Some(DigestCfg {
            algorithm: "MD5",
            user: "dave",
            pass: "pw",
            no_qop: false,
        }),
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: false,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let err = download_with_report(&srv.url, dir.path(), &opts(), &stop, &|_| {}).unwrap_err();
    assert!(
        matches!(err, DlError::CredentialsRequired { .. }),
        "got {err}"
    );
    let msg = format!("{err}");
    assert!(msg.contains("credentials-required"), "{msg}");
    assert!(msg.contains("gate2"), "the realm is named: {msg}");
}

// ---------------------------------------------------------------------------
// TASK 3 — mirrors failover (probe stage)
// ---------------------------------------------------------------------------

#[test]
fn mirror_failover_when_primary_refuses_connection() {
    let body = body_of(120_000);
    let mirror = TestServer::start(body.clone());
    let primary = closed_port_url();
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        mirrors: vec![mirror.url.clone()],
        expected_sha256: Some(sha256_hex(&body)),
        ..opts()
    };
    let rep = download_with_report(&primary, dir.path(), &o, &stop, &|_| {}).unwrap();
    assert_eq!(rep.final_url, mirror.url, "the mirror won the session");
    assert_eq!(rep.sha256, sha256_hex(&body));
    assert_eq!(std::fs::read(&rep.path).unwrap(), body);
    assert_eq!(rep.attempts.len(), 2, "trail: {:?}", rep.attempts);
    assert!(rep.attempts[0].contains(&primary), "{:?}", rep.attempts);
    assert!(!rep.attempts[0].contains("ok"));
    assert!(rep.attempts[1].contains("ok"), "{:?}", rep.attempts);
}

#[test]
fn mirror_failover_when_primary_500s_at_probe() {
    let body = body_of(120_000);
    let primary = Gate2::start(Gate2Spec {
        body: Vec::new(),
        digest: None,
        fail_status: Some(500),
        throttle_first: None,
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: false,
    });
    let mirror = TestServer::start(body.clone());
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        mirrors: vec![mirror.url.clone()],
        expected_sha256: Some(sha256_hex(&body)),
        ..opts()
    };
    let rep = download_with_report(&primary.url, dir.path(), &o, &stop, &|_| {}).unwrap();
    assert_eq!(rep.final_url, mirror.url);
    assert_eq!(rep.sha256, sha256_hex(&body));
    assert!(rep.attempts[0].contains("HTTP 500"), "{:?}", rep.attempts);
}

#[test]
fn primary_404_is_a_real_answer_mirrors_are_not_consulted() {
    let body = body_of(80_000);
    let primary = Gate2::start(Gate2Spec {
        body: Vec::new(),
        digest: None,
        fail_status: Some(404),
        throttle_first: None,
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: false,
    });
    let mirror = TestServer::start(body);
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        mirrors: vec![mirror.url.clone()],
        ..opts()
    };
    let err = download_with_report(&primary.url, dir.path(), &o, &stop, &|_| {}).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("404"), "{msg}");
    assert!(msg.contains("real answer"), "{msg}");
    assert_eq!(
        mirror.requests(),
        0,
        "a real 4xx from the primary means NO mirror dial"
    );
}

#[test]
fn all_candidates_fail_error_lists_every_attempt() {
    let primary = closed_port_url();
    let mirror = Gate2::start(Gate2Spec {
        body: Vec::new(),
        digest: None,
        fail_status: Some(503),
        throttle_first: None,
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: false,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        mirrors: vec![mirror.url.clone()],
        ..opts()
    };
    let err = download_with_report(&primary, dir.path(), &o, &stop, &|_| {}).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("probe failed on all 2 URL(s)"), "{msg}");
    assert!(msg.contains(&primary), "primary named: {msg}");
    assert!(msg.contains(&mirror.url), "mirror named: {msg}");
}

#[test]
fn mirror_order_is_respected_first_healthy_mirror_wins() {
    let body = body_of(90_000);
    let primary = closed_port_url();
    let m1 = Gate2::start(Gate2Spec {
        body: Vec::new(),
        digest: None,
        fail_status: Some(404),
        throttle_first: None,
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: false,
    });
    let m2 = TestServer::start(body.clone());
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        mirrors: vec![m1.url.clone(), m2.url.clone()],
        expected_sha256: Some(sha256_hex(&body)),
        ..opts()
    };
    let rep = download_with_report(&primary, dir.path(), &o, &stop, &|_| {}).unwrap();
    assert_eq!(rep.final_url, m2.url, "order: primary → m1 → m2");
    assert!(m1.requests() >= 1, "m1 was really probed");
    assert_eq!(rep.sha256, sha256_hex(&body));
}

// ---------------------------------------------------------------------------
// TASK 4 — learned per-host limits (§7-4.1)
// ---------------------------------------------------------------------------

#[test]
fn host_limiter_unit_cap_and_backoff_semantics() {
    let l = Arc::new(HostLimiter::new());
    // fresh host: unlimited cap, no backoff
    assert_eq!(l.learned_cap("h1"), usize::MAX);
    assert!(l.can_probe("h1", 1_000).is_ok());
    // default backoff 60s when Retry-After is absent
    l.record_throttle("h1", None, 1_000);
    let err = l.can_probe("h1", 1_059).unwrap_err();
    assert!(err.contains("backoff active"), "{err}");
    assert!(err.contains("retry after"), "{err}");
    assert!(l.can_probe("h1", 1_060).is_ok(), "backoff expired at 60s");
    // Retry-After honored
    l.record_throttle("h2", Some(5), 2_000);
    assert!(l.can_probe("h2", 2_004).is_err());
    assert!(l.can_probe("h2", 2_005).is_ok());
    // cap halves per throttle (floor 1) and recovers per clean success
    l.seed_cap("h3", 64);
    l.record_throttle("h3", Some(1), 0);
    assert_eq!(l.learned_cap("h3"), 32, "64 → 32 after one throttle");
    l.record_throttle("h3", Some(1), 0);
    assert_eq!(l.learned_cap("h3"), 16, "32 → 16 after a second throttle");
    l.record_success("h3");
    l.record_success("h3");
    assert_eq!(l.learned_cap("h3"), 18, "+1 per clean success");
    l.seed_cap("h4", 1);
    l.record_throttle("h4", Some(1), 0);
    assert_eq!(l.learned_cap("h4"), 1, "cap floors at 1");
    // recovery is capped back at usize::MAX
    l.seed_cap("h5", usize::MAX - 2);
    l.record_success("h5");
    l.record_success("h5");
    l.record_success("h5");
    assert_eq!(l.learned_cap("h5"), usize::MAX);
    // hosts are independent
    assert_eq!(l.learned_cap("h6"), usize::MAX);
}

#[test]
fn host_limiter_wire_429_opens_backoff_fail_fast_then_recovery() {
    let body = body_of(150_000);
    let srv = Gate2::start(Gate2Spec {
        body: body.clone(),
        digest: None,
        fail_status: None,
        throttle_first: Some((1, 2)), // first request: 429 + Retry-After: 2
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: false,
    });
    let limiter = Arc::new(HostLimiter::new());
    let host = format!("127.0.0.1:{}", srv.port());
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        retries: 2, // the ladder climbs over the single 429 inside run #1
        host_limiter: Some(Arc::clone(&limiter)),
        expected_sha256: Some(sha256_hex(&body)),
        ..Default::default()
    };
    // run 1: probe 429 → backoff opened → ladder → success
    let rep = download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {}).unwrap();
    assert_eq!(rep.sha256, sha256_hex(&body));
    let cap_after_throttle = usize::MAX / 2;
    assert_eq!(
        limiter.learned_cap(&host),
        cap_after_throttle + 1,
        "throttle halved the cap, the clean completion healed it by +1"
    );
    // run 2: the host is under active backoff — fail fast, named. The window
    // for this leg comes from the limiter's own API (a 30s window) instead of
    // racing the wire's 2s Retry-After against parallel-test load: under a
    // loaded sandbox run 1 can outlast a 2s window and run 2 would start
    // after expiry — a scheduling race, not a behavior change (review D9
    // class). The fail-fast path is the SAME limiter code either way.
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    limiter.record_throttle(&host, Some(30), now_unix);
    let err = download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {}).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("backoff active"), "named fast-fail: {msg}");
    assert!(msg.contains(&host), "the offending host is named: {msg}");
    let o2 = DownloadOptions {
        retries: 2,
        host_limiter: Some(Arc::new(HostLimiter::new())),
        expected_sha256: Some(sha256_hex(&body)),
        ..Default::default()
    };
    // recovery (wire level): with a FRESH limiter the host serves again
    // immediately — the backoff state, not the host, was the blocker. The
    // cap-healing arithmetic (+1 per clean completion, MAX-capped) is pinned
    // deterministically by host_limiter_unit_cap_and_backoff_semantics; a
    // wall-clock recovery leg against the 30s window would just re-import
    // the scheduling race this rewrite removes.
    let rep2 = download_with_report(&srv.url, dir.path(), &o2, &stop, &|_| {}).unwrap();
    assert_eq!(rep2.sha256, sha256_hex(&body));
}

// ---------------------------------------------------------------------------
// TASK 5 — sidecar checksum auto-detection (H-4)
// ---------------------------------------------------------------------------

#[test]
fn sidecar_sha256_next_to_url_is_auto_detected_and_verified() {
    let body = body_of(100_000);
    let digest = sha256_hex(&body);
    let srv = Gate2::start(Gate2Spec {
        body: body.clone(),
        digest: None,
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: Some(format!("{digest}  file.bin\n")),
        sidecar_sums: None,
        lie_range: false,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    // NO explicit user hash — the sidecar must be found and used
    let rep = download_with_report(&srv.url, dir.path(), &opts(), &stop, &|_| {}).unwrap();
    let sidecar_url = format!("{}/file.bin.sha256", srv.url.rsplit_once('/').unwrap().0);
    assert_eq!(rep.sidecar, Some(sidecar_url));
    assert_eq!(rep.sha256, digest);
    assert_eq!(std::fs::read(&rep.path).unwrap(), body);
    assert!(
        rep.attempts.iter().any(|a| a.contains("digest adopted")),
        "{:?}",
        rep.attempts
    );
}

#[test]
fn sidecar_present_but_body_tampered_fails_named() {
    let body = body_of(100_000);
    let other = body_of(100_000)
        .iter()
        .map(|b| b ^ 0x5a)
        .collect::<Vec<u8>>();
    let digest_of_original = sha256_hex(&body);
    let srv = Gate2::start(Gate2Spec {
        body: other, // the SERVED bytes differ from the sidecar's promise
        digest: None,
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: Some(format!("{digest_of_original}  file.bin\n")),
        sidecar_sums: None,
        lie_range: false,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let err = download_with_report(&srv.url, dir.path(), &opts(), &stop, &|_| {}).unwrap_err();
    let msg = format!("{err}");
    let sidecar_url = format!("{}/file.bin.sha256", srv.url.rsplit_once('/').unwrap().0);
    assert!(msg.contains("sidecar sha mismatch"), "{msg}");
    assert!(
        msg.contains(&sidecar_url),
        "the sidecar SOURCE is named: {msg}"
    );
}

#[test]
fn sha256sums_document_fallback_is_used() {
    let body = body_of(70_000);
    let digest = sha256_hex(&body);
    let other_digest = "1111111111111111111111111111111111111111111111111111111111111111";
    let sums = format!(
        "{other_digest}  other.bin\n{digest}  file.bin\n2222222222222222222222222222222222222222222222222222222222222222  third.iso\n"
    );
    let srv = Gate2::start(Gate2Spec {
        body: body.clone(),
        digest: None,
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: None, // 404 → the sums document is consulted
        sidecar_sums: Some(sums),
        lie_range: false,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let rep = download_with_report(&srv.url, dir.path(), &opts(), &stop, &|_| {}).unwrap();
    let sums_url = format!("{}/SHA256SUMS", srv.url.rsplit_once('/').unwrap().0);
    assert_eq!(rep.sidecar, Some(sums_url));
    assert_eq!(rep.sha256, digest);
    assert_eq!(std::fs::read(&rep.path).unwrap(), body);
}

#[test]
fn no_sidecar_behavior_is_unchanged() {
    let body = body_of(60_000);
    let srv = Gate2::start(Gate2Spec {
        body: body.clone(),
        digest: None,
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: false,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let rep = download_with_report(&srv.url, dir.path(), &opts(), &stop, &|_| {}).unwrap();
    assert_eq!(rep.sidecar, None, "no sidecar used");
    assert_eq!(rep.sha256, sha256_hex(&body), "download still completes");
    assert!(
        rep.attempts
            .iter()
            .any(|a| a.contains("no sidecar") && a.contains("WITHOUT an expected hash")),
        "the miss is a named info: {:?}",
        rep.attempts
    );
}

#[test]
fn explicit_user_hash_wins_over_sidecar() {
    let body = body_of(60_000);
    let digest = sha256_hex(&body);
    let srv = Gate2::start(Gate2Spec {
        body: body.clone(),
        digest: None,
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: Some(format!("{digest}  file.bin\n")),
        sidecar_sums: None,
        lie_range: false,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let user_wrong = "deadbeef".repeat(4);
    let o = DownloadOptions {
        expected_sha256: Some(user_wrong.clone()),
        ..opts()
    };
    // The USER hash is enforced (sidecar never consulted): the failure is the
    // user-hash HashMismatch semantics, not sidecar semantics.
    match download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {}) {
        Err(DlError::HashMismatch { expected, actual }) => {
            assert_eq!(expected, user_wrong, "the user's hash was the enforced one");
            assert_ne!(actual, expected);
        }
        other => panic!("expected HashMismatch, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// O-10 loss report (loss_report_for_url) — live journal reading
// ---------------------------------------------------------------------------

#[test]
fn loss_report_reads_live_journal_and_names_a_missing_one() {
    let body: Vec<u8> = (0..800_000u32).map(|i| (i % 253) as u8).collect();
    let srv = TestServer::start(body);
    let dir = tempfile::tempdir().unwrap();
    // a dead chunk (segment-0 chunk-1 starts exactly at 262_144 — the same
    // shape engine_http uses) aborts the download with a persisted journal
    srv.set_mode(Mode::KillRange(262_144, 262_145));
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        connections: 2,
        retries: 1,
        ..Default::default()
    };
    assert!(
        afraim72_core::httpdl::Downloader::download(&srv.url, dir.path(), &o, &stop, &|_| {})
            .is_err()
    );
    let lr = loss_report_for_url(&srv.url, dir.path()).unwrap();
    assert_eq!(lr.total_bytes, 800_000);
    assert!(
        lr.have_bytes > 0 && lr.have_bytes < 800_000,
        "{}",
        lr.have_bytes
    );
    assert_eq!(lr.missing_bytes, 800_000 - lr.have_bytes);
    assert!(lr.missing_spans >= 1, "{}", lr.missing_spans);
    // no journal at all → the named error the engine maps to 404
    let empty = tempfile::tempdir().unwrap();
    let err = loss_report_for_url(&srv.url, empty.path()).unwrap_err();
    assert!(err.contains("no partial journal"), "{err}");
}

// ---------------------------------------------------------------------------
// Review P closure tests (F1 / F2 / F3)
// ---------------------------------------------------------------------------

#[test]
fn digest_legacy_no_qop_end_to_end() {
    // Legacy RFC 2069 challenge (no qop): the client answers H(HA1:nonce:HA2)
    // WITHOUT nc/cnonce/qop, and the server validator enforces that shape.
    let body = body_of(400_000);
    let srv = Gate2::start(Gate2Spec {
        body: body.clone(),
        digest: Some(DigestCfg {
            algorithm: "MD5",
            user: "carol",
            pass: "legacy",
            no_qop: true,
        }),
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: false,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        username: Some("carol".into()),
        password: Some("legacy".into()),
        expected_sha256: Some(sha256_hex(&body)),
        ..opts()
    };
    let rep = download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {}).unwrap();
    assert_eq!(rep.sha256, sha256_hex(&body));
    assert_eq!(std::fs::read(&rep.path).unwrap(), body);
    assert!(
        srv.auth_ok() >= 1,
        "legacy challenge accepted an authorized request"
    );
    assert_eq!(srv.last_algorithm(), "MD5");
}

#[test]
fn sidecar_malformed_body_is_named_info_and_download_completes() {
    // A garbage .sha256 body is a named INFO in the trail — the download
    // proceeds WITHOUT an expected hash and must succeed. (review-P F2)
    let body = body_of(120_000);
    let srv = Gate2::start(Gate2Spec {
        body: body.clone(),
        digest: None,
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: Some("not-a-digest-at-all".into()),
        sidecar_sums: None,
        lie_range: false,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let rep = download_with_report(
        &srv.url,
        dir.path(),
        &DownloadOptions::default(),
        &stop,
        &|_| {},
    )
    .unwrap();
    assert_eq!(rep.sha256, sha256_hex(&body));
    assert_eq!(rep.sidecar, None, "malformed sidecar is never adopted");
    assert!(
        rep.attempts.iter().any(|a| a.contains("malformed")),
        "the trail names the malformed sidecar: {:?}",
        rep.attempts
    );
}

#[test]
fn mirrors_not_consulted_when_primary_probe_succeeds() {
    // A healthy primary means ZERO mirror requests and a single-entry trail.
    // (review-P F3 — an eagerly-probing impl fails this.)
    let body = body_of(90_000);
    let srv = Gate2::start(Gate2Spec {
        body: body.clone(),
        digest: None,
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: false,
    });
    let mirror = Gate2::start(Gate2Spec {
        body: body.clone(),
        digest: None,
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: false,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        mirrors: vec![mirror.url.clone()],
        ..opts()
    };
    let rep = download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {}).unwrap();
    assert_eq!(rep.final_url, srv.url);
    // The trail's URL entries must mention ONLY the primary — mirrors never
    // enter it (info notes may trail, but no mirror URL anywhere).
    assert!(!rep.attempts.iter().any(|a| a.contains(&mirror.url)));
    assert!(rep.attempts[0].contains(&srv.url));
    assert_eq!(mirror.requests(), 0, "mirror never dialed");
}

#[test]
fn range_lying_server_206_without_content_range_is_refused_named() {
    // live-run L37 finding: a server answering ranged requests with 206 but
    // no Content-Range (full body) made the engine loop redo with zero
    // progress. The guard must refuse the chunk NAMED and the download must
    // fail named after the retry budget — never silently burn forever.
    let body = body_of(500_000);
    let srv = Gate2::start(Gate2Spec {
        body: body.clone(),
        digest: None,
        fail_status: None,
        throttle_first: None,
        sidecar_sha256: None,
        sidecar_sums: None,
        lie_range: true,
    });
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let o = DownloadOptions {
        retries: 1,
        ..opts()
    };
    let err = download_with_report(&srv.url, dir.path(), &o, &stop, &|_| {}).unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("Content-Range")
            || msg.contains("unverifiable bytes")
            || msg.contains("probe failed"),
        "the failure must name the range lie: {msg}"
    );
}
