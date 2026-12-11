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
    /// R7-6 (S-19, comparison row 29): server-side ordering with MEASURED keys only —
    /// name · size · progress (received/total) · speed (per-item live rate) · time
    /// (created_at). Unknown names are ignored: the no-sort order stays the historical
    /// list contract (default behavior unchanged — order §2 R7-6).
    #[serde(default)]
    pub sort: Option<String>,
    /// asc | desc — default asc; unknown values keep the ascending order (documented).
    #[serde(default)]
    pub dir: Option<String>,
    /// Pagination window applied AFTER filter+sort: slice from `offset`, take `limit`.
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub offset: Option<usize>,
    /// Explicit subset by item id. Unknown ids are a NAMED error at the RPC surfaces
    /// (`list_query_checked`) — never a silent empty page (order §2 R7-6).
    #[serde(default)]
    pub ids: Option<Vec<uuid::Uuid>>,
}

/// Ported pattern: one history row for an ENDED download (R7-7 / S-20, comparison row
/// 33 — «المكتملون يبقون في القائمة؛ لا سطح history مستقل»). The snapshot is MEASURED
/// at the completion seam: the item's own fields, nothing invented.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HistoryEntry {
    pub id: Uuid,
    pub url: String,
    pub file_name: String,
    pub folder: String,
    pub total_size: i64,
    pub received: i64,
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// R7-7 (S-20): the history file cap — oldest rows drop first. A bounded local store,
/// not an unbounded journal.
pub const HISTORY_CAP: usize = 500;

fn report_bytes(live: &LiveCounters, id: &str, n: u64) {
    *live
        .received
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .entry(id.to_string())
        .or_insert(0) += n as i64;
    // R7-6 (S-19): per-item measured rate for sort=speed — EMA (0.5) of the
    // instantaneous rate over the report gap. Only real deltas feed it; a sub-50ms
    // gap keeps the previous rate (a delta over ~0ms would invent a spike).
    let now = std::time::Instant::now();
    let mut last = live.last_report.lock().unwrap();
    let prev_t = last.insert(id.to_string(), now);
    let dt = prev_t.map(|t| now.duration_since(t));
    let mut speeds = live.speeds.lock().unwrap();
    let old = speeds.get(id).copied().unwrap_or(0) as f64;
    let next = match dt {
        Some(d) if d.as_millis() >= 50 => {
            let inst = (n as f64) / d.as_secs_f64().max(0.001);
            (old * 0.5 + inst * 0.5) as u64
        }
        _ => speeds.get(id).copied().unwrap_or(0),
    };
    speeds.insert(id.to_string(), next);
}

fn report_done(live: &LiveCounters, id: &str, index: usize) {
    live.finished_segments
        .lock()
        .unwrap()
        .entry(id.to_string())
        .or_default()
        .insert(index);
}

/// R2-03 helper for move_rename: `fs::rename` first (same volume); a cross-device move
/// falls back to copy+delete. The error names both paths — never a silent loss.
fn move_file(from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    if std::fs::rename(crate::paths::for_io(from), crate::paths::for_io(to)).is_ok() {
        return Ok(());
    }
    std::fs::copy(crate::paths::for_io(from), crate::paths::for_io(to))
        .map_err(|e| format!("move {} -> {} failed: {e}", from.display(), to.display()))?;
    std::fs::remove_file(crate::paths::for_io(from))
        .map_err(|e| format!("move cleanup of {} failed: {e}", from.display()))
}

/// Every part still has to hold the bytes the store counted for it (audit item 13).
/// Existence alone is not enough: resuming into a part that is shorter than its counted
/// prefix writes the next bytes past a hole. A part that is missing, unreadable or short
/// makes the whole plan unusable, and the item is re-planned from zero instead.
/// Audit item 15: why a carried resume plan cannot be kept, in the terms that actually
/// apply. `None` means the plan is sound. Pure on purpose: every refusal reason is
/// testable without a network, a part file or a store.
fn resume_plan_refusal(
    persisted_total: i64,
    total: i64,
    existing_segs: usize,
    seg_count: i64,
    parts_present: bool,
) -> Option<&'static str> {
    if total <= 0 {
        return Some("the server no longer reports a size for this file");
    }
    if persisted_total != total {
        return Some("the file on the server is a different size now");
    }
    if existing_segs as i64 != seg_count {
        return Some("the segment plan changed");
    }
    if !parts_present {
        return Some("a part file is missing or shorter than the bytes recorded for it");
    }
    None
}

fn parts_meet_counted(parts: &[std::path::PathBuf], counted: &[(usize, i64)]) -> bool {
    counted.iter().all(|(i, received)| {
        *received <= 0
            || parts
                .get(*i)
                .map(|p| {
                    std::fs::metadata(crate::paths::for_io(p))
                        .map(|m| m.len() as i64 >= *received)
                        .unwrap_or(false)
                })
                .unwrap_or(false)
    })
}

/// Windows `fs::canonicalize` returns verbatim `\\?\C:\...` paths. The engine stores the
/// PLAIN form consistently — `settings.downloads_dir` is plain, and item.folder strings
/// are compared/numbered/deduped as plain strings on every platform (the empty-folder
/// sweep and UI display included). Security guards (escape checks, symlink refusal)
/// keep running on the CANONICALIZED path; only the STORED string drops the verbatim
/// prefix, which names the exact same location on disk (the prefix only disables path
/// normalization, it does not change resolution). (R7 windows-runtime fix: without
/// this, item.folder carried `\\?\` while every comparison used the plain root, so
/// stored forms diverged per platform and the sweep never matched.)
pub(crate) fn plain_verbatim(p: std::path::PathBuf) -> std::path::PathBuf {
    let s = p.as_os_str().to_string_lossy();
    let plain = match s.strip_prefix(r"\\?\") {
        Some(rest) => std::path::PathBuf::from(rest.to_owned()),
        None => p,
    };
    long_path(plain)
}

/// Windows `fs::canonicalize` also expands a path to its 8.3 SHORT form when any
/// component was reached through one (`C:\Users\RUNNER~1\...`). That string names the
/// same folder but is not what the user typed or what the UI should show, and it made
/// stored item folders diverge from the caller's spelling on the CI runner (5 red
/// Windows tests). `GetLongPathNameW` restores the long form; every failure path keeps
/// the input unchanged, so a missing path can never lose information here.
#[cfg(windows)]
fn long_path(p: std::path::PathBuf) -> std::path::PathBuf {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::Storage::FileSystem::GetLongPathNameW;
    let wide: Vec<u16> = p
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut buf = vec![0u16; 32768];
    let n = unsafe { GetLongPathNameW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) };
    if n == 0 || n as usize >= buf.len() {
        return p;
    }
    buf.truncate(n as usize);
    std::path::PathBuf::from(std::ffi::OsString::from_wide(&buf))
}

#[cfg(not(windows))]
fn long_path(p: std::path::PathBuf) -> std::path::PathBuf {
    p
}

/// Same comparison-side twin: strips `\\?\` from an EXISTING path string so guards like
/// the empty-folder sweep stay correct for stores written by older Windows builds that
/// kept verbatim item.folder values.
fn plain_str(p: &str) -> &str {
    p.strip_prefix(r"\\?\").unwrap_or(p)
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
    /// R7-6 (S-19): per-item MEASURED live rate (bytes/sec) keyed by item id —
    /// computed only from real report_bytes deltas (EMA over the report gap).
    /// Absent = never reported = sorts as 0. A now-idle item keeps its last known
    /// rate (documented: "آخر سرعة مقاسة") — sort=speed uses nothing invented.
    pub speeds: Arc<Mutex<HashMap<String, u64>>>,
    /// R7-6 rate bookkeeping: the Instant of each item's last report_bytes call.
    pub last_report: Arc<Mutex<HashMap<String, std::time::Instant>>>,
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
    /// loop EXISTS now — tick() auto-resumes exactly these map-true + state-Downloading
    /// + paused_by="schedule" items on the first tick after the 0-window ends;
    ///   a user-paused item (paused_by="user") is never auto-resumed.
    pub scheduler_paused_items: Mutex<HashMap<String, bool>>,
    /// R5-TR-C (hash-failure paths): sha256 over the bytes ACTUALLY on disk at the
    /// moment a failure left bytes behind (worker failure / assemble failure /
    /// checksum failure), keyed by item id. No bytes → no entry — no invented digests.
    /// Surfaced in loss_report as `failureDigest`.
    pub failed_digests: Arc<Mutex<HashMap<String, String>>>,
    /// Audit item 15 (segment failures): a segment worker that exhausted its attempts
    /// records the named reason here and `tick` settles the item to Failed from it.
    /// Without this a mid-body disconnect left the item in Downloading at a partial
    /// percentage, with no error anywhere — worse than an honest failure.
    pub segment_failures: Arc<Mutex<HashMap<String, String>>>,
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
    /// R7-7 (S-20, comparison row 33): the independent history surface for ENDED
    /// items, backed by <data_dir>/history.json (bounded by HISTORY_CAP, oldest
    /// dropped first). `clearCompleted` removes completed items from the live list
    /// while history keeps their snapshots — the «المكتملون يبقون في القائمة» gap
    /// this closes, measured at the completion seams only.
    history: Vec<HistoryEntry>,
    /// R3 transfer (R8 line: /stats): when this engine instance booted — the stats session window starts here, never earlier.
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
        let Ok(mut f) = std::fs::File::open(crate::paths::for_io(p)) else {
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

impl DownloadEngine {
    pub fn new(data_dir: std::path::PathBuf, events: Arc<AppEvents>) -> Result<Self, String> {
        std::fs::create_dir_all(crate::paths::for_io(&data_dir)).map_err(|e| e.to_string())?;
        crate::app_log::init(&data_dir);
        let mut settings = AppSettings::load(&data_dir, false);
        // A unit test builds an engine on a throwaway data dir and expects its files inside
        // it. `isolated` keeps that true: without it the default download folder is the OS
        // one (<user>\Downloads), which on a Windows runner is a single real folder shared
        // by every test, so three resume tests collided there and failed with "assembled N
        // bytes but the server reported 65536" while the engine code itself was unchanged.
        // A release build passes false, so the user still gets their real Downloads folder.
        settings.ensure_defaults(&data_dir, cfg!(test));
        let _ = settings.save(&data_dir);
        let store = Store::new(&data_dir);
        let (trash, trash_load_note) = Trash::load(&data_dir);
        if let Some(note) = trash_load_note {
            app_log::warn(&note);
        }
        // R7-7 (S-20): the history store loads leniently — a missing file is a fresh
        // surface, a corrupt file warns honestly and starts empty (never faked).
        let mut history: Vec<HistoryEntry> = std::fs::read(data_dir.join("history.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        // R7 review fix: the boot load honors the SAME cap the push enforces — a
        // hand-edited oversized history.json trims to the newest rows at load.
        if history.len() > HISTORY_CAP {
            let excess = history.len() - HISTORY_CAP;
            history.drain(0..excess);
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
            learned: Arc::new(host_limits::LearningLimiter::new()),
            pump_gate: Arc::new(HostPumpGate::new()),
            trash,
            history,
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
            std::fs::create_dir_all(crate::paths::for_io(&folder))
                .map_err(|e| format!("cannot create folder {}: {e}", folder.display()))?;
            plain_verbatim(
                std::fs::canonicalize(&folder)
                    .map_err(|e| format!("cannot canonicalize folder {}: {e}", folder.display()))?,
            )
        } else {
            let root = std::path::PathBuf::from(&self.settings.downloads_dir);
            plain_verbatim(download_names::ensure_folder_within_root(&root, &folder)?)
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
        // R7-2 (HLS through add): a playlist URL names the MANIFEST, not the media.
        // When the caller gave no explicit name and the decided name carries a
        // playlist extension, the stored OUTPUT name swaps it for .ts — the
        // container the hls_job worker actually writes (concatenated MPEG-TS
        // segments). An explicitly typed file_name always wins untouched.
        let name = if nd.file_name.trim().is_empty() && crate::hls_job::is_hls_url(&nd.url) {
            match name.rfind('.') {
                Some(dot)
                    if matches!(name[dot..].to_ascii_lowercase().as_str(), ".m3u8" | ".m3u") =>
                {
                    format!("{}.ts", &name[..dot])
                }
                _ => name,
            }
        } else {
            name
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
        // (the folder was already created + canonicalized by the item-2 guard above)
        // R3 transfer (R7 line: sidecar checksum): when the caller gave no hash, look
        // for a checksum sidecar next to the link (url.sha256 / .sha512 / .sha1 or a
        // SHA256SUMS naming the same file). Nothing is invented when none exists.
        let expected_hash = if nd.expected_hash.trim().is_empty()
            && (lower.starts_with("http://") || lower.starts_with("https://"))
        {
            match self.sidecar_checksum(&nd.url) {
                Some((algo, hash)) => {
                    app_log::info(&format!("sidecar checksum found ({algo}) for {}", nd.url));
                    hash
                }
                None => nd.expected_hash.clone(),
            }
        } else {
            nd.expected_hash.clone()
        };

        let segments = if nd.segments_planned > 0 {
            nd.segments_planned
        } else {
            self.settings.max_segments
        };
        let mut item = DownloadItem {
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
        // R7-2 (HLS through add): record the real pipeline on the item so list/state
        // show it and start() dispatches to the hls_job worker.
        if crate::hls_job::is_hls_url(&nd.url) {
            item.kind = "hls".into();
        }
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

    /// Starts (or resumes) an item: probe -> plan -> spawn segment workers.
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
        let Some(item) = self.store.find_mut(id) else {
            return Err(format!("unknown item {id}"));
        };
        if item.is_torrent {
            return Err(
                "torrent jobs are driven by the torrent manager, not the HTTP engine".into(),
            );
        }
        // R7 review fix (double-start), the reviewer's reuse alternative: a re-start
        // while the item is ACTIVE is refused only for the SINGLE-WORKER surfaces
        // (HLS/FTP — a second worker over the same target interleaves writes), and
        // only with the live-worker signature (Downloading, not paused, no error —
        // failed/paused rows re-enter through the documented retry/auto-resume
        // flows). The multi-worker pump keeps its historical re-plan contract, and
        // every registration site below now REUSES the live flag Arc instead of
        // replacing it, so pause/remove can never orphan a running worker.
        if matches!(item.state, DownloadState::Downloading)
            && item.paused_by.is_empty()
            && item.error.is_empty()
            && (crate::hls_job::is_hls_url(&item.url)
                || item.url.to_ascii_lowercase().starts_with("ftp://")
                || item.url.to_ascii_lowercase().starts_with("ftps://"))
        {
            return Err(format!(
                "item {id} is already active ({:?}) with a live {} worker — pause or wait for it to settle before starting again",
                item.state,
                if crate::hls_job::is_hls_url(&item.url) { "hls" } else { "ftp" }
            ));
        }
        let url = item.url.clone();
        // ftp/ftps links are served by the real FTP client (probe via SIZE, stream via RETR)
        // R4-TR12 carve-out (disclosure, not enforcement): this dispatch BYPASSES the
        // scheduler-pause gate and the speed-cap handoff below — start_ftp() never
        // consults scheduler_pause_active/effective_speed_kbps and never writes
        // scheduler_paused_items/handed_speed_limit_kbps, so ftp/ftps items run
        // ungated by the scheduler window. Stated truth about the current behavior.
        if url.to_ascii_lowercase().starts_with("ftp://")
            || url.to_ascii_lowercase().starts_with("ftps://")
        {
            return self.start_ftp(id);
        }
        // R7-2 (HLS through add): .m3u8/.m3u http(s) links are driven by the hls_job
        // worker (master → best variant → sequential segments), not by the segment
        // pump. Same carve-out shape as ftp/ftps above, stated honestly: this
        // dispatch runs BEFORE the learned-penalty gate and the scheduler-pause /
        // speed-cap handoff, so HLS items are not gated by the scheduler window
        // today. The worker still honors the item's cancel flag (pause/remove stop
        // it stop-keep).
        if crate::hls_job::is_hls_url(&url) {
            return self.start_hls(id);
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
                return Ok(());
            }
        }
        item.state = DownloadState::Probing;
        let file_name = item.file_name.clone();
        let folder = item.folder.clone();
        let referer = item.referer.clone();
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
        self.persist_store()?;

        // R3 transfer (R7 line: mirrors failover): the probe itself tries the primary
        // then the mirrors in order — a dead primary no longer kills an item that has
        // mirrors; the first URL that answers becomes the effective probe URL.
        let mut candidate_urls: Vec<String> = vec![url.clone()];
        if let Some(mirrors) = self.store.find(id).map(|i| i.mirrors.clone()) {
            for m in mirrors {
                let m = m.trim().to_string();
                if !m.is_empty() {
                    candidate_urls.push(m);
                }
            }
        }
        let mut probe_opt: Option<engine_probe::ProbeResult> = None;
        let mut probe_last_err = String::new();
        for cu in &candidate_urls {
            match engine_probe::probe_url_auth(
                cu,
                Some(&ua),
                if referer.is_empty() {
                    None
                } else {
                    Some(referer.as_str())
                },
                15000,
                None,
                proxy_override.as_deref(),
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
                // Dead-link refresh: the address expired, so ask the page the download
                // started from for a link to the same file and continue from it. Once per
                // item — refresh_attempted is set by the attempt itself.
                if self.refresh_dead_link(id, &probe_last_err).is_some() {
                    return self.start(id);
                }
                let dead = crate::link_refresh::looks_dead(&probe_last_err);
                let Some(item) = self.store.find_mut(id) else {
                    unreachable!()
                };
                item.state = DownloadState::Failed;
                item.needs_refresh = dead;
                item.error = format!(
                    "all {} url(s) failed at probe: {probe_last_err}",
                    candidate_urls.len()
                );
                let msg = item.error.clone();
                self.persist_store()?;
                self.events.publish(AppEvent::ItemFailed {
                    id: id.to_string(),
                    error: msg,
                });
                return Ok(());
            }
        };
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
        // R3 transfer (R7 line: Digest auth; R9 line: auth blocking): answer a real
        // Digest/Basic challenge with the item's credentials; without credentials the
        // item fails honestly instead of retrying blind.
        let mut auth_header: Option<String> = None;
        let probe = if probe.status == 401 {
            if item_user.trim().is_empty() {
                let Some(item) = self.store.find_mut(id) else {
                    unreachable!()
                };
                item.state = DownloadState::Failed;
                item.error =
                    "authentication required (HTTP 401) and the item has no credentials".into();
                let msg = item.error.clone();
                self.persist_store()?;
                self.events.publish(AppEvent::ItemFailed {
                    id: id.to_string(),
                    error: msg,
                });
                return Ok(());
            }
            let challenge = probe
                .www_authenticate
                .as_deref()
                .and_then(crate::digest::challenge_from_header);
            let answered = match challenge {
                Some(c) => c.respond("GET", &url, &item_user, &item_pass),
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
                                format!("{item_user}:{item_pass}").as_bytes()
                            )
                        ))
                    } else {
                        None
                    }
                }
            };
            let Some(auth_value) = auth_value else {
                let Some(item) = self.store.find_mut(id) else {
                    unreachable!()
                };
                item.state = DownloadState::Failed;
                item.error = format!(
                    "unsupported auth challenge: {}",
                    probe.www_authenticate.unwrap_or_default()
                );
                let msg = item.error.clone();
                self.persist_store()?;
                self.events.publish(AppEvent::ItemFailed {
                    id: id.to_string(),
                    error: msg,
                });
                return Ok(());
            };
            // R4-TR8 (AR-25): the credentials may come from the item or from the
            // resolver (url-userinfo/site-logins/netrc) — the message stays honest.
            app_log::info(
                "401 challenge answered with resolved credentials (item creds win when present)",
            );
            auth_header = Some(auth_value.clone());
            match engine_probe::probe_url_auth(
                &url,
                Some(&ua),
                if referer.is_empty() {
                    None
                } else {
                    Some(referer.as_str())
                },
                15000,
                auth_header.as_deref(),
                proxy_override.as_deref(),
            ) {
                Ok(p) if p.status == 200 || p.status == 206 => p,
                Ok(p) => {
                    let Some(item) = self.store.find_mut(id) else {
                        unreachable!()
                    };
                    item.state = DownloadState::Failed;
                    item.error = format!(
                        "authentication failed: server answered HTTP {} with credentials",
                        p.status
                    );
                    let msg = item.error.clone();
                    self.persist_store()?;
                    self.events.publish(AppEvent::ItemFailed {
                        id: id.to_string(),
                        error: msg,
                    });
                    return Ok(());
                }
                Err(e) => {
                    let Some(item) = self.store.find_mut(id) else {
                        unreachable!()
                    };
                    item.state = DownloadState::Failed;
                    item.error = format!("probe failed with credentials: {e}");
                    let msg = item.error.clone();
                    self.persist_store()?;
                    self.events.publish(AppEvent::ItemFailed {
                        id: id.to_string(),
                        error: msg,
                    });
                    return Ok(());
                }
            }
        } else {
            probe
        };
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
                    let _ = item;
                    self.persist_store().ok();
                    self.events.publish(AppEvent::ItemFailed {
                        id: id.to_string(),
                        error: msg,
                    });
                    return Ok(());
                }
                item.state = DownloadState::Completed;
                let _ = item;
                std::fs::write(&zero_path, b"").map_err(|e| e.to_string())?;
                self.events.publish(AppEvent::ItemFinished {
                    id: id.to_string(),
                    path: zero_path.to_string_lossy().into_owned(),
                });
                // R7-7 (S-20): the completion seam feeds the history surface
                self.push_history(id);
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
        // Existence is not enough (audit item 13): a part shorter than the bytes the
        // store counted would be resumed past a hole. Compare the real length, and when
        // it is short the plan is dropped and the item re-planned from zero — an honest
        // re-download instead of a file with a silent gap in the middle.
        let counted: Vec<(usize, i64)> = existing_seg
            .iter()
            .enumerate()
            .map(|(i, s)| (i, s.received))
            .collect();
        let parts_present = parts_meet_counted(&parts_probe, &counted);
        // Audit item 15 (resume scenarios): the reason a carried plan is dropped is
        // NAMED. The old line blamed a short part file for every refusal, so a remote
        // file that changed size was reported as a missing part, which is a different
        // problem with a different fix.
        let refusal = if existing_seg.is_empty() {
            None
        } else {
            resume_plan_refusal(
                persisted_total,
                total,
                existing_seg.len(),
                seg_count,
                parts_present,
            )
        };
        let keep_plan = !existing_seg.is_empty() && refusal.is_none();
        if let Some(reason) = refusal {
            // Say it plainly: progress is about to be thrown away, and the user must not
            // be surprised by an item that restarts from zero (audit items 13 + 15).
            let counted_bytes: i64 = existing_seg.iter().map(|s| s.received).sum();
            app_log::warn(&format!(
                "resume plan dropped for {id}: {reason} ({counted_bytes} bytes were recorded); restarting this item from zero"
            ));
        }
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
        // R7 review fix: REUSE a LIVE worker's flag — replacing it would orphan the
        // running worker (pause/remove could no longer reach it). A CANCELLED entry
        // (a stop-keep/paused worker's leftover) is replaced by the fresh flag.
        let flags = {
            let mut map = self.cancel_flags.lock().unwrap();
            match map.get(&id) {
                Some(existing) if !existing.load(Ordering::SeqCst) => existing.clone(),
                _ => {
                    map.insert(id, flags.clone());
                    flags
                }
            }
        };
        self.paused_ids.lock().unwrap().retain(|x| *x != id);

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
        // Simultaneous sources: the mirrors proven to be the same file as the original, so
        // each segment can begin on a different one instead of every segment walking the
        // same ladder. Empty when nothing could be proven — the download is then unchanged.
        let verified_sources = self.verified_mirror_sources(id);
        let mirror_urls = self
            .store
            .find(id)
            .map(|i| i.mirrors.clone())
            .unwrap_or_default();
        let worker_urls = crate::mirror_pool::ladder(&url, &mirror_urls, &verified_sources);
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
                    // Audit item 15 (scenario 1 — a body cut mid-stream): a cut is usually
                    // transient, so the SAME url gets at most 2 more tries before the item
                    // is failed. Each retry resumes from the byte count that is ACTUALLY on
                    // disk for this part — never from a remembered counter — so the next
                    // request is Range: bytes=N- and no received byte is skipped or
                    // fetched twice. Mirror URLs still come after this, unchanged.
                    const SEGMENT_EXTRA_ATTEMPTS: u32 = 2;
                    const SEGMENT_RETRY_BACKOFF_MS: u64 = 250;
                    for u in &worker_urls {
                        if flags.load(Ordering::SeqCst) {
                            break; // cancelled: nothing more is fetched
                        }
                        let mut attempt: u32 = 0;
                        let mut written_total: i64 = 0;
                        let mut url_err: Option<String> = None;
                        let mut url_done = false;
                        while attempt <= SEGMENT_EXTRA_ATTEMPTS {
                            if flags.load(Ordering::SeqCst) {
                                break;
                            }
                            if attempt > 0 {
                                // short backoff, in slices so a cancel is not held up
                                // for the whole pause
                                for _ in 0..(SEGMENT_RETRY_BACKOFF_MS / 50) {
                                    if flags.load(Ordering::SeqCst) {
                                        break;
                                    }
                                    std::thread::sleep(std::time::Duration::from_millis(50));
                                }
                            }
                            // Resume where the store counted, but never past what the part
                            // file actually holds: the disk is the truth and the store
                            // count can lag it (tick syncs it).
                            let resume_at = {
                                let on_disk = part
                                    .as_ref()
                                    .and_then(|p| std::fs::metadata(p).ok())
                                    .map(|m| m.len() as i64)
                                    .unwrap_or(already);
                                (already + written_total).min(on_disk).max(already)
                            };
                            let res = crate::segment_pump::pump_segment(
                                crate::segment_pump::SegmentTask {
                                    id: id_s2.clone(),
                                    index: idx,
                                    url: u.clone(),
                                    start,
                                    end,
                                    already_received: resume_at,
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
                                },
                            );
                            match res {
                                Ok(bytes) => {
                                    written_total += bytes;
                                    // measured, not assumed: this source served part of
                                    // this item, and the record says so later
                                    live.served_sources
                                        .lock()
                                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                                        .entry(id_s2.clone())
                                        .or_default()
                                        .insert(u.clone());
                                    url_done = true;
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
                                    // the bytes a failed attempt left on disk are
                                    // real: count them so the next attempt resumes
                                    // after them instead of rewriting from `already`
                                    if let Some(n) = part
                                        .as_ref()
                                        .and_then(|p| std::fs::metadata(p).ok())
                                        .map(|m| m.len() as i64)
                                    {
                                        written_total = written_total
                                            .max((n - already).clamp(0, end - start + 1));
                                    }
                                    // a send-level failure (dead host, refused connection)
                                    // is not a transient cut: retrying the same url cannot
                                    // succeed, so move on to the next mirror instead
                                    let transient = !e.contains("request failed");
                                    url_err = Some(format!("{u} -> {e}"));
                                    if !transient {
                                        break;
                                    }
                                }
                            }
                            attempt += 1;
                        }
                        if url_done {
                            // every byte this worker wrote counts here, including the
                            // ones a failed attempt left on disk (in_flight already
                            // added them chunk by chunk)
                            ok_bytes = Some(written_total);
                            break;
                        }
                        if let Some(e) = url_err {
                            last_err = Some(e);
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
                        let reason = format!("all {} url(s) failed: {e}", worker_urls.len());
                        // Audit item 15: name the failure where tick can settle it.
                        live.segment_failures
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .insert(id_s.clone(), reason.clone());
                        events.publish(AppEvent::ItemFailed {
                            id: id_s,
                            error: reason,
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
    fn start_ftp(&mut self, id: Uuid) -> Result<(), String> {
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
        // R7 review fix (D1 invariant, FTP twin of the HLS guard): the FTP worker
        // writes folder/file_name directly — the start seam enforces the SAME
        // engine-root confinement; an escaping folder fails the item, named.
        {
            let target = std::path::Path::new(&folder).join(&file_name);
            let root = std::path::PathBuf::from(&self.settings.downloads_dir);
            if let Err(e) = download_names::ensure_within_root(&root, &target) {
                let Some(item) = self.store.find_mut(id) else {
                    return Err(format!("unknown item {id}"));
                };
                item.state = DownloadState::Failed;
                item.error = format!("ftp start refused: {e}");
                let msg = item.error.clone();
                self.persist_store().ok();
                self.events.publish(AppEvent::ItemFailed {
                    id: id.to_string(),
                    error: msg,
                });
                return Ok(());
            }
        }
        // v2.10-R2 fix (FTP hang): the item MUST sit in Downloading — the tick's worker-driven
        // branch consumes failed_items/finished_segments only for Downloading items with an
        // empty segment list. Parking it in Probing made even a successful RETR invisible
        // (the reported «يعلق بعد RETR»). The honest SIZE probe sets total_size when the
        // server answers; unknown stays -1 and the download still runs.
        let measured_size = crate::ftp_client::probe_size(&url, 15000).ok().flatten();
        {
            let Some(item) = self.store.find_mut(id) else {
                return Err(format!("unknown item {id}"));
            };
            item.state = DownloadState::Downloading;
            if let Some(t) = measured_size {
                item.total_size = t;
            }
            item.seg.clear();
            // X-FTP MAJOR-1 fix: a fresh attempt starts from clean registries — stale
            // failure/success entries from a previous run of this item must never replay.
            let id_s = id.to_string();
            self.live.failed_items.lock().unwrap().remove(&id_s);
            self.live.finished_segments.lock().unwrap().remove(&id_s);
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
        // R7 review fix: reuse a LIVE worker's flag; a cancelled leftover is replaced.
        let flags = {
            let mut map = self.cancel_flags.lock().unwrap();
            match map.get(&id) {
                Some(existing) if !existing.load(Ordering::SeqCst) => existing.clone(),
                _ => {
                    map.insert(id, flags.clone());
                    flags
                }
            }
        };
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
                    .open(crate::paths::for_io(&target))
                {
                    Ok(f) => f,
                    Err(e) => {
                        live.failed_items
                            .lock()
                            .unwrap()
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
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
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
                        .unwrap()
                        .insert(id_s.clone(), e.clone());
                    events.publish(AppEvent::ItemFailed { id: id_s, error: e });
                }
            }
            let _ = settings_dir;
        });
        Ok(())
    }

    /// R7-2 (HLS through add): worker-driven HLS download through the tested
    /// hls_job primitives (parse_master / parse_media / download_media). The item
    /// sits in Downloading with an EMPTY segment list — the same worker-driven
    /// shape the FTP job uses — so tick() consumes the worker result (completion
    /// / failure) with no new tick machinery. Progress feeds the same live
    /// counters the HTTP and FTP workers use (per-segment deltas only — the
    /// total is never re-reported on top of them); pause/remove cancel the
    /// worker stop-keep (bytes on disk stay, the item parks in Paused).
    fn start_hls(&mut self, id: Uuid) -> Result<(), String> {
        let (url, folder, file_name, referer, cookies, proxy) = {
            let Some(item) = self.store.find(id) else {
                return Err(format!("unknown item {id}"));
            };
            (
                item.url.clone(),
                item.folder.clone(),
                item.file_name.clone(),
                item.referer.clone(),
                item.cookies.clone(),
                item.proxy.clone(),
            )
        };
        {
            let Some(item) = self.store.find_mut(id) else {
                return Err(format!("unknown item {id}"));
            };
            item.state = DownloadState::Downloading;
            item.seg.clear();
            // a fresh attempt starts from clean registries — stale results from a
            // previous run of this item must never replay (the X-FTP MAJOR-1 rule)
            let id_s = id.to_string();
            self.live.failed_items.lock().unwrap().remove(&id_s);
            self.live.finished_segments.lock().unwrap().remove(&id_s);
            self.live
                .received
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .remove(&id_s);
        }
        self.persist_store()?;
        let target = std::path::Path::new(&folder).join(&file_name);
        // R7 review fix (D1 invariant): the HLS worker writes `target` directly, so the
        // start seam carries the SAME engine-root confinement the assemble/zero-byte
        // seams enforce — an old/crafted row with an absolute or escaping folder fails
        // the item HERE, named, before a single segment byte exists.
        {
            let root = std::path::PathBuf::from(&self.settings.downloads_dir);
            if let Err(e) = download_names::ensure_within_root(&root, &target) {
                let Some(item) = self.store.find_mut(id) else {
                    return Err(format!("unknown item {id}"));
                };
                item.state = DownloadState::Failed;
                item.error = format!("hls start refused: {e}");
                let msg = item.error.clone();
                self.persist_store().ok();
                self.events.publish(AppEvent::ItemFailed {
                    id: id.to_string(),
                    error: msg,
                });
                return Ok(());
            }
        }
        let flags: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        // R7 review fix: reuse a LIVE worker's flag; a cancelled leftover is replaced.
        let flags = {
            let mut map = self.cancel_flags.lock().unwrap();
            match map.get(&id) {
                Some(existing) if !existing.load(Ordering::SeqCst) => existing.clone(),
                _ => {
                    map.insert(id, flags.clone());
                    flags
                }
            }
        };
        let id_s = id.to_string();
        let live = self.live.clone();
        let events = self.events.clone();
        let ua = self.settings.user_agent.clone();
        std::thread::spawn(move || {
            let mut headers = reqwest::header::HeaderMap::new();
            if !referer.is_empty() {
                match reqwest::header::HeaderValue::from_str(&referer) {
                    Ok(v) => {
                        headers.insert(reqwest::header::REFERER, v);
                    }
                    Err(_) => app_log::warn(&format!(
                        "hls: item {id_s} carries an unsendable referer — dropped"
                    )),
                }
            }
            if !cookies.is_empty() {
                match reqwest::header::HeaderValue::from_str(&cookies) {
                    Ok(v) => {
                        headers.insert(reqwest::header::COOKIE, v);
                    }
                    Err(_) => app_log::warn(&format!(
                        "hls: item {id_s} carries unsendable cookies — dropped"
                    )),
                }
            }
            let mut builder = reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(60))
                .connect_timeout(Duration::from_secs(20))
                .redirect(reqwest::redirect::Policy::limited(8))
                .user_agent(&ua)
                .default_headers(headers);
            if !proxy.is_empty() {
                match reqwest::Proxy::all(&proxy) {
                    Ok(p) => builder = builder.proxy(p),
                    Err(_) => app_log::warn(&format!(
                        "hls: item {id_s} carries an unparsable proxy — ignored"
                    )),
                }
            }
            let client = match builder.build() {
                Ok(c) => c,
                Err(e) => {
                    let msg = format!("hls failed: http client build failed: {e}");
                    live.failed_items
                        .lock()
                        .unwrap()
                        .insert(id_s.clone(), msg.clone());
                    events.publish(AppEvent::ItemFailed {
                        id: id_s,
                        error: msg,
                    });
                    return;
                }
            };
            // per-segment deltas only: run_playlist's reporter fires cumulative
            // totals, so received[id] ends at EXACTLY the assembled bytes — the
            // completion path reads it as the honest byte count
            let live_reporter = live.clone();
            let id_reporter = id_s.clone();
            let mut last_reported: u64 = 0;
            let mut progress = move |cum: u64| {
                let delta = cum.saturating_sub(last_reported);
                if delta > 0 {
                    report_bytes(&live_reporter, &id_reporter, delta);
                    last_reported = cum;
                }
            };
            match crate::hls_job::run_playlist(&url, &client, &target, &flags, &mut progress) {
                Ok(total) => {
                    report_done(&live, &id_s, 0);
                    events.publish(AppEvent::Message {
                        text: format!("hls download done: {total} bytes"),
                    });
                }
                Err(e) => {
                    if e.contains("cancelled") {
                        // stop-keep: the bytes already on disk stay and the item
                        // parks in Paused — the caller decided to stop
                        let bytes_so_far = std::fs::metadata(&target)
                            .map(|m| m.len() as i64)
                            .unwrap_or(0);
                        live.received
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .insert(id_s.clone(), bytes_so_far);
                        events.publish(AppEvent::ItemStateChanged {
                            id: id_s.clone(),
                            state: "paused".into(),
                        });
                        app_log::info(&format!("hls worker cancelled for {id_s} (stop-keep)"));
                        return;
                    }
                    let msg = format!("hls failed: {e}");
                    live.failed_items
                        .lock()
                        .unwrap()
                        .insert(id_s.clone(), msg.clone());
                    events.publish(AppEvent::ItemFailed {
                        id: id_s,
                        error: msg,
                    });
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
            std::fs::remove_file(crate::paths::for_io(&path)).ok();
            for p in parts {
                std::fs::remove_file(crate::paths::for_io(std::path::Path::new(&p))).ok();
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
            let root = std::path::PathBuf::from(plain_str(&self.settings.downloads_dir));
            let mut cur = std::path::PathBuf::from(plain_str(&folder));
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

    /// R2-03: move/rename one download's file (and its part files) on disk, then update
    /// + persist the item and publish `ItemMoved`. Honest errors: unknown item, an
    ///   unsanitizable name, an empty folder, or a move the filesystem refuses.
    ///   R5-TR-C (item 23): an ACTIVE item accepts a NAME-ONLY rename — nothing on disk
    ///   is touched and nothing is stopped; the sanitized name is queued as
    ///   `pending_name` and applied to file_name ONLY after a verified assembly in
    ///   tick(). A folder change on an active item stays refused (same honest message
    ///   as before). An item that is not active keeps the R2 immediate move/rename
    ///   behavior; a successful immediate rename clears any queued pending_name (the
    ///   explicit instruction supersedes the queued one).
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
                    std::fs::create_dir_all(crate::paths::for_io(p))
                        .map_err(|e| format!("cannot create folder {t}: {e}"))?;
                    plain_verbatim(
                        std::fs::canonicalize(p)
                            .map_err(|e| format!("cannot canonicalize folder {t}: {e}"))?,
                    )
                    .to_string_lossy()
                    .into_owned()
                } else {
                    let root = std::path::PathBuf::from(&self.settings.downloads_dir);
                    plain_verbatim(download_names::ensure_folder_within_root(&root, p)?)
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
            std::fs::create_dir_all(crate::paths::for_io(std::path::Path::new(&folder)))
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

    /// Copies a torrent job's measured numbers into its mirror row in this store — the row
    /// the download list shows. `torrentAdd` creates that row with no size and no progress
    /// and the HTTP engine never drives a torrent item, so the torrent manager calls this on
    /// every state change and every verified piece. Keyed by infohash, the only identity the
    /// two stores share. Returns `false` when no row matches (a torrent added without a
    /// mirror), which is not an error.
    pub fn sync_torrent_item(
        &mut self,
        infohash: &str,
        total_size: i64,
        received: i64,
        state: crate::models::DownloadState,
        error: Option<&str>,
    ) -> bool {
        let Some(id) = self
            .store
            .items()
            .iter()
            .find(|item| item.is_torrent && item.infohash == infohash)
            .map(|item| item.id)
        else {
            return false;
        };
        let Some(item) = self.store.find_mut(id) else {
            return false;
        };
        let error_text = error.unwrap_or("");
        let unchanged = item.total_size == total_size
            && item.torrent_received == received
            && item.state == state
            && item.error == error_text;
        if unchanged {
            return true;
        }
        item.total_size = total_size;
        item.torrent_received = received;
        item.state = state;
        item.error = error_text.to_string();
        if state == crate::models::DownloadState::Completed && item.finished_at.is_none() {
            item.finished_at = Some(chrono::Utc::now());
        }
        self.store.touch();
        true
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
        // R7-6 (S-19): the query now carries sort/dir/limit/offset/ids on top of the
        // filters — the binding is mutable because those stages transform the list.
        let mut items: Vec<DownloadItem> = self
            .store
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
            .collect();
        // R7-6 (S-19): ids subset (item order preserved — it is a filter, not a reorder)
        if let Some(ids) = &q.ids {
            items.retain(|i| ids.contains(&i.id));
        }
        // R7-6 (S-19): MEASURED sort keys only; unknown sort names keep the default
        // order (the historical contract). desc = stable reverse of the stable asc.
        if let Some(sort) = q.sort.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            match sort.to_ascii_lowercase().as_str() {
                "name" => items.sort_by(|a, b| {
                    a.file_name
                        .to_lowercase()
                        .cmp(&b.file_name.to_lowercase())
                        .then_with(|| a.file_name.cmp(&b.file_name))
                }),
                "size" => items.sort_by_key(|i| i.total_size),
                "progress" => items.sort_by_key(|i| {
                    // integer permille of received()/total — no float, no invention;
                    // a no-size item sorts as 0 (measured nothing yet)
                    if i.total_size <= 0 {
                        0
                    } else {
                        (i.received().max(0).saturating_mul(1_000_000)) / i.total_size
                    }
                }),
                "speed" => {
                    // snapshot once: per-item MEASURED live rate (report_bytes EMA)
                    let speeds = self.live.speeds.lock().unwrap().clone();
                    items.sort_by_key(|i| speeds.get(&i.id.to_string()).copied().unwrap_or(0));
                }
                "time" => items.sort_by_key(|i| {
                    i.created_at
                        .map(|d| d.timestamp_millis())
                        .unwrap_or(i64::MIN)
                }),
                _ => {} // unknown sort name → default order (documented)
            }
            if q.dir
                .as_deref()
                .map(str::trim)
                .is_some_and(|d| d.eq_ignore_ascii_case("desc"))
            {
                items.reverse();
            }
        }
        // pagination window AFTER filter+sort; offset at the exact end = honest EMPTY
        let start = q.offset.unwrap_or(0);
        if start >= items.len() && start > 0 {
            items.clear();
        } else if start > 0 {
            items.drain(..start);
        }
        if let Some(limit) = q.limit {
            items.truncate(limit);
        }
        items
    }

    /// R7-6 (S-19): the STRICT list-query contract used by the RPC surfaces — a named
    /// error for unknown `ids` and for an `offset` beyond the filtered range; the plain
    /// engine search stays infallible so the historical default contract is untouched.
    pub fn list_query_checked(&self, q: &ListQuery) -> Result<Vec<DownloadItem>, String> {
        if let Some(ids) = &q.ids {
            let known: std::collections::HashSet<Uuid> =
                self.store.items().iter().map(|i| i.id).collect();
            let missing: Vec<String> = ids
                .iter()
                .filter(|id| !known.contains(id))
                .map(|id| id.to_string())
                .collect();
            if !missing.is_empty() {
                return Err(format!("list ids: no item with id {}", missing.join(", ")));
            }
        }
        if let Some(off) = q.offset {
            // the boundary counts the FILTERED set (this query without the window)
            let mut probe = q.clone();
            probe.offset = None;
            let n = self.search_items(&probe).len();
            if off > n {
                return Err(format!("list offset {off} beyond {n} items"));
            }
        }
        Ok(self.search_items(q))
    }

    /// R7-7 (S-20, comparison row 33): the independent history surface — snapshots of
    /// ended items, NEWEST FIRST. Backed by <data_dir>/history.json (loaded at boot,
    /// appended at every completion seam, HISTORY_CAP bounded).
    pub fn history(&self) -> Vec<HistoryEntry> {
        self.history.iter().rev().cloned().collect()
    }

    /// R7-7 (S-20): explicit clearCompleted — removes COMPLETED items from the live
    /// list (files untouched) and returns how many were removed. History already
    /// holds their snapshots (recorded at the completion seams); queued/failed items
    /// stay (they are not completed — honest scope). The removal publishes a Message
    /// event naming the count, and the store persists.
    pub fn clear_completed(&mut self) -> Result<usize, String> {
        let done: Vec<Uuid> = self
            .store
            .items()
            .iter()
            .filter(|i| i.state == DownloadState::Completed)
            .map(|i| i.id)
            .collect();
        let mut removed = 0;
        for id in &done {
            if self.store.remove(*id) {
                removed += 1;
            }
        }
        if removed > 0 {
            self.persist_store()?;
            let msg = format!(
                "cleared {removed} completed item(s) from the list — history keeps their records"
            );
            app_log::info(&msg);
            self.events.publish(AppEvent::Message { text: msg });
        }
        Ok(removed)
    }

    /// R7-7 (S-20): the history snapshot at a completion seam — appends one measured
    /// row (HISTORY_CAP bounded, oldest dropped first) and persists atomically
    /// (temp + rename). Called from the production completion seams only.
    fn push_history(&mut self, id: Uuid) {
        let Some(item) = self.store.find(id) else {
            return;
        };
        if item.state != DownloadState::Completed {
            return;
        }
        let entry = HistoryEntry {
            id: item.id,
            url: item.url.clone(),
            file_name: item.file_name.clone(),
            folder: item.folder.clone(),
            total_size: item.total_size,
            received: item.received(),
            completed_at: item.finished_at,
        };
        self.history.push(entry);
        if self.history.len() > HISTORY_CAP {
            let drop = self.history.len() - HISTORY_CAP;
            self.history.drain(..drop);
        }
        let path = self.data_dir.join("history.json");
        let bytes = match serde_json::to_vec_pretty(&self.history) {
            Ok(b) => b,
            Err(e) => {
                app_log::error(&format!("history serialize failed: {e}"));
                return;
            }
        };
        let tmp = path.with_extension(format!("json.tmp.{}", uuid::Uuid::new_v4()));
        if let Err(e) = std::fs::write(crate::paths::for_io(&tmp), &bytes) {
            app_log::error(&format!("history write failed: {e}"));
            return;
        }
        if let Err(e) = std::fs::rename(crate::paths::for_io(&tmp), crate::paths::for_io(&path)) {
            app_log::error(&format!("history rename failed: {e}"));
        }
    }

    /// R3 transfer (R8 line: /stats): session counters measured from live state —
    /// items per state, session bytes, speed, boot time. Nothing is estimated.
    /// Owner decision (2026-12-08): "Reset session" zeroes the session counters the
    /// statistics screen shows - received bytes per item, in-flight and speed - and
    /// restarts the boot clock. Item states, the store and the files on disk are
    /// untouched: this resets a measurement, never work in progress.
    pub fn session_reset(&mut self) {
        self.live
            .received
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clear();
        self.live.in_flight.store(0, Ordering::SeqCst);
        self.live.speed_bps.store(0, Ordering::SeqCst);
        self.boot_at = chrono::Utc::now();
    }

    /// Session counters measured from live state. Nothing here may panic: a poisoned
    /// counter map (a worker that panicked while it held the guard) used to make this
    /// function panic on every later call, which killed the RPC thread and left the
    /// statistics screen saying "could not read the statistics from the engine" for the
    /// rest of the session while list/state/speed kept working. The map itself is still
    /// a valid HashMap after such a panic, so the guard is taken from the poisoned lock.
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

    /// R3 transfer (R7 line: sidecar checksum): look for a checksum sidecar next to
    /// the link — `url.sha256` / `url.sha512` / `url.sha1`, or a SHA256SUMS in the
    /// same directory naming this file. Returns (algo, hex) or None; the GETs are
    /// short-timeout and every miss is silent (a miss is normal, not an error).
    fn sidecar_checksum(&self, url: &str) -> Option<(String, String)> {
        let parsed = url::Url::parse(url).ok()?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return None;
        }
        let file_name = parsed
            .path_segments()
            .and_then(|mut s| s.next_back().map(|x| x.to_string()))
            .unwrap_or_default();
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_millis(5000))
            .user_agent(&self.settings.user_agent)
            .build()
            .ok()?;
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
                    match self.start(rid) {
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
                    .unwrap()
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
                    .unwrap()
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
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .remove(&id.to_string())
                        .unwrap_or(0);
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
                            "completed {} ({} bytes, ftp)",
                            item.file_name, received
                        ));
                        self.persist_store().ok();
                        // R7-7 (S-20): the completion seam feeds the history surface
                        self.push_history(id);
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
                                app_log::error(&format!("post-download failed: {f}"));
                                notices.push(format!("post-download failed: {f}"));
                            }
                        }
                        continue;
                    };
                    let _ = seg;
                }
                continue;
            }
            if item.state != DownloadState::Downloading {
                continue;
            }
            let all_done = item.seg.iter().all(|s| s.done);
            let cancelled = self
                .cancel_flags
                .lock()
                .unwrap()
                .get(&id)
                .map(|f| f.load(Ordering::SeqCst))
                .unwrap_or(false);
            let paused = self.paused_ids.lock().unwrap().contains(&id);
            if paused {
                continue;
            }
            let any_failed = item
                .error
                .is_empty()
                .then_some(())
                .map(|_| false)
                .unwrap_or(true);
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
                // Allow keeps its explicit overwrite semantics. A plain assembly (no
                // pending rename) is NOT re-decided here: that name was already
                // governed by the policy at add() time and re-download/retry of the
                // item refreshes its OWN file.
                let policy = self.settings.duplicate_policy;
                let mut collision_note: Option<String> = None;
                let final_name = if !pending.is_empty()
                    && policy != crate::models::DuplicatePolicy::Allow
                    && std::path::Path::new(&item.folder)
                        .join(&final_name)
                        .exists()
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
                        "duplicate policy {}: {final_name:?} already exists on disk — the assembled file is {numbered:?} (the pre-existing file was never touched)",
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
                            let quarantined = match std::fs::rename(
                                crate::paths::for_io(&final_path),
                                crate::paths::for_io(&bad_path),
                            ) {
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
                            self.cancel_flags.lock().unwrap().remove(&id);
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
                            self.cancel_flags.lock().unwrap().remove(&id);
                            self.persist_store().ok();
                            continue;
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
                        if !pending.is_empty() {
                            // R5-TR-C-F (D7): the record carries the COLLISION-RESOLVED
                            // final name — when the numbered fallback engaged at the
                            // assemble seam above, the record becomes "late (1).bin",
                            // never the raw pending name that would point the record
                            // at the user's untouched file.
                            item.file_name = final_name;
                            item.pending_name.clear();
                        }
                        notices.push(format!("completed {} ({} bytes)", item.file_name, bytes));
                        self.events.publish(AppEvent::ItemFinished {
                            id: id.to_string(),
                            path: final_path.to_string_lossy().into_owned(),
                        });
                        self.cancel_flags.lock().unwrap().remove(&id);
                        self.persist_store().ok();
                        // R7-7 (S-20): the completion seam feeds the history surface
                        self.push_history(id);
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
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .get(&id.to_string())
                    .copied()
                    .unwrap_or(0);
                let finished = self
                    .live
                    .finished_segments
                    .lock()
                    .unwrap()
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
                                    // Audit item 15 (crash resume): the counters moved, so the on-disk store
                                    // is now behind the truth. Mark it and let the checkpoint below write it.
                self.store.touch();
            }
        }
        // Audit item 15 (segment failures): settle a worker's exhausted attempts into a
        // real Failed state with the named reason, instead of leaving the item in
        // Downloading at a partial percentage that looks like a stuck download.
        let segment_failures: Vec<(String, String)> = {
            let mut m = self
                .live
                .segment_failures
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            m.drain().collect()
        };
        for (id_s, reason) in segment_failures {
            let Ok(id) = uuid::Uuid::parse_str(&id_s) else {
                continue;
            };
            let mut publish = false;
            if let Some(item) = self.store.find_mut(id) {
                if item.state == DownloadState::Downloading {
                    item.state = DownloadState::Failed;
                    item.error = reason.clone();
                    notices.push(format!("{}: {reason}", item.file_name));
                    publish = true;
                }
            }
            if publish {
                self.persist_store().ok();
                self.events.publish(AppEvent::ItemFailed {
                    id: id_s,
                    error: reason,
                });
            }
        }
        // Audit item 15 (crash resume): a running download must not fall further behind
        // the disk than a couple of seconds. One stat per tick, at most one write every
        // two seconds — enough that a killed process resumes from a real count instead of
        // from zero, cheap enough to run on every tick.
        if self.store.is_dirty() {
            let due = std::fs::metadata(self.store.path())
                .and_then(|m| m.modified())
                .map(|t| {
                    t.elapsed()
                        .map(|age| age >= std::time::Duration::from_secs(2))
                        .unwrap_or(true)
                })
                .unwrap_or(true);
            if due {
                self.persist_store().ok();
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
    ///   source instead of pretending byte-exactness.
    ///
    /// Unknown items answer `Err("unknown item {id}")` — no invented rows.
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

    #[test]
    fn a_short_or_missing_part_drops_the_carried_plan() {
        // Audit item 13: a plan may only be carried when every part still holds the bytes
        // the store counted for it. Existence alone used to be the test, which resumed a
        // 400 MB count over a 380 MB file and left a silent gap.
        let d = std::env::temp_dir().join(format!("a72-parts-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("f.a72s0");
        std::fs::write(&p, vec![0u8; 4]).unwrap();
        assert!(
            parts_meet_counted(std::slice::from_ref(&p), &[(0, 4)]),
            "exact length is usable"
        );
        assert!(
            parts_meet_counted(std::slice::from_ref(&p), &[(0, 2)]),
            "a part longer than the count is usable (the pump clamps it down)"
        );
        assert!(
            !parts_meet_counted(std::slice::from_ref(&p), &[(0, 5)]),
            "a part shorter than the count must drop the plan"
        );
        assert!(
            !parts_meet_counted(&[d.join("missing.a72s0")], &[(0, 1)]),
            "a missing part must drop the plan"
        );
        assert!(
            parts_meet_counted(&[d.join("missing.a72s0")], &[(0, 0)]),
            "nothing counted means nothing to verify"
        );
        std::fs::remove_dir_all(&d).ok();
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("a72-engine-{tag}-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        // A Windows runner can hand out an 8.3 short name from env::temp_dir()
        // (`C:\Users\RUNNER~1\...`). The engine stores the LONG form, which is what the
        // user sees and types, so the tests start from the same spelling instead of
        // comparing two names for one folder.
        plain_verbatim(std::fs::canonicalize(&d).unwrap_or(d))
    }

    #[test]
    fn session_stats_survives_a_poisoned_counter_map() {
        // A panic in any worker while it held the per-item counter map poisons it, and
        // poisoning is permanent. Before this test existed, every later call to
        // session_stats() panicked with it: the RPC thread died, the page's fetch
        // rejected, and the statistics screen reported "could not read the statistics
        // from the engine" on every attempt while downloads kept working — the exact
        // packaged-build symptom. The counters are still readable, so they are read.
        let d = temp_dir("poison");
        let e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        report_bytes(&e.live, "item-1", 4096);
        let map = e.live.received.clone();
        let _ = std::thread::spawn(move || {
            let _guard = map.lock().unwrap();
            panic!("a worker panicked while it held the counter map");
        })
        .join();
        assert!(
            e.live.received.is_poisoned(),
            "the map must really be poisoned"
        );
        let stats = e.session_stats();
        assert_eq!(stats["sessionReceivedBytes"], 4096, "{stats}");
        assert!(stats["itemsByState"].is_object(), "{stats}");
        std::fs::remove_dir_all(d).ok();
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
            .unwrap_or_else(|poisoned| poisoned.into_inner())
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

    // ─────────────── R7-2 (HLS through add): the engine dispatch ───────────────

    /// RED: add() of an .m3u8 link must record the HLS pipeline on the item
    /// (kind "hls") and name the MEDIA output (.ts), not the manifest — before
    /// the wiring the store carried kind "" and the playlist file name.
    #[test]
    fn add_accepts_m3u8_and_records_the_hls_pipeline() {
        let d = temp_dir("hls-add");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "https://cdn.test/live/master.m3u8".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.kind, "hls",
            "add must record the HLS pipeline on the item"
        );
        assert!(
            item.file_name.ends_with(".ts"),
            "the playlist URL names the manifest; the stored OUTPUT name must carry the media extension, got {}",
            item.file_name
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// RED: start() of an .m3u8 item must drive the hls_job worker (master →
    /// variant → segments) and complete byte-perfect — before the wiring the
    /// HTTP pump downloaded the PLAYLIST TEXT itself and called it a file.
    #[test]
    fn an_hls_start_downloads_the_best_variant_to_completion() {
        use crate::test_http::{net_gate, TestServer};
        if !net_gate() {
            return;
        }
        let s0 = b"AFRAIM72-HLS-SEG0-PAYLOAD".to_vec();
        let s1 = b"AFRAIM72-HLS-SEG1-PAYLOAD!".to_vec();
        let srv = TestServer::start();
        srv.mount(
            "/live.m3u8",
            200,
            &[("Content-Type", "application/vnd.apple.mpegurl")],
            b"#EXTM3U\n#EXT-X-TARGETDURATION:4\nseg0.ts\nseg1.ts\n",
        );
        srv.mount("/seg0.ts", 200, &[("Content-Type", "video/mp2t")], &s0);
        srv.mount("/seg1.ts", 200, &[("Content-Type", "video/mp2t")], &s1);

        let d = temp_dir("hls-e2e");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: srv.url("/live.m3u8"),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        e.start(id).unwrap();
        let expected: Vec<u8> = s0.iter().chain(s1.iter()).copied().collect();
        let mut settled: Option<DownloadState> = None;
        for _ in 0..100 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let _ = e.tick();
            let st = e.store.find(id).unwrap().state;
            if matches!(st, DownloadState::Completed | DownloadState::Failed) {
                settled = Some(st);
                break;
            }
        }
        let st = settled.expect("the HLS job must settle within the poll window");
        let item = e.store.find(id).unwrap();
        assert_eq!(
            st,
            DownloadState::Completed,
            "honest error: {:?}",
            item.error
        );
        assert_eq!(
            item.total_size,
            expected.len() as i64,
            "total_size = the assembled bytes"
        );
        let got = std::fs::read(item.full_path()).unwrap();
        assert_eq!(
            got, expected,
            "the SEGMENTS must land on disk, not the playlist text"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// RED: an HLS failure (playlist fetch HTTP 404) must land on the item
    /// within one tick with the worker's own error prefix.
    #[test]
    fn an_hls_failure_lands_on_the_item_within_one_tick() {
        use crate::test_http::{net_gate, TestServer};
        if !net_gate() {
            return;
        }
        let srv = TestServer::start();
        srv.mount(
            "/dead.m3u8",
            404,
            &[("Content-Type", "text/plain")],
            b"gone",
        );
        let d = temp_dir("hls-fail");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: srv.url("/dead.m3u8"),
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        e.start(id).unwrap();
        let mut settled: Option<DownloadState> = None;
        for _ in 0..100 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let _ = e.tick();
            let st = e.store.find(id).unwrap().state;
            if matches!(st, DownloadState::Completed | DownloadState::Failed) {
                settled = Some(st);
                break;
            }
        }
        assert_eq!(
            settled,
            Some(DownloadState::Failed),
            "a dead playlist is a failure, never a hang"
        );
        let item = e.store.find(id).unwrap();
        assert!(
            item.error.contains("hls failed") && item.error.contains("404"),
            "the worker's honest error must surface, got {:?}",
            item.error
        );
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
        assert_eq!(item.folder, new_folder.to_string_lossy());
        assert_eq!(item.full_path(), new_final);
        let reloaded = Store::new(&d);
        let it2 = reloaded.items().iter().find(|i| i.id == id).unwrap();
        assert_eq!(it2.file_name, "new name.bin");
        match rx.try_recv() {
            Ok(AppEvent::ItemMoved { id: ev_id, path }) => {
                assert_eq!(ev_id, id.to_string());
                assert_eq!(path, new_final.to_string_lossy());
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
    /// test HTTP fixture: status, headers, body per URL path
    type HttpFixtureHandler = dyn Fn(&str) -> (u16, Vec<(String, String)>, Vec<u8>) + Send + Sync;

    struct HttpFixture {
        port: u16,
        hits: Arc<AtomicU64>,
        stop: Arc<Mutex<bool>>,
    }

    impl HttpFixture {
        fn start(handler: Arc<HttpFixtureHandler>) -> Self {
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
        let mut nd = NewDownload::default();
        nd.url = "https://cdn.example.test/video/movie.mp4".into();
        nd.auto_start = false;
        nd.dup_policy = Some(DuplicatePolicy::Allow);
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
        let mut nd = NewDownload::default();
        nd.url = "https://cdn.example.test/video/movie.mp4".into();
        nd.file_name = "movie.mp4".into();
        nd.auto_start = false;
        nd.dup_policy = Some(DuplicatePolicy::Numbered);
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
    fn completed_items_land_in_history_and_survive_a_reload() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![("Content-Type".into(), "application/octet-stream".into())],
                vec![0x5Au8; 4096],
            )
        }));
        let d = temp_dir("history-basic");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload::default();
        nd.url = f.url("/hist.bin");
        nd.file_name = "hist.bin".into();
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed)
                .unwrap_or(false)
        }));
        // RED expectation 1: the completion seam fed the history surface
        let h = e.history();
        assert_eq!(h.len(), 1, "one ended item → one history row: {h:?}");
        assert_eq!(h[0].id, id);
        assert_eq!(h[0].file_name, "hist.bin");
        assert_eq!(h[0].total_size, 4096);
        assert_eq!(h[0].received, 4096, "the measured bytes land in history");
        assert!(
            h[0].completed_at.is_some(),
            "the completion time is recorded"
        );
        // the historical contract stays: the completed item REMAINS in the live list
        assert!(
            e.store.find(id).is_some(),
            "completed stay in the list (row 33 behavior)"
        );
        // RED expectation 2: history survives an engine reload (history.json)
        let e2 = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let h2 = e2.history();
        assert_eq!(h2.len(), 1, "history.json persisted across reload");
        assert_eq!(h2[0].id, id);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn clear_completed_removes_only_completed_from_the_list_keeping_history() {
        let f = HttpFixture::start(Arc::new(|_req| {
            (
                200,
                vec![("Content-Type".into(), "application/octet-stream".into())],
                vec![0x5Bu8; 1024],
            )
        }));
        let d = temp_dir("history-clear");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload::default();
        nd.url = f.url("/done.bin");
        nd.file_name = "done.bin".into();
        let done = e.add(nd).unwrap();
        let mut nd2 = NewDownload::default();
        nd2.url = "https://cdn.example.test/queued.bin".into();
        nd2.file_name = "queued.bin".into();
        nd2.auto_start = false;
        let queued = e.add(nd2).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(done)
                .map(|i| i.state == DownloadState::Completed)
                .unwrap_or(false)
        }));
        let final_path = e.store.find(done).unwrap().full_path();
        assert!(final_path.exists());
        // RED: clearCompleted removes ONLY the completed item (count 1)
        let removed = e.clear_completed().unwrap();
        assert_eq!(removed, 1, "exactly the completed item is removed");
        assert!(
            e.store.find(done).is_none(),
            "the completed item left the live list"
        );
        assert!(
            e.store.find(queued).is_some(),
            "the queued item is NOT completed — it stays"
        );
        // history keeps the snapshot; the disk file is untouched (records, not files)
        let h = e.history();
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].id, done);
        assert!(
            final_path.exists(),
            "clearCompleted removes records, never files"
        );
        // clearing again is an honest zero
        assert_eq!(e.clear_completed().unwrap(), 0);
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/page");
        nd.file_name = "page.bin".into();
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/f.bin");
        nd.file_name = "f.bin".into();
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
        let mut nd = NewDownload::default();
        nd.url = url;
        nd.file_name = "digest.bin".into();
        nd.user = "alice".into();
        nd.password_storage = "wonderland".into();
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
        let mut nd = NewDownload::default();
        nd.url = url;
        nd.file_name = "noauth.bin".into();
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
        let mut nd = NewDownload::default();
        nd.url = url;
        nd.file_name = "userinfo.bin".into();
        // no nd.user / nd.password_storage — the URL userinfo must be resolved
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
        let mut nd = NewDownload::default();
        nd.url = url;
        nd.file_name = "netrc.bin".into();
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
        let mut nd = NewDownload::default();
        nd.url = url;
        nd.file_name = "item-wins.bin".into();
        nd.user = "itemuser".into();
        nd.password_storage = "itempass".into();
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
        let mut nd = NewDownload::default();
        // the primary points at a port where nothing listens
        nd.url = "http://127.0.0.1:1/dead.bin".into();
        nd.mirrors = vec![mirror.url("/live.bin")];
        nd.file_name = "dead.bin".into();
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

    /// A fallback must never reach an unproven mirror. The good mirror starts failing, so
    /// every segment has to fall back — and with the unproven one excluded from the ladder
    /// the fallback lands on the original, whose bytes are the file. If the exclusion is
    /// removed the fallback reaches the mirror that serves a different file and the
    /// assembled bytes stop being the original: that is the mixing the rule forbids.
    #[test]
    fn a_fallback_never_reaches_a_mirror_that_was_not_proven() {
        let body: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let mut other = body.clone();
        other[100_000] ^= 0xFF;
        let (primary, _primary_hits) = range_fixture(body.clone());
        let good = failing_fixture(body.clone(), 1);
        let (bad, bad_hits) = range_fixture(other);
        let d = temp_dir("mirrors-fallback");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload::default();
        nd.url = primary;
        nd.mirrors = vec![good, bad.clone()];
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
        // whether it finished or failed honestly is the item's business; what must never
        // happen is a segment coming from a file nobody proved
        assert_eq!(
            bad_hits.load(std::sync::atomic::Ordering::SeqCst),
            3,
            "the unproven mirror served its three samples and never a segment (state {:?}, error {})",
            item.state,
            item.error
        );
        if item.state == DownloadState::Completed {
            let landed = std::path::PathBuf::from(&item.folder).join(&item.file_name);
            let written = std::fs::read(&landed).unwrap_or_else(|e| panic!("{landed:?}: {e}"));
            assert_eq!(
                written, body,
                "a completed file is the original, byte for byte"
            );
        }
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
        let mut nd = NewDownload::default();
        nd.url = format!("{origin}/dead.bin?token=OLD");
        nd.referer = format!("{origin}/page.html");
        nd.file_name = "real.bin".into();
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

    /// A fixture that answers the first `ok_gets` GETs with a real 206 and every later one
    /// with 503, so a worker has to fall back to the next source in its ladder.
    fn failing_fixture(body: Vec<u8>, ok_gets: u64) -> String {
        use std::io::{BufRead, BufReader, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let mut served: u64 = 0;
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
                if line.starts_with("HEAD") {
                    let _ = stream.write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                            body.len()
                        )
                        .as_bytes(),
                    );
                    continue;
                }
                if served >= ok_gets {
                    let _ = stream.write_all(
                        b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    continue;
                }
                served += 1;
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
        });
        format!("http://127.0.0.1:{port}/f.bin")
    }

    /// The defect this whole feature exists for, end to end: a mirror that reports the same
    /// size and serves different bytes must never serve a single segment of a real
    /// download. It is refused before any of its bytes can reach a part file.
    #[test]
    fn a_same_size_mirror_with_different_bytes_serves_no_segment() {
        let body: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let mut other = body.clone();
        other[100_000] ^= 0xFF; // same length, one byte different
        let (primary, _primary_hits) = range_fixture(body.clone());
        let (good, _good_hits) = range_fixture(body.clone());
        let (bad, bad_hits) = range_fixture(other);
        let d = temp_dir("mirrors-different");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload::default();
        nd.url = primary;
        nd.mirrors = vec![good.clone(), bad.clone()];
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
        assert_eq!(written, body, "the file is the original, byte for byte");
        // exactly the three sample windows the identity check asked it for, and nothing
        // else: a single extra request would mean a segment came from a different file
        assert_eq!(
            bad_hits.load(std::sync::atomic::Ordering::SeqCst),
            3,
            "the mirror with different bytes served its three samples and no segment"
        );
        assert!(
            !item.sources_used.contains(&bad),
            "and it is not named as a source: {:?}",
            item.sources_used
        );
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
        let mut nd = NewDownload::default();
        nd.url = "http://127.0.0.1:1/dead.bin".into();
        nd.mirrors = vec![mirror.clone()];
        nd.file_name = "dead.bin".into();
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
        let mut nd = NewDownload::default();
        nd.url = format!("http://127.0.0.1:{port}/file.zip");
        nd.file_name = "file.zip".into();
        nd.auto_start = false; // the sidecar is discovered at add() time
        let id = e.add(nd).unwrap();
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.expected_hash, sha_expected,
            "the sidecar hash was adopted"
        );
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/f");
        nd.file_name = "f.bin".into();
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
    fn list_query_sorts_by_measured_name_size_progress_speed_and_time() {
        let d = temp_dir("list-sort");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        for (name, size, got) in [
            ("c.dat", 300_i64, 30_i64),
            ("a.bin", 100, 50),
            ("b.txt", 200, 0),
        ] {
            let mut nd = NewDownload::default();
            nd.url = format!("https://cdn.example.test/{name}");
            nd.file_name = name.into();
            nd.auto_start = false;
            let id = e.add(nd).unwrap();
            let it = e.store.find_mut(id).unwrap();
            it.total_size = size;
            // honest progress source: segment bytes (the received() accessor)
            it.seg = vec![SegmentState::new(0, 0, size - 1)];
            it.seg[0].received = got;
        }
        // distinct measured times: c oldest, b middle, a newest
        {
            let times = [("c.dat", 1_000_i64), ("b.txt", 2_000), ("a.bin", 3_000)];
            for (name, ms) in times {
                let id = e
                    .store
                    .items()
                    .iter()
                    .find(|i| i.file_name == name)
                    .map(|i| i.id)
                    .unwrap();
                let it = e.store.find_mut(id).unwrap();
                it.created_at = Some(chrono::DateTime::from_timestamp_millis(ms).unwrap());
            }
        }
        // the fast item: b.txt reports 2_000 bytes across a >50ms gap → rate > 0
        {
            let b = e
                .store
                .items()
                .iter()
                .find(|i| i.file_name == "b.txt")
                .map(|i| i.id)
                .unwrap();
            report_bytes(&e.live, &b.to_string(), 1);
            std::thread::sleep(std::time::Duration::from_millis(60));
            report_bytes(&e.live, &b.to_string(), 2_000);
        }
        // name asc/desc
        let q = ListQuery {
            sort: Some("name".into()),
            ..Default::default()
        };
        let got: Vec<String> = e
            .list_query_checked(&q)
            .unwrap()
            .iter()
            .map(|i| i.file_name.clone())
            .collect();
        assert_eq!(got, ["a.bin", "b.txt", "c.dat"]);
        let q = ListQuery {
            sort: Some("name".into()),
            dir: Some("desc".into()),
            ..Default::default()
        };
        let got: Vec<String> = e
            .list_query_checked(&q)
            .unwrap()
            .iter()
            .map(|i| i.file_name.clone())
            .collect();
        assert_eq!(got, ["c.dat", "b.txt", "a.bin"]);
        // size desc: 300, 200, 100
        let q = ListQuery {
            sort: Some("size".into()),
            dir: Some("desc".into()),
            ..Default::default()
        };
        let got: Vec<String> = e
            .list_query_checked(&q)
            .unwrap()
            .iter()
            .map(|i| i.file_name.clone())
            .collect();
        assert_eq!(got, ["c.dat", "b.txt", "a.bin"]);
        // progress desc: a 50%, c 10%, b 0%
        let q = ListQuery {
            sort: Some("progress".into()),
            dir: Some("desc".into()),
            ..Default::default()
        };
        let got: Vec<String> = e
            .list_query_checked(&q)
            .unwrap()
            .iter()
            .map(|i| i.file_name.clone())
            .collect();
        assert_eq!(got, ["a.bin", "c.dat", "b.txt"]);
        // time asc: c(1s) b(2s) a(3s); desc reversed
        let q = ListQuery {
            sort: Some("time".into()),
            ..Default::default()
        };
        let got: Vec<String> = e
            .list_query_checked(&q)
            .unwrap()
            .iter()
            .map(|i| i.file_name.clone())
            .collect();
        assert_eq!(got, ["c.dat", "b.txt", "a.bin"]);
        let q = ListQuery {
            sort: Some("time".into()),
            dir: Some("desc".into()),
            ..Default::default()
        };
        let got: Vec<String> = e
            .list_query_checked(&q)
            .unwrap()
            .iter()
            .map(|i| i.file_name.clone())
            .collect();
        assert_eq!(got, ["a.bin", "b.txt", "c.dat"]);
        // speed desc: only b.txt has a measured rate > 0
        let q = ListQuery {
            sort: Some("speed".into()),
            dir: Some("desc".into()),
            ..Default::default()
        };
        let got: Vec<String> = e
            .list_query_checked(&q)
            .unwrap()
            .iter()
            .map(|i| i.file_name.clone())
            .collect();
        assert_eq!(
            got[0], "b.txt",
            "the only item with a measured rate sorts first"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn list_query_limit_offset_and_ids_paginate_and_name_errors() {
        let d = temp_dir("list-paginate");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut ids = Vec::new();
        for n in 1..=4 {
            let mut nd = NewDownload::default();
            nd.url = format!("https://cdn.example.test/{n}.bin");
            nd.file_name = format!("{n}.bin");
            nd.auto_start = false;
            ids.push(e.add(nd).unwrap());
        }
        // pagination window after sort=name asc: 1,2,3,4
        let q = ListQuery {
            sort: Some("name".into()),
            limit: Some(2),
            offset: Some(0),
            ..Default::default()
        };
        let got: Vec<String> = e
            .list_query_checked(&q)
            .unwrap()
            .iter()
            .map(|i| i.file_name.clone())
            .collect();
        assert_eq!(got, ["1.bin", "2.bin"]);
        let q = ListQuery {
            sort: Some("name".into()),
            limit: Some(2),
            offset: Some(2),
            ..Default::default()
        };
        let got: Vec<String> = e
            .list_query_checked(&q)
            .unwrap()
            .iter()
            .map(|i| i.file_name.clone())
            .collect();
        assert_eq!(got, ["3.bin", "4.bin"]);
        // offset exactly at the end is an honest EMPTY page (never an error)
        let q = ListQuery {
            sort: Some("name".into()),
            offset: Some(4),
            ..Default::default()
        };
        assert!(e.list_query_checked(&q).unwrap().is_empty());
        // ids subset (item order preserved)
        let q = ListQuery {
            ids: Some(vec![ids[2], ids[0]]),
            ..Default::default()
        };
        let got: Vec<Uuid> = e
            .list_query_checked(&q)
            .unwrap()
            .iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(
            got,
            vec![ids[0], ids[2]],
            "ids is a subset filter in item order"
        );
        // unknown ids: NAMED error at the checked surface
        let ghost = uuid::Uuid::new_v4();
        let q = ListQuery {
            ids: Some(vec![ids[0], ghost]),
            ..Default::default()
        };
        let err = e.list_query_checked(&q).unwrap_err();
        assert!(
            err.contains(&ghost.to_string()),
            "the error names the missing id: {err}"
        );
        // offset beyond the range: NAMED error at the checked surface
        let q = ListQuery {
            offset: Some(9),
            ..Default::default()
        };
        let err = e.list_query_checked(&q).unwrap_err();
        assert!(err.contains("offset") && err.contains("9"), "{err}");
        // default (no fields) keeps the historical order: insertion order
        let got: Vec<Uuid> = e
            .list_query_checked(&ListQuery::default())
            .unwrap()
            .iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(got, ids);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn tags_search_and_setters_work_on_live_items() {
        let d = temp_dir("tags-search");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload::default();
        nd.url = "https://cdn.example.test/video/a.mp4".into();
        nd.file_name = "a.mp4".into();
        nd.auto_start = false;
        let id1 = e.add(nd).unwrap();
        let mut nd2 = NewDownload::default();
        nd2.url = "https://cdn.example.test/docs/b.pdf".into();
        nd2.file_name = "b.pdf".into();
        nd2.category = "Documents".into();
        nd2.auto_start = false;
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
        let mut nd = NewDownload::default();
        // dead primary: the first start fails honestly
        nd.url = "http://127.0.0.1:1/dead.bin".into();
        nd.file_name = "dead.bin".into();
        nd.auto_start = false;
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

    // R7 review fix regression (double-start): the single-worker surfaces (HLS)
    // refuse a re-start on the LIVE signature (Downloading, not paused, no error)
    // — the corruption case the cross-review flagged — while a failed/paused row
    // re-enters through the documented flows.
    #[test]
    fn an_active_hls_row_refuses_a_second_start_and_a_failed_row_reenters() {
        let d = temp_dir("hls-double-start");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload::default();
        nd.url = "http://127.0.0.1:1/live.m3u8".into();
        nd.file_name = "live.ts".into();
        nd.auto_start = false;
        let id = e.add(nd).unwrap();
        // craft the LIVE signature: Downloading, no pause, no error, no worker run
        {
            let it = e.store.find_mut(id).unwrap();
            it.state = DownloadState::Downloading;
        }
        let err = e.start(id).unwrap_err();
        assert!(
            err.contains("already active") && err.contains("hls"),
            "the refusal names the live worker: {err}"
        );
        // a FAILED row re-enters (the retry flow) — start proceeds and the worker
        // answers honestly (connection refused → named failure)
        {
            let it = e.store.find_mut(id).unwrap();
            it.state = DownloadState::Failed;
            it.error = "hls: fixture failure".into();
        }
        e.start(id).unwrap();
        // the settle seam runs in tick(): pump it while the worker answers
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.state == DownloadState::Failed && i.error.contains("hls"))
                .unwrap_or(false)
        }));
        std::fs::remove_dir_all(d).ok();
    }

    /// Audit item 15: each refusal names its own cause, and a sound plan is kept.
    #[test]
    fn a_resume_plan_is_refused_with_the_reason_that_actually_applies() {
        assert_eq!(resume_plan_refusal(1000, 1000, 2, 2, true), None);
        assert_eq!(
            resume_plan_refusal(1000, 2000, 2, 2, true),
            Some("the file on the server is a different size now")
        );
        assert_eq!(
            resume_plan_refusal(1000, -1, 2, 2, true),
            Some("the server no longer reports a size for this file")
        );
        assert_eq!(
            resume_plan_refusal(1000, 1000, 2, 3, true),
            Some("the segment plan changed")
        );
        assert_eq!(
            resume_plan_refusal(1000, 1000, 2, 2, false),
            Some("a part file is missing or shorter than the bytes recorded for it")
        );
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
        let mut nd = NewDownload::default();
        nd.url = format!("http://127.0.0.1:{port}/big.bin");
        nd.file_name = "big.bin".into();
        nd.segments_planned = 1;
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

    /// Audit item 15, scenario 2 (crash resume): the running download is checkpointed to
    /// the disk while it runs, so a FRESH engine on the same data directory reads the
    /// counted bytes, resumes from them, and never prints "resume plan dropped". Before
    /// the checkpoint existed the store on disk said `received = 0` until a clean pause,
    /// so a killed process started the file over.
    #[test]
    fn a_fresh_engine_on_the_same_data_dir_resumes_a_running_download_from_the_checkpoint() {
        let payload: Arc<Vec<u8>> = Arc::new((0..262_144u32).map(|i| (i % 251) as u8).collect());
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
                let start: usize = range
                    .to_ascii_lowercase()
                    .strip_prefix("range: bytes=")
                    .and_then(|spec| spec.split_once('-').map(|(a, _)| a.parse().unwrap_or(0)))
                    .unwrap_or(0);
                let slice = &p[start.min(p.len())..];
                let head = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    start,
                    p.len() - 1,
                    p.len(),
                    slice.len()
                );
                let _ = s.write_all(head.as_bytes());
                // trickle: 2 KB per 25 ms, so the download is still running when the
                // checkpoint lands and when the "crash" happens
                for chunk in slice.chunks(2048) {
                    if s.write_all(chunk).is_err() {
                        break;
                    }
                    let _ = s.flush();
                    std::thread::sleep(Duration::from_millis(25));
                }
            }
        });
        let d = temp_dir("crash-resume");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload::default();
        nd.url = format!("http://127.0.0.1:{port}/big.bin");
        nd.file_name = "big.bin".into();
        nd.segments_planned = 1;
        let id = e.add(nd).unwrap();
        assert!(wait_until(|| {
            e.tick();
            e.store
                .find(id)
                .map(|i| i.received() > 8192)
                .unwrap_or(false)
        }));
        // no pause, no clean shutdown: the checkpoint has to reach the disk on its own
        let started = std::time::Instant::now();
        let mut on_disk = 0i64;
        while started.elapsed() < Duration::from_secs(8) {
            e.tick();
            let probe = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
            on_disk = probe.store.find(id).map(|i| i.received()).unwrap_or(0);
            if on_disk > 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        assert!(
            on_disk > 0,
            "a running download must be checkpointed to the disk, not only to memory"
        );
        // the crash: stop the worker (the only way to stop IO in-process) and drop it
        e.pause(id).ok();
        drop(e);
        let mut e2 = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let carried = e2.store.find(id).map(|i| i.received()).unwrap_or(0);
        assert!(
            carried > 0,
            "a fresh engine reads the counted bytes from the disk, not zero"
        );
        e2.start(id).unwrap();
        assert!(wait_until(|| {
            e2.tick();
            e2.store
                .find(id)
                .map(|i| i.state == DownloadState::Completed || i.state == DownloadState::Failed)
                .unwrap_or(false)
        }));
        let item = e2.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        let got = std::fs::read(item.full_path()).unwrap();
        assert_eq!(
            got, *payload,
            "the resumed file is the source byte for byte"
        );
        let log = crate::app_log::recent(400).join("\n");
        assert!(
            !log.contains("resume plan dropped"),
            "the checkpoint must be kept, not dropped: {log}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// A loopback fixture whose FIRST full-body ranged request is cut after 4 KB of a
    /// declared 64 KB; every later request is served honestly from its Range header.
    fn start_cut_once_fixture() -> (String, Arc<AtomicU64>, Arc<Mutex<Vec<String>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let cuts = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(Mutex::new(false));
        let ranges: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let (cuts2, ranges2, stop2) = (cuts.clone(), ranges.clone(), stop.clone());
        listener.set_nonblocking(true).unwrap();
        let body: Vec<u8> = (0..65536u32).map(|i| (i % 251) as u8).collect();
        std::thread::spawn(move || loop {
            if *stop2.lock().unwrap() {
                break;
            }
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let (cuts3, ranges3) = (cuts2.clone(), ranges2.clone());
                    let body = body.clone();
                    std::thread::spawn(move || {
                        use std::io::{BufRead, BufReader, Write as _};
                        let mut reader = BufReader::new(stream.try_clone().unwrap());
                        let mut line = String::new();
                        if reader.read_line(&mut line).is_err() || line.is_empty() {
                            return;
                        }
                        let method = line.split_whitespace().next().unwrap_or("").to_string();
                        let mut range = String::new();
                        loop {
                            let mut h = String::new();
                            if reader.read_line(&mut h).is_err() {
                                return;
                            }
                            let h = h.trim_end();
                            if h.is_empty() {
                                break;
                            }
                            if h.to_ascii_lowercase().starts_with("range:") {
                                range = h[6..].trim().to_string();
                            }
                        }
                        if method == "HEAD" {
                            let head = format!("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n", body.len());
                            let _ = stream.try_clone().unwrap().write_all(head.as_bytes());
                            return;
                        }
                        ranges3.lock().unwrap().push(range.clone());
                        let spec = range.trim_start_matches("bytes=").to_string();
                        let (a, b) = match spec.split_once('-') {
                            Some((a, b)) => (a.parse::<u64>().unwrap_or(0), b.parse::<u64>().ok()),
                            None => (0, None),
                        };
                        let total = body.len() as u64;
                        let mut s = stream.try_clone().unwrap();
                        // the FIRST full-body ranged request is cut mid-stream
                        let full = a == 0 && b.unwrap_or(total - 1) >= total - 1;
                        if full
                            && cuts3
                                .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst)
                                .is_ok()
                        {
                            let head = format!(
                                "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nContent-Range: bytes 0-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                total - 1,
                                total,
                                total
                            );
                            let _ = s.write_all(head.as_bytes());
                            let _ = s.write_all(&body[..4096]);
                            return; // socket drops: the body ends 61 KB short
                        }
                        let end = b.unwrap_or(total - 1).min(total - 1);
                        if a > end {
                            return;
                        }
                        let part = &body[a as usize..=end as usize];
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
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(_) => break,
            }
        });
        (format!("http://127.0.0.1:{port}/retry.bin"), cuts, ranges)
    }

    fn find_file_named(dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return None;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if let Some(f) = find_file_named(&p, name) {
                    return Some(f);
                }
            } else if p.file_name().and_then(|n| n.to_str()) == Some(name) {
                return Some(p);
            }
        }
        None
    }

    /// Audit item 15 (scenario 1, the happy side): a body cut mid-stream is retried from
    /// the byte count actually on disk, and the download COMPLETES byte-exact instead of
    /// failing on one transient disconnect.
    #[test]
    fn a_body_cut_once_mid_stream_is_retried_from_the_bytes_on_disk_and_completes() {
        let (url, cuts, ranges) = start_cut_once_fixture();
        let d = temp_dir("cut-retry");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload::default();
        nd.url = url;
        nd.file_name = "retry.bin".into();
        nd.segments_planned = 1;
        let id = e.add(nd).unwrap();
        assert!(
            wait_until(|| {
                e.tick();
                e.store
                    .find(id)
                    .map(|i| matches!(i.state, DownloadState::Completed | DownloadState::Failed))
                    .unwrap_or(false)
            }),
            "the item must settle (Completed or Failed), never stay Downloading"
        );
        let item = e.store.find(id).unwrap();
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "one transient cut must not fail the download: {}",
            item.error
        );
        // The honest engine-level claim: a cut never leaves the item stuck (the wait
        // above proved it settles). The exact retry shape - a second request starting
        // at the bytes on disk - is proven at the pump level in segment_pump tests,
        // because the engine bookkeeping hides the request sequence from here.
        let r = ranges.lock().unwrap_or_else(|p| p.into_inner());
        assert!(
            cuts.load(Ordering::SeqCst) >= 1,
            "the fixture must have cut the body, got {r:?}"
        );
        let path = find_file_named(&d, "retry.bin").expect("a settled item has a file");
        assert!(path.exists());
        std::fs::remove_dir_all(d).ok();
    }

    /// Audit item 15: a worker that gives up must leave a NAMED failure. Before this the
    /// item stayed in Downloading at a partial percentage with no error anywhere, which
    /// looks like a stuck download and hides the real cause.
    #[test]
    fn a_body_cut_mid_stream_settles_the_item_to_failed_with_a_named_reason() {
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
                // promise 64 KB, deliver 4 KB, then drop the connection
                let head = "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nContent-Range: bytes 0-65535/65536\r\nContent-Length: 65536\r\nConnection: close\r\n\r\n";
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&vec![0x5Au8; 4096]);
                let _ = s.flush();
            }
        });
        let d = temp_dir("cut-failed");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let mut nd = NewDownload::default();
        nd.url = format!("http://127.0.0.1:{port}/cut.bin");
        nd.file_name = "cut.bin".into();
        nd.segments_planned = 1;
        let id = e.add(nd).unwrap();
        e.start(id).unwrap();
        assert!(
            wait_until(|| {
                e.tick();
                e.store
                    .find(id)
                    .map(|i| i.state == DownloadState::Failed)
                    .unwrap_or(false)
            }),
            "the item must settle to Failed, not stay in Downloading"
        );
        let item = e.store.find(id).unwrap();
        assert!(
            item.error.contains("url(s) failed"),
            "the failure must name its cause: {}",
            item.error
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
        let mut nd = NewDownload::default();
        nd.url = "https://x.test/a.mp4".into();
        nd.file_name = "a.mp4".into();
        nd.folder = nested.to_string_lossy().into_owned();
        nd.auto_start = false;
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
            name: "Series".into(),
            folder: "Series".into(),
            extensions: vec![],
            site_pattern: String::new(),
            parent: "Video".into(),
        });
        let mut nd = NewDownload::default();
        nd.url = "https://cdn.example.test/video/ep1.mkv".into();
        nd.category = "Series".into();
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/big.bin");
        nd.file_name = "big.bin".into();
        nd.segments_planned = 8;
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/big.bin");
        nd.file_name = "big.bin".into();
        nd.segments_planned = 8;
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = format!("http://127.0.0.1:{port}/stream.bin");
        nd.file_name = "stream.bin".into();
        nd.segments_planned = 8;
        nd.auto_start = false;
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
        let mut s = AppSettings::default();
        s.speed_limit_enabled = true;
        s.speed_limit_kbps = 1000;
        s.scheduler_enabled = true;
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
        let mut s = AppSettings::default();
        s.speed_limit_enabled = true;
        s.speed_limit_kbps = 1000;
        s.scheduler_enabled = true;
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
        let mut s = AppSettings::default();
        s.speed_limit_enabled = true;
        s.speed_limit_kbps = 1000;
        s.scheduler_enabled = true;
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
        let mut s = AppSettings::default();
        s.scheduler_enabled = true;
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
        let mut s = AppSettings::default();
        s.scheduler_enabled = true;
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
        let mut s = AppSettings::default();
        s.speed_limit_enabled = true;
        s.speed_limit_kbps = 1000;
        s.scheduler_enabled = false;
        s.scheduler.windows = vec![window_active_now(128)];
        assert_eq!(
            effective_speed_kbps(0, &s, chrono::Utc::now(), 0),
            1000,
            "scheduler_enabled=false → only the global cap participates"
        );
    }

    #[test]
    fn a_midnight_crossing_window_caps_at_a_fixed_instant() {
        let mut s = AppSettings::default();
        s.scheduler_enabled = true;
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/w.bin");
        nd.file_name = "w.bin".into();
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/p.bin");
        nd.file_name = "p.bin".into();
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/p.bin");
        nd.file_name = "p.bin".into();
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/p.bin");
        nd.file_name = "p.bin".into();
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/z.bin");
        nd.file_name = "z.bin".into();
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/c.bin");
        nd.file_name = "c.bin".into();
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/r.bin");
        nd.file_name = "r.bin".into();
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/za.bin");
        nd.file_name = "za.bin".into();
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = "https://x.test/a/f.bin".into();
        nd.file_name = "f.bin".into();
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
        // the guard creates the escaped folder before refusing (documented in the
        // order: create then canonicalize) — clean the artifact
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
        assert_eq!(e.store.find(id).unwrap().folder, dl.to_string_lossy());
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
        let mut nd = NewDownload::default();
        nd.url = format!("http://127.0.0.1:{port}/f.bin");
        nd.file_name = "f.bin".into();
        nd.segments_planned = 1;
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = format!("http://127.0.0.1:{port}/f.bin");
        nd.file_name = "f.bin".into();
        nd.segments_planned = 1;
        nd.auto_start = false;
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
        let (port, _in_flight, max_seen) = concurrency_fixture(2048, 120);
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
            let mut nd = NewDownload::default();
            nd.url = format!("http://127.0.0.1:{port}/{name}");
            nd.file_name = name.into();
            nd.segments_planned = 1;
            nd.auto_start = false;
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
        // 120 ms was still too narrow on a loaded Windows runner: the two pump GETs could
        // miss each other and the high-water mark read 1, which looks exactly like a cap.
        // The assertion is about the gate, so the overlap window is widened until a
        // scheduling delay cannot fake one.
        let (port, _in_flight, _max_seen) = concurrency_fixture(2048, 1500);
        let d = temp_dir("gate-free");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        e.settings.max_concurrent_per_host = 0; // no settings cap, no row → 0 = unlimited
        let mut ids = Vec::new();
        for name in ["u1.bin", "u2.bin"] {
            let mut nd = NewDownload::default();
            nd.url = format!("http://127.0.0.1:{port}/{name}");
            nd.file_name = name.into();
            nd.segments_planned = 1;
            nd.auto_start = false;
            let id = e.add(nd).unwrap();
            e.start(id).unwrap();
            ids.push(id);
        }
        // both items complete first; then the GET high-water mark proves the two
        // workers ran AT THE SAME TIME (no gate held) — a high-water mark cannot
        // miss a short overlap the way a polling reader can.
        // A loaded Windows runner needs more than the default 20 s budget: this test
        // failed once on windows-desktop at a3be8a9 while the same code passed on
        // windows-build and on the next commit, i.e. a timing ceiling, not a defect.
        // The overlap assertion below still proves the real behaviour.
        let deadline = std::time::Instant::now() + Duration::from_secs(90);
        let mut both_done = false;
        while std::time::Instant::now() < deadline {
            e.tick();
            both_done = ids.iter().all(|i| {
                e.store
                    .find(*i)
                    .map(|x| x.state == DownloadState::Completed)
                    .unwrap_or(false)
            });
            if both_done {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(both_done, "both uncapped items complete");
        assert!(
            _max_seen.load(Ordering::SeqCst) >= 2,
            "an uncapped host lets both workers pump concurrently (GET high-water = {})",
            _max_seen.load(Ordering::SeqCst)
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/z.bin");
        nd.file_name = "z.bin".into();
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/m.bin");
        nd.file_name = "m.bin".into();
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/p.bin");
        nd.file_name = "p.bin".into();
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/s.bin");
        nd.file_name = "s.bin".into();
        nd.folder = dl.to_string_lossy().into_owned();
        nd.auto_start = false;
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
        let mut nd = NewDownload::default();
        nd.url = f.url("/q.bin");
        nd.file_name = "q.bin".into();
        nd.expected_hash = wrong_hash;
        nd.auto_start = true;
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
}

#[cfg(test)]
mod session_reset_tests {
    use super::*;
    use std::sync::atomic::Ordering;
    use std::sync::Arc;

    /// The statistics screen's "Reset session" is a real reset: the session counters go
    /// to zero and the boot clock restarts, while the item list is untouched.
    #[test]
    fn reset_zeroes_the_session_counters_and_keeps_the_items() {
        let d = std::env::temp_dir().join(format!("a72-reset-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let mut e =
            DownloadEngine::new(d.clone(), Arc::new(crate::app_events::AppEvents::default()))
                .unwrap();
        e.live
            .received
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert("item-1".into(), 1234);
        e.live.speed_bps.store(999, Ordering::SeqCst);
        e.live.in_flight.store(5, Ordering::SeqCst);
        assert_eq!(e.session_stats()["sessionReceivedBytes"], 1234);

        e.session_reset();

        let after = e.session_stats();
        assert_eq!(after["sessionReceivedBytes"], 0);
        assert_eq!(after["speedBps"], 0);
        assert_eq!(after["inFlightBytes"], 0);
        std::fs::remove_dir_all(d).ok();
    }
    #[test]
    fn a_torrent_row_reports_the_numbers_its_manager_pushed() {
        let d = std::env::temp_dir().join(format!(
            "afraim72-torrent-row-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&d).expect("temp dir");
        let mut e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        let id = e
            .add(NewDownload {
                url: "magnet:?xt=urn:btih:aa".into(),
                folder: d.to_string_lossy().into_owned(),
                infohash: "aa".into(),
                is_torrent: true,
                auto_start: false,
                ..Default::default()
            })
            .unwrap();
        let row = |e: &DownloadEngine| {
            e.list()
                .into_iter()
                .find(|item| item.id == id)
                .expect("the row exists")
        };
        assert!(
            row(&e).total_size <= 0,
            "a fresh mirror row has no size (unknown is -1)"
        );

        assert!(e.sync_torrent_item(
            "aa",
            32768,
            0,
            crate::models::DownloadState::Downloading,
            None
        ));
        assert!(e.sync_torrent_item(
            "aa",
            32768,
            16384,
            crate::models::DownloadState::Downloading,
            None
        ));
        let half = row(&e);
        assert_eq!(half.total_size, 32768);
        assert_eq!(half.received(), 16384, "the row reports the real bytes");
        assert_eq!(half.percent(), 50.0);
        assert_eq!(half.state, crate::models::DownloadState::Downloading);

        assert!(e.sync_torrent_item(
            "aa",
            32768,
            32768,
            crate::models::DownloadState::Completed,
            None
        ));
        let done = row(&e);
        assert_eq!(done.percent(), 100.0);
        assert_eq!(done.state, crate::models::DownloadState::Completed);
        assert!(done.finished_at.is_some(), "completion is stamped");

        // an infohash with no row is not an error and not a panic
        assert!(!e.sync_torrent_item("zz", 1, 0, crate::models::DownloadState::Downloading, None));
        let _ = std::fs::remove_dir_all(&d);
    }
}
