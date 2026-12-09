//! Ported from TorrentMeta.cs — bencode + .torrent/magnet parsing for our first-party
//! engine (owner decision D6). infohash = SHA-1 of the raw `info` dict bytes.

use sha1::{Digest as _, Sha1};

pub const MAX_BENCODE_DEPTH: u32 = 32;

#[derive(Debug, Clone, PartialEq)]
pub enum BValue {
    Int(i64),
    Bytes(Vec<u8>),
    List(Vec<BValue>),
    Dict(Vec<(Vec<u8>, BValue)>),
}

impl BValue {
    pub fn as_int(&self) -> Option<i64> {
        match self {
            BValue::Int(i) => Some(*i),
            _ => None,
        }
    }
    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            BValue::Bytes(b) => Some(b),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<String> {
        self.as_bytes()
            .map(|b| String::from_utf8_lossy(b).into_owned())
    }
    pub fn as_list(&self) -> Option<&[BValue]> {
        match self {
            BValue::List(l) => Some(l),
            _ => None,
        }
    }
    pub fn dict_get(&self, key: &str) -> Option<&BValue> {
        match self {
            BValue::Dict(d) => d
                .iter()
                .find(|(k, _)| k.as_slice() == key.as_bytes())
                .map(|(_, v)| v),
            _ => None,
        }
    }
}

pub fn parse(input: &[u8]) -> Result<BValue, String> {
    let (v, rest) = parse_value(input, 0)?;
    if !rest.is_empty() {
        return Err(format!(
            "{} trailing bytes after the bencode value",
            rest.len()
        ));
    }
    Ok(v)
}

fn parse_value(input: &[u8], depth: u32) -> Result<(BValue, &[u8]), String> {
    if depth > MAX_BENCODE_DEPTH {
        return Err("bencode nesting too deep".into());
    }
    if input.is_empty() {
        return Err("unexpected end of bencode data".into());
    }
    match input[0] {
        b'i' => {
            let end = memchr(input, b'e').ok_or("unterminated integer")?;
            let text = std::str::from_utf8(&input[1..end]).map_err(|_| "bad integer")?;
            let n: i64 = text.parse().map_err(|_| format!("bad integer {text}"))?;
            Ok((BValue::Int(n), &input[end + 1..]))
        }
        b'l' => {
            let mut rest = &input[1..];
            let mut items = Vec::new();
            loop {
                if rest.is_empty() {
                    return Err("unterminated list".into());
                }
                if rest[0] == b'e' {
                    return Ok((BValue::List(items), &rest[1..]));
                }
                let (v, r) = parse_value(rest, depth + 1)?;
                items.push(v);
                rest = r;
            }
        }
        b'd' => {
            let mut rest = &input[1..];
            let mut dict = Vec::new();
            loop {
                if rest.is_empty() {
                    return Err("unterminated dict".into());
                }
                if rest[0] == b'e' {
                    return Ok((BValue::Dict(dict), &rest[1..]));
                }
                let (k, r) = parse_value(rest, depth + 1)?;
                let key = k
                    .as_bytes()
                    .ok_or("dict key must be a byte string")?
                    .to_vec();
                if dict.iter().any(|(ek, _): &(Vec<u8>, BValue)| *ek == key) {
                    return Err("duplicate dict key".into());
                }
                if r.is_empty() {
                    return Err("dict missing value".into());
                }
                let (v, r2) = parse_value(r, depth + 1)?;
                dict.push((key, v));
                rest = r2;
            }
        }
        b'0'..=b'9' => {
            let colon = memchr(input, b':').ok_or("unterminated string length")?;
            let len_text = std::str::from_utf8(&input[..colon]).map_err(|_| "bad string length")?;
            let len: usize = len_text
                .parse()
                .map_err(|_| format!("bad string length {len_text}"))?;
            let start = colon + 1;
            // R4-TR6F-E (live note R4-TR6-C D8): `start + len` used to be unchecked — a
            // decimal length near usize::MAX overflowed the addition (panic in a plain
            // rustc build) instead of surfacing the honest refusal. checked_add makes the
            // behavior toolchain-independent: an impossible length is still just "longer
            // than the data".
            let end = start
                .checked_add(len)
                .ok_or_else(|| "string longer than the data".to_string())?;
            if end > input.len() {
                return Err("string longer than the data".into());
            }
            Ok((BValue::Bytes(input[start..end].to_vec()), &input[end..]))
        }
        b => Err(format!("unexpected bencode token {b}")),
    }
}

fn memchr(hay: &[u8], needle: u8) -> Option<usize> {
    hay.iter().position(|&b| b == needle)
}

pub fn encode(v: &BValue) -> Vec<u8> {
    let mut out = Vec::new();
    encode_into(v, &mut out);
    out
}

fn encode_into(v: &BValue, out: &mut Vec<u8>) {
    match v {
        BValue::Int(i) => {
            out.push(b'i');
            out.extend_from_slice(i.to_string().as_bytes());
            out.push(b'e');
        }
        BValue::Bytes(b) => {
            out.extend_from_slice(b.len().to_string().as_bytes());
            out.push(b':');
            out.extend_from_slice(b);
        }
        BValue::List(items) => {
            out.push(b'l');
            for it in items {
                encode_into(it, out);
            }
            out.push(b'e');
        }
        BValue::Dict(d) => {
            out.push(b'd');
            let mut sorted = d.clone();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            for (k, val) in sorted {
                out.extend_from_slice(k.len().to_string().as_bytes());
                out.push(b':');
                out.extend_from_slice(&k);
                encode_into(&val, out);
            }
            out.push(b'e');
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TorrentFile {
    pub name: String,
    pub size: i64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TorrentMeta {
    pub name: String,
    pub total_size: i64,
    pub piece_length: i32,
    pub pieces: Vec<[u8; 20]>,
    pub files: Vec<TorrentFile>,
    /// R5-TR-A-F (challenge C3): true when the document carried a `files` list — the
    /// multi-file layout route (torrent root folder + per-file relative paths).
    /// A one-entry `files` list must NOT be flattened through `sanitize` into the
    /// single-file route: its layout stays `Root/<path…>` exactly like the BitTorrent
    /// reference clients. False = the classic single-file `length` torrent, whose
    /// original route is kept verbatim (owner prohibition 7). The parser is the only
    /// place this bit can be derived honestly — `files[0].name` alone cannot tell a
    /// one-entry list from a single-file torrent.
    pub from_files_list: bool,
    pub infohash: String,
    pub trackers: Vec<String>,
    /// BEP 12 tiers, parallel to `trackers`: the index of the `announce-list` tier each
    /// tracker was declared in. The grouping is the document's, not ours - flattening it
    /// at parse time would leave the announce loop no way to honour a tier order.
    pub tracker_tiers: Vec<i32>,
    pub private: bool,
    /// BEP 19 web seeds: the http(s) roots from the document's `url-list`, already
    /// filtered (ftp roots and anything past the cap are dropped at parse and counted
    /// in `torrent_webseed::web_seeds_from_root`'s report). Empty = no web source.
    pub web_seeds: Vec<String>,
}

/// Slices the raw bytes of the `info` dict out of the document so the infohash can be
/// computed over the exact bytes (SHA-1), like every reference client does.
fn raw_info_bytes(input: &[u8]) -> Option<Vec<u8>> {
    // find '4:infod' then match the dict to its closing 'e'
    let needle = b"4:info";
    let mut pos = None;
    for i in 0..input.len() {
        if input[i..].starts_with(needle) {
            pos = Some(i + needle.len());
            break;
        }
    }
    let start = pos?;
    if start >= input.len() || input[start] != b'd' {
        return None;
    }
    let (_, rest) = parse_value(&input[start..], 0).ok()?;
    let end = input.len() - rest.len();
    Some(input[start..end].to_vec())
}

pub fn from_bytes(input: &[u8]) -> Result<TorrentMeta, String> {
    let root = parse(input)?;
    let info = root.dict_get("info").ok_or("torrent has no info dict")?;
    let piece_length_raw = info
        .dict_get("piece length")
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    // R5-TR-A-F (challenge C1 + C16): the piece length is signed and bounded. A negative
    // or zero value carries its own named error, and a value above i32::MAX is REFUSED
    // instead of being silently truncated by `as i32` (2^32 + 16384 used to wrap into a
    // bogus-but-plausible 16384 and fail later as a confusing SHA-1 mismatch).
    if piece_length_raw < 0 {
        return Err(format!(
            "negative-length: torrent piece length is {piece_length_raw}"
        ));
    }
    if piece_length_raw == 0 {
        return Err("zero-length: torrent piece length is zero".into());
    }
    if piece_length_raw > i32::MAX as i64 {
        return Err(format!(
            "torrent piece length {piece_length_raw} exceeds the i32 maximum {}",
            i32::MAX
        ));
    }
    let piece_length = piece_length_raw as i32;
    let pieces_raw = info
        .dict_get("pieces")
        .and_then(|v| v.as_bytes())
        .ok_or("torrent has no pieces")?;
    if pieces_raw.len() % 20 != 0 {
        return Err("pieces are not a multiple of 20 bytes".into());
    }
    let pieces: Vec<[u8; 20]> = pieces_raw
        .chunks(20)
        .map(|c| {
            let mut a = [0u8; 20];
            a.copy_from_slice(c);
            a
        })
        .collect();
    // R5-TR-A-E (owner directive 2, name validation): the torrent `name` is the root
    // of the whole multi-file layout — an empty one is a broken document, not a blank
    // canvas. Refused here instead of being carried into path building.
    let name = info
        .dict_get("name.utf-8")
        .or_else(|| info.dict_get("name"))
        .and_then(|v| v.as_str())
        .ok_or("torrent has no name")?;
    if name.trim().is_empty() {
        return Err("torrent has an empty name".into());
    }
    let mut files = Vec::new();
    let mut total = 0i64;
    if let Some(list) = info.dict_get("files").and_then(|v| v.as_list()) {
        for (i, f) in list.iter().enumerate() {
            let path_parts: Vec<String> = f
                .dict_get("path")
                .or_else(|| f.dict_get("path.utf-8"))
                .and_then(|v| v.as_list())
                .map(|parts| parts.iter().filter_map(|p| p.as_str()).collect())
                .unwrap_or_default();
            let size = f.dict_get("length").and_then(|v| v.as_int()).unwrap_or(0);
            // R5-TR-A-E (owner directive 2, per-file validation): every file entry must
            // carry a real relative path and a non-negative length. The old "unknown"
            // fallback invented a name for a broken entry and silently swallowed
            // negative sizes — both are honest refusals now (X-TOR guard below still
            // catches a fully empty `files` list with its literal message).
            // R5-TR-A-F (challenge C1): the refusal carries the greppable
            // `negative-length:` name. A ZERO-size entry stays legal here (real
            // torrents contain them) — the layout maps it to an empty span and the
            // flush skips it honestly instead of panicking.
            if size < 0 {
                return Err(format!(
                    "negative-length: torrent file {i} has a negative length ({size})"
                ));
            }
            if path_parts.is_empty() {
                return Err(format!("torrent file {i} has no path"));
            }
            let name = path_parts.join("/");
            total = total
                .checked_add(size)
                .ok_or("torrent total size overflows i64")?;
            files.push(TorrentFile { name, size });
        }
    } else {
        let size = info
            .dict_get("length")
            .and_then(|v| v.as_int())
            .unwrap_or(0);
        // R5-TR-A-F (challenge C1 — the BLOCKER): this single-file branch accepted any
        // signed `length`. A negative one built a zero-length download buffer and then
        // panicked the job thread at torrent_wire.rs:584 (`range end index 16384 out of
        // range for slice of length 0`) — reachable from a crafted .torrent plus an
        // attacker-owned piece hash, leaving the job stuck in Downloading. A zero one
        // downloads nothing. Both are refused AT PARSE now: the crafted document fails
        // at probe time and never reaches the wire. (Zero-size entries inside a
        // multi-file `files` list stay legal and are handled honestly downstream.)
        if size < 0 {
            return Err(format!("negative-length: torrent file length is {size}"));
        }
        if size == 0 {
            return Err("zero-length: torrent file length is zero".into());
        }
        total = size;
        files.push(TorrentFile {
            name: name.clone(),
            size,
        });
    }
    // R5-TR-A-F (challenge C3): whether the document used a `files` list is a parse-time
    // fact only this function can see; the multi-file route discriminator downstream
    // reads it instead of guessing from `files.len() > 1`.
    let from_files_list = info.dict_get("files").and_then(|v| v.as_list()).is_some();
    // X-TOR blocker fix (2026-12-04): a bencode-valid torrent with no file entries passed
    // parsing and made recheck/seed index files[0] out of bounds — panic inside the job
    // mutex poisoned the whole torrent surface (live-proven by reviewer X-TOR). Rejected
    // explicitly here instead; covers both the .torrent and the magnet-metadata path.
    if files.is_empty() {
        return Err("torrent has no files".into());
    }
    let info_bytes = raw_info_bytes(input).ok_or("cannot locate raw info bytes")?;
    let mut hasher = Sha1::new();
    hasher.update(&info_bytes);
    let infohash = hex::encode(hasher.finalize());
    let tiered = announce_list(&root);
    let trackers: Vec<String> = tiered.iter().map(|(u, _)| u.clone()).collect();
    let tracker_tiers: Vec<i32> = tiered.iter().map(|(_, t)| *t).collect();
    let web_seeds = crate::torrent_webseed::web_seeds_from_root(&root).accepted;
    let private = info
        .dict_get("private")
        .and_then(|v| v.as_int())
        .map(|v| v == 1)
        .unwrap_or(false);
    Ok(TorrentMeta {
        name,
        total_size: total,
        piece_length,
        pieces,
        files,
        from_files_list,
        infohash,
        trackers,
        tracker_tiers,
        private,
        web_seeds,
    })
}

/// The document's trackers with their BEP 12 tier. `announce-list` is a list of tiers,
/// each a list of trackers; the index of the outer list is the tier. The scalar
/// `announce` key sits in tier 0 too (BEP 12: it is the first tracker of the first tier).
/// A tracker listed twice keeps its first, lowest tier.
fn announce_list(root: &BValue) -> Vec<(String, i32)> {
    let mut out: Vec<(String, i32)> = Vec::new();
    if let Some(list) = root.dict_get("announce-list").and_then(|v| v.as_list()) {
        for (tier, group) in list.iter().enumerate() {
            if let Some(urls) = group.as_list() {
                for u in urls {
                    if let Some(s) = u.as_str() {
                        if !s.is_empty() && !out.iter().any(|(seen, _)| seen == &s.to_string()) {
                            out.push((s.to_string(), tier as i32));
                        }
                    }
                }
            }
        }
    }
    if let Some(announce) = root.dict_get("announce").and_then(|v| v.as_str()) {
        if !announce.is_empty() && !out.iter().any(|(seen, _)| seen == &announce.to_string()) {
            out.insert(0, (announce.to_string(), 0));
        }
    }
    out
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MagnetMeta {
    pub infohash: String,
    pub display_name: Option<String>,
    pub trackers: Vec<String>,
}

pub fn from_magnet(uri: &str) -> Result<MagnetMeta, String> {
    let lower = uri.trim();
    if !lower.to_ascii_lowercase().starts_with("magnet:?") {
        return Err(format!("not a magnet URI: {uri}"));
    }
    let query = &lower["magnet:?".len()..];
    let mut infohash = None;
    let mut display_name = None;
    let mut trackers = Vec::new();
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            match k.to_ascii_lowercase().as_str() {
                "xt" => {
                    let v_lower = v.to_ascii_lowercase();
                    if let Some(hex40) = v_lower.strip_prefix("urn:btih:") {
                        if hex40.len() == 40 && hex40.chars().all(|c| c.is_ascii_hexdigit()) {
                            infohash = Some(hex40.to_string());
                        } else if hex40.len() == 32
                            && hex40.chars().all(|c| c.is_ascii_alphanumeric())
                        {
                            // base32 (RFC 4648, no padding)
                            if let Some(bytes) = base32_decode(hex40) {
                                infohash = Some(hex::encode(bytes));
                            }
                        }
                    }
                }
                "dn" => display_name = Some(crate::download_names::percent_decode(v)),
                "tr" => {
                    let t = crate::download_names::percent_decode(v);
                    if !t.is_empty() && !trackers.contains(&t) {
                        trackers.push(t);
                    }
                }
                _ => {}
            }
        }
    }
    match infohash {
        Some(h) => Ok(MagnetMeta {
            infohash: h,
            display_name,
            trackers,
        }),
        None => Err("magnet URI has no usable btih infohash (40-hex or 32-base32)".into()),
    }
}

const BASE32_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn base32_decode(s: &str) -> Option<Vec<u8>> {
    let mut bits: Vec<u8> = Vec::new();
    for c in s.chars() {
        let idx = BASE32_ALPHABET
            .iter()
            .position(|&b| b == c.to_ascii_uppercase() as u8)? as u32;
        bits.extend(
            [
                (idx >> 4) & 1,
                (idx >> 3) & 1,
                (idx >> 2) & 1,
                (idx >> 1) & 1,
                idx & 1,
            ]
            .map(|x| x as u8),
        );
    }
    let mut out = Vec::new();
    for chunk in bits.chunks(8) {
        if chunk.len() < 8 {
            break;
        }
        let mut b = 0u8;
        for (i, bit) in chunk.iter().enumerate() {
            b |= (bit & 1) << (7 - i);
        }
        out.push(b);
    }
    Some(out)
}

/// -1 = do-not-download; otherwise clamp into 0..=2 (low/normal/max).
pub fn clamp_priority(p: i32) -> i32 {
    p.clamp(-1, 2)
}

impl TorrentMeta {
    /// The trackers paired with their tier. `tracker_tiers` comes from the parser; a meta
    /// built by hand without it falls back to one tracker per tier, which is what a flat
    /// list with no declared grouping means.
    pub fn trackers_by_tier(&self) -> Vec<(String, i32)> {
        self.trackers
            .iter()
            .enumerate()
            .map(|(i, url)| {
                let tier = self.tracker_tiers.get(i).copied().unwrap_or(i as i32);
                (url.clone(), tier)
            })
            .collect()
    }

    /// R5-TR-A-E (owner directive 2): re-derives the layout total from the per-file
    /// sizes. For every meta produced by [`from_bytes`] this equals the `total_size`
    /// field (the parser accumulates exactly these sizes, with a checked add), but the
    /// helper lets callers re-derive the global byte space without trusting the field
    /// blindly. Skipped-file selection and the piece↔file mapping both build on it.
    pub fn total_size(&self) -> i64 {
        self.files.iter().map(|f| f.size.max(0)).sum()
    }
}

/// Deterministic multi-file fixture (R5-TR-A-E, owner directive 2). Two files whose
/// global byte layout makes **piece 1 span both of them**:
///
/// - `alpha.bin` — 20000 bytes, `alpha[k] = (k % 251) as u8`
/// - `nested/beta.bin` — 12768 bytes, `beta[k] = (255 - (k % 253)) as u8`
///
/// Total 32768 bytes = 2 pieces of 16384. Piece 0 = `alpha.bin[0..16384]`; piece 1 =
/// `alpha.bin[16384..20000]` (3616 B) + `nested/beta.bin[0..12768]` (12768 B). The
/// nested directory exercises real parent creation on flush. The document is built
/// with `BValue::encode` and then parsed by the REAL `from_bytes` (no hand-made
/// meta), and the infohash is asserted against the raw info bytes. The very same
/// byte patterns are replicated in the Rust bin `a72-lt-loopback-multifile`
/// (crates/afraim72-tools, port of the former `crates/tools/lt_loopback_multifile.py`)
/// so the loopback swarm tool and the Rust tests prove the identical fixture.
pub struct MultiFileFixture {
    pub meta: TorrentMeta,
    /// The full .torrent document bytes as encoded above.
    pub doc: Vec<u8>,
    /// The raw `info` dict bytes (SHA-1 = infohash).
    pub info_bytes: Vec<u8>,
    /// The contiguous global payload: `alpha` followed by `beta`.
    pub payload: Vec<u8>,
    pub piece_len: usize,
    pub alpha: Vec<u8>,
    pub beta: Vec<u8>,
}

pub fn hand_built_multi_file_torrent() -> MultiFileFixture {
    let alpha: Vec<u8> = (0..20000usize).map(|k| (k % 251) as u8).collect();
    let beta: Vec<u8> = (0..12768usize).map(|k| (255 - (k % 253)) as u8).collect();
    let mut payload = alpha.clone();
    payload.extend_from_slice(&beta);
    let piece_len = 16384usize;
    let mut piece_hashes = Vec::new();
    for chunk in payload.chunks(piece_len) {
        piece_hashes.extend_from_slice(Sha1::digest(chunk).as_slice());
    }
    let root_name = "mfx-root";
    let file_entry = |path: &[&str], size: i64| {
        BValue::Dict(vec![
            (b"length".to_vec(), BValue::Int(size)),
            (
                b"path".to_vec(),
                BValue::List(
                    path.iter()
                        .map(|p| BValue::Bytes(p.as_bytes().to_vec()))
                        .collect(),
                ),
            ),
        ])
    };
    let info = BValue::Dict(vec![
        (
            b"files".to_vec(),
            BValue::List(vec![
                file_entry(&["alpha.bin"], alpha.len() as i64),
                file_entry(&["nested", "beta.bin"], beta.len() as i64),
            ]),
        ),
        (
            b"name".to_vec(),
            BValue::Bytes(root_name.as_bytes().to_vec()),
        ),
        (b"piece length".to_vec(), BValue::Int(piece_len as i64)),
        (b"pieces".to_vec(), BValue::Bytes(piece_hashes)),
    ]);
    let doc = encode(&BValue::Dict(vec![(b"info".to_vec(), info.clone())]));
    let meta = from_bytes(&doc).expect("multi-file fixture parses through the real parser");
    let info_bytes = encode(&info);
    assert_eq!(
        hex::encode(Sha1::digest(&info_bytes)),
        meta.infohash,
        "fixture info bytes must hash to the infohash"
    );
    // layout invariants pinned once, here, where every consumer can rely on them
    assert_eq!(meta.files.len(), 2);
    assert_eq!(meta.files[0].name, "alpha.bin");
    assert_eq!(meta.files[0].size, 20000);
    assert_eq!(meta.files[1].name, "nested/beta.bin");
    assert_eq!(meta.files[1].size, 12768);
    assert_eq!(meta.total_size, 32768);
    assert_eq!(meta.pieces.len(), 2);
    MultiFileFixture {
        meta,
        doc,
        info_bytes,
        payload,
        piece_len,
        alpha,
        beta,
    }
}

/// Exposed for wire-level prefix parsing: parse the first bencode value and return the
/// remainder of the input.
pub fn parse_value_public(input: &[u8]) -> Result<(BValue, &[u8]), String> {
    parse_value(input, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bencode_torrent() -> Vec<u8> {
        // a tiny single-file torrent
        let pieces: Vec<u8> = (0..20).collect(); // one fake piece hash
        encode(&BValue::Dict(vec![
            (
                b"announce".to_vec(),
                BValue::Bytes(b"https://tracker.test/announce".to_vec()),
            ),
            (
                b"announce-list".to_vec(),
                BValue::List(vec![BValue::List(vec![BValue::Bytes(
                    b"udp://tracker2.test:6969/announce".to_vec(),
                )])]),
            ),
            (
                b"info".to_vec(),
                BValue::Dict(vec![
                    (b"name".to_vec(), BValue::Bytes(b"clip.mp4".to_vec())),
                    (b"length".to_vec(), BValue::Int(1024)),
                    (b"piece length".to_vec(), BValue::Int(16384)),
                    (b"pieces".to_vec(), BValue::Bytes(pieces.clone())),
                ]),
            ),
        ]))
    }

    #[test]
    fn bencode_parse_and_encode_roundtrip() {
        let raw = bencode_torrent();
        let v = parse(&raw).unwrap();
        let re = encode(&v);
        let v2 = parse(&re).unwrap();
        assert_eq!(v, v2);
    }

    #[test]
    fn torrent_meta_reads_name_size_files_infohash_and_trackers() {
        let meta = from_bytes(&bencode_torrent()).unwrap();
        assert_eq!(meta.name, "clip.mp4");
        assert_eq!(meta.total_size, 1024);
        assert_eq!(meta.piece_length, 16384);
        assert_eq!(meta.files.len(), 1);
        assert_eq!(meta.infohash.len(), 40);
        assert!(meta
            .trackers
            .contains(&"https://tracker.test/announce".to_string()));
        assert!(meta
            .trackers
            .contains(&"udp://tracker2.test:6969/announce".to_string()));
    }

    /// BEP 12: `announce-list` is a list of tiers, not a flat list. The grouping has to
    /// survive the parse, or the announce loop has nothing to order by.
    #[test]
    fn announce_list_tiers_survive_the_parse() {
        let pieces: Vec<u8> = (0..20).collect();
        let doc = encode(&BValue::Dict(vec![
            (
                b"announce".to_vec(),
                BValue::Bytes(b"http://first.test/announce".to_vec()),
            ),
            (
                b"announce-list".to_vec(),
                BValue::List(vec![
                    BValue::List(vec![
                        BValue::Bytes(b"http://first.test/announce".to_vec()),
                        BValue::Bytes(b"http://second.test/announce".to_vec()),
                    ]),
                    BValue::List(vec![BValue::Bytes(
                        b"udp://third.test:6969/announce".to_vec(),
                    )]),
                ]),
            ),
            (
                b"info".to_vec(),
                BValue::Dict(vec![
                    (b"name".to_vec(), BValue::Bytes(b"clip.mp4".to_vec())),
                    (b"length".to_vec(), BValue::Int(1024)),
                    (b"piece length".to_vec(), BValue::Int(16384)),
                    (b"pieces".to_vec(), BValue::Bytes(pieces)),
                ]),
            ),
        ]));
        let meta = from_bytes(&doc).expect("document parses");
        assert_eq!(
            meta.trackers,
            vec![
                "http://first.test/announce".to_string(),
                "http://second.test/announce".to_string(),
                "udp://third.test:6969/announce".to_string(),
            ],
            "the scalar announce key is the first tracker of tier 0, and it is not repeated"
        );
        assert_eq!(
            meta.tracker_tiers,
            vec![0, 0, 1],
            "two trackers in tier 0, one in tier 1"
        );
        assert_eq!(
            meta.trackers_by_tier(),
            vec![
                ("http://first.test/announce".to_string(), 0),
                ("http://second.test/announce".to_string(), 0),
                ("udp://third.test:6969/announce".to_string(), 1),
            ]
        );
    }

    #[test]
    fn infohash_is_stable_across_equal_documents() {
        let a = from_bytes(&bencode_torrent()).unwrap().infohash;
        let b = from_bytes(&bencode_torrent()).unwrap().infohash;
        assert_eq!(a, b);
    }

    #[test]
    fn magnet_hashes_and_trackers_are_read_verbatim() {
        let m = from_magnet("magnet:?xt=urn:btih:0123456789ABCDEF0123456789ABCDEF01234567&dn=Test%20Name&tr=http%3A%2F%2Ft.test%2Fa&tr=udp%3A%2F%2Ft2.test%3A80").unwrap();
        assert_eq!(m.infohash, "0123456789abcdef0123456789abcdef01234567");
        assert_eq!(m.display_name.as_deref(), Some("Test Name"));
        assert_eq!(m.trackers.len(), 2);
        assert!(m.trackers[0].starts_with("http://t.test/"));
    }

    #[test]
    fn base32_magnet_infohash_decodes_to_hex() {
        // 32-char base32 of the 20 bytes 0x00..0x14: 'AA' prefix pattern; build via encode-free fixture
        let bytes: Vec<u8> = (0u8..20).collect();
        // encode manually
        let mut bits: Vec<u8> = Vec::new();
        for b in &bytes {
            for i in (0..8).rev() {
                bits.push((b >> i) & 1);
            }
        }
        let mut enc = String::new();
        for chunk in bits.chunks(5) {
            let mut idx = 0u32;
            for (i, bit) in chunk.iter().enumerate() {
                idx |= (*bit as u32) << (4 - i);
            }
            enc.push(BASE32_ALPHABET[idx as usize] as char);
        }
        let uri = format!("magnet:?xt=urn:btih:{enc}&dn=x");
        let m = from_magnet(&uri).unwrap();
        assert_eq!(m.infohash, hex::encode(bytes));
    }

    #[test]
    fn bad_magnets_are_refused() {
        assert!(from_magnet("https://x.test").is_err());
        assert!(from_magnet("magnet:?dn=only-name").is_err());
    }

    #[test]
    fn priorities_clamp_into_the_documented_range() {
        assert_eq!(clamp_priority(-5), -1);
        assert_eq!(clamp_priority(9), 2);
        assert_eq!(clamp_priority(1), 1);
    }

    #[test]
    fn multi_file_fixture_parses_with_real_hashes_and_total_size() {
        // R5-TR-A-E: the fixture goes through the REAL from_bytes parser and its piece
        // hashes are the real SHA-1 of the payload chunks — re-verified here, not trusted.
        let fx = hand_built_multi_file_torrent();
        assert_eq!(fx.meta.files.len(), 2);
        assert_eq!(fx.meta.files[0].name, "alpha.bin");
        assert_eq!(fx.meta.files[1].name, "nested/beta.bin");
        assert_eq!(fx.payload.len(), 32768);
        assert_eq!(&fx.payload[..20000], fx.alpha.as_slice());
        assert_eq!(&fx.payload[20000..], fx.beta.as_slice());
        // total_size() helper re-derives the same honest number
        assert_eq!(fx.meta.total_size(), 32768);
        assert_eq!(fx.meta.total_size(), fx.meta.total_size);
        // every piece hash is the real SHA-1 of its payload chunk
        for (i, want) in fx.meta.pieces.iter().enumerate() {
            let begin = i * fx.piece_len;
            let end = ((i + 1) * fx.piece_len).min(fx.payload.len());
            let mut h = Sha1::new();
            h.update(&fx.payload[begin..end]);
            assert_eq!(h.finalize().as_slice(), want.as_slice(), "piece {i} hash");
        }
        // the committed document re-parses to the same infohash
        let reparsed = from_bytes(&fx.doc).expect("re-parse");
        assert_eq!(reparsed.infohash, fx.meta.infohash);
        assert_eq!(reparsed.infohash.len(), 40);
    }

    #[test]
    fn torrent_with_empty_name_is_refused() {
        let doc = BValue::Dict(vec![(
            b"info".to_vec(),
            BValue::Dict(vec![
                (b"name".to_vec(), BValue::Bytes(b"   ".to_vec())),
                (b"length".to_vec(), BValue::Int(1024)),
                (b"piece length".to_vec(), BValue::Int(16384)),
                (b"pieces".to_vec(), BValue::Bytes(vec![0u8; 20])),
            ]),
        )]);
        let err = from_bytes(&encode(&doc)).unwrap_err();
        assert_eq!(
            err, "torrent has an empty name",
            "the literal refusal: {err}"
        );
    }

    #[test]
    fn torrent_file_with_negative_length_is_refused() {
        let doc = BValue::Dict(vec![(
            b"info".to_vec(),
            BValue::Dict(vec![
                (b"name".to_vec(), BValue::Bytes(b"evil.zip".to_vec())),
                (b"piece length".to_vec(), BValue::Int(16384)),
                (b"pieces".to_vec(), BValue::Bytes(vec![0u8; 20])),
                (
                    b"files".to_vec(),
                    BValue::List(vec![BValue::Dict(vec![
                        (b"length".to_vec(), BValue::Int(-5)),
                        (
                            b"path".to_vec(),
                            BValue::List(vec![BValue::Bytes(b"x.bin".to_vec())]),
                        ),
                    ])]),
                ),
            ]),
        )]);
        let err = from_bytes(&encode(&doc)).unwrap_err();
        assert_eq!(
            err, "negative-length: torrent file 0 has a negative length (-5)",
            "the literal refusal: {err}"
        );
    }

    #[test]
    fn a_negative_length_file_entry_is_refused_not_panic() {
        // R5-TR-A-F (challenge C1 BLOCKER, mission-required regression name): a crafted
        // bencode file entry with length -5 used to slip through the `files` branch and
        // (in the single-file twin of this bug) panic the download thread inside
        // torrent_wire.rs:584 with the job stuck in Downloading forever. The document is
        // REFUSED at parse — an Err, never a panic, never a download.
        let doc = BValue::Dict(vec![(
            b"info".to_vec(),
            BValue::Dict(vec![
                (b"name".to_vec(), BValue::Bytes(b"crafted.zip".to_vec())),
                (b"piece length".to_vec(), BValue::Int(16384)),
                (b"pieces".to_vec(), BValue::Bytes(vec![0u8; 20])),
                (
                    b"files".to_vec(),
                    BValue::List(vec![BValue::Dict(vec![
                        (b"length".to_vec(), BValue::Int(-5)),
                        (
                            b"path".to_vec(),
                            BValue::List(vec![BValue::Bytes(b"x.bin".to_vec())]),
                        ),
                    ])]),
                ),
            ]),
        )]);
        let err = from_bytes(&encode(&doc)).unwrap_err();
        assert!(
            err.starts_with("negative-length:"),
            "the named refusal: {err}"
        );
        assert!(err.contains("-5"), "the offending value is named: {err}");
    }

    #[test]
    fn a_single_file_torrent_with_negative_length_is_refused_not_panic() {
        // R5-TR-A-F (challenge C1 BLOCKER — the exact live vector from probe p2): the
        // single-file `length` branch torrent_meta.rs:270-272 accepted -5, built a
        // 0-byte download buffer and panicked the job thread at torrent_wire.rs:584
        // (attacker-owned pieces[0] passes SHA-1, then the copy_from_slice range
        // explodes). Refused at parse with the named error — the crafted torrent fails
        // at probe and never reaches the wire.
        let doc = BValue::Dict(vec![(
            b"info".to_vec(),
            BValue::Dict(vec![
                (b"name".to_vec(), BValue::Bytes(b"evil.bin".to_vec())),
                (b"length".to_vec(), BValue::Int(-5)),
                (b"piece length".to_vec(), BValue::Int(16384)),
                (b"pieces".to_vec(), BValue::Bytes(vec![0u8; 20])),
            ]),
        )]);
        let err = from_bytes(&encode(&doc)).unwrap_err();
        assert_eq!(
            err, "negative-length: torrent file length is -5",
            "the literal refusal: {err}"
        );
    }

    #[test]
    fn a_single_file_torrent_with_zero_length_is_refused_not_panic() {
        // R5-TR-A-F (challenge C1 twin): a zero-byte single-file torrent has no bytes to
        // download — refused with its own named error instead of "completing" an empty
        // file. Zero-size entries inside a multi-file `files` list stay legal.
        let doc = BValue::Dict(vec![(
            b"info".to_vec(),
            BValue::Dict(vec![
                (b"name".to_vec(), BValue::Bytes(b"empty.bin".to_vec())),
                (b"length".to_vec(), BValue::Int(0)),
                (b"piece length".to_vec(), BValue::Int(16384)),
                (b"pieces".to_vec(), BValue::Bytes(vec![0u8; 20])),
            ]),
        )]);
        let err = from_bytes(&encode(&doc)).unwrap_err();
        assert_eq!(
            err, "zero-length: torrent file length is zero",
            "the literal refusal: {err}"
        );
    }

    #[test]
    fn a_piece_length_outside_the_i32_range_is_refused_not_truncated() {
        // R5-TR-A-F (challenge C16): `as i32` used to truncate the piece length —
        // 2^32 + 16384 wrapped into a bogus-but-plausible 16384 (confusing later SHA-1
        // failures) and 2^40 wrapped to 0. Negative, zero and over-i32::MAX values are
        // refused with named errors now.
        let mk = |piece_len: i64| {
            encode(&BValue::Dict(vec![(
                b"info".to_vec(),
                BValue::Dict(vec![
                    (b"name".to_vec(), BValue::Bytes(b"t.bin".to_vec())),
                    (b"length".to_vec(), BValue::Int(1024)),
                    (b"piece length".to_vec(), BValue::Int(piece_len)),
                    (b"pieces".to_vec(), BValue::Bytes(vec![0u8; 20])),
                ]),
            )]))
        };
        let err = from_bytes(&mk(-16384)).unwrap_err();
        assert_eq!(
            err, "negative-length: torrent piece length is -16384",
            "{err}"
        );
        let err = from_bytes(&mk(0)).unwrap_err();
        assert_eq!(err, "zero-length: torrent piece length is zero", "{err}");
        let err = from_bytes(&mk(4_294_983_680i64 + 16384)).unwrap_err();
        assert!(
            err.contains("exceeds the i32 maximum"),
            "no silent truncation: {err}"
        );
    }

    #[test]
    fn a_one_entry_files_list_is_marked_as_the_multi_file_layout() {
        // R5-TR-A-F (challenge C3): a `files` list with ONE entry used to be
        // indistinguishable from a single-file torrent, so its multi-component path
        // ("Season 1/file.mkv") got flattened through `sanitize` into
        // "Season 1_file.mkv" OUTSIDE the torrent root. The parser now records the
        // parse-time fact (`from_files_list`) and the manager routes such a torrent
        // through the multi-file layout (Root/Season 1/file.mkv).
        let doc = BValue::Dict(vec![(
            b"info".to_vec(),
            BValue::Dict(vec![
                (b"name".to_vec(), BValue::Bytes(b"Show".to_vec())),
                (b"piece length".to_vec(), BValue::Int(16384)),
                (b"pieces".to_vec(), BValue::Bytes(vec![0u8; 20])),
                (
                    b"files".to_vec(),
                    BValue::List(vec![BValue::Dict(vec![
                        (b"length".to_vec(), BValue::Int(1024)),
                        (
                            b"path".to_vec(),
                            BValue::List(vec![
                                BValue::Bytes(b"Season 1".to_vec()),
                                BValue::Bytes(b"file.mkv".to_vec()),
                            ]),
                        ),
                    ])]),
                ),
            ]),
        )]);
        let meta = from_bytes(&encode(&doc)).expect("one-entry files list parses");
        assert!(
            meta.from_files_list,
            "a `files` list is the multi-file layout, even with one entry"
        );
        assert_eq!(meta.files.len(), 1);
        assert_eq!(meta.files[0].name, "Season 1/file.mkv");
        // the classic single-file `length` torrent keeps its original route marker
        let meta = from_bytes(&bencode_torrent()).expect("single-file parses");
        assert!(
            !meta.from_files_list,
            "a `length` torrent is NOT the multi-file layout"
        );
    }

    #[test]
    fn torrent_file_without_path_is_refused() {
        let doc = BValue::Dict(vec![(
            b"info".to_vec(),
            BValue::Dict(vec![
                (b"name".to_vec(), BValue::Bytes(b"broken.zip".to_vec())),
                (b"piece length".to_vec(), BValue::Int(16384)),
                (b"pieces".to_vec(), BValue::Bytes(vec![0u8; 20])),
                (
                    b"files".to_vec(),
                    BValue::List(vec![BValue::Dict(vec![(
                        b"length".to_vec(),
                        BValue::Int(5),
                    )])]),
                ),
            ]),
        )]);
        let err = from_bytes(&encode(&doc)).unwrap_err();
        assert_eq!(
            err, "torrent file 0 has no path",
            "the literal refusal: {err}"
        );
    }

    #[test]
    fn torrent_total_size_overflow_is_refused() {
        // two files of i64::MAX each used to wrap the i64 accumulator (debug panic,
        // release wrap); the checked add refuses the document instead.
        let doc = BValue::Dict(vec![(
            b"info".to_vec(),
            BValue::Dict(vec![
                (b"name".to_vec(), BValue::Bytes(b"huge.zip".to_vec())),
                (b"piece length".to_vec(), BValue::Int(16384)),
                (b"pieces".to_vec(), BValue::Bytes(vec![0u8; 20])),
                (
                    b"files".to_vec(),
                    BValue::List(vec![
                        BValue::Dict(vec![
                            (b"length".to_vec(), BValue::Int(i64::MAX)),
                            (
                                b"path".to_vec(),
                                BValue::List(vec![BValue::Bytes(b"a.bin".to_vec())]),
                            ),
                        ]),
                        BValue::Dict(vec![
                            (b"length".to_vec(), BValue::Int(i64::MAX)),
                            (
                                b"path".to_vec(),
                                BValue::List(vec![BValue::Bytes(b"b.bin".to_vec())]),
                            ),
                        ]),
                    ]),
                ),
            ]),
        )]);
        let err = from_bytes(&encode(&doc)).unwrap_err();
        assert_eq!(
            err, "torrent total size overflows i64",
            "the literal refusal: {err}"
        );
    }
    #[test]
    fn a_bencode_valid_torrent_without_file_entries_is_refused_not_panic() {
        // R3: the named regression test for the X-TOR BLOCKER (2026-12-04, live-proven
        // by reviewer X-TOR): a bencode-VALID document whose `files` list is empty used
        // to parse and then panic the job thread on files[0] — poisoning the whole
        // torrent surface. The guard at parse time refuses with the literal error and
        // this test pins it forever.
        let doc = BValue::Dict(vec![
            (
                b"info".to_vec(),
                BValue::Dict(vec![
                    (b"name".to_vec(), BValue::Bytes(b"empty.zip".to_vec())),
                    (b"piece length".to_vec(), BValue::Int(16384)),
                    // pieces present but the file list itself is EMPTY
                    (b"pieces".to_vec(), BValue::Bytes(vec![0u8; 20])),
                    (b"files".to_vec(), BValue::List(vec![])),
                ]),
            ),
            (
                b"announce".to_vec(),
                BValue::Bytes(b"http://127.0.0.1:9/announce".to_vec()),
            ),
        ]);
        let bytes = encode(&doc);
        let err = from_bytes(&bytes).unwrap_err();
        assert_eq!(err, "torrent has no files", "the literal refusal: {err}");
    }

    #[test]
    fn a_length_prefix_near_usize_max_is_a_clean_error_not_an_overflow() {
        // R4-TR6F-E (live note R4-TR6-C D8): `start + len` at the string-length branch used
        // to be plain addition — a decimal length near usize::MAX overflowed it, and a plain
        // rustc build panicked with "attempt to add with overflow" while the workspace build
        // wrapped. checked_add (torrent_meta.rs:116) makes the refusal toolchain-independent.
        // usize::MAX itself parses as usize on 64-bit, so the overflow path is really taken.
        let raw = format!("{}:x", usize::MAX);
        let err = parse(raw.as_bytes()).unwrap_err();
        assert_eq!(
            err, "string longer than the data",
            "the honest refusal: {err}"
        );
        // a length that cannot even parse as usize is refused just as cleanly
        let err = parse(b"999999999999999999999999999999:x").unwrap_err();
        assert!(err.contains("bad string length"), "{err}");
    }
}
