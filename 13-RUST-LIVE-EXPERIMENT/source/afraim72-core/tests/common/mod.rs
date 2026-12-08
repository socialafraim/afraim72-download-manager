//! Adversarial HTTP test server (8-MASTER §7-4.2 — engine_gate basis):
//! throttle / drops / no-range / 416 / 429 / changed-file / one-shot. Hand-rolled
//! over TcpListener for full control, zero extra deps.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[allow(dead_code)]
pub struct TestServer {
    pub url: String,
    port: u16,
    state: Arc<ServerState>,
    handle: Option<std::thread::JoinHandle<()>>,
    shutdown: Arc<std::sync::atomic::AtomicBool>,
}

#[derive(Default)]
struct ServerState {
    etag: Mutex<Option<String>>,
    body: Mutex<Vec<u8>>,
    requests: AtomicU64,
    if_range_hits: AtomicU64,
    mode: Mutex<Mode>,
}

#[derive(Default, Clone, PartialEq)]
#[allow(dead_code)]
pub enum Mode {
    #[default]
    Normal,
    NoRanges,
    DropMidway(usize),      // drop connection after N bytes served
    RateLimitFirst(u64),    // first N requests get 429
    NeverHead,              // HEAD → 405 (engine must fall back to GET-range)
    UnauthorizedFirst(u64), // first N requests get 403
    SlowBytes(usize, u64),  // serve in K-byte chunks sleeping µs after each
    KillRange(u64, u64),    // ranged requests starting inside [from,to) drop at 10KB
}

#[allow(dead_code)]
impl TestServer {
    pub fn start(body: Vec<u8>) -> TestServer {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let state = Arc::new(ServerState {
            etag: Mutex::new(Some(format!("\"srv-{port}\""))),
            body: Mutex::new(body),
            ..Default::default()
        });
        let shutdown = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let sd = Arc::clone(&shutdown);
        let st = Arc::clone(&state);
        let handle = std::thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            for stream in listener.incoming() {
                if sd.load(Ordering::SeqCst) {
                    break;
                }
                match stream {
                    Ok(s) => {
                        let st2 = Arc::clone(&st);
                        std::thread::spawn(move || handle(s, st2));
                    }
                    Err(_) => std::thread::sleep(std::time::Duration::from_millis(5)),
                }
            }
        });
        TestServer {
            url: format!("http://127.0.0.1:{port}/file.bin"),
            port,
            state,
            handle: Some(handle),
            shutdown,
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }
    pub fn set_mode(&self, m: Mode) {
        *self.state.mode.lock().unwrap() = m;
    }
    pub fn set_body(&self, b: Vec<u8>) {
        *self.state.body.lock().unwrap() = b;
        *self.state.etag.lock().unwrap() = Some(format!("\"changed-{}\"", self.port));
    }
    pub fn keep_same_etag(&self, b: Vec<u8>) {
        *self.state.body.lock().unwrap() = b;
    }
    pub fn requests(&self) -> u64 {
        self.state.requests.load(Ordering::SeqCst)
    }
    pub fn set_etag(&self, e: Option<String>) {
        *self.state.etag.lock().unwrap() = e;
    }
    /// Number of requests that carried an If-Range header (real coverage of
    /// the resume validation path — review-X item 16).
    pub fn if_range_hits(&self) -> u64 {
        self.state.if_range_hits.load(Ordering::SeqCst)
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn handle(mut s: TcpStream, st: Arc<ServerState>) {
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(5)));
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
    let path = it.next().unwrap_or("/").to_string();
    let mut range: Option<(u64, Option<u64>)> = None;
    let mut if_range: Option<String> = None;
    for l in lines {
        let lower = l.to_ascii_lowercase();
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
        if let Some(v) = lower.strip_prefix("if-range:") {
            if_range = Some(v.trim().trim_matches('"').to_string());
            st.if_range_hits.fetch_add(1, Ordering::SeqCst);
        }
    }
    let _ = path;

    st.requests.fetch_add(1, Ordering::SeqCst);
    let mode = st.mode.lock().unwrap().clone();
    let body = st.body.lock().unwrap().clone();
    let etag = st.etag.lock().unwrap().clone();

    match &mode {
        Mode::RateLimitFirst(n) => {
            if st.requests.load(Ordering::SeqCst) <= *n {
                let resp = "HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nRetry-After: 1\r\nConnection: close\r\n\r\n";
                let _ = s.write_all(resp.as_bytes());
                return;
            }
        }
        Mode::UnauthorizedFirst(n) if st.requests.load(Ordering::SeqCst) <= *n => {
            let resp = "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = s.write_all(resp.as_bytes());
            return;
        }
        _ => {}
    }

    if method == "HEAD" {
        if mode == Mode::NeverHead {
            let resp = "HTTP/1.1 405 Method Not Allowed\r\nAllow: GET\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = s.write_all(resp.as_bytes());
            return;
        }
        let etag_hdr = etag
            .clone()
            .map(|e| format!("ETag: {e}\r\n"))
            .unwrap_or_default();
        let ranges_hdr = if mode == Mode::NoRanges {
            String::new() // honest server: no ranges capability announced
        } else {
            "Accept-Ranges: bytes\r\n".to_string()
        };
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n{ranges_hdr}{etag_hdr}Last-Modified: Mon, 23 Nov 2026 10:00:00 GMT\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = s.write_all(resp.as_bytes());
        return;
    }

    if mode == Mode::NoRanges {
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = s.write_all(resp.as_bytes());
        let _ = s.write_all(&body);
        return;
    }

    let (resp, slice) = match range {
        Some((start, end)) => {
            if let Some(ir) = &if_range {
                let etag_matches = etag
                    .as_ref()
                    .map(|e| e.trim_matches('"') == ir.trim_matches('"'))
                    .unwrap_or(false);
                if !etag_matches {
                    // compliant answer to a stale If-Range: 200 with whole body
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: {}\r\nConnection: close\r\n\r\n",
                        body.len(),
                        etag.clone().unwrap_or_default()
                    );
                    (resp, body.clone())
                } else {
                    let end_v = end.unwrap_or(body.len() as u64 - 1);
                    let s0 = start.min(body.len() as u64);
                    let e0 = end_v.min(body.len() as u64 - 1) as usize;
                    let resp = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nETag: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                        e0 + 1 - s0 as usize,
                        s0,
                        e0,
                        body.len(),
                        etag.clone().unwrap_or_default()
                    );
                    (resp, body[s0 as usize..=e0].to_vec())
                }
            } else {
                let end_v = end.unwrap_or(body.len() as u64 - 1);
                let s0 = start.min(body.len() as u64);
                let e0 = end_v.min(body.len() as u64 - 1) as usize;
                let resp = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nETag: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                    e0 + 1 - s0 as usize,
                    s0,
                    e0,
                    body.len(),
                    etag.clone().unwrap_or_default()
                );
                (resp, body[s0 as usize..=e0].to_vec())
            }
        }
        None => {
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nETag: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                body.len(),
                etag.clone().unwrap_or_default()
            );
            (resp, body.clone())
        }
    };
    if s.write_all(resp.as_bytes()).is_err() {
        return;
    }
    if let Mode::KillRange(from, to) = mode {
        if let Some((start, _)) = range {
            if start >= from && start < to {
                let n = 10_000.min(slice.len());
                let _ = s.write_all(&slice[..n]);
                let _ = s.flush();
                let _ = s.shutdown(std::net::Shutdown::Both);
                return;
            }
        }
    }
    if let Mode::DropMidway(n) = mode {
        let n = n.min(slice.len());
        let _ = s.write_all(&slice[..n]);
        let _ = s.flush();
        let _ = s.shutdown(std::net::Shutdown::Both);
        return;
    }
    if let Mode::SlowBytes(k, us) = mode {
        for chunk in slice.chunks(k) {
            if s.write_all(chunk).is_err() {
                return;
            }
            let _ = s.flush();
            std::thread::sleep(std::time::Duration::from_micros(us));
        }
        return;
    }
    let _ = s.write_all(&slice);
    let _ = s.flush();
}
