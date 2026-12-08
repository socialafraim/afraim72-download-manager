//! segment_request — the ranged HTTP fetch primitive behind the segment pump.
//!
//! One byte range of one URL, streamed straight into a writer, returning the real
//! byte count. Kept as a free function so the engine, alternative transports and
//! tests can all drive it — including against a raw loopback HTTP server built
//! inside the test (no harness required).
//!
//! Truth rules enforced here:
//! * a server that answers `200 OK` to a request whose `Range` started above byte 0
//!   is reporting in words, not honoring the range — the error says so explicitly;
//! * the returned count is what the server actually sent, never a padded number;
//! * failures name the range, the URL and the status they failed on.

use std::io::Read as _;
use std::time::Duration;

/// The user agent the engine sends when the caller has none (settings.rs default).
pub const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (compatible; AFRAIM72)";

/// Fetches `bytes=<range_start>-<range_end>` (inclusive bounds) from `url` and
/// streams the body into `into`, returning the number of bytes written.
///
/// A `206 Partial Content` is the expected answer; `200 OK` is accepted only when
/// `range_start == 0` (the whole resource IS that range). Anything else is an
/// explicit error carrying the status code.
pub fn fetch_range_to(
    url: &str,
    range_start: i64,
    range_end: i64,
    into: &mut dyn std::io::Write,
    user_agent: Option<&str>,
    timeout_ms: u64,
) -> Result<u64, String> {
    if range_start < 0 {
        return Err(format!(
            "range start must not be negative (got {range_start})"
        ));
    }
    if range_end < range_start {
        return Err(format!(
            "range end {range_end} is before range start {range_start}"
        ));
    }
    let timeout = Duration::from_millis(timeout_ms.max(1));
    let client = reqwest::blocking::Client::builder()
        .timeout(timeout)
        .connect_timeout(timeout.min(Duration::from_secs(20)))
        .redirect(reqwest::redirect::Policy::limited(8))
        .user_agent(user_agent.unwrap_or(DEFAULT_USER_AGENT))
        .build()
        .map_err(|e| format!("http client build failed: {e}"))?;
    let range = format!("bytes={range_start}-{range_end}");
    let mut resp = client
        .get(url)
        .header(reqwest::header::RANGE, &range)
        .send()
        .map_err(|e| format!("range request {range} to {url} failed: {e}"))?;
    let status = resp.status().as_u16();
    if status == 200 && range_start > 0 {
        return Err(format!(
            "server ignored Range ({range}) and answered HTTP 200 with the whole resource"
        ));
    }
    if !(200..300).contains(&status) {
        return Err(format!("range request {range} to {url} got HTTP {status}"));
    }
    let mut written: u64 = 0;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = resp
            .read(&mut buf)
            .map_err(|e| format!("reading range body from {url} failed: {e}"))?;
        if n == 0 {
            break;
        }
        into.write_all(&buf[..n]).map_err(|e| {
            format!("writing range body failed after {written} bytes ({range} from {url}): {e}")
        })?;
        written += n as u64;
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_http::{is_socket_flake, net_gate};
    use std::io::Write as _;
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};

    const WHOLE: &[u8] = b"AFRAIM72RANGE"; // 13 bytes

    struct CapturedServer {
        addr: SocketAddr,
        /// The raw request this server received (headers + body marker).
        request: Arc<Mutex<String>>,
    }

    /// Serves exactly one raw HTTP/1.1 response on an ephemeral loopback port and
    /// captures the raw request text for assertions — written by hand here so the
    /// primitive is tested against bytes on the wire, not against a harness.
    fn serve_once(response: Vec<u8>) -> CapturedServer {
        let mut last_err = None;
        for _ in 0..3 {
            match TcpListener::bind("127.0.0.1:0") {
                Ok(listener) => {
                    let addr = listener.local_addr().unwrap();
                    let request = Arc::new(Mutex::new(String::new()));
                    let slot = request.clone();
                    std::thread::spawn(move || {
                        if let Ok((mut stream, _)) = listener.accept() {
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                            let raw = read_raw_request(&mut stream);
                            *slot.lock().unwrap_or_else(|p| p.into_inner()) = raw;
                            let _ = stream.write_all(&response);
                            let _ = stream.flush();
                            let _ = stream.shutdown(std::net::Shutdown::Both);
                        }
                    });
                    return CapturedServer { addr, request };
                }
                Err(e) => {
                    last_err = Some(e);
                    std::thread::sleep(Duration::from_millis(150));
                }
            }
        }
        panic!(
            "loopback bind failed 3 times: {}",
            last_err.map(|e| e.to_string()).unwrap_or_default()
        );
    }

    /// Reads a full HTTP/1.1 request (header block + Content-Length body) as text.
    fn read_raw_request(stream: &mut TcpStream) -> String {
        let mut buf: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 4096];
        let header_end = loop {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos + 4;
            }
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => break buf.len(),
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
            }
        };
        let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
        let declared = head
            .lines()
            .find(|l| l.to_ascii_lowercase().starts_with("content-length:"))
            .and_then(|l| l.split(':').nth(1))
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(0);
        let mut have = buf.len() - header_end;
        while have < declared {
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    have += n;
                }
            }
        }
        let mut out = head;
        if have > 0 {
            out.push_str("\r\n--body--\r\n");
            out.push_str(&String::from_utf8_lossy(&buf[header_end..]));
        }
        out
    }

    fn http_response(status: u16, reason: &str, headers: &[(&str, &str)], body: &[u8]) -> Vec<u8> {
        let mut wire = format!("HTTP/1.1 {status} {reason}\r\n").into_bytes();
        for (k, v) in headers {
            wire.extend_from_slice(format!("{k}: {v}\r\n").as_bytes());
        }
        wire.extend_from_slice(
            format!(
                "Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .as_bytes(),
        );
        wire.extend_from_slice(body);
        wire
    }

    /// Fetches with retry, returning the outcome and the captured raw request.
    /// Loopback sockets in a parallel suite can drop a fresh connection before the
    /// first byte; that is infrastructure, not code, so socket flakes are retried.
    fn fetch_with_capture(
        server: &CapturedServer,
        range_start: i64,
        range_end: i64,
    ) -> (Result<Vec<u8>, String>, String) {
        for _ in 0..3 {
            let sink = Arc::new(Mutex::new(Vec::new()));
            let mut writer = SharedSink(sink.clone());
            let url = format!("http://{}/f.bin", server.addr);
            match fetch_range_to(&url, range_start, range_end, &mut writer, None, 5000) {
                Ok(_) => {
                    let request = server
                        .request
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .clone();
                    let got = sink.lock().unwrap_or_else(|p| p.into_inner()).clone();
                    return (Ok(got), request);
                }
                Err(e) if is_socket_flake(&e) => continue,
                Err(e) => {
                    let request = server
                        .request
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .clone();
                    return (Err(e), request);
                }
            }
        }
        panic!("three attempts all died on the loopback");
    }

    /// `fetch_range_to` writes through `&mut dyn Write`; the tests share the sink
    /// with this adapter because the function consumes the borrow, not a clone.
    #[derive(Clone)]
    struct SharedSink(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for SharedSink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let mut sink = self.0.lock().unwrap_or_else(|p| p.into_inner());
            sink.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_honoring_server_answers_the_exact_slice() {
        if !net_gate() {
            eprintln!("SKIP: no loopback in this sandbox");
            return;
        }
        // the request covers bytes 4..=8 of "AFRAIM72RANGE" -> "IM72R"
        let resp = http_response(
            206,
            "Partial Content",
            &[("Content-Range", "bytes 4-8/13")],
            &WHOLE[4..=8],
        );
        let server = serve_once(resp.to_vec());
        let (result, request) = fetch_with_capture(&server, 4, 8);
        assert_eq!(
            result.unwrap(),
            WHOLE[4..=8].to_vec(),
            "the slice must be exact"
        );
        assert!(
            request.to_ascii_lowercase().contains("range: bytes=4-8"),
            "the wire request must carry the Range header:\n{request}"
        );
    }

    #[test]
    fn an_open_ended_server_range_delivers_to_the_end() {
        if !net_gate() {
            eprintln!("SKIP: no loopback in this sandbox");
            return;
        }
        let resp = http_response(
            206,
            "Partial Content",
            &[("Content-Range", "bytes 4-12/13")],
            &WHOLE[4..],
        );
        let server = serve_once(resp.to_vec());
        let (result, request) = fetch_with_capture(&server, 4, 999_999);
        assert_eq!(result.unwrap(), WHOLE[4..].to_vec());
        assert!(
            request.to_ascii_lowercase().contains("range: bytes=4-"),
            "an open client range still names its start:\n{request}"
        );
    }

    #[test]
    fn a_server_that_answers_200_to_a_mid_file_range_is_named_a_liar() {
        if !net_gate() {
            eprintln!("SKIP: no loopback in this sandbox");
            return;
        }
        let resp = http_response(200, "OK", &[], WHOLE);
        let server = serve_once(resp.to_vec());
        let (result, request) = fetch_with_capture(&server, 4, 8);
        let error = result.unwrap_err();
        assert!(error.contains("server ignored Range"), "{error}");
        assert!(error.contains("bytes=4-8"), "{error}");
        assert!(
            request.to_ascii_lowercase().contains("range: bytes=4-8"),
            "{request}"
        );
    }

    #[test]
    fn a_plain_200_from_byte_zero_is_the_whole_range_and_is_accepted() {
        if !net_gate() {
            eprintln!("SKIP: no loopback in this sandbox");
            return;
        }
        let resp = http_response(200, "OK", &[], WHOLE);
        let server = serve_once(resp.to_vec());
        let (result, _) = fetch_with_capture(&server, 0, 12);
        assert_eq!(result.unwrap(), WHOLE.to_vec());
    }

    #[test]
    fn a_404_is_reported_with_its_status() {
        if !net_gate() {
            eprintln!("SKIP: no loopback in this sandbox");
            return;
        }
        let resp = http_response(404, "Not Found", &[], b"gone");
        let server = serve_once(resp.to_vec());
        let (result, _) = fetch_with_capture(&server, 0, 3);
        let error = result.unwrap_err();
        assert!(error.contains("HTTP 404"), "{error}");
    }

    #[test]
    fn inverted_and_negative_ranges_are_refused_before_any_socket() {
        let mut sink = Vec::new();
        let url = "http://127.0.0.1:9/f.bin"; // nothing listens; validation fires first
        let err = fetch_range_to(url, 8, 4, &mut sink, None, 1000).unwrap_err();
        assert!(err.contains("range end 4 is before range start 8"), "{err}");
        let err = fetch_range_to(url, -1, 4, &mut sink, None, 1000).unwrap_err();
        assert!(err.contains("range start must not be negative"), "{err}");
    }
}
