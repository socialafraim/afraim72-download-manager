//! BEP 19 (HTTP/FTP seeding): a .torrent may carry `url-list`, naming HTTP roots
//! that serve the torrent's own files. The engine fetches missing pieces from those
//! roots over ranged HTTP and verifies every piece against the torrent's SHA-1
//! BEFORE writing it — a web seed is a source, never a trusted one.
//!
//! Honest scope, stated instead of pretended:
//! - `ftp://` roots are dropped at parse (this engine's ranged fetch is HTTP(S)
//!   only), and the count is reported so the UI can say why a root was ignored.
//! - BEP 17 (`httpseeds`, the GetRight `/seeds?piece=N` API) is a DIFFERENT
//!   protocol and is not implemented here; a document carrying only `httpseeds`
//!   gets no web source and the job falls back to peers.
//! - The URL shape follows BEP 19: `<root>/<name>` for a single-file torrent and
//!   `<root>/<name>/<path…>` for a multi-file one, with each path component
//!   percent-encoded (a space in a name must not become a raw space on the wire).

use crate::torrent_files::{piece_file_ranges, safe_join};
use crate::torrent_meta::{BValue, TorrentMeta};
use sha1::{Digest as _, Sha1};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// The User-Agent every web-seed request carries.
pub const WEB_SEED_USER_AGENT: &str = concat!("afraim72/", env!("CARGO_PKG_VERSION"));

/// Upper bound on the roots one document may contribute: a hostile document could
/// list thousands, and every extra root is another server we would contact.
pub const MAX_WEB_SEEDS: usize = 32;

/// What a document's `url-list` produced. `dropped_non_http` counts roots this
/// engine cannot use (ftp), `dropped_over_cap` the ones beyond [`MAX_WEB_SEEDS`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebSeeds {
    pub accepted: Vec<String>,
    pub dropped_non_http: usize,
    pub dropped_over_cap: usize,
}

/// Parses the root dict's `url-list` (BEP 19: one string or a list of strings).
pub fn web_seeds_from_root(root: &BValue) -> WebSeeds {
    let mut out = WebSeeds::default();
    let raw: Vec<String> = match root.dict_get("url-list") {
        Some(BValue::Bytes(_)) => root
            .dict_get("url-list")
            .and_then(|v| v.as_str())
            .into_iter()
            .collect(),
        Some(BValue::List(items)) => items.iter().filter_map(|i| i.as_str()).collect(),
        _ => Vec::new(),
    };
    for s in raw {
        let t = s.trim();
        if t.is_empty() {
            continue;
        }
        let lower = t.to_ascii_lowercase();
        if !(lower.starts_with("http://") || lower.starts_with("https://")) {
            out.dropped_non_http += 1;
            continue;
        }
        if out.accepted.len() >= MAX_WEB_SEEDS {
            out.dropped_over_cap += 1;
            continue;
        }
        if !out.accepted.iter().any(|u| u == t) {
            out.accepted.push(t.to_string());
        }
    }
    out
}

/// Percent-encodes one path component (unreserved characters stay literal).
fn encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        let c = *b as char;
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
            out.push(c);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The BEP 19 URL of one file of the torrent under `seed`.
pub fn file_url(seed: &str, meta: &TorrentMeta, file_index: usize) -> Result<String, String> {
    let t = seed.trim();
    let lower = t.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err(format!("web seed is not an http(s) root: {t}"));
    }
    let base = t.trim_end_matches('/');
    let name = encode_component(&meta.name);
    let multi = meta.files.len() > 1 || meta.from_files_list;
    if !multi {
        if file_index != 0 {
            return Err(format!("single-file torrent has no file {file_index}"));
        }
        return Ok(format!("{base}/{name}"));
    }
    let f = meta
        .files
        .get(file_index)
        .ok_or_else(|| format!("file index {file_index} is outside the torrent layout"))?;
    let rel: Vec<String> = f
        .name
        .split('/')
        .filter(|p| !p.is_empty())
        .map(encode_component)
        .collect();
    if rel.is_empty() {
        return Err(format!("file {file_index} has an empty path"));
    }
    Ok(format!("{base}/{name}/{}", rel.join("/")))
}

/// One ranged GET that must deliver exactly `len` bytes starting at `off`.
fn http_range(url: &str, off: u64, len: u64, user_agent: &str) -> Result<Vec<u8>, String> {
    if len == 0 {
        return Ok(Vec::new());
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .connect_timeout(std::time::Duration::from_secs(20))
        .user_agent(user_agent)
        .build()
        .map_err(|e| format!("web seed client: {e}"))?;
    let end = off + len - 1;
    let resp = client
        .get(url)
        .header("Range", format!("bytes={off}-{end}"))
        .send()
        .map_err(|e| format!("web seed request failed: {e}"))?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("web seed got HTTP {status} for {url}"));
    }
    // BEP 19 web seeds must answer a range request with a partial response. A server
    // that ignores Range answers 200 with the whole document from offset 0, and slicing
    // the first `len` bytes out of that yields a piece that fails SHA-1 — which reads
    // like corruption when the real reason is a root that does not speak Range at all.
    // Name the reason here instead of letting the hash check mislead the next reader.
    let content_range = resp
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .map(str::to_string);
    match content_range.as_deref() {
        Some(value) if value.starts_with(&format!("bytes {off}-")) => {}
        Some(value) => {
            return Err(format!(
                "web seed {url} answered Content-Range {value}, asked for bytes {off}-{end}"
            ));
        }
        None => {
            return Err(format!(
                "web seed {url} does not support HTTP range requests (HTTP {status} with no Content-Range for bytes {off}-{end}); BEP 19 web seeds must"
            ));
        }
    }
    let mut buf = Vec::with_capacity(len as usize);
    resp.take(len)
        .read_to_end(&mut buf)
        .map_err(|e| format!("web seed read failed: {e}"))?;
    if buf.len() as u64 != len {
        return Err(format!(
            "web seed returned {} bytes for {url}, asked for {len} at offset {off}",
            buf.len()
        ));
    }
    Ok(buf)
}

/// Fetches one piece from one root and verifies it against the torrent's own hash.
/// Bytes that do not match are REFUSED, never written.
pub fn fetch_piece(
    seed: &str,
    meta: &TorrentMeta,
    piece_index: usize,
    user_agent: &str,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, String> {
    if piece_index >= meta.pieces.len() {
        return Err(format!(
            "piece {piece_index} does not exist (torrent has {} pieces)",
            meta.pieces.len()
        ));
    }
    let ranges = piece_file_ranges(meta, meta.piece_length, piece_index);
    if ranges.is_empty() {
        return Err(format!(
            "piece {piece_index} maps to no bytes in the layout"
        ));
    }
    let mut data = Vec::new();
    for (file, off, len) in ranges {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled by user".into());
        }
        let url = file_url(seed, meta, file)?;
        data.extend_from_slice(&http_range(&url, off, len, user_agent)?);
    }
    let want = &meta.pieces[piece_index];
    let mut h = Sha1::new();
    h.update(&data);
    let got = h.finalize();
    if got.as_slice() != want.as_slice() {
        return Err(format!(
            "web seed piece {piece_index} failed its SHA-1 check (got {}, want {}) — refused, not written",
            hex::encode(got),
            hex::encode(want)
        ));
    }
    Ok(data)
}

/// Writes one verified piece across the files it spans, at the exact offsets.
pub fn write_piece(
    meta: &TorrentMeta,
    root: &Path,
    piece_index: usize,
    data: &[u8],
) -> Result<(), String> {
    let ranges = piece_file_ranges(meta, meta.piece_length, piece_index);
    let want: u64 = ranges.iter().map(|(_, _, l)| *l).sum();
    if want != data.len() as u64 {
        return Err(format!(
            "piece {piece_index} carries {} bytes but its layout span is {want}",
            data.len()
        ));
    }
    let mut at = 0usize;
    for (file, off, len) in ranges {
        let rel = meta
            .files
            .get(file)
            .map(|f| f.name.clone())
            .ok_or_else(|| format!("file index {file} is outside the torrent layout"))?;
        let path = safe_join(root, &rel)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
        f.seek(SeekFrom::Start(off))
            .map_err(|e| format!("cannot seek {}: {e}", path.display()))?;
        f.write_all(&data[at..at + len as usize])
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        f.flush()
            .map_err(|e| format!("cannot flush {}: {e}", path.display()))?;
        at += len as usize;
    }
    Ok(())
}

/// What one web-seed round did. `failed_pieces` names the pieces no root could
/// deliver (a dead root never silently counts as progress).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FillReport {
    pub fetched: usize,
    pub failed_pieces: Vec<usize>,
    pub last_error: String,
}

/// Fills the given missing pieces from the roots, preferring the root that last
/// worked. Every written piece is SHA-1 verified first.
pub fn fill_missing(
    meta: &TorrentMeta,
    seeds: &[String],
    root: &Path,
    missing: &[usize],
    user_agent: &str,
    cancel: &AtomicBool,
    mut on_piece: impl FnMut(usize),
) -> FillReport {
    let mut report = FillReport::default();
    if seeds.is_empty() || missing.is_empty() {
        return report;
    }
    let mut preferred: Option<usize> = None;
    for &p in missing {
        if cancel.load(Ordering::SeqCst) {
            break;
        }
        let order: Vec<usize> = match preferred {
            Some(k) => std::iter::once(k)
                .chain((0..seeds.len()).filter(move |i| *i != k))
                .collect(),
            None => (0..seeds.len()).collect(),
        };
        let mut done = false;
        for k in order {
            if cancel.load(Ordering::SeqCst) {
                break;
            }
            match fetch_piece(&seeds[k], meta, p, user_agent, cancel) {
                Ok(data) => match write_piece(meta, root, p, &data) {
                    Ok(()) => {
                        preferred = Some(k);
                        report.fetched += 1;
                        on_piece(p);
                        done = true;
                        break;
                    }
                    Err(e) => report.last_error = e,
                },
                Err(e) => report.last_error = e,
            }
        }
        if !done {
            report.failed_pieces.push(p);
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::torrent_meta::TorrentFile;
    use std::collections::HashMap;
    use std::sync::Arc;

    fn dict(pairs: Vec<(&str, BValue)>) -> BValue {
        BValue::Dict(
            pairs
                .into_iter()
                .map(|(k, v)| (k.as_bytes().to_vec(), v))
                .collect(),
        )
    }

    fn s(v: &str) -> BValue {
        BValue::Bytes(v.as_bytes().to_vec())
    }

    fn piece_hashes(payload: &[u8], piece_len: usize) -> Vec<[u8; 20]> {
        payload
            .chunks(piece_len)
            .map(|c| {
                let mut a = [0u8; 20];
                a.copy_from_slice(Sha1::digest(c).as_slice());
                a
            })
            .collect()
    }

    /// Two files (20000 + 12000 bytes), 16384-byte pieces: piece 1 spans BOTH files.
    fn two_file_meta(name: &str) -> (TorrentMeta, Vec<u8>, Vec<u8>) {
        let a: Vec<u8> = (0..20000u32).map(|i| (i % 251) as u8).collect();
        let b: Vec<u8> = (0..12000u32).map(|i| (i % 241) as u8).collect();
        let mut payload = a.clone();
        payload.extend_from_slice(&b);
        let meta = TorrentMeta {
            name: name.to_string(),
            total_size: payload.len() as i64,
            piece_length: 16384,
            pieces: piece_hashes(&payload, 16384),
            files: vec![
                TorrentFile {
                    name: "dir/a.bin".into(),
                    size: a.len() as i64,
                },
                TorrentFile {
                    name: "b.bin".into(),
                    size: b.len() as i64,
                },
            ],
            from_files_list: true,
            infohash: "0".repeat(40),
            trackers: Vec::new(),
            private: false,
            web_seeds: Vec::new(),
        };
        (meta, a, b)
    }

    fn single_file_meta(name: &str, payload: &[u8]) -> TorrentMeta {
        TorrentMeta {
            name: name.to_string(),
            total_size: payload.len() as i64,
            piece_length: 16384,
            pieces: piece_hashes(payload, 16384),
            files: vec![TorrentFile {
                name: name.to_string(),
                size: payload.len() as i64,
            }],
            from_files_list: false,
            infohash: "1".repeat(40),
            trackers: Vec::new(),
            private: false,
            web_seeds: Vec::new(),
        }
    }

    #[test]
    fn url_list_accepts_one_string_and_a_list_and_drops_ftp_roots() {
        let one = dict(vec![("url-list", s("http://seed.test/t/"))]);
        let w = web_seeds_from_root(&one);
        assert_eq!(w.accepted, vec!["http://seed.test/t/".to_string()]);
        assert_eq!(w.dropped_non_http, 0);

        let many = dict(vec![(
            "url-list",
            BValue::List(vec![
                s("https://a.test/x"),
                s("ftp://ftp.test/x"),
                s("https://a.test/x"),
                s("   "),
            ]),
        )]);
        let w = web_seeds_from_root(&many);
        assert_eq!(w.accepted, vec!["https://a.test/x".to_string()]);
        assert_eq!(w.dropped_non_http, 1, "the ftp root is counted, not hidden");

        assert_eq!(web_seeds_from_root(&dict(vec![])).accepted.len(), 0);
    }

    #[test]
    fn url_list_beyond_the_cap_is_counted_not_kept() {
        let items: Vec<BValue> = (0..MAX_WEB_SEEDS + 5)
            .map(|i| s(&format!("http://seed{i}.test/")))
            .collect();
        let w = web_seeds_from_root(&dict(vec![("url-list", BValue::List(items))]));
        assert_eq!(w.accepted.len(), MAX_WEB_SEEDS);
        assert_eq!(w.dropped_over_cap, 5);
    }

    #[test]
    fn single_file_url_is_root_slash_name_with_percent_encoding() {
        let meta = single_file_meta("my file & more.bin", b"0123456789");
        let url = file_url("http://seed.test/t/", &meta, 0).unwrap();
        assert_eq!(url, "http://seed.test/t/my%20file%20%26%20more.bin");
    }

    #[test]
    fn multi_file_url_is_root_slash_name_slash_path() {
        let (meta, _, _) = two_file_meta("Root Dir");
        let url = file_url("https://seed.test/t", &meta, 0).unwrap();
        assert_eq!(url, "https://seed.test/t/Root%20Dir/dir/a.bin");
        let url = file_url("https://seed.test/t", &meta, 1).unwrap();
        assert_eq!(url, "https://seed.test/t/Root%20Dir/b.bin");
        assert!(file_url("ftp://seed.test/t", &meta, 0).is_err());
    }

    /// Serves a fixed path -> bytes map with Range support. `tamper` flips every byte
    /// of the named path so a hash mismatch can be proven.
    fn start_file_server(files: HashMap<String, Vec<u8>>, tamper: Option<String>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let files = Arc::new(files);
        let tamper = Arc::new(tamper);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let files = files.clone();
                let tamper = tamper.clone();
                std::thread::spawn(move || {
                    use std::io::{BufRead, BufReader, Write as _};
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut line = String::new();
                    if reader.read_line(&mut line).is_err() {
                        return;
                    }
                    let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
                    let mut range = String::new();
                    loop {
                        let mut h = String::new();
                        if reader.read_line(&mut h).is_err() || h.trim_end().is_empty() {
                            break;
                        }
                        if h.to_ascii_lowercase().starts_with("range:") {
                            range = h[6..].trim().to_string();
                        }
                    }
                    let mut s = stream;
                    let Some(body) = files.get(&path) else {
                        let _ = s.write_all(
                            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        );
                        return;
                    };
                    let mut body = body.clone();
                    if tamper.as_deref() == Some(path.as_str()) {
                        for b in body.iter_mut() {
                            *b ^= 0xFF;
                        }
                    }
                    let spec = range.trim_start_matches("bytes=").to_string();
                    let (a, b) = match spec.split_once('-') {
                        Some((a, b)) => (a.parse::<u64>().unwrap_or(0), b.parse::<u64>().ok()),
                        None => (0, None),
                    };
                    let total = body.len() as u64;
                    let end = b
                        .unwrap_or(total.saturating_sub(1))
                        .min(total.saturating_sub(1));
                    if a > end {
                        return;
                    }
                    let part = &body[a as usize..=end as usize];
                    let head = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        a,
                        end,
                        total,
                        part.len()
                    );
                    let _ = s.write_all(head.as_bytes());
                    let _ = s.write_all(part);
                });
            }
        });
        format!("http://127.0.0.1:{port}")
    }

    fn fixture_files(meta: &TorrentMeta, a: &[u8], b: &[u8]) -> HashMap<String, Vec<u8>> {
        let mut m = HashMap::new();
        m.insert(
            format!("/{}/dir/a.bin", encode_component(&meta.name)),
            a.to_vec(),
        );
        m.insert(
            format!("/{}/b.bin", encode_component(&meta.name)),
            b.to_vec(),
        );
        m
    }

    #[test]
    fn a_piece_that_spans_two_files_is_assembled_and_verified_over_http() {
        let (meta, a, b) = two_file_meta("Root Dir");
        let base = start_file_server(fixture_files(&meta, &a, &b), None);
        let cancel = AtomicBool::new(false);
        let piece = fetch_piece(&base, &meta, 1, "afraim72-test", &cancel).unwrap();
        let mut want = a[16384..].to_vec();
        want.extend_from_slice(&b);
        assert_eq!(piece.len(), want.len(), "piece 1 spans both files");
        assert_eq!(piece, want);
    }

    #[test]
    fn a_web_seed_piece_that_fails_its_hash_is_refused() {
        let (meta, a, b) = two_file_meta("Root Dir");
        let bad = format!("/{}/b.bin", encode_component(&meta.name));
        let base = start_file_server(fixture_files(&meta, &a, &b), Some(bad));
        let cancel = AtomicBool::new(false);
        let err = fetch_piece(&base, &meta, 1, "afraim72-test", &cancel).unwrap_err();
        assert!(
            err.contains("SHA-1") && err.contains("refused"),
            "got: {err}"
        );
    }

    /// A root that ignores `Range` (HTTP 200 with the whole document) is not a BEP 19 web
    /// seed. The failure has to name that instead of surfacing as a SHA-1 mismatch, which
    /// sends the next reader chasing corruption that is not there.
    #[test]
    fn a_web_seed_that_ignores_range_is_reported_as_such() {
        let (meta, a, _b) = two_file_meta("Root Dir");
        let body = a.clone();
        let port = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
            let addr = listener.local_addr().expect("addr");
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let Ok(mut s) = stream else { return };
                    let body = body.clone();
                    std::thread::spawn(move || {
                        let mut buf = [0u8; 4096];
                        let _ = s.read(&mut buf);
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = s.write_all(head.as_bytes());
                        let _ = s.write_all(&body);
                    });
                }
            });
            addr.port()
        };
        let base = format!("http://127.0.0.1:{port}");
        let cancel = AtomicBool::new(false);
        let err = fetch_piece(&base, &meta, 1, "afraim72-test", &cancel).unwrap_err();
        assert!(
            err.contains("does not support HTTP range requests"),
            "the reason must be the missing Range support, not a hash mismatch: {err}"
        );
    }

    #[test]
    fn fill_missing_writes_verified_pieces_across_files_at_their_offsets() {
        let (meta, a, b) = two_file_meta("Root Dir");
        let base = start_file_server(fixture_files(&meta, &a, &b), None);
        let dir = std::env::temp_dir().join(format!("a72-webseed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join(&meta.name);
        let mut seen = Vec::new();
        let cancel = AtomicBool::new(false);
        let report = fill_missing(
            &meta,
            &[base],
            &root,
            &[0, 1],
            "afraim72-test",
            &cancel,
            |p| seen.push(p),
        );
        assert_eq!(report.fetched, 2, "error: {}", report.last_error);
        assert!(report.failed_pieces.is_empty());
        assert_eq!(seen, vec![0, 1]);
        assert_eq!(std::fs::read(root.join("dir/a.bin")).unwrap(), a);
        assert_eq!(std::fs::read(root.join("b.bin")).unwrap(), b);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
