//! R5-TR-D (owner item 28) — the structured session log with seq/level/topic/download_id.
//!
//! Decision (declared): this module is INDEPENDENT of `app_log.rs`. app_log remains the
//! engine's general disk journal (no topics there); this module is the bridge-layer
//! session ring — seq-numbered, topic-filtered, queryable over HTTP. Honest limits,
//! stated in this comment: the ring holds **2000** entries, it is **session-scoped
//! (no disk persistence)**, and `ItemProgress` is deliberately NOT journaled through
//! here (it would flood the 2000 ring in seconds — progress rides the /sync delta
//! channel instead).
//!
//! Global + instance: the owner directive asks for a global ring with module-level
//! `log()`/`query()`; the bridge holds an instance `Arc<StructuredLog>` per server
//! (the app_log.rs:28-33 pattern, but instance-level so parallel tests stay clean).
//! The global functions delegate to one process-wide instance.
//!
//! Named errors: `bad-level` (unknown level text), `bad-limit` (0 or > 1000).

use chrono::{DateTime, Utc};
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// Owner-declared ring capacity (item 28).
pub const RING_CAP: usize = 2000;
/// Default page size for a query without an explicit limit.
pub const DEFAULT_LIMIT: usize = 200;
/// Hard cap on a single query page (a client cannot pull more than this at once).
pub const MAX_QUERY_LIMIT: usize = 1000;

/// Log severity, ordered Debug < Info < Warn < Error (`level_min` filtering).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Debug => "debug",
            LogLevel::Info => "info",
            LogLevel::Warn => "warn",
            LogLevel::Error => "error",
        }
    }
}

/// Named error per the owner directive: an unknown level text is refused, never guessed.
pub fn parse_level(s: &str) -> Result<LogLevel, String> {
    match s.trim().to_ascii_lowercase().as_str() {
        "debug" => Ok(LogLevel::Debug),
        "info" => Ok(LogLevel::Info),
        "warn" | "warning" => Ok(LogLevel::Warn),
        "error" => Ok(LogLevel::Error),
        _ => Err(format!(
            "bad-level: unknown level {s:?} (want debug|info|warn|error)"
        )),
    }
}

/// One structured journal line.
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub seq: u64,
    /// RFC3339 UTC timestamp.
    pub ts: String,
    pub level: LogLevel,
    pub topic: String,
    /// The download the line is about, when one exists (engine topics carry it).
    pub download_id: Option<String>,
    pub msg: String,
}

/// The seq/level/topic ring. All state is behind one mutex; `next_seq` is atomic so a
/// record never reuses a number even under contention.
pub struct StructuredLog {
    ring: Mutex<VecDeque<Entry>>,
    next_seq: AtomicU64,
}

impl Default for StructuredLog {
    fn default() -> Self {
        Self {
            ring: Mutex::new(VecDeque::new()),
            next_seq: AtomicU64::new(1),
        }
    }
}

impl StructuredLog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append one line; returns its seq. The ring never exceeds RING_CAP (FIFO eviction).
    pub fn record(
        &self,
        level: LogLevel,
        topic: &str,
        download_id: Option<&str>,
        msg: &str,
    ) -> u64 {
        let seq = self.next_seq.fetch_add(1, Ordering::SeqCst);
        let entry = Entry {
            seq,
            ts: DateTime::<Utc>::from_timestamp(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as i64,
                0,
            )
            .unwrap_or_default()
            .to_rfc3339(),
            level,
            topic: topic.to_string(),
            download_id: download_id.map(str::to_string),
            msg: msg.to_string(),
        };
        let mut ring = self.ring.lock().unwrap();
        ring.push_back(entry);
        let len = ring.len();
        if len > RING_CAP {
            ring.drain(0..len - RING_CAP);
        }
        seq
    }

    /// The owner-directive query: everything strictly after `since_seq` (optionally
    /// topic-filtered), oldest first, at most `limit` entries. No validation errors
    /// here — this shape returns a plain Vec (out-of-range limits clamp to
    /// [1, MAX_QUERY_LIMIT]).
    pub fn query(&self, since_seq: u64, topic: Option<&str>, limit: usize) -> Vec<Entry> {
        let limit = limit.clamp(1, MAX_QUERY_LIMIT);
        let ring = self.ring.lock().unwrap();
        ring.iter()
            .filter(|e| e.seq > since_seq)
            .filter(|e| topic.map(|t| e.topic == t).unwrap_or(true))
            .take(limit)
            .cloned()
            .collect()
    }

    /// The validating query used by GET /log and the log RPC: named errors on a bad
    /// level/limit, level-min filtering, seq order preserved.
    pub fn query_filtered(
        &self,
        since_seq: u64,
        topic: Option<&str>,
        level_min: LogLevel,
        limit: usize,
    ) -> Result<Vec<Entry>, String> {
        if limit == 0 || limit > MAX_QUERY_LIMIT {
            return Err(format!(
                "bad-limit: limit must be 1..={MAX_QUERY_LIMIT}, got {limit}"
            ));
        }
        let ring = self.ring.lock().unwrap();
        Ok(ring
            .iter()
            .filter(|e| e.seq > since_seq)
            .filter(|e| topic.map(|t| e.topic == t).unwrap_or(true))
            .filter(|e| e.level >= level_min)
            .take(limit)
            .cloned()
            .collect())
    }

    /// Number of lines currently held (≤ RING_CAP).
    pub fn len(&self) -> usize {
        self.ring.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

// ───────────────────────── global instance (owner directive) ─────────────────────────

static GLOBAL: OnceLock<Arc<StructuredLog>> = OnceLock::new();

/// The process-wide structured log (created on first touch).
pub fn global() -> &'static Arc<StructuredLog> {
    GLOBAL.get_or_init(|| Arc::new(StructuredLog::new()))
}

/// Owner-directive journal line on the global ring.
pub fn log(level: LogLevel, topic: &str, msg: &str) -> u64 {
    global().record(level, topic, None, msg)
}

/// Same, carrying the download the line is about.
pub fn log_with_id(level: LogLevel, topic: &str, download_id: &str, msg: &str) -> u64 {
    global().record(level, topic, Some(download_id), msg)
}

/// Owner-directive query on the global ring.
pub fn query(since_seq: u64, topic: Option<&str>, limit: usize) -> Vec<Entry> {
    global().query(since_seq, topic, limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seq_is_monotonic_and_ring_caps_at_2000() {
        let sl = StructuredLog::new();
        let mut last = 0u64;
        for i in 0..2100 {
            let seq = sl.record(LogLevel::Info, "engine", None, &format!("line {i}"));
            assert!(
                seq > last,
                "seq must be strictly monotonic: {seq} after {last}"
            );
            last = seq;
        }
        assert_eq!(last, 2100, "2100 records → seq 2100");
        assert_eq!(sl.len(), RING_CAP, "the ring never exceeds 2000 entries");
        // the oldest 100 were evicted FIFO: the first survivor is seq 101. The query
        // pages at MAX_QUERY_LIMIT per call, so walk the whole ring via pagination.
        let mut seqs = Vec::new();
        let mut since = 0u64;
        loop {
            let page = sl.query(since, None, MAX_QUERY_LIMIT);
            if page.is_empty() {
                break;
            }
            since = page.last().unwrap().seq;
            seqs.extend(page.iter().map(|e| e.seq));
        }
        assert_eq!(
            seqs.len(),
            RING_CAP,
            "all 2000 survivors are reachable via pages"
        );
        assert_eq!(seqs[0], 101, "FIFO eviction drops the oldest 100");
        assert_eq!(*seqs.last().unwrap(), 2100, "newest survives");
        assert!(
            seqs.windows(2).all(|w| w[0] < w[1]),
            "seq order preserved across pages"
        );
    }

    #[test]
    fn query_filters_by_topic_and_min_level_in_seq_order() {
        let sl = StructuredLog::new();
        sl.record(LogLevel::Info, "rpc", None, "list ok");
        sl.record(LogLevel::Warn, "auth", None, "bad token from 127.0.0.1");
        sl.record(
            LogLevel::Error,
            "engine",
            Some("id-1"),
            "download failed: boom",
        );
        sl.record(LogLevel::Info, "auth", None, "token ok");
        sl.record(LogLevel::Debug, "engine", Some("id-2"), "tick");
        // topic filter is exact
        let auth = sl.query(0, Some("auth"), DEFAULT_LIMIT);
        assert_eq!(auth.len(), 2, "only auth lines: {auth:?}");
        assert!(auth.iter().all(|e| e.topic == "auth"));
        // min-level filter is severity-ordered (warn and above)
        let warned = sl
            .query_filtered(0, None, LogLevel::Warn, DEFAULT_LIMIT)
            .unwrap();
        assert_eq!(
            warned.len(),
            2,
            "warn + error survive a min-warn filter: {warned:?}"
        );
        assert_eq!(warned[0].level, LogLevel::Warn);
        assert_eq!(warned[1].level, LogLevel::Error);
        // since_seq cuts strictly after
        let since = sl.query(2, Some("auth"), DEFAULT_LIMIT);
        assert_eq!(since.len(), 1, "only the seq>2 auth line: {since:?}");
        assert_eq!(since[0].msg, "token ok");
        // download_id rides through on engine lines
        let err = sl.query(0, Some("engine"), DEFAULT_LIMIT);
        assert_eq!(err[0].download_id.as_deref(), Some("id-1"));
    }

    #[test]
    fn bad_level_bad_limit_are_named_errors() {
        let sl = StructuredLog::new();
        // unknown level text is refused BY NAME, never guessed
        let e = parse_level("verbose").unwrap_err();
        assert!(e.contains("bad-level"), "named error: {e}");
        assert!(parse_level("warn").is_ok() && parse_level("INFO").is_ok());
        // limit 0 and limit > 1000 are refused BY NAME
        let e = sl.query_filtered(0, None, LogLevel::Info, 0).unwrap_err();
        assert!(e.contains("bad-limit"), "named error: {e}");
        let e = sl
            .query_filtered(0, None, LogLevel::Info, 1001)
            .unwrap_err();
        assert!(e.contains("bad-limit"), "named error: {e}");
        // the legal boundary works
        sl.record(LogLevel::Info, "rpc", None, "ok");
        assert_eq!(
            sl.query_filtered(0, None, LogLevel::Info, MAX_QUERY_LIMIT)
                .unwrap()
                .len(),
            1
        );
    }
}
