//! Test-only HTTP harness shared by engine/transport tests. Referenced from
//! #[cfg(test)] modules via `use crate::test_http::{net_gate, Canned, TestServer};`.
#![allow(dead_code)]

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

pub struct TestServer {
    pub port: u16,
    routes: Arc<Mutex<Vec<Canned>>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

#[derive(Clone)]
pub struct Canned {
    pub path: String,
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl TestServer {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("loopback bind");
        let port = listener.local_addr().unwrap().port();
        let routes: Arc<Mutex<Vec<Canned>>> = Arc::new(Mutex::new(Vec::new()));
        let routes_thread = routes.clone();
        let handle = std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { continue };
                let routes = routes_thread.clone();
                std::thread::spawn(move || {
                    let mut buf = Vec::new();
                    let mut tmp = [0u8; 4096];
                    loop {
                        match s.read(&mut tmp) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => {
                                buf.extend_from_slice(&tmp[..n]);
                                if buf.windows(4).any(|w| w == b"\r\n\r\n") && buf.len() > 20 {
                                    break;
                                }
                            }
                        }
                    }
                    let text = String::from_utf8_lossy(&buf).into_owned();
                    let first = text.lines().next().unwrap_or("");
                    let mut parts = first.split_whitespace();
                    let method = parts.next().unwrap_or("GET");
                    let path = parts
                        .next()
                        .unwrap_or("/")
                        .split('?')
                        .next()
                        .unwrap_or("/")
                        .to_string();
                    let want_range = text.to_ascii_lowercase().contains("range: bytes=");
                    let found = routes
                        .lock()
                        .unwrap()
                        .iter()
                        .find(|c| c.path == path)
                        .cloned();
                    let Some(c) = found else {
                        let _ = write!(s, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        return;
                    };
                    let range_body: Option<Vec<u8>> = if want_range {
                        text.lines()
                            .find(|l| l.to_ascii_lowercase().starts_with("range: bytes="))
                            .and_then(|l| l.split('=').nth(1))
                            .and_then(|r| r.split('-').next())
                            .and_then(|s| s.trim().parse::<usize>().ok())
                            .filter(|&st| st < c.body.len())
                            .map(|st| c.body[st..].to_vec())
                    } else {
                        None
                    };
                    let (status, body) = if method == "HEAD" {
                        // D-1 (R5-TR-F fix round): a real HEAD answers the MOUNTED
                        // size. The engine probes via HEAD before segmenting
                        // (engine_probe.rs), so `Content-Length: 0` here meant zero
                        // segments → an empty downloaded file → the whole
                        // post-download e2e chain red. Same shape as the engine's
                        // own HEAD fixture: status + the real length +
                        // Accept-Ranges, with the body left empty.
                        (c.status, Vec::new())
                    } else if method == "GET" && !text.to_ascii_lowercase().contains("range:") {
                        (c.status, c.body.clone())
                    } else if let Some(rb) = range_body {
                        (206, rb)
                    } else if method == "GET" {
                        (c.status, c.body.clone())
                    } else {
                        (c.status, Vec::new())
                    };
                    let reason = if status == 206 {
                        "Partial Content"
                    } else if status == 200 {
                        "OK"
                    } else {
                        "Status"
                    };
                    let mut out = format!("HTTP/1.1 {status} {reason}\r\n");
                    for (k, v) in &c.headers {
                        out.push_str(&format!("{k}: {v}\r\n"));
                    }
                    // HEAD: Content-Length is the MOUNTED body's length (the size a
                    // real server would report), never the length of the empty HEAD
                    // response body — plus the range advertisement the probe reads.
                    let content_length = if method == "HEAD" {
                        c.body.len()
                    } else {
                        body.len()
                    };
                    if method == "HEAD" {
                        out.push_str("Accept-Ranges: bytes\r\n");
                    }
                    out.push_str(&format!(
                        "Content-Length: {content_length}\r\nConnection: close\r\n\r\n"
                    ));
                    s.write_all(out.as_bytes()).ok();
                    s.write_all(&body).ok();
                });
            }
        });
        Self {
            port,
            routes,
            handle: Some(handle),
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{}", self.port, path)
    }

    pub fn mount(&self, path: &str, status: u16, headers: &[(&str, &str)], body: &[u8]) {
        self.routes.lock().unwrap().push(Canned {
            path: path.to_string(),
            status,
            headers: headers
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            body: body.to_vec(),
        });
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        // the listener thread dies with the process; nothing to join explicitly
        let _ = self.handle.take();
    }
}

/// true when a loopback socket can bind+connect — network tests gate on this.
pub fn net_gate() -> bool {
    match TcpListener::bind("127.0.0.1:0") {
        Ok(l) => l.local_addr().is_ok(),
        Err(_) => false,
    }
}

/// Transient loopback flake detection (port reuse races in parallel tests).
pub fn is_socket_flake(e: &str) -> bool {
    let e = e.to_ascii_lowercase();
    e.contains("address already in use")
        || e.contains("connection refused (os error 111)")
        || e.contains("connection reset by peer")
        || e.contains("os error 104")
        || e.contains("broken pipe")
}
