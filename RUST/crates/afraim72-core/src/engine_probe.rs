//! Ported from EngineProbe.cs — real HEAD probe with GET-range fallback.
//! Returns only measured values: status, Content-Length, Content-Type, latency,
//! and whether the server honours Range (accept_ranges).
//!
//! R3 transfer additions: the raw WWW-Authenticate value on a 401 (Digest auth),
//! a soft header checksum (x-checksum-* / RFC 3230), an optional pre-built
//! Authorization header, and an optional per-item proxy override.

#[derive(Debug, Clone, serde::Serialize)]
pub struct ProbeResult {
    pub url: String,
    pub status: u16,
    pub length: Option<i64>,
    pub content_type: Option<String>,
    pub accept_ranges: bool,
    pub latency_ms: u128,
    pub final_url: String,
    pub content_disposition: Option<String>,
    /// R3 transfer (R9 line: auth blocking): the raw WWW-Authenticate value on a 401
    /// so the engine can answer a Digest challenge instead of failing blindly.
    #[serde(default)]
    pub www_authenticate: Option<String>,
    /// R3 transfer (R8 line: soft header checksum): (algorithm, hex) advertised by the
    /// server itself (x-checksum-sha256/x-checksum-md5/x-checksum-sha1 or RFC 3230
    /// Digest). Used only when the user gave no expected hash.
    #[serde(default)]
    pub header_checksum: Option<(String, String)>,
}

pub fn probe_url(
    url: &str,
    user_agent: Option<&str>,
    referer: Option<&str>,
    timeout_ms: u64,
) -> Result<ProbeResult, String> {
    probe_url_auth(url, user_agent, referer, timeout_ms, None, None)
}

/// probe_url with an optional pre-built Authorization header value and an optional
/// per-item proxy override (R9 line: proxy per item). `auth_header` carries e.g. a
/// pre-computed Digest response; the proxy URL overrides the global proxy.
pub fn probe_url_auth(
    url: &str,
    user_agent: Option<&str>,
    referer: Option<&str>,
    timeout_ms: u64,
    auth_header: Option<&str>,
    proxy_override: Option<&str>,
) -> Result<ProbeResult, String> {
    if url.to_ascii_lowercase().starts_with("ftp://")
        || url.to_ascii_lowercase().starts_with("ftps://")
    {
        return ftp_probe(url, user_agent, timeout_ms);
    }
    let mut builder = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(timeout_ms))
        .redirect(reqwest::redirect::Policy::limited(8))
        .user_agent(user_agent.unwrap_or("Mozilla/5.0 (compatible; AFRAIM72)"));
    if let Some(proxy) = proxy_override {
        let p = reqwest::Proxy::all(proxy).map_err(|e| format!("bad proxy: {e}"))?;
        builder = builder.proxy(p);
    }
    let client = builder.build().map_err(|e| e.to_string())?;
    let started = Instant::now();
    // 1) HEAD first
    let mut req = client.head(url).headers(headers(referer));
    if let Some(a) = auth_header {
        req = req.header(reqwest::header::AUTHORIZATION, a);
    }
    let mut resp = req.send().map_err(|e| format!("probe failed: {e}"))?;
    let mut status = resp.status().as_u16();
    let mut www_auth = if status == 401 {
        resp.headers()
            .get(reqwest::header::WWW_AUTHENTICATE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    } else {
        None
    };
    // 2) HEAD rejected (405/501) -> GET with a 1-byte range
    if status != 200 {
        let mut rreq = client
            .get(url)
            .headers(headers(referer))
            .header("Range", "bytes=0-0");
        if let Some(a) = auth_header {
            rreq = rreq.header(reqwest::header::AUTHORIZATION, a);
        }
        let r = rreq
            .send()
            .map_err(|e| format!("probe fallback failed: {e}"))?;
        status = r.status().as_u16();
        if status == 401 && www_auth.is_none() {
            www_auth = r
                .headers()
                .get(reqwest::header::WWW_AUTHENTICATE)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);
        }
        resp = r;
    }
    let latency = started.elapsed().as_millis();
    let headers = resp.headers().clone();
    // Live-run finding (R8-G): on the ranged-GET fallback a 206 answer carries the
    // SEGMENT length in Content-Length (e.g. 1 for `bytes=0-0`) while the real total
    // lives only in `Content-Range: bytes 0-0/33554432`. Preferring Content-Length
    // there sized the whole file as 1 byte and "completed" instantly. So on a 206
    // the Content-Range total is authoritative; on 200 Content-Length stays it.
    let length = if status == 206 {
        // E-6a (MIN-1): on a 206 the ONLY authoritative total is Content-Range. A
        // 206 WITHOUT a parsable Content-Range (missing, `*`, or unparsable) has an
        // UNKNOWN total — the Content-Length there is the ranged-segment length
        // (`bytes=0-0` → 1), the R8-G bug shape for that server variant, and is
        // never trusted as a total.
        headers
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next().map(|s| s.trim().to_string()))
            .filter(|s| s != "*")
            .and_then(|s| s.parse::<i64>().ok())
    } else {
        headers
            .get(reqwest::header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<i64>().ok())
            .or_else(|| {
                headers
                    .get(reqwest::header::CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.rsplit('/').next().map(|s| s.trim().to_string()))
                    .filter(|s| s != "*")
                    .and_then(|s| s.parse::<i64>().ok())
            })
    };
    let content_type = headers
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let accept_ranges = headers
        .get(reqwest::header::ACCEPT_RANGES)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_ascii_lowercase().contains("bytes"))
        .unwrap_or(false);
    let content_disposition = headers
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let header_checksum = header_checksum(&headers);
    Ok(ProbeResult {
        url: url.to_string(),
        status,
        length,
        content_type,
        accept_ranges,
        latency_ms: latency,
        final_url: resp.url().to_string(),
        content_disposition,
        www_authenticate: www_auth,
        header_checksum,
    })
}

/// R3 transfer (R8 line: soft header checksum): x-checksum-{alg} = hex first, then
/// RFC 3230 `Digest: sha-256=base64...` / `Digest: md5=base64...`. Unknown shapes are
/// ignored — a checksum is never guessed.
fn header_checksum(headers: &reqwest::header::HeaderMap) -> Option<(String, String)> {
    for alg in ["sha256", "sha1", "md5"] {
        if let Ok(name) =
            reqwest::header::HeaderName::from_bytes(format!("x-checksum-{alg}").as_bytes())
        {
            if let Some(v) = headers.get(&name) {
                if let Ok(s) = v.to_str() {
                    let hex = s.trim().to_ascii_lowercase();
                    let want = match alg {
                        "sha256" => 64,
                        "sha1" => 40,
                        _ => 32,
                    };
                    if hex.len() == want && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                        return Some((alg.to_string(), hex));
                    }
                }
            }
        }
    }
    let digest_hdr = headers.get(reqwest::header::HeaderName::from_bytes(b"digest").unwrap())?;
    let value = digest_hdr.to_str().ok()?;
    for pair in value.split(',') {
        let Some((alg, b64)) = pair.trim().split_once('=') else {
            continue;
        };
        let alg = alg.trim().to_ascii_lowercase().replace('-', "");
        let want = match alg.as_str() {
            "sha256" => 64,
            "sha1" => 40,
            "md5" => 32,
            _ => continue,
        };
        let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(b64.trim()) else {
            continue;
        };
        if decoded.len() * 2 != want {
            continue;
        }
        return Some((alg, decoded.iter().map(|b| format!("{b:02x}")).collect()));
    }
    None
}

fn headers(referer: Option<&str>) -> reqwest::header::HeaderMap {
    let mut h = reqwest::header::HeaderMap::new();
    if let Some(r) = referer {
        if let Ok(v) = reqwest::header::HeaderValue::from_str(r) {
            h.insert(reqwest::header::REFERER, v);
        }
    }
    h
}

/// FTP probe through the real client (SIZE + REST semantics live there).
fn ftp_probe(url: &str, _ua: Option<&str>, timeout_ms: u64) -> Result<ProbeResult, String> {
    let started = Instant::now();
    let size = crate::ftp_client::probe_size(url, timeout_ms)?;
    Ok(ProbeResult {
        url: url.to_string(),
        status: 200,
        length: size,
        content_type: None,
        accept_ranges: true,
        latency_ms: started.elapsed().as_millis(),
        final_url: url.to_string(),
        content_disposition: None,
        www_authenticate: None,
        header_checksum: None,
    })
}

/// Batch probe used by the extension's Page-links tab (probeLinks RPC).
pub fn probe_links(urls: &[String], timeout_ms: u64) -> Vec<ProbeResult> {
    let results: Mutex<Vec<ProbeResult>> = Mutex::new(Vec::with_capacity(urls.len()));
    std::thread::scope(|scope| {
        for url in urls {
            let results = &results;
            let url = url.clone();
            scope.spawn(move || {
                if let Ok(r) = probe_url(&url, None, None, timeout_ms) {
                    results.lock().unwrap().push(r);
                }
            });
        }
    });
    let mut out = results.into_inner().unwrap();
    out.sort_by(|a, b| a.url.cmp(&b.url));
    out
}

use base64::Engine as _;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_real_probe_measures_status_and_length() {
        // live test gated: skipped when the sandbox has no internet
        match probe_url("https://proof.ovh.net/files/100Mb.dat", None, None, 8000) {
            Ok(r) => {
                assert_eq!(r.status, 200);
                assert_eq!(r.length, Some(104857600));
            }
            Err(e) => println!("SKIP live probe (no network): {e}"),
        }
    }

    #[test]
    fn an_unknown_host_reports_a_clear_error() {
        let err = probe_url("https://a72-does-not-exist.invalid/x", None, None, 3000).unwrap_err();
        assert!(err.contains("probe"));
    }

    #[test]
    fn a_401_with_digest_challenge_is_surfaced_to_the_caller() {
        // local fixture: a server that answers 401 + WWW-Authenticate: Digest
        use std::io::{Read as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            // answer every connection with the 401 challenge, then close — the probe
            // fires HEAD and a ranged GET fallback, each on its own connection
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 2048];
                let _ = s.read(&mut buf);
                let head = "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"a72\", nonce=\"abc123\", qop=\"auth\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = s.write_all(head.as_bytes());
                // socket drops here: EOF after the declared zero-length body
            }
        });
        let r = probe_url(&format!("http://127.0.0.1:{port}/f"), None, None, 8000).unwrap();
        assert_eq!(r.status, 401);
        let challenge = r.www_authenticate.expect("401 must surface the challenge");
        let parsed = crate::digest::challenge_from_header(&challenge).unwrap();
        assert_eq!(parsed.realm, "a72");
    }

    #[test]
    fn a_head_rejecting_server_gets_its_total_from_content_range_not_the_segment_length() {
        // Live-run finding (R8-G, red-before-green): a server that refuses HEAD and
        // answers the `bytes=0-0` fallback with 206 + `Content-Range: bytes 0-0/TOTAL`
        // + `Content-Length: 1` used to make the probe report TOTAL=1 — the engine
        // then "completed" a 1-byte download of a 32 MB file. The total on a 206
        // lives in Content-Range; Content-Length is the segment length.
        use std::io::{Read as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let total: u64 = 33_554_432;
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let reply = if req.starts_with("HEAD") {
                    // the HEAD-refusing server shape (405 Method Not Allowed)
                    "HTTP/1.1 405 Method Not Allowed\r\nAllow: GET\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                } else if req.contains("bytes=0-0") {
                    format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Range: bytes 0-0/{total}\r\nContent-Length: 1\r\nConnection: close\r\n\r\n\x00"
                    )
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
                    )
                };
                let _ = s.write_all(reply.as_bytes());
            }
        });
        let r = probe_url(
            &format!("http://127.0.0.1:{port}/slow.bin"),
            None,
            None,
            8000,
        )
        .unwrap();
        assert_eq!(r.status, 206, "the fallback ranged GET answered");
        assert_eq!(
            r.length,
            Some(total as i64),
            "the 206 total must come from Content-Range, not the 1-byte segment Content-Length"
        );
        assert!(r.accept_ranges);
    }

    #[test]
    fn a_soft_header_checksum_is_parsed_and_malformed_is_ignored() {
        use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
        let mut h = HeaderMap::new();
        let hex64 = "a94a8fe5ccb19ba61c4c0873d391e987982fbbd3e91d2d2c8a4c0f3b4d6e9a21";
        h.insert(
            HeaderName::from_bytes(b"x-checksum-sha256").unwrap(),
            HeaderValue::from_str(hex64).unwrap(),
        );
        let got = header_checksum(&h).unwrap();
        assert_eq!(got.0, "sha256");
        assert_eq!(got.1.len(), 64);
        // wrong length → ignored, never guessed
        let mut h2 = HeaderMap::new();
        h2.insert(
            HeaderName::from_bytes(b"x-checksum-md5").unwrap(),
            HeaderValue::from_static("deadbeef"),
        );
        assert!(header_checksum(&h2).is_none());
    }

    #[test]
    fn a_206_without_content_range_reports_no_total_not_the_segment_length() {
        // E-6a (MIN-1): a 206 answer WITHOUT Content-Range has an unknown
        // authoritative total — the Content-Length there is the 1-byte segment
        // length (`bytes=0-0`), the R8-G bug shape for that server variant. The
        // shipped fallback trusted the segment size; the fix reports None
        // (authoritative-total-unknown) instead of a lie.
        use std::io::{Read as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let reply = if req.starts_with("HEAD") {
                    "HTTP/1.1 405 Method Not Allowed\r\nAllow: GET\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                } else {
                    // 206 with a segment Content-Length and NO Content-Range header
                    "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Length: 1\r\nConnection: close\r\n\r\n\x00"
                        .to_string()
                };
                let _ = s.write_all(reply.as_bytes());
            }
        });
        let r = probe_url(&format!("http://127.0.0.1:{port}/f.bin"), None, None, 8000).unwrap();
        assert_eq!(r.status, 206);
        assert_eq!(
            r.length, None,
            "no Content-Range on a 206 → total unknown; the 1-byte segment Content-Length must never be trusted"
        );
    }
}
