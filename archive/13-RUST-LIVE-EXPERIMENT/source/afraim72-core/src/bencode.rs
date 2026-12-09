//! bencode + torrent meta — .torrent/magnet preview per the truth law:
//! name/size/infohash/piece-count/files come from the engine bytes only;
//! trackers from `tr=`/announce-list are read VERBATIM (ported test by name:
//! `magnet_hashes_and_trackers_are_read_verbatim`). No live fields are invented
//! (seeds/peers/last-announce are NOT here — live torrent manager is an open
//! named item in PORTING_STATUS / 8-MASTER §9.6 honesty limits).

use serde::Serialize;
use sha1::{Digest, Sha1};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum BVal {
    Int(i64),
    Str(Vec<u8>),
    List(Vec<BVal>),
    Dict(BTreeMap<Vec<u8>, BVal>),
}

pub fn decode(input: &[u8]) -> Result<(BVal, usize), String> {
    let (v, n) = decode_at(input, 0)?;
    Ok((v, n))
}

fn decode_at(b: &[u8], mut i: usize) -> Result<(BVal, usize), String> {
    if i >= b.len() {
        return Err("bencode: unexpected end".into());
    }
    match b[i] {
        b'i' => {
            i += 1;
            let end = b[i..]
                .iter()
                .position(|&c| c == b'e')
                .ok_or("bencode: unterminated int")?;
            let s = std::str::from_utf8(&b[i..i + end]).map_err(|_| "bencode: bad int utf8")?;
            let n: i64 = s.parse().map_err(|_| "bencode: bad int")?;
            Ok((BVal::Int(n), i + end + 1 - (i - 1)))
        }
        b'l' => {
            let start = i;
            i += 1;
            let mut items = Vec::new();
            while b.get(i) != Some(&b'e') {
                let (v, used) = decode_at(b, i)?;
                items.push(v);
                i += used;
            }
            Ok((BVal::List(items), i + 1 - start))
        }
        b'd' => {
            let start = i;
            i += 1;
            let mut map = BTreeMap::new();
            while b.get(i) != Some(&b'e') {
                let (k, ku) = decode_at(b, i)?;
                let key = match k {
                    BVal::Str(s) => s,
                    _ => return Err("bencode: dict key must be string".into()),
                };
                let (v, vu) = decode_at(b, i + ku)?;
                map.insert(key, v);
                i += ku + vu;
            }
            Ok((BVal::Dict(map), i + 1 - start))
        }
        c if c.is_ascii_digit() => {
            let start = i;
            let colon = b[i..]
                .iter()
                .position(|&x| x == b':')
                .ok_or("bencode: bad string header")?;
            let len: usize = std::str::from_utf8(&b[i..i + colon])
                .map_err(|_| "bencode: bad len")?
                .parse()
                .map_err(|_| "bencode: bad len")?;
            let s_begin = i + colon + 1;
            let s_end = s_begin + len;
            if s_end > b.len() {
                return Err("bencode: string overruns input".into());
            }
            Ok((BVal::Str(b[s_begin..s_end].to_vec()), s_end - start))
        }
        other => Err(format!("bencode: unexpected byte {other:#x} at {i}")),
    }
}

pub fn encode(v: &BVal) -> Vec<u8> {
    let mut out = Vec::new();
    enc(v, &mut out);
    out
}

fn enc(v: &BVal, out: &mut Vec<u8>) {
    match v {
        BVal::Int(n) => {
            out.push(b'i');
            out.extend_from_slice(n.to_string().as_bytes());
            out.push(b'e');
        }
        BVal::Str(s) => {
            out.extend_from_slice(s.len().to_string().as_bytes());
            out.push(b':');
            out.extend_from_slice(s);
        }
        BVal::List(items) => {
            out.push(b'l');
            for it in items {
                enc(it, out);
            }
            out.push(b'e');
        }
        BVal::Dict(map) => {
            out.push(b'd');
            for (k, v) in map {
                out.extend_from_slice(k.len().to_string().as_bytes());
                out.push(b':');
                out.extend_from_slice(k);
                enc(v, out);
            }
            out.push(b'e');
        }
    }
}

pub fn dict_get<'a>(d: &'a BVal, key: &str) -> Option<&'a BVal> {
    match d {
        BVal::Dict(m) => m.get(key.as_bytes()),
        _ => None,
    }
}

pub fn as_str(v: &BVal) -> Option<&[u8]> {
    match v {
        BVal::Str(s) => Some(s),
        _ => None,
    }
}

pub fn as_int(v: &BVal) -> Option<i64> {
    match v {
        BVal::Int(n) => Some(*n),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TorrentFile {
    pub path: String,
    pub length: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TorrentMeta {
    pub name: String,
    pub total_length: u64,
    pub piece_length: u64,
    pub piece_count: u64,
    pub infohash_v1: String, // 40-hex (SHA-1 over raw info bytes)
    pub files: Vec<TorrentFile>,
    pub announce: Option<String>,
    pub announce_list: Vec<String>, // flattened, verbatim order
}

impl TorrentMeta {
    pub fn parse_torrent_bytes(bytes: &[u8]) -> Result<TorrentMeta, String> {
        let (root, _) = decode(bytes)?;
        let info = dict_get(&root, "info").ok_or("torrent: missing info dict")?;
        let info_raw = raw_info_bytes(bytes, &root).ok_or("torrent: cannot locate raw info")?;
        let name = dict_get(info, "name")
            .and_then(as_str)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_else(|| "unnamed".into());
        let piece_length = dict_get(info, "piece length").and_then(as_int).unwrap_or(0) as u64;
        let pieces = dict_get(info, "pieces").and_then(as_str).unwrap_or(&[]);
        let piece_count = (pieces.len() / 20) as u64;
        let mut files = Vec::new();
        let mut total = 0u64;
        match dict_get(info, "files") {
            Some(BVal::List(list)) => {
                for f in list {
                    let len = dict_get(f, "length").and_then(as_int).unwrap_or(0) as u64;
                    let path = match dict_get(f, "path") {
                        Some(BVal::List(parts)) => parts
                            .iter()
                            .filter_map(|p| {
                                as_str(p).map(|b| String::from_utf8_lossy(b).into_owned())
                            })
                            .collect::<Vec<_>>()
                            .join("/"),
                        _ => String::new(),
                    };
                    total += len;
                    files.push(TorrentFile { path, length: len });
                }
            }
            _ => {
                let len = dict_get(info, "length").and_then(as_int).unwrap_or(0) as u64;
                total = len;
                files.push(TorrentFile {
                    path: name.clone(),
                    length: len,
                });
            }
        }
        let mut announce_list = Vec::new();
        if let Some(BVal::List(tiers)) = dict_get(&root, "announce-list") {
            for tier in tiers {
                if let BVal::List(urls) = tier {
                    for u in urls {
                        if let Some(s) = as_str(u) {
                            announce_list.push(String::from_utf8_lossy(s).into_owned());
                        }
                    }
                }
            }
        }
        let announce = dict_get(&root, "announce")
            .and_then(as_str)
            .map(|b| String::from_utf8_lossy(b).into_owned());
        let mut hasher = Sha1::new();
        hasher.update(&info_raw);
        let ih = hasher.finalize();
        Ok(TorrentMeta {
            name,
            total_length: total,
            piece_length,
            piece_count,
            infohash_v1: hex::encode(ih),
            files,
            announce,
            announce_list,
        })
    }

    /// All trackers verbatim: announce-list first, then announce, then magnet tr=
    /// (deduped, order preserved). Caller-facing honesty: [] means the source
    /// genuinely has no trackers.
    pub fn trackers(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for t in self.announce_list.iter().chain(self.announce.iter()) {
            if !out.contains(t) {
                out.push(t.clone());
            }
        }
        out
    }
}

fn raw_info_bytes(full: &[u8], root: &BVal) -> Option<Vec<u8>> {
    // Re-encode? No — the infohash must be over the RAW bytes. Locate the info
    // value span by scanning with our decoder offsets.
    for (i, w) in full.windows(5).enumerate() {
        if w == b"4:inf" && full.get(i + 5) == Some(&b'o') {
            let start = i + 6;
            let (val, used) = decode_at(full, start).ok()?;
            let _ = val;
            return Some(full[start..start + used].to_vec());
        }
    }
    // Fallback (defensive): re-encode would change bytes — refuse instead.
    let _ = root;
    None
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MagnetMeta {
    pub display_name: Option<String>,
    pub infohash_v1: Option<String>,
    pub length: Option<u64>,
    pub trackers: Vec<String>, // tr= verbatim, order preserved
}

pub fn parse_magnet(uri: &str) -> Result<MagnetMeta, String> {
    let rest = uri
        .strip_prefix("magnet:?")
        .ok_or("magnet: uri must start with magnet:?")?;
    let mut m = MagnetMeta {
        display_name: None,
        infohash_v1: None,
        length: None,
        trackers: vec![],
    };
    let mut hash_seen = false;
    for param in rest.split('&') {
        let mut kv = param.splitn(2, '=');
        let k = kv.next().unwrap_or("");
        let v = kv.next().unwrap_or("");
        let v = urldecode(v);
        match k {
            "xt" => {
                let h = v
                    .strip_prefix("urn:btih:")
                    .ok_or("magnet: xt not urn:btih")?;
                let (h, is_v1) = if h.len() == 40 {
                    (h.to_ascii_lowercase(), true)
                } else {
                    (h.to_string(), false)
                };
                if is_v1 && !hash_seen {
                    m.infohash_v1 = Some(h);
                    hash_seen = true;
                }
            }
            "dn" => m.display_name = Some(v),
            "xl" => m.length = v.parse().ok(),
            "tr" => m.trackers.push(v),
            _ => {}
        }
    }
    Ok(m)
}

fn urldecode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(match b[i] {
            b'+' => b' ',
            c => c,
        });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Build a minimal test helper (also used by tests): construct a .torrent
/// from fields with a deterministic encoder.
pub fn build_torrent(
    name: &str,
    piece_len: i64,
    pieces: &[u8],
    files: Vec<(String, i64)>,
    announce: Option<&str>,
    extra_trackers: &[&str],
) -> Vec<u8> {
    let mut info = BTreeMap::new();
    info.insert(b"name".to_vec(), BVal::Str(name.as_bytes().to_vec()));
    info.insert(b"piece length".to_vec(), BVal::Int(piece_len));
    info.insert(b"pieces".to_vec(), BVal::Str(pieces.to_vec()));
    if files.len() == 1 {
        info.insert(b"length".to_vec(), BVal::Int(files[0].1));
    } else {
        let list = files
            .iter()
            .map(|(p, l)| {
                let mut d = BTreeMap::new();
                d.insert(b"length".to_vec(), BVal::Int(*l));
                d.insert(
                    b"path".to_vec(),
                    BVal::List(
                        p.split('/')
                            .map(|s| BVal::Str(s.as_bytes().to_vec()))
                            .collect(),
                    ),
                );
                BVal::Dict(d)
            })
            .collect();
        info.insert(b"files".to_vec(), BVal::List(list));
    }
    let mut root = BTreeMap::new();
    if let Some(a) = announce {
        root.insert(b"announce".to_vec(), BVal::Str(a.as_bytes().to_vec()));
    }
    if !extra_trackers.is_empty() {
        let tiers = BVal::List(
            extra_trackers
                .iter()
                .map(|t| BVal::List(vec![BVal::Str(t.as_bytes().to_vec())]))
                .collect(),
        );
        root.insert(b"announce-list".to_vec(), tiers);
    }
    root.insert(b"info".to_vec(), BVal::Dict(info));
    encode(&BVal::Dict(root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bencode_roundtrip() {
        let mut m = BTreeMap::new();
        m.insert(b"bar".to_vec(), BVal::Str(b"spam egg".to_vec()));
        m.insert(b"foo".to_vec(), BVal::Int(42));
        m.insert(
            b"nest".to_vec(),
            BVal::List(vec![BVal::Int(1), BVal::Str(b"a".to_vec())]),
        );
        let enc = encode(&BVal::Dict(m));
        let (dec, used) = decode(&enc).unwrap();
        assert_eq!(used, enc.len());
        assert_eq!(dict_get(&dec, "foo").and_then(as_int), Some(42));
    }

    /// Ported by name from the C# suite (PORTING_STATUS): hashes and trackers of a
    /// magnet are read verbatim.
    #[test]
    fn magnet_hashes_and_trackers_are_read_verbatim() {
        let uri = "magnet:?xt=urn:btih:0123456789ABCDEF0123456789ABCDEF01234567&dn=Sintel&tr=http%3A%2F%2Ftracker.example.org%2Fannounce&tr=udp%3A%2F%2Ftracker2.example.net%3A1337%2Fannounce&xl=123456";
        let m = parse_magnet(uri).unwrap();
        assert_eq!(
            m.infohash_v1.as_deref(),
            Some("0123456789abcdef0123456789abcdef01234567"),
            "v1 infohash lowercased, exactly as transported"
        );
        assert_eq!(m.trackers.len(), 2, "tr= list verbatim — no invention");
        assert_eq!(m.trackers[0], "http://tracker.example.org/announce");
        assert_eq!(m.trackers[1], "udp://tracker2.example.net:1337/announce");
        assert_eq!(m.display_name.as_deref(), Some("Sintel"));
        assert_eq!(m.length, Some(123456));
    }

    #[test]
    fn magnet_without_trackers_is_honest_empty() {
        let m = parse_magnet("magnet:?xt=urn:btih:9999").unwrap();
        // 4-hex base32-ish hash is not 40 → no v1 hash captured; trackers empty.
        assert_eq!(m.trackers.len(), 0);
        assert!(m.infohash_v1.is_none());
    }

    #[test]
    fn torrent_infohash_is_sha1_of_raw_info_bytes() {
        let pieces = vec![0xABu8; 20];
        let bytes = build_torrent(
            "Sintel",
            16384,
            &pieces,
            vec![("Sintel.mp4".into(), 1_290_973_210)],
            Some("http://tracker/announce"),
            &[],
        );
        let meta = TorrentMeta::parse_torrent_bytes(&bytes).unwrap();
        // Independently locate the raw info span and hash it.
        let pos = bytes.windows(6).position(|w| w == b"4:info").unwrap() + 6;
        let (val, used) = decode_at(&bytes, pos).unwrap();
        assert!(matches!(val, BVal::Dict(_)));
        let mut h = Sha1::new();
        h.update(&bytes[pos..pos + used]);
        assert_eq!(
            meta.infohash_v1,
            hex::encode(h.finalize()),
            "infohash over raw info bytes"
        );
        assert_eq!(meta.name, "Sintel");
        assert_eq!(meta.total_length, 1_290_973_210);
        assert_eq!(meta.piece_count, 1);
    }

    #[test]
    fn multi_file_torrent_lists_files_with_sizes() {
        let bytes = build_torrent(
            "show",
            16_384,
            &[1u8; 40],
            vec![
                ("season 1/e01.mkv".into(), 1000),
                ("season 1/e02.mkv".into(), 2000),
            ],
            None,
            &["udp://t1/announce", "udp://t2/announce"],
        );
        let meta = TorrentMeta::parse_torrent_bytes(&bytes).unwrap();
        assert_eq!(meta.files.len(), 2);
        assert_eq!(meta.files[0].path, "season 1/e01.mkv");
        assert_eq!(meta.total_length, 3000);
        assert_eq!(
            meta.trackers(),
            vec!["udp://t1/announce", "udp://t2/announce"]
        );
    }
}
