//! Ported from src/Afraim72.Core/DownloadEngine.cs — the live download engine.
//!
//! Real behavior: probe -> plan segments -> pump ranged GETs on worker threads ->
//! assemble -> verify -> post steps. Every number the UI shows comes from these
//! measured counters (truth law). Unknown state answers with an explicit error,
//! never an invented value.

use crate::app_events::{AppEvent, AppEvents};
use crate::app_log;
use crate::download_names;
use crate::engine_probe::{self, ProbeResult};
use crate::host_limits;
use crate::models::{DownloadItem, DownloadState, SegmentState};
use crate::segment_planner;
use crate::settings::AppSettings;
use crate::store::Store;
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use uuid::Uuid;

// R5-INT-1 (integration wave, XR-C-1 closed): the TR-C child-module shim is GONE —
// lib.rs carries `pub mod trash;` (:64) and this file reaches it through the explicit
// crate-root path. The dead shim copy used to double-compile the module (22 trash
// tests = 11×2 duplicates) — exactly one copy compiles now.
use crate::trash::{self, Trash};

/// The add-dialog payload (C# NewDownload).
#[derive(Debug, Clone)]
pub struct NewDownload {
    pub url: String,
    pub file_name: String,
    pub folder: String,
    pub category: String,
    pub description: String,
    pub user: String,
    pub password_storage: String,
    pub referer: String,
    pub cookies: String,
    pub expected_hash: String,
    pub queue: String,
    /// R2-03: optional per-item speed cap in bytes/sec (0 = engine default, unlimited).
    pub limit_bps: i64,
    pub auto_start: bool,
    pub segments_planned: i32,
    pub is_torrent: bool,
    pub infohash: String,
    pub persist: bool,
    /// R3 transfer (R7 line: tags): initial tags on the new item.
    pub tags: Vec<String>,
    /// R3 transfer (R7 line: mirrors failover): fallback URLs for this item.
    pub mirrors: Vec<String>,
    /// R3 transfer (R9 line: proxy per item): proxy URL override for this item only.
    pub proxy: String,
    /// R3 transfer (R8 line: duplicate policies): per-add override of the settings
    /// policy; None = use settings.duplicate_policy.
    pub dup_policy: Option<crate::models::DuplicatePolicy>,
    /// R3 transfer (R7 line: sidecar checksum): true when the CALLER owns the checksum
    /// sidecar lookup — it runs the search itself, with no engine lock held, and writes
    /// the hash onto the item (the window's add does exactly that). `add()` then skips its
    /// own search instead of repeating four GETs while the caller holds the lock.
    pub sidecar_searched: bool,
}

impl Default for NewDownload {
    fn default() -> Self {
        Self {
            url: String::new(),
            file_name: String::new(),
            folder: String::new(),
            category: String::new(),
            description: String::new(),
            user: String::new(),
            password_storage: String::new(),
            referer: String::new(),
            cookies: String::new(),
            expected_hash: String::new(),
            queue: "Main".into(),
            limit_bps: 0,
            auto_start: true,
            segments_planned: 0, // 0 = engine decides from settings
            is_torrent: false,
            infohash: String::new(),
            persist: true,
            tags: Vec::new(),
            mirrors: Vec::new(),
            proxy: String::new(),
            dup_policy: None,
            sidecar_searched: false,
        }
    }
}

/// R3 transfer (R7 line: advanced search): the list-query filters (all optional,
/// ANDed). The RPC layer deserializes this shape directly.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub min_size: Option<i64>,
    #[serde(default)]
    pub max_size: Option<i64>,
}

// reason: documented tolerated list (R7-ORDER-ADDENDUM §أ-2 leg 4) — used by platform-gated probes
#[allow(dead_code)]
fn item_state_probing(engine: &mut DownloadEngine, id: Uuid) {
    if let Some(item) = engine.store.find_mut(id) {
        item.state = DownloadState::Probing;
    }
    let _ = engine.persist_store();
}

fn report_bytes(live: &LiveCounters, id: &str, n: u64) {
    // MIN-3: poison recovery (the house pattern) — a panic in any OTHER holder of
    // this map must not cascade into every worker as a fresh panic.
    *live
        .received
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .entry(id.to_string())
        .or_insert(0) += n as i64;
}

fn report_done(live: &LiveCounters, id: &str, index: usize) {
    live.finished_segments
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .entry(id.to_string())
        .or_default()
        .insert(index);
}

/// R2-03 helper for move_rename: `fs::rename` first (same volume); a cross-device move
/// falls back to copy+delete. The error names both paths — never a silent loss.
fn move_file(from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    std::fs::copy(from, to)
        .map_err(|e| format!("move {} -> {} failed: {e}", from.display(), to.display()))?;
    std::fs::remove_file(from)
        .map_err(|e| format!("move cleanup of {} failed: {e}", from.display()))
}

/// R4 (AR-26): the per-host CONNECTION cap for an item URL, read from
/// settings.host_limits through the tested `host_of`/`limit_for` pair
/// (case-insensitive, trailing-dot normalized; duplicates collapsed to the lowest
/// cap). 0 = no row for this host = no host cap.
fn host_connection_cap(settings: &AppSettings, url: &str) -> i64 {
    host_limits::host_of(url)
        .and_then(|h| host_limits::HostLimits::from_settings(settings).limit_for(&h))
        .map(|(mc, _)| mc as i64)
        .unwrap_or(0)
}

/// R4 (AR-13): the effective NUMERIC speed cap for one item at one instant, in kbps
/// for the segment pump. Every ACTIVE cap participates and the MINIMUM wins:
/// (a) the per-item limit (`item_limit_bps` bytes/sec, ceil-converted to kbps with
/// checked math — see `item_limit_kbps`), (b) the scheduler window limit when
/// `settings.scheduler_enabled` and `settings.scheduler.speed_limit_now(now_utc,
/// tz_offset_minutes)` reports one, and (c) the global limit when
/// `speed_limit_enabled` and `speed_limit_kbps > 0`. No cap present → 0.
/// R4-TR7F truth about the 0 return: 0 means "no cap handed to the pump" — the
/// pump gates on `speed_limit_kbps > 0` (segment_pump.rs:133), so 0 is UNLIMITED,
/// never a stop. A 0 kbps ACTIVE scheduler window is therefore NOT delivered as a
/// numeric "stop" here: this function still answers 0 for it (the window
/// participates in the min as before), but that 0 is the same value as "no cap".
/// The REAL pause is enforced separately by `scheduler_pause_active`, consulted at
/// the start seam: while it holds, NO worker is spawned at all — and the window
/// wins over every other cap (window 0 + item limit 1000 kbps is still a full
/// pause, not a 1000 kbps run).
/// Note: windows are evaluated in the machine's local time — the caller derives
/// `tz_offset_minutes` from `chrono::Local` (stated, not pretended).
/// R5-TR-C-F (D16 honesty note): the offset is re-derived every tick, so a UTC
/// instant sitting in a DST transition can enter/leave an active window up to an
/// hour earlier/later than the user's wall-clock intent — an accepted, declared
/// edge of the fixed-offset window model, not a precision promise.
pub fn effective_speed_kbps(
    item_limit_bps: i64,
    settings: &AppSettings,
    now_utc: DateTime<Utc>,
    tz_offset_minutes: i32,
) -> i32 {
    let mut caps: Vec<i32> = Vec::new();
    if item_limit_bps > 0 {
        // R4-TR7F (BROKEN-2 fix): checked ceil → kbps. The old
        // `((item_limit_bps + 1023) / 1024) as i32` PANICKED on i64::MAX in debug
        // ("attempt to add with overflow", TR7-C probe D2) and silently truncated
        // 4 TB/s to 1 kbps in release (`as i32` wraps negative, `.max(1)` floors it
        // — TR7-C probe D1). Now: no panic, no wrap; anything above i32::MAX kbps
        // saturates honestly to i32::MAX, and the start seam records the
        // saturation in live.handed_speed_limit_clamped — never silent.
        caps.push(item_limit_kbps(item_limit_bps).0);
    }
    if settings.scheduler_enabled {
        if let Some(window_kbps) = settings
            .scheduler
            .speed_limit_now(now_utc, tz_offset_minutes)
        {
            caps.push(window_kbps);
        }
    }
    if settings.speed_limit_enabled && settings.speed_limit_kbps > 0 {
        caps.push(settings.speed_limit_kbps);
    }
    caps.into_iter().min().unwrap_or(0)
}

/// R4-TR7F (BROKEN-2 fix): ceil(bytes/sec → kbps) with checked math —
/// `(bps + 1023) / 1024` can no longer overflow, wrap or truncate. Returns
/// `(kbps, saturated)`: `saturated` is true when the requested bytes/sec cannot be
/// expressed exactly as an i32 kbps cap — including the checked_add overflow case,
/// which for positive bps only happens far above i32::MAX kbps — and the cap then
/// saturates at i32::MAX. Callers record the saturation (the start seam writes
/// live.handed_speed_limit_clamped); nothing is ever truncated silently.
/// Only meaningful for `item_limit_bps > 0` (both callers gate on that).
fn item_limit_kbps(item_limit_bps: i64) -> (i32, bool) {
    let exact = item_limit_bps.checked_add(1023).map(|v| v / 1024); // v > 0: division cannot fail
    match exact {
        Some(v) if v <= i32::MAX as i64 => ((v.max(1)) as i32, false),
        // above i32::MAX kbps, or bps so large the addition itself overflows:
        // saturate honestly instead of panicking (debug) or wrapping (release)
        _ => (i32::MAX, true),
    }
}

/// R4-TR7F (BROKEN-1 fix): pure decision — is the scheduler RIGHT NOW imposing a
/// 0 kbps window, i.e. a REAL pause for new work? True iff `scheduler_enabled`
/// AND an active window exists at this instant AND its limit is exactly 0.
/// The pause must never travel as a speed value: the pump would read a handed 0
/// as UNLIMITED (segment_pump.rs:133 gates on `> 0`), so the start seam consults
/// this helper and spawns NO worker while it holds. The 0 window wins over every
/// other cap: even an item limited to 1000 kbps stays fully paused. This is a
/// point-in-time answer — re-evaluated at every start/resume; already-running
/// workers are not stopped by it (they read their caps at spawn time — stated,
/// not pretended).
pub fn scheduler_pause_active(
    settings: &AppSettings,
    now_utc: DateTime<Utc>,
    tz_offset_minutes: i32,
) -> bool {
    settings.scheduler_enabled
        && settings
            .scheduler
            .speed_limit_now(now_utc, tz_offset_minutes)
            == Some(0)
}

/// Shared live counters written by segment workers and read by tick/UI.
#[derive(Default)]
pub struct LiveCounters {
    pub in_flight: AtomicU64,
    /// The sources that actually served bytes for an item, keyed by item id — written by
    /// the worker on a successful pump, never derived from what was merely planned.
    pub served_sources: Arc<Mutex<HashMap<String, std::collections::BTreeSet<String>>>>,
    pub speed_bps: AtomicU64,
    /// Per-item received bytes keyed by item id string — the honest progress source.
    pub received: Arc<Mutex<HashMap<String, i64>>>,
    /// Finished segment indexes per item — completion comes from workers, not from a
    /// counter cap (the open-ended lesson from the live run).
    pub finished_segments: Arc<Mutex<HashMap<String, std::collections::HashSet<usize>>>>,
    /// Worker-reported failures per item (e.g. FTP jobs with no segment machinery).
    pub failed_items: Arc<Mutex<HashMap<String, String>>>,
    /// R4 (AR-13): the speed cap handed to each item's workers at spawn time, keyed by
    /// item id — an honest snapshot of the value the start seam passed as
    /// `speed_limit_kbps` into pump_segment (never recomputed, never guessed).
    /// Absent while a scheduler pause holds (nothing is handed to any pump then).
    pub handed_speed_limit_kbps: Mutex<HashMap<String, i32>>,
    /// R4-TR7F (BROKEN-2 fix): honest clamp note per item — true when the item's
    /// limit was ABOVE what an i32 kbps cap can express and was saturated to
    /// i32::MAX at the last real spawn (the old `as i32` turned 4 TB/s into
    /// 1 kbps with no trace). Removed while a scheduler pause holds.
    pub handed_speed_limit_clamped: Mutex<HashMap<String, bool>>,
    /// R4-TR7F (BROKEN-1 fix): per-item scheduler pause observable — true when the
    /// last start() attempt for this item refused to spawn workers because a 0 kbps
    /// scheduler window is active (a REAL pause for new work, not a speed value);
    /// false once a start attempt proceeds normally. The item keeps its planned
    /// checkpoint shape the whole time; the pause lifts on the next start/resume.
    /// R4-TR12 state truth: during the pause the item itself stays
    /// `state = Downloading` (the seam sets Downloading at :816 before consulting the
    /// window and nothing rewrites it) with NO bytes flowing — this map is the
    /// only observable that tells the two apart. Already-running workers are not
    /// stopped. R5-TR-C (AR-13) UPDATE of the old "no auto-resume loop" truth: the
    /// loop EXISTS now — tick() auto-resumes exactly these map-true plus
    /// state-Downloading plus paused_by="schedule" items on the first tick after the
    /// 0-window ends; a user-paused item (paused_by="user") is never auto-resumed.
    pub scheduler_paused_items: Mutex<HashMap<String, bool>>,
    /// R5-TR-C (hash-failure paths): sha256 over the bytes ACTUALLY on disk at the
    /// moment a failure left bytes behind (worker failure / assemble failure /
    /// checksum failure), keyed by item id. No bytes → no entry — no invented digests.
    /// Surfaced in loss_report as `failureDigest`.
    pub failed_digests: Arc<Mutex<HashMap<String, String>>>,
    /// The total the SERVER itself last reported in `Content-Range: bytes a-b/TOTAL`,
    /// keyed by item id. The plan is built from the HEAD length, so this is the number the
    /// finalize sum check compares the delivered bytes against: a server that contradicts
    /// its own length is named instead of silently completing short.
    pub server_total: Arc<Mutex<HashMap<String, i64>>>,
    /// Per-item speed sample: (when, the item's byte counter at that moment, the rate
    /// computed then). A row's speed is measured from the item's OWN counter — never from
    /// the session total and never from whichever pump last finished a 500ms window.
    pub speed_sample: Mutex<HashMap<String, (std::time::Instant, i64, u64)>>,
    /// R7-2 (AR-22): the worker KIND per item id ("ftp" / "hls") so the tick's
    /// completion notice names the real surface instead of hardcoding one label.
    /// Absent → the notice says "worker" — never a false surface name.
    pub worker_kind: Mutex<HashMap<String, String>>,
}

pub struct DownloadEngine {
    pub data_dir: PathBuf,
    pub settings: AppSettings,
    pub store: Store,
    pub events: Arc<AppEvents>,
    live: Arc<LiveCounters>,
    cancel_flags: Arc<Mutex<HashMap<Uuid, Arc<AtomicBool>>>>,
    probe_cache: Arc<Mutex<HashMap<String, ProbeResult>>>,
    paused_ids: Arc<Mutex<Vec<Uuid>>>,
    /// R7 live-user fix (crash-resume): rate limiter for the tick zombie re-launch —
    /// one attempt per item per 10s, so a persistently refusing start() (learned
    /// penalty, scheduler window) never turns the orbital loop into a busy retry.
    zombie_relaunch: std::collections::HashMap<Uuid, std::time::Instant>,
    /// R7 live-user fix (progress checkpoint): last store persist while transfers run.
    /// The shipped tree persisted ONLY at state transitions, so a hard kill left every
    /// segment at received:0 — the resume carry (XR4) never had bytes to carry.
    last_progress_checkpoint: Option<std::time::Instant>,
    /// R5-TR-C (items 11+18): the LEARNING limiter — host→penalty fed by real pump
    /// failures (429/503/403). Session state: in-memory, never persisted, stated.
    pub learned: Arc<host_limits::LearningLimiter>,
    /// R5-TR-C (AR-26): the per-host pump gate — caps how many segment workers of one
    /// host are INSIDE pump_segment concurrently (settings.max_concurrent_per_host ∩
    /// host_limits.max_connections; 0 = unlimited). Cross-item enforcement the old
    /// planning-only cap never had.
    pub pump_gate: Arc<HostPumpGate>,
    /// R5-TR-C (item 6): the trash/undo journal backed by <data_dir>/trash.json.
    /// Loaded at boot, persisted on every mutation, purged on tick (24h / 50 entries).
    pub trash: Trash,
    /// R3 transfer (R8 line: /stats): when this engine instance booted — the stats
    /// session window starts here, never earlier.
    pub boot_at: chrono::DateTime<chrono::Utc>,
}

/// R5-TR-C (AR-26): the per-host concurrency gate for pump workers. A host with a
/// cap of N never has more than N workers inside pump_segment AT THE SAME INSTANT —
/// across items, which the planning-only cap (per-item plan shape) never guaranteed.
/// cap 0 = unlimited: acquire is skipped entirely. Waiting workers poll the Condvar
/// with their item's cancel flag so pause/remove always breaks the wait.
/// R5-TR-C-F (D2): every lock on the slots map recovers from poisoning
/// (`unwrap_or_else(|p| p.into_inner())` — the R4 house pattern): a panic in any
/// holder must not cascade into every other worker as a fresh panic, and the
/// HashMap<String, usize> itself stays a structurally valid counter map.
pub struct HostPumpGate {
    slots: Mutex<HashMap<String, usize>>,
    cv: Condvar,
}

impl HostPumpGate {
    pub fn new() -> Self {
        Self {
            slots: Mutex::new(HashMap::new()),
            cv: Condvar::new(),
        }
    }

    /// R5-TR-C-F (D2): the ONLY way the slots map is locked — poison recovery,
    /// same semantics as torrent_manager::lock_ok and the live-counter sites.
    fn lock_slots(&self) -> std::sync::MutexGuard<'_, HashMap<String, usize>> {
        self.slots.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Blocks until a slot for `host` is free (counting EVERY holder of the host
    /// key, whatever their own cap) or the cancel flag flips — `true` = acquired
    /// (the caller MUST release), `false` = cancelled while waiting (nothing held).
    fn acquire(&self, host: &str, cap: usize, cancel: &AtomicBool) -> bool {
        let mut slots = self.lock_slots();
        loop {
            let held = slots.entry(host.to_string()).or_insert(0);
            if *held < cap {
                *held += 1;
                return true;
            }
            if cancel.load(Ordering::SeqCst) {
                return false;
            }
            let (guard, _t) = self
                .cv
                .wait_timeout(slots, Duration::from_millis(100))
                .unwrap_or_else(|p| p.into_inner());
            slots = guard;
        }
    }

    /// Releases one slot (only ever called after a successful acquire).
    fn release(&self, host: &str) {
        let mut slots = self.lock_slots();
        if let Some(held) = slots.get_mut(host) {
            *held = held.saturating_sub(1);
        }
        self.cv.notify_all();
    }

    /// Workers currently INSIDE the gate for a host (test/state observable).
    pub fn in_flight(&self, host: &str) -> usize {
        self.lock_slots().get(host).copied().unwrap_or(0)
    }
}

/// R5-TR-C-F (D2): the RAII holder for one pump-gate slot. The manual
/// acquire→release pair let a panic BETWEEN the two (the worker body calls the
/// pump, which locks shared counters) strand the host's slot forever — every
/// later worker waits on a slot nobody will ever free: a livelock that mutes the
/// host until restart (challenger probe p2). The guard releases in `Drop`, which
/// runs on EVERY exit path — success, failure, cancel AND panic unwind — so a
/// slot is impossible to strand. Unlimited hosts (cap 0 / no host) hold no slot
/// and no guard; a cancelled wait returns `None` (nothing held, nothing pumped).
struct PumpGateSlot {
    gate: Arc<HostPumpGate>,
    host: String,
}

impl PumpGateSlot {
    /// Acquires one slot for `host` (cap > 0, host non-empty — the callers check);
    /// `Some` = slot held until the guard drops, `None` = cancelled while waiting.
    fn acquire(
        gate: Arc<HostPumpGate>,
        host: &str,
        cap: usize,
        cancel: &AtomicBool,
    ) -> Option<Self> {
        if gate.acquire(host, cap, cancel) {
            Some(Self {
                gate,
                host: host.to_string(),
            })
        } else {
            None
        }
    }
}

impl Drop for PumpGateSlot {
    fn drop(&mut self) {
        self.gate.release(&self.host);
    }
}

impl Default for HostPumpGate {
    fn default() -> Self {
        Self::new()
    }
}

/// R5-TR-C (hash-failure paths): sha256 streamed sequentially over the item's EXISTING
/// part files in order — the digest of the bytes actually on disk at the call instant.
/// No bytes on disk → None: a digest is never invented for an empty failure.
fn parts_digest(paths: &[PathBuf]) -> Option<String> {
    use sha2::Digest as _;
    let mut hasher = sha2::Sha256::new();
    let mut any = false;
    for p in paths {
        if !p.exists() {
            continue;
        }
        let Ok(mut f) = std::fs::File::open(p) else {
            continue;
        };
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            match std::io::Read::read(&mut f, &mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    any = true;
                    hasher.update(&buf[..n]);
                }
                Err(_) => break,
            }
        }
    }
    if any {
        Some(hex::encode(hasher.finalize()))
    } else {
        None
    }
}

/// How long the WHOLE checksum-sidecar search may take, for all of its candidate URLs
/// together. A sidecar is a bonus, never a precondition for starting a download, so the
/// search gets one short budget instead of one per candidate: four 5 s timeouts in a row
/// (what a host that hangs on unknown paths produced, live) is a stall, not a feature.
///
/// Measured (hanging host that accepts and never answers): 1,562 ms against the old 1,500
/// budget, 235 ms against a host that refuses at once. 400 ms is the same shape of answer —
/// a small file on the same host answers in one round trip or it is not there — and it is
/// now paid CONCURRENTLY with the probe, so the item waits for the slower of the two.
pub const SIDECAR_BUDGET_MS: u64 = 400;

/// The budget is a product decision, not a knob: raising it is a compile error, so it
/// cannot be undone quietly inside an unrelated change.
const _: () = assert!(
    SIDECAR_BUDGET_MS <= 400,
    "the sidecar budget is a product decision: raising it needs its own decision"
);

/// Looks for a checksum sidecar next to the link — `url.sha256` / `url.sha512` /
/// `url.sha1`, or a SHA256SUMS in the same directory naming this file. Returns
/// (algo, hex) or None; every miss is silent (a miss is normal, not an error).
///
/// Takes no engine state on purpose: the caller runs it OUTSIDE the engine lock (see
/// [`StartPhase`]), so a slow or hanging host cannot freeze the window while it looks.
pub fn sidecar_checksum(
    url: &str,
    user_agent: &str,
    total_budget_ms: u64,
) -> Option<(String, String)> {
    let parsed = url::Url::parse(url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let file_name = parsed
        .path_segments()
        .and_then(|mut s| s.next_back().map(|x| x.to_string()))
        .unwrap_or_default();
    let deadline = std::time::Instant::now() + Duration::from_millis(total_budget_ms);
    let mut candidates: Vec<String> = Vec::new();
    for ext in ["sha256", "sha512", "sha1"] {
        candidates.push(format!("{url}.{ext}"));
    }
    if let Some(dir_end) = parsed.path().rfind('/') {
        let dir = &parsed.path()[..dir_end + 1];
        if let Ok(mut u) = url::Url::parse(url) {
            u.set_path(&format!("{dir}SHA256SUMS"));
            candidates.push(u.to_string());
        }
    }
    for cand in candidates {
        // ONE budget for the whole search: every candidate gets what is left of it, and
        // once it is spent the rest of the search does not run at all.
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            break;
        }
        let Ok(client) = reqwest::blocking::Client::builder()
            .timeout(left)
            .user_agent(user_agent)
            .build()
        else {
            break;
        };
        let Ok(resp) = client.get(&cand).send() else {
            continue;
        };
        if resp.status().as_u16() != 200 {
            continue;
        }
        let Ok(text) = resp.text() else { continue };
        let want_len = match cand.rsplit('.').next().unwrap_or("") {
            "sha256" => 64,
            "sha512" => 128,
            "sha1" => 40,
            _ => 0, // SHA256SUMS: length decides per line
        };
        for line in text.lines() {
            let line = line.trim();
            let (hash, name) = match line.split_once(char::is_whitespace) {
                Some((h, rest)) => (h, rest.trim_start_matches(['*', ' ']).trim()),
                None => (line, ""),
            };
            let h = hash.trim().to_ascii_lowercase();
            let ok_len = if want_len == 0 {
                matches!(h.len(), 32 | 40 | 64 | 128)
            } else {
                h.len() == want_len
            };
            if !ok_len || !h.chars().all(|c| c.is_ascii_hexdigit()) {
                continue;
            }
            // a bare hash sidecar (url.sha256) names its own file; a SUMS line
            // must name the same file we are downloading
            if name.is_empty() || name.eq_ignore_ascii_case(&file_name) {
                let algo = match h.len() {
                    32 => "md5",
                    40 => "sha1",
                    64 => "sha256",
                    _ => "sha512",
                };
                return Some((algo.to_string(), h));
            }
        }
    }
    None
}

/// What the network half of a start needs, read from the store under the engine lock and
/// then used with the lock RELEASED. See [`DownloadEngine::begin_start`].
pub struct StartProbeContext {
    pub url: String,
    pub candidate_urls: Vec<String>,
    pub referer: Option<String>,
    pub user_agent: String,
    pub proxy_override: Option<String>,
    pub item_user: String,
    pub item_pass: String,
    /// Look for a checksum sidecar next to the link, concurrently with the probe. False
    /// when the caller supplied a hash of its own: a caller hash always wins.
    pub search_sidecar: bool,
}

/// What [`probe_start`] brings back: the probe the planning half needs and the auth header
/// the workers need.
pub struct StartProbeOutcome {
    pub probe: ProbeResult,
    pub auth_header: Option<String>,
    /// `(algo, hex)` found next to the link, when the search ran and found one.
    pub sidecar_hash: Option<(String, String)>,
    /// Whether the search ran at all this time (it did not when the caller supplied a hash
    /// or an earlier start already searched).
    pub sidecar_ran: bool,
}

/// What [`DownloadEngine::begin_start`] decided: either the item is already under way (ftp,
/// hls, a learned-penalty refusal), or it needs a probe before it can be planned.
pub enum StartPhase {
    Done,
    Probe(StartProbeContext),
}

/// The NETWORK half of a start, and it takes no engine at all: the probe (primary then
/// mirrors), the 401 challenge answer, and the checksum-sidecar search. The caller runs it
/// with the engine lock released, which is the whole point of the split — see
/// [`DownloadEngine::begin_start`].
pub fn probe_start(
    ctx: &StartProbeContext,
    probe_budget_ms: u64,
) -> Result<StartProbeOutcome, String> {
    let referer = ctx.referer.as_deref();
    // The sidecar search runs CONCURRENTLY with the probe, not before it. It is a bonus
    // lookup against the same host, and a host that hangs on unknown paths used to cost the
    // whole budget ON TOP of the probe (measured 1,562 ms of pure wait at add() time, with
    // the engine lock held). Now the item waits for the slower of the two, not the sum.
    let sidecar = if ctx.search_sidecar {
        let url = ctx.url.clone();
        let ua = ctx.user_agent.clone();
        Some(std::thread::spawn(move || {
            sidecar_checksum(&url, &ua, SIDECAR_BUDGET_MS)
        }))
    } else {
        None
    };
    let mut probe_opt: Option<ProbeResult> = None;
    let mut probe_last_err = String::new();
    for cu in &ctx.candidate_urls {
        match engine_probe::probe_url_auth(
            cu,
            Some(&ctx.user_agent),
            referer,
            probe_budget_ms,
            None,
            ctx.proxy_override.as_deref(),
        ) {
            Ok(p) => {
                probe_opt = Some(p);
                break;
            }
            Err(e) => {
                probe_last_err = format!("{cu} -> {e}");
            }
        }
    }
    let probe = match probe_opt {
        Some(p) => p,
        None => {
            return Err(format!(
                "all {} url(s) failed at probe: {probe_last_err}",
                ctx.candidate_urls.len()
            ))
        }
    };
    // R3 transfer (R7 line: Digest auth; R9 line: auth blocking): answer a real
    // Digest/Basic challenge with the item's credentials; without credentials the
    // item fails honestly instead of retrying blind.
    let mut auth_header: Option<String> = None;
    let probe = if probe.status == 401 {
        if ctx.item_user.trim().is_empty() {
            return Err(
                "authentication required (HTTP 401) and the item has no credentials".into(),
            );
        }
        let challenge = probe
            .www_authenticate
            .as_deref()
            .and_then(crate::digest::challenge_from_header);
        let answered = match challenge {
            Some(c) => c.respond("GET", &ctx.url, &ctx.item_user, &ctx.item_pass),
            None => None,
        };
        let auth_value = match answered {
            Some(a) => Some(a),
            None => {
                // Basic fallback (RFC 7617) when the challenge is not Digest
                let scheme = probe
                    .www_authenticate
                    .as_deref()
                    .unwrap_or("")
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if scheme == "basic" {
                    Some(format!(
                        "Basic {}",
                        crate::integrity::b64_encode(
                            format!("{}:{}", ctx.item_user, ctx.item_pass).as_bytes()
                        )
                    ))
                } else {
                    None
                }
            }
        };
        let Some(auth_value) = auth_value else {
            return Err(format!(
                "unsupported auth challenge: {}",
                probe.www_authenticate.unwrap_or_default()
            ));
        };
        // R4-TR8 (AR-25): the credentials may come from the item or from the
        // resolver (url-userinfo/site-logins/netrc) — the message stays honest.
        app_log::info(
            "401 challenge answered with resolved credentials (item creds win when present)",
        );
        auth_header = Some(auth_value.clone());
        match engine_probe::probe_url_auth(
            &ctx.url,
            Some(&ctx.user_agent),
            referer,
            probe_budget_ms,
            auth_header.as_deref(),
            ctx.proxy_override.as_deref(),
        ) {
            Ok(p) if p.status == 200 || p.status == 206 => p,
            Ok(p) => {
                return Err(format!(
                    "authentication failed: server answered HTTP {} with credentials",
                    p.status
                ))
            }
            Err(e) => return Err(format!("probe failed with credentials: {e}")),
        }
    } else {
        probe
    };
    let sidecar_ran = sidecar.is_some();
    let sidecar_hash = match sidecar {
        Some(h) => h.join().ok().flatten(),
        None => None,
    };
    Ok(StartProbeOutcome {
        probe,
        auth_header,
        sidecar_hash,
        sidecar_ran,
    })
}

impl DownloadEngine {
    pub fn new(data_dir: std::path::PathBuf, events: Arc<AppEvents>) -> Result<Self, String> {
        std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
        crate::app_log::init(&data_dir);
        let mut settings = AppSettings::load(&data_dir, false);
        // R7 live-user lesson (measured live): when $HOME/Downloads EXISTS, the
        // non-isolated default downloads root is the REAL user folder. Under
        // `cargo test` that made every fresh engine download fixtures into the
        // user's own Downloads (a run's ~/Downloads creation silently flipped the
        // default mid-round and cross-run part files accumulated there). Test
        // builds isolate to <data_dir>/Downloads; production keeps the C#-parity
        // user-Downloads default untouched.
        settings.ensure_defaults(&data_dir, cfg!(test));
        let _ = settings.save(&data_dir);
        let store = Store::new(&data_dir);
        let (trash, trash_load_note) = Trash::load(&data_dir);
        if let Some(note) = trash_load_note {
            app_log::warn(&note);
        }
        Ok(Self {
            data_dir,
            settings,
            store,
            events,
            live: Arc::new(LiveCounters::default()),
            cancel_flags: Arc::new(Mutex::new(HashMap::new())),
            probe_cache: Arc::new(Mutex::new(HashMap::new())),
            paused_ids: Arc::new(Mutex::new(Vec::new())),
            zombie_relaunch: std::collections::HashMap::new(),
            last_progress_checkpoint: None,
            learned: Arc::new(host_limits::LearningLimiter::new()),
            pump_gate: Arc::new(HostPumpGate::new()),
            trash,
            boot_at: chrono::Utc::now(),
        })
    }

    pub fn add(&mut self, nd: NewDownload) -> Result<Uuid, String> {
        if nd.url.trim().is_empty() {
            return Err("url is empty".into());
        }
        let lower = nd.url.to_ascii_lowercase();
        // torrent mirrors (R2-01b) legitimately carry magnet: URIs — the real job lives in
        // the TorrentManager; this store entry only makes list/state show the torrent
        let torrent_mirror = nd.is_torrent && lower.starts_with("magnet:");
        if !torrent_mirror
            && !lower.starts_with("http://")
            && !lower.starts_with("https://")
            && !lower.starts_with("ftp://")
            && !lower.starts_with("ftps://")
        {
            return Err(format!("unsupported scheme for {}", nd.url));
        }
        let category = if nd.category.is_empty() {
            self.settings
                .category_for_url(Some(&nd.url))
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Unspecified".into())
        } else {
            nd.category.clone()
        };
        // R3 transfer (R7 line: multi-level categories / save_roots): an explicit
        // folder wins; otherwise the category's save root chain decides.
        let folder = if nd.folder.trim().is_empty() {
            let chain_root = self
                .settings
                .category_save_root(&category)
                .unwrap_or_default();
            if chain_root.as_os_str().is_empty() {
                std::path::PathBuf::from(&self.settings.downloads_dir)
            } else {
                std::path::Path::new(&self.settings.downloads_dir).join(chain_root)
            }
        } else {
            std::path::PathBuf::from(&nd.folder)
        };
        // R3 transfer (R8 line: duplicate policies): what happens when this URL is
        // already in the store. Ask refuses with an explicit prefix; Resume re-uses
        // the existing record; Numbered/Allow fall through to a fresh record.
        let policy = nd.dup_policy.unwrap_or(self.settings.duplicate_policy);
        if let Some(existing) = self
            .store
            .items()
            .iter()
            .find(|i| i.url == nd.url)
            .map(|i| i.id)
        {
            match policy {
                crate::models::DuplicatePolicy::Ask => {
                    return Err(format!(
                        "duplicate-ask: this URL is already in the list as {existing} — pass dupPolicy resume/numbered/allow to proceed"
                    ));
                }
                crate::models::DuplicatePolicy::Resume => {
                    app_log::info(&format!(
                        "duplicate resume: reusing item {existing} for {}",
                        nd.url
                    ));
                    // R8-G live finding (red-before-green): a bare `Ok(existing)` returned
                    // an item whose worker died with its process (crash/SIGKILL) — the
                    // state stayed Downloading with NO live worker and the headless CLI
                    // polled 0 B/s forever (observed live: `0 B/32.0 MB | 0 B/s`). An
                    // auto_start duplicate resume must re-arm the worker exactly like the
                    // RPC `resume` (= start()): re-probe, re-plan, resume from the part
                    // files. A Completed item is left alone — there is nothing to resume.
                    if nd.auto_start {
                        let existing_row = self.store.find(existing);
                        let finished = existing_row
                            .map(|i| i.state == DownloadState::Completed)
                            .unwrap_or(true);
                        // MIN-6: a torrent mirror is driven by the TorrentManager —
                        // start() refuses it, and that refusal must not fail the
                        // whole duplicate-resume add; the id is still handed back
                        // (auto-arming an HTTP item stays exactly as it was).
                        let is_torrent = existing_row.map(|i| i.is_torrent).unwrap_or(false);
                        if !finished && !is_torrent {
                            self.start(existing)?;
                        }
                    }
                    return Ok(existing);
                }
                crate::models::DuplicatePolicy::Numbered
                | crate::models::DuplicatePolicy::Allow => {}
            }
        }
        // R5-TR-C (item 2 — canonicalize FAIL-CLOSED): the destination folder is
        // canonicalized before anything is created for this item. A RELATIVE folder
        // is resolved against the downloads root and must stay inside it — an escape
        // is refused with BOTH paths named (`path-escape:`). An ABSOLUTE folder typed
        // by the local user stays allowed (documented choice, order §1) and is stored
        // in its canonical (symlink-resolved) form. What the item stores from here on
        // is the canonical path, so every later write lands where the guard checked.
        let folder = if folder.is_absolute() {
            std::fs::create_dir_all(&folder)
                .map_err(|e| format!("cannot create folder {}: {e}", folder.display()))?;
            std::fs::canonicalize(&folder)
                .map_err(|e| format!("cannot canonicalize folder {}: {e}", folder.display()))?
        } else {
            let root = std::path::PathBuf::from(&self.settings.downloads_dir);
            download_names::ensure_folder_within_root(&root, &folder)?
        };
        let name = if nd.file_name.trim().is_empty() {
            // the real probe's Content-Disposition names the file like the C# engine does
            let disposition = if nd.url.to_ascii_lowercase().starts_with("http") {
                engine_probe::probe_url(&nd.url, Some(&self.settings.user_agent), None, 15000)
                    .ok()
                    .and_then(|p| p.content_disposition)
            } else {
                None
            };
            download_names::decide(&nd.url, disposition.as_deref())
        } else {
            download_names::sanitize(&nd.file_name).ok_or_else(|| "bad file name".to_string())?
        };
        // R3 transfer (R8 line: numbered duplicate policy): a fresh (n)-variant name
        // when the policy asks for it and the base name is already taken.
        let name = if policy == crate::models::DuplicatePolicy::Numbered {
            let folder_str = folder.to_string_lossy().into_owned();
            let taken_store: std::collections::HashSet<String> = self
                .store
                .items()
                .iter()
                .filter(|i| i.folder == folder_str)
                .map(|i| i.file_name.clone())
                .collect();
            let base_taken =
                taken_store.contains(&name) || std::path::Path::new(&folder).join(&name).exists();
            if base_taken {
                let probe_item = DownloadItem {
                    file_name: name.clone(),
                    folder: folder_str,
                    ..Default::default()
                };
                probe_item.numbered_name(&|c| {
                    taken_store.contains(c) || std::path::Path::new(&folder).join(c).exists()
                })
            } else {
                name // the base name is free: the first add keeps it unnumbered
            }
        } else {
            name
        };
        // E-5 (Agent C D-1, live-reproduced HIGH): cross-URL (folder, file_name)
        // uniqueness. Two DIFFERENT-url items deriving the same target name shared
        // the .a72s* part paths — the live run produced a false exit-3 failure with
        // 22 MB of stranded parts and a silent-corruption window. A new item whose
        // (folder, file_name) collides with an EXISTING item of a DIFFERENT URL
        // uniquifies its target file name ("name (1).ext", the browser convention)
        // so the part files can never collide. Identical-URL adds are untouched:
        // Ask/Resume never reach this point (the URL branch above returned),
        // Numbered already numbered its own name, and Allow keeps its explicit
        // same-target overwrite semantics.
        let name = {
            let folder_str = folder.to_string_lossy().into_owned();
            let collides = self
                .store
                .items()
                .iter()
                .any(|i| i.folder == folder_str && i.file_name == name && i.url != nd.url);
            if collides {
                let probe_item = DownloadItem {
                    file_name: name.clone(),
                    folder: folder_str.clone(),
                    ..Default::default()
                };
                let unique = probe_item.numbered_name(&|candidate: &str| {
                    self.store.items().iter().any(|i| {
                        i.folder == folder_str && i.file_name == candidate && i.url != nd.url
                    }) || std::path::Path::new(&folder).join(candidate).exists()
                });
                app_log::info(&format!(
                    "target-name collision with a different-url item: {name:?} is taken — this download targets {unique:?}"
                ));
                unique
            } else {
                name
            }
        };
        // (the folder was already created + canonicalized by the item-2 guard above)
        // R3 transfer (R7 line: sidecar checksum): when the caller gave no hash and did not
        // already own the search, look for a checksum sidecar next to the link. ONE short
        // total budget (SIDECAR_BUDGET_MS) for all four candidates together: the search used
        // to allow 5 s each, so a host that hung on unknown paths stalled the caller for 20 s
        // — with the engine lock held. Nothing is invented when no sidecar exists.
        // The sidecar search does NOT run here any more: `add` holds the engine lock and
        // the search is network I/O against a host that may hang on unknown paths. It moved
        // to `probe_start`, where it runs concurrently with the probe and with no lock held
        // (see SIDECAR_BUDGET_MS). What the caller supplied is what the item starts with;
        // anything found next to the link is adopted in `finish_start`.
        let expected_hash = nd.expected_hash.clone();

        let segments = if nd.segments_planned > 0 {
            nd.segments_planned
        } else {
            self.settings.max_segments
        };
        let item = DownloadItem {
            url: nd.url.clone(),
            file_name: name,
            folder: folder.to_string_lossy().into_owned(),
            category,
            description: nd.description.clone(),
            user: nd.user.clone(),
            password_storage: nd.password_storage.clone(),
            queue: nd.queue.clone(),
            auto_start: nd.auto_start,
            segments_planned: segments,
            referer: nd.referer.clone(),
            cookies: nd.cookies.clone(),
            expected_hash,
            sidecar_searched: nd.sidecar_searched,
            limit_bps: nd.limit_bps,
            is_torrent: nd.is_torrent,
            infohash: nd.infohash.clone(),
            tags: nd
                .tags
                .iter()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect(),
            mirrors: nd
                .mirrors
                .iter()
                .map(|m| m.trim().to_string())
                .filter(|m| !m.is_empty())
                .collect(),
            proxy: nd.proxy.trim().to_string(),
            ..Default::default()
        };
        let id = item.id;
        app_log::info(&format!(
            "add {} -> {}",
            item.url,
            item.full_path().display()
        ));
        self.store.add(item);
        self.persist_store()?;
        self.events.publish(AppEvent::ItemAdded {
            id: id.to_string(),
            name: nd.url.clone(),
        });
        if nd.auto_start {
            self.start(id)?;
        }
        Ok(id)
    }

    fn persist_store(&mut self) -> Result<(), String> {
        if let Err(e) = self.store.persist() {
            app_log::error(&format!("store persist failed: {e}"));
            return Err(e);
        }
        Ok(())
    }

    /// Probes a URL (real network HEAD with GET-range fallback) and caches the result.
    pub fn probe(&mut self, url: &str) -> Result<ProbeResult, String> {
        if let Some(cached) = self.probe_cache.lock().unwrap().get(url) {
            return Ok(cached.clone());
        }
        let res = engine_probe::probe_url(url, Some(&self.settings.user_agent), None, 15000)?;
        self.probe_cache
            .lock()
            .unwrap()
            .insert(url.to_string(), res.clone());
        Ok(res)
    }

    /// The mirrors proven to be the same file as the original link, measured once per start.
    ///
    /// The original is sampled the way the download itself reads it; a mirror is sampled
    /// through a transport that carries none of the item's own headers — no cookies, no
    /// referer, no credentials — because a mirror is not the site the download started
    /// from. Everything goes through the same proxy. A mirror is admitted only through
    /// `mirror_pool::admit`, so an unproven one is never mixed with another source. An
    /// empty answer is the honest one when nothing could be proven: the item then runs
    /// exactly as it did before, sequential failover included.
    fn verified_mirror_sources(&self, id: Uuid) -> Vec<String> {
        let Some(item) = self.store.find(id) else {
            return Vec::new();
        };
        let wanted: Vec<String> = item
            .mirrors
            .iter()
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty())
            .take(crate::mirror_pool::MAX_SOURCES)
            .collect();
        if wanted.is_empty() {
            return Vec::new();
        }
        let proxy_url = item.proxy.trim().to_string();
        let mut original_transport =
            crate::http_transport::HttpTransport::with_settings(&self.settings);
        if !item.referer.trim().is_empty() {
            original_transport.referer = Some(item.referer.clone());
        }
        if !item.cookies.trim().is_empty() {
            original_transport.cookies = Some(item.cookies.clone());
        }
        // the mirror transport carries none of that on purpose (see the doc comment)
        let mut mirror_transport =
            crate::http_transport::HttpTransport::with_settings(&self.settings);
        mirror_transport.referer = None;
        mirror_transport.cookies = None;
        if !proxy_url.is_empty() {
            match reqwest::Proxy::all(proxy_url.as_str()) {
                Ok(proxy) => {
                    original_transport.proxy = Some(proxy.clone());
                    mirror_transport.proxy = Some(proxy);
                }
                Err(e) => app_log::warn(&format!(
                    "the item's mirror proxy {proxy_url} is not usable and is ignored: {e}"
                )),
            }
        }
        let (Ok(original_client), Ok(mirror_client)) =
            (original_transport.build(), mirror_transport.build())
        else {
            return Vec::new();
        };
        let proxy_override = if proxy_url.is_empty() {
            None
        } else {
            Some(proxy_url.as_str())
        };
        let ua = self.settings.user_agent.clone();
        let Ok(original_probe) = engine_probe::probe_url_auth(
            &item.url,
            Some(&ua),
            Some(&item.referer),
            15000,
            None,
            proxy_override,
        ) else {
            return Vec::new();
        };
        let original = crate::mirror_pool::measure(&original_client, &item.url, &original_probe);
        let has_hash = !item.expected_hash.trim().is_empty();
        let mut verified = Vec::new();
        for mirror in wanted {
            let Ok(probe) =
                engine_probe::probe_url_auth(&mirror, Some(&ua), None, 15000, None, proxy_override)
            else {
                continue;
            };
            let identity = crate::mirror_pool::measure(&mirror_client, &mirror, &probe);
            if crate::mirror_pool::admit(Some(&original), &identity, has_hash)
                == crate::mirror_pool::Admission::Simultaneous
            {
                verified.push(mirror);
            }
        }
        verified
    }

    /// E-6f (MAJ-7): user-driven calls keep the full 15 s probe budget; the
    /// AUTOMATIC seams (tick zombie re-launch / scheduler auto-resume) use
    /// [`DownloadEngine::start_with_probe_budget`] with a short budget so one dead
    /// host cannot freeze the global engine lock — and with it the whole WebUI —
    /// for the full 15 s.
    /// Starts (or resumes) an item: probe -> plan -> spawn segment workers.
    /// Re-resolves a dead address from the page the download started from, once per item.
    ///
    /// This is a re-resolve, not a substitution: the page is asked for a link to the same
    /// file (`link_refresh::pick` accepts only the same address with a new key, or a link
    /// whose filename is the one this item already has), and that link is used only when it
    /// answers with the same size — when a size was ever learned. With no size known the
    /// filename is the only identity there is, and any expected hash still gates the file at
    /// assembly. `refresh_attempted` is set BEFORE the attempt, so a page that keeps failing
    /// cannot loop the item through the probe.
    fn refresh_dead_link(&mut self, id: Uuid, error: &str) -> Option<String> {
        if !crate::link_refresh::looks_dead(error) {
            return None;
        }
        let (page, current, file_name, known_size, attempted) = {
            let item = self.store.find(id)?;
            (
                item.referer.trim().to_string(),
                item.url.clone(),
                item.file_name.clone(),
                item.total_size,
                item.refresh_attempted,
            )
        };
        if attempted || page.is_empty() {
            return None;
        }
        {
            let item = self.store.find_mut(id)?;
            item.refresh_attempted = true;
        }
        self.persist_store().ok();
        let transport = crate::http_transport::HttpTransport::with_settings(&self.settings);
        let client = transport.build().ok()?;
        let html = client.get(page.as_str()).send().ok()?.text().ok()?;
        let links = crate::link_refresh::links_in(&html, &page);
        let candidate = crate::link_refresh::pick(&links, &current, &file_name)?;
        let probe = engine_probe::probe_url(
            &candidate,
            Some(&self.settings.user_agent),
            Some(&page),
            15000,
        )
        .ok()?;
        if known_size > 0 && probe.length != Some(known_size) {
            app_log::warn(&format!(
                "dead-link refresh refused {candidate}: the link answers {} bytes, the item knows {known_size}",
                probe
                    .length
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "no size".to_string())
            ));
            return None;
        }
        {
            let item = self.store.find_mut(id)?;
            item.url = candidate.clone();
            item.needs_refresh = false;
        }
        self.persist_store().ok();
        app_log::info(&format!(
            "dead-link refresh: {id} continues from {candidate}"
        ));
        Some(candidate)
    }

    pub fn start(&mut self, id: Uuid) -> Result<(), String> {
        self.start_with_probe_budget(id, 15000)
    }

    /// start() with an explicit probe timeout budget (E-6f, the MAJ-7 mitigation).
    ///
    /// This is the ONE-SHOT form: it holds the caller's engine lock across the probe, which
    /// is exactly what the split below exists to avoid. It stays for callers that already
    /// run off the UI thread and for the test suite, and it is literally begin_start ->
    /// probe_start -> finish_start, so both forms share one body and cannot drift apart.
    pub fn start_with_probe_budget(
        &mut self,
        id: Uuid,
        probe_budget_ms: u64,
    ) -> Result<(), String> {
        match self.begin_start(id, probe_budget_ms)? {
            StartPhase::Done => Ok(()),
            StartPhase::Probe(ctx) => match probe_start(&ctx, probe_budget_ms) {
                Ok(outcome) => self.finish_start(id, outcome),
                Err(msg) => {
                    // Dead-link refresh: the address expired, so ask the page the download
                    // started from for a link to the same file and continue from it. Once
                    // per item — refresh_attempted is set by the attempt itself.
                    if self.refresh_dead_link(id, &msg).is_some() {
                        return self.start(id);
                    }
                    if let Some(item) = self.store.find_mut(id) {
                        item.needs_refresh = crate::link_refresh::looks_dead(&msg);
                    }
                    self.fail_item(id, msg)
                }
            },
        }
    }

    /// The FIRST half of a start, and it does NO network I/O at all: every gate that can
    /// refuse or re-route the item, then the item is marked Probing and a
    /// [`StartProbeContext`] is handed back for the caller to probe with the lock released.
    ///
    /// Why the split exists (live finding): the probe used to run inside this function,
    /// under the caller's engine Mutex. The window's Start download reached it from the
    /// update thread, so a host that hung on the probe froze the whole window — no repaint,
    /// no click processed, the dialog's Cancel swallowed for as long as the network took
    /// (measured: 20 s of frozen frames against a host that black-holed four sidecar paths).
    /// The network now runs between [`probe_start`] and [`DownloadEngine::finish_start`].
    pub fn begin_start(&mut self, id: Uuid, probe_budget_ms: u64) -> Result<StartPhase, String> {
        let Some(item) = self.store.find_mut(id) else {
            return Err(format!("unknown item {id}"));
        };
        if item.is_torrent {
            return Err(
                "torrent jobs are driven by the torrent manager, not the HTTP engine".into(),
            );
        }
        let url = item.url.clone();
        // A start ends whatever pause came before it: whoever paused this item, it is being
        // started again now, and a running download must never keep reporting an author for its
        // pause. The scheduler gate below re-stamps `paused_by = "schedule"` when a 0-kbps
        // window really parks the item, and the learned-penalty gate clears it because a
        // refusal is not a pause. Without this, every dispatch that returns before the ordinary
        // proceeding seam (ftp/ftps, hls, and any future one) resumed the work while leaving
        // `paused_by = "user"` behind, so the screen said paused over a running transfer.
        item.paused_by.clear();
        // ftp/ftps links are served by the real FTP client (probe via SIZE, stream via RETR)
        // R4-TR12 carve-out (disclosure, not enforcement): this dispatch BYPASSES the
        // scheduler-pause gate and the speed-cap handoff below — start_ftp() never
        // consults scheduler_pause_active/effective_speed_kbps and never writes
        // scheduler_paused_items/handed_speed_limit_kbps, so ftp/ftps items run
        // ungated by the scheduler window. Stated truth about the current behavior.
        if url.to_ascii_lowercase().starts_with("ftp://")
            || url.to_ascii_lowercase().starts_with("ftps://")
        {
            self.start_ftp(id, probe_budget_ms)?;
            return Ok(StartPhase::Done);
        }
        // R5-TR-C-F (D10 — probe misattribution): the LEARNED penalty gate moved
        // BEFORE the probe. The landed position ran after probe_url_auth, so every
        // start attempt during a penalty sent a REAL HEAD to the penalized host —
        // "no new work until until" was only half true. host_of(url) is known
        // without any network: the refusal happens here, before any byte leaves.
        // The check matches the limiter entry by simple host equality (the same
        // host_of normalization both sides use). FTP items never reach this seam
        // (dispatched above); the probe-feed exemption is stated in host_limits.
        if let Some(h) = host_limits::host_of(&url) {
            if let Some(p) = self.learned.cap_for(&h, Utc::now()) {
                let msg = if p.status == 403 {
                    format!(
                        "learned-403: host {h} penalized until {} (learned HTTP {})",
                        p.until.to_rfc3339(),
                        p.status
                    )
                } else {
                    format!(
                        "host {h} penalized until {} (learned HTTP {})",
                        p.until.to_rfc3339(),
                        p.status
                    )
                };
                let key = id.to_string();
                self.live
                    .handed_speed_limit_kbps
                    .lock()
                    .unwrap()
                    .remove(&key);
                self.live
                    .handed_speed_limit_clamped
                    .lock()
                    .unwrap()
                    .remove(&key);
                self.live
                    .scheduler_paused_items
                    .lock()
                    .unwrap()
                    .remove(&key);
                {
                    let Some(item) = self.store.find_mut(id) else {
                        unreachable!()
                    };
                    item.error = msg.clone();
                    item.paused_by.clear(); // a learned penalty is not a scheduler pause
                }
                self.persist_store().ok();
                app_log::warn(&format!("start refused for {id}: {msg}"));
                self.events.publish(AppEvent::Message { text: msg });
                return Ok(StartPhase::Done);
            }
        }
        // R7-2 (AR-22): live HLS through add()/start() — an m3u8 URL dispatches to
        // the tested hls_job (parse → per-segment AES-128 → assemble) instead of
        // being saved as a plain .m3u8 text file (R8-G live finding: exactly that
        // happened — the headless CLI "completed" a 127-byte playlist file). The
        // named refusals (SAMPLE-AES, missing key URI, bad IV) surface as item
        // failures with their exact reasons, never silent garbage. The dispatch
        // sits AFTER the learned-penalty gate so a penalized host refuses before
        // any playlist byte leaves. Honest carve-out, stated: like the FTP path
        // above, start_hls spawns its worker without consulting the scheduler
        // 0-kbps window (the window's spawn-time gate lives in the segment pump;
        // the HLS worker has no pump). Documented truth, not a hidden bypass.
        if crate::hls_job::is_hls_url(&url) {
            self.start_hls(id)?;
            return Ok(StartPhase::Done);
        }
        // X-NEW-3 (the stale-counter fold): a fresh segmented attempt begins with a CLEAN
        // byte counter. `live.received` is THIS run's running total — the checkpoint carry
        // seeds it again in finish_start when a resume is honest — so a value left behind by
        // an earlier plan must never be read as this plan's progress. The landed code cleared
        // failed_items/finished_segments in finish_start but not received, and the segment
        // fold derives seg.received from that counter: a stale 12345 against an 8-byte plan
        // marked the segment done and assembled the item as Completed before its first byte
        // arrived (the fold runs before the worker's failure can land whenever the tick wins
        // the race — which is exactly what a loaded test binary produces).
        self.live
            .received
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&id.to_string());
        self.live
            .server_total
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&id.to_string());
        if let Some(item) = self.store.find_mut(id) {
            item.state = DownloadState::Probing;
        }
        let ctx = self.start_probe_context(id)?;
        self.persist_store()?;
        Ok(StartPhase::Probe(ctx))
    }

    /// Everything the network half of a start needs, read under the caller's lock and handed
    /// to [`probe_start`], which then runs with that lock released. No network here.
    pub fn start_probe_context(&self, id: Uuid) -> Result<StartProbeContext, String> {
        let Some(item) = self.store.find(id) else {
            return Err(format!("unknown item {id}"));
        };
        let url = item.url.clone();
        let referer = if item.referer.is_empty() {
            None
        } else {
            Some(item.referer.clone())
        };
        let ua = self.settings.user_agent.clone();
        // R3 transfer (R9 line: proxy per item): the item's proxy overrides the engine
        // default for the probe and the workers; empty = engine default.
        let proxy_override = {
            let p = item.proxy.trim().to_string();
            if p.is_empty() {
                None
            } else {
                Some(p)
            }
        };
        let item_user = item.user.clone();
        let item_pass = item.password_storage.clone();
        // R4-TR8 (AR-25): credential_resolver at the real call site. Precedence follows
        // the resolver's documented order (credential_resolver.rs docs): item
        // credentials (passed as the explicit args — they win even when the password is
        // empty, because resolve's explicit branch needs both args present) > URL
        // userinfo > settings SiteLogin > the netrc file in the data dir
        // (<data_dir>/netrc — the module's documented convention; no ~/.netrc read and
        // no env override exists, none invented). With no item creds and nothing found
        // the item keeps empty credentials, so the 401 handler below fails honestly
        // exactly as before — existing behavior unchanged. The URL is not rewritten:
        // reqwest itself already consumes URL userinfo on the wire (reqwest 0.12
        // extract_authority), the resolver makes it an explicit engine decision.
        let (item_user, item_pass) = {
            let has_item_creds = !item_user.trim().is_empty();
            match crate::credential_resolver::resolve(
                &url,
                &self.settings,
                &self.data_dir,
                if has_item_creds {
                    Some(item_user.as_str())
                } else {
                    None
                },
                if has_item_creds {
                    Some(item_pass.as_str())
                } else {
                    None
                },
            ) {
                Ok(Some(c)) => {
                    if !has_item_creds {
                        app_log::info("credential_resolver supplied credentials for the request (item has none; url-userinfo/site-logins/netrc consulted)");
                    }
                    (c.user, c.password)
                }
                Ok(None) => (item_user, item_pass),
                Err(err) => {
                    app_log::warn(&format!(
                        "credential_resolver failed; continuing with the item's own credentials: {err}"
                    ));
                    (item_user, item_pass)
                }
            }
        };
        // R3 transfer (R7 line: mirrors failover): the probe itself tries the primary
        // then the mirrors in order — a dead primary no longer kills an item that has
        // mirrors; the first URL that answers becomes the effective probe URL.
        let mut candidate_urls: Vec<String> = vec![url.clone()];
        for m in &item.mirrors {
            let m = m.trim().to_string();
            if !m.is_empty() {
                candidate_urls.push(m);
            }
        }
        let search_sidecar = !item.sidecar_searched
            && item.expected_hash.trim().is_empty()
            && (url.starts_with("http://") || url.starts_with("https://"));
        Ok(StartProbeContext {
            search_sidecar,
            url,
            candidate_urls,
            referer,
            user_agent: ua,
            proxy_override,
            item_user,
            item_pass,
        })
    }

    /// Fails an item by name and tells the screen. The probe's refusals all land here, so
    /// the one-shot and the split form report identically.
    pub fn fail_item(&mut self, id: Uuid, msg: String) -> Result<(), String> {
        let Some(item) = self.store.find_mut(id) else {
            return Err(format!("unknown item {id}"));
        };
        item.state = DownloadState::Failed;
        item.error = msg.clone();
        self.persist_store()?;
        self.events.publish(AppEvent::ItemFailed {
            id: id.to_string(),
            error: msg,
        });
        Ok(())
    }

    /// The SECOND half of a start: everything after the probe, and NO network I/O at all —
    /// the guards, the plan, the part files and the workers, all from a probe result that
    /// was obtained with the lock released.
    pub fn finish_start(&mut self, id: Uuid, outcome: StartProbeOutcome) -> Result<(), String> {
        let Some(item) = self.store.find(id) else {
            return Err(format!("unknown item {id}"));
        };
        let file_name = item.file_name.clone();
        let folder = item.folder.clone();
        let url = item.url.clone();
        let referer = item.referer.clone();
        let ua = self.settings.user_agent.clone();
        let proxy_override = {
            let p = item.proxy.trim().to_string();
            if p.is_empty() {
                None
            } else {
                Some(p)
            }
        };
        let StartProbeOutcome {
            probe,
            auth_header,
            sidecar_hash,
            sidecar_ran,
        } = outcome;
        // A 404/410 is a dead address, not a file. Ask the page the download started from
        // for a link to the same file and continue from it; when there is none, fail by
        // name instead of completing with whatever body the error page returned.
        if probe.status == 404 || probe.status == 410 {
            if self
                .refresh_dead_link(id, &format!("HTTP {} from {url}", probe.status))
                .is_some()
            {
                return self.start(id);
            }
            let Some(item) = self.store.find_mut(id) else {
                unreachable!()
            };
            item.state = DownloadState::Failed;
            item.needs_refresh = true;
            item.error = format!(
                "the address is gone (HTTP {}) and the page it started from offers no link to the same file",
                probe.status
            );
            let msg = item.error.clone();
            self.persist_store()?;
            self.events.publish(AppEvent::ItemFailed {
                id: id.to_string(),
                error: msg,
            });
            return Ok(());
        }
        // The search is a once-per-item cost, not a once-per-start cost: a resume must not
        // ask the same host the same four questions again.
        if sidecar_ran {
            if let Some(item) = self.store.find_mut(id) {
                item.sidecar_searched = true;
            }
            self.persist_store()?;
        }
        // The sidecar search ran concurrently with the probe. Its result is adopted only
        // when the caller supplied no hash of its own.
        if let Some((algo, hex)) = sidecar_hash {
            let needs = self
                .store
                .find(id)
                .map(|i| i.expected_hash.trim().is_empty())
                .unwrap_or(false);
            if needs {
                if let Some(item) = self.store.find_mut(id) {
                    item.expected_hash = hex.clone();
                    app_log::info(&format!("sidecar checksum adopted ({algo}) for {id}"));
                }
            }
        }
        // R3 transfer (R9 line: content-type guard): never save a web page as a
        // download — refuse with zero bytes written.
        if let Some(ct) = probe.content_type.as_deref() {
            let ct_l = ct.to_ascii_lowercase();
            if ct_l.starts_with("text/html") || ct_l.starts_with("application/xhtml") {
                let Some(item) = self.store.find_mut(id) else {
                    unreachable!()
                };
                item.state = DownloadState::Failed;
                item.error = format!("content-type guard: refusing to save a web page ({ct})");
                let msg = item.error.clone();
                self.persist_store()?;
                self.events.publish(AppEvent::ItemFailed {
                    id: id.to_string(),
                    error: msg,
                });
                return Ok(());
            }
        }
        // R3 transfer (R8 line: soft header checksum): adopt the server's advertised
        // checksum only when the caller gave none.
        if let Some((alg, hex)) = &probe.header_checksum {
            let needs = self
                .store
                .find(id)
                .map(|i| i.expected_hash.trim().is_empty())
                .unwrap_or(false);
            if needs {
                if let Some(item) = self.store.find_mut(id) {
                    item.expected_hash = hex.clone();
                    app_log::info(&format!("header checksum adopted ({alg}) for {id}"));
                }
            }
        }
        let open_ended = probe.length.is_none() || probe.length == Some(0);
        // R3 transfer (R9 line: disk guard): planned bytes plus the configured floor
        // must fit on the target volume; an unmeasurable volume never fabricates a
        // refusal and min_free_mb = 0 disables the guard.
        {
            let needed = probe.length.unwrap_or(0);
            if let Err(e) = crate::disk_guard::check_room(
                std::path::Path::new(&folder),
                needed,
                self.settings.min_free_mb,
            ) {
                let Some(item) = self.store.find_mut(id) else {
                    unreachable!()
                };
                item.state = DownloadState::Failed;
                item.error = e.clone();
                self.persist_store()?;
                self.events.publish(AppEvent::ItemFailed {
                    id: id.to_string(),
                    error: e,
                });
                return Ok(());
            }
        }
        let mut kept_plan = false;
        // read + decide (block 1: no part-path construction while item is borrowed)
        let decision = {
            let Some(item) = self.store.find_mut(id) else {
                unreachable!()
            };
            let persisted_total = item.total_size;
            item.total_size = probe.length.unwrap_or(-1);
            if probe.length == Some(0) {
                // R5-TR-C-F (D1): the zero-byte write is a FINAL write too — the
                // same engine-root confinement the tick assemble seam enforces.
                // An old/crafted store row with an evil folder must not place even
                // an empty file outside the downloads root.
                let zero_path = item.full_path();
                let root = std::path::PathBuf::from(&self.settings.downloads_dir);
                if let Err(e) = download_names::ensure_within_root(&root, &zero_path) {
                    item.state = DownloadState::Failed;
                    item.error = format!("assemble refused: {e}");
                    let msg = item.error.clone();
                    self.persist_store().ok();
                    self.events.publish(AppEvent::ItemFailed {
                        id: id.to_string(),
                        error: msg,
                    });
                    return Ok(());
                }
                // E-6d (MIN-4): the zero-byte completion is a FINAL write too — it
                // passes the same per-component symlink refusal every other final
                // write enforces. A planted link at the item's file name is never
                // written through, not even with zero bytes.
                if let Err(e) = download_names::refuse_symlink_components(&root, &zero_path) {
                    item.state = DownloadState::Failed;
                    item.error = format!("assemble refused: {e}");
                    let msg = item.error.clone();
                    self.persist_store().ok();
                    self.events.publish(AppEvent::ItemFailed {
                        id: id.to_string(),
                        error: msg,
                    });
                    return Ok(());
                }
                item.state = DownloadState::Completed;
                std::fs::write(&zero_path, b"").map_err(|e| e.to_string())?;
                self.events.publish(AppEvent::ItemFinished {
                    id: id.to_string(),
                    path: zero_path.to_string_lossy().into_owned(),
                });
                return Ok(());
            }
            // R4 (AR-26): the per-host connection cap from settings.host_limits clamps
            // the plan AT PLANNING (via TR9's segment_planner::planned_count_with_host_limit):
            // a host limited to N connections can never be planned more than N segments.
            // cap == 0 (no row) behaves exactly like the old clamp-1..64 rule.
            let seg_count = segment_planner::planned_count_with_host_limit(
                item.total_size,
                item.segments_planned,
                !(probe.accept_ranges && item.total_size > 0),
                host_connection_cap(&self.settings, &item.url),
            );
            (
                persisted_total,
                item.total_size,
                seg_count,
                item.segments_planned,
                item.seg.clone(),
            )
        };
        let (persisted_total, total, seg_count, _planned_count, existing_seg) = decision;
        // pure decision (block 2): part-path construction without any item borrow
        let parts_probe = self.part_paths(&folder, &file_name, existing_seg.len().max(1));
        let parts_present = existing_seg.iter().enumerate().all(|(i, s)| {
            s.received <= 0 || parts_probe.get(i).map(|p| p.exists()).unwrap_or(false)
        });
        let keep_plan = !existing_seg.is_empty()
            && persisted_total == total
            && total > 0
            && existing_seg.len() as i64 == seg_count
            && parts_present;
        // apply (block 3)
        {
            let Some(item) = self.store.find_mut(id) else {
                unreachable!()
            };
            // R3 transfer (R9 line: checkpoint): a persisted plan with carried bytes is
            // kept when the server reports the same size, the plan shape matches and
            // the part files still exist; otherwise it is re-planned from zero.
            if keep_plan {
                kept_plan = true;
                let carried: i64 = existing_seg.iter().map(|s| s.received).sum();
                item.seg = existing_seg;
                if carried > 0 {
                    // R4-TR13 (XR4): this checkpoint-carry site used a raw
                    // `.lock().unwrap()` — a panic in any OTHER thread while holding
                    // live.received poisoned the mutex and turned an unrelated crash
                    // into a fresh panic here (a resume that can never succeed).
                    // Poison-recovery, the same semantics as torrent_manager::lock_ok
                    // (torrent_manager.rs:198-203): take the guard from the poisoned
                    // lock — the HashMap<String, i64> itself stays a valid, consistent
                    // structure (only the invariant of the *panicking* critical
                    // section is in doubt, and it only ever inserted/removed plain
                    // entries) — so resume proceeds with the best available counter
                    // state instead of panicking. The choice is recovery-with-possibly-
                    // partial-data over a hard failure of the whole resume path.
                    self.live
                        .received
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .insert(id.to_string(), carried);
                    app_log::info(&format!(
                        "checkpoint resume: {carried} bytes carried for {id}"
                    ));
                }
            } else {
                let planned = if total <= 0 {
                    // open-ended body: one segment streamed to EOF, no invented size
                    vec![(0, 0)]
                } else {
                    segment_planner::ranges(total, seg_count)
                        .map_err(|e| format!("segment planning failed: {e}"))?
                };
                item.seg = planned
                    .into_iter()
                    .enumerate()
                    .map(|(i, (s, e))| SegmentState::new(i as i32, s, e))
                    .collect();
            }
            item.state = DownloadState::Downloading;
            item.error.clear();
        }
        self.persist_store()?;

        // preallocate the part files (skipped for open-ended bodies — size unknown —
        // and for a kept checkpoint plan whose parts already exist)
        let parts = self.part_paths(
            &folder,
            &file_name,
            self.store.find(id).map(|i| i.seg.len()).unwrap_or(1),
        );
        // R5-TR-C-F (D3): planted symlinks turn pump writes into escapes — a part
        // path (or any folder component inside the root) that is a symbolic link
        // must refuse the start BEFORE the sparse preallocation opens anything and
        // before any worker runs. Per-component refusal, named error, no network.
        {
            let root = std::path::PathBuf::from(&self.settings.downloads_dir);
            for p in &parts {
                if let Err(e) = download_names::refuse_symlink_components(&root, p) {
                    let Some(item) = self.store.find_mut(id) else {
                        unreachable!()
                    };
                    item.state = DownloadState::Failed;
                    item.error = e.clone();
                    let msg = item.error.clone();
                    self.persist_store().ok();
                    self.events.publish(AppEvent::ItemFailed {
                        id: id.to_string(),
                        error: msg,
                    });
                    return Ok(());
                }
            }
        }
        if !open_ended && !kept_plan {
            for (i, p) in parts.iter().enumerate() {
                let span = self
                    .store
                    .find(id)
                    .and_then(|it| it.seg.get(i))
                    .map(|s| s.span())
                    .unwrap_or(0);
                crate::sparse_file::ensure_size(p, span)?;
            }
        }

        // spawn workers
        let flags: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        self.cancel_flags.lock().unwrap().insert(id, flags.clone());
        self.paused_ids.lock().unwrap().retain(|x| *x != id);
        // E-1 (MAJ-3): a fresh segmented attempt starts from clean worker registries
        // — a stale failure entry from a previous run of this item must never replay
        // as a false Failed on the next tick (the same X-FTP MAJOR-1 rule the
        // worker-driven starts already follow).
        self.live
            .failed_items
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&id.to_string());
        self.live
            .finished_segments
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&id.to_string());

        let seg_plan: Vec<(usize, i64, i64, i64)> = self
            .store
            .find(id)
            .map(|it| {
                it.seg
                    .iter()
                    .map(|s| (s.index as usize, s.start, s.end, s.received))
                    .collect()
            })
            .unwrap_or_default();
        // R3 transfer (R7 line: mirrors failover): the worker tries the primary URL
        // first, then the item's mirrors in order; the first success wins.
        let mut worker_urls: Vec<String> = vec![url.clone()];
        if let Some(mirrors) = self.store.find(id).map(|i| i.mirrors.clone()) {
            for m in mirrors {
                let m = m.trim().to_string();
                if !m.is_empty() {
                    worker_urls.push(m);
                }
            }
        }
        let worker_proxy = proxy_override.clone();
        let worker_auth = auth_header.clone();
        let live = self.live.clone();
        let events = self.events.clone();
        // R4 (AR-26): the old `host` extraction fed only a dead no-op inside the worker
        // comment below; the real per-host cap lives at the planning seam. R4-TR7F:
        // the leftover dead binding (`let max_per_host = …` + `let _ = &max_per_host`)
        // is gone entirely — a variable kept alive only to be silenced is not a cap.
        // R4 (AR-13): ONE effective cap is decided here and handed to the pump below —
        // the minimum of the active caps: per-item limit, scheduler window (when
        // scheduler_enabled) and the global limit. The scheduler window is evaluated at
        // the machine's local time: tz_offset_minutes comes from chrono::Local, so the
        // "HH:MM"/days windows of scheduler.rs are interpreted in the machine's local
        // zone — stated here rather than pretended. Workers read the limit at spawn
        // time — a limit change reaches running jobs on their next start/resume; that
        // is stated here rather than pretended.
        let item_limit_bps = self.store.find(id).map(|i| i.limit_bps).unwrap_or(0);
        // R4-TR7F (BROKEN-2 fix): honest saturation note for the item-limit conversion.
        let item_limit_saturated = item_limit_kbps(item_limit_bps).1;
        let tz_offset_minutes = chrono::Local::now().offset().local_minus_utc() / 60;
        // R4-TR7F (BROKEN-1 fix): a 0 kbps ACTIVE scheduler window is a REAL pause for
        // new work — decided here at the seam, never shipped as a speed value (the
        // pump would read a handed 0 as UNLIMITED, segment_pump.rs:133). While it
        // holds: no worker is spawned below, the item keeps its planned shape
        // (checkpoint-safe), and the window still WINS over every other cap — window
        // 0 + item limit 1000 kbps is a full pause, not a 1000 kbps run. Point-in-time
        // truth: already-running workers are not stopped from here (they read their
        // caps at spawn time). R5-TR-C (AR-13) UPDATE of the old truth: the pause
        // lifts automatically too — tick() auto-resumes items parked by THIS branch
        // (paused_by="schedule") on the first tick after the 0-window ends; only
        // items the USER paused (paused_by="user") are never auto-resumed. FTP
        // carve-out: none of this applies to ftp/ftps items — they were dispatched to
        // start_ftp() before this seam (the ftp/ftps dispatch above) and never pass
        // through the scheduler-pause or speed-cap gate at all.
        let paused_by_scheduler =
            scheduler_pause_active(&self.settings, Utc::now(), tz_offset_minutes);
        let speed_limit = effective_speed_kbps(
            item_limit_bps,
            &self.settings,
            Utc::now(),
            tz_offset_minutes,
        );
        // R4 (AR-13 telemetry): snapshot of the value the spawn loop below hands to
        // pump_segment::speed_limit_kbps for this item — recorded once, read by tests/UI.
        // R4-TR7F: the clamp note rides along — true when the item limit was
        // saturated to i32::MAX kbps instead of silently truncating.
        self.live
            .handed_speed_limit_clamped
            .lock()
            .unwrap()
            .insert(id.to_string(), item_limit_saturated);
        if paused_by_scheduler {
            // REAL pause for new work: nothing is handed to any pump — a stale handed
            // value or clamp note from an earlier start must not survive to claim
            // otherwise. State and plan stay untouched (no flag is set; the next
            // start/resume re-evaluates the window).
            // R4-TR12 zombie-state truth: the item above was already set
            // state = Downloading (download_engine.rs:816, before this branch), so it
            // STAYS Downloading for the whole pause while no bytes flow and
            // already-running workers are not stopped. R5-TR-C (AR-13) UPDATE of the
            // old "only the next manual start/resume lifts it" truth: the item is now
            // parked with paused_by="schedule" and tick() AUTO-RESUMES it on the
            // first tick after the window ends. A user-paused item (paused_by="user",
            // set in pause()) is never auto-resumed.
            {
                let Some(item) = self.store.find_mut(id) else {
                    unreachable!()
                };
                item.paused_by = "schedule".into();
            }
            self.persist_store().ok();
            self.live
                .handed_speed_limit_kbps
                .lock()
                .unwrap()
                .remove(&id.to_string());
            self.live
                .handed_speed_limit_clamped
                .lock()
                .unwrap()
                .remove(&id.to_string());
            self.live
                .scheduler_paused_items
                .lock()
                .unwrap()
                .insert(id.to_string(), true);
            return Ok(());
        }
        // R5-TR-C (items 11+18): the LEARNED penalty gate has moved BEFORE the
        // probe (D10 — see the seam right after the ftp dispatch). What remains at
        // the old position is only the ordinary proceeding path below.
        {
            // proceeding: any previous pause authorship is over — the item runs again.
            let Some(item) = self.store.find_mut(id) else {
                unreachable!()
            };
            item.paused_by.clear();
        }
        self.persist_store().ok();
        self.live
            .scheduler_paused_items
            .lock()
            .unwrap()
            .insert(id.to_string(), false);
        self.live
            .handed_speed_limit_kbps
            .lock()
            .unwrap()
            .insert(id.to_string(), speed_limit);

        let open_ended = probe.length.is_none() || probe.length == Some(0);
        // R5-TR-C (AR-26): the per-host pump cap for THIS item's primary URL — the
        // min of the host_limits row (when present) and settings.max_concurrent_per_host
        // (when > 0); 0 = unlimited. One slot per WORKER is taken before the URL loop
        // and released at every worker exit (success, failure or cancel).
        let gate = self.pump_gate.clone();
        let gate_host = host_limits::host_of(&url).unwrap_or_default();
        let gate_cap = host_limits::pump_cap_for(&self.settings, &url);
        // R5-TR-C (items 11+18): the learning feed lives in the worker below — the
        // limiter is cloned in like `live` so failures teach without touching the engine.
        let learned = self.learned.clone();
        // R5-TR-C (hash-failure paths): the worker can name ALL part paths so a
        // failure digest covers the bytes actually on disk for the whole item.
        let all_parts = parts.clone();
        // Simultaneous sources: the mirrors proven to be the same file as the original, so
        // each segment can begin on a different one instead of every segment walking the
        // same ladder. Empty when nothing could be proven — the download is then unchanged.
        let verified_sources = self.verified_mirror_sources(id);
        // The item carries the difference instead of hiding it: mirrors that could not be
        // proven to be the same file mean one unverified source, never a mixed one.
        if let Some(item) = self.store.find_mut(id) {
            item.unverified_single = !item.mirrors.is_empty() && verified_sources.is_empty();
            item.sources_used.clear();
        }
        for (idx, start, end, already) in seg_plan {
            let flags = flags.clone();
            let live = live.clone();
            let events = events.clone();
            let part = parts.get(idx).cloned();
            // R8 (audit D-13): a crash between a disk write and the store
            // checkpoint can leave the store AHEAD of the part file — resuming
            // past the real bytes would assemble a run of zeros mid-file. The
            // offset is clamped to the actual file length (never the other way:
            // the store never grows past what was verified on disk).
            let already = match &part {
                Some(p) => match std::fs::metadata(p) {
                    Ok(m) => already.min(m.len() as i64),
                    Err(_) => 0,
                },
                None => 0,
            };
            let referer = referer.clone();
            let ua = ua.clone();
            // the source this segment starts on; the whole ladder stays behind it
            let preferred_source = if verified_sources.is_empty() {
                None
            } else {
                verified_sources.get(idx % verified_sources.len()).cloned()
            };
            let worker_urls = worker_urls.clone();
            // this segment starts on the source proven for it, so two segments can be served
            // by two mirrors at the same time; the rest of the ladder stays behind it as the
            // fallback, which is exactly the sequential failover the engine always had
            let mut worker_urls = worker_urls;
            if let Some(preferred) = preferred_source.as_deref() {
                if let Some(position) = worker_urls.iter().position(|u| u == preferred) {
                    let source = worker_urls.remove(position);
                    worker_urls.insert(0, source);
                }
            }
            let worker_proxy = worker_proxy.clone();
            let worker_auth = worker_auth.clone();
            let gate = gate.clone();
            let gate_host = gate_host.clone();
            let learned = learned.clone();
            let all_parts = all_parts.clone();
            let id_s = id.to_string();
            let id_s2 = id_s.clone();
            std::thread::spawn(move || {
                // R4 (AR-26 truth fix): the old comment here claimed a per-host cap
                // ("crude per-host concurrency … real cap applied via
                // settings.host_limits in pump") — that was FALSE: the pump has no
                // host_limits usage at all. The per-host CONNECTION cap was enforced
                // only at the PLANNING SEAM (segment_planner::planned_count_with_host_limit),
                // a per-item PLAN cap, not a per-host global one — two items on the
                // same limited host each got N connections (R4-TR7F honesty note,
                // still true for the PLAN shape).
                // R5-TR-C (AR-26) UPDATE of the old "NOT enforced anywhere" truth:
                // settings.max_concurrent_per_host (+ the host_limits row cap) IS now
                // enforced HERE, cross-item, by the pump gate below (acquire before
                // the URL loop, RAII release on every exit). R5-TR-C-F (D12) honest
                // wording of the old "even mid-flight" claim: the cap is measured at
                // SPAWN time; holders keep their slot until they exit, so a cap
                // REDUCTION mid-flight is honored as holders leave (no eviction —
                // the new N can be exceeded briefly by already-running workers, but
                // never by a NEW acquire). Still honestly NOT enforced: the
                // per-host SPEED cap (HostLimit.speed_limit_kbps) — these workers
                // are throttled only by `speed_limit` (per-item / scheduler / global).
                let pause_gate = Arc::new(AtomicBool::new(false));
                // R4-TR7F: this per-worker gate parks a RUNNING worker (the pump sleeps
                // in its paused loop). The scheduler's 0-window pause never reaches
                // here — it is enforced one seam above by refusing to spawn (see
                // scheduler_pause_active at the speed seam); nothing sets this gate
                // today — stated rather than pretended.
                // R5-TR-C (AR-26): take the host slot BEFORE any URL attempt.
                // R5-TR-C-F (D2): the slot lives in an RAII guard — Drop releases on
                // EVERY exit path including a panic unwind, so a worker dying inside
                // pump_segment can never strand the host's slot forever (the
                // challenger's p2 livelock). A cancelled wait returns None (nothing
                // held, nothing pumped); an unlimited host holds no guard at all.
                let (admitted, _gate_slot) = if gate_cap > 0 && !gate_host.is_empty() {
                    match PumpGateSlot::acquire(gate.clone(), &gate_host, gate_cap, &flags) {
                        Some(slot) => (true, Some(slot)),
                        None => (false, None), // cancelled while waiting — like a cancelled worker
                    }
                } else {
                    (true, None) // unlimited: no slot, no waiting, no guard
                };
                let mut last_err: Option<String> = None;
                let mut ok_bytes: Option<i64> = None;
                if admitted {
                    for u in &worker_urls {
                        if flags.load(Ordering::SeqCst) {
                            break; // cancelled: nothing more is fetched
                        }
                        let res =
                            crate::segment_pump::pump_segment(crate::segment_pump::SegmentTask {
                                id: id_s2.clone(),
                                index: idx,
                                url: u.clone(),
                                start,
                                end,
                                already_received: already,
                                part_path: part.clone().unwrap_or_default(),
                                referer: referer.clone(),
                                user_agent: ua.clone(),
                                cancel: flags.clone(),
                                paused: pause_gate.clone(),
                                live: live.clone(),
                                speed_limit_kbps: speed_limit,
                                open_ended,
                                auth_header: worker_auth.clone(),
                                proxy_url: worker_proxy.clone(),
                            });
                        match res {
                            Ok(bytes) => {
                                // measured, not assumed: this source served part of this
                                // item, and the record says so later
                                live.served_sources
                                    .lock()
                                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                                    .entry(id_s2.clone())
                                    .or_default()
                                    .insert(u.clone());
                                ok_bytes = Some(bytes);
                                break;
                            }
                            Err(e) => {
                                // R5-TR-C (items 11+18): the pump error feed — a real
                                // 429/503/403 in the pump's failure text teaches the
                                // limiter. Probe errors never reach this arm (they
                                // carry no uniform status).
                                // R5-TR-C-F (D10 — misattribution): the penalty goes
                                // to the RESPONDER we can name, matched by simple
                                // host equality — through a per-item proxy the
                                // responder is the PROXY (its 403 with bad proxy
                                // credentials must not penalize the origin host);
                                // without a proxy it is the failing URL's own host.
                                // R5-TR-C-F (D10 — Retry-After): if the feed text
                                // someday carries Retry-After, the server's own
                                // seconds (capped 3600) replace the doubling
                                // schedule — nothing is invented from a header
                                // nobody sent today (segment_pump.rs:92-95).
                                if let Some(status) = host_limits::status_from_pump_error(&e) {
                                    if let Some(h) = host_limits::learning_responder_host(
                                        worker_proxy.as_deref(),
                                        u,
                                    ) {
                                        learned.observe_hinted(
                                            &h,
                                            status,
                                            host_limits::retry_after_secs(&e),
                                            Utc::now(),
                                        );
                                    }
                                }
                                last_err = Some(format!("{u} -> {e}"));
                            }
                        }
                    }
                }
                // R5-TR-C-F (D2): NO manual release here — the guard's Drop does it
                // (success, failure, cancel, panic unwind). The guard binding stays
                // alive to the end of this closure on purpose.
                match ok_bytes {
                    Some(bytes_done) => {
                        live.in_flight
                            .fetch_sub(bytes_done as u64, Ordering::SeqCst);
                        events.publish(AppEvent::Message {
                            text: format!("segment {idx} done ({bytes_done} bytes)"),
                        });
                    }
                    None => {
                        let e = last_err.unwrap_or_else(|| "no url was attempted".into());
                        // R5-TR-C (hash-failure paths): bytes may sit on disk after a
                        // worker failure — record the honest sha256 of what exists.
                        if let Some(d) = parts_digest(&all_parts) {
                            live.failed_digests
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .insert(id_s.clone(), d);
                        }
                        // A failed item must not leave the sparse part files where the
                        // user's file goes. The digest above records what was on disk; then
                        // the litter goes. A retry re-plans from zero — nothing half-written
                        // survives as a file the user could mistake for their own.
                        let mut removed = 0usize;
                        for p in &all_parts {
                            if std::fs::remove_file(p).is_ok() {
                                removed += 1;
                            }
                        }
                        app_log::info(&format!(
                            "failed item cleanup: removed {removed} part file(s) of {}",
                            all_parts.len()
                        ));
                        // E-1 (MAJ-3): the failure must REACH the item, not only the
                        // bus. tick() never consumes the event bus; the failed_items
                        // registry is the channel it does consume — a segmented item
                        // whose workers all failed otherwise sat Downloading 0 B/s
                        // forever with its cancel flag blocking the zombie gate.
                        live.failed_items
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .insert(
                                id_s.clone(),
                                format!("all {} url(s) failed: {e}", worker_urls.len()),
                            );
                        events.publish(AppEvent::ItemFailed {
                            id: id_s,
                            error: format!("all {} url(s) failed: {e}", worker_urls.len()),
                        });
                    }
                }
            });
        }
        Ok(())
    }

    /// R4-TR13 (XR6): the handed_* / scheduler_paused telemetry maps were write-only
    /// at the lifecycle exits — an item that was removed or manually paused kept its
    /// stale entries forever (a removed id's `handed_speed_limit_kbps` still claimed a
    /// cap; a scheduler-paused zombie that the user manually paused kept
    /// `scheduler_paused_items: true` although the item now wears an HONEST Paused
    /// state, so the map would have lied about why nothing flows). Every lifecycle
    /// exit that ends the item's running/scheduled story cleans all three maps in one
    /// place. `start()` re-inserts fresh values on the next start/resume.
    fn clear_lifecycle_telemetry(&self, id: &Uuid) {
        let key = id.to_string();
        // poison-recovery on every take: the cleanup must never itself panic because
        // some other thread panicked while holding a map (same semantics as the
        // checkpoint-carry site and torrent_manager::lock_ok)
        self.live
            .handed_speed_limit_kbps
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&key);
        self.live
            .handed_speed_limit_clamped
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&key);
        self.live
            .scheduler_paused_items
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&key);
    }

    pub fn pause(&mut self, id: Uuid) -> Result<(), String> {
        let Some(item) = self.store.find_mut(id) else {
            return Err(format!("unknown item {id}"));
        };
        if item.state == DownloadState::Downloading {
            item.state = DownloadState::Paused;
            // R5-TR-C (AR-13): honest pause authorship — a USER pause. The tick
            // auto-resume only ever touches paused_by="schedule" items, so a manual
            // pause is never overridden by the scheduler window ending.
            item.paused_by = "user".into();
            self.paused_ids.lock().unwrap().push(id);
            if let Some(f) = self.cancel_flags.lock().unwrap().get(&id) {
                f.store(true, Ordering::SeqCst);
            }
            // R4-TR13 (XR6): a manual pause ends the scheduler-pause story too. If the
            // item was a scheduler-paused zombie (state=Downloading, nothing flowing,
            // scheduler_paused_items=true), it now wears the honest Paused state —
            // keeping the flag would claim a scheduler window still governs it when
            // the user's own pause does. All three maps are cleaned consistently and
            // start() re-hands fresh telemetry on resume. Choice documented here and
            // pinned by test `a_manual_pause_cleans_the_scheduler_pause_and_handed_telemetry`.
            self.clear_lifecycle_telemetry(&id);
            self.persist_store()?;
            self.events.publish(AppEvent::ItemStateChanged {
                id: id.to_string(),
                state: "paused".into(),
            });
        }
        Ok(())
    }

    pub fn resume(&mut self, id: Uuid) -> Result<(), String> {
        self.start(id)
    }

    /// FTP/FTPS single-stream download through the tested ftp_client (SIZE/REST/RETR).
    /// R3 (X-FTP MAJOR-3 close): the worker owns a real cancel flag — pause() and
    /// remove() abort the transfer mid-stream (stop-keep: the bytes already on disk
    /// stay), and a live progress reporter feeds the same counters HTTP workers use.
    fn start_ftp(&mut self, id: Uuid, probe_budget_ms: u64) -> Result<(), String> {
        let (url, folder, file_name, referer) = {
            let Some(item) = self.store.find(id) else {
                return Err(format!("unknown item {id}"));
            };
            (
                item.url.clone(),
                item.folder.clone(),
                item.file_name.clone(),
                item.referer.clone(),
            )
        };
        let _ = referer;
        // v2.10-R2 fix (FTP hang): the item MUST sit in Downloading — the tick's worker-driven
        // branch consumes failed_items/finished_segments only for Downloading items with an
        // empty segment list. Parking it in Probing made even a successful RETR invisible
        // (the reported «يعلق بعد RETR»). The honest SIZE probe sets total_size when the
        // server answers; unknown stays -1 and the download still runs.
        // E-4 (MAJ-6): the D3 symlink confinement for the FTP output — the worker
        // opens its FINAL target with create+truncate, so the same per-component
        // refusal the pump part files get runs here, BEFORE any probe or worker:
        // a planted link at the target path is refused with the named error,
        // never truncated or streamed through.
        {
            let target = std::path::Path::new(&folder).join(&file_name);
            let root = std::path::PathBuf::from(&self.settings.downloads_dir);
            if let Err(e) = download_names::refuse_symlink_components(&root, &target) {
                let Some(item) = self.store.find_mut(id) else {
                    return Err(format!("unknown item {id}"));
                };
                item.state = DownloadState::Failed;
                item.error = e.clone();
                let msg = e;
                self.persist_store().ok();
                app_log::warn(&format!("ftp start refused for {id}: {msg}"));
                self.events.publish(AppEvent::ItemFailed {
                    id: id.to_string(),
                    error: msg,
                });
                return Ok(());
            }
        }
        let measured_size = crate::ftp_client::probe_size(&url, probe_budget_ms)
            .ok()
            .flatten();
        {
            let Some(item) = self.store.find_mut(id) else {
                return Err(format!("unknown item {id}"));
            };
            item.state = DownloadState::Downloading;
            if let Some(t) = measured_size {
                item.total_size = t;
            } else {
                // MIN-11: a failed SIZE probe must NOT keep a stale persisted total
                // (a changed remote outgrew it and the assembly guard would later
                // fail on a misleading byte mismatch) — unknown is −1, the honest
                // value the worker-driven completion falls back from.
                item.total_size = -1;
            }
            item.seg.clear();
            // X-FTP MAJOR-1 fix: a fresh attempt starts from clean registries — stale
            // failure/success entries from a previous run of this item must never replay.
            let id_s = id.to_string();
            // R7-2: the tick's completion notice names the real worker kind.
            self.live
                .worker_kind
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(id_s.clone(), "ftp".into());
            self.live
                .failed_items
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .remove(&id_s);
            self.live
                .finished_segments
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .remove(&id_s);
            self.live
                .received
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .remove(&id_s);
        }
        self.persist_store()?;
        let target = std::path::Path::new(&folder).join(&file_name);
        // MAJOR-3: the FTP worker is cancellable — register the flag pause/remove set.
        let flags: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        self.cancel_flags.lock().unwrap().insert(id, flags.clone());
        let id_s = id.to_string();
        let live = self.live.clone();
        let events = self.events.clone();
        let settings_dir = self.data_dir.clone();
        let worker_flags = flags.clone();
        std::thread::spawn(move || {
            // RC-1 mitigation (measured live 2026-12-04): sandbox egress NAT hands different
            // source IPs to the control and data connections, so servers like test.rebex.net
            // reject the data channel with 425 ~40% of the time (curl fails 2/5 in the same
            // window). Each retry opens a FRESH control+data pair (new egress roll) and a
            // truncated file, so a successful attempt never mixes partial bytes.
            let mut final_err: Option<String> = None;
            let mut done_bytes: Option<u64> = None;
            let mut cancelled = false;
            for attempt in 1..=8 {
                if worker_flags.load(Ordering::SeqCst) {
                    cancelled = true;
                    break;
                }
                let mut out = match std::fs::OpenOptions::new()
                    .create(true)
                    .write(true)
                    .truncate(true)
                    .open(&target)
                {
                    Ok(f) => f,
                    Err(e) => {
                        live.failed_items
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .insert(id_s.clone(), format!("ftp open failed: {e}"));
                        events.publish(AppEvent::ItemFailed {
                            id: id_s,
                            error: format!("ftp open failed: {e}"),
                        });
                        return;
                    }
                };
                // live progress: the reporter feeds live.received with deltas so FTP
                // progress shows in the same counters the UI already reads
                let live_reporter = live.clone();
                let id_reporter = id_s.clone();
                let mut last_reported: u64 = 0;
                let mut progress = move |cum: u64| {
                    let delta = (cum - last_reported) as i64;
                    if delta > 0 {
                        report_bytes(&live_reporter, &id_reporter, delta as u64);
                        last_reported = cum;
                    }
                };
                match crate::ftp_client::download(
                    &url,
                    &mut out,
                    0,
                    60000,
                    None,
                    None,
                    Some(&worker_flags),
                    Some(&mut progress),
                ) {
                    Ok(bytes) => {
                        done_bytes = Some(bytes);
                        break;
                    }
                    Err(e) => {
                        if e.contains("cancelled") {
                            cancelled = true;
                            break;
                        }
                        let msg = format!("ftp attempt {attempt} failed: {e}");
                        app_log::warn(&msg);
                        final_err = Some(msg);
                        // Jittered backoff: the egress NAT keeps a sticky mapping for a
                        // short window; spreading the fresh sessions across a longer wall
                        // time raises the chance of crossing that boundary.
                        std::thread::sleep(std::time::Duration::from_millis(
                            800 + attempt * 600 + (std::process::id() as u64 % 300),
                        ));
                    }
                }
            }
            if cancelled {
                // MAJOR-3 stop-keep: the partial file stays on disk and the item parks
                // in Paused — the caller decided to stop, not to fail.
                {
                    let bytes_so_far = std::fs::metadata(&target)
                        .map(|m| m.len() as i64)
                        .unwrap_or(0);
                    live.received
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .insert(id_s.clone(), bytes_so_far);
                }
                events.publish(AppEvent::ItemStateChanged {
                    id: id_s.clone(),
                    state: "paused".into(),
                });
                app_log::info(&format!("ftp worker cancelled for {id_s} (stop-keep)"));
                return;
            }
            match done_bytes {
                Some(bytes) => {
                    report_bytes(&live, &id_s, bytes);
                    report_done(&live, &id_s, 0);
                    events.publish(AppEvent::Message {
                        text: format!("ftp download done: {bytes} bytes"),
                    });
                }
                None => {
                    let e = final_err.unwrap_or_else(|| "ftp failed: no attempt succeeded".into());
                    live.failed_items
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .insert(id_s.clone(), e.clone());
                    events.publish(AppEvent::ItemFailed { id: id_s, error: e });
                }
            }
            let _ = settings_dir;
        });
        Ok(())
    }

    /// R7-2 (AR-22): the LIVE HLS path behind start()'s m3u8 dispatch. Mirrors the
    /// worker-driven FTP shape (state Downloading + empty seg list; the tick
    /// consumes the finished_segments/failed_items registries), while the tested
    /// hls_job does the real work: master→variant or media parse, per-segment
    /// AES-128 with per-key IVs (RFC 8216 §5.2), init-segment handling, and named
    /// refusals (SAMPLE-AES, missing key URI, bad IV). The output name swaps the
    /// .m3u8 suffix for .ts — the playlist carries MPEG-TS segments, and the
    /// assembled file must not masquerade as a playlist text file.
    fn start_hls(&mut self, id: Uuid) -> Result<(), String> {
        let (url, folder, file_name) = {
            let Some(item) = self.store.find(id) else {
                return Err(format!("unknown item {id}"));
            };
            (
                item.url.clone(),
                item.folder.clone(),
                item.file_name.clone(),
            )
        };
        // E-2 (MAJ-4 + C's D-4): the derivation is IDEMPOTENT — the first start
        // renames video.m3u8 → video.ts and PERSISTS that name; every later start()
        // of the same item (pause→resume, fail→retry — the URL is unchanged so the
        // dispatch re-enters here) must land on the SAME .ts target, never
        // video.ts.ts. An already-renamed output is never re-renamed.
        let lower_name = file_name.to_ascii_lowercase();
        let out_name = if lower_name.ends_with(".m3u8") {
            format!("{}.ts", &file_name[..file_name.len() - 5])
        } else if lower_name.ends_with(".ts") {
            file_name.clone()
        } else {
            format!("{file_name}.ts")
        };
        // X-NEW-2 (round-3 cross-review): the .ts target must not collide with a
        // DIFFERENT item's target. add() ran the E-5 check against the .m3u8 name,
        // but THIS start renames to .ts — a direct video.ts item of another URL in
        // the same folder would share the part path. Uniquify here ("name (1).ts").
        // Deliberately NO filesystem-exists check (unlike E-5's add-time rule): on
        // RESUME this item's own previous .ts output exists on disk and must keep
        // that exact target (E-2 idempotency); the persisted file_name is already
        // the renamed .ts on every start after the first, so this check only fires
        // for genuinely new collisions with other-url items.
        let out_name = {
            let folder_str = folder.clone();
            let collides = self.store.items().iter().any(|i| {
                i.id != id && i.folder == folder_str && i.file_name == out_name && i.url != url
            });
            if collides {
                let probe_item = DownloadItem {
                    file_name: out_name.clone(),
                    folder: folder_str.clone(),
                    ..Default::default()
                };
                let unique = probe_item.numbered_name(&|candidate: &str| {
                    self.store.items().iter().any(|i| {
                        i.id != id
                            && i.folder == folder_str
                            && i.file_name == candidate
                            && i.url != url
                    })
                });
                app_log::info(&format!(
                    "hls target-name collision with a different-url item: {out_name:?} is taken — this job targets {unique:?}"
                ));
                unique
            } else {
                out_name
            }
        };
        let ua = self.settings.user_agent.clone();
        // E-4 (MAJ-6): the D3 symlink confinement for the HLS output — the worker
        // opens its FINAL output path directly, so the same per-component refusal
        // the pump part files get runs here, BEFORE anything is renamed or spawned.
        // A planted link at the .ts target is refused with the named error, never
        // streamed through.
        {
            let target = std::path::Path::new(&folder).join(&out_name);
            let root = std::path::PathBuf::from(&self.settings.downloads_dir);
            if let Err(e) = download_names::refuse_symlink_components(&root, &target) {
                let Some(item) = self.store.find_mut(id) else {
                    unreachable!()
                };
                item.state = DownloadState::Failed;
                item.error = e.clone();
                let msg = e;
                self.persist_store().ok();
                app_log::warn(&format!("hls start refused for {id}: {msg}"));
                self.events.publish(AppEvent::ItemFailed {
                    id: id.to_string(),
                    error: msg,
                });
                return Ok(());
            }
        }
        {
            let Some(item) = self.store.find_mut(id) else {
                unreachable!()
            };
            item.state = DownloadState::Downloading;
            item.total_size = -1; // unknown until the media job measures real bytes
            item.error.clear();
            item.file_name = out_name.clone();
            item.seg.clear();
            let id_s = id.to_string();
            // R7-2: a fresh attempt starts from clean registries + the real kind
            self.live
                .worker_kind
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(id_s.clone(), "hls".into());
            self.live
                .failed_items
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .remove(&id_s);
            self.live
                .finished_segments
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .remove(&id_s);
            self.live
                .received
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .remove(&id_s);
        }
        self.persist_store()?;
        let target = std::path::Path::new(&folder).join(&out_name);
        let flags: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        self.cancel_flags.lock().unwrap().insert(id, flags.clone());
        let id_s = id.to_string();
        let live = self.live.clone();
        let events = self.events.clone();
        let worker_flags = flags.clone();

        // one honest fetch helper: every failure lands in the registry WITH ITS
        // NAME (what + why) and the worker stops — never silent garbage bytes
        fn fail(live: &LiveCounters, id_s: &str, events: &Arc<AppEvents>, msg: String) {
            live.failed_items
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(id_s.to_string(), msg.clone());
            events.publish(AppEvent::ItemFailed {
                id: id_s.to_string(),
                error: msg,
            });
        }
        fn fetch_text(
            client: &reqwest::blocking::Client,
            url: &str,
            live: &LiveCounters,
            id_s: &str,
            events: &Arc<AppEvents>,
            what: &str,
        ) -> Option<String> {
            let resp = match client.get(url).send() {
                Ok(r) => r,
                Err(e) => {
                    fail(live, id_s, events, format!("{what} fetch failed: {e}"));
                    return None;
                }
            };
            match resp.error_for_status() {
                Ok(r) => match r.text() {
                    Ok(t) => Some(t),
                    Err(e) => {
                        fail(live, id_s, events, format!("{what} read failed: {e}"));
                        None
                    }
                },
                Err(e) => {
                    fail(live, id_s, events, format!("{what} fetch failed: {e}"));
                    None
                }
            }
        }

        std::thread::spawn(move || {
            let client = match reqwest::blocking::Client::builder()
                .timeout(std::time::Duration::from_secs(60))
                .redirect(reqwest::redirect::Policy::limited(8))
                .user_agent(ua)
                .build()
            {
                Ok(c) => c,
                Err(e) => {
                    fail(
                        &live,
                        &id_s,
                        &events,
                        format!("hls client build failed: {e}"),
                    );
                    return;
                }
            };
            // the playlist itself — a master picks its FIRST variant (documented
            // choice, no new design; the pick is logged by name)
            let Some(text) = fetch_text(&client, &url, &live, &id_s, &events, "hls playlist")
            else {
                return;
            };
            let media_text = if text.contains("#EXT-X-STREAM-INF") {
                let variants = crate::hls_job::parse_master(&text, &url);
                let Some(v) = variants.first() else {
                    fail(
                        &live,
                        &id_s,
                        &events,
                        "hls master playlist names no variant — refusing".into(),
                    );
                    return;
                };
                app_log::info(&format!(
                    "hls master: {} variant(s), picking {}",
                    variants.len(),
                    v.url
                ));
                match fetch_text(&client, &v.url, &live, &id_s, &events, "hls variant") {
                    Some(t) => t,
                    None => return,
                }
            } else {
                text
            };
            let parsed = match crate::hls_job::parse_media(&media_text, &url) {
                Ok(m) => m,
                Err(e) => {
                    fail(&live, &id_s, &events, format!("hls playlist refused: {e}"));
                    return;
                }
            };
            // download_media streams sequentially to disk; the cumulative byte
            // count is measured from the file when the job ends — reported once,
            // honestly (no invented mid-stream ticks)
            match crate::hls_job::download_media(&parsed, &client, &target, &worker_flags) {
                Ok(total) => {
                    report_bytes(&live, &id_s, total);
                    report_done(&live, &id_s, 0);
                    events.publish(AppEvent::Message {
                        text: format!("hls download done: {total} bytes"),
                    });
                }
                Err(e) => {
                    if e.contains("cancelled") {
                        // stop-keep, mirroring the FTP worker: partial bytes stay
                        let bytes_so_far = std::fs::metadata(&target)
                            .map(|m| m.len() as i64)
                            .unwrap_or(0);
                        live.received
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .insert(id_s.clone(), bytes_so_far);
                        events.publish(AppEvent::ItemStateChanged {
                            id: id_s.clone(),
                            state: "paused".into(),
                        });
                        app_log::info(&format!("hls worker cancelled for {id_s} (stop-keep)"));
                    } else {
                        fail(&live, &id_s, &events, e);
                    }
                }
            }
        });
        Ok(())
    }

    pub fn remove(&mut self, id: Uuid, with_files: bool) -> Result<(), String> {
        let Some(item) = self.store.find(id) else {
            return Err(format!("unknown item {id}"));
        };
        if let Some(f) = self.cancel_flags.lock().unwrap().get(&id) {
            f.store(true, Ordering::SeqCst);
        }
        let path = item.full_path();
        let parts = self.part_paths(&item.folder, &item.file_name, item.seg.len().max(1));
        let folder = item.folder.clone();
        // R5-TR-C (item 6): snapshot BEFORE the store removal — the trash journal
        // (never store.rs / store.json) keeps the scrubbed item + the real paths so
        // an in-window undo can restore the record.
        let now = Utc::now();
        self.trash.push(
            item,
            path.to_string_lossy().into_owned(),
            parts
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
            with_files,
            false,
            now,
        );
        let snap_idx = self.trash.entries.len().saturating_sub(1);
        self.store.remove(id);
        // R4-TR13 (XR6): the item is gone — its handed speed caps, clamp note and
        // scheduler-pause flag must not survive as stale telemetry keyed by a dead id.
        self.clear_lifecycle_telemetry(&id);
        self.persist_store()?;
        self.events
            .publish(AppEvent::ItemRemoved { id: id.to_string() });
        if with_files {
            std::fs::remove_file(&path).ok();
            for p in parts {
                std::fs::remove_file(p).ok();
            }
            // R5-TR-C (item 6): the snapshot must tell the truth about the bytes —
            // they were deleted, so an undo restores the RECORD and names the loss.
            if let Some(entry) = self.trash.entries.get_mut(snap_idx) {
                entry.files_deleted = true;
            }
            if let Err(e) = self.trash.persist(&self.data_dir) {
                app_log::error(&format!("trash persist failed: {e}"));
            }
            // R3 transfer (R7 line: sweep-empty-dirs): walk up from the item folder to
            // the downloads root and remove directories left empty by the removal.
            //
            // Both ends are canonicalized before the walk. add() stores an absolute
            // folder in its canonical form, which on Windows is the \\?\ verbatim
            // spelling, while the downloads root is whatever the settings hold, so a raw
            // starts_with compared two spellings of the same directory, never matched,
            // and the sweep did nothing at all on Windows: the emptied folders stayed.
            // Normalise both sides, never one.
            let raw_root = std::path::PathBuf::from(&self.settings.downloads_dir);
            let root = std::fs::canonicalize(&raw_root).unwrap_or(raw_root);
            let mut cur = std::path::PathBuf::from(&folder);
            if let Ok(canonical) = std::fs::canonicalize(&cur) {
                cur = canonical;
            }
            while cur.starts_with(&root) && cur != root {
                let empty = cur
                    .read_dir()
                    .map(|mut d| d.next().is_none())
                    .unwrap_or(false);
                if empty {
                    std::fs::remove_dir(&cur).ok();
                } else {
                    break;
                }
                match cur.parent() {
                    Some(p) => cur = p.to_path_buf(),
                    None => break,
                }
            }
        }
        // R5-TR-C (item 6): persist the journal for the with_files=false path too
        if let Err(e) = self.trash.persist(&self.data_dir) {
            app_log::error(&format!("trash persist failed: {e}"));
        }
        Ok(())
    }

    pub fn retry(&mut self, id: Uuid) -> Result<(), String> {
        {
            let Some(item) = self.store.find_mut(id) else {
                return Err(format!("unknown item {id}"));
            };
            item.state = DownloadState::Queued;
            item.error.clear();
            item.seg.clear();
            item.in_flight = 0;
        }
        self.persist_store()?;
        self.start(id)
    }

    /// R2-03: move/rename one download's file (and its part files) on disk, then
    /// update and persist the item and publish `ItemMoved`. Honest errors: unknown
    /// item, an unsanitizable name, an empty folder, or a move the filesystem
    /// refuses. R5-TR-C (item 23): an ACTIVE item accepts a NAME-ONLY rename —
    /// nothing on disk is touched and nothing is stopped; the sanitized name is
    /// queued as `pending_name` and applied to file_name ONLY after a verified
    /// assembly in tick(). A folder change on an active item stays refused (same
    /// honest message as before). An item that is not active keeps the R2 immediate
    /// move/rename behavior; a successful immediate rename clears any queued
    /// pending_name (the explicit instruction supersedes the queued one).
    pub fn move_rename(
        &mut self,
        id: Uuid,
        new_folder: Option<&str>,
        new_name: Option<&str>,
    ) -> Result<(), String> {
        let (old_folder, old_name) = {
            let Some(item) = self.store.find(id) else {
                return Err(format!("unknown item {id}"));
            };
            (item.folder.clone(), item.file_name.clone())
        };
        // R5-TR-C (item 2 — canonicalize FAIL-CLOSED): the new folder is guarded
        // BEFORE any disk move — a relative folder is resolved against the downloads
        // root and must stay inside it (escape = explicit `path-escape:` refusal
        // naming both paths); an absolute local folder stays allowed (documented
        // choice) and is stored canonicalized.
        let folder = match new_folder {
            Some(f) => {
                let t = f.trim();
                if t.is_empty() {
                    return Err("new folder is empty".into());
                }
                let p = std::path::Path::new(t);
                if p.is_absolute() {
                    std::fs::create_dir_all(p)
                        .map_err(|e| format!("cannot create folder {t}: {e}"))?;
                    std::fs::canonicalize(p)
                        .map_err(|e| format!("cannot canonicalize folder {t}: {e}"))?
                        .to_string_lossy()
                        .into_owned()
                } else {
                    let root = std::path::PathBuf::from(&self.settings.downloads_dir);
                    download_names::ensure_folder_within_root(&root, p)?
                        .to_string_lossy()
                        .into_owned()
                }
            }
            None => old_folder.clone(),
        };
        let name = match new_name {
            Some(n) => download_names::sanitize(n)
                .ok_or_else(|| format!("bad file name {n:?} (rejected by the sanitizer)"))?,
            None => old_name.clone(),
        };
        // R5-TR-C (item 23): the ACTIVE branch — name-only renames queue as
        // pending_name; folder changes and no-op renames keep the old honest refusal.
        let active = self.store.find(id).map(|i| i.is_active()).unwrap_or(false);
        if active {
            let folder_change = new_folder.is_some() && folder != old_folder;
            if folder_change {
                return Err("pause the download before moving it to another folder".into());
            }
            if name == old_name {
                return Err(
                    "nothing to change: the item already lives there under that name".into(),
                );
            }
            if self
                .store
                .find(id)
                .map(|i| i.seg.is_empty())
                .unwrap_or(true)
            {
                // a worker-driven job (FTP) never assembles from parts, so a queued
                // name would never be applied — refused instead of silently lost.
                return Err(
                    "rename-mid-download applies only to segmented downloads: pause this worker-driven job first".into(),
                );
            }
            {
                let Some(item) = self.store.find_mut(id) else {
                    unreachable!()
                };
                item.pending_name = name.clone();
            }
            self.persist_store()?;
            // R5-TR-C-F (D17 — declared residual, deliberate): a queued rename is the
            // user's explicit instruction — retry() and a same-name move_rename leave
            // the queue intact on purpose (the name still applies at the next verified
            // assembly). An immediate rename supersedes it (below). Declared here so
            // the semantics are documented, not accidental.
            let msg = format!(
                "rename queued for {id}: {name:?} applies when assembly completes (nothing on disk was touched)"
            );
            app_log::info(&msg);
            self.events.publish(AppEvent::Message { text: msg });
            return Ok(());
        }
        if folder == old_folder && name == old_name {
            return Err("nothing to change: the item already lives there under that name".into());
        }
        let old_final = std::path::Path::new(&old_folder).join(&old_name);
        let old_parts = self.part_paths(&old_folder, &old_name, {
            self.store.find(id).map(|i| i.seg.len()).unwrap_or(1).max(1)
        });
        if old_final.exists() || old_parts.iter().any(|p| p.exists()) {
            if old_final.exists() || old_parts.iter().any(|p| p.exists()) {
                // R5-TR-C (item 2): the destination write is guarded too — the final
                // path (and each part target) must stay inside the guarded folder,
                // which itself was already canonicalized above.
                download_names::ensure_within_root(
                    std::path::Path::new(&folder),
                    &std::path::Path::new(&folder).join(&name),
                )?;
                // R5-TR-C-F (D3): no move lands THROUGH a planted link either — the
                // destination final path and every destination part path are checked
                // per component before anything is renamed.
                let dest_parts = self.part_paths(&folder, &name, old_parts.len().max(1));
                for t in
                    std::iter::once(std::path::Path::new(&folder).join(&name)).chain(dest_parts)
                {
                    download_names::refuse_symlink_components(std::path::Path::new(&folder), &t)?;
                }
            }
            std::fs::create_dir_all(&folder)
                .map_err(|e| format!("cannot create folder {folder}: {e}"))?;
            if old_final.exists() {
                move_file(&old_final, &std::path::Path::new(&folder).join(&name))?;
            }
            for (i, old) in old_parts.iter().enumerate() {
                if old.exists() {
                    let new_part = std::path::Path::new(&folder).join(format!("{name}.a72s{i}"));
                    move_file(old, &new_part)?;
                }
            }
        }
        {
            let Some(item) = self.store.find_mut(id) else {
                return Err(format!("unknown item {id}"));
            };
            item.folder = folder.clone();
            item.file_name = name.clone();
            // R5-TR-C (item 23): an immediate rename supersedes any queued pending name.
            item.pending_name.clear();
        }
        self.persist_store()?;
        let new_path = std::path::Path::new(&folder).join(&name);
        app_log::info(&format!(
            "move/rename {} -> {}",
            old_final.display(),
            new_path.display()
        ));
        self.events.publish(AppEvent::ItemMoved {
            id: id.to_string(),
            path: new_path.to_string_lossy().into_owned(),
        });
        Ok(())
    }

    /// R2-03: put an item into a named queue. When the settings carry a queues list the
    /// name must be one of them (refused by name otherwise); with an empty list any
    /// non-empty name of at most 64 characters is accepted and stored on the item.
    pub fn set_item_queue(&mut self, id: Uuid, queue: &str) -> Result<(), String> {
        let queue = queue.trim();
        if queue.is_empty() {
            return Err("queue name is empty".into());
        }
        if queue.chars().count() > 64 {
            return Err("queue name is longer than 64 characters".into());
        }
        if !self.settings.queues.is_empty() && !self.settings.queues.iter().any(|q| q.name == queue)
        {
            let names: Vec<&str> = self
                .settings
                .queues
                .iter()
                .map(|q| q.name.as_str())
                .collect();
            return Err(format!(
                "unknown queue {queue:?} — configured queues: {}",
                names.join(", ")
            ));
        }
        let Some(item) = self.store.find_mut(id) else {
            return Err(format!("unknown item {id}"));
        };
        item.queue = queue.to_string();
        self.persist_store()?;
        self.events.publish(AppEvent::Message {
            text: format!("item {id} moved to queue {queue}"),
        });
        Ok(())
    }

    /// R2-03: store per-item metadata — description and/or speed limit. `None` leaves
    /// a field untouched; a negative limit is refused (0 = unlimited).
    pub fn set_item_meta(
        &mut self,
        id: Uuid,
        description: Option<&str>,
        limit_bps: Option<i64>,
    ) -> Result<(), String> {
        if let Some(bps) = limit_bps {
            if bps < 0 {
                return Err(format!("limit_bps must be >= 0, got {bps}"));
            }
        }
        let Some(item) = self.store.find_mut(id) else {
            return Err(format!("unknown item {id}"));
        };
        if let Some(d) = description {
            item.description = d.trim().to_string();
        }
        if let Some(bps) = limit_bps {
            item.limit_bps = bps;
        }
        self.persist_store()?;
        self.events.publish(AppEvent::Message {
            text: format!("item {id} metadata updated"),
        });
        Ok(())
    }

    /// R2-03: the global speed limit — stored in settings (enabled switch + kbps) and
    /// actually consumed by `start()` when segment workers are spawned (see the speed
    /// hook there). Workers read the value at spawn time, so a change reaches running
    /// jobs on their next start/resume; stated here, not pretended.
    pub fn set_speed_limit(&mut self, enabled: bool, bps: i64) -> Result<(), String> {
        if bps < 0 {
            return Err(format!("speed limit must be >= 0 bytes/sec, got {bps}"));
        }
        self.settings.speed_limit_enabled = enabled;
        // R4-TR12 (TR7F-C residual): the old inline `((bps + 1023) / 1024) as i32`
        // PANICKED on i64::MAX in debug ("attempt to add with overflow") and wrapped
        // negative in release — the exact defect effective_speed_kbps already had
        // fixed. Reuse the checked+saturating helper so both seams convert
        // identically; an above-i32::MAX-kbps request saturates honestly at
        // i32::MAX kbps and is logged, never silent.
        if enabled && bps > 0 {
            let (kbps, saturated) = item_limit_kbps(bps);
            self.settings.speed_limit_kbps = kbps;
            if saturated {
                app_log::info(&format!(
                    "speed limit {bps} bytes/sec saturates at i32::MAX kbps (checked ceil conversion)"
                ));
            }
        } else {
            self.settings.speed_limit_kbps = 0;
        }
        self.settings.save(&self.data_dir)?;
        Ok(())
    }

    /// R2-03: restore settings.json to defaults honestly (AppSettings::default +
    /// ensure_defaults semantics, exactly as engine boot applies them). downloads.json
    /// is never touched by this call.
    pub fn reset_settings(&mut self) -> Result<(), String> {
        let mut s = AppSettings::default();
        s.ensure_defaults(&self.data_dir, false);
        self.settings = s;
        self.settings.save(&self.data_dir)?;
        self.events.publish(AppEvent::Message {
            text: "settings reset to defaults".into(),
        });
        Ok(())
    }

    pub fn list(&self) -> Vec<DownloadItem> {
        self.store.items().to_vec()
    }

    /// R3 transfer (R8 line: URL change mid-flight): re-points the item at a new URL.
    /// Running workers keep their old URL by design; the next start/resume uses the
    /// new one. The scheme rules match `add`.
    pub fn set_item_url(&mut self, id: Uuid, new_url: &str) -> Result<(), String> {
        let u = new_url.trim();
        let lower = u.to_ascii_lowercase();
        let ok = lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("ftp://")
            || lower.starts_with("ftps://");
        if !ok {
            return Err(format!("unsupported scheme for {u}"));
        }
        let Some(item) = self.store.find_mut(id) else {
            return Err(format!("unknown item {id}"));
        };
        item.url = u.to_string();
        self.persist_store()?;
        app_log::info(&format!(
            "item {id} url updated to {u} (running workers keep the old url)"
        ));
        self.events.publish(AppEvent::Message {
            text: format!("item {id} url updated — the next start/resume uses it"),
        });
        Ok(())
    }

    /// R3 transfer (R7 line: tags): replaces the item's tag list (max 16 tags, each
    /// 1..=48 chars after trim). Unknown items are refused explicitly.
    pub fn set_item_tags(&mut self, id: Uuid, tags: &[String]) -> Result<(), String> {
        let mut cleaned: Vec<String> = Vec::new();
        for t in tags {
            let t = t.trim();
            if t.is_empty() {
                continue;
            }
            if t.chars().count() > 48 {
                return Err(format!("tag longer than 48 characters: {t:?}"));
            }
            if !cleaned.iter().any(|x| x == t) {
                cleaned.push(t.to_string());
            }
        }
        if cleaned.len() > 16 {
            return Err(format!("too many tags: {} (max 16)", cleaned.len()));
        }
        let Some(item) = self.store.find_mut(id) else {
            return Err(format!("unknown item {id}"));
        };
        item.tags = cleaned;
        self.persist_store()?;
        self.events.publish(AppEvent::Message {
            text: format!("item {id} tags updated"),
        });
        Ok(())
    }

    /// R3 transfer (R7 line: set_category): moves an item to a named category. When
    /// the settings carry a category list the name must be one of them.
    pub fn set_item_category(&mut self, id: Uuid, category: &str) -> Result<(), String> {
        let c = category.trim();
        if c.is_empty() {
            return Err("category is empty".into());
        }
        if !self.settings.categories.is_empty()
            && !self.settings.categories.iter().any(|x| x.name == c)
        {
            let names: Vec<&str> = self
                .settings
                .categories
                .iter()
                .map(|x| x.name.as_str())
                .collect();
            return Err(format!(
                "unknown category {c:?} — configured categories: {}",
                names.join(", ")
            ));
        }
        let Some(item) = self.store.find_mut(id) else {
            return Err(format!("unknown item {id}"));
        };
        item.category = c.to_string();
        self.persist_store()?;
        self.events.publish(AppEvent::Message {
            text: format!("item {id} category set to {c}"),
        });
        Ok(())
    }

    /// R3 transfer (R9 line: proxy per item): sets/clears the item's proxy override.
    /// An empty string clears the override; a value must be an http/https/socks4/
    /// socks5 URL — a wrong one is refused here, not at download time.
    pub fn set_item_proxy(&mut self, id: Uuid, proxy: &str) -> Result<(), String> {
        let p = proxy.trim();
        if !p.is_empty() {
            let parsed = url::Url::parse(p).map_err(|e| format!("bad proxy url: {e}"))?;
            match parsed.scheme() {
                "http" | "https" | "socks4" | "socks5" => {}
                other => return Err(format!("unsupported proxy scheme: {other}")),
            }
        }
        let Some(item) = self.store.find_mut(id) else {
            return Err(format!("unknown item {id}"));
        };
        item.proxy = p.to_string();
        self.persist_store()?;
        self.events.publish(AppEvent::Message {
            text: if p.is_empty() {
                format!("item {id} proxy cleared (engine default applies)")
            } else {
                format!("item {id} proxy set to {p}")
            },
        });
        Ok(())
    }

    /// R3 transfer (R7 line: advanced search): text/category/tag/state/size-range
    /// filtering over the live store. Every filter is ANDed; all are optional.
    pub fn search_items(&self, q: &ListQuery) -> Vec<DownloadItem> {
        self.store
            .items()
            .iter()
            .filter(|i| {
                if let Some(text) = q.text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                    let t = text.to_ascii_lowercase();
                    let hit = i.url.to_ascii_lowercase().contains(&t)
                        || i.file_name.to_ascii_lowercase().contains(&t)
                        || i.description.to_ascii_lowercase().contains(&t);
                    if !hit {
                        return false;
                    }
                }
                if let Some(cat) = q
                    .category
                    .as_deref()
                    .map(str::trim)
                    .filter(|c| !c.is_empty())
                {
                    if i.category != cat {
                        return false;
                    }
                }
                if let Some(tag) = q.tag.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                    if !i.tags.iter().any(|x| x.eq_ignore_ascii_case(tag)) {
                        return false;
                    }
                }
                if let Some(state) = q.state.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    let matches = match state.to_ascii_lowercase().as_str() {
                        "queued" => i.state == DownloadState::Queued,
                        "probing" => i.state == DownloadState::Probing,
                        "downloading" => i.state == DownloadState::Downloading,
                        "assembling" => i.state == DownloadState::Assembling,
                        "paused" => i.state == DownloadState::Paused,
                        "completed" => i.state == DownloadState::Completed,
                        "failed" => i.state == DownloadState::Failed,
                        "missing" => i.state == DownloadState::Missing,
                        _ => true, // unknown state names do not filter (no invented rows)
                    };
                    if !matches {
                        return false;
                    }
                }
                if let Some(min) = q.min_size {
                    if i.total_size < min {
                        return false;
                    }
                }
                if let Some(max) = q.max_size {
                    if i.total_size > max {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect()
    }

    /// R3 transfer (R8 line: /stats): session counters measured from live state —
    /// items per state, session bytes, speed, boot time. Nothing is estimated.
    pub fn session_stats(&self) -> serde_json::Value {
        let mut by_state: std::collections::BTreeMap<String, usize> = Default::default();
        for i in self.store.items() {
            let key = match i.state {
                DownloadState::Queued => "queued",
                DownloadState::Probing => "probing",
                DownloadState::Downloading => "downloading",
                DownloadState::Assembling => "assembling",
                DownloadState::Paused => "paused",
                DownloadState::Completed => "completed",
                DownloadState::Failed => "failed",
                DownloadState::Missing => "missing",
            };
            *by_state.entry(key.to_string()).or_insert(0) += 1;
        }
        // R8 (owner defect #4): a poisoned stats map must never turn statsGet
        // into "could not read the statistics" forever — recover the inner data.
        let session_bytes: i64 = self
            .live
            .received
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .values()
            .sum();
        serde_json::json!({
            "bootAt": self.boot_at.to_rfc3339(),
            "itemsByState": by_state,
            "sessionReceivedBytes": session_bytes,
            "speedBps": self.live.speed_bps.load(Ordering::SeqCst),
            "inFlightBytes": self.live.in_flight.load(Ordering::SeqCst),
        })
    }

    /// One pump cycle: collect finished segments, assemble when complete, publish progress.
    /// Called by the host loop (webui/cli) every few hundred milliseconds.
    /// R5-TR-C additions: (AR-13) auto-resume of schedule-paused zombies on the first
    /// tick after the 0-window ends; (item 6) trash housekeeping (24h purge); (item 2)
    /// the assemble write is guarded fail-closed; (item 23) the queued pending_name is
    /// applied to file_name ONLY after a verified assembly; (hash paths) assemble and
    /// checksum failures leave an honest failure digest.
    pub fn tick(&mut self) -> Vec<String> {
        let mut notices = Vec::new();
        // R5-TR-C (item 6): trash housekeeping on the orbital loop — entries older
        // than 24h are purged and the journal is rewritten only when something went.
        let now_trash = Utc::now();
        if self.trash.purge_expired(now_trash) > 0 {
            if let Err(e) = self.trash.persist(&self.data_dir) {
                app_log::error(&format!("trash persist failed: {e}"));
            }
        }
        // R5-TR-C-F (D15): the learned-penalty map is swept on the orbital loop too —
        // a long crawl session must not grow it unbounded between state RPC calls.
        self.learned.sweep(now_trash);
        // R5-TR-C (AR-13): auto-resume. When NO 0-kbps window is active right now,
        // every item the SCHEDULER parked (state=Downloading zombie +
        // scheduler_paused_items=true + paused_by="schedule") is resumed here —
        // the window has ended, the zombie state is no longer honest. A USER-paused
        // item (paused_by="user", honest Paused state) is never touched. Any resume
        // failure is logged, never swallowed.
        {
            let tz_offset_minutes = chrono::Local::now().offset().local_minus_utc() / 60;
            if !scheduler_pause_active(&self.settings, Utc::now(), tz_offset_minutes) {
                let to_resume: Vec<Uuid> = {
                    let paused_map = self
                        .live
                        .scheduler_paused_items
                        .lock()
                        .unwrap_or_else(|p| p.into_inner());
                    self.store
                        .items()
                        .iter()
                        .filter(|i| {
                            i.state == DownloadState::Downloading && i.paused_by == "schedule"
                        })
                        .filter(|i| paused_map.get(&i.id.to_string()).copied().unwrap_or(false))
                        .map(|i| i.id)
                        .collect()
                };
                for rid in to_resume {
                    self.live
                        .scheduler_paused_items
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .insert(rid.to_string(), false);
                    match self.start_with_probe_budget(rid, 3000) {
                        Ok(()) => {
                            let msg =
                                format!("auto-resumed {rid}: the scheduler 0-kbps window ended");
                            app_log::info(&msg);
                            notices.push(msg);
                        }
                        Err(e) => {
                            app_log::error(&format!("auto-resume of {rid} failed: {e}"));
                            notices.push(format!("auto-resume of {rid} failed: {e}"));
                        }
                    }
                }
            }
        }
        let ids: Vec<Uuid> = self.store.items().iter().map(|i| i.id).collect();
        'outer_ids: for id in ids {
            let Some(item) = self.store.find(id) else {
                continue;
            };
            // v2.10-R2: worker-driven jobs are recognized by their empty segment list; both
            // Downloading (normal) and Probing (a racing probe/resume) must be consumed, or a
            // worker result lands while the state is still Probing and is lost forever.
            if (item.state == DownloadState::Downloading || item.state == DownloadState::Probing)
                && item.seg.is_empty()
            {
                // worker-driven jobs (FTP): completion/failure lands in the registries.
                // X-FTP MAJOR-1 fix (2026-12-04): consumed entries are REMOVED here and all
                // three registries are cleared at start_ftp entry — a stale failure/success
                // used to replay on retry/resume and mask real worker results.
                let failed = self
                    .live
                    .failed_items
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(&id.to_string());
                if let Some(err) = failed {
                    let Some(item) = self.store.find_mut(id) else {
                        continue;
                    };
                    item.state = DownloadState::Failed;
                    item.error = err;
                    self.persist_store().ok();
                    continue;
                }
                let done = self
                    .live
                    .finished_segments
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(&id.to_string())
                    .is_some();
                if done {
                    let Some(item) = self.store.find_mut(id) else {
                        continue;
                    };
                    let received = self
                        .live
                        .received
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .remove(&id.to_string())
                        .unwrap_or(0);
                    // R7-2: the notice names the REAL worker kind ("ftp"/"hls"),
                    // never a hardcoded surface label for a job the surface never ran.
                    let kind = self
                        .live
                        .worker_kind
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .remove(&id.to_string())
                        .unwrap_or_else(|| "worker".into());
                    let Some(seg) = item.seg.first_mut() else {
                        item.seg = vec![crate::models::SegmentState::new(
                            0,
                            0,
                            (received - 1).max(0),
                        )];
                        // X-FTP MINOR-5 fix: total_size already holds the real SIZE measured
                        // at start_ftp; only fall back to the worker count when it was never
                        // known — a short-but-226 transfer must not silently rewrite it.
                        if item.total_size <= 0 {
                            item.total_size = received;
                        }
                        item.seg[0].received = received;
                        item.seg[0].done = true;
                        item.state = DownloadState::Completed;
                        item.finished_at = Some(chrono::Utc::now());
                        notices.push(format!(
                            "completed {} ({} bytes, {kind})",
                            item.file_name, received
                        ));
                        self.persist_store().ok();
                        // R3 transfer (R8 line: on-complete hook): the pipeline runs on the
                        // completed item (extraction/hash/web-mark/scan/hook) — steps and
                        // failures are logged, never invented.
                        if let Some(snap) = self.store.find(id).cloned() {
                            let pipeline =
                                crate::post_download_pipeline::run(&snap, &self.settings);
                            for s in pipeline.steps {
                                app_log::info(&format!("post-download: {s}"));
                                notices.push(format!("post-download: {s}"));
                            }
                            for f in pipeline.failed {
                                app_log::error(&format!("post-download: {f}"));
                                notices.push(format!("post-download failed: {f}"));
                            }
                        }
                        continue;
                    };
                    let _ = seg;
                }
                // E-3 (MAJ-5): worker-driven zombies. An FTP/HLS item hard-killed
                // mid-run reloads as Downloading with an EMPTY plan and no registry
                // entry — nothing above consumed anything and nothing else ever
                // re-launches it (the R8-H crash-resume fix covered only non-empty
                // plans). The same honest start() seam re-launches it, rate-limited
                // per item (10 s), never for a torrent mirror, never against an
                // active scheduler window (those zombies are owned by the
                // scheduler auto-resume above) and never while a live cancel flag
                // says a worker of THIS run exists.
                let worker_zombie = self
                    .store
                    .find(id)
                    .map(|i| {
                        i.state == DownloadState::Downloading
                            && !i.is_torrent
                            && i.paused_by != "schedule"
                    })
                    .unwrap_or(false)
                    && !self
                        .cancel_flags
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .contains_key(&id);
                if worker_zombie {
                    let now = std::time::Instant::now();
                    let due = self
                        .zombie_relaunch
                        .get(&id)
                        .map(|t| now.duration_since(*t) >= std::time::Duration::from_secs(10))
                        .unwrap_or(true);
                    if due {
                        self.zombie_relaunch.insert(id, now);
                        let zombie_name = self
                            .store
                            .find(id)
                            .map(|i| i.file_name.clone())
                            .unwrap_or_default();
                        let msg = format!(
                            "crash-resume: re-launching worker-driven {zombie_name} (state was downloading with no live worker in this run)"
                        );
                        app_log::info(&msg);
                        notices.push(msg);
                        // E-6f: the automatic seam probes under the engine lock —
                        // short budget (the MAJ-7 mitigation).
                        if let Err(e) = self.start_with_probe_budget(id, 3000) {
                            let emsg =
                                format!("crash-resume: start refused for {zombie_name}: {e}");
                            app_log::error(&emsg);
                            notices.push(emsg);
                        }
                    }
                }
                continue;
            }
            if item.state != DownloadState::Downloading {
                continue;
            }
            // E-1 (MAJ-3): a segmented item whose pump workers all failed has the
            // failure in the failed_items registry (the worker writes it now — the
            // bus-only event was never consumed by anyone). The fold turns it into
            // an honest Failed and frees the cancel flag: the still-registered flag
            // both blocked the zombie re-launch and kept the item Downloading
            // 0 B/s forever within the session.
            let worker_failed = self
                .live
                .failed_items
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(&id.to_string());
            if let Some(err) = worker_failed {
                let Some(item) = self.store.find_mut(id) else {
                    continue;
                };
                item.state = DownloadState::Failed;
                item.error = err;
                self.cancel_flags
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(&id);
                // X-NEW-3 (round-3 cross-review): clear the item's STALE LIVE
                // counters too. A re-plan-from-zero resume after Failed must not
                // fold this item's old received/finished numbers into the fresh
                // plan (premature done flags). The store rows stay untouched —
                // the checkpoint carry reads the STORE, not these maps.
                {
                    let mut received = self.live.received.lock().unwrap_or_else(|p| p.into_inner());
                    received.remove(&id.to_string());
                    self.live
                        .finished_segments
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .remove(&id.to_string());
                }
                self.persist_store().ok();
                continue;
            }
            let all_done = item.seg.iter().all(|s| s.done);
            let cancelled = self
                .cancel_flags
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .get(&id)
                .map(|f| f.load(Ordering::SeqCst))
                .unwrap_or(false);
            let paused = self
                .paused_ids
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains(&id);
            if paused {
                continue;
            }
            let any_failed = item
                .error
                .is_empty()
                .then_some(())
                .map(|_| false)
                .unwrap_or(true);
            // R7 live-user fix (crash-resume): a Downloading item with an INCOMPLETE
            // plan and NO live worker registered in THIS engine instance is a zombie
            // left by a hard kill (process died mid-transfer; the store reloaded it
            // as-is). Nothing else ever re-launches it — `afraim72-cli <url>` (the
            // duplicate-Resume hand-back) and a freshly restarted serve both waited
            // forever with zero flowing bytes. Re-launch through the honest start()
            // seam: the checkpoint carry (XR4) restores whatever the last progress
            // checkpoint captured, rate-limited per item, never against an active
            // scheduler window (the scheduler auto-resume owns those zombies).
            let relaunch_zombie = !all_done
                && !paused
                && !any_failed
                && !item.is_torrent
                && !item.seg.is_empty()
                && item.paused_by != "schedule"
                && !self
                    .cancel_flags
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .contains_key(&id);
            let zombie_name = if relaunch_zombie {
                item.file_name.clone()
            } else {
                String::new()
            };
            if relaunch_zombie {
                let now = std::time::Instant::now();
                let due = self
                    .zombie_relaunch
                    .get(&id)
                    .map(|t| now.duration_since(*t) >= std::time::Duration::from_secs(10))
                    .unwrap_or(true);
                if due {
                    self.zombie_relaunch.insert(id, now);
                    let msg = format!(
                        "crash-resume: re-launching {zombie_name} (state was downloading with no live worker in this run)"
                    );
                    app_log::info(&msg);
                    notices.push(msg);
                    if let Err(e) = self.start_with_probe_budget(id, 3000) {
                        let emsg = format!("crash-resume: start refused for {zombie_name}: {e}");
                        app_log::error(&emsg);
                        notices.push(emsg);
                    }
                }
                continue;
            }
            if all_done {
                // assemble from parts
                // R5-TR-C (item 23): the parts are read from the OLD name —
                // pending_name is applied to the FINAL path only, after assembly.
                // full_path() semantics are deliberately unchanged (order §3 step 5.4):
                // the final path is built here, not via full_path(), while a rename is
                // queued.
                let parts = self.part_paths(&item.folder, &item.file_name, item.seg.len());
                let pending = item.pending_name.clone();
                let final_name = if pending.is_empty() {
                    item.file_name.clone()
                } else {
                    pending.clone()
                };
                let total = item.total_size;
                let expected_hash = item.expected_hash.clone();
                // R5-TR-C-F (D7 — the numbered-collision policy at assemble): a queued
                // rename whose destination ALREADY exists would overwrite a DIFFERENT
                // file the moment assemble's fs::rename lands (silent loss of another
                // file the user owns). The duplicate policy engages here: Numbered is
                // the only autonomous honest policy — for Ask (a question nobody can
                // answer inside the 400ms orbital loop) and Resume (its record-level
                // re-use has no answer to a name collision) the destination falls back
                // to the next free numbered variant with an honest note naming it;
                // Allow keeps its explicit overwrite semantics.
                //
                // 7.21 (the last guard): the same harm arrives WITHOUT a rename — the
                // name was free at add() time and someone saved a file with it while
                // our bytes were in flight. So the destination is checked on every
                // assembly, not only when a rename is queued. The one file that may be
                // replaced is one whose bytes are provably the ones this item is about
                // to write (the item carries a hash and the file on disk matches it):
                // that is this item's own earlier output, and a retry refreshes it.
                // Anything else — including a file we cannot prove is ours — keeps its
                // bytes and the assembled output lands on the next free numbered name.
                let policy = self.settings.duplicate_policy;
                let mut collision_note: Option<String> = None;
                let dest = std::path::Path::new(&item.folder).join(&final_name);
                let is_own_output = !expected_hash.trim().is_empty()
                    && matches!(
                        crate::integrity::verify_file(&dest, &expected_hash),
                        Ok(true)
                    );
                let final_name = if policy != crate::models::DuplicatePolicy::Allow
                    && dest.exists()
                    && !is_own_output
                {
                    let numbered = crate::engine_pure::next_free_name(
                        std::path::Path::new(&item.folder),
                        &final_name,
                    );
                    let numbered = numbered
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or(final_name.clone());
                    collision_note = Some(format!(
                        "duplicate policy {}: {final_name:?} already exists on disk and is not this item's own output — the assembled file is {numbered:?} (the pre-existing file was never touched)",
                        policy.as_str()
                    ));
                    numbered
                } else {
                    final_name.clone()
                };
                let final_path = std::path::Path::new(&item.folder).join(&final_name);
                // R5-TR-C-F (D1): the backstop guard now compares against the
                // ENGINE-LEVEL canonical downloads root — NOT the item's own folder.
                // The landed guard called ensure_within_root(&item.folder, …): an old
                // or crafted store row whose FOLDER itself escapes the root checked
                // itself against itself and passed (challenger probe p16 — bytes
                // landed in /tmp/evil-outside). A folder (relative escape OR absolute
                // elsewhere) that canonicalizes outside the downloads root is refused
                // as Failed with BOTH paths named. Honest note on the documented
                // allowance: add()/move_rename still accept an ABSOLUTE folder typed
                // by the local user (order §1), but the assemble write is confined to
                // the engine root — an item whose folder sits outside it cannot
                // complete, and the refusal says so with both paths.
                {
                    let root = std::path::PathBuf::from(&self.settings.downloads_dir);
                    if let Err(e) = download_names::ensure_within_root(&root, &final_path) {
                        let Some(item) = self.store.find_mut(id) else {
                            continue;
                        };
                        item.state = DownloadState::Failed;
                        item.error = format!("assemble refused: {e}");
                        notices.push(item.error.clone());
                        self.events.publish(AppEvent::ItemFailed {
                            id: id.to_string(),
                            error: item.error.clone(),
                        });
                        self.persist_store().ok();
                        continue;
                    }
                    // R5-TR-C-F (D3): after the root guard, refuse any symbolic link
                    // on the write chain — the final path, the tmp path assemble will
                    // create, and every part path, per component from the root down
                    // (a planted `f.bin.a72s0` link passes canonicalize and turns the
                    // write into an escape). No write goes through a link.
                    let tmp_path = final_path.with_extension("a72tmp");
                    let mut write_targets: Vec<PathBuf> = vec![final_path.clone(), tmp_path];
                    write_targets.extend(parts.iter().cloned());
                    for t in &write_targets {
                        if let Err(e) = download_names::refuse_symlink_components(&root, t) {
                            let Some(item) = self.store.find_mut(id) else {
                                continue;
                            };
                            item.state = DownloadState::Failed;
                            item.error = e.clone();
                            notices.push(item.error.clone());
                            self.events.publish(AppEvent::ItemFailed {
                                id: id.to_string(),
                                error: item.error.clone(),
                            });
                            self.persist_store().ok();
                            continue 'outer_ids;
                        }
                    }
                }
                if let Some(note) = &collision_note {
                    app_log::info(note);
                    notices.push(note.clone());
                }
                let assemble_result = crate::assemble::assemble(
                    &parts,
                    &final_path,
                    if total > 0 { Some(total) } else { None },
                );
                match assemble_result {
                    Ok(bytes) => {
                        let verified = if expected_hash.trim().is_empty() {
                            Ok(true)
                        } else {
                            crate::integrity::verify_file(&final_path, &expected_hash)
                        };
                        // R5-TR-C (item 9): the honest checksum-failure path — the
                        // state names the reason (`checksum-failed:` prefix), the
                        // bytes actually on disk get a sha256, and the file is
                        // QUARANTINED as <name>.bad-hash so it can never masquerade
                        // as a good download.
                        if let Ok(false) = verified {
                            let digest = crate::integrity::sha256_file_hex(&final_path).ok();
                            // R5-TR-C-F (D6 — evidence retention): the quarantine name
                            // gets a TIMESTAMPED suffix whenever the plain `.bad-hash`
                            // target already exists. A bare fs::rename would silently
                            // REPLACE the first failure's evidence on POSIX (probe
                            // p11: "first evidence silently DESTROYED") — every
                            // checksum failure keeps its own named artifact.
                            let bad_dir = final_path
                                .parent()
                                .unwrap_or(std::path::Path::new("."))
                                .to_path_buf();
                            let mut bad_path = bad_dir.join(format!("{}.bad-hash", final_name));
                            if bad_path.exists() {
                                let ts = Utc::now().format("%Y%m%d-%H%M%S%3f");
                                let mut i = 1u32;
                                bad_path = bad_dir.join(format!("{}.bad-hash.{ts}", final_name));
                                while bad_path.exists() {
                                    bad_path =
                                        bad_dir.join(format!("{}.bad-hash.{ts}.{i}", final_name));
                                    i += 1;
                                }
                            }
                            let quarantined = match std::fs::rename(&final_path, &bad_path) {
                                Ok(()) => true,
                                Err(e) => {
                                    app_log::error(&format!(
                                        "quarantine rename {} -> {} failed: {e}",
                                        final_path.display(),
                                        bad_path.display()
                                    ));
                                    false
                                }
                            };
                            if let Some(d) = &digest {
                                self.live
                                    .failed_digests
                                    .lock()
                                    .unwrap_or_else(|p| p.into_inner())
                                    .insert(id.to_string(), d.clone());
                            }
                            let Some(item) = self.store.find_mut(id) else {
                                continue;
                            };
                            item.state = DownloadState::Failed;
                            item.error = format!(
                                "checksum-failed: hash mismatch after download (sha256 {}){}",
                                digest.as_deref().unwrap_or("unavailable"),
                                if quarantined {
                                    format!(" — file quarantined as {}", bad_path.display())
                                } else {
                                    " — quarantine rename failed (file left in place)".to_string()
                                }
                            );
                            notices.push(format!(
                                "checksum-failed: {} (file quarantined as .bad-hash)",
                                item.file_name
                            ));
                            self.events.publish(AppEvent::ItemFailed {
                                id: id.to_string(),
                                error: item.error.clone(),
                            });
                            self.cancel_flags
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .remove(&id);
                            self.persist_store().ok();
                            continue;
                        }
                        if let Err(e) = verified {
                            // verification itself errored (unknown hash length): the
                            // bytes stay in place, the state names the reason honestly.
                            let Some(item) = self.store.find_mut(id) else {
                                continue;
                            };
                            item.state = DownloadState::Failed;
                            item.error = format!("checksum-failed: verification error: {e}");
                            notices.push(item.error.clone());
                            self.events.publish(AppEvent::ItemFailed {
                                id: id.to_string(),
                                error: item.error.clone(),
                            });
                            self.cancel_flags
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .remove(&id);
                            self.persist_store().ok();
                            continue;
                        }
                        // THE FINALIZE SUM CHECK: what the server SAID the file would be
                        // against what was actually delivered. The plan is built from the
                        // HEAD length and the delivered bytes were never compared to the
                        // final reported total, so a server whose 206 claims a longer file
                        // than it serves produced an item that completed without a word and
                        // left the user holding less than the server's own claim. A
                        // disagreement is not a silent completion.
                        {
                            let claimed = self
                                .live
                                .server_total
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .get(&id.to_string())
                                .copied()
                                .filter(|t| *t > 0)
                                .or_else(|| self.store.find(id).map(|i| i.total_size))
                                .unwrap_or(0);
                            let delivered = std::fs::metadata(&final_path)
                                .map(|m| m.len() as i64)
                                .unwrap_or(-1);
                            if claimed > 0 && delivered >= 0 && delivered != claimed {
                                let msg = format!(
                                    "size-mismatch: the server reported {claimed} bytes and {delivered} were delivered ({})",
                                    final_path.display()
                                );
                                app_log::error(&msg);
                                let Some(item) = self.store.find_mut(id) else {
                                    continue;
                                };
                                item.state = DownloadState::Failed;
                                item.error = msg.clone();
                                notices.push(msg.clone());
                                self.events.publish(AppEvent::ItemFailed {
                                    id: id.to_string(),
                                    error: msg,
                                });
                                self.cancel_flags
                                    .lock()
                                    .unwrap_or_else(|p| p.into_inner())
                                    .remove(&id);
                                self.persist_store().ok();
                                continue;
                            }
                        }
                        // verified completion: NOW the queued pending_name (if any)
                        // is applied — only after a successful assembly AND verification.
                        let Some(item) = self.store.find_mut(id) else {
                            continue;
                        };
                        item.state = DownloadState::Completed;
                        item.finished_at = Some(chrono::Utc::now());
                        // what served this file, measured by the workers themselves
                        item.sources_used = self
                            .live
                            .served_sources
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .get(&id.to_string())
                            .map(|served| served.iter().cloned().collect())
                            .unwrap_or_default();
                        // R5-TR-C-F (D7): the record carries the COLLISION-RESOLVED
                        // final name — when the numbered fallback engaged at the
                        // assemble seam above, the record becomes "late (1).bin",
                        // never the raw name that would point the record at the
                        // user's untouched file. 7.21: the fallback now also engages
                        // without a queued rename, so this is no longer tied to one —
                        // a record that kept the base name after the bytes landed
                        // elsewhere would name a file it does not own.
                        if item.file_name != final_name {
                            item.file_name = final_name;
                        }
                        if !pending.is_empty() {
                            item.pending_name.clear();
                        }
                        notices.push(format!("completed {} ({} bytes)", item.file_name, bytes));
                        self.events.publish(AppEvent::ItemFinished {
                            id: id.to_string(),
                            path: final_path.to_string_lossy().into_owned(),
                        });
                        self.cancel_flags
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .remove(&id);
                        self.persist_store().ok();
                        // R3 transfer (R8 line: on-complete hook): the pipeline runs on the
                        // completed item (extraction/hash/web-mark/scan/hook) — steps and
                        // failures are logged, never invented.
                        if let Some(snap) = self.store.find(id).cloned() {
                            let pipeline =
                                crate::post_download_pipeline::run(&snap, &self.settings);
                            for s in pipeline.steps {
                                app_log::info(&format!("post-download: {s}"));
                                notices.push(format!("post-download: {s}"));
                            }
                            for f in pipeline.failed {
                                app_log::error(&format!("post-download: {f}"));
                                notices.push(format!("post-download failed: {f}"));
                            }
                        }
                    }
                    Err(e) => {
                        let Some(item) = self.store.find_mut(id) else {
                            continue;
                        };
                        item.state = DownloadState::Failed;
                        item.error = format!("assemble failed: {e}");
                        // R5-TR-C (hash paths): an assemble failure can leave bytes on
                        // disk — record the honest digest of what exists. No bytes →
                        // no digest, nothing invented. The queued pending_name is NOT
                        // applied (the old name stays truthful).
                        if let Some(d) = parts_digest(&parts) {
                            self.live
                                .failed_digests
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .insert(id.to_string(), d);
                        }
                        notices.push(item.error.clone());
                        self.events.publish(AppEvent::ItemFailed {
                            id: id.to_string(),
                            error: item.error.clone(),
                        });
                        self.persist_store().ok();
                    }
                }
            } else if cancelled && any_failed {
                // workers asked to stop without a pause: treat as paused, keep parts
                let Some(item) = self.store.find_mut(id) else {
                    continue;
                };
                item.state = DownloadState::Paused;
                item.in_flight = 0;
                self.persist_store().ok();
            } else if !cancelled {
                // fold the real worker counters into the item's segments (truth law)
                let is_open = item.total_size <= 0;
                let received = self
                    .live
                    .received
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .get(&id.to_string())
                    .copied()
                    .unwrap_or(0);
                let finished = self
                    .live
                    .finished_segments
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .get(&id.to_string())
                    .cloned()
                    .unwrap_or_default();
                let Some(item) = self.store.find_mut(id) else {
                    continue;
                };
                if is_open {
                    // an open-ended body: one segment streamed to EOF; done only when its
                    // worker reports completion, never from a counter cap
                    if let Some(seg) = item.seg.first_mut() {
                        seg.received = received;
                        seg.done = finished.contains(&(seg.index as usize));
                    }
                } else {
                    let mut left = received;
                    for seg in item.seg.iter_mut() {
                        let span = seg.span();
                        let done_here = left.min(span);
                        seg.received = done_here;
                        seg.done = seg.received >= span;
                        left -= done_here;
                        if left <= 0 {
                            break;
                        }
                    }
                }
                item.in_flight = 0; // received() already aggregates seg bytes
                                    // R7 live-user fix (progress checkpoint): persist the folded rows on
                                    // a 3s cadence so a hard kill leaves a REAL carried-bytes plan on disk
                                    // (the XR4 resume carry works only when the store holds the counts).
                let now = std::time::Instant::now();
                let due = self
                    .last_progress_checkpoint
                    .map(|t| now.duration_since(t) >= std::time::Duration::from_secs(3))
                    .unwrap_or(true);
                if due {
                    self.last_progress_checkpoint = Some(now);
                    self.persist_store().ok();
                }
            }
        }
        notices
    }

    fn part_paths(&self, folder: &str, file_name: &str, count: usize) -> Vec<PathBuf> {
        (0..count)
            .map(|i| std::path::Path::new(folder).join(format!("{file_name}.a72s{i}")))
            .collect()
    }

    /// Measured aggregate speed (bytes/sec) from the live counters.
    pub fn measured_speed_bps(&self) -> u64 {
        self.live.speed_bps.load(Ordering::SeqCst)
    }

    /// The item's OWN measured speed in bytes/sec: the delta of its `received` counter since
    /// the last sample, over the elapsed time. Zero when nothing moved. This is a different
    /// number from `measured_speed_bps` (the session total) on purpose — the row used to read
    /// the session value, so every row showed the same figure, and it read 0 whenever no pump
    /// had happened to complete a 500ms window.
    pub fn item_speed_bps(&self, id: &str) -> u64 {
        let bytes = self
            .live
            .received
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(id)
            .copied()
            .unwrap_or(0);
        let now = std::time::Instant::now();
        let mut samples = self
            .live
            .speed_sample
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let e = samples.entry(id.to_string()).or_insert((now, bytes, 0));
        let dt = now.duration_since(e.0).as_secs_f64();
        if dt >= 0.25 {
            let delta = (bytes - e.1).max(0) as f64;
            let bps = (delta / dt).round() as u64;
            *e = (now, bytes, bps);
            bps
        } else {
            // sampled again too soon: report the last computed rate, do not invent one
            e.2
        }
    }

    // ── R5-TR-C (item 13): loss_report — the honest missing-bytes report ───────

    /// The REAL loss picture for one item, measured from `item.seg` and from disk —
    /// every field is counted, nothing is estimated. Shape:
    /// `{ id, state, totalSize, received, missingBytes, openEnded,
    ///    ranges:[{from,to}...], partsOnDisk, pendingName, error, failureDigest }`
    /// - `missingBytes`: sum of the missing ranges for bounded items; `0` when
    ///   complete; `-1` when open-ended (unknown window — declared, never invented).
    /// - `openEnded`: true when total_size <= 0 (the same rule the tick uses).
    /// - `partsOnDisk`: how many of the item's part files exist right now.
    /// - `failureDigest`: the sha256 recorded at the failure that left bytes on disk
    ///   (worker failure / assemble failure / checksum failure), when one exists.
    /// - R5-TR-C-F (D14 honesty note): `missingBytes` derives from `item.seg` — the
    ///   honest PLAN. A lying server (a 206 that sends bytes beyond the window) can
    ///   leave MORE bytes on disk than the counters captured; that surplus is
    ///   dropped at the fold and `partsOnDisk` counts FILES, not bytes — so the
    ///   report can never equal the disk in that liar case, and it declares its
    ///   source instead of pretending byte-exactness. Unknown items answer
    ///   `Err("unknown item {id}")` — no invented rows.
    pub fn loss_report(&self, id: Uuid) -> Result<serde_json::Value, String> {
        let Some(item) = self.store.find(id) else {
            return Err(format!("unknown item {id}"));
        };
        let open_ended = item.total_size <= 0;
        let ranges = crate::engine_pure::missing_ranges(&item.seg);
        let missing_bytes = if open_ended {
            -1i64
        } else {
            ranges.iter().map(|(from, to)| to - from + 1).sum::<i64>()
        };
        let parts = self.part_paths(&item.folder, &item.file_name, item.seg.len().max(1));
        let parts_on_disk = parts.iter().filter(|p| p.exists()).count();
        let failure_digest = self
            .live
            .failed_digests
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&id.to_string())
            .cloned();
        let state_str = match item.state {
            DownloadState::Queued => "queued",
            DownloadState::Probing => "probing",
            DownloadState::Downloading => "downloading",
            DownloadState::Assembling => "assembling",
            DownloadState::Paused => "paused",
            DownloadState::Completed => "completed",
            DownloadState::Failed => "failed",
            DownloadState::Missing => "missing",
        };
        Ok(serde_json::json!({
            "id": id.to_string(),
            "state": state_str,
            "totalSize": item.total_size,
            "received": item.received(),
            "missingBytes": missing_bytes,
            "openEnded": open_ended,
            "ranges": ranges.iter()
                .map(|(from, to)| serde_json::json!({ "from": from, "to": to }))
                .collect::<Vec<_>>(),
            "partsOnDisk": parts_on_disk,
            "pendingName": item.pending_name,
            "error": item.error,
            "failureDigest": failure_digest,
        }))
    }

    // ── R5-TR-C (items 11+18): learned-host state for the state RPC ────────────

    /// The learned penalties (host/until/cap/reason/strikes/status/secondsLeft),
    /// ACTIVE rows only, sorted by host — the handoff arm for browser_api.rs /
    /// webui/main.rs state RPC (one line each; session state, never persisted).
    pub fn learned_host_limits(&self) -> Vec<serde_json::Value> {
        self.learned.sweep(Utc::now());
        self.learned.snapshot(Utc::now())
    }

    /// Mission-named single-Value view of the same learned state for the state RPC:
    /// `{ "learnedHostLimits": [...], "count": n }`.
    pub fn learned_snapshot(&self) -> serde_json::Value {
        let rows = self.learned_host_limits();
        let count = rows.len();
        serde_json::json!({ "learnedHostLimits": rows, "count": count })
    }

    /// Manual clear of a learned penalty (a learned 403 block can be lifted by
    /// hand). Returns whether a penalty was actually removed.
    pub fn learned_clear(&self, host: &str) -> bool {
        self.learned.clear(host)
    }

    // ── R5-TR-C (item 6): trash accessors used by trash_rpc ────────────────────

    /// trashList: pending entries (inside the 5s undo window, newest first) plus the
    /// count of entries past the window, plus the constants a UI needs.
    pub fn trash_list(&self, now: DateTime<Utc>) -> serde_json::Value {
        let pending: Vec<serde_json::Value> = self
            .trash
            .pending(now)
            .iter()
            .map(|e| {
                serde_json::json!({
                    "trashId": e.trash_id.to_string(),
                    "item": e.item,
                    "finalPath": e.final_path,
                    "partPaths": e.part_paths,
                    "removedAt": e.removed_at.to_rfc3339(),
                    "withFiles": e.with_files,
                    "filesDeleted": e.files_deleted,
                })
            })
            .collect();
        let expired = self.trash.expired_count(now);
        serde_json::json!({
            "pending": pending,
            "expiredCount": expired,
            "undoWindowSecs": trash::UNDO_WINDOW_SECS,
            "maxEntries": trash::MAX_ENTRIES,
        })
    }

    /// trashUndo: restores the record inside the 5s window — the scrubbed snapshot
    /// comes back WITHOUT credentials (trash.json never carries secrets), starting
    /// clean (Queued, no error). When the removal had deleted the files, the reply
    /// says so honestly: the record returns, the bytes do not, and a files-deleted
    /// restore clears the carried segment bytes instead of claiming them.
    pub fn trash_undo(
        &mut self,
        trash_id: &str,
        now: DateTime<Utc>,
    ) -> Result<serde_json::Value, String> {
        let tid = Uuid::parse_str(trash_id)
            .map_err(|_| format!("bad trash id {trash_id:?} (want a uuid)"))?;
        let entry = self.trash.undo(tid, now).ok_or("undo window expired")?;
        let mut item = entry.item.clone();
        item.state = DownloadState::Queued;
        item.error.clear();
        item.in_flight = 0;
        item.paused_by.clear();
        if entry.files_deleted {
            // the bytes were deleted with the removal — a restored record must not
            // claim carried bytes that no longer exist (truth law)
            item.seg.clear();
        }
        let restored = item.id;
        self.store.add(item);
        self.persist_store()?;
        self.events.publish(AppEvent::ItemAdded {
            id: restored.to_string(),
            name: restored.to_string(),
        });
        if let Err(e) = self.trash.persist(&self.data_dir) {
            app_log::error(&format!("trash persist failed: {e}"));
        }
        // R5-TR-C-F (D8): the note is MEASURED, not assumed — the files-kept branch
        // checks real existence of the final path and the named part paths before it
        // claims anything. A user who moved/deleted the file inside the undo window
        // gets an honest "missing" note and filesRestored=false — never a claim that
        // bytes are "still at" somewhere they are not.
        let note = if entry.files_deleted {
            format!(
                "restored the record; the files were deleted by the removal and are gone: {}",
                entry.final_path
            )
        } else {
            // R5-TR-C-F (D8): the note is MEASURED, not assumed — every claim in it
            // is backed by a real existence check. A part path that is simply GONE
            // is never named as "missing": assemble deletes the parts after a
            // successful assembly, so a completed item restored via undo would
            // always look "damaged". The note names the final file's real state
            // and, only when they EXIST, the surviving part files.
            let final_ok = std::path::Path::new(&entry.final_path).exists();
            let kept_parts: Vec<&String> = entry
                .part_paths
                .iter()
                .filter(|p| std::path::Path::new(p).exists())
                .collect();
            if final_ok {
                format!(
                    "restored the record; the files were kept and are still at {}",
                    entry.final_path
                )
            } else if kept_parts.is_empty() {
                format!(
                    "restored the record; the file at {} is missing (moved or deleted outside the app) — only the record came back",
                    entry.final_path
                )
            } else {
                format!(
                    "restored the record; the final file at {} is missing (moved or deleted outside the app) but {} part file(s) are still on disk: {} — only the record came back",
                    entry.final_path,
                    kept_parts.len(),
                    kept_parts.iter().map(|p| p.as_str()).collect::<Vec<_>>().join(", ")
                )
            }
        };
        Ok(serde_json::json!({
            "ok": true,
            "restored": restored.to_string(),
            "filesRestored": !entry.files_deleted
                && std::path::Path::new(&entry.final_path).exists(),
            "note": note,
        }))
    }

    /// trashPurge: drops entries older than 24h immediately; returns how many went.
    pub fn trash_purge(&mut self, now: DateTime<Utc>) -> usize {
        let n = self.trash.purge_expired(now);
        if n > 0 {
            if let Err(e) = self.trash.persist(&self.data_dir) {
                app_log::error(&format!("trash persist failed: {e}"));
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("a72-engine-{tag}-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    // ---- R7 live-user fixes: crash-resume zombie + progress checkpoint -------

    #[test]
    fn a_downloading_item_left_by_a_dead_process_is_relaunched_by_tick_and_completes() {
        // RED (shipped tree): after a hard kill the item reloads as Downloading with
        // an incomplete plan and NO live worker; add() duplicate-Resume hands the SAME
        // id back and NOTHING ever re-launches it — the CLI waited forever (measured
        // live: zero bytes for 120s on the resume attempt). tick() now re-launches
        // such zombies through the honest start() seam.
        let net_ok = crate::test_http::net_gate();
        if !net_ok {
            return;
        }
        let f = crate::test_http::TestServer::start();
        let body: Vec<u8> = (0..96u32).flat_map(|b| b.to_le_bytes()).collect();
        let len = body.len().to_string();
        f.mount("/z.bin", 200, &[("Content-Length", len.as_str())], &body);
        let d = temp_dir("crash-zombie");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.downloads_dir = d.join("dl").to_string_lossy().into_owned();
        let nd = NewDownload {
            url: f.url("/z.bin"),
            file_name: "z.bin".into(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        // simulate the dead-process state EXACTLY as the store reloads it:
        // state=Downloading, plan exists, nothing done, no live worker
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
            item.total_size = body.len() as i64;
            item.segments_planned = 2;
            item.seg = vec![
                SegmentState::new(0, 0, (body.len() as i64 / 2) - 1),
                SegmentState::new(1, body.len() as i64 / 2, body.len() as i64 - 1),
            ];
        }
        e.persist_store().unwrap();
        // the orbital loop must heal it without any explicit start() call
        let ok = wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed)
                .unwrap_or(false)
        });
        assert!(ok, "the zombie item must complete via the tick re-launch");
        assert_eq!(
            std::fs::read(d.join("dl").join("z.bin")).unwrap(),
            body,
            "byte-exact after the crash-resume"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn progress_is_checkpointed_to_the_store_while_downloading() {
        // RED (shipped tree): the store only persisted at state transitions, so a hard
        // kill left every segment at received:0 — the XR4 resume carry never had bytes
        // to carry. The fold now persists on a 3s cadence while bytes flow.
        let net_ok = crate::test_http::net_gate();
        if !net_ok {
            return;
        }
        let f = crate::test_http::TestServer::start();
        let body: Vec<u8> = (0..200u32).flat_map(|b| b.to_le_bytes()).collect();
        let len = body.len().to_string();
        f.mount("/slow.bin", 200, &[("Content-Length", len.as_str())], &body);
        let d = temp_dir("checkpoint");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.downloads_dir = d.join("dl").to_string_lossy().into_owned();
        let id = e
            .add(NewDownload {
                url: f.url("/slow.bin"),
                file_name: "slow.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        // start + tick in a background thread (the CLI/serve orbital shape)
        let engine = Arc::new(std::sync::Mutex::new(e));
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (e2, s2) = (engine.clone(), stop.clone());
        std::thread::spawn(move || {
            let _ = e2.lock().unwrap().start(id);
            while !s2.load(std::sync::atomic::Ordering::SeqCst) {
                if let Ok(mut g) = e2.lock() {
                    let _ = g.tick();
                }
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
        });
        let saw_progress = wait_until(|| {
            engine
                .lock()
                .unwrap()
                .store
                .find(id)
                .map(|i| i.received() > 0)
                .unwrap_or(false)
        });
        assert!(saw_progress, "bytes must flow for the checkpoint test");
        let saw_persisted = wait_until(|| {
            // a FRESH engine reading the store from disk must see carried bytes —
            // exactly what a restarted process would load
            let fresh = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
            fresh
                .store
                .find(id)
                .map(|i| i.received() > 0)
                .unwrap_or(false)
        });
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(
            saw_persisted,
            "the store on disk must carry real progress while downloading"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// Wrap one crafted item into the store's Vec shape.
    fn json_vec(item: serde_json::Value) -> serde_json::Value {
        serde_json::Value::Array(vec![item])
    }

    #[test]
    fn add_refuses_empty_url_and_bad_scheme() {
        let d = temp_dir("scheme");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload::default();
        assert!(e.add(nd.clone()).is_err());
        nd.url = "gopher://x.test/f".into();
        assert!(e.add(nd).is_err());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn add_assigns_category_folder_and_name_and_persists() {
        let d = temp_dir("add");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://cdn.example.test/video/movie.mp4".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        let items = e.list();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, id);
        assert_eq!(items[0].category, "Video");
        assert!(items[0].folder.contains("Video"));
        assert_eq!(items[0].file_name, "movie.mp4");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn start_unknown_item_errors_explicitly() {
        let d = temp_dir("unknown");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let err = e.start(Uuid::new_v4()).unwrap_err();
        assert!(err.contains("unknown item"));
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn pause_then_resume_moves_state() {
        let d = temp_dir("pause");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://loop.invalid/x.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        // force states without network
        e.store.find_mut(id).unwrap().state = DownloadState::Downloading;
        e.pause(id).unwrap();
        assert_eq!(e.list()[0].state, DownloadState::Paused);
        e.resume(id).unwrap(); // a real probe is attempted; failure lands in the item state
        let st = e.list()[0].state;
        assert!(st == DownloadState::Failed || st == DownloadState::Paused);
        std::fs::remove_dir_all(d).ok();
    }

    // ── v2.10-R2 item 2 (FTP hang) — deterministic red/green without network ──

    /// RED: start_ftp must flip the item to Downloading (the tick's worker branch keys on
    /// Downloading+empty-seg; Probing items are skipped forever = the v2.10 live hang).
    #[test]
    fn an_ftp_start_flips_the_item_to_downloading() {
        let d = temp_dir("ftp-state");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "ftp://127.0.0.1:1/readme.txt".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        e.start(id).unwrap();
        let st = e.list()[0].state;
        assert_eq!(
            st,
            DownloadState::Downloading,
            "FTP items are worker-driven; they must sit in Downloading, never parked in Probing"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// RED: a worker-reported FTP failure must reach the item state within one tick
    /// (this is exactly what stayed invisible in the v2.10 live session).
    #[test]
    fn an_ftp_worker_failure_reaches_the_item_within_one_tick() {
        let d = temp_dir("ftp-fail");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "ftp://127.0.0.1:1/readme.txt".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading; // worker-driven job, seg empty
            item.seg.clear();
        }
        e.live
            .failed_items
            .lock()
            .unwrap()
            .insert(id.to_string(), "ftp failed: RETR refused: 425".into());
        let notices = e.tick();
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Failed,
            "tick must consume failed_items"
        );
        assert!(
            item.error.contains("RETR refused"),
            "honest error string, got {:?}",
            item.error
        );
        let _ = notices;
        std::fs::remove_dir_all(d).ok();
    }

    /// RED: a worker-reported FTP success (bytes + finished) must complete the item
    /// byte-honestly within one tick.
    #[test]
    fn an_ftp_worker_success_completes_the_item_byte_honestly() {
        let d = temp_dir("ftp-done");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "ftp://127.0.0.1:1/readme.txt".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
            item.seg.clear();
        }
        *e.live
            .received
            .lock()
            .unwrap()
            .entry(id.to_string())
            .or_insert(0) = 379;
        e.live
            .finished_segments
            .lock()
            .unwrap()
            .entry(id.to_string())
            .or_default()
            .insert(0);
        e.tick();
        let item = e.store.find(id).unwrap();
        assert_eq!(item.state, DownloadState::Completed);
        assert_eq!(item.total_size, 379);
        assert_eq!(item.received(), 379);
        std::fs::remove_dir_all(d).ok();
    }

    // ─────────────────────── R2-03: engine+bridge RPC surface ───────────────────────

    /// RED/GREEN: rename file+folder on disk, store must agree live AND after a reload,
    /// and unknown ids / active items are refused explicitly.
    #[test]
    fn a_rename_moves_the_file_and_updates_the_store() {
        let d = temp_dir("rename");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/old.bin".into(),
                file_name: "old.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        // a real file + a real part file on disk
        let old_final = dl.join("old.bin");
        std::fs::write(&old_final, b"payload").unwrap();
        std::fs::write(dl.join("old.bin.a72s0"), b"part").unwrap();
        let rx = e.events.subscribe();
        let new_folder = d.join("renamed");
        e.move_rename(id, Some(new_folder.to_str().unwrap()), Some("new name.bin"))
            .unwrap();
        // disk: old paths gone, new paths carry the same bytes
        assert!(!old_final.exists());
        assert!(!dl.join("old.bin.a72s0").exists());
        let new_final = new_folder.join("new name.bin");
        assert_eq!(std::fs::read(&new_final).unwrap(), b"payload");
        assert_eq!(
            std::fs::read(new_folder.join("new name.bin.a72s0")).unwrap(),
            b"part"
        );
        // the store agrees (live + persisted reload) and the event names the new path
        let item = e.store.find(id).unwrap();
        assert_eq!(item.file_name, "new name.bin");
        // canonicalize both sides: on Windows the engine stores the verbatim form
        // (\\?\C:\Users\runneradmin\...) while the test's own path is the 8.3 short
        // name (C:\Users\RUNNER~1\...). Same directory, two spellings.
        let want_folder = std::fs::canonicalize(&new_folder).expect("canonical new folder");
        assert_eq!(std::path::Path::new(&item.folder), want_folder.as_path());
        // the file itself too: full_path() carries the canonical folder, so the
        // expected value has to be canonical or this compares two spellings again.
        let want_final = std::fs::canonicalize(&new_final).expect("canonical new file");
        assert_eq!(item.full_path(), want_final);
        let reloaded = Store::new(&d);
        let it2 = reloaded.items().iter().find(|i| i.id == id).unwrap();
        assert_eq!(it2.file_name, "new name.bin");
        match rx.try_recv() {
            Ok(AppEvent::ItemMoved { id: ev_id, path }) => {
                assert_eq!(ev_id, id.to_string());
                assert_eq!(std::path::Path::new(&path), want_final.as_path());
            }
            other => panic!("expected ItemMoved, got {other:?}"),
        }
        // honest errors: unknown id, active item, empty folder, bad name
        let err = e
            .move_rename(Uuid::new_v4(), Some(new_folder.to_str().unwrap()), None)
            .unwrap_err();
        assert!(err.contains("unknown item"), "{err}");
        // R5-TR-C (item 23) NOTE: an ACTIVE item's NAME-only rename no longer errors —
        // it queues pending_name (test pinned separately below). The active refusal
        // that remains is a FOLDER change:
        e.store.find_mut(id).unwrap().state = DownloadState::Downloading;
        let err = e
            .move_rename(id, Some(d.join("another").to_str().unwrap()), None)
            .unwrap_err();
        assert!(err.contains("pause the download before moving"), "{err}");
        e.store.find_mut(id).unwrap().state = DownloadState::Paused;
        assert!(e.move_rename(id, Some("   "), None).is_err());
        assert!(e.move_rename(id, None, Some("  ")).is_err());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn an_item_queue_round_trips_and_persists() {
        let d = temp_dir("queue");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/f.bin".into(),
                file_name: "f.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        // the default settings carry exactly the Main queue: an unknown name is refused BY NAME
        let err = e.set_item_queue(id, "Nope").unwrap_err();
        assert!(
            err.contains("unknown queue") && err.contains("Main"),
            "{err}"
        );
        e.settings.queues.push(crate::models::QueueConfig {
            id: String::new(),
            name: "Slow".into(),
            ..Default::default()
        });
        e.set_item_queue(id, "Slow").unwrap();
        assert_eq!(e.store.find(id).unwrap().queue, "Slow");
        let reloaded = Store::new(&d);
        assert_eq!(reloaded.items()[0].queue, "Slow");
        // empty and over-long names refused; unknown item refused
        assert!(e.set_item_queue(id, "   ").is_err());
        assert!(e.set_item_queue(id, &"x".repeat(65)).is_err());
        assert!(e.set_item_queue(Uuid::new_v4(), "Slow").is_err());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn an_item_meta_round_trips_and_persists() {
        let d = temp_dir("meta");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/f.bin".into(),
                file_name: "f.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        e.set_item_meta(id, Some("  my description  "), Some(250_000))
            .unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(item.description, "my description");
        assert_eq!(item.limit_bps, 250_000);
        // a negative limit is refused; 0 = unlimited; None leaves fields untouched
        assert!(e.set_item_meta(id, None, Some(-1)).is_err());
        e.set_item_meta(id, None, Some(0)).unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(item.description, "my description");
        assert_eq!(item.limit_bps, 0);
        assert!(e.set_item_meta(Uuid::new_v4(), Some("x"), None).is_err());
        // the write really persisted
        drop(e);
        let reloaded = Store::new(&d);
        let it = reloaded.items().iter().find(|i| i.id == id).unwrap();
        assert_eq!(it.description, "my description");
        assert_eq!(it.limit_bps, 0);
        // old downloads.json without the new fields still loads (serde defaults)
        let json = serde_json::json!([{ "id": uuid::Uuid::new_v4().to_string(), "url": "https://x.test/legacy.bin" }]);
        let legacy: Vec<DownloadItem> = serde_json::from_value(json).unwrap();
        assert_eq!(legacy[0].limit_bps, 0);
        assert_eq!(legacy[0].description, "");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn add_with_meta_carries_description_queue_limit() {
        let d = temp_dir("add-meta");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/f.bin".into(),
                file_name: "f.bin".into(),
                description: "note".into(),
                queue: "Main".into(),
                user: "user1".into(),
                password_storage: "secret".into(),
                limit_bps: 102_400,
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(item.description, "note");
        assert_eq!(item.user, "user1");
        assert_eq!(item.password_storage, "secret");
        assert_eq!(item.queue, "Main");
        assert_eq!(item.limit_bps, 102_400);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn reset_settings_returns_to_defaults() {
        let d = temp_dir("reset");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/f.bin".into(),
                file_name: "f.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        // mutate + save, so the reset has something real to roll back
        e.settings.language = "ar".into();
        e.settings.max_segments = 32;
        e.settings.save(&d).unwrap();
        // set_speed_limit: settings round-trip with the honest bps→kbps conversion
        e.set_speed_limit(true, 512_000).unwrap();
        assert!(e.settings.speed_limit_enabled);
        assert_eq!(e.settings.speed_limit_kbps, 500);
        e.set_speed_limit(false, 0).unwrap();
        assert!(!e.settings.speed_limit_enabled && e.settings.speed_limit_kbps == 0);
        assert!(e.set_speed_limit(true, -1).is_err());
        e.reset_settings().unwrap();
        assert_eq!(e.settings.language, "en");
        assert_eq!(e.settings.max_segments, 8);
        assert!(!e.settings.speed_limit_enabled);
        assert!(
            !e.settings.downloads_dir.is_empty(),
            "ensure_defaults keeps a real downloads dir"
        );
        // downloads.json untouched by the reset
        assert_eq!(e.store.items().len(), 1);
        assert_eq!(e.store.items()[0].id, id);
        let reloaded = Store::new(&d);
        assert_eq!(reloaded.items().len(), 1);
        // settings.json was really re-written with the defaults
        let s2 = AppSettings::load(&d, false);
        assert_eq!(s2.language, "en");
        assert_eq!(s2.max_segments, 8);
        std::fs::remove_dir_all(d).ok();
    }
    // ── R3 transfer tests (each one failed before its fix — red/green) ──────

    use crate::models::DuplicatePolicy;

    /// A loopback HTTP fixture: the handler answers every request; it records the
    /// hit count so tests can prove the wire was really touched.
    struct HttpFixture {
        port: u16,
        hits: Arc<AtomicU64>,
        stop: Arc<Mutex<bool>>,
    }

    /// The shared in-process HTTP fixture handler signature (status, headers, body).
    type FixtureHandler = Arc<dyn Fn(&str) -> (u16, Vec<(String, String)>, Vec<u8>) + Send + Sync>;

    impl HttpFixture {
        fn start(handler: FixtureHandler) -> Self {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let hits = Arc::new(AtomicU64::new(0));
            let stop = Arc::new(Mutex::new(false));
            let (hits2, stop2) = (hits.clone(), stop.clone());
            listener.set_nonblocking(true).unwrap();
            std::thread::spawn(move || loop {
                if *stop2.lock().unwrap() {
                    break;
                }
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let (hits3, handler3) = (hits2.clone(), handler.clone());
                        std::thread::spawn(move || {
                            use std::io::{BufRead, BufReader, Write as _};
                            // one request per connection: "Connection: close" is
                            // declared, so the socket drops right after the response
                            // and clients see EOF instead of hanging forever
                            let mut reader = BufReader::new(stream.try_clone().unwrap());
                            let mut line = String::new();
                            if reader.read_line(&mut line).is_err() || line.is_empty() {
                                return;
                            }
                            let req = line.trim_end().to_string();
                            loop {
                                let mut h = String::new();
                                if reader.read_line(&mut h).is_err() {
                                    return;
                                }
                                if h.trim_end().is_empty() {
                                    break;
                                }
                            }
                            hits3.fetch_add(1, Ordering::SeqCst);
                            let (status, headers, body) = handler3(&req);
                            let reason = match status {
                                206 => "Partial Content",
                                401 => "Unauthorized",
                                404 => "Not Found",
                                _ => "OK",
                            };
                            let mut head = format!("HTTP/1.1 {status} {reason}\r\n");
                            for (k, v) in &headers {
                                head.push_str(&format!("{k}: {v}\r\n"));
                            }
                            if !headers
                                .iter()
                                .any(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                            {
                                head.push_str(&format!("Content-Length: {}\r\n", body.len()));
                            }
                            head.push_str("Connection: close\r\n\r\n");
                            let mut s = stream;
                            let _ = s.write_all(head.as_bytes());
                            let _ = s.write_all(&body);
                        });
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    Err(_) => break,
                }
            });
            Self { port, hits, stop }
        }

        fn url(&self, path: &str) -> String {
            format!("http://127.0.0.1:{}{}", self.port, path)
        }

        fn hit_count(&self) -> u64 {
            self.hits.load(Ordering::SeqCst)
        }
    }

    impl Drop for HttpFixture {
        fn drop(&mut self) {
            *self.stop.lock().unwrap() = true;
        }
    }

    fn wait_until(mut pred: impl FnMut() -> bool) -> bool {
        // each poll drives one engine tick — the same pump the real host loop runs —
        // so worker counters fold into items exactly like production
        for _ in 0..400 {
            if pred() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        pred()
    }

    #[test]
    fn duplicate_policy_ask_refuses_and_resume_reuses_the_record() {
        let d = temp_dir("dup-ask");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload {
            url: "https://cdn.example.test/video/movie.mp4".into(),
            auto_start: false,
            dup_policy: Some(DuplicatePolicy::Allow),
            ..Default::default()
        };
        let first = e.add(nd.clone()).unwrap();
        // ask: an explicit, structured refusal — never a silent second record
        nd.dup_policy = Some(DuplicatePolicy::Ask);
        let err = e.add(nd.clone()).unwrap_err();
        assert!(err.starts_with("duplicate-ask:"), "{err}");
        // resume: the existing record is returned, not duplicated
        nd.dup_policy = Some(DuplicatePolicy::Resume);
        let second = e.add(nd).unwrap();
        assert_eq!(first, second);
        assert_eq!(e.list().len(), 1);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn duplicate_policy_numbered_picks_a_free_variant_and_allow_stores_both() {
        let d = temp_dir("dup-numbered");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload {
            url: "https://cdn.example.test/video/movie.mp4".into(),
            file_name: "movie.mp4".into(),
            auto_start: false,
            dup_policy: Some(DuplicatePolicy::Numbered),
            ..Default::default()
        };
        e.add(nd.clone()).unwrap();
        let id2 = e.add(nd.clone()).unwrap();
        let item2 = e.store.find(id2).unwrap();
        assert_eq!(
            item2.file_name, "movie(1).mp4",
            "numbered policy picked a fresh variant"
        );
        // allow: two records share the URL on purpose
        nd.dup_policy = Some(DuplicatePolicy::Allow);
        let id3 = e.add(nd).unwrap();
        assert_ne!(id2, id3);
        assert_eq!(
            e.list()
                .iter()
                .filter(|i| i.url.ends_with("movie.mp4"))
                .count(),
            3
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn the_content_type_guard_refuses_to_save_a_web_page_with_zero_bytes() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![("Content-Type".into(), "text/html; charset=utf-8".into())],
                b"<html><body>page</body></html>".to_vec(),
            )
        }));
        let d = temp_dir("ct-guard");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: f.url("/page"),
            file_name: "page.bin".into(),
            ..Default::default()
        };
        let id = e.add(nd).unwrap(); // auto_start = true → start() runs the guard
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert!(
            item.error.contains("content-type guard"),
            "honest refusal expected, got: {}",
            item.error
        );
        let path = item.full_path();
        assert!(!path.exists(), "zero bytes were written");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn the_disk_guard_refuses_when_the_floor_would_not_fit() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![("Content-Type".into(), "application/octet-stream".into())],
                vec![0xABu8; 4096],
            )
        }));
        let d = temp_dir("disk-guard");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.min_free_mb = u64::MAX / (1024 * 1024); // no volume carries this
        let nd = NewDownload {
            url: f.url("/f.bin"),
            file_name: "f.bin".into(),
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert!(item.error.contains("disk guard"), "got: {}", item.error);
        std::fs::remove_dir_all(d).ok();
    }

    /// A Digest-requiring loopback fixture: every request without a valid-looking
    /// Digest Authorization header gets 401 + a challenge; one carrying
    /// `Digest username="alice" ... response="..."` gets the payload.
    fn start_digest_fixture() -> (String, u16) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let auth_hits = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(Mutex::new(false));
        let (auth2, stop2) = (auth_hits.clone(), stop.clone());
        listener.set_nonblocking(true).unwrap();
        std::thread::spawn(move || loop {
            if *stop2.lock().unwrap() {
                break;
            }
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let auth3 = auth2.clone();
                    std::thread::spawn(move || {
                        use std::io::{BufRead, BufReader, Write as _};
                        // one request per connection then close: the pump needs EOF
                        let mut reader = BufReader::new(stream.try_clone().unwrap());
                        {
                            let mut line = String::new();
                            if reader.read_line(&mut line).is_err() || line.is_empty() {
                                return;
                            }
                            let mut auth = String::new();
                            loop {
                                let mut h = String::new();
                                if reader.read_line(&mut h).is_err() {
                                    return;
                                }
                                let h = h.trim_end();
                                if h.is_empty() {
                                    break;
                                }
                                if let Some((_, v)) = h.split_once(':') {
                                    if h.trim_start()
                                        .to_ascii_lowercase()
                                        .starts_with("authorization:")
                                    {
                                        auth = v.trim().to_string();
                                    }
                                }
                            }
                            let authorized = auth.starts_with("Digest ")
                                && auth.contains("username=\"alice\"")
                                && auth.contains("response=\"");
                            if authorized {
                                auth3.fetch_add(1, Ordering::SeqCst);
                            }
                            let mut s = stream.try_clone().unwrap();
                            if authorized {
                                let body = vec![0x5Au8; 2048];
                                let _ = s.write_all(
                                    format!("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes(),
                                );
                                let _ = s.write_all(&body);
                            } else {
                                let _ = s.write_all(
                                    b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"a72-realm\", nonce=\"n7788\", qop=\"auth\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                );
                            }
                            // socket drops here: EOF after the declared body
                        }
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(_) => break,
            }
        });
        (format!("http://127.0.0.1:{port}/digest.bin"), port)
    }

    #[test]
    fn a_digest_challenge_is_answered_with_the_items_credentials() {
        // red/green: before the Digest wiring this download failed with HTTP 401.
        let (url, _port) = start_digest_fixture();
        let d = temp_dir("digest");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url,
            file_name: "digest.bin".into(),
            user: "alice".into(),
            password_storage: "wonderland".into(),
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed || i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn without_credentials_a_401_fails_honestly_instead_of_retrying_blind() {
        let (url, _port) = start_digest_fixture();
        let d = temp_dir("digest-noauth");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url,
            file_name: "noauth.bin".into(),
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert!(
            item.error.contains("401") && item.error.contains("no credentials"),
            "got: {}",
            item.error
        );
        std::fs::remove_dir_all(d).ok();
    }

    // ── R4-TR8 (AR-25): credential_resolver at the engine call site ─────────

    /// A Basic-requiring loopback fixture (the item-credentials seam): every request
    /// whose Authorization header does not carry the expected `Basic <b64>` value gets
    /// 401 + `WWW-Authenticate: Basic realm="a72"`; a matching one gets the payload.
    /// The check is a `contains` match over EVERY Authorization header line: when the
    /// URL carries userinfo, reqwest 0.12 itself adds a Basic value from the URL
    /// (async_impl/request.rs extract_authority) next to the engine's explicit header,
    /// and hyper may emit or join repeated headers — only the engine-resolved value
    /// authorizes. Returns the URL and the count of authorized hits.
    fn start_basic_fixture(expected: String) -> (String, Arc<AtomicU64>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let auth_hits = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(Mutex::new(false));
        let (auth2, stop2) = (auth_hits.clone(), stop.clone());
        listener.set_nonblocking(true).unwrap();
        let expected2 = expected.clone();
        std::thread::spawn(move || loop {
            if *stop2.lock().unwrap() {
                break;
            }
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let auth3 = auth2.clone();
                    let expected3 = expected2.clone();
                    std::thread::spawn(move || {
                        use std::io::{BufRead, BufReader, Write as _};
                        // one request per connection then close: the pump needs EOF
                        let mut reader = BufReader::new(stream.try_clone().unwrap());
                        {
                            let mut line = String::new();
                            if reader.read_line(&mut line).is_err() || line.is_empty() {
                                return;
                            }
                            let mut auth = String::new();
                            loop {
                                let mut h = String::new();
                                if reader.read_line(&mut h).is_err() {
                                    return;
                                }
                                let h = h.trim_end();
                                if h.is_empty() {
                                    break;
                                }
                                if let Some((_, v)) = h.split_once(':') {
                                    if h.trim_start()
                                        .to_ascii_lowercase()
                                        .starts_with("authorization:")
                                    {
                                        if !auth.is_empty() {
                                            auth.push_str(", ");
                                        }
                                        auth.push_str(v.trim());
                                    }
                                }
                            }
                            let authorized = auth.contains(&expected3);
                            if authorized {
                                auth3.fetch_add(1, Ordering::SeqCst);
                            }
                            let mut s = stream.try_clone().unwrap();
                            if authorized {
                                let body = vec![0x5Bu8; 2048];
                                let _ = s.write_all(
                                    format!("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes(),
                                );
                                let _ = s.write_all(&body);
                            } else {
                                let _ = s.write_all(
                                    b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"a72\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                );
                            }
                            // socket drops here: EOF after the declared body
                        }
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(_) => break,
            }
        });
        (format!("http://127.0.0.1:{port}/basic.bin"), auth_hits)
    }

    /// A Digest-challenging fixture that only a Digest response naming `want_user`
    /// authorizes. Basic values (including reqwest's own URL-userinfo Basic) can never
    /// satisfy it, so a completion proves the engine's credential_resolver produced the
    /// credentials for the Digest answer. Matching is `contains` across every
    /// Authorization line for the same repeated-header reason as start_basic_fixture.
    fn start_digest_user_fixture(want_user: &'static str) -> (String, Arc<AtomicU64>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let auth_hits = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(Mutex::new(false));
        let (auth2, stop2) = (auth_hits.clone(), stop.clone());
        listener.set_nonblocking(true).unwrap();
        std::thread::spawn(move || loop {
            if *stop2.lock().unwrap() {
                break;
            }
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let auth3 = auth2.clone();
                    std::thread::spawn(move || {
                        use std::io::{BufRead, BufReader, Write as _};
                        let mut reader = BufReader::new(stream.try_clone().unwrap());
                        {
                            let mut line = String::new();
                            if reader.read_line(&mut line).is_err() || line.is_empty() {
                                return;
                            }
                            let mut auth = String::new();
                            loop {
                                let mut h = String::new();
                                if reader.read_line(&mut h).is_err() {
                                    return;
                                }
                                let h = h.trim_end();
                                if h.is_empty() {
                                    break;
                                }
                                if let Some((_, v)) = h.split_once(':') {
                                    if h.trim_start()
                                        .to_ascii_lowercase()
                                        .starts_with("authorization:")
                                    {
                                        if !auth.is_empty() {
                                            auth.push_str(", ");
                                        }
                                        auth.push_str(v.trim());
                                    }
                                }
                            }
                            let authorized = auth.contains("Digest ")
                                && auth.contains(&format!("username=\"{want_user}\""))
                                && auth.contains("response=\"");
                            if authorized {
                                auth3.fetch_add(1, Ordering::SeqCst);
                            }
                            let mut s = stream.try_clone().unwrap();
                            if authorized {
                                let body = vec![0x5Cu8; 2048];
                                let _ = s.write_all(
                                    format!("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes(),
                                );
                                let _ = s.write_all(&body);
                            } else {
                                let _ = s.write_all(
                                    b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"a72-realm\", nonce=\"n7788\", qop=\"auth\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                );
                            }
                        }
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(_) => break,
            }
        });
        (format!("http://127.0.0.1:{port}/userinfo.bin"), auth_hits)
    }

    /// (1) URL userinfo → resolver supplies the credentials at the call site. The
    /// fixture accepts ONLY a Digest response naming the userinfo user, so reqwest's
    /// own URL-userinfo Basic (auto-added on the wire) can never authorize alone —
    /// completing proves the resolver's userinfo branch fed the engine's 401 handler.
    #[test]
    fn url_userinfo_credentials_are_resolved_by_the_engine_at_the_401_seam() {
        let (base, hits) = start_digest_user_fixture("u1");
        let url = base.replacen("http://", "http://u1:p1@", 1);
        let d = temp_dir("cred-userinfo");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url,
            file_name: "userinfo.bin".into(),
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed || i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        assert!(
            hits.load(Ordering::SeqCst) >= 1,
            "the resolver's userinfo credentials answered the Digest challenge"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// (2) netrc in the data dir → resolver supplies the credentials. The resolver's
    /// documented convention is `<data_dir>/netrc` (credential_resolver.rs) — no
    /// ~/.netrc read and no env override exists, so none is invented here.
    #[test]
    fn netrc_in_the_data_dir_supplies_credentials_at_the_401_seam() {
        let (url, hits) = start_basic_fixture(crate::http_transport::b64_basic("carol", "cpw"));
        let d = temp_dir("cred-netrc");
        std::fs::write(
            d.join("netrc"),
            "machine other.host login x password y\nmachine 127.0.0.1 login carol password cpw\n",
        )
        .unwrap();
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url,
            file_name: "netrc.bin".into(),
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed || i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        assert!(
            hits.load(Ordering::SeqCst) >= 1,
            "the netrc credentials answered the Basic challenge"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// (3) precedence: item credentials win over URL userinfo. The fixture accepts only
    /// the ITEM's user:password; the userinfo pair in the URL (and reqwest's own
    /// auto-Basic from it) must lose to the explicit item creds at the resolver seam.
    #[test]
    fn item_credentials_win_over_url_userinfo_at_the_resolver_seam() {
        let (base, hits) =
            start_basic_fixture(crate::http_transport::b64_basic("itemuser", "itempass"));
        let url = base.replacen("http://", "http://u1:p1@", 1);
        let d = temp_dir("cred-item-wins");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url,
            file_name: "item-wins.bin".into(),
            user: "itemuser".into(),
            password_storage: "itempass".into(),
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed || i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        assert!(
            hits.load(Ordering::SeqCst) >= 1,
            "the item credentials reached the server"
        );
        std::fs::remove_dir_all(d).ok();
    }

    // (4) no credentials anywhere → the honest 401 surfaces unchanged: covered by
    // without_credentials_a_401_fails_honestly_instead_of_retrying_blind above — the
    // resolver finds nothing (empty settings, no netrc, no userinfo) and the engine
    // still fails with "401 ... no credentials".

    #[test]
    fn mirrors_failover_serves_from_the_mirror_when_the_primary_is_dead() {
        let mirror = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![("Content-Type".into(), "application/octet-stream".into())],
                vec![0x77u8; 8192],
            )
        }));
        let d = temp_dir("mirror");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: "http://127.0.0.1:1/dead.bin".into(),
            mirrors: vec![mirror.url("/live.bin")],
            file_name: "dead.bin".into(),
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed || i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        assert_eq!(item.total_size, 8192);
        assert!(mirror.hit_count() >= 1, "the mirror actually served");
        std::fs::remove_dir_all(d).ok();
    }

    /// A loopback HTTP/1.1 server that answers HEAD with the file's shape and GET with a
    /// real 206 for the requested range. It counts every GET, so a test can prove which
    /// sources actually served bytes instead of assuming it.
    fn range_fixture(body: Vec<u8>) -> (String, std::sync::Arc<std::sync::atomic::AtomicU64>) {
        use std::io::{BufRead, BufReader, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let gets = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let counter = gets.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let mut range: Option<String> = None;
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).is_err() || header.trim_end().is_empty() {
                        break;
                    }
                    let lower = header.to_ascii_lowercase();
                    if let Some(rest) = lower.strip_prefix("range:") {
                        range = Some(rest.trim().to_string());
                    }
                }
                let mut stream = stream;
                let head_only = line.starts_with("HEAD");
                let (start, end) = match range.as_deref().and_then(|r| r.split('=').nth(1)) {
                    Some(spec) => {
                        let (a, b) = spec.split_once('-').unwrap_or(("0", "0"));
                        let start: usize = a.trim().parse().unwrap_or(0);
                        let end: usize = b.trim().parse().unwrap_or(0);
                        (start, end.min(body.len().saturating_sub(1)))
                    }
                    None => (0, body.len().saturating_sub(1)),
                };
                let slice = &body[start..=end];
                if head_only {
                    let _ = stream.write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                            body.len()
                        )
                        .as_bytes(),
                    );
                } else {
                    counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let _ = stream.write_all(
                        format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {start}-{end}/{}\r\nAccept-Ranges: bytes\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                            slice.len(),
                            body.len()
                        )
                        .as_bytes(),
                    );
                    let _ = stream.write_all(slice);
                }
            }
        });
        (format!("http://127.0.0.1:{port}/f.bin"), gets)
    }

    /// Two mirrors proven to be the same file are used at the same time: segments are dealt
    /// out across them instead of every segment walking one ladder. The primary stays live
    /// as the reference the mirrors are measured against, and nothing here is asserted from
    /// assumption — the fixture counts the GETs that actually arrived.
    #[test]
    fn two_proven_mirrors_serve_one_file_at_the_same_time() {
        let body: Vec<u8> = (0..400_000u32).map(|i| (i % 251) as u8).collect();
        let (primary, primary_hits) = range_fixture(body.clone());
        let (mirror_a, hits_a) = range_fixture(body.clone());
        let (mirror_b, hits_b) = range_fixture(body.clone());
        let d = temp_dir("mirrors-simultaneous");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload::default();
        let (mirror_a_url, mirror_b_url) = (mirror_a.clone(), mirror_b.clone());
        nd.url = primary;
        nd.mirrors = vec![mirror_a, mirror_b];
        nd.file_name = "same.bin".into();
        nd.segments_planned = 4;
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed || i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        let landed = std::path::PathBuf::from(&item.folder).join(&item.file_name);
        let written = std::fs::read(&landed).unwrap_or_else(|e| panic!("{landed:?}: {e}"));
        assert_eq!(
            written, body,
            "the assembled file is the file all sources served"
        );
        assert!(
            hits_a.load(std::sync::atomic::Ordering::SeqCst) >= 1
                && hits_b.load(std::sync::atomic::Ordering::SeqCst) >= 1,
            "both mirrors served part of it: a={} b={} primary={}",
            hits_a.load(std::sync::atomic::Ordering::SeqCst),
            hits_b.load(std::sync::atomic::Ordering::SeqCst),
            primary_hits.load(std::sync::atomic::Ordering::SeqCst)
        );
        // the record is the workers' own: both proven mirrors are named, and the item is
        // not marked unverified because they were proven to be the same file
        let mut used = item.sources_used.clone();
        used.sort();
        let mut want = vec![mirror_a_url, mirror_b_url];
        want.sort();
        assert_eq!(used, want, "exactly the two proven mirrors are named");
        assert!(!item.unverified_single);
        std::fs::remove_dir_all(d).ok();
    }

    /// With no original to compare against and no expected hash, a mirror is a plain
    /// single source: the item completes from it, and it is MARKED unverified on the item
    /// instead of looking like a proven mirror after the fact.
    #[test]
    fn an_unprovable_mirror_is_a_single_source_and_the_item_says_so() {
        let body = vec![0x5Au8; 40_000];
        let (mirror, _hits) = range_fixture(body.clone());
        let d = temp_dir("mirrors-unverified");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: "http://127.0.0.1:1/dead.bin".into(),
            mirrors: vec![mirror.clone()],
            file_name: "dead.bin".into(),
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed || i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        assert!(
            item.unverified_single,
            "the item must say the source could not be proven"
        );
        assert_eq!(
            item.sources_used,
            vec![mirror],
            "the one source that served"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// A page that lists a link to the file, and the file itself. The address the item was
    /// added with is gone (404), so the only way this download can finish is the re-resolve:
    /// the page is read, the link whose filename matches is picked, and the item continues
    /// from it — once, not on every retry.
    #[test]
    fn an_expired_address_is_re_resolved_from_the_page_it_started_on() {
        use std::io::{BufRead, BufReader, Write as _};
        let body: Vec<u8> = (0..120_000u32).map(|i| (i % 251) as u8).collect();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let served = body.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let mut range: Option<String> = None;
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).is_err() || header.trim_end().is_empty() {
                        break;
                    }
                    let lower = header.to_ascii_lowercase();
                    if let Some(rest) = lower.strip_prefix("range:") {
                        range = Some(rest.trim().to_string());
                    }
                }
                let mut stream = stream;
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                if path.starts_with("/page.html") {
                    let page =
                        "<html><body><a href=\"/real.bin\">download</a></body></html>".to_string();
                    let _ = stream.write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            page.len(),
                            page
                        )
                        .as_bytes(),
                    );
                    continue;
                }
                if !path.starts_with("/real.bin") {
                    let _ = stream.write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    continue;
                }
                if line.starts_with("HEAD") {
                    let _ = stream.write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                            served.len()
                        )
                        .as_bytes(),
                    );
                    continue;
                }
                let (start, end) = match range.as_deref().and_then(|r| r.split('=').nth(1)) {
                    Some(spec) => {
                        let (a, b) = spec.split_once('-').unwrap_or(("0", "0"));
                        let start: usize = a.trim().parse().unwrap_or(0);
                        let end: usize = b.trim().parse().unwrap_or(0);
                        (start, end.min(served.len().saturating_sub(1)))
                    }
                    None => (0, served.len().saturating_sub(1)),
                };
                let slice = &served[start..=end];
                let _ = stream.write_all(
                    format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {start}-{end}/{}\r\nAccept-Ranges: bytes\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                        slice.len(),
                        served.len()
                    )
                    .as_bytes(),
                );
                let _ = stream.write_all(slice);
            }
        });
        let origin = format!("http://127.0.0.1:{port}");
        let d = temp_dir("dead-link-refresh");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: format!("{origin}/dead.bin?token=OLD"),
            referer: format!("{origin}/page.html"),
            file_name: "real.bin".into(),
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed || i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        assert_eq!(
            item.url,
            format!("{origin}/real.bin"),
            "the item continues from the link the page offered"
        );
        assert!(item.refresh_attempted, "the re-resolve is recorded");
        assert!(!item.needs_refresh);
        let landed = std::path::PathBuf::from(&item.folder).join(&item.file_name);
        let written = std::fs::read(&landed).unwrap_or_else(|e| panic!("{landed:?}: {e}"));
        assert_eq!(written, body, "the file is the one the page pointed at");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_sidecar_checksum_next_to_the_link_is_adopted_automatically() {
        let payload = vec![0x42u8; 2048];
        let sha = crate::integrity::sha256_hex(&payload);
        let sha_expected = sha.clone();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write as _};
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).is_err() || h.trim_end().is_empty() {
                        break;
                    }
                }
                let mut s = stream;
                if line.contains("/file.zip.sha256") {
                    let _ = s.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\n",
                    );
                    let _ = s.write_all(format!("{sha}  file.zip\n").as_bytes());
                } else if line.contains("/file.zip") {
                    let _ = s.write_all(
                        format!("HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", payload.len()).as_bytes(),
                    );
                    let _ = s.write_all(&payload);
                } else {
                    let _ = s.write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                }
            }
        });
        let d = temp_dir("sidecar");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload {
            url: format!("http://127.0.0.1:{port}/file.zip"),
            file_name: "file.zip".into(),
            ..Default::default()
        };
        nd.auto_start = false; // the search runs at START time now, not at add() time
        let id = e.add(nd).unwrap();
        assert_eq!(
            e.store.find(id).unwrap().expected_hash,
            "",
            "add() must not spend the caller's time on the sidecar search"
        );
        e.start(id).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed || i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        assert_eq!(
            item.expected_hash, sha_expected,
            "the sidecar hash was adopted at start and the bytes verified against it"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn the_sidecar_search_cannot_stall_the_add_or_the_download() {
        // The property is a GATE, not a clock: this host takes the sidecar request and holds
        // it open until the test opens the gate. No wall-clock assertion anywhere.
        //   - if the search runs inside add(), add() blocks on the gate and the hit counter
        //     is non-zero the moment it returns;
        //   - if the search runs at start(), add() returns with zero sidecar requests and the
        //     download still finishes while the host is holding the request.
        let payload = vec![0x5au8; 4096];
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let gate = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
        let gate_srv = gate.clone();
        let hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let hits_srv = hits.clone();
        // One thread per connection: the sidecar connection parks on the gate, and the probe
        // and the pump must still be served while it is parked.
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let gate_one = gate_srv.clone();
                let hits_one = hits_srv.clone();
                let body = payload.clone();
                std::thread::spawn(move || {
                    use std::io::{BufRead, BufReader, Write as _};
                    let mut s = stream;
                    let mut reader = BufReader::new(s.try_clone().unwrap());
                    let mut line = String::new();
                    if reader.read_line(&mut line).is_err() {
                        return;
                    }
                    loop {
                        let mut h = String::new();
                        if reader.read_line(&mut h).is_err() || h.trim_end().is_empty() {
                            break;
                        }
                    }
                    let is_sidecar = [".sha256", ".sha512", ".sha1", "SHA256SUMS"]
                        .iter()
                        .any(|p| line.contains(p));
                    if is_sidecar {
                        hits_one.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        let (lock, cv) = &*gate_one;
                        let mut open = lock.lock().unwrap();
                        while !*open {
                            open = cv.wait(open).unwrap();
                        }
                        let _ = s.write_all(
                            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        );
                    } else {
                        let _ = s.write_all(
                            format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                body.len()
                            )
                            .as_bytes(),
                        );
                        let _ = s.write_all(&body);
                    }
                });
            }
        });
        let d = temp_dir("sidecar-gate");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload {
            url: format!("http://127.0.0.1:{port}/gate.bin"),
            file_name: "gate.bin".into(),
            ..Default::default()
        };
        nd.auto_start = false;
        let id = e.add(nd).unwrap();
        assert_eq!(
            hits.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "add() contacted the sidecar paths while the host was holding them: the search must not run in the add path"
        );
        // The budget itself is pinned at compile time next to the constant (see the
        // `const _` assert there), so raising it cannot pass this test by editing a number.
        e.start(id).unwrap();
        assert!(
            wait_until(|| {
                e.tick();
                e.store
                    .find(id)
                    .map(|i| {
                        i.state == DownloadState::Completed || i.state == DownloadState::Failed
                    })
                    .unwrap_or(false)
            }),
            "the download never finished while the host held the sidecar request open"
        );
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        assert_eq!(item.total_size, 4096);
        assert_eq!(
            item.expected_hash, "",
            "a request the host never answered must not produce a hash"
        );
        assert!(
            item.sidecar_searched,
            "the item must remember that the search ran, so a resume does not ask again"
        );
        // once per item, not once per start: a second start must not reach the host again
        let hits_before_resume = hits.load(std::sync::atomic::Ordering::SeqCst);
        e.start(id).unwrap();
        assert_eq!(
            hits.load(std::sync::atomic::Ordering::SeqCst),
            hits_before_resume,
            "a second start asked the sidecar paths again: the search is not once-per-item"
        );
        // release the held socket
        {
            let (lock, cv) = &*gate;
            *lock.lock().unwrap() = true;
            cv.notify_all();
        }
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_soft_header_checksum_is_adopted_when_the_caller_gave_none() {
        let payload = vec![0x33u8; 1024];
        let sha = crate::integrity::sha256_hex(&payload);
        let sha_expected = sha.clone();
        let f = HttpFixture::start(Arc::new(move |_req| {
            (
                200,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("X-Checksum-SHA256".into(), sha.clone()),
                ],
                payload.clone(),
            )
        }));
        let d = temp_dir("hdr-checksum");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: f.url("/f"),
            file_name: "f.bin".into(),
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed || i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        assert_eq!(
            item.expected_hash, sha_expected,
            "the header checksum was adopted and the hash verified"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn tags_search_and_setters_work_on_live_items() {
        let d = temp_dir("tags-search");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: "https://cdn.example.test/video/a.mp4".into(),
            file_name: "a.mp4".into(),
            auto_start: false,
            ..Default::default()
        };
        let id1 = e.add(nd).unwrap();
        let nd2 = NewDownload {
            url: "https://cdn.example.test/docs/b.pdf".into(),
            file_name: "b.pdf".into(),
            category: "Documents".into(),
            auto_start: false,
            ..Default::default()
        };
        let id2 = e.add(nd2).unwrap();
        e.set_item_tags(id1, &["work".into(), "مهم".into()])
            .unwrap();
        e.set_item_tags(id2, &["manual".into()]).unwrap();
        // text search hits url/name/description, case-insensitive
        let by_text = e.search_items(&ListQuery {
            text: Some("B.PDF".into()),
            ..Default::default()
        });
        assert_eq!(by_text.len(), 1);
        assert_eq!(by_text[0].id, id2);
        // tag search
        let by_tag = e.search_items(&ListQuery {
            tag: Some("مهم".into()),
            ..Default::default()
        });
        assert_eq!(by_tag.len(), 1);
        assert_eq!(by_tag[0].id, id1);
        // category search
        let by_cat = e.search_items(&ListQuery {
            category: Some("Documents".into()),
            ..Default::default()
        });
        assert_eq!(by_cat.len(), 1);
        // size range: unknown size (-1) never matches a positive window
        let by_size = e.search_items(&ListQuery {
            min_size: Some(0),
            max_size: Some(100),
            ..Default::default()
        });
        assert!(by_size.is_empty());
        // state search + setters validation
        e.set_item_category(id2, "Video").unwrap();
        assert!(e.set_item_category(id2, "Nope").is_err());
        assert!(e.set_item_proxy(id2, "gopher://bad").is_err());
        e.set_item_proxy(id2, "socks5://127.0.0.1:9050").unwrap();
        assert_eq!(e.store.find(id2).unwrap().proxy, "socks5://127.0.0.1:9050");
        e.set_item_proxy(id2, "").unwrap();
        assert_eq!(e.store.find(id2).unwrap().proxy, "");
        assert!(e.set_item_tags(id1, &["x".repeat(49)]).is_err());
        // session stats count the real store
        let stats = e.session_stats();
        let total: usize = stats["itemsByState"]
            .as_object()
            .unwrap()
            .values()
            .map(|v| v.as_u64().unwrap() as usize)
            .sum();
        assert_eq!(total, 2);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn set_url_mid_flight_redirects_the_next_start_to_the_new_url() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![("Content-Type".into(), "application/octet-stream".into())],
                vec![0x11u8; 4096],
            )
        }));
        let d = temp_dir("set-url");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: "http://127.0.0.1:1/dead.bin".into(),
            file_name: "dead.bin".into(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        e.set_item_url(id, &f.url("/live.bin")).unwrap();
        e.start(id).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed || i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        assert!(f.hit_count() >= 1, "the new URL actually served");
        std::fs::remove_dir_all(d).ok();
    }

    /// R8 (owner defect #4): a POISONED stats map must not break statsGet. The
    /// map is poisoned by a panicked holder, then session_stats must still
    /// return real numbers (before the recovery this panicked on every call).
    #[test]
    fn statsget_survives_a_poisoned_stats_map_and_still_returns_real_numbers() {
        let d = temp_dir("poison-stats");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://h.test/poison.bin".into(),
                file_name: "poison.bin".into(),
                ..Default::default()
            })
            .unwrap();
        e.store.find_mut(id).unwrap().state = DownloadState::Completed;
        // real session bytes flow in BEFORE the poison (through the same
        // counter path a worker uses — hold the lock via a clone, insert, release)
        {
            let mut map = e.live.received.lock().unwrap();
            map.insert(id.to_string(), 4096);
        }
        // poison live.received: panic while holding the lock
        let recv = e.live.received.clone();
        let _ = std::thread::spawn(move || {
            let _g = recv.lock().unwrap();
            panic!("deliberate poison");
        })
        .join();
        assert!(
            e.live.received.is_poisoned(),
            "the test must actually poison the map"
        );
        let stats = e.session_stats();
        assert_eq!(
            stats.get("sessionReceivedBytes").and_then(|v| v.as_i64()),
            Some(4096),
            "statsGet must return the real measured numbers despite the poison"
        );
        assert_eq!(
            stats
                .get("itemsByState")
                .and_then(|v| v.get("completed"))
                .and_then(|v| v.as_i64()),
            Some(1),
            "the real per-state counter survives the poison too"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// R8 (audit D-13 + D-15): the crash-restart scenario. The store checkpoint
    /// claims 8192 bytes but the disk only holds 4096 (the power cut happened
    /// between the write and the fsync of an OLDER checkpoint). The restart must
    /// clamp the resume offset to the REAL file length and finish with zero
    /// zero-holes — before the clamp this assembled a run of zeros mid-file.
    #[test]
    fn resume_after_a_hard_restart_clamps_to_disk_and_completes_without_a_zero_hole() {
        let total = 16384usize;
        let pattern = move |i: usize| (i % 251) as u8;
        let f = HttpFixture::start(Arc::new(move |req| {
            let range = req
                .split("\r\n")
                .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                .and_then(|l| l.split(':').nth(1))
                .map(|s| s.trim().to_string());
            let (status, start, end) = match range {
                Some(r) if r.starts_with("bytes=") => {
                    let spec = &r[6..];
                    let mut it = spec.splitn(2, '-');
                    let a: usize = it.next().unwrap_or("").trim().parse().unwrap_or(0);
                    let b: usize = it
                        .next()
                        .unwrap_or("")
                        .trim()
                        .parse()
                        .unwrap_or(total - 1)
                        .min(total - 1);
                    (206u16, a, b)
                }
                _ => (200u16, 0, total - 1),
            };
            let body: Vec<u8> = (start..=end).map(pattern as fn(usize) -> u8).collect();
            let headers = vec![
                ("Content-Type".into(), "application/octet-stream".into()),
                ("Accept-Ranges".into(), "bytes".into()),
                (
                    "Content-Range".into(),
                    format!("bytes {start}-{end}/{total}"),
                ),
            ];
            (status, headers, body)
        }));
        let d = temp_dir("crash-clamp");
        // inside the engine's confined downloads root (the assemble guard's rule)
        let folder = d.join("Downloads");
        std::fs::create_dir_all(&folder).unwrap();
        let url = format!("http://127.0.0.1:{}/big.bin", f.port);
        let id = uuid::Uuid::new_v4();
        // the crashed state: store says 8192 done, disk holds 4096 real bytes
        let part = folder.join("big.bin.a72s0");
        std::fs::write(
            &part,
            (0..4096usize)
                .map(pattern as fn(usize) -> u8)
                .collect::<Vec<u8>>(),
        )
        .unwrap();
        let item = serde_json::json!({
            "id": id.to_string(),
            "url": url,
            "file_name": "big.bin",
            "folder": folder.display().to_string(),
            "state": "Paused",
            "total_size": total,
            "segments_planned": 1,
            "seg": [ { "index": 0, "start": 0, "end": total - 1, "received": 8192, "done": false } ],
        });
        std::fs::write(
            d.join("downloads.json"),
            serde_json::to_vec(&json_vec(item)).unwrap(),
        )
        .unwrap();

        // the restart
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.start(id).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            let _ = e.tick();
            let done = e.list().iter().any(|it| {
                it.id == id && matches!(it.state, crate::models::DownloadState::Completed)
            });
            if done || std::time::Instant::now() > deadline {
                let it = e.list().iter().find(|it| it.id == id).cloned();
                assert!(done, "the restart never completed in time; item={:?} err={:?} seg={:?} part_exists={}",
                    it.as_ref().map(|i| (i.state, i.error.clone(), i.received())),
                    it.as_ref().map(|i| i.error.clone()),
                    it.as_ref().map(|i| i.seg.iter().map(|s| (s.start, s.end, s.received, s.done)).collect::<Vec<_>>()),
                    part.exists());
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let final_path = folder.join("big.bin");
        let bytes = std::fs::read(&final_path).unwrap();
        assert_eq!(bytes.len(), total, "the assembled size must be exact");
        for (i, b) in bytes.iter().enumerate() {
            assert_eq!(
                *b,
                pattern(i),
                "byte {i} deviates — a zero-hole or stale byte survived"
            );
        }
        std::fs::remove_dir_all(d).ok();
    }

    /// R8-G live finding (red-before-green): the headless CLI resumes an interrupted
    /// download by calling `add()` with DuplicatePolicy::Resume + auto_start. The old
    /// code returned the existing item WITHOUT arming a worker — a crash-leftover
    /// "Downloading" item sat at 0 B/s forever while the CLI polled (observed live
    /// against a throttled server: `0 B/32.0 MB | 0 B/s` until timeout). The
    /// duplicate resume must re-arm the worker exactly like rpc resume (= start()).
    #[test]
    fn duplicate_resume_with_auto_start_rearms_a_crash_leftover_and_completes() {
        let total = 16384usize;
        let pattern = move |i: usize| (i % 251) as u8;
        let f = HttpFixture::start(Arc::new(move |req| {
            let range = req
                .split("\r\n")
                .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                .and_then(|l| l.split(':').nth(1))
                .map(|s| s.trim().to_string());
            let (status, start, end) = match range {
                Some(r) if r.starts_with("bytes=") => {
                    let spec = &r[6..];
                    let mut it = spec.splitn(2, '-');
                    let a: usize = it.next().unwrap_or("").trim().parse().unwrap_or(0);
                    let b: usize = it
                        .next()
                        .unwrap_or("")
                        .trim()
                        .parse()
                        .unwrap_or(total - 1)
                        .min(total - 1);
                    (206u16, a, b)
                }
                _ => (200u16, 0, total - 1),
            };
            let body: Vec<u8> = (start..=end).map(pattern as fn(usize) -> u8).collect();
            let headers = vec![
                ("Content-Type".into(), "application/octet-stream".into()),
                ("Accept-Ranges".into(), "bytes".into()),
                (
                    "Content-Range".into(),
                    format!("bytes {start}-{end}/{total}"),
                ),
            ];
            (status, headers, body)
        }));
        let d = temp_dir("dup-resume-rearm");
        let folder = d.join("Downloads");
        std::fs::create_dir_all(&folder).unwrap();
        let url = format!("http://127.0.0.1:{}/big.bin", f.port);
        let id = uuid::Uuid::new_v4();
        // the crash leftover: a killed process left state Downloading, the store
        // claims 8192 received, the disk holds 4096 real bytes
        let part = folder.join("big.bin.a72s0");
        std::fs::write(
            &part,
            (0..4096usize)
                .map(pattern as fn(usize) -> u8)
                .collect::<Vec<u8>>(),
        )
        .unwrap();
        let item = serde_json::json!({
            "id": id.to_string(),
            "url": url.clone(),
            "file_name": "big.bin",
            "folder": folder.display().to_string(),
            "state": "Downloading",
            "total_size": total,
            "segments_planned": 1,
            "seg": [ { "index": 0, "start": 0, "end": total - 1, "received": 8192, "done": false } ],
        });
        std::fs::write(
            d.join("downloads.json"),
            serde_json::to_vec(&json_vec(item)).unwrap(),
        )
        .unwrap();

        // THE CLI PATH: add() with dup_policy Resume + auto_start — not start().
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url,
            folder: folder.display().to_string(),
            auto_start: true,
            dup_policy: Some(crate::models::DuplicatePolicy::Resume),
            ..Default::default()
        };
        let reused = e.add(nd).unwrap();
        assert_eq!(reused, id, "the resume policy must reuse the existing item");

        // and the worker must actually RUN: the item completes on its own
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            let _ = e.tick();
            let done = e.list().iter().any(|it| {
                it.id == id && matches!(it.state, crate::models::DownloadState::Completed)
            });
            if done || std::time::Instant::now() > deadline {
                let it = e.list().iter().find(|it| it.id == id).cloned();
                assert!(
                    done,
                    "add(Resume)+auto_start never re-armed the worker; item={:?} seg={:?}",
                    it.as_ref().map(|i| (i.state, i.error.clone())),
                    it.as_ref().map(|i| i
                        .seg
                        .iter()
                        .map(|s| (s.start, s.end, s.received, s.done))
                        .collect::<Vec<_>>()),
                );
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let bytes = std::fs::read(folder.join("big.bin")).unwrap();
        assert_eq!(bytes.len(), total, "the assembled size must be exact");
        for (i, b) in bytes.iter().enumerate() {
            assert_eq!(*b, pattern(i), "byte {i} deviates");
        }
        std::fs::remove_dir_all(d).ok();
    }

    /// R7-2 (AR-22) e2e red-before-green: an .m3u8 URL handed to add() must run
    /// the LIVE hls_job (playlist → segments → assembled .ts), not save the
    /// playlist text as a file (the R8-G live finding: the headless CLI
    /// "completed" a 127-byte .m3u8 text file and called it a download).
    #[test]
    fn an_m3u8_add_runs_the_hls_job_and_assembles_the_media() {
        let seg_total = 2048usize;
        let f = HttpFixture::start(Arc::new(move |req| {
            let path = req
                .split("\r\n")
                .next()
                .unwrap_or("")
                .split(' ')
                .nth(1)
                .unwrap_or("")
                .to_string();
            if path.contains("video.m3u8") {
                let body = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4.0,\nseg0.ts\n#EXTINF:4.0,\nseg1.ts\n#EXTINF:4.0,\nseg2.ts\n#EXT-X-ENDLIST\n";
                return (
                    200u16,
                    vec![(
                        "Content-Type".into(),
                        "application/vnd.apple.mpegurl".into(),
                    )],
                    body.as_bytes().to_vec(),
                );
            }
            // seg0.ts / seg1.ts / seg2.ts — segment k carries a distinct pattern
            let which = path
                .trim_start_matches('/')
                .trim_end_matches(".ts")
                .trim_start_matches("seg")
                .parse::<usize>()
                .unwrap_or(usize::MAX);
            if which <= 2 {
                let body: Vec<u8> = (0..seg_total)
                    .map(|i| ((i + 1000 * which) % 251) as u8)
                    .collect();
                return (
                    200u16,
                    vec![("Content-Type".into(), "video/mp2t".into())],
                    body,
                );
            }
            (404u16, vec![], b"no such segment".to_vec())
        }));
        let d = temp_dir("hls-add-e2e");
        let folder = d.join("Downloads");
        std::fs::create_dir_all(&folder).unwrap();
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: format!("http://127.0.0.1:{}/video.m3u8", f.port),
            folder: folder.display().to_string(),
            auto_start: true,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            let _ = e.tick();
            let done = e.list().iter().any(|it| {
                it.id == id && matches!(it.state, crate::models::DownloadState::Completed)
            });
            if done || std::time::Instant::now() > deadline {
                let it = e.list().iter().find(|it| it.id == id).cloned();
                assert!(
                    done,
                    "the m3u8 add never completed; item={:?} err={:?}",
                    it.as_ref().map(|i| (i.state, i.file_name.clone())),
                    it.as_ref().map(|i| i.error.clone()),
                );
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let binding = e.list();
        let it = binding.iter().find(|it| it.id == id).unwrap();
        assert_eq!(
            it.file_name, "video.ts",
            "the assembled media must not masquerade as a .m3u8 text file"
        );
        let bytes = std::fs::read(folder.join("video.ts")).unwrap();
        let mut expected: Vec<u8> = Vec::with_capacity(3 * seg_total);
        for k in 0..3 {
            expected.extend((0..seg_total).map(|i| ((i + 1000 * k) % 251) as u8));
        }
        assert_eq!(
            bytes, expected,
            "the assembled .ts must be the exact segment concatenation"
        );
        assert_eq!(it.total_size, expected.len() as i64);
        std::fs::remove_dir_all(d).ok();
    }

    /// R7-2 (AR-22) named refusals: a segment the server answers with 404 must
    /// FAIL THE ITEM with the segment index named — never silently append the
    /// 404 HTML page into the media (the honesty rule, measured on the e2e path).
    #[test]
    fn an_hls_segment_404_is_a_named_failure_not_silent_garbage() {
        let f = HttpFixture::start(Arc::new(move |req| {
            let path = req
                .split("\r\n")
                .next()
                .unwrap_or("")
                .split(' ')
                .nth(1)
                .unwrap_or("")
                .to_string();
            if path.contains("video.m3u8") {
                let body =
                    "#EXTM3U\n#EXTINF:4.0,\nseg0.ts\n#EXTINF:4.0,\nseg1.ts\n#EXT-X-ENDLIST\n";
                return (
                    200u16,
                    vec![(
                        "Content-Type".into(),
                        "application/vnd.apple.mpegurl".into(),
                    )],
                    body.as_bytes().to_vec(),
                );
            }
            if path.contains("seg0.ts") {
                return (
                    200u16,
                    vec![("Content-Type".into(), "video/mp2t".into())],
                    vec![7u8; 512],
                );
            }
            (404u16, vec![], b"no such segment".to_vec())
        }));
        let d = temp_dir("hls-404-named");
        let folder = d.join("Downloads");
        std::fs::create_dir_all(&folder).unwrap();
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: format!("http://127.0.0.1:{}/video.m3u8", f.port),
            folder: folder.display().to_string(),
            auto_start: true,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            let _ = e.tick();
            let failed = e
                .list()
                .iter()
                .any(|it| it.id == id && matches!(it.state, crate::models::DownloadState::Failed));
            if failed || std::time::Instant::now() > deadline {
                let it = e.list().iter().find(|it| it.id == id).cloned();
                assert!(
                    failed,
                    "the 404 segment never surfaced as a failure; item={:?}",
                    it.as_ref().map(|i| (i.state, i.error.clone())),
                );
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let binding = e.list();
        let it = binding.iter().find(|it| it.id == id).unwrap();
        assert!(
            it.error.contains("segment 1") && it.error.contains("HTTP error"),
            "the refusal must name the failing segment and the HTTP status: {}",
            it.error
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// R8 (audit D-15): a server that cuts the connection mid-stream. The first
    /// request declares Content-Length 12288 but sends only 4096 bytes and EOFs;
    /// the engine surfaces the failure, and the next attempt (a whole, Range-aware
    /// server) finishes the file byte-exact — no stale bytes, no zero hole.
    #[test]
    fn a_server_cut_mid_stream_leaves_bytes_that_the_resume_finishes_exactly() {
        use std::sync::atomic::AtomicUsize;
        let total = 12288usize;
        let pattern = move |i: usize| (i % 253) as u8;
        let hits = Arc::new(AtomicUsize::new(0));
        let hits2 = hits.clone();
        let f = HttpFixture::start(Arc::new(move |req| {
            let hit = hits2.fetch_add(1, Ordering::SeqCst);
            let range = req
                .split("\r\n")
                .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                .and_then(|l| l.split(':').nth(1))
                .map(|s| s.trim().to_string());
            let (status, start_i, end_i) = match range {
                Some(r) if r.starts_with("bytes=") => {
                    let spec = &r[6..];
                    let mut it = spec.splitn(2, '-');
                    let a: usize = it.next().unwrap_or("").trim().parse().unwrap_or(0);
                    let b: usize = it
                        .next()
                        .unwrap_or("")
                        .trim()
                        .parse()
                        .unwrap_or(total - 1)
                        .min(total - 1);
                    (206u16, a, b)
                }
                _ => (200u16, 0, total - 1),
            };
            // the FIRST full request lies with Content-Length and cuts at 4096;
            // every later request (and any Range request) is honest and whole.
            if hit == 0 && status == 200 {
                let body: Vec<u8> = (0..4096usize).map(pattern as fn(usize) -> u8).collect();
                return (
                    200u16,
                    vec![
                        ("Content-Type".into(), "application/octet-stream".into()),
                        ("Content-Length".into(), format!("{total}")),
                    ],
                    body,
                );
            }
            let body: Vec<u8> = (start_i..=end_i).map(pattern as fn(usize) -> u8).collect();
            (
                status,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("Accept-Ranges".into(), "bytes".into()),
                    (
                        "Content-Range".into(),
                        format!("bytes {start_i}-{end_i}/{total}"),
                    ),
                ],
                body,
            )
        }));
        let d = temp_dir("mid-cut");
        let folder = d.join("Downloads");
        std::fs::create_dir_all(&folder).unwrap();
        let url = format!("http://127.0.0.1:{}/cut.bin", f.port);
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: url.clone(),
                file_name: "cut.bin".into(),
                folder: folder.display().to_string(),
                ..Default::default()
            })
            .unwrap();
        e.start(id).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            let _ = e.tick();
            let done = e.list().iter().any(|it| {
                it.id == id && matches!(it.state, crate::models::DownloadState::Completed)
            });
            if done || std::time::Instant::now() > deadline {
                assert!(
                    done,
                    "the recovery never completed; state={:?}",
                    e.list()
                        .iter()
                        .find(|it| it.id == id)
                        .map(|i| (i.state, i.error.clone()))
                );
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        // the cut really happened (more than one request reached the server)
        assert!(
            hits.load(Ordering::SeqCst) >= 2,
            "the cut must have forced a follow-up request"
        );
        let bytes = std::fs::read(folder.join("cut.bin")).unwrap();
        assert_eq!(bytes.len(), total, "assembled size must be exact");
        for (i, b) in bytes.iter().enumerate() {
            assert_eq!(*b, pattern(i), "byte {i} deviates after the recovery");
        }
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_checkpoint_resume_carries_the_received_bytes_instead_of_restarting() {
        // a slow server so the pause lands mid-transfer
        let payload: Arc<Vec<u8>> = Arc::new((0..65536u32).map(|i| (i % 251) as u8).collect());
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let payload2 = payload.clone();
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write as _};
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let mut range = String::new();
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).is_err() || h.trim_end().is_empty() {
                        break;
                    }
                    if h.to_ascii_lowercase().starts_with("range:") {
                        range = h.trim_end().to_string();
                    }
                }
                let mut s = stream;
                let p = payload2.clone();
                if let Some(spec) = range.to_ascii_lowercase().strip_prefix("range: bytes=") {
                    let start: u64 = spec
                        .split_once('-')
                        .map(|(a, _)| a.parse().unwrap_or(0))
                        .unwrap_or(0);
                    let slice = &p[start as usize..];
                    let head = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        start,
                        p.len() - 1,
                        p.len(),
                        slice.len()
                    );
                    let _ = s.write_all(head.as_bytes());
                    // trickle: 2KB per 20ms so the pause lands mid-transfer
                    for chunk in slice.chunks(2048) {
                        if s.write_all(chunk).is_err() {
                            break;
                        }
                        let _ = s.flush();
                        std::thread::sleep(Duration::from_millis(20));
                    }
                } else {
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        p.len()
                    );
                    let _ = s.write_all(head.as_bytes());
                    for chunk in p.chunks(2048) {
                        if s.write_all(chunk).is_err() {
                            break;
                        }
                        let _ = s.flush();
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
            }
        });
        let d = temp_dir("checkpoint");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: format!("http://127.0.0.1:{port}/big.bin"),
            file_name: "big.bin".into(),
            segments_planned: 1,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        // wait until real bytes landed
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.received() > 4096)
                .unwrap_or(false)
        }));
        e.pause(id).unwrap();
        std::thread::sleep(Duration::from_millis(600));
        let carried = e.store.find(id).unwrap().received();
        assert!(carried > 4096, "expected real carried bytes, got {carried}");
        // red/green: before the checkpoint fix the resume re-planned from zero
        e.resume(id).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed || i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        let final_bytes = std::fs::read(item.full_path()).unwrap();
        assert_eq!(final_bytes.len(), payload.len());
        assert_eq!(
            final_bytes, *payload,
            "the assembled file matches the source byte-for-byte"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn removing_with_files_sweeps_the_empty_folders_it_left_behind() {
        let d = temp_dir("sweep");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.downloads_dir = d.join("Downloads").to_string_lossy().into_owned();
        std::fs::create_dir_all(&e.settings.downloads_dir).unwrap();
        let downloads_root = std::path::PathBuf::from(&e.settings.downloads_dir);
        let nested = downloads_root.join("Video").join("2026");
        std::fs::create_dir_all(&nested).unwrap();
        let nd = NewDownload {
            url: "https://x.test/a.mp4".into(),
            file_name: "a.mp4".into(),
            folder: nested.to_string_lossy().into_owned(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        std::fs::write(nested.join("a.mp4"), b"z").unwrap();
        e.remove(id, true).unwrap();
        assert!(!nested.exists(), "the empty leaf folder was swept");
        assert!(
            !nested.parent().unwrap().exists(),
            "the emptied parent was swept too"
        );
        assert!(downloads_root.exists(), "the downloads root is never swept");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn settings_migration_and_multi_level_categories_hold_at_boot() {
        let d = temp_dir("boot-mig");
        std::fs::write(
            d.join("settings.json"),
            r#"{"language":"en","downloads_dir":"REPLACE"}"#,
        )
        .unwrap();
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        assert_eq!(
            e.settings.schema_version,
            crate::settings::SETTINGS_SCHEMA_VERSION
        );
        // a child category derives its save root from the parent chain
        e.settings.categories.push(crate::models::Category {
            id: String::new(),
            name: "Series".into(),
            folder: "Series".into(),
            extensions: vec![],
            site_pattern: String::new(),
            parent: "Video".into(),
        });
        let nd = NewDownload {
            url: "https://cdn.example.test/video/ep1.mkv".into(),
            category: "Series".into(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        let item = e.store.find(id).unwrap();
        assert!(
            item.folder.contains("Video") && item.folder.contains("Series"),
            "the save root follows the parent chain: {}",
            item.folder
        );
        std::fs::remove_dir_all(d).ok();
    }

    // ── R4 AR-26 (host limits at the planning seam) ─────────────────────────

    /// A window that provably contains the machine's LOCAL "now" (±60 min), all days,
    /// so scheduler seam tests are deterministic regardless of the host time zone.
    fn window_active_now(limit_kbps: i32) -> crate::scheduler::ScheduleWindow {
        use chrono::Timelike as _;
        let tz = chrono::Local::now().offset().local_minus_utc() / 60;
        let shifted = chrono::Utc::now() + chrono::Duration::minutes(tz as i64);
        let m = shifted.hour() * 60 + shifted.minute();
        let fmt = |v: u32| format!("{:02}:{:02}", v / 60, v % 60);
        crate::scheduler::ScheduleWindow {
            // start = now-60 (wrapping): a wrap makes it cross midnight, and the
            // scheduler's after-midnight side matches because ALL days are listed.
            start_hm: fmt((m + 1440 - 60) % 1440),
            end_hm: fmt((m + 60) % 1440),
            days: vec![0, 1, 2, 3, 4, 5, 6],
            speed_limit_kbps: limit_kbps,
        }
    }

    #[test]
    fn a_host_max_connections_of_one_plans_a_single_segment_for_a_multi_segment_file() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("Accept-Ranges".into(), "bytes".into()),
                ],
                vec![0x5Au8; 2 * 1024 * 1024], // 2 MiB: above the 1 MiB min-segment rule
            )
        }));
        let d = temp_dir("host-cap-one");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.host_limits = vec![crate::models::HostLimit {
            host: "127.0.0.1".into(),
            max_connections: 1,
            speed_limit_kbps: 0,
        }];
        let nd = NewDownload {
            url: f.url("/big.bin"),
            file_name: "big.bin".into(),
            segments_planned: 8,
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        e.start(id).unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.seg.len(),
            1,
            "the per-host connection cap clamps the plan AT the planning seam (was: 8)"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_host_absent_from_the_limits_table_keeps_the_normal_multi_segment_plan() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("Accept-Ranges".into(), "bytes".into()),
                ],
                vec![0x5Au8; 2 * 1024 * 1024],
            )
        }));
        let d = temp_dir("host-cap-absent");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        // no host_limits row at all: cap == 0 → exactly the old clamp-1..64 behavior
        let nd = NewDownload {
            url: f.url("/big.bin"),
            file_name: "big.bin".into(),
            segments_planned: 8,
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        e.start(id).unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(item.seg.len(), 8, "absent host row = unchanged planning");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn the_host_cap_matches_hosts_case_insensitively_and_after_a_trailing_dot() {
        use crate::host_limits;
        let settings = AppSettings {
            host_limits: vec![crate::models::HostLimit {
                host: "Files.Example.COM.".into(),
                max_connections: 2,
                speed_limit_kbps: 0,
            }],
            ..Default::default()
        };
        // exactly the expression the planning seam uses (host_of -> limit_for)
        assert_eq!(
            host_limits::host_of("https://files.example.com/big.bin")
                .and_then(|h| host_limits::HostLimits::from_settings(&settings).limit_for(&h))
                .map(|(mc, _)| mc as i64)
                .unwrap_or(0),
            2,
            "lowercase URL host matches the mixed-case row"
        );
        assert_eq!(
            host_limits::host_of("ftp://user:pass@Files.Example.COM./pub/file.bin")
                .and_then(|h| host_limits::HostLimits::from_settings(&settings).limit_for(&h))
                .map(|(mc, _)| mc as i64)
                .unwrap_or(0),
            2,
            "mixed-case + trailing-dot URL host also matches"
        );
        assert_eq!(
            host_limits::host_of("https://other.example.com/f.bin")
                .and_then(|h| host_limits::HostLimits::from_settings(&settings).limit_for(&h))
                .map(|(mc, _)| mc as i64)
                .unwrap_or(0),
            0,
            "another host = no cap"
        );
        assert_eq!(
            host_limits::host_of("magnet:?xt=urn:btih:08ada5a7a6183aae1e09d831df6748d566095a10")
                .and_then(|h| host_limits::HostLimits::from_settings(&settings).limit_for(&h))
                .map(|(mc, _)| mc as i64)
                .unwrap_or(0),
            0,
            "no host at all = no cap"
        );
    }

    #[test]
    fn an_open_ended_body_still_plans_one_segment_even_with_a_host_cap() {
        // raw listener (HttpFixture always adds Content-Length): a body with no
        // Content-Length at all → probe.length None → open-ended planning
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write as _};
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() || line.is_empty() {
                    continue;
                }
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).is_err() || h.trim_end().is_empty() {
                        break;
                    }
                }
                let mut s = stream;
                let _ = s.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                );
                let _ = s.write_all(&[0x33u8; 2048]);
            }
        });
        let d = temp_dir("host-cap-open-ended");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.host_limits = vec![crate::models::HostLimit {
            host: "127.0.0.1".into(),
            max_connections: 4,
            speed_limit_kbps: 0,
        }];
        let nd = NewDownload {
            url: format!("http://127.0.0.1:{port}/stream.bin"),
            file_name: "stream.bin".into(),
            segments_planned: 8,
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        e.start(id).unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.seg.len(),
            1,
            "open-ended bodies plan one segment even with a host cap"
        );
        std::fs::remove_dir_all(d).ok();
    }

    // ── R4 AR-13 (speed_limit_now consumption) ──────────────────────────────

    #[test]
    fn an_active_scheduler_window_caps_below_the_global_limit() {
        let mut s = AppSettings {
            speed_limit_enabled: true,
            speed_limit_kbps: 1000,
            scheduler_enabled: true,
            ..Default::default()
        };
        s.scheduler.windows = vec![window_active_now(128)];
        let tz = chrono::Local::now().offset().local_minus_utc() / 60;
        assert_eq!(
            effective_speed_kbps(0, &s, chrono::Utc::now(), tz),
            128,
            "min(window 128, global 1000) = the window wins"
        );
    }

    #[test]
    fn the_per_item_limit_wins_when_it_is_the_lowest_cap() {
        let mut s = AppSettings {
            speed_limit_enabled: true,
            speed_limit_kbps: 1000,
            scheduler_enabled: true,
            ..Default::default()
        };
        s.scheduler.windows = vec![window_active_now(128)];
        let tz = chrono::Local::now().offset().local_minus_utc() / 60;
        // 65536 bps → ceil(65536/1024) = 64 kbps — the lowest of {64, 128, 1000}
        assert_eq!(effective_speed_kbps(65_536, &s, chrono::Utc::now(), tz), 64);
        // ceil parity with the old seam: 250_000 bps → 245 kbps (not 244); with the
        // window raised to 512, the item cap is the lowest present cap {245, 512, 1000}
        s.scheduler.windows = vec![window_active_now(512)];
        assert_eq!(
            effective_speed_kbps(250_000, &s, chrono::Utc::now(), tz),
            245
        );
    }

    #[test]
    fn with_every_cap_disabled_the_helper_answers_unlimited_zero() {
        let s = AppSettings::default(); // scheduler_enabled defaults true but has no windows;
                                        // speed_limit_enabled false; item limit 0
        assert_eq!(
            effective_speed_kbps(0, &s, chrono::Utc::now(), 0),
            0,
            "no active cap = unlimited"
        );
    }

    #[test]
    fn a_zero_kbps_window_collapses_the_numeric_min_to_zero_the_pause_is_the_seams_gate() {
        let mut s = AppSettings {
            speed_limit_enabled: true,
            speed_limit_kbps: 1000,
            scheduler_enabled: true,
            ..Default::default()
        };
        s.scheduler.windows = vec![window_active_now(0)];
        let tz = chrono::Local::now().offset().local_minus_utc() / 60;
        assert_eq!(
            effective_speed_kbps(0, &s, chrono::Utc::now(), tz),
            0,
            "the 0 window collapses the numeric min to 0 — the SAME value as 'no cap'; \
             the pump would read 0 as UNLIMITED (segment_pump.rs:133), so this number \
             is not the pause"
        );
        assert!(
            scheduler_pause_active(&s, chrono::Utc::now(), tz),
            "the pause is real and lives in scheduler_pause_active (enforced at the seam)"
        );
    }

    #[test]
    fn scheduler_pause_tracks_a_midnight_crossing_zero_window_at_fixed_instants() {
        let mut s = AppSettings {
            scheduler_enabled: true,
            ..Default::default()
        };
        s.scheduler.windows = vec![crate::scheduler::ScheduleWindow {
            start_hm: "23:00".into(),
            end_hm: "06:00".into(),
            days: vec![1, 2], // Monday, Tuesday
            speed_limit_kbps: 0,
        }];
        use chrono::TimeZone as _;
        // Tuesday 2026-12-08 03:00 UTC, tz +0: after-midnight tail of Monday's window
        let tuesday_0300 = chrono::Utc.with_ymd_and_hms(2026, 12, 8, 3, 0, 0).unwrap();
        assert!(
            scheduler_pause_active(&s, tuesday_0300, 0),
            "0-window tail = paused"
        );
        // Monday 2026-12-07 23:30 UTC: the pre-midnight side
        let monday_2330 = chrono::Utc
            .with_ymd_and_hms(2026, 12, 7, 23, 30, 0)
            .unwrap();
        assert!(
            scheduler_pause_active(&s, monday_2330, 0),
            "0-window head = paused"
        );
        // Tuesday noon: outside the window → no pause
        let tuesday_noon = chrono::Utc.with_ymd_and_hms(2026, 12, 8, 12, 0, 0).unwrap();
        assert!(
            !scheduler_pause_active(&s, tuesday_noon, 0),
            "outside the 0-window = no pause"
        );
        // a NON-zero window at the same instant throttles, never pauses
        s.scheduler.windows[0].speed_limit_kbps = 128;
        assert!(
            !scheduler_pause_active(&s, monday_2330, 0),
            "128 kbps window ≠ pause"
        );
        // scheduler OFF with a 0-limit window: the window is unapplied → no pause
        s.scheduler.windows[0].speed_limit_kbps = 0;
        s.scheduler_enabled = false;
        assert!(
            !scheduler_pause_active(&s, monday_2330, 0),
            "scheduler_enabled=false → no pause"
        );
    }

    #[test]
    fn a_zero_window_wins_over_the_item_cap_for_the_pause_decision() {
        let mut s = AppSettings {
            scheduler_enabled: true,
            ..Default::default()
        };
        s.scheduler.windows = vec![window_active_now(0)];
        let tz = chrono::Local::now().offset().local_minus_utc() / 60;
        // the item is limited to 1000 kbps — the window still WINS the pause decision:
        // window 0 + item limit 1000 → a full pause, not a 1000 kbps run
        assert!(
            scheduler_pause_active(&s, chrono::Utc::now(), tz),
            "window 0 + item limit 1000 → still paused (window wins)"
        );
    }

    #[test]
    fn the_item_limit_conversion_never_panics_wraps_or_truncates() {
        let s = AppSettings::default(); // no scheduler windows; global cap off
                                        // i64::MAX: the old math panicked in debug (`attempt to add with overflow` at
                                        // the old :164, TR7-C probe D2) and wrapped silently in release — now honest
        assert_eq!(
            effective_speed_kbps(i64::MAX, &s, chrono::Utc::now(), 0),
            i32::MAX
        );
        // 4 TB/s: the old `as i32` truncated 3_906_250_000 kbps to a NEGATIVE i32 and
        // `.max(1)` turned it into 1 kbps (TR7-C probe D1) — now saturating
        assert_eq!(
            effective_speed_kbps(4_000_000_000_000, &s, chrono::Utc::now(), 0),
            i32::MAX
        );
        // exactly i32::MAX kbps in bps: representable, NOT flagged as saturated
        let exact_bps = (i32::MAX as i64) * 1024;
        assert_eq!(item_limit_kbps(exact_bps), (i32::MAX, false));
        // one single bps more saturates WITH the honest flag
        assert_eq!(item_limit_kbps(exact_bps + 1), (i32::MAX, true));
        // ordinary values unchanged (ceil parity with the old seam)
        assert_eq!(item_limit_kbps(250_000), (245, false));
        assert_eq!(item_limit_kbps(65_536), (64, false));
    }

    #[test]
    fn set_speed_limit_saturates_i64_max_honestly_instead_of_panicking() {
        let d = temp_dir("speed-sat");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        // R4-TR12 (TR7F-C residual): the OLD inline `((i64::MAX + 1023) / 1024) as i32`
        // in set_speed_limit PANICKED here in debug ("attempt to add with overflow").
        // Now the checked+saturating helper is reused — honest saturation, no panic.
        e.set_speed_limit(true, i64::MAX).unwrap();
        assert_eq!(
            e.settings.speed_limit_kbps,
            i32::MAX,
            "an unrepresentable bytes/sec cap saturates honestly at i32::MAX kbps"
        );
        assert!(e.settings.speed_limit_enabled);
        // ordinary values keep the exact ceil parity (512_000 B/s = 500 kbps)
        e.set_speed_limit(true, 512_000).unwrap();
        assert_eq!(e.settings.speed_limit_kbps, 500);
        // disabled ⇒ 0 regardless of the bytes value
        e.set_speed_limit(false, i64::MAX).unwrap();
        assert_eq!(e.settings.speed_limit_kbps, 0);
        assert!(!e.settings.speed_limit_enabled);
        // negative stays refused
        assert!(e.set_speed_limit(true, -1).is_err());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_scheduler_switch_off_leaves_the_window_unapplied() {
        let mut s = AppSettings {
            speed_limit_enabled: true,
            speed_limit_kbps: 1000,
            scheduler_enabled: false,
            ..Default::default()
        };
        s.scheduler.windows = vec![window_active_now(128)];
        assert_eq!(
            effective_speed_kbps(0, &s, chrono::Utc::now(), 0),
            1000,
            "scheduler_enabled=false → only the global cap participates"
        );
    }

    #[test]
    fn a_midnight_crossing_window_caps_at_a_fixed_instant() {
        let mut s = AppSettings {
            scheduler_enabled: true,
            ..Default::default()
        };
        s.scheduler.windows = vec![crate::scheduler::ScheduleWindow {
            start_hm: "23:00".into(),
            end_hm: "06:00".into(),
            days: vec![1, 2], // Monday, Tuesday
            speed_limit_kbps: 128,
        }];
        use chrono::TimeZone as _;
        // Tuesday 2026-12-08 03:00 UTC, tz +0: the after-midnight side of Monday's window
        let tuesday_0300 = chrono::Utc.with_ymd_and_hms(2026, 12, 8, 3, 0, 0).unwrap();
        assert_eq!(effective_speed_kbps(0, &s, tuesday_0300, 0), 128);
        // Monday 2026-12-07 23:30 UTC: the pre-midnight side of the same window
        let monday_2330 = chrono::Utc
            .with_ymd_and_hms(2026, 12, 7, 23, 30, 0)
            .unwrap();
        assert_eq!(effective_speed_kbps(0, &s, monday_2330, 0), 128);
        // Tuesday noon: outside the window → no active cap → 0
        let tuesday_noon = chrono::Utc.with_ymd_and_hms(2026, 12, 8, 12, 0, 0).unwrap();
        assert_eq!(effective_speed_kbps(0, &s, tuesday_noon, 0), 0);
    }

    #[test]
    fn the_start_seam_hands_the_scheduler_window_limit_to_the_workers() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![("Content-Type".into(), "application/octet-stream".into())],
                vec![0x11u8; 4096],
            )
        }));
        let d = temp_dir("scheduler-wiring");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.speed_limit_enabled = true;
        e.settings.speed_limit_kbps = 1000;
        e.settings.scheduler_enabled = true;
        e.settings.scheduler.windows = vec![window_active_now(128)];
        let nd = NewDownload {
            url: f.url("/w.bin"),
            file_name: "w.bin".into(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        e.start(id).unwrap();
        let handed = e
            .live
            .handed_speed_limit_kbps
            .lock()
            .unwrap()
            .get(&id.to_string())
            .copied()
            .unwrap_or(-1);
        assert_eq!(
            handed, 128,
            "the start seam must hand min(window 128, global 1000, item none) = 128 to the pump"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn an_active_zero_kbps_window_stops_new_work_and_the_window_wins_over_item_caps() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("Accept-Ranges".into(), "bytes".into()),
                ],
                vec![0x11u8; 8192],
            )
        }));
        let d = temp_dir("scheduler-pause");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.scheduler_enabled = true;
        e.settings.scheduler.windows = vec![window_active_now(0)];
        let nd = NewDownload {
            url: f.url("/p.bin"),
            file_name: "p.bin".into(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        // an item cap that would be 1000 kbps — the 0 window must still WIN (pause)
        e.set_item_meta(id, None, Some(1000 * 1024)).unwrap();
        e.start(id).unwrap();
        let paused = e
            .live
            .scheduler_paused_items
            .lock()
            .unwrap()
            .get(&id.to_string())
            .copied()
            .unwrap_or(false);
        assert!(
            paused,
            "the start seam must refuse to spawn workers under a 0 kbps window"
        );
        let handed = e
            .live
            .handed_speed_limit_kbps
            .lock()
            .unwrap()
            .get(&id.to_string())
            .copied();
        assert_eq!(
            handed, None,
            "nothing may be handed to any pump while paused — not even a stale value"
        );
        // wire truth: after the probe, not one worker request may leave
        let hits_at_pause = f.hit_count();
        std::thread::sleep(Duration::from_millis(600));
        assert_eq!(
            f.hit_count(),
            hits_at_pause,
            "zero worker requests may leave while the 0 kbps window holds"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn when_the_zero_window_lifts_the_next_start_proceeds_with_work() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("Accept-Ranges".into(), "bytes".into()),
                ],
                vec![0x11u8; 8192],
            )
        }));
        let d = temp_dir("scheduler-unpause");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.scheduler_enabled = true;
        e.settings.scheduler.windows = vec![window_active_now(0)];
        let nd = NewDownload {
            url: f.url("/p.bin"),
            file_name: "p.bin".into(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        e.start(id).unwrap(); // paused: no workers
        let paused_hits = f.hit_count();
        // window lifts: same window shape with a non-zero limit
        e.settings.scheduler.windows = vec![window_active_now(128)];
        e.start(id).unwrap(); // proceeds
        let unpaused = e
            .live
            .scheduler_paused_items
            .lock()
            .unwrap()
            .get(&id.to_string())
            .copied()
            .unwrap_or(true);
        assert!(
            !unpaused,
            "the lifted window must let the next start proceed"
        );
        let handed = e
            .live
            .handed_speed_limit_kbps
            .lock()
            .unwrap()
            .get(&id.to_string())
            .copied()
            .unwrap_or(-1);
        assert_eq!(
            handed, 128,
            "the lifted window hands its own cap (128), not the old 0-as-unlimited"
        );
        assert!(
            wait_until(|| f.hit_count() > paused_hits + 1),
            "worker requests must reach the wire once the window lifts (probe + worker(s))"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn with_the_scheduler_off_a_zero_window_is_no_pause_at_all() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("Accept-Ranges".into(), "bytes".into()),
                ],
                vec![0x11u8; 8192],
            )
        }));
        let d = temp_dir("scheduler-off-zero");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.scheduler_enabled = false;
        e.settings.scheduler.windows = vec![window_active_now(0)];
        let nd = NewDownload {
            url: f.url("/p.bin"),
            file_name: "p.bin".into(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        e.start(id).unwrap();
        let paused = e
            .live
            .scheduler_paused_items
            .lock()
            .unwrap()
            .get(&id.to_string())
            .copied()
            .unwrap_or(true);
        assert!(
            !paused,
            "scheduler_enabled=false → a 0-limit window pauses nothing"
        );
        let handed = e
            .live
            .handed_speed_limit_kbps
            .lock()
            .unwrap()
            .get(&id.to_string())
            .copied()
            .unwrap_or(-1);
        assert_eq!(
            handed, 0,
            "no cap participates → 0 handed (= pump-unlimited) and NO pause — contrast \
             the paused case, where nothing is handed at all"
        );
        assert!(
            wait_until(|| f.hit_count() >= 2),
            "work proceeds: probe + at least one worker request hit the wire"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_scheduled_pause_keeps_the_item_in_downloading_state_and_flows_nothing_until_manual_resume()
    {
        // R4-TR12 zombie-state pin: the start seam sets state = Downloading at
        // download_engine.rs:816 and only AFTER that consults the 0-window (the
        // pause branch at :908). So during an active 0-window an item wears
        // state = Downloading while NOTHING flows and no pump cap is handed —
        // scheduler_paused_items is the only observable that tells the truth.
        // Already-running workers are not stopped and there is NO auto-resume loop:
        // the pause lifts only on the next manual start/resume.
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("Accept-Ranges".into(), "bytes".into()),
                ],
                vec![0x11u8; 8192],
            )
        }));
        let d = temp_dir("scheduler-zombie");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.scheduler_enabled = true;
        e.settings.scheduler.windows = vec![window_active_now(0)];
        let nd = NewDownload {
            url: f.url("/z.bin"),
            file_name: "z.bin".into(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        e.start(id).unwrap();
        // THE ZOMBIE TRUTH: state = Downloading even though the pause refused to spawn
        let state = e
            .store
            .find(id)
            .map(|i| i.state)
            .unwrap_or(crate::models::DownloadState::Queued);
        assert_eq!(
            state,
            crate::models::DownloadState::Downloading,
            "during an active 0-window the item stays state=Downloading until a manual resume"
        );
        let paused = e
            .live
            .scheduler_paused_items
            .lock()
            .unwrap()
            .get(&id.to_string())
            .copied()
            .unwrap_or(false);
        assert!(
            paused,
            "scheduler_paused_items must be observable while the item wears state=Downloading"
        );
        let handed = e
            .live
            .handed_speed_limit_kbps
            .lock()
            .unwrap()
            .get(&id.to_string())
            .copied();
        assert_eq!(
            handed, None,
            "no pump cap handed while paused (nothing handed = nothing flowing)"
        );
        let hits_at_pause = f.hit_count();
        std::thread::sleep(Duration::from_millis(600));
        assert_eq!(
            f.hit_count(),
            hits_at_pause,
            "no bytes flow: zero worker requests reach the wire during the pause"
        );
        // still a zombie later — no auto-resume loop exists, only a manual start/resume
        let state2 = e
            .store
            .find(id)
            .map(|i| i.state)
            .unwrap_or(crate::models::DownloadState::Queued);
        assert_eq!(
            state2,
            crate::models::DownloadState::Downloading,
            "still Downloading with no auto-resume: the pause lifts only on the next start/resume"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn the_start_seam_records_an_honest_clamp_note_for_a_giant_item_limit() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![("Content-Type".into(), "application/octet-stream".into())],
                vec![0x11u8; 2048],
            )
        }));
        let d = temp_dir("clamp-note");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: f.url("/c.bin"),
            file_name: "c.bin".into(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        // set_item_meta refuses negatives only (download_engine.rs:1178-1181), so
        // i64::MAX reaches the seam — the old math panicked there in debug.
        e.set_item_meta(id, None, Some(i64::MAX)).unwrap();
        e.start(id).unwrap();
        let handed = e
            .live
            .handed_speed_limit_kbps
            .lock()
            .unwrap()
            .get(&id.to_string())
            .copied()
            .unwrap_or(0);
        assert_eq!(
            handed,
            i32::MAX,
            "i64::MAX bps must saturate to i32::MAX kbps, honestly"
        );
        let clamped = e
            .live
            .handed_speed_limit_clamped
            .lock()
            .unwrap()
            .get(&id.to_string())
            .copied()
            .unwrap_or(false);
        assert!(
            clamped,
            "the saturation must be recorded as an honest clamp note"
        );
        // a normal limit is NOT flagged
        e.set_item_meta(id, None, Some(65_536)).unwrap();
        e.start(id).unwrap();
        let clamped2 = e
            .live
            .handed_speed_limit_clamped
            .lock()
            .unwrap()
            .get(&id.to_string())
            .copied()
            .unwrap_or(true);
        assert!(!clamped2, "65_536 bps → 64 kbps fits an i32: no clamp note");
        std::fs::remove_dir_all(d).ok();
    }

    // ── R4-TR13 (XR6): the telemetry maps must be CLEANED at lifecycle exits ──

    #[test]
    fn removing_an_item_cleans_its_handed_and_scheduler_pause_telemetry() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![("Content-Type".into(), "application/octet-stream".into())],
                vec![0x11u8; 4096],
            )
        }));
        let d = temp_dir("remove-telemetry");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.scheduler_enabled = true;
        e.settings.scheduler.windows = vec![window_active_now(128)];
        let nd = NewDownload {
            url: f.url("/r.bin"),
            file_name: "r.bin".into(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        e.start(id).unwrap();
        // precondition: the start seam really handed telemetry for this item
        let key = id.to_string();
        assert!(
            e.live
                .handed_speed_limit_kbps
                .lock()
                .unwrap()
                .contains_key(&key),
            "start must hand a speed cap before removal is meaningful"
        );
        assert!(
            e.live
                .scheduler_paused_items
                .lock()
                .unwrap()
                .contains_key(&key),
            "start must record the (false) scheduler-pause flag before removal is meaningful"
        );
        assert!(
            e.live
                .handed_speed_limit_clamped
                .lock()
                .unwrap()
                .contains_key(&key),
            "start must record the clamp note before removal is meaningful"
        );
        e.remove(id, false).unwrap();
        assert!(
            !e.live
                .handed_speed_limit_kbps
                .lock()
                .unwrap()
                .contains_key(&key),
            "a removed item must not keep a handed speed cap in the telemetry map"
        );
        assert!(
            !e.live
                .handed_speed_limit_clamped
                .lock()
                .unwrap()
                .contains_key(&key),
            "a removed item must not keep a clamp note in the telemetry map"
        );
        assert!(
            !e.live
                .scheduler_paused_items
                .lock()
                .unwrap()
                .contains_key(&key),
            "a removed item must not keep a scheduler-pause flag in the telemetry map"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_manual_pause_cleans_the_scheduler_pause_and_handed_telemetry() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("Accept-Ranges".into(), "bytes".into()),
                ],
                vec![0x11u8; 8192],
            )
        }));
        let d = temp_dir("pause-telemetry");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.scheduler_enabled = true;
        e.settings.scheduler.windows = vec![window_active_now(0)];
        // item A: scheduler-paused zombie (state=Downloading, nothing flowing, flag=true)
        let mut nd = NewDownload {
            url: f.url("/za.bin"),
            file_name: "za.bin".into(),
            auto_start: false,
            ..Default::default()
        };
        let zombie = e.add(nd.clone()).unwrap();
        e.start(zombie).unwrap();
        assert!(
            *e.live
                .scheduler_paused_items
                .lock()
                .unwrap()
                .get(&zombie.to_string())
                .unwrap_or(&false),
            "precondition: the 0-window start must flag the item as scheduler-paused"
        );
        // item B: normally started, a real cap handed
        e.settings.scheduler.windows = vec![window_active_now(128)];
        nd.url = f.url("/nb.bin");
        nd.file_name = "nb.bin".into();
        let normal = e.add(nd).unwrap();
        e.start(normal).unwrap();
        let nkey = normal.to_string();
        assert_eq!(
            e.live
                .handed_speed_limit_kbps
                .lock()
                .unwrap()
                .get(&nkey)
                .copied(),
            Some(128),
            "precondition: item B must carry a handed cap"
        );
        // THE FIX: manual pause ends the scheduler-pause story — the zombie item now
        // wears the honest Paused state, so scheduler_paused_items must be CLEANED
        // (the documented choice: clean, not keep; a stale true would claim a
        // scheduler window governs an item the user paused themselves).
        e.pause(zombie).unwrap();
        assert_eq!(
            e.store.find(zombie).map(|i| i.state),
            Some(crate::models::DownloadState::Paused),
            "the zombie item becomes honestly Paused"
        );
        assert!(
            !e.live.scheduler_paused_items.lock().unwrap().contains_key(&zombie.to_string()),
            "manual pause must clean the scheduler-pause flag (no stale true after an honest Paused)"
        );
        e.pause(normal).unwrap();
        assert!(
            !e.live
                .handed_speed_limit_kbps
                .lock()
                .unwrap()
                .contains_key(&nkey),
            "manual pause must clean the handed cap of a running item"
        );
        assert!(
            !e.live
                .handed_speed_limit_clamped
                .lock()
                .unwrap()
                .contains_key(&nkey),
            "manual pause must clean the clamp note of a running item"
        );
        assert!(
            !e.live
                .scheduler_paused_items
                .lock()
                .unwrap()
                .contains_key(&nkey),
            "manual pause must clean the scheduler-pause flag of a running item"
        );
        std::fs::remove_dir_all(d).ok();
    }

    // ═══════════════════════ R5-TR-C (v2.10-R5) ═══════════════════════
    // Item 2 canonicalize · items 11+18 learning · AR-26 pump gate · item 13
    // loss_report · item 23 pending_name · AR-13 auto-resume · hash paths.

    // ── Item 2: canonicalize fail-closed ──────────────────────────────

    #[test]
    fn add_refuses_a_relative_folder_that_escapes_the_downloads_root() {
        let d = temp_dir("escape-add");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload {
            url: "https://x.test/a/f.bin".into(),
            file_name: "f.bin".into(),
            ..Default::default()
        };
        nd.folder = "../../a72-escaped-target".into(); // relative traversal
        nd.auto_start = false;
        let err = e.add(nd).unwrap_err();
        assert!(err.starts_with("path-escape:"), "{err}");
        assert!(err.contains("escapes the downloads root"), "{err}");
        // BOTH paths are named: the canonical root and the escaping folder
        assert!(
            err.contains(
                std::fs::canonicalize(&e.settings.downloads_dir)
                    .unwrap()
                    .to_str()
                    .unwrap()
            ),
            "{err}"
        );
        assert!(err.contains("a72-escaped-target"), "{err}");
        // nothing was added to the store by the refused add
        assert!(e.list().is_empty());
        std::fs::remove_dir_all(d).ok();
        // D-cwd: the guard refuses lexically BEFORE creating anything, so the escaping
        // folder is never made and the verdict no longer depends on the process cwd. The
        // cleanup stays for any tree that still creates-then-refuses.
        let escaped = std::env::temp_dir().join("a72-escaped-target");
        std::fs::remove_dir_all(escaped).ok();
    }

    #[test]
    fn move_rename_refuses_a_new_folder_escaping_the_root() {
        let d = temp_dir("escape-move");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/old.bin".into(),
                file_name: "old.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        let err = e
            .move_rename(id, Some("../a72-move-escape"), None)
            .unwrap_err();
        assert!(err.starts_with("path-escape:"), "{err}");
        assert!(err.contains("escapes the downloads root"), "{err}");
        // the item still lives where it was
        let want_dl = std::fs::canonicalize(&dl).expect("canonical dl");
        assert_eq!(
            std::path::Path::new(&e.store.find(id).unwrap().folder),
            want_dl.as_path()
        );
        std::fs::remove_dir_all(d.parent().unwrap().join("a72-move-escape")).ok();
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn assemble_fails_closed_when_the_final_path_escapes_the_root() {
        // the crafted name that survives NOTHING: it was written straight into the
        // store (old/crafted downloads.json rows never passed the sanitizer). The
        // assemble seam must still refuse it fail-closed, naming both paths.
        let d = temp_dir("escape-assemble");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let root = std::fs::canonicalize(&e.settings.downloads_dir).unwrap();
        let mut evil = DownloadItem {
            url: "https://x.test/evil.bin".into(),
            file_name: "../a72-assemble-escape.bin".into(), // traversal via store
            folder: root.to_string_lossy().into_owned(),
            total_size: 8,
            ..Default::default()
        };
        evil.state = DownloadState::Downloading;
        let mut seg = SegmentState::new(0, 0, 7);
        seg.received = 8;
        seg.done = true;
        evil.seg = vec![seg];
        e.store.add(evil);
        e.persist_store().unwrap();
        let notices = e.tick();
        let item = &e.store.items()[0];
        assert_eq!(item.state, DownloadState::Failed, "{notices:?}");
        assert!(
            item.error.contains("path-escape:")
                && item.error.contains("escapes the downloads root"),
            "honest refusal with both paths: {}",
            item.error
        );
        // the escaped file was never written
        assert!(!d.join("a72-assemble-escape.bin").exists());
        assert!(!d.parent().unwrap().join("a72-assemble-escape.bin").exists());
        std::fs::remove_dir_all(d).ok();
    }

    // ── Items 11+18: the learning limiter, fed by the real pump ───────

    /// A fixture that answers the HEAD probe with 200 + Content-Length but every
    /// subsequent GET with a rejection status — the ONLY way to reach the pump's
    /// error feed (the probe itself must succeed, order §3 step 3.2).
    fn reject_get_fixture(status: u16) -> (u16, std::sync::mpsc::Receiver<()>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write as _};
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let req = line.trim_end().to_string();
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).is_err() || h.trim_end().is_empty() {
                        break;
                    }
                }
                let mut s = stream;
                let (head, body): (String, Vec<u8>) = if req.starts_with("HEAD") {
                    (
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 4096\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n".into(),
                        vec![],
                    )
                } else {
                    (
                        format!("HTTP/1.1 {status} Rejected\r\nContent-Type: text/plain\r\nContent-Length: 9\r\nConnection: close\r\n\r\n"),
                        b"rejected!".to_vec(),
                    )
                };
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&body);
                let _ = tx.send(());
            }
        });
        (port, rx)
    }

    #[test]
    fn a_429_from_the_pump_teaches_the_limiter_and_start_refuses_until_expiry() {
        let (port, _rx) = reject_get_fixture(429);
        let d = temp_dir("learn-429");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: format!("http://127.0.0.1:{port}/f.bin"),
            file_name: "f.bin".into(),
            segments_planned: 1,
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        e.start(id).unwrap();
        // the worker's real "segment 0 got HTTP 429" teaches the limiter
        assert!(
            wait_until(|| e
                .learned
                .cap_for("127.0.0.1", Utc::now())
                .map(|p| p.status == 429 && p.reason == "throttled")
                .unwrap_or(false)),
            "the pump 429 must teach the limiter"
        );
        // a start while penalized refuses with the honest message and hands nothing
        e.start(id).unwrap();
        let item = e.store.find(id).unwrap();
        assert!(
            item.error.contains("penalized until") && item.error.contains("learned HTTP 429"),
            "got: {}",
            item.error
        );
        assert!(
            !e.live
                .handed_speed_limit_kbps
                .lock()
                .unwrap()
                .contains_key(&id.to_string()),
            "no pump cap is handed to a penalized host (the honest stop branch)"
        );
        // expiry frees the host: sweeping past `until` lets start() proceed again
        e.learned
            .sweep(Utc::now() + chrono::Duration::seconds(3601));
        assert!(e.learned.cap_for("127.0.0.1", Utc::now()).is_none());
        e.start(id).unwrap();
        assert!(
            e.store.find(id).unwrap().error.is_empty(),
            "after expiry the start proceeds (the fresh probe/plan cleared the old error)"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_403_host_is_learned_and_the_block_names_learned_403() {
        let (port, _rx) = reject_get_fixture(403);
        let d = temp_dir("learn-403");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: format!("http://127.0.0.1:{port}/f.bin"),
            file_name: "f.bin".into(),
            segments_planned: 1,
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        e.start(id).unwrap();
        assert!(
            wait_until(|| e
                .learned
                .cap_for("127.0.0.1", Utc::now())
                .map(|p| p.status == 403 && p.reason == "forbidden")
                .unwrap_or(false)),
            "the pump 403 teaches a forbidden-class penalty (item 18)"
        );
        e.start(id).unwrap();
        let item = e.store.find(id).unwrap();
        assert!(
            item.error.starts_with("learned-403:"),
            "the 403 block carries the named reason prefix: {}",
            item.error
        );
        // manual clear lifts the block immediately (a learned block is liftable)
        assert!(e.learned_clear("127.0.0.1"));
        assert!(e.learned.cap_for("127.0.0.1", Utc::now()).is_none());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn learned_host_limits_snapshots_host_until_cap_reason() {
        let d = temp_dir("learn-snap");
        let e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.learned.observe("throttle.example", 429, Utc::now());
        let snap = e.learned_snapshot();
        assert_eq!(snap["count"], 1);
        let row = &snap["learnedHostLimits"][0];
        assert_eq!(row["host"], "throttle.example");
        assert_eq!(row["cap"], 0);
        assert_eq!(row["reason"], "throttled");
        assert_eq!(row["status"], 429);
        assert!(row["until"].is_string() && row["secondsLeft"].is_i64());
        // the Vec arm the order names for the state RPC handoff
        assert_eq!(e.learned_host_limits().len(), 1);
        std::fs::remove_dir_all(d).ok();
    }

    // ── AR-26: the per-host pump gate ──────────────────────────────────

    /// A loopback server that measures REAL wire concurrency (per-fixture, so
    /// parallel tests cannot pollute the counter) and answers each request with a
    /// small body after a sleep that forces overlap attempts.
    fn concurrency_fixture(
        body_len: usize,
        sleep_ms: u64,
        hold_until: u64,
    ) -> (u16, Arc<AtomicU64>, Arc<AtomicU64>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let in_flight = Arc::new(AtomicU64::new(0));
        let max_seen = Arc::new(AtomicU64::new(0));
        let (i2, m2) = (in_flight.clone(), max_seen.clone());
        std::thread::spawn(move || {
            // R7 fix: only BufReader is used in this scope (the inner spawn re-imports its
            // own BufRead/Write) — BufRead+Write were unused here (unused_imports).
            use std::io::BufReader;
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let i3 = i2.clone();
                let m3 = m2.clone();
                std::thread::spawn(move || {
                    use std::io::{BufRead as _, Write as _};
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut line = String::new();
                    if reader.read_line(&mut line).is_err() {
                        return;
                    }
                    loop {
                        let mut h = String::new();
                        if reader.read_line(&mut h).is_err() || h.trim_end().is_empty() {
                            break;
                        }
                    }
                    let is_get = line.trim_start().starts_with("GET");
                    // R5-TR-C-F memo (test-fix, landed test adapted): the high-water
                    // mark previously counted EVERY GET — including the add-time
                    // sidecar-checksum probes ({url}.sha256/.sha512/.sha1 and
                    // /SHA256SUMS), which are one-shot control fetches that run while
                    // another item's worker legitimately holds the gate. The AR-26
                    // cap governs PUMP WORKERS only, so the wire concurrency counts
                    // segment GETs only (any GET that is not a sidecar probe).
                    let path = line.split_whitespace().nth(1).unwrap_or("");
                    let is_sidecar_probe = path.ends_with(".sha256")
                        || path.ends_with(".sha512")
                        || path.ends_with(".sha1")
                        || path.contains("SHA256SUMS");
                    let is_pump_get = is_get && !is_sidecar_probe;
                    let n = i3.fetch_add(if is_pump_get { 1 } else { 0 }, Ordering::SeqCst)
                        + if is_pump_get { 1 } else { 0 };
                    if is_pump_get {
                        m3.fetch_max(n, Ordering::SeqCst);
                    }
                    // R5-TR-C-F (test-fix): the sleep measures PUMP WORKER overlap only.
                    // HEAD probes (the start seam) and sidecar checksum fetches are
                    // one-shot control requests: answering them instantly keeps two
                    // sequential starts from landing their segment GETs a full sleep
                    // apart, which made the uncapped-host high-water mark flaky (the
                    // two worker GETs could miss each other by milliseconds).
                    let hold_started = std::time::Instant::now();
                    if is_pump_get && hold_until > 1 {
                        // Deterministic overlap: the first pump GET is not answered until
                        // `hold_until` of them are open together, so the high-water mark
                        // becomes a property of the fixture instead of a race with how fast
                        // the runner starts the second item. If the gate really held, only
                        // one GET ever arrives, the deadline passes, and the test fails
                        // honestly with a high-water mark of 1. A longer sleep is not a fix:
                        // it only moves the window the start latency has to beat.
                        // The deadline bounds how long the FIXTURE waits for its peer; it
                        // is not part of the property under test, so it can be generous
                        // without weakening anything: if the gate really held, no second GET
                        // ever arrives and the high-water mark stays 1 however long we wait.
                        //
                        // What the numbers actually say, so nobody reads more into them:
                        // run alone on windows-latest the test passed 10 of 10 (run
                        // 48861957995), and under the FULL suite three runs measured the
                        // peer arriving after 0-47 ms (run 48863223656, six samples). The
                        // failure this comment replaces needed more than 3 s — the fixture
                        // gave up at its deadline, so the old log proves "> 3000 ms" and
                        // nothing finer — which means the tail that actually bit is NOT in
                        // the sample above and has never been measured.
                        //
                        // So 15 s is not "measured headroom". It is a liveness bound set
                        // well above both the measured spread and the one observed tail, and
                        // it is deliberately loose because the cost of being loose is a slow
                        // test while the cost of being tight is a red Windows job that reads
                        // like a platform defect. Do not lower it on the strength of the
                        // 0-47 ms sample.
                        //
                        // Every run prints its arrival time (the eprintln below), so the
                        // first real tail gets measured instead of guessed at.
                        let deadline =
                            std::time::Instant::now() + std::time::Duration::from_millis(15_000);
                        while i3.load(Ordering::SeqCst) < hold_until
                            && std::time::Instant::now() < deadline
                        {
                            std::thread::sleep(std::time::Duration::from_millis(5));
                        }
                    }
                    // The measurement the patience constant is set from: how long the first
                    // pump GET actually waited for its peer. Printed (with --nocapture) so a
                    // slow runner reports its own number instead of someone raising the
                    // constant blind.
                    if is_pump_get && hold_until > 1 {
                        let waited = hold_started.elapsed().as_millis();
                        eprintln!(
                            "fixture: peer arrived after {waited} ms (hold_until {hold_until})"
                        );
                    }
                    if is_pump_get {
                        std::thread::sleep(Duration::from_millis(sleep_ms));
                    }
                    let body = vec![0x77u8; body_len];
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let mut s = stream;
                    let _ = s.write_all(head.as_bytes());
                    let _ = s.write_all(&body);
                    if is_pump_get {
                        i3.fetch_sub(1, Ordering::SeqCst);
                    }
                });
            }
        });
        (port, in_flight, max_seen)
    }

    #[test]
    fn two_items_on_a_capped_host_never_exceed_the_pump_cap_concurrently() {
        let (port, _in_flight, max_seen) = concurrency_fixture(2048, 120, 1);
        let d = temp_dir("gate-capped");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        // host row cap 1 + settings default 4 → pump_cap_for = min(1,4) = 1
        e.settings.host_limits = vec![crate::models::HostLimit {
            host: "127.0.0.1".into(),
            max_connections: 1,
            speed_limit_kbps: 0,
        }];
        let mut ids = Vec::new();
        for name in ["g1.bin", "g2.bin"] {
            let nd = NewDownload {
                url: format!("http://127.0.0.1:{port}/{name}"),
                file_name: name.into(),
                segments_planned: 1,
                auto_start: false,
                ..Default::default()
            };
            let id = e.add(nd).unwrap();
            e.start(id).unwrap();
            ids.push(id);
        }
        // both items complete (the gate serializes; nothing deadlocks)
        assert!(
            wait_until(|| {
                e.tick();
                ids.iter().all(|i| {
                    e.store
                        .find(*i)
                        .map(|x| x.state == DownloadState::Completed)
                        .unwrap_or(false)
                })
            }),
            "both capped-host items must complete"
        );
        // THE AR-26 TRUTH: the wire never saw two concurrent workers for this host
        assert_eq!(
            max_seen.load(Ordering::SeqCst),
            1,
            "a host with cap=1 never has 2 concurrent pump workers, even mid-flight"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn an_uncapped_host_spawns_freely() {
        let (port, _in_flight, _max_seen) = concurrency_fixture(2048, 120, 2);
        let d = temp_dir("gate-free");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.max_concurrent_per_host = 0; // no settings cap, no row → 0 = unlimited
        let mut ids = Vec::new();
        for name in ["u1.bin", "u2.bin"] {
            let nd = NewDownload {
                url: format!("http://127.0.0.1:{port}/{name}"),
                file_name: name.into(),
                segments_planned: 1,
                auto_start: false,
                ..Default::default()
            };
            let id = e.add(nd).unwrap();
            e.start(id).unwrap();
            ids.push(id);
        }
        // both items complete first; then the GET high-water mark proves the two
        // workers ran AT THE SAME TIME (no gate held) — a high-water mark cannot
        // miss a short overlap the way a polling reader can.
        assert!(
            wait_until(|| {
                e.tick();
                ids.iter().all(|i| {
                    e.store
                        .find(*i)
                        .map(|x| x.state == DownloadState::Completed)
                        .unwrap_or(false)
                })
            }),
            "both uncapped items complete"
        );
        assert!(
            _max_seen.load(Ordering::SeqCst) >= 2,
            "an uncapped host lets both workers pump concurrently (GET high-water = {})",
            _max_seen.load(Ordering::SeqCst)
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// A resumed transfer must not keep reporting who paused it: `paused_by` answers "why is
    /// this not running", and a running download has no such answer. The ftp dispatch returns
    /// before the ordinary proceeding seam that used to clear it, so this pins the clear at the
    /// top of start(), where every dispatch passes.
    #[test]
    fn a_started_item_does_not_keep_reporting_a_pause_author() {
        let d = temp_dir("paused-by-resume");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: "ftp://127.0.0.1:1/x.bin".into(),
            file_name: "x.bin".into(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        {
            let item = e.store.find_mut(id).unwrap();
            item.paused_by = "user".into();
            item.state = DownloadState::Paused;
        }
        e.start_with_probe_budget(id, 200).unwrap();
        assert_eq!(
            e.store.find(id).unwrap().paused_by,
            "",
            "a started transfer must not still claim a pause author"
        );
        std::fs::remove_dir_all(d).ok();
    }

    // ── AR-13: auto-resume of schedule-paused items ────────────────────

    #[test]
    fn a_zombie_scheduler_paused_item_auto_resumes_on_the_first_tick_after_the_window() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("Accept-Ranges".into(), "bytes".into()),
                ],
                vec![0x11u8; 8192],
            )
        }));
        let d = temp_dir("auto-resume");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.scheduler_enabled = true;
        e.settings.scheduler.windows = vec![window_active_now(0)];
        let nd = NewDownload {
            url: f.url("/z.bin"),
            file_name: "z.bin".into(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        e.start(id).unwrap();
        // zombie truth while the window is active: Downloading + map true + paused_by=schedule
        assert_eq!(e.store.find(id).unwrap().state, DownloadState::Downloading);
        assert!(e.store.find(id).unwrap().paused_by == "schedule");
        assert!(*e
            .live
            .scheduler_paused_items
            .lock()
            .unwrap()
            .get(&id.to_string())
            .unwrap_or(&false));
        // the window ends → the FIRST tick auto-resumes the schedule-paused item only
        e.settings.scheduler.windows = vec![];
        let notices = e.tick();
        assert!(
            notices.iter().any(|n| n.contains("auto-resumed")),
            "the tick announces the auto-resume: {notices:?}"
        );
        assert!(
            wait_until(|| e
                .live
                .handed_speed_limit_kbps
                .lock()
                .unwrap()
                .contains_key(&id.to_string())),
            "the resumed item hands a real pump cap again (workers run)"
        );
        assert!(
            !(*e.live
                .scheduler_paused_items
                .lock()
                .unwrap()
                .get(&id.to_string())
                .unwrap_or(&true)),
            "the scheduler-pause story is over"
        );
        assert_eq!(
            e.store.find(id).unwrap().paused_by,
            "",
            "running items carry no pause authorship"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_manually_paused_item_is_never_auto_resumed() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("Accept-Ranges".into(), "bytes".into()),
                ],
                vec![0x11u8; 8192],
            )
        }));
        let d = temp_dir("no-auto-resume");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.scheduler_enabled = true;
        e.settings.scheduler.windows = vec![window_active_now(0)];
        let nd = NewDownload {
            url: f.url("/m.bin"),
            file_name: "m.bin".into(),
            auto_start: false,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        e.start(id).unwrap(); // parked by the scheduler
        e.pause(id).unwrap(); // the USER pauses it
        assert_eq!(e.store.find(id).unwrap().state, DownloadState::Paused);
        assert_eq!(e.store.find(id).unwrap().paused_by, "user");
        // the window ends and several ticks pass: the user's pause HOLDS
        e.settings.scheduler.windows = vec![];
        for _ in 0..3 {
            e.tick();
        }
        std::thread::sleep(Duration::from_millis(200));
        e.tick();
        assert_eq!(
            e.store.find(id).unwrap().state,
            DownloadState::Paused,
            "a user-paused item is NEVER auto-resumed by the window ending"
        );
        assert!(
            !e.live
                .handed_speed_limit_kbps
                .lock()
                .unwrap()
                .contains_key(&id.to_string()),
            "no workers were spawned for the manually paused item"
        );
        std::fs::remove_dir_all(d).ok();
    }

    // ── Item 23: rename mid-download (pending_name) ────────────────────

    #[test]
    fn renaming_an_active_item_only_sets_pending_name_and_touches_no_disk_file() {
        let d = temp_dir("pending-rename");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/old.bin".into(),
                file_name: "old.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
            item.seg = vec![SegmentState::new(0, 0, 99)];
            item.seg[0].received = 40;
        }
        e.persist_store().unwrap();
        std::fs::write(dl.join("old.bin.a72s0"), b"partial").unwrap();
        let rx = e.events.subscribe();
        // the active rename: accepted, nothing on disk changes, nothing is stopped
        e.move_rename(id, None, Some("new name.bin")).unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.file_name, "old.bin",
            "the old name stays truthful while pending"
        );
        assert_eq!(
            item.pending_name, "new name.bin",
            "the queued name rides in pending_name"
        );
        assert_eq!(
            item.state,
            DownloadState::Downloading,
            "the item was never stopped"
        );
        assert!(dl.join("old.bin.a72s0").exists());
        assert!(
            !dl.join("new name.bin").exists(),
            "nothing was written to disk"
        );
        assert!(
            !dl.join("old.bin").exists(),
            "no premature final file either"
        );
        match rx.try_recv() {
            Ok(AppEvent::Message { text }) => {
                assert!(text.contains("applies when assembly completes"), "{text}");
            }
            other => {
                panic!("expected a Message (NOT ItemMoved) for a queued rename, got {other:?}")
            }
        }
        // a folder change on an active item is still refused honestly
        let err = e
            .move_rename(id, Some(d.join("elsewhere").to_str().unwrap()), None)
            .unwrap_err();
        assert!(err.contains("pause the download before moving"), "{err}");
        // and a queued rename cannot be queued for a worker-driven job (seg empty)
        let id2 = e
            .add(NewDownload {
                url: "ftp://127.0.0.1:1/nope.txt".into(),
                file_name: "nope.txt".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        e.store.find_mut(id2).unwrap().state = DownloadState::Downloading;
        e.store.find_mut(id2).unwrap().seg.clear();
        let err = e.move_rename(id2, None, Some("x.txt")).unwrap_err();
        assert!(err.contains("worker-driven"), "{err}");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn pending_name_is_applied_only_after_a_verified_assembly() {
        let d = temp_dir("pending-apply");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        // R5-TR-C-F fixture memo: the D1 engine-root guard confines final writes to
        // the downloads root — this test's explicit folder must live inside it.
        e.settings.downloads_dir = d.to_string_lossy().into_owned();
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/part.bin".into(),
                file_name: "part.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
            item.total_size = 8;
            item.seg = vec![SegmentState::new(0, 0, 7)];
            item.seg[0].received = 8;
            item.seg[0].done = true;
        }
        e.persist_store().unwrap();
        std::fs::write(dl.join("part.bin.a72s0"), b"AFRAIM72").unwrap();
        e.move_rename(id, None, Some("final name.bin")).unwrap();
        let notices = e.tick();
        let item = e.store.find(id).unwrap();
        assert_eq!(item.state, DownloadState::Completed, "{notices:?}");
        assert_eq!(
            item.file_name, "final name.bin",
            "the queued name applied at assembly"
        );
        assert_eq!(item.pending_name, "", "the queue is consumed");
        assert_eq!(
            std::fs::read(dl.join("final name.bin")).unwrap(),
            b"AFRAIM72"
        );
        assert!(
            !dl.join("part.bin").exists(),
            "no final file ever existed under the old name"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_failed_assembly_keeps_the_old_name_and_pending_name_intact() {
        let d = temp_dir("pending-fail");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        // R5-TR-C-F fixture memo: the D1 engine-root guard confines final writes to
        // the downloads root — this test's explicit folder must live inside it.
        e.settings.downloads_dir = d.to_string_lossy().into_owned();
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/part.bin".into(),
                file_name: "part.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
            item.total_size = 99; // the part carries only 8 bytes → assemble refuses
            item.seg = vec![SegmentState::new(0, 0, 98)];
            item.seg[0].received = 99;
            item.seg[0].done = true;
        }
        e.persist_store().unwrap();
        std::fs::write(dl.join("part.bin.a72s0"), b"AFRAIM72").unwrap();
        e.move_rename(id, None, Some("late.bin")).unwrap();
        let notices = e.tick();
        let item = e.store.find(id).unwrap();
        assert_eq!(item.state, DownloadState::Failed, "{notices:?}");
        assert!(item.error.contains("assemble failed"), "{}", item.error);
        assert_eq!(item.file_name, "part.bin", "the old name stays truthful");
        assert_eq!(
            item.pending_name, "late.bin",
            "the queue survives for the next attempt"
        );
        assert!(!dl.join("late.bin").exists());
        // the failure left bytes on disk: an honest failure digest exists
        let report = e.loss_report(id).unwrap();
        assert!(report["failureDigest"].is_string(), "{}", report);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_rename_of_a_completed_item_stays_immediate() {
        let d = temp_dir("rename-completed");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/done.bin".into(),
                file_name: "done.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        std::fs::write(dl.join("done.bin"), b"payload").unwrap();
        e.store.find_mut(id).unwrap().state = DownloadState::Completed;
        let rx = e.events.subscribe();
        e.move_rename(id, None, Some("renamed.bin")).unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.file_name, "renamed.bin",
            "a completed rename is immediate (R2 behavior)"
        );
        assert_eq!(item.pending_name, "");
        assert_eq!(std::fs::read(dl.join("renamed.bin")).unwrap(), b"payload");
        assert!(!dl.join("done.bin").exists());
        assert!(
            matches!(rx.try_recv(), Ok(AppEvent::ItemMoved { .. })),
            "ItemMoved, not a queued rename"
        );
        std::fs::remove_dir_all(d).ok();
    }

    // ── Item 9: the honest hash-failure path ───────────────────────────

    #[test]
    fn a_checksum_failure_quarantines_the_file_as_bad_hash_and_names_the_reason() {
        let payload = vec![0x42u8; 2048];
        let wrong_hash = crate::integrity::sha256_hex(b"not-the-payload");
        let f = HttpFixture::start(Arc::new(move |_req| {
            (
                200,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("Accept-Ranges".into(), "bytes".into()),
                ],
                payload.clone(),
            )
        }));
        let d = temp_dir("bad-hash");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload {
            url: f.url("/p.bin"),
            file_name: "p.bin".into(),
            ..Default::default()
        };
        nd.expected_hash = wrong_hash; // a caller-provided hash that will NOT match
        nd.auto_start = true;
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e.store.find(id).unwrap();
        assert!(
            item.error.starts_with("checksum-failed:"),
            "the honest state names the reason: {}",
            item.error
        );
        assert!(item.error.contains("quarantined"), "{}", item.error);
        // the file was quarantined: no good-looking file at the original path
        let dl = item.folder.clone();
        assert!(!std::path::Path::new(&dl).join("p.bin").exists());
        let bad = std::path::Path::new(&dl).join("p.bin.bad-hash");
        assert!(bad.exists(), "the .bad-hash quarantine file exists");
        // and the loss report carries the failure digest of the real bytes
        let report = e.loss_report(id).unwrap();
        assert_eq!(
            report["failureDigest"].as_str().unwrap(),
            crate::integrity::sha256_hex(&[0x42u8; 2048])
        );
        std::fs::remove_dir_all(d).ok();
    }

    // ── Item 13: the loss report ───────────────────────────────────────

    #[test]
    fn a_loss_report_names_the_exact_missing_byte_windows_and_honest_zeros() {
        let d = temp_dir("loss-report");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/x.bin".into(),
                file_name: "x.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
            item.total_size = 300;
            let mut s0 = SegmentState::new(0, 0, 99);
            s0.received = 100;
            s0.done = true;
            let mut s1 = SegmentState::new(1, 100, 199);
            s1.received = 40;
            let s2 = SegmentState::new(2, 200, 299);
            item.seg = vec![s0, s1, s2];
        }
        e.persist_store().unwrap();
        // two of the three part files exist on disk (measured, not assumed)
        std::fs::write(dl.join("x.bin.a72s0"), b"z".repeat(100)).unwrap();
        std::fs::write(dl.join("x.bin.a72s1"), b"z".repeat(40)).unwrap();
        let r = e.loss_report(id).unwrap();
        assert_eq!(r["state"], "downloading");
        assert_eq!(r["totalSize"], 300);
        assert_eq!(r["received"], 140);
        assert_eq!(r["missingBytes"], 160, "199-140+1 + 299-200+1");
        assert_eq!(r["openEnded"], false);
        assert_eq!(
            r["ranges"],
            serde_json::json!([{ "from": 140, "to": 199 }, { "from": 200, "to": 299 }])
        );
        assert_eq!(r["partsOnDisk"], 2);
        assert_eq!(
            r["failureDigest"],
            serde_json::Value::Null,
            "no failure → no digest"
        );
        // honest zeros when nothing is missing
        {
            let item = e.store.find_mut(id).unwrap();
            for s in item.seg.iter_mut() {
                s.done = true;
                s.received = s.span();
            }
        }
        let r2 = e.loss_report(id).unwrap();
        assert_eq!(r2["missingBytes"], 0);
        assert_eq!(r2["ranges"], serde_json::json!([]));
        // an open-ended item declares itself and invents NO total
        let id2 = e
            .add(NewDownload {
                url: "https://x.test/a/open.bin".into(),
                file_name: "open.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        {
            let item = e.store.find_mut(id2).unwrap();
            item.state = DownloadState::Downloading;
            item.total_size = -1;
            let mut open = SegmentState::new(0, 0, 0);
            open.received = 4096;
            item.seg = vec![open];
        }
        let r3 = e.loss_report(id2).unwrap();
        assert_eq!(r3["openEnded"], true);
        assert_eq!(
            r3["missingBytes"], -1,
            "unknown window is declared, never invented"
        );
        assert_eq!(r3["ranges"], serde_json::json!([]));
        // and an unknown item is refused, not fabricated
        assert!(e
            .loss_report(Uuid::new_v4())
            .unwrap_err()
            .contains("unknown item"));
        std::fs::remove_dir_all(d).ok();
    }

    // ═══════════════ R5-TR-C-F — the fix round (challenge defects) ═══════════════

    // ── D1: the tick backstop guard compares against the ENGINE root ──────────

    #[test]
    fn a_crafted_item_folder_outside_the_root_is_refused_not_written() {
        // the p16 model: a store row (old/crafted downloads.json) whose FOLDER
        // itself escapes the downloads root. The landed guard compared the path
        // against item.folder — evil against evil — and the bytes landed outside.
        // The engine-level canonical downloads root is the guard now: refused with
        // `path-escape:` naming both paths, nothing written.
        let d = temp_dir("evil-folder");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let root = d.join("root");
        std::fs::create_dir_all(&root).unwrap();
        e.settings.downloads_dir = root.to_string_lossy().into_owned();
        let outside_abs = d.join("evil-outside-abs"); // absolute, OUTSIDE the root
        let mk_evil = |folder: String, tag: &str| {
            let mut evil = DownloadItem {
                url: format!("https://x.test/{tag}.bin"),
                file_name: format!("{tag}.bin"),
                folder,
                total_size: 8,
                ..Default::default()
            };
            evil.state = DownloadState::Downloading;
            let mut seg = SegmentState::new(0, 0, 7);
            seg.received = 8;
            seg.done = true;
            evil.seg = vec![seg];
            evil
        };
        // shape 1: an absolute folder elsewhere
        e.store
            .add(mk_evil(outside_abs.to_string_lossy().into_owned(), "abs"));
        // shape 2: a relative escape that travels THROUGH the root spelling
        e.store.add(mk_evil(
            format!("{}/../../{}", root.to_string_lossy(), "evil-outside-rel"),
            "rel",
        ));
        e.persist_store().unwrap();
        let notices = e.tick();
        assert_eq!(e.store.items().len(), 2);
        for item in e.store.items() {
            assert_eq!(item.state, DownloadState::Failed, "{notices:?}");
            assert!(
                item.error.starts_with("assemble refused: path-escape:"),
                "{}",
                item.error
            );
            assert!(
                item.error.contains("escapes the downloads root"),
                "{}",
                item.error
            );
            assert!(
                item.error.contains(
                    std::fs::canonicalize(&e.settings.downloads_dir)
                        .unwrap()
                        .to_str()
                        .unwrap()
                ),
                "the canonical ROOT is named: {}",
                item.error
            );
        }
        // the evil folder exists (the guard canonicalizes it) but NO bytes landed
        assert!(!outside_abs.join("abs.bin").exists());
        assert!(!std::path::Path::new(&format!(
            "{}/../../{}",
            root.to_string_lossy(),
            "evil-outside-rel"
        ))
        .join("rel.bin")
        .exists());
        std::fs::remove_dir_all(d).ok();
        std::fs::remove_dir_all(std::env::temp_dir().join("evil-outside-rel")).ok();
    }

    // ── D3: planted symlinks refuse the write seams ───────────────────────────

    #[test]
    fn a_planted_part_symlink_is_refused_not_written() {
        let d = temp_dir("sym-assemble");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let root = d.join("root");
        let dl = root.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        e.settings.downloads_dir = root.to_string_lossy().into_owned();
        let outside = d.join("victim.bin");
        std::fs::write(&outside, b"do-not-touch").unwrap();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/f.bin".into(),
                file_name: "f.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
            item.total_size = 8;
            item.seg = vec![SegmentState::new(0, 0, 7)];
            item.seg[0].received = 8;
            item.seg[0].done = true;
        }
        e.persist_store().unwrap();
        std::fs::write(dl.join("f.bin.a72s0"), b"AFRAIM72").unwrap();
        // the plant: the part path becomes a symlink to the victim outside the root.
        // The pump "wrote" the part above; the attacker REPLACES it — a symlink()
        // cannot clobber an existing path (it fails AlreadyExists), so the real part
        // file is removed first, exactly the swap the threat model describes.
        std::fs::remove_file(dl.join("f.bin.a72s0")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, dl.join("f.bin.a72s0")).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(&outside, dl.join("f.bin.a72s0")).unwrap();
        let notices = e.tick();
        let item = e.store.find(id).unwrap();
        assert_eq!(item.state, DownloadState::Failed, "{notices:?}");
        assert!(item.error.starts_with("symlink-escape:"), "{}", item.error);
        assert!(item.error.contains("is a symbolic link"), "{}", item.error);
        // the escape did NOT happen: the victim is intact, no final file anywhere
        assert_eq!(std::fs::read(&outside).unwrap(), b"do-not-touch");
        assert!(!dl.join("f.bin").exists());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_planted_symlink_part_file_refuses_the_start_before_any_worker_runs() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("Accept-Ranges".into(), "bytes".into()),
                ],
                vec![0x11u8; 8192],
            )
        }));
        let d = temp_dir("sym-start");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let root = d.join("root");
        let dl = root.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        e.settings.downloads_dir = root.to_string_lossy().into_owned();
        let outside = d.join("victim2.bin");
        std::fs::write(&outside, b"victim").unwrap();
        let nd = NewDownload {
            url: f.url("/s.bin"),
            file_name: "s.bin".into(),
            folder: dl.to_string_lossy().into_owned(),
            auto_start: false,
            // this test counts requests to prove no worker ran; the sidecar search is a
            // different subject, so it declares that it already ran
            sidecar_searched: true,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        // the plant exists BEFORE the start: the start seam must refuse it before
        // the sparse preallocation or any worker opens anything
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, dl.join("s.bin.a72s0")).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(&outside, dl.join("s.bin.a72s0")).unwrap();
        let hits_before = f.hit_count();
        e.start(id).unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(item.state, DownloadState::Failed);
        assert!(item.error.starts_with("symlink-escape:"), "{}", item.error);
        assert!(
            f.hit_count() <= hits_before + 1,
            "only the probe ran — no worker was spawned through a planted link"
        );
        // and the victim was never written through the link
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(std::fs::metadata(&outside).unwrap().len(), 6);
        std::fs::remove_dir_all(d).ok();
    }

    // ── D2: the gate is RAII + poison-recovered ───────────────────────────────

    #[test]
    fn a_gate_slot_is_released_when_a_worker_panics() {
        // the R4 poisoning-test pattern, applied to the pump gate: a panic while
        // HOLDING a slot must not strand it (the challenger's p2 livelock) — the
        // RAII guard's Drop releases on unwind, and the host stays usable.
        let gate = Arc::new(HostPumpGate::new());
        let g2 = gate.clone();
        let h = std::thread::spawn(move || {
            let _slot = PumpGateSlot::acquire(g2, "panic.example", 1, &AtomicBool::new(false))
                .expect("slot acquired before the deliberate panic");
            panic!("deliberate panic while holding the pump-gate slot");
        });
        assert!(h.join().is_err(), "the panic really happened");
        assert_eq!(
            gate.in_flight("panic.example"),
            0,
            "Drop released the slot on unwind"
        );
        // no livelock: a fresh acquire succeeds and releases cleanly
        let g3 = gate.clone();
        std::thread::spawn(move || {
            let slot = PumpGateSlot::acquire(g3, "panic.example", 1, &AtomicBool::new(false));
            assert!(
                slot.is_some(),
                "a fresh acquire succeeds after the panic — the host is NOT muted"
            );
        })
        .join()
        .unwrap();
        assert_eq!(gate.in_flight("panic.example"), 0);
    }

    #[test]
    fn a_poisoned_gate_still_releases_and_operates() {
        // deliberate poison: a thread locks the gate's slots map and panics INSIDE.
        // Every other worker must keep working through poison recovery
        // (unwrap_or_else into_inner) — never a cascade of panics (D2).
        let gate = Arc::new(HostPumpGate::new());
        let g2 = gate.clone();
        let h = std::thread::spawn(move || {
            let _lock = g2.slots.lock().unwrap();
            panic!("deliberate poison while holding the gate slots mutex");
        });
        assert!(h.join().is_err());
        assert!(
            gate.slots.is_poisoned(),
            "the gate mutex is really poisoned"
        );
        // the observables answer through the recovered lock
        assert_eq!(gate.in_flight("poison.example"), 0);
        // acquire → hold → release all work through the poisoned+recovered mutex
        let g3 = gate.clone();
        std::thread::spawn(move || {
            let slot = PumpGateSlot::acquire(g3, "poison.example", 1, &AtomicBool::new(false))
                .expect("acquire works through the poisoned mutex");
            assert_eq!(slot.gate.in_flight("poison.example"), 1);
        })
        .join()
        .unwrap();
        assert_eq!(gate.in_flight("poison.example"), 0, "release works too");
    }

    // ── D4: the learned zero is a BAN, the table zero is UNLIMITED ────────────

    #[test]
    fn a_learned_zero_cap_bans_the_host_until_expiry() {
        // TRAP-1 inverted correctly (orchestrator decision): a LEARNED cap 0 is a
        // PENALTY — no new work AT ALL until `until` — and it is never fed into
        // pump_cap_for, where a 0 would be read as the unlimited sentinel.
        let d = temp_dir("learned-ban");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        // 127.0.0.1:9 = closed port: after expiry the probe fails honestly and FAST.
        let url = "http://127.0.0.1:9/banned.bin";
        e.learned.observe("127.0.0.1", 429, Utc::now());
        let id = e
            .add(NewDownload {
                url: url.into(),
                file_name: "banned.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        e.start(id).unwrap();
        let item = e.store.find(id).unwrap();
        assert!(
            item.error.contains("penalized until") && item.error.contains("learned HTTP 429"),
            "the learned 0 ban names host/until/status: {}",
            item.error
        );
        assert!(
            !e.live
                .handed_speed_limit_kbps
                .lock()
                .unwrap()
                .contains_key(&id.to_string()),
            "no pump cap is handed during a learned ban"
        );
        assert_eq!(
            e.pump_gate.in_flight("127.0.0.1"),
            0,
            "the learned 0 NEVER became an unlimited gate slot (TRAP-1)"
        );
        // the TABLE zero is the opposite pole: config 0 = unlimited for the host
        assert_eq!(
            host_limits::pump_cap_for(&e.settings, url),
            4,
            "pump_cap_for still answers the settings default — the ban lives in the limiter"
        );
        // expiry frees the host: the start proceeds past the ban (probe fails
        // honestly on the closed port — a different, non-ban failure)
        e.learned
            .sweep(Utc::now() + chrono::Duration::seconds(3601));
        e.start(id).unwrap();
        let item = e.store.find(id).unwrap();
        assert!(
            !item.error.contains("penalized until"),
            "after expiry the ban is gone: {}",
            item.error
        );
        std::fs::remove_dir_all(d).ok();
    }

    // ── D7: a colliding pending rename engages the numbered policy ────────────

    #[test]
    fn pending_name_colliding_with_an_existing_file_engages_the_numbered_policy_at_assemble() {
        let d = temp_dir("pending-collide");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        e.settings.downloads_dir = d.to_string_lossy().into_owned();
        // the policy the orchestrator named for the fallback: Ask cannot be answered
        // inside the orbital tick — the numbered policy is the only autonomous honest one
        e.settings.duplicate_policy = DuplicatePolicy::Ask;
        // a DIFFERENT file the user already owns at the rename target
        std::fs::write(dl.join("late.bin"), b"user-file-keep-me").unwrap();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/part.bin".into(),
                file_name: "part.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
            item.total_size = 8;
            item.seg = vec![SegmentState::new(0, 0, 7)];
            item.seg[0].received = 8;
            item.seg[0].done = true;
        }
        e.persist_store().unwrap();
        std::fs::write(dl.join("part.bin.a72s0"), b"AFRAIM72").unwrap();
        e.move_rename(id, None, Some("late.bin")).unwrap();
        let notices = e.tick();
        let item = e.store.find(id).unwrap();
        assert_eq!(item.state, DownloadState::Completed, "{notices:?}");
        assert_eq!(
            item.file_name, "late (1).bin",
            "the numbered variant was used instead of silently replacing the user's file"
        );
        assert_eq!(item.pending_name, "", "the queue is consumed");
        // THE TRUTH: the pre-existing file was never touched
        assert_eq!(
            std::fs::read(dl.join("late.bin")).unwrap(),
            b"user-file-keep-me"
        );
        assert_eq!(std::fs::read(dl.join("late (1).bin")).unwrap(), b"AFRAIM72");
        // the honest note names the policy and the final name
        assert!(
            notices
                .iter()
                .any(|n| n.contains("duplicate policy ask") && n.contains("late (1).bin")),
            "the note names the fallback: {notices:?}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    // ── 7.21: a file that appears during the download is never overwritten ────

    /// The harm the guide names: the name was free when the user added the download,
    /// and a file with that name is on disk by the time the bytes are assembled. The
    /// old guard only looked when a rename was queued, so this case renamed straight
    /// over the other file. The default policy (Resume) is the one to prove, because
    /// it has no answer to a name collision.
    #[test]
    fn a_file_that_appears_during_the_download_is_never_overwritten() {
        let d = temp_dir("late-file");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        e.settings.downloads_dir = d.to_string_lossy().into_owned();
        assert_eq!(
            e.settings.duplicate_policy,
            DuplicatePolicy::Resume,
            "this test proves the default policy's behaviour"
        );
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/report.bin".into(),
                file_name: "report.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
            item.total_size = 8;
            item.seg = vec![SegmentState::new(0, 0, 7)];
            item.seg[0].received = 8;
            item.seg[0].done = true;
        }
        e.persist_store().unwrap();
        std::fs::write(dl.join("report.bin.a72s0"), b"AFRAIM72").unwrap();
        // the file that appeared while the download was running
        std::fs::write(dl.join("report.bin"), b"user-file-keep-me").unwrap();

        let notices = e.tick();
        let item = e.store.find(id).unwrap();
        assert_eq!(item.state, DownloadState::Completed, "{notices:?}");
        assert_eq!(
            item.file_name, "report (1).bin",
            "the assembled file took a numbered name instead of replacing a file it cannot prove is its own"
        );
        assert_eq!(
            std::fs::read(dl.join("report.bin")).unwrap(),
            b"user-file-keep-me",
            "the file that appeared during the download was overwritten"
        );
        assert_eq!(
            std::fs::read(dl.join("report (1).bin")).unwrap(),
            b"AFRAIM72"
        );
        assert!(
            notices
                .iter()
                .any(|n| n.contains("duplicate policy resume") && n.contains("report (1).bin")),
            "the note names the policy and the real name: {notices:?}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// The other side of the same guard: a file whose bytes are provably the ones this
    /// item is about to write is its OWN earlier output, so a retry refreshes it in
    /// place instead of producing `name (1)` on every re-download.
    #[test]
    fn a_retry_over_its_own_output_keeps_the_name() {
        let d = temp_dir("own-output");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        e.settings.downloads_dir = d.to_string_lossy().into_owned();
        let id = e
            .add(NewDownload {
                url: "https://x.test/a/same.bin".into(),
                file_name: "same.bin".into(),
                folder: dl.to_string_lossy().into_owned(),
                expected_hash: crate::integrity::sha256_hex(b"AFRAIM72"),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
            item.total_size = 8;
            item.seg = vec![SegmentState::new(0, 0, 7)];
            item.seg[0].received = 8;
            item.seg[0].done = true;
        }
        e.persist_store().unwrap();
        std::fs::write(dl.join("same.bin.a72s0"), b"AFRAIM72").unwrap();
        // this item's own earlier output: same bytes the item carries the hash of
        std::fs::write(dl.join("same.bin"), b"AFRAIM72").unwrap();

        let notices = e.tick();
        let item = e.store.find(id).unwrap();
        assert_eq!(item.state, DownloadState::Completed, "{notices:?}");
        assert_eq!(
            item.file_name, "same.bin",
            "a retry over provably identical bytes must not number itself"
        );
        assert!(
            !dl.join("same (1).bin").exists(),
            "no numbered sibling was made"
        );
        std::fs::remove_dir_all(d).ok();
    }

    // ── D6: a second quarantine never replaces the first evidence ─────────────

    #[test]
    fn a_second_bad_hash_quarantine_keeps_the_prior_evidence() {
        let payload = vec![0x42u8; 2048];
        let wrong_hash = crate::integrity::sha256_hex(b"not-the-payload");
        let f = HttpFixture::start(Arc::new(move |_req| {
            (
                200,
                vec![
                    ("Content-Type".into(), "application/octet-stream".into()),
                    ("Accept-Ranges".into(), "bytes".into()),
                ],
                payload.clone(),
            )
        }));
        let d = temp_dir("bad-hash-keep");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        // a test-local downloads root (never the user's real Downloads folder)
        let dl_root = d.join("root");
        std::fs::create_dir_all(&dl_root).unwrap();
        e.settings.downloads_dir = dl_root.to_string_lossy().into_owned();
        let dl = e.settings.downloads_dir.clone();
        std::fs::create_dir_all(&dl).unwrap();
        // PRIOR EVIDENCE from an earlier failure of the same item name
        let prior = std::path::Path::new(&dl).join("q.bin.bad-hash");
        std::fs::write(&prior, b"first-failure-evidence").unwrap();
        let nd = NewDownload {
            url: f.url("/q.bin"),
            file_name: "q.bin".into(),
            expected_hash: wrong_hash,
            auto_start: true,
            ..Default::default()
        };
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        // the prior evidence is INTACT and the new quarantine is a timestamped sibling
        assert_eq!(std::fs::read(&prior).unwrap(), b"first-failure-evidence");
        let entries: Vec<_> = std::fs::read_dir(&dl)
            .unwrap()
            .filter_map(|x| x.ok())
            .map(|x| x.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            entries
                .iter()
                .any(|n| n.starts_with("q.bin.bad-hash.2") || n.starts_with("q.bin.bad-hash.")),
            "a timestamped quarantine exists next to the prior evidence: {entries:?}"
        );
        assert!(
            !entries.iter().any(|n| n == "q.bin"),
            "nothing masquerades at the good name"
        );
        std::fs::remove_dir_all(d).ok();
    }

    // ─────────────── Round-2 Agent E (E-1..E-6): red-before-green ───────────────

    /// E-1 (MAJ-3): a segmented download whose pump workers ALL fail must become
    /// Failed within a tick. The shipped tree published the worker failure to the
    /// event bus ONLY (tick never consumes the bus), kept the cancel flag
    /// registered (which also blocked the zombie re-launch) and left the item
    /// Downloading at 0 B/s forever. Fix shape: the worker failure lands in the
    /// `failed_items` registry and the tick fold turns it into Failed + frees the
    /// cancel flag.
    #[test]
    fn a_segmented_download_whose_workers_all_fail_is_marked_failed_by_tick() {
        use std::io::{Read as _, Write as _};
        // HEAD answers a real 200 with a real length (probe + plan succeed);
        // EVERY GET answers 500 (all pump workers fail).
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let reply = if req.starts_with("HEAD") {
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Length: 8\r\nConnection: close\r\n\r\n".to_string()
                } else {
                    "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        .to_string()
                };
                let _ = s.write_all(reply.as_bytes());
            }
        });
        let d = temp_dir("seg-all-fail");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.downloads_dir = d.join("dl").to_string_lossy().into_owned();
        let id = e
            .add(NewDownload {
                url: format!("http://127.0.0.1:{port}/w.bin"),
                file_name: "w.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        e.start(id).unwrap();
        let ok = wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Failed)
                .unwrap_or(false)
        });
        assert!(
            ok,
            "the all-workers-failed item must reach Failed via the tick fold, got {:?}",
            e.store.find(id).map(|i| (i.state, i.error.clone()))
        );
        let item = e.store.find(id).unwrap();
        assert!(
            item.error.contains("failed"),
            "the recorded error names the worker failure: {:?}",
            item.error
        );
        assert!(
            !e.cancel_flags.lock().unwrap().contains_key(&id),
            "the Failed transition must free the cancel flag (it blocked the zombie gate)"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// E-2 (MAJ-4 + C's D-4): an HLS item re-started after a stop-keep pause or a
    /// failure retry must keep writing to the SAME .ts target. The shipped tree
    /// appended another ".ts" on every re-entered start_hls (video.ts → video.ts.ts).
    #[test]
    fn hls_resume_keeps_the_same_ts_output_name() {
        let d = temp_dir("hls-resume");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.downloads_dir = d.join("dl").to_string_lossy().into_owned();
        let id = e
            .add(NewDownload {
                url: "http://127.0.0.1:1/live/video.m3u8".into(),
                file_name: "video.m3u8".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        e.start(id).unwrap(); // first start renames the playlist suffix to .ts
        let first = e.store.find(id).unwrap().file_name.clone();
        assert_eq!(first, "video.ts", "the first start swaps m3u8 → ts");
        e.start(id).unwrap(); // resume/retry — the derivation must be IDEMPOTENT
        let second = e.store.find(id).unwrap().file_name.clone();
        assert_eq!(
            second, "video.ts",
            "a resumed start must never double the extension (video.ts.ts)"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// E-3 (MAJ-5): an FTP/HLS item hard-killed mid-run reloads as Downloading with
    /// an EMPTY segment plan and no live worker — the tick zombie re-launch must
    /// cover worker-driven items too (rate-limited per item; scheduler-owned
    /// zombies stay owned by the scheduler auto-resume).
    #[test]
    fn a_worker_driven_zombie_item_is_relaunched_by_tick() {
        let d = temp_dir("worker-zombie");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "ftp://127.0.0.1:1/readme.txt".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        // simulate the dead-process reload EXACTLY: Downloading, empty plan, no worker
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
            item.seg.clear();
        }
        e.persist_store().unwrap();
        e.tick();
        assert!(
            e.cancel_flags.lock().unwrap().contains_key(&id),
            "the tick must re-launch the worker-driven zombie (a live cancel flag is the observable)"
        );
        assert_eq!(
            e.live.worker_kind.lock().unwrap().get(&id.to_string()),
            Some(&"ftp".to_string()),
            "the re-launched worker registered its kind"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// E-4 (MAJ-6): a symlink planted where the FTP output would land must be
    /// REFUSED with the same named D3 error the segmented path produces — the
    /// shipped tree opened the target with create+truncate straight through the
    /// link (arbitrary local file overwrite).
    #[test]
    fn an_ftp_output_target_symlink_is_refused_like_the_segmented_path() {
        let d = temp_dir("ftp-sym");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        e.settings.downloads_dir = dl.to_string_lossy().into_owned();
        let victim = d.join("stolen.txt");
        std::fs::write(&victim, b"victim-bytes").unwrap();
        let id = e
            .add(NewDownload {
                url: "ftp://127.0.0.1:1/pub/f.bin".into(),
                file_name: "f.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&victim, dl.join("f.bin")).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(&victim, dl.join("f.bin")).unwrap();
        e.start(id).unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Failed,
            "the planted link must refuse the FTP start"
        );
        assert!(
            item.error.starts_with("symlink-escape:"),
            "the named D3 refusal, got {:?}",
            item.error
        );
        std::thread::sleep(std::time::Duration::from_millis(150));
        assert_eq!(
            std::fs::read(&victim).unwrap(),
            b"victim-bytes",
            "the victim file must never be touched"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// E-4 (MAJ-6) HLS side: a symlink planted at the derived .ts output must
    /// refuse the HLS start before any worker runs — the shipped tree streamed the
    /// assembled media straight through the link.
    #[test]
    fn an_hls_output_target_symlink_is_refused_like_the_segmented_path() {
        use std::io::{Read as _, Write as _};
        // a real playlist server: without it the worker would fail at the PLAYLIST
        // fetch before ever opening the output, hiding the write-through hole.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                let body = "#EXTM3U\n#EXTINF:1,\nseg0.ts\n";
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.apple.mpegurl\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = s.write_all(reply.as_bytes());
            }
        });
        let d = temp_dir("hls-sym");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        e.settings.downloads_dir = dl.to_string_lossy().into_owned();
        let victim = d.join("stolen.ts");
        std::fs::write(&victim, b"victim-ts-bytes").unwrap();
        let id = e
            .add(NewDownload {
                url: format!("http://127.0.0.1:{port}/live/video.m3u8"),
                file_name: "video.m3u8".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        // the item's REAL target folder (a category save root may add a level —
        // the .m3u8 URL lands in the Video category's save root here)
        let item_folder = e.store.find(id).unwrap().folder.clone();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&victim, std::path::Path::new(&item_folder).join("video.ts"))
            .unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(
            &victim,
            std::path::Path::new(&item_folder).join("video.ts"),
        )
        .unwrap();
        e.start(id).unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Failed,
            "the planted link must refuse the HLS start"
        );
        assert!(
            item.error.starts_with("symlink-escape:"),
            "the named D3 refusal, got {:?}",
            item.error
        );
        std::thread::sleep(std::time::Duration::from_millis(150));
        assert_eq!(
            std::fs::read(&victim).unwrap(),
            b"victim-ts-bytes",
            "the victim file must never be streamed through"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// E-5 (C's D-1, live-reproduced HIGH): two DIFFERENT URLs that derive the same
    /// target name must never share the .a72s* part files. The second add
    /// uniquifies its target file name ("name (1).ext" — the browser convention);
    /// both items then complete byte-exact with no cross-item part race.
    #[test]
    fn two_different_urls_sharing_a_target_name_get_uniquified_and_both_complete() {
        let net_ok = crate::test_http::net_gate();
        if !net_ok {
            return;
        }
        let f = crate::test_http::TestServer::start();
        let body_a: Vec<u8> = b"CONTENT-OF-THE-FIRST-ITEM".to_vec();
        let body_b: Vec<u8> = b"different-bytes-second-item!!".to_vec();
        f.mount(
            "/one/file.bin",
            200,
            &[("Content-Type", "application/octet-stream")],
            &body_a,
        );
        f.mount(
            "/two/file.bin",
            200,
            &[("Content-Type", "application/octet-stream")],
            &body_b,
        );
        let d = temp_dir("uniquify");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.downloads_dir = d.join("dl").to_string_lossy().into_owned();
        let id1 = e
            .add(NewDownload {
                url: f.url("/one/file.bin"),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        let id2 = e
            .add(NewDownload {
                url: f.url("/two/file.bin"),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        let name1 = e.store.find(id1).unwrap().file_name.clone();
        let name2 = e.store.find(id2).unwrap().file_name.clone();
        assert_eq!(name1, "file.bin", "the first add keeps the derived name");
        assert_eq!(
            name2, "file(1).bin",
            "the second, DIFFERENT-url add must uniquify its target name (the tree's numbered convention)"
        );
        e.start(id1).unwrap();
        e.start(id2).unwrap();
        let ok = wait_until(|| {
            e.tick();
            e.store
                .items()
                .iter()
                .all(|i| i.state == DownloadState::Completed)
        });
        assert!(
            ok,
            "both items complete with distinct targets, got {:?}",
            e.store
                .items()
                .iter()
                .map(|i| (i.file_name.clone(), i.state))
                .collect::<Vec<_>>()
        );
        let f1 = e.store.find(id1).unwrap().folder.clone();
        let f2 = e.store.find(id2).unwrap().folder.clone();
        assert_eq!(
            std::fs::read(std::path::Path::new(&f1).join("file.bin")).unwrap(),
            body_a,
            "item 1 byte-exact"
        );
        assert_eq!(
            std::fs::read(std::path::Path::new(&f2).join("file(1).bin")).unwrap(),
            body_b,
            "item 2 byte-exact (no part collision, no cross-contamination)"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// E-5 (guard): identical-URL adds keep the existing DuplicatePolicy behavior —
    /// Allow still creates a second record with the SAME target name (explicit
    /// overwrite semantics); the cross-URL uniquify rule must never touch same-URL
    /// adds.
    #[test]
    fn the_same_url_still_honors_the_duplicate_policy_on_add() {
        let d = temp_dir("dup-allow-guard");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: "https://cdn.example.test/v/f.bin".into(),
            auto_start: false,
            dup_policy: Some(DuplicatePolicy::Allow),
            ..Default::default()
        };
        let a = e.add(nd.clone()).unwrap();
        let b = e.add(nd.clone()).unwrap();
        assert_ne!(a, b);
        assert_eq!(e.list().len(), 2);
        let na = e.store.find(a).unwrap().file_name.clone();
        let nb = e.store.find(b).unwrap().file_name.clone();
        assert_eq!(
            na, nb,
            "Allow keeps its same-target semantics for the SAME url"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// E-6d (MIN-4): the zero-byte completion write must pass the SAME symlink
    /// refusal as every other final write — the shipped tree wrote through a
    /// planted link with a bare std::fs::write.
    #[test]
    fn the_zero_byte_completion_write_refuses_a_planted_symlink() {
        let net_ok = crate::test_http::net_gate();
        if !net_ok {
            return;
        }
        let f = crate::test_http::TestServer::start();
        f.mount(
            "/empty.bin",
            200,
            &[("Content-Type", "application/octet-stream")],
            b"",
        );
        let d = temp_dir("zero-sym");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.downloads_dir = d.join("dl").to_string_lossy().into_owned();
        let id = e
            .add(NewDownload {
                url: f.url("/empty.bin"),
                file_name: "empty.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        let victim = d.join("victim.txt");
        std::fs::write(&victim, b"keep-me").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&victim, d.join("dl").join("empty.bin")).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(&victim, d.join("dl").join("empty.bin")).unwrap();
        e.start(id).unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Failed,
            "the planted link must refuse the zero-byte completion write"
        );
        assert!(
            item.error.contains("symlink"),
            "named refusal, got {:?}",
            item.error
        );
        assert_eq!(
            std::fs::read(&victim).unwrap(),
            b"keep-me",
            "the victim must never be truncated by the zero-byte write"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// E-6f (MAJ-7, minimal mitigation): the AUTOMATIC zombie re-launch probes with
    /// the SHORT budget — a black-holed host must fail the probe in ~3 s instead of
    /// freezing the global engine lock (and the whole WebUI) for the full 15 s
    /// user-action budget.
    #[test]
    fn the_automatic_zombie_relaunch_uses_a_short_probe_budget() {
        // black hole: accepts and holds the sockets open, deliberately never
        // answers (a dropped stream would close the connection and fail the probe
        // instantly, hiding the timeout the test measures)
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let mut held: Vec<std::net::TcpStream> = Vec::new();
            for s in listener.incoming().flatten() {
                held.push(s); // keep every socket open, never respond
            }
        });
        let d = temp_dir("probe-budget");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.downloads_dir = d.join("dl").to_string_lossy().into_owned();
        let id = e
            .add(NewDownload {
                url: format!("http://127.0.0.1:{port}/b.bin"),
                file_name: "b.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        // zombie shape (non-empty plan, no live worker, no cancel flag)
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
            item.total_size = 1000;
            item.segments_planned = 2;
            item.seg = vec![SegmentState::new(0, 0, 499), SegmentState::new(1, 500, 999)];
        }
        e.persist_store().unwrap();
        let t0 = std::time::Instant::now();
        let ok = wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Failed)
                .unwrap_or(false)
        });
        let elapsed = t0.elapsed();
        assert!(
            ok,
            "the black-holed zombie must fail honestly at its (short) probe"
        );
        assert!(
            elapsed < std::time::Duration::from_secs(10),
            "the automatic re-launch probe budget must be ~3s, took {elapsed:?}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// MIN-3: one poisoned live-counter lock must not kill the tick loop (the WebUI
    /// tick thread dies silently on any unwrap). Poison recovery — the house
    /// pattern (`unwrap_or_else(|p| p.into_inner())`) — at every live-counter site.
    #[test]
    fn tick_survives_a_poisoned_live_counter() {
        let d = temp_dir("poison-tick");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.downloads_dir = d.join("dl").to_string_lossy().into_owned();
        let id = e
            .add(NewDownload {
                url: "https://x.test/p.bin".into(),
                file_name: "p.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        {
            let item = e.store.find_mut(id).unwrap();
            item.state = DownloadState::Downloading;
            item.total_size = 10;
            item.seg = vec![SegmentState::new(0, 0, 9)];
        }
        // a live (unset) cancel flag — the registered-worker shape; without it the
        // zombie re-launch would own this item and the fold branch never runs
        e.cancel_flags
            .lock()
            .unwrap()
            .insert(id, Arc::new(std::sync::atomic::AtomicBool::new(false)));
        // poison the received map exactly like a panicking worker would
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _g = e.live.received.lock().unwrap();
            panic!("deliberate poison of live.received");
        }));
        // RED: the shipped tick panicked on the poisoned unwrap;
        // GREEN: poison recovery folds the (recovered) counters and carries on.
        let _ = e.tick();
        assert_eq!(
            e.store.find(id).unwrap().state,
            DownloadState::Downloading,
            "the tick must survive the poisoned live counter"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// MIN-6: a duplicate-Resume add of an EXISTING torrent mirror with auto_start
    /// must return the existing id — start() refuses torrents, and the shipped tree
    /// propagated that refusal as a whole failed add().
    #[test]
    fn a_duplicate_torrent_resume_with_auto_start_returns_the_existing_id() {
        let d = temp_dir("torrent-dup");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let nd = NewDownload {
            url: "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567".into(),
            is_torrent: true,
            auto_start: false,
            ..Default::default()
        };
        let first = e.add(nd.clone()).unwrap();
        let nd2 = NewDownload {
            auto_start: true,
            ..nd
        };
        let second = e.add(nd2).unwrap();
        assert_eq!(
            first, second,
            "duplicate-Resume reuses the record — never a torrent error"
        );
        assert_eq!(e.list().len(), 1);
        std::fs::remove_dir_all(d).ok();
    }

    /// MIN-11 (first half): a failed FTP SIZE probe must clear a stale persisted
    /// total_size to −1 (unknown) — the shipped tree kept the old number a changed
    /// remote had outgrown, which later failed the assembly with a misleading byte
    /// mismatch.
    #[test]
    fn an_ftp_size_probe_failure_clears_the_stale_total_size() {
        let d = temp_dir("ftp-stale");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "ftp://127.0.0.1:1/pub/changed.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        e.store.find_mut(id).unwrap().total_size = 12345; // stale persisted value
        e.start(id).unwrap();
        assert_eq!(
            e.store.find(id).unwrap().total_size,
            -1,
            "probe failure must clear the stale total (unknown), not keep 12345"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_server_that_claims_more_than_it_serves_does_not_complete_silently() {
        // The benchmark's scenario: the HEAD length is honest, every 206 serves the honest
        // bytes but its Content-Range claims a total 64 KiB longer. The landed engine
        // planned from the HEAD, never asked for the invented tail, delivered an intact file
        // and exited 0 — it ignored the contradiction. The finalize sum check compares the
        // delivered bytes to the total the server itself reported.
        use std::io::{Read as _, Write as _};
        let total = 4096usize;
        let claimed = total + 65_536;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 8192];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                if req.starts_with("HEAD") {
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
                    );
                    s.write_all(head.as_bytes()).ok();
                    continue;
                }
                let head = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nContent-Range: bytes 0-{}/{claimed}\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n",
                    total - 1
                );
                s.write_all(head.as_bytes()).ok();
                s.write_all(&vec![0xEEu8; total]).ok();
            }
        });
        let d = temp_dir("sum-mismatch");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.downloads_dir = d.join("dl").to_string_lossy().into_owned();
        let id = e
            .add(NewDownload {
                url: format!("http://127.0.0.1:{port}/c.bin"),
                file_name: "c.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        e.start(id).unwrap();
        let verdict = wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Failed || i.state == DownloadState::Completed)
                .unwrap_or(false)
        });
        let item = e.store.find(id).cloned().unwrap();
        assert!(verdict, "the item must reach a verdict");
        assert_eq!(
            item.state,
            DownloadState::Failed,
            "a contradictory total must not complete silently: {:?}",
            item.error
        );
        assert!(item.error.contains("size-mismatch"), "{}", item.error);
        assert!(
            item.error.contains(&claimed.to_string()) && item.error.contains(&total.to_string()),
            "the error names both numbers: {}",
            item.error
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn every_test_in_this_module_actually_runs() {
        // Standing hazard in this module: a test inserted ABOVE a `fn` line steals that test's
        // `#[test]` attribute (or its attribute is duplicated). The victim then stops running
        // while the suite total still looks plausible, and the compiler only whispers
        // ("function is never used"). Three checks, all from the source plus the real harness:
        //   1. no two `#[test]` attributes in a row (the fingerprint of a stolen one);
        //   2. every fn in the tests module carries a test attribute unless it is a declared
        //      helper (so a stolen attribute leaves an undecorated test fn behind);
        //   3. every decorated fn is listed as a running test by the harness itself.
        const HELPERS: &[&str] = &[
            "temp_dir",
            "json_vec",
            "wait_until",
            "start_digest_fixture",
            "start_basic_fixture",
            "start_digest_user_fixture",
            "window_active_now",
            "reject_get_fixture",
            "concurrency_fixture",
            "range_fixture",
            "failing_fixture",
        ];
        let src = include_str!("download_engine.rs");
        let body = &src[src.find("mod tests {").expect("tests module")..];
        let lines: Vec<&str> = body.lines().collect();
        let mut problems: Vec<String> = Vec::new();
        let mut decorated: Vec<String> = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            let t = l.trim();
            if t == "#[test]" {
                if let Some(prev) = lines[..i].iter().rev().find(|p| !p.trim().is_empty()) {
                    if prev.trim() == "#[test]" {
                        problems.push(format!("two #[test] attributes in a row near `{}`", t));
                    }
                }
            }
            let Some(rest) = l
                .strip_prefix("    fn ")
                .or_else(|| l.strip_prefix("    async fn "))
            else {
                continue;
            };
            let Some(name) = rest.split(['(', '<']).next() else {
                continue;
            };
            // walk back over doc comments and blank lines to the nearest attribute
            let mut has_attr = false;
            for prev in lines[..i].iter().rev() {
                let pt = prev.trim();
                if pt.is_empty() || pt.starts_with("//") {
                    continue;
                }
                has_attr = pt.starts_with("#[");
                break;
            }
            if has_attr {
                decorated.push(name.to_string());
            } else if !HELPERS.contains(&name) {
                problems.push(format!(
                    "`{name}` has no test attribute and is not a declared helper"
                ));
            }
        }
        if problems.is_empty() {
            let exe = std::env::current_exe().expect("test binary path");
            let out = std::process::Command::new(exe)
                .args(["--list", "--format", "terse"])
                .output()
                .expect("run the harness list");
            let listed = String::from_utf8_lossy(&out.stdout);
            for name in &decorated {
                let want = format!("download_engine::tests::{name}: test");
                if !listed.lines().any(|l| l.trim() == want) {
                    problems.push(format!(
                        "`{name}` is decorated but the harness does not run it"
                    ));
                }
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("; "));
    }

    #[test]
    fn an_items_speed_is_measured_from_its_own_bytes_not_the_session_total() {
        // The row read the SESSION speed, which is 0 unless some pump happened to finish a
        // 500ms window, and which is one number for every row. An item's speed now comes
        // from that item's own byte counter.
        use std::io::{Read as _, Write as _};
        // 8 MiB: big enough that the item is still downloading while the rate is sampled
        let total = 8_388_608usize;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 8192];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                if req.starts_with("HEAD") {
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
                    );
                    s.write_all(head.as_bytes()).ok();
                    continue;
                }
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
                );
                s.write_all(head.as_bytes()).ok();
                let chunk = vec![0xABu8; 8192];
                let mut left = total;
                while left > 0 {
                    let k = left.min(chunk.len());
                    if s.write_all(&chunk[..k]).is_err() {
                        break;
                    }
                    left -= k;
                    // slow enough that the sample window sees real progress
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        });
        let d = temp_dir("item-speed");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.downloads_dir = d.join("dl").to_string_lossy().into_owned();
        let id = e
            .add(NewDownload {
                url: format!("http://127.0.0.1:{port}/c.bin"),
                file_name: "c.bin".into(),
                auto_start: false,
                // this server answers EVERY path with the full body, so a sidecar search
                // would eat the pump's window; speed sampling is the subject here
                sidecar_searched: true,
                ..Default::default()
            })
            .unwrap();
        let idle = e
            .add(NewDownload {
                url: "https://x.test/idle.bin".into(),
                file_name: "idle.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        e.start(id).unwrap();
        e.tick();
        // the first read only sets the baseline; the rate needs two samples apart in time
        let first = e.item_speed_bps(&id.to_string());
        // Wait for the item's own rate to APPEAR instead of sleeping a fixed 400 ms: in a
        // loaded 8-thread test binary the pump can be left without a second sample inside a
        // fixed window, and this test failed that way (it failed at 8 threads on the commit
        // that introduced it, with no sidecar work involved). The body is large enough that
        // the item cannot finish before the rate shows, so waiting cannot mask a real zero.
        let mut moving = 0;
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while std::time::Instant::now() < deadline {
            e.tick();
            moving = e.item_speed_bps(&id.to_string());
            if moving > 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(first, 0, "the baseline sample has nothing to divide by yet");
        assert!(
            moving > 0,
            "a downloading item must report its own speed, got {moving}"
        );
        assert_eq!(
            e.item_speed_bps(&idle.to_string()),
            0,
            "an idle item reports 0, it does not inherit another item's speed"
        );
        e.pause(id).ok();
        std::fs::remove_dir_all(d).ok();
    }

    /// X-NEW-3 (round-3 cross-review): the E-1 fold must clear the item's STALE
    /// LIVE counters (received / finished_segments), not only failed_items +
    /// the cancel flag. A stale counter left behind would fold into a
    /// re-plan-from-zero resume and produce premature done flags. RED: with the
    /// old fold, both maps still held the id after the failure was folded.
    #[test]
    fn the_all_pump_failure_fold_clears_the_stale_live_counters() {
        use std::io::{Read as _, Write as _};
        use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        // what the SERVER actually saw — the assertion below names it, so a run that never
        // reached the fold can say whether the worker never asked, or asked and was ignored.
        let heads = std::sync::Arc::new(AtomicUsize::new(0));
        let gets = std::sync::Arc::new(AtomicUsize::new(0));
        let heads_srv = heads.clone();
        let gets_srv = gets.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                if req.starts_with("HEAD") {
                    heads_srv.fetch_add(1, AtomicOrdering::SeqCst);
                } else {
                    gets_srv.fetch_add(1, AtomicOrdering::SeqCst);
                }
                let reply = if req.starts_with("HEAD") {
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Length: 8\r\nConnection: close\r\n\r\n".to_string()
                } else {
                    "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                };
                let _ = s.write_all(reply.as_bytes());
            }
        });
        let d = temp_dir("seg-all-fail-counters");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.downloads_dir = d.join("dl").to_string_lossy().into_owned();
        let id = e
            .add(NewDownload {
                url: format!("http://127.0.0.1:{port}/c.bin"),
                file_name: "c.bin".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        // the stale counters a previous plan could have left behind
        e.live
            .received
            .lock()
            .unwrap()
            .insert(id.to_string(), 12345);
        e.live
            .finished_segments
            .lock()
            .unwrap()
            .insert(id.to_string(), std::iter::once(0usize).collect());
        let t0 = std::time::Instant::now();
        e.start(id).unwrap();
        // X-NEW-3 (deterministic RED on the landed code): the FIRST tick after start must
        // never read a counter left by an earlier plan as this plan's progress. A stale
        // received=12345 against this 8-byte plan completed the item before its first byte
        // arrived. The old test only caught that when the worker happened to lose the race,
        // which is why it failed at 8 threads and passed alone.
        e.tick();
        assert_ne!(
            e.store.find(id).map(|i| i.state),
            Some(DownloadState::Completed),
            "a stale live counter must never complete a fresh plan"
        );
        let ok = wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Failed)
                .unwrap_or(false)
        });
        assert!(
            ok,
            "the item must reach Failed via the tick fold: state={:?} error={:?} heads={} gets={} \
             cancel_flag={} failed_registry={} elapsed_ms={}",
            e.store.find(id).map(|i| i.state),
            e.store.find(id).map(|i| i.error.clone()),
            heads.load(AtomicOrdering::SeqCst),
            gets.load(AtomicOrdering::SeqCst),
            e.cancel_flags
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains_key(&id),
            e.live
                .failed_items
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains_key(&id.to_string()),
            t0.elapsed().as_millis()
        );
        assert!(
            !e.live
                .received
                .lock()
                .unwrap()
                .contains_key(&id.to_string()),
            "the fold must clear the stale received counter (X-NEW-3)"
        );
        assert!(
            !e.live
                .finished_segments
                .lock()
                .unwrap()
                .contains_key(&id.to_string()),
            "the fold must clear the stale finished_segments registry (X-NEW-3)"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// X-NEW-2 (round-3 cross-review): a direct `video.ts` item of URL A and an
    /// `video.m3u8` item of URL B in the SAME folder — add() saw no collision
    /// (E-5 compares the .m3u8 name), but B's start renames to `video.ts`, which
    /// IS A's target. start_hls must uniquify B to `video (1).ts`; A's target is
    /// untouched. RED: with the old start_hls, B took `video.ts` and shared the
    /// target path with A.
    #[test]
    fn an_hls_output_colliding_with_a_different_items_target_is_uniquified() {
        use std::io::{Read as _, Write as _};
        // one server, two paths: /video.ts answers a tiny body; /video.m3u8
        // answers 404 (the job fails AFTER the rename — the test pins the NAME).
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let reply = if req.contains("/video.ts") && req.starts_with("HEAD") {
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Length: 4\r\nConnection: close\r\n\r\n".to_string()
                } else if req.contains("/video.m3u8") {
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        .to_string()
                } else {
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 4\r\nConnection: close\r\n\r\naaaa".to_string()
                };
                let _ = s.write_all(reply.as_bytes());
            }
        });
        let d = temp_dir("hls-collide-uniquify");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.downloads_dir = d.join("dl").to_string_lossy().into_owned();
        let a = e
            .add(NewDownload {
                url: format!("http://127.0.0.1:{port}/video.ts"),
                file_name: "video.ts".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        let b = e
            .add(NewDownload {
                url: format!("http://127.0.0.1:{port}/video.m3u8"),
                file_name: "video.m3u8".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        // B's start renames .m3u8 → .ts; A's stored target is video.ts
        e.start(b).unwrap();
        assert_eq!(
            e.store.find(b).unwrap().file_name,
            "video(1).ts",
            "the HLS .ts target must be uniquified against the other-url item (X-NEW-2; the store's numbered_name convention)"
        );
        assert_eq!(
            e.store.find(a).unwrap().file_name,
            "video.ts",
            "the other item's target must stay untouched"
        );
        // resume idempotency: a second start of B lands on the SAME (1) name
        e.start(b).unwrap();
        assert_eq!(
            e.store.find(b).unwrap().file_name,
            "video(1).ts",
            "the renamed target must be idempotent across restarts (E-2)"
        );
        let _ = a;
        std::fs::remove_dir_all(d).ok();
    }
}
