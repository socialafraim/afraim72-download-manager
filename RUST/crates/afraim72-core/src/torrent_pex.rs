//! torrent_pex — BEP 11 `ut_pex`: peer exchange over the BitTorrent extended message
//! (message id 20), no torrent crate (decision D6).
//!
//! A `ut_pex` payload is one bencoded dictionary: `added` (compact 6-byte IPv4 peers),
//! `added.f` (one flag byte per added peer — bit 0x01 supports uTP/NAT traversal, bit 0x02
//! supports encryption/reusable, passed through verbatim), `dropped` (peers that left the
//! swarm) and the IPv6 twins `added6` / `added6.f` / `dropped6` (18-byte entries). This module
//! parses and produces those payloads, reads the peer's extension handshake to learn which
//! local id *they* chose for ut_pex, and keeps a [`PexCollector`] that merges deltas from many
//! peers with dedupe — the honest bookkeeping a swarm session needs.
//!
//! Honesty rules: an undecodable payload is an explicit error (never an invented empty delta),
//! a flag count that does not match its peer list is refused, unknown dictionary fields are
//! ignored, and the collector records what it dropped/deduplicated instead of silently losing it.
//!
//! Merge note (wire plumbing): the receive-side hook lives in `torrent_wire`
//! ([`crate::torrent_wire::read_ut_pex_window`]); this module is the pure codec + collector.

use crate::torrent_meta::{encode, parse, BValue};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

/// The name under which the extension handshake advertises this message (BEP 11).
pub const UT_PEX_MESSAGE_NAME: &str = "ut_pex";

/// One BEP 11 IPv4 compact-peer entry: 4 address bytes + 2 port bytes.
const PEX_ENTRY_V4: usize = 6;
/// One BEP 11 IPv6 compact-peer entry: 16 address bytes + 2 port bytes.
const PEX_ENTRY_V6: usize = 18;

/// Per-peer flag byte, verbatim per BEP 11: 0x01 = supports uTP (NAT traversal),
/// 0x02 = supports encryption / accepts incoming connections.
pub const PEX_FLAG_UTP: u8 = 0x01;
pub const PEX_FLAG_ENCRYPTION: u8 = 0x02;

/// One peer-exchange delta, exactly the fields BEP 11 puts on the wire.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PexDelta {
    /// Compact IPv4 peers that joined (6-byte entries decoded).
    pub added: Vec<SocketAddr>,
    /// One flag byte per `added` peer, verbatim (BEP 11 semantics above).
    pub added_f: Vec<u8>,
    /// IPv4 peers the sender dropped from the swarm.
    pub dropped: Vec<SocketAddr>,
    /// Compact IPv6 peers that joined (18-byte entries decoded); empty for IPv4-only peers.
    pub added6: Vec<SocketAddr>,
    /// One flag byte per `added6` peer.
    pub added6_f: Vec<u8>,
    /// IPv6 peers the sender dropped.
    pub dropped6: Vec<SocketAddr>,
}

impl PexDelta {
    /// `true` when the delta carries nothing — an honest "this peer said nothing new".
    pub fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.added_f.is_empty()
            && self.dropped.is_empty()
            && self.added6.is_empty()
            && self.added6_f.is_empty()
            && self.dropped6.is_empty()
    }
}

fn compact_peers_v4(raw: &[u8], field: &str) -> Result<Vec<SocketAddr>, String> {
    if !raw.len().is_multiple_of(PEX_ENTRY_V4) {
        return Err(format!(
            "ut_pex field '{field}' has {} bytes, which is not a multiple of {PEX_ENTRY_V4}",
            raw.len()
        ));
    }
    if !raw.is_empty() && raw.len().is_multiple_of(PEX_ENTRY_V6) {
        // R4-TR6F-E (live note R4-TR6-C D10): 18 bytes are a multiple of 6, so the old
        // length check let one mislabeled IPv6 entry decode as three bogus IPv4 peers
        // (an fe80::1:6881 entry came through as [254.128.0.0:0, 0.0.0.0:0, 0.0.0.1:6881]).
        // A length that is also a multiple of the IPv6 entry size cannot be told apart
        // from mislabeled IPv6 peers, so the strict policy refuses the whole field; the
        // parser records the refusal as a skip note instead of trusting the entry.
        return Err(format!(
            "ut_pex field '{field}' has {} bytes, which is also a multiple of the \
             {PEX_ENTRY_V6}-byte IPv6 entry size — the entries could be mislabeled IPv6 \
             peers, so the field is refused",
            raw.len()
        ));
    }
    let mut peers = Vec::with_capacity(raw.len() / PEX_ENTRY_V4);
    for chunk in raw.as_chunks::<PEX_ENTRY_V4>().0 {
        peers.push(SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(chunk[0], chunk[1], chunk[2], chunk[3])),
            u16::from_be_bytes([chunk[4], chunk[5]]),
        ));
    }
    Ok(peers)
}

fn compact_peers_v6(raw: &[u8], field: &str) -> Result<Vec<SocketAddr>, String> {
    if !raw.len().is_multiple_of(PEX_ENTRY_V6) {
        return Err(format!(
            "ut_pex field '{field}' has {} bytes, which is not a multiple of {PEX_ENTRY_V6}",
            raw.len()
        ));
    }
    let mut peers = Vec::with_capacity(raw.len() / PEX_ENTRY_V6);
    for chunk in raw.as_chunks::<PEX_ENTRY_V6>().0 {
        let mut octets = [0u8; 16];
        octets.copy_from_slice(&chunk[..16]);
        peers.push(SocketAddr::new(
            IpAddr::V6(Ipv6Addr::from(octets)),
            u16::from_be_bytes([chunk[16], chunk[17]]),
        ));
    }
    Ok(peers)
}

/// Reads a compact-peer byte-string field under its family's entry size. BEP 11 pins the
/// address family to the field name — `added`/`dropped` are IPv4, `added6`/`dropped6` are
/// IPv6 — so a field whose length does not fit its family is refused **as a field**: the
/// reason is appended to `skipped_fields` and the field is simply absent from the delta,
/// while the rest of the message still parses. A present-but-wrong-typed field stays a
/// hard error (that is structural garbage, not a wrong length).
fn optional_peers(
    dict: &BValue,
    key: &str,
    decode: fn(&[u8], &str) -> Result<Vec<SocketAddr>, String>,
    skipped_fields: &mut Vec<String>,
) -> Result<(Vec<SocketAddr>, bool), String> {
    match dict.dict_get(key) {
        None => Ok((Vec::new(), false)),
        Some(BValue::Bytes(raw)) => match decode(raw, key) {
            Ok(peers) => Ok((peers, false)),
            Err(reason) => {
                skipped_fields.push(reason);
                Ok((Vec::new(), true))
            }
        },
        Some(other) => Err(format!(
            "ut_pex field '{key}' is a {other:?} value, not the byte string BEP 11 requires"
        )),
    }
}

/// One parsed `ut_pex` message: the decoded delta plus the honest bookkeeping of the
/// fields that were refused (R4-TR6-C D10: a refused field used to be either silently
/// decoded under the wrong family or a whole-message failure — now it is skipped with a
/// note and the message lives on).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PexParse {
    /// The delta the message carried (refused fields are absent from it).
    pub delta: PexDelta,
    /// One entry per refused byte-string field, formatted `ut_pex field 'X' …`.
    pub skipped_fields: Vec<String>,
}

/// Parses a `ut_pex` payload (the bytes after the extended message id) into a [`PexParse`].
///
/// Refuses, honestly: non-bencode payloads, non-dictionary payloads, wrong-typed fields and
/// `added.f` / `added6.f` counts that do not match their peer list fail the whole message;
/// a byte-string peer field whose length does not fit its address family's entry size
/// (`added`/`dropped` accept only 6-byte IPv4 entries, `added6`/`dropped6` only 18-byte
/// IPv6 entries — an 18-byte-multiple `added` could equally be mislabeled IPv6 peers) is
/// skipped with a note in [`PexParse::skipped_fields`], never decoded under the wrong
/// family. Missing fields are honest empties — a peer may send only `dropped`. Unknown
/// dictionary fields are ignored, not guessed at.
pub fn parse_ut_pex(payload: &[u8]) -> Result<PexParse, String> {
    let root =
        parse(payload).map_err(|error| format!("ut_pex payload is not valid bencode: {error}"))?;
    if !matches!(root, BValue::Dict(_)) {
        return Err(format!(
            "ut_pex payload is a {root:?} value, not the bencode dictionary BEP 11 requires"
        ));
    }
    let mut skipped_fields: Vec<String> = Vec::new();
    let (added, added_skipped) =
        optional_peers(&root, "added", compact_peers_v4, &mut skipped_fields)?;
    let (dropped, _dropped_skipped) =
        optional_peers(&root, "dropped", compact_peers_v4, &mut skipped_fields)?;
    let (added6, added6_skipped) =
        optional_peers(&root, "added6", compact_peers_v6, &mut skipped_fields)?;
    let (dropped6, _dropped6_skipped) =
        optional_peers(&root, "dropped6", compact_peers_v6, &mut skipped_fields)?;
    let added_f = flags_for(
        &root,
        "added.f",
        added.len(),
        added_skipped,
        &mut skipped_fields,
    )?;
    let added6_f = flags_for(
        &root,
        "added6.f",
        added6.len(),
        added6_skipped,
        &mut skipped_fields,
    )?;
    Ok(PexParse {
        delta: PexDelta {
            added,
            added_f,
            dropped,
            added6,
            added6_f,
            dropped6,
        },
        skipped_fields,
    })
}

fn flags_for(
    dict: &BValue,
    key: &str,
    peer_count: usize,
    peers_field_skipped: bool,
    skipped_fields: &mut Vec<String>,
) -> Result<Vec<u8>, String> {
    match dict.dict_get(key) {
        None => Ok(Vec::new()),
        Some(BValue::Bytes(raw)) => {
            if peers_field_skipped {
                // the flags annotate a field that was refused — they go with it, noted
                skipped_fields.push(format!(
                    "ut_pex field '{key}' is dropped with the peer list it annotates"
                ));
                return Ok(Vec::new());
            }
            if raw.len() != peer_count {
                Err(format!(
                    "ut_pex field '{key}' carries {} flag byte(s) for {peer_count} added peer(s)",
                    raw.len()
                ))
            } else {
                Ok(raw.clone())
            }
        }
        Some(other) => Err(format!(
            "ut_pex field '{key}' is a {other:?} value, not the byte string BEP 11 requires"
        )),
    }
}

fn pack_peers_v4(peers: &[SocketAddr]) -> Vec<u8> {
    let mut out = Vec::with_capacity(peers.len() * 6);
    for peer in peers {
        if let IpAddr::V4(ip) = peer.ip() {
            out.extend_from_slice(&ip.octets());
            out.extend_from_slice(&peer.port().to_be_bytes());
        }
    }
    out
}

fn pack_peers_v6(peers: &[SocketAddr]) -> Vec<u8> {
    let mut out = Vec::with_capacity(peers.len() * 18);
    for peer in peers {
        if let IpAddr::V6(ip) = peer.ip() {
            out.extend_from_slice(&ip.octets());
            out.extend_from_slice(&peer.port().to_be_bytes());
        }
    }
    out
}

/// Encodes a delta into the exact bencode dictionary a `ut_pex` extended message carries.
/// `added`/`dropped` are always written (an empty byte string is honest "none"); the IPv6
/// fields are written only when non-empty, matching what IPv4-only senders put on the wire.
pub fn encode_ut_pex(delta: &PexDelta) -> Vec<u8> {
    let mut entries: Vec<(Vec<u8>, BValue)> = Vec::new();
    entries.push((
        b"added".to_vec(),
        BValue::Bytes(pack_peers_v4(&delta.added)),
    ));
    // flags travel only when they line up with the list they annotate
    if delta.added_f.len() == delta.added.len() && !delta.added.is_empty() {
        entries.push((b"added.f".to_vec(), BValue::Bytes(delta.added_f.clone())));
    }
    if !delta.added6.is_empty() {
        entries.push((
            b"added6".to_vec(),
            BValue::Bytes(pack_peers_v6(&delta.added6)),
        ));
        if delta.added6_f.len() == delta.added6.len() {
            entries.push((b"added6.f".to_vec(), BValue::Bytes(delta.added6_f.clone())));
        }
    }
    entries.push((
        b"dropped".to_vec(),
        BValue::Bytes(pack_peers_v4(&delta.dropped)),
    ));
    if !delta.dropped6.is_empty() {
        entries.push((
            b"dropped6".to_vec(),
            BValue::Bytes(pack_peers_v6(&delta.dropped6)),
        ));
    }
    encode(&BValue::Dict(entries))
}

// ── Extension handshake (BEP 9/10/11) helpers ────────────────────────────────

/// Parses the bencoded payload of an extended handshake message (everything after the
/// extended-message id byte). The result is the top-level dictionary; callers read their
/// fields (e.g. `m`, `v`, `metadata_size`) with `BValue::dict_get`.
pub fn parse_extended_handshake(payload: &[u8]) -> Result<BValue, String> {
    let root = parse(payload)
        .map_err(|error| format!("the extension handshake is not valid bencode: {error}"))?;
    if !matches!(root, BValue::Dict(_)) {
        return Err(format!(
            "the extension handshake is a {root:?} value, not a bencode dictionary"
        ));
    }
    Ok(root)
}

/// The local id the peer declared for ut_pex in **their** handshake (`m.ut_pex`, 1..=255):
/// the id their outgoing ut_pex messages will carry. `None` — including the reserved
/// id 0, which means "unsupported" — is an honest "this peer does not speak ut_pex".
pub fn ut_pex_id_in_handshake(handshake: &BValue) -> Option<u8> {
    handshake
        .dict_get("m")?
        .dict_get(UT_PEX_MESSAGE_NAME)?
        .as_int()
        .filter(|id| (1..=255).contains(id))
        .map(|id| id as u8)
}

// ── PexCollector ─────────────────────────────────────────────────────────────

/// Hard cap on the distinct peers one [`PexCollector`] tracks (R4-TR6-C C6: the collector
/// used to grow linearly with every distinct peer any delta ever carried, forever).
pub const MAX_TRACKED_PEERS: usize = 5000;

/// What one [`PexCollector::merge`] call did — the dedupe/drop bookkeeping, so nothing
/// is silently lost.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PexMergeReport {
    /// Peers that were genuinely new to the collector.
    pub new_peers: usize,
    /// Added peers the collector already knew (deduplicated, flag refreshed when given).
    pub duplicate_peers: usize,
    /// `dropped`/`dropped6` entries that actually removed a known peer.
    pub drops_applied: usize,
    /// `dropped`/`dropped6` entries naming peers the collector never had (recorded, not applied).
    pub drops_unknown: usize,
    /// `added`/`added6` entries refused because the collector was at [`MAX_TRACKED_PEERS`]
    /// — counted honestly, never silently lost.
    pub dropped_over_cap: usize,
}

/// Merges `ut_pex` deltas from many peers into one deduplicated swarm view.
///
/// Insertion order is kept (first sighting wins), duplicates never re-enter the list but do
/// refresh their flag byte when the new delta carries one, and `dropped` peers are removed —
/// a peer two sources dropped is gone even if one source also listed it as added (drops win,
/// per BEP 11 semantics: the sender vouches the peer left). The swarm view is bounded at
/// [`MAX_TRACKED_PEERS`]: entries beyond the cap are refused and counted in
/// [`PexMergeReport::dropped_over_cap`] instead of growing the collector unbounded.
#[derive(Debug, Default, Clone)]
pub struct PexCollector {
    peers: Vec<SocketAddr>,
    flags: HashMap<SocketAddr, u8>,
    sources: Vec<SocketAddr>,
    deltas_merged: usize,
    duplicates_ignored: usize,
    dropped_over_cap: usize,
}

impl PexCollector {
    pub fn new() -> PexCollector {
        PexCollector::default()
    }

    /// Merges one delta announced by `from`. Malformed deltas cannot reach this method (the
    /// parser refuses them); every call here is structurally valid by construction.
    pub fn merge(&mut self, from: SocketAddr, delta: &PexDelta) -> PexMergeReport {
        if !self.sources.contains(&from) {
            self.sources.push(from);
        }
        self.deltas_merged += 1;
        let mut report = PexMergeReport::default();

        for (index, peer) in delta.added.iter().enumerate() {
            let flag = delta.added_f.get(index).copied();
            if self.peers.contains(peer) {
                self.duplicates_ignored += 1;
                report.duplicate_peers += 1;
                if let Some(flag) = flag {
                    self.flags.insert(*peer, flag);
                }
            } else if self.peers.len() >= MAX_TRACKED_PEERS {
                // the honest bounded collector: the entry is refused and counted, and no
                // flag byte is kept for a peer that was never tracked
                self.dropped_over_cap += 1;
                report.dropped_over_cap += 1;
            } else {
                self.peers.push(*peer);
                report.new_peers += 1;
                if let Some(flag) = flag {
                    self.flags.insert(*peer, flag);
                }
            }
        }
        for (index, peer) in delta.added6.iter().enumerate() {
            let flag = delta.added6_f.get(index).copied();
            if self.peers.contains(peer) {
                self.duplicates_ignored += 1;
                report.duplicate_peers += 1;
                if let Some(flag) = flag {
                    self.flags.insert(*peer, flag);
                }
            } else if self.peers.len() >= MAX_TRACKED_PEERS {
                self.dropped_over_cap += 1;
                report.dropped_over_cap += 1;
            } else {
                self.peers.push(*peer);
                report.new_peers += 1;
                if let Some(flag) = flag {
                    self.flags.insert(*peer, flag);
                }
            }
        }
        for peer in delta.dropped.iter().chain(delta.dropped6.iter()) {
            if let Some(position) = self.peers.iter().position(|known| known == peer) {
                self.peers.remove(position);
                self.flags.remove(peer);
                report.drops_applied += 1;
            } else {
                report.drops_unknown += 1;
            }
        }
        report
    }

    /// The deduplicated swarm view, in first-sighting order.
    pub fn peers(&self) -> &[SocketAddr] {
        &self.peers
    }

    /// The last flag byte seen for a peer, if any delta carried one.
    pub fn flags_of(&self, peer: &SocketAddr) -> Option<u8> {
        self.flags.get(peer).copied()
    }

    /// Distinct peers whose deltas were merged (the PEX neighbourhood itself).
    pub fn sources(&self) -> &[SocketAddr] {
        &self.sources
    }

    /// Accepted delta count.
    pub fn deltas_merged(&self) -> usize {
        self.deltas_merged
    }

    /// Duplicate sightings that were folded away.
    pub fn duplicates_ignored(&self) -> usize {
        self.duplicates_ignored
    }

    /// Cumulative added entries refused because the collector was at
    /// [`MAX_TRACKED_PEERS`] — the honest record of what the cap cost.
    pub fn dropped_over_cap(&self) -> usize {
        self.dropped_over_cap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IPV4_A: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 6881);
    const IPV4_B: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2)), 51413);
    const IPV4_C: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 5)), 1234);
    const IPV4_D: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)), 53);

    #[test]
    fn ut_pex_roundtrip_preserves_peers_flags_and_drops() {
        let delta = PexDelta {
            added: vec![IPV4_A, IPV4_B],
            added_f: vec![PEX_FLAG_UTP, PEX_FLAG_ENCRYPTION],
            dropped: vec![IPV4_C],
            ..PexDelta::default()
        };
        let bytes = encode_ut_pex(&delta);
        println!(
            "UT_PEX IPv4 delta encodes to {} bytes: {}",
            bytes.len(),
            String::from_utf8_lossy(&bytes)
        );
        let parsed = parse_ut_pex(&bytes).expect("our own encoding must parse");
        assert!(
            parsed.skipped_fields.is_empty(),
            "{:?}",
            parsed.skipped_fields
        );
        assert_eq!(parsed.delta, delta);
        assert!(!parsed.delta.is_empty());
    }

    #[test]
    fn ut_pex_ipv6_fields_roundtrip() {
        let v6 = "[2001:db8::1]:443".parse::<SocketAddr>().unwrap();
        let v6_drop = "[fe80::1]:9999".parse::<SocketAddr>().unwrap();
        let delta = PexDelta {
            added: vec![IPV4_A],
            added6: vec![v6],
            added6_f: vec![PEX_FLAG_UTP],
            dropped6: vec![v6_drop],
            ..PexDelta::default()
        };
        let bytes = encode_ut_pex(&delta);
        let parsed = parse_ut_pex(&bytes).expect("the IPv6 twin fields roundtrip");
        assert!(
            parsed.skipped_fields.is_empty(),
            "{:?}",
            parsed.skipped_fields
        );
        assert_eq!(parsed.delta.added6, vec![v6]);
        assert_eq!(parsed.delta.added6_f, vec![PEX_FLAG_UTP]);
        assert_eq!(parsed.delta.dropped6, vec![v6_drop]);
        assert_eq!(parsed.delta.added, vec![IPV4_A]);
    }

    #[test]
    fn an_ipv4_only_payload_has_no_ipv6_fields_on_the_wire() {
        let delta = PexDelta {
            added: vec![IPV4_A],
            added_f: vec![0x00],
            ..PexDelta::default()
        };
        let bytes = encode_ut_pex(&delta);
        // structural check: the *keys* on the wire, not a raw-text substring (a length prefix
        // like "5:added6:" would false-positive on a text search)
        let root = parse(&bytes).unwrap();
        assert!(
            root.dict_get("added6").is_none(),
            "an IPv4-only sender writes no added6"
        );
        assert!(root.dict_get("added6.f").is_none());
        assert!(root.dict_get("dropped6").is_none());
        assert!(
            root.dict_get("added.f").is_some(),
            "flags travel with the peers they annotate"
        );
    }

    #[test]
    fn malformed_ut_pex_payloads_are_refused_not_invented() {
        assert!(parse_ut_pex(b"not-bencode")
            .unwrap_err()
            .contains("not valid bencode"));
        assert!(parse_ut_pex(b"i5e")
            .unwrap_err()
            .contains("not the bencode dictionary"));
        // 7 bytes in `added`: not a multiple of 6 — the FIELD is refused with a note and the
        // message still parses (nothing is decoded from it, nothing is faked)
        let bad = encode(&BValue::Dict(vec![(
            b"added".to_vec(),
            BValue::Bytes(vec![0u8; 7]),
        )]));
        let parsed =
            parse_ut_pex(&bad).expect("a wrong-length field is a skip, not a message failure");
        assert!(parsed.delta.added.is_empty());
        assert_eq!(parsed.skipped_fields.len(), 1);
        assert!(
            parsed.skipped_fields[0].contains("'added'"),
            "{:?}",
            parsed.skipped_fields
        );
        assert!(
            parsed.skipped_fields[0].contains("multiple of 6"),
            "{:?}",
            parsed.skipped_fields
        );
        // flag count does not match the peer list: a structural lie — still a hard refusal
        let flags = encode(&BValue::Dict(vec![
            (
                b"added".to_vec(),
                BValue::Bytes(vec![127, 0, 0, 1, 0, 5, 10, 0, 0, 2, 0, 80]),
            ),
            (b"added.f".to_vec(), BValue::Bytes(vec![0x01])),
        ]));
        let error = parse_ut_pex(&flags).unwrap_err();
        assert!(error.contains("flag byte"), "{error}");
        // an integer where a byte string belongs: structural garbage — still a hard refusal
        let wrong_type = encode(&BValue::Dict(vec![(b"added".to_vec(), BValue::Int(6))]));
        assert!(parse_ut_pex(&wrong_type)
            .unwrap_err()
            .contains("not the byte string"));
    }

    #[test]
    fn an_ipv6_sized_added_field_is_refused_not_decoded_as_fake_v4_peers() {
        // R4-TR6-C D10 (live-proven): an 18-byte entry in `added` is a multiple of 6, so the
        // old parser silently produced three bogus IPv4 peers ([254.128.0.0:0, 0.0.0.0:0,
        // 0.0.0.1:6881]) from one fe80::1:6881 entry. The strict policy now refuses the whole
        // field: 0 peers plus an explicit skip note, and the message still parses.
        let mut added = vec![0xFEu8, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
        added.extend_from_slice(&[0x1A, 0xE1]); // the exact 18-byte compact IPv6 shape
        let payload = encode(&BValue::Dict(vec![
            (b"added".to_vec(), BValue::Bytes(added)),
            (b"added.f".to_vec(), BValue::Bytes(vec![0x01])),
        ]));
        let parsed = parse_ut_pex(&payload).expect("the message parses; the field does not");
        assert_eq!(parsed.delta.added.len(), 0, "no fake v4 peers are invented");
        assert_eq!(
            parsed.delta.added_f,
            Vec::<u8>::new(),
            "the flags go with the refused field"
        );
        assert_eq!(
            parsed.skipped_fields.len(),
            2,
            "field + its flag list: {:?}",
            parsed.skipped_fields
        );
        assert!(
            parsed.skipped_fields[0].contains("'added'"),
            "{:?}",
            parsed.skipped_fields
        );
        assert!(
            parsed.skipped_fields[0].contains("18-byte IPv6 entry size"),
            "{:?}",
            parsed.skipped_fields
        );

        // two v6 entries (36 bytes) in `added` are equally ambiguous — refused too
        let payload = encode(&BValue::Dict(vec![(
            b"added".to_vec(),
            BValue::Bytes(vec![0u8; 36]),
        )]));
        let parsed = parse_ut_pex(&payload).expect("the message parses; the field does not");
        assert!(parsed.delta.added.is_empty());
        assert!(
            parsed.skipped_fields[0].contains("multiple of the 18-byte"),
            "{:?}",
            parsed.skipped_fields
        );

        // control: an honest 12-byte `added` (two v4 peers) is NOT ambiguous and still decodes
        let payload = encode(&BValue::Dict(vec![(
            b"added".to_vec(),
            BValue::Bytes(vec![127, 0, 0, 1, 0, 5, 10, 0, 0, 2, 0, 80]),
        )]));
        let parsed = parse_ut_pex(&payload).expect("an unambiguous v4 list decodes");
        assert_eq!(parsed.delta.added.len(), 2);
        assert!(
            parsed.skipped_fields.is_empty(),
            "{:?}",
            parsed.skipped_fields
        );
    }

    #[test]
    fn an_ipv4_sized_added6_field_is_skipped_with_a_note() {
        // R4-TR6-C C2 was already refused; under the field-skip policy the refusal is now a
        // per-field note instead of a whole-message failure — the dropped6 twin still parses
        let payload = encode(&BValue::Dict(vec![
            (b"added6".to_vec(), BValue::Bytes(vec![127, 0, 0, 1, 0, 5])),
            (
                b"dropped6".to_vec(),
                BValue::Bytes(vec![
                    0x20, 0x01, 0x0D, 0xB8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 80,
                ]),
            ),
        ]));
        let parsed = parse_ut_pex(&payload).expect("the message parses; the bad field is skipped");
        assert!(parsed.delta.added6.is_empty());
        assert_eq!(parsed.delta.dropped6.len(), 1);
        assert_eq!(parsed.skipped_fields.len(), 1);
        assert!(
            parsed.skipped_fields[0].contains("'added6'"),
            "{:?}",
            parsed.skipped_fields
        );
        assert!(
            parsed.skipped_fields[0].contains("multiple of 18"),
            "{:?}",
            parsed.skipped_fields
        );
    }

    #[test]
    fn unknown_ut_pex_fields_are_ignored() {
        let payload = encode(&BValue::Dict(vec![
            (
                b"added".to_vec(),
                BValue::Bytes(vec![127, 0, 0, 1, 0x1A, 0xE1]),
            ),
            (b"vendor".to_vec(), BValue::Bytes(b"some client".to_vec())),
            (b"ipv4only".to_vec(), BValue::Int(1)),
        ]));
        let parsed = parse_ut_pex(&payload).expect("unknown fields are ignored, not fatal");
        assert!(
            parsed.skipped_fields.is_empty(),
            "{:?}",
            parsed.skipped_fields
        );
        assert_eq!(parsed.delta.added, vec![IPV4_A]);
        assert!(parsed.delta.dropped.is_empty() && parsed.delta.added6.is_empty());
    }

    #[test]
    fn an_empty_payload_is_an_honest_empty_delta() {
        let parsed = parse_ut_pex(&encode(&BValue::Dict(vec![]))).unwrap();
        assert!(parsed.delta.is_empty());
        assert!(parsed.skipped_fields.is_empty());
    }

    #[test]
    fn the_pex_collector_merges_deltas_with_dedupe() {
        let source_a: SocketAddr = "127.0.0.1:40001".parse().unwrap();
        let source_b: SocketAddr = "127.0.0.1:40002".parse().unwrap();
        let mut collector = PexCollector::new();

        let report = collector.merge(
            source_a,
            &PexDelta {
                added: vec![IPV4_A, IPV4_B],
                added_f: vec![PEX_FLAG_UTP, PEX_FLAG_ENCRYPTION],
                ..PexDelta::default()
            },
        );
        assert_eq!(
            report,
            PexMergeReport {
                new_peers: 2,
                duplicate_peers: 0,
                drops_applied: 0,
                drops_unknown: 0,
                dropped_over_cap: 0
            }
        );
        assert_eq!(collector.peers(), &[IPV4_A, IPV4_B]);
        assert_eq!(collector.flags_of(&IPV4_A), Some(PEX_FLAG_UTP));

        // source B re-announces A (duplicate, deduped) and adds C
        let report = collector.merge(
            source_b,
            &PexDelta {
                added: vec![IPV4_A, IPV4_C],
                ..PexDelta::default()
            },
        );
        assert_eq!(report.new_peers, 1);
        assert_eq!(report.duplicate_peers, 1);
        assert_eq!(collector.peers(), &[IPV4_A, IPV4_B, IPV4_C]);
        assert_eq!(collector.sources(), &[source_a, source_b]);

        // drops win: B vouches A left the swarm
        let report = collector.merge(
            source_b,
            &PexDelta {
                dropped: vec![IPV4_A, IPV4_D],
                ..PexDelta::default()
            },
        );
        assert_eq!(report.drops_applied, 1);
        assert_eq!(
            report.drops_unknown, 1,
            "D was never known — recorded, not applied"
        );
        assert_eq!(collector.peers(), &[IPV4_B, IPV4_C]);
        assert_eq!(
            collector.flags_of(&IPV4_A),
            None,
            "a dropped peer's flags go with it"
        );
        assert_eq!(collector.deltas_merged(), 3);
        assert_eq!(collector.duplicates_ignored(), 1);
        assert_eq!(collector.dropped_over_cap(), 0);
    }

    #[test]
    fn the_pex_collector_respects_its_cap_and_counts_the_drops() {
        // R4-TR6-C C6: the collector grew linearly with every distinct peer forever. It is
        // now bounded at MAX_TRACKED_PEERS; entries beyond the cap are refused and counted,
        // not silently lost.
        let source: SocketAddr = "127.0.0.1:40001".parse().unwrap();
        let peer = |i: u32| SocketAddr::new(IpAddr::V4(Ipv4Addr::from(i)), 6881);
        // one delta carrying exactly one peer more than the cap
        let beyond = MAX_TRACKED_PEERS as u32 + 1;
        let delta = PexDelta {
            added: (1..=beyond).map(peer).collect(),
            ..PexDelta::default()
        };
        let mut collector = PexCollector::new();
        let report = collector.merge(source, &delta);
        assert_eq!(report.new_peers, MAX_TRACKED_PEERS, "the cap is respected");
        assert_eq!(
            report.dropped_over_cap, 1,
            "the entry beyond the cap is counted, not lost"
        );
        assert_eq!(collector.peers().len(), MAX_TRACKED_PEERS);
        assert_eq!(collector.dropped_over_cap(), 1);

        // a second delta over an already-full collector: everything it adds is over cap;
        // a DUPLICATE of a tracked peer still folds as a duplicate (it is not a drop)
        let delta2 = PexDelta {
            added: vec![peer(1), peer(beyond), peer(beyond + 1)],
            ..PexDelta::default()
        };
        let report = collector.merge(source, &delta2);
        assert_eq!(report.new_peers, 0);
        assert_eq!(
            report.duplicate_peers, 1,
            "peer(1) is tracked, so it folds as a duplicate"
        );
        assert_eq!(
            report.dropped_over_cap, 2,
            "peer(beyond) and peer(beyond+1) are refused"
        );
        assert_eq!(collector.peers().len(), MAX_TRACKED_PEERS);
        assert_eq!(collector.dropped_over_cap(), 3);
    }
}
