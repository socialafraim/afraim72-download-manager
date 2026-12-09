//! engine — the download job orchestrator: items with states, start/pause/
//! resume, remove with the three scopes (#dlg-delete contract: list-only /
//! files / both), events ring (2000) with real events only (9-GUI-9 truth law),
//! and live counters the bridge/queue surface serves verbatim.
//! Cycle-1 additions (D14-1/2 tags+categories, O-8 queue search, O-3 .a72list,
//! H-6 Auto-TMM ask law): the engine relabels and reports — it NEVER moves a
//! file without an explicit, separately-confirmed command.
//! Cycle-2 additions: H-1 trash (undo-after-delete with a retention window),
//! and the single-source speed limit (manual setting or alt-speed window,
//! stamped onto every add/resume; civil time from unix + configured offset,
//! the engine never invents local time — H-5).
//! Cycle-3 additions: O-10 loss report (live partial-loss details for a
//! paused/failed item — bytes/spans actually missing, no invented caches),
//! O-9 sweep-empty-dirs (bottom-up removal of TRULY empty directories,
//! independent of the trash ring), and download provenance (final_url +
//! source_chain recorded from download_with_report — real mirror-failover
//! history, surfaced in queue_json only when a failover actually happened).
//! R8 additions: the duplicate-URL policy (add_checked — Ask/Numbered/Resume/
//! Allow, legacy add() = Allow verbatim), display-name rename (set_name —
//! display only, files untouched), session stats (stats_json — real terminal
//! outcomes only), the shell-less post-completion hook (fire_on_complete —
//! argv tokens + placeholders, Command::new with NO shell ever), and live
//! per-item URL-change mailboxes (request_url_change → the worker's
//! DownloadOptions.url_update; idle items update in place).
//! R9-4 additions: the structured log pipeline — every event now also
//! carries a per-engine monotonic `seq` (assigned under the events lock,
//! first event = 1), a severity `level` (Debug < Info < Warning < Critical),
//! a parallel `topic` classification (Engine/Auth/Server/Rss/Scheduler/Fs),
//! and `download_id` when one item is in context. The legacy `kind`
//! ("sys"/"dl"/"err") and every event TEXT are produced exactly as before —
//! the new fields are a richer parallel classification, never a replacement.
//! log_since() reads the ring back (seq cursor + minimum level + capped to
//! the MOST RECENT matches) for the bridge's log surface. No event text
//! carries a credential (no-echo law — pinned by the gate tests).
//! R9 cycle-2 additions: the list query model (R9-6 — sort/dir/limit/offset/ids
//! with additive wire fields), the revision + incremental sync surface (R9-5 —
//! monotonic mutation revision, per-item last-mutation stamps, removed-ids
//! ring, snapshot/delta), the free-disk guard (R9-3 — real statvfs provider,
//! DiskFull→Paused mapping, auto-resume watchdog, stats line), the inspect
//! hook (R9-9 — read-only probe), and per-download headers/cookies with the
//! persistent SecretStore-backed jar (R9-1 — masked list surface, flush
//! cadence, no-echo law). NOTE: the per-item `rev`/`resumable`/extras state
//! lives in engine-side parallel maps keyed by id, NOT as new Item fields —
//! two existing gate suites construct exhaustive `Item { .. }` literals and
//! must keep compiling untouched; the wire semantics are identical.
//! R9 cycle-3 additions (settings+engine side of the proxy feature): the
//! optional download proxy lives in the settings snapshot (schema v6
//! `proxy_url`, validated BY NAME at load AND at set via
//! settings::validate_proxy_url_opt — http/https-only, non-empty host).
//! The engine stamps the effective proxy onto EVERY spawn/resume (single
//! source of truth; an explicit per-add override wins, else the live global
//! setting — the same live-read law as the speed cap). The runtime setter
//! (set_proxy_url) follows the commit law pinned by commit_gate: validate →
//! clone → persist → commit, a persist failure mutates NOTHING (memory
//! follows disk, never leads it). The per-add surface is ADDITIVE
//! (add_checked_with_proxy) — add()/add_checked()/add_checked_with() keep
//! their pinned arities. The proxy URL may carry userinfo and NEVER reaches
//! events, logs, or error texts (no-echo law). Inspect stays a direct probe
//! (documented honest gap — httpdl::probe_candidates carries no proxy
//! parameter and httpdl is outside this change's ownership).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::httpdl::{self, DownloadOptions, Progress};
use crate::settings::Settings;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum State {
    #[serde(rename = "active")]
    Active,
    #[serde(rename = "paused")]
    Paused,
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "failed")]
    Failed,
    /// Present in list, files missing (delete-files scope — honest state).
    #[serde(rename = "missing")]
    Missing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub url: String,
    pub name: String,
    pub category: Option<String>,
    pub queue: String,
    pub state: State,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub bps: u64,
    pub conns: usize,
    pub error: Option<String>,
    pub dest: Option<String>,
    pub sha256: Option<String>,
    /// User labels (D14-1). `default` keeps old journals/queue JSON compatible.
    #[serde(default)]
    pub tags: Vec<String>,
    /// O-10 provenance: the URL that actually produced the bytes (post-redirect
    /// / post-failover). `None` for items never started or adopted from disk.
    #[serde(default)]
    pub final_url: Option<String>,
    /// O-10 provenance: the ordered chain of URLs attempted for this item
    /// (primary first, then mirrors). len > 1 ⇒ a mirror failover REALLY
    /// happened; queue_json surfaces "via"/"attempts" only in that case.
    #[serde(default)]
    pub source_chain: Vec<String>,
}

/// Advanced queue search (O-8) — every field optional; given fields compose
/// with AND.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SearchQuery {
    /// Substring matched case-insensitively against name+url.
    pub q: Option<String>,
    /// Category label (case-insensitive equality).
    pub category: Option<String>,
    /// Tag membership (case-insensitive equality).
    pub tag: Option<String>,
    /// Bytes against bytes_total (items with a 0 total match only when this is
    /// None or 0 — an unknown size is never silently treated as any size).
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    /// "active"|"paused"|"queued"|"done"|"failed"|"missing".
    pub state: Option<String>,
    /// R9-6 sort key — a CLOSED vocabulary (name|state|size|progress|speed|
    /// position). The bridge maps unknown strings to a named 400; here it is
    /// already typed, so an unparseable value can never reach the engine.
    pub sort: Option<SortKey>,
    /// R9-6 direction. `None` = Asc — EXCEPT Size, which defaults to Desc
    /// (largest first; the contract's "bytes_total desc default asc").
    pub dir: Option<Dir>,
    /// R9-6 pagination cap applied AFTER filters+sort. `None` = no cap;
    /// `Some(0)` honestly caps to an empty page.
    pub limit: Option<usize>,
    /// R9-6 pagination skip applied AFTER filters+sort, BEFORE limit.
    pub offset: Option<usize>,
    /// R9-6 explicit id selection: when Some and non-empty it takes
    /// PRECEDENCE over every other filter; order is preserved AS GIVEN and
    /// unknown ids simply match nothing (never silently reordered).
    pub ids: Option<Vec<String>>,
}

/// R9-6 sort vocabulary — closed set, serde lowercase. Ties always keep the
/// stable insertion order (Rust's stable sort; never reordered by value).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortKey {
    #[serde(rename = "name")]
    Name,
    #[serde(rename = "state")]
    State,
    #[serde(rename = "size")]
    Size,
    #[serde(rename = "progress")]
    Progress,
    #[serde(rename = "speed")]
    Speed,
    #[serde(rename = "position")]
    Position,
}

/// R9-6 sort direction — closed set, serde lowercase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dir {
    #[serde(rename = "asc")]
    Asc,
    #[serde(rename = "desc")]
    Desc,
}

/// Result of a category relabel (H-6): the engine never moves files silently —
/// `ask_move` tells the caller a file move is suggested and must be confirmed
/// with a separate explicit command.
#[derive(Debug, Clone, Serialize)]
pub struct CategoryMoveOutcome {
    pub ok: bool,
    pub ask_move: bool,
}

/// Events ring capacity. R9-4: raised from 200 to 2000 — the structured log
/// pipeline serves more history; the ring stays BOUNDED by law (9-GUI-9).
const EVENTS_RING_CAP: usize = 2000;

/// R9-4 event severity. Ordering law: Debug < Info < Warning < Critical
/// (PartialOrd/Ord follow the declaration order) — `log_since` filters with
/// it (`level >= level_min`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Level {
    #[serde(rename = "debug")]
    Debug,
    #[serde(rename = "info")]
    Info,
    #[serde(rename = "warning")]
    Warning,
    #[serde(rename = "critical")]
    Critical,
}

/// R9-4 parallel classification channel — which subsystem produced the
/// event. Additive to the legacy `kind` string, never a replacement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Topic {
    #[serde(rename = "engine")]
    Engine,
    #[serde(rename = "auth")]
    Auth,
    #[serde(rename = "server")]
    Server,
    #[serde(rename = "rss")]
    Rss,
    #[serde(rename = "scheduler")]
    Scheduler,
    #[serde(rename = "fs")]
    Fs,
}

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub ts_unix: u64,
    pub kind: String, // "sys" | "dl" | "err" — real events only
    pub text: String,
    /// R9-4: per-engine monotonic sequence assigned under the events lock on
    /// every push; the first event of a session is seq 1. Seqs are never
    /// reused even when the ring evicts old entries.
    pub seq: u64,
    /// R9-4: severity (Debug < Info < Warning < Critical).
    pub level: Level,
    /// R9-4: parallel classification (Engine/Auth/Server/Rss/Scheduler/Fs).
    pub topic: Topic,
    /// R9-4: the item the event belongs to, when one is in context.
    pub download_id: Option<String>,
}

/// R9-4 serializable log snapshot served by `log_since` — the flat, plain-data
/// view of one event for the bridge's log surface (no handles, no locks).
#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    pub seq: u64,
    pub ts_unix: u64,
    pub level: Level,
    pub topic: Topic,
    pub download_id: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveScope {
    ListOnly,
    FilesOnly,
    Both,
}

/// One undo-after-delete record (H-1, 5s window): the removed Item plus the
/// honesty flags the restore decision needs. `files_removed=true` means the
/// bytes are gone — restoring such a record honestly lands the item in the
/// Missing state (the list entry comes back, the file does not). Only items
/// that LEFT the list (ListOnly | Both) are recorded; FilesOnly keeps its
/// entry in the list, so there is nothing to undo.
#[derive(Debug, Clone, Serialize)]
pub struct TrashedItem {
    pub item: Item,
    pub files_removed: bool,
    pub trashed_unix: u64,
    pub expires_unix: u64,
}

/// R8-5 duplicate policy — what add_checked does when an item with the exact
/// same URL is already in the list:
/// - Ask      → refuse with the existing id (the caller asks the user);
/// - Numbered → add a second item whose display name is bumped ("a.zip" →
///   "a (2).zip", via `numbered_name`);
/// - Resume   → a Done twin is REUSED (Ok(existing_id), nothing added); any
///   other state refuses exactly like Ask (documented: only a finished twin
///   is resumable-by-reuse);
/// - Allow    → the historical behavior: just add another item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicatePolicy {
    Ask,
    Numbered,
    Resume,
    Allow,
}

impl DuplicatePolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            DuplicatePolicy::Ask => "ask",
            DuplicatePolicy::Numbered => "numbered",
            DuplicatePolicy::Resume => "resume",
            DuplicatePolicy::Allow => "allow",
        }
    }

    /// Parse the settings string ("ask"|"numbered"|"resume"|"allow") — the
    /// same set settings::validate_duplicate_policy guards on disk. Unknown
    /// → None (callers refuse by name).
    pub fn parse(s: &str) -> Option<DuplicatePolicy> {
        match s {
            "ask" => Some(DuplicatePolicy::Ask),
            "numbered" => Some(DuplicatePolicy::Numbered),
            "resume" => Some(DuplicatePolicy::Resume),
            "allow" => Some(DuplicatePolicy::Allow),
            _ => None,
        }
    }
}

/// R8-5 named refusal of the add_checked family. Each variant carries its own
/// wire shape (serialized verbatim, plus the bridge's standard marker):
/// Duplicate → {"code":"duplicate","existing_id":..,"policy":..} with the
/// policy in its string form; BadProxy → {"code":"bad-proxy-url","reason":..}
/// where the reason names the structural fault and NEVER contains the URL
/// (no-echo law).
#[derive(Debug, Clone)]
pub enum AddRefusal {
    Duplicate {
        existing_id: String,
        policy: DuplicatePolicy,
    },
    /// R9 cycle-3: the per-add proxy (add_checked_with_proxy) failed the
    /// settings-level structural check (scheme + host) BEFORE the twin scan
    /// — nothing was added, no doomed item is registered.
    BadProxy { reason: String },
}

impl serde::Serialize for AddRefusal {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        match self {
            AddRefusal::Duplicate {
                existing_id,
                policy,
            } => {
                let mut map = serializer.serialize_map(Some(3))?;
                map.serialize_entry("code", "duplicate")?;
                map.serialize_entry("existing_id", existing_id)?;
                map.serialize_entry("policy", policy.as_str())?;
                map.end()
            }
            AddRefusal::BadProxy { reason } => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("code", "bad-proxy-url")?;
                map.serialize_entry("reason", reason)?;
                map.end()
            }
        }
    }
}

/// Shared duplicate-policy decision (R9 cycle-3) — the outcome of ONE twin
/// scan used by BOTH add_checked_with and add_checked_with_proxy (see
/// Engine::resolve_twin).
enum TwinDecision {
    /// Refuse with the named wire shape (Ask, or Resume on a non-Done twin).
    Refuse(AddRefusal),
    /// A Done twin is reused (Resume) — the existing id is the whole answer.
    Reuse(String),
    /// Proceed to spawn; the payload is the (possibly numbered) display name.
    Proceed(Option<String>),
}

/// R8-5 clean display-name numbering: bump `name` past every name already
/// taken — "a.zip" over ["a.zip"] → "a (2).zip"; over ["a.zip",
/// "a (2).zip"] → "a (3).zip". Pure and separately testable; a FREE name is
/// returned as-is. A leading dot (".profile") has no extension to keep — the
/// whole name is the stem.
pub fn numbered_name(name: &str, existing_names: &[String]) -> String {
    if !existing_names.iter().any(|e| e == name) {
        return name.to_string();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let mut n = 2u64;
    loop {
        let candidate = format!("{stem} ({n}){ext}");
        if !existing_names.iter().any(|e| e == &candidate) {
            return candidate;
        }
        n += 1;
    }
}

// ---------------------------------------------------------------------------
// R9-3 free-disk guard (engine side) — the REAL provider plus the hysteresis
// margin. The engine owns the provider seam: it is stamped into every
// DownloadOptions at spawn/resume (httpdl consults it before the first write
// and on its write-path cadence) and drives the engine's own watchdog tick.
// ---------------------------------------------------------------------------

/// R9-3 auto-resume hysteresis: the watchdog only re-starts "disk-full"-paused
/// items when free space climbs back above
/// `httpdl::FREE_SPACE_LOW_WATERMARK_BYTES + FREE_SPACE_RESUME_MARGIN_BYTES` —
/// a real gap so a resumed download does not immediately re-trip the guard.
pub const FREE_SPACE_RESUME_MARGIN_BYTES: u64 = 16 * 1024 * 1024;

/// Cap of the R9-5 removed-ids ring (oldest evicted past this).
const REMOVED_LOG_CAP: usize = 500;

/// R9-3 injectable free-space provider type — a pure reading function, never
/// a number source: `None` = cannot measure (honest gap, never invented).
pub type DiskProvider = Arc<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

/// R9-3 REAL free-space provider (Linux): statvfs(3) via the libc symbol std
/// already links — no new crate, no shell-out, no subprocess. Returns
/// `f_bavail * f_frsize` (bytes actually available to unprivileged writes)
/// with checked_mul; any failure (bad path, NUL byte, syscall error) → None —
/// never an invented number. The `as u64` widening is a no-op on LP64 (where
/// c_ulong IS u64 — hence the targeted allow) but REQUIRED on ILP32 Linux
/// targets where c_ulong is u32: the product must be computed in u64 space
/// regardless of the target's pointer width.
#[cfg(target_os = "linux")]
#[allow(clippy::unnecessary_cast)]
pub fn free_space_bytes(path: &Path) -> Option<u64> {
    use std::ffi::CString;
    let c = CString::new(path.to_str()?).ok()?;
    let mut buf = statvfs_shim::StatVfs {
        f_bsize: 0,
        f_frsize: 0,
        f_blocks: 0,
        f_bfree: 0,
        f_bavail: 0,
        f_files: 0,
        f_ffree: 0,
        f_favail: 0,
        f_fsid: 0,
        f_flag: 0,
        f_namemax: 0,
        f_spare: [0; 6],
    };
    // SAFETY (the crate's single FFI site): `c` is a valid NUL-terminated C
    // string and `buf` a valid, fully-initialized #[repr(C)] statvfs mirror —
    // with those preconditions the call cannot be UB (pure observation of the
    // filesystem; writes land only in `buf`). The fn is declared `safe` in the
    // extern block for exactly this reason; the zero-unsafe law holds for the
    // rest of the file. Pinned by contract R9-3 (extern-C statvfs preferred).
    let rc = statvfs_shim::statvfs(c.as_ptr(), &mut buf);
    if rc != 0 {
        return None; // syscall failed — honest gap, never a made-up value
    }
    (buf.f_bavail as u64).checked_mul(buf.f_frsize as u64)
}

/// Prepared-not-verified for non-Linux platforms (PORTING-MAP): the statvfs
/// ABI differs per toolchain — the honest answer is None until each platform
/// is actually verified, never a guessed number.
#[cfg(any(not(target_os = "linux"), not(target_pointer_width = "64")))]
pub fn free_space_bytes(_path: &Path) -> Option<u64> {
    None
}

/// #[repr(C)] mirror of the glibc `struct statvfs` (LP64 layout expressed via
/// std::ffi::c_ulong, which matches the C `unsigned long` on every Linux
/// target std builds for; glibc's fsblkcnt_t/fsfilcnt_t are unsigned long
/// there too) + the libc symbol (std links libc — no new dependency).
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
mod statvfs_shim {
    #[repr(C)]
    pub struct StatVfs {
        pub f_bsize: std::ffi::c_ulong,
        pub f_frsize: std::ffi::c_ulong,
        pub f_blocks: std::ffi::c_ulong,
        pub f_bfree: std::ffi::c_ulong,
        pub f_bavail: std::ffi::c_ulong,
        pub f_files: std::ffi::c_ulong,
        pub f_ffree: std::ffi::c_ulong,
        pub f_favail: std::ffi::c_ulong,
        pub f_fsid: std::ffi::c_ulong,
        pub f_flag: std::ffi::c_ulong,
        pub f_namemax: std::ffi::c_ulong,
        pub f_spare: [std::ffi::c_ulong; 6],
    }
    unsafe extern "C" {
        pub safe fn statvfs(path: *const std::ffi::c_char, buf: *mut StatVfs) -> std::ffi::c_int;
    }
}

/// The production provider installed in Engine::new — the real statvfs
/// reading (tests replace it through set_disk_provider with stubs).
fn real_disk_provider() -> DiskProvider {
    Arc::new(free_space_bytes)
}

pub struct Engine {
    pub items: Mutex<Vec<Item>>,
    pub events: Mutex<Vec<Event>>,
    pub downloads_dir: Mutex<PathBuf>,
    /// Per-item cooperative stop flags — pause_all ACTUALLY reaches the
    /// download threads through these (review-X fix: the old shared flag was
    /// never read by any worker).
    flags: Mutex<HashMap<String, Arc<AtomicBool>>>,
    seq: std::sync::atomic::AtomicU64,
    /// R9-4 event sequence source — bumped on every event push WHILE the
    /// events lock is held, so ring order and seq order can never diverge.
    /// (Separate counter from `seq`, which numbers download items from d-1001.)
    event_seq: std::sync::atomic::AtomicU64,
    /// H-1 undo ring: removed items with their delete-time honesty flags.
    trash: Mutex<Vec<TrashedItem>>,
    /// Trash retention seconds (default 5). 0 = every entry expires on the
    /// next list/restore pass. Current value governs expiry (see purge_trash).
    pub trash_retention_secs: AtomicU64,
    /// Operator's fixed UTC offset in minutes for civil-time windows (H-5);
    /// DST is the operator's offset. Default 0 (UTC).
    pub civil_offset_mins: AtomicI64,
    /// Engine-side settings snapshot — the single source the download
    /// workers read (effective limit). The bridge owns the ROUTE copy and
    /// is the only writer, via update_settings (see bridge::commit_settings).
    pub settings_snapshot: Mutex<Settings>,
    /// R8-8 live URL-change mailboxes: id → an Option slot the RUNNING
    /// download worker consumes (passed as DownloadOptions.url_update). A URL
    /// parked here by request_url_change reaches the worker mid-flight; idle
    /// items are updated in place instead.
    url_updates: Mutex<HashMap<String, Arc<Mutex<Option<String>>>>>,
    /// R8-4 session counters — REAL terminal outcomes of downloads this
    /// engine actually ran (add/resume paths only; adopt/import are
    /// registrations of files that were never downloaded here, by design).
    st_completed: AtomicU64,
    st_failed: AtomicU64,
    st_bytes: AtomicU64,
    /// unix secs when this Engine was constructed — stats_json's session
    /// origin (never a made-up window).
    session_started_unix: AtomicU64,
    /// R9-5 monotonic mutation revision — starts at 1 and bumps on EVERY
    /// mutation (add/spawn, pause, resume, remove, rename, set_name,
    /// category, tags, done, fail, url-change). Progress ticks are NOT
    /// mutations (a delta would be useless otherwise); sync is independent of
    /// the events ring by law (no revision-bump events).
    revision: AtomicU64,
    /// R9-5 removed-ids ring, cap 500 — (id, revision at removal) so sync
    /// clients learn about deletions since their cursor. Oldest evicted.
    removed_log: Mutex<std::collections::VecDeque<(String, u64)>>,
    /// R9-5 per-item last-mutation revision (id → revision). Parallel map so
    /// the Item struct keeps its exact legacy field set (existing gate suites
    /// build exhaustive Item literals); wire semantics identical to an Item
    /// field with serde(default). Items absent from the map (pushed directly
    /// by tests) carry rev 0 — visible in full snapshots, invisible to deltas.
    item_revs: Mutex<HashMap<String, u64>>,
    /// R9-6 probe knowledge per item (id → resumable). Filled from REAL
    /// sources only: inspect() probe results for items with the same URL.
    /// Absent = unknown = the wire key is omitted (honest gap).
    item_resumable: Mutex<HashMap<String, bool>>,
    /// R9-3 injectable free-space provider — the real statvfs provider in the
    /// production constructor; tests inject stubs via set_disk_provider.
    disk_provider: Mutex<Option<DiskProvider>>,
    /// R9-1 shared persistent cookie jar — engine-owned; stamped into every
    /// DownloadOptions at spawn/resume. Values never leave the jar except to
    /// the downloader (cookies_list masks them with the fixed "***").
    jar: Arc<Mutex<httpdl::CookieJar>>,
    /// R9-1 jar dirty flag — flush cadence: cookies_add/cookies_remove and
    /// every download completion/failure/abort transition.
    jar_dirty: AtomicBool,
    /// R9-1 lazy-load latch — the jar loads from the SecretStore once, on
    /// first use; corrupt/missing → empty jar (honest).
    jar_loaded: AtomicBool,
    /// R9-1 SecretStore dir for jar persistence (key "cookie_jar", encrypted
    /// at rest). Set via set_secret_dir before the first cookie use.
    secret_dir: Mutex<Option<PathBuf>>,
    /// R9-1 per-item headers (id → values) — parallel map (see item_revs
    /// note). NEVER serialized into item JSON or events (no-echo law).
    item_headers: Mutex<HashMap<String, Vec<(String, String)>>>,
    /// R9-1 per-item cookies (id → entries) — parallel map as above.
    item_cookies: Mutex<HashMap<String, Vec<httpdl::CookieEntry>>>,
    /// R9 cycle-3 per-item proxy overrides (id → value): ONLY explicit
    /// per-add overrides live here (see add_checked_with_proxy) so a resume
    /// reproduces the item's own route (the same law as headers/cookies).
    /// Items without an override are ABSENT from the map and inherit the
    /// live global setting at every spawn/resume. Parallel map (see item_revs
    /// note) — never serialized into item JSON or events (no-echo law: the
    /// value may carry userinfo).
    item_proxy: Mutex<HashMap<String, String>>,
    /// R9-2 per-item content-type-guard bypass (id → true): an add with
    /// "allow_html": true stamps here so every resume reproduces the SAME
    /// decision (the resume path rebuilds options; without the stamp the
    /// guard would re-refuse a paused allow_html download — live-run L51
    /// follow-up). Absent = the guard stays armed. Parallel map (see the
    /// item_revs note) — never serialized into item JSON or events.
    item_allow_html: Mutex<HashMap<String, bool>>,
    /// R9 cycle-3 optional durable settings store for the engine-side runtime
    /// setter (set_proxy_url). `None` is the production default — the BRIDGE
    /// owns the settings store and every route commits through
    /// bridge::commit_settings. When a store IS attached (tests, future
    /// direct-engine hosts), the setter follows the commit law: clone →
    /// persist → commit, and a persist failure mutates NOTHING (memory
    /// follows disk, never leads it).
    settings_store: Mutex<Option<crate::settings::Store>>,
}

impl Engine {
    pub fn new(downloads_dir: PathBuf) -> Engine {
        Engine {
            items: Mutex::new(Vec::new()),
            events: Mutex::new(Vec::new()),
            downloads_dir: Mutex::new(downloads_dir),
            flags: Mutex::new(HashMap::new()),
            seq: std::sync::atomic::AtomicU64::new(1000),
            event_seq: std::sync::atomic::AtomicU64::new(0),
            trash: Mutex::new(Vec::new()),
            trash_retention_secs: AtomicU64::new(5), // H-1: 5s undo window
            civil_offset_mins: AtomicI64::new(0),
            settings_snapshot: Mutex::new(Settings::default()),
            url_updates: Mutex::new(HashMap::new()),
            st_completed: AtomicU64::new(0),
            st_failed: AtomicU64::new(0),
            st_bytes: AtomicU64::new(0),
            session_started_unix: AtomicU64::new(now_unix()),
            revision: AtomicU64::new(1),
            removed_log: Mutex::new(std::collections::VecDeque::new()),
            item_revs: Mutex::new(HashMap::new()),
            item_resumable: Mutex::new(HashMap::new()),
            disk_provider: Mutex::new(Some(real_disk_provider())),
            jar: Arc::new(Mutex::new(httpdl::CookieJar::default())),
            jar_dirty: AtomicBool::new(false),
            jar_loaded: AtomicBool::new(false),
            secret_dir: Mutex::new(None),
            item_headers: Mutex::new(HashMap::new()),
            item_cookies: Mutex::new(HashMap::new()),
            item_proxy: Mutex::new(HashMap::new()),
            item_allow_html: Mutex::new(HashMap::new()),
            settings_store: Mutex::new(None),
        }
    }

    /// Replace the engine-side settings snapshot. Called by the bridge after
    /// a successful persist (single ordered write path — memory follows disk,
    /// never leads it).
    pub fn update_settings(&self, s: Settings) {
        *self.settings_snapshot.lock().unwrap() = s;
    }

    /// The kbps cap a new/resumed download must carry: the manual
    /// settings.speed_limit_kbps wins; otherwise the first matching alt-speed
    /// window applies (civil time computed from unix + the configured UTC
    /// offset — H-5). `None` = unlimited, never a silent throttle.
    pub fn effective_limit_kbps(&self, settings: &Settings) -> Option<u64> {
        if settings.speed_limit_kbps.is_some() {
            return settings.speed_limit_kbps;
        }
        if settings.alt_speed_windows.is_empty() {
            return None;
        }
        let now = now_unix();
        let offset = self.civil_offset_mins.load(Ordering::SeqCst);
        let civil = crate::sched::civil_from_unix(now, offset);
        settings
            .alt_speed_windows
            .iter()
            .find(|w| crate::sched::window_contains(w, civil))
            .map(|w| w.kbps_limit)
    }

    /// H-1 undo window size in seconds (0 = entries expire immediately on
    /// the next trash_list/trash_restore pass).
    pub fn set_trash_retention(&self, secs: u64) {
        self.trash_retention_secs.store(secs, Ordering::SeqCst);
    }

    /// H-1 trash view: purge expired entries first (a REAL purge — the
    /// records are gone, not hidden), then return the honest view of what is
    /// still restorable.
    pub fn trash_list(&self, now_unix: u64) -> Vec<serde_json::Value> {
        self.purge_trash(now_unix);
        let retention = self.trash_retention_secs.load(Ordering::SeqCst);
        let trash = self.trash.lock().unwrap();
        trash
            .iter()
            .map(|t| {
                let expires_in = t
                    .trashed_unix
                    .saturating_add(retention)
                    .saturating_sub(now_unix);
                serde_json::json!({
                    "id": t.item.id,
                    "name": t.item.name,
                    "url": t.item.url,
                    "state": state_str(t.item.state),
                    "files_removed": t.files_removed,
                    "expires_in_secs": expires_in,
                })
            })
            .collect()
    }

    /// H-1 restore: put a trashed item back into the queue list. When the
    /// delete also removed the files, the restored record is honestly marked
    /// Missing and loses its (now meaningless) destination pointer. Expired
    /// or unknown ids refuse with the same named error.
    pub fn trash_restore(&self, id: &str, now_unix: u64) -> Result<String, String> {
        self.purge_trash(now_unix);
        let mut trash = self.trash.lock().unwrap();
        let pos = trash
            .iter()
            .position(|t| t.item.id == id)
            .ok_or_else(|| "trash entry not found or expired".to_string())?;
        let mut rec = trash.remove(pos);
        drop(trash);
        if rec.files_removed {
            rec.item.state = State::Missing;
            rec.item.dest = None;
            self.log_event(
                "sys",
                Level::Info,
                Topic::Engine,
                Some(id),
                &format!("restored {id} (files were deleted → honest missing state)"),
            );
        } else {
            self.log_event(
                "sys",
                Level::Info,
                Topic::Engine,
                Some(id),
                &format!("restored {id}"),
            );
        }
        self.items.lock().unwrap().push(rec.item);
        // R9-5: the restore is an add-back mutation — bump + stamp.
        let rev = self.bump_revision();
        self.item_revs.lock().unwrap().insert(id.to_string(), rev);
        Ok(id.to_string())
    }

    /// Park a removed item in the trash ring. The insert-time expiry snapshot
    /// is stamped from the retention CURRENT at delete time; purge/restore
    /// additionally re-judge against the CURRENT retention so
    /// set_trash_retention (ops/tests) applies at once — retention can only
    /// shorten a window, never resurrect an expired entry.
    fn push_trash(&self, item: Item, files_removed: bool) {
        let now = now_unix();
        let retention = self.trash_retention_secs.load(Ordering::SeqCst);
        self.trash.lock().unwrap().push(TrashedItem {
            item,
            files_removed,
            trashed_unix: now,
            expires_unix: now.saturating_add(retention),
        });
    }

    /// Real purge: expired records are REMOVED (never hidden behind a flag).
    /// Expiry = age ≥ current retention OR past the insert-time snapshot.
    /// Each purge is a real event and is logged (9-GUI-9: no silent losses).
    fn purge_trash(&self, now_unix: u64) {
        let retention = self.trash_retention_secs.load(Ordering::SeqCst);
        let expired: Vec<String> = {
            let trash = self.trash.lock().unwrap();
            trash
                .iter()
                .filter(|t| {
                    now_unix.saturating_sub(t.trashed_unix) >= retention
                        || now_unix >= t.expires_unix
                })
                .map(|t| t.item.id.clone())
                .collect()
        };
        if expired.is_empty() {
            return;
        }
        self.trash
            .lock()
            .unwrap()
            .retain(|t| !expired.iter().any(|id| id == &t.item.id));
        for id in expired {
            self.log_event(
                "sys",
                Level::Info,
                Topic::Engine,
                Some(&id),
                &format!("trash purged: {id} (expired)"),
            );
        }
    }

    fn next_id(&self) -> String {
        let n = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        format!("d-{n}")
    }

    /// Legacy push — the exact pre-R9-4 surface: `kind` stays "sys"|"dl"|"err"
    /// and every existing caller keeps compiling unchanged. The structured
    /// fields are derived: kind "err" → Critical, everything else → Info,
    /// topic Engine. (No existing call site passes a credential — the no-echo
    /// law holds by construction, and the gate tests keep it pinned.)
    pub fn log(&self, kind: &str, text: &str) {
        let (level, topic) = match kind {
            "err" => (Level::Critical, Topic::Engine),
            _ => (Level::Info, Topic::Engine),
        };
        self.log_event(kind, level, topic, None, text);
    }

    /// R9-4 structured push — the one place events enter the ring. `seq` is
    /// assigned under the events lock (monotonic from 1, bumped on every
    /// push), `ts_unix` is the real push time, and the ring is trimmed to
    /// EVENTS_RING_CAP. The structured level/topic/download_id ride ALONGSIDE
    /// the legacy kind — texts are never rewritten here (no-echo law: no
    /// caller may pass a token value; none does).
    pub fn log_event(
        &self,
        kind: &str,
        level: Level,
        topic: Topic,
        download_id: Option<&str>,
        text: &str,
    ) {
        let mut ev = self.events.lock().unwrap();
        // Under the existing lock: seq assignment and push are one step, so
        // ring order == seq order.
        let s = self.event_seq.fetch_add(1, Ordering::SeqCst) + 1;
        ev.push(Event {
            ts_unix: now_unix(),
            kind: kind.to_string(),
            text: text.to_string(),
            seq: s,
            level,
            topic,
            download_id: download_id.map(|d| d.to_string()),
        });
        let len = ev.len();
        if len > EVENTS_RING_CAP {
            ev.drain(0..len - EVENTS_RING_CAP); // bounded ring (9-GUI-9 / R-20 / R9-4)
        }
    }

    /// R9-4 read surface: events newer than `since_seq` as flat `LogEntry`
    /// snapshots, ascending by seq. `level_min` (when given) keeps only
    /// events with `level >= level_min` (order Debug < Info < Warning <
    /// Critical). `limit` caps the result to the MOST RECENT matches — when
    /// more than `limit` events match, the OLDEST of them are dropped and
    /// the returned slice still ascends (it is the last `limit` of the
    /// matching slice). `limit == 0` returns an empty Vec.
    pub fn log_since(
        &self,
        since_seq: u64,
        level_min: Option<Level>,
        limit: usize,
    ) -> Vec<LogEntry> {
        let ev = self.events.lock().unwrap();
        let mut matched: Vec<LogEntry> = ev
            .iter()
            .filter(|e| e.seq > since_seq)
            .filter(|e| match level_min {
                Some(min) => e.level >= min,
                None => true,
            })
            .map(|e| LogEntry {
                seq: e.seq,
                ts_unix: e.ts_unix,
                level: e.level,
                topic: e.topic,
                download_id: e.download_id.clone(),
                text: e.text.clone(),
            })
            .collect();
        // Already ascending (ring order == seq order). Cap to the most recent
        // `limit` by dropping from the FRONT — ascending order is preserved.
        let excess = matched.len().saturating_sub(limit);
        matched.drain(0..excess);
        matched
    }

    /// Register + start a download synchronously in the background thread pool.
    /// Returns the item id immediately; the state machine runs on its thread.
    /// `name_override` comes from /add `name` when the extension supplies one.
    /// R8-5: the legacy surface IS the Allow policy — duplicates just add
    /// another item, byte-identical to the pre-R8 behavior.
    pub fn add(
        self: &std::sync::Arc<Self>,
        url: String,
        name_override: Option<String>,
        queue: String,
        opts: DownloadOptions,
    ) -> String {
        // Allow NEVER refuses, so this expect is structurally unreachable —
        // named for the truth law, never a silent unwrap chain.
        self.add_checked(url, name_override, queue, opts, DuplicatePolicy::Allow)
            .expect("Allow policy never refuses")
    }

    /// R8-5 duplicate-aware add. The list is scanned for an item with the
    /// EXACT same URL (verbatim string match, first match wins) and the given
    /// policy decides:
    /// - Ask → Err(Duplicate) carrying the existing id;
    /// - Resume → a Done twin is REUSED: Ok(existing_id), the list stays
    ///   untouched and a real log line names the reuse; any other twin state
    ///   refuses exactly like Ask (documented above on DuplicatePolicy);
    /// - Numbered → a NEW item is added with a bumped display name
    ///   (numbered_name over the current names);
    /// - Allow → a NEW item, no renaming.
    pub fn add_checked(
        self: &std::sync::Arc<Self>,
        url: String,
        name_override: Option<String>,
        queue: String,
        opts: DownloadOptions,
        policy: DuplicatePolicy,
    ) -> Result<String, AddRefusal> {
        // Legacy surface (bridge + every existing gate caller keep compiling
        // unchanged): no per-download extras. R9-1's extras ride the
        // add_checked_with variant (the /add bridge payload adopts it in the
        // next bridge cycle).
        self.add_checked_with(
            url,
            name_override,
            queue,
            opts,
            policy,
            Vec::new(),
            Vec::new(),
        )
    }

    /// R9-1 duplicate-aware add WITH per-download headers/cookies. The extras
    /// are stored per item and stamped into every spawn/resume of this item
    /// together with the shared persistent jar (R9-1) and the free-space seam
    /// (R9-3). Values NEVER appear in events, logs, or item JSON (no-echo law).
    /// CONTRACT NOTE: the pinned contract wording "add()/add_checked() gain
    /// optional headers+cookies" would change the two functions' arity and
    /// break every existing call site (bridge.rs + gate suites are outside
    /// this pair's ownership), so the extras-capable variant is ADDITIVE:
    /// add()/add_checked() keep their exact legacy signatures and delegate.
    // The 8-argument shape is contract-pinned (above); the lint threshold
    // is deliberately waived here, never reshaped.
    #[allow(clippy::too_many_arguments)]
    pub fn add_checked_with(
        self: &std::sync::Arc<Self>,
        url: String,
        name_override: Option<String>,
        queue: String,
        opts: DownloadOptions,
        policy: DuplicatePolicy,
        headers: Vec<(String, String)>,
        cookies: Vec<httpdl::CookieEntry>,
    ) -> Result<String, AddRefusal> {
        match self.resolve_twin(&url, name_override, policy) {
            TwinDecision::Refuse(r) => Err(r),
            TwinDecision::Reuse(id) => Ok(id),
            TwinDecision::Proceed(name) => {
                Ok(self.spawn_download(url, name, queue, opts, headers, cookies, None))
            }
        }
    }

    /// Shared duplicate-policy decision (R9 cycle-3): ONE implementation of
    /// the twin scan behind add_checked_with and add_checked_with_proxy, so
    /// the two add variants can never drift. Refusal shapes and log lines
    /// are byte-identical to the pre-refactor behavior.
    fn resolve_twin(
        &self,
        url: &str,
        name_override: Option<String>,
        policy: DuplicatePolicy,
    ) -> TwinDecision {
        let twin = {
            let items = self.items.lock().unwrap();
            items
                .iter()
                .find(|i| i.url == url)
                .map(|i| (i.id.clone(), i.state, i.name.clone()))
        };
        if let Some((existing_id, twin_state, twin_name)) = twin {
            match policy {
                DuplicatePolicy::Ask => {
                    return TwinDecision::Refuse(AddRefusal::Duplicate {
                        existing_id,
                        policy,
                    });
                }
                DuplicatePolicy::Resume => {
                    if twin_state == State::Done {
                        self.log_event(
                            "sys",
                            Level::Info,
                            Topic::Engine,
                            Some(&existing_id),
                            &format!("duplicate-resume: reusing {existing_id}"),
                        );
                        return TwinDecision::Reuse(existing_id);
                    }
                    return TwinDecision::Refuse(AddRefusal::Duplicate {
                        existing_id,
                        policy,
                    });
                }
                DuplicatePolicy::Numbered => {
                    // No override → the twin's own display name is the truth
                    // of what the list already shows for this URL.
                    let base = name_override.unwrap_or(twin_name);
                    let numbered = {
                        let items = self.items.lock().unwrap();
                        let names: Vec<String> = items.iter().map(|i| i.name.clone()).collect();
                        numbered_name(&base, &names)
                    };
                    return TwinDecision::Proceed(Some(numbered));
                }
                DuplicatePolicy::Allow => return TwinDecision::Proceed(name_override),
            }
        }
        TwinDecision::Proceed(name_override)
    }

    /// R9 cycle-3 duplicate-aware add WITH a per-download proxy override, on
    /// top of the headers/cookies variant. `proxy_url`:
    /// - `Some(url)` — this download rides the given proxy REGARDLESS of the
    ///   global setting. The value is structurally validated HERE through the
    ///   SAME settings-level rule the global setting obeys (http/https scheme
    ///   with a non-empty host): a bad proxy refuses with the named
    ///   `AddRefusal::BadProxy` BEFORE the twin scan, so no doomed item is
    ///   ever registered. An accepted override STICKS to the item (per-item
    ///   map, like headers/cookies) and every future resume reproduces the
    ///   same route.
    /// - `None` — no override: the CURRENT global setting applies (the same
    ///   single-source stamping every plain add gets; nothing is pinned).
    ///
    /// No-echo law: the URL (which may carry userinfo) never reaches events,
    /// logs, or error texts — only the structural reason does.
    // The 9-argument shape is contract-pinned (add_checked_with + proxy);
    // the lint threshold is deliberately waived here, never reshaped.
    #[allow(clippy::too_many_arguments)]
    pub fn add_checked_with_proxy(
        self: &std::sync::Arc<Self>,
        url: String,
        name_override: Option<String>,
        queue: String,
        opts: DownloadOptions,
        policy: DuplicatePolicy,
        headers: Vec<(String, String)>,
        cookies: Vec<httpdl::CookieEntry>,
        proxy_url: Option<String>,
    ) -> Result<String, AddRefusal> {
        // Named early gate on the per-add proxy — the bare structural reasons
        // ride the refusal (never the URL itself).
        if let Some(p) = &proxy_url {
            if let Err(reason) = crate::settings::proxy_url_reason(p) {
                return Err(AddRefusal::BadProxy { reason });
            }
        }
        // The twin law is the SHARED one (resolve_twin) — the two add
        // variants cannot drift.
        match self.resolve_twin(&url, name_override, policy) {
            TwinDecision::Refuse(r) => Err(r),
            TwinDecision::Reuse(id) => Ok(id),
            TwinDecision::Proceed(name) => {
                Ok(self.spawn_download(url, name, queue, opts, headers, cookies, proxy_url))
            }
        }
    }

    /// The single spawn path behind add()/add_checked()/add_checked_with()/
    /// add_checked_with_proxy(): register the item, stamp the effective speed
    /// cap (cycle-2), the effective proxy (R9 cycle-3), the live URL-change
    /// mailbox (R8-8), the per-download extras + shared jar (R9-1) and the
    /// free-space seam (R9-3) onto the options, and hand the download to a
    /// worker. `proxy_override` is the per-add proxy (add_checked_with_proxy)
    /// or None — the stamp then falls back to the live global setting.
    // The 8-argument shape is the natural extension of the pinned add shapes
    // (the per-add proxy rides one level deeper); the lint threshold is
    // deliberately waived here, never reshaped.
    #[allow(clippy::too_many_arguments)]
    fn spawn_download(
        self: &std::sync::Arc<Self>,
        url: String,
        name_override: Option<String>,
        queue: String,
        mut opts: DownloadOptions,
        headers: Vec<(String, String)>,
        cookies: Vec<httpdl::CookieEntry>,
        proxy_override: Option<String>,
    ) -> String {
        let id = self.next_id();
        let name = name_override.unwrap_or_else(|| httpdl_probe_name(&url));
        // LIVE-RUN L51 fix: the item's decided name is the DISK name too —
        // the URL-derived fallback in httpdl stays for callers without one.
        opts.disk_name = Some(name.clone());
        // Single source of truth for speed caps (cycle-2): the engine stamps
        // the effective limit onto every new download, so manual settings and
        // alt-speed windows reach workers without route cooperation.
        let mut opts = opts;
        opts.speed_limit_kbps = self.effective_limit_kbps(&self.settings_snapshot.lock().unwrap());
        // R9 cycle-3: single source of truth for the proxy route — every new
        // download is stamped with the effective proxy: an explicit per-add
        // override wins; otherwise the CURRENT global setting applies (the
        // same live-read law as the speed cap; a later global change reaches
        // every download spawned afterwards).
        opts.proxy_url = proxy_override
            .clone()
            .or_else(|| self.settings_snapshot.lock().unwrap().proxy_url.clone());
        // R8-8: every new download carries its URL-change mailbox so a
        // mid-flight request_url_change reaches the RUNNING worker.
        opts.url_update = Some(self.url_update_channel(&id));
        // R9-1: the per-download extras REPLACE whatever the caller carried —
        // the engine is the single source of truth for per-item headers and
        // cookies (stored here, re-stamped on every resume of this item).
        if !headers.is_empty() {
            opts.headers = headers;
        }
        if !cookies.is_empty() {
            opts.cookies = cookies;
        }
        // R9-1: the shared persistent jar rides on every spawn — httpdl reads
        // it at request build and absorbs Set-Cookie responses in memory; the
        // engine persists it on its own cadence (see jar_flush).
        opts.cookie_jar = Some(self.jar.clone());
        // R9-3: the free-space seam — httpdl consults it before the first
        // write and on its write-path cadence, aborting with the named
        // DiskFull error; the engine maps that to the Paused state below
        // (never Failed) and its watchdog tick auto-resumes when space
        // recovers.
        opts.free_space = self.disk_seam();
        // R9-1: mirror the STAMPED per-download extras into the per-item maps
        // so every future resume reproduces exactly what the first run used.
        self.item_headers
            .lock()
            .unwrap()
            .insert(id.clone(), opts.headers.clone());
        self.item_cookies
            .lock()
            .unwrap()
            .insert(id.clone(), opts.cookies.clone());
        // R9 cycle-3: an EXPLICIT per-add override sticks to the item (the
        // same law as headers/cookies) so every future resume reproduces the
        // same route; items without an override stay ABSENT from the map and
        // inherit the live global setting on resume. The value never leaves
        // this map except to the downloader (no-echo law).
        if let Some(px) = proxy_override {
            self.item_proxy.lock().unwrap().insert(id.clone(), px);
        }
        // R9-2: an explicit allow_html opt-in sticks to the item so every
        // future resume reproduces the same guard decision (absent = armed).
        if opts.allow_html {
            self.item_allow_html
                .lock()
                .unwrap()
                .insert(id.clone(), true);
        }
        // R9-5: the add/spawn mutation — bump + stamp the item's rev.
        let rev = self.bump_revision();
        let item = Item {
            id: id.clone(),
            url: url.clone(),
            name,
            category: None,
            tags: Vec::new(),
            queue,
            state: State::Active,
            bytes_done: 0,
            bytes_total: 0,
            bps: 0,
            conns: 0,
            error: None,
            dest: None,
            sha256: None,
            final_url: None,
            source_chain: Vec::new(),
        };
        self.items.lock().unwrap().push(item);
        self.item_revs.lock().unwrap().insert(id.clone(), rev);
        self.log_event(
            "sys",
            Level::Info,
            Topic::Engine,
            Some(&id),
            &format!("added {id}"),
        );

        let eng = std::sync::Arc::clone(self);
        let id_c = id.clone();
        let flag = Arc::new(AtomicBool::new(false));
        self.flags
            .lock()
            .unwrap()
            .insert(id.clone(), Arc::clone(&flag));
        std::thread::spawn(move || {
            let dest = eng.downloads_dir.lock().unwrap().clone();
            let stop = flag;
            // download_with_report (O-10): the report carries the final URL and
            // the full attempt chain — real provenance stored on the item.
            let r = httpdl::download_with_report(&url, &dest, &opts, &stop, &|p: Progress| {
                {
                    let mut items = eng.items.lock().unwrap();
                    if let Some(it) = items.iter_mut().find(|i| i.id == id_c) {
                        it.bytes_done = p.downloaded;
                        it.bytes_total = p.total;
                        it.bps = p.bytes_per_sec;
                        it.conns = p.connections_active;
                    }
                }
                // R9-3 activity tick (watchdog) — runs on every progress
                // event, never on a busy loop. Progress ticks are NOT
                // mutations: the tick itself only reads space and acts when a
                // threshold is actually crossed.
                eng.disk_watchdog_tick();
            });
            let mut items = eng.items.lock().unwrap();
            // The Done arm snapshots the finished item so the post-completion
            // hook (R8-7) can fire AFTER the list lock is released — the hook
            // reads settings and spawns a process, never under the lock.
            let mut done_snapshot: Option<Item> = None;
            if let Some(it) = items.iter_mut().find(|i| i.id == id_c) {
                match r {
                    Ok(rep) => {
                        // R9-5: the done mutation — bump + stamp.
                        let rev = eng.bump_revision();
                        eng.item_revs.lock().unwrap().insert(id_c.clone(), rev);
                        it.state = State::Done;
                        it.dest = Some(rep.path.to_string_lossy().into_owned());
                        it.sha256 = Some(rep.sha256);
                        it.final_url = Some(rep.final_url.clone());
                        it.source_chain = rep.attempts.clone();
                        it.conns = 0;
                        // R9-3: a Done item carries no error — a disk-full
                        // pause that raced a successful completion resolves
                        // here (a finished download is not disk-full).
                        it.error = None;
                        let failover_note = if rep.attempts.len() > 1 {
                            format!(" (via {} — {} attempts)", rep.final_url, rep.attempts.len())
                        } else {
                            String::new()
                        };
                        eng.log_event(
                            "dl",
                            Level::Info,
                            Topic::Engine,
                            Some(&id_c),
                            &format!("{id_c} completed → {}{failover_note}", rep.path.display()),
                        );
                        // R8-4: a REAL Done outcome — session stats.
                        eng.st_completed.fetch_add(1, Ordering::SeqCst);
                        eng.st_bytes.fetch_add(it.bytes_total, Ordering::SeqCst);
                        done_snapshot = Some(it.clone());
                    }
                    Err(e) => {
                        // R9-5: the fail/pause mutation — bump + stamp.
                        let rev = eng.bump_revision();
                        eng.item_revs.lock().unwrap().insert(id_c.clone(), rev);
                        let msg = e.to_string();
                        if let httpdl::DlError::DiskFull { free_bytes } = e {
                            // R9-3 mapping: DiskFull NEVER lands in Failed —
                            // the item pauses with the honest short error and
                            // the journal stays for the auto-resume watchdog.
                            // Text carries the real measured number only.
                            it.state = State::Paused;
                            it.error = Some("disk-full".to_string());
                            it.bps = 0;
                            it.conns = 0;
                            eng.log_event(
                                "sys",
                                Level::Warning,
                                Topic::Fs,
                                Some(&id_c),
                                &format!("{id_c} parked paused: disk-full ({free_bytes} bytes free) — staging + journal kept for resume"),
                            );
                        } else if msg.contains("stopped by request") {
                            // A real pause: state Paused, journal kept — resume
                            // continues from the watermark (never restarts).
                            it.state = State::Paused;
                            it.bps = 0;
                            it.conns = 0;
                            eng.log_event(
                                "sys",
                                Level::Info,
                                Topic::Engine,
                                Some(&id_c),
                                &format!("{id_c} paused (journal kept)"),
                            );
                        } else {
                            it.state = State::Failed;
                            it.error = Some(msg.clone());
                            it.conns = 0;
                            eng.log_event(
                                "err",
                                Level::Critical,
                                Topic::Engine,
                                Some(&id_c),
                                &format!("{id_c} failed: {msg}"),
                            );
                            // R8-4: a REAL Failed outcome (a pause is not).
                            eng.st_failed.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                }
            }
            drop(items);
            if let Some(done) = done_snapshot {
                eng.fire_on_complete(&done);
            }
            // R9-1 flush hook: the download terminal transition may have
            // absorbed Set-Cookie values into the shared jar — persist them.
            eng.jar_flush();
        });
        id
    }

    pub fn pause_all(&self) {
        // Signal every live worker through its own flag; the worker exits with
        // the named "stopped by request" error and the item lands in Paused
        // with its journal intact.
        let flags = self.flags.lock().unwrap();
        for f in flags.values() {
            f.store(true, Ordering::SeqCst);
        }
        drop(flags);
        self.log_event("sys", Level::Info, Topic::Engine, None, "pause-all");
    }

    /// R10: pause ONE item (the `queue: true` add law — "add to the queue
    /// without starting"). Same semantics as `pause_all` for a single id:
    /// the live worker exits through its own stop flag and the item lands
    /// in Paused with its journal intact. An unknown id is a named error —
    /// never a silent success.
    pub fn pause_one(&self, id: &str) -> Result<(), String> {
        let flag = {
            let flags = self.flags.lock().unwrap();
            flags.get(id).cloned()
        };
        match flag {
            Some(f) => {
                f.store(true, Ordering::SeqCst);
                self.log_event("sys", Level::Info, Topic::Engine, Some(id), "pause-one");
                Ok(())
            }
            None => Err(format!("pause-one refused: id {id} not found")),
        }
    }

    /// R10: write a subtitle sidecar (.srt) beside the downloads — the
    /// extension now sends the REAL subtitle content with `/add` (name +
    /// text), so the file must land on disk, not just be promised. Law:
    /// the name passes the published [`sanitize_file_name`] guard, `.srt`
    /// is appended when missing, the content is capped at 2 MiB, and the
    /// written path is returned for the wire response. A write failure is
    /// a named error — the route answers 400, never a fake ok.
    pub fn write_sidecar_srt(&self, name: &str, content: &str) -> Result<String, String> {
        const SRT_MAX_BYTES: usize = 2 * 1024 * 1024;
        if content.len() > SRT_MAX_BYTES {
            return Err("bad-srt (content larger than 2 MiB)".to_string());
        }
        if content.is_empty() {
            return Err("bad-srt (empty content)".to_string());
        }
        let cleaned = crate::httpdl::sanitize_file_name(name);
        if cleaned.trim().is_empty() {
            return Err("bad-srt (name empty after sanitize)".to_string());
        }
        let file_name = if cleaned.to_ascii_lowercase().ends_with(".srt") {
            cleaned
        } else {
            format!("{cleaned}.srt")
        };
        let path = {
            let root = self.downloads_dir.lock().unwrap().clone();
            // The sidecar must never fail just because the downloads root
            // does not exist yet (a subtitle-only add is a valid first add).
            if std::fs::create_dir_all(&root).is_err() {
                return Err(format!(
                    "srt-write-failed: downloads dir not creatable ({})",
                    root.display()
                ));
            }
            root.join(&file_name)
        };
        std::fs::write(&path, content.as_bytes())
            .map_err(|e| format!("srt-write-failed ({file_name}): {e}"))?;
        self.log_event(
            "sys",
            Level::Info,
            Topic::Engine,
            None,
            &format!(
                "sidecar .srt written: {file_name} ({} bytes)",
                content.len()
            ),
        );
        Ok(path.display().to_string())
    }

    pub fn resume_all(self: &std::sync::Arc<Self>) {
        self.log_event("sys", Level::Info, Topic::Engine, None, "resume-all");
        // Items that were mid-flight resume from staging via the same download
        // entry point (journal-driven). Done/failed stay untouched.
        let pending: Vec<(String, String)> = self
            .items
            .lock()
            .unwrap()
            .iter()
            .filter(|i| i.state == State::Paused || i.state == State::Queued)
            .map(|i| (i.id.clone(), i.url.clone()))
            .collect();
        for (id, url) in pending {
            // R9-5: the resume mutation — bump + stamp per resumed item.
            let rev = self.bump_revision();
            self.item_revs.lock().unwrap().insert(id.clone(), rev);
            let flag = Arc::new(AtomicBool::new(false));
            self.flags
                .lock()
                .unwrap()
                .insert(id.clone(), Arc::clone(&flag));
            self.spawn_resume_worker(id, url, flag);
        }
    }

    /// The shared resume worker (used by resume_all AND the R9-3 disk-full
    /// auto-resume): journal-driven download with the full option stamping —
    /// effective speed cap (cycle-2), URL-change mailbox (R8-8), the item's
    /// per-download headers/cookies + the shared jar (R9-1), the free-space
    /// seam (R9-3), and the watchdog tick on every progress event.
    fn spawn_resume_worker(
        self: &std::sync::Arc<Self>,
        id: String,
        url: String,
        flag: Arc<AtomicBool>,
    ) {
        let eng = std::sync::Arc::clone(self);
        std::thread::spawn(move || {
            let dest = eng.downloads_dir.lock().unwrap().clone();
            let stop = flag;
            // Resumed downloads also carry the effective limit (manual
            // setting or alt-speed window) — the cap is a session law.
            // R8-8: resumes are live too — the same URL-change mailbox
            // law as fresh adds.
            // R9-1: a resume reproduces the item's stamped per-download
            // extras exactly, plus the shared persistent jar.
            // R9-3: the free-space seam rides on resumes too.
            // R9 cycle-3: a resume rides the item's own route — the explicit
            // per-add override when one was stamped at spawn (absent from the
            // map = no override), otherwise the CURRENT global setting (the
            // same session law as the speed cap). Computed as its OWN
            // statement BEFORE the options literal: the speed-cap field's
            // settings_snapshot guard lives until the whole `let` statement
            // ends, so re-locking that mutex inside the literal would
            // self-deadlock.
            let proxy = eng
                .item_proxy
                .lock()
                .unwrap()
                .get(&id)
                .cloned()
                .or_else(|| eng.settings_snapshot.lock().unwrap().proxy_url.clone());
            // LIVE-RUN L51 fix: a resume reproduces the item's decided name as
            // the disk name (the same law as fresh adds — the journal/staging
            // pair is keyed by this name, so it MUST stay stable per item).
            let item_name = eng
                .items
                .lock()
                .unwrap()
                .iter()
                .find(|i| i.id == id)
                .map(|i| i.name.clone());
            let opts = DownloadOptions {
                speed_limit_kbps: eng.effective_limit_kbps(&eng.settings_snapshot.lock().unwrap()),
                url_update: Some(eng.url_update_channel(&id)),
                headers: eng
                    .item_headers
                    .lock()
                    .unwrap()
                    .get(&id)
                    .cloned()
                    .unwrap_or_default(),
                cookies: eng
                    .item_cookies
                    .lock()
                    .unwrap()
                    .get(&id)
                    .cloned()
                    .unwrap_or_default(),
                cookie_jar: Some(eng.jar.clone()),
                free_space: eng.disk_seam(),
                proxy_url: proxy,
                // R9-2: a stamped allow_html opt-in survives the resume (the
                // same decision law as the per-item headers/cookies).
                allow_html: *eng
                    .item_allow_html
                    .lock()
                    .unwrap()
                    .get(&id)
                    .unwrap_or(&false),
                disk_name: item_name,
                ..Default::default()
            };
            // Note (credentials): DownloadOptions username/password are NOT
            // journaled on the item — a resume of an auth-protected download
            // runs unauthenticated and fails with the server's named 401.
            // Secrets never rest on disk in the queue state.
            let r = httpdl::download_with_report(&url, &dest, &opts, &stop, &|p: Progress| {
                {
                    let mut items = eng.items.lock().unwrap();
                    if let Some(it) = items.iter_mut().find(|i| i.id == id) {
                        it.bytes_done = p.downloaded;
                        it.bytes_total = p.total;
                        it.bps = p.bytes_per_sec;
                        it.conns = p.connections_active;
                    }
                }
                // R9-3 activity tick (watchdog) — same law as fresh adds.
                eng.disk_watchdog_tick();
            });
            let mut items = eng.items.lock().unwrap();
            // The Done arm snapshots the item so the post-completion hook
            // (R8-7) fires AFTER the list lock is released (same law as
            // the fresh-add worker above).
            let mut done_snapshot: Option<Item> = None;
            if let Some(it) = items.iter_mut().find(|i| i.id == id) {
                match r {
                    Ok(rep) => {
                        // R9-5: the done mutation — bump + stamp.
                        let rev = eng.bump_revision();
                        eng.item_revs.lock().unwrap().insert(id.clone(), rev);
                        it.state = State::Done;
                        it.dest = Some(rep.path.to_string_lossy().into_owned());
                        it.sha256 = Some(rep.sha256);
                        it.final_url = Some(rep.final_url.clone());
                        // Provenance ACCUMULATES across runs: the chain is
                        // everything this item really tried (paused runs
                        // included) — len>1 still means "failover/retry of
                        // another URL actually happened".
                        it.source_chain.extend(rep.attempts.iter().cloned());
                        it.conns = 0;
                        // R9-3: a Done item carries no error (see fresh-add
                        // worker note — the disk-full pause resolves).
                        it.error = None;
                        eng.log_event(
                            "dl",
                            Level::Info,
                            Topic::Engine,
                            Some(&id),
                            &format!("{id} resumed & completed → {}", rep.path.display()),
                        );
                        // R8-4: a REAL Done outcome — session stats.
                        eng.st_completed.fetch_add(1, Ordering::SeqCst);
                        eng.st_bytes.fetch_add(it.bytes_total, Ordering::SeqCst);
                        done_snapshot = Some(it.clone());
                    }
                    Err(e) => {
                        // R9-5: the fail/pause mutation — bump + stamp.
                        let rev = eng.bump_revision();
                        eng.item_revs.lock().unwrap().insert(id.clone(), rev);
                        let msg = e.to_string();
                        if let httpdl::DlError::DiskFull { free_bytes } = e {
                            // R9-3 mapping: DiskFull NEVER lands in Failed —
                            // Paused with the honest short error; the watchdog
                            // auto-resumes when space recovers.
                            it.state = State::Paused;
                            it.error = Some("disk-full".to_string());
                            it.bps = 0;
                            it.conns = 0;
                            eng.log_event(
                                "sys",
                                Level::Warning,
                                Topic::Fs,
                                Some(&id),
                                &format!("{id} parked paused: disk-full ({free_bytes} bytes free) — staging + journal kept for resume"),
                            );
                        } else if msg.contains("stopped by request") {
                            // Re-paused mid-resume: stay Paused (journal kept)
                            // so the next resume still finds it — review-X R1.
                            it.state = State::Paused;
                            it.bps = 0;
                            it.conns = 0;
                            eng.log_event(
                                "sys",
                                Level::Info,
                                Topic::Engine,
                                Some(&id),
                                &format!("{id} paused during resume (journal kept)"),
                            );
                        } else {
                            it.state = State::Failed;
                            it.error = Some(msg.clone());
                            eng.log_event(
                                "err",
                                Level::Critical,
                                Topic::Engine,
                                Some(&id),
                                &format!("{id} resume failed: {msg}"),
                            );
                            // R8-4: a REAL Failed outcome (a pause is not).
                            eng.st_failed.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                }
            }
            drop(items);
            if let Some(done) = done_snapshot {
                eng.fire_on_complete(&done);
            }
            // R9-1 flush hook — same cadence as the fresh-add worker.
            eng.jar_flush();
        });
    }

    // ---- R8 additions: rename · session stats · post-completion hook · live URL change ----

    /// R8-6 rename: changes the item's DISPLAY name ONLY — files on disk are
    /// never touched and `dest` is never rewritten (the real file keeps its
    /// name; physically renaming/moving a file is a separate explicit
    /// command). Refusals are named: an empty/whitespace-only name, a name
    /// longer than 200 characters (chars, not bytes), and an unknown id.
    pub fn set_name(&self, id: &str, name: &str) -> Result<(), String> {
        if name.trim().is_empty() {
            return Err("rename refused: name must not be empty".to_string());
        }
        if name.chars().count() > 200 {
            return Err("rename refused: name longer than 200 characters".to_string());
        }
        let mut items = self.items.lock().unwrap();
        let idx = items
            .iter()
            .position(|i| i.id == id)
            .ok_or("id not found")?;
        let old = items[idx].name.clone();
        items[idx].name = name.to_string();
        drop(items);
        // R9-5: the rename mutation — bump + stamp.
        let rev = self.bump_revision();
        self.item_revs.lock().unwrap().insert(id.to_string(), rev);
        self.log_event(
            "sys",
            Level::Info,
            Topic::Engine,
            Some(id),
            &format!("{id} renamed: {old:?} → {name:?}"),
        );
        Ok(())
    }

    /// R8-4 session + list stats. `session` counts what THIS engine really
    /// ran since construction (completed/failed downloads and their bytes —
    /// never registrations like adopt/import); `list` is derived LIVE from
    /// the current items — no caches, no invented numbers.
    pub fn stats_json(&self) -> serde_json::Value {
        let (mut active, mut paused, mut queued, mut done, mut failed, mut missing) =
            (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
        let mut bytes_total_sum = 0u64;
        let mut bytes_done_sum = 0u64;
        let total = {
            let items = self.items.lock().unwrap();
            for i in items.iter() {
                match i.state {
                    State::Active => active += 1,
                    State::Paused => paused += 1,
                    State::Queued => queued += 1,
                    State::Done => done += 1,
                    State::Failed => failed += 1,
                    State::Missing => missing += 1,
                }
                bytes_total_sum += i.bytes_total;
                bytes_done_sum += i.bytes_done;
            }
            items.len()
        };
        let mut out = serde_json::json!({
            "session": {
                "started_unix": self.session_started_unix.load(Ordering::SeqCst),
                "completed": self.st_completed.load(Ordering::SeqCst),
                "failed": self.st_failed.load(Ordering::SeqCst),
                "bytes": self.st_bytes.load(Ordering::SeqCst),
            },
            "list": {
                "total": total,
                "by_state": {
                    "active": active,
                    "paused": paused,
                    "queued": queued,
                    "done": done,
                    "failed": failed,
                    "missing": missing,
                },
                "bytes_total_sum": bytes_total_sum,
                "bytes_done_sum": bytes_done_sum,
            },
        });
        // R9-3: REAL free bytes on the downloads root (the first save root)
        // via the engine's disk provider. Contract: None → the KEY IS ABSENT
        // (never null, never invented) — sync_delta omits it the same way.
        if let Some(free) = self.disk_free_on_downloads_root() {
            out["disk_free_bytes"] = serde_json::json!(free);
        }
        out
    }

    /// R8-7 set the post-completion command on the engine-side snapshot (the
    /// same single-source snapshot the workers read). fire_on_complete reads
    /// the CURRENT snapshot at fire time, so an update here applies to every
    /// download that completes afterwards — no stale copies.
    pub fn set_on_complete_command(&self, cmd: Option<String>) {
        self.settings_snapshot.lock().unwrap().on_complete_command = cmd;
    }

    // ---- R9 cycle-3: the download proxy (settings+engine side) ----

    /// R9 cycle-3: attach the durable settings store the engine-side runtime
    /// setter (set_proxy_url) persists through. The production engine has
    /// NONE — the bridge owns the settings store and every route commits
    /// through bridge::commit_settings; this is the test/direct-host seam
    /// (same pattern as set_secret_dir for the cookie jar).
    pub fn set_settings_store(&self, store: crate::settings::Store) {
        *self.settings_store.lock().unwrap() = Some(store);
    }

    /// R9 cycle-3: the CURRENT effective download proxy (the engine snapshot
    /// the spawn/resume paths stamp into every DownloadOptions). `None` =
    /// direct connections.
    pub fn proxy_url(&self) -> Option<String> {
        self.settings_snapshot.lock().unwrap().proxy_url.clone()
    }

    /// R9 cycle-3: set the download proxy on the engine-side snapshot — the
    /// same single-source snapshot the workers stamp at spawn/resume, so the
    /// change applies to every download started afterwards (no stale copies;
    /// the law set by set_on_complete_command).
    ///
    /// Validation runs FIRST through the settings-level rule
    /// (settings::validate_proxy_url_opt — the SAME rule Store::load applies):
    /// `None` is always valid; `Some(url)` must be an http:// or https:// URL
    /// with a non-empty host — anything else is a named refusal
    /// ("bad-proxy-url: …") and NOTHING changes (neither memory nor disk).
    ///
    /// Commit law (pinned by commit_gate.rs): when a durable settings store
    /// is attached (set_settings_store), the value is persisted BEFORE the
    /// snapshot moves — a persist failure returns "settings-save-failed: …"
    /// and leaves the snapshot EXACTLY as it was (memory follows disk, never
    /// leads it). Without a store the change is memory-only (honest, the same
    /// as the cookie jar without a secret dir; the bridge route remains the
    /// persisting writer in production). The route-level commit order (clone
    /// → validate → persist → bridge copy → engine snapshot) is unchanged.
    ///
    /// No-echo law: the URL (which may carry userinfo) never reaches the log
    /// — only the fact of the change does. Settings mutations do not bump the
    /// sync revision (the revision tracks the item surface, matching
    /// duplicate_policy/on_complete_command).
    pub fn set_proxy_url(&self, v: Option<String>) -> Result<(), String> {
        crate::settings::validate_proxy_url_opt(&v)?;
        let mut next = self.settings_snapshot.lock().unwrap().clone();
        next.proxy_url = v;
        if let Some(store) = self.settings_store.lock().unwrap().as_ref() {
            store
                .save(&next)
                .map_err(|e| format!("settings-save-failed: {e}"))?;
        }
        let enabled = next.proxy_url.is_some();
        *self.settings_snapshot.lock().unwrap() = next;
        self.log_event(
            "sys",
            Level::Info,
            Topic::Engine,
            None,
            if enabled {
                "download proxy enabled"
            } else {
                "download proxy cleared"
            },
        );
        Ok(())
    }

    /// R8-7 fire the post-completion hook for a freshly-Done item. The
    /// command is read from the CURRENT settings snapshot at fire time.
    /// `None` → total silence (no spawn, no log). Some(cmd) → argv tokens
    /// (whitespace-separated, double-quoted segments gathered — split_command_tokens)
    /// with placeholders substituted per token ({path} {name} {url} {sha256}
    /// {category}; an Option-less field becomes the empty string), then the
    /// program runs DIRECTLY — Command::new(tokens[0]) with NO shell, ever.
    /// stdin is /dev/null, captured stdout lands in eng.log; the exit status
    /// (or a named spawn error) is LOG-ONLY — it never touches item state.
    fn fire_on_complete(&self, item: &Item) {
        let cmd = self
            .settings_snapshot
            .lock()
            .unwrap()
            .on_complete_command
            .clone();
        let Some(cmd) = cmd else { return };
        let mut tokens = split_command_tokens(&cmd);
        if tokens.is_empty() {
            self.log_event(
                "err",
                Level::Critical,
                Topic::Engine,
                Some(item.id.as_str()),
                "on-complete: empty command — nothing spawned",
            );
            return;
        }
        for t in tokens.iter_mut() {
            *t = t
                .replace("{path}", item.dest.as_deref().unwrap_or(""))
                .replace("{name}", &item.name)
                .replace("{url}", &item.url)
                .replace("{sha256}", item.sha256.as_deref().unwrap_or(""))
                .replace("{category}", item.category.as_deref().unwrap_or(""));
        }
        let program = tokens.remove(0);
        let what = format!("on-complete {program} {tokens:?}");
        match std::process::Command::new(&program)
            .args(&tokens)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .output()
        {
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let stdout = stdout.trim_end();
                self.log_event(
                    "sys",
                    Level::Info,
                    Topic::Engine,
                    Some(item.id.as_str()),
                    &format!(
                        "{what} → {}{}",
                        out.status,
                        if stdout.is_empty() {
                            String::new()
                        } else {
                            format!(" out: {stdout}")
                        }
                    ),
                );
            }
            Err(e) => self.log_event(
                "err",
                Level::Critical,
                Topic::Engine,
                Some(item.id.as_str()),
                &format!("{what} spawn failed: {e}"),
            ),
        }
    }

    /// R8-8 the live URL-change mailbox for `id` (created on first request).
    /// The SAME Arc is returned for every call, so the worker holding the
    /// DownloadOptions.url_update clone stays reachable from
    /// request_url_change.
    pub fn url_update_channel(&self, id: &str) -> Arc<Mutex<Option<String>>> {
        self.url_updates
            .lock()
            .unwrap()
            .entry(id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(None)))
            .clone()
    }

    /// R8-8 request a URL change for an existing item. Named refusals:
    /// unknown id ("id not found") and a new_url without an http/https
    /// prefix. An ACTIVE item keeps its URL (its worker is already fetching
    /// the old bytes) — the new URL is parked in the live mailbox
    /// (DownloadOptions.url_update) for the RUNNING worker to consume; any
    /// other state is updated IN PLACE (item.url rewritten) with a log line.
    pub fn request_url_change(&self, id: &str, new_url: &str) -> Result<(), String> {
        if !new_url.starts_with("http://") && !new_url.starts_with("https://") {
            return Err(format!("url-change refused: not http/https: {new_url}"));
        }
        let was_active = {
            let mut items = self.items.lock().unwrap();
            let it = items
                .iter_mut()
                .find(|i| i.id == id)
                .ok_or("id not found")?;
            if it.state == State::Active {
                true
            } else {
                it.url = new_url.to_string();
                false
            }
        };
        if was_active {
            // The items lock is already released here — no lock nesting.
            *self.url_update_channel(id).lock().unwrap() = Some(new_url.to_string());
            self.log_event(
                "sys",
                Level::Info,
                Topic::Engine,
                Some(id),
                &format!("{id} url-change parked for the live worker → {new_url}"),
            );
        } else {
            self.log_event(
                "sys",
                Level::Info,
                Topic::Engine,
                Some(id),
                &format!("{id} url updated → {new_url}"),
            );
        }
        // R9-5: the url-change mutation — bump + stamp (both branches park a
        // real change against this item).
        let rev = self.bump_revision();
        self.item_revs.lock().unwrap().insert(id.to_string(), rev);
        Ok(())
    }

    /// Remove with the three scopes (menus never lie — each scope does what it
    /// says; files-only keeps the list entry in the honest Missing state).
    /// H-1: any item that LEAVES the list is parked in the trash ring first
    /// (undo-after-delete window), carrying whether its bytes were removed.
    pub fn remove(&self, id: &str, scope: RemoveScope) -> Result<(), String> {
        let mut items = self.items.lock().unwrap();
        let idx = items
            .iter()
            .position(|i| i.id == id)
            .ok_or("id not found")?;
        // R9-5: the remove mutation — bump once; the revision lands in the
        // removed-ids ring (ListOnly/Both) or on the surviving item (FilesOnly).
        let rev = self.bump_revision();
        let dest = items[idx].dest.clone();
        // Files physically deleted only in FilesOnly|Both AND when the dest
        // still existed — the trash record keeps that verdict verbatim.
        let mut files_removed = false;
        if matches!(scope, RemoveScope::FilesOnly | RemoveScope::Both) {
            if let Some(d) = &dest {
                let p = PathBuf::from(d);
                if p.exists() {
                    std::fs::remove_file(&p).map_err(|e| format!("delete failed: {e}"))?;
                    files_removed = true;
                }
            }
        }
        let left_list = match scope {
            RemoveScope::ListOnly => {
                let item = items.remove(idx);
                self.push_trash(item, false);
                true
            }
            RemoveScope::FilesOnly => {
                // The entry stays in the list (honest Missing) — nothing left
                // the list, so there is no undo record to make. The dest is
                // CLEARED (reviewer debt): it pointed at a file that no
                // longer exists, and a later list-only remove would otherwise
                // record a trash entry claiming files_removed=false with a
                // dead destination pointer.
                let it = &mut items[idx];
                it.state = State::Missing;
                it.dest = None;
                false
            }
            RemoveScope::Both => {
                let item = items.remove(idx);
                self.push_trash(item, files_removed);
                true
            }
        };
        if left_list {
            // R9-5: sync clients must learn this id vanished — (id, revision).
            self.removed_log_push(id, rev);
        }
        drop(items);
        if left_list {
            // The per-item parallel state dies with the item (no leaks, no
            // stale stamps — ids never repeat, but cleanliness is law).
            self.item_revs.lock().unwrap().remove(id);
            self.item_resumable.lock().unwrap().remove(id);
            self.item_headers.lock().unwrap().remove(id);
            self.item_cookies.lock().unwrap().remove(id);
            self.item_proxy.lock().unwrap().remove(id);
            self.item_allow_html.lock().unwrap().remove(id);
        } else {
            self.item_revs.lock().unwrap().insert(id.to_string(), rev);
        }
        self.log_event(
            "sys",
            Level::Info,
            Topic::Engine,
            Some(id),
            &format!("removed {id} scope={scope:?}"),
        );
        Ok(())
    }

    /// /adopt (BRIDGE-API §4): register a completed browser download as a real
    /// Done item pointing at the on-disk file — a genuine listing, not a log
    /// line (review-X fix: the old handler only wrote an event).
    pub fn adopt(&self, path: &str, source_url: Option<String>) -> Result<String, String> {
        let p = PathBuf::from(path);
        if !p.exists() {
            return Err(format!("adopt: path not found: {path}"));
        }
        let id = self.next_id();
        let name = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("adopted-file")
            .to_string();
        let bytes = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        // R9-5: adopt is an add-shaped mutation — bump + stamp.
        let rev = self.bump_revision();
        self.items.lock().unwrap().push(Item {
            id: id.clone(),
            url: source_url.unwrap_or_default(),
            name,
            category: None,
            tags: Vec::new(),
            queue: "main".into(),
            state: State::Done,
            bytes_done: bytes,
            bytes_total: bytes,
            bps: 0,
            conns: 0,
            error: None,
            dest: Some(path.to_string()),
            sha256: None,
            final_url: None,
            source_chain: Vec::new(),
        });
        self.item_revs.lock().unwrap().insert(id.clone(), rev);
        self.log_event(
            "sys",
            Level::Info,
            Topic::Engine,
            Some(&id),
            &format!("adopted browser download {id} ← {path}"),
        );
        Ok(id)
    }

    /// /queue shape (BRIDGE-API §4): honest fields only (unfiltered). Legacy
    /// surface — every existing caller keeps compiling and reading the same
    /// keys; the R9-6 additive fields ride on every item below.
    pub fn queue_json(&self) -> serde_json::Value {
        let none: Option<&SearchQuery> = None;
        self.queue_json_filtered(none)
    }

    /// R9-6 query-model queue read. The parameter accepts BOTH the pinned
    /// contract call style (`&SearchQuery`) and the legacy bridge style
    /// (`Some(&SearchQuery)`) — generalized to `impl Into<Option<&_>>` because
    /// bridge.rs (outside this pair's ownership) calls with `Some(&q)` and
    /// must keep compiling untouched; both forms hit the identical code path.
    ///
    /// Semantics: ids (Some, non-empty) take PRECEDENCE over all filters, in
    /// the GIVEN order (unknown ids match nothing; sort/pagination do not
    /// apply — the caller asked for exact items in an exact order); otherwise
    /// the O-8 filters apply, then the sort key (ties keep the stable
    /// insertion order; Size defaults to Desc, everything else to Asc), then
    /// offset/limit pagination. Deterministic across calls while no mutation
    /// happens; the R9-5 delta surface carries the changes across mutations.
    ///
    /// ADDITIVE wire fields on EVERY item emitted (existing keys unchanged):
    /// `bytes_done`, `bytes_total`, `dest` (null when unset), `url`; the
    /// conditional keys `error` (item error string — absent when none) and
    /// `resumable` (only when real probe knowledge exists). The per-item
    /// R9-1 headers/cookies NEVER appear here (no-echo law).
    pub fn queue_json_filtered<'a>(
        &self,
        q: impl Into<Option<&'a SearchQuery>>,
    ) -> serde_json::Value {
        let q = q.into();
        // search() takes the items lock itself — resolve ids BEFORE locking.
        let filter_ids = q.map(|query| self.search(query));
        let ids_direct = q
            .and_then(|query| query.ids.clone())
            .filter(|v| !v.is_empty());
        let (sort, dir, limit, offset) = q
            .map(|query| (query.sort, query.dir, query.limit, query.offset))
            .unwrap_or((None, None, None, None));
        let items = self.items.lock().unwrap();
        let arr: Vec<serde_json::Value> = if let Some(want) = ids_direct {
            // ids precedence: fetch in the GIVEN order; unknown ids match
            // nothing. No sort, no pagination — order is the caller's law.
            want.iter()
                .filter_map(|id| {
                    items
                        .iter()
                        .find(|i| i.id == *id)
                        .map(|i| self.queue_item_json(i))
                })
                .collect()
        } else {
            let mut selected: Vec<(usize, &Item)> = items
                .iter()
                .enumerate()
                .filter(|(_, i)| match &filter_ids {
                    Some(ids) => ids.iter().any(|id| id == &i.id),
                    None => true,
                })
                .collect();
            if let Some(key) = sort {
                // Default direction: Size reads naturally largest-first
                // (contract: "bytes_total desc default asc"); every other key
                // reads naturally ascending.
                let dir = dir.unwrap_or(if key == SortKey::Size {
                    Dir::Desc
                } else {
                    Dir::Asc
                });
                selected.sort_by(|a, b| {
                    // Stable sort: equal keys keep the insertion order.
                    let ord = compare_by_key(a.1, a.0, b.1, b.0, key);
                    if dir == Dir::Desc {
                        ord.reverse()
                    } else {
                        ord
                    }
                });
            }
            let off = offset.unwrap_or(0);
            selected
                .into_iter()
                .skip(off)
                .take(limit.unwrap_or(usize::MAX))
                .map(|(_, i)| self.queue_item_json(i))
                .collect()
        };
        serde_json::json!({ "ok": true, "items": arr })
    }

    /// The one per-item wire shape for queue reads and the R9-5 sync surface:
    /// the legacy keys exactly as today, the R9-6 additive fields appended,
    /// and the conditional `error`/`resumable` keys only when real.
    /// Headers/cookies NEVER appear (no-echo law).
    fn queue_item_json(&self, i: &Item) -> serde_json::Value {
        let percent = if i.bytes_total > 0 {
            (i.bytes_done as f64 / i.bytes_total as f64 * 100.0).min(100.0)
        } else {
            0.0
        };
        let mut o = serde_json::json!({
            "id": i.id,
            "name": i.name,
            "percent": percent,
            "kbps": i.bps * 8 / 1000, // kilobits/s (BRIDGE-API §4: 2560 kbps → 2.5 MB/s)
            "state": state_str(i.state),
            "category": i.category.clone(),
            "tags": i.tags.clone(),
            "seg": null,
            // R9-6 additive wire fields — always present (dest is null until
            // the item really has a destination; never invented).
            "bytes_done": i.bytes_done,
            "bytes_total": i.bytes_total,
            "dest": i.dest.clone(),
            "url": i.url.clone(),
        });
        // O-10 additive provenance keys — present ONLY when a mirror
        // failover really happened (chain > 1). No keys for the common
        // single-URL case: the wire shape stays identical unless there
        // is something real to report.
        if i.source_chain.len() > 1 {
            o["via"] =
                serde_json::Value::String(i.final_url.clone().unwrap_or_else(|| i.url.clone()));
            o["attempts"] = serde_json::json!(i.source_chain.len());
        }
        // R9-6 conditional keys — present only when there is something real.
        if let Some(e) = &i.error {
            o["error"] = serde_json::Value::String(e.clone());
        }
        if let Some(r) = self.item_resumable.lock().unwrap().get(&i.id) {
            o["resumable"] = serde_json::json!(r);
        }
        o
    }

    /// Relabel an item's category (D14-2 + H-6). The category name (when given)
    /// must exist in the settings tree — an unknown name is a named error, never
    /// a silent no-op. The engine NEVER moves the file here: when Auto-TMM says
    /// the destination should change, the outcome carries `ask_move=true` and
    /// the caller decides (POST /items/category with "move":true).
    pub fn set_category(
        &self,
        id: &str,
        category: Option<String>,
        settings: &Settings,
    ) -> Result<CategoryMoveOutcome, String> {
        let new_cfg = match &category {
            Some(name) => Some(
                crate::organize::find_category(&settings.categories, name)
                    .ok_or_else(|| format!("category-not-found: {name}"))?,
            ),
            None => None,
        };
        let mut items = self.items.lock().unwrap();
        let idx = items
            .iter()
            .position(|i| i.id == id)
            .ok_or("id not found")?;
        let it = &mut items[idx];
        let old_had_save_path = it
            .category
            .as_deref()
            .and_then(|c| crate::organize::find_category(&settings.categories, c))
            .map(|c| c.save_path.is_some())
            .unwrap_or(false);
        let new_has_save_path = new_cfg.map(|c| c.save_path.is_some()).unwrap_or(false);
        let new_auto_tmm = new_cfg.map(|c| c.auto_tmm).unwrap_or(false);
        // Resolved save dirs differ? (current dest parent vs Auto-TMM target)
        let dirs_differ = match (it.dest.as_deref(), new_cfg) {
            (Some(dest), Some(cfg)) => match Path::new(dest).parent() {
                Some(parent) => {
                    !same_dir(parent, &crate::organize::category_save_path(cfg, settings))
                }
                None => false,
            },
            _ => false,
        };
        let ask_move = (old_had_save_path || new_has_save_path) && new_auto_tmm && dirs_differ;
        let label = category.clone().unwrap_or_else(|| "(none)".into());
        it.category = category;
        drop(items);
        // R9-5: the category mutation — bump + stamp.
        let rev = self.bump_revision();
        self.item_revs.lock().unwrap().insert(id.to_string(), rev);
        self.log_event(
            "sys",
            Level::Info,
            Topic::Engine,
            Some(id),
            &format!(
                "{id} category → {label}{}",
                if ask_move {
                    " (file move suggested)"
                } else {
                    ""
                }
            ),
        );
        Ok(CategoryMoveOutcome { ok: true, ask_move })
    }

    /// Physically move an item's file to its category's save path (H-6
    /// Auto-TMM) — reachable only through an explicit confirm, never as a side
    /// effect of relabeling. Returns the new destination; `Ok(None)` honestly
    /// reports there was nothing to move (no dest, file gone, category without
    /// a save path, or the file already sits in the target dir). Refuses with a
    /// named error when the target escapes the configured save roots.
    pub fn move_item_file(&self, id: &str, settings: &Settings) -> Result<Option<String>, String> {
        let mut items = self.items.lock().unwrap();
        let idx = items
            .iter()
            .position(|i| i.id == id)
            .ok_or("id not found")?;
        let dest = match items[idx].dest.clone() {
            Some(d) => PathBuf::from(d),
            None => return Ok(None),
        };
        if !dest.exists() {
            return Ok(None);
        }
        let Some(cat_name) = items[idx].category.clone() else {
            return Ok(None);
        };
        let Some(cfg) = crate::organize::find_category(&settings.categories, &cat_name) else {
            return Ok(None);
        };
        if cfg.save_path.is_none() {
            return Ok(None);
        }
        let target_dir = crate::organize::category_save_path(cfg, settings);
        let roots: Vec<PathBuf> = settings.save_roots.iter().map(PathBuf::from).collect();
        crate::organize::ensure_path_under_root(&target_dir, &roots)?;
        if let Some(parent) = dest.parent() {
            if same_dir(parent, &target_dir) {
                return Ok(None); // already in place — nothing to move
            }
        }
        let file_name = dest
            .file_name()
            .ok_or_else(|| format!("dest has no file name: {}", dest.display()))?
            .to_owned();
        let target = target_dir.join(&file_name);
        if target.exists() {
            return Err(format!(
                "move refused — target already exists: {}",
                target.display()
            ));
        }
        std::fs::create_dir_all(&target_dir).map_err(|e| format!("create dir failed: {e}"))?;
        if std::fs::rename(&dest, &target).is_err() {
            // Cross-filesystem fallback (rename fails across devices). This
            // path cannot be exercised in this sandbox — tmpdirs share one
            // filesystem — so it is reviewed by code-read, not covered by a
            // wire test. If the copy lands but the source cannot be removed,
            // roll the copy back best-effort: a FAILED move must never leave
            // the file in two places while the engine reports "not moved".
            match std::fs::copy(&dest, &target) {
                Ok(_) => {
                    if let Err(e) = std::fs::remove_file(&dest) {
                        let _ = std::fs::remove_file(&target); // best-effort rollback
                        return Err(format!("move cleanup failed: {e}"));
                    }
                }
                Err(e) => return Err(format!("move copy failed: {e}")),
            }
        }
        let new_dest = target.to_string_lossy().into_owned();
        items[idx].dest = Some(new_dest.clone());
        drop(items);
        self.log_event(
            "sys",
            Level::Info,
            Topic::Engine,
            Some(id),
            &format!("{id} moved → {new_dest}"),
        );
        Ok(Some(new_dest))
    }

    /// Add tags (D14-1): normalized via organize::normalize_tag, blanks
    /// skipped, case-insensitive dedupe within the item. Returns how many tags
    /// were really added (not how many were requested).
    pub fn add_tags(&self, id: &str, tags: &[String]) -> Result<usize, String> {
        let mut items = self.items.lock().unwrap();
        let idx = items
            .iter()
            .position(|i| i.id == id)
            .ok_or("id not found")?;
        let it = &mut items[idx];
        let mut added: Vec<String> = Vec::new();
        for t in tags {
            let norm = crate::organize::normalize_tag(t);
            if norm.is_empty() {
                continue;
            }
            if it.tags.iter().any(|e| tag_eq(e, &norm)) {
                continue;
            }
            it.tags.push(norm.clone());
            added.push(norm);
        }
        let n = added.len();
        let joined = added.join(", ");
        drop(items);
        if n > 0 {
            // R9-5: the tags mutation — bump + stamp (a no-op call is not a
            // mutation: nothing changed, no bump, no event).
            let rev = self.bump_revision();
            self.item_revs.lock().unwrap().insert(id.to_string(), rev);
            self.log_event(
                "sys",
                Level::Info,
                Topic::Engine,
                Some(id),
                &format!("{id} tags +{n}: {joined}"),
            );
        }
        Ok(n)
    }

    /// Remove tags (case-insensitive match). Returns how many were really
    /// removed.
    pub fn remove_tags(&self, id: &str, tags: &[String]) -> Result<usize, String> {
        let mut items = self.items.lock().unwrap();
        let idx = items
            .iter()
            .position(|i| i.id == id)
            .ok_or("id not found")?;
        let it = &mut items[idx];
        let wanted: Vec<String> = tags
            .iter()
            .map(|t| crate::organize::normalize_tag(t))
            .filter(|t| !t.is_empty())
            .collect();
        let before = it.tags.len();
        it.tags.retain(|e| !wanted.iter().any(|w| tag_eq(e, w)));
        let removed = before - it.tags.len();
        drop(items);
        if removed > 0 {
            // R9-5: the tags mutation — bump + stamp (no-op calls skip).
            let rev = self.bump_revision();
            self.item_revs.lock().unwrap().insert(id.to_string(), rev);
            self.log_event(
                "sys",
                Level::Info,
                Topic::Engine,
                Some(id),
                &format!("{id} tags -{removed}"),
            );
        }
        Ok(removed)
    }

    /// Advanced queue search (O-8): ids of matching items in queue order.
    /// All given filters compose with AND; size filters judge bytes_total, and
    /// items with an unknown (0) total match only when min_size is None or 0.
    pub fn search(&self, q: &SearchQuery) -> Vec<String> {
        let items = self.items.lock().unwrap();
        items
            .iter()
            .filter(|i| {
                if let Some(term) = q.q.as_deref().filter(|t| !t.is_empty()) {
                    let hay = format!("{}\n{}", i.name, i.url).to_lowercase();
                    if !hay.contains(&term.to_lowercase()) {
                        return false;
                    }
                }
                if let Some(cat) = q.category.as_deref().filter(|c| !c.is_empty()) {
                    match &i.category {
                        Some(c) if tag_eq(c, cat) => {}
                        _ => return false,
                    }
                }
                if let Some(tag) = q.tag.as_deref().filter(|t| !t.is_empty()) {
                    if !i.tags.iter().any(|t| tag_eq(t, tag)) {
                        return false;
                    }
                }
                let min = q.min_size.unwrap_or(0);
                if i.bytes_total == 0 {
                    if min != 0 {
                        return false;
                    }
                } else if i.bytes_total < min {
                    return false;
                }
                if let Some(max) = q.max_size {
                    if i.bytes_total > max {
                        return false;
                    }
                }
                if let Some(st) = q.state.as_deref().filter(|s| !s.is_empty()) {
                    if !tag_eq(state_str(i.state), st) {
                        return false;
                    }
                }
                true
            })
            .map(|i| i.id.clone())
            .collect()
    }

    /// .a72list export (O-3): the current item list as a portable document.
    pub fn export_a72list(&self) -> Result<String, String> {
        let records: Vec<crate::listio::A72Record> = {
            let items = self.items.lock().unwrap();
            items
                .iter()
                .map(|i| crate::listio::A72Record {
                    id: i.id.clone(),
                    url: i.url.clone(),
                    name: i.name.clone(),
                    category: i.category.clone(),
                    tags: i.tags.clone(),
                    queue: i.queue.clone(),
                    state: state_str(i.state).to_string(),
                    bytes_total: i.bytes_total,
                    bytes_done: i.bytes_done,
                    dest: i.dest.clone(),
                    sha256: i.sha256.clone(),
                })
                .collect()
        };
        let n = records.len();
        let doc = crate::listio::export(&records)?;
        self.log_event(
            "sys",
            Level::Info,
            Topic::Engine,
            None,
            &format!("a72list exported ({n} items)"),
        );
        Ok(doc)
    }

    /// .a72list import (O-3). `replace=true` clears the list first; otherwise
    /// records merge by id (existing ids are updated and counted as skipped).
    /// Imported items land with their recorded state and NO live worker — they
    /// are honest records, not running downloads. Returns (imported, skipped).
    /// The whole batch is validated before anything mutates (no partial lists).
    pub fn import_a72list(
        self: &Arc<Self>,
        text: &str,
        replace: bool,
    ) -> Result<(usize, usize), String> {
        let records = crate::listio::import(text)?;
        // Validate every recorded state BEFORE mutating anything.
        let mut states = Vec::with_capacity(records.len());
        for r in &records {
            states.push(
                parse_state_str(&r.state)
                    .ok_or_else(|| format!("unknown state in record {}: {}", r.id, r.state))?,
            );
        }
        let mut items = self.items.lock().unwrap();
        if replace {
            items.clear();
        }
        let mut imported = 0usize;
        let mut skipped = 0usize;
        for (r, state) in records.into_iter().zip(states) {
            // R9-5: each touched record is a real mutation — bump + stamp.
            let rev = self.bump_revision();
            if let Some(it) = items.iter_mut().find(|i| i.id == r.id) {
                it.url = r.url;
                it.name = r.name;
                it.category = r.category;
                it.tags = r.tags;
                it.queue = r.queue;
                it.state = state;
                it.bytes_total = r.bytes_total;
                it.bytes_done = r.bytes_done;
                it.dest = r.dest;
                it.sha256 = r.sha256;
                skipped += 1;
            } else {
                items.push(Item {
                    id: r.id.clone(),
                    url: r.url,
                    name: r.name,
                    category: r.category,
                    tags: r.tags,
                    queue: r.queue,
                    state,
                    bytes_done: r.bytes_done,
                    bytes_total: r.bytes_total,
                    bps: 0,
                    conns: 0,
                    error: None,
                    dest: r.dest,
                    sha256: r.sha256,
                    final_url: None,
                    source_chain: Vec::new(),
                });
                imported += 1;
            }
            self.item_revs.lock().unwrap().insert(r.id, rev);
        }
        drop(items);
        self.log_event(
            "sys",
            Level::Info,
            Topic::Engine,
            None,
            &format!("a72list import: {imported} imported, {skipped} merged (replace={replace})"),
        );
        Ok((imported, skipped))
    }

    /// O-10 loss report — live partial-loss details for a PARTIALLY downloaded
    /// item (Paused or Failed): total/have/missing bytes and the number of
    /// missing spans, computed LIVE from the staging journal on disk (no
    /// caches — a stale snapshot would be a lie). Named refusals:
    /// - unknown id ("id not found") — the bridge maps it to 404;
    /// - item not in Paused/Failed ("no partial journal: item is <state>") —
    ///   a done/active item has no partial journal BY DEFINITION (a finished
    ///   download lost nothing; an active one is still filling its spans) —
    ///   the bridge maps it to 409;
    /// - httpdl's named error when no journal exists for the URL on disk.
    pub fn loss_report(&self, id: &str) -> Result<serde_json::Value, String> {
        let (state, url, name) = {
            let items = self.items.lock().unwrap();
            let it = items.iter().find(|i| i.id == id).ok_or("id not found")?;
            // The journal is keyed by the DISK name (LIVE-RUN L51 fix) — the
            // item's decided name. The URL stays for the error text only.
            (it.state, it.url.clone(), it.name.clone())
        };
        if !matches!(state, State::Paused | State::Failed) {
            return Err(format!("no partial journal: item is {}", state_str(state)));
        }
        let dl_dir = self.downloads_dir.lock().unwrap().clone();
        let lr = match httpdl::loss_report_for_staging_base(&name, &dl_dir) {
            Ok(lr) => lr,
            // Legacy/edge fallback: journals written before the name law (or
            // a CLI item without an explicit name) key on the URL-derived
            // name — the honest lookup keeps BOTH, never invents one.
            Err(_) => httpdl::loss_report_for_url(&url, &dl_dir)?,
        };
        let percent = if lr.total_bytes > 0 {
            (lr.have_bytes as f64 / lr.total_bytes as f64 * 100.0).min(100.0)
        } else {
            0.0
        };
        Ok(serde_json::json!({
            "id": id,
            "state": state_str(state),
            "total_bytes": lr.total_bytes,
            "have_bytes": lr.have_bytes,
            "missing_bytes": lr.missing_bytes,
            "missing_spans": lr.missing_spans,
            "percent": percent,
        }))
    }

    /// O-9 sweep-empty-dirs: bottom-up removal of directories that are EMPTY
    /// under `root`. The root itself is NEVER removed — only its (transitive)
    /// children. A directory is removed only when it has ZERO entries at
    /// removal time (std::fs::remove_dir fails naturally on non-empty; any
    /// failure — a race or permissions — is a skip, never an error, and the
    /// returned count stays honest). Symlinked directories are never
    /// traversed: the sweep cannot escape the root it was given.
    ///
    /// Trash interplay: NONE — the sweep is independent of the H-1 trash ring.
    /// Empty directories are not deletable items; there is nothing restorable,
    /// and no trash record is created. Documented so no reader looks for one.
    ///
    /// Refuses with a named error when the root does not exist (or is not a
    /// directory). The caller (ops/bridge) decides how much of the guard law
    /// to enforce — the engine returns the removed count HONESTLY, whatever
    /// root it was explicitly handed.
    pub fn sweep_empty_dirs(&self, root: &Path) -> Result<usize, String> {
        if !root.is_dir() {
            return Err(format!(
                "sweep: root not found (or not a directory): {}",
                root.display()
            ));
        }
        let removed = sweep_empty_children(root);
        // Judgment call (R9-4 mapping): the sweep is a filesystem maintenance
        // operation, not an item/dl lifecycle step — Topic::Fs.
        self.log_event(
            "sys",
            Level::Info,
            Topic::Fs,
            None,
            &format!(
                "sweep-empty-dirs: removed {removed} empty dirs under {} (root kept)",
                root.display()
            ),
        );
        Ok(removed)
    }

    // ---- R9 cycle-2: revision/sync · disk guard · inspect · cookie jar ----

    /// R9-5: bump and return the new mutation revision (monotonic from 1; the
    /// initial engine revision IS 1, so the first bump yields 2). Every
    /// mutation calls this exactly once; progress ticks never do.
    fn bump_revision(&self) -> u64 {
        self.revision.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// R9-5: push (id, revision) into the removed-ids ring, cap 500, oldest
    /// evicted — sync clients learn about deletions since their cursor.
    fn removed_log_push(&self, id: &str, rev: u64) {
        let mut log = self.removed_log.lock().unwrap();
        log.push_back((id.to_string(), rev));
        while log.len() > REMOVED_LOG_CAP {
            log.pop_front();
        }
    }

    /// R9-3: inject/replace the free-space provider (tests install stubs;
    /// `None` disables every engine-side disk check — httpdl's own gate is
    /// independent). Honest: None = no knowledge anywhere.
    pub fn set_disk_provider(&self, p: Option<DiskProvider>) {
        *self.disk_provider.lock().unwrap() = p;
    }

    /// Clone of the current provider seam — stamped into every
    /// DownloadOptions at spawn/resume so httpdl enforces the same reading.
    fn disk_seam(&self) -> Option<DiskProvider> {
        self.disk_provider.lock().unwrap().clone()
    }

    /// Real reading on the downloads root (the first save root). None stays
    /// None — never an invented number.
    fn disk_free_on_downloads_root(&self) -> Option<u64> {
        let provider = self.disk_seam()?;
        let dir = self.downloads_dir.lock().unwrap().clone();
        provider(&dir)
    }

    /// R9-3 activity tick — the watchdog. Runs on every progress event and is
    /// public so the bridge/tests can tick explicitly (NO busy loop: every
    /// call is exactly ONE provider reading on the downloads root).
    ///
    /// - free <= httpdl::FREE_SPACE_LOW_WATERMARK_BYTES → every ACTIVE item
    ///   parks in Paused with the honest short error "disk-full" (the exact
    ///   state the httpdl DiskFull abort produces) and its worker is signaled
    ///   to stop cooperatively. Each pause is a Warning/Fs event with the real
    ///   measured number only.
    /// - free > watermark + FREE_SPACE_RESUME_MARGIN_BYTES → every item paused
    ///   with error "disk-full" auto-resumes through the existing resume
    ///   mechanics (spawn_resume_worker — journal-driven, never restarts).
    pub fn disk_watchdog_tick(self: &std::sync::Arc<Self>) {
        let Some(free) = self.disk_free_on_downloads_root() else {
            return; // no knowledge → no action (never invented)
        };
        if free <= httpdl::FREE_SPACE_LOW_WATERMARK_BYTES {
            let targets: Vec<String> = {
                let items = self.items.lock().unwrap();
                items
                    .iter()
                    .filter(|i| i.state == State::Active)
                    .map(|i| i.id.clone())
                    .collect()
            };
            for id in targets {
                // R9-5: the pause mutation — bump + stamp.
                let rev = self.bump_revision();
                {
                    let mut items = self.items.lock().unwrap();
                    if let Some(it) = items.iter_mut().find(|i| i.id == id) {
                        it.state = State::Paused;
                        it.error = Some("disk-full".to_string());
                        it.bps = 0;
                        it.conns = 0;
                    }
                }
                self.item_revs.lock().unwrap().insert(id.clone(), rev);
                // Real cooperative stop: the worker exits with the named
                // "stopped by request" and its pause arm keeps the state —
                // the "disk-full" error text is never overwritten there.
                if let Some(flag) = self.flags.lock().unwrap().get(&id).cloned() {
                    flag.store(true, Ordering::SeqCst);
                }
                self.log_event(
                    "sys",
                    Level::Warning,
                    Topic::Fs,
                    Some(&id),
                    &format!(
                        "{id} parked paused: disk-full ({free} bytes free) — at or below the low watermark"
                    ),
                );
                self.jar_flush();
            }
            return;
        }
        if free > httpdl::FREE_SPACE_LOW_WATERMARK_BYTES + FREE_SPACE_RESUME_MARGIN_BYTES {
            let targets: Vec<(String, String)> = {
                let items = self.items.lock().unwrap();
                items
                    .iter()
                    .filter(|i| i.state == State::Paused && i.error.as_deref() == Some("disk-full"))
                    .map(|i| (i.id.clone(), i.url.clone()))
                    .collect()
            };
            if targets.is_empty() {
                return;
            }
            self.log_event(
                "sys",
                Level::Info,
                Topic::Fs,
                None,
                &format!(
                    "disk space recovered ({free} bytes free) — auto-resuming {} paused item(s)",
                    targets.len()
                ),
            );
            for (id, url) in targets {
                // R9-5: the resume mutation — bump + stamp; the resolved
                // disk-full reason leaves with the pause (error cleared).
                let rev = self.bump_revision();
                {
                    let mut items = self.items.lock().unwrap();
                    if let Some(it) = items.iter_mut().find(|i| i.id == id) {
                        it.error = None;
                    }
                }
                self.item_revs.lock().unwrap().insert(id.clone(), rev);
                let flag = Arc::new(AtomicBool::new(false));
                self.flags
                    .lock()
                    .unwrap()
                    .insert(id.clone(), Arc::clone(&flag));
                self.spawn_resume_worker(id, url, flag);
            }
        }
    }

    /// R9-5: the current mutation revision + a FULL snapshot (the queue shape
    /// with the R9-6 additive fields). A joining client takes (rid, snapshot)
    /// and then polls sync_delta(rid).
    pub fn sync_snapshot(&self) -> (u64, serde_json::Value) {
        let rid = self.revision.load(Ordering::SeqCst);
        let arr: Vec<serde_json::Value> = {
            let items = self.items.lock().unwrap();
            items.iter().map(|i| self.queue_item_json(i)).collect()
        };
        (rid, serde_json::json!({ "ok": true, "items": arr }))
    }

    /// R9-5: incremental sync delta since a client cursor.
    /// CONTRACT AMENDMENT (recorded): the original "changed fields" wire shape
    /// was refined to "changed ITEMS" — every item whose `rev` advanced past
    /// the cursor travels as FULL item JSON (same shape as the queue read).
    /// Simpler, honest, still cheap: no field-level diffing machinery, and
    /// clients patch whole rows. Progress-only changes are deliberately NOT
    /// mutations (no rev bump) — live bytes/speed ride the periodic full
    /// snapshot, never a silent delta lie.
    ///
    /// Shapes:
    /// - since_rid == 0, OR a future rid (a cursor from an older engine
    ///   session) → the honest FULL fallback:
    ///   {"rid":R,"full":true,"items":[...],"removed":[]}
    /// - otherwise:
    ///   {"rid":R,"full":false,
    ///   "items":[full item JSON for every item with rev > since_rid],
    ///   "removed":[ids whose removal-rev > since_rid],
    ///   "server_state":{"active_count":N,
    ///   "disk_free_bytes": <omitted when None — never invented>,
    ///   "speed_total_bps": <sum of the live per-item bps the workers
    ///   really report>}}
    pub fn sync_delta(&self, since_rid: u64) -> serde_json::Value {
        let rid = self.revision.load(Ordering::SeqCst);
        let full = since_rid == 0 || since_rid > rid;
        let arr: Vec<serde_json::Value> = {
            let items = self.items.lock().unwrap();
            if full {
                items.iter().map(|i| self.queue_item_json(i)).collect()
            } else {
                let revs = self.item_revs.lock().unwrap().clone();
                items
                    .iter()
                    .filter(|i| revs.get(&i.id).copied().unwrap_or(0) > since_rid)
                    .map(|i| self.queue_item_json(i))
                    .collect()
            }
        };
        let removed: Vec<String> = if full {
            Vec::new()
        } else {
            self.removed_log
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, r)| *r > since_rid)
                .map(|(id, _)| id.clone())
                .collect()
        };
        if full {
            return serde_json::json!({ "rid": rid, "full": true, "items": arr, "removed": removed });
        }
        let (active_count, speed_total) = {
            let items = self.items.lock().unwrap();
            (
                items.iter().filter(|i| i.state == State::Active).count(),
                items.iter().map(|i| i.bps).sum::<u64>(),
            )
        };
        let mut server_state = serde_json::json!({
            "active_count": active_count,
            // Real per-item bps as the live workers report it, summed —
            // derived, never cached, never invented.
            "speed_total_bps": speed_total,
        });
        if let Some(free) = self.disk_free_on_downloads_root() {
            server_state["disk_free_bytes"] = serde_json::json!(free);
        }
        serde_json::json!({
            "rid": rid,
            "full": false,
            "items": arr,
            "removed": removed,
            "server_state": server_state,
        })
    }

    /// R9-9: read-only inspect of a URL — the EXISTING httpdl probe path
    /// (Downloader::probe_candidates, the same mirror ladder the CLI pre-probe
    /// uses; no mirrors configured here → 0 mirrors tried). NEVER writes
    /// files, never creates staging/journals, never spawns workers. The
    /// free-space line comes from the engine's disk provider on the downloads
    /// root; suggested_name comes from httpdl::file_name_from_url with the
    /// same "download.bin" fallback the download path uses. Failure → the
    /// named probe-ladder error text (existing error texts, unchanged).
    ///
    /// NOTE (R9 cycle-3, honest gap — NOT silently pretended otherwise):
    /// inspect is NOT proxied. The DOWNLOAD path is fully proxied (the engine
    /// stamps the effective proxy at spawn/resume, and httpdl's download-time
    /// probe rides the same per-download proxy), but this inspect probe runs
    /// through httpdl::Downloader::probe_candidates, whose public signature
    /// predates the proxy feature and carries no proxy parameter — and httpdl
    /// is outside this change's ownership. Until that signature grows a
    /// proxy parameter, an origin reachable ONLY through the proxy will
    /// inspect as unreachable while its download (if forced through) would
    /// ride the proxy. Documented here by contract; never guessed around.
    pub fn inspect(&self, url: &str) -> Result<serde_json::Value, String> {
        let (_winner, info, attempts) =
            httpdl::Downloader::probe_candidates(url, &[], 3).map_err(|e| e.to_string())?;
        // R9-6 probe knowledge: items whose URL matches gain honest
        // "resumable" knowledge from this probe. A READ — it never bumps the
        // mutation revision (the delta surface stays mutation-pure).
        {
            let mut items = self.items.lock().unwrap();
            let mut known = self.item_resumable.lock().unwrap();
            for i in items.iter_mut() {
                if i.url == url {
                    known.insert(i.id.clone(), info.resumable);
                }
            }
        }
        let out = InspectInfo {
            final_url: info.final_url.clone(),
            status: info.status,
            size_bytes: info.size,
            accept_ranges: info.accept_ranges,
            resumable: info.resumable,
            content_type: info.content_type.clone(),
            etag_present: info.etag.is_some(),
            last_modified_present: info.last_modified.is_some(),
            suggested_name: httpdl::file_name_from_url(&info.final_url)
                .or_else(|| httpdl::file_name_from_url(url))
                .unwrap_or_else(|| "download.bin".to_string()),
            // Honest count of candidates tried beyond the primary (0 here —
            // no mirrors are configured on the engine inspect path).
            mirrors_tried: attempts.len().saturating_sub(1),
            free_space_bytes: self.disk_free_on_downloads_root(),
        };
        let mut v =
            serde_json::to_value(&out).map_err(|e| format!("inspect serialize failed: {e}"))?;
        // Contract wire shape: the response is the standard ok-wrapped object
        // (matches every other bridge surface; fields keep their names).
        if let Some(obj) = v.as_object_mut() {
            let mut wrapped = serde_json::Map::new();
            wrapped.insert("ok".into(), serde_json::json!(true));
            for (k, val) in obj.iter() {
                wrapped.insert(k.clone(), val.clone());
            }
            *obj = wrapped;
        }
        Ok(v)
    }

    /// R9-1: point the engine at the SecretStore dir for jar persistence.
    /// Call before the first cookie use — the jar loads lazily (once) at
    /// first use; corrupt/missing → empty jar (honest).
    pub fn set_secret_dir(&self, dir: PathBuf) {
        *self.secret_dir.lock().unwrap() = Some(dir);
        self.jar_loaded.store(false, Ordering::SeqCst);
    }

    /// R9-1: lazy-load the jar from the SecretStore (key "cookie_jar",
    /// encrypted at rest) — once per engine, at first cookie use.
    fn jar_load_once(&self) {
        if self.jar_loaded.swap(true, Ordering::SeqCst) {
            return;
        }
        let Some(dir) = self.secret_dir.lock().unwrap().clone() else {
            return;
        };
        let store = match crate::secret::SecretStore::open(&dir) {
            Ok(s) => s,
            Err(_) => return, // store unusable → empty jar (honest start)
        };
        match store.get("cookie_jar") {
            Ok(None) => {} // never persisted — empty is the honest start
            Ok(Some(raw)) => match serde_json::from_str::<httpdl::CookieJar>(&raw) {
                Ok(j) => *self.jar.lock().unwrap() = j,
                // Values never appear in the error text (no-echo law).
                Err(_) => self.log_event(
                    "err",
                    Level::Warning,
                    Topic::Fs,
                    None,
                    "cookie jar store unreadable — starting empty",
                ),
            },
            Err(_) => self.log_event(
                "err",
                Level::Warning,
                Topic::Fs,
                None,
                "cookie jar store unreadable — starting empty",
            ),
        }
    }

    /// R9-1: persist the jar when dirty — cadence: cookies_add/cookies_remove
    /// and every download completion/failure/abort transition (the workers
    /// absorb Set-Cookie values into the shared jar in memory).
    fn jar_flush(&self) {
        if !self.jar_dirty.load(Ordering::SeqCst) {
            return;
        }
        let Some(dir) = self.secret_dir.lock().unwrap().clone() else {
            return; // no store configured → memory-only jar (honest)
        };
        let payload = match serde_json::to_string(&*self.jar.lock().unwrap()) {
            Ok(s) => s,
            Err(e) => {
                self.log_event(
                    "err",
                    Level::Warning,
                    Topic::Fs,
                    None,
                    &format!("cookie jar serialize failed: {e}"),
                );
                return;
            }
        };
        match crate::secret::SecretStore::open(&dir).and_then(|st| st.set("cookie_jar", &payload)) {
            Ok(_) => self.jar_dirty.store(false, Ordering::SeqCst),
            // The SecretStore error text carries no values (no-echo law).
            Err(e) => self.log_event(
                "err",
                Level::Warning,
                Topic::Fs,
                None,
                &format!("cookie jar persist failed: {e}"),
            ),
        }
    }

    /// R9-1: list the jar — entries WITHOUT values: the fixed "***" replaces
    /// every value (full values never leave the engine except to the
    /// downloader). Expired entries are REALLY pruned first (never hidden).
    pub fn cookies_list(&self) -> serde_json::Value {
        self.jar_load_once();
        let cookies: Vec<serde_json::Value> = {
            let mut jar = self.jar.lock().unwrap();
            let before = jar.entries().len();
            jar.prune(now_unix());
            if jar.entries().len() != before {
                self.jar_dirty.store(true, Ordering::SeqCst);
            }
            jar.entries()
                .iter()
                .map(|e| {
                    let mut v = serde_json::to_value(e).unwrap_or(serde_json::Value::Null);
                    v["value"] = serde_json::Value::String("***".to_string());
                    v
                })
                .collect()
        };
        serde_json::json!({ "ok": true, "cookies": cookies })
    }

    /// R9-1: add entries to the persistent jar → {"ok":true,"count":N}.
    /// Count-only event — values never reach the ring (no-echo law).
    pub fn cookies_add(&self, entries: Vec<httpdl::CookieEntry>) -> serde_json::Value {
        self.jar_load_once();
        let n = entries.len();
        {
            let mut jar = self.jar.lock().unwrap();
            for e in entries {
                jar.push_entry(e);
            }
        }
        self.jar_dirty.store(true, Ordering::SeqCst);
        self.jar_flush();
        self.log_event(
            "sys",
            Level::Info,
            Topic::Engine,
            None,
            &format!("cookie jar: +{n} entries"),
        );
        serde_json::json!({ "ok": true, "count": n })
    }

    /// R9-1: remove every (name, domain) entry → {"ok":true,"removed":N}.
    pub fn cookies_remove(&self, name: &str, domain: &str) -> serde_json::Value {
        self.jar_load_once();
        let removed = {
            let mut jar = self.jar.lock().unwrap();
            usize::from(jar.remove(name, domain))
        };
        self.jar_dirty.store(true, Ordering::SeqCst);
        self.jar_flush();
        // Names/domains are not secrets; values are never logged.
        self.log_event(
            "sys",
            Level::Info,
            Topic::Engine,
            None,
            &format!("cookie jar: removed {removed} for {name:?} on {domain}"),
        );
        serde_json::json!({ "ok": true, "removed": removed })
    }
}

/// R9-9 inspect result — the probe's honest view of a URL before any bytes
/// move. Serialized verbatim as the inspect() payload (serde field names).
#[derive(Debug, Clone, Serialize)]
pub struct InspectInfo {
    pub final_url: String,
    pub status: u16,
    pub size_bytes: Option<u64>,
    pub accept_ranges: bool,
    pub resumable: bool,
    pub content_type: Option<String>,
    pub etag_present: bool,
    pub last_modified_present: bool,
    pub suggested_name: String,
    pub mirrors_tried: usize,
    pub free_space_bytes: Option<u64>,
}

/// R9-6 sort comparator — one key at a time; ties return Equal so the stable
/// sort keeps the insertion order. Name = case-insensitive BYTE compare
/// (to_ascii_lowercase then bytewise); State = by wire state name; Size =
/// bytes_total (direction handled by the caller); Progress = the real
/// fraction (0 when the total is unknown); Speed = current bps; Position =
/// the queue position (insertion index).
fn compare_by_key(
    a: &Item,
    a_pos: usize,
    b: &Item,
    b_pos: usize,
    key: SortKey,
) -> std::cmp::Ordering {
    use std::cmp::Ordering as Cmp;
    match key {
        SortKey::Name => a
            .name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase()),
        SortKey::State => state_str(a.state).cmp(state_str(b.state)),
        SortKey::Size => a.bytes_total.cmp(&b.bytes_total),
        SortKey::Progress => {
            let fa = if a.bytes_total > 0 {
                a.bytes_done as f64 / a.bytes_total as f64
            } else {
                0.0
            };
            let fb = if b.bytes_total > 0 {
                b.bytes_done as f64 / b.bytes_total as f64
            } else {
                0.0
            };
            fa.partial_cmp(&fb).unwrap_or(Cmp::Equal)
        }
        SortKey::Speed => a.bps.cmp(&b.bps),
        SortKey::Position => a_pos.cmp(&b_pos),
    }
}

fn state_str(s: State) -> &'static str {
    match s {
        State::Active => "active",
        State::Paused => "paused",
        State::Done => "done",
        State::Failed => "failed",
        State::Queued => "queued",
        State::Missing => "missing",
    }
}

/// O-9 worker: recursively remove the empty CHILD directories of `dir`,
/// grandchildren first (bottom-up) so a fully-empty tree a/b/c collapses in
/// one sweep (3 removals). Returns the honest removed count. Only called on
/// an existing directory; the root handed to sweep_empty_dirs is never
/// removed here — this function only ever removes CHILDREN.
fn sweep_empty_children(dir: &Path) -> usize {
    let children: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd
            .flatten()
            // DirEntry::file_type does NOT follow symlinks: a symlinked dir
            // is never traversed (the sweep stays inside the given root).
            .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .map(|e| e.path())
            .collect(),
        Err(_) => return 0, // unreadable dir → nothing claimed, count honest
    };
    let mut removed = 0usize;
    for child in children {
        removed += sweep_empty_children(&child);
        // Bottom-up: by now every empty grandchild is gone — remove this dir
        // only when it has zero entries left. Any failure (a race added a
        // file, permissions) is a SKIP: remove_dir on a non-empty dir fails
        // naturally and we must not turn a skip into a false error.
        let is_empty = std::fs::read_dir(&child)
            .map(|mut rd| rd.next().is_none())
            .unwrap_or(false);
        if is_empty && std::fs::remove_dir(&child).is_ok() {
            removed += 1;
        }
    }
    removed
}

fn parse_state_str(s: &str) -> Option<State> {
    match s {
        "active" => Some(State::Active),
        "paused" => Some(State::Paused),
        "queued" => Some(State::Queued),
        "done" => Some(State::Done),
        "failed" => Some(State::Failed),
        "missing" => Some(State::Missing),
        _ => None,
    }
}

/// Case-insensitive equality for user-facing labels (tags, categories, states).
fn tag_eq(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Directory equality that survives textual differences: canonical compare
/// when both sides exist (and resolve), textual fallback otherwise.
fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

fn httpdl_probe_name(url: &str) -> String {
    url.split(['?', '#'])
        .next()
        .unwrap_or(url)
        .rsplit('/')
        .next()
        .unwrap_or("download")
        .to_string()
}

/// R8-7 argv splitter — NO shell, ever: whitespace-separated tokens with
/// double-quoted segments gathered into ONE token (`say "a b" c` →
/// ["say", "a b", "c"]). Quotes toggle mid-token too (`a"b c"d` → `ab cd`);
/// an empty quoted token survives as an empty argv entry (`"" x` → ["", "x"]).
fn split_command_tokens(cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut started = false; // keeps empty quoted tokens alive across spaces
    for c in cmd.chars() {
        match c {
            '"' => {
                in_quotes = !in_quotes;
                started = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if started {
                    out.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            c => {
                cur.push(c);
                started = true;
            }
        }
    }
    if started {
        out.push(cur);
    }
    out
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod r8_unit {
    use super::*;

    #[test]
    fn split_command_tokens_gathers_quoted_segments_without_a_shell() {
        assert_eq!(
            split_command_tokens(r#"say "a b" c"#),
            vec!["say".to_string(), "a b".to_string(), "c".to_string()]
        );
        assert_eq!(
            split_command_tokens("  spaced   out  "),
            vec!["spaced".to_string(), "out".to_string()]
        );
        assert_eq!(
            split_command_tokens(r#"a"b c"d"#),
            vec!["ab cd".to_string()]
        );
        assert_eq!(
            split_command_tokens(r#""" arg"#),
            vec![String::new(), "arg".to_string()]
        );
        assert!(split_command_tokens("   ").is_empty());
    }

    #[test]
    fn numbered_name_bumps_past_taken_names() {
        let taken = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(numbered_name("a.zip", &taken(&["a.zip"])), "a (2).zip");
        assert_eq!(
            numbered_name("a.zip", &taken(&["a.zip", "a (2).zip"])),
            "a (3).zip"
        );
        assert_eq!(numbered_name("free.zip", &taken(&["a.zip"])), "free.zip");
        assert_eq!(numbered_name("noext", &taken(&["noext"])), "noext (2)");
        // A leading dot is not an extension — the whole name is the stem.
        assert_eq!(
            numbered_name(".profile", &taken(&[".profile"])),
            ".profile (2)"
        );
    }

    #[test]
    fn duplicate_policy_parse_roundtrips_the_settings_strings() {
        for (s, p) in [
            ("ask", DuplicatePolicy::Ask),
            ("numbered", DuplicatePolicy::Numbered),
            ("resume", DuplicatePolicy::Resume),
            ("allow", DuplicatePolicy::Allow),
        ] {
            assert_eq!(DuplicatePolicy::parse(s), Some(p));
            assert_eq!(p.as_str(), s);
        }
        assert_eq!(DuplicatePolicy::parse("yolo"), None);
        assert_eq!(DuplicatePolicy::parse(""), None);
        assert_eq!(
            DuplicatePolicy::parse("Allow"),
            None,
            "case-sensitive by law"
        );
    }
}
