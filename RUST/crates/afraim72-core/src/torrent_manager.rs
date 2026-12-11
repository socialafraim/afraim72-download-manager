//! torrent_manager — the live, thread-driven torrent job manager (round R2-01a).
//!
//! Owns the named open item "torrent manager": keeps live state for torrent jobs
//! (`.torrent` bytes, magnet URIs, or a pre-parsed [`TorrentMeta`]) behind the public
//! API the RPC layer wires to. One worker thread per job drives the real pipeline:
//! tracker announce (tier order) → peer selection → `torrent_wire::download_pieces`
//! with per-piece SHA-1 verification. Magnet jobs first fetch the info dict from
//! peers via `torrent_wire::fetch_metadata_from_peer` (peers from tracker announces,
//! falling back to the real DHT in `torrent_dht::DhtClient`), and only trust the
//! metadata when its SHA-1 equals the magnet's `xt` infohash.
//!
//! Honesty rules (the law for this module):
//! - every number in [`TorrentJobState`] is measured: pieces counted after SHA-1
//!   verification, bytes derived from verified piece sizes, counters taken from real
//!   announce replies — nothing invented;
//! - tracker status is `"announced"`, `"no peers"`, or the real error text;
//!   `seeds`/`peers_count` are filled only when the announce reply carries
//!   `complete`/`incomplete`, otherwise `None`;
//! - `error` is set only from real failures (announce errors, metadata-fetch errors,
//!   piece verification failures), never from speculation;
//! - no auto-seeding: `Seeding` is reached only through the explicit
//!   [`TorrentManager::seed`], which starts a real BitTorrent listener serving
//!   SHA-1-verified pieces from disk.
//!
//! Reuse: handshake / ut_metadata / piece download come from `torrent_wire`
//! (`connect_and_handshake`, `fetch_metadata_from_peer`, `download_pieces`,
//! `handshake_bytes`, `announce_url`, `parse_compact_peers`). The announce here goes
//! through `announce_url` + `parse_compact_peers` (one real HTTP GET per tracker) so
//! the full reply dict is available for `interval`/`complete`/`incomplete`, which
//! `torrent_wire::announce` discards by returning only the peer list.
//!
//! Interior mutability: `Mutex<HashMap<String, Arc<Mutex<JobInner>>>>` — callers can
//! hold `Arc<TorrentManager>` and share it across threads.

use crate::app_events::{AppEvent, AppEvents};
use crate::torrent_meta::TorrentMeta;
use crate::torrent_wire;
use sha1::{Digest as _, Sha1};
use std::collections::HashMap;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

// R5-INT-1: the TEMPORARY #[path] shim (R5-TR-A-E) is removed — lib.rs now declares
// `pub mod torrent_files;` at crate level, so this file imports it via the crate path.
use crate::torrent_files::{
    flush_selected_files, piece_file_ranges, read_global_range, read_piece_from_files, safe_join,
    validate_layout, SKIP,
};
use std::collections::HashSet;

const ST_FETCHING: &str = "FetchingMetadata";
const ST_DOWNLOADING: &str = "Downloading";
const ST_SEEDING: &str = "Seeding";
/// A seed that has ended. Its own state, not `Completed`: "the download finished" and
/// "the seed ended" are two different facts, and the second one always has an ending to
/// explain. The catalogue key `state.seeded` is this state's label.
pub(crate) const ST_SEEDED: &str = "Seeded";
const ST_PAUSED: &str = "Paused";
pub(crate) const ST_COMPLETED: &str = "Completed";
pub(crate) const ST_FAILED: &str = "Failed";

/// One tracker of a job, mirroring what we really saw on the wire. `seeds`/`peers_count`
/// are filled ONLY when the announce reply carries `complete`/`incomplete`; `status`
/// is `"announced"`, `"no peers"`, or the real error string.
#[derive(Debug, Clone, serde::Serialize)]
pub struct TrackerState {
    pub url: String,
    pub tier: i32,
    pub status: String,
    pub message: Option<String>,
    pub last_announce: Option<String>,
    pub next_announce: Option<String>,
    pub seeds: Option<i64>,
    pub peers_count: Option<i64>,
}

/// Honest snapshot of a live torrent job. `total_size`/`pieces_total` are 0 while a
/// magnet job is still fetching its metadata (they are unknown, not zero-length).
#[derive(Debug, Clone, serde::Serialize)]
pub struct TorrentJobState {
    pub id: String,
    pub source_kind: String,
    pub name: String,
    pub infohash: String,
    pub total_size: i64,
    pub pieces_total: usize,
    pub pieces_done: usize,
    pub state: String,
    pub error: Option<String>,
    pub folder: String,
    pub file_path: Option<String>,
    pub downloaded_bytes: i64,
    pub trackers: Vec<TrackerState>,
    pub peers_known: usize,
    pub last_activity: Option<String>,
    /// Connections the seeding listener turned away because one of its limits was reached,
    /// and the reason for the most recent one. A refusal is a fact about the run and is
    /// reported rather than swallowed: a peer that is dropped silently is indistinguishable
    /// from a peer that never arrived.
    pub seed_refused: u64,
    pub seed_last_refusal: Option<String>,
    /// How long this job has been seeding, in seconds, and the ratio it has reached
    /// (uploaded / the torrent's own size). Real counters: a job that is not seeding
    /// reports 0, and a torrent of no size has no ratio.
    pub seed_seconds: i64,
    pub seed_ratio: f64,
    /// Why seeding stopped on its own (a ratio or time limit), `None` while it runs and
    /// `None` when a person stopped it: the two are different facts.
    pub seed_stop_reason: Option<String>,
    /// Who ended the seed: `person` when someone stopped it, `ratio` or `time` when a
    /// limit did. `None` while it runs, and `None` for a seed that has not ended.
    pub seed_stopped_by: Option<String>,
    /// Which listener this seed is actually serving on: `dual-stack [::]` when one socket
    /// takes IPv4 and IPv6, `ipv4 only` when the system refused the dual-stack socket. A
    /// run has to say which one it got, or a result cannot be attributed to a configuration.
    pub seed_listener: Option<String>,
    /// The rule this job seeds under as configured, not as measured: `None` for a limit that
    /// is off, so the interface can show what will stop the seed before it stops.
    pub seed_ratio_limit: Option<f64>,
    pub seed_time_limit_secs: Option<u64>,
}

struct JobInner {
    id: String,
    source_kind: String,
    name: String,
    infohash: String,
    peer_id_hex: String,
    folder: PathBuf,
    meta: Option<TorrentMeta>,
    magnet_trackers: Vec<String>,
    /// Per-file download priorities (R5-TR-A-E owner directive 2): one entry per
    /// `meta.files`, `SKIP` (-1) = never download / never created on disk, anything
    /// else clamped 0..=2. Empty while a magnet job has no metadata yet; defaults to
    /// all-Normal (2) the moment the meta exists. A priority change never deletes a
    /// file already on disk.
    file_priorities: Vec<i32>,
    /// Peers a swarm told us about over PEX (BEP 11), each with the uTP flag its `added.f`
    /// byte carried. The worker merges the pool into the next round's peer list, so a peer
    /// discovered during one round is tried in the next and keeps its transport flag.
    pex_peers: crate::torrent_wire::PexSink,
    state: String,
    error: Option<String>,
    pieces_done: usize,
    downloaded_bytes: i64,
    uploaded_bytes: Arc<AtomicU64>,
    file_path: Option<PathBuf>,
    trackers: Vec<TrackerState>,
    peers_known: usize,
    last_activity: Option<String>,
    announce_interval: Option<i64>,
    cancel: Arc<AtomicBool>,
    seed_cancel: Arc<AtomicBool>,
    /// How many connections the seeding listener refused for exceeding a limit, and why the
    /// last one was refused.
    seed_refused: u64,
    seed_last_refusal: Option<String>,
    /// BEP 16: whether this seed hands out one piece per peer at a time and chokes a peer
    /// that asks for anything else. Read when the seed starts.
    super_seed: bool,
    /// How many pieces this seed put on the table, and how many requests it refused for
    /// asking for a piece that was not offered. Real counters; zero for a normal seed.
    super_seed_offers: u64,
    super_seed_refusals: u64,
    /// The copy ledger this seed run chooses from: how many times each piece has left this
    /// machine. `None` until a seed starts, and `None` for a normal seed, which has no such
    /// bookkeeping to report.
    super_seed_ledger: Option<Arc<crate::torrent_superseed::CopyLedger>>,
    /// When this seed started, why it stopped on its own if it did, and which listener it
    /// is serving on.
    seed_started: Option<Instant>,
    seed_stop_reason: Option<String>,
    seed_stopped_by: Option<String>,
    /// How long the seed ran, frozen when it ended: a stopped seed that kept counting
    /// would report a run longer than the one that actually happened.
    seed_elapsed_secs: i64,
    seed_listener: Option<String>,
    /// This job's own seeding rule: it starts as a copy of the app-wide rule and can be
    /// changed for this item alone, so one torrent can stop at 1.5x while another seeds on
    /// the default. The seed loop reads it every pass, so a change reaches a running seed.
    seed_rules: Arc<Mutex<SeedingRules>>,
    generation: u64,
    listen_port: Option<u16>,
    events: Option<Arc<AppEvents>>,
}

/// The full announce reply we actually received. `torrent_wire::announce` throws the
/// reply dict away after extracting peers; the manager needs `interval`,
/// `complete` and `incomplete` too, so it re-uses `announce_url` +
/// `parse_compact_peers` over the same one HTTP GET.
struct AnnounceOutcome {
    peers: Vec<SocketAddr>,
    interval: Option<i64>,
    complete: Option<i64>,
    incomplete: Option<i64>,
}

struct AnnounceError {
    text: String,
    tracker_reason: Option<String>,
}

// reason: arguments mirror the per-job worker context; a struct would hide the wiring
#[allow(clippy::too_many_arguments)]
fn announce_full(
    base: &str,
    infohash_hex: &str,
    peer_id_hex: &str,
    port: u16,
    uploaded: u64,
    downloaded: u64,
    left: i64,
    event: &str,
    timeout_ms: u64,
) -> Result<AnnounceOutcome, AnnounceError> {
    // R4 (owner order 9): udp:// trackers ride the BEP 15 UDP protocol module — the
    // old path produced reqwest "builder error for url (udp://…)" for every UDP
    // tracker, which is exactly what the live session exposed. Same honest error
    // mapping as the HTTP path.
    if let Some(rest) = base.strip_prefix("udp://") {
        return announce_full_udp(
            rest,
            infohash_hex,
            peer_id_hex,
            port,
            uploaded,
            downloaded,
            left,
            event,
            timeout_ms,
        );
    }
    let url = torrent_wire::announce_url(
        base,
        infohash_hex,
        peer_id_hex,
        port,
        uploaded,
        downloaded,
        left,
        event,
        torrent_wire::local_ipv6_address(),
    )
    .map_err(|e| AnnounceError {
        text: e,
        tracker_reason: None,
    })?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(timeout_ms))
        .build()
        .map_err(|e| AnnounceError {
            text: format!("tracker client build failed: {e}"),
            tracker_reason: None,
        })?;
    let resp = client.get(&url).send().map_err(|e| AnnounceError {
        text: format!("announce failed: {e}"),
        tracker_reason: None,
    })?;
    let status = resp.status();
    if !status.is_success() {
        return Err(AnnounceError {
            text: format!("tracker answered HTTP {status}"),
            tracker_reason: None,
        });
    }
    let body = resp.bytes().map_err(|e| AnnounceError {
        text: format!("tracker reply read failed: {e}"),
        tracker_reason: None,
    })?;
    let v = crate::torrent_meta::parse(&body).map_err(|e| AnnounceError {
        text: format!("tracker reply unreadable: {e}"),
        tracker_reason: None,
    })?;
    if let Some(reason) = v.dict_get("failure reason").and_then(|x| x.as_str()) {
        return Err(AnnounceError {
            text: format!("tracker failure: {reason}"),
            tracker_reason: Some(reason.to_string()),
        });
    }
    // BEP 7: an IPv6 swarm is announced in `peers6` and a v6-only tracker may send no `peers`
    // at all. Gating the parse on `peers` alone dropped every IPv6 peer a real tracker offered:
    // libtorrent seeding on ::1 was announced, answered, and then never dialled.
    let peers = if v.dict_get("peers").is_some() || v.dict_get("peers6").is_some() {
        torrent_wire::parse_compact_peers(&v).map_err(|e| AnnounceError {
            text: format!("tracker peers field unreadable: {e}"),
            tracker_reason: None,
        })?
    } else {
        Vec::new()
    };
    Ok(AnnounceOutcome {
        peers,
        interval: v.dict_get("interval").and_then(|x| x.as_int()),
        complete: v.dict_get("complete").and_then(|x| x.as_int()),
        incomplete: v.dict_get("incomplete").and_then(|x| x.as_int()),
    })
}

fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339()
}

/// BEP 15 announce for a `udp://host:port[/announce]` tracker URL. The backoff
/// ladder stays bounded by the caller's timeout budget (two rungs: half + full),
/// so one slow tracker cannot dominate an announce round.
#[allow(clippy::too_many_arguments)]
fn announce_full_udp(
    rest: &str,
    infohash_hex: &str,
    peer_id_hex: &str,
    port: u16,
    uploaded: u64,
    downloaded: u64,
    left: i64,
    event: &str,
    timeout_ms: u64,
) -> Result<AnnounceOutcome, AnnounceError> {
    use std::net::UdpSocket;
    let host = rest.trim_end_matches('/').trim_end_matches("/announce");
    let addr = crate::torrent_udp_tracker::resolve_tracker(host).map_err(|e| AnnounceError {
        text: format!("udp tracker resolve failed: {e}"),
        tracker_reason: None,
    })?;
    let mut ih = [0u8; 20];
    hex::decode_to_slice(infohash_hex, &mut ih).map_err(|e| AnnounceError {
        text: format!("bad infohash hex: {e}"),
        tracker_reason: None,
    })?;
    let mut pid = [0u8; 20];
    hex::decode_to_slice(peer_id_hex, &mut pid).map_err(|e| AnnounceError {
        text: format!("bad peer id hex: {e}"),
        tracker_reason: None,
    })?;
    let event_code = match event {
        "started" => crate::torrent_udp_tracker::EVENT_STARTED,
        "stopped" => crate::torrent_udp_tracker::EVENT_STOPPED,
        "completed" => crate::torrent_udp_tracker::EVENT_COMPLETED,
        _ => crate::torrent_udp_tracker::EVENT_NONE,
    };
    // The announce socket follows the tracker's own family: an IPv4 socket cannot send a
    // datagram to an IPv6 address at all, so a `udp://[2001:db8::1]:6969` tracker announced
    // from `0.0.0.0:0` failed before the first byte. `[::]:0` sends to both families here.
    let bind = if addr.is_ipv6() {
        "[::]:0"
    } else {
        "0.0.0.0:0"
    };
    let sock = UdpSocket::bind(bind).map_err(|e| AnnounceError {
        text: format!("udp announce socket bind to {bind} failed: {e}"),
        tracker_reason: None,
    })?;
    let ladder = [timeout_ms / 2, timeout_ms];
    let reply = crate::torrent_udp_tracker::announce_udp(
        &sock,
        addr,
        &ih,
        &pid,
        downloaded,
        left.max(0) as u64,
        uploaded,
        event_code,
        rand::random(),
        -1,
        port,
        &ladder,
    )
    .map_err(|e| AnnounceError {
        text: format!("udp announce failed: {e}"),
        tracker_reason: None,
    })?;
    Ok(AnnounceOutcome {
        peers: reply.peers,
        interval: Some(reply.interval as i64),
        complete: Some(reply.seeders as i64),
        incomplete: Some(reply.leechers as i64),
    })
}

/// Locks a module mutex with poison recovery instead of `.unwrap()`.
///
/// Recovery semantics: a poisoned mutex means some thread panicked while holding
/// it. The guarded data itself is intact (whatever that thread wrote before the
/// panic stays), only the panicking thread unwound through the guard; cascading
/// that poison into every other caller — what `.unwrap()` does — would take the
/// whole manager down for one panicking section. So `lock_ok` takes
/// `poisoned.into_inner()` and keeps going. This module has no log facility of
/// its own (it publishes `AppEvent`s via `app_events`; it does not use `app_log`),
/// so the recovery is deliberately silent and documented here, once, at the
/// single choke point every lock in this file goes through.
fn lock_ok<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| {
        // honest recovery, not silence-about-a-crash: see the doc comment above
        poisoned.into_inner()
    })
}

/// Sleeps in small slices, returning false the moment `cancel` fires.
fn sleep_cancelable(total: Duration, cancel: &AtomicBool) -> bool {
    let deadline = Instant::now() + total;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return false;
        }
        let now = Instant::now();
        if now >= deadline {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100).min(deadline - now));
    }
}

/// True while this worker run is still the job's current one.
fn run_is_current(job: &Arc<Mutex<JobInner>>, gen: u64) -> bool {
    let g = lock_ok(job);
    g.generation == gen && !g.cancel.load(Ordering::SeqCst)
}

struct DiskCheck {
    verified: usize,
    first_bad: Option<usize>,
}

/// Verifies every piece of `data` against `meta.pieces` (SHA-1), stopping at the
/// first piece that does not match or cannot be fully read from the file.
/// R5-TR-A-F (challenge N1): a crafted torrent carrying MORE piece hashes than its
/// payload covers used to underflow `end - begin` here (`attempt to subtract with
/// overflow` in `check_pieces_on_disk:322`) — reachable from recheck/seed with NO
/// network, just a 100-byte file plus an extra 20-byte hash. The extra hashes are
/// refused with a named error now; honest errors instead of panics.
fn check_pieces_on_disk(meta: &TorrentMeta, data: &[u8]) -> Result<DiskCheck, String> {
    let piece_len = meta.piece_length as usize;
    let total = meta.total_size.max(0) as usize;
    let mut verified = 0usize;
    for (index, want) in meta.pieces.iter().enumerate() {
        let begin = index * piece_len;
        if begin >= total {
            return Err(format!(
                "torrent declares {} piece hashes but the payload covers only {total} bytes — piece {index} starts beyond the payload; refusing to verify a hash with no bytes",
                meta.pieces.len()
            ));
        }
        let end = ((index + 1) * piece_len).min(total);
        let expected = end - begin;
        if data.len() < begin + expected {
            return Ok(DiskCheck {
                verified,
                first_bad: Some(index),
            });
        }
        let mut hasher = Sha1::new();
        hasher.update(&data[begin..begin + expected]);
        if hasher.finalize().as_slice() == want.as_slice() {
            verified += 1;
        } else {
            return Ok(DiskCheck {
                verified,
                first_bad: Some(index),
            });
        }
    }
    Ok(DiskCheck {
        verified,
        first_bad: None,
    })
}

/// Multi-file disk verification (R5-TR-A-E): verifies every piece of the layout
/// under `root` against `meta.pieces`, reading each piece ACROSS the file
/// boundaries via `torrent_files::read_piece_from_files` — a piece that spans two
/// files is read from both and hashed as one contiguous span, exactly like
/// [`check_pieces_on_disk`] hashes one buffer. Same stop-at-first-bad semantics and
/// the same honest `verified` count. Read errors (a missing or overlong file) are
/// named errors, never guesses — parity with the single-file size guard.
fn check_pieces_on_disk_multi(
    meta: &TorrentMeta,
    root: &std::path::Path,
) -> Result<DiskCheck, String> {
    // honest size audit first: every file must exist and must not exceed the size
    // the layout reserves for it (the multi-file twin of the single-file
    // "file is N bytes but the torrent totals M" refusal)
    for (i, f) in meta.files.iter().enumerate() {
        let path = safe_join(root, &f.name)?;
        let m =
            std::fs::metadata(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        if m.len() > f.size.max(0) as u64 {
            return Err(format!(
                "file at {} is {} bytes but the torrent lays out {} bytes for file {i}",
                path.display(),
                m.len(),
                f.size
            ));
        }
    }
    let piece_len = meta.piece_length as usize;
    let mut verified = 0usize;
    for (index, want) in meta.pieces.iter().enumerate() {
        let data = read_piece_from_files(meta, root, index)?;
        let begin = index * piece_len;
        let end = ((index + 1) * piece_len).min(meta.total_size.max(0) as usize);
        if data.len() != end - begin {
            return Err(format!(
                "piece {index} read {} bytes from disk but the layout expects {}",
                data.len(),
                end - begin
            ));
        }
        let mut hasher = Sha1::new();
        hasher.update(&data);
        if hasher.finalize().as_slice() == want.as_slice() {
            verified += 1;
        } else {
            return Ok(DiskCheck {
                verified,
                first_bad: Some(index),
            });
        }
    }
    Ok(DiskCheck {
        verified,
        first_bad: None,
    })
}

/// The multi-file route discriminator (R5-TR-A-F, challenge C3): a torrent takes the
/// multi-file layout whenever its metadata came from a `files` list — INCLUDING a
/// one-entry list — or when it simply carries more than one file. A one-entry `files`
/// list used to be flattened through `sanitize` (`Season 1/file.mkv` →
/// `Season 1_file.mkv` OUTSIDE the torrent root); with the parser's `from_files_list`
/// flag (the only honest place that fact can come from) the BitTorrent-standard
/// layout `Root/<path…>` is kept, while the classic single-file `length` torrent
/// keeps its original verbatim route (owner prohibition 7).
fn is_multi_file_layout(meta: &TorrentMeta) -> bool {
    meta.files.len() > 1 || meta.from_files_list
}

/// Live torrent job manager. One worker thread per job drives the real
/// announce → (metadata) → download pipeline; `seed` starts a real listener.
pub struct TorrentManager {
    max_jobs: usize,
    events: Arc<Mutex<Option<Arc<AppEvents>>>>,
    jobs: Mutex<HashMap<String, Arc<Mutex<JobInner>>>>,
    /// The peer encryption policy (MSE/PE) every job run this manager starts opens its
    /// peer sessions under. `off` unless the user (or `AFRAIM72_TORRENT_ENCRYPTION`) says
    /// otherwise.
    crypto: Mutex<crate::torrent_wire::PeerCrypto>,
    /// The DHT serving node this manager owns: `Some` while it is running. A capability
    /// the product never starts is not done — the node is spawned on the first job run and
    /// by `start_dht_node`, and stopped by `stop_dht_node` or the manager's drop.
    dht_node: Arc<Mutex<Option<crate::torrent_dht::DhtServer>>>,
    /// Whether that node is allowed to start (`AFRAIM72_TORRENT_DHT_SERVE` sets the default).
    dht_serve: Arc<Mutex<bool>>,
    /// The connection limits every seeding listener this manager starts enforces.
    seed_limits: Arc<Mutex<SeedLimits>>,
    /// When seeding stops on its own. Shared with the seed threads so a change reaches a
    /// seed that is already running.
    seeding_rules: Arc<Mutex<SeedingRules>>,
    /// What ended each seed, keyed by infohash, and written to the data directory: the
    /// manager holds no jobs across a restart, so a reason kept only in memory would turn
    /// into "stopped, no reason" the moment the window closed.
    seed_outcomes: Arc<Mutex<HashMap<String, SeedOutcome>>>,
    /// Where those endings are written. `None` keeps them in memory only.
    seed_outcome_path: Arc<Mutex<Option<PathBuf>>>,
    /// Whether a finished download starts serving on its own (`AFRAIM72_AUTO_SEED`).
    auto_seed: Arc<AtomicBool>,
    /// Whether a seed this manager starts runs in BEP 16 super-seed mode: one piece on the
    /// table per peer at a time, nothing advertised, and a choke for a peer that asks for
    /// more. Off unless a person turns it on for the run.
    super_seed: Arc<AtomicBool>,
    /// The local-discovery socket this manager owns: `Some` while it is running (BEP 14).
    lsd: LsdServe,
    /// Whether the job path may start local discovery on its own. On by default, exactly as
    /// before this flag existed; a caller that has a reason to keep the local network out of
    /// a run turns it off with `set_local_discovery(false)`.
    lsd_auto: Arc<AtomicBool>,
    /// Whether the job path may ask the DHT for peers. On by default, exactly as before
    /// this flag existed; a caller proving where a transfer came from turns it off with
    /// `set_dht_lookup(false)`.
    dht_use: Arc<AtomicBool>,
}

/// One file of an existing torrent job, with the priority the engine holds for it right
/// now. `priority` is the stored value the download path obeys: -1 skip, 0 low, 1 normal,
/// 2 high.
#[derive(Debug, Clone, serde::Serialize)]
pub struct TorrentFileEntry {
    pub index: usize,
    pub name: String,
    pub size: i64,
    pub priority: i32,
}

impl TorrentManager {
    /// Creates a manager that accepts at most `max_jobs` registered jobs (a limit on
    /// total jobs, including completed/paused ones — remove a job to free a slot).
    pub fn new(max_jobs: usize) -> TorrentManager {
        // the data directory the rest of the app uses, so a restart finds the reason a
        // seed stopped instead of a blank "stopped"
        let outcome_path = crate::paths::data_dir().join("torrent-seed-outcomes.json");
        let loaded = load_seed_outcomes(&outcome_path);
        TorrentManager {
            max_jobs,
            events: Arc::new(Mutex::new(None)),
            jobs: Mutex::new(HashMap::new()),
            crypto: Mutex::new(crate::torrent_wire::PeerCrypto::from_env()),
            dht_node: Arc::new(Mutex::new(None)),
            dht_serve: Arc::new(Mutex::new(crate::torrent_dht::serving_enabled_from_env())),
            seed_limits: Arc::new(Mutex::new(SeedLimits::from_env())),
            auto_seed: Arc::new(AtomicBool::new(auto_seed_from_env())),
            super_seed: Arc::new(AtomicBool::new(false)),
            seeding_rules: Arc::new(Mutex::new(SeedingRules::from_env())),
            seed_outcomes: Arc::new(Mutex::new(loaded)),
            seed_outcome_path: Arc::new(Mutex::new(Some(outcome_path))),
            lsd: Arc::new(Mutex::new(None)),
            lsd_auto: Arc::new(AtomicBool::new(true)),
            dht_use: Arc::new(AtomicBool::new(true)),
        }
    }

    /// Starts local service discovery (BEP 14) if it is enabled and not already running.
    ///
    /// One socket per manager: it announces this manager's seeds and hears every other client
    /// on the network. Off only when the environment says so, which is also libtorrent's
    /// default for `enable_lsd`.
    pub fn start_lsd(&self) -> Result<(), String> {
        if !crate::torrent_lsd::enabled_from_env() {
            return Err(
                "local service discovery is switched off (AFRAIM72_TORRENT_LSD)".to_string(),
            );
        }
        let mut slot = lock_ok(&self.lsd);
        if slot.is_some() {
            return Ok(());
        }
        *slot = Some(crate::torrent_lsd::Lsd::start()?);
        Ok(())
    }

    /// Stops local discovery. The socket is closed when the last job holding it lets go.
    pub fn stop_lsd(&self) {
        if let Some(lsd) = lock_ok(&self.lsd).take() {
            lsd.stop();
        }
    }

    pub fn lsd_running(&self) -> bool {
        lock_ok(&self.lsd).is_some()
    }

    /// Turns the *automatic* local-discovery start on or off for this manager. The default is
    /// on, which is the product's behaviour and stays that way; an explicit `start_lsd()` call
    /// still works when it is off, because that is a request rather than the job path's bonus.
    ///
    /// This exists because a caller can have a reason to keep the local network out of a run:
    /// a proof that a transfer came from one source and nowhere else cannot hold while this
    /// process is announcing to, and listening for, peers on the machine. Today that caller is
    /// the web-seed proof; it is a real control on the manager, not a test-only switch.
    pub fn set_local_discovery(&self, on: bool) {
        self.lsd_auto.store(on, Ordering::SeqCst);
        if !on {
            self.stop_lsd();
        }
    }

    /// Whether the job path may start local discovery on its own.
    pub fn local_discovery_enabled(&self) -> bool {
        self.lsd_auto.load(Ordering::SeqCst)
    }

    /// Turns DHT peer lookups on or off for this manager. The default is on, which is the
    /// product's behaviour and stays that way; `set_dht_serving` is a different switch (it
    /// controls whether this node answers other clients) and neither implies the other.
    ///
    /// This exists for the same reason as the local-discovery switch: a proof that a
    /// transfer came from one source and nowhere else cannot hold while the job path is
    /// also asking the DHT. With it off the job asks the tracker, then local discovery,
    /// then its web seeds.
    pub fn set_dht_lookup(&self, on: bool) {
        self.dht_use.store(on, Ordering::SeqCst);
    }

    /// Whether the job path may ask the DHT for peers.
    pub fn dht_lookup_enabled(&self) -> bool {
        self.dht_use.load(Ordering::SeqCst)
    }

    /// The peers heard on the local network for one infohash. Empty when local discovery is
    /// off or nobody has announced that torrent.
    pub fn lsd_peers(&self, infohash: &str) -> Vec<SocketAddr> {
        match lock_ok(&self.lsd).as_ref() {
            Some(lsd) => lsd.peers(infohash),
            None => Vec::new(),
        }
    }

    /// Starts local discovery on the job path, where it is a bonus source and never a
    /// requirement: a machine whose port 6771 is held by something that will not share it
    /// still downloads from trackers and the DHT.
    fn ensure_lsd(&self) {
        if !self.lsd_auto.load(Ordering::SeqCst) {
            return; // this manager was asked to keep the local network out of its runs
        }
        if self.lsd_running() || !crate::torrent_lsd::enabled_from_env() {
            return;
        }
        if let Err(error) = self.start_lsd() {
            eprintln!("[lsd] local service discovery unavailable: {error}");
        }
    }

    /// Sets the connection limits for seeding listeners this manager starts from now on.
    /// A listener already running keeps the limits it started with.
    pub fn set_seed_limits(&self, limits: SeedLimits) {
        *lock_ok(&self.seed_limits) = limits;
    }

    pub fn seed_limits(&self) -> SeedLimits {
        *lock_ok(&self.seed_limits)
    }

    /// Sets when seeding stops on its own: a ratio limit, a time limit, or both.
    pub fn set_seeding_rules(&self, rules: SeedingRules) {
        *lock_ok(&self.seeding_rules) = rules;
    }

    /// The limits a running seed is obeying right now.
    pub fn seeding_rules(&self) -> SeedingRules {
        *lock_ok(&self.seeding_rules)
    }

    /// Gives one job its own seeding rule. It replaces the app-wide default for that item
    /// only, and the seed loop reads it every pass, so a seed that is already running stops
    /// on the new rule instead of at the next restart.
    pub fn set_seed_rules(&self, id: &str, rules: SeedingRules) -> Result<(), String> {
        let job = lock_ok(&self.jobs)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("no torrent job {id}"))?;
        let g = lock_ok(&job);
        *lock_ok(&g.seed_rules) = rules;
        Ok(())
    }

    /// The rule one job seeds under right now.
    pub fn seed_rules(&self, id: &str) -> Result<SeedingRules, String> {
        let job = lock_ok(&self.jobs)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("no torrent job {id}"))?;
        let g = lock_ok(&job);
        let rules = *lock_ok(&g.seed_rules);
        Ok(rules)
    }

    /// Stops a seed that is running and leaves the data where it is. The job becomes
    /// `Seeded` - the data is complete and nothing is serving it - and it says a person
    /// did it, with no invented limit reason beside it. A job that is not seeding is
    /// refused with the state it is actually in.
    pub fn stop_seeding(&self, id: &str) -> Result<TorrentJobState, String> {
        let job = lock_ok(&self.jobs)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("no torrent job {id}"))?;
        let (infohash, uploaded, seconds, evs, job_id) = {
            let mut g = lock_ok(&job);
            if g.state != ST_SEEDING {
                return Err(format!(
                    "torrent job {id} is {}, not seeding; there is no seed to stop",
                    g.state
                ));
            }
            g.seed_cancel.store(true, Ordering::SeqCst);
            g.seed_elapsed_secs = g
                .seed_started
                .take()
                .map(|s| s.elapsed().as_secs() as i64)
                .unwrap_or(g.seed_elapsed_secs);
            g.listen_port = None;
            g.state = ST_SEEDED.to_string();
            g.seed_stopped_by = Some(SEED_STOPPED_BY_PERSON.to_string());
            g.seed_stop_reason = None;
            g.last_activity = Some(now_rfc3339());
            (
                g.infohash.clone(),
                g.uploaded_bytes.load(Ordering::SeqCst),
                g.seed_elapsed_secs as u64,
                g.events.clone(),
                g.id.clone(),
            )
        };
        self.record_seed_outcome(
            &infohash,
            SeedOutcome {
                stopped_by: SEED_STOPPED_BY_PERSON.to_string(),
                reason: None,
                uploaded_bytes: uploaded,
                seed_seconds: seconds,
                stopped_at: now_rfc3339(),
            },
        );
        if let Some(e) = evs {
            e.publish(AppEvent::ItemStateChanged {
                id: job_id,
                state: ST_SEEDED.to_string(),
            });
        }
        self.details(id)
            .ok_or_else(|| format!("torrent job {id} vanished while it was being stopped"))
    }

    /// Points the seed-ending store at another file, or turns the file off with `None`
    /// (the endings then live only as long as this manager). Pointing at a file reads it:
    /// a store that silently ignored what is already on disk would report "no ending" for
    /// a seed that plainly ended, which is the same lie as a blank reason. A test uses its
    /// own file, so one run cannot read another's endings.
    pub fn set_seed_outcome_path(&self, path: Option<PathBuf>) {
        if let Some(p) = path.as_ref() {
            // the file at the new path IS the history from here on: merging it under what
            // this manager already holds would let an older in-memory ending answer for a
            // seed that the file says ended differently
            let on_disk = load_seed_outcomes(p);
            *lock_ok(&self.seed_outcomes) = on_disk;
        }
        *lock_ok(&self.seed_outcome_path) = path;
    }

    /// What ended the seed for this infohash: from this run, or from the file a previous
    /// run wrote. `None` means no seed has ended for it, which is a fact, not "unknown".
    pub fn seed_outcome(&self, infohash: &str) -> Option<SeedOutcome> {
        lock_ok(&self.seed_outcomes).get(infohash).cloned()
    }

    fn record_seed_outcome(&self, infohash: &str, outcome: SeedOutcome) {
        record_outcome(
            &self.seed_outcomes,
            &self.seed_outcome_path,
            infohash,
            outcome,
        );
    }

    /// Whether a finished download starts seeding without being asked. Off unless
    /// `AFRAIM72_AUTO_SEED` says otherwise: "Completed" is what the app and the tests read
    /// as "the download is done", and a job that quietly turns into a seed changes that.
    pub fn set_auto_seed(&self, on: bool) {
        self.auto_seed.store(on, Ordering::SeqCst);
    }

    pub fn auto_seed(&self) -> bool {
        self.auto_seed.load(Ordering::SeqCst)
    }

    /// Turns BEP 16 super-seeding on for the seeds this manager starts from now on. Off by
    /// default: it is a swarm-wide trade (slower for one peer, fairer for the swarm), and a
    /// mode that changes how pieces are handed out must be asked for, not assumed. A seed
    /// already running keeps the mode it started with.
    pub fn set_super_seed(&self, on: bool) {
        self.super_seed.store(on, Ordering::SeqCst);
    }

    pub fn super_seed(&self) -> bool {
        self.super_seed.load(Ordering::SeqCst)
    }

    /// Turns the DHT serving node on or off. Off refuses to start one; an already running
    /// node is left alone until `stop_dht_node` is called.
    pub fn set_dht_serving(&self, on: bool) {
        *lock_ok(&self.dht_serve) = on;
    }

    pub fn dht_serving(&self) -> bool {
        *lock_ok(&self.dht_serve)
    }

    /// Starts the DHT serving node if it is allowed and not already running, and returns its
    /// UDP endpoint. Idempotent: a second call returns the same endpoint.
    pub fn start_dht_node(&self) -> Result<std::net::SocketAddr, String> {
        start_serving_node(&self.dht_node, &self.dht_serve)
    }

    /// Starts the node only when serving is enabled; used on the job path, where a disabled
    /// or failing node must never fail the job.
    pub fn ensure_dht_node(&self) {
        if self.dht_serving() && !self.dht_node_running() {
            let _ = self.start_dht_node();
        }
    }

    pub fn dht_node_running(&self) -> bool {
        lock_ok(&self.dht_node)
            .as_ref()
            .map(crate::torrent_dht::DhtServer::is_running)
            .unwrap_or(false)
    }

    pub fn dht_node_addr(&self) -> Option<std::net::SocketAddr> {
        lock_ok(&self.dht_node).as_ref().map(|n| n.addr())
    }

    /// How many queries the serving node has answered since it started (a measured count).
    pub fn dht_served_queries(&self) -> u64 {
        lock_ok(&self.dht_node)
            .as_ref()
            .map(crate::torrent_dht::DhtServer::served_queries)
            .unwrap_or(0)
    }

    pub fn stop_dht_node(&self) {
        if let Some(mut node) = lock_ok(&self.dht_node).take() {
            node.stop();
        }
    }

    /// Sets the peer encryption policy for every job run started from now on: `off` speaks
    /// plaintext only, `prefer` tries MSE and falls back, `require` refuses a peer that will
    /// not encrypt. A run already in flight keeps the policy it started with.
    pub fn set_crypto_policy(&self, policy: crate::torrent_wire::PeerCrypto) {
        *lock_ok(&self.crypto) = policy;
    }

    /// The policy new runs start with.
    pub fn crypto_policy(&self) -> crate::torrent_wire::PeerCrypto {
        *lock_ok(&self.crypto)
    }

    /// Parses a `.torrent` document and registers it as a job.
    pub fn add_from_bytes(&self, bytes: &[u8], folder: &str) -> Result<String, String> {
        let meta = crate::torrent_meta::from_bytes(bytes)?;
        self.add_from_meta(meta, folder)
    }

    /// Parses a magnet URI (infohash from `xt`, trackers verbatim from `tr=`) and
    /// registers a metadata-fetching job.
    pub fn add_from_magnet(&self, uri: &str, folder: &str) -> Result<String, String> {
        let m = crate::torrent_meta::from_magnet(uri)?;
        let id = uuid::Uuid::new_v4().to_string();
        let name = m
            .display_name
            .clone()
            .unwrap_or_else(|| format!("magnet:{}", m.infohash));
        // BEP 9 `tr=` carries no tier information, so every magnet tracker is its own
        // tier: we cannot claim a grouping the link never declared.
        let trackers = m
            .trackers
            .iter()
            .enumerate()
            .map(|(i, u)| TrackerState {
                url: u.clone(),
                tier: i as i32,
                status: "pending".to_string(),
                message: None,
                last_announce: None,
                next_announce: None,
                seeds: None,
                peers_count: None,
            })
            .collect();
        let inner = JobInner {
            id: id.clone(),
            source_kind: "magnet".to_string(),
            seed_rules: Arc::new(Mutex::new(self.seeding_rules())),
            name,
            infohash: m.infohash,
            peer_id_hex: hex::encode(torrent_wire::local_peer_id()),
            folder: PathBuf::from(folder),
            meta: None,
            magnet_trackers: m.trackers.clone(),
            file_priorities: Vec::new(), // no metadata yet: filled all-Normal when it arrives
            pex_peers: Arc::new(Mutex::new(Vec::new())),
            state: ST_FETCHING.to_string(),
            error: None,
            pieces_done: 0,
            downloaded_bytes: 0,
            uploaded_bytes: Arc::new(AtomicU64::new(0)),
            file_path: None,
            trackers,
            peers_known: 0,
            last_activity: None,
            announce_interval: None,
            cancel: Arc::new(AtomicBool::new(false)),
            seed_cancel: Arc::new(AtomicBool::new(false)),
            generation: 0,
            listen_port: None,
            seed_refused: 0,
            seed_last_refusal: None,
            seed_started: None,
            seed_stop_reason: None,
            seed_stopped_by: None,
            seed_elapsed_secs: 0,
            seed_listener: None,
            super_seed: false,
            super_seed_offers: 0,
            super_seed_refusals: 0,
            super_seed_ledger: None,
            events: lock_ok(&self.events).clone(),
        };
        let display = inner.name.clone();
        self.register_job(inner, display)
    }

    /// Registers an already-parsed torrent (used by the engine and by tests).
    pub fn add_from_meta(&self, meta: TorrentMeta, folder: &str) -> Result<String, String> {
        if meta.pieces.is_empty() {
            return Err("torrent meta has no pieces; nothing to download".into());
        }
        if meta.infohash.len() != 40 {
            return Err("torrent meta has no usable 40-hex infohash".into());
        }
        let id = uuid::Uuid::new_v4().to_string();
        let trackers = meta
            .trackers_by_tier()
            .into_iter()
            .map(|(u, tier)| TrackerState {
                url: u,
                tier,
                status: "pending".to_string(),
                message: None,
                last_announce: None,
                next_announce: None,
                seeds: None,
                peers_count: None,
            })
            .collect();
        let inner = JobInner {
            id: id.clone(),
            source_kind: "torrent".to_string(),
            seed_rules: Arc::new(Mutex::new(self.seeding_rules())),
            name: meta.name.clone(),
            infohash: meta.infohash.clone(),
            peer_id_hex: hex::encode(torrent_wire::local_peer_id()),
            folder: PathBuf::from(folder),
            meta: Some(meta.clone()),
            magnet_trackers: meta.trackers.clone(),
            file_priorities: vec![2; meta.files.len()], // default: every file Normal
            pex_peers: Arc::new(Mutex::new(Vec::new())),
            state: ST_DOWNLOADING.to_string(),
            error: None,
            pieces_done: 0,
            downloaded_bytes: 0,
            uploaded_bytes: Arc::new(AtomicU64::new(0)),
            file_path: None,
            trackers,
            peers_known: 0,
            last_activity: None,
            announce_interval: None,
            cancel: Arc::new(AtomicBool::new(false)),
            seed_cancel: Arc::new(AtomicBool::new(false)),
            generation: 0,
            listen_port: None,
            seed_refused: 0,
            seed_last_refusal: None,
            seed_started: None,
            seed_stop_reason: None,
            seed_stopped_by: None,
            seed_elapsed_secs: 0,
            seed_listener: None,
            super_seed: false,
            super_seed_offers: 0,
            super_seed_refusals: 0,
            super_seed_ledger: None,
            events: lock_ok(&self.events).clone(),
        };
        let display = meta.name.clone();
        self.register_job(inner, display)
    }

    fn register_job(&self, inner: JobInner, display_name: String) -> Result<String, String> {
        let mut jobs = lock_ok(&self.jobs);
        if jobs.len() >= self.max_jobs {
            return Err(format!(
                "torrent job limit reached ({}) — remove a job first",
                self.max_jobs
            ));
        }
        let id = inner.id.clone();
        let job = Arc::new(Mutex::new(inner));
        jobs.insert(id.clone(), job.clone());
        drop(jobs);
        self.spawn_run(&job);
        let id_out = id.clone();
        self.publish(AppEvent::ItemAdded {
            id,
            name: display_name,
        });
        Ok(id_out)
    }

    /// Full live state of one job, or `None` for an unknown id.
    pub fn details(&self, id: &str) -> Option<TorrentJobState> {
        let job = lock_ok(&self.jobs).get(id).cloned()?;
        Some(snapshot(&job))
    }

    /// The file list of a job that already exists, with each file's current priority —
    /// read from the job's own stored state, never recomputed from the metadata's default.
    ///
    /// `None` means no such job. A job whose metadata has not arrived yet answers
    /// `Some(vec![])`: it genuinely has no files to show, and an empty list says that
    /// instead of pretending the job does not exist.
    pub fn files(&self, id: &str) -> Option<Vec<TorrentFileEntry>> {
        let job = lock_ok(&self.jobs).get(id).cloned()?;
        let g = lock_ok(&job);
        let Some(meta) = g.meta.as_ref() else {
            return Some(Vec::new());
        };
        let n = meta.files.len();
        // the same fallback `set_files_priority` uses: a job that has never had a
        // priority written carries all-Normal, not "no priority"
        let priorities: Vec<i32> = if g.file_priorities.len() == n {
            g.file_priorities.clone()
        } else {
            vec![2; n]
        };
        Some(
            meta.files
                .iter()
                .enumerate()
                .map(|(index, file)| TorrentFileEntry {
                    index,
                    name: file.name.clone(),
                    size: file.size,
                    priority: priorities.get(index).copied().unwrap_or(2),
                })
                .collect(),
        )
    }

    /// Live state of every job (registration order is not guaranteed).
    pub fn list(&self) -> Vec<TorrentJobState> {
        lock_ok(&self.jobs).values().map(snapshot).collect()
    }

    /// Sets the cancel flag and flips the job to `Paused` synchronously. The worker
    /// run exits at its next cancel check without writing further state.
    pub fn pause(&self, id: &str) -> Result<(), String> {
        let job = lock_ok(&self.jobs)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("no torrent job {id}"))?;
        let mut g = lock_ok(&job);
        match g.state.as_str() {
            ST_PAUSED => Ok(()),
            ST_COMPLETED | ST_FAILED | ST_SEEDED => Err(format!(
                "torrent job {id} is {} and cannot be paused",
                g.state
            )),
            _ => {
                g.generation += 1;
                g.cancel.store(true, Ordering::SeqCst);
                g.seed_cancel.store(true, Ordering::SeqCst);
                g.seed_elapsed_secs = g
                    .seed_started
                    .take()
                    .map(|s| s.elapsed().as_secs() as i64)
                    .unwrap_or(g.seed_elapsed_secs);
                g.listen_port = None;
                g.state = ST_PAUSED.to_string();
                g.last_activity = Some(now_rfc3339());
                let evs = g.events.clone();
                let job_id = g.id.clone();
                drop(g);
                if let Some(e) = evs {
                    e.publish(AppEvent::ItemStateChanged {
                        id: job_id,
                        state: ST_PAUSED.to_string(),
                    });
                }
                Ok(())
            }
        }
    }

    /// Restarts the pipeline for a paused job. The engine downloads the full file
    /// sequentially (no piece-level resume yet), so counters reset to zero honestly.
    pub fn resume(&self, id: &str) -> Result<(), String> {
        let job = lock_ok(&self.jobs)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("no torrent job {id}"))?;
        {
            let mut g = lock_ok(&job);
            if g.state != ST_PAUSED {
                return Err(format!("torrent job {id} is {}, not paused", g.state));
            }
            g.pieces_done = 0;
            g.downloaded_bytes = 0;
            g.peers_known = 0;
            g.error = None;
            g.file_path = None;
            g.listen_port = None;
            g.state = if g.meta.is_some() {
                ST_DOWNLOADING.to_string()
            } else {
                ST_FETCHING.to_string()
            };
        }
        self.spawn_run(&job);
        let evs = { lock_ok(&job).events.clone() };
        if let Some(e) = evs {
            let state = { lock_ok(&job).state.clone() };
            e.publish(AppEvent::ItemStateChanged {
                id: id.to_string(),
                state,
            });
        }
        Ok(())
    }

    /// Re-reads the file(s) on disk, verifies every piece SHA-1 against `meta.pieces`
    /// byte-for-byte, re-announces to every tracker (event `started`), and returns
    /// the refreshed state. Explicit errors name what is missing (the job or its file).
    /// Multi-file jobs (R5-TR-A-E) recheck through the piece↔file mapping — a piece
    /// that spans two files is read across BOTH and hashed as one contiguous span;
    /// single-file jobs keep their original path untouched.
    pub fn recheck(&self, id: &str) -> Result<TorrentJobState, String> {
        let job = lock_ok(&self.jobs)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("no torrent job {id}"))?;
        let (meta, check, path, gen, port, was_seeding, seed_running) = {
            let g = lock_ok(&job);
            if g.state == ST_DOWNLOADING || g.state == ST_FETCHING {
                return Err(format!(
                    "torrent job {id} is still transferring; pause it before a recheck"
                ));
            }
            let meta = g.meta.clone().ok_or_else(|| {
                format!(
                    "torrent job {id} has no metadata yet (magnet still fetching the info dict); recheck needs meta.pieces to verify against"
                )
            })?;
            let (path, check) = if is_multi_file_layout(&meta) {
                // R5-TR-A-E multi-file recheck: verify from the layout on disk.
                // R5-TR-A-F (challenges C3/C4/N2): the root candidate is built with the
                // SAME refusal-based policy as the download flush (safe_join, never a
                // sanitize rewrite) and PURELY — recheck recreates no deleted folders.
                let root = match g.file_path.clone().filter(|p| p.exists()) {
                    Some(p) => p,
                    None => {
                        let candidate = safe_join(&g.folder, &meta.name)?;
                        if candidate.exists() {
                            candidate
                        } else {
                            return Err(format!(
                                "torrent job {id}: no file on disk at {} to recheck",
                                candidate.display()
                            ));
                        }
                    }
                };
                let check = check_pieces_on_disk_multi(&meta, &root)?;
                (root, check)
            } else {
                let path = match g.file_path.clone().filter(|p| p.exists()) {
                    Some(p) => p,
                    None => {
                        let candidate = g.folder.join(
                            crate::download_names::sanitize(&meta.files[0].name)
                                .unwrap_or_else(|| "download.bin".into()),
                        );
                        if candidate.exists() {
                            candidate
                        } else {
                            return Err(format!(
                                "torrent job {id}: no file on disk at {} to recheck",
                                candidate.display()
                            ));
                        }
                    }
                };
                let data = std::fs::read(&path).map_err(|e| {
                    format!("torrent job {id}: cannot read {}: {e}", path.display())
                })?;
                if data.len() as i64 > meta.total_size {
                    return Err(format!(
                        "torrent job {id}: file at {} is {} bytes but the torrent totals {} bytes",
                        path.display(),
                        data.len(),
                        meta.total_size
                    ));
                }
                // R5-TR-A-F (challenge N1): extra piece hashes beyond the payload are a
                // named refusal now (the old in-place `end - begin` subtract panicked).
                (path, check_pieces_on_disk(&meta, &data)?)
            };
            let port = g.listen_port.unwrap_or(0);
            (
                meta,
                check,
                path,
                g.generation,
                port,
                g.state == ST_SEEDING,
                !g.seed_cancel.load(Ordering::SeqCst),
            )
        };
        let piece_len = meta.piece_length as i64;
        let verified_bytes = (check.verified as i64 * piece_len).min(meta.total_size);
        // fresh announce so the trackers reflect the recheck (left = real remaining)
        announce_round(
            &job,
            "started",
            meta.total_size - verified_bytes,
            port,
            5000,
            gen,
        );
        let mut g = lock_ok(&job);
        if g.generation != gen {
            return Err(format!(
                "torrent job {id} changed during the recheck; run it again"
            ));
        }
        g.pieces_done = check.verified;
        g.downloaded_bytes = verified_bytes;
        g.file_path = Some(path.clone());
        g.last_activity = Some(now_rfc3339());
        match check.first_bad {
            None => {
                g.state = if was_seeding && seed_running {
                    ST_SEEDING.to_string()
                } else {
                    ST_COMPLETED.to_string()
                };
                g.error = None;
            }
            Some(k) => {
                let a = k as i64 * piece_len;
                let b = ((k + 1) as i64 * piece_len).min(meta.total_size);
                g.state = ST_FAILED.to_string();
                g.error = Some(format!("piece {k} failed SHA-1 recheck (bytes {a}..{b})"));
            }
        }
        let (state, error, evs, job_id) = (
            g.state.clone(),
            g.error.clone(),
            g.events.clone(),
            g.id.clone(),
        );
        drop(g);
        if let Some(e) = evs {
            e.publish(AppEvent::ItemStateChanged {
                id: job_id.clone(),
                state: state.clone(),
            });
            match error {
                Some(err) => e.publish(AppEvent::ItemFailed {
                    id: job_id,
                    error: err,
                }),
                None => e.publish(AppEvent::ItemFinished {
                    id: job_id,
                    path: path.to_string_lossy().into_owned(),
                }),
            }
        }
        Ok(snapshot(&job))
    }

    /// Removes the job and stops its worker run and seed listener.
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let job = lock_ok(&self.jobs)
            .remove(id)
            .ok_or_else(|| format!("no torrent job {id}"))?;
        {
            let mut g = lock_ok(&job);
            g.generation += 1;
            g.cancel.store(true, Ordering::SeqCst);
            g.seed_cancel.store(true, Ordering::SeqCst);
        }
        self.publish(AppEvent::ItemRemoved { id: id.to_string() });
        Ok(())
    }

    /// Wires the event bus; every state transition and progress step is published
    /// honestly (`ItemAdded`/`ItemStateChanged`/`ItemProgress`/`ItemFinished`/`ItemFailed`/`ItemRemoved`).
    /// Takes `&self` (interior mutability) so callers can share `Arc<TorrentManager>`
    /// across threads and still wire events after construction — the RPC bridge does.
    pub fn set_events(&self, events: Arc<AppEvents>) {
        *lock_ok(&self.events) = Some(events.clone());
        for job in lock_ok(&self.jobs).values() {
            lock_ok(job).events = Some(events.clone());
        }
    }

    /// File selection for multi-file torrents (R5-TR-A-E, owner directive 2). Applies
    /// `(file_index, priority)` pairs on top of the all-Normal default and stores them
    /// on the job: a file with priority [`SKIP`] (-1) is never downloaded and never
    /// created on disk; every other value is clamped into 0..=2 via
    /// `torrent_meta::clamp_priority`. The download path re-reads the stored priorities
    /// at the start of each download round. A priority change never deletes a file
    /// already on disk — only `remove` does.
    ///
    /// The job is located by id or by infohash (whichever matches first). Literal
    /// errors: unknown job → `no torrent job {arg}`; magnet without metadata → named
    /// `no metadata yet` refusal; an out-of-range file index → `file index N out of
    /// range (torrent has M files)`. All pairs are validated before any is applied.
    pub fn set_files_priority(
        &self,
        infohash: &str,
        priorities: Vec<(usize, i32)>,
    ) -> Result<(), String> {
        let job = {
            let jobs = lock_ok(&self.jobs);
            match jobs.get(infohash).cloned() {
                Some(j) => j,
                None => {
                    let needle = infohash.to_ascii_lowercase();
                    jobs.values()
                        .find(|j| lock_ok(j).infohash.to_ascii_lowercase() == needle)
                        .cloned()
                        .ok_or_else(|| format!("no torrent job {infohash}"))?
                }
            }
        };
        let mut g = lock_ok(&job);
        let n = g.meta.as_ref().map(|m| m.files.len()).ok_or_else(|| {
            format!("torrent job {} has no metadata yet (magnet still fetching the info dict); file priorities need meta.files", g.id)
        })?;
        // validate every pair BEFORE applying any of them
        for (index, _) in &priorities {
            if *index >= n {
                return Err(format!(
                    "file index {index} out of range (torrent has {n} files)"
                ));
            }
        }
        let mut new_priorities = if g.file_priorities.len() == n {
            g.file_priorities.clone()
        } else {
            vec![2; n]
        };
        for (index, priority) in priorities {
            new_priorities[index] = crate::torrent_meta::clamp_priority(priority);
        }
        g.file_priorities = new_priorities;
        g.last_activity = Some(now_rfc3339());
        let (id, state, evs) = (g.id.clone(), g.state.clone(), g.events.clone());
        drop(g);
        if let Some(e) = evs {
            e.publish(AppEvent::ItemStateChanged { id, state });
        }
        Ok(())
    }

    /// The stored per-file priorities of a job (located by id or infohash), clamped
    /// and honest — this is exactly what the download path will obey. Errors are the
    /// same literal refusals as [`TorrentManager::set_files_priority`].
    pub fn files_priority(&self, infohash: &str) -> Result<Vec<i32>, String> {
        let job = {
            let jobs = lock_ok(&self.jobs);
            match jobs.get(infohash).cloned() {
                Some(j) => j,
                None => {
                    let needle = infohash.to_ascii_lowercase();
                    jobs.values()
                        .find(|j| lock_ok(j).infohash.to_ascii_lowercase() == needle)
                        .cloned()
                        .ok_or_else(|| format!("no torrent job {infohash}"))?
                }
            }
        };
        let g = lock_ok(&job);
        if let Some(meta) = g.meta.as_ref() {
            if g.file_priorities.len() != meta.files.len() {
                return Ok(vec![2; meta.files.len()]);
            }
        }
        Ok(g.file_priorities.clone())
    }

    /// Explicit seeding — never automatic. Verifies every piece of the on-disk data
    /// first (refusing to serve bytes that do not match the torrent hashes), binds a
    /// real BitTorrent listener on `0.0.0.0:0`, announces as a seed (left = 0, real
    /// port, real uploaded bytes), and serves verified pieces until pause/remove.
    /// Returns the bound listen port. Multi-file jobs (R5-TR-A-E) verify and serve
    /// through the piece↔file mapping — pieces spanning two files are read across
    /// BOTH files; single-file jobs keep their original path untouched.
    pub fn seed(&self, id: &str) -> Result<u16, String> {
        self.ensure_lsd();
        let job = lock_ok(&self.jobs)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("no torrent job {id}"))?;
        {
            let g = lock_ok(&job);
            if g.state == ST_SEEDING
                && g.listen_port.is_some()
                && !g.seed_cancel.load(Ordering::SeqCst)
            {
                return Ok(g.listen_port.unwrap_or(0));
            }
        }
        let (meta, gen) = {
            let mut g = lock_ok(&job);
            let meta = g.meta.clone().ok_or_else(|| {
                format!("torrent job {id} has no metadata yet; seeding needs the info dict to verify and serve pieces")
            })?;
            // seeding takes the job over: stop any active transfer run
            g.cancel.store(true, Ordering::SeqCst);
            g.generation += 1;
            (meta, g.generation)
        };
        let source = seed_source_for(&job, id, &meta)?;
        let crypto = self.crypto_policy();
        let limits = self.seed_limits();
        let super_seed = self.super_seed();
        let job_rules = {
            let g = lock_ok(&job);
            Arc::clone(&g.seed_rules)
        };
        start_seed_run(
            &job,
            id,
            meta,
            source,
            gen,
            crypto,
            super_seed,
            &Arc::clone(&self.lsd),
            limits,
            &job_rules,
            &self.seed_outcomes,
            &self.seed_outcome_path,
        )
    }

    // ───────────────────────── internals ─────────────────────────

    fn publish(&self, ev: AppEvent) {
        let events = lock_ok(&self.events).clone();
        if let Some(e) = events {
            e.publish(ev);
        }
    }

    /// Starts (or restarts) the worker run for a job: fresh cancel flag, bumped
    /// generation so any stale run exits without writing state.
    fn spawn_run(&self, job: &Arc<Mutex<JobInner>>) {
        let cancel = Arc::new(AtomicBool::new(false));
        let (gen, id) = {
            let mut g = lock_ok(job);
            g.cancel = cancel.clone();
            g.generation += 1;
            (g.generation, g.id.clone())
        };
        let run_job = job.clone();
        let crypto = self.crypto_policy();
        self.ensure_lsd();
        let dht: DhtServe = (Arc::clone(&self.dht_node), Arc::clone(&self.dht_serve));
        let dht_use = Arc::clone(&self.dht_use);
        let lsd = Arc::clone(&self.lsd);
        let seed_ctx = SeedCtx {
            crypto,
            lsd: Arc::clone(&self.lsd),
            limits: Arc::clone(&self.seed_limits),
            rules: lock_ok(job).seed_rules.clone(),
            outcomes: Arc::clone(&self.seed_outcomes),
            outcome_path: Arc::clone(&self.seed_outcome_path),
            auto: self.auto_seed.load(Ordering::SeqCst),
            super_seed: self.super_seed.load(Ordering::SeqCst),
        };
        let spawned = std::thread::Builder::new()
            .name(format!("torrent-job-{id}"))
            .spawn(move || {
                job_thread(
                    run_job,
                    cancel,
                    gen,
                    crypto,
                    PeerSources { dht, lsd, dht_use },
                    seed_ctx,
                )
            });
        if let Err(e) = spawned {
            let mut g = lock_ok(job);
            g.state = ST_FAILED.to_string();
            g.error = Some(format!("cannot start the job thread: {e}"));
        }
    }
}

fn snapshot(job: &Arc<Mutex<JobInner>>) -> TorrentJobState {
    let g = lock_ok(job);
    let meta = g.meta.clone();
    let seed_rules = *lock_ok(&g.seed_rules);
    TorrentJobState {
        id: g.id.clone(),
        source_kind: g.source_kind.clone(),
        name: g.name.clone(),
        infohash: g.infohash.clone(),
        total_size: meta.as_ref().map(|m| m.total_size).unwrap_or(0),
        pieces_total: meta.as_ref().map(|m| m.pieces.len()).unwrap_or(0),
        pieces_done: g.pieces_done,
        state: g.state.clone(),
        error: g.error.clone(),
        folder: g.folder.to_string_lossy().into_owned(),
        file_path: g
            .file_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned()),
        downloaded_bytes: g.downloaded_bytes,
        trackers: g.trackers.clone(),
        peers_known: g.peers_known,
        last_activity: g.last_activity.clone(),
        seed_refused: g.seed_refused,
        seed_last_refusal: g.seed_last_refusal.clone(),
        // a stopped seed reports the run it had, not a clock that keeps counting
        seed_seconds: g
            .seed_started
            .map(|s| s.elapsed().as_secs() as i64)
            .unwrap_or(g.seed_elapsed_secs),
        seed_ratio: {
            let up = g.uploaded_bytes.load(Ordering::SeqCst) as f64;
            let total = meta.as_ref().map(|m| m.total_size).unwrap_or(0) as f64;
            if total > 0.0 {
                up / total
            } else {
                0.0
            }
        },
        seed_stop_reason: g.seed_stop_reason.clone(),
        seed_stopped_by: g.seed_stopped_by.clone(),
        seed_listener: g.seed_listener.clone(),
        seed_ratio_limit: seed_rules.ratio,
        seed_time_limit_secs: seed_rules.time_limit_secs,
    }
}

/// One announce round across every tracker in tier order. The HTTP requests run
/// outside the job lock; only the result write takes it. Tracker updates apply from
/// any run (they are real measurements); job-level counters only from the current run.
fn announce_round(
    job: &Arc<Mutex<JobInner>>,
    event: &str,
    left: i64,
    port: u16,
    timeout_ms: u64,
    gen: u64,
) -> Vec<SocketAddr> {
    let (infohash, peer_id_hex, tiered, uploaded, downloaded) = {
        let g = lock_ok(job);
        let mut tiered: Vec<(i32, String)> =
            g.trackers.iter().map(|t| (t.tier, t.url.clone())).collect();
        // stable sort: within one tier the document's order is kept
        tiered.sort_by_key(|(tier, _)| *tier);
        (
            g.infohash.clone(),
            g.peer_id_hex.clone(),
            tiered,
            g.uploaded_bytes.load(Ordering::SeqCst),
            g.downloaded_bytes.max(0) as u64,
        )
    };
    let mut updated = { lock_ok(job).trackers.clone() };
    let mut peers: Vec<SocketAddr> = Vec::new();
    let mut any_ok = false;
    let mut last_err: Option<String> = None;
    let mut interval_seen: Option<i64> = None;
    // BEP 12: an ordinary round walks the tiers in order and stops at the first tier that
    // answers; the lower tiers are left alone, not contacted "just in case". A lifecycle
    // event (started/stopped/completed) also has to reach every tracker that has answered
    // before, so a tracker that is already in use keeps hearing from us.
    let lifecycle = matches!(event, "started" | "stopped" | "completed");
    let known_good: Vec<String> = updated
        .iter()
        .filter(|t| t.status == "announced" || t.status == "no peers")
        .map(|t| t.url.clone())
        .collect();
    let mut answered = false;
    for (tier, url) in tiered.iter() {
        if answered && !(lifecycle && known_good.contains(url)) {
            if let Some(slot) = updated.iter_mut().find(|t| &t.url == url) {
                slot.status = "skipped: a higher tier answered".to_string();
            }
            continue;
        }
        match announce_full(
            url,
            &infohash,
            &peer_id_hex,
            port,
            uploaded,
            downloaded,
            left,
            event,
            timeout_ms,
        ) {
            Ok(out) => {
                any_ok = true;
                answered = true;
                let n = out.peers.len();
                for p in out.peers {
                    if !peers.contains(&p) {
                        peers.push(p);
                    }
                }
                if let Some(iv) = out.interval.filter(|v| *v > 0) {
                    interval_seen = Some(match interval_seen {
                        Some(prev) => prev.min(iv),
                        None => iv,
                    });
                }
                if let Some(slot) = updated.iter_mut().find(|t| &t.url == url) {
                    *slot = TrackerState {
                        url: url.clone(),
                        tier: *tier,
                        status: if n == 0 {
                            "no peers".to_string()
                        } else {
                            "announced".to_string()
                        },
                        message: None,
                        last_announce: Some(now_rfc3339()),
                        next_announce: out.interval.map(|iv| {
                            (chrono::Utc::now() + chrono::Duration::seconds(iv.max(0))).to_rfc3339()
                        }),
                        seeds: out.complete,
                        peers_count: out.incomplete,
                    };
                }
            }
            Err(e) => {
                last_err = Some(e.text.clone());
                if let Some(slot) = updated.iter_mut().find(|t| &t.url == url) {
                    slot.status = e.text;
                    slot.message = e.tracker_reason;
                    slot.last_announce = Some(now_rfc3339());
                }
            }
        }
    }
    {
        let mut g = lock_ok(job);
        if g.trackers.len() == updated.len() {
            g.trackers = updated;
        }
        if g.generation == gen {
            g.peers_known = peers.len();
            g.last_activity = Some(now_rfc3339());
            if any_ok {
                g.error = None;
            } else if !tiered.is_empty() {
                g.error = Some(format!(
                    "no tracker answered; last error: {}",
                    last_err.unwrap_or_default()
                ));
            }
            if let Some(iv) = interval_seen {
                g.announce_interval = Some(match g.announce_interval {
                    Some(prev) => prev.min(iv),
                    None => iv,
                });
            }
        }
    }
    peers
}

/// Worker entry: magnet jobs fetch metadata first, then every job downloads.
/// Starts the DHT serving node if it is enabled and not running. Shared by the manager's
/// explicit start and the DHT-use path, so a job that never asks the DHT never pays for a node.
fn start_serving_node(
    slot: &Mutex<Option<crate::torrent_dht::DhtServer>>,
    enabled: &Mutex<bool>,
) -> Result<std::net::SocketAddr, String> {
    let mut slot = lock_ok(slot);
    if let Some(node) = slot.as_ref() {
        if node.is_running() {
            return Ok(node.addr());
        }
    }
    if !*lock_ok(enabled) {
        return Err(
            "the DHT serving node is turned off (AFRAIM72_TORRENT_DHT_SERVE=0 or set_dht_serving(false))"
                .to_string(),
        );
    }
    let client = crate::torrent_dht::DhtClient::new(crate::torrent_dht::serving_node("0.0.0.0:0")?);
    let server = crate::torrent_dht::spawn_node(client, 250)?;
    let addr = server.addr();
    *slot = Some(server);
    Ok(addr)
}

/// The DHT serving-node handles a job carries, so the node starts on first DHT use.
type DhtServe = (
    Arc<Mutex<Option<crate::torrent_dht::DhtServer>>>,
    Arc<Mutex<bool>>,
);

/// The local-discovery handle a job carries (BEP 14).
type LsdServe = Arc<Mutex<Option<Arc<crate::torrent_lsd::Lsd>>>>;

/// The peers heard on the local network for `infohash`, or none when local discovery is off.
fn local_peers(infohash: &str, lsd: &LsdServe) -> Vec<SocketAddr> {
    let handle = lock_ok(lsd).clone();
    match handle {
        Some(lsd) => lsd.peers(infohash),
        None => Vec::new(),
    }
}

/// where a download is allowed to look for peers, and whether it may use the DHT
struct PeerSources {
    dht: DhtServe,
    lsd: LsdServe,
    dht_use: Arc<AtomicBool>,
}

fn job_thread(
    job: Arc<Mutex<JobInner>>,
    cancel: Arc<AtomicBool>,
    gen: u64,
    crypto: crate::torrent_wire::PeerCrypto,
    sources: PeerSources,
    seed_ctx: SeedCtx,
) {
    let needs_metadata = { lock_ok(&job).meta.is_none() };
    if needs_metadata {
        let is_magnet = { lock_ok(&job).source_kind == "magnet" };
        if !is_magnet {
            let mut g = lock_ok(&job);
            if g.generation == gen {
                g.state = ST_FAILED.to_string();
                g.error = Some("torrent job reached the worker without its meta".to_string());
            }
            return;
        }
        // the pool is sized against the connection ceiling this job already enforces
        let connections = { lock_ok(&seed_ctx.limits).total };
        if let Some(meta) = fetch_metadata_loop(&job, &cancel, gen, crypto, &sources, connections) {
            download_phase(
                &job,
                meta,
                &cancel,
                gen,
                "",
                crypto,
                &sources.dht,
                &sources.lsd,
                &sources.dht_use,
            )
        }
    } else {
        let meta = { lock_ok(&job).meta.clone() };
        if let Some(meta) = meta {
            download_phase(
                &job,
                meta,
                &cancel,
                gen,
                "started",
                crypto,
                &sources.dht,
                &sources.lsd,
                &sources.dht_use,
            )
        }
    }
    // The download is over one way or another. If it finished and automatic seeding is on,
    // the job keeps serving without anyone asking - the same verified bytes, the same
    // limits, the same rules.
    maybe_auto_seed(&job, gen, &seed_ctx);
}

/// Starts seeding after a download that really finished. Anything else - cancelled,
/// failed, still running - is left exactly as it is.
fn maybe_auto_seed(job: &Arc<Mutex<JobInner>>, gen: u64, ctx: &SeedCtx) {
    if !ctx.auto {
        return;
    }
    let (id, meta, state) = {
        let g = lock_ok(job);
        (g.id.clone(), g.meta.clone(), g.state.clone())
    };
    if state != ST_COMPLETED {
        return;
    }
    let Some(meta) = meta else { return };
    let source = match seed_source_for(job, &id, &meta) {
        Ok(s) => s,
        Err(e) => {
            // the bytes on disk did not verify, or the layout moved: say so instead of
            // pretending the job is serving
            let mut g = lock_ok(job);
            if g.generation == gen {
                g.seed_stop_reason = Some(format!("automatic seeding did not start: {e}"));
            }
            eprintln!("[seed] automatic seeding did not start for {id}: {e}");
            return;
        }
    };
    let gen_now = { lock_ok(job).generation };
    let limits = *lock_ok(&ctx.limits);
    if let Err(e) = start_seed_run(
        job,
        &id,
        meta,
        source,
        gen_now,
        ctx.crypto,
        ctx.super_seed,
        &ctx.lsd,
        limits,
        &ctx.rules,
        &ctx.outcomes,
        &ctx.outcome_path,
    ) {
        let mut g = lock_ok(job);
        if g.generation == gen_now {
            g.seed_stop_reason = Some(format!("automatic seeding did not start: {e}"));
        }
        eprintln!("[seed] automatic seeding did not start for {id}: {e}");
    }
}

/// Per-peer metadata timeout. Peers are tried in parallel now, so a silent peer costs a
/// fraction of a round instead of the whole round — but the budget still has to cover a REAL
/// link, not a loopback one: a TCP connect (1 RTT), the BitTorrent handshake (1 RTT), the
/// extension handshake (1 RTT) and the metadata request/response (1-2 RTT) are 4-6 round trips,
/// and an ordinary peer on a 150-250 ms path is 0.6-1.5 s before any retransmit or MSE/PE
/// negotiation (2-3 extra round trips under `RequireEncrypted`). 2 s would have thrown such a
/// peer away; 5 s keeps it, and with a pool of 8 the worst case for the 248 peers the Debian
/// magnet produced is 248/8 x 5 s ≈ 2.6 minutes instead of the serial 41.
const MAGNET_PEER_TIMEOUT_MS: u64 = 5000;

/// How many peers the metadata phase talks to at once. Sized against the connection ceiling
/// the engine already enforces rather than a free-floating number: one twenty-fifth of
/// `SeedLimits::total` (libtorrent's own `connections_limit` default is 200), floored at 4
/// because a pool of one is the serial path again, capped at 16 because a metadata round is
/// a short exchange and not worth more sockets than that. At the engine default of 200 this
/// is 8 sockets: 4% of what the engine already allows a single job to open.
fn magnet_peer_pool(connections: usize) -> usize {
    (connections / 25).clamp(4, 16)
}

/// The outcome of handing verified metadata bytes to the job: stamped (the job now holds its
/// meta and the screen has been told it is downloading), not usable (a peer's lie or a broken
/// dict — keep asking the others), or abandoned (the job was paused or removed while the bytes
/// were in flight, so nothing is stamped and the pool stops).
enum Delivery {
    Stamped,
    NotUsable(String),
    Abandoned,
}

/// The pace between metadata rounds when nothing is arriving. The first rounds keep the 3 s
/// they always had, so a healthy swarm still resolves in seconds; after that the wait doubles up
/// to a two-minute cap, because a magnet left in the list for hours must not announce to a live
/// tracker every few seconds and get the user's own address rate-limited. Any progress — a peer
/// from a tracker, the DHT or LSD — puts the pace straight back to 3 s, so a swarm that appears
/// late is picked up at once. It never gives up on its own: slower is not stopped.
struct RoundPace {
    quiet_rounds: u32,
}

impl RoundPace {
    fn new() -> Self {
        RoundPace { quiet_rounds: 0 }
    }

    /// The wait before the next round, given whether this round saw any peer at all.
    fn next_delay(&mut self, saw_peers: bool) -> Duration {
        if saw_peers {
            self.quiet_rounds = 0;
        }
        let delay = metadata_round_delay(self.quiet_rounds);
        if !saw_peers {
            self.quiet_rounds = self.quiet_rounds.saturating_add(1);
        }
        delay
    }
}

/// 3, 6, 12, 24, 48, 96, then the two-minute cap: the widening the round pace follows.
fn metadata_round_delay(quiet_rounds: u32) -> Duration {
    let secs = 3u64.saturating_mul(1u64 << quiet_rounds.min(6));
    Duration::from_secs(secs.min(120))
}

/// What one concurrent metadata round found. `delivered_after` is measured at the moment the
/// bytes arrived and were handed to `deliver`, NOT when the call returns: the call then waits
/// for the attempts still in flight to finish or time out, because no attempt is allowed to
/// outlive it, and that wait is cleanup only — the job already has its metadata and the
/// delivering worker published the state change itself.
struct MetadataHit {
    peer: String,
    delivered_after: Duration,
}

/// Tries the peers for the metadata concurrently, `pool` at a time, and stops every attempt
/// the moment one peer delivers. The serial loop this replaces paid the full per-peer timeout
/// for each silent peer that sat in front of a working one, which is exactly why a healthy
/// swarm could still take tens of seconds. Only bytes whose SHA-1 is the magnet infohash are
/// accepted, so a lying peer cannot win the race. `std::thread::scope` joins every attempt
/// before returning: no attempt outlives the call, so no socket is left open and nothing keeps
/// running in the background once the metadata is in.
fn fetch_metadata_from_any(
    peers: &[SocketAddr],
    infohash: &str,
    pool: usize,
    crypto: crate::torrent_wire::PeerCrypto,
    deliver: &(dyn Fn(&str, &[u8]) -> Delivery + Sync),
) -> Result<MetadataHit, String> {
    let started = Instant::now();
    let want = infohash.to_ascii_lowercase();
    let next = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    let found: Mutex<Option<MetadataHit>> = Mutex::new(None);
    let last_err = Mutex::new("no peer attempted".to_string());
    let workers = pool.clamp(1, peers.len().max(1));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                let idx = next.fetch_add(1, Ordering::SeqCst);
                let Some(peer) = peers.get(idx) else {
                    return;
                };
                match torrent_wire::fetch_metadata_from_peer_with_crypto(
                    &peer.to_string(),
                    infohash,
                    MAGNET_PEER_TIMEOUT_MS,
                    crypto,
                ) {
                    Ok(bytes) => {
                        let got = hex::encode(Sha1::digest(&bytes));
                        if got != want {
                            *lock_ok(&last_err) = format!(
                                "peer {peer} served metadata whose infohash is {got}, not {infohash}"
                            );
                            continue;
                        }
                        // The delivering worker stamps the job ITSELF, before the pool
                        // joins: the screen moves the moment the bytes are here, not when the
                        // attempts that are still running have finished.
                        match deliver(&peer.to_string(), &bytes) {
                            Delivery::Stamped => {
                                *lock_ok(&found) = Some(MetadataHit {
                                    peer: peer.to_string(),
                                    delivered_after: started.elapsed(),
                                });
                                stop.store(true, Ordering::SeqCst);
                                return;
                            }
                            Delivery::NotUsable(why) => {
                                *lock_ok(&last_err) = why;
                            }
                            Delivery::Abandoned => {
                                stop.store(true, Ordering::SeqCst);
                                return;
                            }
                        }
                    }
                    Err(e) => {
                        *lock_ok(&last_err) = format!("metadata fetch from {peer} failed: {e}");
                    }
                }
            });
        }
    });
    let hit = lock_ok(&found).take();
    let err = lock_ok(&last_err).clone();
    match hit {
        Some(hit) => Ok(hit),
        None => Err(err),
    }
}

/// Magnet metadata loop: announce (peers from `tr=` trackers, DHT as fallback) then fetch the
/// metadata from the peer swarm — up to `magnet_peer_pool(connections)` peers at once — trusting
/// only metadata whose SHA-1 equals the magnet infohash. Retries honestly until metadata
/// arrives, pause, or removal.
fn fetch_metadata_loop(
    job: &Arc<Mutex<JobInner>>,
    cancel: &Arc<AtomicBool>,
    gen: u64,
    crypto: crate::torrent_wire::PeerCrypto,
    sources: &PeerSources,
    connections: usize,
) -> Option<TorrentMeta> {
    let (dht, lsd, dht_use) = (&sources.dht, &sources.lsd, &sources.dht_use);
    let mut started_sent = false;
    let mut pace = RoundPace::new();
    let pool = magnet_peer_pool(connections);
    loop {
        if cancel.load(Ordering::SeqCst) || !run_is_current(job, gen) {
            return None;
        }
        let infohash = { lock_ok(job).infohash.clone() };
        let peers = announce_round(
            job,
            if started_sent { "" } else { "started" },
            -1,
            0,
            5000,
            gen,
        );
        started_sent = true;
        let mut peers = peers;
        // BEP 14 before the DHT: a peer on the same network is the nearest and cheapest
        // source there is, and the only one that works with no uplink at all
        if peers.is_empty() {
            peers = local_peers(&infohash, lsd);
        }
        if peers.is_empty() {
            peers = dht_peers(job, gen, &infohash, dht, dht_use);
        }
        {
            let mut g = lock_ok(job);
            if g.generation != gen || cancel.load(Ordering::SeqCst) {
                return None;
            }
            g.peers_known = peers.len();
            g.last_activity = Some(now_rfc3339());
        }
        if peers.is_empty() {
            // no peer at all: the wait widens from round to round instead of hammering the
            // tracker every three seconds for hours
            if !sleep_cancelable(pace.next_delay(false), cancel) {
                return None;
            }
            continue;
        }
        if cancel.load(Ordering::SeqCst) || !run_is_current(job, gen) {
            return None;
        }
        let job_id = { lock_ok(job).id.clone() };
        let deliver = |peer: &str, info_bytes: &[u8]| -> Delivery {
            // wrap the raw info dict verbatim so the infohash stays intact
            let mut doc = Vec::with_capacity(info_bytes.len() + 9);
            doc.extend_from_slice(b"d4:info");
            doc.extend_from_slice(info_bytes);
            doc.push(b'e');
            let mut meta = match crate::torrent_meta::from_bytes(&doc) {
                Ok(m) => m,
                Err(e) => {
                    return Delivery::NotUsable(format!(
                        "peer {peer} served metadata that does not parse: {e}"
                    ))
                }
            };
            let mut g = lock_ok(job);
            if g.generation != gen || cancel.load(Ordering::SeqCst) {
                return Delivery::Abandoned;
            }
            meta.trackers = g.magnet_trackers.clone(); // tr= verbatim, tier order
            g.meta = Some(meta.clone());
            // R5-TR-A-E: the metadata just arrived — initialize the per-file
            // priorities to all-Normal (download everything by default)
            g.file_priorities = vec![2; meta.files.len()];
            g.name = meta.name.clone();
            g.error = None;
            g.last_activity = Some(now_rfc3339());
            // the metadata is here, so the job is downloading NOW: the state change is
            // published from this thread, not from the code after the pool joins
            g.state = ST_DOWNLOADING.to_string();
            let evs = g.events.clone();
            drop(g);
            if let Some(e) = evs {
                e.publish(AppEvent::ItemStateChanged {
                    id: job_id.clone(),
                    state: ST_DOWNLOADING.to_string(),
                });
            }
            Delivery::Stamped
        };
        let fetched = fetch_metadata_from_any(&peers, &infohash, pool, crypto, &deliver);
        if cancel.load(Ordering::SeqCst) || !run_is_current(job, gen) {
            return None;
        }
        match fetched {
            Ok(hit) => {
                eprintln!(
                    "[magnet] metadata from {} {:?} after the round started; the attempts still \
                     running are cleanup only",
                    hit.peer, hit.delivered_after
                );
                // the delivering worker already stamped the job and published the state change
                let g = lock_ok(job);
                if g.generation != gen || cancel.load(Ordering::SeqCst) {
                    return None;
                }
                return g.meta.clone();
            }
            Err(e) => {
                let mut g = lock_ok(job);
                if g.generation == gen {
                    g.error = Some(e);
                }
            }
        }
        // peers came back but none delivered: a peer is progress, so the pace stays fast
        if !sleep_cancelable(pace.next_delay(!peers.is_empty()), cancel) {
            return None;
        }
    }
}

/// Real DHT peer discovery (BEP 5) when the trackers produced no peers. Since R4
/// (owner order 9) this is the CONVERGING iterative lookup (`lookup_peers_iterative`,
/// K=8/alpha=3/honest caps) — the old bounded probe missed swarms whose peers only
/// surface after several converging rounds. Errors are recorded honestly only where
/// no tracker already explained the situation.
/// Whether a DHT answer can be a peer at all. Port 0 is not dialable, an unspecified or
/// broadcast address is not a peer, and our own serving endpoint is us. A private address is
/// left alone: a LAN DHT legitimately hands those back.
fn usable_dht_peer(peer: &SocketAddr, own: Option<SocketAddr>) -> Result<(), &'static str> {
    if peer.port() == 0 {
        return Err("port 0");
    }
    if peer.ip().is_unspecified() {
        return Err("unspecified address");
    }
    if peer.ip().is_multicast() {
        return Err("multicast address");
    }
    if let SocketAddr::V4(v4) = peer {
        if v4.ip().is_broadcast() {
            return Err("broadcast address");
        }
    }
    if own == Some(*peer) {
        return Err("our own serving endpoint");
    }
    Ok(())
}

fn dht_peers(
    job: &Arc<Mutex<JobInner>>,
    gen: u64,
    infohash: &str,
    dht: &DhtServe,
    dht_use: &AtomicBool,
) -> Vec<SocketAddr> {
    if !dht_use.load(Ordering::SeqCst) {
        // this manager was asked to keep the DHT out of its runs: no node, no query, no
        // traffic. An empty answer here is the honest one, it says nothing was asked.
        return Vec::new();
    }
    // the DHT-use path is where the serving node starts: a job that never asks the DHT
    // never pays for a node, and the node is up before the first lookup goes out
    let _ = start_serving_node(&dht.0, &dht.1);
    let mut client = match crate::torrent_dht::DhtClient::from_hints(&[], 4000) {
        Ok(c) => c,
        Err(e) => {
            let mut g = lock_ok(job);
            if g.generation == gen && g.error.is_none() {
                g.error = Some(format!("DHT peer discovery failed: {e}"));
            }
            return Vec::new();
        }
    };
    let lookup = match client.lookup_peers_iterative(infohash, 8000) {
        Ok(l) => l,
        Err(e) => {
            let mut g = lock_ok(job);
            if g.generation == gen && g.error.is_none() {
                g.error = Some(format!("DHT peer discovery found no peers: {e}"));
            }
            return Vec::new();
        }
    };
    let visited = lookup.nodes_visited_count();
    let queries = lookup.queries_sent;
    // A DHT answer is a hint, not a peer: drop what cannot be one, and say why. Deliberately
    // NOT a reachability filter — a private address from a LAN DHT is a real peer.
    let own = lock_ok(&dht.0).as_ref().map(|node| node.addr());
    let mut peers = Vec::with_capacity(lookup.peers.len());
    let mut dropped: Vec<String> = Vec::new();
    for peer in lookup.peers {
        match usable_dht_peer(&peer, own) {
            Ok(()) => peers.push(peer),
            Err(reason) => dropped.push(format!("{peer} ({reason})")),
        }
    }
    if !dropped.is_empty() {
        let evs = { lock_ok(job).events.clone() };
        if let Some(ev) = evs {
            ev.publish(AppEvent::Message {
                text: format!(
                    "DHT: dropped {} unusable address(es): {}",
                    dropped.len(),
                    dropped.join(", ")
                ),
            });
        }
    }
    if peers.is_empty() {
        let mut g = lock_ok(job);
        if g.generation == gen && g.error.is_none() {
            g.error = Some(format!(
                "DHT converging lookup visited {visited} nodes in {queries} queries and found no peers"
            ));
        }
    }
    peers
}

/// Announce → `download_pieces` loop. Piece progress comes from the verified-piece
/// callback; completion and failures are written only by the current run generation.
#[allow(clippy::too_many_arguments)]
fn download_phase(
    job: &Arc<Mutex<JobInner>>,
    meta: TorrentMeta,
    cancel: &Arc<AtomicBool>,
    gen: u64,
    first_announce_event: &str,
    crypto: crate::torrent_wire::PeerCrypto,
    dht: &DhtServe,
    lsd: &LsdServe,
    dht_use: &AtomicBool,
) {
    // set when the peer path has already failed once: the web seed gets the next turn
    let mut web_seed_fallback = false;
    {
        let mut g = lock_ok(job);
        if g.generation != gen || cancel.load(Ordering::SeqCst) {
            return;
        }
        g.state = ST_DOWNLOADING.to_string();
        g.error = None;
        let evs = g.events.clone();
        let id = g.id.clone();
        drop(g);
        if let Some(e) = evs {
            // A magnet job already published this exact state from the delivering worker in
            // fetch_metadata_from_any; this is a repeat of that publish, harmless and kept
            // because this is also the path a job with metadata from the start takes. Do not
            // remove the delivery's own publish on the strength of this one: that one is what
            // moves the screen before the pool joins.
            e.publish(AppEvent::ItemStateChanged {
                id,
                state: ST_DOWNLOADING.to_string(),
            });
        }
    }
    let piece_len = meta.piece_length as i64;
    let total = meta.total_size;
    // R5-TR-A-F (challenge C3): the route discriminator reads the parser's
    // from_files_list flag — a one-entry `files` list is a multi-file layout too.
    let multi = is_multi_file_layout(&meta);
    let job_for_cb = job.clone();
    let cancel_for_cb = cancel.clone();
    let on_piece = move |index: u32| {
        let mut g = lock_ok(&job_for_cb);
        if g.generation != gen || cancel_for_cb.load(Ordering::SeqCst) {
            return;
        }
        // download_pieces verifies SHA-1 before reporting, sequentially
        g.pieces_done = index as usize + 1;
        g.downloaded_bytes = ((index as i64 + 1) * piece_len).min(total);
        g.last_activity = Some(now_rfc3339());
        let ev = AppEvent::ItemProgress {
            id: g.id.clone(),
            received: g.downloaded_bytes,
            total,
        };
        let evs = g.events.clone();
        drop(g);
        if let Some(e) = evs {
            e.publish(ev);
        }
    };
    // R5-TR-A-E multi-file progress: pieces are verified out of the wanted set (a
    // fully-skipped file's pieces are never requested), so the honest counters track
    // WHICH pieces verified and sum their real sizes — nothing invented.
    let seen: Arc<Mutex<HashSet<u32>>> = Arc::new(Mutex::new(HashSet::new()));
    let seen_for_cb = seen.clone();
    let job_for_multi_cb = job.clone();
    let cancel_for_multi_cb = cancel.clone();
    let on_piece_multi = move |index: u32| {
        let mut g = lock_ok(&job_for_multi_cb);
        if g.generation != gen || cancel_for_multi_cb.load(Ordering::SeqCst) {
            return;
        }
        {
            let mut s = lock_ok(&seen_for_cb);
            s.insert(index);
            g.pieces_done = s.len();
            g.downloaded_bytes = s
                .iter()
                .map(|&i| {
                    piece_size(i as usize, piece_len.max(0) as usize, total.max(0) as usize) as i64
                })
                .sum();
        }
        g.last_activity = Some(now_rfc3339());
        let ev = AppEvent::ItemProgress {
            id: g.id.clone(),
            received: g.downloaded_bytes,
            total,
        };
        let evs = g.events.clone();
        drop(g);
        if let Some(e) = evs {
            e.publish(ev);
        }
    };
    let mut announce_event = first_announce_event.to_string();
    loop {
        if cancel.load(Ordering::SeqCst) || !run_is_current(job, gen) {
            return;
        }
        let (port, folder) = {
            let g = lock_ok(job);
            (g.listen_port.unwrap_or(0), g.folder.clone())
        };
        let left = total - { lock_ok(job).downloaded_bytes };
        let peers = announce_round(job, &announce_event, left, port, 5000, gen);
        announce_event.clear();
        let mut peers = peers;
        // R4 (owner order 9): when no tracker produced peers, the converging DHT
        // lookup is the honest second source — same fallback the metadata loop uses,
        // now also on the download path (the Sintel live session had zero peers for
        // 300 s before this existed: its swarm lives behind udp:// trackers + DHT).
        if peers.is_empty() {
            // BEP 14 first: a peer on the same network is nearer than anything the DHT knows
            let infohash = { lock_ok(job).infohash.clone() };
            peers = local_peers(&infohash, lsd);
            if !peers.is_empty() {
                let mut g = lock_ok(job);
                if g.generation == gen {
                    g.peers_known = peers.len();
                }
            }
        }
        if peers.is_empty() {
            let infohash = { lock_ok(job).infohash.clone() };
            peers = dht_peers(job, gen, &infohash, dht, dht_use);
            {
                let mut g = lock_ok(job);
                if g.generation == gen {
                    g.peers_known = peers.len();
                }
            }
        }
        let peer_strs: Vec<String> = peers.iter().map(|p| p.to_string()).collect();
        // Tracker and DHT peers arrive as bare addresses, so they carry no capability and are
        // TCP hints. A peer a swarm named over PEX keeps the uTP flag its added.f byte carried
        // (BEP 11 bit 0x01), and the pool is per job, so it survives into the next round.
        let mut hints: Vec<torrent_wire::PeerHint> = peer_strs
            .iter()
            .map(|p| torrent_wire::PeerHint::tcp(p.clone()))
            .collect();
        let pex_pool = { lock_ok(job).pex_peers.clone() };
        {
            let pooled = pex_pool.lock().unwrap_or_else(|p| p.into_inner()).clone();
            for hint in pooled {
                match hints.iter().position(|known| known.addr == hint.addr) {
                    // a later PEX delta may be the first to say the peer speaks uTP
                    Some(index) => hints[index].supports_utp |= hint.supports_utp,
                    None => hints.push(hint),
                }
            }
        }
        let utp_policy = torrent_wire::utp_transport_policy();
        {
            let mut g = lock_ok(job);
            if g.generation == gen {
                g.peers_known = peers.len();
            }
        }
        // BEP 19 (web seeds): the document's own HTTP roots are a source that needs no
        // peers at all. The roots are tried for the pieces still missing on disk; every
        // piece is SHA-1 verified before it is written, and the job completes here without
        // a single peer. The condition is not "the swarm is empty": it is "no usable peer
        // address is left". `peers` comes from the tracker answer, and when that is empty
        // from `dht_peers`, which drops what cannot be a peer at all (port 0, unspecified,
        // multicast, broadcast, our own serving endpoint) and reports what it dropped. So a
        // DHT answer that survives the filter is what suppresses the web seed, and before
        // that filter existed a single dead address did suppress it and failed the job.
        // The roots are also tried once more after the peer path itself has failed
        // (`web_seed_fallback`). They are never mixed into a live peer session, and this
        // comment says so instead of implying otherwise.
        if (peer_strs.is_empty() || web_seed_fallback) && !meta.web_seeds.is_empty() {
            let folder_dir = std::path::Path::new(&folder).to_path_buf();
            let root = if multi {
                safe_join(&folder_dir, &meta.name).ok()
            } else {
                Some(folder_dir.clone())
            };
            if let Some(root) = root {
                if let Err(e) = std::fs::create_dir_all(&root) {
                    let evs = { lock_ok(job).events.clone() };
                    if let Some(ev) = evs {
                        ev.publish(AppEvent::Message {
                            text: format!("web seed: cannot create {}: {e}", root.display()),
                        });
                    }
                } else {
                    let missing = missing_pieces_on_disk(&meta, multi, &root);
                    if missing.is_empty() {
                        let path = if multi {
                            root.clone()
                        } else {
                            root.join(&meta.name)
                        };
                        complete_torrent_job(job, gen, &meta, multi, path, &seen);
                        return;
                    }
                    let report = crate::torrent_webseed::fill_missing(
                        &meta,
                        &meta.web_seeds,
                        &root,
                        &missing,
                        crate::torrent_webseed::WEB_SEED_USER_AGENT,
                        cancel,
                        |p| on_piece_multi(p as u32),
                    );
                    if !report.failed_pieces.is_empty() {
                        let evs = { lock_ok(job).events.clone() };
                        if let Some(ev) = evs {
                            ev.publish(AppEvent::Message {
                                text: format!(
                                    "web seed: {} of {} piece(s) unavailable ({})",
                                    report.failed_pieces.len(),
                                    missing.len(),
                                    report.last_error
                                ),
                            });
                        }
                    }
                    if missing_pieces_on_disk(&meta, multi, &root).is_empty() {
                        let path = if multi {
                            root.clone()
                        } else {
                            root.join(&meta.name)
                        };
                        complete_torrent_job(job, gen, &meta, multi, path, &seen);
                        return;
                    }
                }
            }
        }
        if peer_strs.is_empty() {
            // trackers answered (or none are configured) but nobody holds the swarm
            // yet: honest idle, no invented error; keep asking on the next round
            if !sleep_cancelable(Duration::from_secs(3), cancel) {
                return;
            }
            continue;
        }
        // R5-TR-A-E: multi-file jobs take the multi download path — same wire
        // behavior, but piece selection obeys the stored file priorities and the
        // flush writes each selected file's byte range under the torrent root.
        // Single-file jobs keep torrent_wire::download_pieces verbatim.
        let result = if multi {
            let priorities = { lock_ok(job).file_priorities.clone() };
            download_pieces_multi(
                &meta,
                &hints,
                &folder,
                &priorities,
                &on_piece_multi,
                cancel,
                crypto,
                utp_policy,
                Some(&pex_pool),
            )
        } else {
            torrent_wire::download_pieces_with_transport(
                &meta,
                &hints,
                &folder,
                &on_piece,
                cancel,
                crypto,
                utp_policy,
                Some(&pex_pool),
            )
        };
        let mut g = lock_ok(job);
        if g.generation != gen {
            return; // a stale run never writes state
        }
        match result {
            Ok(path) => {
                drop(g);
                complete_torrent_job(job, gen, &meta, multi, path, &seen);
                return;
            }
            Err(e) if e.contains("cancelled by user") => {
                // pause() already flipped the state synchronously; a removed or
                // replaced run exits silently
                return;
            }
            Err(e) if !meta.web_seeds.is_empty() && !web_seed_fallback => {
                // A dead or junk peer must not kill a torrent that has a web seed: the DHT
                // can hand back an address nobody answers on, and the fill used to be
                // skipped whenever any peer string existed. Try the web seed once, then
                // report honestly if that fails too.
                drop(g);
                web_seed_fallback = true;
                let evs = { lock_ok(job).events.clone() };
                if let Some(ev) = evs {
                    ev.publish(AppEvent::Message {
                        text: format!(
                            "peer path failed ({e}); trying the web seed for the same pieces"
                        ),
                    });
                }
                if !sleep_cancelable(Duration::from_millis(200), cancel) {
                    return;
                }
                continue;
            }
            Err(e) => {
                g.state = ST_FAILED.to_string();
                g.error = Some(e);
                g.last_activity = Some(now_rfc3339());
                let evs = g.events.clone();
                let id = g.id.clone();
                let err = g.error.clone();
                drop(g);
                if let Some(ev) = evs {
                    ev.publish(AppEvent::ItemStateChanged {
                        id: id.clone(),
                        state: ST_FAILED.to_string(),
                    });
                    if let Some(err) = err {
                        ev.publish(AppEvent::ItemFailed { id, error: err });
                    }
                }
                return;
            }
        }
    }
}

/// BEP 19: the pieces that are NOT fully on disk yet, from the first piece whose
/// bytes are missing or do not match its hash onward. A read or layout error counts
/// every piece as missing (nothing is assumed present without its hash).
fn missing_pieces_on_disk(meta: &TorrentMeta, multi: bool, root: &std::path::Path) -> Vec<usize> {
    let all = || (0..meta.pieces.len()).collect::<Vec<usize>>();
    if multi {
        match check_pieces_on_disk_multi(meta, root) {
            Ok(d) => match d.first_bad {
                Some(i) => (i..meta.pieces.len()).collect(),
                None => Vec::new(),
            },
            Err(_) => all(),
        }
    } else {
        let path = root.join(&meta.name);
        match std::fs::read(&path) {
            Ok(data) => match check_pieces_on_disk(meta, &data) {
                Ok(d) => match d.first_bad {
                    Some(i) => (i..meta.pieces.len()).collect(),
                    None => Vec::new(),
                },
                Err(_) => all(),
            },
            Err(_) => all(),
        }
    }
}

/// The ONE completion path for a torrent job (peer download and BEP 19 web seed
/// alike): state, honest counters, and the finished event. Returns false when the
/// run is stale — a stale run never writes state.
fn complete_torrent_job(
    job: &Arc<Mutex<JobInner>>,
    gen: u64,
    meta: &TorrentMeta,
    multi: bool,
    path: std::path::PathBuf,
    seen: &Arc<Mutex<HashSet<u32>>>,
) -> bool {
    let piece_len = meta.piece_length as i64;
    let total = meta.total_size;
    let mut g = lock_ok(job);
    if g.generation != gen {
        return false;
    }
    g.file_path = Some(path.clone());
    if multi {
        let (done, received) = {
            let s = lock_ok(seen);
            (
                s.len(),
                s.iter()
                    .map(|&i| {
                        piece_size(i as usize, piece_len.max(0) as usize, total.max(0) as usize)
                            as i64
                    })
                    .sum::<i64>(),
            )
        };
        g.pieces_done = done;
        g.downloaded_bytes = received;
    } else {
        g.pieces_done = meta.pieces.len();
        g.downloaded_bytes = total;
    }
    g.state = ST_COMPLETED.to_string();
    g.error = None;
    g.last_activity = Some(now_rfc3339());
    let evs = g.events.clone();
    let id = g.id.clone();
    drop(g);
    if let Some(e) = evs {
        e.publish(AppEvent::ItemStateChanged {
            id: id.clone(),
            state: ST_COMPLETED.to_string(),
        });
        e.publish(AppEvent::ItemFinished {
            id,
            path: path.to_string_lossy().into_owned(),
        });
    }
    true
}

/// The honest size of one piece: `[index·L, min((index+1)·L, total))` — every
/// counter in this file is built from this real span, never estimated.
fn piece_size(index: usize, piece_len: usize, total: usize) -> usize {
    let begin = index * piece_len;
    let end = ((index + 1) * piece_len).min(total);
    end.saturating_sub(begin)
}

/// Sequential multi-file download (R5-TR-A-E, owner directive 2). The wire behavior
/// is the same as `torrent_wire::download_pieces` (one peer at a time, interested →
/// unchoke, 16 KiB block requests, per-piece SHA-1 verification, same 1 MiB message
/// cap) with exactly two documented multi-file differences:
///
/// 1. **Piece selection** — a piece is requested iff ANY file it touches has a
///    priority other than [`SKIP`] (`torrent_files::piece_file_ranges`); a piece
///    that spans a skipped file and a downloaded file IS requested (the downloaded
///    file needs its bytes). The bytes of fully-skipped files are never requested.
/// 2. **Flush** — on full verification of the wanted set,
///    `torrent_files::flush_selected_files` writes each selected file's byte range
///    under the torrent root (`out_dir/<torrent name>/`); skipped files are not
///    created. Every file path is validated (refused, never rewritten) BEFORE any
///    peer is contacted, so a hostile layout fails the job early and writes nothing.
///
/// `torrent_wire::download_pieces` itself stays untouched — a classic single-file
/// `length` torrent keeps its exact original route (only a `files` list — even a
/// one-entry one, R5-TR-A-F challenge C3 — reaches this function).
#[allow(clippy::too_many_arguments)]
fn download_pieces_multi(
    meta: &TorrentMeta,
    peers: &[torrent_wire::PeerHint],
    out_dir: &std::path::Path,
    priorities: &[i32],
    on_piece: &dyn Fn(u32),
    cancel: &Arc<AtomicBool>,
    crypto: crate::torrent_wire::PeerCrypto,
    transport: torrent_wire::PeerTransport,
    pex_sink: Option<&torrent_wire::PexSink>,
) -> Result<std::path::PathBuf, String> {
    // R5-TR-A-F (challenges C3/C4 + owner fix list): the torrent ROOT is built with the
    // SAME refusal-based policy as every file path (safe_join — the old sanitize()
    // REWROTE a hostile root name like "a/b" into "a_b", so a successful download could
    // never be found again by recheck/seed), and the layout pre-flight refuses hostile
    // paths, duplicate decoded paths, file/dir collisions and planted symlinks BEFORE
    // any peer is contacted. Purely — no directory is created here.
    let root = safe_join(out_dir, &meta.name)?;
    validate_layout(meta, &root)?;
    let piece_len = meta.piece_length as usize;
    let total = meta.total_size.max(0) as usize;
    // the wanted set: pieces touching at least one non-skipped file
    let mut wanted = vec![false; meta.pieces.len()];
    for (index, slot) in wanted.iter_mut().enumerate() {
        let any_selected = piece_file_ranges(meta, meta.piece_length, index)
            .iter()
            .any(|(file, _, _)| priorities.get(*file).copied().unwrap_or(2) != SKIP);
        *slot = any_selected;
    }
    let wanted_count = wanted.iter().filter(|w| **w).count();
    if wanted_count == 0 {
        return Err("all files are skipped; nothing to download".into());
    }
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let mut pieces_buf = vec![0u8; total];
    let peer_id = torrent_wire::local_peer_id();
    let mut last_error = String::from("no peer attempted");
    // A strict client closes EVERY connection from an address it already holds one from
    // (libtorrent 2.1.3 reports DUPLICATE_PEER and drops both), so the same peer must not
    // be dialled twice in one run. Trackers and the DHT can report the same address, and a
    // retry re-dials the same list.
    // The key is the socket address, not the string: a tracker hands back "ip:port" while the
    // PEX pool carries the same peer in another spelling, and a string dedupe would let both
    // through.
    let mut seen: std::collections::HashSet<std::net::SocketAddr> =
        std::collections::HashSet::new();
    let peers: Vec<torrent_wire::PeerHint> = peers
        .iter()
        .filter(|hint| match hint.addr.parse::<std::net::SocketAddr>() {
            Ok(addr) => seen.insert(addr),
            Err(_) => true,
        })
        .cloned()
        .collect();
    for hint in &peers {
        let peer = &hint.addr;
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled by user".into());
        }
        // a peer that did not advertise uTP is never tried over it
        let peer_transport = if hint.supports_utp {
            transport
        } else {
            torrent_wire::PeerTransport::Tcp
        };
        let mut stream = match torrent_wire::connect_peer(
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
        let _ = torrent_wire::write_all_stream(&mut stream, &torrent_wire::interested_message());
        // the peer's ut_pex id (from their extended handshake) and whether we answered it
        let mut peer_pex_id: Option<u8> = None;
        let mut peer_speaks_extensions = false;
        let mut our_pex_sent = false;
        // read until unchoke (id 1) arrives; tolerate bitfield/have/keep-alive — and process
        // extended frames (handshake → their pex id; ut_pex → the job's pool)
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
            if len > torrent_wire::MAX_MESSAGE_BYTES {
                // same 1 MiB sanity cap as every wire loop — a protocol violator is
                // closed, never allocated for
                last_error = format!(
                    "{peer} declared a wire message of {len} bytes, above the {}-byte \
                     (1 MiB) sanity cap; the connection is closed rather than allocating the lie",
                    torrent_wire::MAX_MESSAGE_BYTES
                );
                break;
            }
            let body = match torrent_wire::read_exact_stream(&mut stream, len) {
                Ok(b) => b,
                Err(e) => {
                    last_error = format!("message read failed: {e}");
                    break;
                }
            };
            if !body.is_empty() && body[0] == 1 {
                unchoked = true;
            }
            let _ = torrent_wire::handle_extended_frame(&body, &mut peer_pex_id, pex_sink);
            if peer_pex_id.is_some() && !peer_speaks_extensions {
                peer_speaks_extensions = true;
            }
            // the first time the peer proves it speaks extensions we declare ours and send an
            // honest empty delta; nothing is invented and nothing is sent speculatively
            if peer_speaks_extensions && !our_pex_sent {
                our_pex_sent = true;
                let _ = torrent_wire::write_all_stream(
                    &mut stream,
                    &torrent_wire::extension_handshake(None),
                );
            }
        }
        if !unchoked {
            continue;
        }
        let mut got = 0usize;
        let mut failed_peer = false;
        for index in 0..meta.pieces.len() {
            if !wanted[index] {
                continue; // a fully-skipped file's piece is never requested
            }
            if cancel.load(Ordering::SeqCst) {
                return Err("cancelled by user".into());
            }
            let piece_size = piece_size(index, piece_len, total);
            let blocks = piece_size.div_ceil(torrent_wire::BLOCK_SIZE as usize);
            let mut piece_data = Vec::with_capacity(piece_size);
            for b in 0..blocks {
                let offset = b * torrent_wire::BLOCK_SIZE as usize;
                let want = ((offset + torrent_wire::BLOCK_SIZE as usize).min(piece_size)) - offset;
                if torrent_wire::write_all_stream(
                    &mut stream,
                    &torrent_wire::request_message(index as u32, offset as u32, want as u32),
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
                    if len > torrent_wire::MAX_MESSAGE_BYTES {
                        last_error = format!(
                            "{peer} declared a wire message of {len} bytes, above the {}-byte \
                             (1 MiB) sanity cap; the connection is closed rather than allocating the lie",
                            torrent_wire::MAX_MESSAGE_BYTES
                        );
                        failed_peer = true;
                        break;
                    }
                    let body = match torrent_wire::read_exact_stream(&mut stream, len) {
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
                        // a wrong-length piece payload must never overflow pieces_buf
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
            pieces_buf[index * piece_len..index * piece_len + piece_size]
                .copy_from_slice(&piece_data);
            got += 1;
            on_piece(index as u32);
        }
        if !failed_peer && got == wanted_count {
            // all wanted pieces verified: flush each selected file's byte range under
            // the torrent root (skipped files are not created — documented rule)
            flush_selected_files(&pieces_buf, meta, &root, priorities)?;
            return Ok(root);
        }
    }
    Err(format!("all peers failed; last error: {last_error}"))
}

/// How many seeding connections one job's listener carries at once.
///
/// A seeder is a public door: anything on the network can open connections to it, and every
/// accepted connection becomes a thread that lives for the length of that peer's session. With
/// no limit, a loop of connects is enough to grow the thread count without bound and stop the
/// program. libtorrent answers the same pressure with `connections_limit` plus
/// `allow_multiple_connections_per_ip`; these are the same two limits, applied at accept time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeedLimits {
    /// Connections served at once by one seeding job. Always in force: a seeder with no total
    /// limit is a seeder any single host can stop.
    pub total: usize,
    /// Connections served at once from one address. Deliberately above one: two peers behind
    /// the same NAT, or a client opening a second connection while the first finishes, are
    /// ordinary traffic, and libtorrent's own `allow_multiple_connections_per_ip = false`
    /// would refuse them.
    pub per_address: usize,
}

impl Default for SeedLimits {
    /// The total starts where libtorrent's `connections_limit` starts, at 200. The per-address
    /// limit starts at 16: far above what a well-behaved peer needs (libtorrent asks for one or
    /// two connections per torrent) and far below the total, so one host cannot take the whole
    /// listener while a swarm behind one address is still served.
    fn default() -> Self {
        SeedLimits {
            total: 200,
            per_address: 16,
        }
    }
}

impl SeedLimits {
    /// The limits the app runs with, overridable from the environment so a user or a build can
    /// raise them without a code change. Zero is never a limit: it would close the door on
    /// everyone, so it falls back to the default instead of being honoured.
    pub fn from_env() -> SeedLimits {
        let default = SeedLimits::default();
        SeedLimits {
            total: positive_env("AFRAIM72_SEED_MAX_CONNECTIONS").unwrap_or(default.total),
            per_address: positive_env("AFRAIM72_SEED_MAX_CONNECTIONS_PER_ADDRESS")
                .unwrap_or(default.per_address),
        }
    }
}

/// Who ended a seed. A person stopping a seed and a limit stopping it are different
/// facts, and the interface has to be able to say which one happened.
pub const SEED_STOPPED_BY_PERSON: &str = "person";

/// What ended one seed run, and the numbers it ended with. Keyed by infohash and kept
/// past the run: the manager holds no jobs across a restart, so an ending that only lived
/// in memory would become a blank "stopped" as soon as the window closed.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SeedOutcome {
    /// `person`, `ratio` or `time`.
    pub stopped_by: String,
    /// The limit's own sentence; `None` when a person stopped it, because a person who
    /// pressed stop did not hit a limit and no reason is invented for them.
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub uploaded_bytes: u64,
    #[serde(default)]
    pub seed_seconds: u64,
    #[serde(default)]
    pub stopped_at: String,
}

/// Which limit ended a seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeedStopKind {
    Ratio,
    Time,
}

impl SeedStopKind {
    /// The word stored in `SeedOutcome::stopped_by` and reported as `seed_stopped_by`.
    pub fn as_str(self) -> &'static str {
        match self {
            SeedStopKind::Ratio => "ratio",
            SeedStopKind::Time => "time",
        }
    }
}

/// How many endings are kept. The file is read one infohash at a time; an unbounded file
/// would grow for the life of the install.
const SEED_OUTCOMES_KEPT: usize = 200;

/// The endings a previous run wrote. An unreadable or corrupt file is not something the
/// caller can act on, and it is never deleted: it is logged and treated as no history,
/// because inventing an ending would be worse than not knowing one.
fn load_seed_outcomes(path: &Path) -> HashMap<String, SeedOutcome> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return HashMap::new(),
        Err(e) => {
            eprintln!("[seed] cannot read {}: {e}", path.display());
            return HashMap::new();
        }
    };
    match serde_json::from_str::<HashMap<String, SeedOutcome>>(&text) {
        Ok(map) => map,
        Err(e) => {
            eprintln!(
                "[seed] {} is not a seed-ending file ({e}); starting with no history",
                path.display()
            );
            HashMap::new()
        }
    }
}

/// Records one ending in memory and, when a file is configured, on disk. A failed write is
/// logged rather than swallowed: the ending still shows for this run, and the file is what
/// makes it survive the next one.
fn record_outcome(
    outcomes: &Arc<Mutex<HashMap<String, SeedOutcome>>>,
    path: &Arc<Mutex<Option<PathBuf>>>,
    infohash: &str,
    outcome: SeedOutcome,
) {
    let snapshot = {
        let mut map = lock_ok(outcomes);
        map.insert(infohash.to_string(), outcome);
        if map.len() > SEED_OUTCOMES_KEPT {
            let mut by_age: Vec<(String, String)> = map
                .iter()
                .map(|(k, v)| (k.clone(), v.stopped_at.clone()))
                .collect();
            by_age.sort_by(|a, b| a.1.cmp(&b.1));
            for (k, _) in by_age.into_iter().take(map.len() - SEED_OUTCOMES_KEPT) {
                map.remove(&k);
            }
        }
        map.clone()
    };
    let target = lock_ok(path).clone();
    if let Some(target) = target {
        let bytes = match serde_json::to_vec(&snapshot) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("[seed] cannot serialise seed endings: {e}");
                return;
            }
        };
        if let Err(e) = crate::durable::write_atomic(&target, &bytes) {
            eprintln!("[seed] cannot write {}: {e}", target.display());
        }
    }
}

/// When a seed stops on its own. Both limits are optional and both default to none: a
/// client that was told nothing about limits seeds until it is paused or removed. The
/// numbers come from the environment like the connection limits, and zero is never a
/// limit here either - it would stop every seed the moment it started.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SeedingRules {
    /// Stop once uploaded / torrent size reaches this. `None` = no ratio limit.
    pub ratio: Option<f64>,
    /// Stop once the seed has been up this many seconds. `None` = no time limit.
    pub time_limit_secs: Option<u64>,
}

impl SeedingRules {
    /// The picker's numbers as a rule: a ratio and a minute budget, normalised the way
    /// `seed_policy::normalize` normalises them (negatives and non-finite values are "off",
    /// not "unlimited", capped at 100.0x and one week), with the minutes carried into the
    /// seconds this type stores. Zero on both is a job with no rule, which is the default.
    pub fn from_item(ratio: Option<f64>, minutes: Option<i32>) -> SeedingRules {
        let (ratio, minutes) = crate::seed_policy::normalize(ratio, minutes);
        SeedingRules {
            ratio: if ratio > 0.0 { Some(ratio) } else { None },
            time_limit_secs: if minutes > 0 {
                Some(minutes as u64 * 60)
            } else {
                None
            },
        }
    }

    pub fn from_env() -> SeedingRules {
        SeedingRules {
            ratio: std::env::var("AFRAIM72_SEED_RATIO")
                .ok()
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|v| *v > 0.0),
            time_limit_secs: std::env::var("AFRAIM72_SEED_TIME_LIMIT")
                .ok()
                .and_then(|v| v.trim().parse::<u64>().ok())
                .filter(|v| *v > 0),
        }
    }

    /// Why this seed should stop now, if a limit has been reached. `uploaded` and `total`
    /// are the real byte counters; a torrent with no size has no ratio, so only the time
    /// limit can apply to it.
    pub fn stop_reason(&self, uploaded: u64, total: i64, elapsed: Duration) -> Option<String> {
        self.stop_limit(uploaded, total, elapsed)
            .map(|(_, reason)| reason)
    }

    /// The same check, naming which limit ended the seed: the interface says "stopped at
    /// the ratio" or "stopped at the time limit", and a reason string alone would have to
    /// be parsed to tell the two apart.
    pub fn stop_limit(
        &self,
        uploaded: u64,
        total: i64,
        elapsed: Duration,
    ) -> Option<(SeedStopKind, String)> {
        if let Some(limit) = self.ratio {
            if total > 0 {
                let ratio = uploaded as f64 / total as f64;
                if ratio >= limit {
                    return Some((
                        SeedStopKind::Ratio,
                        format!("ratio limit reached: {ratio:.2} of {limit:.2}"),
                    ));
                }
            }
        }
        if let Some(secs) = self.time_limit_secs {
            if elapsed >= Duration::from_secs(secs) {
                return Some((
                    SeedStopKind::Time,
                    format!(
                        "time limit reached: seeded {}s of {secs}s",
                        elapsed.as_secs()
                    ),
                ));
            }
        }
        None
    }
}

/// Automatic seeding is off unless it is asked for: `AFRAIM72_AUTO_SEED=1`.
fn auto_seed_from_env() -> bool {
    matches!(
        std::env::var("AFRAIM72_AUTO_SEED")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn positive_env(name: &str) -> Option<usize> {
    std::env::var(name)
        .ok()?
        .trim()
        .parse::<usize>()
        .ok()
        .filter(|n| *n > 0)
}

/// Why a connection was turned away, carried as a value so the reason reaches the log and the
/// job state instead of the connection just disappearing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SeedRefusal {
    Total {
        limit: usize,
    },
    PerAddress {
        limit: usize,
        open: usize,
        address: IpAddr,
    },
}

impl std::fmt::Display for SeedRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SeedRefusal::Total { limit } => write!(
                f,
                "this seeding job already serves its total of {limit} connections"
            ),
            SeedRefusal::PerAddress {
                limit,
                open,
                address,
            } => write!(
                f,
                "{open} connections are already open from {address}; the per-address limit is {limit}"
            ),
        }
    }
}

/// Admission control for one seeding listener: how many connections it is serving, in total
/// and per address, against the limits it was created with.
struct SeedAdmission {
    limits: SeedLimits,
    total: AtomicUsize,
    per_address: Mutex<HashMap<IpAddr, usize>>,
}

impl SeedAdmission {
    fn new(limits: SeedLimits) -> Arc<SeedAdmission> {
        Arc::new(SeedAdmission {
            limits,
            total: AtomicUsize::new(0),
            per_address: Mutex::new(HashMap::new()),
        })
    }

    /// Takes a slot for `peer`, or says why it cannot have one. The slot comes back when the
    /// permit is dropped, so a peer that disconnects frees it for the next one.
    fn admit(self: &Arc<Self>, peer: SocketAddr) -> Result<SeedPermit, SeedRefusal> {
        let address = peer.ip();
        let mut open = lock_ok(&self.per_address);
        let here = open.get(&address).copied().unwrap_or(0);
        if here >= self.limits.per_address {
            return Err(SeedRefusal::PerAddress {
                limit: self.limits.per_address,
                open: here,
                address,
            });
        }
        if self.total.load(Ordering::SeqCst) >= self.limits.total {
            return Err(SeedRefusal::Total {
                limit: self.limits.total,
            });
        }
        open.insert(address, here + 1);
        self.total.fetch_add(1, Ordering::SeqCst);
        Ok(SeedPermit {
            gate: Arc::clone(self),
            address,
        })
    }

    /// How many connections the gate is serving right now (tests read it; the job state
    /// carries the same number through the snapshot for the app).
    #[cfg(test)]
    fn open(&self) -> usize {
        self.total.load(Ordering::SeqCst)
    }
}

/// One admitted connection's slot; dropping it releases the slot.
struct SeedPermit {
    gate: Arc<SeedAdmission>,
    address: IpAddr,
}

impl Drop for SeedPermit {
    fn drop(&mut self) {
        self.gate.total.fetch_sub(1, Ordering::SeqCst);
        let mut open = lock_ok(&self.gate.per_address);
        match open.get_mut(&self.address) {
            Some(n) if *n > 1 => *n -= 1,
            _ => {
                open.remove(&self.address);
            }
        }
    }
}

/// Where a seeding job's verified bytes live: either the single-file layout
/// (original path, one `File::open` + seek) or the multi-file torrent root, whose
/// pieces are read across the layout's files via `torrent_files` (R5-TR-A-E).
enum SeedSource {
    SingleFile(PathBuf),
    MultiRoot(PathBuf),
}

/// Where a job's verified bytes are: one file, or a multi-file root. Every piece is
/// checked against the torrent hashes before the path is returned - a seed serves what
/// it can prove, whether a person asked for it or the download just finished.
fn seed_source_for(
    job: &Arc<Mutex<JobInner>>,
    id: &str,
    meta: &TorrentMeta,
) -> Result<SeedSource, String> {
    let source: SeedSource = if is_multi_file_layout(meta) {
        // R5-TR-A-E multi-file seed: verify from the layout on disk.
        // R5-TR-A-F (challenges C3/C4/N2): the root candidate uses the SAME
        // refusal-based safe_join policy as the download flush, built PURELY.
        let root = {
            let g = lock_ok(job);
            match g.file_path.clone().filter(|p| p.exists()) {
                Some(p) => p,
                None => {
                    let candidate = safe_join(&g.folder, &meta.name)?;
                    if candidate.exists() {
                        candidate
                    } else {
                        return Err(format!(
                            "torrent job {id}: no file on disk at {} to seed",
                            candidate.display()
                        ));
                    }
                }
            }
        };
        let check = check_pieces_on_disk_multi(meta, &root)?;
        if let Some(k) = check.first_bad {
            let a = k as i64 * meta.piece_length as i64;
            let b = ((k + 1) as i64 * meta.piece_length as i64).min(meta.total_size);
            return Err(format!(
                    "torrent job {id}: piece {k} failed SHA-1 verification (bytes {a}..{b}); refusing to seed data that does not match the torrent"
                ));
        }
        SeedSource::MultiRoot(root)
    } else {
        let path = {
            let g = lock_ok(job);
            match g.file_path.clone().filter(|p| p.exists()) {
                Some(p) => p,
                None => {
                    let candidate = g.folder.join(
                        crate::download_names::sanitize(&meta.files[0].name)
                            .unwrap_or_else(|| "download.bin".into()),
                    );
                    if candidate.exists() {
                        candidate
                    } else {
                        return Err(format!(
                            "torrent job {id}: no file on disk at {} to seed",
                            candidate.display()
                        ));
                    }
                }
            }
        };
        let data = std::fs::read(&path)
            .map_err(|e| format!("torrent job {id}: cannot read {}: {e}", path.display()))?;
        if data.len() as i64 > meta.total_size {
            return Err(format!(
                    "torrent job {id}: file at {} is {} bytes but the torrent totals {} bytes; refusing to seed",
                    path.display(),
                    data.len(),
                    meta.total_size
                ));
        }
        let check = check_pieces_on_disk(meta, &data)?;
        if let Some(k) = check.first_bad {
            let a = k as i64 * meta.piece_length as i64;
            let b = ((k + 1) as i64 * meta.piece_length as i64).min(meta.total_size);
            return Err(format!(
                    "torrent job {id}: piece {k} failed SHA-1 verification (bytes {a}..{b}); refusing to seed data that does not match the torrent"
                ));
        }
        SeedSource::SingleFile(path)
    };

    Ok(source)
}

/// Everything a job thread needs to start a seed on its own: the same policy objects the
/// manager's explicit `seed()` uses, so an automatic seed is not a different kind of seed.
#[derive(Clone)]
struct SeedCtx {
    crypto: crate::torrent_wire::PeerCrypto,
    lsd: LsdServe,
    limits: Arc<Mutex<SeedLimits>>,
    rules: Arc<Mutex<SeedingRules>>,
    /// Where a seed this run started on its own records how it ended.
    outcomes: Arc<Mutex<HashMap<String, SeedOutcome>>>,
    outcome_path: Arc<Mutex<Option<PathBuf>>>,
    auto: bool,
    /// BEP 16 for a seed this run starts on its own: the mode is read when the worker is
    /// spawned, so an automatic seed obeys what was set at that moment.
    super_seed: bool,
}

fn publish_to_job(job: &Arc<Mutex<JobInner>>, ev: AppEvent) {
    let evs = lock_ok(job).events.clone();
    if let Some(e) = evs {
        e.publish(ev);
    }
}

/// One address per peer, whatever family it arrived on. A dual-stack socket reports an
/// IPv4 peer as `::ffff:a.b.c.d`; counting that as a second address would let one host
/// hold two slots and slip past the per-address limit, so it is mapped back first.
fn plain_address(addr: SocketAddr) -> SocketAddr {
    match addr {
        SocketAddr::V6(v6) => match v6.ip().to_ipv4_mapped() {
            Some(v4) => SocketAddr::from((v4, v6.port())),
            None => addr,
        },
        _ => addr,
    }
}

/// The seeding listener: one dual-stack socket when the system allows it, so an IPv6 peer
/// reaches the same seed as an IPv4 one. `IPV6_V6ONLY` is cleared explicitly rather than
/// left to the kernel default; if that is refused the IPv4 listener is used and the run
/// says which one it got, because a test has to know what it measured.
#[cfg(unix)]
fn bind_seed_listener() -> Result<(TcpListener, &'static str), String> {
    use std::os::unix::io::FromRawFd as _;

    // SAFETY: plain libc calls on a socket this function owns. The fd is closed on every
    // error path and handed to a TcpListener (which owns it) on success.
    unsafe {
        let fd = libc::socket(libc::AF_INET6, libc::SOCK_STREAM, 0);
        if fd >= 0 {
            let zero: libc::c_int = 0;
            let dual = libc::setsockopt(
                fd,
                libc::IPPROTO_IPV6,
                libc::IPV6_V6ONLY,
                &zero as *const libc::c_int as *const libc::c_void,
                std::mem::size_of::<libc::c_int>() as libc::socklen_t,
            ) == 0;
            if dual {
                let mut addr: libc::sockaddr_in6 = std::mem::zeroed();
                addr.sin6_family = libc::AF_INET6 as libc::sa_family_t;
                addr.sin6_port = 0;
                addr.sin6_addr = std::mem::zeroed();
                let bound = libc::bind(
                    fd,
                    &addr as *const libc::sockaddr_in6 as *const libc::sockaddr,
                    std::mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t,
                ) == 0;
                if bound && libc::listen(fd, 128) == 0 {
                    return Ok((TcpListener::from_raw_fd(fd), "dual-stack [::]"));
                }
            }
            libc::close(fd);
        }
    }
    let listener = TcpListener::bind("0.0.0.0:0")
        .map_err(|e| format!("no dual-stack listener, and the IPv4 bind failed too: {e}"))?;
    Ok((listener, "ipv4 only"))
}

#[cfg(not(unix))]
fn bind_seed_listener() -> Result<(TcpListener, &'static str), String> {
    let listener = TcpListener::bind("0.0.0.0:0")
        .map_err(|e| format!("cannot bind a seeding listener: {e}"))?;
    Ok((listener, "ipv4 only"))
}

/// Starts the seeding listener for a job whose data has already been verified: state,
/// a fresh announce, the BEP 14 announcer, and the seed thread with the limits it must
/// obey. Both the explicit `seed()` and automatic seeding go through here, so a seed
/// started either way is the same seed.
#[allow(clippy::too_many_arguments)]
fn start_seed_run(
    job: &Arc<Mutex<JobInner>>,
    id: &str,
    meta: TorrentMeta,
    source: SeedSource,
    gen: u64,
    crypto: crate::torrent_wire::PeerCrypto,
    super_seed: bool,
    lsd: &LsdServe,
    limits: SeedLimits,
    rules: &Arc<Mutex<SeedingRules>>,
    outcomes: &Arc<Mutex<HashMap<String, SeedOutcome>>>,
    outcome_path: &Arc<Mutex<Option<PathBuf>>>,
) -> Result<u16, String> {
    let (listener, listener_kind) = bind_seed_listener()
        .map_err(|e| format!("torrent job {id}: cannot bind a seeding listener: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("torrent job {id}: cannot read the seeding port: {e}"))?
        .port();
    let seed_cancel = Arc::new(AtomicBool::new(false));
    {
        let mut g = lock_ok(job);
        if g.generation != gen {
            seed_cancel.store(true, Ordering::SeqCst);
            return Err(format!(
                "torrent job {id} changed while preparing the seed; try again"
            ));
        }
        g.seed_cancel = seed_cancel.clone();
        g.listen_port = Some(port);
        g.state = ST_SEEDING.to_string();
        g.error = None;
        g.last_activity = Some(now_rfc3339());
        g.seed_started = Some(Instant::now());
        g.seed_elapsed_secs = 0;
        g.seed_stop_reason = None;
        g.seed_stopped_by = None;
        g.seed_listener = Some(listener_kind.to_string());
        g.super_seed = super_seed;
    }
    // fresh announce as a seed: left = 0, real port, real uploaded counter
    announce_round(job, "started", 0, port, 5000, gen);
    // BEP 14: say we are here, now and every five minutes, so a peer on the same network
    // finds us with no tracker and no DHT in the way. The announcer lives exactly as long
    // as this seed does.
    if let Some(lsd) = lock_ok(lsd).clone() {
        let announcer = Arc::clone(&lsd);
        let infohash = meta.infohash.clone();
        let stop = seed_cancel.clone();
        let _ = std::thread::Builder::new()
            .name(format!("torrent-lsd-{id}"))
            .spawn(move || crate::torrent_lsd::announce_forever(announcer, port, infohash, stop));
    }
    let uploaded = { lock_ok(job).uploaded_bytes.clone() };
    let seed_job = job.clone();
    // the seeding side answers with the policy the run started with: a peer that cannot
    // encrypt is refused when this says require, and an encrypted one is refused when it
    // says off
    let admission = SeedAdmission::new(limits);
    let rules = Arc::clone(rules);
    let outcomes = Arc::clone(outcomes);
    let outcome_path = Arc::clone(outcome_path);
    // BEP 16 hands out the scarcest piece first, and "scarcest" is a fact about the whole
    // run, not about one connection: the ledger is created once here and shared by every
    // peer thread this seed will serve.
    let ledger = crate::torrent_superseed::CopyLedger::new(meta.pieces.len());
    if super_seed {
        // the run keeps its ledger where a report can read it: which pieces went out, and how
        // many times each one
        let mut g = lock_ok(job);
        g.super_seed_ledger = Some(Arc::clone(&ledger));
    }
    std::thread::Builder::new()
        .name(format!("torrent-seed-{id}"))
        .spawn(move || {
            seed_thread(
                seed_job,
                listener,
                meta,
                source,
                seed_cancel,
                uploaded,
                gen,
                crypto,
                super_seed,
                ledger,
                admission,
                rules,
                outcomes,
                outcome_path,
            )
        })
        .map_err(|e| format!("torrent job {id}: cannot spawn the seeding thread: {e}"))?;
    eprintln!("[seed] {id} listening {listener_kind} on port {port}");
    publish_to_job(
        job,
        AppEvent::ItemStateChanged {
            id: id.to_string(),
            state: ST_SEEDING.to_string(),
        },
    );
    Ok(port)
}

/// Seeding loop: accept leech connections and serve verified pieces; re-announce
/// periodically with the real uploaded counter so trackers keep the seed listed.
#[allow(clippy::too_many_arguments)]
fn seed_thread(
    job: Arc<Mutex<JobInner>>,
    listener: TcpListener,
    meta: TorrentMeta,
    source: SeedSource,
    cancel: Arc<AtomicBool>,
    uploaded: Arc<AtomicU64>,
    gen: u64,
    crypto: crate::torrent_wire::PeerCrypto,
    super_seed: bool,
    ledger: Arc<crate::torrent_superseed::CopyLedger>,
    admission: Arc<SeedAdmission>,
    rules: Arc<Mutex<SeedingRules>>,
    outcomes: Arc<Mutex<HashMap<String, SeedOutcome>>>,
    outcome_path: Arc<Mutex<Option<PathBuf>>>,
) {
    let _ = listener.set_nonblocking(true);
    // the peer threads carry the listener's port in their name, which is how a run can be
    // asked how many connections it is actually serving without guessing from memory
    let listen_port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let mut last_announce = Instant::now();
    loop {
        if cancel.load(Ordering::SeqCst) {
            return;
        }
        // Seeding limits are about how much we have served and how long we have been up,
        // not about the listener, so they are checked every pass - and the rules are read
        // fresh each time, so a change reaches a seed that is already running.
        {
            let started = { lock_ok(&job).seed_started };
            if let Some(started) = started {
                let rules_now = *lock_ok(&rules);
                let up = uploaded.load(Ordering::SeqCst);
                if let Some((kind, reason)) =
                    rules_now.stop_limit(up, meta.total_size, started.elapsed())
                {
                    let (infohash, seconds, evs, id) = {
                        let mut g = lock_ok(&job);
                        g.state = ST_SEEDED.to_string();
                        g.seed_stop_reason = Some(reason.clone());
                        g.seed_stopped_by = Some(kind.as_str().to_string());
                        // the seed is over: freeze the clock at the run it actually had
                        g.seed_elapsed_secs = started.elapsed().as_secs() as i64;
                        g.seed_started = None;
                        g.last_activity = Some(now_rfc3339());
                        (
                            g.infohash.clone(),
                            g.seed_elapsed_secs as u64,
                            g.events.clone(),
                            g.id.clone(),
                        )
                    };
                    cancel.store(true, Ordering::SeqCst);
                    record_outcome(
                        &outcomes,
                        &outcome_path,
                        &infohash,
                        SeedOutcome {
                            stopped_by: kind.as_str().to_string(),
                            reason: Some(reason.clone()),
                            uploaded_bytes: up,
                            seed_seconds: seconds,
                            stopped_at: now_rfc3339(),
                        },
                    );
                    eprintln!("[seed] stopped: {reason}");
                    if let Some(e) = evs {
                        e.publish(AppEvent::ItemStateChanged {
                            id,
                            state: ST_SEEDED.to_string(),
                        });
                    }
                    return;
                }
            }
        }
        let outcome = listener.accept();
        // only pause when there was nothing to accept: sleeping after every connection made
        // the listener take about six connections a second, which is a queue, not a limit
        let accepted = outcome.is_ok();
        match outcome {
            Ok((stream, addr)) => match admission.admit(plain_address(addr)) {
                Ok(permit) => {
                    let meta = meta.clone();
                    let source = match &source {
                        SeedSource::SingleFile(p) => SeedSource::SingleFile(p.clone()),
                        SeedSource::MultiRoot(p) => SeedSource::MultiRoot(p.clone()),
                    };
                    let serve = SeedServe {
                        uploaded: Arc::clone(&uploaded),
                        crypto,
                        super_seed,
                        ledger: Arc::clone(&ledger),
                        job: Arc::clone(&job),
                    };
                    let spawned = std::thread::Builder::new()
                        .name(format!("seedpeer-{listen_port}"))
                        .spawn(move || {
                            let _permit = permit;
                            serve_seed_connection(stream, &meta, &source, &serve)
                        });
                    if spawned.is_err() {
                        let mut g = lock_ok(&job);
                        g.seed_refused += 1;
                        g.seed_last_refusal =
                            Some("the peer thread could not be started".to_string());
                    }
                }
                Err(refusal) => {
                    // admission first: a connection that cannot be served is closed here,
                    // with its reason recorded, instead of spawning a thread to find that out
                    let reason = refusal.to_string();
                    eprintln!("[seed] refused {addr}: {reason}");
                    {
                        let mut g = lock_ok(&job);
                        g.seed_refused += 1;
                        g.seed_last_refusal = Some(reason);
                    }
                    // close it now: a refused peer learns immediately instead of waiting for
                    // a handshake that will never come
                    let _ = stream.shutdown(std::net::Shutdown::Both);
                    drop(stream);
                }
            },
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return, // listener is dead: stop seeding instead of pretending
        }
        let interval = { lock_ok(&job).announce_interval.unwrap_or(30).max(5) } as u64;
        if last_announce.elapsed() >= Duration::from_secs(interval) {
            last_announce = Instant::now();
            let port = { lock_ok(&job).listen_port.unwrap_or(0) };
            announce_round(&job, "", 0, port, 5000, gen);
        }
        if !accepted {
            std::thread::sleep(Duration::from_millis(150));
        }
    }
}

/// Everything one seeding connection needs that is not the torrent itself: where uploaded
/// bytes are counted, which crypto policy the run started with, and — for BEP 16 — the mode,
/// the run-wide copy ledger and the job the counters land in.
#[derive(Clone)]
struct SeedServe {
    uploaded: Arc<AtomicU64>,
    crypto: crate::torrent_wire::PeerCrypto,
    super_seed: bool,
    ledger: Arc<crate::torrent_superseed::CopyLedger>,
    job: Arc<Mutex<JobInner>>,
}

/// Records one piece put on the table by a super-seed run.
fn record_super_seed_offer(serve: &SeedServe) {
    let mut g = lock_ok(&serve.job);
    g.super_seed_offers = g.super_seed_offers.saturating_add(1);
}

/// Records one request refused for asking for a piece that was not offered.
fn record_super_seed_refusal(serve: &SeedServe) {
    let mut g = lock_ok(&serve.job);
    g.super_seed_refusals = g.super_seed_refusals.saturating_add(1);
}

/// One seeding connection: BT handshake (echo check), unchoke, then real piece
/// replies read from the verified file(s). Single-file jobs read the one file with
/// `seek` exactly as before; multi-file jobs read each requested range across the
/// file layout via `torrent_files::read_global_range` — a block that spans the
/// alpha/beta boundary is assembled from BOTH files, in global byte order.
/// Invalid requests drop the connection.
fn serve_seed_connection(
    mut stream: TcpStream,
    meta: &TorrentMeta,
    source: &SeedSource,
    serve: &SeedServe,
) {
    use crate::torrent_wire::PeerCrypto;
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    // BEP 8: an encrypted connection opens with a byte that may be anything, so 0x13 (the
    // plaintext handshake's length prefix) is the only unambiguous marker there is. peek()
    // rather than read(): the byte belongs to whichever handshake follows.
    let mut head = [0u8; 96];
    let seen = match stream.peek(&mut head) {
        Ok(0) => return,
        Ok(n) => n,
        Err(_) => return,
    };
    if std::env::var_os("AFRAIM72_TORRENT_DIAL_LOG").is_some() {
        eprintln!("[seed] first {seen} bytes: {}", hex::encode(&head[..seen]));
    }
    let encrypted = head[0] != 19;
    if std::env::var_os("AFRAIM72_TORRENT_DIAL_LOG").is_some() {
        eprintln!(
            "[seed] inbound first byte {:#04x} -> {}",
            head[0],
            if encrypted { "mse" } else { "plaintext" }
        );
    }
    let crypto = serve.crypto;
    if !encrypted {
        // a peer that will not encrypt is refused when the policy requires encryption:
        // "we encrypt" and "we refuse plaintext" are two different promises
        if crypto == PeerCrypto::RequireEncrypted {
            return;
        }
        serve_seed_stream(&mut stream, meta, source, serve);
        return;
    }
    if crypto == PeerCrypto::Off {
        if std::env::var_os("AFRAIM72_TORRENT_DIAL_LOG").is_some() {
            eprintln!("[seed] peer opened an encrypted handshake and the policy is off");
        }
        return; // the peer wants encryption and the policy forbids it
    }
    let mut infohash = [0u8; 20];
    match hex::decode(&meta.infohash) {
        Ok(raw) if raw.len() == 20 => infohash.copy_from_slice(&raw),
        _ => return,
    }
    // the handshake names the torrent inside the encryption, so this is also the check that
    // the peer asked for something we seed at all
    match crate::torrent_mse::accept(stream, &[infohash], crate::torrent_mse::CRYPTO_PROVIDE_ALL) {
        Ok((mut mse, matched)) if matched == infohash => {
            if std::env::var_os("AFRAIM72_TORRENT_DIAL_LOG").is_some() {
                eprintln!("[seed] mse handshake complete, serving encrypted");
            }
            serve_seed_stream(&mut mse, meta, source, serve);
        }
        Ok((_, other)) => {
            if std::env::var_os("AFRAIM72_TORRENT_DIAL_LOG").is_some() {
                eprintln!(
                    "[seed] mse handshake named infohash {} which is not ours",
                    hex::encode(other)
                );
            }
        }
        Err(error) => {
            if std::env::var_os("AFRAIM72_TORRENT_DIAL_LOG").is_some() {
                eprintln!("[seed] mse handshake failed: {error}");
            }
        }
    }
}

/// The seeding conversation itself, over whichever stream won the handshake: plaintext TCP
/// or an MSE session. Everything below the handshake is identical, which is the point.
fn serve_seed_stream<S: std::io::Read + std::io::Write>(
    stream: &mut S,
    meta: &TorrentMeta,
    source: &SeedSource,
    serve: &SeedServe,
) {
    let mut hs = [0u8; 68];
    if stream.read_exact(&mut hs).is_err() {
        return;
    }
    if &hs[1..20] != torrent_wire::PROTOCOL {
        return;
    }
    if hex::encode(&hs[28..48]).to_ascii_lowercase() != meta.infohash {
        return; // wrong torrent: drop instead of serving bytes we cannot verify
    }
    let mut reply =
        match torrent_wire::handshake_bytes(&meta.infohash, &torrent_wire::local_peer_id()) {
            Ok(r) => r,
            Err(_) => return,
        };
    reply[25] |= 0x10; // extension-protocol bit (BEP 10)
    if stream.write_all(&reply).is_err() {
        return;
    }
    let pieces = meta.pieces.len();
    let piece_len = meta.piece_length.max(1) as usize;
    // BEP 16: a super-seeder advertises nothing and names one piece at a time. Everything
    // else about the connection is identical, which is why the mode is one branch here
    // rather than a second protocol.
    let mut superseed = if serve.super_seed {
        Some(crate::torrent_superseed::SuperSeeder::new(
            pieces,
            piece_len,
            meta.total_size.max(0) as usize,
            Arc::clone(&serve.ledger),
        ))
    } else {
        None
    };
    // BEP 3: a peer that has pieces announces them with a bitfield immediately after the
    // handshake. libtorrent 2.1 never becomes interested without one, so it never sends a
    // request and the swarm stalls; our own client asked anyway, which hid this. In
    // super-seed mode the bitfield is all zeros on purpose: the pieces are ours to hand
    // out one at a time, and a full bitfield would invite a request for any of them.
    let mut bits = vec![0u8; pieces.div_ceil(8)];
    if superseed.is_none() {
        for k in 0..pieces {
            bits[k / 8] |= 1 << (7 - (k % 8));
        }
    }
    if stream
        .write_all(&torrent_wire::message_bytes(5, &bits))
        .is_err()
    {
        return;
    }
    if let Some(s) = superseed.as_mut() {
        if let Some(first) = s.next_offer() {
            // the one piece on the table, named by a HAVE: a zeroed bitfield plus a single
            // HAVE is exactly what BEP 16 asks for, and it is what a peer can act on
            if stream
                .write_all(&torrent_wire::message_bytes(4, &first.to_be_bytes()))
                .is_err()
            {
                return;
            }
            record_super_seed_offer(serve);
        }
    }
    if stream
        .write_all(&torrent_wire::message_bytes(1, &[]))
        .is_err()
    {
        return; // unchoke
    }
    // single-file jobs: the file is opened up-front exactly as before; multi-file
    // jobs read through the mapping per request instead
    let mut single = match source {
        SeedSource::SingleFile(path) => match std::fs::File::open(path) {
            Ok(f) => Some(f),
            Err(_) => return, // the file vanished: refuse to serve instead of guessing
        },
        SeedSource::MultiRoot(_) => None,
    };
    for _ in 0..65536 {
        let mut lb = [0u8; 4];
        if stream.read_exact(&mut lb).is_err() {
            return;
        }
        let len = u32::from_be_bytes(lb) as usize;
        if len == 0 {
            continue; // keep-alive
        }
        let mut body = vec![0u8; len];
        if stream.read_exact(&mut body).is_err() {
            return;
        }
        match body[0] {
            4 if body.len() >= 5 => {
                // the peer's HAVE: it holds this piece now, so it is not ours to give it
                if let Some(s) = superseed.as_mut() {
                    let index = u32::from_be_bytes([body[1], body[2], body[3], body[4]]);
                    s.on_peer_have(index);
                }
            }
            5 if body.len() > 1 => {
                // a peer that arrives holding pieces keeps them: they are never offered back
                if let Some(s) = superseed.as_mut() {
                    s.on_peer_bitfield(&body[1..]);
                }
            }
            6 if body.len() >= 13 => {
                let index = u32::from_be_bytes([body[1], body[2], body[3], body[4]]) as usize;
                let begin = u32::from_be_bytes([body[5], body[6], body[7], body[8]]) as usize;
                let length = u32::from_be_bytes([body[9], body[10], body[11], body[12]]) as usize;
                if let Some(s) = superseed.as_mut() {
                    // BEP 16: only the piece on the table may be served. Anything else is a
                    // peer asking for what it was not given, and the answer is a choke, not
                    // a piece — that refusal is the whole point of the mode.
                    if s.on_request(index as u32) == crate::torrent_superseed::Verdict::Refuse {
                        record_super_seed_refusal(serve);
                        eprintln!(
                            "[superseed] choked a peer that asked for piece {index}, which was \
                             not on the table"
                        );
                        let _ = stream.write_all(&torrent_wire::message_bytes(0, &[]));
                        return;
                    }
                }
                let offset = index * piece_len + begin;
                if length == 0 || offset + length > meta.total_size.max(0) as usize {
                    return; // invalid request: close instead of serving wrong bytes
                }
                let block = if let Some(f) = single.as_mut() {
                    let mut block = vec![0u8; length];
                    if f.seek(SeekFrom::Start(offset as u64)).is_err() {
                        return;
                    }
                    if f.read_exact(&mut block).is_err() {
                        return;
                    }
                    block
                } else if let SeedSource::MultiRoot(root) = source {
                    match read_global_range(meta, root, offset as u64, length) {
                        Ok(b) => b,
                        // a file vanished mid-seed: refuse to serve instead of guessing
                        Err(_) => return,
                    }
                } else {
                    return;
                };
                serve.uploaded.fetch_add(length as u64, Ordering::SeqCst);
                let mut msg = Vec::with_capacity(9 + length);
                msg.extend_from_slice(&body[1..9]); // index + begin, already big-endian
                msg.extend_from_slice(&block);
                if stream
                    .write_all(&torrent_wire::message_bytes(7, &msg))
                    .is_err()
                {
                    return;
                }
                if let Some(s) = superseed.as_mut() {
                    if s.on_served(index as u32, begin, length) {
                        // the piece is complete: the next one may go on the table. The offer
                        // moves on delivery, not on the peer's HAVE, because clients that
                        // never send HAVE exist (ours is one) and a seeder that waits for a
                        // message the peer never sends stalls the swarm.
                        if let Some(next) = s.next_offer() {
                            if stream
                                .write_all(&torrent_wire::message_bytes(4, &next.to_be_bytes()))
                                .is_err()
                            {
                                return;
                            }
                            record_super_seed_offer(serve);
                        }
                    }
                }
            }
            20 => {
                // extension traffic: the raw info-dict bytes are not retained, so we
                // do not advertise or serve metadata — silence, not a fake answer
            }
            _ => {} // interested / have / keep-alive: nothing to answer
        }
    }
}

/// Loopback fixtures shared by the torrent_manager tests and the browser_api live
/// bridge session test (real TCP: tracker HTTP + seeder BT wire). Kept beside the
/// manager so both surfaces test against the identical bytes and behavior.
#[cfg(test)]
pub(crate) mod live_fixtures {
    use crate::torrent_meta::{BValue, TorrentMeta};
    use sha1::{Digest as _, Sha1};
    use std::io::{Read as _, Write as _};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    /// The counterpart proofs all need the loopback interface and a core to themselves, and a
    /// CI runner has two. Running the libtorrent proof beside the web-seed proof starved the
    /// web-seed download: it sat in `Downloading` for its whole 120 s deadline while libtorrent
    /// hashed on the other core, twice in a row on 10 Dec. One at a time is the honest fix; a
    /// longer deadline would only hide the starvation.
    pub(crate) fn long_counterpart_guard() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    // ───────────────────────────── loopback fixtures ─────────────────────────────

    /// Deterministic pseudo-random payload (xorshift64), stable across runs.
    pub fn fixture_payload(total: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(total);
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        for _ in 0..total {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            out.push(x as u8);
        }
        out
    }

    pub struct FixtureTorrent {
        pub meta: TorrentMeta,
        /// The full .torrent document bytes (info + announce-list) as encoded above.
        pub doc: Vec<u8>,
        pub info_bytes: Vec<u8>,
        pub payload: Vec<u8>,
        pub piece_len: usize,
    }

    /// Hand-built single-file torrent: `name`, 16384-byte pieces of deterministic
    /// pseudo-random data, real SHA-1 piece hashes, trackers in tier order.
    pub fn build_fixture(name: &str, trackers: &[String]) -> FixtureTorrent {
        build_fixture_sized(name, 32768, 16384, trackers)
    }

    /// The same document with the size and the piece length chosen by the caller. Used where
    /// the NUMBER of pieces is the subject: a super-seed hands out one piece at a time, which
    /// a two-piece torrent cannot show.
    pub fn build_fixture_sized(
        name: &str,
        total: usize,
        piece_len: usize,
        trackers: &[String],
    ) -> FixtureTorrent {
        let payload = fixture_payload(total);
        let mut piece_hashes = Vec::new();
        for chunk in payload.chunks(piece_len) {
            let d = Sha1::digest(chunk);
            piece_hashes.extend_from_slice(d.as_slice());
        }
        let info = BValue::Dict(vec![
            (b"length".to_vec(), BValue::Int(payload.len() as i64)),
            (b"name".to_vec(), BValue::Bytes(name.as_bytes().to_vec())),
            (b"piece length".to_vec(), BValue::Int(piece_len as i64)),
            (b"pieces".to_vec(), BValue::Bytes(piece_hashes)),
        ]);
        let mut root = vec![(b"info".to_vec(), info.clone())];
        if !trackers.is_empty() {
            root.push((
                b"announce-list".to_vec(),
                BValue::List(
                    trackers
                        .iter()
                        .map(|t| BValue::List(vec![BValue::Bytes(t.as_bytes().to_vec())]))
                        .collect(),
                ),
            ));
        }
        let doc = crate::torrent_meta::encode(&BValue::Dict(root));
        let meta = crate::torrent_meta::from_bytes(&doc).expect("fixture torrent parses");
        let info_bytes = crate::torrent_meta::encode(&info);
        assert_eq!(
            hex::encode(Sha1::digest(&info_bytes)),
            meta.infohash,
            "fixture info bytes must hash to the infohash"
        );
        FixtureTorrent {
            meta,
            doc,
            info_bytes,
            payload,
            piece_len,
        }
    }

    /// Hand-built single-file torrent whose `announce-list` is the given tiers verbatim:
    /// each inner vector is one tier, so the document's grouping reaches the parser.
    pub fn build_fixture_tiers(name: &str, tiers: &[Vec<String>]) -> FixtureTorrent {
        let mut fx = build_fixture(name, &[]);
        let info = crate::torrent_meta::parse(&fx.info_bytes).expect("info dict parses");
        fx.doc = crate::torrent_meta::encode(&BValue::Dict(vec![
            (b"info".to_vec(), info),
            (
                b"announce-list".to_vec(),
                BValue::List(
                    tiers
                        .iter()
                        .map(|tier| {
                            BValue::List(
                                tier.iter()
                                    .map(|t| BValue::Bytes(t.as_bytes().to_vec()))
                                    .collect(),
                            )
                        })
                        .collect(),
                ),
            ),
        ]));
        fx.meta = crate::torrent_meta::from_bytes(&fx.doc).expect("tiered document parses");
        fx
    }

    /// A single-file fixture whose document also carries a BEP 19 `url-list`.
    pub fn build_web_seed_fixture(name: &str, seed: &str) -> FixtureTorrent {
        let mut fx = build_fixture(name, &[]);
        let info = crate::torrent_meta::parse(&fx.info_bytes).expect("info dict parses");
        fx.doc = crate::torrent_meta::encode(&BValue::Dict(vec![
            (b"info".to_vec(), info),
            (
                b"url-list".to_vec(),
                BValue::Bytes(seed.as_bytes().to_vec()),
            ),
        ]));
        fx.meta = crate::torrent_meta::from_bytes(&fx.doc).expect("web seed document parses");
        assert_eq!(
            fx.meta.web_seeds,
            vec![seed.to_string()],
            "the parser must carry the url-list root"
        );
        fx
    }

    /// Loopback HTTP file server: serves `/<name>` with real Range support, the
    /// BEP 19 shape a web seed must answer.
    fn start_payload_server(name: String, payload: Vec<u8>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let payload = Arc::new(payload);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let payload = payload.clone();
                let name = name.clone();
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
                    if path != format!("/{name}") {
                        let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        return;
                    }
                    let spec = range.trim_start_matches("bytes=").to_string();
                    let (a, b) = match spec.split_once('-') {
                        Some((a, b)) => (a.parse::<u64>().unwrap_or(0), b.parse::<u64>().ok()),
                        None => (0, None),
                    };
                    let total = payload.len() as u64;
                    let end = b
                        .unwrap_or(total.saturating_sub(1))
                        .min(total.saturating_sub(1));
                    if a > end {
                        return;
                    }
                    let part = &payload[a as usize..=end as usize];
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

    /// BEP 19 end to end: a torrent carrying `url-list` and NO tracker at all must
    /// finish from its web seed alone, byte-exact, with zero peers.
    /// The DHT switch is a real control too, and its default is the product's behaviour.
    #[test]
    fn the_dht_switch_defaults_on_and_can_be_turned_off_per_manager() {
        let mgr = crate::torrent_manager::TorrentManager::new(1);
        assert!(
            mgr.dht_lookup_enabled(),
            "the product default stays as it was: the job path may ask the DHT"
        );
        mgr.set_dht_lookup(false);
        assert!(!mgr.dht_lookup_enabled());
        // a different switch: serving others is not the same knob as asking
        assert!(mgr.dht_serving(), "the serving default did not move");
        mgr.set_dht_lookup(true);
        assert!(mgr.dht_lookup_enabled());
    }

    /// The opt-out is a real control on the manager: with it set, the job path does not open
    /// a local-discovery socket, and the default (no call at all) is unchanged.
    #[test]
    fn a_manager_can_be_kept_out_of_local_discovery_and_the_default_is_unchanged() {
        let mgr = crate::torrent_manager::TorrentManager::new(1);
        assert!(
            mgr.local_discovery_enabled(),
            "the product default stays as it was: the job path may start LSD"
        );
        mgr.set_local_discovery(false);
        assert!(!mgr.local_discovery_enabled());
        mgr.ensure_lsd();
        assert!(
            !mgr.lsd_running(),
            "an opted-out manager must not open the socket on the job path"
        );
        mgr.set_local_discovery(true);
        assert!(mgr.local_discovery_enabled());
    }

    #[test]
    fn a_web_seeded_torrent_completes_with_no_peers_and_no_tracker() {
        let _serial = long_counterpart_guard();
        let name = "webseed-fixture.bin";
        let fx0 = build_fixture(name, &[]);
        let payload = fx0.payload.clone();
        let base = start_payload_server(name.to_string(), payload.clone());
        let fx = build_web_seed_fixture(name, &base);
        let dir = std::env::temp_dir().join(format!("a72-webseed-job-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mgr = crate::torrent_manager::TorrentManager::new(4);
        // this test claims "no peers and no tracker": a peer found over the local network
        // would make that claim false, so this manager neither announces nor listens on LSD
        mgr.set_local_discovery(false);
        // and the DHT: a peer it returned would suppress the web seed (and make the
        // "no peers" claim false), so this manager asks nobody
        mgr.set_dht_lookup(false);
        // whatever the engine says about this job, keep it: a stall that reports "0 bytes"
        // without the engine's own reason is a symptom, not a measurement
        let events = std::sync::Arc::new(crate::app_events::AppEvents::default());
        mgr.set_events(std::sync::Arc::clone(&events));
        let rx = events.subscribe();
        let mut said: Vec<String> = Vec::new();
        let id = mgr.add_from_bytes(&fx.doc, &dir.to_string_lossy()).unwrap();
        let started = std::time::Instant::now();
        // A slow machine is not a failure: the test fails when the transfer stops making
        // progress, not when the clock runs out. A stall is the thing worth failing on, and
        // it says how many bytes arrived and how long it waited.
        let outer = started + Duration::from_secs(300);
        let stall = Duration::from_secs(30);
        let mut last_bytes: i64 = -1;
        let mut last_change = started;
        while std::time::Instant::now() < outer {
            while let Ok(ev) = rx.try_recv() {
                if let crate::app_events::AppEvent::Message { text } = ev {
                    said.push(text);
                }
            }
            if let Some(d) = mgr.details(&id) {
                if d.state == crate::torrent_manager::ST_COMPLETED
                    || d.state == crate::torrent_manager::ST_FAILED
                {
                    break;
                }
                if d.downloaded_bytes != last_bytes {
                    last_bytes = d.downloaded_bytes;
                    last_change = std::time::Instant::now();
                } else if last_change.elapsed() > stall {
                    panic!(
                        "no progress for {:.1}s: {} of {} bytes arrived in {:.1}s, error: {:?}, the engine said: {:?}",
                        last_change.elapsed().as_secs_f64(),
                        last_bytes.max(0),
                        payload.len(),
                        started.elapsed().as_secs_f64(),
                        d.error,
                        said
                    );
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let d = mgr.details(&id).unwrap();
        assert_eq!(
            d.state,
            crate::torrent_manager::ST_COMPLETED,
            "after {:.1}s of waiting ({} of {} bytes), error: {:?}, the engine said: {:?}",
            started.elapsed().as_secs_f64(),
            d.downloaded_bytes,
            payload.len(),
            d.error,
            said
        );
        assert_eq!(d.peers_known, 0, "no peer ever took part");
        assert!(
            !mgr.dht_node_running(),
            "the DHT was never asked, so no serving node was started for this job"
        );
        let file = dir.join(name);
        assert_eq!(std::fs::read(&file).unwrap(), payload, "byte-exact");
        let _ = std::fs::remove_dir_all(&dir);
    }

    pub struct LoopTracker {
        pub url: String,
    }

    /// Loopback HTTP tracker: answers any GET with a real bencoded HTTP/1.0 reply
    /// `d8:completei…e10:incompletei…e8:intervali…e5:peers<compact 4-byte ip + 2-byte port>e`
    /// listing the given peers.
    pub fn start_loop_tracker(
        peers: Vec<SocketAddr>,
        complete: i64,
        incomplete: i64,
        interval: i64,
    ) -> LoopTracker {
        let listener = TcpListener::bind("127.0.0.1:0").expect("loopback tracker bind");
        let port = listener.local_addr().expect("tracker addr").port();
        let peers = Arc::new(peers);
        let cfg = Arc::new((complete, incomplete, interval));
        std::thread::Builder::new()
            .name("loop-tracker".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let peers = peers.clone();
                    let cfg = cfg.clone();
                    std::thread::spawn(move || {
                        let _ = tracker_reply(stream, &peers, cfg.0, cfg.1, cfg.2);
                    });
                }
            })
            .expect("spawn tracker thread");
        LoopTracker {
            url: format!("http://127.0.0.1:{port}/announce"),
        }
    }

    pub struct ShySeeder {
        pub addr: String,
        /// Every connection the listener has accepted, refused ones included.
        pub seen: Arc<AtomicUsize>,
    }

    impl ShySeeder {
        pub fn connections(&self) -> usize {
            self.seen.load(Ordering::SeqCst)
        }
    }

    /// A seeder that drops its first `refuse` connections and serves the rest: the harness for
    /// "the round has to come back around", since a single pass over the swarm would give up on
    /// this peer and never see the healthy connection behind it.
    pub fn start_shy_loop_seeder(fx: &FixtureTorrent, refuse: usize) -> ShySeeder {
        let listener = TcpListener::bind("127.0.0.1:0").expect("shy seeder bind");
        let port = listener.local_addr().expect("shy seeder addr").port();
        let infohash = fx.meta.infohash.clone();
        let info_bytes = Arc::new(fx.info_bytes.clone());
        let payload = Arc::new(fx.payload.clone());
        let piece_len = fx.piece_len;
        let total = fx.payload.len();
        let seen = Arc::new(AtomicUsize::new(0));
        let seen_thread = seen.clone();
        std::thread::Builder::new()
            .name("shy-seeder".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let n = seen_thread.fetch_add(1, Ordering::SeqCst);
                    if n < refuse {
                        drop(stream); // refuse: the peer hangs up instead of answering
                        continue;
                    }
                    let (ih, info, payload) =
                        (infohash.clone(), info_bytes.clone(), payload.clone());
                    std::thread::spawn(move || {
                        let _ = seeder_conn(
                            stream,
                            &ih,
                            &info,
                            &payload,
                            piece_len,
                            total,
                            Duration::ZERO,
                        );
                    });
                }
            })
            .expect("spawn shy seeder thread");
        ShySeeder {
            addr: format!("127.0.0.1:{port}"),
            seen,
        }
    }

    fn tracker_reply(
        mut s: TcpStream,
        peers: &[SocketAddr],
        complete: i64,
        incomplete: i64,
        interval: i64,
    ) -> std::io::Result<()> {
        s.set_read_timeout(Some(Duration::from_secs(10)))?;
        s.set_write_timeout(Some(Duration::from_secs(10)))?;
        let mut buf = Vec::new();
        let mut tmp = [0u8; 2048];
        loop {
            let n = s.read(&mut tmp)?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&tmp[..n]);
            if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() > 16384 {
                break;
            }
        }
        let mut compact = Vec::new();
        for a in peers {
            match a {
                SocketAddr::V4(v4) => compact.extend_from_slice(&v4.ip().octets()),
                _ => compact.extend_from_slice(&[127, 0, 0, 1]),
            }
            compact.extend_from_slice(&a.port().to_be_bytes());
        }
        let body = crate::torrent_meta::encode(&BValue::Dict(vec![
            (b"complete".to_vec(), BValue::Int(complete)),
            (b"incomplete".to_vec(), BValue::Int(incomplete)),
            (b"interval".to_vec(), BValue::Int(interval)),
            (b"peers".to_vec(), BValue::Bytes(compact)),
        ]));
        let head = format!(
            "HTTP/1.0 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        s.write_all(head.as_bytes())?;
        s.write_all(&body)?;
        s.flush()
    }

    pub struct LoopSeeder {
        pub addr: String,
    }

    /// Loopback seeder: accepts the BT handshake (extension bit set in the reply),
    /// answers the extension handshake + ut_metadata requests with the raw info dict,
    /// then serves piece requests with real piece messages. `reply_delay` stalls the
    /// handshake reply — used to make pause tests deterministic instead of racy.
    pub fn start_loop_seeder(fx: &FixtureTorrent, reply_delay: Duration) -> LoopSeeder {
        let listener = TcpListener::bind("127.0.0.1:0").expect("loopback seeder bind");
        let port = listener.local_addr().expect("seeder addr").port();
        let infohash = fx.meta.infohash.clone();
        let info_bytes = Arc::new(fx.info_bytes.clone());
        let payload = Arc::new(fx.payload.clone());
        let piece_len = fx.piece_len;
        let total = fx.payload.len();
        let delay = reply_delay;
        std::thread::Builder::new()
            .name("loop-seeder".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let (ih, info, payload) =
                        (infohash.clone(), info_bytes.clone(), payload.clone());
                    std::thread::spawn(move || {
                        let _ = seeder_conn(stream, &ih, &info, &payload, piece_len, total, delay);
                    });
                }
            })
            .expect("spawn seeder thread");
        LoopSeeder {
            addr: format!("127.0.0.1:{port}"),
        }
    }

    fn seeder_conn(
        mut s: TcpStream,
        infohash: &str,
        info: &[u8],
        payload: &[u8],
        piece_len: usize,
        total: usize,
        delay: Duration,
    ) -> std::io::Result<()> {
        s.set_read_timeout(Some(Duration::from_secs(30)))?;
        s.set_write_timeout(Some(Duration::from_secs(30)))?;
        let mut hs = [0u8; 68];
        s.read_exact(&mut hs)?;
        if delay > Duration::ZERO {
            std::thread::sleep(delay);
        }
        let mut reply = [0u8; 68];
        reply[0] = 19;
        reply[1..20].copy_from_slice(crate::torrent_wire::PROTOCOL);
        reply[25] = 0x10; // BEP 10: we serve ut_metadata to the magnet path
        reply[28..48].copy_from_slice(&hex::decode(infohash).expect("fixture infohash"));
        reply[48..68].copy_from_slice(b"-AF72-FIXTURESEEDER1");
        s.write_all(&reply)?;
        s.write_all(&crate::torrent_wire::message_bytes(1, &[]))?; // unchoke
        let mut ext_replied = false;
        for _ in 0..4096 {
            let mut lb = [0u8; 4];
            if s.read_exact(&mut lb).is_err() {
                return Ok(());
            }
            let len = u32::from_be_bytes(lb) as usize;
            if len == 0 {
                continue;
            }
            let mut body = vec![0u8; len];
            if s.read_exact(&mut body).is_err() {
                return Ok(());
            }
            match body[0] {
                20 if body.len() > 1 && (body[1] == 0 || body[1] == b'd') && !ext_replied => {
                    // the client sends its extension handshake as [20][0][dict] (BEP 10); the
                    // bare-dict shape `[20][dict]` is accepted too, for older clients
                    ext_replied = true;
                    let dict = crate::torrent_meta::encode(&BValue::Dict(vec![
                        (
                            b"m".to_vec(),
                            BValue::Dict(vec![(b"ut_metadata".to_vec(), BValue::Int(3))]),
                        ),
                        (b"metadata_size".to_vec(), BValue::Int(info.len() as i64)),
                    ]));
                    let mut msg = vec![0u8]; // BEP 10: the extended handshake id is 0
                    msg.extend_from_slice(&dict);
                    s.write_all(&crate::torrent_wire::message_bytes(20, &msg))?;
                }
                20 if body.len() > 2 && body[1] == 3 => {
                    // ut_metadata request: [ext id 3][dict msg_type=0 piece=p]
                    if let Ok(v) = crate::torrent_meta::parse(&body[2..]) {
                        let p = v.dict_get("piece").and_then(|x| x.as_int()).unwrap_or(0);
                        if p < 0 {
                            continue;
                        }
                        let block = crate::torrent_wire::BLOCK_SIZE as usize;
                        let start = (p as usize) * block;
                        if start >= info.len() {
                            continue;
                        }
                        let end = (start + block).min(info.len());
                        let mut msg = vec![3u8];
                        msg.extend_from_slice(&crate::torrent_meta::encode(&BValue::Dict(vec![
                            (b"msg_type".to_vec(), BValue::Int(1)),
                            (b"piece".to_vec(), BValue::Int(p)),
                        ])));
                        msg.extend_from_slice(&info[start..end]);
                        s.write_all(&crate::torrent_wire::message_bytes(20, &msg))?;
                    }
                }
                6 if body.len() >= 13 => {
                    // request [index][begin][length] -> real piece message
                    let index = u32::from_be_bytes([body[1], body[2], body[3], body[4]]) as usize;
                    let begin = u32::from_be_bytes([body[5], body[6], body[7], body[8]]) as usize;
                    let length =
                        u32::from_be_bytes([body[9], body[10], body[11], body[12]]) as usize;
                    let offset = index * piece_len + begin;
                    if length == 0 || offset + length > total {
                        return Ok(());
                    }
                    let mut msg = Vec::with_capacity(9 + length);
                    msg.extend_from_slice(&body[1..9]); // index + begin, already big-endian
                    msg.extend_from_slice(&payload[offset..offset + length]);
                    s.write_all(&crate::torrent_wire::message_bytes(7, &msg))?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn percent_encode(u: &str) -> String {
        let mut out = String::new();
        for b in u.as_bytes() {
            match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'_' | b'~' => {
                    out.push(*b as char)
                }
                _ => out.push_str(&format!("%{b:02X}")),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::live_fixtures::*;
    use super::*;
    use crate::torrent_meta::{hand_built_multi_file_torrent, MultiFileFixture};
    use std::net::SocketAddr;
    use std::time::{Duration, Instant};

    // ───────────────────────────── helpers ─────────────────────────────

    fn multi_fx() -> MultiFileFixture {
        hand_built_multi_file_torrent()
    }

    /// The multi-file fixture rides the EXISTING loopback seeder harness: the wire
    /// never knew about file layouts, so the seeder serves the same contiguous
    /// payload; the multi-file behavior lives entirely on the leech/manager side.
    fn wrap_multi(fx: &MultiFileFixture) -> FixtureTorrent {
        FixtureTorrent {
            meta: fx.meta.clone(),
            doc: fx.doc.clone(),
            info_bytes: fx.info_bytes.clone(),
            payload: fx.payload.clone(),
            piece_len: fx.piece_len,
        }
    }

    fn temp_test_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "afraim72-tm-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&d).expect("temp dir");
        d
    }

    fn wait_for(
        mgr: &TorrentManager,
        id: &str,
        secs: u64,
        pred: impl Fn(&TorrentJobState) -> bool,
    ) -> TorrentJobState {
        let deadline = Instant::now() + Duration::from_secs(secs);
        loop {
            if let Some(s) = mgr.details(id) {
                if pred(&s) {
                    return s;
                }
                if Instant::now() > deadline {
                    panic!("job {id} did not reach the wanted state in {secs}s; last: {s:?}");
                }
            } else if Instant::now() > deadline {
                panic!("job {id} disappeared before reaching the wanted state");
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    // ───────────────────────────── tests ─────────────────────────────

    /// The round pace must widen when nothing is arriving and snap back the moment something
    /// does. Asserted as a sequence, not as one constant, because the widening is the fix: the
    /// first rounds are the old 3 s (so a healthy swarm is untouched) and the cap is two minutes.
    #[test]
    fn the_metadata_round_pace_widens_then_resets_on_progress() {
        let mut pace = RoundPace::new();
        let quiet: Vec<u64> = (0..9).map(|_| pace.next_delay(false).as_secs()).collect();
        assert_eq!(
            quiet,
            vec![3, 6, 12, 24, 48, 96, 120, 120, 120],
            "the wait between empty rounds must widen and cap at two minutes"
        );
        assert_eq!(
            pace.next_delay(true).as_secs(),
            3,
            "a peer arriving puts the pace straight back to the fast one"
        );
        assert_eq!(pace.next_delay(false).as_secs(), 3);
        assert_eq!(pace.next_delay(false).as_secs(), 6);
        println!("MAGNET PACE PROOF: quiet={quiet:?} then progress->3, then 3, 6");
    }

    /// The metadata round must keep cycling, not walk the swarm once and give up: this peer
    /// refuses the first connection and serves the second, so the metadata only arrives if the
    /// loop comes back around with the peers it already knows. A single-pass fetch would sit at
    /// FetchingMetadata with a healthy peer in hand, which is the old complaint in new clothes.
    #[test]
    fn a_metadata_round_keeps_cycling_until_a_peer_delivers() {
        let fx = build_fixture("fixture.bin", &[]);
        let shy = start_shy_loop_seeder(&fx, 1);
        let tracker = start_loop_tracker(
            vec![shy.addr.parse::<SocketAddr>().expect("shy addr")],
            1,
            0,
            60,
        );
        let uri = format!(
            "magnet:?xt=urn:btih:{}&dn=fixture.bin&tr={}",
            fx.meta.infohash,
            percent_encode(&tracker.url)
        );
        let dir = temp_test_dir("cycle");
        let mgr = TorrentManager::new(8);
        let id = mgr
            .add_from_magnet(&uri, dir.to_str().expect("dir"))
            .expect("magnet accepted");
        let done = wait_for(&mgr, &id, 60, |s| {
            s.state == "Completed" || s.state == "Failed"
        });
        let connections = shy.connections();
        assert_eq!(done.state, "Completed", "honest error: {:?}", done.error);
        assert!(
            connections >= 2,
            "the round must come back around to the same peer: only {connections} connection(s) \
             were attempted, so the swarm was walked once and abandoned"
        );
        println!(
            "MAGNET CYCLE PROOF: connections={connections} state={} peers_known={}",
            done.state, done.peers_known
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The moment a peer delivers, the job must already be in Downloading — the pool's join is
    /// cleanup, not a gate. The slow peer here stalls for ten seconds, so the join cannot finish
    /// before that; if the state change waited for the function to return, the screen would sit
    /// on FetchingMetadata for those ten seconds after the metadata had already arrived. The
    /// assertion is on the time to Downloading, which must be a fraction of the stall.
    #[test]
    fn a_magnet_shows_downloading_when_the_metadata_arrives_not_when_the_pool_joins() {
        let fx = build_fixture("fixture.bin", &[]);
        let stall = Duration::from_secs(10);
        let slow = start_loop_seeder(&fx, stall);
        let fast = start_loop_seeder(&fx, Duration::ZERO);
        let tracker = start_loop_tracker(
            vec![
                slow.addr.parse::<SocketAddr>().expect("slow addr"),
                fast.addr.parse::<SocketAddr>().expect("fast addr"),
            ],
            1,
            0,
            60,
        );
        let uri = format!(
            "magnet:?xt=urn:btih:{}&dn=fixture.bin&tr={}",
            fx.meta.infohash,
            percent_encode(&tracker.url)
        );
        let dir = temp_test_dir("magnet-state-timing");
        let mgr = TorrentManager::new(8);
        let id = mgr
            .add_from_magnet(&uri, dir.to_str().expect("dir"))
            .expect("magnet accepted");
        let started = Instant::now();
        let mut to_downloading = None;
        for _ in 0..600 {
            let s = mgr.details(&id).expect("details");
            if s.state == "Downloading" || s.state == "Completed" {
                to_downloading = Some(started.elapsed());
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let took = to_downloading.expect("the job never reached Downloading");
        assert!(
            took < Duration::from_secs(3),
            "the job reached Downloading only after {took:?}, with a {stall:?} stalling peer in \
             the swarm: the state change is waiting for the pool to join"
        );
        println!(
            "MAGNET STATE PROOF: downloading_after={took:?} stall={stall:?} (the join is cleanup)"
        );
        let done = wait_for(&mgr, &id, 60, |s| {
            s.state == "Completed" || s.state == "Failed"
        });
        assert_eq!(done.state, "Completed", "honest error: {:?}", done.error);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The metadata phase has to be concurrent, not merely eventually successful: a peer that
    /// stalls for ten seconds sits in front of a healthy one, and the metadata still arrives in
    /// under a second, which is a fraction of the ten the serial loop would have paid first.
    /// Against the serial code both assertions fail — it waits the stall out and then reports
    /// the ten-second delivery.
    #[test]
    fn metadata_arrives_while_a_silent_peer_is_still_stalling() {
        let fx = build_fixture("fixture.bin", &[]);
        let stall = Duration::from_secs(10);
        let slow = start_loop_seeder(&fx, stall);
        let fast = start_loop_seeder(&fx, Duration::ZERO);
        let peers = vec![
            slow.addr.parse::<SocketAddr>().expect("slow addr"),
            fast.addr.parse::<SocketAddr>().expect("fast addr"),
        ];
        let pool = magnet_peer_pool(200);
        assert_eq!(
            pool, 8,
            "the engine default of 200 connections must yield a pool of 8"
        );
        let started = Instant::now();
        let got = fetch_metadata_from_any(
            &peers,
            &fx.meta.infohash,
            pool,
            crate::torrent_wire::PeerCrypto::Off,
            &|_peer, _bytes| Delivery::Stamped,
        );
        let joined_after = started.elapsed();
        let hit = got.unwrap_or_else(|e| panic!("the pool returned no metadata: {e}"));
        assert_eq!(
            hit.peer, fast.addr,
            "the healthy peer is the one that delivers"
        );
        assert!(
            hit.delivered_after < Duration::from_secs(1),
            "delivery took {:?} with a {stall:?} stall in the peer list; the serial loop \
             would have waited the stall out first",
            hit.delivered_after
        );
        assert!(
            joined_after < Duration::from_millis(MAGNET_PEER_TIMEOUT_MS * 2),
            "the call returned {joined_after:?} after the start, past the per-peer timeout that \
             bounds the attempts still in flight"
        );
        println!(
            "MAGNET POOL PROOF: pool={pool} slow={} fast={} delivered={:?} joined={joined_after:?} \
             stall={stall:?} infohash={}",
            slow.addr, fast.addr, hit.delivered_after, fx.meta.infohash
        );
    }

    #[test]
    fn a_magnet_job_fetches_metadata_and_downloads_all_pieces_from_a_loopback_seed() {
        let fx = build_fixture("fixture.bin", &[]);
        let seeder = start_loop_seeder(&fx, Duration::ZERO);
        let tracker = start_loop_tracker(
            vec![seeder.addr.parse::<SocketAddr>().expect("seeder addr")],
            1,
            0,
            60,
        );
        let uri = format!(
            "magnet:?xt=urn:btih:{}&dn=fixture.bin&tr={}",
            fx.meta.infohash,
            percent_encode(&tracker.url)
        );
        let dir = temp_test_dir("magnet");
        let mgr = TorrentManager::new(8);
        let id = mgr
            .add_from_magnet(&uri, dir.to_str().expect("dir"))
            .expect("magnet accepted");
        let done = wait_for(&mgr, &id, 30, |s| {
            s.state == "Completed" || s.state == "Failed"
        });
        assert_eq!(done.state, "Completed", "honest error: {:?}", done.error);
        assert_eq!(done.source_kind, "magnet");
        assert_eq!(done.name, "fixture.bin");
        assert_eq!(done.infohash, fx.meta.infohash);
        assert_eq!(done.pieces_total, 2);
        assert_eq!(done.pieces_done, done.pieces_total);
        assert_eq!(done.total_size, fx.payload.len() as i64);
        assert_eq!(done.downloaded_bytes, fx.payload.len() as i64);
        let path = done.file_path.expect("file path recorded");
        let bytes = std::fs::read(&path).expect("file exists on disk");
        assert_eq!(
            bytes, fx.payload,
            "downloaded bytes match the fixture payload"
        );
        assert_eq!(done.trackers.len(), 1, "tr= tracker listed verbatim");
        assert_eq!(done.trackers[0].url, tracker.url);
        assert_eq!(done.trackers[0].status, "announced");
        assert_eq!(done.trackers[0].seeds, Some(1));
        assert_eq!(done.trackers[0].peers_count, Some(0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_manager_carries_the_encryption_policy_it_was_given() {
        let mgr = TorrentManager::new(1);
        assert_eq!(
            mgr.crypto_policy(),
            crate::torrent_wire::PeerCrypto::Off,
            "plaintext unless the user or the environment asks otherwise"
        );
        mgr.set_crypto_policy(crate::torrent_wire::PeerCrypto::RequireEncrypted);
        assert_eq!(
            mgr.crypto_policy(),
            crate::torrent_wire::PeerCrypto::RequireEncrypted
        );
    }

    #[test]
    fn a_magnet_job_under_the_require_policy_names_the_refused_handshake() {
        // The loopback seeder speaks plaintext BitTorrent. Under `require` the metadata
        // fetch must fail with the MSE reason instead of quietly fetching in the clear —
        // which is what it would do if the policy never reached the peer session.
        let fx = build_fixture("fixture.bin", &[]);
        let seeder = start_loop_seeder(&fx, Duration::ZERO);
        let tracker = start_loop_tracker(
            vec![seeder.addr.parse::<SocketAddr>().expect("seeder addr")],
            1,
            0,
            60,
        );
        let uri = format!(
            "magnet:?xt=urn:btih:{}&dn=fixture.bin&tr={}",
            fx.meta.infohash,
            percent_encode(&tracker.url)
        );
        let dir = temp_test_dir("magnet-crypto");
        let mgr = TorrentManager::new(8);
        mgr.set_crypto_policy(crate::torrent_wire::PeerCrypto::RequireEncrypted);
        let id = mgr
            .add_from_magnet(&uri, dir.to_str().expect("dir"))
            .expect("magnet accepted");
        let seen = wait_for(&mgr, &id, 30, |s| {
            s.error
                .as_deref()
                .is_some_and(|e| e.contains("MSE handshake"))
        });
        assert_ne!(
            seen.state, "Completed",
            "a plaintext seed must never satisfy a require policy"
        );
        assert_eq!(seen.pieces_done, 0, "nothing was fetched in the clear");
        let _ = mgr.remove(&id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn torrent_details_reports_trackers_verbatim_and_no_invented_counts() {
        let tracker = start_loop_tracker(
            vec!["127.0.0.1:9".parse::<SocketAddr>().expect("addr")],
            1,
            0,
            60,
        );
        let fx = build_fixture(
            "fixture.bin",
            &[
                tracker.url.clone(),
                "http://example.invalid/announce".to_string(),
            ],
        );
        let dir = temp_test_dir("trackers");
        let mgr = TorrentManager::new(8);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        // both trackers are attempted in the first announce round; the job then fails
        // honestly on the unreachable peer, which guarantees the round has completed
        let done = wait_for(&mgr, &id, 30, |s| {
            s.state == "Failed" || s.state == "Completed"
        });
        assert_eq!(
            done.state, "Failed",
            "no seeder behind 127.0.0.1:9 — honest failure"
        );
        let s = mgr.details(&id).expect("job listed");
        assert_eq!(s.trackers.len(), 2, "both trackers, verbatim, tier order");
        assert_eq!(s.trackers[0].url, tracker.url);
        assert_eq!(s.trackers[0].tier, 0);
        assert_eq!(
            s.trackers[0].status, "announced",
            "loopback tracker answered"
        );
        assert_eq!(
            s.trackers[0].seeds,
            Some(1),
            "complete=1 from the real reply"
        );
        assert_eq!(
            s.trackers[0].peers_count,
            Some(0),
            "incomplete=0 from the real reply"
        );
        assert!(
            s.trackers[0].last_announce.is_some(),
            "real announce timestamp"
        );
        assert!(
            s.trackers[0].next_announce.is_some(),
            "interval=60 from the real reply"
        );
        assert_eq!(s.trackers[0].message, None);
        assert_eq!(s.trackers[1].url, "http://example.invalid/announce");
        assert_eq!(s.trackers[1].tier, 1);
        // BEP 12: tier 0 answered, so the next tier is never contacted - and the status
        // says that, rather than pretending the tracker failed.
        assert_eq!(
            s.trackers[1].status, "skipped: a higher tier answered",
            "a lower tier must not be announced to once a higher one answers"
        );
        assert_eq!(s.trackers[1].seeds, None, "no invented counts");
        assert_eq!(s.trackers[1].peers_count, None, "no invented counts");
        assert_eq!(s.trackers[1].last_announce, None, "never contacted");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BEP 12, the other half: when tier 0 does not answer, the round must move to tier 1
    /// and use it. The document declares two tiers, the first one unreachable.
    #[test]
    fn a_dead_first_tier_hands_the_round_to_the_second_tier() {
        let tracker = start_loop_tracker(
            vec!["127.0.0.1:9".parse::<SocketAddr>().expect("addr")],
            1,
            0,
            60,
        );
        let fx = build_fixture_tiers(
            "fixture.bin",
            &[
                vec!["http://example.invalid/announce".to_string()],
                vec![tracker.url.clone()],
            ],
        );
        assert_eq!(
            fx.meta.tracker_tiers,
            vec![0, 1],
            "the document's grouping must survive the parse"
        );
        let dir = temp_test_dir("tiers-fallback");
        let mgr = TorrentManager::new(8);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        let done = wait_for(&mgr, &id, 30, |s| {
            s.state == "Failed" || s.state == "Completed"
        });
        assert_eq!(
            done.state, "Failed",
            "no seeder behind 127.0.0.1:9 - honest failure"
        );
        let s = mgr.details(&id).expect("job listed");
        assert_eq!(s.trackers[0].tier, 0);
        assert_ne!(
            s.trackers[0].status, "announced",
            "the unreachable tracker cannot have answered"
        );
        assert!(
            !s.trackers[0].status.starts_with("skipped"),
            "tier 0 was really tried, not skipped: {}",
            s.trackers[0].status
        );
        assert_eq!(s.trackers[1].tier, 1);
        assert_eq!(
            s.trackers[1].status, "announced",
            "tier 1 answered after tier 0 failed"
        );
        assert_eq!(
            s.trackers[1].seeds,
            Some(1),
            "complete=1 from the real reply"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_torrent_recheck_verifies_pieces_from_disk_and_refreshes_trackers() {
        let fx = build_fixture("fixture.bin", &[]);
        let seeder = start_loop_seeder(&fx, Duration::ZERO);
        let tracker = start_loop_tracker(
            vec![seeder.addr.parse::<SocketAddr>().expect("seeder addr")],
            1,
            0,
            60,
        );
        let mut meta = fx.meta.clone();
        meta.trackers = vec![tracker.url.clone()];
        let dir = temp_test_dir("recheck");
        let mgr = TorrentManager::new(8);
        let id = mgr
            .add_from_meta(meta.clone(), dir.to_str().expect("dir"))
            .expect("accepted");
        let done = wait_for(&mgr, &id, 30, |s| {
            s.state == "Completed" || s.state == "Failed"
        });
        assert_eq!(done.state, "Completed", "honest error: {:?}", done.error);
        let path = done.file_path.clone().expect("file recorded");

        // absent job -> explicit error naming what is missing
        let err = mgr
            .recheck("no-such-id")
            .expect_err("unknown id is an error");
        assert!(
            err.contains("no torrent job"),
            "error names the missing job: {err}"
        );

        // absent file -> explicit error naming the missing file
        std::fs::remove_file(&path).expect("remove the file");
        let err = mgr.recheck(&id).expect_err("file is gone");
        assert!(err.contains(&path), "error names the missing file: {err}");

        // corrupt one byte inside piece 1 (bytes 16384..32768) -> honest recheck failure
        let mut corrupt = fx.payload.clone();
        let at = 20000usize;
        corrupt[at] ^= 0xFF;
        std::fs::write(&path, &corrupt).expect("write corrupt file");
        let s = mgr
            .recheck(&id)
            .expect("recheck runs with meta + file present");
        assert_eq!(s.state, "Failed");
        assert_eq!(s.pieces_done, 1, "only piece 0 still verifies");
        assert_eq!(s.downloaded_bytes, fx.piece_len as i64);
        let err = s.error.expect("honest error naming the corrupt piece");
        assert!(err.contains("piece 1"), "error names the piece: {err}");

        // restore the payload -> every piece verifies again, trackers refreshed
        std::fs::write(&path, &fx.payload).expect("restore file");
        let s2 = mgr.recheck(&id).expect("recheck after restore");
        assert_eq!(s2.state, "Completed");
        assert_eq!(s2.pieces_done, 2);
        assert_eq!(s2.pieces_total, 2);
        assert_eq!(s2.downloaded_bytes, fx.payload.len() as i64);
        assert_eq!(s2.error, None);
        assert_eq!(s2.trackers.len(), 1);
        assert_eq!(
            s2.trackers[0].status, "announced",
            "fresh announce after recheck"
        );
        assert!(s2.trackers[0].last_announce.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_paused_job_reports_paused_and_resume_continues() {
        let fx = build_fixture("fixture.bin", &[]);
        // the seeder stalls before every handshake reply so the first run cannot
        // finish before we pause — making the pause deterministic, not racy
        let seeder = start_loop_seeder(&fx, Duration::from_millis(400));
        let tracker = start_loop_tracker(
            vec![seeder.addr.parse::<SocketAddr>().expect("seeder addr")],
            1,
            0,
            60,
        );
        let uri = format!(
            "magnet:?xt=urn:btih:{}&dn=fixture.bin&tr={}",
            fx.meta.infohash,
            percent_encode(&tracker.url)
        );
        let dir = temp_test_dir("pause");
        let mgr = TorrentManager::new(8);
        let id = mgr
            .add_from_magnet(&uri, dir.to_str().expect("dir"))
            .expect("magnet accepted");
        std::thread::sleep(Duration::from_millis(150));
        mgr.pause(&id).expect("pause accepted");
        let s = mgr.details(&id).expect("job listed");
        assert_eq!(s.state, "Paused");
        std::thread::sleep(Duration::from_millis(300));
        let s = mgr.details(&id).expect("job still listed");
        assert_eq!(
            s.state, "Paused",
            "a paused job must not complete in the background"
        );
        assert_ne!(s.state, "Completed");

        mgr.resume(&id).expect("resume accepted");
        let s2 = mgr.details(&id).expect("job listed after resume");
        assert!(
            s2.state == "FetchingMetadata" || s2.state == "Downloading",
            "resume returns the job to a working state, got {}",
            s2.state
        );
        let done = wait_for(&mgr, &id, 30, |s| {
            s.state == "Completed" || s.state == "Failed"
        });
        assert_eq!(done.state, "Completed", "honest error: {:?}", done.error);
        assert_eq!(done.pieces_done, done.pieces_total);
        let path = done.file_path.expect("file path after resume");
        assert_eq!(std::fs::read(&path).expect("file exists"), fx.payload);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn seed_serves_verified_pieces_a_loopback_leech_verifies() {
        let fx = build_fixture("fixture.bin", &[]);
        let dir = temp_test_dir("seed");
        // the complete, correct file is already on disk (no tracker needed)
        std::fs::write(dir.join("fixture.bin"), &fx.payload).expect("pre-place the file");
        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        let port = mgr
            .seed(&id)
            .expect("seeding accepted with a verified file");
        let s = mgr.details(&id).expect("job listed");
        assert_eq!(
            s.state, "Seeding",
            "explicit seed() is the only path to Seeding"
        );
        // a real leech downloads and SHA-1-verifies every piece from our seeder
        let leech_dir = temp_test_dir("seed-leech");
        let cancel = Arc::new(AtomicBool::new(false));
        let noop = |_: u32| {};
        let path = crate::torrent_wire::download_pieces(
            &fx.meta,
            &[format!("127.0.0.1:{port}")],
            &leech_dir,
            &noop,
            &cancel,
        )
        .expect("leech download from our seeder succeeds");
        assert_eq!(std::fs::read(&path).expect("leech file"), fx.payload);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&leech_dir);
    }

    /// One wire message from a peer: its id and its payload. `None` when the stream closed,
    /// so a test that expects a message fails on the missing message instead of hanging on a
    /// read timeout.
    fn read_wire_message<S: std::io::Read>(stream: &mut S) -> Option<(u8, Vec<u8>)> {
        let mut len_bytes = [0u8; 4];
        stream.read_exact(&mut len_bytes).ok()?;
        let len = u32::from_be_bytes(len_bytes) as usize;
        if len == 0 {
            return Some((255, Vec::new())); // keep-alive
        }
        let mut body = vec![0u8; len];
        stream.read_exact(&mut body).ok()?;
        let kind = body[0];
        Some((kind, body[1..].to_vec()))
    }

    /// BEP 16 over real TCP, with a client that speaks the wire protocol by hand. Our own
    /// leecher is deliberately not used: it never sends the bitfield/HAVE conversation this
    /// mode is about, so a test built on it would pass whether or not the seeder hid anything.
    #[test]
    fn super_seeding_hands_out_one_piece_at_a_time_and_chokes_the_rest() {
        use std::io::Write as _;
        let fx = build_fixture("fixture.bin", &[]);
        let dir = temp_test_dir("superseed");
        std::fs::write(dir.join("fixture.bin"), &fx.payload).expect("pre-place the file");
        let mgr = TorrentManager::new(4);
        mgr.set_super_seed(true);
        assert!(
            mgr.super_seed(),
            "the mode has to be on for the seeds this manager starts"
        );
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        let port = mgr
            .seed(&id)
            .expect("seeding accepted with a verified file");
        let handshake =
            crate::torrent_wire::handshake_bytes(&fx.meta.infohash, b"-AF72-SSPEER-0000001")
                .expect("handshake");

        // ── peer 1: asks for a piece that was never put on the table ──────────
        let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        s.set_read_timeout(Some(Duration::from_secs(10)))
            .expect("read timeout");
        s.set_write_timeout(Some(Duration::from_secs(10)))
            .expect("write timeout");
        s.write_all(&handshake).expect("send handshake");
        let mut reply = [0u8; 68];
        s.read_exact(&mut reply).expect("handshake reply");
        assert_eq!(
            hex::encode(&reply[28..48]),
            fx.meta.infohash,
            "the seeder answers for our torrent"
        );
        let (kind, body) = read_wire_message(&mut s).expect("the bitfield arrives");
        assert_eq!(kind, 5, "the first message is the bitfield, not a piece");
        assert!(
            body.iter().all(|b| *b == 0),
            "BEP 16 advertises nothing, so every bit is zero: {body:?}"
        );
        let (kind, body) = read_wire_message(&mut s).expect("a HAVE arrives");
        assert_eq!(kind, 4, "the seeder names its first piece with a HAVE");
        assert_eq!(body.len(), 4, "a HAVE carries one piece index");
        let first = u32::from_be_bytes([body[0], body[1], body[2], body[3]]);
        assert_eq!(first, 0, "the first offer is the scarcest piece, 0");
        let (kind, _) = read_wire_message(&mut s).expect("the unchoke arrives");
        assert_eq!(
            kind, 1,
            "the peer is unchoked so it can ask for the offered piece"
        );

        let mut req = Vec::new();
        req.extend_from_slice(&1u32.to_be_bytes()); // piece 1: never offered
        req.extend_from_slice(&0u32.to_be_bytes());
        req.extend_from_slice(&crate::torrent_wire::BLOCK_SIZE.to_be_bytes());
        s.write_all(&crate::torrent_wire::message_bytes(6, &req))
            .expect("send the request for an unoffered piece");
        let (kind, _) = read_wire_message(&mut s).expect("an answer to the refused request");
        assert_eq!(
            kind, 0,
            "a peer that asks for a piece that was not offered is choked, not served"
        );
        let _ = s.shutdown(std::net::Shutdown::Both);
        drop(s);

        // ── peer 2: takes the whole torrent, one offered piece at a time ──────
        let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        s.set_read_timeout(Some(Duration::from_secs(10)))
            .expect("read timeout");
        s.set_write_timeout(Some(Duration::from_secs(10)))
            .expect("write timeout");
        s.write_all(&handshake).expect("send handshake");
        s.read_exact(&mut reply).expect("handshake reply");
        let mut landed = vec![0u8; fx.payload.len()];
        let mut served: Vec<u32> = Vec::new();
        let mut open_offer: Option<u32> = None;
        let mut messages = 0;
        while served.len() < fx.meta.pieces.len() && messages < 64 {
            messages += 1;
            let Some((kind, body)) = read_wire_message(&mut s) else {
                break;
            };
            match kind {
                4 => {
                    assert_eq!(body.len(), 4, "a HAVE carries one piece index");
                    let index = u32::from_be_bytes([body[0], body[1], body[2], body[3]]);
                    assert!(
                        open_offer.is_none(),
                        "a second piece was offered while {open_offer:?} was still open"
                    );
                    open_offer = Some(index);
                    let left = fx.meta.total_size as usize - index as usize * fx.piece_len;
                    let this_piece = left.min(fx.piece_len);
                    let mut begin = 0;
                    while begin < this_piece {
                        let take =
                            (crate::torrent_wire::BLOCK_SIZE as usize).min(this_piece - begin);
                        let mut req = Vec::new();
                        req.extend_from_slice(&index.to_be_bytes());
                        req.extend_from_slice(&(begin as u32).to_be_bytes());
                        req.extend_from_slice(&(take as u32).to_be_bytes());
                        s.write_all(&crate::torrent_wire::message_bytes(6, &req))
                            .expect("send a block request for the offered piece");
                        begin += take;
                    }
                }
                7 => {
                    let index = u32::from_be_bytes([body[0], body[1], body[2], body[3]]) as usize;
                    let begin = u32::from_be_bytes([body[4], body[5], body[6], body[7]]) as usize;
                    let offset = index * fx.piece_len + begin;
                    let data = &body[8..];
                    landed[offset..offset + data.len()].copy_from_slice(data);
                    let left = fx.meta.total_size as usize - index * fx.piece_len;
                    let this_piece = left.min(fx.piece_len);
                    if begin + data.len() == this_piece {
                        served.push(index as u32);
                        open_offer = None;
                    }
                }
                _ => {}
            }
        }
        assert_eq!(
            served,
            vec![0, 1],
            "each piece arrived exactly once, in the order it was offered"
        );
        assert_eq!(
            landed, fx.payload,
            "the bytes the peer assembled are the file, byte for byte"
        );

        let counters = {
            let jobs = lock_ok(&mgr.jobs);
            let job = jobs.get(&id).cloned().expect("job listed");
            drop(jobs);
            let g = lock_ok(&job);
            (g.super_seed, g.super_seed_offers, g.super_seed_refusals)
        };
        assert!(
            counters.0,
            "the run reports the mode it actually started with"
        );
        assert_eq!(
            counters.2, 1,
            "exactly one request was refused: the one for the piece that was not offered"
        );
        assert_eq!(
            counters.1, 3,
            "one offer to the refused peer, then one offer per piece to the honest one"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The mode is off unless someone turns it on: a normal seed still advertises every piece
    /// it holds, which is what every client that is not expecting BEP 16 relies on.
    #[test]
    fn a_seed_without_super_seeding_still_advertises_every_piece() {
        use std::io::Write as _;
        let fx = build_fixture("fixture.bin", &[]);
        let dir = temp_test_dir("plain-seed");
        std::fs::write(dir.join("fixture.bin"), &fx.payload).expect("pre-place the file");
        let mgr = TorrentManager::new(4);
        assert!(!mgr.super_seed(), "super-seeding is off by default");
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        let port = mgr.seed(&id).expect("seeding accepted");
        let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        s.set_read_timeout(Some(Duration::from_secs(10)))
            .expect("read timeout");
        let handshake =
            crate::torrent_wire::handshake_bytes(&fx.meta.infohash, b"-AF72-PLAINPEER-0001")
                .expect("handshake");
        s.write_all(&handshake).expect("send handshake");
        let mut reply = [0u8; 68];
        s.read_exact(&mut reply).expect("handshake reply");
        let (kind, body) = read_wire_message(&mut s).expect("the bitfield arrives");
        assert_eq!(kind, 5);
        assert_eq!(
            body,
            vec![0b1100_0000],
            "both pieces of the fixture are advertised in the bitfield"
        );
        let counters = {
            let jobs = lock_ok(&mgr.jobs);
            let job = jobs.get(&id).cloned().expect("job listed");
            drop(jobs);
            let g = lock_ok(&job);
            (g.super_seed_offers, g.super_seed_refusals)
        };
        assert_eq!(
            counters,
            (0, 0),
            "a normal seed puts nothing on a table and refuses nothing"
        );
        let _ = s.shutdown(std::net::Shutdown::Both);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same mode against a real client: libtorrent 2.1.3 downloads the whole torrent from
    /// our super-seeding listener and hash-checks every piece itself. It is never told what
    /// the seeder holds — the only piece it can learn about is the one our HAVE names — so a
    /// byte-exact copy plus "one offer per piece, zero refusals" is the conversation working.
    #[test]
    fn libtorrent_downloads_from_a_super_seed() {
        if !libtorrent_available() {
            return;
        }
        let _serial = live_fixtures::long_counterpart_guard();
        use std::io::BufRead as _;
        let fx = build_fixture_sized("fixture.bin", 8 * 16384, 16384, &[]);
        let dir = temp_test_dir("superseed-lt");
        std::fs::write(dir.join("fixture.bin"), &fx.payload).expect("pre-place the file");
        let save = temp_test_dir("superseed-lt-leech");
        let log = harness_log("libtorrent-leeches-from-superseed");
        let mgr = TorrentManager::new(4);
        mgr.set_super_seed(true);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        let port = mgr.seed(&id).expect("seeding accepted");
        let torrent_path = save.join("fixture.torrent");
        std::fs::write(&torrent_path, &fx.doc).expect("torrent document");

        let mut child = std::process::Command::new("python3")
            .arg(libtorrent_script("lt_leech_from_superseed.py"))
            .arg(&save)
            .arg(&torrent_path)
            .arg(&log)
            .arg(port.to_string())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("python3 runs");
        let stdout = child.stdout.take().expect("piped stdout");
        // the pipe is drained to the end rather than abandoned at the verdict: closing it
        // under the script's last write turns a passing run into a traceback in the log
        let mut verdict = String::from("the script printed no verdict");
        for line in std::io::BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
        {
            if line.starts_with("VERIFIED") || line.starts_with("FAILED") {
                verdict = line.clone();
            }
            if !line.contains("peerlog") {
                println!("{line}");
            }
        }
        let _ = child.wait();
        assert!(
            verdict.starts_with("VERIFIED"),
            "libtorrent did not finish a super-seeded download ({verdict}); log at {}",
            log.display()
        );
        assert_eq!(
            std::fs::read(save.join("fixture.bin")).expect("downloaded file"),
            fx.payload,
            "libtorrent's copy is our file, byte for byte"
        );
        let (offers, refusals, ledger) = {
            let jobs = lock_ok(&mgr.jobs);
            let job = jobs.get(&id).cloned().expect("job listed");
            drop(jobs);
            let g = lock_ok(&job);
            (
                g.super_seed_offers,
                g.super_seed_refusals,
                g.super_seed_ledger
                    .clone()
                    .expect("the run kept its ledger"),
            )
        };
        assert!(
            offers >= fx.meta.pieces.len() as u64,
            "every piece had to be offered at least once, {offers} offers for {} pieces",
            fx.meta.pieces.len()
        );
        assert_eq!(
            refusals, 0,
            "libtorrent never asked for a piece it had not been offered"
        );
        assert_eq!(
            ledger.snapshot(),
            vec![1u32; fx.meta.pieces.len()],
            "each piece left this machine exactly once, so nothing was on the table twice"
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&save);
    }

    /// The picker speaks a ratio and a minute budget; the engine stores a ratio and seconds,
    /// and "off" is no limit rather than an unlimited one.
    #[test]
    fn a_picker_rule_becomes_seconds_and_off_is_not_a_limit() {
        let r = SeedingRules::from_item(Some(1.5), Some(60));
        assert_eq!(r.ratio, Some(1.5));
        assert_eq!(r.time_limit_secs, Some(3600), "60 minutes is 3600 seconds");
        assert_eq!(
            SeedingRules::from_item(None, None),
            SeedingRules::default(),
            "no rule at all"
        );
        assert_eq!(
            SeedingRules::from_item(Some(-1.0), Some(-5)),
            SeedingRules::default(),
            "negatives are off, not unlimited"
        );
        let capped = SeedingRules::from_item(Some(500.0), Some(99999));
        assert_eq!(capped.ratio, Some(100.0), "the picker's advertised cap");
        assert_eq!(capped.time_limit_secs, Some(10080 * 60), "one week at most");
        assert_eq!(
            SeedingRules::from_item(Some(0.5), Some(0)).time_limit_secs,
            None,
            "a ratio alone leaves the clock open"
        );
    }

    /// A rule belongs to the job it was given to: the app-wide default and every other job
    /// stay as they were, and the state reports what is configured before anything is
    /// measured, so the interface can show what will stop a seed.
    #[test]
    fn a_job_carries_its_own_seed_rule_without_touching_the_default() {
        let one_fx = build_fixture("seed-rules-one.bin", &[]);
        let two_fx = build_fixture("seed-rules-two.bin", &[]);
        let dir = temp_test_dir("seed-rules");
        let mgr = TorrentManager::new(8);
        let one = mgr
            .add_from_meta(one_fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        let two = mgr
            .add_from_meta(two_fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("second torrent accepted");
        assert_eq!(
            mgr.seed_rules(&one).expect("job"),
            SeedingRules::default(),
            "a job starts on the app-wide default, which is no rule unless it was set"
        );
        mgr.set_seed_rules(&one, SeedingRules::from_item(Some(1.5), Some(30)))
            .expect("rule set");
        let set = mgr.seed_rules(&one).expect("job");
        assert_eq!(set.ratio, Some(1.5));
        assert_eq!(
            set.time_limit_secs,
            Some(1800),
            "30 minutes is 1800 seconds"
        );
        assert_eq!(
            mgr.seed_rules(&two).expect("job"),
            SeedingRules::default(),
            "the other job keeps the default"
        );
        assert_eq!(
            mgr.seeding_rules(),
            SeedingRules::default(),
            "the app-wide rule itself is untouched"
        );
        let shown = mgr.details(&one).expect("state");
        assert_eq!(
            shown.seed_ratio_limit,
            Some(1.5),
            "the state reports the rule"
        );
        assert_eq!(shown.seed_time_limit_secs, Some(1800));
        assert_eq!(mgr.details(&two).expect("state").seed_ratio_limit, None);
        assert!(
            mgr.set_seed_rules("no-such-job", SeedingRules::default())
                .is_err(),
            "an unknown job is an error, not silence"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The limits are a pure rule, so they are pinned as one before any thread is
    /// involved: the ratio is uploaded / the torrent's own size, and a torrent with no
    /// size has no ratio at all.
    #[test]
    fn seeding_rules_stop_on_ratio_and_on_time() {
        let secs = Duration::from_secs;
        let ratio = SeedingRules {
            ratio: Some(2.0),
            time_limit_secs: None,
        };
        assert_eq!(ratio.stop_reason(0, 1000, secs(0)), None);
        assert_eq!(ratio.stop_reason(1999, 1000, secs(0)), None);
        let reason = ratio
            .stop_reason(2000, 1000, secs(0))
            .expect("ratio reached");
        assert!(reason.contains("ratio limit"), "{reason}");
        assert_eq!(
            ratio.stop_reason(2000, 0, secs(0)),
            None,
            "a torrent with no size has no ratio"
        );

        let time = SeedingRules {
            ratio: None,
            time_limit_secs: Some(60),
        };
        assert_eq!(time.stop_reason(0, 1000, secs(59)), None);
        let reason = time.stop_reason(0, 1000, secs(60)).expect("time reached");
        assert!(reason.contains("time limit"), "{reason}");

        assert_eq!(
            SeedingRules::default().stop_reason(1 << 40, 1, secs(86_400)),
            None,
            "with no rules a seed runs until it is stopped"
        );
    }

    /// A real leech takes the whole torrent from us, and the seed stops the moment the
    /// ratio limit is crossed - the counter behind it is the bytes we actually served.
    #[test]
    fn seeding_stops_when_the_ratio_limit_is_reached() {
        let fx = build_fixture("fixture.bin", &[]);
        let dir = temp_test_dir("seed-ratio");
        std::fs::write(dir.join("fixture.bin"), &fx.payload).expect("pre-place the file");
        let mgr = TorrentManager::new(4);
        mgr.set_seeding_rules(SeedingRules {
            ratio: Some(0.5),
            time_limit_secs: None,
        });
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        let port = mgr.seed(&id).expect("seeding accepted");
        let leech_dir = temp_test_dir("seed-ratio-leech");
        let cancel = Arc::new(AtomicBool::new(false));
        let noop = |_: u32| {};
        crate::torrent_wire::download_pieces(
            &fx.meta,
            &[format!("127.0.0.1:{port}")],
            &leech_dir,
            &noop,
            &cancel,
        )
        .expect("leech download from our seeder succeeds");
        let stopped = wait_for(&mgr, &id, 15, |s| s.state == "Seeded");
        assert_eq!(stopped.state, "Seeded", "the seed stopped itself");
        let reason = stopped
            .seed_stop_reason
            .clone()
            .expect("a reason for stopping on its own");
        assert!(reason.contains("ratio limit"), "{reason}");
        assert_eq!(
            stopped.seed_stopped_by.as_deref(),
            Some("ratio"),
            "the ending names the limit that caused it"
        );
        assert!(
            stopped.seed_ratio >= 0.5,
            "ratio {} must have crossed the limit",
            stopped.seed_ratio
        );
        assert!(
            stopped.seed_seconds >= 0,
            "the seed clock is a real counter, not a negative"
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&leech_dir);
    }

    /// The time limit stops a seed that nobody is downloading from, and it says so.
    #[test]
    fn seeding_stops_at_the_time_limit() {
        let fx = build_fixture("fixture.bin", &[]);
        let dir = temp_test_dir("seed-time");
        std::fs::write(dir.join("fixture.bin"), &fx.payload).expect("pre-place the file");
        let mgr = TorrentManager::new(4);
        mgr.set_seeding_rules(SeedingRules {
            ratio: None,
            time_limit_secs: Some(1),
        });
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        mgr.seed(&id).expect("seeding accepted");
        let stopped = wait_for(&mgr, &id, 15, |s| s.state == "Seeded");
        assert_eq!(stopped.state, "Seeded", "the seed stopped itself");
        let reason = stopped
            .seed_stop_reason
            .clone()
            .expect("a reason for stopping on its own");
        assert!(reason.contains("time limit"), "{reason}");
        assert_eq!(
            stopped.seed_stopped_by.as_deref(),
            Some("time"),
            "the ending names the limit that caused it"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// No limits means no stopping: the seed is still up, still serving, and says nothing
    /// about a reason it does not have.
    #[test]
    fn seeding_with_no_limits_keeps_serving() {
        let fx = build_fixture("fixture.bin", &[]);
        let dir = temp_test_dir("seed-open");
        std::fs::write(dir.join("fixture.bin"), &fx.payload).expect("pre-place the file");
        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        mgr.seed(&id).expect("seeding accepted");
        std::thread::sleep(Duration::from_millis(1500));
        let s = mgr.details(&id).expect("job listed");
        assert_eq!(s.state, "Seeding", "nothing was supposed to stop it");
        assert_eq!(s.seed_stop_reason, None, "no invented reason");
        assert!(s.seed_seconds >= 1, "the seed clock is running");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A download that finishes keeps serving on its own when automatic seeding is on,
    /// and what it serves is the bytes it just verified: a real leech takes the whole
    /// torrent from the automatic seed.
    #[test]
    fn automatic_seeding_serves_a_real_leech_after_the_download() {
        let fx = build_fixture("fixture.bin", &[]);
        let seeder = start_loop_seeder(&fx, Duration::ZERO);
        let tracker = start_loop_tracker(
            vec![seeder.addr.parse::<SocketAddr>().expect("seeder addr")],
            1,
            0,
            60,
        );
        let mut meta = fx.meta.clone();
        meta.trackers = vec![tracker.url.clone()];
        let dir = temp_test_dir("auto-seed");
        let mgr = TorrentManager::new(8);
        mgr.set_auto_seed(true);
        let id = mgr
            .add_from_meta(meta, dir.to_str().expect("dir"))
            .expect("accepted");
        let seeding = wait_for(&mgr, &id, 30, |s| {
            s.state == "Seeding" || s.state == "Failed"
        });
        assert_eq!(
            seeding.state, "Seeding",
            "the finished download should have started seeding on its own: {:?}",
            seeding.error
        );
        // asking to seed a job that is already seeding hands back its live port
        let port = mgr.seed(&id).expect("the automatic seed is running");
        let leech_dir = temp_test_dir("auto-seed-leech");
        let cancel = Arc::new(AtomicBool::new(false));
        let noop = |_: u32| {};
        let path = crate::torrent_wire::download_pieces(
            &fx.meta,
            &[format!("127.0.0.1:{port}")],
            &leech_dir,
            &noop,
            &cancel,
        )
        .expect("a leech downloads from the automatic seed");
        assert_eq!(
            std::fs::read(&path).expect("leech file"),
            fx.payload,
            "the automatic seed serves the verified bytes"
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&leech_dir);
    }

    /// A person can stop a running seed: the job lands on `Seeded` (the data is complete
    /// and nothing is serving it), it says a person did it, no limit reason is invented,
    /// and the seed clock stops with the seed.
    #[test]
    fn stop_seeding_stops_a_running_seed_and_says_a_person_did_it() {
        let fx = build_fixture("fixture.bin", &[]);
        let dir = temp_test_dir("seed-stop-person");
        std::fs::write(dir.join("fixture.bin"), &fx.payload).expect("pre-place the file");
        let mgr = TorrentManager::new(4);
        mgr.set_seed_outcome_path(Some(dir.join("outcomes.json")));
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        mgr.seed(&id).expect("seeding accepted");
        let stopped = mgr
            .stop_seeding(&id)
            .expect("a running seed can be stopped");
        assert_eq!(
            stopped.state, "Seeded",
            "the data is complete, the seed ended"
        );
        assert_eq!(
            stopped.seed_stopped_by.as_deref(),
            Some("person"),
            "a person stopped it"
        );
        assert_eq!(stopped.seed_stop_reason, None, "no invented limit reason");
        let first = mgr.details(&id).expect("job listed").seed_seconds;
        std::thread::sleep(Duration::from_millis(1100));
        let second = mgr.details(&id).expect("job listed").seed_seconds;
        assert_eq!(first, second, "a stopped seed's clock stops with it");
        // and a second stop is refused, naming the state it is actually in
        let err = mgr.stop_seeding(&id).expect_err("nothing is seeding now");
        assert!(err.contains("not seeding"), "{err}");
        assert!(err.contains("Seeded"), "names the real state: {err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The reason a seed stopped survives a restart: a new manager reads the ending from
    /// the file the first one wrote, so a seed that hit the time limit still says so after
    /// the app is reopened instead of reverting to a blank "stopped".
    #[test]
    fn a_seed_ending_survives_a_new_manager() {
        let fx = build_fixture("fixture.bin", &[]);
        let dir = temp_test_dir("seed-ending-restart");
        std::fs::write(dir.join("fixture.bin"), &fx.payload).expect("pre-place the file");
        let path = dir.join("outcomes.json");
        let mgr = TorrentManager::new(4);
        mgr.set_seed_outcome_path(Some(path.clone()));
        mgr.set_seeding_rules(SeedingRules {
            ratio: None,
            time_limit_secs: Some(1),
        });
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        mgr.seed(&id).expect("seeding accepted");
        let stopped = wait_for(&mgr, &id, 15, |s| s.state == "Seeded");
        assert_eq!(
            stopped.seed_stopped_by.as_deref(),
            Some("time"),
            "the time limit ended it"
        );
        let infohash = stopped.infohash.clone();
        // the app closing: no jobs survive it, the file does
        drop(mgr);
        let reopened = TorrentManager::new(4);
        reopened.set_seed_outcome_path(Some(path));
        let kept = reopened
            .seed_outcome(&infohash)
            .expect("the ending was written to disk");
        assert_eq!(kept.stopped_by, "time");
        assert!(
            kept.reason
                .as_deref()
                .unwrap_or_default()
                .contains("time limit"),
            "the reason itself is kept: {:?}",
            kept.reason
        );
        assert!(
            kept.seed_seconds >= 1,
            "the run it had is kept, not zeroed: {}",
            kept.seed_seconds
        );
        assert!(!kept.stopped_at.is_empty(), "when it ended is kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same automatic seed obeys the seeding rules: with a one-second limit it stops
    /// itself and says why.
    #[test]
    fn an_automatic_seed_obeys_the_time_limit() {
        let fx = build_fixture("fixture.bin", &[]);
        let seeder = start_loop_seeder(&fx, Duration::ZERO);
        let tracker = start_loop_tracker(
            vec![seeder.addr.parse::<SocketAddr>().expect("seeder addr")],
            1,
            0,
            60,
        );
        let mut meta = fx.meta.clone();
        meta.trackers = vec![tracker.url.clone()];
        let dir = temp_test_dir("auto-seed-limit");
        let mgr = TorrentManager::new(8);
        mgr.set_auto_seed(true);
        mgr.set_seeding_rules(SeedingRules {
            ratio: None,
            time_limit_secs: Some(1),
        });
        let id = mgr
            .add_from_meta(meta, dir.to_str().expect("dir"))
            .expect("accepted");
        let stopped = wait_for(&mgr, &id, 40, |s| {
            s.state == "Seeded" && s.seed_stop_reason.is_some()
        });
        let reason = stopped
            .seed_stop_reason
            .clone()
            .expect("the automatic seed stopped on its own");
        assert!(
            reason.contains("time limit"),
            "reason must name the limit: {reason}"
        );
        assert!(stopped.seed_seconds >= 1, "a real seed ran first");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Automatic seeding is off unless it is asked for: a finished download stays
    /// finished, and nothing claims it seeded.
    #[test]
    fn automatic_seeding_stays_off_by_default() {
        let fx = build_fixture("fixture.bin", &[]);
        let seeder = start_loop_seeder(&fx, Duration::ZERO);
        let tracker = start_loop_tracker(
            vec![seeder.addr.parse::<SocketAddr>().expect("seeder addr")],
            1,
            0,
            60,
        );
        let mut meta = fx.meta.clone();
        meta.trackers = vec![tracker.url.clone()];
        let dir = temp_test_dir("auto-seed-off");
        let mgr = TorrentManager::new(8);
        assert!(!mgr.auto_seed(), "the default is off");
        let id = mgr
            .add_from_meta(meta, dir.to_str().expect("dir"))
            .expect("accepted");
        let done = wait_for(&mgr, &id, 30, |s| {
            s.state == "Completed" || s.state == "Failed"
        });
        assert_eq!(done.state, "Completed", "honest error: {:?}", done.error);
        std::thread::sleep(Duration::from_millis(500));
        let s = mgr.details(&id).expect("job listed");
        assert_eq!(s.state, "Completed", "no seed started behind our back");
        assert_eq!(s.seed_seconds, 0, "nothing was seeded");
        assert_eq!(s.seed_stop_reason, None, "no invented reason");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One peer is one address: the dual-stack listener reports an IPv4 peer as
    /// `::ffff:a.b.c.d`, and that has to count against the same address as `a.b.c.d` or
    /// one host holds two slots and slips past the per-address limit.
    #[test]
    fn a_v4_mapped_address_is_the_same_peer_as_the_v4_one() {
        let mapped: SocketAddr = "[::ffff:127.0.0.1]:6881".parse().expect("addr");
        assert_eq!(plain_address(mapped).to_string(), "127.0.0.1:6881");
        let v6: SocketAddr = "[::1]:6881".parse().expect("addr");
        assert_eq!(plain_address(v6), v6, "a real IPv6 peer keeps its address");
        let v4: SocketAddr = "10.0.0.1:80".parse().expect("addr");
        assert_eq!(plain_address(v4), v4);
    }

    /// The seed listens on one dual-stack socket, and an IPv6 peer on `::1` really
    /// downloads and verifies the whole torrent from it. The run states which listener it
    /// got, so a host that refuses the dual-stack socket cannot be mistaken for a pass.
    #[test]
    fn an_ipv6_leech_downloads_from_the_dual_stack_seed() {
        let fx = build_fixture("fixture.bin", &[]);
        let dir = temp_test_dir("seed-v6");
        std::fs::write(dir.join("fixture.bin"), &fx.payload).expect("pre-place the file");
        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        let port = mgr.seed(&id).expect("seeding accepted");
        let kind = mgr
            .details(&id)
            .expect("job listed")
            .seed_listener
            .expect("the run says which listener it got");
        assert!(
            kind == "dual-stack [::]" || kind == "ipv4 only",
            "unexpected listener kind: {kind}"
        );
        if kind != "dual-stack [::]" {
            eprintln!("[seed] this host refused the dual-stack listener; IPv6 not proven here");
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        let leech_dir = temp_test_dir("seed-v6-leech");
        let cancel = Arc::new(AtomicBool::new(false));
        let noop = |_: u32| {};
        let path = crate::torrent_wire::download_pieces(
            &fx.meta,
            &[format!("[::1]:{port}")],
            &leech_dir,
            &noop,
            &cancel,
        )
        .expect("an IPv6 leech downloads from the dual-stack seed");
        assert_eq!(
            std::fs::read(&path).expect("leech file"),
            fx.payload,
            "byte-exact over IPv6"
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&leech_dir);
    }

    // ─────────────────── multi-file swarm tests (R5-TR-A-E) ───────────────────

    #[test]
    fn multi_file_full_download_matches_payload_sha256() {
        let fx = multi_fx();
        let seeder = start_loop_seeder(&wrap_multi(&fx), Duration::ZERO);
        let tracker = start_loop_tracker(
            vec![seeder.addr.parse::<SocketAddr>().expect("seeder addr")],
            1,
            0,
            60,
        );
        let mut meta = fx.meta.clone();
        meta.trackers = vec![tracker.url.clone()];
        let dir = temp_test_dir("mf-full");
        let mgr = TorrentManager::new(8);
        let id = mgr
            .add_from_meta(meta, dir.to_str().expect("dir"))
            .expect("accepted");
        let done = wait_for(&mgr, &id, 30, |s| {
            s.state == "Completed" || s.state == "Failed"
        });
        assert_eq!(done.state, "Completed", "honest error: {:?}", done.error);
        assert_eq!(done.pieces_total, 2);
        assert_eq!(done.pieces_done, 2);
        assert_eq!(done.downloaded_bytes, 32768);
        assert_eq!(done.total_size, 32768);
        // the multi layout lands under the torrent-name root, files byte-exact
        let root = done.file_path.expect("torrent root recorded");
        assert_eq!(
            PathBuf::from(&root),
            dir.join("mfx-root"),
            "root = folder/<torrent name>"
        );
        let alpha = std::fs::read(PathBuf::from(&root).join("alpha.bin")).expect("alpha on disk");
        let beta = std::fs::read(PathBuf::from(&root).join("nested").join("beta.bin"))
            .expect("beta on disk");
        assert_eq!(alpha, fx.alpha, "alpha.bin byte-exact");
        assert_eq!(
            beta, fx.beta,
            "nested/beta.bin byte-exact (nested parents really created)"
        );
        // SHA-256 per file and of the whole payload, against the fixture bytes
        assert_eq!(
            crate::integrity::sha256_hex(&alpha),
            crate::integrity::sha256_hex(&fx.alpha)
        );
        assert_eq!(
            crate::integrity::sha256_hex(&beta),
            crate::integrity::sha256_hex(&fx.beta)
        );
        assert_eq!(
            crate::integrity::sha256_hex(&fx.payload[..]),
            crate::integrity::sha256_hex(&fx.payload)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // XR-A named edge (R5 cross-review → integration wave): a recheck AFTER a file of
    // a completed multi-file payload was deleted from outside the program must be an
    // HONEST named refusal (the checker names the missing file), never a silent pass,
    // and with the exact bytes restored it verifies every piece again — proof the
    // multi-file recheck really reads the disk both times.
    #[test]
    fn multi_file_recheck_after_file_deletion_names_the_missing_file_and_recovers_on_restore() {
        let fx = multi_fx();
        let seeder = start_loop_seeder(&wrap_multi(&fx), Duration::ZERO);
        let tracker = start_loop_tracker(
            vec![seeder.addr.parse::<SocketAddr>().expect("seeder addr")],
            1,
            0,
            60,
        );
        let mut meta = fx.meta.clone();
        meta.trackers = vec![tracker.url.clone()];
        let dir = temp_test_dir("mf-recheck-del");
        let mgr = TorrentManager::new(8);
        let id = mgr
            .add_from_meta(meta, dir.to_str().expect("dir"))
            .expect("accepted");
        let done = wait_for(&mgr, &id, 30, |s| {
            s.state == "Completed" || s.state == "Failed"
        });
        assert_eq!(done.state, "Completed", "honest error: {:?}", done.error);
        let root = PathBuf::from(done.file_path.expect("root"));
        // the deletion simulates the owner removing files outside the program
        std::fs::remove_file(root.join("alpha.bin")).expect("delete alpha.bin");
        let err = mgr
            .recheck(&id)
            .expect_err("recheck must refuse when a laid-out file is gone from disk");
        assert!(
            err.contains("cannot read") && err.contains("alpha.bin"),
            "the refusal names the missing file, not a generic error: {err}"
        );
        // restore the EXACT bytes → the recheck really verifies from disk again (2/2)
        std::fs::write(root.join("alpha.bin"), &fx.alpha).expect("restore alpha.bin");
        let st = mgr
            .recheck(&id)
            .expect("recheck succeeds with the payload restored");
        assert_eq!(st.pieces_total, 2);
        assert_eq!(
            st.pieces_done, 2,
            "both pieces verified after the honest restore"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn multi_file_loopback_swarm_downloads_only_selected_files() {
        let fx = multi_fx();
        // the stalled seeder makes the priority set deterministic: even the fastest
        // announce round cannot deliver a piece before the 400 ms handshake stall
        // ends (same determinism trick as the pause test)
        let seeder = start_loop_seeder(&wrap_multi(&fx), Duration::from_millis(400));
        let tracker = start_loop_tracker(
            vec![seeder.addr.parse::<SocketAddr>().expect("seeder addr")],
            1,
            0,
            60,
        );
        let mut meta = fx.meta.clone();
        meta.trackers = vec![tracker.url.clone()];
        let dir = temp_test_dir("mf-select");
        let mgr = TorrentManager::new(8);
        let id = mgr
            .add_from_meta(meta, dir.to_str().expect("dir"))
            .expect("accepted");
        // skip nested/beta.bin (file index 1). The SPANNING piece 1 is still wanted
        // because alpha.bin needs its 3616-byte tail — the documented selection rule.
        mgr.set_files_priority(&fx.meta.infohash, vec![(1, SKIP)])
            .expect("skip beta");
        assert_eq!(
            mgr.files_priority(&fx.meta.infohash).expect("read back"),
            vec![2, -1]
        );
        let done = wait_for(&mgr, &id, 30, |s| {
            s.state == "Completed" || s.state == "Failed"
        });
        assert_eq!(done.state, "Completed", "honest error: {:?}", done.error);
        let root = PathBuf::from(done.file_path.expect("root"));
        let alpha = std::fs::read(root.join("alpha.bin")).expect("alpha on disk");
        assert_eq!(
            alpha, fx.alpha,
            "alpha.bin is byte-exact although its neighbor was skipped"
        );
        assert!(
            !root.join("nested").join("beta.bin").exists(),
            "beta.bin must NOT be created"
        );
        // honest counters: BOTH pieces were received and SHA-1-verified (piece 1
        // spans both files), so received = full payload even though only alpha hit disk
        assert_eq!(done.pieces_done, 2);
        assert_eq!(done.downloaded_bytes, 32768);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn multi_file_recheck_across_file_boundaries() {
        let fx = multi_fx();
        let seeder = start_loop_seeder(&wrap_multi(&fx), Duration::ZERO);
        let tracker = start_loop_tracker(
            vec![seeder.addr.parse::<SocketAddr>().expect("seeder addr")],
            1,
            0,
            60,
        );
        let mut meta = fx.meta.clone();
        meta.trackers = vec![tracker.url.clone()];
        let dir = temp_test_dir("mf-recheck");
        let mgr = TorrentManager::new(8);
        let id = mgr
            .add_from_meta(meta, dir.to_str().expect("dir"))
            .expect("accepted");
        let done = wait_for(&mgr, &id, 30, |s| {
            s.state == "Completed" || s.state == "Failed"
        });
        assert_eq!(done.state, "Completed", "honest error: {:?}", done.error);

        // corrupt ONE byte inside beta's portion of the SPANNING piece 1:
        // global byte 25000 (piece 1 = [16384, 32768)) = beta.bin offset 5000;
        // alpha's own bytes stay perfect — only a boundary-crossing check can see this
        let beta_path = dir.join("mfx-root").join("nested").join("beta.bin");
        let mut corrupt = std::fs::read(&beta_path).expect("beta");
        assert_eq!(corrupt.len(), fx.beta.len());
        corrupt[5000] ^= 0xFF;
        std::fs::write(&beta_path, &corrupt).expect("write corrupt beta");

        let s = mgr.recheck(&id).expect("recheck runs on the multi layout");
        assert_eq!(s.state, "Failed");
        assert_eq!(s.pieces_done, 1, "only piece 0 (alpha-only) still verifies");
        assert_eq!(s.downloaded_bytes, fx.piece_len as i64);
        let err = s.error.expect("honest error naming the corrupt piece");
        assert!(
            err.contains("piece 1"),
            "the spanning piece is named: {err}"
        );

        // restore beta → every piece verifies again across the boundary
        std::fs::write(&beta_path, &fx.beta).expect("restore beta");
        let s2 = mgr.recheck(&id).expect("recheck after restore");
        assert_eq!(s2.state, "Completed");
        assert_eq!(s2.pieces_done, 2);
        assert_eq!(s2.pieces_total, 2);
        assert_eq!(s2.downloaded_bytes, fx.payload.len() as i64);
        assert_eq!(s2.error, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn multi_file_seed_serves_spanning_pieces_to_a_leech_that_verifies() {
        let fx = multi_fx();
        let dir = temp_test_dir("mf-seed");
        // the complete multi-file layout is already on disk (no tracker needed)
        flush_selected_files(&fx.payload, &fx.meta, &dir.join("mfx-root"), &[2, 2])
            .expect("pre-place the layout");
        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        let port = mgr
            .seed(&id)
            .expect("seeding accepted with a verified multi layout");
        let s = mgr.details(&id).expect("job listed");
        assert_eq!(
            s.state, "Seeding",
            "explicit seed() is the only path to Seeding"
        );
        // a real leech (our multi path over the same BT wire) downloads and
        // SHA-1-verifies every piece — the seeder serves the SPANNING piece from
        // BOTH files through torrent_files::read_global_range
        let leech_dir = temp_test_dir("mf-seed-leech");
        let cancel = Arc::new(AtomicBool::new(false));
        let noop = |_: u32| {};
        let root = download_pieces_multi(
            &fx.meta,
            &[torrent_wire::PeerHint::tcp(format!("127.0.0.1:{port}"))],
            &leech_dir,
            &[2, 2],
            &noop,
            &cancel,
            crate::torrent_wire::PeerCrypto::Off,
            torrent_wire::PeerTransport::Tcp,
            None,
        )
        .expect("leech download from our multi seeder succeeds");
        assert_eq!(
            std::fs::read(root.join("alpha.bin")).expect("leech alpha"),
            fx.alpha
        );
        assert_eq!(
            std::fs::read(root.join("nested").join("beta.bin")).expect("leech beta"),
            fx.beta
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&leech_dir);
    }

    // ─────────────────── R5-TR-A-F fix-round regressions ───────────────────

    #[test]
    fn the_multi_file_path_honours_the_require_encryption_policy() {
        let fx = multi_fx();
        let dir = temp_test_dir("mf-crypto");
        flush_selected_files(&fx.payload, &fx.meta, &dir.join("mfx-root"), &[2, 2])
            .expect("pre-place the layout");
        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        let port = mgr.seed(&id).expect("seeding accepted");
        let leech_dir = temp_test_dir("mf-crypto-leech");
        let cancel = Arc::new(AtomicBool::new(false));
        let noop = |_: u32| {};
        let err = download_pieces_multi(
            &fx.meta,
            &[torrent_wire::PeerHint::tcp(format!("127.0.0.1:{port}"))],
            &leech_dir,
            &[2, 2],
            &noop,
            &cancel,
            crate::torrent_wire::PeerCrypto::RequireEncrypted,
            torrent_wire::PeerTransport::Tcp,
            None,
        )
        .expect_err("our own seeder speaks plaintext, so a require policy must refuse it");
        assert!(
            err.contains("MSE handshake"),
            "the refusal names the reason: {err}"
        );
        let _ = mgr.remove(&id);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&leech_dir);
    }

    #[test]
    fn a_piece_count_larger_than_the_payload_is_refused_not_panicked() {
        // R5-TR-A-F (challenge N1, mission-required regression name): a crafted torrent
        // with MORE piece hashes than its payload covers used to underflow `end - begin`
        // in check_pieces_on_disk (`attempt to subtract with overflow`) — reachable from
        // recheck/seed with NO network: 100 real bytes + 2 hashes suffice. The extra
        // hash is refused with a named error now, never a panic.
        use crate::torrent_meta::{encode, from_bytes, BValue};
        let data: Vec<u8> = (0..100u32).map(|k| k as u8).collect();
        let mut hashes = Vec::new();
        hashes.extend_from_slice(Sha1::digest(&data).as_slice()); // piece 0: real hash
        hashes.extend_from_slice(&[0x5Au8; 20]); // piece 1: an EXTRA hash, no bytes behind it
        let doc = encode(&BValue::Dict(vec![(
            b"info".to_vec(),
            BValue::Dict(vec![
                (b"name".to_vec(), BValue::Bytes(b"short.bin".to_vec())),
                (b"length".to_vec(), BValue::Int(100)),
                (b"piece length".to_vec(), BValue::Int(16384)),
                (b"pieces".to_vec(), BValue::Bytes(hashes)),
            ]),
        )]));
        let meta = from_bytes(&doc).expect("the crafted document parses");
        let dir = temp_test_dir("n1");
        std::fs::write(dir.join("short.bin"), &data).expect("place the 100-byte payload");
        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_meta(meta, dir.to_str().expect("dir"))
            .expect("accepted");
        mgr.pause(&id).expect("pause before the recheck");
        // recheck: named refusal, NOT an arithmetic panic
        let err = mgr
            .recheck(&id)
            .expect_err("the extra piece hash is refused");
        assert!(
            err.contains("2 piece hashes but the payload covers only 100 bytes"),
            "the named refusal: {err}"
        );
        assert!(err.contains("piece 1 starts beyond the payload"), "{err}");
        // seed refuses the same document, same reason, no panic
        let err = mgr.seed(&id).expect_err("seed refuses the extra hash too");
        assert!(err.contains("starts beyond the payload"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_one_entry_files_list_is_not_flattened_through_sanitize() {
        // R5-TR-A-F (challenge C3): a `files` list with ONE entry used to walk the
        // single-file route, where sanitize FLATTENS its multi-component path
        // ("Season 1/file.mkv" → "Season 1_file.mkv" outside the torrent root). With
        // the parser's from_files_list flag the torrent keeps the BitTorrent-standard
        // multi-file layout — proven here against a REAL recheck: only the multi route
        // can find the layout at folder/Show/Season 1/file.mkv.
        use crate::torrent_meta::{encode, from_bytes, BValue};
        let data: Vec<u8> = (0..1024u32).map(|k| k as u8).collect();
        let mut hashes = Vec::new();
        hashes.extend_from_slice(Sha1::digest(&data).as_slice());
        let doc = encode(&BValue::Dict(vec![(
            b"info".to_vec(),
            BValue::Dict(vec![
                (b"name".to_vec(), BValue::Bytes(b"Show".to_vec())),
                (b"piece length".to_vec(), BValue::Int(16384)),
                (b"pieces".to_vec(), BValue::Bytes(hashes)),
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
        )]));
        let meta = from_bytes(&doc).expect("parses");
        assert!(meta.from_files_list && meta.files.len() == 1);
        let dir = temp_test_dir("c3");
        // the layout on disk EXACTLY as BitTorrent reference clients lay it out
        flush_selected_files(&data, &meta, &dir.join("Show"), &[2]).expect("place the layout");
        assert!(dir.join("Show").join("Season 1").join("file.mkv").is_file());
        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_meta(meta, dir.to_str().expect("dir"))
            .expect("accepted");
        mgr.pause(&id).expect("pause before the recheck");
        let s = mgr
            .recheck(&id)
            .expect("recheck routes the one-entry files list through the MULTI layout");
        assert_eq!(s.state, "Completed", "honest error: {:?}", s.error);
        assert_eq!(s.pieces_done, 1);
        assert_eq!(
            PathBuf::from(s.file_path.expect("root")),
            dir.join("Show"),
            "root = folder/<info.name> — NOT the flattened folder/Season 1_file.mkv"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_and_directory_path_collision_is_refused_before_any_download() {
        // R5-TR-A-F (owner fix list 6): before the job starts, a layout where one file's
        // path is another file's directory (`alpha.bin` AND `alpha.bin/x.bin`) is
        // refused with the named pre-flight error — BEFORE any peer is contacted, so
        // no partial tree and no confusing mid-flush io error can ever happen.
        use crate::torrent_meta::{encode, from_bytes, BValue};
        let payload = vec![0x44u8; 160];
        let mut hashes = Vec::new();
        hashes.extend_from_slice(Sha1::digest(&payload).as_slice());
        let doc = encode(&BValue::Dict(vec![(
            b"info".to_vec(),
            BValue::Dict(vec![
                (b"name".to_vec(), BValue::Bytes(b"coll-root".to_vec())),
                (b"piece length".to_vec(), BValue::Int(16384)),
                (b"pieces".to_vec(), BValue::Bytes(hashes)),
                (
                    b"files".to_vec(),
                    BValue::List(vec![
                        BValue::Dict(vec![
                            (b"length".to_vec(), BValue::Int(100)),
                            (
                                b"path".to_vec(),
                                BValue::List(vec![BValue::Bytes(b"alpha.bin".to_vec())]),
                            ),
                        ]),
                        BValue::Dict(vec![
                            (b"length".to_vec(), BValue::Int(60)),
                            (
                                b"path".to_vec(),
                                BValue::List(vec![
                                    BValue::Bytes(b"alpha.bin".to_vec()),
                                    BValue::Bytes(b"x.bin".to_vec()),
                                ]),
                            ),
                        ]),
                    ]),
                ),
            ]),
        )]));
        let meta = from_bytes(&doc).expect("parses");
        let dir = temp_test_dir("coll-dl");
        let cancel = Arc::new(AtomicBool::new(false));
        let noop = |_: u32| {};
        let err = download_pieces_multi(
            &meta,
            &[],
            &dir,
            &[2, 2],
            &noop,
            &cancel,
            crate::torrent_wire::PeerCrypto::Off,
            torrent_wire::PeerTransport::Tcp,
            None,
        )
        .expect_err("the collision must be refused");
        assert!(
            err.contains("torrent layout collision"),
            "the named pre-flight refusal: {err}"
        );
        assert!(err.contains("alpha.bin"), "{err}");
        assert!(
            !err.contains("all peers failed"),
            "the pre-flight fires BEFORE any peer contact: {err}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn seeding_refuses_a_corrupted_layout_instead_of_panicking() {
        // R5-TR-A-F (owner fix list, minors): the seed guard — refusing to serve bytes
        // that fail SHA-1 verification — is pinned by a live test: one corrupted byte
        // inside beta's span (the SPANNING piece 1) makes seed() return the literal
        // refusal naming the bad piece, and the process keeps running (no panic).
        let fx = multi_fx();
        let dir = temp_test_dir("seed-guard");
        flush_selected_files(&fx.payload, &fx.meta, &dir.join("mfx-root"), &[2, 2])
            .expect("place the layout");
        let beta_path = dir.join("mfx-root").join("nested").join("beta.bin");
        let mut corrupt = std::fs::read(&beta_path).expect("beta");
        corrupt[0] ^= 0xFF; // global byte 20000 — inside the SPANNING piece 1
        std::fs::write(&beta_path, &corrupt).expect("corrupt beta");
        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("accepted");
        let err = mgr
            .seed(&id)
            .expect_err("the seed guard refuses corrupted data");
        assert!(err.contains("piece 1"), "the bad piece is named: {err}");
        assert!(
            err.contains("refusing to seed data that does not match the torrent"),
            "{err}"
        );
        assert_ne!(
            mgr.details(&id).expect("job alive").state,
            "Seeding",
            "no seeding state was entered"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_files_priority_locates_by_infohash_rejects_bad_input_and_clamps() {
        let fx = multi_fx();
        let dir = temp_test_dir("mf-prio");
        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("accepted");
        // unknown id AND unknown infohash carry the literal refusal pattern
        let err = mgr
            .set_files_priority("no-such-hash", vec![(0, 2)])
            .expect_err("unknown");
        assert!(err.contains("no torrent job"), "{err}");
        // out-of-range file index
        let err = mgr
            .set_files_priority(&fx.meta.infohash, vec![(5, 2)])
            .expect_err("bad index");
        assert_eq!(err, "file index 5 out of range (torrent has 2 files)");
        // clamping: 9 → 2, -5 → −1 (Skip); lookup works by infohash and by id
        mgr.set_files_priority(&fx.meta.infohash, vec![(0, 9), (1, -5)])
            .expect("clamped set");
        assert_eq!(
            mgr.files_priority(&fx.meta.infohash).expect("by infohash"),
            vec![2, -1]
        );
        mgr.set_files_priority(&id, vec![(1, 2)]).expect("by id");
        assert_eq!(mgr.files_priority(&id).expect("by id read"), vec![2, 2]);
        // validate-all-before-apply: a mixed batch applies NOTHING when any index is bad
        let err = mgr
            .set_files_priority(&fx.meta.infohash, vec![(0, -1), (7, 2)])
            .expect_err("mixed bad");
        assert_eq!(err, "file index 7 out of range (torrent has 2 files)");
        assert_eq!(
            mgr.files_priority(&fx.meta.infohash).expect("unchanged"),
            vec![2, 2]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_file_list_carries_the_priorities_the_engine_actually_holds() {
        let fx = multi_fx();
        let dir = temp_test_dir("files-list");
        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("accepted");
        // never written: every file is Normal, and the list says so instead of "no priority"
        let files = mgr.files(&id).expect("the job exists");
        assert_eq!(files.len(), fx.meta.files.len());
        assert!(files.iter().all(|f| f.priority == 2), "{files:?}");
        assert_eq!(files[0].index, 0);
        assert_eq!(files[0].name, fx.meta.files[0].name);
        assert_eq!(files[0].size, fx.meta.files[0].size);
        // a written priority is the one the list reports, clamped exactly like the setter
        mgr.set_files_priority(&id, vec![(0, 9), (1, -5)])
            .expect("clamped set");
        let files = mgr.files(&id).expect("the job exists");
        assert_eq!(
            files.iter().map(|f| f.priority).collect::<Vec<_>>(),
            vec![2, -1],
            "the Files tab must show what the download path obeys"
        );
        // an unknown job is None, not an empty list
        assert!(mgr.files("no-such-job").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_files_priority_refuses_magnet_without_metadata() {
        let fx = multi_fx();
        let tracker = start_loop_tracker(
            vec!["127.0.0.1:9".parse::<SocketAddr>().expect("addr")],
            1,
            0,
            60,
        );
        let uri = format!(
            "magnet:?xt=urn:btih:{}&dn=mfx&tr={}",
            fx.meta.infohash,
            percent_encode(&tracker.url)
        );
        let dir = temp_test_dir("mf-prio-magnet");
        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_magnet(&uri, dir.to_str().expect("dir"))
            .expect("magnet accepted");
        // the unreachable tracker (127.0.0.1:9) can never deliver metadata: by id…
        let err = mgr
            .set_files_priority(&id, vec![(0, 2)])
            .expect_err("no metadata yet");
        assert!(
            err.contains("has no metadata yet"),
            "the literal refusal: {err}"
        );
        // …and by infohash (proving the infohash lookup found this very job)
        let err = mgr
            .set_files_priority(&fx.meta.infohash, vec![(0, 2)])
            .expect_err("no metadata yet");
        assert!(err.contains("has no metadata yet"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Deliberate poison test: a thread panicking while holding a manager mutex must
    /// NOT take the manager down. The panicking section poisons the mutex; every
    /// subsequent call goes through `lock_ok`, recovers the guard via
    /// `poisoned.into_inner()`, and the manager keeps operating — with the data that
    /// was written before the panic still visible afterwards.
    #[test]
    fn poisoned_mutex_still_operational_after_panic() {
        // (a) a small manager state: one real fixture job, paused so its worker is
        //     quiescent and the poison/recovery sequence below is deterministic
        let fx = build_fixture("poison.bin", &[]);
        let dir = temp_test_dir("poison");
        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("job registered");
        mgr.pause(&id).expect("pause before poisoning");

        // (b) deliberate poison #1 — the job's inner mutex. Every lock in this file
        //     goes through lock_ok, including this one: poisoning is caused by the
        //     guard's unwind drop, not by how the guard was acquired. The closure
        //     locks, mutates a marker field, and panics while still holding the
        //     guard; catch_unwind contains the deliberate panic so only the mutex
        //     is poisoned, not the test.
        let job_arc = lock_ok(&mgr.jobs).get(&id).cloned().expect("job handle");
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut g = lock_ok(&job_arc);
            g.name = "poisoned-while-locked".to_string();
            panic!("deliberate poison while holding the job mutex");
        }));
        assert!(unwound.is_err(), "the deliberate panic must unwind");
        assert!(job_arc.is_poisoned(), "the job mutex is really poisoned");

        // deliberate poison #2 — the manager's jobs map itself
        let unwound_map = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut jobs = lock_ok(&mgr.jobs);
            jobs.reserve(64); // real mutation while the lock is held
            panic!("deliberate poison while holding the jobs map mutex");
        }));
        assert!(unwound_map.is_err(), "the deliberate map panic must unwind");
        assert!(
            mgr.jobs.is_poisoned(),
            "the jobs map mutex is really poisoned"
        );

        // (c) the manager CONTINUES working: each call below goes through lock_ok,
        //     recovers the poisoned mutexes, and the data mutated before the panic
        //     is visible afterwards
        let s = mgr
            .details(&id)
            .expect("details works through recovered poisoned mutexes");
        assert_eq!(
            s.name, "poisoned-while-locked",
            "data mutated before the panic is visible after recovery"
        );
        assert_eq!(s.state, "Paused", "state survived the poison untouched");

        mgr.resume(&id)
            .expect("resume works through the poisoned+recovered job mutex");
        let s2 = mgr.details(&id).expect("details after resume");
        assert_eq!(s2.state, "Downloading", "resume put the job back to work");
        assert_eq!(
            s2.name, "poisoned-while-locked",
            "recovered data survives the resume"
        );

        // add() through the recovered jobs map, list() through it as well
        let fx2 = build_fixture("after-poison.bin", &[]);
        let id2 = mgr
            .add_from_meta(fx2.meta.clone(), dir.to_str().expect("dir"))
            .expect("add works through the recovered jobs map");
        let listed = mgr.list();
        assert_eq!(
            listed.len(),
            2,
            "both jobs listed through the recovered map"
        );
        assert!(
            listed
                .iter()
                .any(|j| j.id == id && j.name == "poisoned-while-locked"),
            "the poisoned job's recovered data shows in list()"
        );
        assert!(
            listed.iter().any(|j| j.id == id2),
            "the newly added job shows in list()"
        );

        // remove() through the recovered locks closes the lifecycle cleanly
        mgr.remove(&id)
            .expect("remove works through recovered locks");
        mgr.remove(&id2).expect("remove works for the second job");
        assert!(
            mgr.list().is_empty(),
            "map empty after removals through recovered locks"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── the DHT serving node is started by the product, not only by tests ─────

    /// A foreign client is a plain UDP socket speaking raw KRPC: if the node answers that,
    /// it answers anything.
    fn raw_krpc_ping(addr: std::net::SocketAddr) -> String {
        // Windows refuses a send to the unspecified address (WSAEADDRNOTAVAIL, 10049) while
        // Linux quietly treats 0.0.0.0 as loopback. The node binds 0.0.0.0:0 on purpose - a
        // DHT node has to hear peers from anywhere - so the test addresses it as loopback and
        // keeps the port.
        let addr = if addr.ip().is_unspecified() {
            std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, addr.port()))
        } else {
            addr
        };
        let mut query = b"d1:ad2:id20:".to_vec();
        query.extend_from_slice(&[7u8; 20]);
        query.extend_from_slice(b"e1:q4:ping1:t2:aa1:y1:qe");
        let sock = std::net::UdpSocket::bind("127.0.0.1:0").expect("client socket");
        sock.set_read_timeout(Some(Duration::from_millis(3000)))
            .expect("timeout");
        sock.connect(addr).expect("connect to the node");
        // UDP has no retry: the node's serve loop takes one datagram per idle timeout, so a
        // loaded machine can miss a single ping. Ask a few times before calling it dead.
        let mut last = String::new();
        for _ in 0..10 {
            sock.send(&query).expect("send ping");
            let mut buf = [0u8; 2048];
            match sock.recv(&mut buf) {
                Ok(n) => return String::from_utf8_lossy(&buf[..n]).to_string(),
                Err(e) => last = e.to_string(),
            }
        }
        panic!("the node never answered a ping: {last}")
    }

    #[test]
    fn the_dht_serving_node_starts_and_answers_a_foreign_ping() {
        let mgr = TorrentManager::new(4);
        mgr.set_dht_serving(true);
        let addr = mgr.start_dht_node().expect("the serving node starts");
        assert_ne!(addr.port(), 0, "a real bound UDP port, not a placeholder");
        assert!(mgr.dht_node_running(), "the node thread is running");
        assert_eq!(mgr.dht_node_addr(), Some(addr), "one node, one endpoint");

        let reply = raw_krpc_ping(addr);
        assert!(
            reply.contains("1:y1:r"),
            "the node answered a query: {reply}"
        );
        assert!(
            reply.contains("1:t2:aa"),
            "the transaction id is echoed: {reply}"
        );
        // The counter is bumped by the node's own thread after it answers, so reading it
        // once right after the reply is a race: the reply is already on the wire while the
        // counter is still one line away. Poll with a deadline instead of assuming the
        // scheduling order, and keep the deadline short enough to still fail loudly.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut served = mgr.dht_served_queries();
        while served < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
            served = mgr.dht_served_queries();
        }
        assert!(
            served >= 1,
            "the served counter is measured, not assumed: still {served} five seconds after a reply"
        );

        // idempotent: a second start hands back the same endpoint, not a second node
        assert_eq!(mgr.start_dht_node().expect("second start"), addr);

        mgr.stop_dht_node();
        assert!(!mgr.dht_node_running(), "stop really stops the node");
    }

    // ── the DHT node answering a client that is not ours ──────────────────────

    #[test]
    fn libtorrent_puts_our_dht_node_in_its_routing_table() {
        if !libtorrent_available() {
            return;
        }
        let _serial = live_fixtures::long_counterpart_guard();
        use std::io::BufRead as _;
        let mgr = TorrentManager::new(4);
        mgr.set_dht_serving(true);
        let addr = mgr.start_dht_node().expect("the serving node starts");
        let log = harness_log("dht-answers-a-foreign-query");
        let mut child = std::process::Command::new("python3")
            .arg(libtorrent_script("dht_answers_a_foreign_query.py"))
            .arg(addr.port().to_string())
            .arg(&log)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("python3 runs");
        let stdout = child.stdout.take().expect("piped stdout");
        let mut reported: Option<u32> = None;
        let mut reply_lines: Vec<String> = Vec::new();
        for line in std::io::BufReader::new(stdout).lines() {
            let Ok(line) = line else { continue };
            if let Some(rest) = line.strip_prefix("DHT_NODES ") {
                reported = rest.trim().parse::<u32>().ok();
            }
            if line.starts_with("PKT <== [127.0.0.1:") && line.contains("'y': 'r'") {
                reply_lines.push(line.clone());
            }
            println!("{line}");
        }
        let _ = child.wait();
        let nodes = reported.expect("libtorrent reports how many DHT nodes it holds");
        assert!(
            nodes >= 1,
            "libtorrent never put our node in its routing table: it only does that after the \
             node answered a query, so it got no valid reply from us; its own log is at {}",
            log.display()
        );
        assert!(
            !reply_lines.is_empty(),
            "libtorrent must log the reply it received from us, not only count the node; log \
             at {}",
            log.display()
        );
        // supporting, never the proof: our own count of what we answered
        assert!(mgr.dht_served_queries() >= 1, "our node answered something");
        mgr.stop_dht_node();
    }

    #[test]
    fn the_dht_serving_node_can_be_turned_off() {
        let mgr = TorrentManager::new(4);
        mgr.set_dht_serving(false);
        let error = mgr
            .start_dht_node()
            .expect_err("a turned-off node does not start");
        assert!(error.contains("turned off"), "{error}");
        assert!(!mgr.dht_node_running());
        mgr.ensure_dht_node(); // the job path must never force one on
        assert!(!mgr.dht_node_running(), "ensure honours the setting");

        mgr.set_dht_serving(true);
        assert!(mgr.start_dht_node().is_ok(), "turning it back on starts it");
        mgr.stop_dht_node();
    }

    #[test]
    fn a_job_that_never_touches_the_dht_starts_no_serving_node() {
        let fx = build_fixture("fixture.bin", &[]);
        let dir = temp_test_dir("dhtjob");
        let mgr = TorrentManager::new(4);
        assert!(!mgr.dht_node_running(), "nothing is running before a job");
        // The promise is that the job path never forces a serving node on, so the check has to
        // outlive the moment the job thread starts looking for peers: asserting straight after
        // add_from_bytes measured the race, not the rule, and passed only while the assert won.
        mgr.set_dht_serving(false);
        let _id = mgr
            .add_from_bytes(&fx.doc, dir.to_str().expect("dir"))
            .expect("job added");
        std::thread::sleep(Duration::from_millis(400));
        assert!(
            !mgr.dht_node_running(),
            "a job run with serving switched off must not pay for a serving node"
        );
    }

    #[test]
    fn the_dht_path_starts_the_serving_node() {
        let dir = temp_test_dir("dhtpath");
        let mgr = TorrentManager::new(4);
        // a magnet with no tracker: the only peer source is the DHT, which is the path that
        // must start the serving node. No router answers here, so the lookup itself fails
        // honestly — the node must still be up.
        let uri = format!("magnet:?xt=urn:btih:{}", "ab".repeat(20));
        let _id = mgr
            .add_from_magnet(&uri, dir.to_str().expect("dir"))
            .expect("magnet accepted");
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while std::time::Instant::now() < deadline && !mgr.dht_node_running() {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(
            mgr.dht_node_running(),
            "the DHT-use path starts the serving node"
        );
        mgr.stop_dht_node();
    }

    // ── the libtorrent 2.1.3 counterpart (a real client, not our own code) ─────

    fn libtorrent_script(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/libtorrent")
            .join(name)
    }

    /// `false` (with a printed reason) when this machine has no libtorrent; the harness is a
    /// counterpart proof, so a box without the counterpart skips instead of failing green.
    fn libtorrent_available() -> bool {
        let probe = std::process::Command::new("python3")
            .args(["-c", "import libtorrent; print(libtorrent.version)"])
            .output();
        match probe {
            Ok(out) if out.status.success() => {
                println!(
                    "libtorrent counterpart: {}",
                    String::from_utf8_lossy(&out.stdout).trim()
                );
                true
            }
            // AFRAIM72_REQUIRE_LIBTORRENT=1 (CI sets it, the same way AFRAIM72_REQUIRE_FFMPEG
            // works for the thumbnail test): a proof that quietly skips is not a proof, so a
            // missing counterpart is a failure here, never a green skip.
            Ok(out) if std::env::var_os("AFRAIM72_REQUIRE_LIBTORRENT").is_some() => panic!(
                "AFRAIM72_REQUIRE_LIBTORRENT is set but `python3 -c import libtorrent` failed; \
                 the counterpart proof cannot run and must not skip silently: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ),
            Err(e) if std::env::var_os("AFRAIM72_REQUIRE_LIBTORRENT").is_some() => {
                panic!("AFRAIM72_REQUIRE_LIBTORRENT is set but python3 could not be run: {e}")
            }
            Ok(out) => {
                println!(
                    "SKIP: python3 with libtorrent is not installed here ({}), so the \
                     counterpart proof cannot run; install it with `pip install libtorrent`. \
                     This is the only allowed skip, and it is printed, never silent.",
                    String::from_utf8_lossy(&out.stderr).trim()
                );
                false
            }
            Err(e) => {
                println!(
                    "SKIP: python3 is not runnable here ({e}), so the libtorrent counterpart \
                     proof cannot run; this skip is printed, never silent"
                );
                false
            }
        }
    }

    fn harness_log(name: &str) -> std::path::PathBuf {
        let dir = std::env::var("AFRAIM72_HARNESS_LOG_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir().join("afraim72-harness"));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("{name}.log"));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(format!("{}.stop", path.display()));
        path
    }

    /// How many peer threads one seeding listener really has, read from the OS: the question
    /// is how many threads the program carries, not what our own counter claims.
    ///
    /// `None` when this system does not expose threads that way (no `/proc`), which is the
    /// honest answer: a counter of zero would read as "no threads" and fail an assertion that
    /// has nothing to do with the behaviour under test. The callers skip the thread count in
    /// that case and say why, and the real assertions (open, closed, refused, reason) still run.
    fn seed_peer_threads(port: u16) -> Option<usize> {
        let want = format!("seedpeer-{port}");
        let dir = std::fs::read_dir("/proc/self/task").ok()?;
        Some(
            dir.flatten()
                .filter(|entry| {
                    std::fs::read_to_string(entry.path().join("comm"))
                        .map(|name| name.trim_end() == want)
                        .unwrap_or(false)
                })
                .count(),
        )
    }

    /// The gate on its own: both limits hold, and a slot that goes away comes back.
    #[test]
    fn the_seed_admission_gate_refuses_by_address_and_by_total_and_frees_its_slots() {
        let gate = SeedAdmission::new(SeedLimits {
            total: 5,
            per_address: 2,
        });
        let first: SocketAddr = "10.0.0.1:1000".parse().expect("address");
        let second: SocketAddr = "10.0.0.2:1000".parse().expect("address");
        let mut held = Vec::new();
        for _ in 0..2 {
            held.push(
                gate.admit(first)
                    .expect("two connections from one address are ordinary traffic"),
            );
        }
        assert_eq!(
            gate.admit(first).err(),
            Some(SeedRefusal::PerAddress {
                limit: 2,
                open: 2,
                address: first.ip(),
            }),
            "the third connection from one address must be refused by address, not by total"
        );
        held.push(gate.admit(second).expect("another address"));
        held.push(gate.admit(second).expect("another address again"));
        held.push(
            gate.admit("10.0.0.3:1".parse().expect("address"))
                .expect("fifth"),
        );
        assert_eq!(
            gate.admit("10.0.0.4:1".parse().expect("address")).err(),
            Some(SeedRefusal::Total { limit: 5 }),
            "the total is in force even from a fresh address"
        );
        assert_eq!(gate.open(), 5);
        held.pop();
        assert_eq!(gate.open(), 4, "a permit that goes away frees its slot");
        assert!(
            gate.admit("10.0.0.4:1".parse().expect("address")).is_ok(),
            "the freed slot must be usable again"
        );
    }

    /// A seeder is a public door: before this, every accepted connection became a thread that
    /// lived for that peer's session, so a loop of connects grew the thread count without
    /// bound and any host could stop the program. Now the limit is enforced at accept time,
    /// the excess is closed immediately, and the refusal says why.
    #[test]
    fn a_seeding_listener_refuses_connections_past_its_limits_and_says_why() {
        let fx = build_fixture("fixture.bin", &[]);
        let share = temp_test_dir("seed-limits");
        std::fs::write(share.join("fixture.bin"), &fx.payload).expect("payload on disk");
        let mgr = TorrentManager::new(4);
        mgr.set_seed_limits(SeedLimits {
            total: 6,
            per_address: 3,
        });
        let id = mgr
            .add_from_bytes(&fx.doc, share.to_str().expect("share dir"))
            .expect("job added");
        let port = mgr.seed(&id).expect("our engine seeds");

        // the cheap attack: a loop of connects against three slots
        let mut held = Vec::new();
        for attempt in 0..24 {
            let stream = TcpStream::connect(("127.0.0.1", port))
                .unwrap_or_else(|e| panic!("connect {attempt} failed before any limit: {e}"));
            let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
            held.push(stream);
        }
        std::thread::sleep(Duration::from_millis(500));
        // count while the admitted peers are still connected: the sockets below are dropped
        // by the read loop, and a thread whose peer has gone is supposed to leave with it
        let threads_while_connected = seed_peer_threads(port);

        let mut open = 0;
        let mut closed = 0;
        for mut stream in held {
            let mut one = [0u8; 1];
            match stream.read(&mut one) {
                Ok(0) => closed += 1,
                Ok(n) => panic!("a seeding connection sent {n} bytes before any handshake"),
                // the read timed out: still connected, waiting for our handshake
                Err(_) => open += 1,
            }
        }
        assert_eq!(
            open, 3,
            "the per-address limit is 3, so exactly 3 of the 24 stay connected"
        );
        assert_eq!(closed, 21, "the other 21 are closed, not parked");

        let state = mgr.details(&id).expect("job details");
        assert_eq!(
            state.seed_refused, 21,
            "every refusal is counted: {state:?}"
        );
        let reason = state.seed_last_refusal.clone().unwrap_or_default();
        assert!(
            reason.contains("per-address limit is 3"),
            "the refusal must carry its reason, got {reason:?}"
        );
        match threads_while_connected {
            Some(n) => assert_eq!(
                n, 3,
                "the thread count followed the connection count instead of the limit"
            ),
            None => eprintln!(
                "[seed] this system does not name its threads; the thread count is not measured here"
            ),
        }
        // and the threads leave with their peers: a limit that never releases a slot would
        // turn into a seeder that stops serving after its first three peers
        std::thread::sleep(Duration::from_millis(600));
        match seed_peer_threads(port) {
            Some(n) => assert_eq!(n, 0, "the peer threads must end when their peers do"),
            None => eprintln!("[seed] thread count not measurable on this system"),
        }
    }

    #[test]
    fn libtorrent_downloads_what_our_engine_seeds() {
        if !libtorrent_available() {
            return;
        }
        let _serial = live_fixtures::long_counterpart_guard();
        let fx = build_fixture("fixture.bin", &[]);
        let share = temp_test_dir("lt-seed-share");
        let save = temp_test_dir("lt-download-save");
        let log = harness_log("libtorrent-downloads-from-us");
        std::fs::write(share.join("fixture.bin"), &fx.payload).expect("payload on disk");
        let torrent_path = share.join("fixture.torrent");
        std::fs::write(&torrent_path, &fx.doc).expect("torrent document");

        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_bytes(&fx.doc, share.to_str().expect("share dir"))
            .expect("job added");
        let port = mgr.seed(&id).expect("our engine seeds");
        let expected = hex::encode(Sha1::digest(&fx.payload));

        let out = std::process::Command::new("python3")
            .arg(libtorrent_script("lt_download.py"))
            .arg(&torrent_path)
            .arg(&save)
            .arg(port.to_string())
            .arg(&expected)
            .arg(&log)
            .arg(std::env::var("AFRAIM72_LT_ENC").unwrap_or_else(|_| "prefer".to_string()))
            .output()
            .expect("python3 runs");
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        println!("{stdout}{stderr}");
        assert!(
            out.status.success() && stdout.contains("VERIFIED"),
            "libtorrent did not complete a byte-exact download from our seeder; log at {}",
            log.display()
        );
        assert_eq!(
            std::fs::read(save.join("fixture.bin")).expect("downloaded file"),
            fx.payload,
            "the bytes on libtorrent's disk are ours, byte for byte"
        );
        mgr.stop_dht_node();
    }

    /// The accept path must not depend on the leecher sitting on 127.0.0.1, and it must
    /// still serve a client that has allow_multiple_connections_per_ip switched off - the
    /// setting a swarm uses when it wants one connection per address. Those two facts were
    /// once tangled: an accept-path run failed because the harness dialled 127.0.0.1 at a
    /// peer it had just told to listen on 127.0.0.2, which in a log reads exactly like the
    /// engine refusing the peer. The bind line is printed first and the address is taken
    /// from it, so the harness can never wear that mask again.
    #[test]
    fn libtorrent_on_a_second_loopback_address_downloads_what_our_engine_seeds() {
        if !libtorrent_available() {
            return;
        }
        let _serial = live_fixtures::long_counterpart_guard();
        let fx = build_fixture("fixture.bin", &[]);
        let share = temp_test_dir("lt-seed-share-2nd-addr");
        let save = temp_test_dir("lt-download-save-2nd-addr");
        let log = harness_log("libtorrent-downloads-from-us-2nd-address");
        std::fs::write(share.join("fixture.bin"), &fx.payload).expect("payload on disk");
        let torrent_path = share.join("fixture.torrent");
        std::fs::write(&torrent_path, &fx.doc).expect("torrent document");

        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_bytes(&fx.doc, share.to_str().expect("share dir"))
            .expect("job added");
        let port = mgr.seed(&id).expect("our engine seeds");
        let expected = hex::encode(Sha1::digest(&fx.payload));

        let out = std::process::Command::new("python3")
            .arg(libtorrent_script("lt_download.py"))
            .arg(&torrent_path)
            .arg(&save)
            .arg(port.to_string())
            .arg(&expected)
            .arg(&log)
            .arg("plain")
            .env("AFRAIM72_LT_LISTEN_HOST", "127.0.0.2")
            .env("AFRAIM72_LT_PEER_HOST", "127.0.0.1")
            .env("AFRAIM72_LT_ALLOW_MULTIPLE", "0")
            .output()
            .expect("python3 runs");
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        println!("{stdout}{stderr}");

        let harness = std::fs::read_to_string(&log).unwrap_or_default();
        assert!(
            harness.contains("bind 127.0.0.2: ok"),
            "the leecher never bound 127.0.0.2, so this run says nothing about our accept \
             path; log at {}",
            log.display()
        );
        assert!(
            harness.contains("multiple=False"),
            "allow_multiple_connections_per_ip was not the setting under test: read-back \
             missing from {}",
            log.display()
        );
        assert!(
            out.status.success() && stdout.contains("VERIFIED"),
            "libtorrent on a second loopback address did not complete a byte-exact download \
             from our seeder; log at {}",
            log.display()
        );
        assert_eq!(
            std::fs::read(save.join("fixture.bin")).expect("downloaded file"),
            fx.payload,
            "the bytes on libtorrent's disk are ours, byte for byte"
        );
        mgr.stop_dht_node();
    }

    #[test]
    fn our_engine_downloads_what_libtorrent_seeds() {
        if !libtorrent_available() {
            return;
        }
        let _serial = live_fixtures::long_counterpart_guard();
        use std::io::BufRead as _;
        let save = temp_test_dir("lt-seed-source");
        let ours = temp_test_dir("lt-download-ours");
        let log = harness_log("libtorrent-seeds-for-us");
        let torrent_path = ours.join("fixture.torrent");
        let _ = std::fs::remove_file(&torrent_path);

        let mut child = std::process::Command::new("python3")
            .arg(libtorrent_script(
                &std::env::var("AFRAIM72_LT_SEED_SCRIPT")
                    .unwrap_or_else(|_| "lt_seed_and_track.py".to_string()),
            ))
            .arg(&save)
            .arg(&torrent_path)
            .arg(&log)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("python3 runs");
        let stdout = child.stdout.take().expect("piped stdout");
        let mut lines = std::io::BufReader::new(stdout).lines();
        let ready = lines
            .by_ref()
            .find_map(|l| l.ok().filter(|l| l.starts_with("READY ")))
            .expect("the libtorrent seeder reports READY");
        let parts: Vec<&str> = ready.split_whitespace().collect();
        let tracker_port: u16 = parts[2].parse().expect("tracker port");

        // the fixture carries the tracker the libtorrent side is serving, so our engine
        // learns the peer the same way it would in the wild: by announcing
        let fx = build_fixture(
            "fixture.bin",
            &[format!("http://127.0.0.1:{tracker_port}/announce")],
        );
        std::fs::write(save.join("fixture.bin"), &fx.payload).expect("payload for libtorrent");
        std::fs::write(&torrent_path, &fx.doc).expect("torrent document");

        // wait until the libtorrent session actually holds the torrent, so the connect
        // below is not the reset libtorrent sends for an unknown info hash
        let seeding = lines
            .by_ref()
            .find_map(|l| l.ok().filter(|l| l.starts_with("SEEDING ")))
            .expect("the libtorrent seeder reports SEEDING");
        println!("libtorrent side: {seeding}");

        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_bytes(&fx.doc, ours.to_str().expect("download dir"))
            .expect("job added");
        let expected = hex::encode(Sha1::digest(&fx.payload));
        let wait_secs: u64 = std::env::var("AFRAIM72_LT_WAIT_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(90);
        let deadline = std::time::Instant::now() + Duration::from_secs(wait_secs);
        let mut landed = false;
        while std::time::Instant::now() < deadline {
            if let Ok(bytes) = std::fs::read(ours.join("fixture.bin")) {
                if hex::encode(Sha1::digest(&bytes)) == expected {
                    landed = true;
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        let state = mgr
            .details(&id)
            .map(|d| (d.state, d.peers_known, d.downloaded_bytes, d.error));
        // give libtorrent time to report the transfer in its own words before it is told to
        // stop: without that line the copy on our disk could have come from anywhere
        std::thread::sleep(Duration::from_millis(2500));
        let _ = std::fs::write(format!("{}.stop", log.display()), b"stop");
        let _ = child.wait();
        for line in lines.by_ref().flatten() {
            println!("{line}");
        }
        assert!(
            landed,
            "our engine never landed a byte-exact copy from the libtorrent seeder; job state \
             {state:?}, log at {}",
            log.display()
        );
        assert_eq!(
            std::fs::read(ours.join("fixture.bin")).expect("downloaded file"),
            fx.payload
        );
        mgr.stop_dht_node();
    }

    /// The IPv6 peer path, against a real client: libtorrent 2.1.3 listens on `::1`, its
    /// tracker announces it in BEP 7's `peers6` (an 18-byte entry), and our engine has to read
    /// that list, dial the IPv6 address and land a byte-exact copy. Our own loopback tests
    /// cannot prove this: both ends would share the same v4-only assumption, which is exactly
    /// how the `peers`-only parser passed its own tests for months.
    #[test]
    fn our_engine_downloads_over_ipv6_from_libtorrent() {
        if !libtorrent_available() {
            return;
        }
        let _serial = live_fixtures::long_counterpart_guard();
        use std::io::BufRead as _;
        let save = temp_test_dir("lt-ipv6-seed-source");
        let ours = temp_test_dir("lt-ipv6-download-ours");
        let log = harness_log("libtorrent-seeds-over-ipv6");
        let torrent_path = ours.join("fixture.torrent");
        let _ = std::fs::remove_file(&torrent_path);

        let mut child = std::process::Command::new("python3")
            .arg(libtorrent_script("lt_seed_and_track.py"))
            .arg(&save)
            .arg(&torrent_path)
            .arg(&log)
            .env("AFRAIM72_LT_LISTEN_HOST", "::1")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("python3 runs");
        let stdout = child.stdout.take().expect("piped stdout");
        let mut lines = std::io::BufReader::new(stdout).lines();
        let ready = lines
            .by_ref()
            .find_map(|l| l.ok().filter(|l| l.starts_with("READY ")))
            .expect("the libtorrent seeder reports READY");
        let parts: Vec<&str> = ready.split_whitespace().collect();
        let tracker_port: u16 = parts[2].parse().expect("tracker port");
        assert_eq!(
            parts.get(3).copied(),
            Some("::1"),
            "the seeder has to be the IPv6 one, or this run measures nothing: {ready}"
        );

        // the only peer source in this run is the tracker's list: the document carries no
        // peer, the DHT and local discovery are off on the libtorrent side
        let fx = build_fixture(
            "fixture.bin",
            &[format!("http://127.0.0.1:{tracker_port}/announce")],
        );
        std::fs::write(save.join("fixture.bin"), &fx.payload).expect("payload for libtorrent");
        std::fs::write(&torrent_path, &fx.doc).expect("torrent document");

        let seeding = lines
            .by_ref()
            .find_map(|l| l.ok().filter(|l| l.starts_with("SEEDING ")))
            .expect("the libtorrent seeder reports SEEDING");
        println!("libtorrent side: {seeding}");

        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_bytes(&fx.doc, ours.to_str().expect("download dir"))
            .expect("job added");
        let expected = hex::encode(Sha1::digest(&fx.payload));
        let deadline = std::time::Instant::now() + Duration::from_secs(90);
        let mut landed = false;
        while std::time::Instant::now() < deadline {
            if let Ok(bytes) = std::fs::read(ours.join("fixture.bin")) {
                if hex::encode(Sha1::digest(&bytes)) == expected {
                    landed = true;
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        let state = mgr
            .details(&id)
            .map(|d| (d.state, d.peers_known, d.downloaded_bytes, d.error));
        // give libtorrent time to report the transfer in its own words before it is told to
        // stop: without that line the copy on our disk could have come from anywhere
        std::thread::sleep(Duration::from_millis(2500));
        let _ = std::fs::write(format!("{}.stop", log.display()), b"stop");
        let _ = child.wait();
        for line in lines.by_ref().flatten() {
            println!("{line}");
        }

        let harness = std::fs::read_to_string(&log).unwrap_or_default();
        assert!(
            harness.contains("bind ::1: ok"),
            "libtorrent never bound ::1, so this run says nothing about IPv6; log at {}",
            log.display()
        );
        assert!(
            harness.contains("peers6 peer ::1:"),
            "the tracker did not announce the seeder in peers6, so our IPv6 peer list was \
             never exercised; log at {}",
            log.display()
        );
        assert!(
            landed,
            "our engine never landed a byte-exact copy from the IPv6 libtorrent seeder; job \
             state {state:?}, log at {}",
            log.display()
        );
        // attribution, not just absence: the other side has to say it uploaded to us
        let uploaded: u64 = harness
            .lines()
            .filter_map(|line| line.split(" up=").nth(1))
            .filter_map(|tail| tail.split_whitespace().next())
            .filter_map(|value| value.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        assert!(
            uploaded > 0,
            "libtorrent never reported an upload, so the bytes on our disk did not come from \
             it; job state {state:?}, log at {}",
            log.display()
        );
        assert_eq!(
            std::fs::read(ours.join("fixture.bin")).expect("downloaded file"),
            fx.payload,
            "the bytes on our disk are libtorrent's, byte for byte"
        );
        mgr.stop_dht_node();
    }

    // ── BEP 14: local discovery is a peer source of its own ──────────────────

    /// BEP 14, our announce side: libtorrent with local discovery on, NO peer list, no tracker
    /// in the document and the DHT off still downloads from us, because our seeder said it was
    /// here on the multicast group. libtorrent is started first and waits, which is how the
    /// real world usually happens: the client is already running when a peer appears.
    #[test]
    fn libtorrent_finds_our_seeder_over_lsd_alone() {
        if !libtorrent_available() {
            return;
        }
        let _serial = live_fixtures::long_counterpart_guard();
        let fx = build_fixture("fixture-lsd-a.bin", &[]);
        let share = temp_test_dir("lsd-seed-share");
        let save = temp_test_dir("lsd-leech-save");
        let log = harness_log("lsd-libtorrent-finds-us");
        std::fs::write(share.join("fixture-lsd-a.bin"), &fx.payload).expect("payload on disk");
        let torrent_path = share.join("fixture-lsd-a.torrent");
        std::fs::write(&torrent_path, &fx.doc).expect("torrent document");
        let expected = hex::encode(Sha1::digest(&fx.payload));

        let child = std::process::Command::new("python3")
            .arg(libtorrent_script("lt_download.py"))
            .arg(&torrent_path)
            .arg(&save)
            .arg("0") // no peer to dial: this run is only allowed to learn us from the group
            .arg(&expected)
            .arg(&log)
            .arg("prefer")
            .env("AFRAIM72_LT_LSD", "1")
            .env("AFRAIM72_LT_NO_PEERS", "1")
            .env("LT_DEADLINE", "60")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("python3 runs");

        // wait until libtorrent is listening and waiting for a peer nobody told it about
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        loop {
            let text = std::fs::read_to_string(&log).unwrap_or_default();
            if text.contains("peer source: local service discovery only") {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "libtorrent never reached its wait loop; log at {}",
                log.display()
            );
            std::thread::sleep(Duration::from_millis(100));
        }

        // now the seeder appears on the network
        let mgr = TorrentManager::new(4);
        let id = mgr
            .add_from_bytes(&fx.doc, share.to_str().expect("share dir"))
            .expect("job added");
        mgr.seed(&id).expect("our engine seeds and announces");

        let out = child.wait_with_output().expect("libtorrent exits");
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        println!("{stdout}");
        let harness = std::fs::read_to_string(&log).unwrap_or_default();
        assert!(
            harness.contains("lsd=True"),
            "local discovery was not on for libtorrent, so this run proves nothing; log at {}",
            log.display()
        );
        assert!(
            out.status.success() && stdout.contains("VERIFIED"),
            "libtorrent never completed the download it could only have found over the local \
             discovery group; log at {}",
            log.display()
        );
        assert_eq!(
            std::fs::read(save.join("fixture-lsd-a.bin")).expect("downloaded file"),
            fx.payload,
            "the bytes on libtorrent's disk are ours, byte for byte"
        );
        mgr.stop_lsd();
        mgr.stop_dht_node();
    }

    /// BEP 14, our receive side: a libtorrent seeder announces a torrent that carries no
    /// tracker, and our engine finds it on the group, reports it as a peer, and downloads from
    /// it. The announcement is checked before the download starts, so a transfer that happened
    /// for some other reason cannot be mistaken for local discovery working.
    #[test]
    fn we_find_a_libtorrent_seeder_over_lsd_alone() {
        if !libtorrent_available() {
            return;
        }
        let _serial = live_fixtures::long_counterpart_guard();
        use std::io::BufRead as _;
        let save = temp_test_dir("lsd-lt-seed");
        let ours = temp_test_dir("lsd-ours");
        let log = harness_log("lsd-we-find-libtorrent");
        let torrent_path = ours.join("fixture-lsd-b.torrent");
        let _ = std::fs::remove_file(&torrent_path);
        let fx = build_fixture("fixture-lsd-b.bin", &[]);
        std::fs::write(save.join("fixture-lsd-b.bin"), &fx.payload)
            .expect("payload for libtorrent");
        // one document, written once and handed to both sides: a torrent rebuilt by the other
        // side came out with a different infohash, so the two would have talked past each other
        std::fs::write(&torrent_path, &fx.doc).expect("torrent document for libtorrent");
        let expected = hex::encode(Sha1::digest(&fx.payload));

        let mgr = TorrentManager::new(4);
        // our listener is up before the other side announces: a client that starts later has to
        // hear the next announcement, and BEP 14's next one is five minutes away
        mgr.start_lsd().expect("our local discovery socket opens");

        let mut child = std::process::Command::new("python3")
            .arg(libtorrent_script("lsd_seed.py"))
            .arg(&save)
            .arg(&torrent_path)
            .arg(&log)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("python3 runs");
        let stdout = child.stdout.take().expect("piped stdout");
        let mut lines = std::io::BufReader::new(stdout).lines();
        let ready = lines
            .by_ref()
            .find_map(|l| l.ok().filter(|l| l.starts_with("READY ")))
            .expect("the libtorrent seeder reports READY");
        let parts: Vec<&str> = ready.split_whitespace().collect();
        let infohash = parts[2].to_string();
        println!("libtorrent side: {ready}");

        // the document libtorrent built carries no tracker: the group is the only way to the
        // peer, so a download that completes cannot have come from anywhere else
        assert!(
            fx.meta.trackers.is_empty(),
            "the fixture must carry no tracker, got {:?}",
            fx.meta.trackers
        );
        assert_eq!(
            fx.meta.infohash, infohash,
            "libtorrent must be serving the same torrent we are about to fetch"
        );

        let deadline = std::time::Instant::now() + Duration::from_secs(25);
        let mut heard = Vec::new();
        while std::time::Instant::now() < deadline && heard.is_empty() {
            heard = mgr.lsd_peers(&infohash);
            if heard.is_empty() {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        assert!(
            !heard.is_empty(),
            "libtorrent's announcement never reached our listener; log at {}",
            log.display()
        );
        println!("heard on the group: {heard:?}");

        let id = mgr
            .add_from_bytes(&fx.doc, ours.to_str().expect("download dir"))
            .expect("job added");
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        let mut landed = false;
        while std::time::Instant::now() < deadline {
            if let Ok(bytes) = std::fs::read(ours.join("fixture-lsd-b.bin")) {
                if hex::encode(Sha1::digest(&bytes)) == expected {
                    landed = true;
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        let state = mgr
            .details(&id)
            .map(|d| (d.state, d.peers_known, d.downloaded_bytes, d.error));
        // give libtorrent time to report the transfer in its own words before it is told to
        // stop: without that line the copy on our disk could have come from anywhere
        std::thread::sleep(Duration::from_millis(2500));
        let _ = std::fs::write(format!("{}.stop", log.display()), b"stop");
        let _ = child.wait();
        for line in lines.by_ref().flatten() {
            println!("{line}");
        }
        assert!(
            landed,
            "our engine never landed a byte-exact copy from the peer it found on the group; \
             job state {state:?}, log at {}",
            log.display()
        );
        assert_eq!(
            std::fs::read(ours.join("fixture-lsd-b.bin")).expect("downloaded file"),
            fx.payload
        );
        mgr.stop_lsd();
        mgr.stop_dht_node();
    }

    // ── encryption is proven by the refusal, not only by the transfer ─────────

    #[test]
    fn libtorrent_forced_refuses_a_seeder_that_does_not_encrypt() {
        // The differential half of the encryption proof: the same run that passes when our
        // seeder encrypts must fail when it does not. A forced libtorrent refuses a plaintext
        // peer, so its refusal is its own statement that the successful run was encrypted.
        if !libtorrent_available() {
            return;
        }
        let _serial = live_fixtures::long_counterpart_guard();
        let fx = build_fixture("fixture.bin", &[]);
        let share = temp_test_dir("lt-mse-refuse-share");
        let save = temp_test_dir("lt-mse-refuse-save");
        let log = harness_log("libtorrent-refuses-our-plaintext");
        std::fs::write(share.join("fixture.bin"), &fx.payload).expect("payload on disk");
        let torrent_path = share.join("fixture.torrent");
        std::fs::write(&torrent_path, &fx.doc).expect("torrent document");

        let mgr = TorrentManager::new(4);
        mgr.set_crypto_policy(crate::torrent_wire::PeerCrypto::Off);
        let id = mgr
            .add_from_bytes(&fx.doc, share.to_str().expect("share dir"))
            .expect("job added");
        let port = mgr.seed(&id).expect("our engine seeds");
        let expected = hex::encode(Sha1::digest(&fx.payload));

        let out = std::process::Command::new("python3")
            .arg(libtorrent_script("lt_download.py"))
            .arg(&torrent_path)
            .arg(&save)
            .arg(port.to_string())
            .arg(&expected)
            .arg(&log)
            .arg("forced")
            .env("LT_DEADLINE", "12")
            .output()
            .expect("python3 runs");
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        println!("{stdout}");
        assert!(
            !out.status.success(),
            "a forced libtorrent downloaded from a plaintext seeder, so the encryption proof \
             from the passing run means nothing; log at {}",
            log.display()
        );
        assert!(
            stdout.contains("the download never completed"),
            "the run has to fail because the transfer never finished, not for another reason: \
             {stdout}"
        );
        // attribution, not just a failure: libtorrent's own record has to say it was forced,
        // that it held no peer, and that it moved no payload
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        assert!(
            text.contains("encryption policy: forced"),
            "libtorrent must be recorded as forced for this run to mean anything: {text}"
        );
        assert!(
            text.contains("peers=0") && text.contains("done=0"),
            "a forced libtorrent must end with no peer and no bytes, which is a refusal rather \
             than a slow transfer: {text}"
        );
    }

    #[test]
    fn our_engine_refuses_a_plaintext_libtorrent_under_require() {
        // the mirror image, and the half that "we encrypt" usually forgets: under require we
        // must refuse a peer that will not encrypt
        if !libtorrent_available() {
            return;
        }
        let _serial = live_fixtures::long_counterpart_guard();
        use std::io::BufRead as _;
        let save = temp_test_dir("lt-mse-plain-source");
        let ours = temp_test_dir("lt-mse-require-ours");
        let log = harness_log("our-engine-refuses-plaintext");
        let torrent_path = ours.join("fixture.torrent");
        let _ = std::fs::remove_file(&torrent_path);

        let mut child = std::process::Command::new("python3")
            .arg(libtorrent_script("lt_seed_and_track.py"))
            .arg(&save)
            .arg(&torrent_path)
            .arg(&log)
            .env("LT_ENC", "plain")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("python3 runs");
        let stdout = child.stdout.take().expect("piped stdout");
        let mut lines = std::io::BufReader::new(stdout).lines();
        let ready = lines
            .by_ref()
            .find_map(|l| l.ok().filter(|l| l.starts_with("READY ")))
            .expect("the libtorrent seeder reports READY");
        let parts: Vec<&str> = ready.split_whitespace().collect();
        let tracker_port: u16 = parts[2].parse().expect("tracker port");
        let fx = build_fixture(
            "fixture.bin",
            &[format!("http://127.0.0.1:{tracker_port}/announce")],
        );
        std::fs::write(save.join("fixture.bin"), &fx.payload).expect("payload for libtorrent");
        std::fs::write(&torrent_path, &fx.doc).expect("torrent document");
        let seeding = lines
            .by_ref()
            .find_map(|l| l.ok().filter(|l| l.starts_with("SEEDING ")))
            .expect("the libtorrent seeder reports SEEDING");
        println!("libtorrent side: {seeding}");

        let mgr = TorrentManager::new(4);
        mgr.set_crypto_policy(crate::torrent_wire::PeerCrypto::RequireEncrypted);
        let id = mgr
            .add_from_bytes(&fx.doc, ours.to_str().expect("download dir"))
            .expect("job added");
        let expected = hex::encode(Sha1::digest(&fx.payload));
        let deadline = std::time::Instant::now() + Duration::from_secs(12);
        let mut landed = false;
        while std::time::Instant::now() < deadline {
            if let Ok(bytes) = std::fs::read(ours.join("fixture.bin")) {
                if hex::encode(Sha1::digest(&bytes)) == expected {
                    landed = true;
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        let state = mgr
            .details(&id)
            .map(|d| (d.state, d.peers_known, d.downloaded_bytes, d.error));
        // give libtorrent time to report the transfer in its own words before it is told to
        // stop: without that line the copy on our disk could have come from anywhere
        std::thread::sleep(Duration::from_millis(2500));
        let _ = std::fs::write(format!("{}.stop", log.display()), b"stop");
        let _ = child.wait();
        for line in lines.by_ref().flatten() {
            println!("{line}");
        }
        assert!(
            !landed,
            "our engine completed a download from a plaintext-only peer under RequireEncrypted; \
             job state {state:?}, log at {}",
            log.display()
        );
        // attribution: libtorrent's own line says it was plaintext-only, and our job says the
        // refusal was the MSE handshake rather than a timeout or a dead peer
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        assert!(
            text.contains("outgoing encryption policy: disabled"),
            "libtorrent must be recorded as plaintext-only for this run to mean anything: {text}"
        );
        let error = mgr
            .details(&id)
            .and_then(|d| d.error)
            .unwrap_or_default()
            .to_ascii_lowercase();
        assert!(
            error.contains("mse") || error.contains("encrypt"),
            "the job must say the encryption handshake was refused, not just that it stopped: \
             {error:?}"
        );
        mgr.stop_dht_node();
    }

    #[test]
    fn dht_answers_that_cannot_be_peers_are_dropped_with_a_reason() {
        let own: SocketAddr = "203.0.113.9:6881".parse().expect("own");
        assert!(super::usable_dht_peer(&"1.2.3.4:6881".parse().expect("a"), Some(own)).is_ok());
        assert!(
            super::usable_dht_peer(&"192.168.1.5:6881".parse().expect("b"), Some(own)).is_ok(),
            "a private address from a LAN DHT is a real peer and must survive"
        );
        assert_eq!(
            super::usable_dht_peer(&"1.2.3.4:0".parse().expect("c"), Some(own)),
            Err("port 0")
        );
        assert_eq!(
            super::usable_dht_peer(&"0.0.0.0:6881".parse().expect("d"), Some(own)),
            Err("unspecified address")
        );
        assert_eq!(
            super::usable_dht_peer(&"255.255.255.255:6881".parse().expect("e"), Some(own)),
            Err("broadcast address")
        );
        assert_eq!(
            super::usable_dht_peer(&own, Some(own)),
            Err("our own serving endpoint")
        );
    }

    // ── uTP on the wire, with the transport named in the log ──────────────────

    #[test]
    fn libtorrent_answers_us_over_utp_and_the_stream_says_so() {
        if !libtorrent_available() {
            return;
        }
        let _serial = live_fixtures::long_counterpart_guard();
        use std::io::BufRead as _;
        let save = temp_test_dir("lt-utp-source");
        let ours = temp_test_dir("lt-utp-ours");
        let log = harness_log("utp-on-the-wire");
        let torrent_path = ours.join("fixture.torrent");
        let _ = std::fs::remove_file(&torrent_path);
        let mut child = std::process::Command::new("python3")
            .arg(libtorrent_script("lt_seed_and_track.py"))
            .arg(&save)
            .arg(&torrent_path)
            .arg(&log)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("python3 runs");
        let stdout = child.stdout.take().expect("piped stdout");
        let mut lines = std::io::BufReader::new(stdout).lines();
        let ready = lines
            .by_ref()
            .find_map(|l| l.ok().filter(|l| l.starts_with("READY ")))
            .expect("the libtorrent seeder reports READY");
        let parts: Vec<&str> = ready.split_whitespace().collect();
        let bt_port: u16 = parts[1].parse().expect("bt port");

        let fx = build_fixture("fixture.bin", &[]);
        std::fs::write(save.join("fixture.bin"), &fx.payload).expect("payload for libtorrent");
        std::fs::write(&torrent_path, &fx.doc).expect("torrent document");
        let seeding = lines
            .by_ref()
            .find_map(|l| l.ok().filter(|l| l.starts_with("SEEDING ")))
            .expect("the libtorrent seeder holds the torrent");
        println!("libtorrent side: {seeding}");

        // the seeder names the address it listens on: with the loopback address varied, a
        // hardcoded 127.0.0.1 dials nothing and the failure would look like a uTP defect
        let listen_host = parts.get(3).copied().unwrap_or("127.0.0.1");
        let peer = format!("{listen_host}:{bt_port}");
        let attempt = crate::torrent_wire::connect_peer(
            &peer,
            &fx.meta.infohash,
            &crate::torrent_wire::local_peer_id(),
            5000,
            crate::torrent_wire::PeerCrypto::Off,
            crate::torrent_wire::PeerTransport::PreferUtp,
        );
        let outcome = match attempt {
            Ok((stream, _)) => {
                let transport = if stream.is_utp() { "utp" } else { "tcp" };
                println!("[utp-proof] connected to libtorrent over {transport}");
                Ok(transport.to_string())
            }
            Err(e) => Err(e),
        };
        let _ = std::fs::write(format!("{}.stop", log.display()), b"stop");
        let _ = child.wait();
        for line in lines.by_ref().flatten() {
            println!("{line}");
        }
        let transport = outcome.expect("our engine connects to libtorrent");
        assert_eq!(
            transport, "utp",
            "the stream must be uTP, not the TCP fallback: the transport is named, not inferred"
        );
    }

    /// The live announce path, not the protocol module: a `udp://` tracker on IPv6. The path
    /// used to bind `0.0.0.0:0` for every UDP tracker, so an IPv6 one could never be reached —
    /// the datagram died inside send_to before the first byte. The mock speaks BEP 15 over
    /// `[::1]` and answers with 18-byte peers.
    #[test]
    fn a_udp_tracker_on_ipv6_is_reached_through_the_announce_path() {
        let sock = std::net::UdpSocket::bind("[::1]:0").expect("ipv6 loopback udp bind");
        let tracker = sock.local_addr().expect("tracker addr");
        assert!(tracker.is_ipv6(), "the mock tracker itself has to be IPv6");
        sock.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("read timeout");
        let handle = std::thread::spawn(move || {
            let buf = &mut [0u8; 2048];
            for _ in 0..2 {
                let (size, from) = sock.recv_from(buf).expect("a datagram from our engine");
                let req = &buf[..size];
                let action = u32::from_be_bytes([req[8], req[9], req[10], req[11]]);
                let mut reply = Vec::new();
                if action == crate::torrent_udp_tracker::ACTION_CONNECT {
                    reply.extend_from_slice(
                        &crate::torrent_udp_tracker::ACTION_CONNECT.to_be_bytes(),
                    );
                    reply.extend_from_slice(&req[12..16]);
                    reply.extend_from_slice(&0x1122_3344_5566_7788u64.to_be_bytes());
                } else {
                    assert_eq!(
                        req.len(),
                        98,
                        "the announce keeps its fixed layout over IPv6"
                    );
                    assert_eq!(action, crate::torrent_udp_tracker::ACTION_ANNOUNCE);
                    reply.extend_from_slice(
                        &crate::torrent_udp_tracker::ACTION_ANNOUNCE.to_be_bytes(),
                    );
                    reply.extend_from_slice(&req[12..16]);
                    reply.extend_from_slice(&1800u32.to_be_bytes()); // interval
                    reply.extend_from_slice(&4u32.to_be_bytes()); // leechers
                    reply.extend_from_slice(&9u32.to_be_bytes()); // seeders
                    let mut peer = [0u8; 16];
                    peer[15] = 1; // ::1, 18-byte entry
                    reply.extend_from_slice(&peer);
                    reply.extend_from_slice(&51413u16.to_be_bytes());
                }
                sock.send_to(&reply, from).expect("reply to our engine");
            }
        });
        let infohash = "aa".repeat(20);
        let peer_id = "bb".repeat(20);
        let outcome = match announce_full(
            &format!("udp://{tracker}/announce"),
            &infohash,
            &peer_id,
            51413,
            0,
            0,
            100,
            "started",
            2000,
        ) {
            Ok(outcome) => outcome,
            Err(error) => panic!("an IPv6 UDP tracker answers our announce: {}", error.text),
        };
        handle.join().expect("mock tracker thread");
        assert_eq!(
            outcome.peers,
            vec![SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, 51413))]
        );
        assert_eq!(outcome.interval, Some(1800));
        assert_eq!(outcome.complete, Some(9));
        assert_eq!(outcome.incomplete, Some(4));
    }
}
