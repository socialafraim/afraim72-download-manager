//! Ported from TorrentWire.cs — the BitTorrent wire protocol for our first-party engine
//! (decision D6/D13): handshake, length-prefixed messages, 16KiB piece requests with
//! per-piece SHA-1 verification, ut_metadata for magnets, and HTTP tracker announce.

use crate::torrent_meta::{BValue, TorrentMeta};
use crate::torrent_pex::{
    encode_ut_pex, parse_extended_handshake, parse_ut_pex, ut_pex_id_in_handshake, PexDelta,
};
use sha1::{Digest as _, Sha1};
use std::io::{Read, Write};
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

/// The extension id WE declare for ut_metadata in our handshake (BEP 9/BEP 10). Our requests
/// carry the id the peer declared; a peer's answers to us arrive under this one.
pub const OUR_UT_METADATA_ID: u8 = 3;

/// Cap on a peer's declared `metadata_size` (BEP 9): the info dictionary of a real torrent is
/// far below this, and a peer that declares more is refused before we request those bytes.
pub const MAX_METADATA_BYTES: usize = 8 * 1024 * 1024;

/// The wire message id all extended messages travel under (BEP 9/10).
pub const EXTENDED_ID: u8 = 20;
/// The extended-message id of the handshake itself.
/// BEP 10: the extended handshake is extension id 0, and its frame is `[20][0][dict]`.
/// The tree used 1 and sent `[20][dict]` with no id byte, which a standards-only peer reads
/// as an id of `'{'` and discards — the handshake never landed.
pub const EXT_HANDSHAKE_ID: u8 = 0;
/// The local id **we** declare for ut_pex in our handshake (BEP 11): our outgoing ut_pex
/// messages carry it. The peer's outgoing ut_pex carries the id *their* handshake declared —
/// the receive window reads that id from their handshake reply.
pub const UT_PEX_OUR_EXT_ID: u8 = 2;

/// Builds the 68-byte handshake: 19 + protocol + 8 reserved + infohash + peer id.
pub fn handshake_bytes(infohash_hex: &str, peer_id: &[u8; 20]) -> Result<Vec<u8>, String> {
    let infohash = hex::decode(infohash_hex).map_err(|e| format!("bad infohash: {e}"))?;
    if infohash.len() != 20 {
        return Err(format!("infohash must be 20 bytes, got {}", infohash.len()));
    }
    let mut out = Vec::with_capacity(68);
    out.push(19u8);
    out.extend_from_slice(PROTOCOL);
    let mut reserved = [0u8; 8];
    // BEP 10: reserved[5] bit 0x10 says this peer speaks the extension protocol. We do —
    // every extended message in this file relies on it — but the handshake advertised
    // nothing, and a strict client (libtorrent 2.1.3) hangs up on a peer that then sends
    // extended frames without having claimed them.
    reserved[5] |= 0x10;
    out.extend_from_slice(&reserved);
    out.extend_from_slice(&infohash);
    out.extend_from_slice(peer_id);
    if std::env::var_os("AFRAIM72_TORRENT_WIRE_DUMP").is_some() {
        eprintln!("[wire-out] handshake {}", hex::encode(&out));
    }
    Ok(out)
}

/// One length-prefixed wire message.
pub fn message_bytes(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + 1 + payload.len());
    out.extend_from_slice(&((1 + payload.len()) as u32).to_be_bytes());
    out.push(kind);
    out.extend_from_slice(payload);
    // AFRAIM72_TORRENT_WIRE_DUMP=1: every message this crate builds, as bytes. The parsed
    // view hid a frame a foreign client read; the bytes cannot.
    if std::env::var_os("AFRAIM72_TORRENT_WIRE_DUMP").is_some() {
        let head = &payload[..payload.len().min(48)];
        eprintln!(
            "[wire-out] kind={kind} len={} head={}",
            payload.len(),
            hex::encode(head)
        );
    }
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
    let mut payload = vec![EXT_HANDSHAKE_ID];
    payload.extend_from_slice(&body);
    message_bytes(EXTENDED_ID, &payload)
}

/// The extension ids a PEER declared in their handshake — the only ids we may send under.
/// BEP 9 and BEP 11 are explicit: an extended message carries the id the receiving side
/// announced for that protocol, never the id we happen to use for our own receive path.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PeerExtensions {
    pub ut_metadata: Option<u8>,
    pub ut_pex: Option<u8>,
}

impl PeerExtensions {
    /// Reads `m.ut_metadata` and `m.ut_pex` out of the peer's extended handshake dict.
    pub fn from_handshake(dict: &crate::torrent_meta::BValue) -> PeerExtensions {
        let m = dict.dict_get("m");
        let id = |name: &str| {
            m.and_then(|m| m.dict_get(name))
                .and_then(|v| v.as_int())
                .filter(|n| *n > 0 && *n < 256)
                .map(|n| n as u8)
        };
        PeerExtensions {
            ut_metadata: id("ut_metadata"),
            ut_pex: id("ut_pex"),
        }
    }

    /// The id to send `protocol` under, or `None` when the peer never declared it.
    pub fn send_id(&self, protocol: &str) -> Option<u8> {
        match protocol {
            "ut_metadata" => self.ut_metadata,
            "ut_pex" => self.ut_pex,
            _ => None,
        }
    }
}

/// An extended message for a protocol the peer declared. `None` when they did not: we never
/// send under our own id and never fall back to one. This is the single gate every extended
/// send goes through, so a new protocol cannot quietly ship with the old bug.
pub fn extended_message_for(peer: &PeerExtensions, protocol: &str, body: &[u8]) -> Option<Vec<u8>> {
    let id = peer.send_id(protocol)?;
    let mut payload = vec![id];
    payload.extend_from_slice(body);
    Some(message_bytes(EXTENDED_ID, &payload))
}

/// A ut_pex message under the id the PEER declared. `None` when they did not declare ut_pex.
pub fn ut_pex_message_for(peer: &PeerExtensions, delta: &PexDelta) -> Option<Vec<u8>> {
    extended_message_for(peer, "ut_pex", &encode_ut_pex(delta))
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
    ut_metadata_request_with(OUR_UT_METADATA_ID, piece)
}

/// The same request under an explicit extension id: BEP 9 says a request carries the id the
/// PEER declared for ut_metadata in its handshake, not the id we happen to use.
pub fn ut_metadata_request_with(ext_id: u8, piece: u32) -> Vec<u8> {
    let body = crate::torrent_meta::encode(&BValue::Dict(vec![
        (b"msg_type".to_vec(), BValue::Int(0)),
        (b"piece".to_vec(), BValue::Int(piece as i64)),
    ]));
    let mut payload = vec![ext_id];
    payload.extend_from_slice(&body);
    message_bytes(EXTENDED_ID, &payload)
}

pub fn read_exact_stream<S: Read>(stream: &mut S, n: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; n];
    stream
        .read_exact(&mut buf)
        .map_err(|e| format!("read failed: {e}"))?;
    Ok(buf)
}

pub fn write_all_stream<S: Write>(stream: &mut S, bytes: &[u8]) -> Result<(), String> {
    stream
        .write_all(bytes)
        .map_err(|e| format!("write failed: {e}"))
}

/// What a peer session may negotiate in transport encryption (MSE/PE, `torrent_mse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerCrypto {
    /// Plaintext only — the historical behaviour, and what the mock-peer fixtures speak.
    Off,
    /// Try MSE first, then reconnect in the clear when the peer does not answer the
    /// handshake (a plaintext-only peer). Costs one extra connection to such a peer.
    PreferEncrypted,
    /// MSE only: a peer that will not encrypt is refused with the reason.
    RequireEncrypted,
}

impl PeerCrypto {
    /// The value `AFRAIM72_TORRENT_ENCRYPTION` takes: `off`, `prefer`, `require`.
    pub fn parse(raw: &str) -> Result<PeerCrypto, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" | "none" | "plaintext" | "0" | "" => Ok(PeerCrypto::Off),
            "prefer" | "preferred" | "auto" | "1" => Ok(PeerCrypto::PreferEncrypted),
            "require" | "required" | "encrypted" | "on" | "2" => Ok(PeerCrypto::RequireEncrypted),
            other => Err(format!(
                "unknown encryption mode {other:?}; expected off, prefer or require"
            )),
        }
    }

    /// The policy named by `AFRAIM72_TORRENT_ENCRYPTION`, or [`PeerCrypto::Off`] when unset.
    pub fn from_env() -> PeerCrypto {
        match std::env::var("AFRAIM72_TORRENT_ENCRYPTION") {
            Ok(raw) => PeerCrypto::parse(&raw).unwrap_or(PeerCrypto::Off),
            Err(_) => PeerCrypto::Off,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            PeerCrypto::Off => "off",
            PeerCrypto::PreferEncrypted => "prefer",
            PeerCrypto::RequireEncrypted => "require",
        }
    }
}

/// A peer session: the plain socket, or the MSE stream wrapped around one. Every wire loop in
/// this module reads and writes through this type, so an encrypted session and a plaintext one
/// take the same code path.
pub enum PeerStream {
    Plain(TcpStream),
    Encrypted(Box<crate::torrent_mse::MseStream<TcpStream>>),
    /// BEP 29 transport: the same BitTorrent wire over uTP instead of TCP.
    Utp(Box<crate::torrent_utp::UtpConnection>),
}

impl PeerStream {
    pub fn is_encrypted(&self) -> bool {
        matches!(self, PeerStream::Encrypted(_))
    }

    /// `true` when this session runs over uTP rather than TCP.
    pub fn is_utp(&self) -> bool {
        matches!(self, PeerStream::Utp(_))
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> std::io::Result<()> {
        match self {
            PeerStream::Plain(stream) => stream.set_read_timeout(timeout),
            PeerStream::Encrypted(mse) => mse.get_ref().set_read_timeout(timeout),
            // the uTP session stores the timeout its Read waits with
            PeerStream::Utp(_) => Ok(()),
        }
    }

    pub fn set_write_timeout(&self, timeout: Option<Duration>) -> std::io::Result<()> {
        match self {
            PeerStream::Plain(stream) => stream.set_write_timeout(timeout),
            PeerStream::Encrypted(mse) => mse.get_ref().set_write_timeout(timeout),
            PeerStream::Utp(_) => Ok(()),
        }
    }

    /// Sets the timeout a uTP session's reads and writes wait with (a no-op for TCP, whose
    /// timeouts are socket options set through `set_read_timeout`).
    pub fn set_utp_timeout_ms(&mut self, timeout_ms: u64) {
        if let PeerStream::Utp(session) = self {
            session.set_io_timeout_ms(timeout_ms);
        }
    }
}

impl Read for PeerStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            PeerStream::Plain(stream) => stream.read(buf),
            PeerStream::Encrypted(mse) => mse.read(buf),
            PeerStream::Utp(session) => session.read(buf),
        }
    }
}

impl Write for PeerStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            PeerStream::Plain(stream) => stream.write(buf),
            PeerStream::Encrypted(mse) => mse.write(buf),
            PeerStream::Utp(session) => session.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            PeerStream::Plain(stream) => stream.flush(),
            PeerStream::Encrypted(mse) => mse.flush(),
            PeerStream::Utp(session) => session.flush(),
        }
    }
}

/// One peer the swarm told us about, with the one capability BEP 11 carries per peer: the
/// `added.f` bit 0x01 that says it accepts uTP. Trackers and the DHT report a bare address, so
/// those arrive as [`PeerHint::tcp`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerHint {
    pub addr: String,
    /// `added.f` bit 0x01 — the peer advertises uTP (BEP 29).
    pub supports_utp: bool,
}

impl PeerHint {
    /// A peer we know only by address (tracker, DHT, or a test fixture).
    pub fn tcp(addr: impl Into<String>) -> PeerHint {
        PeerHint {
            addr: addr.into(),
            supports_utp: false,
        }
    }

    /// A peer that advertised uTP in its PEX entry.
    pub fn with_utp(addr: impl Into<String>) -> PeerHint {
        PeerHint {
            addr: addr.into(),
            supports_utp: true,
        }
    }
}

/// Where PEX-discovered peers land: the manager's per-job pool. The worker merges this pool
/// into its next announce round's peer list (deduped, capped) and keeps each peer's uTP flag,
/// so the session can pick a transport.
pub type PexSink = std::sync::Arc<std::sync::Mutex<Vec<PeerHint>>>;

/// The per-job cap on PEX-discovered peers — a bounded pool, not an unbounded collector (the
/// same anti-flood discipline as the PEX receive window's own cap).
pub const PEX_POOL_CAP: usize = 100;

/// Handles one extended (id 20) frame: the peer's handshake names the id it sends ut_pex
/// under, and each ut_pex `added.f` byte says whether that peer accepts uTP (BEP 11 bit 0x01).
/// Returns the peers the frame named, and with a sink also merges them into the job's pool.
/// A frame that does not decode is an honest skip, never a guessed parse.
pub fn handle_extended_frame(
    body: &[u8],
    peer_pex_id: &mut Option<u8>,
    sink: Option<&PexSink>,
) -> Vec<PeerHint> {
    let mut discovered: Vec<PeerHint> = Vec::new();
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
            let delta = &parsed.delta;
            for (index, addr) in delta.added.iter().enumerate() {
                // added.f carries one flag byte per added peer, in the same order (BEP 11)
                let utp = delta
                    .added_f
                    .get(index)
                    .map(|flags| flags & crate::torrent_pex::PEX_FLAG_UTP != 0)
                    .unwrap_or(false);
                discovered.push(PeerHint {
                    addr: addr.to_string(),
                    supports_utp: utp,
                });
            }
            for (index, addr) in delta.added6.iter().enumerate() {
                let utp = delta
                    .added6_f
                    .get(index)
                    .map(|flags| flags & crate::torrent_pex::PEX_FLAG_UTP != 0)
                    .unwrap_or(false);
                discovered.push(PeerHint {
                    addr: addr.to_string(),
                    supports_utp: utp,
                });
            }
            if let Some(pool) = sink {
                let mut g = pool.lock().unwrap_or_else(|p| p.into_inner());
                for hint in &discovered {
                    match g.iter().position(|known| known.addr == hint.addr) {
                        // a later delta may be the first to say the peer speaks uTP
                        Some(index) => g[index].supports_utp |= hint.supports_utp,
                        None if g.len() < PEX_POOL_CAP => g.push(hint.clone()),
                        None => {}
                    }
                }
            }
        }
        // a refused payload is an honest skip — the loop keeps reading
    }
    discovered
}

/// Which transport a session may open (BEP 29 peers accept uTP; the rest need TCP).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerTransport {
    /// TCP only — what every tracker/DHT peer and every fixture speaks.
    Tcp,
    /// uTP first when the peer advertised it, TCP when the uTP attempt fails.
    PreferUtp,
}

/// The session's transport policy from `AFRAIM72_TORRENT_UTP`: `off` (or `0`) forces TCP for
/// every peer; anything else, including unset, lets a peer whose PEX entry advertised uTP be
/// tried over uTP first. The flag is the peer's, not ours — a peer that did not advertise uTP
/// is never opened over it, whatever this returns.
pub fn utp_transport_policy() -> PeerTransport {
    match std::env::var("AFRAIM72_TORRENT_UTP") {
        Ok(raw) => {
            let v = raw.trim().to_ascii_lowercase();
            if v == "off" || v == "0" || v == "none" {
                PeerTransport::Tcp
            } else {
                PeerTransport::PreferUtp
            }
        }
        Err(_) => PeerTransport::PreferUtp,
    }
}

/// Opens a session under an explicit transport policy: a peer that advertised uTP is tried over
/// uTP first, and falls back to TCP when the uTP attempt fails (a peer behind a NAT that maps
/// UDP but does not answer, or one that advertised the flag and lost the socket). The returned
/// stream reports which transport it actually used through [`PeerStream::is_utp`].
pub fn connect_peer(
    peer: &str,
    infohash_hex: &str,
    peer_id: &[u8; 20],
    timeout_ms: u64,
    crypto: PeerCrypto,
    transport: PeerTransport,
) -> Result<(PeerStream, [u8; 8]), String> {
    if transport == PeerTransport::PreferUtp {
        if let Ok(addr) = peer.parse::<std::net::SocketAddr>() {
            if std::env::var_os("AFRAIM72_TORRENT_DIAL_LOG").is_some() {
                eprintln!(
                    "[dial] utp peer={peer} thread={:?}",
                    std::thread::current().name()
                );
            }
            match crate::torrent_utp::connect(addr, timeout_ms) {
                Ok(mut session) => {
                    session.set_io_timeout_ms(timeout_ms);
                    match exchange_handshake(&mut session, peer, infohash_hex, peer_id) {
                        Ok(reserved) => return Ok((PeerStream::Utp(Box::new(session)), reserved)),
                        Err(error) => {
                            // the uTP session opened but the peer is not a BitTorrent peer on it
                            return Err(format!("{peer} over uTP: {error}"));
                        }
                    }
                }
                Err(utp_error) => {
                    // fall through to TCP: the flag says the peer CAN speak uTP, not that it
                    // must. The reason is logged, because a silent fallback hides a broken
                    // uTP path behind a working TCP one.
                    if std::env::var_os("AFRAIM72_TORRENT_DIAL_LOG").is_some() {
                        eprintln!("[dial] utp {peer} failed: {utp_error}; falling back to tcp");
                    }
                }
            }
        }
    }
    connect_and_handshake_with(peer, infohash_hex, peer_id, timeout_ms, crypto)
}

/// The 68-byte handshake exchange over an established transport, encrypted or not.
fn exchange_handshake<S: Read + Write>(
    stream: &mut S,
    peer: &str,
    infohash_hex: &str,
    peer_id: &[u8; 20],
) -> Result<[u8; 8], String> {
    write_all_stream(stream, &handshake_bytes(infohash_hex, peer_id)?)?;
    let reply = read_exact_stream(stream, 68)?;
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
    Ok(reserved)
}

fn open_tcp(peer: &str, timeout_ms: u64) -> Result<TcpStream, String> {
    let stream = TcpStream::connect(peer).map_err(|e| format!("connect to {peer} failed: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_millis(timeout_ms)))
        .ok();
    stream
        .set_write_timeout(Some(Duration::from_millis(timeout_ms)))
        .ok();
    Ok(stream)
}

/// Connects under an explicit encryption policy: the MSE handshake and the BitTorrent
/// handshake that follows it, or plaintext for [`PeerCrypto::Off`].
pub fn connect_and_handshake_with(
    peer: &str,
    infohash_hex: &str,
    peer_id: &[u8; 20],
    timeout_ms: u64,
    crypto: PeerCrypto,
) -> Result<(PeerStream, [u8; 8]), String> {
    // AFRAIM72_TORRENT_DIAL_LOG=1: one line per dial, with the peer key and the thread that
    // dialled. Two lines for one peer in one run is the double-dial bug, and the thread name
    // says which path made the second one.
    if std::env::var_os("AFRAIM72_TORRENT_DIAL_LOG").is_some() {
        eprintln!(
            "[dial] tcp peer={peer} thread={:?}",
            std::thread::current().name()
        );
    }
    let infohash_bytes = hex::decode(infohash_hex).map_err(|e| format!("bad infohash: {e}"))?;
    if infohash_bytes.len() != 20 {
        return Err(format!(
            "infohash must be 20 bytes, got {}",
            infohash_bytes.len()
        ));
    }
    let mut infohash = [0u8; 20];
    infohash.copy_from_slice(&infohash_bytes);
    if crypto != PeerCrypto::Off {
        let stream = open_tcp(peer, timeout_ms)?;
        match crate::torrent_mse::initiate(
            stream,
            &infohash,
            crate::torrent_mse::CRYPTO_PROVIDE_ALL,
        ) {
            Ok(mut mse) => {
                let reserved = exchange_handshake(&mut mse, peer, infohash_hex, peer_id)?;
                return Ok((PeerStream::Encrypted(Box::new(mse)), reserved));
            }
            Err(error) => {
                if crypto == PeerCrypto::RequireEncrypted {
                    return Err(format!("{peer} refused the MSE handshake: {error}"));
                }
                // PreferEncrypted: the peer does not speak MSE, so a fresh plaintext
                // connection is the only honest fallback (this attempt consumed the socket)
            }
        }
    }
    let mut stream = open_tcp(peer, timeout_ms)?;
    let reserved = exchange_handshake(&mut stream, peer, infohash_hex, peer_id)?;
    Ok((PeerStream::Plain(stream), reserved))
}

/// Connects to a peer and performs the handshake in the clear; returns the peer's reserved
/// bits + the stream. The infohash echo check is done here (mismatch = error).
pub fn connect_and_handshake(
    peer: &str,
    infohash_hex: &str,
    peer_id: &[u8; 20],
    timeout_ms: u64,
) -> Result<(TcpStream, [u8; 8]), String> {
    match connect_and_handshake_with(peer, infohash_hex, peer_id, timeout_ms, PeerCrypto::Off)? {
        (PeerStream::Plain(stream), reserved) => Ok((stream, reserved)),
        // PeerCrypto::Off never wraps the socket, so this arm is unreachable by construction
        (PeerStream::Encrypted(_), _) => Err(format!(
            "{peer} was opened encrypted under the plaintext policy"
        )),
        (PeerStream::Utp(_), _) => Err(format!(
            "{peer} was opened over uTP under the TCP-only policy"
        )),
    }
}

/// Fetches the info-dict bytes from one peer via the extension handshake + ut_metadata
/// pieces (BEP 9). Works for magnets where we know only the infohash.
pub fn fetch_metadata_from_peer(
    peer: &str,
    infohash: &str,
    timeout_ms: u64,
) -> Result<Vec<u8>, String> {
    fetch_metadata_from_peer_with_crypto(peer, infohash, timeout_ms, PeerCrypto::Off)
}

/// `fetch_metadata_from_peer` under an explicit MSE/PE policy: the BEP 9 exchange runs over an
/// encrypted stream when the policy negotiates one, and over the plaintext socket otherwise. A
/// peer that will not encrypt under [`PeerCrypto::RequireEncrypted`] is an error, never a
/// silent downgrade to plaintext.
pub fn fetch_metadata_from_peer_with_crypto(
    peer: &str,
    infohash: &str,
    timeout_ms: u64,
    crypto: PeerCrypto,
) -> Result<Vec<u8>, String> {
    let peer_id = local_peer_id();
    let (mut stream, reserved) =
        connect_and_handshake_with(peer, infohash, &peer_id, timeout_ms, crypto)?;
    let ext_enabled = reserved[5] & 0x10 != 0;
    if !ext_enabled {
        return Err(format!("{peer} does not advertise the extension protocol"));
    }
    fetch_metadata_over(&mut stream, peer, timeout_ms)
}

/// The BEP 9 exchange itself, over any established stream: plaintext, or the MSE stream
/// wrapped around one.
fn fetch_metadata_over<S: Read + Write>(
    mut stream: &mut S,
    peer: &str,
    timeout_ms: u64,
) -> Result<Vec<u8>, String> {
    write_all_stream(stream, &interested_message())?;
    write_all_stream(&mut stream, &extension_handshake(None))?;
    // read messages until we receive the metadata answer pieces
    let mut collected: Vec<Vec<u8>> = Vec::new();
    let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
    let mut metadata_size: Option<usize> = None;
    let mut peer_ut_metadata_id: Option<u8> = None;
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
        // a one-byte message is legal on the wire (just an id) but carries no extension id
        if body.len() < 2 || body[0] != 20 {
            continue; // not an extended message (bitfield/have/unchoke ...)
        }
        // extended message: [ext_id][bencoded dict][data?]
        let ext_id = body[1];
        if ext_id == EXT_HANDSHAKE_ID {
            // handshake reply: parse dict for m.ut_metadata and metadata_size
            if let Ok(v) = crate::torrent_meta::parse(&body[2..]) {
                let ut_id = v
                    .dict_get("m")
                    .and_then(|m| m.dict_get("ut_metadata"))
                    .and_then(|x| x.as_int());
                if let Some(id) = ut_id {
                    // the peer's own ut_metadata id: their data answers carry it, ours is 3
                    peer_ut_metadata_id = Some(id as u8);
                }
                if let Some(size) = v.dict_get("metadata_size").and_then(|x| x.as_int()) {
                    if size <= 0 || size as usize > MAX_METADATA_BYTES {
                        return Err(format!(
                            "{peer} declared a metadata size of {size} bytes, outside the \
                             1..={MAX_METADATA_BYTES}-byte range an info dictionary can have; \
                             the fetch is refused rather than requesting that many bytes"
                        ));
                    }
                    metadata_size = Some(size as usize);
                }
            }
            if let Some(size) = metadata_size {
                // BEP 9: a request carries the id the PEER declared for ut_metadata in its
                // handshake; its answers come back under the id WE declared.
                let request_id = peer_ut_metadata_id.unwrap_or(OUR_UT_METADATA_ID);
                let pieces = size.div_ceil(BLOCK_SIZE as usize);
                for p in 0..pieces {
                    write_all_stream(&mut stream, &ut_metadata_request_with(request_id, p as u32))?;
                }
            }
            continue;
        }
        // any other extended id that carries a ut_metadata dict is an answer: peers that
        // mirror our request id instead of using ours are tolerated, a refusal (msg_type 2)
        // is still an honest error below.
        // data answer: dict + data
        if let Some((dict_end, dict)) = parse_dict_prefix(&body[2..]) {
            if dict.dict_get("msg_type").and_then(|x| x.as_int()) == Some(1) {
                let piece_index = dict.dict_get("piece").and_then(|x| x.as_int()).unwrap_or(0);
                // the peer picks this number: never resize to it before checking it against
                // the metadata size that same peer declared
                let max_pieces = metadata_size
                    .map(|size| size.div_ceil(BLOCK_SIZE as usize).max(1))
                    .unwrap_or_else(|| MAX_METADATA_BYTES.div_ceil(BLOCK_SIZE as usize));
                if piece_index < 0 || piece_index as usize >= max_pieces {
                    return Err(format!(
                        "{peer} sent metadata piece {piece_index}, outside the {max_pieces} \
                         piece(s) its declared metadata has; the fetch is refused rather than \
                         allocating for it"
                    ));
                }
                let piece_index = piece_index as usize;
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

/// The IPv6 address a tracker should be told about, if this host has a usable one.
///
/// Loopback and link-local addresses are refused on purpose: `::1` says nothing to a remote
/// tracker, and a link-local address is only meaningful on one link. A host with no global
/// IPv6 address sends no `ipv6` parameter at all, which is the honest answer.
pub fn local_ipv6_address() -> Option<std::net::Ipv6Addr> {
    #[cfg(unix)]
    {
        // SAFETY: getifaddrs allocates a list this function walks read-only and frees with
        // freeifaddrs; every pointer is checked for null before it is dereferenced.
        unsafe {
            let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
            if libc::getifaddrs(&mut head) != 0 {
                return None;
            }
            let mut found = None;
            let mut cur = head;
            while !cur.is_null() {
                let entry = &*cur;
                if !entry.ifa_addr.is_null() {
                    let family = (*entry.ifa_addr).sa_family as libc::c_int;
                    if family == libc::AF_INET6 {
                        let v6 = &*(entry.ifa_addr as *const libc::sockaddr_in6);
                        let addr = std::net::Ipv6Addr::from(v6.sin6_addr.s6_addr);
                        let usable = !addr.is_loopback()
                            && !addr.is_unspecified()
                            && (addr.segments()[0] & 0xffc0) != 0xfe80;
                        if usable {
                            found = Some(addr);
                            break;
                        }
                    }
                }
                cur = entry.ifa_next;
            }
            libc::freeifaddrs(head);
            found
        }
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// Builds a percent-encoded HTTP tracker announce URL (compact = 1).
// reason: arguments mirror the wire fields one for one; a struct would hide the mapping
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
    ipv6: Option<std::net::Ipv6Addr>,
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
    // BEP 7: the tracker can be told our IPv6 address as 16 raw bytes. It goes out only when
    // we really have one; an empty or loopback value would tell the tracker something false
    // about where we are reachable.
    let ipv6_param = match ipv6 {
        Some(addr) => {
            let mut out = String::with_capacity(48);
            for b in addr.octets() {
                out.push('%');
                out.push_str(&format!("{b:02X}"));
            }
            format!("&ipv6={out}")
        }
        None => String::new(),
    };
    Ok(format!(
        "{base}{sep}info_hash={ih}&peer_id={pid}&port={port}&uploaded={up}&downloaded={down}&left={left}&event={event}&compact=1{ipv6_param}",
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
// reason: arguments mirror the peer-wire handshake/message layout; a struct would hide the wire mapping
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
        local_ipv6_address(),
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

/// The compact peer list of an HTTP announce reply: `peers` is 6 bytes per peer (IPv4
/// address + port) and `peers6` is 18 (BEP 7: 16-byte IPv6 address + port). A reply may
/// carry either, both, or - when the swarm really is empty - neither, which is an empty
/// list and not an error; only a malformed length is refused.
/// BEP 48: the scrape endpoint derived from an announce URL.
///
/// The convention is the last path segment `announce` replaced by `scrape`, with the query
/// string carried over. A URL whose last segment is anything else has no derivable scrape
/// endpoint, so this refuses instead of guessing a path the tracker never published.
pub fn scrape_url(base: &str) -> Result<String, String> {
    let (path_part, query) = match base.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (base, None),
    };
    let slash = path_part
        .rfind('/')
        .ok_or_else(|| format!("{base} has no path segment to derive a scrape endpoint from"))?;
    let (head, last) = path_part.split_at(slash + 1);
    if last != "announce" {
        return Err(format!(
            "the announce URL's last path segment is {last:?}, not \"announce\": BEP 48 derives \
             scrape by replacing that segment, and any other guess asks a tracker for a path it \
             never published"
        ));
    }
    let mut out = String::with_capacity(base.len() + 8);
    out.push_str(head);
    out.push_str("scrape");
    if let Some(q) = query {
        out.push('?');
        out.push_str(q);
    }
    Ok(out)
}

/// One torrent's swarm numbers as the tracker reports them: seeders, leechers, and how many
/// times the torrent was completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SwarmStats {
    pub complete: u32,
    pub incomplete: u32,
    pub downloaded: u32,
}

/// Percent-encodes one infohash for a scrape query, byte for byte, the way announce does:
/// trackers read `info_hash` as 20 raw bytes, not as a 40-character hex string.
fn encoded_infohash(infohash_hex: &str) -> Result<String, String> {
    let raw = hex::decode(infohash_hex).map_err(|e| format!("bad infohash: {e}"))?;
    if raw.len() != 20 {
        return Err(format!(
            "an infohash is 20 bytes, this one is {}",
            raw.len()
        ));
    }
    let mut out = String::with_capacity(60);
    for b in raw {
        out.push('%');
        out.push_str(&format!("{b:02X}"));
    }
    Ok(out)
}

/// Reads a BEP 48 scrape reply: a `files` dict keyed by the raw 20-byte infohash, each value
/// carrying `complete` (seeders), `incomplete` (leechers) and `downloaded` (snatches).
///
/// A tracker may leave out torrents it does not know, so the answer is whatever it really
/// returned, in its own order — nothing here invents a zero row for a torrent it did not
/// mention, because "unknown" and "no peers" are different facts.
pub fn parse_scrape_reply(bytes: &[u8]) -> Result<Vec<(String, SwarmStats)>, String> {
    let v =
        crate::torrent_meta::parse(bytes).map_err(|e| format!("scrape reply unreadable: {e}"))?;
    if let Some(reason) = v.dict_get("failure reason").and_then(|x| x.as_str()) {
        return Err(format!("tracker refused the scrape: {reason}"));
    }
    let files = match v.dict_get("files") {
        Some(crate::torrent_meta::BValue::Dict(entries)) => entries,
        Some(_) => return Err("the scrape reply's files is not a dict".to_string()),
        None => return Err("the scrape reply has no files dict".to_string()),
    };
    let mut out = Vec::with_capacity(files.len());
    for (key, value) in files {
        if key.len() != 20 {
            return Err(format!(
                "the scrape reply is keyed by {}-byte infohashes, not 20-byte ones",
                key.len()
            ));
        }
        let number = |name: &str| {
            value
                .dict_get(name)
                .and_then(|x| x.as_int())
                .unwrap_or(0)
                .max(0) as u32
        };
        out.push((
            hex::encode(key),
            SwarmStats {
                complete: number("complete"),
                incomplete: number("incomplete"),
                downloaded: number("downloaded"),
            },
        ));
    }
    Ok(out)
}

/// Asks a tracker for the swarm numbers of the given torrents (BEP 48), over real HTTP.
///
/// This is the HTTP half of the scrape the engine already speaks over UDP (BEP 15): the same
/// three numbers, asked of the trackers that only answer on HTTP.
pub fn scrape(
    base: &str,
    infohashes: &[&str],
    timeout_ms: u64,
) -> Result<Vec<(String, SwarmStats)>, String> {
    if infohashes.is_empty() {
        return Err("a scrape asks about at least one infohash".to_string());
    }
    let url = scrape_url(base)?;
    let mut query = String::new();
    for ih in infohashes {
        if !query.is_empty() {
            query.push('&');
        }
        query.push_str("info_hash=");
        query.push_str(&encoded_infohash(ih)?);
    }
    let sep = if url.contains('?') { '&' } else { '?' };
    let full = format!("{url}{sep}{query}");
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(timeout_ms))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(&full)
        .send()
        .map_err(|e| format!("scrape failed: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("tracker answered HTTP {status} to the scrape"));
    }
    let body = resp.bytes().map_err(|e| e.to_string())?.to_vec();
    parse_scrape_reply(&body)
}

pub fn parse_compact_peers(reply: &BValue) -> Result<Vec<std::net::SocketAddr>, String> {
    let mut out = Vec::new();
    if let Some(raw) = reply.dict_get("peers").and_then(|p| p.as_bytes()) {
        if raw.len() % 6 != 0 {
            return Err(format!(
                "compact peers length {} is not a multiple of 6",
                raw.len()
            ));
        }
        for chunk in raw.chunks(6) {
            let ip = std::net::Ipv4Addr::new(chunk[0], chunk[1], chunk[2], chunk[3]);
            let port = u16::from_be_bytes([chunk[4], chunk[5]]);
            out.push(std::net::SocketAddr::from((ip, port)));
        }
    }
    if let Some(raw) = reply.dict_get("peers6").and_then(|p| p.as_bytes()) {
        if raw.len() % 18 != 0 {
            return Err(format!(
                "compact peers6 length {} is not a multiple of 18",
                raw.len()
            ));
        }
        for chunk in raw.chunks(18) {
            let mut octets = [0u8; 16];
            octets.copy_from_slice(&chunk[..16]);
            let port = u16::from_be_bytes([chunk[16], chunk[17]]);
            out.push(std::net::SocketAddr::from((
                std::net::Ipv6Addr::from(octets),
                port,
            )));
        }
    }
    if out.is_empty() && reply.dict_get("peers").is_none() && reply.dict_get("peers6").is_none() {
        return Err("tracker reply has no compact peers".to_string());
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
) -> Result<std::path::PathBuf, String> {
    download_pieces_with_crypto(meta, peers, out_dir, on_piece, cancel, PeerCrypto::Off)
}

/// `download_pieces` under an explicit MSE/PE policy: an encrypted session takes the same
/// read/write path as a plaintext one, because both are a [`PeerStream`]. Pieces, per-piece
/// SHA-1 verification and the honest all-peers-failed error are unchanged.
pub fn download_pieces_with_crypto(
    meta: &TorrentMeta,
    peers: &[String],
    out_dir: &std::path::Path,
    on_piece: &dyn Fn(u32),
    cancel: &Arc<AtomicBool>,
    crypto: PeerCrypto,
) -> Result<std::path::PathBuf, String> {
    let hints: Vec<PeerHint> = peers.iter().map(|p| PeerHint::tcp(p.clone())).collect();
    download_pieces_hinted(
        meta,
        &hints,
        out_dir,
        on_piece,
        cancel,
        crypto,
        PeerTransport::Tcp,
        None,
    )
}

/// `download_pieces_with_crypto` under an explicit transport policy: a peer whose PEX entry
/// advertised uTP (BEP 29) is opened over uTP first and falls back to TCP when that attempt
/// fails; a peer that did not advertise it is never tried over uTP, whatever the policy says.
#[allow(clippy::too_many_arguments)]
pub fn download_pieces_with_transport(
    meta: &TorrentMeta,
    hints: &[PeerHint],
    out_dir: &std::path::Path,
    on_piece: &dyn Fn(u32),
    cancel: &Arc<AtomicBool>,
    crypto: PeerCrypto,
    transport: PeerTransport,
    pex_sink: Option<&PexSink>,
) -> Result<std::path::PathBuf, String> {
    download_pieces_hinted(
        meta, hints, out_dir, on_piece, cancel, crypto, transport, pex_sink,
    )
}

/// The one download loop: same pieces, same per-piece SHA-1 verification and the same honest
/// all-peers-failed error, whatever transport each peer is reached over.
#[allow(clippy::too_many_arguments)]
fn download_pieces_hinted(
    meta: &TorrentMeta,
    peers: &[PeerHint],
    out_dir: &std::path::Path,
    on_piece: &dyn Fn(u32),
    cancel: &Arc<AtomicBool>,
    crypto: PeerCrypto,
    transport: PeerTransport,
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
    for hint in peers {
        let peer = &hint.addr;
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled by user".into());
        }
        // a peer that did not advertise uTP is never tried over it
        let peer_transport = if hint.supports_utp {
            transport
        } else {
            PeerTransport::Tcp
        };
        let mut stream = match connect_peer(
            peer,
            &meta.infohash,
            &peer_id,
            10000,
            crypto,
            peer_transport,
        ) {
            Ok((s, _)) => s,
            Err(e) => {
                last_error = e;
                continue;
            }
        };
        let _ = write_all_stream(&mut stream, &interested_message());
        // the peer's ut_pex id (learned from their extended handshake, if they speak
        // extensions) and the flag that gates OUR handshake reply — plain peers and fixtures
        // that never speak extensions never see our PEX
        let mut peer_pex_id: Option<u8> = None;
        let mut peer_speaks_extensions = false;
        let mut our_pex_sent = false;
        // read until unchoke (id 1) arrives; tolerate bitfield/have/keep-alive — and process
        // extended frames (handshake → their pex id; ut_pex → the sink)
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
            // the FIRST time the peer proves it speaks extensions we declare ours and send an
            // honest empty delta (we hold no swarm knowledge at that point — an invented
            // `added` list would be fake data). Later deltas are peer-driven only.
            if peer_speaks_extensions && !our_pex_sent {
                our_pex_sent = true;
                // our own handshake only. A ut_pex delta goes out through ut_pex_message_for,
                // under the id the peer declared, and only when there is something to say —
                // the old code sent an empty delta under OUR id, which a strict client read
                // as its own id-2 extension (libtorrent: "invalid metadata message").
                let _ = write_all_stream(&mut stream, &extension_handshake(None));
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
    fn scrape_url_replaces_the_announce_segment_and_keeps_the_query() {
        assert_eq!(
            scrape_url("http://tracker.test/announce").unwrap(),
            "http://tracker.test/scrape"
        );
        assert_eq!(
            scrape_url("http://tracker.test/a/announce?key=abc").unwrap(),
            "http://tracker.test/a/scrape?key=abc"
        );
        assert!(
            scrape_url("http://tracker.test/tracker.php").is_err(),
            "a URL with no announce segment has no scrape endpoint to derive"
        );
        assert!(
            scrape_url("http://tracker.test/announce/").is_err(),
            "a trailing slash means the last segment is empty, not announce"
        );
    }

    #[test]
    fn a_scrape_reply_is_read_key_by_key_and_a_failure_is_a_failure() {
        use crate::torrent_meta::{encode, BValue};
        let ih = [0xABu8; 20];
        let doc = BValue::Dict(vec![(
            b"files".to_vec(),
            BValue::Dict(vec![(
                ih.to_vec(),
                BValue::Dict(vec![
                    (b"complete".to_vec(), BValue::Int(7)),
                    (b"incomplete".to_vec(), BValue::Int(3)),
                    (b"downloaded".to_vec(), BValue::Int(41)),
                ]),
            )]),
        )]);
        let got = parse_scrape_reply(&encode(&doc)).expect("the reply parses");
        assert_eq!(
            got,
            vec![(
                hex::encode(ih),
                SwarmStats {
                    complete: 7,
                    incomplete: 3,
                    downloaded: 41,
                }
            )]
        );
        let failed = BValue::Dict(vec![(
            b"failure reason".to_vec(),
            BValue::Bytes(b"no such torrent".to_vec()),
        )]);
        let err = parse_scrape_reply(&encode(&failed)).expect_err("a failure is not a swarm");
        assert!(err.contains("no such torrent"), "{err}");
        let short_key = BValue::Dict(vec![(
            b"files".to_vec(),
            BValue::Dict(vec![(b"short".to_vec(), BValue::Dict(vec![]))]),
        )]);
        assert!(
            parse_scrape_reply(&encode(&short_key)).is_err(),
            "a key that is not a 20-byte infohash is refused, not hex-encoded as if it were one"
        );
        assert!(
            parse_scrape_reply(b"not bencode").is_err(),
            "an unreadable reply is an error, not an empty swarm"
        );
    }

    #[test]
    fn scrape_asks_a_real_http_tracker_and_reads_its_numbers() {
        use crate::torrent_meta::{encode, BValue};
        let ih_hex = "abababababababababababababababababababab";
        let ih_bytes = hex::decode(ih_hex).expect("fixture infohash");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let seen = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let seen_in_thread = std::sync::Arc::clone(&seen);
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..n]).to_string();
            *seen_in_thread.lock().expect("lock") = request;
            let doc = BValue::Dict(vec![(
                b"files".to_vec(),
                BValue::Dict(vec![(
                    ih_bytes,
                    BValue::Dict(vec![
                        (b"complete".to_vec(), BValue::Int(12)),
                        (b"incomplete".to_vec(), BValue::Int(4)),
                        (b"downloaded".to_vec(), BValue::Int(99)),
                    ]),
                )]),
            )]);
            let body = encode(&doc);
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        });
        let base = format!("http://127.0.0.1:{port}/announce");
        let got = scrape(&base, &[ih_hex], 5000).expect("the tracker answers the scrape");
        assert_eq!(
            got,
            vec![(
                ih_hex.to_string(),
                SwarmStats {
                    complete: 12,
                    incomplete: 4,
                    downloaded: 99,
                }
            )]
        );
        // the request itself is checked, not just the parse: a scrape sent to the announce
        // path (or with a hex infohash) would still have parsed a hand-built reply
        let request = seen.lock().expect("lock").clone();
        assert!(
            request.starts_with("GET /scrape?"),
            "the scrape went to the wrong path: {request}"
        );
        assert!(
            request.contains("%AB%AB"),
            "the infohash must travel as raw percent-encoded bytes: {request}"
        );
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
            None,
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

    /// BEP 7: the IPv6 list is `peers6`, 18 bytes per peer, and it may arrive with the
    /// IPv4 list, without it, or not at all.
    /// BEP 7: `ipv6` is the announcer's address as 16 raw percent-encoded bytes, and it is
    /// sent only when there is a real one - a host with no IPv6 says nothing rather than
    /// sending an empty or loopback address.
    #[test]
    fn the_ipv6_parameter_is_16_bytes_and_only_when_there_is_one() {
        let addr: std::net::Ipv6Addr = "2001:db8::1".parse().expect("addr");
        let with = announce_url(
            "https://tracker.test/announce",
            "0123456789abcdef0123456789abcdef01234567",
            "PEERID123456789012",
            51413,
            0,
            0,
            0,
            "started",
            Some(addr),
        )
        .expect("url");
        assert!(
            with.contains("&ipv6=%20%01%0D%B8%00%00%00%00%00%00%00%00%00%00%00%01"),
            "16 bytes, in order: {with}"
        );
        let without = announce_url(
            "https://tracker.test/announce",
            "0123456789abcdef0123456789abcdef01234567",
            "PEERID123456789012",
            51413,
            0,
            0,
            0,
            "started",
            None,
        )
        .expect("url");
        assert!(
            !without.contains("ipv6"),
            "no address, no parameter: {without}"
        );
    }

    #[test]
    fn compact_peers_read_peers6_as_well_as_peers() {
        let v4 = [127u8, 0, 0, 1, 0x14, 0x50]; // 127.0.0.1:5200
        let mut v6 = [0u8; 18];
        v6[15] = 1; // ::1
        v6[16] = 0x1f;
        v6[17] = 0x90; // 8080
        let both = crate::torrent_meta::BValue::Dict(vec![
            (
                b"peers".to_vec(),
                crate::torrent_meta::BValue::Bytes(v4.to_vec()),
            ),
            (
                b"peers6".to_vec(),
                crate::torrent_meta::BValue::Bytes(v6.to_vec()),
            ),
        ]);
        let peers = parse_compact_peers(&both).expect("both lists parse");
        assert_eq!(peers.len(), 2);
        assert_eq!(peers[0].to_string(), "127.0.0.1:5200");
        assert_eq!(peers[1].to_string(), "[::1]:8080");

        let only6 = crate::torrent_meta::BValue::Dict(vec![(
            b"peers6".to_vec(),
            crate::torrent_meta::BValue::Bytes(v6.to_vec()),
        )]);
        let peers = parse_compact_peers(&only6).expect("an IPv6-only reply parses");
        assert_eq!(peers.len(), 1);
        assert_eq!(peers[0].to_string(), "[::1]:8080");

        let empty = crate::torrent_meta::BValue::Dict(vec![(
            b"peers".to_vec(),
            crate::torrent_meta::BValue::Bytes(Vec::new()),
        )]);
        assert!(parse_compact_peers(&empty)
            .expect("an empty swarm is not an error")
            .is_empty());

        let broken = crate::torrent_meta::BValue::Dict(vec![(
            b"peers6".to_vec(),
            crate::torrent_meta::BValue::Bytes(vec![0u8; 17]),
        )]);
        assert!(
            parse_compact_peers(&broken).is_err(),
            "17 bytes is not a peer, and saying so beats inventing one"
        );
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
        // BEP 10: [len][20][handshake id 0][bencoded dict] — the id byte is what a
        // standards-only peer reads, and its absence was the defect
        assert_eq!(bytes[4], EXTENDED_ID);
        assert_eq!(bytes[5], EXT_HANDSHAKE_ID);
        assert_eq!(EXT_HANDSHAKE_ID, 0, "BEP 10 fixes the handshake id at 0");
        let root = crate::torrent_meta::parse(&bytes[6..]).expect("the handshake body is bencode");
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
        // the sender-side framing: [id 20][the PEER's declared ut_pex id][bencoded delta]
        let delta = PexDelta {
            added: vec!["127.0.0.1:6881".parse().unwrap()],
            ..Default::default()
        };
        let peer = PeerExtensions {
            ut_metadata: Some(4),
            ut_pex: Some(7),
        };
        let message = ut_pex_message_for(&peer, &delta).expect("the peer declared ut_pex");
        assert_eq!(message[4], EXTENDED_ID);
        assert_eq!(message[5], 7, "the peer's id, never ours");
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
        )
        .expect_err("a peer declaring 100 MiB must fail honestly");
        assert!(error.contains("all peers failed"), "{error}");
        assert!(error.contains("104857600"), "{error}");
        assert!(error.contains("sanity cap"), "{error}");
        let _ = std::fs::remove_dir_all(&out_dir);
    }
}

#[cfg(test)]
mod mse_tests {
    //! MSE/PE wiring: a peer session under an encryption policy, over loopback sockets.
    use super::*;
    use std::io::{Read, Write};

    const MSE_INFOHASH_HEX: &str = "0123456789abcdef0123456789abcdef01234567";

    fn mse_infohash_bytes() -> [u8; 20] {
        let mut out = [0u8; 20];
        out.copy_from_slice(&hex::decode(MSE_INFOHASH_HEX).unwrap());
        out
    }

    /// One single-file torrent whose only piece is `payload`.
    fn single_piece_meta(payload: &[u8]) -> TorrentMeta {
        let digest = Sha1::digest(payload);
        let doc = crate::torrent_meta::encode(&BValue::Dict(vec![(
            b"info".to_vec(),
            BValue::Dict(vec![
                (b"name".to_vec(), BValue::Bytes(b"mse.bin".to_vec())),
                (b"length".to_vec(), BValue::Int(payload.len() as i64)),
                (b"piece length".to_vec(), BValue::Int(16384)),
                (b"pieces".to_vec(), BValue::Bytes(digest.to_vec())),
            ]),
        )]));
        crate::torrent_meta::from_bytes(&doc).expect("the fixture torrent parses")
    }

    /// A minimal leech-serving peer over any established stream: answers the handshake,
    /// unchokes on interested, and serves requested byte ranges from `payload`.
    fn serve_payload<S: Read + Write>(stream: &mut S, payload: &[u8]) {
        let mut handshake = [0u8; 68];
        stream.read_exact(&mut handshake).expect("peer handshake");
        let mut reply = Vec::new();
        reply.push(19u8);
        reply.extend_from_slice(PROTOCOL);
        reply.extend_from_slice(&[0u8; 8]);
        reply.extend_from_slice(&handshake[28..48]);
        reply.extend_from_slice(b"a72-mse-mock-peer-xx");
        stream.write_all(&reply).expect("handshake reply");
        loop {
            let mut len_buf = [0u8; 4];
            if stream.read_exact(&mut len_buf).is_err() {
                return;
            }
            let len = u32::from_be_bytes(len_buf) as usize;
            if len == 0 {
                continue;
            }
            let mut body = vec![0u8; len];
            if stream.read_exact(&mut body).is_err() {
                return;
            }
            match body[0] {
                2 => {
                    // interested -> unchoke
                    if stream.write_all(&[0, 0, 0, 1, 1]).is_err() {
                        return;
                    }
                }
                6 if body.len() >= 13 => {
                    let index = u32::from_be_bytes([body[1], body[2], body[3], body[4]]);
                    let begin = u32::from_be_bytes([body[5], body[6], body[7], body[8]]);
                    let length =
                        u32::from_be_bytes([body[9], body[10], body[11], body[12]]) as usize;
                    let start = begin as usize;
                    let end = (start + length).min(payload.len());
                    let mut msg = vec![7u8];
                    msg.extend_from_slice(&index.to_be_bytes());
                    msg.extend_from_slice(&begin.to_be_bytes());
                    msg.extend_from_slice(&payload[start..end]);
                    let mut out = (msg.len() as u32).to_be_bytes().to_vec();
                    out.extend_from_slice(&msg);
                    if stream.write_all(&out).is_err() {
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    #[test]
    fn a_peer_that_requires_encryption_is_downloaded_from_over_mse() {
        let payload: Vec<u8> = (0..4096u32).map(|i| (i % 251) as u8).collect();
        let meta = single_piece_meta(&payload);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server_payload = payload.clone();
        let server_infohash = {
            let mut out = [0u8; 20];
            out.copy_from_slice(&hex::decode(&meta.infohash).unwrap());
            out
        };
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
            let infohash = server_infohash;
            let (mut mse, matched) = crate::torrent_mse::accept(
                stream,
                &[infohash],
                crate::torrent_mse::CRYPTO_PROVIDE_ALL,
            )
            .expect("the peer completes the MSE handshake");
            assert_eq!(matched, infohash);
            assert!(mse.is_encrypted(), "the session must be encrypted");
            serve_payload(&mut mse, &server_payload);
        });
        let out_dir = std::env::temp_dir().join(format!("a72-mse-dl-{}", std::process::id()));
        let cancel = Arc::new(AtomicBool::new(false));
        let path = download_pieces_with_crypto(
            &meta,
            &[addr.to_string()],
            &out_dir,
            &|_| {},
            &cancel,
            PeerCrypto::RequireEncrypted,
        )
        .expect("the encrypted peer serves the piece");
        assert_eq!(std::fs::read(&path).unwrap(), payload);
        let _ = std::fs::remove_dir_all(&out_dir);
        server.join().unwrap();
    }

    #[test]
    fn preferring_encryption_falls_back_to_a_plaintext_peer() {
        let payload: Vec<u8> = (0..1024u32).map(|i| (i % 97) as u8).collect();
        let meta = single_piece_meta(&payload);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server_payload = payload.clone();
        let server = std::thread::spawn(move || {
            // first connection: a plaintext-only peer that drops the MSE attempt
            let (mut first, _) = listener.accept().unwrap();
            let mut junk = [0u8; 96];
            let _ = first.read_exact(&mut junk);
            drop(first);
            // second connection: the same peer, speaking plaintext BitTorrent
            let (second, _) = listener.accept().unwrap();
            second.set_read_timeout(Some(Duration::from_secs(10))).ok();
            let mut stream = second;
            serve_payload(&mut stream, &server_payload);
        });
        let out_dir = std::env::temp_dir().join(format!("a72-mse-fb-{}", std::process::id()));
        let cancel = Arc::new(AtomicBool::new(false));
        let path = download_pieces_with_crypto(
            &meta,
            &[addr.to_string()],
            &out_dir,
            &|_| {},
            &cancel,
            PeerCrypto::PreferEncrypted,
        )
        .expect("the fallback reaches the plaintext peer");
        assert_eq!(std::fs::read(&path).unwrap(), payload);
        let _ = std::fs::remove_dir_all(&out_dir);
        server.join().unwrap();
    }

    #[test]
    fn requiring_encryption_refuses_a_plaintext_peer_with_the_reason() {
        let payload: Vec<u8> = vec![7u8; 512];
        let meta = single_piece_meta(&payload);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut junk = [0u8; 96];
            let _ = stream.read_exact(&mut junk);
            // a plaintext peer answers the DH key with its BitTorrent handshake
            let _ = stream.write_all(&[0x33u8; 68]);
        });
        let out_dir = std::env::temp_dir().join(format!("a72-mse-rq-{}", std::process::id()));
        let cancel = Arc::new(AtomicBool::new(false));
        let error = download_pieces_with_crypto(
            &meta,
            &[addr.to_string()],
            &out_dir,
            &|_| {},
            &cancel,
            PeerCrypto::RequireEncrypted,
        )
        .expect_err("a plaintext peer must not be accepted under a require policy");
        assert!(error.contains("all peers failed"), "{error}");
        assert!(error.contains("MSE handshake"), "{error}");
        let _ = std::fs::remove_dir_all(&out_dir);
        server.join().unwrap();
    }

    #[test]
    fn the_encryption_policy_parses_its_three_modes_and_refuses_anything_else() {
        assert_eq!(PeerCrypto::parse("off").unwrap(), PeerCrypto::Off);
        assert_eq!(
            PeerCrypto::parse("Prefer").unwrap(),
            PeerCrypto::PreferEncrypted
        );
        assert_eq!(
            PeerCrypto::parse("require").unwrap(),
            PeerCrypto::RequireEncrypted
        );
        assert_eq!(PeerCrypto::parse("").unwrap(), PeerCrypto::Off);
        assert!(PeerCrypto::parse("maybe").is_err());
        assert_eq!(PeerCrypto::RequireEncrypted.as_str(), "require");
    }

    #[test]
    fn metadata_is_fetched_over_an_encrypted_stream_too() {
        // BEP 9 over MSE: the peer answers the extension handshake and serves one
        // metadata piece; the client must return the exact info dict.
        let info = crate::torrent_meta::encode(&BValue::Dict(vec![
            (b"name".to_vec(), BValue::Bytes(b"meta.bin".to_vec())),
            (b"length".to_vec(), BValue::Int(16)),
            (b"piece length".to_vec(), BValue::Int(16384)),
            (b"pieces".to_vec(), BValue::Bytes(vec![0u8; 20])),
        ]));
        let server_info = info.clone();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
            let (mut mse, _) = crate::torrent_mse::accept(
                stream,
                &[mse_infohash_bytes()],
                crate::torrent_mse::CRYPTO_PROVIDE_ALL,
            )
            .expect("MSE completes");
            let mut handshake = [0u8; 68];
            mse.read_exact(&mut handshake).expect("peer handshake");
            let mut reply = Vec::new();
            reply.push(19u8);
            reply.extend_from_slice(PROTOCOL);
            let mut reserved = [0u8; 8];
            reserved[5] |= 0x10; // extension protocol
            reply.extend_from_slice(&reserved);
            reply.extend_from_slice(&handshake[28..48]);
            reply.extend_from_slice(b"a72-mse-meta-peer-xx");
            mse.write_all(&reply).expect("handshake reply");
            loop {
                let mut len_buf = [0u8; 4];
                if mse.read_exact(&mut len_buf).is_err() {
                    return;
                }
                let len = u32::from_be_bytes(len_buf) as usize;
                if len == 0 {
                    continue;
                }
                let mut body = vec![0u8; len];
                if mse.read_exact(&mut body).is_err() {
                    return;
                }
                if body[0] != EXTENDED_ID || body.len() < 2 {
                    continue;
                }
                // Our client's own extension handshake goes out without the BEP 10
                // extended-message id byte, so the byte after the message id is the 'd' of
                // the dict. This fixture accepts both shapes; the missing id byte itself is
                // a separate defect, reported rather than silently absorbed here.
                let ext_id = if body[1] == b'd' {
                    EXT_HANDSHAKE_ID
                } else {
                    body[1]
                };
                if ext_id == EXT_HANDSHAKE_ID {
                    let dict = crate::torrent_meta::encode(&BValue::Dict(vec![
                        (
                            b"m".to_vec(),
                            BValue::Dict(vec![(b"ut_metadata".to_vec(), BValue::Int(3))]),
                        ),
                        (
                            b"metadata_size".to_vec(),
                            BValue::Int(server_info.len() as i64),
                        ),
                    ]));
                    let mut payload = vec![EXTENDED_ID, EXT_HANDSHAKE_ID];
                    payload.extend_from_slice(&dict);
                    let mut out = (payload.len() as u32).to_be_bytes().to_vec();
                    out.extend_from_slice(&payload);
                    mse.write_all(&out).expect("ext handshake reply");
                } else if ext_id == 3 {
                    let dict = crate::torrent_meta::encode(&BValue::Dict(vec![
                        (b"msg_type".to_vec(), BValue::Int(1)),
                        (b"piece".to_vec(), BValue::Int(0)),
                        (
                            b"total_size".to_vec(),
                            BValue::Int(server_info.len() as i64),
                        ),
                    ]));
                    let mut payload = vec![EXTENDED_ID, 3u8];
                    payload.extend_from_slice(&dict);
                    payload.extend_from_slice(&server_info);
                    let mut out = (payload.len() as u32).to_be_bytes().to_vec();
                    out.extend_from_slice(&payload);
                    mse.write_all(&out).expect("metadata piece");
                }
            }
        });
        let got = fetch_metadata_from_peer_with_crypto(
            &addr.to_string(),
            MSE_INFOHASH_HEX,
            10000,
            PeerCrypto::RequireEncrypted,
        )
        .expect("the encrypted peer serves the metadata");
        assert_eq!(got, info);
        server.join().unwrap();
    }

    struct Script {
        input: Vec<u8>,
        at: usize,
        written: Vec<u8>,
    }

    impl Script {
        fn new(input: Vec<u8>) -> Self {
            Self {
                input,
                at: 0,
                written: Vec::new(),
            }
        }
    }

    impl std::io::Read for Script {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let left = self.input.len() - self.at;
            if left == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "the scripted peer ran out",
                ));
            }
            let n = left.min(buf.len());
            buf[..n].copy_from_slice(&self.input[self.at..self.at + n]);
            self.at += n;
            Ok(n)
        }
    }

    impl std::io::Write for Script {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.written.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn framed(body: &[u8]) -> Vec<u8> {
        let mut out = (body.len() as u32).to_be_bytes().to_vec();
        out.extend_from_slice(body);
        out
    }

    fn written_ext_ids(written: &[u8]) -> Vec<u8> {
        let mut ids = Vec::new();
        let mut at = 0usize;
        while at + 4 <= written.len() {
            let len = u32::from_be_bytes([
                written[at],
                written[at + 1],
                written[at + 2],
                written[at + 3],
            ]) as usize;
            at += 4;
            if len == 0 || at + len > written.len() {
                break;
            }
            let body = &written[at..at + len];
            if body.len() >= 2 && body[0] == EXTENDED_ID {
                ids.push(body[1]);
            }
            at += len;
        }
        ids
    }

    #[test]
    fn a_one_byte_message_does_not_panic_the_metadata_fetch() {
        // [len=1][20] is a legal frame that carries no extension id; indexing body[1] on it
        // panicked the whole fetch thread
        let mut input = framed(&[20u8]);
        input.extend_from_slice(&framed(&[20u8, 0u8]));
        let mut script = Script::new(input);
        let error = fetch_metadata_over(&mut script, "peer", 800)
            .expect_err("no metadata arrived, so the fetch must fail rather than panic");
        assert!(error.contains("did not deliver"), "{error}");
    }

    #[test]
    fn a_metadata_piece_index_outside_the_declared_size_is_refused() {
        // a handshake declaring a one-piece metadata, then an answer claiming piece 10000:
        // the old code resized its vector to the number the peer chose
        let handshake = crate::torrent_meta::encode(&BValue::Dict(vec![
            (
                b"m".to_vec(),
                BValue::Dict(vec![(b"ut_metadata".to_vec(), BValue::Int(1))]),
            ),
            (b"metadata_size".to_vec(), BValue::Int(16384)),
        ]));
        let mut frame = vec![20u8, 0u8];
        frame.extend_from_slice(&handshake);
        let mut input = framed(&frame);
        let answer = crate::torrent_meta::encode(&BValue::Dict(vec![
            (b"msg_type".to_vec(), BValue::Int(1)),
            (b"piece".to_vec(), BValue::Int(10_000)),
        ]));
        let mut frame = vec![20u8, 1u8];
        frame.extend_from_slice(&answer);
        frame.extend_from_slice(&[0xEEu8; 32]);
        input.extend_from_slice(&framed(&frame));

        let mut script = Script::new(input);
        let error = fetch_metadata_over(&mut script, "peer", 800)
            .expect_err("a piece outside the declared size is a protocol violation");
        assert!(error.contains("outside the"), "{error}");
        // the peer declared ut_metadata id 1, so every request sent to it must carry 1:
        // a regression to the hardcoded 3 leaves the peer unable to match our requests
        let ids = written_ext_ids(&script.written);
        assert!(
            ids.contains(&1),
            "the client never wrote a request under the peer's declared id 1: {ids:?}"
        );
        assert!(
            !ids.contains(&OUR_UT_METADATA_ID),
            "the client wrote a request under its own id {OUR_UT_METADATA_ID}: {ids:?}"
        );
    }

    #[test]
    fn a_declared_metadata_size_above_the_cap_is_refused() {
        let handshake = crate::torrent_meta::encode(&BValue::Dict(vec![(
            b"metadata_size".to_vec(),
            BValue::Int(64 * 1024 * 1024),
        )]));
        let mut frame = vec![20u8, 0u8];
        frame.extend_from_slice(&handshake);
        let mut script = Script::new(framed(&frame));
        let error = fetch_metadata_over(&mut script, "peer", 800)
            .expect_err("a 64 MiB metadata claim is refused");
        assert!(error.contains("metadata size"), "{error}");
    }

    // ── the gate: no extended message under an undeclared or our-own id ───────

    #[test]
    fn an_extended_message_is_never_sent_under_an_undeclared_or_our_own_id() {
        let undeclared = PeerExtensions::default();
        assert!(
            extended_message_for(&undeclared, "ut_pex", b"x").is_none(),
            "a peer that never declared ut_pex gets no ut_pex from us"
        );
        assert!(
            extended_message_for(&undeclared, "ut_metadata", b"x").is_none(),
            "and no ut_metadata either"
        );
        assert!(ut_pex_message_for(&undeclared, &PexDelta::default()).is_none());

        let peer = PeerExtensions {
            ut_metadata: Some(9),
            ut_pex: Some(4),
        };
        let pex = extended_message_for(&peer, "ut_pex", b"d5:addedd0:7:droppedd0:e")
            .expect("the peer declared ut_pex");
        assert_eq!(pex[5], 4, "the peer's id");
        assert_ne!(pex[5], UT_PEX_OUR_EXT_ID, "never our own id");

        let md = extended_message_for(&peer, "ut_metadata", b"d1:msg_typei0e5:piecei0ee")
            .expect("the peer declared ut_metadata");
        assert_eq!(md[5], 9, "the peer's id");
        assert_ne!(md[5], OUR_UT_METADATA_ID, "never our own id");

        assert!(
            extended_message_for(&peer, "ut_holepunch", b"x").is_none(),
            "a protocol with no declared id sends nothing, not a guess"
        );
    }

    #[test]
    fn the_peer_extension_map_comes_from_their_handshake() {
        let dict = crate::torrent_meta::parse(b"d1:md11:ut_metadatai4e6:ut_pexi7eee")
            .expect("a handshake dict");
        let peer = PeerExtensions::from_handshake(&dict);
        assert_eq!(peer.ut_metadata, Some(4));
        assert_eq!(peer.ut_pex, Some(7));
        assert_eq!(peer.send_id("ut_pex"), Some(7));
        assert_eq!(peer.send_id("ut_metadata"), Some(4));
        assert_eq!(peer.send_id("ut_holepunch"), None);
        // a handshake with no m dictionary declares nothing
        let bare = crate::torrent_meta::parse(b"d13:metadata_sizei5ee").expect("a dict");
        assert_eq!(
            PeerExtensions::from_handshake(&bare),
            PeerExtensions::default()
        );
    }
}
