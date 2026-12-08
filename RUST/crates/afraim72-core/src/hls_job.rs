//! Ported from HlsJob.cs — HLS download per the corrected spec: AES-128 = AES-CBC (RFC 8216).

use std::io::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct HlsVariant {
    pub bandwidth: u64,
    pub url: String,
    pub name: Option<String>,
}

#[derive(Debug)]
pub struct HlsMedia {
    pub segments: Vec<String>,
    pub keys: Vec<String>,
    pub init_segment: Option<String>,
    /// R4-TR12 (TR11-C BROKEN 2): the playlist's EXT-X-MEDIA-SEQUENCE (RFC 8216
    /// §4.3.3.2); 0 when the tag is absent. Feeds the §5.2 IV rule in download_media.
    pub media_sequence: u64,
    /// R4-TR12: the IV= attribute declared on the (first) AES-128 EXT-X-KEY, when
    /// present. `None` ⇒ download_media derives each segment's IV from its media
    /// sequence number (RFC 8216 §5.2) instead of the old hard-coded all-zero IV.
    /// Legacy mirror of `key_ivs[0]` (kept for the single-key shape and callers that
    /// hand-build an HlsMedia); with MULTIPLE keys each segment consults the IV of
    /// the key that governs IT, not this one.
    pub declared_iv: Option<[u8; 16]>,
    /// R4-TR13 (XR5/TR12-C): the ACTIVE key per segment, resolved WHILE parsing
    /// (RFC 8216 §4.3.2.4: “the FIRST EXT-X-Key tag applies to each Media Segment
    /// until the next EXT-X-Key tag” — and METHOD=NONE declares UNENCRYPTED segments
    /// from there until the next key tag). Each entry indexes `keys` — `None` means
    /// the segment is plaintext. One entry per segment, same order.
    /// download_media falls back to the legacy keys[0] shape only when this vector
    /// is empty (a hand-built HlsMedia), never for a parsed playlist.
    pub segment_keys: Vec<Option<usize>>,
    /// R4-TR13: the IV declared ON EACH key line (per-key, not global): an IV=
    /// applies to the segments THAT key governs (RFC 8216 §5.2). One entry per
    /// `keys` entry, same order; `None` = that key declared no IV ⇒ the governing
    /// segments derive their IV from the media sequence number.
    pub key_ivs: Vec<Option<[u8; 16]>>,
}

fn resolve(base: &str, rel: &str) -> String {
    if rel.starts_with("http://") || rel.starts_with("https://") {
        return rel.to_string();
    }
    if let Ok(parsed) = url::Url::parse(base) {
        return parsed
            .join(rel)
            .map(|u| u.to_string())
            .unwrap_or_else(|_| rel.to_string());
    }
    rel.to_string()
}

/// EXT-X-STREAM-INF:BANDWIDTH=...,NAME="..." followed by a variant URI line.
pub fn parse_master(m3u8: &str, base_url: &str) -> Vec<HlsVariant> {
    let mut out = Vec::new();
    let mut pending: Option<(u64, Option<String>)> = None;
    for line in m3u8.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            if let Some(rest) = line.strip_prefix("#EXT-X-STREAM-INF:") {
                let mut bandwidth = 0u64;
                let mut name = None;
                for attr in rest.split(',') {
                    if let Some(bw) = attr.strip_prefix("BANDWIDTH=") {
                        bandwidth = bw.trim().parse().unwrap_or(0);
                    }
                    if let Some(n) = attr.strip_prefix("NAME=\"") {
                        name = Some(n.trim_end_matches('"').to_string());
                    }
                }
                pending = Some((bandwidth, name));
            }
            continue;
        }
        if let Some((bw, name)) = pending.take() {
            out.push(HlsVariant {
                bandwidth: bw,
                url: resolve(base_url, line),
                name,
            });
        }
    }
    out
}

/// R4-TR12: quote-aware attribute split for one EXT-X- tag — commas inside
/// `"quoted"` values are never separators (RFC 8216 §4.2 attribute lists), so a
/// URI containing a comma or a literal `IV=…` cannot poison the parse.
fn attrs(line: &str) -> Vec<(&str, &str)> {
    let mut parts = Vec::new();
    let mut in_quotes = false;
    let mut start = 0;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                parts.push(&line[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&line[start..]);
    parts
        .iter()
        .filter_map(|a| {
            let (k, v) = a.split_once('=')?;
            // quoted values keep their surrounding quotes stripped (URI="key.bin" ⇒ key.bin)
            Some((k.trim(), v.trim().trim_matches('"')))
        })
        .collect()
}

fn attr<'a>(list: &'a [(&'a str, &'a str)], name: &str) -> Option<&'a str> {
    list.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
}

/// R4-TR12: an EXT-X-KEY IV= attribute — `0x`-prefixed 32 hex digits (16 bytes),
/// RFC 8216 §5.2. A declared IV applies to every segment the key governs.
fn parse_iv_hex(raw: &str) -> Result<[u8; 16], String> {
    let h = raw
        .trim()
        .strip_prefix("0x")
        .or_else(|| raw.trim().strip_prefix("0X"))
        .unwrap_or(raw.trim());
    if h.len() != 32 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!(
            "EXT-X-KEY IV={raw} is not `0x` + 32 hex digits (16 bytes) — refusing"
        ));
    }
    let mut iv = [0u8; 16];
    for i in 0..16 {
        iv[i] = u8::from_str_radix(&h[2 * i..2 * i + 2], 16).map_err(|e| e.to_string())?;
    }
    Ok(iv)
}

/// R4-TR12 (RFC 8216 §5.2): when EXT-X-KEY declares NO IV, a segment's IV is its
/// media sequence number (EXT-X-MEDIA-SEQUENCE + the segment's 0-based playlist
/// index) as a 16-byte big-endian value. The old code hard-coded [0u8; 16] for
/// every segment and silently mis-decrypted any real-world AES-128 stream.
fn sequence_iv(seq: u64) -> [u8; 16] {
    let mut iv = [0u8; 16];
    iv[8..].copy_from_slice(&seq.to_be_bytes());
    iv
}

/// Parses a media playlist: segment URIs, EXT-X-KEY URIs, EXT-X-MAP init.
/// R4-TR12: also parses EXT-X-MEDIA-SEQUENCE and the declared IV, refuses any
/// EXT-X-KEY METHOD other than AES-128 / NONE, and refuses an AES-128 key line
/// with a missing/empty URI (an encrypted playlist without a key URI cannot be
/// downloaded — never pretend otherwise).
/// R4-TR13 (XR5/TR12-C): the ACTIVE key is resolved PER SEGMENT while parsing —
/// an AES-128 key tag governs every segment until the next EXT-X-KEY tag, a
/// METHOD=NONE tag marks the segments after it plaintext, and a LATER key tag
/// switches the key from there on (rotation). The old code collected every key
/// URI into `keys` but the downloader decrypted EVERYTHING with `keys[0]`: a
/// mid-stream METHOD=NONE stretch was MIS-DECRYPTED as if encrypted, and rotated
/// keys were silently collapsed to the first one.
pub fn parse_media(m3u8: &str, base_url: &str) -> Result<HlsMedia, String> {
    if !m3u8.contains("#EXTM3U") {
        return Err("not an M3U8 playlist".into());
    }
    let mut segments = Vec::new();
    let mut keys = Vec::new();
    let mut key_ivs: Vec<Option<[u8; 16]>> = Vec::new();
    let mut segment_keys: Vec<Option<usize>> = Vec::new();
    let mut init = None;
    let mut media_sequence: u64 = 0;
    let mut declared_iv: Option<[u8; 16]> = None;
    // the key the FOLLOWING segments are governed by (None = plaintext stretch)
    let mut active_key: Option<usize> = None;
    for line in m3u8.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            media_sequence = rest
                .trim()
                .parse()
                .map_err(|_| format!("bad EXT-X-MEDIA-SEQUENCE value: {rest}"))?;
        } else if let Some(rest) = line.strip_prefix("#EXT-X-KEY:") {
            // R4-TR12 (TR11-C BROKEN 2): METHOD must be matched EXACTLY. The old
            // `rest.contains("METHOD=AES-128")` let SAMPLE-AES (and any method whose
            // text merely contained the substring) pass silently.
            let list = attrs(rest);
            let method = attr(&list, "METHOD").unwrap_or("NONE");
            match method {
                // METHOD=NONE is the honest RFC way to mark an unencrypted stretch:
                // no key to collect, and the segments that FOLLOW are plaintext —
                // the active key is cleared here (R4-TR13: this used to be ignored,
                // so a mid-stream NONE stretch was mis-decrypted with keys[0]).
                "NONE" => {
                    active_key = None;
                }
                "AES-128" => {
                    let uri = attr(&list, "URI").unwrap_or("");
                    if uri.is_empty() {
                        return Err(
                            "EXT-X-KEY METHOD=AES-128 has no usable URI — refusing: encrypted segments cannot be downloaded without a key URI".into(),
                        );
                    }
                    keys.push(resolve(base_url, uri));
                    let iv = match attr(&list, "IV") {
                        Some(iv) => Some(parse_iv_hex(iv)?),
                        None => None,
                    };
                    if declared_iv.is_none() {
                        declared_iv = iv;
                    }
                    key_ivs.push(iv);
                    active_key = Some(keys.len() - 1);
                }
                other => {
                    return Err(format!(
                        "EXT-X-KEY METHOD={other} is not supported — only AES-128 (and NONE) are implemented; refusing instead of downloading garbage"
                    ));
                }
            }
        } else if let Some(rest) = line.strip_prefix("#EXT-X-MAP:") {
            let list = attrs(rest);
            if let Some(uri) = attr(&list, "URI") {
                if !uri.is_empty() {
                    init = Some(resolve(base_url, uri));
                }
            }
        } else if !line.is_empty() && !line.starts_with('#') {
            segments.push(resolve(base_url, line));
            // R4-TR13: record which key governs THIS segment at parse time
            segment_keys.push(active_key);
        }
    }
    if segments.is_empty() {
        return Err("media playlist has no segments".into());
    }
    Ok(HlsMedia {
        segments,
        keys,
        init_segment: init,
        media_sequence,
        declared_iv,
        segment_keys,
        key_ivs,
    })
}

fn decrypt_aes128_cbc(data: &[u8], key: &[u8], iv: &[u8]) -> Result<Vec<u8>, String> {
    if key.len() != 16 || iv.len() != 16 {
        return Err(format!(
            "AES-128 needs 16-byte key/iv, got {}/{}",
            key.len(),
            iv.len()
        ));
    }
    if !data.len().is_multiple_of(16) {
        return Err(format!(
            "ciphertext length {} is not a multiple of 16",
            data.len()
        ));
    }
    // manual CBC chain decrypt (HLS segments are whole AES blocks; strip PKCS#7 if present)
    use aes::cipher::{BlockDecrypt as _, KeyInit as _};
    let cipher = aes::Aes128::new_from_slice(key).map_err(|e| e.to_string())?;
    let mut prev: [u8; 16] = iv.try_into().map_err(|_| "bad iv length")?;
    let mut out = Vec::with_capacity(data.len());
    for chunk in data.chunks(16) {
        let mut block = aes::Block::clone_from_slice(chunk);
        cipher.decrypt_block(&mut block);
        let plain: Vec<u8> = block.iter().zip(prev.iter()).map(|(p, c)| p ^ c).collect();
        prev.copy_from_slice(chunk);
        out.extend_from_slice(&plain);
    }
    // strip PKCS#7 padding when it is well-formed
    if let Some(&pad) = out.last() {
        let p = pad as usize;
        if (1..=16).contains(&p)
            && out.len() >= p
            && out[out.len() - p..].iter().all(|&b| b as usize == p)
        {
            out.truncate(out.len() - p);
        }
    }
    Ok(out)
}

/// Sequential segment fetch with AES-CBC decryption.
/// R4-TR13 (XR5/TR12-C): the ACTIVE key is resolved PER SEGMENT from
/// `segment_keys` (parse-time truth, RFC 8216 §4.3.2.4) — a plaintext stretch
/// (METHOD=NONE) stays plaintext and rotated keys are fetched per governing URL
/// (the URL-keyed cache makes alternating keys cheap, so rotation is SUPPORTED,
/// not refused). The old loop always decrypted with `keys[0]`, mis-decrypting a
/// mid-stream NONE stretch and collapsing key rotation. Legacy fallback: a
/// hand-built HlsMedia with no `segment_keys` keeps the old keys[0] shape.
pub fn download_media(
    media: &HlsMedia,
    client: &reqwest::blocking::Client,
    out: &std::path::Path,
    cancel: &Arc<AtomicBool>,
) -> Result<u64, String> {
    download_media_reported(media, client, out, cancel, &mut |_| {})
}

/// R7-2 (HLS through add): `download_media` with a cumulative-bytes progress
/// reporter — the engine's HLS worker feeds the SAME live counters the HTTP
/// segment workers use. `progress(total_so_far)` fires after the init segment
/// and after every segment write; it never fires mid-segment.
pub fn download_media_reported(
    media: &HlsMedia,
    client: &reqwest::blocking::Client,
    out: &std::path::Path,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(u64),
) -> Result<u64, String> {
    let mut file = std::fs::File::create(out).map_err(|e| e.to_string())?;
    let mut total: u64 = 0;
    let mut key_cache: Option<(String, Vec<u8>)> = None;
    if let Some(init_url) = &media.init_segment {
        let bytes = client
            .get(init_url)
            .send()
            .map_err(|e| e.to_string())?
            .bytes()
            .map_err(|e| e.to_string())?;
        file.write_all(&bytes).map_err(|e| e.to_string())?;
        total += bytes.len() as u64;
        progress(total);
    }
    for (idx, seg) in media.segments.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled by user".into());
        }
        let bytes = client
            .get(seg)
            .send()
            .map_err(|e| format!("segment fetch failed: {e}"))?
            .bytes()
            .map_err(|e| e.to_string())?;
        // per-segment ACTIVE key: Some(index into keys) = AES-128 with that key,
        // None = plaintext (METHOD=NONE active, or no key tag seen yet)
        let active = if media.segment_keys.is_empty() {
            // legacy hand-built shape (no parse-time resolution): the old keys[0]
            // behavior, kept only so external constructors never change meaning
            if media.keys.is_empty() {
                None
            } else {
                Some(0)
            }
        } else {
            media.segment_keys.get(idx).copied().flatten()
        };
        let plain = match active {
            None => bytes.to_vec(),
            Some(ki) => {
                let key_url = media.keys.get(ki).ok_or_else(|| {
                    format!(
                        "segment {idx} names key #{ki} but the playlist has {} key(s)",
                        media.keys.len()
                    )
                })?;
                let key = match &key_cache {
                    Some((u, k)) if u == key_url => k.clone(),
                    _ => {
                        let k = client
                            .get(key_url)
                            .send()
                            .map_err(|e| format!("key fetch failed: {e}"))?
                            .bytes()
                            .map_err(|e| e.to_string())?
                            .to_vec();
                        key_cache = Some((key_url.clone(), k.clone()));
                        k
                    }
                };
                // R4-TR12 (TR11-C BROKEN 2, RFC 8216 §5.2): the IV is the one
                // declared ON THE GOVERNING key line when present; otherwise the
                // segment's media sequence number (EXT-X-MEDIA-SEQUENCE + its
                // 0-based index in this playlist), 16-byte big-endian. Derived
                // here, never guessed. (R4-TR13: per-KEY, not one global IV —
                // key2 without IV= after key1 with IV= must use sequence IVs.)
                let seq = media
                    .media_sequence
                    .checked_add(idx as u64)
                    .ok_or("media sequence number overflow while deriving the IV")?;
                let iv = match media.key_ivs.get(ki) {
                    Some(maybe_iv) => maybe_iv.unwrap_or_else(|| sequence_iv(seq)),
                    None => media.declared_iv.unwrap_or_else(|| sequence_iv(seq)),
                };
                decrypt_aes128_cbc(&bytes, &key, &iv)?
            }
        };
        file.write_all(&plain).map_err(|e| e.to_string())?;
        total += plain.len() as u64;
        progress(total);
    }
    Ok(total)
}

/// R7-2 (HLS through add): a URL is ENGINE-DRIVEN HLS when its scheme is
/// http/https AND its path — query string and fragment stripped,
/// case-insensitive — ends in `.m3u8` or `.m3u`, the two playlist extensions
/// HLS deployments actually serve. The scheme gate is deliberate: ftp:// or
/// magnet: links with a playlist name stay in their own pipelines (the FTP
/// client, the torrent manager), and add()/start() can trust this one answer
/// offline — no network probe happens here.
pub fn is_hls_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return false;
    }
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let lower_path = path.to_ascii_lowercase();
    lower_path.ends_with(".m3u8") || lower_path.ends_with(".m3u")
}

/// R7-2 (HLS through add): the engine-facing runner. Fetches `url` as a
/// playlist; a MASTER playlist (EXT-X-STREAM-INF present) resolves to its
/// HIGHEST-bandwidth variant (the honest "best quality" default — no ABR
/// window is invented), a MEDIA playlist is used as-is, and any non-playlist
/// body is refused by parse_media — never guessed into a download. Segments
/// then stream sequentially into `out` through download_media_reported, with
/// the same per-segment progress contract.
pub fn run_playlist(
    url: &str,
    client: &reqwest::blocking::Client,
    out: &std::path::Path,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(u64),
) -> Result<u64, String> {
    let text = fetch_text(client, url, "playlist")?;
    let media_url = match parse_master(&text, url)
        .into_iter()
        .max_by_key(|v| v.bandwidth)
    {
        Some(best) => {
            crate::app_log::info(&format!(
                "hls: variant {} selected (bandwidth {})",
                best.name.clone().unwrap_or_else(|| "(unnamed)".into()),
                best.bandwidth
            ));
            best.url
        }
        None => url.to_string(), // no EXT-X-STREAM-INF ⇒ treat the body as a media playlist
    };
    let media_text = if media_url == url {
        text
    } else {
        fetch_text(client, &media_url, "variant playlist")?
    };
    let media = parse_media(&media_text, &media_url)?;
    download_media_reported(&media, client, out, cancel, progress)
}

/// One GET that must succeed: non-2xx answers fail with the status named, and
/// connection errors carry what they hit — a playlist fetch is never retried
/// into a different resource.
fn fetch_text(client: &reqwest::blocking::Client, url: &str, what: &str) -> Result<String, String> {
    let resp = client
        .get(url)
        .send()
        .map_err(|e| format!("{what} fetch failed: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("{what} fetch got HTTP {}", status.as_u16()));
    }
    resp.text().map_err(|e| format!("{what} read failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- R7-2 (HLS through add): URL classification + the engine-facing runner --

    #[test]
    fn is_hls_url_matches_only_playlist_extensions() {
        assert!(is_hls_url("https://a.test/v/master.m3u8"));
        assert!(is_hls_url("https://a.test/v/media.M3U"));
        assert!(is_hls_url("https://a.test/v/master.m3u8?token=1#frag"));
        assert!(!is_hls_url("https://a.test/v/video.mp4"));
        assert!(
            !is_hls_url("https://a.test/v/master.m3u8x"),
            "the extension must END the path"
        );
        assert!(!is_hls_url("https://a.test/v/m3u8.txt"));
        assert!(!is_hls_url("magnet:?xt=urn:btih:abc"));
        assert!(
            !is_hls_url("ftp://a.test/v/master.m3u8"),
            "classification is scheme-blind but dispatch is not"
        );
    }

    #[test]
    fn run_playlist_selects_the_highest_bandwidth_variant_and_reports_progress() {
        use crate::test_http::{net_gate, TestServer};
        if !net_gate() {
            return;
        }
        let low = b"LOW-VARIANT-BYTES".to_vec();
        let high = b"HIGH-VARIANT-BYTES-LONGER".to_vec();
        let srv = TestServer::start();
        srv.mount(
            "/master.m3u8",
            200,
            &[("Content-Type", "application/vnd.apple.mpegurl")],
            b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1280000,NAME=\"720\"\nlow.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=2560000,NAME=\"1080\"\nhigh.m3u8\n",
        );
        srv.mount(
            "/low.m3u8",
            200,
            &[("Content-Type", "application/vnd.apple.mpegurl")],
            b"#EXTM3U\ns.ts\n",
        );
        srv.mount(
            "/high.m3u8",
            200,
            &[("Content-Type", "application/vnd.apple.mpegurl")],
            b"#EXTM3U\na.ts\nb.ts\n",
        );
        // both variant playlists sit at the playlist root, so their RELATIVE
        // segment URIs resolve to the server root too
        srv.mount("/s.ts", 200, &[("Content-Type", "video/mp2t")], &low);
        srv.mount("/a.ts", 200, &[("Content-Type", "video/mp2t")], &high[..9]);
        srv.mount("/b.ts", 200, &[("Content-Type", "video/mp2t")], &high[9..]);

        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let out = std::env::temp_dir().join(format!(
            "a72-hls-run-{}-{}.ts",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        let mut reported: Vec<u64> = Vec::new();
        let total = run_playlist(&srv.url("/master.m3u8"), &client, &out, &cancel, &mut |c| {
            reported.push(c);
        })
        .unwrap();
        let got = std::fs::read(&out).unwrap();
        assert_eq!(
            total as usize,
            high.len(),
            "total = the selected variant's payload"
        );
        assert_eq!(
            got, high,
            "the HIGHEST-bandwidth variant is downloaded, not the first"
        );
        assert!(
            reported.windows(2).all(|w| w[0] <= w[1]),
            "progress is monotonic non-decreasing, got {reported:?}"
        );
        assert_eq!(
            reported.last().copied().unwrap_or(0),
            total,
            "progress ends at the total"
        );
        std::fs::remove_file(&out).ok();
    }

    #[test]
    fn run_playlist_refuses_a_non_playlist_body() {
        use crate::test_http::{net_gate, TestServer};
        if !net_gate() {
            return;
        }
        let srv = TestServer::start();
        srv.mount(
            "/not-a-playlist.m3u8",
            200,
            &[("Content-Type", "text/html")],
            b"<html>hello</html>",
        );
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let out = std::env::temp_dir().join(format!(
            "a72-hls-refuse-{}-{}.ts",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        let err = run_playlist(
            &srv.url("/not-a-playlist.m3u8"),
            &client,
            &out,
            &cancel,
            &mut |_| {},
        );
        assert!(
            err.is_err(),
            "an HTML body behind an .m3u8 name is refused, never downloaded"
        );
        assert!(
            !std::path::Path::new(&out).exists(),
            "a refused playlist must never create the output file"
        );
    }

    #[test]
    fn master_playlist_maps_variants() {
        let m = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1280000,NAME=\"720\"\n720p.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=2560000\n1080p.m3u8\n";
        let v = parse_master(m, "https://cdn.test/hls/master.m3u8");
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].bandwidth, 1280000);
        assert_eq!(v[0].name.as_deref(), Some("720"));
        assert_eq!(v[0].url, "https://cdn.test/hls/720p.m3u8");
    }

    #[test]
    fn media_playlist_collects_segments_keys_and_init() {
        let m = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\",IV=0x00000000000000000000000000000001\n#EXT-X-MAP:URI=\"init.mp4\"\nseg0.ts\nseg1.ts\n";
        let media = parse_media(m, "https://cdn.test/hls/media.m3u8").unwrap();
        assert_eq!(media.segments.len(), 2);
        assert_eq!(media.keys, vec!["https://cdn.test/hls/key.bin"]);
        assert_eq!(
            media.init_segment.as_deref(),
            Some("https://cdn.test/hls/init.mp4")
        );
        // R4-TR12: the declared IV hex is parsed as exactly 16 bytes; an absent
        // EXT-X-MEDIA-SEQUENCE defaults to 0
        assert_eq!(
            media.declared_iv,
            Some([0u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]),
            "declared IV= hex must land in HlsMedia"
        );
        assert_eq!(media.media_sequence, 0);
    }

    #[test]
    fn non_m3u8_is_refused() {
        assert!(parse_media("hello world", "https://x.test/").is_err());
        assert!(parse_media("#EXTM3U\n", "https://x.test/").is_err());
    }

    // ---- R4-TR12 (TR11-C BROKEN 2): IV semantics + honest METHOD/URI refusals --

    #[test]
    fn media_sequence_is_parsed_and_drives_the_sequence_iv() {
        let m = "#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:7\n#EXT-X-KEY:METHOD=AES-128,URI=\"k\"\nseg0.ts\n";
        let media = parse_media(m, "https://x.test/m.m3u8").unwrap();
        assert_eq!(
            media.media_sequence, 7,
            "EXT-X-MEDIA-SEQUENCE must be parsed"
        );
        assert!(
            media.declared_iv.is_none(),
            "no IV= ⇒ sequence-derived IVs at download time"
        );
        // sequence_iv is the 16-byte BIG-ENDIAN form of the sequence number
        assert_eq!(
            sequence_iv(7),
            [0u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 7]
        );
        assert_eq!(
            sequence_iv(0x0102030405060708)[8..],
            [0x01u8, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]
        );
        assert_eq!(
            sequence_iv(0),
            [0u8; 16],
            "sequence 0 ⇒ the old all-zero IV exactly"
        );
    }

    #[test]
    fn sample_aes_and_any_other_method_are_refused_honestly() {
        // the OLD bug: `contains("METHOD=AES-128")` — SAMPLE-AES passed SILENTLY and
        // its ciphertext would have been written to disk as if it were plaintext
        for (playlist, method) in [
            (
                "#EXTM3U\n#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"k\"\nseg.ts\n",
                "SAMPLE-AES",
            ),
            (
                "#EXTM3U\n#EXT-X-KEY:METHOD=SAMPLE-AES-CTR,URI=\"k\"\nseg.ts\n",
                "SAMPLE-AES-CTR",
            ),
            ("#EXTM3U\n#EXT-X-KEY:METHOD=FOO,URI=\"k\"\nseg.ts\n", "FOO"),
        ] {
            let e = parse_media(playlist, "https://x.test/m.m3u8").unwrap_err();
            assert!(e.contains(method), "err={e}");
            assert!(e.contains("not supported"), "err={e}");
        }
        // the contains() trap in reverse: SAMPLE-AES-128 is NOT AES-128
        let e = parse_media(
            "#EXTM3U\n#EXT-X-KEY:METHOD=SAMPLE-AES-128,URI=\"k\"\nseg.ts\n",
            "https://x.test/m.m3u8",
        )
        .unwrap_err();
        assert!(e.contains("not supported"), "err={e}");
    }

    #[test]
    fn aes128_without_a_key_uri_is_refused_honestly() {
        for playlist in [
            "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128\nseg.ts\n",
            "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"\"\nseg.ts\n",
        ] {
            let e = parse_media(playlist, "https://x.test/m.m3u8").unwrap_err();
            assert!(e.contains("no usable URI"), "err={e}");
        }
    }

    #[test]
    fn a_malformed_declared_iv_is_refused_honestly() {
        for iv in ["0xZZ", "0x01", "1234", "0x000000000000000000000000000000zz"] {
            let playlist =
                format!("#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"k\",IV={iv}\nseg.ts\n");
            let e = parse_media(&playlist, "https://x.test/m.m3u8").unwrap_err();
            assert!(e.contains("32 hex digits"), "iv={iv} err={e}");
        }
    }

    #[test]
    fn method_none_stays_plaintext_and_collects_no_key() {
        let m = "#EXTM3U\n#EXT-X-KEY:METHOD=NONE\nseg.ts\n";
        let media = parse_media(m, "https://x.test/m.m3u8").unwrap();
        assert!(
            media.keys.is_empty(),
            "METHOD=NONE ⇒ no key, plaintext segments"
        );
        assert!(media.declared_iv.is_none());
        assert_eq!(
            media.segment_keys,
            vec![None],
            "a METHOD=NONE stretch records a plaintext (None) active key per segment"
        );
    }

    #[test]
    fn multi_key_playlists_resolve_the_active_key_per_segment() {
        // R4-TR13 (XR5/TR12-C): the old parse collected both key URIs but the
        // downloader decrypted EVERYTHING with keys[0] — a mid-stream METHOD=NONE
        // stretch was mis-decrypted and rotation collapsed to the first key. The
        // active key is now resolved per segment at parse time (RFC 8216 §4.3.2.4).
        let m = "#EXTM3U\n\
                 #EXT-X-KEY:METHOD=AES-128,URI=\"k1\",IV=0x00000000000000000000000000000001\n\
                 seg0.ts\n\
                 seg1.ts\n\
                 #EXT-X-KEY:METHOD=NONE\n\
                 seg2.ts\n\
                 #EXT-X-KEY:METHOD=AES-128,URI=\"k2\"\n\
                 seg3.ts\n";
        let media = parse_media(m, "https://x.test/m.m3u8").unwrap();
        assert_eq!(media.keys, vec!["https://x.test/k1", "https://x.test/k2"]);
        assert_eq!(
            media.segment_keys,
            vec![Some(0), Some(0), None, Some(1)],
            "k1 governs seg0/seg1, NONE marks seg2 plaintext, k2 governs seg3"
        );
        assert_eq!(
            media.key_ivs,
            vec![
                Some([0u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]),
                None
            ],
            "the IV= belongs to k1 only; k2 declared none ⇒ sequence IVs for its segments"
        );
        // single-key playlists keep the exact legacy shape
        let one = parse_media(
            "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"k\",IV=0x0000000000000000000000000000002A\nseg.ts\n",
            "https://x.test/m.m3u8",
        )
        .unwrap();
        assert_eq!(one.segment_keys, vec![Some(0)]);
        assert_eq!(one.key_ivs.len(), 1);
        assert_eq!(
            one.declared_iv, one.key_ivs[0],
            "declared_iv mirrors the single key's IV"
        );
    }

    #[test]
    fn aes128_cbc_decrypts_a_known_vector() {
        use aes::cipher::{BlockEncrypt as _, KeyInit as _};
        let key = [0x42u8; 16];
        let iv = [0x10u8; 16];
        // manual CBC encrypt of one block: P xor C_prev, then AES-encrypt
        let mut plain = b"AFRAIM72-HLS!".to_vec();
        while !plain.len().is_multiple_of(16) {
            plain.push((16 - plain.len() % 16) as u8);
        }
        let cipher = aes::Aes128::new_from_slice(&key).unwrap();
        let mut prev = iv;
        let mut out = Vec::new();
        for chunk in plain.chunks(16) {
            let mut block = [0u8; 16];
            for i in 0..16 {
                block[i] = chunk[i] ^ prev[i];
            }
            let mut b = aes::Block::from(block);
            cipher.encrypt_block(&mut b);
            prev.copy_from_slice(b.as_slice());
            out.extend_from_slice(b.as_slice());
        }
        let decrypted = decrypt_aes128_cbc(&out, &key, &iv).unwrap();
        assert_eq!(&decrypted[..13], b"AFRAIM72-HLS!");
    }

    /// AR-22 fixture (AFRAIM72): the LIVE-HLS deferred item, proven end-to-end on a
    /// std-only loopback server — master playlist → media playlist → AES-128 key →
    /// encrypted TS segments → download_media writes the DECRYPTED original bytes.
    /// The real live-edge/network behavior stays deferred by name; this fixture proves
    /// the whole parse+fetch+decrypt chain the live job reuses.
    #[test]
    fn loopback_end_to_end_master_to_decrypted_media() {
        use crate::test_http::{net_gate, TestServer};
        if !net_gate() {
            eprintln!("SKIP: no loopback in this sandbox");
            return;
        }
        // --- build the AES-128-CBC fixture: no IV declared on the key line and no
        //     EXT-X-MEDIA-SEQUENCE tag (both default), so RFC 8216 §5.2 puts each
        //     segment's IV at its MEDIA SEQUENCE NUMBER: seg0 → 0, seg1 → 1 (the
        //     old fixture wrongly encrypted BOTH segments with IV=0). Each segment
        //     is encrypted INDEPENDENTLY (download_media resets CBC per segment,
        //     exactly what the RFC prescribes), PKCS#7-padded so the decryptor
        //     returns the exact original.
        use aes::cipher::{BlockEncrypt as _, KeyInit as _};
        let key = [0x5Au8; 16];
        let orig = b"AFRAIM72-E2E-LIVE-HLS-FIXTURE-PAYLOAD-1234567890".to_vec();
        let cipher = aes::Aes128::new_from_slice(&key).unwrap();
        let encrypt_piece = |piece: &[u8], iv: [u8; 16]| -> Vec<u8> {
            let mut p = piece.to_vec();
            let pad = (16 - p.len() % 16) as u8;
            p.extend(std::iter::repeat_n(pad, pad as usize));
            let mut prev = iv;
            let mut ct = Vec::with_capacity(p.len());
            for chunk in p.chunks(16) {
                let mut block = [0u8; 16];
                for i in 0..16 {
                    block[i] = chunk[i] ^ prev[i];
                }
                let mut b = aes::Block::from(block);
                cipher.encrypt_block(&mut b);
                prev.copy_from_slice(b.as_slice());
                ct.extend_from_slice(b.as_slice());
            }
            ct
        };
        // two segments split at 32 bytes of PLAINTEXT (a whole-block boundary)
        let seg0 = encrypt_piece(&orig[..32], sequence_iv(0));
        let seg1 = encrypt_piece(&orig[32..], sequence_iv(1));

        // R4-TR12 case A: EXT-X-MEDIA-SEQUENCE: 7 with NO declared IV — the
        // decryptor MUST use the sequence numbers 7/8 as the segment IVs.
        let orig_seq = b"AFRAIM72-E2E-SEQ7-IV-IS-THE-MEDIA-SEQUENCE-NUMBER-7-AND-8".to_vec();
        let q0 = encrypt_piece(&orig_seq[..32], sequence_iv(7));
        let q1 = encrypt_piece(&orig_seq[32..], sequence_iv(8));

        // R4-TR12 case B: a DECLARED IV hex — both segments use exactly that IV.
        let declared_iv = parse_iv_hex("0x0000000000000000000000000000002A").unwrap();
        let orig_decl = b"AFRAIM72-E2E-DECLARED-IV-0x2A-GOVERNS-BOTH-SEGMENTS".to_vec();
        let s0 = encrypt_piece(&orig_decl[..32], declared_iv);
        let s1 = encrypt_piece(&orig_decl[32..], declared_iv);

        // R4-TR13 (XR5/TR12-C): key ROTATION + mid-stream plaintext — k1 (declared
        // IV=0x2B) governs r1, METHOD=NONE marks r2 PLAINTEXT, k2 (no IV=) governs
        // r3 with its own bytes and a sequence-derived IV (media_sequence 0 + index
        // 2 ⇒ IV = sequence_iv(2)). The pre-fix loop decrypted everything with
        // keys[0]: r2 would have been garbage and r3 would have used k1's key.
        let k1 = [0x5Au8; 16];
        let k2 = [0x7Cu8; 16];
        let iv_2b = parse_iv_hex("0x0000000000000000000000000000002B").unwrap();
        let orig_r1 = b"AFRAIM72-E2E-ROTATE-SEG1-UNDER-KEY1-AND-DECLARED-IV-2B".to_vec();
        let orig_r2 = b"AFRAIM72-E2E-ROTATE-SEG2-IS-PLAINTEXT-METHOD-NONE-STRETCH".to_vec();
        let orig_r3 = b"AFRAIM72-E2E-ROTATE-SEG3-UNDER-KEY2-WITH-SEQUENCE-IV-2".to_vec();
        let r1 = {
            let c2 = aes::Aes128::new_from_slice(&k1).unwrap();
            let mut ct = Vec::new();
            let mut p = orig_r1.clone();
            let pad = (16 - p.len() % 16) as u8;
            p.extend(std::iter::repeat_n(pad, pad as usize));
            let mut prev = iv_2b;
            for chunk in p.chunks(16) {
                let mut block = [0u8; 16];
                for i in 0..16 {
                    block[i] = chunk[i] ^ prev[i];
                }
                let mut b = aes::Block::from(block);
                c2.encrypt_block(&mut b);
                prev.copy_from_slice(b.as_slice());
                ct.extend_from_slice(b.as_slice());
            }
            ct
        };
        let r2 = orig_r2.clone(); // METHOD=NONE stretch: served as-is
        let r3 = {
            let c2 = aes::Aes128::new_from_slice(&k2).unwrap();
            let mut ct = Vec::new();
            let mut p = orig_r3.clone();
            let pad = (16 - p.len() % 16) as u8;
            p.extend(std::iter::repeat_n(pad, pad as usize));
            let mut prev = sequence_iv(2);
            for chunk in p.chunks(16) {
                let mut block = [0u8; 16];
                for i in 0..16 {
                    block[i] = chunk[i] ^ prev[i];
                }
                let mut b = aes::Block::from(block);
                c2.encrypt_block(&mut b);
                prev.copy_from_slice(b.as_slice());
                ct.extend_from_slice(b.as_slice());
            }
            ct
        };
        let orig_rotate: Vec<u8> = orig_r1
            .iter()
            .chain(orig_r2.iter())
            .chain(orig_r3.iter())
            .copied()
            .collect();

        // --- serve master → media → key → segments on one loopback listener
        let srv = TestServer::start();
        let base = srv.url("/master.m3u8");
        srv.mount(
            "/master.m3u8",
            200,
            &[("Content-Type", "application/vnd.apple.mpegurl")],
            b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1280000,NAME=\"720\"\nmedia/720p.m3u8\n",
        );
        srv.mount(
            "/media/720p.m3u8",
            200,
            &[("Content-Type", "application/vnd.apple.mpegurl")],
            b"#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"keys/k.bin\"\nseg0.ts\nseg1.ts\n",
        );
        srv.mount(
            "/media/seq7.m3u8",
            200,
            &[("Content-Type", "application/vnd.apple.mpegurl")],
            b"#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:7\n#EXT-X-KEY:METHOD=AES-128,URI=\"keys/k.bin\"\nq0.ts\nq1.ts\n",
        );
        srv.mount(
            "/media/ivdecl.m3u8",
            200,
            &[("Content-Type", "application/vnd.apple.mpegurl")],
            b"#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"keys/k.bin\",IV=0x0000000000000000000000000000002A\ns0.ts\ns1.ts\n",
        );
        srv.mount(
            "/media/rotate.m3u8",
            200,
            &[("Content-Type", "application/vnd.apple.mpegurl")],
            b"#EXTM3U\n\
              #EXT-X-KEY:METHOD=AES-128,URI=\"keys/k1.bin\",IV=0x0000000000000000000000000000002B\n\
              r1.ts\n\
              #EXT-X-KEY:METHOD=NONE\n\
              r2.ts\n\
              #EXT-X-KEY:METHOD=AES-128,URI=\"keys/k2.bin\"\n\
              r3.ts\n",
        );
        srv.mount(
            "/media/keys/k.bin",
            200,
            &[("Content-Type", "application/octet-stream")],
            &key,
        );
        srv.mount(
            "/media/keys/k1.bin",
            200,
            &[("Content-Type", "application/octet-stream")],
            &k1,
        );
        srv.mount(
            "/media/keys/k2.bin",
            200,
            &[("Content-Type", "application/octet-stream")],
            &k2,
        );
        srv.mount(
            "/media/seg0.ts",
            200,
            &[("Content-Type", "video/mp2t")],
            &seg0,
        );
        srv.mount(
            "/media/seg1.ts",
            200,
            &[("Content-Type", "video/mp2t")],
            &seg1,
        );
        srv.mount("/media/q0.ts", 200, &[("Content-Type", "video/mp2t")], &q0);
        srv.mount("/media/q1.ts", 200, &[("Content-Type", "video/mp2t")], &q1);
        srv.mount("/media/s0.ts", 200, &[("Content-Type", "video/mp2t")], &s0);
        srv.mount("/media/s1.ts", 200, &[("Content-Type", "video/mp2t")], &s1);
        srv.mount("/media/r1.ts", 200, &[("Content-Type", "video/mp2t")], &r1);
        srv.mount("/media/r2.ts", 200, &[("Content-Type", "video/mp2t")], &r2);
        srv.mount("/media/r3.ts", 200, &[("Content-Type", "video/mp2t")], &r3);

        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        let out_path = |tag: &str| {
            std::env::temp_dir().join(format!(
                "a72-hls-e2e-{}-{nanos}-{tag}.ts",
                std::process::id()
            ))
        };
        // byte-perfect runner: fetch a mounted playlist → parse → download → decrypt,
        // and prove the written bytes equal `expected` exactly. Byte-perfection is the
        // PROOF the correct IV was used: a wrong IV yields garbage that can never match.
        let fetch_parse_download = |tag: &str, playlist_url: &str, expected: &[u8]| -> HlsMedia {
            let text = client.get(playlist_url).send().unwrap().text().unwrap();
            let media = parse_media(&text, playlist_url).unwrap();
            let out = out_path(tag);
            let total = download_media(&media, &client, &out, &cancel).unwrap();
            let written = std::fs::read(&out).unwrap();
            assert_eq!(
                total as usize,
                expected.len(),
                "total bytes = decrypted payload length ({tag})"
            );
            assert_eq!(
                written, expected,
                "download_media must produce the exact original plaintext ({tag})"
            );
            std::fs::remove_file(&out).ok();
            media
        };

        // 1) master playlist parses and the RELATIVE variant resolves to this server
        let master_text = client.get(&base).send().unwrap().text().unwrap();
        let variants = parse_master(&master_text, &base);
        assert_eq!(variants.len(), 1, "one variant expected");
        assert_eq!(variants[0].bandwidth, 1_280_000);
        assert_eq!(
            variants[0].url,
            srv.url("/media/720p.m3u8"),
            "relative variant URI must resolve against the master URL"
        );

        // 2) media playlist parses; key + segment URIs resolve to this server; NO
        //    declared IV and media_sequence defaults to 0
        let media_text = client.get(&variants[0].url).send().unwrap().text().unwrap();
        let media = parse_media(&media_text, &variants[0].url).unwrap();
        assert_eq!(
            media.segments,
            vec![srv.url("/media/seg0.ts"), srv.url("/media/seg1.ts")]
        );
        assert_eq!(media.keys, vec![srv.url("/media/keys/k.bin")]);
        assert_eq!(media.media_sequence, 0, "no EXT-X-MEDIA-SEQUENCE tag ⇒ 0");
        assert!(
            media.declared_iv.is_none(),
            "no IV= on the key line ⇒ sequence-derived IVs"
        );

        // 3) download_media fetches, decrypts and writes the ORIGINAL plaintext
        //    (segment IVs derived as media_sequence + index = 0/1)
        let m0 = fetch_parse_download("default", &variants[0].url, &orig);
        assert_eq!(m0.segments.len(), 2);

        // 4) R4-TR12 case A: MEDIA-SEQUENCE 7 and NO IV — the decryptor must use 7 (and 8)
        let seq_media = fetch_parse_download("seq7", &srv.url("/media/seq7.m3u8"), &orig_seq);
        assert_eq!(
            seq_media.media_sequence, 7,
            "EXT-X-MEDIA-SEQUENCE: 7 must be parsed"
        );
        assert!(
            seq_media.declared_iv.is_none(),
            "case A declares no IV — byte-perfection proves the sequence IVs 7/8 were used"
        );

        // 5) R4-TR12 case B: a declared IV hex governs every segment
        let decl_media = fetch_parse_download("ivdecl", &srv.url("/media/ivdecl.m3u8"), &orig_decl);
        assert_eq!(
            decl_media.declared_iv,
            Some(declared_iv),
            "the declared IV must be parsed as 16 bytes and drive the decryption"
        );
        assert_eq!(decl_media.media_sequence, 0);

        // 6) R4-TR13 (XR5/TR12-C): rotation + mid-stream METHOD=NONE, byte-perfect —
        //    the strongest proof that keys[0] collapse is gone: k1 decrypts r1, r2
        //    passes through UNTOUCHED (it was never ciphertext), k2 + sequence_iv(2)
        //    decrypts r3. Any key/IV confusion yields garbage that cannot match.
        let rot = fetch_parse_download("rotate", &srv.url("/media/rotate.m3u8"), &orig_rotate);
        assert_eq!(
            rot.segment_keys,
            vec![Some(0), None, Some(1)],
            "parse must resolve: k1 → r1, NONE → r2 plaintext, k2 → r3"
        );
        assert_eq!(rot.keys.len(), 2, "both rotated keys are collected");
        assert_eq!(rot.keys[0], srv.url("/media/keys/k1.bin"));
        assert_eq!(rot.keys[1], srv.url("/media/keys/k2.bin"));
        assert_eq!(
            rot.key_ivs[0],
            Some(iv_2b),
            "k1's declared IV is recorded per key"
        );
        assert!(
            rot.key_ivs[1].is_none(),
            "k2 declares no IV ⇒ sequence IV for r3"
        );
    }
}
