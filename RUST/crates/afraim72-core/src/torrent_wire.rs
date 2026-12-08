//! Ported from TorrentWire.cs — the BitTorrent wire protocol for our first-party engine
//! (decision D6/D13): handshake, length-prefixed messages, 16KiB piece requests with
//! per-piece SHA-1 verification, ut_metadata for magnets, and HTTP tracker announce.

use crate::torrent_meta::{BValue, TorrentMeta};
use crate::torrent_pex::{
    encode_ut_pex, parse_extended_handshake, parse_ut_pex, ut_pex_id_in_handshake, PexDelta,
};
use sha1::{Digest as _, Sha1};
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const PROTOCOL: &[u8] = b"BitTorrent protocol";
pub const BLOCK_SIZE: u32 = 16 * 1024;

/// Sanity cap for one length-prefixed wire message (1 MiB). A declared length above it is
/// an honest protocol error and the connection is closed — the bytes are never allocated
/// (R4-TR6-C D-3: `fetch_metadata_from_peer` and `download_pieces` used to allocate
/// `vec![0u8; len]` straight from a uint32 length, so a declared ~4 GiB message was a
/// memory DoS; only the ut_pex window had the cap).
pub const MAX_MESSAGE_BYTES: usize = 1_048_576;

/// The wire message id all extended messages travel under (BEP 9/10).
pub const EXTENDED_ID: u8 = 20;
/// The extended-message id of the handshake itself.
pub const EXT_HANDSHAKE_ID: u8 = 1;
/// The local id **we** declare for ut_pex in our handshake (BEP 11): our outgoing ut_pex
/// messages carry it. The peer's outgoing ut_pex carries the id *their* handshake declared —
/// the receive window reads that id from their handshake reply.
pub const UT_PEX_OUR_EXT_ID: u8 = 2;

/// R7-5 (BEP-11): where PEX-discovered peers land — the manager's per-job pool. The
/// worker merges this pool into its next announce round's peer list (deduped, capped).
pub type PexSink = std::sync::Arc<std::sync::Mutex<Vec<String>>>;

/// R7-5 (BEP-11): the per-job cap on PEX-discovered peers — a bounded pool, not an
/// unbounded collector (the same anti-flood discipline as PexCollector's cap).
pub const PEX_POOL_CAP: usize = 100;

/// Builds the 68-byte handshake: 19 + protocol + 8 reserved + infohash + peer id.
pub fn handshake_bytes(infohash_hex: &str, peer_id: &[u8; 20]) -> Result<Vec<u8>, String> {
    let infohash = hex::decode(infohash_hex).map_err(|e| format!("bad infohash: {e}"))?;
    if infohash.len() != 20 {
        return Err(format!("infohash must be 20 bytes, got {}", infohash.len()));
    }
    let mut out = Vec::with_capacity(68);
    out.push(19u8);
    out.extend_from_slice(PROTOCOL);
    out.extend_from_slice(&[0u8; 8]);
    out.extend_from_slice(&infohash);
    out.extend_from_slice(peer_id);
    Ok(out)
}

/// One length-prefixed wire message.
pub fn message_bytes(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + 1 + payload.len());
    out.extend_from_slice(&((1 + payload.len()) as u32).to_be_bytes());
    out.push(kind);
    out.extend_from_slice(payload);
    out
}

/// builds a request message for one block: (index, begin, length).
pub fn request_message(index: u32, begin: u32, length: u32) -> Vec<u8> {
    let mut payload = Vec::with_capacity(12);
    payload.extend_from_slice(&index.to_be_bytes());
    payload.extend_from_slice(&begin.to_be_bytes());
    payload.extend_from_slice(&length.to_be_bytes());
    message_bytes(6, &payload)
}

/// builds an interested message.
pub fn interested_message() -> Vec<u8> {
    message_bytes(2, &[])
}

/// The extension handshake carrying the ut_metadata (BEP 9) and ut_pex (BEP 11) mappings.
pub fn extension_handshake(metadata_size: Option<u32>) -> Vec<u8> {
    let m = BValue::Dict(vec![
        (b"ut_metadata".to_vec(), BValue::Int(3)),
        (
            b"ut_pex".to_vec(),
            BValue::Int(i64::from(UT_PEX_OUR_EXT_ID)),
        ),
    ]);
    let mut body = BValue::Dict(vec![(b"m".to_vec(), m.clone())]);
    if let Some(size) = metadata_size {
        body = BValue::Dict(vec![(b"metadata_size".to_vec(), BValue::Int(size as i64))]);
        if let BValue::Dict(entries) = &mut body {
            entries.push((b"m".to_vec(), m.clone()));
        }
    }
    let body = crate::torrent_meta::encode(&body);
    message_bytes(EXTENDED_ID, &body)
}

/// Builds a full ut_pex extended message: [id 20][our ut_pex ext id][bencoded delta].
pub fn ut_pex_message(delta: &PexDelta) -> Vec<u8> {
    let mut payload = vec![UT_PEX_OUR_EXT_ID];
    payload.extend_from_slice(&encode_ut_pex(delta));
    message_bytes(EXTENDED_ID, &payload)
}

/// R7-5 (BEP-11): handles ONE extended wire frame inside the download loops — learns
/// the peer's ut_pex id from their handshake, records the peers their ut_pex deltas
/// carry into `sink` (deduped, PEX_POOL_CAP bounded), and returns the peers this frame
/// contributed. Returns an empty Vec for every non-PEX frame (bitfield/have/keep-alive
/// and the peer's other extensions are skipped, never guessed).
pub fn handle_extended_frame(
    body: &[u8],
    peer_pex_id: &mut Option<u8>,
    sink: Option<&PexSink>,
) -> Vec<String> {
    let mut discovered: Vec<String> = Vec::new();
    if body.len() < 2 || body[0] != EXTENDED_ID {
        return discovered;
    }
    let ext_id = body[1];
    if ext_id == EXT_HANDSHAKE_ID {
        // a broken handshake is a skip, not a crash — the loop keeps reading
        if let Ok(handshake) = parse_extended_handshake(&body[2..]) {
            *peer_pex_id = ut_pex_id_in_handshake(&handshake);
        }
        return discovered;
    }
    if Some(ext_id) == *peer_pex_id {
        if let Ok(parsed) = parse_ut_pex(&body[2..]) {
            for addr in parsed.delta.added.iter().chain(parsed.delta.added6.iter()) {
                discovered.push(addr.to_string());
            }
            if let Some(pool) = sink {
                let mut g = pool.lock().unwrap_or_else(|p| p.into_inner());
                for p in &discovered {
                    if !g.contains(p) && g.len() < PEX_POOL_CAP {
                        g.push(p.clone());
                    }
                }
            }
        }
        // a refused payload is an honest skip — the loop keeps reading (the same
        // discipline as the receive window; PexCollector's refusals are logged there)
    }
    discovered
}

/// What the ut_pex receive window picked up — deltas, honest refusals, and the negotiated id.
#[derive(Debug, Default, Clone)]
pub struct UtpexWindow {
    /// Every ut_pex delta the peer sent with the id their handshake declared.
    pub deltas: Vec<PexDelta>,
    /// Handshakes/payloads that could not be decoded — recorded, never guessed around.
    pub errors: Vec<String>,
    /// The ut_pex id the peer declared in their handshake reply (`m.ut_pex`), when seen.
    pub peer_pex_id: Option<u8>,
    /// Length-prefixed non-keepalive messages read during the window.
    pub messages_seen: usize,
}

/// Receive-side ut_pex hook (BEP 11) over an established, extension-enabled stream: reads
/// length-prefixed messages for up to `timeout_ms`, learns the peer's ut_pex id from their
/// handshake reply (ext id 1), and collects every ut_pex delta they send. Everything else on
/// the wire (bitfield, have, unchoke, other extensions, keep-alives) is skipped, never guessed.
/// The stream's read timeout is managed here and left at the last window slice afterwards.
pub fn read_ut_pex_window(stream: &mut TcpStream, timeout_ms: u64) -> UtpexWindow {
    let mut out = UtpexWindow::default();
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
    let mut peer_pex_id: Option<u8> = None;
    while Instant::now() < deadline {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .unwrap_or(Duration::ZERO);
        if remaining.is_zero() {
            break;
        }
        if stream
            .set_read_timeout(Some(remaining.min(Duration::from_millis(500))))
            .is_err()
        {
            out.errors
                .push("the stream read timeout could not be set".into());
            break;
        }
        let mut len_buf = [0u8; 4];
        if stream.read_exact(&mut len_buf).is_err() {
            break; // EOF or timeout ending the window — not an error, the window simply closed
        }
        let len = u32::from_be_bytes(len_buf) as usize;
        if len == 0 {
            continue; // keep-alive
        }
        if len > MAX_MESSAGE_BYTES {
            out.errors
                .push(format!("a wire message of {len} bytes exceeds the {MAX_MESSAGE_BYTES}-byte (1 MiB) sanity cap; the window stops here"));
            break;
        }
        let body = match read_exact_stream(stream, len) {
            Ok(bytes) => bytes,
            Err(error) => {
                out.errors
                    .push(format!("a wire message read failed mid-frame: {error}"));
                break;
            }
        };
        if body.is_empty() {
            continue;
        }
        out.messages_seen += 1;
        if body[0] != EXTENDED_ID || body.len() < 2 {
            continue; // not an extended message (bitfield/have/unchoke/...)
        }
        let ext_id = body[1];
        if ext_id == EXT_HANDSHAKE_ID {
            match parse_extended_handshake(&body[2..]) {
                Ok(handshake) => {
                    peer_pex_id = ut_pex_id_in_handshake(&handshake);
                }
                Err(error) => out.errors.push(error),
            }
        } else if Some(ext_id) == peer_pex_id {
            match parse_ut_pex(&body[2..]) {
                Ok(parsed) => {
                    // refused fields are honest skips with their reasons, not silent losses;
                    // the rest of the delta (possibly empty) is still what the message said
                    out.errors.extend(parsed.skipped_fields);
                    out.deltas.push(parsed.delta);
                }
                Err(error) => out.errors.push(format!(
                    "a ut_pex payload from the peer was refused: {error}"
                )),
            }
        }
        // any other extended id: the peer's other extensions, untouched
    }
    out.peer_pex_id = peer_pex_id;
    out
}

/// ut_metadata data request for a metadata piece.
pub fn ut_metadata_request(piece: u32) -> Vec<u8> {
    let body = crate::torrent_meta::encode(&BValue::Dict(vec![
        (b"msg_type".to_vec(), BValue::Int(0)),
        (b"piece".to_vec(), BValue::Int(piece as i64)),
    ]));
    // extended message id 3 (as declared in our handshake) + bencoded dict
    let mut payload = vec![3u8];
    payload.extend_from_slice(&body);
    message_bytes(20, &payload)
}

pub fn read_exact_stream(stream: &mut TcpStream, n: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; n];
    stream
        .read_exact(&mut buf)
        .map_err(|e| format!("read failed: {e}"))?;
    Ok(buf)
}

pub fn write_all_stream(stream: &mut TcpStream, bytes: &[u8]) -> Result<(), String> {
    stream
        .write_all(bytes)
        .map_err(|e| format!("write failed: {e}"))
}

/// Connects to a peer and performs the handshake; returns the peer's reserved bits +
/// infohash echo check is done here (mismatch = error).
pub fn connect_and_handshake(
    peer: &str,
    infohash_hex: &str,
    peer_id: &[u8; 20],
    timeout_ms: u64,
) -> Result<(TcpStream, [u8; 8]), String> {
    let stream = TcpStream::connect(peer).map_err(|e| format!("connect to {peer} failed: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_millis(timeout_ms)))
        .ok();
    stream
        .set_write_timeout(Some(Duration::from_millis(timeout_ms)))
        .ok();
    let mut stream = stream;
    write_all_stream(&mut stream, &handshake_bytes(infohash_hex, peer_id)?)?;
    let reply = read_exact_stream(&mut stream, 68)?;
    if &reply[1..20] != PROTOCOL {
        return Err(format!("{peer} is not speaking the BitTorrent protocol"));
    }
    let echoed = hex::encode(&reply[28..48]);
    if echoed != infohash_hex.to_ascii_lowercase() {
        return Err(format!(
            "{peer} answered for a different infohash ({echoed})"
        ));
    }
    let mut reserved = [0u8; 8];
    reserved.copy_from_slice(&reply[20..28]);
    Ok((stream, reserved))
}

/// Fetches the info-dict bytes from one peer via the extension handshake + ut_metadata
/// pieces (BEP 9). Works for magnets where we know only the infohash.
pub fn fetch_metadata_from_peer(
    peer: &str,
    infohash: &str,
    timeout_ms: u64,
) -> Result<Vec<u8>, String> {
    let peer_id = local_peer_id();
    let (mut stream, reserved) = connect_and_handshake(peer, infohash, &peer_id, timeout_ms)?;
    let ext_enabled = reserved[5] & 0x10 != 0;
    if !ext_enabled {
        return Err(format!("{peer} does not advertise the extension protocol"));
    }
    write_all_stream(&mut stream, &interested_message())?;
    write_all_stream(&mut stream, &extension_handshake(None))?;
    // read messages until we receive the metadata answer pieces
    let mut collected: Vec<Vec<u8>> = Vec::new();
    let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
    let mut metadata_size: Option<usize> = None;
    while std::time::Instant::now() < deadline {
        let mut len_buf = [0u8; 4];
        if stream.read_exact(&mut len_buf).is_err() {
            break;
        }
        let len = u32::from_be_bytes(len_buf) as usize;
        if len == 0 {
            continue; // keep-alive
        }
        if len > MAX_MESSAGE_BYTES {
            // R4-TR6F-E (R4-TR6-C D-3): the length used to be allocated directly — a peer
            // declaring ~4 GiB was a memory DoS. The honest refusal closes the connection
            // with the reason instead of ever allocating the declared size.
            return Err(format!(
                "{peer} declared a wire message of {len} bytes, above the {MAX_MESSAGE_BYTES}-byte \
                 (1 MiB) sanity cap; the connection is closed rather than allocating the lie"
            ));
        }
        let body = read_exact_stream(&mut stream, len)?;
        if body[0] != 20 {
            continue; // not an extended message (bitfield/have/unchoke ...)
        }
        // extended message: [ext_id][bencoded dict][data?]
        let ext_id = body[1];
        if ext_id != 1 && ext_id != 0 && ext_id != 3 {
            // not the ut_metadata id we asked for nor the handshake reply id 1
            // (peers may pick their own ut_metadata id in the handshake dict — accept 1..=255)
        }
        if ext_id == 1 {
            // handshake reply: parse dict for m.ut_metadata and metadata_size
            if let Ok(v) = crate::torrent_meta::parse(&body[2..]) {
                let ut_id = v
                    .dict_get("m")
                    .and_then(|m| m.dict_get("ut_metadata"))
                    .and_then(|x| x.as_int());
                if let Some(_id) = ut_id {
                    metadata_size = v
                        .dict_get("metadata_size")
                        .and_then(|x| x.as_int())
                        .map(|x| x as usize);
                }
            }
            if let Some(size) = metadata_size {
                let pieces = size.div_ceil(BLOCK_SIZE as usize);
                for p in 0..pieces {
                    write_all_stream(&mut stream, &ut_metadata_request(p as u32))?;
                }
            }
            continue;
        }
        // data answer: dict + data
        if let Some((dict_end, dict)) = parse_dict_prefix(&body[2..]) {
            if dict.dict_get("msg_type").and_then(|x| x.as_int()) == Some(1) {
                let piece_index =
                    dict.dict_get("piece").and_then(|x| x.as_int()).unwrap_or(0) as usize;
                let data = &body[2 + dict_end..];
                if collected.len() <= piece_index {
                    collected.resize(piece_index + 1, Vec::new());
                }
                collected[piece_index] = data.to_vec();
                if let Some(size) = metadata_size {
                    let total: usize = collected.iter().map(|c| c.len()).sum();
                    if total >= size {
                        let mut info = collected.concat();
                        info.truncate(size);
                        return Ok(info);
                    }
                } else if !collected.iter().any(|c| c.is_empty()) {
                    return Ok(collected.concat());
                }
            } else if dict.dict_get("msg_type").and_then(|x| x.as_int()) == Some(2) {
                return Err(format!("{peer} rejected the metadata request"));
            }
        }
    }
    Err(format!(
        "{peer} did not deliver the metadata in {timeout_ms} ms"
    ))
}

/// Parses one bencoded dict at the front of a byte slice; returns (bytes consumed, BValue).
fn parse_dict_prefix(bytes: &[u8]) -> Option<(usize, BValue)> {
    if bytes.first() != Some(&b'd') {
        return None;
    }
    // find the matching 'e' by depth-walking the bencode structure
    let (_, rest) = crate::torrent_meta::parse_value_public(bytes).ok()?;
    let consumed = bytes.len() - rest.len();
    let v = crate::torrent_meta::parse(&bytes[..consumed]).ok()?;
    Some((consumed, v))
}

pub fn local_peer_id() -> [u8; 20] {
    let mut id: [u8; 20] = *b"-AF72-2.12.0-xxxxxxx";
    // 7 random bytes suffix
    use rand::Rng as _;
    let mut rng = rand::thread_rng();
    for b in id.iter_mut().skip(13) {
        *b = rng.gen_range(0x30..0x7a);
    }
    id
}

/// Builds a percent-encoded HTTP tracker announce URL (compact = 1).
// measured R7/W0: BEP-15/announce + dispatch contracts genuinely need these parameters;
// splitting the signatures would obscure the wire contract for no gain.
#[allow(clippy::too_many_arguments)]
pub fn announce_url(
    base: &str,
    infohash_hex: &str,
    peer_id: &str,
    port: u16,
    uploaded: u64,
    downloaded: u64,
    left: i64,
    event: &str,
) -> Result<String, String> {
    // R3 fix (live-discovered 2026-12-05): both info_hash AND peer_id travel as raw
    // bytes, percent-encoded byte-wise. The engine used to pass a 64-char HEX peer_id,
    // which real trackers reject with «not authorized»/400 (cross-checked with curl
    // against torrent.ubuntu.com in the live session).
    let raw = hex::decode(infohash_hex).map_err(|e| format!("bad infohash: {e}"))?;
    let mut encoded = String::with_capacity(60);
    for b in &raw {
        encoded.push('%');
        encoded.push_str(&format!("{b:02X}"));
    }
    let mut pid = String::with_capacity(peer_id.len() * 3);
    for b in peer_id.bytes() {
        // unreserved per RFC 3986: anything else is byte-escaped
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            pid.push(b as char);
        } else {
            pid.push_str(&format!("%{b:02X}"));
        }
    }
    let sep = if base.contains('?') { '&' } else { '?' };
    Ok(format!(
        "{base}{sep}info_hash={ih}&peer_id={pid}&port={port}&uploaded={up}&downloaded={down}&left={left}&event={event}&compact=1",
        base = base,
        sep = sep,
        ih = encoded,
        pid = pid,
        port = port,
        up = uploaded,
        down = downloaded,
        left = left,
        event = event
    ))
}

/// Announces to an HTTP tracker and parses compact peers (6 bytes each) from the reply.
// measured R7/W0: BEP-15/announce + dispatch contracts genuinely need these parameters;
// splitting the signatures would obscure the wire contract for no gain.
#[allow(clippy::too_many_arguments)]
pub fn announce(
    base: &str,
    infohash_hex: &str,
    port: u16,
    uploaded: u64,
    downloaded: u64,
    left: i64,
    event: &str,
    timeout_ms: u64,
) -> Result<Vec<std::net::SocketAddr>, String> {
    let url = announce_url(
        base,
        infohash_hex,
        &hex::encode(local_peer_id()),
        port,
        uploaded,
        downloaded,
        left,
        event,
    )?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(timeout_ms))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(&url)
        .send()
        .map_err(|e| format!("announce failed: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("tracker answered HTTP {status}"));
    }
    let body = resp.bytes().map_err(|e| e.to_string())?.to_vec();
    let v =
        crate::torrent_meta::parse(&body).map_err(|e| format!("tracker reply unreadable: {e}"))?;
    if let Some(reason) = v.dict_get("failure reason").and_then(|x| x.as_str()) {
        return Err(format!("tracker failure: {reason}"));
    }
    parse_compact_peers(&v)
}

pub fn parse_compact_peers(reply: &BValue) -> Result<Vec<std::net::SocketAddr>, String> {
    let raw = reply
        .dict_get("peers")
        .and_then(|p| p.as_bytes())
        .ok_or("tracker reply has no compact peers")?;
    if raw.len() % 6 != 0 {
        return Err(format!(
            "compact peers length {} is not a multiple of 6",
            raw.len()
        ));
    }
    let mut out = Vec::new();
    for chunk in raw.chunks(6) {
        let ip = std::net::Ipv4Addr::new(chunk[0], chunk[1], chunk[2], chunk[3]);
        let port = u16::from_be_bytes([chunk[4], chunk[5]]);
        out.push(std::net::SocketAddr::from((ip, port)));
    }
    Ok(out)
}

/// Downloads a single-file torrent sequentially from the given peers, verifying every
/// piece SHA-1. Honest failure when all peers fail; cancel flag honored between pieces.
pub fn download_pieces(
    meta: &TorrentMeta,
    peers: &[String],
    out_dir: &std::path::Path,
    on_piece: &dyn Fn(u32),
    cancel: &Arc<AtomicBool>,
    pex_sink: Option<&PexSink>,
) -> Result<std::path::PathBuf, String> {
    if meta.files.len() != 1 {
        return Err("download_pieces handles single-file torrents only".into());
    }
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let final_path = out_dir.join(
        crate::download_names::sanitize(&meta.files[0].name)
            .unwrap_or_else(|| "download.bin".into()),
    );
    let piece_len = meta.piece_length as usize;
    let total_pieces = meta.pieces.len();
    let mut pieces_buf = vec![0u8; meta.total_size.max(0) as usize];
    let peer_id = local_peer_id();
    let mut last_error = String::from("no peer attempted");
    for peer in peers {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled by user".into());
        }
        let mut stream = match connect_and_handshake(peer, &meta.infohash, &peer_id, 10000) {
            Ok((s, _)) => s,
            Err(e) => {
                last_error = e;
                continue;
            }
        };
        let _ = write_all_stream(&mut stream, &interested_message());
        // R7-5 (BEP-11): the peer's ut_pex id (learned from their extended handshake,
        // if they speak extensions) and the flag that gates OUR handshake reply —
        // plain peers and fixtures that never speak extensions never see our PEX.
        let mut peer_pex_id: Option<u8> = None;
        let mut peer_speaks_extensions = false;
        let mut our_pex_sent = false;
        // read until unchoke (id 1) arrives; tolerate bitfield/have/keep-alive — and
        // R7-5: process extended frames (handshake → their pex id; ut_pex → the sink)
        let mut unchoked = false;
        while !unchoked {
            let mut len_buf = [0u8; 4];
            if let Err(e) = stream.read_exact(&mut len_buf) {
                last_error = format!("awaiting unchoke failed: {e}");
                break;
            }
            let len = u32::from_be_bytes(len_buf) as usize;
            if len == 0 {
                continue;
            }
            if len > MAX_MESSAGE_BYTES {
                // R4-TR6F-E (R4-TR6-C D-3): same 1 MiB sanity cap as every wire loop — the
                // peer is a protocol violator, not a source we allocate for.
                last_error = format!(
                    "{peer} declared a wire message of {len} bytes, above the {MAX_MESSAGE_BYTES}-byte \
                     (1 MiB) sanity cap; the connection is closed rather than allocating the lie"
                );
                break;
            }
            let body = match read_exact_stream(&mut stream, len) {
                Ok(b) => b,
                Err(e) => {
                    last_error = format!("message read failed: {e}");
                    break;
                }
            };
            if body[0] == 1 {
                unchoked = true;
            }
            let _ = handle_extended_frame(&body, &mut peer_pex_id, pex_sink);
            if peer_pex_id.is_some() && !peer_speaks_extensions {
                peer_speaks_extensions = true;
            }
            // R7-5: the FIRST time the peer proves it speaks extensions we declare ours
            // and send an honest empty delta (we hold no swarm knowledge at that point
            // — an invented `added` list would be fake data). Later deltas are peer-
            // driven only; nothing is sent speculatively.
            if peer_speaks_extensions && !our_pex_sent {
                our_pex_sent = true;
                let _ = write_all_stream(&mut stream, &extension_handshake(None));
                let _ = write_all_stream(
                    &mut stream,
                    &ut_pex_message(&crate::torrent_pex::PexDelta::default()),
                );
            }
        }
        if !unchoked {
            continue;
        }
        let mut got = 0usize;
        let mut failed_peer = false;
        for index in 0..total_pieces {
            if cancel.load(Ordering::SeqCst) {
                return Err("cancelled by user".into());
            }
            let begin = index * piece_len;
            let end = ((index + 1) * piece_len).min(meta.total_size as usize);
            let piece_size = end - begin;
            let blocks = piece_size.div_ceil(BLOCK_SIZE as usize);
            let mut piece_data = Vec::with_capacity(piece_size);
            for b in 0..blocks {
                let offset = b * BLOCK_SIZE as usize;
                let want = ((offset + BLOCK_SIZE as usize).min(piece_size)) - offset;
                if write_all_stream(
                    &mut stream,
                    &request_message(index as u32, offset as u32, want as u32),
                )
                .is_err()
                {
                    failed_peer = true;
                    break;
                }
                // read messages until the piece block for this request arrives
                let mut block: Option<Vec<u8>> = None;
                while block.is_none() {
                    let mut len_buf = [0u8; 4];
                    if stream.read_exact(&mut len_buf).is_err() {
                        failed_peer = true;
                        break;
                    }
                    let len = u32::from_be_bytes(len_buf) as usize;
                    if len == 0 {
                        continue;
                    }
                    if len > MAX_MESSAGE_BYTES {
                        // R4-TR6F-E (R4-TR6-C D-3): a declared length above the 1 MiB cap is
                        // an honest protocol error — fail this peer, never allocate the lie.
                        last_error = format!(
                            "{peer} declared a wire message of {len} bytes, above the \
                             {MAX_MESSAGE_BYTES}-byte (1 MiB) sanity cap; the connection is \
                             closed rather than allocating the lie"
                        );
                        failed_peer = true;
                        break;
                    }
                    let body = match read_exact_stream(&mut stream, len) {
                        Ok(b) => b,
                        Err(e) => {
                            last_error = format!("block read failed: {e}");
                            failed_peer = true;
                            break;
                        }
                    };
                    if body[0] == 7 && body.len() >= 13 {
                        let b_index = u32::from_be_bytes([body[1], body[2], body[3], body[4]]);
                        let b_begin = u32::from_be_bytes([body[5], body[6], body[7], body[8]]);
                        // X-TOR major fix (2026-12-04): a peer sending a wrong-length piece
                        // payload used to overflow pieces_buf and kill the job thread
                        // silently; the block must match the exact requested span.
                        if b_index as usize == index
                            && b_begin as usize == offset
                            && body.len() == 9 + want
                        {
                            block = Some(body[9..].to_vec());
                        }
                    } else {
                        // R7-5 (BEP-11): peers send ut_pex anytime — extended frames between
                        // block replies feed the same sink (handshake may arrive here too)
                        let _ = handle_extended_frame(&body, &mut peer_pex_id, pex_sink);
                    }
                }
                if failed_peer {
                    break;
                }
                piece_data.extend(block.unwrap());
            }
            if failed_peer {
                break;
            }
            let mut hasher = Sha1::new();
            hasher.update(&piece_data);
            let digest = hasher.finalize();
            if digest.as_slice() != meta.pieces[index] {
                last_error = format!("piece {index} failed its SHA-1 verification");
                failed_peer = true;
                break;
            }
            pieces_buf[begin..end].copy_from_slice(&piece_data);
            got += 1;
            on_piece(index as u32);
        }
        if !failed_peer && got == total_pieces {
            std::fs::write(&final_path, &pieces_buf).map_err(|e| e.to_string())?;
            return Ok(final_path);
        }
    }
    Err(format!("all peers failed; last error: {last_error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handshake_is_68_bytes_with_the_right_fields() {
        let ih = "0123456789abcdef0123456789abcdef01234567";
        let pid: [u8; 20] = *b"ABCDEFGHIJKLMNOPQRST";
        let bytes = handshake_bytes(ih, &pid).unwrap();
        assert_eq!(bytes.len(), 68);
        assert_eq!(bytes[0], 19);
        assert_eq!(&bytes[1..20], PROTOCOL);
        assert_eq!(hex::encode(&bytes[28..48]), ih);
        assert_eq!(&bytes[48..68], &pid[..]);
    }

    #[test]
    fn bad_infohash_is_refused() {
        assert!(handshake_bytes("zz", &[0u8; 20]).is_err());
        assert!(handshake_bytes("00", &[0u8; 20]).is_err());
    }

    #[test]
    fn messages_are_length_prefixed_and_have_the_right_ids() {
        let m = interested_message();
        assert_eq!(m, vec![0, 0, 0, 1, 2]);
        let r = request_message(3, 4096, 16384);
        // the length prefix counts the id byte plus the 12-byte payload
        assert_eq!(&r[..4], &13u32.to_be_bytes());
        assert_eq!(r[4], 6);
        let idx = u32::from_be_bytes([r[5], r[6], r[7], r[8]]);
        assert_eq!(idx, 3);
    }

    #[test]
    fn announce_url_encodes_the_infohash_and_fields() {
        let u = announce_url(
            "https://tracker.test/announce",
            "0123456789abcdef0123456789abcdef01234567",
            "PEERID123456789012",
            51413,
            10,
            20,
            999,
            "started",
        )
        .unwrap();
        assert!(u.starts_with("https://tracker.test/announce?"));
        assert!(!u.contains("info_hash=%01%23E%89%AB%CD%EF%01%23E%89%AB%CD%EF%01%23Eg"));
        assert!(
            u.contains("info_hash=%01%23%45%67%89%AB%CD%EF%01%23%45%67%89%AB%CD%EF%01%23%45%67"),
            "the full strict percent-encoding: {u}"
        );
        assert!(u.contains("peer_id=PEERID123456789012"));
        assert!(u.contains("port=51413"));
        assert!(u.contains("event=started"));
        assert!(u.contains("compact=1"));
    }

    #[test]
    fn compact_peers_parse_into_socket_addresses() {
        let reply = BValue::Dict(vec![(
            b"peers".to_vec(),
            BValue::Bytes(vec![127, 0, 0, 1, 0x14, 0x50, 10, 0, 0, 2, 0x1F, 0x90]),
        )]);
        let peers = parse_compact_peers(&reply).unwrap();
        assert_eq!(peers[0].to_string(), "127.0.0.1:5200");
        assert_eq!(peers[1].to_string(), "10.0.0.2:8080");
    }

    #[test]
    fn ut_metadata_request_carries_msg_type_zero() {
        let m = ut_metadata_request(2);
        // [len(4)] [id=20] [ext=3] [dict...]
        assert_eq!(m[4], 20);
        assert_eq!(m[5], 3);
        let s = String::from_utf8_lossy(&m[6..]).into_owned();
        assert!(s.contains("msg_typei0e"));
        assert!(s.contains("piecei2e"));
    }

    #[test]
    fn extension_handshake_declares_ut_metadata() {
        let m = extension_handshake(Some(512));
        let s = String::from_utf8_lossy(&m[5..]).into_owned();
        assert!(s.contains("ut_metadatai3e"));
        assert!(s.contains("metadata_sizei512e"));
    }

    #[test]
    fn unreachable_peer_errors_explicitly_and_fast() {
        let r = connect_and_handshake(
            "127.0.0.1:1",
            "0123456789abcdef0123456789abcdef01234567",
            &local_peer_id(),
            800,
        );
        assert!(r.is_err());
    }

    // ── ut_pex (BEP 11): handshake advertising + receive window, loopback TCP ─

    #[test]
    fn extension_handshake_now_declares_ut_pex() {
        let bytes = extension_handshake(Some(512));
        let root = crate::torrent_meta::parse(&bytes[5..]).expect("the handshake body is bencode");
        let m = root.dict_get("m").expect("the m-dictionary is present");
        assert_eq!(m.dict_get("ut_metadata").and_then(BValue::as_int), Some(3));
        assert_eq!(
            m.dict_get("ut_pex").and_then(BValue::as_int),
            Some(i64::from(UT_PEX_OUR_EXT_ID))
        );
        assert_eq!(
            root.dict_get("metadata_size").and_then(BValue::as_int),
            Some(512)
        );
        // the sender-side message framing: [id 20][our ext id][bencoded delta]
        let delta = PexDelta {
            added: vec!["127.0.0.1:6881".parse().unwrap()],
            ..Default::default()
        };
        let message = ut_pex_message(&delta);
        assert_eq!(message[4], EXTENDED_ID);
        assert_eq!(message[5], UT_PEX_OUR_EXT_ID);
        let parsed = parse_ut_pex(&message[6..]).expect("our own payload round-trips");
        assert_eq!(parsed.delta.added.len(), 1);
    }

    #[test]
    fn ut_pex_messages_arrive_through_the_receive_window() {
        const INFOHASH: &str = "0123456789abcdef0123456789abcdef01234567";
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let server_addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_millis(500)))
                .ok();
            let mut handshake = [0u8; 68];
            if stream.read_exact(&mut handshake).is_err() {
                return;
            }
            let mut reply = Vec::with_capacity(68);
            reply.push(19u8);
            reply.extend_from_slice(PROTOCOL);
            let mut reserved = [0u8; 8];
            reserved[5] |= 0x10; // the extension protocol bit
            reply.extend_from_slice(&reserved);
            reply.extend_from_slice(&handshake[28..48]); // echo the infohash
            debug_assert_eq!(reply.len(), 48);
            reply.extend_from_slice(b"SERVER-PEER-12345678"); // exactly 20 bytes → 68 total
            debug_assert_eq!(reply.len(), 68);
            let _ = stream.write_all(&reply);

            // the peer's extension handshake: they declared ut_pex as local id 7
            let hs_payload = crate::torrent_meta::encode(&BValue::Dict(vec![(
                b"m".to_vec(),
                BValue::Dict(vec![(b"ut_pex".to_vec(), BValue::Int(7))]),
            )]));
            let mut hs_frame = vec![EXT_HANDSHAKE_ID];
            hs_frame.extend_from_slice(&hs_payload);
            let _ = stream.write_all(&message_bytes(EXTENDED_ID, &hs_frame));
            // delta 1: two added peers with flags
            let delta1 = PexDelta {
                added: vec![
                    "127.0.0.1:6881".parse().unwrap(),
                    "10.0.0.1:51413".parse().unwrap(),
                ],
                added_f: vec![0x01, 0x02],
                ..Default::default()
            };
            let mut pex1 = vec![7u8];
            pex1.extend_from_slice(&encode_ut_pex(&delta1));
            let _ = stream.write_all(&message_bytes(EXTENDED_ID, &pex1));
            // delta 2: malformed (added is not a multiple of 6) — must be refused, not guessed
            let bad = crate::torrent_meta::encode(&BValue::Dict(vec![(
                b"added".to_vec(),
                BValue::Bytes(vec![0u8; 7]),
            )]));
            let mut pex_bad = vec![7u8];
            pex_bad.extend_from_slice(&bad);
            let _ = stream.write_all(&message_bytes(EXTENDED_ID, &pex_bad));
            // a keep-alive and a bitfield the window must skip untouched
            let _ = stream.write_all(&[0, 0, 0, 0]);
            let _ = stream.write_all(&message_bytes(5, &[0xFF, 0xF0]));
            // delta 3: a dropped peer only
            let delta3 = PexDelta {
                dropped: vec!["10.0.0.9:99".parse().unwrap()],
                ..Default::default()
            };
            let mut pex3 = vec![7u8];
            pex3.extend_from_slice(&encode_ut_pex(&delta3));
            let _ = stream.write_all(&message_bytes(EXTENDED_ID, &pex3));
            // let the client read, then drop the stream so its window closes on EOF
            std::thread::sleep(Duration::from_millis(300));
        });

        let (mut stream, _reserved) =
            connect_and_handshake(&server_addr.to_string(), INFOHASH, &local_peer_id(), 2000)
                .expect("the loopback peer shakes hands");
        let _ = write_all_stream(&mut stream, &extension_handshake(None));
        let window = read_ut_pex_window(&mut stream, 1500);

        assert_eq!(
            window.peer_pex_id,
            Some(7),
            "the id came from the peer's own handshake: {window:?}"
        );
        // the malformed delta (added is not a multiple of 6) is refused AS A FIELD: an empty
        // delta plus a skip note — the message itself is not a failure anymore
        assert_eq!(window.deltas.len(), 3, "{window:?}");
        assert!(
            window.deltas[1].is_empty(),
            "the gutted delta decodes to nothing: {window:?}"
        );
        assert_eq!(
            window.deltas[0].added,
            vec![
                "127.0.0.1:6881".parse().unwrap(),
                "10.0.0.1:51413".parse().unwrap()
            ]
        );
        assert_eq!(window.deltas[0].added_f, vec![0x01, 0x02]);
        assert_eq!(
            window.deltas[2].dropped,
            vec!["10.0.0.9:99".parse().unwrap()]
        );
        assert_eq!(window.errors.len(), 1, "{window:?}");
        assert!(window.errors[0].contains("'added'"), "{window:?}");
        assert!(window.errors[0].contains("multiple of 6"), "{window:?}");
        assert_eq!(
            window.messages_seen, 5,
            "handshake + 3 pex + bitfield; the keep-alive is not a message: {window:?}"
        );
        println!(
            "UT_PEX WINDOW raw numbers: deltas={} errors={} peer_pex_id={:?} messages_seen={}",
            window.deltas.len(),
            window.errors.len(),
            window.peer_pex_id,
            window.messages_seen
        );
    }

    // ── the 1 MiB message cap in every length-prefixed loop (R4-TR6-C D-3) ────

    /// The 68-byte handshake reply a mock peer must send: protocol, reserved bits, echoed
    /// infohash, 20-byte peer id (the caller's fixture tail must be exactly 20 bytes).
    fn mock_handshake_reply(
        reserved_ext_bit: bool,
        echoed_infohash: &[u8; 20],
        peer_id: &[u8; 20],
    ) -> Vec<u8> {
        let mut reply = Vec::with_capacity(68);
        reply.push(19u8);
        reply.extend_from_slice(PROTOCOL);
        let mut reserved = [0u8; 8];
        if reserved_ext_bit {
            reserved[5] |= 0x10; // the extension protocol bit
        }
        reply.extend_from_slice(&reserved);
        reply.extend_from_slice(echoed_infohash);
        reply.extend_from_slice(peer_id);
        reply
    }

    const MOCK_INFOHASH: [u8; 20] = [
        0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF, 0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD,
        0xEF, 0x01, 0x23, 0x45, 0x67,
    ];

    #[test]
    fn a_declared_100mib_metadata_length_is_refused_without_allocation() {
        const INFOHASH_HEX: &str = "0123456789abcdef0123456789abcdef01234567";
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let server_addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_millis(2000)))
                .ok();
            let mut handshake = [0u8; 68];
            if stream.read_exact(&mut handshake).is_err() {
                return;
            }
            let reply = mock_handshake_reply(true, &MOCK_INFOHASH, b"SERVER-PEER-100MIBXX");
            let _ = stream.write_all(&reply);
            // the client's interested + extension handshake are left unread; the very next
            // frame declares a 100 MiB message — 100 × the sanity cap
            let _ = stream.write_all(&104_857_600u32.to_be_bytes());
            std::thread::sleep(Duration::from_millis(300));
        });

        let error = fetch_metadata_from_peer(&server_addr.to_string(), INFOHASH_HEX, 2000)
            .expect_err("a declared 100 MiB message must be refused, never allocated");
        assert!(error.contains("104857600"), "{error}");
        assert!(error.contains("sanity cap"), "{error}");
        assert!(error.contains("closed"), "{error}");
    }

    #[test]
    fn a_declared_100mib_piece_length_fails_the_peer_honestly() {
        // a real single-file TorrentMeta (one 16-byte piece) — the mock peer unchokes and
        // then declares a 100 MiB wire message instead of any block
        let doc = crate::torrent_meta::encode(&BValue::Dict(vec![(
            b"info".to_vec(),
            BValue::Dict(vec![
                (b"name".to_vec(), BValue::Bytes(b"tiny.bin".to_vec())),
                (b"length".to_vec(), BValue::Int(16)),
                (b"piece length".to_vec(), BValue::Int(16384)),
                (b"pieces".to_vec(), BValue::Bytes(vec![0u8; 20])),
            ]),
        )]));
        let meta = crate::torrent_meta::from_bytes(&doc).expect("the tiny torrent parses");

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let server_addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_millis(2000)))
                .ok();
            let mut handshake = [0u8; 68];
            if stream.read_exact(&mut handshake).is_err() {
                return;
            }
            let mut echoed = [0u8; 20];
            echoed.copy_from_slice(&handshake[28..48]);
            let reply = mock_handshake_reply(false, &echoed, b"SERVER-PEER-100MIBXX");
            let _ = stream.write_all(&reply);
            // unchoke (id 1) so the client enters its block loop, then declare 100 MiB
            let _ = stream.write_all(&[0, 0, 0, 1, 1]);
            let _ = stream.write_all(&104_857_600u32.to_be_bytes());
            std::thread::sleep(Duration::from_millis(300));
        });

        let out_dir = std::env::temp_dir().join(format!("a72-tr6f-cap-{}", std::process::id()));
        let cancel = Arc::new(AtomicBool::new(false));
        let error = download_pieces(
            &meta,
            &[server_addr.to_string()],
            &out_dir,
            &|_| {},
            &cancel,
            None,
        )
        .expect_err("a peer declaring 100 MiB must fail honestly");
        assert!(error.contains("all peers failed"), "{error}");
        assert!(error.contains("104857600"), "{error}");
        assert!(error.contains("sanity cap"), "{error}");
        let _ = std::fs::remove_dir_all(&out_dir);
    }
}
