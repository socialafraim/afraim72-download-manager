//! torrent_dht — Mainline DHT (BEP 5) peer discovery over UDP KRPC, no torrent crate (decision D6).
//!
//! Ported slice: the C# `TorrentJob.cs` magnet path needed a peer source when no tracker answers.
//! This module speaks the four KRPC queries (`ping`, `find_node`, `get_peers`, `announce_peer`)
//! over `std::net::UdpSocket`, decodes compact peers (6 bytes) and compact nodes (26/38 bytes),
//! and keeps the honest-bounded shape recorded in `RUST/DIFFERENCES.md` #45/#46: bootstrap routers
//! plus closer nodes seen in answers, a bounded probe set, and a Kademlia routing table (160
//! buckets of `k` nodes, indexed by the first bit an id differs from ours) that every reply feeds
//! and every lookup seeds from. [`DhtClient::refresh`] walks the stale buckets and
//! [`DhtClient::serve_once`] answers `ping`/`find_node`/`get_peers`/`announce_peer` from the
//! table, so the node can serve others as well as ask, and [`spawn_node`] runs that service on
//! its own thread with a bounded [`PeerStore`] behind it, so a served `get_peers` answers with
//! real peers instead of only a token. The engine's magnet path still drives its own client on
//! demand; it does not yet run a serving node of its own (DIFFERENCES #45). The bootstrap
//! routers can be overridden with
//! `AFRAIM72_DHT_BOOTSTRAP` (comma-separated `host:port`), which is how the gate points the
//! production path at a loopback node.
//!
//! Honesty rules: an offline network surfaces as an explicit error (`bootstrap` fails when no
//! router answers, `announce` fails when no router acknowledges), request builders and response
//! parsers are pure functions, and a reply field that cannot be decoded is skipped rather than
//! invented. Bencode **decoding** uses the documented `crate::torrent_meta` API only
//! (`parse` + `BValue`); the tiny encoder below is local because requests are written, not parsed.

use crate::torrent_meta::{parse, BValue};
use sha1::{Digest as _, Sha1};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Routers used when the caller passes no hints; `AFRAIM72_DHT_BOOTSTRAP` overrides them.
fn default_routers() -> Vec<String> {
    if let Ok(value) = std::env::var("AFRAIM72_DHT_BOOTSTRAP") {
        let list: Vec<String> = value
            .split(',')
            .map(str::trim)
            .filter(|hint| !hint.is_empty())
            .map(String::from)
            .collect();
        if !list.is_empty() {
            return list;
        }
    }
    vec![
        "router.bittorrent.com:6881".to_string(),
        "router.utorrent.com:6881".to_string(),
        "dht.transmissionbt.com:6881".to_string(),
    ]
}

// ── Bencode encoding (requests) ──────────────────────────────────────────────

/// A tiny value tree for the request encoder; dicts are written with keys sorted, as bencode
/// dictionaries must be (KRPC peers refuse unsorted ones).
enum Enc<'a> {
    Int(i64),
    Bytes(&'a [u8]),
    Dict(Vec<(&'a str, Enc<'a>)>),
    /// A bencoded list — what a `get_peers` answer carries its compact peers in.
    List(Vec<Enc<'a>>),
}

fn write_value(value: &Enc, out: &mut Vec<u8>) {
    match value {
        Enc::Int(v) => {
            out.push(b'i');
            out.extend_from_slice(v.to_string().as_bytes());
            out.push(b'e');
        }
        Enc::Bytes(bytes) => {
            out.extend_from_slice(bytes.len().to_string().as_bytes());
            out.push(b':');
            out.extend_from_slice(bytes);
        }
        Enc::Dict(entries) => {
            let mut sorted: Vec<&(&str, Enc)> = entries.iter().collect();
            sorted.sort_by_key(|(key, _)| key.as_bytes());
            out.push(b'd');
            for (key, value) in sorted {
                write_value(&Enc::Bytes(key.as_bytes()), out);
                write_value(value, out);
            }
            out.push(b'e');
        }
        Enc::List(items) => {
            out.push(b'l');
            for item in items {
                write_value(item, out);
            }
            out.push(b'e');
        }
    }
}

fn encode(value: &Enc) -> Vec<u8> {
    let mut out = Vec::new();
    write_value(value, &mut out);
    out
}

fn bencode_request(query: &str, transaction_id: u16, arguments: Vec<(&str, Enc)>) -> Vec<u8> {
    encode(&Enc::Dict(vec![
        ("a", Enc::Dict(arguments)),
        ("q", Enc::Bytes(query.as_bytes())),
        ("t", Enc::Bytes(&transaction_id.to_be_bytes())),
        ("y", Enc::Bytes(b"q")),
    ]))
}

/// BEP 5 `ping` query: `{"a": {"id": ..}, "q": "ping", "t": .., "y": "q"}`.
pub fn ping(transaction_id: u16, node_id: &[u8; 20]) -> Vec<u8> {
    bencode_request(
        "ping",
        transaction_id,
        vec![("id", Enc::Bytes(node_id.as_slice()))],
    )
}

/// BEP 5 `find_node` query: ask for nodes close to `target`.
pub fn find_node(transaction_id: u16, node_id: &[u8; 20], target: &[u8; 20]) -> Vec<u8> {
    bencode_request(
        "find_node",
        transaction_id,
        vec![
            ("id", Enc::Bytes(node_id.as_slice())),
            ("target", Enc::Bytes(target.as_slice())),
        ],
    )
}

/// BEP 5 `get_peers` query: ask who has `info_hash`; the answer carries the announce token.
pub fn get_peers(transaction_id: u16, node_id: &[u8; 20], info_hash: &[u8; 20]) -> Vec<u8> {
    bencode_request(
        "get_peers",
        transaction_id,
        vec![
            ("id", Enc::Bytes(node_id.as_slice())),
            ("info_hash", Enc::Bytes(info_hash.as_slice())),
        ],
    )
}

/// BEP 5 `announce_peer` query: claim `info_hash` on `port`, authorised by the token a
/// `get_peers` reply returned. `implied_port` is always 0 — the explicit `port` is what the
/// engine actually listens on.
pub fn announce_peer(
    transaction_id: u16,
    node_id: &[u8; 20],
    info_hash: &[u8; 20],
    port: u16,
    token: &[u8],
) -> Vec<u8> {
    bencode_request(
        "announce_peer",
        transaction_id,
        vec![
            ("id", Enc::Bytes(node_id.as_slice())),
            ("implied_port", Enc::Int(0)),
            ("info_hash", Enc::Bytes(info_hash.as_slice())),
            ("port", Enc::Int(i64::from(port))),
            ("token", Enc::Bytes(token)),
        ],
    )
}

// ── Response parsing ─────────────────────────────────────────────────────────

fn field<'a>(dict: &'a [(Vec<u8>, BValue)], key: &str) -> Option<&'a BValue> {
    dict.iter()
        .find(|(name, _)| name.as_slice() == key.as_bytes())
        .map(|(_, value)| value)
}

fn as_bytes(value: &BValue) -> Option<&[u8]> {
    if let BValue::Bytes(bytes) = value {
        Some(bytes)
    } else {
        None
    }
}

fn as_dict(value: &BValue) -> Option<&[(Vec<u8>, BValue)]> {
    if let BValue::Dict(entries) = value {
        Some(entries)
    } else {
        None
    }
}

/// The transaction id (`t`) a KRPC datagram carries, when it parses to one.
pub fn parse_transaction_id(bytes: &[u8]) -> Option<Vec<u8>> {
    let root = parse(bytes).ok()?;
    let dict = as_dict(&root)?;
    field(dict, "t").and_then(as_bytes).map(Vec::from)
}

/// The `r` dictionary of a KRPC reply, after rejecting non-replies and `y:"e"` errors. The
/// returned dictionary borrows the caller's parsed root, which must outlive the use.
fn krpc_reply_dict(root: &BValue) -> Result<&[(Vec<u8>, BValue)], String> {
    let dict = match root {
        BValue::Dict(entries) => entries,
        _ => return Err("the DHT reply is not a KRPC dictionary".to_string()),
    };
    match field(dict, "y").and_then(as_bytes) {
        Some(b"r") => {}
        Some(b"e") => {
            let message = field(dict, "e")
                .and_then(|value| match value {
                    BValue::List(items) => Some(items),
                    _ => None,
                })
                .and_then(|items| {
                    items.iter().find_map(|item| match item {
                        BValue::Bytes(text) => Some(String::from_utf8_lossy(text).into_owned()),
                        _ => None,
                    })
                })
                .unwrap_or_else(|| "unknown DHT error".to_string());
            return Err(format!("the DHT node returned an error: {message}"));
        }
        Some(other) => {
            return Err(format!(
                "the DHT reply has an unknown type '{}' (expected 'r' or 'e')",
                String::from_utf8_lossy(other)
            ))
        }
        None => return Err("the DHT reply carries no 'y' type field".to_string()),
    }
    field(dict, "r")
        .and_then(as_dict)
        .ok_or_else(|| "the DHT reply carries no 'r' dictionary".to_string())
}

/// 4-byte IPv4 + 2-byte big-endian port, the BEP 5 compact peer form.
fn compact_peer_v4(raw: &[u8]) -> Option<SocketAddr> {
    if raw.len() != 6 {
        return None;
    }
    Some(SocketAddr::new(
        IpAddr::V4(Ipv4Addr::new(raw[0], raw[1], raw[2], raw[3])),
        u16::from_be_bytes([raw[4], raw[5]]),
    ))
}

/// 16-byte IPv6 + 2-byte big-endian port, the BEP 5 IPv6 compact peer form.
fn compact_peer_v6(raw: &[u8]) -> Option<SocketAddr> {
    if raw.len() != 18 {
        return None;
    }
    let mut octets = [0u8; 16];
    octets.copy_from_slice(&raw[..16]);
    Some(SocketAddr::new(
        IpAddr::V6(Ipv6Addr::from(octets)),
        u16::from_be_bytes([raw[16], raw[17]]),
    ))
}

/// Parses a KRPC reply into its compact peers and the announce token, if the node returned one.
///
/// `values` entries are 6-byte (IPv4) or 18-byte (IPv6) compact peers; an entry of any other
/// length is skipped rather than guessed. A `nodes`/`nodes6` field is handled by
/// [`parse_nodes_response`], not here — this parser only refuses to mistake it for a peer list.
pub fn parse_peers_response(bytes: &[u8]) -> Result<(Vec<SocketAddr>, Option<Vec<u8>>), String> {
    let root =
        parse(bytes).map_err(|error| format!("the DHT reply is not valid bencode: {error}"))?;
    let reply = krpc_reply_dict(&root)?;
    let mut peers = Vec::new();
    if let Some(BValue::List(values)) = field(reply, "values") {
        for value in values {
            if let BValue::Bytes(raw) = value {
                let decoded = match raw.len() {
                    6 => compact_peer_v4(raw),
                    18 => compact_peer_v6(raw),
                    _ => None,
                };
                if let Some(peer) = decoded {
                    if !peers.contains(&peer) {
                        peers.push(peer);
                    }
                }
            }
        }
    }
    let token = field(reply, "token").and_then(as_bytes).map(Vec::from);
    Ok((peers, token))
}

/// Decoder for the compact-peer half of a node entry (6-byte IPv4 or 18-byte IPv6).
type CompactPeer = fn(&[u8]) -> Option<SocketAddr>;

/// One BEP 5 compact-node entry in `r.nodes`: 20-byte id + 6-byte compact IPv4 peer.
const NODE_ENTRY_V4: usize = 26;
/// One BEP 5 IPv6 compact-node entry in `r.nodes6`: 20-byte id + 18-byte compact IPv6 peer
/// — **38 bytes**, not 42. The 42 the parsers used before (R4-TR6-C A2b, live-proven) came
/// from adding a 22-byte address half that no decoder accepts, so every valid `nodes6`
/// list was silently dropped and IPv6 node discovery was dead.
const NODE_ENTRY_V6: usize = 38;

/// Parses the closer nodes a reply carries: `r.nodes` is a byte string of 26-byte entries
/// (20-byte id + 6-byte compact IPv4 peer) and `r.nodes6` of 38-byte entries (id + 18-byte
/// compact IPv6). Returns the decoded addresses plus the byte count of a trailing partial
/// entry, which is skipped — never guessed into a node (the count is the honest record of
/// what was left over; callers with a notes channel surface it).
pub fn parse_nodes_response(bytes: &[u8]) -> Result<(Vec<SocketAddr>, usize), String> {
    let root =
        parse(bytes).map_err(|error| format!("the DHT reply is not valid bencode: {error}"))?;
    let reply = krpc_reply_dict(&root)?;
    let mut nodes = Vec::new();
    let mut skipped = 0usize;
    for (key, entry_len, decode) in [
        ("nodes", NODE_ENTRY_V4, compact_peer_v4 as CompactPeer),
        ("nodes6", NODE_ENTRY_V6, compact_peer_v6 as CompactPeer),
    ] {
        let Some(BValue::Bytes(raw)) = field(reply, key) else {
            continue;
        };
        let mut offset = 0usize;
        while offset + entry_len <= raw.len() {
            if let Some(addr) = decode(&raw[offset + 20..offset + entry_len]) {
                if !nodes.contains(&addr) {
                    nodes.push(addr);
                }
            }
            offset += entry_len;
        }
        skipped += raw.len() - offset;
    }
    Ok((nodes, skipped))
}

/// Parses the closer nodes a reply carries **with the node ids kept**: `r.nodes` is a byte
/// string of 26-byte entries (20-byte id + 6-byte compact IPv4 peer) and `r.nodes6` of
/// 38-byte entries (id + 18-byte compact IPv6). The iterative lookup
/// ([`DhtClient::lookup_peers_iterative`]) needs the ids for its XOR-distance closest-set;
/// the plain address list lives in [`parse_nodes_response`]. Returns the decoded entries
/// plus the byte count of a trailing partial entry, which is skipped and counted, never
/// guessed into a node. Duplicates (same id or same endpoint) are collapsed.
/// Parsed compact-nodes reply: the node list plus how many bytes the nodes section consumed.
pub type NodesWithIds = (Vec<([u8; 20], SocketAddr)>, usize);

pub fn parse_nodes_with_ids(bytes: &[u8]) -> Result<NodesWithIds, String> {
    let root =
        parse(bytes).map_err(|error| format!("the DHT reply is not valid bencode: {error}"))?;
    let reply = krpc_reply_dict(&root)?;
    let mut nodes: Vec<([u8; 20], SocketAddr)> = Vec::new();
    let mut skipped = 0usize;
    for (key, entry_len, decode) in [
        ("nodes", NODE_ENTRY_V4, compact_peer_v4 as CompactPeer),
        ("nodes6", NODE_ENTRY_V6, compact_peer_v6 as CompactPeer),
    ] {
        let Some(BValue::Bytes(raw)) = field(reply, key) else {
            continue;
        };
        let mut offset = 0usize;
        while offset + entry_len <= raw.len() {
            let mut id = [0u8; 20];
            id.copy_from_slice(&raw[offset..offset + 20]);
            if let Some(addr) = decode(&raw[offset + 20..offset + entry_len]) {
                if !nodes
                    .iter()
                    .any(|(seen_id, seen_addr)| *seen_id == id || *seen_addr == addr)
                {
                    nodes.push((id, addr));
                }
            }
            offset += entry_len;
        }
        skipped += raw.len() - offset;
    }
    Ok((nodes, skipped))
}

// ── Info-hash handling ───────────────────────────────────────────────────────

/// Magnet hashes arrive as 40 hex characters **or** 32 base32 characters (BEP 5 needs raw bytes).
fn base32_decode(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for character in text.trim_end_matches('=').chars() {
        let value = match character {
            'A'..='Z' => character as u32 - 'A' as u32,
            'a'..='z' => character as u32 - 'a' as u32,
            '2'..='7' => character as u32 - '2' as u32 + 26,
            _ => {
                return Err(format!(
                    "'{text}' is not base32: '{character}' is outside the A-Z2-7 alphabet"
                ))
            }
        };
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Ok(out)
}

fn decode_info_hash(infohash: &str) -> Result<[u8; 20], String> {
    let text = infohash.trim();
    let bytes = match text.len() {
        40 => hex::decode(text)
            .map_err(|error| format!("invalid hex info hash '{infohash}': {error}"))?,
        32 => base32_decode(text)?,
        _ => {
            return Err(format!(
                "an info hash must be 40 hex or 32 base32 characters, got {} in '{infohash}'",
                text.len()
            ))
        }
    };
    if bytes.len() != 20 {
        return Err(format!(
            "info hash '{infohash}' does not decode to 20 bytes"
        ));
    }
    let mut hash = [0u8; 20];
    hash.copy_from_slice(&bytes);
    Ok(hash)
}

// ── DhtNode ──────────────────────────────────────────────────────────────────

/// A UDP socket bound for DHT traffic, this node's 20-byte id, and the router hints to ask.
#[derive(Debug)]
pub struct DhtNode {
    sock: UdpSocket,
    id: [u8; 20],
    router: Vec<String>,
}

/// Hard caps that keep the client's work bounded (DIFFERENCES #45: no unbounded walks).
const MAX_PROBES: usize = 16;
const ANNOUNCE_WAIT_MS: u64 = 2000;

/// An unpredictable 16-bit transaction seed (R4-TR6-C A5/D7: the old ids started at 1 and
/// counted, so a peer that had seen one lookup could forge the next reply). No new
/// dependency: the crate's existing RNG is mixed with the address of a stack local and the
/// wall-clock nanoseconds — three independent sources, none of which a remote peer observes.
fn fresh_transaction_seed() -> u16 {
    let stack_marker = 0u8;
    let stack_hash = (&stack_marker as *const u8 as usize) as u64;
    let clock = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| u64::from(since.subsec_nanos()) ^ since.as_secs())
        .unwrap_or(0);
    let mixed = rand::random::<u64>() ^ stack_hash.rotate_left(17) ^ clock.rotate_left(31);
    (mixed ^ (mixed >> 32)) as u16
}

// ── Iterative converging lookup (BEP 5, Kademlia-style closest-set) ──────────

/// Closest-set size — the Kademlia `k`. Candidates beyond it are dropped, per the K-bucket
/// discipline, so memory and query count stay bounded.
pub const LOOKUP_K: usize = 8;
/// How many `get_peers` queries one round dispatches (Kademlia `alpha` concurrency).
pub const LOOKUP_ALPHA: usize = 3;
/// Bounded rounds: a lookup that still improves after this many rounds is stopped honestly
/// and reports that the cap, not convergence, ended it.
pub const LOOKUP_MAX_ROUNDS: usize = 8;
/// Bounded total queries: the hard ceiling over all rounds (alpha × rounds + the seed round).
pub const LOOKUP_MAX_QUERIES: usize = 24;

/// XOR distance between two node ids — the Kademlia metric (BEP 5): nodes compare by the
/// numeric value of this 160-bit big-endian quantity, so plain byte-wise ordering of the
/// returned array *is* "closer than".
pub fn xor_distance(a: &[u8; 20], b: &[u8; 20]) -> [u8; 20] {
    let mut out = [0u8; 20];
    for index in 0..20 {
        out[index] = a[index] ^ b[index];
    }
    out
}

/// One candidate in the closest-set: a node id with the UDP endpoint that advertised it.
#[derive(Debug, Clone)]
struct LookupCandidate {
    id: [u8; 20],
    addr: SocketAddr,
    queried: bool,
}

/// What an iterative lookup found — honest bookkeeping, nothing invented:
/// the peers, the nodes actually visited, how many queries/rounds the caps allowed,
/// and whether the walk ended by convergence or by a cap.
#[derive(Debug, Default, Clone)]
pub struct IterativeLookup {
    /// Distinct peers (compact 6/18-byte decodes) accumulated across all rounds.
    pub peers: Vec<SocketAddr>,
    /// `(node endpoint, announce token)` for every `get_peers` reply that carried a token.
    pub tokens: Vec<(SocketAddr, Vec<u8>)>,
    /// Distinct endpoints this lookup sent a `get_peers` to (routers plus discovered nodes).
    pub nodes_visited: Vec<SocketAddr>,
    /// Total `get_peers` datagrams dispatched, capped by [`LOOKUP_MAX_QUERIES`].
    pub queries_sent: usize,
    /// Rounds that actually dispatched queries, capped by [`LOOKUP_MAX_ROUNDS`].
    pub rounds: usize,
    /// `true` only when the walk ended because nothing closer remained — never when a cap cut it.
    pub converged: bool,
    /// Human-readable notes about refused replies, caps and unresolved hints.
    pub notes: Vec<String>,
}

impl IterativeLookup {
    /// The nodes-visited count the engine reports for a converged walk.
    pub fn nodes_visited_count(&self) -> usize {
        self.nodes_visited.len()
    }
}

impl DhtNode {
    /// BEP 5 bootstrap: bind an ephemeral UDP port on 0.0.0.0, generate a random node id, and
    /// ping the router hints. Empty hints fall back to the public routers (or the
    /// `AFRAIM72_DHT_BOOTSTRAP` override). When no router answers within `timeout_ms` the
    /// bootstrap fails with an explicit error — an offline machine never gets a silent,
    /// pretending-to-work node.
    pub fn bootstrap(router_hints: &[String], timeout_ms: u64) -> Result<DhtNode, String> {
        let sock = UdpSocket::bind("0.0.0.0:0")
            .map_err(|error| format!("DHT bootstrap cannot bind a local UDP port: {error}"))?;
        sock.set_read_timeout(Some(Duration::from_millis(timeout_ms.max(1))))
            .map_err(|error| format!("DHT bootstrap cannot set its socket timeout: {error}"))?;
        let hints: Vec<String> = if router_hints.is_empty() {
            default_routers()
        } else {
            router_hints.to_vec()
        };
        let node = DhtNode {
            sock,
            id: rand::random::<[u8; 20]>(),
            router: hints,
        };

        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
        let (targets, unresolved) = node.resolved_routers();
        if targets.is_empty() {
            return Err(format!(
                "DHT bootstrap failed: no router hint could be resolved ({})",
                unresolved.join("; ")
            ));
        }

        let mut transactions: Vec<(Vec<u8>, SocketAddr)> = Vec::new();
        let mut unsent: Vec<String> = Vec::new();
        for target in &targets {
            // R4-TR6F-E: the ping transaction ids used to be the predictable sequence
            // 0,1,2… — forgeable by anyone watching one bootstrap. They are now drawn from
            // the same mixed RNG+stack+clock source the client uses (fresh_transaction_seed),
            // and are checked for uniqueness among the in-flight pings.
            let mut transaction = fresh_transaction_seed();
            while transactions
                .iter()
                .any(|(seen, _)| seen[..] == transaction.to_be_bytes())
            {
                transaction = transaction.wrapping_add(1);
            }
            let query = ping(transaction, &node.id);
            // a refused datagram (some platforms report a closed UDP port immediately) is one
            // more router that will not answer — recorded, not fatal, so the wait still decides
            if let Err(error) = node.send_to(&query, target) {
                unsent.push(error);
            }
            transactions.push((transaction.to_be_bytes().to_vec(), *target));
        }

        let mut answered: Vec<Vec<u8>> = Vec::new();
        while answered.len() < targets.len() && Instant::now() < deadline {
            // R4-TR6F-E: the source endpoint is verified alongside the echoed transaction —
            // a reply claiming a router's transaction from any other socket is forged, not answered.
            let Some((bytes, from)) = node.recv_until(deadline) else {
                break;
            };
            if let Some(transaction) = parse_transaction_id(&bytes) {
                if let Some((_, asked)) = transactions.iter().find(|(t, _)| *t == transaction) {
                    if *asked == from && !answered.contains(&transaction) {
                        answered.push(transaction);
                    }
                }
            }
        }

        if answered.is_empty() {
            let mut message = format!(
                "DHT bootstrap failed: none of {} router(s) answered within {} ms",
                targets.len(),
                timeout_ms
            );
            if !unsent.is_empty() {
                message.push_str(&format!("; unsendable: {}", unsent.join("; ")));
            }
            if !unresolved.is_empty() {
                message.push_str(&format!("; unresolved hints: {}", unresolved.join("; ")));
            }
            return Err(message);
        }
        Ok(node)
    }

    /// This node's 20-byte id, as sent in every query.
    pub fn node_id(&self) -> [u8; 20] {
        self.id
    }

    /// The router hints this node was built with (loopback addresses included, verbatim).
    pub fn routers(&self) -> &[String] {
        &self.router
    }

    /// The local UDP endpoint the node listens on.
    pub fn local_addr(&self) -> Result<SocketAddr, String> {
        self.sock
            .local_addr()
            .map_err(|error| format!("DHT node cannot report its UDP endpoint: {error}"))
    }

    /// Resolves the hints once per use: the addresses to ask, and the hints that failed, so the
    /// caller can report them instead of quietly dropping a router.
    fn resolved_routers(&self) -> (Vec<SocketAddr>, Vec<String>) {
        let mut resolved = Vec::new();
        let mut failed = Vec::new();
        for hint in &self.router {
            match hint.to_socket_addrs() {
                Ok(mut addrs) => match addrs.next() {
                    Some(addr) => {
                        resolved.push(addr);
                        if resolved.len() >= 8 {
                            break;
                        }
                    }
                    None => failed.push(format!("{hint} resolved to no address")),
                },
                Err(error) => failed.push(format!("{hint}: {error}")),
            }
        }
        (resolved, failed)
    }

    fn send_to(&self, bytes: &[u8], addr: &SocketAddr) -> Result<(), String> {
        self.sock
            .send_to(bytes, addr)
            .map(|_| ())
            .map_err(|error| format!("DHT send to {addr} failed: {error}"))
    }

    /// One datagram **with its source endpoint**, waited for until `deadline`; silence is
    /// `None`, never an invented reply. The source is part of the result because a KRPC
    /// reply is trusted only when it comes from the endpoint that was asked — a forged `t`
    /// from any other socket must not be adoptable (R4-TR6-C D7, live-proven).
    fn recv_until(&self, deadline: Instant) -> Option<(Vec<u8>, SocketAddr)> {
        let remaining = deadline.checked_duration_since(Instant::now())?;
        let wait = remaining.min(Duration::from_millis(1000));
        if self
            .sock
            .set_read_timeout(Some(wait.max(Duration::from_millis(1))))
            .is_err()
        {
            return None;
        }
        let mut buffer = vec![0u8; 16384];
        match self.sock.recv_from(&mut buffer) {
            Ok((size, from)) => Some((buffer[..size].to_vec(), from)),
            Err(_) => None,
        }
    }
}

// ── DhtClient ────────────────────────────────────────────────────────────────

// ── Kademlia routing table (BEP 5) ───────────────────────────────────────────

/// Nodes kept per bucket — the Kademlia `k`.
pub const K_BUCKET_SIZE: usize = 8;
/// How long a bucket may go without a confirmed node before a refresh should walk it.
pub const BUCKET_REFRESH_AFTER_SECS: u64 = 900;
/// Failed queries before a node is dropped from its bucket.
const MAX_NODE_FAILURES: u32 = 3;

/// One known node: its 160-bit id, the endpoint that answered, and how it has behaved.
#[derive(Debug, Clone)]
pub struct NodeEntry {
    pub id: [u8; 20],
    pub addr: SocketAddr,
    last_seen: Instant,
    failures: u32,
}

impl NodeEntry {
    pub fn failures(&self) -> u32 {
        self.failures
    }
    pub fn last_seen(&self) -> Instant {
        self.last_seen
    }
}

/// What an insert did — recorded, so a caller can tell a full bucket from a new node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertOutcome {
    /// A new node in a bucket with room.
    Added,
    /// The node was already known; its endpoint and timestamp were refreshed.
    Refreshed,
    /// The bucket is full of live nodes; the entry was not kept.
    BucketFull,
}

/// The 160 buckets of a Kademlia routing table, indexed by the number of leading bits a node
/// id shares with the local id (bucket `i` holds the ids whose XOR distance to us has exactly
/// `i` leading zeros). This is the flat-bucket form of the tree: no splitting, a fixed 160
/// buckets, `k` nodes each, which is what mainline DHT nodes keep in practice.
#[derive(Debug, Clone)]
pub struct RoutingTable {
    local_id: [u8; 20],
    buckets: Vec<Vec<NodeEntry>>,
    k: usize,
}

impl RoutingTable {
    pub fn new(local_id: [u8; 20], k: usize) -> RoutingTable {
        RoutingTable {
            local_id,
            buckets: vec![Vec::new(); 160],
            k: k.max(1),
        }
    }

    pub fn local_id(&self) -> &[u8; 20] {
        &self.local_id
    }

    pub fn k(&self) -> usize {
        self.k
    }

    /// The bucket an id belongs to: the index of its first bit that differs from ours.
    /// Our own id has no bucket (`None`) — a node never stores itself.
    pub fn bucket_index(&self, id: &[u8; 20]) -> Option<usize> {
        for byte in 0..20 {
            let diff = id[byte] ^ self.local_id[byte];
            if diff != 0 {
                let leading = diff.leading_zeros() as usize;
                return Some(byte * 8 + leading);
            }
        }
        None
    }

    /// Records a node that answered. An id already in the bucket is refreshed in place; a new
    /// id joins a bucket that has room; a full bucket keeps its live nodes and refuses.
    pub fn insert(&mut self, id: [u8; 20], addr: SocketAddr) -> InsertOutcome {
        let Some(index) = self.bucket_index(&id) else {
            return InsertOutcome::BucketFull; // ourselves
        };
        let bucket = &mut self.buckets[index];
        if let Some(existing) = bucket.iter_mut().find(|entry| entry.id == id) {
            existing.addr = addr;
            existing.last_seen = Instant::now();
            existing.failures = 0;
            return InsertOutcome::Refreshed;
        }
        if bucket.len() < self.k {
            bucket.push(NodeEntry {
                id,
                addr,
                last_seen: Instant::now(),
                failures: 0,
            });
            return InsertOutcome::Added;
        }
        InsertOutcome::BucketFull
    }

    /// Replaces the least recently seen node in a full bucket, but only one that has already
    /// failed a query — a live node is never evicted for an unknown one.
    pub fn replace_failed(&mut self, id: [u8; 20], addr: SocketAddr) -> bool {
        let Some(index) = self.bucket_index(&id) else {
            return false;
        };
        let bucket = &mut self.buckets[index];
        let victim = bucket
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.failures > 0)
            .min_by_key(|(_, entry)| entry.last_seen)
            .map(|(position, _)| position);
        match victim {
            Some(position) => {
                bucket[position] = NodeEntry {
                    id,
                    addr,
                    last_seen: Instant::now(),
                    failures: 0,
                };
                true
            }
            None => false,
        }
    }

    /// Counts a failed query against the endpoint that failed; a node that fails
    /// [`MAX_NODE_FAILURES`] times is dropped.
    pub fn note_failure(&mut self, addr: SocketAddr) -> bool {
        for bucket in self.buckets.iter_mut() {
            if let Some(position) = bucket.iter().position(|entry| entry.addr == addr) {
                bucket[position].failures += 1;
                if bucket[position].failures >= MAX_NODE_FAILURES {
                    bucket.remove(position);
                    return true;
                }
                return false;
            }
        }
        false
    }

    pub fn len(&self) -> usize {
        self.buckets.iter().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn bucket_len(&self, index: usize) -> usize {
        self.buckets.get(index).map(Vec::len).unwrap_or(0)
    }

    /// The `count` known nodes closest to `target` by XOR distance — the Kademlia ordering.
    pub fn closest(&self, target: &[u8; 20], count: usize) -> Vec<NodeEntry> {
        let mut all: Vec<NodeEntry> = self.buckets.iter().flatten().cloned().collect();
        all.sort_by_key(|entry| xor_distance(&entry.id, target));
        all.truncate(count);
        all
    }

    /// Buckets that have not confirmed a node within `refresh_after` (or that are empty).
    pub fn buckets_needing_refresh(&self, refresh_after: Duration) -> Vec<usize> {
        let now = Instant::now();
        self.buckets
            .iter()
            .enumerate()
            .filter(
                |(_, bucket)| match bucket.iter().map(|entry| entry.last_seen).max() {
                    Some(newest) => now.duration_since(newest) >= refresh_after,
                    None => true,
                },
            )
            .map(|(index, _)| index)
            .collect()
    }

    /// A random id that lands in bucket `index` — the target a bucket refresh walks toward.
    pub fn random_target_in_bucket(&self, index: usize) -> [u8; 20] {
        let mut target = self.local_id;
        if index >= 160 {
            return target;
        }
        // every bit before `index` matches ours; the bit at `index` flips; the rest is random
        let byte = index / 8;
        let bit = index % 8;
        target[byte] ^= 0x80 >> bit;
        let random: [u8; 20] = rand::random();
        for (slot, noise) in target.iter_mut().zip(random.iter()).skip(byte + 1) {
            *slot = *noise;
        }
        if bit < 7 {
            let mask = 0xFFu8 >> (bit + 1);
            target[byte] = (target[byte] & !mask) | (random[byte] & mask);
        }
        target
    }

    /// Every known endpoint, for bookkeeping and tests.
    pub fn endpoints(&self) -> Vec<SocketAddr> {
        self.buckets
            .iter()
            .flatten()
            .map(|entry| entry.addr)
            .collect()
    }
}

/// A KRPC query this node answered, recorded so a caller can see what it served.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServedQuery {
    pub method: String,
    pub from: SocketAddr,
    /// `true` when a reply was written; `false` when the datagram was refused (malformed).
    pub answered: bool,
    /// Why a query was refused, when it was.
    pub reason: Option<String>,
}

/// How many peers one info hash may keep in the store (BEP 5 asks nodes to bound it).
pub const PEER_STORE_CAP_PER_HASH: usize = 64;
/// How many distinct info hashes the store tracks before it refuses new ones.
pub const PEER_STORE_MAX_HASHES: usize = 256;
/// How long a stored peer stays usable — the DHT's own re-announce window, not forever.
pub const PEER_STORE_TTL_SECS: u64 = 1800;

/// One peer that announced itself for an info hash through `announce_peer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoredPeer {
    pub addr: SocketAddr,
    pub stored_at: Instant,
}

/// The peers this node was told about: bounded per info hash, bounded in how many info hashes
/// it tracks, and expiring — a store that grew without limit would be a memory leak an
/// anonymous network can drive. A served `get_peers` answers from here, so the node returns
/// real peers instead of an empty answer and a token.
#[derive(Debug, Default)]
pub struct PeerStore {
    hashes: HashMap<[u8; 20], Vec<StoredPeer>>,
}

impl PeerStore {
    pub fn new() -> PeerStore {
        PeerStore::default()
    }

    /// Records `addr` as a peer for `infohash`. `false` when the store is full of other info
    /// hashes (the announce is refused, not silently dropped and not grown past the cap).
    pub fn announce(&mut self, infohash: [u8; 20], addr: SocketAddr, now: Instant) -> bool {
        let ttl = Duration::from_secs(PEER_STORE_TTL_SECS);
        let entry = match self.hashes.get_mut(&infohash) {
            Some(entry) => entry,
            None => {
                if self.hashes.len() >= PEER_STORE_MAX_HASHES {
                    return false;
                }
                self.hashes.entry(infohash).or_default()
            }
        };
        entry.retain(|peer| now.duration_since(peer.stored_at) < ttl);
        match entry.iter().position(|peer| peer.addr == addr) {
            // a re-announce refreshes the lease
            Some(index) => entry[index].stored_at = now,
            None if entry.len() < PEER_STORE_CAP_PER_HASH => entry.push(StoredPeer {
                addr,
                stored_at: now,
            }),
            None => {
                // the hash's list is full: drop the oldest lease to make room for the new peer
                entry.sort_by_key(|peer| peer.stored_at);
                entry[0] = StoredPeer {
                    addr,
                    stored_at: now,
                };
            }
        }
        true
    }

    /// The unexpired peers stored for `infohash` (pruning what has expired on the way).
    pub fn peers(&mut self, infohash: &[u8; 20], now: Instant) -> Vec<SocketAddr> {
        let ttl = Duration::from_secs(PEER_STORE_TTL_SECS);
        let Some(entry) = self.hashes.get_mut(infohash) else {
            return Vec::new();
        };
        entry.retain(|peer| now.duration_since(peer.stored_at) < ttl);
        entry.iter().map(|peer| peer.addr).collect()
    }

    /// How many info hashes the store tracks.
    pub fn hash_count(&self) -> usize {
        self.hashes.len()
    }

    /// How many peers it holds, across every info hash.
    pub fn peer_count(&self) -> usize {
        self.hashes.values().map(|entry| entry.len()).sum()
    }
}

/// Encodes `nodes` in the compact 26-byte form (20-byte id, IPv4, port).
pub fn compact_nodes(entries: &[NodeEntry]) -> Vec<u8> {
    let mut out = Vec::with_capacity(entries.len() * 26);
    for entry in entries {
        out.extend_from_slice(&entry.id);
        match entry.addr.ip() {
            IpAddr::V4(ip) => out.extend_from_slice(&ip.octets()),
            // an IPv6 endpoint has no place in `nodes` (BEP 5 puts them in `nodes6`)
            IpAddr::V6(_) => continue,
        }
        out.extend_from_slice(&entry.addr.port().to_be_bytes());
    }
    out
}

/// A write token for one endpoint: `SHA1(local id || endpoint)`, first four bytes. BEP 5
/// wants tokens a peer cannot mint for itself, and a per-node secret is the simple form.
pub fn token_for(local_id: &[u8; 20], addr: &SocketAddr) -> [u8; 4] {
    let mut hasher = Sha1::new();
    hasher.update(local_id);
    hasher.update(addr.to_string().as_bytes());
    let digest = hasher.finalize();
    let mut token = [0u8; 4];
    token.copy_from_slice(&digest[..4]);
    token
}

/// A `y=r` reply: `d1:r<dict>1:t<tid>1:y1:re`, keys sorted as bencode requires.
fn bencode_reply(
    tid: &[u8],
    node_id: &[u8; 20],
    nodes: Option<&[u8]>,
    values: &[SocketAddr],
    token: Option<&[u8]>,
) -> Vec<u8> {
    // the 6-byte compact peer form; an IPv6 peer would need BEP 32's 18-byte form, which this
    // node does not speak, so it is left out of the answer rather than written wrongly
    let compact: Vec<[u8; 6]> = values
        .iter()
        .filter_map(|addr| match addr.ip() {
            IpAddr::V4(v4) => {
                let mut out = [0u8; 6];
                out[..4].copy_from_slice(&v4.octets());
                out[4..].copy_from_slice(&addr.port().to_be_bytes());
                Some(out)
            }
            IpAddr::V6(_) => None,
        })
        .collect();
    let mut entries: Vec<(&str, Enc)> = vec![("id", Enc::Bytes(node_id))];
    if let Some(nodes) = nodes {
        entries.push(("nodes", Enc::Bytes(nodes)));
    }
    if !compact.is_empty() {
        entries.push((
            "values",
            Enc::List(
                compact
                    .iter()
                    .map(|peer| Enc::Bytes(peer.as_slice()))
                    .collect(),
            ),
        ));
    }
    if let Some(token) = token {
        entries.push(("token", Enc::Bytes(token)));
    }
    entries.sort_by(|a, b| a.0.cmp(b.0));
    let mut out = Vec::new();
    out.extend_from_slice(b"d1:r");
    write_value(&Enc::Dict(entries), &mut out);
    out.extend_from_slice(b"1:t");
    write_value(&Enc::Bytes(tid), &mut out);
    out.extend_from_slice(b"1:y1:re");
    out
}

/// A DHT node serving queries on its own thread: the background form of
/// [`DhtClient::serve_once`]. The node keeps its routing table, its peer store and its socket
/// for as long as the handle lives, answers every query it receives, and stops on
/// [`DhtServer::stop`] or on drop. It consumes the client it was built from (one reader per
/// socket — a second thread reading the same socket would steal the replies to the caller's own
/// lookups), so a program that both serves and looks up runs two nodes, or serves from one and
/// looks up from another.
pub struct DhtServer {
    addr: SocketAddr,
    node_id: [u8; 20],
    stop: Arc<AtomicBool>,
    served: Arc<AtomicU64>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// A node that only serves: binds `bind`, generates a random id, and bootstraps nothing.
///
/// The serving node has to start on a machine whose router hints may all be unreachable — a
/// serving-only node never needs an answer from anyone — so it cannot go through
/// [`DhtNode::bootstrap`], which fails honestly when no router replies.
pub fn serving_node(bind: &str) -> Result<DhtNode, String> {
    let sock = UdpSocket::bind(bind)
        .map_err(|error| format!("DHT serving node cannot bind {bind}: {error}"))?;
    sock.set_read_timeout(Some(Duration::from_millis(1000)))
        .map_err(|error| format!("DHT serving node cannot set its socket timeout: {error}"))?;
    Ok(DhtNode {
        sock,
        id: rand::random::<[u8; 20]>(),
        router: Vec::new(),
    })
}

/// Whether the engine should start its DHT serving node, from `AFRAIM72_TORRENT_DHT_SERVE`.
/// Unset means on; `0`, `off`, `false` or `no` turn it off. An unrecognised value is treated
/// as on, so a typo never silently disables serving.
pub fn serving_enabled_from_env() -> bool {
    match std::env::var("AFRAIM72_TORRENT_DHT_SERVE") {
        Ok(v) => !matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "0" | "off" | "false" | "no"
        ),
        Err(_) => true,
    }
}

/// Starts `client` as a background node. `idle_timeout_ms` is how long each `serve_once` waits
/// for a datagram, which is also the worst-case latency of [`DhtServer::stop`].
pub fn spawn_node(mut client: DhtClient, idle_timeout_ms: u64) -> Result<DhtServer, String> {
    let addr = client.node.local_addr()?;
    let node_id = client.node_id();
    let stop = Arc::new(AtomicBool::new(false));
    let served = Arc::new(AtomicU64::new(0));
    let thread_stop = Arc::clone(&stop);
    let thread_served = Arc::clone(&served);
    let thread = std::thread::Builder::new()
        .name("afraim72-dht".to_string())
        .spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                if client.serve_once(idle_timeout_ms).is_some() {
                    thread_served.fetch_add(1, Ordering::SeqCst);
                }
            }
        })
        .map_err(|error| format!("could not start the DHT node thread: {error}"))?;
    Ok(DhtServer {
        addr,
        node_id,
        stop,
        served,
        thread: Some(thread),
    })
}

impl DhtServer {
    /// The socket the node answers on — the address a peer would put in its routing table.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn node_id(&self) -> [u8; 20] {
        self.node_id
    }

    /// How many queries the node has served since it started (a measured count).
    pub fn served_queries(&self) -> u64 {
        self.served.load(Ordering::SeqCst)
    }

    pub fn is_running(&self) -> bool {
        self.thread.is_some() && !self.stop.load(Ordering::SeqCst)
    }

    /// Stops the node and waits for its thread, so no socket outlives the handle.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for DhtServer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The peer-discovery client: sends `get_peers` round after round, collects compact peers until
/// the count or the deadline is reached, remembers the latest announce token, and reports the
/// last refused step through [`DhtClient::last_error`] instead of failing silently.
pub struct DhtClient {
    node: DhtNode,
    next_transaction: u16,
    last_error: Option<String>,
    last_token: Option<([u8; 20], Vec<u8>)>,
    /// The Kademlia routing table: every node that has answered us, bucketed by its XOR
    /// distance from our id. Lookups seed from it and every reply feeds it.
    table: RoutingTable,
    /// The peers other nodes announced to us, served back through `get_peers`.
    peers: PeerStore,
}

impl DhtClient {
    /// Wraps a bootstrapped node.
    pub fn new(node: DhtNode) -> DhtClient {
        let table = RoutingTable::new(node.node_id(), K_BUCKET_SIZE);
        DhtClient {
            node,
            table,
            peers: PeerStore::new(),
            // R4-TR6F-E: the counter used to start at 1 — every client on earth enumerated
            // the same transaction ids, which is what made the forged-reply attack of
            // R4-TR6-C D7 possible. The start is now unpredictable (see fresh_transaction_seed).
            next_transaction: fresh_transaction_seed(),
            last_error: None,
            last_token: None,
        }
    }

    /// Bootstraps straight from hints — the one-call constructor for the engine's magnet path.
    pub fn from_hints(router_hints: &[String], timeout_ms: u64) -> Result<DhtClient, String> {
        Ok(DhtClient::new(DhtNode::bootstrap(
            router_hints,
            timeout_ms,
        )?))
    }

    pub fn node_id(&self) -> [u8; 20] {
        self.node.node_id()
    }

    /// The last recorded failure (a refused reply, an unresolvable hint, an undecodable hash);
    /// `None` while everything answered.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    fn next_transaction(&mut self) -> u16 {
        // Wrap-add 1 is a bijection, so every in-flight query inside one client keeps a
        // distinct id; across clients the ids are unpredictable because the seed mixes the
        // crate's RNG with a stack address and the wall clock (fresh_transaction_seed).
        self.next_transaction = self.next_transaction.wrapping_add(1);
        self.next_transaction
    }

    /// Sends one query and waits for the datagram that answers its transaction id.
    ///
    /// A reply is adopted only when it echoes the query's transaction **and** arrives from
    /// the endpoint the query was sent to (`R4-TR6-C D7`: a third socket forging a matching
    /// `t` used to be adopted over the honest answer). Anything else — stale, foreign or
    /// forged — is skipped while the bounded loop keeps waiting; running out of time is an
    /// honest `None`.
    fn exchange(&mut self, query: &[u8], to: &SocketAddr, deadline: Instant) -> Option<Vec<u8>> {
        let transaction = parse_transaction_id(query)?;
        if let Err(error) = self.node.send_to(query, to) {
            self.last_error = Some(error);
            return None;
        }
        while Instant::now() < deadline {
            let Some((bytes, from)) = self.node.recv_until(deadline) else {
                break;
            };
            if from != *to {
                continue;
            }
            if let Some(answered) = parse_transaction_id(&bytes) {
                if answered == transaction {
                    // every reply feeds the routing table before the caller sees it
                    self.absorb_nodes(&bytes);
                    return Some(bytes);
                }
            }
            // A datagram that answers another transaction (or garbage) is skipped, not parsed.
        }
        self.table.note_failure(*to);
        None
    }

    /// Records the nodes a reply mentioned, and the endpoint that answered.
    fn absorb_nodes(&mut self, reply: &[u8]) {
        match parse_nodes_with_ids(reply) {
            Ok((nodes, _skipped)) => {
                for (id, addr) in nodes {
                    if self.table.insert(id, addr) == InsertOutcome::BucketFull {
                        self.table.replace_failed(id, addr);
                    }
                }
            }
            Err(error) => self.last_error = Some(error),
        }
    }

    /// The live routing table — what the node has learned, bucketed.
    pub fn routing_table(&self) -> &RoutingTable {
        &self.table
    }

    /// Kademlia bucket refresh: one `find_node` toward a random target inside each bucket
    /// that has gone stale, sent to the closest nodes this table holds (or to the bootstrap
    /// routers when the table is empty). Returns how many of those queries were answered.
    pub fn refresh(&mut self, timeout_ms: u64) -> usize {
        let stale = self
            .table
            .buckets_needing_refresh(Duration::from_secs(BUCKET_REFRESH_AFTER_SECS));
        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
        let mut answered = 0usize;
        for index in stale {
            if Instant::now() >= deadline {
                break;
            }
            let target = self.table.random_target_in_bucket(index);
            let mut probes: Vec<SocketAddr> = self
                .table
                .closest(&target, LOOKUP_ALPHA)
                .iter()
                .map(|entry| entry.addr)
                .collect();
            if probes.is_empty() {
                probes = self.node.resolved_routers().0;
            }
            for addr in probes {
                if Instant::now() >= deadline {
                    break;
                }
                let transaction = self.next_transaction();
                let query = find_node(transaction, &self.node.id, &target);
                if self.exchange(&query, &addr, deadline).is_some() {
                    answered += 1;
                }
            }
        }
        answered
    }

    /// Serves one inbound KRPC query, which is what makes this a DHT node rather than only a
    /// client: `ping`, `find_node`, `get_peers` (with a token) and `announce_peer` are
    /// answered from the routing table. `None` when nothing arrived inside `timeout_ms`.
    pub fn serve_once(&mut self, timeout_ms: u64) -> Option<ServedQuery> {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
        let (bytes, from) = self.node.recv_until(deadline)?;
        let refused = |method: &str, reason: String| ServedQuery {
            method: method.to_string(),
            from,
            answered: false,
            reason: Some(reason),
        };
        let value = match parse(&bytes) {
            Ok(value) => value,
            Err(error) => return Some(refused("", format!("undecodable query: {error}"))),
        };
        let kind = value
            .dict_get("y")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if kind != "q" {
            return Some(refused("", format!("not a query (y={kind})")));
        }
        let method = value
            .dict_get("q")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let tid = value
            .dict_get("t")
            .and_then(|v| v.as_bytes())
            .unwrap_or(&[])
            .to_vec();
        let target: Option<[u8; 20]> = value
            .dict_get("a")
            .and_then(|a| a.dict_get("target").or_else(|| a.dict_get("info_hash")))
            .and_then(|v| v.as_bytes())
            .and_then(|raw| {
                if raw.len() == 20 {
                    let mut id = [0u8; 20];
                    id.copy_from_slice(raw);
                    Some(id)
                } else {
                    None
                }
            });
        // BEP 5: a node that queries us is a node we know. The table used to be fed only by
        // the nodes a reply listed, so a serving node — which never sends a query of its own —
        // answered every find_node with an empty list even while peers were talking to it.
        if let Some(id_bytes) = value
            .dict_get("a")
            .and_then(|a| a.dict_get("id"))
            .and_then(|v| v.as_bytes())
        {
            if id_bytes.len() == 20 {
                let mut id = [0u8; 20];
                id.copy_from_slice(id_bytes);
                if id != self.node.id && self.table.insert(id, from) == InsertOutcome::BucketFull {
                    self.table.replace_failed(id, from);
                }
            }
        }
        let nodes = target
            .map(|target| compact_nodes(&self.table.closest(&target, self.table.k())))
            .unwrap_or_default();
        let token = token_for(&self.node.id, &from);
        let now = Instant::now();
        let reply = match method.as_str() {
            "ping" => bencode_reply(&tid, &self.node.id, None, &[], None),
            "announce_peer" => {
                let Some(hash) = target else {
                    return Some(refused(
                        "announce_peer",
                        "announce_peer without a 20-byte info_hash".to_string(),
                    ));
                };
                let args = value.dict_get("a");
                // BEP 5: an announce must echo a token this node issued to *that* address.
                // Without the check any host can fill the peer store from a spoofed source.
                let presented = args.and_then(|a| a.dict_get("token")).and_then(as_bytes);
                if presented != Some(&token[..]) {
                    return Some(refused(
                        "announce_peer",
                        match presented {
                            None => "announce_peer carried no token; the token a get_peers reply returned is required".to_string(),
                            Some(_) => "announce_peer carried a token this node did not issue to that address".to_string(),
                        },
                    ));
                }
                let implied_port = args
                    .and_then(|a| a.dict_get("implied_port"))
                    .and_then(|v| v.as_int())
                    .unwrap_or(0)
                    != 0;
                let declared_port = args
                    .and_then(|a| a.dict_get("port"))
                    .and_then(|v| v.as_int())
                    .unwrap_or(0);
                // BEP 5: implied_port=1 means "use the port this datagram came from"
                let port = if implied_port {
                    from.port()
                } else {
                    u16::try_from(declared_port).unwrap_or(0)
                };
                if port == 0 {
                    return Some(refused(
                        "announce_peer",
                        format!("announce_peer carried no usable port (port={declared_port})"),
                    ));
                }
                let stored = self
                    .peers
                    .announce(hash, SocketAddr::new(from.ip(), port), now);
                if !stored {
                    return Some(refused(
                        "announce_peer",
                        format!(
                            "the peer store is full ({PEER_STORE_MAX_HASHES} info hashes) and \
                             holds no entry for this one"
                        ),
                    ));
                }
                bencode_reply(&tid, &self.node.id, None, &[], Some(&token))
            }
            "find_node" => bencode_reply(&tid, &self.node.id, Some(&nodes), &[], None),
            "get_peers" => {
                // a served get_peers returns the peers this node holds, and the token either
                // way so the asker can announce itself back to us
                let values = target
                    .map(|hash| self.peers.peers(&hash, now))
                    .unwrap_or_default();
                bencode_reply(&tid, &self.node.id, Some(&nodes), &values, Some(&token))
            }
            other => {
                return Some(refused(
                    other,
                    format!("{other} is not a query this node answers"),
                ))
            }
        };
        if let Err(error) = self.node.send_to(&reply, &from) {
            return Some(refused(&method, error));
        }
        Some(ServedQuery {
            method,
            from,
            answered: true,
            reason: None,
        })
    }

    /// The peers other nodes announced to this one — what a served `get_peers` answers with.
    pub fn peer_store(&self) -> &PeerStore {
        &self.peers
    }

    /// Asks the DHT who has `infohash` (40 hex or 32 base32 characters) and returns up to
    /// `count` distinct peers. Stops at `timeout_ms` overall; at most [`MAX_PROBES`] routers
    /// and closer nodes are probed. An invalid info hash or a fully unresolvable hint list
    /// returns an empty vector and records the reason in [`DhtClient::last_error`] — the caller
    /// can show it, and nothing is invented.
    pub fn find_peers(&mut self, infohash: &str, count: usize, timeout_ms: u64) -> Vec<SocketAddr> {
        let mut peers = Vec::new();
        if count == 0 {
            return peers;
        }
        let info = match decode_info_hash(infohash) {
            Ok(hash) => hash,
            Err(error) => {
                self.last_error = Some(error);
                return peers;
            }
        };
        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
        let (mut queue, unresolved) = self.node.resolved_routers();
        if queue.is_empty() {
            self.last_error = Some(format!(
                "no DHT router hint could be resolved ({})",
                unresolved.join("; ")
            ));
            return peers;
        }
        if !unresolved.is_empty() {
            self.last_error = Some(format!(
                "some router hints did not resolve: {}",
                unresolved.join("; ")
            ));
        }

        let mut probed: Vec<SocketAddr> = Vec::new();
        while peers.len() < count && Instant::now() < deadline {
            let Some(addr) = queue.first().copied() else {
                break;
            };
            queue.remove(0);
            if probed.contains(&addr) {
                continue;
            }
            probed.push(addr);
            if probed.len() >= MAX_PROBES {
                break;
            }
            let transaction = self.next_transaction();
            let query = get_peers(transaction, &self.node.node_id(), &info);
            let Some(reply) = self.exchange(&query, &addr, deadline) else {
                continue;
            };
            match parse_peers_response(&reply) {
                Ok((found, token)) => {
                    for peer in found {
                        if !peers.contains(&peer) {
                            peers.push(peer);
                        }
                    }
                    if let Some(token) = token {
                        self.last_token = Some((info, token));
                    }
                    if let Ok((closer, _skipped_tail)) = parse_nodes_response(&reply) {
                        for candidate in closer {
                            if !probed.contains(&candidate) && !queue.contains(&candidate) {
                                queue.push(candidate);
                            }
                        }
                    }
                }
                Err(error) => {
                    self.last_error = Some(format!("a DHT reply from {addr} was refused: {error}"));
                }
            }
        }
        peers
    }

    /// Sends several queries at once (the alpha-way concurrency) and collects the datagrams
    /// that answer any of their transaction ids until the deadline. A datagram is accepted
    /// only when its transaction matches **and** it comes from the very endpoint that
    /// transaction was sent to — a forged twin from another socket is skipped, not adopted
    /// (R4-TR6-C D7). Transactions that were never answered are simply absent from the
    /// result — silence is never invented.
    fn exchange_batch(
        &mut self,
        batch: &[(SocketAddr, Vec<u8>, u16)],
        deadline: Instant,
    ) -> Vec<(u16, Vec<u8>)> {
        let mut expected: Vec<(u16, SocketAddr)> = Vec::new();
        for (addr, query, transaction) in batch {
            if let Err(error) = self.node.send_to(query, addr) {
                self.last_error = Some(error);
            } else {
                expected.push((*transaction, *addr));
            }
        }
        let mut replies = Vec::new();
        while !expected.is_empty() && replies.len() < batch.len() && Instant::now() < deadline {
            let Some((bytes, from)) = self.node.recv_until(deadline) else {
                break;
            };
            if let Some(answered) = parse_transaction_id(&bytes) {
                if answered.len() == 2 {
                    let transaction = u16::from_be_bytes([answered[0], answered[1]]);
                    if let Some(position) = expected
                        .iter()
                        .position(|(t, addr)| *t == transaction && *addr == from)
                    {
                        expected.remove(position);
                        replies.push((transaction, bytes));
                    }
                }
            }
            // datagrams answering other transactions — or claiming a transaction from a
            // foreign source (forged, R4-TR6-C D7) — are skipped, not adopted
        }
        replies
    }

    /// BEP 5 iterative converging lookup: a Kademlia-style closest-set walk over `get_peers`.
    ///
    /// Round by round it dispatches up to [`LOOKUP_ALPHA`] queries to the closest not-yet-queried
    /// candidates (bootstrap routers first — their ids are unknown, so they are seeds, not ranked
    /// members), inserts every closer node the replies carry into a closest-set of
    /// [`LOOKUP_K`] entries ranked by [`xor_distance`] to the info hash, and stops when a full
    /// round produces no closer nodes, when no unqueried candidate remains, or honestly early
    /// when a cap ([`LOOKUP_MAX_ROUNDS`], [`LOOKUP_MAX_QUERIES`]) or the deadline cuts the walk.
    ///
    /// Honesty rules kept: an unresolvable hint list or an invalid info hash is an explicit
    /// error; a lookup where **no** datagram was answered is an explicit error, not an empty
    /// success; an empty swarm (replies but no peers) is an honest empty success; undecodable
    /// node entries are skipped, not guessed.
    pub fn lookup_peers_iterative(
        &mut self,
        infohash: &str,
        timeout_ms: u64,
    ) -> Result<IterativeLookup, String> {
        let info = decode_info_hash(infohash)?;
        let mut result = IterativeLookup::default();
        let (mut router_queue, unresolved) = self.node.resolved_routers();
        router_queue.dedup();
        if router_queue.is_empty() {
            return Err(format!(
                "the iterative lookup of {} cannot start: no DHT router hint could be resolved ({})",
                infohash.trim(),
                unresolved.join("; ")
            ));
        }
        if !unresolved.is_empty() {
            result.notes.push(format!(
                "router hints that did not resolve: {}",
                unresolved.join("; ")
            ));
        }
        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));

        // Kademlia: a lookup starts from the closest nodes already known, not from scratch
        let mut closest: Vec<LookupCandidate> = self
            .table
            .closest(&info, LOOKUP_K)
            .into_iter()
            .map(|entry| LookupCandidate {
                id: entry.id,
                addr: entry.addr,
                queried: false,
            })
            .collect();
        let mut replies_seen = 0usize;

        while result.queries_sent < LOOKUP_MAX_QUERIES
            && result.rounds < LOOKUP_MAX_ROUNDS
            && Instant::now() < deadline
        {
            // Gather up to alpha unqueried candidates: unknown-id routers first (they are the
            // only seeds), then the closest members of the closest-set, already sorted.
            let mut batch: Vec<(SocketAddr, Vec<u8>, u16)> = Vec::new();
            let mut batch_addrs: Vec<SocketAddr> = Vec::new();
            while batch.len() < LOOKUP_ALPHA {
                if let Some(position) = router_queue.iter().position(|addr| {
                    !batch_addrs.contains(addr) && !result.nodes_visited.contains(addr)
                }) {
                    let addr = router_queue.remove(position);
                    let transaction = self.next_transaction();
                    batch_addrs.push(addr);
                    batch.push((
                        addr,
                        get_peers(transaction, &self.node.node_id(), &info),
                        transaction,
                    ));
                } else if let Some(index) = closest
                    .iter()
                    .position(|c| !c.queried && !batch_addrs.contains(&c.addr))
                {
                    closest[index].queried = true;
                    let addr = closest[index].addr;
                    let transaction = self.next_transaction();
                    batch_addrs.push(addr);
                    batch.push((
                        addr,
                        get_peers(transaction, &self.node.node_id(), &info),
                        transaction,
                    ));
                } else {
                    break;
                }
            }
            if batch.is_empty() {
                result.converged = true;
                result.notes.push(
                    "lookup converged: every candidate the replies offered has been queried"
                        .to_string(),
                );
                break;
            }

            // Snapshot the worst (largest) distance in a *full* set before the round, so the
            // improvement check compares against the pre-round closest-set, not a moving goal.
            let full_before = closest.len() >= LOOKUP_K;
            let worst_before = closest.last().map(|c| xor_distance(&c.id, &info));
            let mut improved = false;
            result.rounds += 1;
            result.queries_sent += batch.len();
            for addr in &batch_addrs {
                if !result.nodes_visited.contains(addr) {
                    result.nodes_visited.push(*addr);
                }
            }

            for (transaction, reply) in self.exchange_batch(&batch, deadline) {
                replies_seen += 1;
                let source = batch
                    .iter()
                    .find(|(_, _, t)| *t == transaction)
                    .map(|(addr, _, _)| *addr);
                let peers_ok = match parse_peers_response(&reply) {
                    Ok((found, token)) => {
                        for peer in found {
                            if !result.peers.contains(&peer) {
                                result.peers.push(peer);
                            }
                        }
                        if let (Some(token), Some(addr)) = (token, source) {
                            result.tokens.push((addr, token));
                        }
                        true
                    }
                    Err(error) => {
                        self.last_error = Some(format!("a DHT reply was refused: {error}"));
                        result.notes.push(format!(
                            "a get_peers reply (t={transaction:#06x}) was refused: {error}"
                        ));
                        false
                    }
                };
                let (closer, skipped_tail) = match parse_nodes_with_ids(&reply) {
                    Ok((nodes, skipped)) => (nodes, skipped),
                    Err(error) => {
                        // For a KRPC error reply the peers parse above already recorded the
                        // refusal; only a *decodable* reply with an undecodable nodes field
                        // gets this second, anomaly-level note.
                        if peers_ok {
                            result.notes.push(format!(
                                "a get_peers reply (t={transaction:#06x}) carried an undecodable nodes field: {error}"
                            ));
                        }
                        (Vec::new(), 0)
                    }
                };
                if peers_ok && skipped_tail > 0 {
                    // honest remainder bookkeeping (R4-TR6-C A2): a partial trailing entry
                    // is skipped and counted, never guessed into a node
                    result.notes.push(format!(
                        "a get_peers reply (t={transaction:#06x}) ended with {skipped_tail} byte(s) \
                         that do not complete a compact-node entry; skipped, not guessed"
                    ));
                }
                for (id, addr) in closer {
                    if closest.iter().any(|c| c.id == id || c.addr == addr)
                        || result.nodes_visited.contains(&addr)
                    {
                        continue;
                    }
                    let distance = xor_distance(&id, &info);
                    closest.push(LookupCandidate {
                        id,
                        addr,
                        queried: false,
                    });
                    match (full_before, worst_before) {
                        (true, Some(worst)) if distance < worst => improved = true,
                        (false, _) => improved = true,
                        _ => {}
                    }
                }
                closest.sort_by_key(|c| xor_distance(&c.id, &info));
                if closest.len() > LOOKUP_K {
                    closest.truncate(LOOKUP_K);
                }
            }

            if !improved {
                result.converged = true;
                result.notes.push(format!(
                    "lookup converged after {} round(s): the last round produced no closer nodes",
                    result.rounds
                ));
                break;
            }
        }

        if result.queries_sent >= LOOKUP_MAX_QUERIES {
            result.notes.push(format!(
                "the query cap ({LOOKUP_MAX_QUERIES}) ended the walk before convergence could be claimed"
            ));
        }
        if result.rounds >= LOOKUP_MAX_ROUNDS {
            result.notes.push(format!(
                "the round cap ({LOOKUP_MAX_ROUNDS}) ended the walk before convergence could be claimed"
            ));
        }
        if result.queries_sent > 0 && replies_seen == 0 {
            return Err(format!(
                "the iterative lookup of {} sent {} get_peers query(ies) and none was answered \
                 within {timeout_ms} ms — the nodes are unreachable",
                infohash.trim(),
                result.queries_sent
            ));
        }
        Ok(result)
    }

    /// Announces this node for `infohash` on `port`. An empty `token` reuses the token the most
    /// recent `get_peers` reply returned for that same hash; otherwise the given token's bytes
    /// are sent as-is. Fails explicitly when there is no token, no resolvable router, or no
    /// acknowledgement within the wait window — an announce is never claimed as delivered
    /// without a reply saying so.
    pub fn announce(&mut self, infohash: &str, port: u16, token: &str) -> Result<(), String> {
        let info = decode_info_hash(infohash)?;
        let token_bytes: Vec<u8> = if token.is_empty() {
            match &self.last_token {
                Some((hash, stored)) if *hash == info => stored.clone(),
                _ => {
                    return Err(
                        "no announce token: run find_peers first or pass the token a \
                                get_peers reply returned"
                            .to_string(),
                    )
                }
            }
        } else {
            token.as_bytes().to_vec()
        };
        let (routers, unresolved) = self.node.resolved_routers();
        if routers.is_empty() {
            return Err(format!(
                "no DHT router hint could be resolved; the announce was not sent ({})",
                unresolved.join("; ")
            ));
        }
        let deadline = Instant::now() + Duration::from_millis(ANNOUNCE_WAIT_MS);
        for addr in routers.iter().take(4) {
            let transaction = self.next_transaction();
            let query = announce_peer(transaction, &self.node.node_id(), &info, port, &token_bytes);
            if let Some(reply) = self.exchange(&query, addr, deadline) {
                return parse_peers_response(&reply).map(|_| ());
            }
        }
        Err(format!(
            "no DHT router acknowledged the announce of {} within {ANNOUNCE_WAIT_MS} ms; the \
             datagram may still have arrived, but that is not claimed as success",
            infohash.trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::torrent_meta::encode;

    const HASH: &str = "08ada5a7a6183aae1e09d831df6748d566095a10";

    // ── structural KRPC checks ────────────────────────────────────────────────

    /// Parses a datagram into its KRPC top-level dictionary, failing the test when the bytes
    /// are not valid, trailing-byte-free bencode. Assertions are made on the parsed shape —
    /// what a correct BEP-5 peer must produce — not on one hand-typed byte layout.
    fn krpc_dict(bytes: &[u8]) -> BValue {
        match parse(bytes) {
            Ok(value @ BValue::Dict(_)) => value,
            Ok(other) => panic!("expected a KRPC dictionary, got {other:?}"),
            Err(error) => panic!("the produced datagram is not valid bencode: {error}"),
        }
    }

    /// The dictionary keys in wire order — the encoder writes them byte-sorted, so asserting
    /// on this sequence doubles as a sortedness check.
    fn dict_keys(dict: &BValue) -> Vec<Vec<u8>> {
        match dict {
            BValue::Dict(entries) => entries.iter().map(|(key, _)| key.clone()).collect(),
            _ => panic!("expected a dictionary, got {dict:?}"),
        }
    }

    /// A byte-string field, failing the test when it is missing or of another type.
    fn bytes_field(dict: &BValue, key: &str) -> Vec<u8> {
        dict.dict_get(key)
            .and_then(BValue::as_bytes)
            .unwrap_or_else(|| panic!("field '{key}' is missing or not a byte string"))
            .to_vec()
    }

    // ── request builders: the KRPC wire shapes, checked structurally ─────────

    #[test]
    fn a_ping_request_carries_t_id_y_and_q_fields() {
        let root = krpc_dict(&ping(0x1234, &[0xAB; 20]));
        // the top level is exactly the KRPC four keys, written byte-sorted
        assert_eq!(
            dict_keys(&root),
            [b"a".to_vec(), b"q".to_vec(), b"t".to_vec(), b"y".to_vec()]
        );
        let arguments = root
            .dict_get("a")
            .expect("the ping query carries an a-dict");
        assert_eq!(dict_keys(arguments), [b"id".to_vec()]);
        assert_eq!(bytes_field(arguments, "id"), vec![0xAB; 20]);
        assert_eq!(bytes_field(&root, "q"), b"ping".to_vec());
        assert_eq!(bytes_field(&root, "t"), vec![0x12, 0x34]);
        assert_eq!(bytes_field(&root, "y"), b"q".to_vec());
    }

    #[test]
    fn a_get_peers_request_names_the_info_hash_after_the_id() {
        let root = krpc_dict(&get_peers(7, &[0x01; 20], &[0x02; 20]));
        let arguments = root
            .dict_get("a")
            .expect("the get_peers query carries an a-dict");
        // the a-dict keys are byte-sorted, as bencode dictionaries must be: id < info_hash
        assert_eq!(
            dict_keys(arguments),
            [b"id".to_vec(), b"info_hash".to_vec()]
        );
        assert_eq!(bytes_field(arguments, "id"), vec![0x01; 20]);
        assert_eq!(bytes_field(arguments, "info_hash"), vec![0x02; 20]);
        assert_eq!(bytes_field(&root, "q"), b"get_peers".to_vec());
        assert_eq!(bytes_field(&root, "t"), vec![0x00, 0x07]);
        assert_eq!(bytes_field(&root, "y"), b"q".to_vec());
    }

    #[test]
    fn a_find_node_request_carries_the_lookup_target() {
        let root = krpc_dict(&find_node(0xDEAD, &[0x03; 20], &[0x04; 20]));
        let arguments = root
            .dict_get("a")
            .expect("the find_node query carries an a-dict");
        assert_eq!(dict_keys(arguments), [b"id".to_vec(), b"target".to_vec()]);
        assert_eq!(bytes_field(arguments, "id"), vec![0x03; 20]);
        assert_eq!(bytes_field(arguments, "target"), vec![0x04; 20]);
        assert_eq!(bytes_field(&root, "q"), b"find_node".to_vec());
        assert_eq!(bytes_field(&root, "t"), vec![0xDE, 0xAD]);
        assert_eq!(bytes_field(&root, "y"), b"q".to_vec());
    }

    #[test]
    fn an_announce_peer_request_carries_port_token_and_implied_port() {
        let bytes = announce_peer(9, &[0x05; 20], &[0x06; 20], 6881, b"ABCD");
        let root = krpc_dict(&bytes);
        let arguments = root
            .dict_get("a")
            .expect("the announce query carries an a-dict");
        // the a-dictionary keys are sorted, as bencode dictionaries must be
        assert_eq!(
            dict_keys(arguments),
            [
                b"id".to_vec(),
                b"implied_port".to_vec(),
                b"info_hash".to_vec(),
                b"port".to_vec(),
                b"token".to_vec(),
            ]
        );
        assert_eq!(bytes_field(arguments, "id"), vec![0x05; 20]);
        assert_eq!(
            arguments.dict_get("implied_port").and_then(BValue::as_int),
            Some(0)
        );
        assert_eq!(bytes_field(arguments, "info_hash"), vec![0x06; 20]);
        assert_eq!(
            arguments.dict_get("port").and_then(BValue::as_int),
            Some(6881)
        );
        assert_eq!(bytes_field(arguments, "token"), b"ABCD".to_vec());
        assert_eq!(bytes_field(&root, "q"), b"announce_peer".to_vec());
        assert_eq!(bytes_field(&root, "t"), vec![0x00, 0x09]);
        assert_eq!(bytes_field(&root, "y"), b"q".to_vec());
    }

    // ── response parser: hand-built bencoded replies, no network ─────────────

    /// A `y:"r"` reply for transaction `AB`, assembled with the crate's own bencode encoder
    /// around the given `r` fields (id + optional nodes/token/values). The previous
    /// hand-written bytes closed the dict before `t`/`y` and left trailing garbage, so the
    /// fixture is now built structurally and is valid KRPC by construction.
    fn reply_with(values: &[&[u8]], token: Option<&[u8]>, nodes: Option<&[u8]>) -> Vec<u8> {
        let mut reply_fields = vec![(b"id".to_vec(), BValue::Bytes(vec![0x11; 20]))];
        if let Some(nodes) = nodes {
            reply_fields.push((b"nodes".to_vec(), BValue::Bytes(nodes.to_vec())));
        }
        if let Some(token) = token {
            reply_fields.push((b"token".to_vec(), BValue::Bytes(token.to_vec())));
        }
        if !values.is_empty() {
            reply_fields.push((
                b"values".to_vec(),
                BValue::List(
                    values
                        .iter()
                        .map(|raw| BValue::Bytes(raw.to_vec()))
                        .collect(),
                ),
            ));
        }
        encode(&BValue::Dict(vec![
            (b"r".to_vec(), BValue::Dict(reply_fields)),
            (b"t".to_vec(), BValue::Bytes(b"AB".to_vec())),
            (b"y".to_vec(), BValue::Bytes(b"r".to_vec())),
        ]))
    }

    #[test]
    fn compact_peers_are_decoded_six_bytes_at_a_time() {
        let peer = [1u8, 2, 3, 4, 0x16, 0x2E]; // 1.2.3.4:5678
        let bytes = reply_with(&[&peer], None, None);
        let (peers, token) = parse_peers_response(&bytes).unwrap();
        assert_eq!(peers, vec!["1.2.3.4:5678".parse::<SocketAddr>().unwrap()]);
        assert_eq!(token, None);
    }

    #[test]
    fn a_reply_token_is_returned_for_the_announce() {
        let peer = [10u8, 0, 0, 1, 0x1F, 0x90];
        let bytes = reply_with(&[&peer], Some(b"TK"), None);
        let (peers, token) = parse_peers_response(&bytes).unwrap();
        assert_eq!(peers.len(), 1);
        assert_eq!(token, Some(b"TK".to_vec()));
    }

    #[test]
    fn ipv6_compact_values_are_eighteen_bytes() {
        let mut peer = vec![0x20u8, 0x01, 0x0D, 0xB8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
        peer.extend_from_slice(&[0, 80]); // port 80
        let bytes = reply_with(&[&peer], None, None);
        let (peers, _) = parse_peers_response(&bytes).unwrap();
        assert_eq!(
            peers,
            vec!["[2001:db8::1]:80".parse::<SocketAddr>().unwrap()]
        );
    }

    #[test]
    fn malformed_value_entries_are_skipped_not_faked() {
        let good = [1u8, 2, 3, 4, 0, 80];
        let bytes = reply_with(&[b"ABCD", &good], None, None); // 4 bytes is not a compact peer
        let (peers, _) = parse_peers_response(&bytes).unwrap();
        assert_eq!(peers, vec!["1.2.3.4:80".parse::<SocketAddr>().unwrap()]);
    }

    #[test]
    fn nodes_are_handled_without_confusing_the_peer_list() {
        // two 26-byte nodes: 20-byte id + 6-byte compact peer
        let mut nodes = vec![0x20u8; 20];
        nodes.extend_from_slice(&[10, 0, 0, 1, 0x1F, 0x90]);
        nodes.extend(std::iter::repeat_n(0x21, 20));
        nodes.extend_from_slice(&[10, 0, 0, 2, 0x1F, 0x91]);
        let bytes = reply_with(&[], None, Some(&nodes));
        let (peers, token) = parse_peers_response(&bytes).unwrap();
        assert!(peers.is_empty());
        assert_eq!(token, None);
        let (closer, skipped) = parse_nodes_response(&bytes).unwrap();
        assert_eq!(skipped, 0, "whole entries leave no remainder");
        assert_eq!(
            closer,
            vec![
                "10.0.0.1:8080".parse::<SocketAddr>().unwrap(),
                "10.0.0.2:8081".parse::<SocketAddr>().unwrap(),
            ]
        );
    }

    #[test]
    fn an_error_reply_is_reported_with_its_message() {
        // {"e": [201, "Method Not Found"], "t": "AB", "y": "e"}, encoded by the crate itself
        let bytes = encode(&BValue::Dict(vec![
            (
                b"e".to_vec(),
                BValue::List(vec![
                    BValue::Int(201),
                    BValue::Bytes(b"Method Not Found".to_vec()),
                ]),
            ),
            (b"t".to_vec(), BValue::Bytes(b"AB".to_vec())),
            (b"y".to_vec(), BValue::Bytes(b"e".to_vec())),
        ]));
        let error = parse_peers_response(&bytes).expect_err("an error reply must fail");
        assert!(error.contains("Method Not Found"), "{error}");
    }

    #[test]
    fn garbage_is_refused_not_guessed() {
        assert!(parse_peers_response(b"not-bencode").is_err());
        assert!(parse_peers_response(b"").is_err());
    }

    // ── info-hash forms ──────────────────────────────────────────────────────

    #[test]
    fn an_info_hash_is_hex_or_base32_and_nothing_else() {
        let hash = decode_info_hash(HASH).unwrap();
        // the RFC 4648 base32 spelling of exactly those 20 bytes, as magnets carry it
        const BASE32: &str = "BCW2LJ5GDA5K4HQJ3AY56Z2I2VTASWQQ";
        assert_eq!(decode_info_hash(BASE32).unwrap(), hash);
        assert_eq!(decode_info_hash(&BASE32.to_lowercase()).unwrap(), hash);
        assert!(decode_info_hash("tooshort").is_err());
        assert!(decode_info_hash(&"g".repeat(40)).is_err()); // 'g' is neither hex nor 32 chars
        assert!(decode_info_hash(&"1".repeat(32)).is_err()); // '1' is outside the base32 alphabet
    }

    // ── loopback behaviour: a fake router, no external network ───────────────

    /// A UDP socket that answers `ping`, `get_peers` (with one compact peer and a token) and
    /// `announce_peer` the way a DHT node would — each reply is assembled with the crate
    /// encoder as `{"t": <the query's txn>, "y": "r", "r": {"id": <20 bytes>, ...}}`, so the
    /// client's real code path runs end to end against loopback only.
    fn spawn_fake_router() -> SocketAddr {
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = sock.local_addr().unwrap();
        std::thread::spawn(move || {
            let mut buffer = [0u8; 2048];
            for _ in 0..12 {
                let (size, from) = match sock.recv_from(&mut buffer) {
                    Ok(value) => value,
                    Err(_) => break,
                };
                let Ok(root) = parse(&buffer[..size]) else {
                    continue;
                };
                let Some(query) = root.dict_get("q").and_then(BValue::as_bytes) else {
                    continue;
                };
                let Some(transaction) = root
                    .dict_get("t")
                    .and_then(BValue::as_bytes)
                    .filter(|t| t.len() == 2)
                else {
                    continue;
                };
                // r carries this node's id; get_peers also gets the announce token and one
                // compact peer (127.0.0.1:5)
                let mut reply_fields = vec![(b"id".to_vec(), BValue::Bytes(vec![0x11; 20]))];
                match query {
                    b"get_peers" => {
                        reply_fields.push((b"token".to_vec(), BValue::Bytes(b"TK".to_vec())));
                        reply_fields.push((
                            b"values".to_vec(),
                            BValue::List(vec![BValue::Bytes(vec![127, 0, 0, 1, 0, 5])]),
                        ));
                    }
                    b"ping" | b"announce_peer" => {}
                    _ => continue,
                }
                let reply = encode(&BValue::Dict(vec![
                    (b"r".to_vec(), BValue::Dict(reply_fields)),
                    (b"t".to_vec(), BValue::Bytes(transaction.to_vec())),
                    (b"y".to_vec(), BValue::Bytes(b"r".to_vec())),
                ]));
                let _ = sock.send_to(&reply, from);
            }
        });
        addr
    }

    #[test]
    fn a_loopback_router_answers_find_peers_with_its_values() {
        let router = spawn_fake_router();
        let mut client = DhtClient::from_hints(&[router.to_string()], 3000)
            .expect("the loopback router answers");
        let peers = client.find_peers(HASH, 10, 3000);
        assert_eq!(peers, vec!["127.0.0.1:5".parse::<SocketAddr>().unwrap()]);
        assert!(client.last_error().is_none(), "{:?}", client.last_error());
    }

    #[test]
    fn find_peers_stops_at_the_requested_count() {
        let router = spawn_fake_router();
        let mut client = DhtClient::from_hints(&[router.to_string()], 3000).unwrap();
        assert_eq!(client.find_peers(HASH, 1, 3000).len(), 1);
    }

    #[test]
    fn an_invalid_info_hash_returns_an_empty_list_and_an_explicit_error() {
        let router = spawn_fake_router();
        let mut client = DhtClient::from_hints(&[router.to_string()], 3000).unwrap();
        assert!(client.find_peers("not-a-hash", 10, 1000).is_empty());
        assert!(
            client
                .last_error()
                .unwrap_or_default()
                .contains("40 hex or 32 base32"),
            "{:?}",
            client.last_error()
        );
    }

    #[test]
    fn announce_reuses_the_token_the_peers_came_with() {
        let router = spawn_fake_router();
        let mut client = DhtClient::from_hints(&[router.to_string()], 3000).unwrap();
        let peers = client.find_peers(HASH, 10, 3000);
        assert!(!peers.is_empty());
        // empty token: the client must reuse the remembered one instead of failing
        client
            .announce(HASH, 5, "")
            .expect("the loopback router acknowledges the announce");
    }

    #[test]
    fn announce_without_a_token_is_refused_honestly() {
        let router = spawn_fake_router();
        let mut client = DhtClient::from_hints(&[router.to_string()], 3000).unwrap();
        let error = client
            .announce(HASH, 5, "")
            .expect_err("no token was seen, so the announce must refuse");
        assert!(error.contains("no announce token"), "{error}");
    }

    #[test]
    fn bootstrap_reports_a_router_that_never_answers() {
        // 127.0.0.1:1 — nothing listens there; the unconnected socket just times out.
        let error =
            DhtNode::bootstrap(&["127.0.0.1:1".to_string()], 300).expect_err("silence is failure");
        assert!(error.contains("answered within 300 ms"), "{error}");
    }

    #[test]
    fn bootstrap_keeps_the_hints_and_binds_an_ephemeral_port() {
        let router = spawn_fake_router();
        let node = DhtNode::bootstrap(&[router.to_string()], 3000).unwrap();
        assert_eq!(node.routers(), &[router.to_string()]);
        assert_eq!(node.local_addr().unwrap().ip().to_string(), "0.0.0.0");
        assert!(node.node_id() != [0u8; 20]);
    }

    #[test]
    fn the_default_router_list_is_the_public_routers() {
        let routers = default_routers();
        assert!(!routers.is_empty());
        // the AFRAIM72_DHT_BOOTSTRAP override (DIFFERENCES #46) may replace the list wholesale,
        // so the public-router shape is only asserted when the environment does not override it
        if std::env::var_os("AFRAIM72_DHT_BOOTSTRAP").is_none() {
            assert!(routers
                .iter()
                .any(|router| router.contains("router.bittorrent.com:6881")));
            assert!(routers
                .iter()
                .all(|router| router.rsplit(':').next().unwrap() == "6881"));
        }
    }

    // ── iterative converging lookup (BEP 5): mock nodes on loopback only ─────

    /// A mock DHT node: a real UDP socket on 127.0.0.1 with a fixed id, the closer nodes its
    /// `get_peers` replies advertise, the peers (compact values) it hands out and its token.
    /// Every reply is assembled with the crate encoder, so the client's real code path runs.
    struct MockSpec {
        id: [u8; 20],
        closer: Vec<([u8; 20], SocketAddr)>,
        peers: Vec<SocketAddr>,
        token: Option<Vec<u8>>,
    }

    fn compact_v4_bytes(addr: &SocketAddr) -> Vec<u8> {
        match addr.ip() {
            IpAddr::V4(ip) => {
                let mut raw = ip.octets().to_vec();
                raw.extend_from_slice(&addr.port().to_be_bytes());
                raw
            }
            other => panic!("the mock topology uses IPv4 only, got {other}"),
        }
    }

    fn spawn_mock(sock: UdpSocket, spec: MockSpec, max_datagrams: usize) {
        let _ = sock.set_read_timeout(Some(Duration::from_secs(3)));
        std::thread::spawn(move || {
            let mut buffer = [0u8; 2048];
            for _ in 0..max_datagrams {
                let (size, from) = match sock.recv_from(&mut buffer) {
                    Ok(value) => value,
                    Err(_) => break,
                };
                let Ok(root) = parse(&buffer[..size]) else {
                    continue;
                };
                let Some(query) = root.dict_get("q").and_then(BValue::as_bytes) else {
                    continue;
                };
                let Some(transaction) = root
                    .dict_get("t")
                    .and_then(BValue::as_bytes)
                    .filter(|t| t.len() == 2)
                else {
                    continue;
                };
                let mut reply_fields = vec![(b"id".to_vec(), BValue::Bytes(spec.id.to_vec()))];
                match query {
                    b"get_peers" => {
                        if !spec.closer.is_empty() {
                            let mut nodes = Vec::new();
                            for (id, addr) in &spec.closer {
                                nodes.extend_from_slice(id);
                                nodes.extend_from_slice(&compact_v4_bytes(addr));
                            }
                            reply_fields.push((b"nodes".to_vec(), BValue::Bytes(nodes)));
                        }
                        if let Some(token) = &spec.token {
                            reply_fields.push((b"token".to_vec(), BValue::Bytes(token.clone())));
                        }
                        if !spec.peers.is_empty() {
                            reply_fields.push((
                                b"values".to_vec(),
                                BValue::List(
                                    spec.peers
                                        .iter()
                                        .map(|peer| BValue::Bytes(compact_v4_bytes(peer)))
                                        .collect(),
                                ),
                            ));
                        }
                    }
                    b"ping" => {}
                    _ => continue,
                }
                let reply = encode(&BValue::Dict(vec![
                    (b"r".to_vec(), BValue::Dict(reply_fields)),
                    (b"t".to_vec(), BValue::Bytes(transaction.to_vec())),
                    (b"y".to_vec(), BValue::Bytes(b"r".to_vec())),
                ]));
                let _ = sock.send_to(&reply, from);
            }
        });
    }

    fn bind_mock() -> (UdpSocket, SocketAddr) {
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = sock.local_addr().unwrap();
        (sock, addr)
    }

    /// A node id exactly `delta` away from `info` in the first byte (distance = delta).
    fn id_at(info: &[u8; 20], delta: u8) -> [u8; 20] {
        let mut id = *info;
        id[0] ^= delta;
        id
    }

    const LOOKUP_PEER: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 7);

    #[test]
    fn an_iterative_lookup_converges_through_a_chain_of_closer_nodes() {
        let info = decode_info_hash(HASH).unwrap();
        // A (router, far id) -> B, C (closer) -> B -> D (closest, has the peer)
        let (a_sock, a_addr) = bind_mock();
        let (b_sock, b_addr) = bind_mock();
        let (c_sock, c_addr) = bind_mock();
        let (d_sock, d_addr) = bind_mock();
        let id_a = id_at(&info, 0x7F);
        let id_b = id_at(&info, 0x04);
        let id_c = id_at(&info, 0x02);
        let id_d = id_at(&info, 0x01);
        spawn_mock(
            a_sock,
            MockSpec {
                id: id_a,
                closer: vec![(id_b, b_addr), (id_c, c_addr)],
                peers: vec![],
                token: None,
            },
            8,
        );
        spawn_mock(
            b_sock,
            MockSpec {
                id: id_b,
                closer: vec![(id_d, d_addr)],
                peers: vec![],
                token: None,
            },
            8,
        );
        spawn_mock(
            c_sock,
            MockSpec {
                id: id_c,
                closer: vec![],
                peers: vec![],
                token: None,
            },
            8,
        );
        spawn_mock(
            d_sock,
            MockSpec {
                id: id_d,
                closer: vec![],
                peers: vec![LOOKUP_PEER],
                token: Some(b"TK1".to_vec()),
            },
            8,
        );

        let mut client = DhtClient::from_hints(&[a_addr.to_string()], 1000)
            .expect("the router answers its ping");
        let lookup = client
            .lookup_peers_iterative(HASH, 2000)
            .expect("the walk converges on loopback");

        assert_eq!(lookup.peers, vec![LOOKUP_PEER], "{lookup:?}");
        assert_eq!(
            lookup.nodes_visited_count(),
            4,
            "router A plus B, C, D: {:?}",
            lookup.nodes_visited
        );
        assert_eq!(lookup.rounds, 3, "A, then B and C, then D");
        assert_eq!(lookup.queries_sent, 4);
        assert!(lookup.converged, "{lookup:?}");
        assert!(
            lookup.tokens.contains(&(d_addr, b"TK1".to_vec())),
            "{lookup:?}"
        );
        println!(
            "LOOKUP raw numbers: nodes_visited={} queries_sent={} rounds={} converged={} peers={} notes={:?}",
            lookup.nodes_visited_count(),
            lookup.queries_sent,
            lookup.rounds,
            lookup.converged,
            lookup.peers.len(),
            lookup.notes
        );
    }

    #[test]
    fn an_iterative_lookup_stops_at_the_round_cap_when_nodes_keep_getting_closer() {
        let info = decode_info_hash(HASH).unwrap();
        // Topology: a far router A hands out 3 level-0 nodes; every node hands out 3 nodes of
        // the next level, whose ids sit at roughly half the previous XOR distance (0x80, 0x40,
        // 0x20, ... down to 0x00, with a per-slot byte so all ids stay distinct — the lookup
        // deduplicates by id, as a real DHT requires). Every round therefore improves, so the
        // honest round cap (8) — not convergence — must end the walk, and the result says so.
        const LEVELS: usize = 9; // deltas 0x80>>0 .. 0x80>>8
        let level_id = |level: usize, slot: usize| {
            let mut id = info;
            id[0] ^= (0x80u16 >> level) as u8;
            id[1] ^= slot as u8; // distinct ids inside one level, distance still ~delta(level)
            id
        };
        let mut sockets: Vec<(UdpSocket, SocketAddr)> = Vec::new();
        for _ in 0..(1 + LEVELS * 3) {
            sockets.push(bind_mock());
        }
        let addrs: Vec<SocketAddr> = sockets.iter().map(|(_, addr)| *addr).collect();
        let mut specs: Vec<(UdpSocket, MockSpec)> = Vec::new();
        let (first_sock, _) = sockets.remove(0);
        specs.push((
            first_sock,
            MockSpec {
                id: id_at(&info, 0xFF),
                closer: (0..3)
                    .map(|slot| (level_id(0, slot), addrs[1 + slot]))
                    .collect(),
                peers: vec![],
                token: None,
            },
        ));
        for level in 0..LEVELS {
            for slot in 0..3usize {
                let (sock, _) = sockets.remove(0);
                let closer: Vec<([u8; 20], SocketAddr)> = if level + 1 < LEVELS {
                    (0..3)
                        .map(|next| (level_id(level + 1, next), addrs[1 + (level + 1) * 3 + next]))
                        .collect()
                } else {
                    vec![]
                };
                specs.push((
                    sock,
                    MockSpec {
                        id: level_id(level, slot),
                        closer,
                        peers: vec![],
                        token: None,
                    },
                ));
            }
        }
        debug_assert!(sockets.is_empty());
        for (sock, spec) in specs {
            spawn_mock(sock, spec, 8);
        }

        let mut client = DhtClient::from_hints(&[addrs[0].to_string()], 1000)
            .expect("the router answers its ping");
        let lookup = client
            .lookup_peers_iterative(HASH, 3000)
            .expect("replies keep arriving");

        assert_eq!(lookup.rounds, LOOKUP_MAX_ROUNDS, "{lookup:?}");
        assert!(
            !lookup.converged,
            "a cap-ended walk is not convergence: {lookup:?}"
        );
        assert!(
            lookup
                .notes
                .iter()
                .any(|note| note.contains(&format!("round cap ({})", LOOKUP_MAX_ROUNDS))),
            "{lookup:?}"
        );
        assert!(lookup.queries_sent <= LOOKUP_MAX_QUERIES, "{lookup:?}");
        assert_eq!(
            lookup.queries_sent,
            1 + 3 * (LOOKUP_MAX_ROUNDS - 1),
            "alpha-bounded rounds: {lookup:?}"
        );
        assert_eq!(lookup.nodes_visited_count(), lookup.queries_sent);
        assert!(lookup.peers.is_empty(), "the mock swarm has no peers");
        println!(
            "ROUND-CAP raw numbers: nodes_visited={} queries_sent={} rounds={} converged={} notes={:?}",
            lookup.nodes_visited_count(),
            lookup.queries_sent,
            lookup.rounds,
            lookup.converged,
            lookup.notes
        );
    }

    #[test]
    fn a_lookup_where_no_node_answers_is_an_honest_error() {
        let info = decode_info_hash(HASH).unwrap();
        // answers pings (so bootstrap works) but never answers get_peers
        let (sock, addr) = bind_mock();
        spawn_mock(
            sock,
            MockSpec {
                id: id_at(&info, 0x7F),
                closer: vec![],
                peers: vec![],
                token: None,
            },
            1,
        );
        let mut client = DhtClient::from_hints(&[addr.to_string()], 500).unwrap();
        let error = client
            .lookup_peers_iterative(HASH, 600)
            .expect_err("silence is never an empty success");
        assert!(error.contains("none was answered"), "{error}");
        assert!(error.contains("sent 1"), "{error}");
    }

    #[test]
    fn an_invalid_info_hash_is_refused_before_any_datagram() {
        let router = spawn_fake_router();
        let mut client = DhtClient::from_hints(&[router.to_string()], 1000).unwrap();
        let error = client
            .lookup_peers_iterative("not-a-hash", 500)
            .expect_err("an undecodable info hash is an explicit error");
        assert!(error.contains("40 hex or 32 base32"), "{error}");
    }

    #[test]
    fn nodes_with_ids_parser_keeps_the_20_byte_ids() {
        let info = decode_info_hash(HASH).unwrap();
        let addr: SocketAddr = "10.0.0.9:6881".parse().unwrap();
        let mut nodes = id_at(&info, 0x10).to_vec();
        nodes.extend_from_slice(&[10, 0, 0, 9, 0x1A, 0xE1]);
        let bytes = reply_with(&[], None, Some(&nodes));
        let (with_ids, skipped) = parse_nodes_with_ids(&bytes).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(with_ids, vec![(id_at(&info, 0x10), addr)]);
        // the plain address parser still works on the same datagram
        let (plain, _) = parse_nodes_response(&bytes).unwrap();
        assert_eq!(plain, vec![addr]);
    }

    // ── nodes6 (BEP 5 IPv6 compact nodes): the 38-byte stride, fixed R4-TR6F-E ─

    /// A `y:"r"` reply carrying only an `r.nodes6` byte string, assembled with the crate's
    /// own encoder — the same fixture shape the challenger's D1 used.
    fn reply_with_nodes6(nodes6: &[u8]) -> Vec<u8> {
        encode(&BValue::Dict(vec![
            (
                b"r".to_vec(),
                BValue::Dict(vec![
                    (b"id".to_vec(), BValue::Bytes(vec![0x11; 20])),
                    (b"nodes6".to_vec(), BValue::Bytes(nodes6.to_vec())),
                ]),
            ),
            (b"t".to_vec(), BValue::Bytes(b"AB".to_vec())),
            (b"y".to_vec(), BValue::Bytes(b"r".to_vec())),
        ]))
    }

    /// One 38-byte BEP 5 IPv6 node entry: 20-byte id + 16-byte address + 2-byte port.
    fn node_entry_v6(id_fill: u8, address_tail: u8, port: u16) -> Vec<u8> {
        let mut raw = vec![id_fill; 20];
        raw.extend_from_slice(&[
            0xFE,
            0x80,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            address_tail,
        ]);
        raw.extend_from_slice(&port.to_be_bytes());
        raw
    }

    #[test]
    fn nodes6_entries_are_38_bytes_and_decode() {
        // R4-TR6-C A2b (live-proven): the parsers strode 42 bytes while a BEP 5 IPv6 entry
        // is 20 (id) + 18 (compact peer) = 38 — every valid nodes6 list came out empty and
        // IPv6 node discovery was dead. Two honest entries must now yield two nodes in both
        // parsers.
        let mut nodes6 = node_entry_v6(0xA1, 1, 6881);
        nodes6.extend_from_slice(&node_entry_v6(0xA2, 2, 6882));
        let bytes = reply_with_nodes6(&nodes6);

        let (addrs, skipped) = parse_nodes_response(&bytes).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(
            addrs,
            vec![
                "[fe80::1]:6881".parse::<SocketAddr>().unwrap(),
                "[fe80::2]:6882".parse::<SocketAddr>().unwrap(),
            ]
        );

        let (with_ids, skipped) = parse_nodes_with_ids(&bytes).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(
            with_ids,
            vec![
                (
                    [0xA1u8; 20],
                    "[fe80::1]:6881".parse::<SocketAddr>().unwrap()
                ),
                (
                    [0xA2u8; 20],
                    "[fe80::2]:6882".parse::<SocketAddr>().unwrap()
                ),
            ]
        );
    }

    #[test]
    fn a_nodes_tail_that_does_not_complete_an_entry_is_skipped_and_counted() {
        // one 26-byte v4 entry plus a 5-byte junk tail: the tail is neither decoded nor an
        // error — it is skipped and its byte count returned (module honesty rule)
        let mut nodes = vec![0x20u8; 20];
        nodes.extend_from_slice(&[10, 0, 0, 1, 0x1F, 0x90]);
        nodes.extend_from_slice(b"junk5");
        let bytes = reply_with(&[], None, Some(&nodes));
        let (addrs, skipped) = parse_nodes_response(&bytes).unwrap();
        assert_eq!(addrs, vec!["10.0.0.1:8080".parse::<SocketAddr>().unwrap()]);
        assert_eq!(
            skipped, 5,
            "the junk tail is counted, not invented into a node"
        );

        // the legacy 42-byte shape: one valid 38-byte IPv6 entry + a 4-byte remainder —
        // exactly what the old 42-stride would have mis-split
        let mut nodes6 = node_entry_v6(0xA1, 1, 6881);
        nodes6.extend_from_slice(&[0, 0, 0, 0]);
        let bytes = reply_with_nodes6(&nodes6);
        let (addrs, skipped) = parse_nodes_response(&bytes).unwrap();
        assert_eq!(addrs, vec!["[fe80::1]:6881".parse::<SocketAddr>().unwrap()]);
        assert_eq!(skipped, 4);

        // a lone 7-byte nodes field: nothing decodes, the whole field is the counted tail
        let bytes = reply_with(&[], None, Some(&[0u8; 7]));
        let (addrs, skipped) = parse_nodes_response(&bytes).unwrap();
        assert!(addrs.is_empty());
        assert_eq!(skipped, 7);
    }

    // ── forged replies / transaction ids (R4-TR6-C D7, fixed) ─────────────────

    #[test]
    fn a_forged_reply_from_a_foreign_socket_is_ignored_and_the_honest_one_wins() {
        // The challenger's D7 shape, rebuilt and defeated: an honest router answers with
        // 7.7.7.7:77, while a SECOND socket — the forger — reflays every query's exact
        // transaction id back with the attacker's peer 6.6.6.6:66, from its own port, plus
        // the old counter-guess flood. Before the fix the forged twin was adopted; now the
        // source check keeps the honest answer as the only accepted one.
        let router = UdpSocket::bind("127.0.0.1:0").unwrap();
        let forger = UdpSocket::bind("127.0.0.1:0").unwrap();
        let router_addr = router.local_addr().unwrap();
        let _forger_addr = forger.local_addr().unwrap();
        router
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        std::thread::spawn(move || {
            let mut buffer = [0u8; 2048];
            for _ in 0..8 {
                let (size, from) = match router.recv_from(&mut buffer) {
                    Ok(value) => value,
                    Err(_) => break,
                };
                let Ok(root) = parse(&buffer[..size]) else {
                    continue;
                };
                let Some(transaction) = root
                    .dict_get("t")
                    .and_then(BValue::as_bytes)
                    .filter(|t| t.len() == 2)
                    .map(Vec::from)
                else {
                    continue;
                };
                let values = |bytes: Vec<u8>, id: u8| {
                    BValue::Dict(vec![
                        (
                            b"r".to_vec(),
                            BValue::Dict(vec![
                                (b"id".to_vec(), BValue::Bytes(vec![id; 20])),
                                (b"values".to_vec(), BValue::List(vec![BValue::Bytes(bytes)])),
                            ]),
                        ),
                        (b"t".to_vec(), BValue::Bytes(transaction.clone())),
                        (b"y".to_vec(), BValue::Bytes(b"r".to_vec())),
                    ])
                };
                // the honest answer leaves from the very socket the query was sent to
                let honest = encode(&values(vec![7, 7, 7, 7, 0, 77], 0x11));
                let _ = router.send_to(&honest, from);
                // the forged twin carries the SAME transaction and the attacker's peer
                // 6.6.6.6:66 — but leaves from a different socket, so it must be ignored
                let forged = encode(&values(vec![6, 6, 6, 6, 0, 66], 0x22));
                let _ = forger.send_to(&forged, from);
                // plus the challenger's flood: pre-guessed counter transactions 2..6
                for guess in 2u16..6 {
                    let guessed = BValue::Dict(vec![
                        (
                            b"r".to_vec(),
                            BValue::Dict(vec![
                                (b"id".to_vec(), BValue::Bytes(vec![0x22; 20])),
                                (
                                    b"values".to_vec(),
                                    BValue::List(vec![BValue::Bytes(vec![6, 6, 6, 6, 0, 66])]),
                                ),
                            ]),
                        ),
                        (b"t".to_vec(), BValue::Bytes(guess.to_be_bytes().to_vec())),
                        (b"y".to_vec(), BValue::Bytes(b"r".to_vec())),
                    ]);
                    let _ = forger.send_to(&encode(&guessed), from);
                }
            }
        });

        let mut client = DhtClient::from_hints(&[router_addr.to_string()], 3000)
            .expect("the honest router answers its ping");
        let peers = client.find_peers(HASH, 10, 3000);
        assert_eq!(
            peers,
            vec!["7.7.7.7:77".parse::<SocketAddr>().unwrap()],
            "the forged 6.6.6.6:66 (right transaction, wrong source) must never be adopted"
        );
        assert!(client.last_error().is_none(), "{:?}", client.last_error());
    }

    #[test]
    fn transaction_seeds_are_not_a_predictable_counter() {
        // R4-TR6-C A5: the old ids enumerated 1,2,3… identically in every client. The seed
        // now mixes RNG + stack + clock (fresh_transaction_seed), so 32 draws cannot all
        // agree (the old code would have produced 32 identical first-ids after the same
        // number of steps).
        let seeds: Vec<u16> = (0..32).map(|_| fresh_transaction_seed()).collect();
        let distinct = seeds.iter().collect::<std::collections::HashSet<_>>().len();
        assert!(
            distinct >= 2,
            "32 seeds collapsed to one value — not seeded: {seeds:?}"
        );

        // and inside ONE client the ids stay distinct (the walk needs unique in-flight ids)
        let node = DhtNode {
            sock: UdpSocket::bind("127.0.0.1:0").unwrap(),
            id: [0u8; 20],
            router: Vec::new(),
        };
        let mut client = DhtClient::new(node);
        let first = client.next_transaction();
        let second = client.next_transaction();
        assert_ne!(first, second);
    }
    // ── Kademlia routing table (BEP 5) ────────────────────────────────────────

    fn zero_local() -> [u8; 20] {
        [0u8; 20]
    }

    fn addr_of(port: u16) -> SocketAddr {
        format!("127.0.0.1:{port}").parse().unwrap()
    }

    #[test]
    fn a_bucket_index_is_the_first_bit_that_differs_from_ours() {
        let table = RoutingTable::new(zero_local(), K_BUCKET_SIZE);
        let mut id = [0u8; 20];
        id[0] = 0x80;
        assert_eq!(table.bucket_index(&id), Some(0));
        let mut id = [0u8; 20];
        id[0] = 0x40;
        assert_eq!(table.bucket_index(&id), Some(1));
        let mut id = [0u8; 20];
        id[0] = 0x01;
        assert_eq!(table.bucket_index(&id), Some(7));
        let mut id = [0u8; 20];
        id[1] = 0x80;
        assert_eq!(table.bucket_index(&id), Some(8));
        // our own id belongs to no bucket: a node never stores itself
        assert_eq!(table.bucket_index(&zero_local()), None);
    }

    #[test]
    fn a_bucket_takes_k_nodes_and_then_refuses_more() {
        let mut table = RoutingTable::new(zero_local(), 4);
        for index in 0..4u8 {
            let mut id = [0u8; 20];
            id[0] = 0x80 | index;
            assert_eq!(
                table.insert(id, addr_of(7000 + u16::from(index))),
                InsertOutcome::Added
            );
        }
        let mut fifth = [0u8; 20];
        fifth[0] = 0x8F;
        assert_eq!(
            table.insert(fifth, addr_of(7010)),
            InsertOutcome::BucketFull
        );
        assert_eq!(table.bucket_len(0), 4);
        assert_eq!(table.len(), 4);
    }

    #[test]
    fn a_known_node_is_refreshed_in_place_not_duplicated() {
        let mut table = RoutingTable::new(zero_local(), 4);
        let mut id = [0u8; 20];
        id[0] = 0x80;
        assert_eq!(table.insert(id, addr_of(7001)), InsertOutcome::Added);
        assert_eq!(table.insert(id, addr_of(7002)), InsertOutcome::Refreshed);
        assert_eq!(table.len(), 1);
        assert_eq!(table.endpoints(), vec![addr_of(7002)]);
    }

    #[test]
    fn a_full_bucket_only_evicts_a_node_that_failed() {
        let mut table = RoutingTable::new(zero_local(), 2);
        let mut first = [0u8; 20];
        first[0] = 0x80;
        let mut second = [0u8; 20];
        second[0] = 0x81;
        table.insert(first, addr_of(7001));
        table.insert(second, addr_of(7002));
        let mut newcomer = [0u8; 20];
        newcomer[0] = 0x82;
        // every node in the bucket is live: the newcomer is refused
        assert!(!table.replace_failed(newcomer, addr_of(7003)));
        // after a failed query the stale node may be replaced
        assert!(!table.note_failure(addr_of(7001)));
        assert!(table.replace_failed(newcomer, addr_of(7003)));
        assert!(table.endpoints().contains(&addr_of(7003)));
        assert!(!table.endpoints().contains(&addr_of(7001)));
    }

    #[test]
    fn a_node_that_keeps_failing_is_dropped() {
        let mut table = RoutingTable::new(zero_local(), 2);
        let mut id = [0u8; 20];
        id[0] = 0x80;
        table.insert(id, addr_of(7001));
        assert!(!table.note_failure(addr_of(7001)));
        assert!(!table.note_failure(addr_of(7001)));
        assert!(
            table.note_failure(addr_of(7001)),
            "the third failure drops it"
        );
        assert!(table.is_empty());
    }

    #[test]
    fn closest_orders_by_xor_distance() {
        let mut table = RoutingTable::new(zero_local(), 8);
        for (index, byte) in [0x10u8, 0x01, 0x80].iter().enumerate() {
            let mut id = [0u8; 20];
            id[0] = *byte;
            table.insert(id, addr_of(7100 + index as u16));
        }
        let mut target = [0u8; 20];
        target[0] = 0x80;
        let closest = table.closest(&target, 8);
        // distances from 0x80: 0x00 (exact), 0x81, then 0x90
        assert_eq!(
            closest[0].id[0], 0x80,
            "the nearest node is the exact match"
        );
        assert_eq!(closest[1].id[0], 0x01);
        assert_eq!(closest[2].id[0], 0x10);
        assert_eq!(table.closest(&target, 2).len(), 2);
    }

    #[test]
    fn a_refresh_target_lands_in_the_bucket_it_was_drawn_for() {
        let table = RoutingTable::new([0x5Au8; 20], K_BUCKET_SIZE);
        for index in [0usize, 1, 7, 8, 63, 64, 159] {
            let target = table.random_target_in_bucket(index);
            assert_eq!(
                table.bucket_index(&target),
                Some(index),
                "bucket {index} produced a target in another bucket"
            );
        }
    }

    #[test]
    fn every_bucket_of_a_new_table_is_stale() {
        let table = RoutingTable::new(zero_local(), K_BUCKET_SIZE);
        assert_eq!(
            table
                .buckets_needing_refresh(Duration::from_secs(BUCKET_REFRESH_AFTER_SECS))
                .len(),
            160
        );
    }

    #[test]
    fn a_router_reply_feeds_the_table_and_a_later_lookup_seeds_from_it() {
        let (sock, addr) = bind_mock();
        let closer = vec![
            (id_at(&[0u8; 20], 1), addr_of(7001)),
            (id_at(&[0u8; 20], 2), addr_of(7002)),
        ];
        spawn_mock(
            sock,
            MockSpec {
                id: [0x11; 20],
                closer: closer.clone(),
                peers: Vec::new(),
                token: Some(b"TK".to_vec()),
            },
            6,
        );
        let mut client = DhtClient::from_hints(&[addr.to_string()], 3000)
            .expect("the loopback router answers the bootstrap ping");
        let _ = client.find_peers(HASH, 10, 3000);
        let table = client.routing_table();
        assert!(
            table.len() >= 2,
            "the reply's compact nodes landed in the table, got {}",
            table.len()
        );
        for (_, endpoint) in &closer {
            assert!(
                table.endpoints().contains(endpoint),
                "the table holds {endpoint}"
            );
        }
    }

    #[test]
    fn a_peer_store_is_bounded_and_expires() {
        // The store is what makes a served get_peers useful, so its bounds are pinned: a
        // re-announce refreshes instead of duplicating, the per-hash list is capped, a full
        // store refuses a NEW info hash rather than growing, and a lease expires.
        let now = Instant::now();
        let hash = [0x42u8; 20];
        let first: SocketAddr = "127.0.0.1:1000".parse().unwrap();
        let mut store = PeerStore::new();
        assert!(store.announce(hash, first, now));
        assert_eq!(store.peers(&hash, now), vec![first]);
        assert!(store.announce(hash, first, now + Duration::from_secs(1)));
        assert_eq!(store.peer_count(), 1, "a re-announce never duplicates");
        for step in 0..(PEER_STORE_CAP_PER_HASH as u16 + 10) {
            let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 2000 + step);
            assert!(store.announce(
                hash,
                addr,
                now + Duration::from_millis(u64::from(step) + 10)
            ));
        }
        assert_eq!(
            store.peers(&hash, now + Duration::from_secs(2)).len(),
            PEER_STORE_CAP_PER_HASH,
            "one info hash never holds more than the cap"
        );
        assert!(
            store
                .peers(&hash, now + Duration::from_secs(PEER_STORE_TTL_SECS + 60))
                .is_empty(),
            "every lease expires after the TTL"
        );
        // a store full of other hashes refuses a new one instead of growing past its bound
        let mut full = PeerStore::new();
        for index in 0..PEER_STORE_MAX_HASHES {
            let mut other = [0u8; 20];
            other[..8].copy_from_slice(&(index as u64).to_be_bytes());
            assert!(full.announce(other, first, now));
        }
        assert_eq!(full.hash_count(), PEER_STORE_MAX_HASHES);
        assert!(
            !full.announce([0xFFu8; 20], first, now),
            "a full store refuses a new info hash"
        );
        assert!(
            full.announce([0u8; 20], first, now),
            "and still serves the ones it holds"
        );
    }

    #[test]
    fn a_background_node_serves_get_peers_with_the_peers_it_stored() {
        // DIFFERENCES #45: the node used to answer on demand only and keep no peers. Here it
        // runs on its own thread: one socket announces itself, a second one asks who has the
        // info hash, and the answer carries the stored peer in `values`.
        let router = spawn_fake_router();
        let client = DhtClient::from_hints(&[router.to_string()], 3000).expect("bootstrap");
        let mut server = spawn_node(client, 100).expect("the background node starts");
        assert!(server.is_running());
        let node_addr = reachable(server.addr());
        let infohash = [0x77u8; 20];
        let mut buffer = [0u8; 4096];

        let announcer = UdpSocket::bind("127.0.0.1:0").unwrap();
        announcer
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        // a real peer asks for the token before it announces (BEP 5); a node that accepted
        // an announce without one would let any host fill its peer store
        announcer
            .send_to(&get_peers(0, &[0x11u8; 20], &infohash), node_addr)
            .unwrap();
        let (size, _) = announcer.recv_from(&mut buffer).unwrap();
        let (_, token) = parse_peers_response(&buffer[..size]).expect("the get_peers reply parses");
        let token = token.expect("the node hands out a token");
        announcer
            .send_to(
                &announce_peer(1, &[0x11u8; 20], &infohash, 6881, &token),
                node_addr,
            )
            .unwrap();
        let (size, from) = announcer.recv_from(&mut buffer).unwrap();
        assert_eq!(from.port(), node_addr.port());
        let reply = parse(&buffer[..size]).unwrap();
        assert_eq!(
            reply.dict_get("y").and_then(|v| v.as_bytes()),
            Some(&b"r"[..]),
            "the announce is answered"
        );

        let seeker = UdpSocket::bind("127.0.0.1:0").unwrap();
        seeker
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        seeker
            .send_to(&get_peers(2, &[0x33u8; 20], &infohash), node_addr)
            .unwrap();
        let (size, _) = seeker.recv_from(&mut buffer).unwrap();
        let reply = parse(&buffer[..size]).unwrap();
        let values = reply
            .dict_get("r")
            .and_then(|r| r.dict_get("values"))
            .and_then(|v| v.as_list())
            .expect("a get_peers answer carries the stored peers in values");
        let port = 6881u16.to_be_bytes();
        let wanted = [127u8, 0, 0, 1, port[0], port[1]];
        assert!(
            values
                .iter()
                .any(|value| value.as_bytes() == Some(wanted.as_slice())),
            "the announced peer comes back in values: {values:?}"
        );
        // The node counts a query after it has sent the answer, so the count can still be one
        // for a moment after the second reply arrives. Wait for it instead of reading once.
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while server.served_queries() < 2 && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            server.served_queries() >= 2,
            "the node counted its served queries: {}",
            server.served_queries()
        );
        server.stop();
        assert!(!server.is_running(), "stop joins the node thread");
    }

    /// Windows refuses a send to the unspecified address (WSAEADDRNOTAVAIL, 10049), while
    /// Linux quietly treats 0.0.0.0 as loopback. The client's node socket binds 0.0.0.0:0 on
    /// purpose - a DHT node has to hear peers from anywhere - so a test that talks to that
    /// socket addresses it as loopback here, and the port stays the same.
    fn reachable(addr: std::net::SocketAddr) -> std::net::SocketAddr {
        if addr.ip().is_unspecified() {
            std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, addr.port()))
        } else {
            addr
        }
    }

    #[test]
    fn serve_once_answers_a_find_node_with_the_table_it_holds() {
        let router = spawn_fake_router();
        let mut client = DhtClient::from_hints(&[router.to_string()], 3000)
            .expect("the loopback router answers");
        let local = reachable(client.node.local_addr().unwrap());
        let asker = UdpSocket::bind("127.0.0.1:0").unwrap();
        asker
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let query = find_node(4242, &[0x55; 20], &[0x22; 20]);
        asker.send_to(&query, local).unwrap();
        let served = client.serve_once(3000).expect("the query is read");
        assert_eq!(served.method, "find_node");
        assert!(served.answered, "{served:?}");
        let mut buffer = [0u8; 2048];
        let (size, from) = asker.recv_from(&mut buffer).unwrap();
        assert_eq!(from.port(), local.port());
        let reply = parse(&buffer[..size]).unwrap();
        assert_eq!(
            reply.dict_get("y").and_then(|v| v.as_bytes()),
            Some(&b"r"[..])
        );
        assert_eq!(
            reply.dict_get("t").and_then(|v| v.as_bytes()),
            Some(&4242u16.to_be_bytes()[..])
        );
        assert_eq!(
            reply
                .dict_get("r")
                .and_then(|r| r.dict_get("id"))
                .and_then(|v| v.as_bytes()),
            Some(&client.node_id()[..])
        );
    }

    #[test]
    fn serve_once_refuses_a_query_it_does_not_answer() {
        let router = spawn_fake_router();
        let mut client = DhtClient::from_hints(&[router.to_string()], 3000)
            .expect("the loopback router answers");
        let local = reachable(client.node.local_addr().unwrap());
        let asker = UdpSocket::bind("127.0.0.1:0").unwrap();
        let query = bencode_request("vote", 7, vec![("id", Enc::Bytes(&[0x33u8; 20]))]);
        asker.send_to(&query, local).unwrap();
        let served = client.serve_once(3000).expect("the query is read");
        assert_eq!(served.method, "vote");
        assert!(!served.answered);
        assert!(served
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("not a query this node answers"));
    }
    #[test]
    fn an_announce_peer_must_echo_the_token_this_node_issued() {
        let router = spawn_fake_router();
        let mut client = DhtClient::from_hints(&[router.to_string()], 3000)
            .expect("the loopback router answers");
        let local = reachable(client.node.local_addr().unwrap());
        let asker = UdpSocket::bind("127.0.0.1:0").unwrap();
        asker
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let info = [0x3Du8; 20];
        let mut buf = [0u8; 1500];

        // a token nobody issued: refused, and nothing is stored
        asker
            .send_to(
                &announce_peer(21, &[0x77u8; 20], &info, 6881, b"NOPE"),
                local,
            )
            .unwrap();
        let served = client.serve_once(3000).expect("the query is read");
        assert_eq!(served.method, "announce_peer");
        assert!(!served.answered, "a bogus token must be refused");
        assert!(served
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("token"));

        // and with no token at all
        asker
            .send_to(&announce_peer(22, &[0x77u8; 20], &info, 6881, b""), local)
            .unwrap();
        let served = client.serve_once(3000).expect("the query is read");
        assert!(!served.answered, "a tokenless announce must be refused");

        // get_peers hands back the token this node did issue to that address
        asker
            .send_to(&get_peers(23, &[0x77u8; 20], &info), local)
            .unwrap();
        let served = client.serve_once(3000).expect("the query is read");
        assert!(served.answered);
        let (len, _) = asker.recv_from(&mut buf).unwrap();
        let (peers, token) = parse_peers_response(&buf[..len]).expect("the reply parses");
        assert!(peers.is_empty(), "nothing should have been stored yet");
        let token = token.expect("a get_peers reply carries a token");

        // announcing with that token is accepted, and the peer is then served back
        asker
            .send_to(
                &announce_peer(24, &[0x77u8; 20], &info, 6881, &token),
                local,
            )
            .unwrap();
        let served = client.serve_once(3000).expect("the query is read");
        assert!(served.answered, "reason: {:?}", served.reason);
        let _ = asker.recv_from(&mut buf);

        asker
            .send_to(&get_peers(25, &[0x77u8; 20], &info), local)
            .unwrap();
        let _ = client.serve_once(3000).expect("the query is read");
        let (len, _) = asker.recv_from(&mut buf).unwrap();
        let (peers, _) = parse_peers_response(&buf[..len]).expect("the reply parses");
        assert!(
            peers.iter().any(|peer| peer.port() == 6881),
            "the announced peer should be listed: {peers:?}"
        );
    }

    /// BEP 5: the node that queries us is a node we know. A serving node bootstraps nothing
    /// and never sends a query of its own, so a table fed only by the nodes a reply listed
    /// stayed empty for its whole life: it answered every find_node with an empty node list
    /// while peers were talking to it, which is the one gap that made "serves others" false.
    #[test]
    fn a_serving_node_answers_a_foreign_find_node_with_the_neighbour_it_learned() {
        let node = serving_node("127.0.0.1:0").expect("a serving node binds without a router");
        let mut client = DhtClient::new(node);
        let local = client.node.local_addr().unwrap();
        let neighbour_id = [0x5Au8; 20];
        let neighbour = UdpSocket::bind("127.0.0.1:0").unwrap();
        neighbour
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let foreign = UdpSocket::bind("127.0.0.1:0").unwrap();
        foreign
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut buffer = [0u8; 2048];

        // before anyone has queried this node it knows no neighbour to offer
        foreign
            .send_to(&find_node(51, &[0x77u8; 20], &neighbour_id), local)
            .unwrap();
        let served = client.serve_once(3000).expect("the query is read");
        assert!(served.answered, "{served:?}");
        let (size, _) = foreign.recv_from(&mut buffer).unwrap();
        let (before, _) = parse_nodes_with_ids(&buffer[..size]).expect("the reply parses");
        assert!(
            before.iter().all(|(id, _)| *id != neighbour_id),
            "nothing has taught this node the neighbour yet: {before:?}"
        );

        // the neighbour introduces itself with a query of its own, and is answered
        neighbour
            .send_to(&find_node(52, &neighbour_id, &[0x11u8; 20]), local)
            .unwrap();
        let served = client
            .serve_once(3000)
            .expect("the neighbour's query is read");
        assert_eq!(served.method, "find_node");
        assert!(served.answered, "{served:?}");
        let _ = neighbour.recv_from(&mut buffer).unwrap();

        // and now a node that has never spoken to us gets it back in r.nodes
        foreign
            .send_to(&find_node(53, &[0x77u8; 20], &neighbour_id), local)
            .unwrap();
        let served = client.serve_once(3000).expect("the second query is read");
        assert!(served.answered, "{served:?}");
        let (size, _) = foreign.recv_from(&mut buffer).unwrap();
        let (after, skipped) = parse_nodes_with_ids(&buffer[..size]).expect("the reply parses");
        assert_eq!(skipped, 0, "the node list arrives whole");
        let neighbour_addr = neighbour.local_addr().unwrap();
        assert!(
            after
                .iter()
                .any(|(id, addr)| *id == neighbour_id && *addr == neighbour_addr),
            "the neighbour learned from the inbound query is in r.nodes: {after:?}"
        );
    }
}
