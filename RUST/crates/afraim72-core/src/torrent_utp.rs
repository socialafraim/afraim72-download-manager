//! torrent_utp — uTP (BEP 29) over UDP with LEDBAT congestion control, no uTP crate (decision D6).
//!
//! Peers that only speak uTP (and every peer behind a NAT that maps UDP but not TCP) were
//! unreachable: the engine had TCP for the BitTorrent wire and UDP for trackers and the DHT,
//! but no uTP transport. This module is that transport, in the shape BEP 29 defines it:
//!
//! - the 20-byte header (`type/version`, `extension`, `connection_id`, `timestamp_microseconds`,
//!   `timestamp_difference_microseconds`, `wnd_size`, `seq_nr`, `ack_nr`), big-endian;
//! - the `ST_SYN` / `ST_STATE` / `ST_DATA` / `ST_FIN` / `ST_RESET` packet types and the two
//!   connection ids a session uses (one per direction, chosen by the sender);
//! - a sliding window of DATA segments, acknowledged by `ST_STATE` packets, retransmitted on a
//!   timeout;
//! - LEDBAT congestion control: the window grows while the measured delay stays under the
//!   100 ms target and shrinks as queueing builds, so this sender yields to traffic that cares
//!   more about latency.
//!
//! Honesty rules: a datagram with a bad version, a short header or an unknown type is refused
//! with the reason instead of being interpreted; a peer that never answers SYN is an explicit
//! timeout error; a lost segment is retransmitted and counted, never silently dropped; and the
//! congestion window reported by [`UtpConnection::cwnd`] is the one LEDBAT actually used.
//!
//! Loopback-tested only: no datagram leaves the machine unless a real peer address is handed to
//! [`connect`] by the engine.

use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

/// The uTP protocol version this build speaks (BEP 29).
pub const UTP_VERSION: u8 = 1;
/// Header size in bytes: type/version + extension + connection id + two timestamps + window +
/// sequence + acknowledge.
pub const HEADER_BYTES: usize = 20;
/// Payload carried by one DATA segment (a conservative 1400 bytes, below any path MTU that
/// matters once the 20-byte uTP and 8-byte UDP headers are added).
pub const UTP_MSS: usize = 1400;
/// How much received data one session may hold for its reader. A sender that keeps writing while
/// its peer writes has its data buffered here (see [`UtpConnection::send`]); past this cap the
/// receiver stops acknowledging, which closes the peer's window instead of growing our memory.
pub const MAX_PENDING_BYTES: usize = 1 << 20;

/// ST_DATA: payload.
pub const ST_DATA: u8 = 0;
/// ST_FIN: the sender has finished.
pub const ST_FIN: u8 = 1;
/// ST_STATE: an acknowledgement (and the window advertisement).
pub const ST_STATE: u8 = 2;
/// ST_RESET: the connection is gone.
pub const ST_RESET: u8 = 3;
/// ST_SYN: connection request.
pub const ST_SYN: u8 = 4;

/// The header every uTP packet starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UtpHeader {
    pub packet_type: u8,
    pub version: u8,
    pub extension: u8,
    pub connection_id: u16,
    pub timestamp_micros: u32,
    pub timestamp_difference_micros: u32,
    pub wnd_size: u32,
    pub seq_nr: u16,
    pub ack_nr: u16,
}

impl UtpHeader {
    /// A header of this build's version with the fields the caller set.
    pub fn new(packet_type: u8, connection_id: u16) -> UtpHeader {
        UtpHeader {
            packet_type,
            version: UTP_VERSION,
            extension: 0,
            connection_id,
            timestamp_micros: 0,
            timestamp_difference_micros: 0,
            wnd_size: 0,
            seq_nr: 0,
            ack_nr: 0,
        }
    }

    /// The 20 header bytes, big-endian.
    pub fn encode(&self) -> [u8; HEADER_BYTES] {
        let mut out = [0u8; HEADER_BYTES];
        out[0] = (self.packet_type << 4) | (self.version & 0x0F);
        out[1] = self.extension;
        out[2..4].copy_from_slice(&self.connection_id.to_be_bytes());
        out[4..8].copy_from_slice(&self.timestamp_micros.to_be_bytes());
        out[8..12].copy_from_slice(&self.timestamp_difference_micros.to_be_bytes());
        out[12..16].copy_from_slice(&self.wnd_size.to_be_bytes());
        out[16..18].copy_from_slice(&self.seq_nr.to_be_bytes());
        out[18..20].copy_from_slice(&self.ack_nr.to_be_bytes());
        out
    }

    /// Decodes a header, refusing a short buffer, a foreign version or an unknown type.
    pub fn decode(bytes: &[u8]) -> Result<UtpHeader, String> {
        if bytes.len() < HEADER_BYTES {
            return Err(format!(
                "a uTP datagram of {} bytes is shorter than the {HEADER_BYTES}-byte header",
                bytes.len()
            ));
        }
        let packet_type = bytes[0] >> 4;
        let version = bytes[0] & 0x0F;
        if version != UTP_VERSION {
            return Err(format!(
                "a uTP datagram declares version {version}, not {UTP_VERSION}"
            ));
        }
        if packet_type > ST_SYN {
            return Err(format!("unknown uTP packet type {packet_type}"));
        }
        Ok(UtpHeader {
            packet_type,
            version,
            extension: bytes[1],
            connection_id: u16::from_be_bytes([bytes[2], bytes[3]]),
            timestamp_micros: u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            timestamp_difference_micros: u32::from_be_bytes([
                bytes[8], bytes[9], bytes[10], bytes[11],
            ]),
            wnd_size: u32::from_be_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
            seq_nr: u16::from_be_bytes([bytes[16], bytes[17]]),
            ack_nr: u16::from_be_bytes([bytes[18], bytes[19]]),
        })
    }
}

// ── LEDBAT ──────────────────────────────────────────────────────────────────

/// The LEDBAT target queueing delay (BEP 29 §3: 100 ms).
pub const LEDBAT_TARGET_MS: f64 = 100.0;
/// LEDBAT's gain: the fraction of the target the window moves by per acknowledged byte.
pub const LEDBAT_GAIN: f64 = 1.0;
/// The window floor: one full segment plus its header, as BEP 29 specifies.
pub const LEDBAT_MIN_WINDOW_BYTES: f64 = (UTP_MSS + HEADER_BYTES) as f64;

/// LEDBAT's congestion window, driven by the delay the peer's acknowledgements measure.
///
/// The algorithm (BEP 29 §3): keep a base (minimum) one-way delay, compare the latest sample
/// with it, and move the window by `gain × (target − queueing) / target × acked / window`.
/// While the window is still in slow start it doubles per round until the first delay signal
/// or a loss. A timeout collapses it to the floor.
#[derive(Debug, Clone)]
pub struct Ledbat {
    cwnd: f64,
    ssthresh: f64,
    base_delay_ms: Option<f64>,
    last_delay_ms: Option<f64>,
    target_ms: f64,
    gain: f64,
    slow_start: bool,
    timeouts: u32,
}

impl Ledbat {
    pub fn new() -> Ledbat {
        Ledbat {
            cwnd: 2.0 * LEDBAT_MIN_WINDOW_BYTES,
            ssthresh: f64::INFINITY,
            base_delay_ms: None,
            last_delay_ms: None,
            target_ms: LEDBAT_TARGET_MS,
            gain: LEDBAT_GAIN,
            slow_start: true,
            timeouts: 0,
        }
    }

    /// The window in bytes — what [`UtpConnection::send`] is allowed to keep in flight.
    pub fn cwnd(&self) -> f64 {
        self.cwnd
    }

    pub fn target_delay_ms(&self) -> f64 {
        self.target_ms
    }

    /// The smallest delay seen so far: the path's queueing-free baseline.
    pub fn base_delay_ms(&self) -> Option<f64> {
        self.base_delay_ms
    }

    pub fn last_delay_ms(&self) -> Option<f64> {
        self.last_delay_ms
    }

    pub fn slow_start(&self) -> bool {
        self.slow_start
    }

    pub fn timeouts(&self) -> u32 {
        self.timeouts
    }

    /// The queueing delay above the baseline, or 0 before a baseline exists.
    pub fn queueing_delay_ms(&self) -> f64 {
        match (self.last_delay_ms, self.base_delay_ms) {
            (Some(last), Some(base)) => (last - base).max(0.0),
            _ => 0.0,
        }
    }

    /// One acknowledgement: `delay_ms` is the measured one-way delay sample for the acked
    /// bytes (an RTT sample is the honest stand-in on a single clock), `acked` the bytes it
    /// covers.
    pub fn on_ack(&mut self, delay_ms: f64, acked: usize) {
        let delay_ms = delay_ms.max(0.0);
        self.last_delay_ms = Some(delay_ms);
        self.base_delay_ms = Some(match self.base_delay_ms {
            Some(base) => base.min(delay_ms),
            None => delay_ms,
        });
        let queueing = self.queueing_delay_ms();
        let acked = acked.max(1) as f64;
        if self.slow_start {
            if queueing > self.target_ms / 2.0 {
                // queueing is building: leave slow start and let the delay controller take over
                self.slow_start = false;
                self.ssthresh = self.cwnd;
            } else {
                self.cwnd += acked;
                self.cwnd = self.cwnd.min(self.ssthresh);
                return;
            }
        }
        let off_target = (self.target_ms - queueing) / self.target_ms;
        // LEDBAT: cwnd += gain × off_target × acked / cwnd
        self.cwnd += self.gain * off_target * acked / self.cwnd;
        self.cwnd = self
            .cwnd
            .clamp(LEDBAT_MIN_WINDOW_BYTES, 64.0 * 1024.0 * 1024.0);
    }

    /// A retransmission timeout: the window drops to the floor, slow start ends, and the
    /// threshold halves (so recovery grows back only to where it was).
    pub fn on_timeout(&mut self) {
        self.timeouts += 1;
        self.ssthresh = (self.cwnd / 2.0).max(LEDBAT_MIN_WINDOW_BYTES);
        self.cwnd = LEDBAT_MIN_WINDOW_BYTES;
        self.slow_start = false;
    }
}

impl Default for Ledbat {
    fn default() -> Ledbat {
        Ledbat::new()
    }
}

// ── connection ──────────────────────────────────────────────────────────────

/// How many times one segment is retransmitted before the connection gives up.
const MAX_RETRANSMITS: u32 = 5;
/// The retransmission timeout floor.
const MIN_RTO_MS: u64 = 200;

#[derive(Debug)]
struct SentSegment {
    seq: u16,
    payload: Vec<u8>,
    sent_at: Instant,
    attempts: u32,
}

/// One uTP session over a UDP socket.
#[derive(Debug)]
pub struct UtpConnection {
    sock: UdpSocket,
    peer: SocketAddr,
    /// The connection id this side writes with, in every packet except the initiator's SYN.
    send_id: u16,
    /// The connection id the peer writes with, and the id the initiator's SYN must carry:
    /// BEP 29 makes the two ids neighbours (`recv_id == send_id - 1` for the initiator,
    /// `recv_id == send_id + 1` for the acceptor), which is what libtorrent's
    /// `utp_socket_manager::new_utp_socket` derives from the SYN's id.
    recv_id: u16,
    seq_nr: u16,
    ack_nr: u16,
    ledbat: Ledbat,
    /// Segments sent but not yet acknowledged, oldest first.
    in_flight: Vec<SentSegment>,
    /// The last window the peer advertised, in bytes; `None` until a packet carries one.
    /// BEP 29 makes an explicit zero mean "stop", so it cannot share a value with
    /// "nothing advertised yet".
    peer_wnd: Option<u32>,
    started: Instant,
    retransmits: u32,
    /// The timeout the `Read`/`Write` implementations use, so a uTP session can stand in for a
    /// socket anywhere the wire code reads or writes one.
    io_timeout_ms: u64,
    /// `true` once the peer sent a FIN.
    peer_closed: bool,
    /// Bytes received past the end of a short `Read` buffer. uTP delivers whole segments, so a
    /// 4-byte read of a 40-byte segment must keep the other 36 for the next read instead of
    /// dropping them — without this the BitTorrent length-prefix reads would lose data.
    pending: Vec<u8>,
}

impl UtpConnection {
    /// The congestion controller this session used.
    pub fn ledbat(&self) -> &Ledbat {
        &self.ledbat
    }

    pub fn cwnd(&self) -> f64 {
        self.ledbat.cwnd()
    }

    /// What this end can still buffer for the reader: the advertised `wnd_size`. It used to be
    /// the congestion window, which describes the *path*, not the receiver — so a peer with a
    /// slow reader told its sender to push as fast as LEDBAT allowed and then dropped what it
    /// could not hold. [`MAX_PENDING_BYTES`] is the real buffer bound, and the room left in it
    /// is the honest number to advertise.
    pub fn receive_window(&self) -> u32 {
        MAX_PENDING_BYTES.saturating_sub(self.pending.len()) as u32
    }

    /// What may be in flight right now: LEDBAT's congestion window, further limited by the
    /// window the peer advertised. The peer's window is flow control — ignoring it is how a
    /// uTP sender overruns a receiver that is slower than the path.
    pub fn effective_window(&self) -> f64 {
        match self.peer_wnd {
            // nothing advertised yet (a bare SYN): the path limit is all we know
            None => self.ledbat.cwnd(),
            // an explicit zero is BEP 29's "stop": no room at all until the peer reopens
            Some(window) => self.ledbat.cwnd().min(window as f64),
        }
    }

    /// Retransmissions this session performed (a measured number, not an estimate).
    /// `true` once the peer has sent a FIN.
    pub fn is_closed(&self) -> bool {
        self.peer_closed
    }

    pub fn retransmits(&self) -> u32 {
        self.retransmits
    }

    pub fn peer(&self) -> SocketAddr {
        self.peer
    }

    /// Sets the timeout the `Read`/`Write` implementations wait with.
    pub fn set_io_timeout_ms(&mut self, timeout_ms: u64) {
        self.io_timeout_ms = timeout_ms.max(1);
    }

    fn timestamp_micros(&self) -> u32 {
        self.started.elapsed().as_micros() as u32
    }

    fn send_packet(&self, header: &UtpHeader, payload: &[u8]) -> Result<(), String> {
        if std::env::var_os("AFRAIM72_TORRENT_DIAL_LOG").is_some() {
            eprintln!(
                "[utp-out] type={} id={} seq={} ack={} wnd={} payload={}",
                header.packet_type,
                header.connection_id,
                header.seq_nr,
                header.ack_nr,
                header.wnd_size,
                payload.len()
            );
        }
        let mut datagram = header.encode().to_vec();
        datagram.extend_from_slice(payload);
        self.sock
            .send_to(&datagram, self.peer)
            .map(|_| ())
            .map_err(|e| format!("uTP send to {} failed: {e}", self.peer))
    }

    fn send_state(&mut self) -> Result<(), String> {
        let mut header = UtpHeader::new(ST_STATE, self.send_id);
        header.timestamp_micros = self.timestamp_micros();
        header.ack_nr = self.ack_nr;
        header.wnd_size = self.receive_window();
        self.send_packet(&header, &[])
    }

    /// Reads one datagram from the peer, with a deadline. Returns `None` on timeout.
    fn recv_packet(&mut self, timeout: Duration) -> Result<Option<(UtpHeader, Vec<u8>)>, String> {
        if self
            .sock
            .set_read_timeout(Some(timeout.max(Duration::from_millis(1))))
            .is_err()
        {
            return Err("the uTP socket timeout could not be set".into());
        }
        let mut buffer = vec![0u8; 2048];
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .unwrap_or(Duration::ZERO);
            if remaining.is_zero() {
                return Ok(None);
            }
            if self.sock.set_read_timeout(Some(remaining)).is_err() {
                return Err("the uTP socket timeout could not be set".into());
            }
            match self.sock.recv_from(&mut buffer) {
                Ok((size, from)) => {
                    if from != self.peer {
                        continue; // a datagram from another peer is not this session's
                    }
                    let header = UtpHeader::decode(&buffer[..size])?;
                    if std::env::var_os("AFRAIM72_TORRENT_DIAL_LOG").is_some() {
                        eprintln!(
                            "[utp-in] type={} id={} (want {}) seq={} ack={} wnd={} len={}",
                            header.packet_type,
                            header.connection_id,
                            self.recv_id,
                            header.seq_nr,
                            header.ack_nr,
                            header.wnd_size,
                            size - HEADER_BYTES
                        );
                    }
                    if header.connection_id != self.recv_id {
                        continue; // another session's packet
                    }
                    let payload = buffer[HEADER_BYTES..size].to_vec();
                    return Ok(Some((header, payload)));
                }
                Err(error)
                    if error.kind() == io::ErrorKind::WouldBlock
                        || error.kind() == io::ErrorKind::TimedOut =>
                {
                    return Ok(None)
                }
                Err(error) => return Err(format!("uTP receive failed: {error}")),
            }
        }
    }

    /// Handles a STATE packet: acknowledges everything up to `ack_nr` and feeds LEDBAT the
    /// delay the acknowledgement measures.
    fn handle_state(&mut self, header: &UtpHeader) {
        // every STATE carries the peer's current window, and zero is BEP 29's "stop":
        // recording it is what makes the sender wait instead of pushing more data
        self.peer_wnd = Some(header.wnd_size);
        let acked_before = self.in_flight.len();
        let mut acked_bytes = 0usize;
        let mut sample: Option<f64> = None;
        self.in_flight.retain(|segment| {
            // u16 sequence numbers wrap: "at or before ack_nr" is a wrapping comparison
            let behind = header.ack_nr.wrapping_sub(segment.seq) < 0x8000;
            if behind {
                acked_bytes += segment.payload.len();
                if sample.is_none() {
                    sample = Some(segment.sent_at.elapsed().as_secs_f64() * 1000.0);
                }
                false
            } else {
                true
            }
        });
        if acked_bytes > 0 && acked_before > self.in_flight.len() {
            self.ledbat.on_ack(sample.unwrap_or(0.0), acked_bytes);
        }
    }

    /// Sends `data` in MSS segments, keeping at most the LEDBAT window in flight, and returns
    /// how many bytes were acknowledged. A segment that is not acknowledged within the RTO is
    /// retransmitted up to [`MAX_RETRANSMITS`] times, then the connection fails with the reason.
    pub fn send(&mut self, data: &[u8], timeout_ms: u64) -> Result<usize, String> {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
        let mut offset = 0usize;
        while offset < data.len() {
            // wait for window room before adding another segment: the congestion window and
            // the window the peer advertised, whichever is smaller
            while !self.in_flight.is_empty()
                && self.in_flight_bytes() as f64 + UTP_MSS as f64 > self.effective_window()
            {
                if !self.pump_acks(Duration::from_millis(MIN_RTO_MS))? {
                    self.retransmit_oldest()?;
                }
                if Instant::now() >= deadline {
                    return Err(format!(
                        "the uTP send to {} did not finish inside {timeout_ms} ms",
                        self.peer
                    ));
                }
            }
            let end = (offset + UTP_MSS).min(data.len());
            let seq = self.seq_nr;
            self.seq_nr = self.seq_nr.wrapping_add(1);
            let payload = data[offset..end].to_vec();
            self.in_flight.push(SentSegment {
                seq,
                payload: payload.clone(),
                sent_at: Instant::now(),
                attempts: 1,
            });
            self.send_segment(seq, &payload)?;
            offset = end;
        }
        while !self.in_flight.is_empty() {
            if !self.pump_acks(Duration::from_millis(MIN_RTO_MS))? {
                self.retransmit_oldest()?;
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "the uTP send to {} left {} segment(s) unacknowledged after {timeout_ms} ms",
                    self.peer,
                    self.in_flight.len()
                ));
            }
        }
        Ok(data.len())
    }

    /// Writes one DATA segment with the current timestamps, sequence and window.
    fn send_segment(&mut self, seq: u16, payload: &[u8]) -> Result<(), String> {
        let mut header = UtpHeader::new(ST_DATA, self.send_id);
        header.timestamp_micros = self.timestamp_micros();
        header.seq_nr = seq;
        header.ack_nr = self.ack_nr;
        header.wnd_size = self.receive_window();
        self.send_packet(&header, payload)
    }

    fn in_flight_bytes(&self) -> usize {
        self.in_flight
            .iter()
            .map(|segment| segment.payload.len())
            .sum()
    }

    /// Waits for one packet and handles it. Returns `false` when nothing arrived in time.
    fn pump_acks(&mut self, wait: Duration) -> Result<bool, String> {
        match self.recv_packet(wait)? {
            Some((header, payload)) => {
                match header.packet_type {
                    ST_STATE => self.handle_state(&header),
                    ST_RESET => {
                        return Err(format!("the uTP peer {} reset the connection", self.peer))
                    }
                    ST_FIN => {
                        self.ack_nr = header.seq_nr;
                        self.peer_closed = true;
                        self.send_state()?;
                    }
                    ST_DATA => {
                        // data that arrives while we are sending is acknowledged and buffered
                        // for the reader: two peers may write at the same time (a seeder sends
                        // its bitfield while the leecher sends `interested`), and a sender that
                        // ignored inbound data would stall until the RTO on both ends
                        if header.seq_nr == self.ack_nr.wrapping_add(1)
                            && self.pending.len() + payload.len() <= MAX_PENDING_BYTES
                        {
                            self.ack_nr = header.seq_nr;
                            self.pending.extend_from_slice(&payload);
                        }
                        self.send_state()?;
                    }
                    _ => {}
                }
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// Resends the oldest unacknowledged segment and charges the timeout to LEDBAT.
    fn retransmit_oldest(&mut self) -> Result<(), String> {
        let Some(segment) = self.in_flight.first_mut() else {
            return Ok(());
        };
        if segment.attempts >= MAX_RETRANSMITS {
            return Err(format!(
                "the uTP peer {} never acknowledged segment {} after {} attempts",
                self.peer, segment.seq, segment.attempts
            ));
        }
        segment.attempts += 1;
        segment.sent_at = Instant::now();
        let seq = segment.seq;
        let payload = segment.payload.clone();
        self.retransmits += 1;
        self.ledbat.on_timeout();
        let mut header = UtpHeader::new(ST_DATA, self.send_id);
        header.timestamp_micros = self.timestamp_micros();
        header.seq_nr = seq;
        header.ack_nr = self.ack_nr;
        header.wnd_size = self.receive_window();
        self.send_packet(&header, &payload)
    }

    /// Receives one DATA payload, acknowledging it. `Ok(0)` means the peer closed the stream.
    /// Data buffered while sending is returned first.
    pub fn recv(&mut self, buffer: &mut [u8], timeout_ms: u64) -> Result<usize, String> {
        if !self.pending.is_empty() {
            let take = self.pending.len().min(buffer.len());
            buffer[..take].copy_from_slice(&self.pending[..take]);
            self.pending.drain(..take);
            return Ok(take);
        }
        if self.peer_closed {
            return Ok(0);
        }
        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
        loop {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .unwrap_or(Duration::ZERO);
            if remaining.is_zero() {
                return Err(format!(
                    "no uTP data arrived from {} inside {timeout_ms} ms",
                    self.peer
                ));
            }
            let Some((header, payload)) = self.recv_packet(remaining)? else {
                continue;
            };
            match header.packet_type {
                ST_DATA => {
                    if header.seq_nr != self.ack_nr.wrapping_add(1) {
                        // out of order or duplicate: acknowledge what we hold and drop it, as
                        // BEP 29's selective-ack-less receiver must
                        self.send_state()?;
                        continue;
                    }
                    self.ack_nr = header.seq_nr;
                    self.send_state()?;
                    let take = payload.len().min(buffer.len());
                    buffer[..take].copy_from_slice(&payload[..take]);
                    return Ok(take);
                }
                ST_FIN => {
                    self.ack_nr = header.seq_nr;
                    self.send_state()?;
                    return Ok(0);
                }
                ST_RESET => return Err(format!("the uTP peer {} reset the connection", self.peer)),
                ST_STATE => self.handle_state(&header),
                _ => {}
            }
        }
    }

    /// Closes the session: a FIN the peer acknowledges.
    pub fn close(mut self, timeout_ms: u64) -> Result<(), String> {
        let mut header = UtpHeader::new(ST_FIN, self.send_id);
        header.timestamp_micros = self.timestamp_micros();
        header.seq_nr = self.seq_nr;
        header.ack_nr = self.ack_nr;
        self.seq_nr = self.seq_nr.wrapping_add(1);
        self.send_packet(&header, &[])?;
        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
        while Instant::now() < deadline {
            if let Some((packet, _)) = self.recv_packet(Duration::from_millis(MIN_RTO_MS))? {
                if packet.packet_type == ST_STATE && packet.ack_nr == header.seq_nr {
                    return Ok(());
                }
            }
        }
        Err(format!(
            "the uTP peer {} did not acknowledge the FIN",
            self.peer
        ))
    }
}

/// Opens a uTP session: SYN, then the peer's SYNACK names its connection id.
pub fn connect(peer: SocketAddr, timeout_ms: u64) -> Result<UtpConnection, String> {
    let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| format!("uTP socket bind failed: {e}"))?;
    connect_on(sock, peer, timeout_ms)
}

/// Opens a session over an existing socket (the caller may already hold one for the swarm).
pub fn connect_on(
    sock: UdpSocket,
    peer: SocketAddr,
    timeout_ms: u64,
) -> Result<UtpConnection, String> {
    // BEP 29: the initiator names the id it expects the SYNACK on in the SYN, and writes
    // every later packet with the next id up. The two ids are always neighbours.
    let recv_id: u16 = rand::random();
    let send_id: u16 = recv_id.wrapping_add(1);
    let mut connection = UtpConnection {
        sock,
        peer,
        send_id,
        recv_id,
        seq_nr: 1,
        ack_nr: 0,
        ledbat: Ledbat::new(),
        in_flight: Vec::new(),
        peer_wnd: None,
        started: Instant::now(),
        retransmits: 0,
        io_timeout_ms: 10_000,
        peer_closed: false,
        pending: Vec::new(),
    };
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
    let mut attempts = 0u32;
    loop {
        if attempts >= MAX_RETRANSMITS {
            return Err(format!(
                "the uTP peer {peer} never answered the SYN after {attempts} attempts"
            ));
        }
        attempts += 1;
        // BEP 29 (and libtorrent's reading of it): the SYN is the one packet that carries the
        // id the sender expects to *receive* the SYNACK on, and the acceptor's socket is then
        // created with that id, so the id we write with from here on is the next one up.
        let mut syn = UtpHeader::new(ST_SYN, connection.recv_id);
        syn.timestamp_micros = connection.timestamp_micros();
        syn.seq_nr = connection.seq_nr;
        syn.wnd_size = connection.receive_window();
        connection.send_packet(&syn, &[])?;
        let wait = deadline
            .checked_duration_since(Instant::now())
            .unwrap_or(Duration::ZERO);
        if wait.is_zero() {
            return Err(format!(
                "the uTP peer {peer} did not answer the SYN in time"
            ));
        }
        // the SYNACK arrives before the peer's id is known, so read it without the id filter
        let Some((header, _)) = read_synack(&mut connection, wait)? else {
            continue;
        };
        // the acceptor answers on the id we named in the SYN; our outbound keeps `send_id`
        connection.recv_id = header.connection_id;
        // the SYNACK carries the acceptor's receive window, so honour it from the first byte
        // instead of waiting for the next STATE to learn it
        connection.peer_wnd = Some(header.wnd_size);
        // the SYN consumed one sequence number of ours (our first data segment is 2), but
        // the peer's SYNACK is a ST_STATE and a ST_STATE consumes none: its own numbering
        // starts at the SYNACK's seq, so the furthest thing we can claim to have received
        // from it is one below that. Acking the SYNACK's own seq made every packet we sent
        // look like a duplicate ACK and libtorrent dropped the lot.
        connection.seq_nr = connection.seq_nr.wrapping_add(1);
        connection.ack_nr = header.seq_nr.wrapping_sub(1);
        // BEP 29: the ST_STATE that answers the SYN completes the handshake. Sending another
        // ST_STATE here burned a sequence number the peer never expected, so our first data
        // segment looked like a gap and was dropped (libtorrent: "never acknowledged segment").
        // The ACK of the SYNACK rides on the first data packet instead.
        return Ok(connection);
    }
}

/// Reads the SYNACK of a session whose peer id is not known yet (every other type is skipped).
fn read_synack(
    connection: &mut UtpConnection,
    timeout: Duration,
) -> Result<Option<(UtpHeader, Vec<u8>)>, String> {
    let deadline = Instant::now() + timeout;
    let mut buffer = vec![0u8; 2048];
    loop {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .unwrap_or(Duration::ZERO);
        if remaining.is_zero() {
            return Ok(None);
        }
        if connection.sock.set_read_timeout(Some(remaining)).is_err() {
            return Err("the uTP socket timeout could not be set".into());
        }
        match connection.sock.recv_from(&mut buffer) {
            Ok((size, from)) => {
                if std::env::var_os("AFRAIM72_TORRENT_DIAL_LOG").is_some() {
                    let kind = if size > 0 { buffer[0] >> 4 } else { 0 };
                    let ver = if size > 0 { buffer[0] & 0x0F } else { 0 };
                    eprintln!(
                        "[utp-in] {size} bytes from {from} (want {}) type={kind} version={ver}",
                        connection.peer
                    );
                }
                if from != connection.peer {
                    continue;
                }
                let header = UtpHeader::decode(&buffer[..size])?;
                // BEP 29: the acceptor answers a ST_SYN with a ST_STATE packet — that IS the
                // SYNACK. This used to look for ST_SYN, and our own accept() used to send
                // ST_SYN, so both ends agreed with each other and with nobody else.
                if header.packet_type == ST_STATE {
                    let payload = buffer[HEADER_BYTES..size].to_vec();
                    return Ok(Some((header, payload)));
                }
            }
            Err(_) => return Ok(None),
        }
    }
}

/// Accepts one session on `sock`: waits for a SYN, answers with a SYNACK, and returns the
/// session together with the peer address.
pub fn accept(sock: UdpSocket, timeout_ms: u64) -> Result<(UtpConnection, SocketAddr), String> {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
    let mut buffer = vec![0u8; 2048];
    loop {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .unwrap_or(Duration::ZERO);
        if remaining.is_zero() {
            return Err(format!("no uTP SYN arrived inside {timeout_ms} ms"));
        }
        if sock.set_read_timeout(Some(remaining)).is_err() {
            return Err("the uTP socket timeout could not be set".into());
        }
        let (size, from) = match sock.recv_from(&mut buffer) {
            Ok(value) => value,
            Err(_) => continue,
        };
        let header = UtpHeader::decode(&buffer[..size])?;
        if header.packet_type != ST_SYN {
            continue;
        }
        let started = Instant::now();
        // BEP 29: the acceptor takes the SYN's id as its own write id and expects the peer's
        // next packet on the next id up — the mirror image of what the initiator set up.
        let connection = UtpConnection {
            send_id: header.connection_id,
            recv_id: header.connection_id.wrapping_add(1),
            seq_nr: 1,
            ack_nr: header.seq_nr,
            ledbat: Ledbat::new(),
            in_flight: Vec::new(),
            peer_wnd: Some(header.wnd_size),
            started,
            retransmits: 0,
            io_timeout_ms: 10_000,
            peer_closed: false,
            pending: Vec::new(),
            sock,
            peer: from,
        };
        // BEP 29: the answer to a SYN is a ST_STATE packet, not another SYN
        let mut synack = UtpHeader::new(ST_STATE, connection.send_id);
        synack.timestamp_micros = 0;
        synack.seq_nr = connection.seq_nr;
        synack.ack_nr = header.seq_nr;
        synack.wnd_size = connection.receive_window();
        connection.send_packet(&synack, &[])?;
        // a ST_STATE consumes no sequence number: our first data segment carries the
        // SYNACK's seq, which is what the peer's initiator expects next
        return Ok((connection, from));
    }
}

impl io::Read for UtpConnection {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if !self.pending.is_empty() {
            let take = self.pending.len().min(buf.len());
            buf[..take].copy_from_slice(&self.pending[..take]);
            self.pending.drain(..take);
            return Ok(take);
        }
        let timeout = self.io_timeout_ms;
        // one segment fits in MSS bytes, so this never truncates a payload
        let mut scratch = [0u8; UTP_MSS];
        let got = self
            .recv(&mut scratch, timeout)
            .map_err(|error| io::Error::new(io::ErrorKind::TimedOut, error))?;
        let take = got.min(buf.len());
        buf[..take].copy_from_slice(&scratch[..take]);
        self.pending.extend_from_slice(&scratch[take..got]);
        Ok(take)
    }
}

impl io::Write for UtpConnection {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let timeout = self.io_timeout_ms;
        self.send(buf, timeout).map_err(io::Error::other)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::UdpSocket;

    /// A SYNACK as a real acceptor sends one: a ST_STATE carrying the id the SYN named, with
    /// the peer's later packets on the id above it. Every hand-rolled peer in this module used
    /// to answer with a ST_SYN on an id of its own choosing, which is a shape no other
    /// implementation sends — our client agreed with it and with nobody else.
    fn synack_for(syn: &UtpHeader, seq_nr: u16, wnd_size: u32) -> UtpHeader {
        let mut synack = UtpHeader::new(ST_STATE, syn.connection_id);
        synack.seq_nr = seq_nr;
        synack.ack_nr = syn.seq_nr;
        synack.wnd_size = wnd_size;
        synack
    }

    #[test]
    fn a_header_round_trips_byte_for_byte() {
        let mut header = UtpHeader::new(ST_DATA, 0x1234);
        header.timestamp_micros = 0xDEAD_BEEF;
        header.timestamp_difference_micros = 0x0000_2710;
        header.wnd_size = 65535;
        header.seq_nr = 0x0102;
        header.ack_nr = 0x0304;
        let bytes = header.encode();
        assert_eq!(bytes.len(), HEADER_BYTES);
        assert_eq!(bytes[0], (ST_DATA << 4) | UTP_VERSION);
        let decoded = UtpHeader::decode(&bytes).expect("our own header decodes");
        assert_eq!(decoded, header);
    }

    #[test]
    fn a_short_header_or_a_foreign_version_is_refused() {
        assert!(UtpHeader::decode(&[0u8; 12]).is_err());
        let mut bytes = UtpHeader::new(ST_DATA, 1).encode();
        bytes[0] = (ST_DATA << 4) | 2; // version 2
        let error = UtpHeader::decode(&bytes).unwrap_err();
        assert!(error.contains("version"), "{error}");
        let mut bytes = UtpHeader::new(ST_DATA, 1).encode();
        bytes[0] = (9 << 4) | UTP_VERSION; // type 9
        assert!(UtpHeader::decode(&bytes).is_err());
    }

    #[test]
    fn ledbat_grows_in_slow_start_and_backs_off_when_queueing_builds() {
        let mut ledbat = Ledbat::new();
        let start = ledbat.cwnd();
        ledbat.on_ack(20.0, UTP_MSS);
        assert!(ledbat.cwnd() > start, "slow start grows the window");
        assert!(ledbat.base_delay_ms().unwrap() <= 20.0);
        assert!(ledbat.slow_start());
        // a sample far above the target: slow start ends and the window shrinks
        let before = ledbat.cwnd();
        for _ in 0..8 {
            ledbat.on_ack(400.0, UTP_MSS);
        }
        assert!(!ledbat.slow_start());
        assert!(
            ledbat.cwnd() < before,
            "queueing above the {} ms target must shrink the window ({} -> {})",
            LEDBAT_TARGET_MS,
            before,
            ledbat.cwnd()
        );
        assert!(ledbat.queueing_delay_ms() > 0.0);
        assert!(ledbat.cwnd() >= LEDBAT_MIN_WINDOW_BYTES);
    }

    #[test]
    fn a_timeout_collapses_the_window_to_the_floor_and_halves_the_threshold() {
        let mut ledbat = Ledbat::new();
        for _ in 0..4 {
            ledbat.on_ack(10.0, UTP_MSS);
        }
        let before = ledbat.cwnd();
        ledbat.on_timeout();
        assert_eq!(ledbat.cwnd(), LEDBAT_MIN_WINDOW_BYTES);
        assert!(before > ledbat.cwnd());
        assert!(!ledbat.slow_start());
        assert_eq!(ledbat.timeouts(), 1);
    }

    #[test]
    fn a_session_carries_a_payload_between_two_loopback_endpoints() {
        let listener = UdpSocket::bind("127.0.0.1:0").unwrap();
        let server_addr = listener.local_addr().unwrap();
        let payload: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
        let server_payload = payload.clone();
        let server = std::thread::spawn(move || {
            let (mut session, _peer) = accept(listener, 5000).expect("the SYN is accepted");
            let mut received = Vec::new();
            while received.len() < server_payload.len() {
                let mut buffer = vec![0u8; UTP_MSS];
                let read = session
                    .recv(&mut buffer, 5000)
                    .expect("a DATA segment arrives");
                if read == 0 {
                    break;
                }
                received.extend_from_slice(&buffer[..read]);
            }
            assert_eq!(received, server_payload);
            let _ = session; // the session is dropped after the payload
        });
        let mut client = connect(server_addr, 5000).expect("the SYNACK arrives");
        client
            .send(&payload, 5000)
            .expect("the payload is acknowledged");
        assert!(client.cwnd() > 0.0);
        server.join().unwrap();
    }

    #[test]
    fn a_small_advertised_peer_window_stalls_the_sender() {
        let listener = UdpSocket::bind("127.0.0.1:0").unwrap();
        let server_addr = listener.local_addr().unwrap();
        // the peer completes the handshake and then never acknowledges anything
        let server = std::thread::spawn(move || {
            let (session, _peer) = accept(listener, 5000).expect("the SYN is accepted");
            std::thread::sleep(Duration::from_millis(1200));
            drop(session);
        });
        let mut client = connect(server_addr, 5000).expect("the SYNACK arrives");
        assert!(
            client.cwnd() > UTP_MSS as f64 * 1.5,
            "the congestion window alone would allow more than one segment"
        );
        // the peer says it can take one segment: flow control, not congestion control
        client.peer_wnd = Some(UTP_MSS as u32);
        let payload = vec![0u8; UTP_MSS * 8];
        let error = client
            .send(&payload, 300)
            .expect_err("a one-segment peer window must stall the sender");
        assert!(error.contains("did not finish"), "{error}");
        assert!(
            client.in_flight_bytes() <= UTP_MSS,
            "the sender put {} bytes in flight against a {UTP_MSS} byte window",
            client.in_flight_bytes()
        );
        server.join().unwrap();
    }

    #[test]
    fn a_peer_that_advertises_a_zero_window_stops_the_sender() {
        // BEP 29: wnd_size 0 means "stop". Read as "nothing advertised yet" it left the
        // sender running at the congestion window, pushing data at a peer that had asked
        // it to wait.
        let listener = UdpSocket::bind("127.0.0.1:0").unwrap();
        let server_addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (session, _peer) = accept(listener, 5000).expect("the SYN is accepted");
            std::thread::sleep(Duration::from_millis(1200));
            drop(session);
        });
        let mut client = connect(server_addr, 5000).expect("the SYNACK arrives");
        client.peer_wnd = Some(0);
        assert_eq!(
            client.effective_window(),
            0.0,
            "an explicit zero window must leave no room to send"
        );
        let payload = vec![0u8; UTP_MSS * 4];
        let error = client
            .send(&payload, 300)
            .expect_err("a zero window must stall the sender");
        assert!(error.contains("did not finish"), "{error}");
        assert!(
            client.in_flight_bytes() <= UTP_MSS,
            "the sender put {} bytes in flight against a stopped window",
            client.in_flight_bytes()
        );
        server.join().unwrap();
    }

    #[test]
    fn a_state_that_carries_a_zero_window_stops_the_sender() {
        // The zero has to arrive on the wire. A test that assigns peer_wnd directly proves the
        // getter, not handle_state: with that line put back to `if wnd_size > 0`, every other
        // test in this module stays green. Here the peer is a socket: it opens a full window in
        // the SYNACK, collects the data the sender pushes into it, then acknowledges all of it
        // with wnd_size 0, which BEP 29 defines as "stop", and stops acknowledging.
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = socket.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut buffer = vec![0u8; 2048];
            let (size, from) = socket.recv_from(&mut buffer).unwrap();
            let syn = UtpHeader::decode(&buffer[..size]).unwrap();
            assert_eq!(syn.packet_type, ST_SYN);
            let synack = synack_for(&syn, 13, 65535);
            socket.send_to(&synack.encode(), from).unwrap();
            // take the first two segments, which is the burst the starting congestion window
            // allows, and acknowledge both in one STATE that closes the window. Acknowledging
            // earlier would leave the sender mid-burst; waiting longer would let its first
            // retransmission timeout fire, halve the congestion window and hide the difference
            // this test exists to measure.
            let mut received = 0usize;
            let mut last = None;
            while received < 2 {
                let (size, from) = socket.recv_from(&mut buffer).unwrap();
                let Ok(packet) = UtpHeader::decode(&buffer[..size]) else {
                    continue;
                };
                if packet.packet_type != ST_DATA {
                    continue;
                }
                received += 1;
                last = Some((packet.seq_nr, from));
            }
            let (last_seq, from) = last.expect("two DATA segments arrive");
            let mut stop = UtpHeader::new(ST_STATE, syn.connection_id);
            stop.ack_nr = last_seq;
            stop.wnd_size = 0;
            socket.send_to(&stop.encode(), from).unwrap();
            // keep reading until the client gives up: a peer that stopped reading would make the
            // sender's behaviour depend on this socket's receive buffer instead of the window it
            // advertised. What arrives here is not counted: a segment already on the wire when the
            // stop was sent can land after it, and that is not the sender ignoring the stop. What
            // the stop did is measured on the sender, where the count is exact.
            socket
                .set_read_timeout(Some(Duration::from_millis(700)))
                .unwrap();
            while socket.recv_from(&mut buffer).is_ok() {}
        });
        let mut client = connect(addr, 5000).expect("the SYNACK arrives");
        assert_eq!(
            client.peer_wnd,
            Some(65535),
            "the SYNACK window must be adopted before the stop arrives"
        );
        let payload = vec![0u8; UTP_MSS * 8];
        let error = client
            .send(&payload, 600)
            .expect_err("a zero window on the wire must stall the sender");
        assert!(error.contains("uTP send"), "{error}");
        assert!(
            client.in_flight_bytes() <= UTP_MSS,
            "the sender kept {} bytes in flight after the peer said stop",
            client.in_flight_bytes()
        );
        server.join().unwrap();
    }

    #[test]
    fn the_advertised_window_is_the_receive_buffer_not_the_congestion_window() {
        let listener = UdpSocket::bind("127.0.0.1:0").unwrap();
        let server_addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (session, _peer) = accept(listener, 5000).expect("the SYN is accepted");
            std::thread::sleep(Duration::from_millis(200));
            drop(session);
        });
        let client = connect(server_addr, 5000).expect("the SYNACK arrives");
        assert_eq!(
            client.peer_wnd,
            Some(MAX_PENDING_BYTES as u32),
            "the SYNACK from the acceptor must carry its receive_window()"
        );
        assert_eq!(
            client.receive_window(),
            MAX_PENDING_BYTES as u32,
            "an idle reader advertises its whole buffer"
        );
        assert!(
            client.receive_window() as f64 > client.cwnd(),
            "the receive window is not the congestion window"
        );
        server.join().unwrap();
    }

    #[test]
    fn a_silent_peer_is_a_connect_timeout_not_a_hang() {
        let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = silent.local_addr().unwrap();
        let error = connect(addr, 300).expect_err("nobody answers the SYN");
        assert!(error.contains("SYN"), "{error}");
    }

    #[test]
    fn a_lost_segment_is_retransmitted_and_counted() {
        // a peer that ignores the first DATA datagram, then accepts the retransmission
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = socket.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut buffer = vec![0u8; 2048];
            // SYN
            let (size, from) = socket.recv_from(&mut buffer).unwrap();
            let syn = UtpHeader::decode(&buffer[..size]).unwrap();
            assert_eq!(syn.packet_type, ST_SYN);
            // BEP 29: the SYN carries the sender's receive window on the wire
            assert_eq!(
                syn.wnd_size, MAX_PENDING_BYTES as u32,
                "the SYN must advertise receive_window(), not a placeholder zero"
            );
            let synack = synack_for(&syn, 7, 65535);
            socket.send_to(&synack.encode(), from).unwrap();
            // the client's own STATE ack for the SYNACK arrives first; skip it
            let mut dropped = UtpHeader::new(ST_STATE, 0);
            while dropped.packet_type != ST_DATA {
                let (size, _) = socket.recv_from(&mut buffer).unwrap();
                dropped = UtpHeader::decode(&buffer[..size]).unwrap();
                assert_eq!(
                    dropped.wnd_size, MAX_PENDING_BYTES as u32,
                    "every uTP header we send must carry receive_window()"
                );
            }
            // first DATA: dropped on purpose
            // the retransmission: acknowledge it
            let (size, _) = socket.recv_from(&mut buffer).unwrap();
            let again = UtpHeader::decode(&buffer[..size]).unwrap();
            assert_eq!(again.packet_type, ST_DATA);
            assert_eq!(again.seq_nr, dropped.seq_nr, "the same segment came again");
            let mut ack = UtpHeader::new(ST_STATE, syn.connection_id);
            ack.ack_nr = again.seq_nr;
            ack.wnd_size = 65535;
            socket.send_to(&ack.encode(), from).unwrap();
        });
        let mut client = connect(addr, 5000).expect("the SYNACK arrives");
        client
            .send(b"retransmit-me", 5000)
            .expect("the retry is acknowledged");
        assert_eq!(
            client.retransmits(),
            1,
            "exactly one retransmission happened"
        );
        server.join().unwrap();
    }
    #[test]
    fn a_simultaneous_write_from_both_ends_is_buffered_not_lost() {
        // BEP 29 sessions are full duplex: a seeder sends its bitfield while the leecher sends
        // `interested`, and neither reads before it writes. The data each side receives while
        // it is still sending is acknowledged and buffered for its reader, never dropped — the
        // BitTorrent wire would otherwise stall until both RTOs expired.
        let listener = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut session, _from) = accept(listener, 3000).expect("accept");
            let out = vec![0xAAu8; 900];
            session.send(&out, 3000).expect("the server writes first");
            let mut got = vec![0u8; 900];
            let mut filled = 0usize;
            while filled < got.len() {
                let n = session.recv(&mut got[filled..], 3000).expect("server read");
                assert!(n > 0, "a closed stream would lose the client's bytes");
                filled += n;
            }
            got
        });
        let mut client = connect(addr, 3000).expect("connect");
        let out = vec![0x55u8; 900];
        client.send(&out, 3000).expect("the client writes first");
        let mut got = vec![0u8; 900];
        let mut filled = 0usize;
        while filled < got.len() {
            let n = client.recv(&mut got[filled..], 3000).expect("client read");
            assert!(n > 0);
            filled += n;
        }
        assert_eq!(got, vec![0xAAu8; 900], "the client reads every byte");
        assert_eq!(
            server.join().expect("the server thread finishes"),
            vec![0x55u8; 900],
            "the server reads every byte the client wrote while it was sending"
        );
    }

    #[test]
    fn a_close_is_a_fin_the_peer_acknowledges() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = socket.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut buffer = vec![0u8; 2048];
            let (size, from) = socket.recv_from(&mut buffer).unwrap();
            let syn = UtpHeader::decode(&buffer[..size]).unwrap();
            let synack = synack_for(&syn, 9, 65535);
            socket.send_to(&synack.encode(), from).unwrap();
            // the client's STATE for the SYNACK, then its FIN
            let mut fin = UtpHeader::new(ST_STATE, 0);
            while fin.packet_type != ST_FIN {
                let (size, _) = socket.recv_from(&mut buffer).unwrap();
                fin = UtpHeader::decode(&buffer[..size]).unwrap();
            }
            let mut ack = UtpHeader::new(ST_STATE, syn.connection_id);
            ack.ack_nr = fin.seq_nr;
            ack.wnd_size = 65535;
            socket.send_to(&ack.encode(), from).unwrap();
        });
        let client = connect(addr, 5000).expect("the SYNACK arrives");
        client.close(3000).expect("the FIN is acknowledged");
        server.join().unwrap();
    }

    #[test]
    fn the_syn_names_the_id_the_synack_arrives_on_and_data_uses_the_next_one() {
        // BEP 29's oddest rule, and the one that kept libtorrent from acknowledging a single
        // byte of ours: the initiator's SYN carries the id it expects the SYNACK on, and every
        // later packet carries the id one above it. The acceptor derives both from the SYN.
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = socket.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut buffer = vec![0u8; 2048];
            let (size, from) = socket.recv_from(&mut buffer).unwrap();
            let syn = UtpHeader::decode(&buffer[..size]).unwrap();
            assert_eq!(syn.packet_type, ST_SYN);
            let synack = synack_for(&syn, 0x1111, 65535);
            socket.send_to(&synack.encode(), from).unwrap();
            let (size, _) = socket.recv_from(&mut buffer).unwrap();
            let data = UtpHeader::decode(&buffer[..size]).unwrap();
            assert_eq!(data.packet_type, ST_DATA);
            assert_eq!(
                data.connection_id,
                syn.connection_id.wrapping_add(1),
                "the initiator writes with the id above the one its SYN named"
            );
            assert_eq!(
                data.ack_nr,
                synack.seq_nr.wrapping_sub(1),
                "a ST_STATE consumes no sequence number, so the SYNACK's own seq is not acked"
            );
            let mut ack = UtpHeader::new(ST_STATE, syn.connection_id);
            ack.ack_nr = data.seq_nr;
            ack.wnd_size = 65535;
            socket.send_to(&ack.encode(), from).unwrap();
            (syn.connection_id, data.connection_id)
        });
        let mut client = connect(addr, 5000).expect("the SYNACK arrives");
        client
            .send(b"the ids line up", 5000)
            .expect("the data is acked");
        let (syn_id, data_id) = server.join().unwrap();
        assert_eq!(data_id, syn_id.wrapping_add(1));
    }

    #[test]
    fn the_acceptor_answers_on_the_syns_id_and_reuses_the_synacks_seq_for_data() {
        let listener = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut session, _peer) = accept(listener, 5000).expect("the SYN is accepted");
            session
                .send(b"the first thing this side says", 5000)
                .expect("the peer acknowledges it");
        });
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut buffer = vec![0u8; 2048];
        let id: u16 = 0x5151;
        let mut syn = UtpHeader::new(ST_SYN, id);
        syn.seq_nr = 1;
        syn.wnd_size = MAX_PENDING_BYTES as u32;
        client.send_to(&syn.encode(), addr).unwrap();
        let (size, _from) = client.recv_from(&mut buffer).unwrap();
        let synack = UtpHeader::decode(&buffer[..size]).unwrap();
        assert_eq!(
            synack.packet_type, ST_STATE,
            "BEP 29 answers a SYN with a ST_STATE, not another SYN"
        );
        assert_eq!(
            synack.connection_id, id,
            "the acceptor writes on the id the SYN named"
        );
        assert_eq!(synack.ack_nr, syn.seq_nr);
        let mut data = UtpHeader::new(ST_DATA, id.wrapping_add(1));
        data.seq_nr = 2;
        data.ack_nr = synack.seq_nr.wrapping_sub(1);
        data.wnd_size = MAX_PENDING_BYTES as u32;
        let mut datagram = data.encode().to_vec();
        datagram.extend_from_slice(b"hello");
        client.send_to(&datagram, addr).unwrap();
        loop {
            let (size, _) = client.recv_from(&mut buffer).unwrap();
            let packet = UtpHeader::decode(&buffer[..size]).unwrap();
            if packet.packet_type != ST_DATA {
                continue;
            }
            assert_eq!(
                packet.connection_id, id,
                "the acceptor keeps writing on its own id"
            );
            assert_eq!(
                packet.seq_nr, synack.seq_nr,
                "a ST_STATE consumes no sequence number, so the first data reuses its seq"
            );
            let mut ack = UtpHeader::new(ST_STATE, id.wrapping_add(1));
            ack.ack_nr = packet.seq_nr;
            ack.wnd_size = MAX_PENDING_BYTES as u32;
            client.send_to(&ack.encode(), addr).unwrap();
            break;
        }
        server.join().unwrap();
    }
}
