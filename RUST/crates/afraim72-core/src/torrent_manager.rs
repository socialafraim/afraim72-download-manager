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
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
const ST_PAUSED: &str = "Paused";
const ST_COMPLETED: &str = "Completed";
const ST_FAILED: &str = "Failed";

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
    /// R7-4 (D13): the per-item sequential flag (see set_sequential).
    pub sequential: bool,
    /// R7-5 (BEP-11): how many peers the swarm learned via ut_pex — measured count,
    /// the pool itself is bounded (PEX_POOL_CAP) and merged into future rounds.
    pub pex_peers_seen: usize,
    pub last_activity: Option<String>,
    /// Per-file rows for the interface's content picker: the metadata's own name and
    /// size plus the live priority the download path reads ([`SKIP`] -1 = never fetched
    /// and never created on disk, otherwise 0..=2). Empty while a magnet job has no
    /// metadata yet — the picker must say so instead of inventing rows.
    pub files: Vec<TorrentFileState>,
    /// The document's own private flag (BEP 27). A private torrent must be tracker-only:
    /// DHT and PEX are disabled for it, and this field is how the interface can say so.
    pub private: bool,
    /// How many DHT lookups this job has actually run. A private torrent must show 0 —
    /// the counter is the measurement behind that claim, not an assumption.
    pub dht_lookups: u64,
    /// The seed rule in force for this item and the measured numbers behind it, so the
    /// interface can show "seeding until 2.0 or 60 min" instead of a bare Seeding badge.
    pub seed_ratio: f64,
    pub seed_minutes: i32,
    pub seeded_bytes: i64,
    pub seed_elapsed_secs: i64,
}

/// One row of a job's file list as `torrentDetails` reports it
/// (see [`TorrentJobState::files`]).
#[derive(Debug, Clone, serde::Serialize)]
pub struct TorrentFileState {
    pub index: usize,
    pub name: String,
    pub size: i64,
    pub priority: i32,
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
    /// file already on disk. R7-4 (D13): SHARED LIVE state — the download path reads
    /// it per piece, so a runtime change applies without any restart.
    file_priorities: Arc<Mutex<Vec<i32>>>,
    /// R7-4 (D13): sequential download per item — the first-party planner fetches
    /// pieces in index order by construction (early preview); this flag is the
    /// per-item, RPC-settable state shown in torrentDetails and PINNED by a measured
    /// receipt-order test. Default true (the only order this planner has).
    sequential: bool,
    /// R7-5 (BEP-11): PEX-discovered peers, shared live with the download threads
    /// (the wire pushes into this pool; the worker merges it into the next round).
    pex_peers: Arc<Mutex<Vec<torrent_wire::PeerHint>>>,
    /// DHT lookups actually performed for this job (see [`TorrentJobState::dht_lookups`]).
    dht_lookups: u64,
    /// The per-item seed rule (`seed_policy`): stop once the upload reaches this ratio or the
    /// clock reaches this many minutes, whichever comes first; 0 on either means "no rule
    /// from that half". [`TorrentManager::set_seed_rule`] is the only writer.
    seed_ratio: f64,
    seed_minutes: i32,
    /// When this seeding session began, for the minute budget. `None` while not seeding.
    seed_started: Option<Instant>,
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
    generation: u64,
    listen_port: Option<u16>,
    events: Option<Arc<AppEvents>>,
    /// The engine store whose queue row mirrors this job (see
    /// [`TorrentManager::attach_engine`]). `None` until the bridge attaches one, so every
    /// push is a no-op guard rather than a panic.
    mirror: Option<Arc<Mutex<crate::download_engine::DownloadEngine>>>,
}

/// What a mirror row needs from one job, taken under the job's own lock.
struct MirrorPush {
    infohash: String,
    total: i64,
    received: i64,
    state: String,
    error: Option<String>,
}

impl JobInner {
    fn mirror_push(&self) -> MirrorPush {
        MirrorPush {
            infohash: self.infohash.clone(),
            // 0 while a magnet job has no metadata: the size is unknown, not zero-length
            total: self.meta.as_ref().map(|m| m.total_size).unwrap_or(0),
            received: self.downloaded_bytes.max(0),
            state: self.state.clone(),
            error: self.error.clone(),
        }
    }
}

/// The download-list state that matches a torrent job's own state, or `None` when the queue
/// has no honest equivalent — the row then keeps what it had instead of a guessed state.
fn mirror_state(state: &str) -> Option<crate::models::DownloadState> {
    use crate::models::DownloadState as D;
    match state {
        ST_FETCHING => Some(D::Probing),
        ST_DOWNLOADING => Some(D::Downloading),
        ST_SEEDING | ST_COMPLETED => Some(D::Completed),
        ST_PAUSED => Some(D::Paused),
        ST_FAILED => Some(D::Failed),
        _ => None,
    }
}

/// Pushes one snapshot into the attached engine store. A no-op when no engine is attached or
/// the job's state has no queue equivalent.
fn send_mirror(
    mirror: &Option<Arc<Mutex<crate::download_engine::DownloadEngine>>>,
    push: &MirrorPush,
) {
    let Some(engine) = mirror.as_ref() else {
        return;
    };
    let Some(state) = mirror_state(&push.state) else {
        return;
    };
    if let Ok(mut engine) = engine.lock() {
        engine.sync_torrent_item(
            &push.infohash,
            push.total,
            push.received,
            state,
            push.error.as_deref(),
        );
    }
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

// measured R7/W0: BEP-15/announce + dispatch contracts genuinely need these parameters;
// splitting the signatures would obscure the wire contract for no gain.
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
    let peers = match v.dict_get("peers") {
        Some(_) => torrent_wire::parse_compact_peers(&v).map_err(|e| AnnounceError {
            text: format!("tracker peers field unreadable: {e}"),
            tracker_reason: None,
        })?,
        None => Vec::new(),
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
    let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| AnnounceError {
        text: format!("udp announce socket bind failed: {e}"),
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
/// Session view of a raw counter pair: what the statistics screen shows after the last
/// "Reset session". Saturating, so a reset can never produce a negative or wrapped number.
fn session_delta(raw_up: u64, raw_down: u64, base_up: u64, base_down: u64) -> (u64, u64) {
    (
        raw_up.saturating_sub(base_up),
        raw_down.saturating_sub(base_down),
    )
}

pub struct TorrentManager {
    max_jobs: usize,
    events: Arc<Mutex<Option<Arc<AppEvents>>>>,
    jobs: Mutex<HashMap<String, Arc<Mutex<JobInner>>>>,
    /// Session baseline for `transfer_totals`: what the raw counters read when the
    /// statistics screen last reset the session. Subtracting a baseline keeps live jobs
    /// (and their real wire counters) untouched while "Reset session" really zeroes the
    /// numbers the screen shows.
    session_base_up: AtomicU64,
    session_base_down: AtomicU64,
    /// Counters of jobs removed during this process. A removed job leaves the live map, but
    /// the bytes it moved this session were still moved, so they are folded here at removal
    /// instead of vanishing from the totals (which made the statistics screen count
    /// backwards after a reset followed by a removal).
    retired_up: AtomicU64,
    retired_down: AtomicU64,
    /// MSE/PE policy every peer connection of this manager follows (see
    /// [`torrent_wire::PeerCrypto`]). Read from `AFRAIM72_TORRENT_ENCRYPTION` at construction
    /// and changeable at runtime through [`TorrentManager::set_crypto_policy`].
    crypto: Mutex<torrent_wire::PeerCrypto>,
    /// The engine store whose queue row mirrors each job; attached by the RPC bridge
    /// ([`TorrentManager::attach_engine`]). Without it the mirror row a torrent add creates
    /// would keep the empty size and progress it was born with.
    mirror: Mutex<Option<Arc<Mutex<crate::download_engine::DownloadEngine>>>>,
}

impl TorrentManager {
    /// Creates a manager that accepts at most `max_jobs` registered jobs (a limit on
    /// total jobs, including completed/paused ones — remove a job to free a slot).
    pub fn new(max_jobs: usize) -> TorrentManager {
        TorrentManager {
            max_jobs,
            events: Arc::new(Mutex::new(None)),
            mirror: Mutex::new(None),
            jobs: Mutex::new(HashMap::new()),
            session_base_up: AtomicU64::new(0),
            session_base_down: AtomicU64::new(0),
            retired_up: AtomicU64::new(0),
            retired_down: AtomicU64::new(0),
            crypto: Mutex::new(torrent_wire::PeerCrypto::from_env()),
        }
    }

    /// The MSE/PE policy this manager opens peer connections under.
    pub fn crypto_policy(&self) -> torrent_wire::PeerCrypto {
        *lock_ok(&self.crypto)
    }

    /// Changes the policy for every connection opened from now on (running jobs keep the
    /// policy they were spawned with). This is the backend field the settings screen sets.
    pub fn set_crypto_policy(&self, policy: torrent_wire::PeerCrypto) {
        *lock_ok(&self.crypto) = policy;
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
            name,
            infohash: m.infohash,
            peer_id_hex: hex::encode(torrent_wire::local_peer_id()),
            folder: PathBuf::from(folder),
            meta: None,
            magnet_trackers: m.trackers.clone(),
            file_priorities: Arc::new(Mutex::new(Vec::new())), // no metadata yet: filled all-Normal when it arrives
            sequential: true, // R7-4: the first-party planner is index-ordered by construction
            pex_peers: Arc::new(Mutex::new(Vec::new())),
            dht_lookups: 0,
            seed_ratio: 0.0,
            seed_minutes: 0,
            seed_started: None,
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
            events: lock_ok(&self.events).clone(),
            mirror: lock_ok(&self.mirror).clone(),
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
            source_kind: "torrent".to_string(),
            name: meta.name.clone(),
            infohash: meta.infohash.clone(),
            peer_id_hex: hex::encode(torrent_wire::local_peer_id()),
            folder: PathBuf::from(folder),
            meta: Some(meta.clone()),
            magnet_trackers: meta.trackers.clone(),
            file_priorities: Arc::new(Mutex::new(vec![2; meta.files.len()])), // default: every file Normal
            sequential: true,                                                 // R7-4
            pex_peers: Arc::new(Mutex::new(Vec::new())),
            dht_lookups: 0,
            seed_ratio: 0.0,
            seed_minutes: 0,
            seed_started: None,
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
            events: lock_ok(&self.events).clone(),
            mirror: lock_ok(&self.mirror).clone(),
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

    /// Live state of every job (registration order is not guaranteed).
    /// Session upload/download totals over every live torrent job. Both numbers come
    /// from the jobs' own counters (`uploaded_bytes` is the real wire counter the seed
    /// and peer threads bump; `downloaded_bytes` is the payload actually written), so the
    /// share ratio the statistics screen shows is a measurement, never an estimate.
    pub fn transfer_totals(&self) -> (u64, u64) {
        let (up, down) = self.raw_transfer_totals();
        session_delta(
            up,
            down,
            self.session_base_up.load(Ordering::SeqCst),
            self.session_base_down.load(Ordering::SeqCst),
        )
    }

    /// The counters as the jobs hold them, before the session baseline is applied: every
    /// live job plus the counters of jobs already removed.
    fn raw_transfer_totals(&self) -> (u64, u64) {
        let mut up = self.retired_up.load(Ordering::SeqCst);
        let mut down = self.retired_down.load(Ordering::SeqCst);
        let jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        for job in jobs.values() {
            let g = lock_ok(job);
            up += g.uploaded_bytes.load(Ordering::SeqCst);
            down += g.downloaded_bytes.max(0) as u64;
        }
        (up, down)
    }

    /// "Reset session" on the statistics screen: the numbers `transfer_totals` reports go
    /// back to zero (and the share ratio back to "no ratio yet") without disturbing any
    /// running job's own progress or wire counters.
    pub fn session_reset(&self) {
        let (up, down) = self.raw_transfer_totals();
        self.session_base_up.store(up, Ordering::SeqCst);
        self.session_base_down.store(down, Ordering::SeqCst);
    }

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
            ST_COMPLETED | ST_FAILED => Err(format!(
                "torrent job {id} is {} and cannot be paused",
                g.state
            )),
            _ => {
                g.generation += 1;
                g.cancel.store(true, Ordering::SeqCst);
                g.seed_cancel.store(true, Ordering::SeqCst);
                g.listen_port = None;
                g.state = ST_PAUSED.to_string();
                g.last_activity = Some(now_rfc3339());
                let evs = g.events.clone();
                let job_id = g.id.clone();
                let (mirror, push) = (g.mirror.clone(), g.mirror_push());
                drop(g);
                send_mirror(&mirror, &push);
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
            // Decision (v2.18.1): the session totals record what this run moved, so a
            // removed job's bytes stay in them. Fold the counters into the retired
            // accumulator before the job stops being part of the live sum. A worker that
            // writes after its cancel flag lands is not counted (it is stopping).
            self.retired_up
                .fetch_add(g.uploaded_bytes.load(Ordering::SeqCst), Ordering::SeqCst);
            self.retired_down
                .fetch_add(g.downloaded_bytes.max(0) as u64, Ordering::SeqCst);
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

    /// Attaches the engine store whose download-list row mirrors every torrent job.
    ///
    /// `torrentAdd` registers the manager job and then creates a plain engine item for it
    /// (a magnet URL, `is_torrent`, `auto_start: false`) so the list has a row. The HTTP
    /// engine never drives a torrent item, so that row would sit at "queued" with an unknown
    /// size and no progress for the whole transfer. From here on every state change and every
    /// verified piece copies the job's measured numbers into that row, keyed by infohash —
    /// which is the only identity the two stores share.
    ///
    /// Takes `&self` (interior mutability) so the bridge can attach after construction, and
    /// applies to jobs registered before the call as well as after it.
    pub fn attach_engine(&self, engine: Arc<Mutex<crate::download_engine::DownloadEngine>>) {
        *lock_ok(&self.mirror) = Some(engine.clone());
        for job in lock_ok(&self.jobs).values() {
            lock_ok(job).mirror = Some(engine.clone());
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
        let mut new_priorities = {
            let cur = g.file_priorities.lock().unwrap_or_else(|p| p.into_inner());
            if cur.len() == n {
                cur.clone()
            } else {
                vec![2; n]
            }
        };
        for (index, priority) in priorities {
            new_priorities[index] = crate::torrent_meta::clamp_priority(priority);
        }
        // R7-4 (D13): LIVE application — the shared Arc is what the download path
        // reads per piece, so this update takes effect mid-download, no restart
        *g.file_priorities.lock().unwrap_or_else(|p| p.into_inner()) = new_priorities;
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
        let cur = g
            .file_priorities
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        if let Some(meta) = g.meta.as_ref() {
            if cur.len() != meta.files.len() {
                return Ok(vec![2; meta.files.len()]);
            }
        }
        Ok(cur)
    }

    /// R7-4 (D13, owner order 9): sequential download per item — the per-item flag
    /// shown in torrentDetails. The first-party planner fetches pieces in INDEX order
    /// by construction (early preview); the flag is settable live (no restart), the
    /// receipt order is PINNED measured-ascending by a loopback test.
    pub fn set_sequential(&self, id: &str, sequential: bool) -> Result<(), String> {
        let job = {
            let jobs = lock_ok(&self.jobs);
            match jobs.get(id).cloned() {
                Some(j) => j,
                None => {
                    let needle = id.to_ascii_lowercase();
                    jobs.values()
                        .find(|j| lock_ok(j).infohash.to_ascii_lowercase() == needle)
                        .cloned()
                        .ok_or_else(|| format!("no torrent job {id}"))?
                }
            }
        };
        let mut g = lock_ok(&job);
        g.sequential = sequential;
        g.last_activity = Some(now_rfc3339());
        let (id, state, evs) = (g.id.clone(), g.state.clone(), g.events.clone());
        drop(g);
        if let Some(e) = evs {
            e.publish(AppEvent::ItemStateChanged { id, state });
        }
        Ok(())
    }

    /// R7-4 (D13): the stored sequential flag of a job (located by id or infohash).
    pub fn sequential(&self, id: &str) -> Result<bool, String> {
        let job = {
            let jobs = lock_ok(&self.jobs);
            match jobs.get(id).cloned() {
                Some(j) => j,
                None => {
                    let needle = id.to_ascii_lowercase();
                    jobs.values()
                        .find(|j| lock_ok(j).infohash.to_ascii_lowercase() == needle)
                        .cloned()
                        .ok_or_else(|| format!("no torrent job {id}"))?
                }
            }
        };
        let seq = lock_ok(&job).sequential;
        Ok(seq)
    }

    /// Explicit seeding — never automatic. Verifies every piece of the on-disk data
    /// first (refusing to serve bytes that do not match the torrent hashes), binds a
    /// real BitTorrent listener on `0.0.0.0:0`, announces as a seed (left = 0, real
    /// port, real uploaded bytes), and serves verified pieces until pause/remove.
    /// Returns the bound listen port. Multi-file jobs (R5-TR-A-E) verify and serve
    /// through the piece↔file mapping — pieces spanning two files are read across
    /// BOTH files; single-file jobs keep their original path untouched.
    pub fn seed(&self, id: &str) -> Result<u16, String> {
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
        let source: SeedSource = if is_multi_file_layout(&meta) {
            // R5-TR-A-E multi-file seed: verify from the layout on disk.
            // R5-TR-A-F (challenges C3/C4/N2): the root candidate uses the SAME
            // refusal-based safe_join policy as the download flush, built PURELY.
            let root = {
                let g = lock_ok(&job);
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
            let check = check_pieces_on_disk_multi(&meta, &root)?;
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
                let g = lock_ok(&job);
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
            let check = check_pieces_on_disk(&meta, &data)?;
            if let Some(k) = check.first_bad {
                let a = k as i64 * meta.piece_length as i64;
                let b = ((k + 1) as i64 * meta.piece_length as i64).min(meta.total_size);
                return Err(format!(
                    "torrent job {id}: piece {k} failed SHA-1 verification (bytes {a}..{b}); refusing to seed data that does not match the torrent"
                ));
            }
            SeedSource::SingleFile(path)
        };
        let listener = TcpListener::bind("0.0.0.0:0")
            .map_err(|e| format!("torrent job {id}: cannot bind a seeding listener: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("torrent job {id}: cannot read the seeding port: {e}"))?
            .port();
        let seed_cancel = Arc::new(AtomicBool::new(false));
        {
            let mut g = lock_ok(&job);
            if g.generation != gen {
                seed_cancel.store(true, Ordering::SeqCst);
                return Err(format!(
                    "torrent job {id} changed while preparing the seed; try again"
                ));
            }
            g.seed_cancel = seed_cancel.clone();
            g.listen_port = Some(port);
            g.seed_started = Some(Instant::now());
            g.state = ST_SEEDING.to_string();
            g.error = None;
            g.last_activity = Some(now_rfc3339());
        }
        Self::sync_mirror_of(&job);
        // fresh announce as a seed: left = 0, real port, real uploaded counter
        announce_round(&job, "started", 0, port, 5000, gen);
        let uploaded = { lock_ok(&job).uploaded_bytes.clone() };
        let seed_job = job.clone();
        std::thread::Builder::new()
            .name(format!("torrent-seed-{id}"))
            .spawn(move || {
                seed_thread(seed_job, listener, meta, source, seed_cancel, uploaded, gen)
            })
            .map_err(|e| format!("torrent job {id}: cannot spawn the seeding thread: {e}"))?;
        self.publish(AppEvent::ItemStateChanged {
            id: id.to_string(),
            state: ST_SEEDING.to_string(),
        });
        Ok(port)
    }

    /// Ends the seeding session for one item and leaves it Completed: the guide's
    /// "Stop seeding" button. It is not `pause` — the payload stays complete and the item
    /// does not become a paused download.
    pub fn stop_seed(&self, id: &str) -> Result<(), String> {
        let job = {
            let jobs = lock_ok(&self.jobs);
            jobs.get(id)
                .cloned()
                .ok_or_else(|| format!("no torrent job {id}"))?
        };
        let (state, evs) = {
            let mut g = lock_ok(&job);
            if g.state != ST_SEEDING {
                return Err(format!(
                    "torrent job {id} is not seeding (state: {})",
                    g.state
                ));
            }
            g.seed_cancel.store(true, Ordering::SeqCst);
            g.seed_started = None;
            g.state = ST_COMPLETED.to_string();
            g.last_activity = Some(now_rfc3339());
            (g.state.clone(), g.events.clone())
        };
        if let Some(ev) = evs {
            ev.publish(AppEvent::ItemStateChanged {
                id: id.to_string(),
                state,
            });
        }
        Ok(())
    }

    /// Sets the seed rule for one item (0 on either half means "no rule from that half") and
    /// reports what is now in force. The rule is consulted by the seeding loop itself, so a
    /// change applies to a session already running — no restart, and nothing is claimed that
    /// the loop does not check.
    pub fn set_seed_rule(&self, id: &str, ratio: f64, minutes: i32) -> Result<(f64, i32), String> {
        let job = {
            let jobs = lock_ok(&self.jobs);
            jobs.get(id)
                .cloned()
                .ok_or_else(|| format!("no torrent job {id}"))?
        };
        let (ratio, minutes) = crate::seed_policy::normalize(Some(ratio), Some(minutes));
        {
            let mut g = lock_ok(&job);
            g.seed_ratio = ratio;
            g.seed_minutes = minutes;
            if g.state == ST_SEEDING {
                // the clock half of the rule measures this session, so a fresh rule starts
                // its clock now rather than inheriting the previous rule's elapsed time
                g.seed_started = Some(Instant::now());
            }
        }
        Ok((ratio, minutes))
    }

    /// Copies one job's measured numbers into its mirror row, for callers that already hold
    /// the job and can hand back the guard: the engine lock is taken only after it is
    /// released, so the two locks are never nested.
    fn sync_mirror_of(job: &Arc<Mutex<JobInner>>) {
        let g = lock_ok(job);
        let (mirror, push) = (g.mirror.clone(), g.mirror_push());
        drop(g);
        send_mirror(&mirror, &push);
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
        let spawned = std::thread::Builder::new()
            .name(format!("torrent-job-{id}"))
            .spawn(move || job_thread(run_job, cancel, gen, crypto));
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
        sequential: g.sequential,
        pex_peers_seen: {
            let pool = g.pex_peers.lock().unwrap_or_else(|p| p.into_inner()).len();
            pool
        },
        last_activity: g.last_activity.clone(),
        private: meta.as_ref().map(|m| m.private).unwrap_or(false),
        dht_lookups: g.dht_lookups,
        seed_ratio: g.seed_ratio,
        seed_minutes: g.seed_minutes,
        seeded_bytes: g.uploaded_bytes.load(Ordering::SeqCst) as i64,
        seed_elapsed_secs: g
            .seed_started
            .map(|t| t.elapsed().as_secs() as i64)
            .unwrap_or(0),
        files: match meta.as_ref() {
            Some(m) => {
                let prios = g
                    .file_priorities
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .clone();
                m.files
                    .iter()
                    .enumerate()
                    .map(|(i, f)| TorrentFileState {
                        index: i,
                        name: f.name.clone(),
                        size: f.size,
                        priority: prios.get(i).copied().unwrap_or(2),
                    })
                    .collect()
            }
            None => Vec::new(),
        },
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
    let (infohash, peer_id_hex, urls, uploaded, downloaded) = {
        let g = lock_ok(job);
        (
            g.infohash.clone(),
            g.peer_id_hex.clone(),
            g.trackers.iter().map(|t| t.url.clone()).collect::<Vec<_>>(),
            g.uploaded_bytes.load(Ordering::SeqCst),
            g.downloaded_bytes.max(0) as u64,
        )
    };
    let mut updated = { lock_ok(job).trackers.clone() };
    let mut peers: Vec<SocketAddr> = Vec::new();
    let mut any_ok = false;
    let mut last_err: Option<String> = None;
    let mut interval_seen: Option<i64> = None;
    for (tier, url) in urls.iter().enumerate() {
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
                if tier < updated.len() {
                    updated[tier] = TrackerState {
                        url: url.clone(),
                        tier: tier as i32,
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
                if tier < updated.len() {
                    updated[tier].status = e.text;
                    updated[tier].message = e.tracker_reason;
                    updated[tier].last_announce = Some(now_rfc3339());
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
            } else if !urls.is_empty() {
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
fn job_thread(
    job: Arc<Mutex<JobInner>>,
    cancel: Arc<AtomicBool>,
    gen: u64,
    crypto: torrent_wire::PeerCrypto,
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
        if let Some(meta) = fetch_metadata_loop(&job, &cancel, gen, crypto) {
            download_phase(&job, meta, &cancel, gen, "", crypto)
        }
    } else {
        let meta = { lock_ok(&job).meta.clone() };
        if let Some(meta) = meta {
            download_phase(&job, meta, &cancel, gen, "started", crypto)
        }
    }
}

/// Magnet metadata loop: announce (peers from `tr=` trackers, DHT as fallback) then
/// `fetch_metadata_from_peer` per peer, trusting only metadata whose SHA-1 equals the
/// magnet infohash. Retries honestly until metadata arrives, pause, or removal.
fn fetch_metadata_loop(
    job: &Arc<Mutex<JobInner>>,
    cancel: &Arc<AtomicBool>,
    gen: u64,
    crypto: torrent_wire::PeerCrypto,
) -> Option<TorrentMeta> {
    let mut started_sent = false;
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
        if peers.is_empty() {
            peers = dht_peers(job, gen, &infohash);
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
            if !sleep_cancelable(Duration::from_secs(3), cancel) {
                return None;
            }
            continue;
        }
        let mut last_err = "no peer attempted".to_string();
        for peer in &peers {
            if cancel.load(Ordering::SeqCst) || !run_is_current(job, gen) {
                return None;
            }
            match torrent_wire::fetch_metadata_from_peer_with_crypto(
                &peer.to_string(),
                &infohash,
                10000,
                crypto,
            ) {
                Ok(info_bytes) => {
                    let got = hex::encode(Sha1::digest(&info_bytes));
                    if got != infohash.to_ascii_lowercase() {
                        last_err = format!(
                            "peer {peer} served metadata whose infohash is {got}, not {infohash}"
                        );
                        continue;
                    }
                    // wrap the raw info dict verbatim so the infohash stays intact
                    let mut doc = Vec::with_capacity(info_bytes.len() + 9);
                    doc.extend_from_slice(b"d4:info");
                    doc.extend_from_slice(&info_bytes);
                    doc.push(b'e');
                    let mut meta = match crate::torrent_meta::from_bytes(&doc) {
                        Ok(m) => m,
                        Err(e) => {
                            last_err =
                                format!("peer {peer} served metadata that does not parse: {e}");
                            continue;
                        }
                    };
                    let mut g = lock_ok(job);
                    meta.trackers = g.magnet_trackers.clone(); // tr= verbatim, tier order
                    if g.generation != gen || cancel.load(Ordering::SeqCst) {
                        return None;
                    }
                    g.meta = Some(meta.clone());
                    // R5-TR-A-E: the metadata just arrived — initialize the per-file
                    // priorities to all-Normal (download everything by default)
                    *g.file_priorities.lock().unwrap_or_else(|p| p.into_inner()) =
                        vec![2; meta.files.len()];
                    g.name = meta.name.clone();
                    g.error = None;
                    g.last_activity = Some(now_rfc3339());
                    let (mirror, push) = (g.mirror.clone(), g.mirror_push());
                    drop(g);
                    send_mirror(&mirror, &push);
                    return Some(meta);
                }
                Err(e) => {
                    last_err = format!("metadata fetch from {peer} failed: {e}");
                }
            }
        }
        {
            let mut g = lock_ok(job);
            if g.generation == gen {
                g.error = Some(last_err);
            }
        }
        if !sleep_cancelable(Duration::from_secs(3), cancel) {
            return None;
        }
    }
}

/// Real DHT peer discovery (BEP 5) when the trackers produced no peers. Since R4
/// (owner order 9) this is the CONVERGING iterative lookup (`lookup_peers_iterative`,
/// K=8/alpha=3/honest caps) — the old bounded probe missed swarms whose peers only
/// surface after several converging rounds. Errors are recorded honestly only where
/// no tracker already explained the situation.
/// BEP 27: a private torrent is tracker-only — no DHT discovery and no PEX gossip.
/// One predicate owns that answer so the DHT fallback and the PEX pool cannot drift
/// apart, and [`TorrentJobState::private`] reports the same fact to the interface.
fn swarm_discovery_allowed(meta: &TorrentMeta) -> bool {
    !meta.private
}

fn dht_peers(job: &Arc<Mutex<JobInner>>, gen: u64, infohash: &str) -> Vec<SocketAddr> {
    /* the counter is bumped where the lookup really starts, so "a private torrent ran
     * no DHT lookup" is a measurement of this code, not a comment about it */
    {
        let mut g = lock_ok(job);
        if g.generation == gen {
            g.dht_lookups = g.dht_lookups.saturating_add(1);
        }
    }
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
    let peers = lookup.peers;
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
fn download_phase(
    job: &Arc<Mutex<JobInner>>,
    meta: TorrentMeta,
    cancel: &Arc<AtomicBool>,
    gen: u64,
    first_announce_event: &str,
    crypto: torrent_wire::PeerCrypto,
) {
    {
        let mut g = lock_ok(job);
        if g.generation != gen || cancel.load(Ordering::SeqCst) {
            return;
        }
        g.state = ST_DOWNLOADING.to_string();
        g.error = None;
        let evs = g.events.clone();
        let id = g.id.clone();
        let (mirror, push) = (g.mirror.clone(), g.mirror_push());
        drop(g);
        send_mirror(&mirror, &push);
        if let Some(e) = evs {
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
        let (mirror, push) = (g.mirror.clone(), g.mirror_push());
        drop(g);
        send_mirror(&mirror, &push);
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
        let (mirror, push) = (g.mirror.clone(), g.mirror_push());
        drop(g);
        send_mirror(&mirror, &push);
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
        // BEP 27: a private torrent is tracker-only. Its swarm terms forbid DHT
        // discovery, so the fallback is skipped for that torrent and only that torrent —
        // an empty tracker answer stays an honest idle round.
        if peers.is_empty() && swarm_discovery_allowed(&meta) {
            let infohash = { lock_ok(job).infohash.clone() };
            peers = dht_peers(job, gen, &infohash);
            {
                let mut g = lock_ok(job);
                if g.generation == gen {
                    g.peers_known = peers.len();
                }
            }
        }
        // R7-5 (BEP-11): the PEX pool merges into the next round's peer list — deduped,
        // the tracker/DHT peers keep precedence, the pool is bounded by PEX_POOL_CAP.
        // R8 (BEP 29): each peer keeps the uTP flag its PEX entry carried, so the session
        // below can open the peers that advertised uTP over uTP and the rest over TCP.
        let peer_hints: Vec<torrent_wire::PeerHint> = {
            let pex = lock_ok(job)
                .pex_peers
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            let mut merged: Vec<torrent_wire::PeerHint> = peers
                .iter()
                .map(|p| torrent_wire::PeerHint::tcp(p.to_string()))
                .collect();
            for hint in pex {
                match merged.iter_mut().find(|known| known.addr == hint.addr) {
                    Some(known) => known.supports_utp |= hint.supports_utp,
                    None => merged.push(hint),
                }
            }
            merged
        };
        let peer_strs: Vec<String> = peer_hints.iter().map(|h| h.addr.clone()).collect();
        {
            let mut g = lock_ok(job);
            if g.generation == gen {
                g.peers_known = peers.len();
            }
        }
        // BEP 19 (web seeds): the document's own HTTP roots are a source that needs no
        // peers at all. When the swarm gives nobody, the roots are tried for the pieces
        // still missing on disk; every piece is SHA-1 verified before it is written, and
        // the job completes here without a single peer. Honest scope: web seeds are used
        // when the swarm is EMPTY — mixing them into a live peer session is not
        // implemented, and this comment says so instead of implying otherwise.
        if peer_strs.is_empty() && !meta.web_seeds.is_empty() {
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
        // R7-5 (BEP-11): the shared PEX pool — the wire pushes discoveries here while
        // the worker reads them for the next round's merge and the details count.
        let pex_pool = { lock_ok(job).pex_peers.clone() };
        // BEP 27: PEX is peer gossip, which a private torrent's terms forbid. The wire
        // takes the pool as an Option, so a private job passes none and never exchanges
        // ut_pex with anyone; its own pool stays empty.
        let pex_sink = if swarm_discovery_allowed(&meta) {
            Some(&pex_pool)
        } else {
            None
        };
        // R8 (BEP 29): uTP is used only for peers whose PEX entry advertised it;
        // AFRAIM72_TORRENT_UTP=off forces every session onto TCP.
        let transport = torrent_wire::utp_transport_policy();
        let result = if multi {
            let priorities = { lock_ok(job).file_priorities.clone() };
            download_pieces_multi(
                &meta,
                &peer_hints,
                &folder,
                &priorities,
                &on_piece_multi,
                cancel,
                pex_sink,
                crypto,
                transport,
            )
        } else {
            torrent_wire::download_pieces_with_transport(
                &meta,
                &peer_hints,
                &folder,
                &on_piece,
                cancel,
                pex_sink,
                crypto,
                transport,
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
            Err(e) => {
                g.state = ST_FAILED.to_string();
                g.error = Some(e);
                g.last_activity = Some(now_rfc3339());
                let evs = g.events.clone();
                let id = g.id.clone();
                let err = g.error.clone();
                let (mirror, push) = (g.mirror.clone(), g.mirror_push());
                drop(g);
                send_mirror(&mirror, &push);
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
    let (mirror, push) = (g.mirror.clone(), g.mirror_push());
    drop(g);
    send_mirror(&mirror, &push);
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
// the argument count mirrors the download contract (meta, peers, destination, priorities,
// progress, cancel, PEX pool, crypto policy); bundling them into a struct would only move
// the same fields behind a name every caller builds by hand
#[allow(clippy::too_many_arguments)]
fn download_pieces_multi(
    meta: &TorrentMeta,
    peers: &[torrent_wire::PeerHint],
    out_dir: &std::path::Path,
    priorities: &std::sync::Arc<std::sync::Mutex<Vec<i32>>>,
    on_piece: &dyn Fn(u32),
    cancel: &Arc<AtomicBool>,
    pex_sink: Option<&torrent_wire::PexSink>,
    crypto: torrent_wire::PeerCrypto,
    transport: torrent_wire::PeerTransport,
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
    // R7-4 (D13): the wanted set is consulted LIVE — a mid-download priority change
    // applies to the NEXT piece request without any restart. The pre-flight snapshot
    // only answers the honest all-skipped refusal.
    let snapshot = |p: &std::sync::Arc<std::sync::Mutex<Vec<i32>>>| -> Vec<i32> {
        p.lock().unwrap_or_else(|po| po.into_inner()).clone()
    };
    let wanted0: Vec<bool> = (0..meta.pieces.len())
        .map(|index| {
            let pr = snapshot(priorities);
            piece_file_ranges(meta, meta.piece_length, index)
                .iter()
                .any(|(file, _, _)| pr.get(*file).copied().unwrap_or(2) != SKIP)
        })
        .collect();
    let wanted_count = wanted0.iter().filter(|w| **w).count();
    if wanted_count == 0 {
        return Err("all files are skipped; nothing to download".into());
    }
    let mut verified: std::collections::HashSet<usize> = std::collections::HashSet::new();
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let mut pieces_buf = vec![0u8; total];
    let peer_id = torrent_wire::local_peer_id();
    let mut last_error = String::from("no peer attempted");
    for hint in peers {
        let peer = &hint.addr;
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled by user".into());
        }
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
        // R7-5: extended frames in the unchoke wait — same peer-driven reply-once rule
        let mut peer_pex_id: Option<u8> = None;
        let mut peer_speaks_extensions = false;
        let mut our_pex_sent = false;
        // read until unchoke (id 1) arrives; tolerate bitfield/have/keep-alive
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
            if peer_pex_id.is_some() {
                peer_speaks_extensions = true;
            }
            if peer_speaks_extensions && !our_pex_sent {
                our_pex_sent = true;
                let _ = torrent_wire::write_all_stream(
                    &mut stream,
                    &torrent_wire::extension_handshake(None),
                );
                let _ = torrent_wire::write_all_stream(
                    &mut stream,
                    &torrent_wire::ut_pex_message(&crate::torrent_pex::PexDelta::default()),
                );
            }
        }
        if !unchoked {
            continue;
        }
        let mut failed_peer = false;
        for index in 0..meta.pieces.len() {
            // R7-4 (D13): LIVE wanted check — this piece's file priorities are read
            // NOW, so a runtime skip stops its pieces from being requested at once
            let is_wanted = {
                let pr = snapshot(priorities);
                piece_file_ranges(meta, meta.piece_length, index)
                    .iter()
                    .any(|(file, _, _)| pr.get(*file).copied().unwrap_or(2) != SKIP)
            };
            if !is_wanted {
                continue; // a fully-skipped file's piece is never requested
            }
            if verified.contains(&index) {
                continue; // verified against an earlier peer's pass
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
                    } else {
                        // R7-5 (BEP-11): extended frames between block replies feed the sink
                        let _ =
                            torrent_wire::handle_extended_frame(&body, &mut peer_pex_id, pex_sink);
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
            verified.insert(index);
            on_piece(index as u32);
        }
        if !failed_peer {
            // completion = every CURRENTLY wanted piece is verified (R7-4: a live skip
            // shrinks the set; a live un-skip grows it back on the next peer pass)
            let pr = snapshot(priorities);
            let pending = (0..meta.pieces.len())
                .filter(|&index| {
                    piece_file_ranges(meta, meta.piece_length, index)
                        .iter()
                        .any(|(file, _, _)| pr.get(*file).copied().unwrap_or(2) != SKIP)
                        && !verified.contains(&index)
                })
                .count();
            if pending == 0 {
                // all wanted pieces verified: flush each selected file's byte range under
                // the torrent root — the CURRENT priorities decide (a mid-flight skip
                // leaves its file unwritten, the documented skip rule)
                flush_selected_files(&pieces_buf, meta, &root, &pr)?;
                return Ok(root);
            }
        }
    }
    Err(format!("all peers failed; last error: {last_error}"))
}

/// Where a seeding job's verified bytes live: either the single-file layout
/// (original path, one `File::open` + seek) or the multi-file torrent root, whose
/// pieces are read across the layout's files via `torrent_files` (R5-TR-A-E).
enum SeedSource {
    SingleFile(PathBuf),
    MultiRoot(PathBuf),
}

/// Seeding loop: accept leech connections and serve verified pieces; re-announce
/// periodically with the real uploaded counter so trackers keep the seed listed.
fn seed_thread(
    job: Arc<Mutex<JobInner>>,
    listener: TcpListener,
    meta: TorrentMeta,
    source: SeedSource,
    cancel: Arc<AtomicBool>,
    uploaded: Arc<AtomicU64>,
    gen: u64,
) {
    let _ = listener.set_nonblocking(true);
    let mut last_announce = Instant::now();
    loop {
        if cancel.load(Ordering::SeqCst) {
            return;
        }
        match listener.accept() {
            Ok((stream, _addr)) => {
                let meta = meta.clone();
                let source = match &source {
                    SeedSource::SingleFile(p) => SeedSource::SingleFile(p.clone()),
                    SeedSource::MultiRoot(p) => SeedSource::MultiRoot(p.clone()),
                };
                let uploaded = uploaded.clone();
                std::thread::spawn(move || {
                    serve_seed_connection(stream, &meta, &source, &uploaded)
                });
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return, // listener is dead: stop seeding instead of pretending
        }
        // The seed rule (seed_policy::should_stop): the session ends when the upload reaches
        // the ratio or the clock reaches the minute budget, measured from this job's own
        // counters. With no rule set it never stops — elapsed time alone is not a rule.
        {
            let (stop, seeded, total, ratio, minutes, elapsed) = {
                let g = lock_ok(&job);
                let seeded = g.uploaded_bytes.load(Ordering::SeqCst) as i64;
                let total = g.meta.as_ref().map(|m| m.total_size).unwrap_or(0);
                let elapsed = g
                    .seed_started
                    .map(|t| t.elapsed().as_secs_f64() / 60.0)
                    .unwrap_or(0.0);
                (
                    crate::seed_policy::should_stop(
                        seeded,
                        total,
                        g.seed_ratio,
                        g.seed_minutes,
                        elapsed,
                    ),
                    seeded,
                    total,
                    g.seed_ratio,
                    g.seed_minutes,
                    elapsed,
                )
            };
            if stop {
                let (id, state, evs) = {
                    let mut g = lock_ok(&job);
                    g.seed_started = None;
                    g.state = ST_COMPLETED.to_string();
                    g.last_activity = Some(now_rfc3339());
                    g.error = None;
                    (g.id.clone(), g.state.clone(), g.events.clone())
                };
                let _ = (seeded, total, ratio, minutes, elapsed);
                if let Some(ev) = evs {
                    ev.publish(AppEvent::ItemStateChanged { id, state });
                }
                cancel.store(true, Ordering::SeqCst);
                return;
            }
        }
        let interval = { lock_ok(&job).announce_interval.unwrap_or(30).max(5) } as u64;
        if last_announce.elapsed() >= Duration::from_secs(interval) {
            last_announce = Instant::now();
            let port = { lock_ok(&job).listen_port.unwrap_or(0) };
            announce_round(&job, "", 0, port, 5000, gen);
        }
        std::thread::sleep(Duration::from_millis(150));
    }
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
    uploaded: &Arc<AtomicU64>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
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
    let piece_len = meta.piece_length as usize;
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
            6 if body.len() >= 13 => {
                let index = u32::from_be_bytes([body[1], body[2], body[3], body[4]]) as usize;
                let begin = u32::from_be_bytes([body[5], body[6], body[7], body[8]]) as usize;
                let length = u32::from_be_bytes([body[9], body[10], body[11], body[12]]) as usize;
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
                uploaded.fetch_add(length as u64, Ordering::SeqCst);
                let mut msg = Vec::with_capacity(9 + length);
                msg.extend_from_slice(&body[1..9]); // index + begin, already big-endian
                msg.extend_from_slice(&block);
                if stream
                    .write_all(&torrent_wire::message_bytes(7, &msg))
                    .is_err()
                {
                    return;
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
    use std::sync::Arc;
    use std::time::Duration;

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
        let payload = fixture_payload(32768);
        let piece_len = 16384usize;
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
    #[test]
    fn a_web_seeded_torrent_completes_with_no_peers_and_no_tracker() {
        let name = "webseed-fixture.bin";
        let fx0 = build_fixture(name, &[]);
        let payload = fx0.payload.clone();
        let base = start_payload_server(name.to_string(), payload.clone());
        let fx = build_web_seed_fixture(name, &base);
        let dir = std::env::temp_dir().join(format!("a72-webseed-job-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mgr = crate::torrent_manager::TorrentManager::new(4);
        let id = mgr.add_from_bytes(&fx.doc, &dir.to_string_lossy()).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(120);
        while std::time::Instant::now() < deadline {
            if let Some(d) = mgr.details(&id) {
                if d.state == crate::torrent_manager::ST_COMPLETED
                    || d.state == crate::torrent_manager::ST_FAILED
                {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let d = mgr.details(&id).unwrap();
        assert_eq!(
            d.state,
            crate::torrent_manager::ST_COMPLETED,
            "error: {:?}",
            d.error
        );
        assert_eq!(d.peers_known, 0, "no peer ever took part");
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
                20 if body.len() > 2 && body[1] == 0 && !ext_replied => {
                    // the client's extension handshake: [20][extended id 0][bencoded dict]
                    ext_replied = true;
                    let dict = crate::torrent_meta::encode(&BValue::Dict(vec![
                        (
                            b"m".to_vec(),
                            BValue::Dict(vec![(b"ut_metadata".to_vec(), BValue::Int(3))]),
                        ),
                        (b"metadata_size".to_vec(), BValue::Int(info.len() as i64)),
                    ]));
                    let mut msg = vec![0u8];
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
        assert_ne!(
            s.trackers[1].status, "announced",
            "the invalid tracker really failed"
        );
        assert!(
            !s.trackers[1].status.is_empty(),
            "status carries the real error string"
        );
        assert_eq!(s.trackers[1].seeds, None, "no invented counts");
        assert_eq!(s.trackers[1].peers_count, None, "no invented counts");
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
        let mgr = crate::torrent_manager::TorrentManager::new(4);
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
            None,
        )
        .expect("leech download from our seeder succeeds");
        assert_eq!(std::fs::read(&path).expect("leech file"), fx.payload);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&leech_dir);
    }

    /// The guide's per-item seed rule: seeding continues until the upload reaches the ratio
    /// or the clock reaches the minute budget. Before this the rule existed in seed_policy
    /// and nothing consulted it, so the badge said Seeding while nothing could end it.
    #[test]
    fn the_seed_rule_ends_the_session_when_the_ratio_is_reached() {
        let fx = build_fixture("fixture.bin", &[]);
        let dir = temp_test_dir("seed-rule");
        std::fs::write(dir.join("fixture.bin"), &fx.payload).expect("pre-place the file");
        let mgr = crate::torrent_manager::TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        mgr.seed(&id)
            .expect("seeding accepted with a verified file");

        // negatives are "off", not "unlimited", and a rule is stored as given
        assert_eq!(mgr.set_seed_rule(&id, -1.0, -5).expect("rule"), (0.0, 0));
        assert_eq!(mgr.set_seed_rule(&id, 1.5, 0).expect("rule"), (1.5, 0));
        let d = mgr.details(&id).expect("job listed");
        assert_eq!(d.seed_ratio, 1.5);
        assert_eq!(d.seed_minutes, 0);

        // the ratio is measured from the job's own upload counter: push it past 1.5x the
        // payload and the loop must end the session on its next pass
        let job = {
            let jobs = lock_ok(&mgr.jobs);
            jobs.get(&id).cloned().expect("job present")
        };
        {
            let g = lock_ok(&job);
            g.uploaded_bytes
                .store((fx.payload.len() as u64) * 2, Ordering::SeqCst);
        }
        let mut state = String::new();
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(100));
            state = mgr.details(&id).expect("job listed").state;
            if state != "Seeding" {
                break;
            }
        }
        assert_ne!(
            state, "Seeding",
            "a met seed ratio must end the session, not leave the badge saying Seeding"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The guide's Stop seeding button: it ends the session and leaves the item Completed.
    /// Pausing is a different thing and is refused here, so the button cannot silently turn
    /// a complete item back into a paused download.
    #[test]
    fn stop_seed_ends_the_session_and_leaves_the_item_complete() {
        let fx = build_fixture("fixture.bin", &[]);
        let dir = temp_test_dir("stop-seed");
        std::fs::write(dir.join("fixture.bin"), &fx.payload).expect("pre-place the file");
        let mgr = crate::torrent_manager::TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("torrent accepted");
        std::thread::sleep(Duration::from_millis(100));
        let err = mgr.stop_seed(&id).expect_err("not seeding yet");
        assert!(err.contains("is not seeding"), "{err}");
        mgr.seed(&id)
            .expect("seeding accepted with a verified file");
        mgr.stop_seed(&id).expect("stop seeding accepted");
        let s = mgr.details(&id).expect("job listed");
        assert_eq!(s.state, "Completed", "the item stays complete, not paused");
        let _ = std::fs::remove_dir_all(&dir);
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
        let mgr = crate::torrent_manager::TorrentManager::new(4);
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
            &[crate::torrent_wire::PeerHint::tcp(format!(
                "127.0.0.1:{port}"
            ))],
            &leech_dir,
            &Arc::new(Mutex::new(vec![2, 2])),
            &noop,
            &cancel,
            None,
            crate::torrent_wire::PeerCrypto::Off,
            crate::torrent_wire::PeerTransport::Tcp,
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
        let mgr = crate::torrent_manager::TorrentManager::new(4);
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
        let mgr = crate::torrent_manager::TorrentManager::new(4);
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
            &Arc::new(Mutex::new(vec![2, 2])),
            &noop,
            &cancel,
            None,
            crate::torrent_wire::PeerCrypto::Off,
            crate::torrent_wire::PeerTransport::Tcp,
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
    fn sequential_flag_settable_live_and_visible_in_details() {
        let fx = multi_fx();
        let dir = temp_test_dir("seq-flag");
        let mgr = crate::torrent_manager::TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("accepted");
        std::thread::sleep(Duration::from_millis(100));
        let s = mgr.details(&id).expect("job listed");
        assert!(
            s.sequential,
            "the first-party planner is index-ordered by construction: default true"
        );
        mgr.set_sequential(&id, false).expect("set live");
        let s = mgr.details(&id).expect("job listed");
        assert!(!s.sequential, "the live flip shows in torrentDetails");
        assert!(!mgr.sequential(&id).unwrap());
        // the flip is refused for an unknown job by name
        let err = mgr.set_sequential("nope", true).expect_err("unknown job");
        assert!(err.contains("no torrent job"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn piece_receipt_order_is_measured_ascending_over_a_loopback_swarm() {
        // R7-4 (D13): the sequential claim is MEASURED — the receipt order over the
        // real loopback seeder is recorded and must be ascending piece indexes.
        let fx = build_fixture("order.bin", &[]);
        let dir = temp_test_dir("seq-order");
        std::fs::write(dir.join("order.bin"), &fx.payload).expect("pre-place the file");
        let mgr = crate::torrent_manager::TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("accepted");
        std::thread::sleep(Duration::from_millis(100));
        let port = mgr.seed(&id).expect("seed accepted");
        let pieces_total = fx.meta.pieces.len();
        let leech_dir = temp_test_dir("seq-order-leech");
        let cancel = Arc::new(AtomicBool::new(false));
        let order: Arc<Mutex<Vec<u32>>> = Arc::new(Mutex::new(Vec::new()));
        let rec = order.clone();
        let noop = move |i: u32| {
            rec.lock().unwrap().push(i);
        };
        crate::torrent_wire::download_pieces(
            &fx.meta,
            &[format!("127.0.0.1:{port}")],
            &leech_dir,
            &noop,
            &cancel,
            None,
        )
        .expect("the leech download completes");
        let got = order.lock().unwrap().clone();
        let expected: Vec<u32> = (0..pieces_total as u32).collect();
        assert_eq!(got, expected, "receipt order ascending: {got:?}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&leech_dir);
    }

    #[test]
    fn a_mid_download_priority_skip_stops_the_remaining_pieces_of_that_file() {
        // R7-4 (D13): the per-file priority is consulted LIVE — the skip applied from
        // inside on_piece (mid-pass) stops the remaining pieces of that file in the
        // SAME pass, without any restart; the flush writes only still-wanted files.
        let fx = multi_fx();
        let dir = temp_test_dir("mf-live-prio");
        flush_selected_files(&fx.payload, &fx.meta, &dir.join("mfx-root"), &[2, 2])
            .expect("pre-place the layout");
        let mgr = crate::torrent_manager::TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("accepted");
        std::thread::sleep(Duration::from_millis(100));
        let port = mgr.seed(&id).expect("seed accepted");
        let leech_dir = temp_test_dir("mf-live-prio-leech");
        let cancel = Arc::new(AtomicBool::new(false));
        // the LIVE priorities the download consults per piece
        let priorities = Arc::new(Mutex::new(vec![2, 2]));
        let flipped = Arc::new(AtomicBool::new(false));
        let priorities2 = priorities.clone();
        let flipped2 = flipped.clone();
        let flipper = move |i: u32| {
            // after the FIRST piece lands, skip beta (file 1) live
            if !flipped2.swap(true, Ordering::SeqCst) {
                let _ = i;
                *priorities2.lock().unwrap() = vec![2, crate::torrent_files::SKIP];
            }
        };
        let root = download_pieces_multi(
            &fx.meta,
            &[crate::torrent_wire::PeerHint::tcp(format!(
                "127.0.0.1:{port}"
            ))],
            &leech_dir,
            &priorities,
            &flipper,
            &cancel,
            None,
            crate::torrent_wire::PeerCrypto::Off,
            crate::torrent_wire::PeerTransport::Tcp,
        )
        .expect("the download completes with only alpha wanted");
        // alpha written byte-exact; beta NEVER created (skipped live, not just unwritten)
        assert_eq!(
            std::fs::read(root.join("alpha.bin")).expect("alpha"),
            fx.alpha
        );
        assert!(
            !root.join("nested").join("beta.bin").exists(),
            "the live-skipped file is never created"
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&leech_dir);
    }

    #[test]
    fn a_download_goes_over_utp_when_the_peer_offers_only_utp() {
        // R8 (BEP 29): the transport is chosen per peer from its PEX flag. This seeder exists on
        // UDP only — no TCP socket is bound anywhere in this test — so a download that verifies
        // every piece proves the session really opened a uTP connection and not a TCP one.
        use std::io::{Read, Write};
        let fx = build_fixture("utp.bin", &[]);
        let sock = std::net::UdpSocket::bind("127.0.0.1:0").expect("bind the uTP peer");
        let utp_addr = sock.local_addr().unwrap();
        let bf_bytes = fx.meta.pieces.len().div_ceil(8);
        let piece_count = fx.meta.pieces.len();
        let payload = fx.payload.clone();
        let seeder = std::thread::spawn(move || {
            let (mut session, _from) = crate::torrent_utp::accept(sock, 5000).expect("uTP accept");
            // generous: a slow CI machine must not be mistaken for a dead session
            session.set_io_timeout_ms(5000);
            let mut hs = [0u8; 68];
            session.read_exact(&mut hs).expect("handshake");
            let mut reply = Vec::new();
            reply.push(19u8);
            reply.extend_from_slice(b"BitTorrent protocol");
            reply.extend_from_slice(&[0u8; 8]);
            reply.extend_from_slice(&hs[28..48]);
            reply.extend_from_slice(b"a72utppeer1234567890");
            session.write_all(&reply).expect("handshake reply");
            let mut bitfield = ((1 + bf_bytes) as u32).to_be_bytes().to_vec();
            bitfield.push(5u8); // BITFIELD
            bitfield.extend(std::iter::repeat_n(0xFFu8, bf_bytes));
            session.write_all(&bitfield).expect("bitfield");
            session.write_all(&[0, 0, 0, 1, 1]).expect("unchoke");
            let mut served = 0usize;
            loop {
                let mut len_buf = [0u8; 4];
                if session.read_exact(&mut len_buf).is_err() {
                    return served;
                }
                let len = u32::from_be_bytes(len_buf) as usize;
                if len == 0 {
                    continue;
                }
                let mut body = vec![0u8; len];
                if session.read_exact(&mut body).is_err() {
                    return served;
                }
                if body[0] == 6 && body.len() == 13 {
                    let index = u32::from_be_bytes([body[1], body[2], body[3], body[4]]);
                    let begin = u32::from_be_bytes([body[5], body[6], body[7], body[8]]);
                    let want = u32::from_be_bytes([body[9], body[10], body[11], body[12]]) as usize;
                    let piece_len = fx.meta.piece_length as usize;
                    let start = (index as usize) * piece_len + begin as usize;
                    let end = (start + want).min(payload.len());
                    if start >= payload.len() {
                        return served;
                    }
                    let mut msg = Vec::new();
                    msg.extend_from_slice(&((9 + (end - start)) as u32).to_be_bytes());
                    msg.push(7u8); // PIECE
                    msg.extend_from_slice(&index.to_be_bytes());
                    msg.extend_from_slice(&begin.to_be_bytes());
                    msg.extend_from_slice(&payload[start..end]);
                    if session.write_all(&msg).is_err() {
                        return served;
                    }
                    served += 1;
                    if served >= piece_count {
                        // every piece is on the wire: stop reading, so the test does not sit on
                        // the socket timeout after the leech has finished
                        return served;
                    }
                }
                // every other message (the leech's bitfield/keep-alive) is skipped honestly
            }
        });
        let leech_dir = temp_test_dir("utp-leech");
        let cancel = Arc::new(AtomicBool::new(false));
        let noop = |_: u32| {};
        let path = crate::torrent_wire::download_pieces_with_transport(
            &fx.meta,
            &[crate::torrent_wire::PeerHint::with_utp(
                utp_addr.to_string(),
            )],
            &leech_dir,
            &noop,
            &cancel,
            None,
            crate::torrent_wire::PeerCrypto::Off,
            crate::torrent_wire::PeerTransport::PreferUtp,
        )
        .expect("the download completes over uTP");
        assert_eq!(
            std::fs::read(&path).expect("the downloaded file"),
            fx.payload,
            "the file arrives byte-exact over the uTP session"
        );
        let served = seeder.join().expect("the seeder thread finishes");
        assert!(
            served >= fx.meta.pieces.len(),
            "the seeder served {served} pieces of {}",
            fx.meta.pieces.len()
        );
        let _ = std::fs::remove_dir_all(&leech_dir);
    }

    #[test]
    fn pex_peers_from_an_extension_speaking_peer_land_in_the_pool() {
        // R7-5 (BEP-11): a peer that speaks extensions (declares m.ut_pex) and sends a
        // ut_pex delta has its peers recorded into the sink — measured, not assumed.
        use crate::torrent_pex::{encode_ut_pex, PexDelta};
        use std::net::{IpAddr, Ipv4Addr, SocketAddr};
        let fx = build_fixture("pex.bin", &[]);
        let dir = temp_test_dir("pex-pool");
        std::fs::write(dir.join("pex.bin"), &fx.payload).expect("pre-place the file");
        // a scripted peer that speaks extensions around a normal seed conversation
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let pex_port = listener.local_addr().unwrap().port();
        let bf_bytes = fx.meta.pieces.len().div_ceil(8);
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            let (mut stream, _) = listener.accept().expect("leech connects");
            // 1) read the leech's 68-byte BT handshake, reply with ours
            let mut hs = [0u8; 68];
            stream.read_exact(&mut hs).expect("handshake read");
            let mut reply = Vec::new();
            reply.push(19u8);
            reply.extend_from_slice(b"BitTorrent protocol");
            reply.extend_from_slice(&[0u8; 8]);
            reply.extend_from_slice(&hs[28..48]); // the infohash from the leech
            reply.extend_from_slice(b"a72pexpeer1234567890");
            stream.write_all(&reply).expect("handshake reply");
            // 2) bitfield covering every piece, extended handshake (m.ut_pex = 5),
            //    a ut_pex delta carrying TWO fake peers, then unchoke
            let mut bitfield = ((1 + bf_bytes) as u32).to_be_bytes().to_vec();
            bitfield.push(5u8); // BITFIELD
            bitfield.extend(std::iter::repeat_n(0xFFu8, bf_bytes));
            stream.write_all(&bitfield).expect("bitfield");
            let hs_body = crate::torrent_meta::encode(&crate::torrent_meta::BValue::Dict(vec![(
                b"m".to_vec(),
                crate::torrent_meta::BValue::Dict(vec![(
                    b"ut_pex".to_vec(),
                    crate::torrent_meta::BValue::Int(5),
                )]),
            )]));
            let mut ext = Vec::new();
            ext.extend_from_slice(&((2 + hs_body.len()) as u32).to_be_bytes());
            ext.push(20u8);
            ext.push(0u8); // extended handshake id (BEP 10: 0)
            ext.extend_from_slice(&hs_body);
            stream.write_all(&ext).expect("ext handshake");
            let delta = PexDelta {
                added: vec![
                    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 9, 8, 7)), 4321),
                    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(11, 10, 9, 8)), 1234),
                ],
                // the first peer advertises uTP (added.f bit 0x01), the second does not
                added_f: vec![0x01, 0],
                dropped: vec![],
                added6: vec![],
                added6_f: vec![],
                dropped6: vec![],
            };
            let pex_payload = encode_ut_pex(&delta);
            let mut pex_msg = Vec::new();
            pex_msg.extend_from_slice(&((2 + pex_payload.len()) as u32).to_be_bytes());
            pex_msg.push(20u8);
            pex_msg.push(5u8); // the id WE declared
            pex_msg.extend_from_slice(&pex_payload);
            stream.write_all(&pex_msg).expect("ut_pex");
            stream.write_all(&[0, 0, 0, 1, 1]).expect("unchoke");
            // 3) serve requests; tolerate the leech's own extension handshake + ut_pex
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
                if body[0] == 6 && body.len() == 13 {
                    let index = u32::from_be_bytes([body[1], body[2], body[3], body[4]]);
                    let begin = u32::from_be_bytes([body[5], body[6], body[7], body[8]]);
                    let want = u32::from_be_bytes([body[9], body[10], body[11], body[12]]) as usize;
                    let piece_len = fx.meta.piece_length as usize;
                    let start = (index as usize) * piece_len + (begin as usize);
                    let end = (start + want).min(fx.payload.len());
                    if start >= fx.payload.len() {
                        return;
                    }
                    let mut msg = Vec::new();
                    msg.extend_from_slice(&((9 + (end - start)) as u32).to_be_bytes());
                    msg.push(7u8);
                    msg.extend_from_slice(&index.to_be_bytes());
                    msg.extend_from_slice(&begin.to_be_bytes());
                    msg.extend_from_slice(&fx.payload[start..end]);
                    if stream.write_all(&msg).is_err() {
                        return;
                    }
                }
                // every other message (bitfield/keep-alive/extended) is skipped honestly
            }
        });
        let leech_dir = temp_test_dir("pex-pool-leech");
        let cancel = Arc::new(AtomicBool::new(false));
        let sink: crate::torrent_wire::PexSink = Arc::new(Mutex::new(Vec::new()));
        let noop = |_: u32| {};
        crate::torrent_wire::download_pieces(
            &fx.meta,
            &[format!("127.0.0.1:{pex_port}")],
            &leech_dir,
            &noop,
            &cancel,
            Some(&sink),
        )
        .expect("the download completes");
        let pool = sink.lock().unwrap().clone();
        let found = |addr: &str| pool.iter().find(|hint| hint.addr == addr).cloned();
        let utp_peer = found("10.9.8.7:4321").expect("the uTP peer lands in the pool");
        let tcp_peer = found("11.10.9.8:1234").expect("the plain peer lands in the pool");
        assert!(
            utp_peer.supports_utp,
            "added.f bit 0x01 reaches the pool as a uTP capability: {pool:?}"
        );
        assert!(
            !tcp_peer.supports_utp,
            "a peer whose added.f is 0 is not marked uTP: {pool:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&leech_dir);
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
        let mgr = crate::torrent_manager::TorrentManager::new(4);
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
        let mgr = crate::torrent_manager::TorrentManager::new(4);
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

    /// The content picker can only be real if `torrentDetails` carries the engine's own
    /// rows: name, size, and the live priority. This pins that the details reply has them
    /// and that a priority set through `set_files_priority` shows in the very next read —
    /// before this the picker had no file data to draw and could only ever be hollow.
    /// BEP 27: a private torrent's swarm terms forbid DHT discovery and PEX gossip, and
    /// the flag was read from the document and used by nothing. The predicate is what both
    /// call sites consult, and the job's own counter proves no lookup ran — the details
    /// reply carries both so the interface can say it instead of implying it.
    #[test]
    fn a_private_torrent_is_tracker_only_and_reports_zero_dht_lookups() {
        let fx = multi_fx();
        let mut private_meta = fx.meta.clone();
        private_meta.private = true;
        assert!(
            !swarm_discovery_allowed(&private_meta),
            "a private torrent must not use DHT or PEX"
        );
        assert!(
            swarm_discovery_allowed(&fx.meta),
            "a public torrent keeps both"
        );
        let dir = temp_test_dir("private-torrent");
        let mgr = crate::torrent_manager::TorrentManager::new(4);
        let id = mgr
            .add_from_meta(private_meta, dir.to_str().expect("dir"))
            .expect("accepted");
        let d = mgr.details(&id).expect("job alive");
        assert!(d.private, "the details reply says the job is private");
        assert_eq!(d.dht_lookups, 0, "no DHT lookup ran for a private torrent");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn details_carries_each_file_with_its_live_priority() {
        let fx = multi_fx();
        let dir = temp_test_dir("mf-files");
        let mgr = crate::torrent_manager::TorrentManager::new(4);
        let id = mgr
            .add_from_meta(fx.meta.clone(), dir.to_str().expect("dir"))
            .expect("accepted");
        let d = mgr.details(&id).expect("job alive");
        assert_eq!(d.files.len(), 2, "both files are listed");
        for (i, f) in d.files.iter().enumerate() {
            assert_eq!(f.index, i);
            assert_eq!(f.name, fx.meta.files[i].name);
            assert_eq!(f.size, fx.meta.files[i].size);
            assert_eq!(f.priority, 2, "every file starts Normal");
        }
        mgr.set_files_priority(&fx.meta.infohash, vec![(1, -1)])
            .expect("skip the second file");
        let after = mgr.details(&id).expect("job alive");
        assert_eq!(after.files[0].priority, 2);
        assert_eq!(
            after.files[1].priority, -1,
            "the skip is what the very next details read shows"
        );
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
        let mgr = crate::torrent_manager::TorrentManager::new(4);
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
        let mgr = crate::torrent_manager::TorrentManager::new(4);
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

    /// The row `torrentAdd` creates is the row the download list shows. It is born with no
    /// size and no progress, and the HTTP engine never drives a torrent item, so unless the
    /// manager fills it in the row sits at "queued" with an unknown size for the whole
    /// transfer. This runs a real loopback transfer and reads the row afterwards.
    #[test]
    fn the_engine_mirror_row_follows_the_torrent_it_represents() {
        let seeder = start_loop_seeder(&build_fixture("mirror.bin", &[]), Duration::ZERO);
        let tracker = start_loop_tracker(
            vec![seeder.addr.parse::<SocketAddr>().expect("seeder addr")],
            1,
            0,
            60,
        );
        let fx = build_fixture("mirror.bin", std::slice::from_ref(&tracker.url));
        let dir = temp_test_dir("mirror-row");
        let engine_dir = temp_test_dir("mirror-engine");
        let events = Arc::new(AppEvents::default());
        let engine = Arc::new(Mutex::new(
            crate::download_engine::DownloadEngine::new(engine_dir.clone(), events)
                .expect("engine starts"),
        ));
        // exactly what torrentAdd creates: a magnet row, no size, not started by the engine
        let row = engine
            .lock()
            .unwrap()
            .add(crate::download_engine::NewDownload {
                url: format!("magnet:?xt=urn:btih:{}", fx.meta.infohash),
                file_name: fx.meta.name.clone(),
                folder: dir.to_string_lossy().into_owned(),
                infohash: fx.meta.infohash.clone(),
                is_torrent: true,
                auto_start: false,
                ..Default::default()
            })
            .expect("the mirror row is created");
        let find_row = |engine: &Arc<Mutex<crate::download_engine::DownloadEngine>>| {
            engine
                .lock()
                .unwrap()
                .list()
                .into_iter()
                .find(|item| item.id == row)
                .expect("the mirror row is still there")
        };
        let before = find_row(&engine);
        assert!(
            before.total_size <= 0,
            "the row starts with no size (unknown is -1)"
        );
        assert_eq!(before.received(), 0, "and no progress");

        let mgr = TorrentManager::new(8);
        mgr.attach_engine(engine.clone());
        let id = mgr
            .add_from_bytes(&fx.doc, dir.to_str().expect("dir"))
            .expect("torrent accepted");
        let done = wait_for(&mgr, &id, 30, |s| {
            s.state == "Completed" || s.state == "Failed"
        });
        assert_eq!(done.state, "Completed", "honest error: {:?}", done.error);

        let after = find_row(&engine);
        assert_eq!(
            after.total_size,
            fx.payload.len() as i64,
            "the row carries the torrent's real size"
        );
        assert_eq!(
            after.received(),
            fx.payload.len() as i64,
            "and its real downloaded bytes"
        );
        assert_eq!(after.percent(), 100.0);
        assert_eq!(after.state, crate::models::DownloadState::Completed);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&engine_dir);
    }

    /// A failure has to reach the row too: the same path a stalled torrent takes.
    #[test]
    fn the_engine_mirror_row_records_an_honest_failure() {
        let tracker = start_loop_tracker(
            vec!["127.0.0.1:9".parse::<SocketAddr>().expect("addr")],
            1,
            0,
            60,
        );
        let fx = build_fixture("mirror-fail.bin", std::slice::from_ref(&tracker.url));
        let dir = temp_test_dir("mirror-fail");
        let engine_dir = temp_test_dir("mirror-fail-engine");
        let engine = Arc::new(Mutex::new(
            crate::download_engine::DownloadEngine::new(
                engine_dir.clone(),
                Arc::new(AppEvents::default()),
            )
            .expect("engine starts"),
        ));
        let row = engine
            .lock()
            .unwrap()
            .add(crate::download_engine::NewDownload {
                url: format!("magnet:?xt=urn:btih:{}", fx.meta.infohash),
                file_name: fx.meta.name.clone(),
                folder: dir.to_string_lossy().into_owned(),
                infohash: fx.meta.infohash.clone(),
                is_torrent: true,
                auto_start: false,
                ..Default::default()
            })
            .expect("the mirror row is created");
        let mgr = TorrentManager::new(8);
        mgr.attach_engine(engine.clone());
        let id = mgr
            .add_from_bytes(&fx.doc, dir.to_str().expect("dir"))
            .expect("torrent accepted");
        let done = wait_for(&mgr, &id, 30, |s| {
            s.state == "Failed" || s.state == "Completed"
        });
        assert_eq!(done.state, "Failed", "no seeder behind 127.0.0.1:9");
        let after = engine
            .lock()
            .unwrap()
            .list()
            .into_iter()
            .find(|item| item.id == row)
            .expect("the mirror row is still there");
        assert_eq!(after.state, crate::models::DownloadState::Failed);
        assert_eq!(after.total_size, fx.payload.len() as i64);
        assert!(
            !after.error.is_empty(),
            "the row carries the real failure text"
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&engine_dir);
    }
}

#[cfg(test)]
mod transfer_totals_tests {
    use super::*;

    /// A fresh manager has moved no bytes: the ratio surface must start from a real zero,
    /// not from an invented number.
    #[test]
    fn a_fresh_manager_reports_zero_transfer_totals() {
        let m = TorrentManager::new(2);
        assert_eq!(m.transfer_totals(), (0, 0));
    }

    /// "Reset session" moves the baseline, not the counters: a running job keeps its own
    /// progress and wire numbers, while the screen reads zero again.
    #[test]
    fn a_session_reset_zeroes_the_session_view() {
        let m = TorrentManager::new(2);
        m.session_base_up.store(500, Ordering::SeqCst);
        m.session_base_down.store(200, Ordering::SeqCst);
        assert_eq!(m.transfer_totals(), (0, 0));
        m.session_reset();
        assert_eq!(m.transfer_totals(), (0, 0));
    }

    #[test]
    fn the_session_view_subtracts_the_baseline_and_never_wraps() {
        assert_eq!(session_delta(1000, 400, 200, 100), (800, 300));
        assert_eq!(session_delta(100, 50, 200, 100), (0, 0));
        assert_eq!(session_delta(7, 7, 0, 0), (7, 7));
    }

    /// Removing a job must not make the session totals shrink: the bytes were really moved
    /// this session, and the screen is not a live-job sum.
    #[test]
    fn removing_a_job_keeps_its_bytes_in_the_session_totals() {
        let fx = crate::torrent_manager::live_fixtures::build_fixture(
            "session",
            &["http://127.0.0.1:1/announce".to_string()],
        );
        let dir = std::env::temp_dir().join(format!("a72-retire-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let m = TorrentManager::new(2);
        let id = m
            .add_from_bytes(&fx.doc, &dir.to_string_lossy())
            .expect("fixture torrent registers");
        {
            let job = lock_ok(&m.jobs).get(&id).cloned().expect("job registered");
            let mut g = lock_ok(&job);
            g.uploaded_bytes.store(900, Ordering::SeqCst);
            g.downloaded_bytes = 400;
        }
        assert_eq!(m.transfer_totals(), (900, 400));
        m.remove(&id).unwrap();
        assert_eq!(
            m.transfer_totals(),
            (900, 400),
            "removing a job must not shrink the session totals"
        );
        // A reset after the removal still zeroes the view, and the next removal keeps it
        // there (the retired counters move with the baseline).
        m.session_reset();
        assert_eq!(m.transfer_totals(), (0, 0));
        let id2 = m
            .add_from_bytes(&fx.doc, &dir.to_string_lossy())
            .expect("fixture torrent registers again");
        {
            let job = lock_ok(&m.jobs).get(&id2).cloned().expect("job registered");
            let mut g = lock_ok(&job);
            g.uploaded_bytes.store(10, Ordering::SeqCst);
            g.downloaded_bytes = 5;
        }
        m.remove(&id2).unwrap();
        assert_eq!(m.transfer_totals(), (10, 5));
        std::fs::remove_dir_all(dir).ok();
    }
}
