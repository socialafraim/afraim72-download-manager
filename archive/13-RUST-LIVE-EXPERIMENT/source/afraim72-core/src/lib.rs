//! afraim72-core — AFRAIM72 Downloader engine (Rust from scratch, decision D5).
//! Live-experiment baseline built inside the v2.10-R5 round from the adopted kit
//! contracts: 01-MASTER §2 (HTTP core), §3 (CLI video), BRIDGE-API (7272 HMAC),
//! STAGE 10 item 1/2/3, 8-MASTER §9.6 honesty limits.
//! Truth law: unwired capability = explicit error naming the gap (never a fake value).

pub mod batch;
pub mod bencode;
pub mod bridge;
pub mod ef2;
pub mod engine;
pub mod hls;
pub mod httpdl;
pub mod listio;
pub mod loc;
pub mod md5;
pub mod nativehost;
pub mod organize;
pub mod rss;
pub mod rssrules;
pub mod sched;
pub mod secret;
pub mod settings;
pub mod video;
pub mod watched;

/// Bridge protocol version returned by /ping and /pair (BRIDGE-API §1).
pub const BRIDGE_PROTO: u32 = 1;
/// Default bridge port (BRIDGE-API §1). Fallback scan is 7273..=7290.
pub const BRIDGE_PORT_DEFAULT: u16 = 7272;
pub const BRIDGE_PORT_RANGE: std::ops::RangeInclusive<u16> = 7273..=7290;
/// App identity reported on the wire.
pub const APP_NAME: &str = "AFRAIM72";
pub const APP_VERSION: &str = "0.1.0-live";

/// Max parallel connections per download (STAGE 10 item 1 — binding 64, never 32).
pub const MAX_CONNECTIONS: usize = 64;
/// Retry ladder seconds (01-MASTER §2 — literal: 1→2→4→8→16→30).
pub const RETRY_LADDER_SECS: [u64; 6] = [1, 2, 4, 8, 16, 30];
/// Batch coalescing flush interval cap in ms (STAGE 10 item 1 — 25ms).
pub const BATCH_FLUSH_MS: u64 = 25;
/// HMAC time window seconds (BRIDGE-API §2 — ±120).
pub const HMAC_TIME_WINDOW_SECS: i64 = 120;
/// V2 stricter skew named `clock-skew` (BRIDGE-API v2 notes — ±60).
pub const HMAC_SKEW_V2_SECS: i64 = 60;
/// Nonce replay-cache window seconds (BRIDGE-API §2 — 5 minutes).
pub const NONCE_REPLAY_SECS: u64 = 300;
/// Auto-pair window seconds (BRIDGE-API §3 — 10 minutes).
pub const AUTO_PAIR_WINDOW_SECS: u64 = 600;
