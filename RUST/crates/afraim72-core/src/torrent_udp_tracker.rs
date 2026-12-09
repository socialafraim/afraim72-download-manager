//! torrent_udp_tracker — BEP 15: the binary UDP tracker protocol, no tracker crate (decision D6).
//!
//! The C# engine's HTTP-only announce path lost swarms whose trackers are UDP-only (most of the
//! public ones). This module speaks the two-step protocol honestly: a **connect** handshake
//! (magic `0x41727101980`, action 0) that leases a `connection_id`, then an **announce**
//! (action 1) in the fixed 98-byte big-endian layout. Both steps retry on the BEP 15 backoff
//! ladder — the spec's retry table, six rungs in production (1, 2, 4, 8, 15, 30 s; the rung
//! count is the attempt count, so a silent tracker is refused after exactly 6 attempts in
//! production; tests pass a shorter table, which the `backoff_ms` parameter makes explicit) —
//! and every refusal, timeout or
//! malformed datagram surfaces as a string the caller can show. Silence is never parsed as a
//! success, and a reply whose transaction id does not match is a stale datagram, not an answer.
//!
//! Both address families are spoken: the reply's peers are 6-byte IPv4 entries or 18-byte IPv6
//! ones, and the family follows the announce that produced the reply ([`PeerFamily`]) rather
//! than the reply's length, which cannot tell them apart.
//!
//! Loopback-mock tested only; no datagram leaves the machine unless a real tracker address is
//! handed to [`announce_udp`] by the engine's live path.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

/// Builds the request datagram for an action (connect/announce/scrape).
type DatagramBuild<'a> = &'a dyn Fn(u32) -> Vec<u8>;
/// Parses the response datagram for an action, keyed against the transaction id.
type DatagramParse<'a, T> = &'a dyn Fn(&[u8], u32) -> Result<T, String>;

/// The magic constant every BEP 15 connect request starts with.
pub const MAGIC_CONNECTION_ID: u64 = 0x0417_2710_1980;
/// Action 0: connect (lease a connection id).
pub const ACTION_CONNECT: u32 = 0;
/// Action 1: announce.
pub const ACTION_ANNOUNCE: u32 = 1;
/// Action 2: scrape (BEP 15) — implemented in R8 (audit D-14): the client asks
/// the tracker for seeders/leechers/completed of up to 74 infohashes per datagram.
pub const ACTION_SCRAPE: u32 = 2;
/// One scrape entry: seeders (complete), completed (snatches), leechers (incomplete).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrapeEntry {
    pub seeders: u32,
    pub completed: u32,
    pub leechers: u32,
}
/// The scrape request carries up to 74 infohashes (BEP 15's packet-size ceiling
/// for a 1500-byte datagram: (1500 - 16) / 20 = 74).
pub const SCRAPE_MAX_INFOHASHES: usize = 74;
/// Action 3: the tracker's error reply.
pub const ACTION_ERROR: u32 = 3;

/// BEP 15 event codes for the announce request.
pub const EVENT_NONE: u32 = 0;
pub const EVENT_COMPLETED: u32 = 1;
pub const EVENT_STARTED: u32 = 2;
pub const EVENT_STOPPED: u32 = 3;

/// The BEP 15 retransmit ladder in production form: **six rungs** — 1, 2, 4, 8, 15, 30
/// seconds. The ladder's length is the attempt count (a claim of "3 attempts" described
/// only the test tables, not production — R4-TR6-C B6). Tests pass a shorter table — the
/// parameter is explicit, so what ran is what the numbers say.
pub const BEP15_BACKOFF_MS: [u64; 6] = [1_000, 2_000, 4_000, 8_000, 15_000, 30_000];

/// The fixed reply sizes: connect = action+txn+connection_id, announce = action+txn+interval+
/// leechers+seeders before the compact peers.
const CONNECT_REPLY_LEN: usize = 16;
const ANNOUNCE_REPLY_MIN_LEN: usize = 20;
/// Sanity cap for one datagram read (a full 16 KiB reply is ~2700 peers; beyond that a tracker
/// is misbehaving and the honest error says so).
const MAX_DATAGRAM: usize = 16384;

/// What a successful UDP announce returned — the swarm state plus the compact peers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UdpAnnounceReply {
    pub transaction_id: u32,
    /// Seconds the tracker asks us to wait before the next announce.
    pub interval: u32,
    pub leechers: u32,
    pub seeders: u32,
    /// Compact 6-byte IPv4 entries decoded from the reply's peers section.
    pub peers: Vec<SocketAddr>,
}

/// `tracker.example:6881` or `1.2.3.4:6881` → the first resolved `SocketAddr`, for the engine
/// path that stores tracker URLs as strings.
/// Builds an action-2 scrape datagram: connection_id, action, transaction_id,
/// then the infohash list (order defines the reply order).
pub fn build_scrape(
    connection_id: u64,
    transaction_id: u32,
    infohashes: &[[u8; 20]],
) -> Result<Vec<u8>, String> {
    if infohashes.is_empty() {
        return Err("scrape needs at least one infohash".into());
    }
    if infohashes.len() > SCRAPE_MAX_INFOHASHES {
        return Err(format!(
            "scrape carries {} infohashes, BEP 15's datagram ceiling is {SCRAPE_MAX_INFOHASHES}",
            infohashes.len()
        ));
    }
    let mut out = Vec::with_capacity(16 + 20 * infohashes.len());
    out.extend_from_slice(&connection_id.to_be_bytes());
    out.extend_from_slice(&ACTION_SCRAPE.to_be_bytes());
    out.extend_from_slice(&transaction_id.to_be_bytes());
    for ih in infohashes {
        out.extend_from_slice(ih);
    }
    Ok(out)
}

/// Parses an action-2 scrape reply: action, transaction, then 12-byte entries
/// (seeders, completed, leechers — each u32 BE) in request order.
pub fn parse_scrape_reply(
    bytes: &[u8],
    expected_transaction_id: u32,
    requested: usize,
) -> Result<Vec<ScrapeEntry>, String> {
    if let Some(message) = error_reply_message(bytes) {
        return Err(format!("tracker refused the scrape: {message}"));
    }
    let min_len = 8 + 12 * requested;
    if bytes.len() < min_len {
        return Err(format!(
            "the scrape reply is {} bytes, {} entries need at least {min_len}",
            bytes.len(),
            requested
        ));
    }
    let action = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if action != ACTION_SCRAPE {
        return Err(format!(
            "the scrape reply has action {action}, expected {ACTION_SCRAPE}"
        ));
    }
    let transaction = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if transaction != expected_transaction_id {
        return Err(format!(
            "the scrape reply answers a different transaction ({transaction:#010x}, expected              {expected_transaction_id:#010x})"
        ));
    }
    let mut out = Vec::with_capacity(requested);
    for i in 0..requested {
        let base = 8 + 12 * i;
        let word = |k: usize| {
            u32::from_be_bytes([
                bytes[base + k],
                bytes[base + k + 1],
                bytes[base + k + 2],
                bytes[base + k + 3],
            ])
        };
        out.push(ScrapeEntry {
            seeders: word(0),
            completed: word(4),
            leechers: word(8),
        });
    }
    Ok(out)
}

/// The client-side scrape: connect, then scrape, over the same backoff ladder the
/// announce uses. The reply order matches the request order (BEP 15).
pub fn scrape_udp(
    sock: &UdpSocket,
    tracker_addr: SocketAddr,
    infohashes: &[[u8; 20]],
    backoff_ms: &[u64],
) -> Result<Vec<ScrapeEntry>, String> {
    // validate the request shape up front (empty/too-many infohashes refuse
    // before a single datagram leaves)
    build_scrape(0, 0, infohashes)?;
    let connection_id = transact(
        sock,
        tracker_addr,
        "connect",
        &|transaction| build_connect(transaction).to_vec(),
        &|bytes, transaction| parse_connect_reply(bytes, transaction),
        backoff_ms,
    )?;
    transact(
        sock,
        tracker_addr,
        "scrape",
        &|transaction| {
            build_scrape(connection_id, transaction, infohashes).unwrap_or_else(|_| Vec::new())
        },
        &|bytes, transaction| parse_scrape_reply(bytes, transaction, infohashes.len()),
        backoff_ms,
    )
}

pub fn resolve_tracker(host: &str) -> Result<SocketAddr, String> {
    host.to_socket_addrs()
        .map_err(|error| format!("tracker address '{host}' does not resolve: {error}"))?
        .next()
        .ok_or_else(|| format!("tracker address '{host}' resolved to no socket address"))
}

/// Builds the 16-byte connect request: magic (8) + action 0 (4) + transaction id (4).
pub fn build_connect(transaction_id: u32) -> [u8; 16] {
    let mut out = [0u8; 16];
    out[..8].copy_from_slice(&MAGIC_CONNECTION_ID.to_be_bytes());
    out[8..12].copy_from_slice(&ACTION_CONNECT.to_be_bytes());
    out[12..16].copy_from_slice(&transaction_id.to_be_bytes());
    out
}

/// Parses the 16-byte connect reply into the leased `connection_id`.
pub fn parse_connect_reply(bytes: &[u8], expected_transaction_id: u32) -> Result<u64, String> {
    if let Some(message) = error_reply_message(bytes) {
        return Err(format!("tracker refused the connect: {message}"));
    }
    if bytes.len() < CONNECT_REPLY_LEN {
        return Err(format!(
            "the connect reply is {} bytes, BEP 15 needs {CONNECT_REPLY_LEN}",
            bytes.len()
        ));
    }
    let action = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if action != ACTION_CONNECT {
        return Err(format!(
            "the connect reply has action {action}, expected {ACTION_CONNECT}"
        ));
    }
    let transaction = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if transaction != expected_transaction_id {
        return Err(format!(
            "the connect reply answers a different transaction ({transaction:#010x}, expected \
             {expected_transaction_id:#010x})"
        ));
    }
    let mut id_bytes = [0u8; 8];
    id_bytes.copy_from_slice(&bytes[8..16]);
    Ok(u64::from_be_bytes(id_bytes))
}

/// Builds the 98-byte announce request (BEP 15, network byte order): connection_id (8),
/// action 1 (4), transaction_id (4), info_hash (20), peer_id (20), downloaded (8), left (8),
/// uploaded (8), event (4), ip (4, 0 = the tracker sees our source address), key (4),
/// num_want (4, signed; -1 = as many as possible), port (2).
#[allow(clippy::too_many_arguments)]
pub fn build_announce(
    connection_id: u64,
    transaction_id: u32,
    infohash: &[u8; 20],
    peer_id: &[u8; 20],
    downloaded: u64,
    left: u64,
    uploaded: u64,
    event: u32,
    ip: u32,
    key: u32,
    num_want: i32,
    port: u16,
) -> [u8; 98] {
    let mut out = [0u8; 98];
    out[..8].copy_from_slice(&connection_id.to_be_bytes());
    out[8..12].copy_from_slice(&ACTION_ANNOUNCE.to_be_bytes());
    out[12..16].copy_from_slice(&transaction_id.to_be_bytes());
    out[16..36].copy_from_slice(infohash);
    out[36..56].copy_from_slice(peer_id);
    out[56..64].copy_from_slice(&downloaded.to_be_bytes());
    out[64..72].copy_from_slice(&left.to_be_bytes());
    out[72..80].copy_from_slice(&uploaded.to_be_bytes());
    out[80..84].copy_from_slice(&event.to_be_bytes());
    out[84..88].copy_from_slice(&ip.to_be_bytes());
    out[88..92].copy_from_slice(&key.to_be_bytes());
    out[92..96].copy_from_slice(&num_want.to_be_bytes());
    out[96..98].copy_from_slice(&port.to_be_bytes());
    out
}

/// The message of an action-3 error reply, when `bytes` is one.
fn error_reply_message(bytes: &[u8]) -> Option<String> {
    if bytes.len() >= 8
        && u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) == ACTION_ERROR
    {
        Some(String::from_utf8_lossy(&bytes[8..]).into_owned())
    } else {
        None
    }
}

/// The address family of an announce reply's compact peer list. BEP 15 keeps the family of the
/// announce the reply answers: an IPv4 announce gets 6-byte entries, an IPv6 announce 18-byte
/// ones. It is never guessed from the reply's length, because 18 is a multiple of 6 and a guess
/// there turns one IPv6 peer into three meaningless IPv4 ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerFamily {
    V4,
    V6,
}

impl PeerFamily {
    /// The family a reply from `tracker` carries: the one the announce was sent in.
    pub fn of(tracker: SocketAddr) -> Self {
        if tracker.is_ipv6() {
            Self::V6
        } else {
            Self::V4
        }
    }

    /// Bytes per compact peer entry: 4 address + 2 port for IPv4 (BEP 23), 16 + 2 for IPv6.
    fn entry_len(self) -> usize {
        match self {
            Self::V4 => 6,
            Self::V6 => 18,
        }
    }
}

/// Parses an announce reply whose peers are IPv4 compact entries: action 1, matching
/// transaction, interval/leechers/seeders, then 6-byte peers. Anything else — refusals, short
/// replies, wrong actions, peers that are not a whole number of entries — is an explicit error.
pub fn parse_announce_reply(
    bytes: &[u8],
    expected_transaction_id: u32,
) -> Result<UdpAnnounceReply, String> {
    parse_announce_reply_in(bytes, expected_transaction_id, PeerFamily::V4)
}

/// [`parse_announce_reply`] for a named family: a tracker reached over IPv6 answers with
/// 18-byte entries (16-byte address + port), the same layout BEP 7 uses for `peers6`.
pub fn parse_announce_reply_in(
    bytes: &[u8],
    expected_transaction_id: u32,
    family: PeerFamily,
) -> Result<UdpAnnounceReply, String> {
    if let Some(message) = error_reply_message(bytes) {
        return Err(format!("tracker refused the announce: {message}"));
    }
    if bytes.len() < ANNOUNCE_REPLY_MIN_LEN {
        return Err(format!(
            "the announce reply is {} bytes, BEP 15 needs at least {ANNOUNCE_REPLY_MIN_LEN}",
            bytes.len()
        ));
    }
    let action = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if action != ACTION_ANNOUNCE {
        if action == ACTION_SCRAPE {
            return Err(
                "the tracker answered with a scrape reply (action 2) instead of an announce — scrape_udp() is the scrape path".into(),
            );
        }
        return Err(format!(
            "the announce reply has action {action}, expected {ACTION_ANNOUNCE}"
        ));
    }
    let transaction = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if transaction != expected_transaction_id {
        return Err(format!(
            "the announce reply answers a different transaction ({transaction:#010x}, expected \
             {expected_transaction_id:#010x})"
        ));
    }
    let field = |offset: usize| {
        u32::from_be_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ])
    };
    let peers_raw = &bytes[ANNOUNCE_REPLY_MIN_LEN..];
    let peers = compact_tracker_peers(peers_raw, family)?;
    Ok(UdpAnnounceReply {
        transaction_id: transaction,
        interval: field(8),
        leechers: field(12),
        seeders: field(16),
        peers,
    })
}

/// Decodes the reply's peers section: 4-byte IPv4 address + 2-byte big-endian port per entry,
/// or 16-byte IPv6 address + port when the announce went out over IPv6.
fn compact_tracker_peers(raw: &[u8], family: PeerFamily) -> Result<Vec<SocketAddr>, String> {
    let entry = family.entry_len();
    if !raw.len().is_multiple_of(entry) {
        let name = match family {
            PeerFamily::V4 => "IPv4",
            PeerFamily::V6 => "IPv6",
        };
        return Err(format!(
            "the announce reply's peers section has {} bytes, which is not a multiple of {entry} \
             ({entry}-byte compact {name} peers)",
            raw.len()
        ));
    }
    let mut peers = Vec::with_capacity(raw.len() / entry);
    for chunk in raw.chunks_exact(entry) {
        let ip = match family {
            PeerFamily::V4 => IpAddr::V4(Ipv4Addr::new(chunk[0], chunk[1], chunk[2], chunk[3])),
            PeerFamily::V6 => {
                let mut octets = [0u8; 16];
                octets.copy_from_slice(&chunk[..16]);
                IpAddr::V6(Ipv6Addr::from(octets))
            }
        };
        peers.push(SocketAddr::new(
            ip,
            u16::from_be_bytes([chunk[entry - 2], chunk[entry - 1]]),
        ));
    }
    Ok(peers)
}

/// One BEP 15 transaction with the full backoff ladder: for each table entry the request is
/// (re)sent and waited for. Refusals (action 3) fail immediately — the tracker spoke; garbled
/// or stale datagrams are recorded and the window keeps waiting; timeouts move to the next rung.
fn transact<T>(
    sock: &UdpSocket,
    tracker: SocketAddr,
    step: &str,
    build: DatagramBuild<'_>,
    parse: DatagramParse<'_, T>,
    backoff_ms: &[u64],
) -> Result<T, String> {
    if backoff_ms.is_empty() {
        return Err("the BEP 15 retry table is empty — refusing to send a datagram that can never be retried".into());
    }
    let mut last_note = String::from("no datagram was ever received");
    for (attempt, &wait) in backoff_ms.iter().enumerate() {
        let transaction: u32 = rand::random();
        let request = build(transaction);
        if let Err(error) = sock.send_to(&request, tracker) {
            return Err(format!("UDP tracker send to {tracker} failed: {error}"));
        }
        let deadline = Instant::now() + Duration::from_millis(wait.max(1));
        // garbled/stale datagrams seen during this attempt — the most honest thing to report
        // when the window finally closes
        let mut attempt_note: Option<String> = None;
        loop {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .unwrap_or(Duration::ZERO);
            if remaining.is_zero() {
                last_note = attempt_note.unwrap_or_else(|| {
                    format!(
                        "attempt {}/{} timed out after {wait} ms",
                        attempt + 1,
                        backoff_ms.len()
                    )
                });
                break;
            }
            if sock.set_read_timeout(Some(remaining)).is_err() {
                return Err("UDP tracker socket timeout could not be set".into());
            }
            let mut buffer = vec![0u8; MAX_DATAGRAM];
            match sock.recv_from(&mut buffer) {
                Ok((size, from)) => {
                    if from != tracker {
                        // a datagram from somewhere else is not the tracker's answer
                        attempt_note = Some(format!(
                            "a datagram arrived from {from}, not the tracker {tracker}"
                        ));
                        continue;
                    }
                    match parse(&buffer[..size], transaction) {
                        Ok(value) => return Ok(value),
                        Err(error) => {
                            if error.starts_with("tracker refused") {
                                return Err(error); // the tracker spoke: fail fast, honestly
                            }
                            // stale or garbled datagram: record it and keep waiting in-window
                            attempt_note = Some(error);
                            continue;
                        }
                    }
                }
                Err(_) => {
                    last_note = attempt_note.unwrap_or_else(|| {
                        format!(
                            "attempt {}/{} timed out after {wait} ms",
                            attempt + 1,
                            backoff_ms.len()
                        )
                    });
                    break;
                }
            }
        }
    }
    Err(format!(
        "the UDP tracker {tracker} did not answer the {step} after {} attempt(s); last: {last_note}",
        backoff_ms.len()
    ))
}

/// Full BEP 15 announce against `tracker_addr` over an existing (typically bound-ephemeral)
/// UDP socket: connect with retries, then announce with retries. The socket's read timeout is
/// managed here and left set afterwards (documented side effect). `event` must be one of the
/// `EVENT_*` codes; the backoff table is the caller's honesty about how long it is willing to wait.
#[allow(clippy::too_many_arguments)]
pub fn announce_udp(
    sock: &UdpSocket,
    tracker_addr: SocketAddr,
    infohash: &[u8; 20],
    peer_id: &[u8; 20],
    downloaded: u64,
    left: u64,
    uploaded: u64,
    event: u32,
    key: u32,
    num_want: i32,
    port: u16,
    backoff_ms: &[u64],
) -> Result<UdpAnnounceReply, String> {
    if event > EVENT_STOPPED {
        return Err(format!(
            "unknown announce event {event} (BEP 15 defines {EVENT_NONE}..={EVENT_STOPPED})"
        ));
    }
    // The socket decides the family of the datagram, and BEP 15 has no way to ask a tracker for
    // the other family: an IPv4 socket aimed at an IPv6 tracker fails inside send_to with a
    // kernel error nobody can act on. Refuse it here, with the fix in the message.
    if let Ok(local) = sock.local_addr() {
        if local.is_ipv4() && tracker_addr.is_ipv6() {
            return Err(format!(
                "the announce socket is bound to {local}, so it cannot reach the IPv6 tracker \
                 {tracker_addr} — bind it to the tracker's own family ([::]:0 for an IPv6 tracker)"
            ));
        }
    }
    let family = PeerFamily::of(tracker_addr);
    let connection_id = transact(
        sock,
        tracker_addr,
        "connect",
        &|transaction| build_connect(transaction).to_vec(),
        &|bytes, transaction| parse_connect_reply(bytes, transaction),
        backoff_ms,
    )?;
    transact(
        sock,
        tracker_addr,
        "announce",
        &|transaction| {
            build_announce(
                connection_id,
                transaction,
                infohash,
                peer_id,
                downloaded,
                left,
                uploaded,
                event,
                0, // ip: BEP 15's field is IPv4-only, so an IPv6 announce carries 0 and the
                // tracker reads the source address of the datagram
                key,
                num_want,
                port,
            )
            .to_vec()
        },
        &|bytes, transaction| parse_announce_reply_in(bytes, transaction, family),
        backoff_ms,
    )
}

/// The production-path convenience: the full BEP 15 ladder ([`BEP15_BACKOFF_MS`]) as the
/// retry table. Tests and impatient callers pass their own shorter table to [`announce_udp`].
#[allow(clippy::too_many_arguments)]
pub fn announce_udp_default(
    sock: &UdpSocket,
    tracker_addr: SocketAddr,
    infohash: &[u8; 20],
    peer_id: &[u8; 20],
    downloaded: u64,
    left: u64,
    uploaded: u64,
    event: u32,
    key: u32,
    num_want: i32,
    port: u16,
) -> Result<UdpAnnounceReply, String> {
    announce_udp(
        sock,
        tracker_addr,
        infohash,
        peer_id,
        downloaded,
        left,
        uploaded,
        event,
        key,
        num_want,
        port,
        &BEP15_BACKOFF_MS,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    const INFOHASH: [u8; 20] = [0x08; 20];
    const PEER_ID: [u8; 20] = *b"-AF72-TEST-000000000";
    const LEASED_CONNECTION_ID: u64 = 0x1122_3344_5566_7788;

    /// What the mock recorded, so the *test thread* can assert on the request bytes the
    /// client really put on the wire (panics in the mock thread would not fail the test).
    type Captured = Arc<Mutex<Option<Vec<u8>>>>;

    #[derive(Clone, Copy, PartialEq)]
    enum Mock {
        /// Honest two-step tracker.
        Honest,
        /// Drops the first connect request, answers everything else.
        DropFirstConnect,
        /// Replies action 3 + message to the announce.
        Refuse(&'static str),
    }

    fn spawn_mock_tracker(behavior: Mock) -> (SocketAddr, Captured, Captured) {
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = sock.local_addr().unwrap();
        sock.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let connect_capture: Captured = Arc::new(Mutex::new(None));
        let announce_capture: Captured = Arc::new(Mutex::new(None));
        let connect_in = connect_capture.clone();
        let announce_in = announce_capture.clone();
        std::thread::spawn(move || {
            let mut buffer = vec![0u8; 2048];
            let mut dropped_first = false;
            for _ in 0..8 {
                let (size, from) = match sock.recv_from(&mut buffer) {
                    Ok(value) => value,
                    Err(_) => break,
                };
                let bytes = &buffer[..size];
                if bytes.len() == 16
                    && u64::from_be_bytes([
                        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6],
                        bytes[7],
                    ]) == MAGIC_CONNECTION_ID
                {
                    *connect_in.lock().unwrap() = Some(bytes.to_vec());
                    if behavior == Mock::DropFirstConnect && !dropped_first {
                        dropped_first = true;
                        continue;
                    }
                    let mut reply = vec![0u8; 16];
                    reply[..4].copy_from_slice(&ACTION_CONNECT.to_be_bytes());
                    reply[4..8].copy_from_slice(&bytes[12..16]);
                    reply[8..16].copy_from_slice(&LEASED_CONNECTION_ID.to_be_bytes());
                    let _ = sock.send_to(&reply, from);
                } else if bytes.len() == 98
                    && u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]])
                        == ACTION_ANNOUNCE
                {
                    *announce_in.lock().unwrap() = Some(bytes.to_vec());
                    if let Mock::Refuse(message) = behavior {
                        let mut reply = vec![0u8; 8];
                        reply[..4].copy_from_slice(&ACTION_ERROR.to_be_bytes());
                        reply[4..8].copy_from_slice(&bytes[12..16]);
                        reply.extend_from_slice(message.as_bytes());
                        let _ = sock.send_to(&reply, from);
                        continue;
                    }
                    let mut reply = Vec::with_capacity(ANNOUNCE_REPLY_MIN_LEN + 12);
                    reply.extend_from_slice(&ACTION_ANNOUNCE.to_be_bytes());
                    reply.extend_from_slice(&bytes[12..16]); // echo the transaction id
                    reply.extend_from_slice(&30u32.to_be_bytes()); // interval
                    reply.extend_from_slice(&7u32.to_be_bytes()); // leechers
                    reply.extend_from_slice(&3u32.to_be_bytes()); // seeders
                    reply.extend_from_slice(&[127, 0, 0, 1, 0x9C, 0x40]); // 127.0.0.1:40000
                    reply.extend_from_slice(&[10, 0, 0, 1, 0x1A, 0xE1]); // 10.0.0.1:6881
                    let _ = sock.send_to(&reply, from);
                }
            }
        });
        (addr, connect_capture, announce_capture)
    }

    fn short_backoff() -> Vec<u64> {
        vec![50, 100, 200]
    }

    #[test]
    fn scrape_build_and_parse_shape_checks() {
        // empty request refused before any datagram leaves
        assert!(build_scrape(1, 2, &[]).is_err());
        let ih = [[7u8; 20]; 75];
        assert!(build_scrape(1, 2, &ih).is_err());
        // a well-formed request is 16 + 20*n bytes
        let good = build_scrape(1, 9, &[[5u8; 20]]).unwrap();
        assert_eq!(good.len(), 36);
        // a truncated reply (8 header + 8 of the 12 entry bytes) refuses
        let mut reply = vec![0u8; 16];
        reply[..4].copy_from_slice(&ACTION_SCRAPE.to_be_bytes());
        reply[4..8].copy_from_slice(&9u32.to_be_bytes());
        assert!(parse_scrape_reply(&reply, 9, 1).is_err(), "16 bytes < 8+12");
        reply.extend_from_slice(&[0u8; 4]);
        reply[8..12].copy_from_slice(&1u32.to_be_bytes());
        let entries = parse_scrape_reply(&reply, 9, 1).unwrap();
        assert_eq!(entries[0].seeders, 1);
        // a wrong transaction id refuses
        assert!(parse_scrape_reply(&reply, 10, 1).is_err());
    }

    #[test]
    fn scrape_udp_reads_seeders_completed_leechers_from_a_loopback_tracker() {
        // a minimal two-step tracker: connect lease, then scrape entries in order
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = sock.local_addr().unwrap();
        sock.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let handle = std::thread::spawn(move || {
            let buf = &mut [0u8; 2048];
            // step 1: connect
            let (size, from) = sock.recv_from(buf).unwrap();
            let req = &buf[..size];
            assert_eq!(
                u32::from_be_bytes([req[8], req[9], req[10], req[11]]),
                ACTION_CONNECT
            );
            let mut reply = vec![0u8; 16];
            reply[..4].copy_from_slice(&ACTION_CONNECT.to_be_bytes());
            reply[4..8].copy_from_slice(&req[12..16]);
            reply[8..16].copy_from_slice(&LEASED_CONNECTION_ID.to_be_bytes());
            sock.send_to(&reply, from).unwrap();
            // step 2: scrape
            let (size, from) = sock.recv_from(buf).unwrap();
            let req = &buf[..size];
            assert_eq!(
                u32::from_be_bytes([req[8], req[9], req[10], req[11]]),
                ACTION_SCRAPE
            );
            assert_eq!(req.len(), 16 + 20);
            let txn = u32::from_be_bytes([req[12], req[13], req[14], req[15]]);
            let mut reply = vec![0u8; 8 + 12];
            reply[..4].copy_from_slice(&ACTION_SCRAPE.to_be_bytes());
            reply[4..8].copy_from_slice(&txn.to_be_bytes());
            reply[8..12].copy_from_slice(&3u32.to_be_bytes()); // seeders
            reply[12..16].copy_from_slice(&11u32.to_be_bytes()); // completed
            reply[16..20].copy_from_slice(&7u32.to_be_bytes()); // leechers
            sock.send_to(&reply, from).unwrap();
        });
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        let entries = scrape_udp(&client, addr, &[INFOHASH], &short_backoff()).unwrap();
        handle.join().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0],
            ScrapeEntry {
                seeders: 3,
                completed: 11,
                leechers: 7
            }
        );
    }

    #[test]
    fn announce_udp_succeeds_against_a_loopback_tracker() {
        let (addr, connect_capture, announce_capture) = spawn_mock_tracker(Mock::Honest);
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let reply = announce_udp(
            &sock,
            addr,
            &INFOHASH,
            &PEER_ID,
            1024, // downloaded
            4096, // left
            2048, // uploaded
            EVENT_STARTED,
            0xDEAD_BEEF,
            -1,    // num_want
            51413, // port
            &short_backoff(),
        )
        .expect("the loopback tracker answers both steps");

        // the echoed transaction id must be the one our announce request carried (random,
        // so the check compares against the capture, never against a guess)
        let announce_sent = announce_capture
            .lock()
            .unwrap()
            .clone()
            .expect("an announce request arrived");
        let sent_txn = u32::from_be_bytes([
            announce_sent[12],
            announce_sent[13],
            announce_sent[14],
            announce_sent[15],
        ]);
        assert_eq!(reply.transaction_id, sent_txn);
        assert_eq!(reply.interval, 30);
        assert_eq!(reply.leechers, 7);
        assert_eq!(reply.seeders, 3);
        assert_eq!(
            reply.peers,
            vec![
                SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 40000),
                SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 6881),
            ]
        );

        // the request bytes the mock really received, asserted here in the test thread
        let connect = connect_capture
            .lock()
            .unwrap()
            .clone()
            .expect("a connect request arrived");
        assert_eq!(connect.len(), 16);
        assert_eq!(
            u64::from_be_bytes([
                connect[0], connect[1], connect[2], connect[3], connect[4], connect[5], connect[6],
                connect[7]
            ]),
            MAGIC_CONNECTION_ID
        );
        let announce = announce_sent;
        assert_eq!(announce.len(), 98);
        assert_eq!(
            u64::from_be_bytes([
                announce[0],
                announce[1],
                announce[2],
                announce[3],
                announce[4],
                announce[5],
                announce[6],
                announce[7]
            ]),
            LEASED_CONNECTION_ID
        );
        assert_eq!(
            u32::from_be_bytes([announce[8], announce[9], announce[10], announce[11]]),
            ACTION_ANNOUNCE
        );
        assert_eq!(&announce[16..36], &INFOHASH);
        assert_eq!(&announce[36..56], &PEER_ID);
        assert_eq!(
            u64::from_be_bytes([
                announce[56],
                announce[57],
                announce[58],
                announce[59],
                announce[60],
                announce[61],
                announce[62],
                announce[63]
            ]),
            1024
        );
        assert_eq!(
            u64::from_be_bytes([
                announce[64],
                announce[65],
                announce[66],
                announce[67],
                announce[68],
                announce[69],
                announce[70],
                announce[71]
            ]),
            4096
        );
        assert_eq!(
            u64::from_be_bytes([
                announce[72],
                announce[73],
                announce[74],
                announce[75],
                announce[76],
                announce[77],
                announce[78],
                announce[79]
            ]),
            2048
        );
        assert_eq!(
            u32::from_be_bytes([announce[80], announce[81], announce[82], announce[83]]),
            EVENT_STARTED
        );
        assert_eq!(
            u32::from_be_bytes([announce[84], announce[85], announce[86], announce[87]]),
            0
        );
        assert_eq!(
            u32::from_be_bytes([announce[88], announce[89], announce[90], announce[91]]),
            0xDEAD_BEEF
        );
        assert_eq!(
            i32::from_be_bytes([announce[92], announce[93], announce[94], announce[95]]),
            -1
        );
        assert_eq!(u16::from_be_bytes([announce[96], announce[97]]), 51413);
        println!(
            "UDP-TRACKER raw numbers: mock_port={} bytes: connect {}+{}, announce {}+{} (reply carried {} peers)",
            addr.port(),
            connect.len(),
            16,
            announce.len(),
            ANNOUNCE_REPLY_MIN_LEN + 12,
            reply.peers.len()
        );
    }

    #[test]
    fn connect_retries_survive_a_dropped_datagram() {
        let (addr, connect_capture, _) = spawn_mock_tracker(Mock::DropFirstConnect);
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let reply = announce_udp(
            &sock,
            addr,
            &INFOHASH,
            &PEER_ID,
            0,
            100,
            0,
            EVENT_STARTED,
            1,
            -1,
            51413,
            &short_backoff(),
        )
        .expect("the second connect attempt is answered");
        assert_eq!(reply.seeders, 3);
        // exactly one connect was captured → the first one was dropped, the second answered
        let _ = connect_capture
            .lock()
            .unwrap()
            .clone()
            .expect("the retried connect arrived");
    }

    #[test]
    fn a_silent_tracker_is_an_honest_error() {
        // a real bound socket that never reads and never answers — pure timeouts
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = silent.local_addr().unwrap();
        let error = announce_udp(
            &sock,
            addr,
            &INFOHASH,
            &PEER_ID,
            0,
            0,
            0,
            EVENT_NONE,
            0,
            -1,
            51413,
            &[20, 40, 60],
        )
        .expect_err("silence is never an announce");
        assert!(error.contains("did not answer the connect"), "{error}");
        assert!(error.contains("after 3 attempt"), "{error}");
    }

    #[test]
    fn a_tracker_refusal_is_reported_with_its_message() {
        let (addr, _, _) = spawn_mock_tracker(Mock::Refuse("announce flood banned"));
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let error = announce_udp(
            &sock,
            addr,
            &INFOHASH,
            &PEER_ID,
            0,
            0,
            0,
            EVENT_STARTED,
            0,
            -1,
            51413,
            &short_backoff(),
        )
        .expect_err("an action-3 reply is a refusal");
        assert!(error.contains("tracker refused the announce"), "{error}");
        assert!(error.contains("announce flood banned"), "{error}");
    }

    #[test]
    fn the_announce_reply_parses_structurally() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&ACTION_ANNOUNCE.to_be_bytes());
        bytes.extend_from_slice(&0x0102_0304u32.to_be_bytes());
        bytes.extend_from_slice(&1800u32.to_be_bytes());
        bytes.extend_from_slice(&5u32.to_be_bytes());
        bytes.extend_from_slice(&9u32.to_be_bytes());
        bytes.extend_from_slice(&[1, 2, 3, 4, 0, 80, 10, 0, 0, 2, 0x1F, 0x90]);
        let reply = parse_announce_reply(&bytes, 0x0102_0304).unwrap();
        assert_eq!(reply.interval, 1800);
        assert_eq!(reply.leechers, 5);
        assert_eq!(reply.seeders, 9);
        assert_eq!(
            reply.peers,
            vec![
                SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 2, 3, 4)), 80),
                SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2)), 8080),
            ]
        );
        // an empty swarm is honest: exactly the 20-byte header, zero peers
        let empty = parse_announce_reply(&bytes[..20], 0x0102_0304).unwrap();
        assert!(empty.peers.is_empty());

        // refusals, wrong transaction, wrong action, broken peers section
        let mut refusal_bytes = Vec::new();
        refusal_bytes.extend_from_slice(&ACTION_ERROR.to_be_bytes());
        refusal_bytes.extend_from_slice(&0x0102_0304u32.to_be_bytes());
        refusal_bytes.extend_from_slice(b"banned");
        assert!(parse_announce_reply(&refusal_bytes, 0x0102_0304)
            .unwrap_err()
            .contains("banned"));
        assert!(parse_announce_reply(&bytes, 0x9999_9999)
            .unwrap_err()
            .contains("different transaction"));
        let mut wrong_action = Vec::new();
        wrong_action.extend_from_slice(&2u32.to_be_bytes());
        wrong_action.extend_from_slice(&0x0102_0304u32.to_be_bytes());
        wrong_action.extend_from_slice(&[0u8; 12]);
        assert!(parse_announce_reply(&wrong_action, 0x0102_0304)
            .unwrap_err()
            .contains("action 2"));
        let bad_peers = [bytes.as_slice(), &[0u8; 3]].concat();
        assert!(parse_announce_reply(&bad_peers, 0x0102_0304)
            .unwrap_err()
            .contains("multiple of 6"));
        assert!(parse_announce_reply(&bytes[..8], 0x0102_0304)
            .unwrap_err()
            .contains("at least 20"));
    }

    #[test]
    fn build_announce_is_98_bytes_with_network_byte_order() {
        let bytes = build_announce(
            MAGIC_CONNECTION_ID,
            0x0102_0304,
            &INFOHASH,
            &PEER_ID,
            10,
            20,
            30,
            EVENT_COMPLETED,
            0,
            7,
            -1,
            51413,
        );
        assert_eq!(bytes.len(), 98);
        assert_eq!(
            u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
            ACTION_ANNOUNCE
        );
        assert_eq!(
            u32::from_be_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]),
            EVENT_COMPLETED
        );
        assert_eq!(
            u32::from_be_bytes([bytes[88], bytes[89], bytes[90], bytes[91]]),
            7
        );
        assert_eq!(
            u32::from_be_bytes([bytes[92], bytes[93], bytes[94], bytes[95]]),
            0xFFFF_FFFF
        );
        assert_eq!(u16::from_be_bytes([bytes[96], bytes[97]]), 51413);
        // the connect request is exactly magic + action + transaction
        let connect = build_connect(0x0102_0304);
        assert_eq!(connect.len(), 16);
        assert_eq!(
            u32::from_be_bytes([connect[8], connect[9], connect[10], connect[11]]),
            ACTION_CONNECT
        );
    }

    #[test]
    fn an_unknown_event_is_refused_before_any_datagram() {
        let (addr, _, _) = spawn_mock_tracker(Mock::Honest);
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let error = announce_udp(
            &sock,
            addr,
            &INFOHASH,
            &PEER_ID,
            0,
            0,
            0,
            99,
            0,
            -1,
            51413,
            &short_backoff(),
        )
        .expect_err("event 99 is not a BEP 15 event");
        assert!(error.contains("unknown announce event 99"), "{error}");
    }

    #[test]
    fn an_ipv6_announce_reply_is_read_as_eighteen_byte_peers() {
        let mut reply = Vec::new();
        reply.extend_from_slice(&ACTION_ANNOUNCE.to_be_bytes());
        reply.extend_from_slice(&0xABCD_1234u32.to_be_bytes());
        reply.extend_from_slice(&1800u32.to_be_bytes()); // interval
        reply.extend_from_slice(&2u32.to_be_bytes()); // leechers
        reply.extend_from_slice(&5u32.to_be_bytes()); // seeders
        let mut loopback = [0u8; 16];
        loopback[15] = 1; // ::1
        reply.extend_from_slice(&loopback);
        reply.extend_from_slice(&51413u16.to_be_bytes());
        let mut documentation = [0u8; 16];
        documentation[0] = 0x20;
        documentation[1] = 0x01;
        documentation[2] = 0x0d;
        documentation[3] = 0xb8;
        documentation[15] = 1; // 2001:db8::1
        reply.extend_from_slice(&documentation);
        reply.extend_from_slice(&6881u16.to_be_bytes());

        let parsed = parse_announce_reply_in(&reply, 0xABCD_1234, PeerFamily::V6).unwrap();
        assert_eq!(parsed.interval, 1800);
        assert_eq!(parsed.leechers, 2);
        assert_eq!(parsed.seeders, 5);
        assert_eq!(
            parsed.peers,
            vec![
                SocketAddr::from((Ipv6Addr::LOCALHOST, 51413)),
                SocketAddr::from((Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 1), 6881)),
            ]
        );
        // The same 36 bytes read as IPv4 are six meaningless peers: 18 is a multiple of 6, so
        // the family has to come from the announce that produced the reply.
        let as_v4 = parse_announce_reply(&reply, 0xABCD_1234).unwrap();
        assert_eq!(as_v4.peers.len(), 6);
        assert!(as_v4.peers.iter().all(|p| p.ip().is_ipv4()));
    }

    #[test]
    fn an_ipv6_peer_section_that_is_not_whole_entries_is_refused() {
        let mut reply = vec![0u8; ANNOUNCE_REPLY_MIN_LEN];
        reply[..4].copy_from_slice(&ACTION_ANNOUNCE.to_be_bytes());
        reply[4..8].copy_from_slice(&7u32.to_be_bytes());
        reply.extend_from_slice(&[0u8; 17]);
        let error = parse_announce_reply_in(&reply, 7, PeerFamily::V6).unwrap_err();
        assert!(error.contains("not a multiple of 18"), "{error}");
        assert!(error.contains("IPv6"), "{error}");
    }

    #[test]
    fn announce_udp_reaches_an_ipv6_loopback_tracker_and_reads_its_peers() {
        let sock = UdpSocket::bind("[::1]:0").unwrap();
        let addr = sock.local_addr().unwrap();
        assert!(addr.is_ipv6(), "the mock tracker itself has to be IPv6");
        sock.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let handle = std::thread::spawn(move || {
            let buf = &mut [0u8; 2048];
            // step 1: connect
            let (size, from) = sock.recv_from(buf).unwrap();
            let req = &buf[..size];
            assert_eq!(req.len(), 16);
            let mut reply = vec![0u8; 16];
            reply[..4].copy_from_slice(&ACTION_CONNECT.to_be_bytes());
            reply[4..8].copy_from_slice(&req[12..16]);
            reply[8..16].copy_from_slice(&LEASED_CONNECTION_ID.to_be_bytes());
            sock.send_to(&reply, from).unwrap();
            // step 2: announce — 98 bytes, same layout as over IPv4
            let (size, from) = sock.recv_from(buf).unwrap();
            let req = &buf[..size];
            assert_eq!(req.len(), 98);
            assert_eq!(
                u32::from_be_bytes([req[8], req[9], req[10], req[11]]),
                ACTION_ANNOUNCE
            );
            // BEP 15's `ip` field is IPv4-only, so an IPv6 announce leaves it zero and the
            // tracker reads the datagram's source address
            assert_eq!(u32::from_be_bytes([req[84], req[85], req[86], req[87]]), 0);
            let mut reply = Vec::new();
            reply.extend_from_slice(&ACTION_ANNOUNCE.to_be_bytes());
            reply.extend_from_slice(&req[12..16]);
            reply.extend_from_slice(&60u32.to_be_bytes()); // interval
            reply.extend_from_slice(&1u32.to_be_bytes()); // leechers
            reply.extend_from_slice(&2u32.to_be_bytes()); // seeders
            let mut peer = [0u8; 16];
            peer[15] = 1; // ::1
            reply.extend_from_slice(&peer);
            reply.extend_from_slice(&40000u16.to_be_bytes());
            sock.send_to(&reply, from).unwrap();
        });
        let client = UdpSocket::bind("[::]:0").unwrap();
        let reply = announce_udp(
            &client,
            addr,
            &INFOHASH,
            &PEER_ID,
            1024,
            4096,
            2048,
            EVENT_STARTED,
            0xABCD_EF01,
            -1,
            51413,
            &short_backoff(),
        )
        .expect("an IPv6 UDP tracker answers the same two-step protocol");
        handle.join().unwrap();
        assert_eq!(reply.interval, 60);
        assert_eq!(reply.leechers, 1);
        assert_eq!(reply.seeders, 2);
        assert_eq!(
            reply.peers,
            vec![SocketAddr::from((Ipv6Addr::LOCALHOST, 40000))]
        );
    }

    #[test]
    fn a_v4_socket_is_refused_before_it_announces_to_an_ipv6_tracker() {
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        let tracker: SocketAddr = "[::1]:6969".parse().unwrap();
        let error = announce_udp(
            &client,
            tracker,
            &INFOHASH,
            &PEER_ID,
            0,
            0,
            0,
            EVENT_STARTED,
            0,
            -1,
            51413,
            &short_backoff(),
        )
        .expect_err("an IPv4 socket cannot reach an IPv6 tracker");
        assert!(error.contains("cannot reach the IPv6 tracker"), "{error}");
        assert!(
            error.contains("[::]:0"),
            "the fix belongs in the message: {error}"
        );
    }
}
