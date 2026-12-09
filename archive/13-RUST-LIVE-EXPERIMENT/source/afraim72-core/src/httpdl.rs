//! httpdl — the HTTP download engine (01-MASTER §2 contract, literal numbers):
//! up to 64 connections/file (server-gated by Accept-Ranges), HEAD pre-flight
//! with GET-minimal-range fallback (R-7), resume via Range+If-Range (ETag /
//! Last-Modified) from staging as the source of truth, retry ladder
//! 1→2→4→8→16→30s (default 3 attempts), SHA-256 + size check after assembly,
//! never-overwrite (Save-with-number), speed = real bytes in the trailing 2s
//! window (0 B/s honest stall — never "---"), batch coalescing ≤25 ms.
//! Concurrency model: the written watermark (pos) advances ONLY after bytes are
//! on disk (STAGE 10 item 1) and stays CONTIGUOUS — it never advances past a
//! hole (a journal saved with a hole behind the watermark made resume skip the
//! hole and assemble corrupt bytes: caught red/green in v2.10-R6). A broken
//! chunk requeues itself through a per-segment redo list — the claim pointer
//! NEVER rewinds, so completed ranges are never re-fetched and the progress
//! counter (the unique on-disk watermark) can never pass total (the live 100MB
//! run of L21 (v2.10-R6) displayed 102.0% under the old claim-rollback rule). Only after
//! the file-level retry budget is exhausted does the whole download fail
//! (named, journal persisted for resume).
//! Unknown-length bodies use a dedicated single stream (never re-requested).
//! Sandbox honesty: sparse/NTFS + MotW Zone.Identifier are Windows-only paths
//! not exercised in this Linux build (13-RUST-LIVE-EXPERIMENT/PORTING-MAP.md).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::{BATCH_FLUSH_MS, MAX_CONNECTIONS, RETRY_LADDER_SECS};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProbeInfo {
    pub url: String,
    pub final_url: String,
    pub status: u16,
    pub size: Option<u64>,
    pub accept_ranges: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub content_type: Option<String>,
    pub resumable: bool,
    /// R8-1 checksum headers kept verbatim (base64 as received) for the
    /// post-assembly soft cross-check. Filled ONLY by [`probe_from_response`]
    /// (the authenticated 401-retry probe deliberately clears them).
    #[serde(default)]
    pub content_md5_b64: Option<String>,
    #[serde(default)]
    pub content_goog_md5_b64: Option<String>,
    #[serde(default)]
    pub content_digest_md5_b64: Option<String>,
}

#[derive(Debug)]
pub enum DlError {
    /// Server file changed vs staging snapshot (ETag/Last-Modified mismatch) —
    /// contract 01-MASTER §2 + shot 17: caller offers Restart / Keep partial.
    ChangedOnServer {
        snapshot: String,
        current: String,
    },
    NotEnoughDiskSpace {
        needed: u64,
        free: u64,
    },
    HashMismatch {
        expected: String,
        actual: String,
    },
    Fatal(String),
    RetriesExhausted(String),
    /// A Digest challenge was answered once with a computed Authorization
    /// response and the server STILL answered 401 — the credentials are wrong
    /// (or a nonce rotation the single retry cannot follow). Named failure.
    DigestAuthFailed {
        url: String,
    },
    /// A 401 Digest challenge arrived but no username/password are configured —
    /// refused honestly (never a fake anonymous success). HTTP Basic auth is
    /// deliberately NOT implemented this round (out of scope — cycle-3 note).
    CredentialsRequired {
        url: String,
        realm: String,
    },
    /// R9-2 content-type guard refusal: the server served a WEB PAGE where a
    /// file was expected (decisive HTML content-type, or confident markup
    /// sniffed from the first body chunk). Zero bytes are kept on disk. The
    /// offending Content-Type is carried when the server sent one.
    WebPageInsteadOfFile {
        content_type: Option<String>,
    },
    /// R9-1 named refusal: a caller-supplied custom header is structurally
    /// invalid — CR/LF in the name or value (header injection), an empty
    /// name, or it collides with an engine-managed structural header
    /// (Content-Length / Range / Host stay engine-controlled). Raised
    /// BEFORE anything starts: no probe, no staging, no bytes.
    BadHeader {
        name: String,
    },
    /// R9-3 named abort: the free-space provider measured free disk at or
    /// below the low watermark mid-download. The abort happens BEFORE the
    /// pending bytes are written; staging + journal are kept for resume
    /// (the journal keeps the exact on-disk watermark).
    DiskFull {
        free_bytes: u64,
    },
    /// R9-7 named refusal: the caller-supplied proxy URL is structurally
    /// invalid — a scheme other than http:// / https:// (socks is NOT
    /// supported: the socks-proxy feature is not enabled), an empty URL, or
    /// a missing host. Raised BEFORE anything starts: no probe, no staging,
    /// no bytes. The reason NEVER echoes the URL (no-echo law — userinfo
    /// must never leak into errors, trails, or logs).
    BadProxy {
        reason: String,
    },
}

impl std::fmt::Display for DlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DlError::ChangedOnServer { snapshot, current } => write!(
                f,
                "The file changed on server (snapshot {snapshot} != current {current})"
            ),
            DlError::NotEnoughDiskSpace { needed, free } => {
                write!(
                    f,
                    "Not enough disk space — need {needed} bytes, free {free}"
                )
            }
            DlError::HashMismatch { expected, actual } => {
                write!(f, "SHA-256 mismatch — expected {expected}, got {actual}")
            }
            DlError::Fatal(m) => write!(f, "fatal: {m}"),
            DlError::RetriesExhausted(m) => write!(f, "retries exhausted: {m}"),
            DlError::DigestAuthFailed { url } => write!(
                f,
                "digest-auth-failed: {url} rejected the HTTP Digest Authorization response after the single retry"
            ),
            DlError::CredentialsRequired { url, realm } => write!(
                f,
                "credentials-required: {url} demands HTTP Digest auth (realm {realm:?}) but no username/password are configured"
            ),
            DlError::WebPageInsteadOfFile { content_type } => write!(
                f,
                "web-page-instead-of-file: the server sent {} where a file was expected — open the page in the browser and re-capture the real download link",
                match content_type {
                    Some(ct) if !ct.trim().is_empty() => format!("a web page (content-type {ct:?})"),
                    _ => "a web page (HTML detected in the body)".to_string(),
                }
            ),
            DlError::BadHeader { name } => write!(
                f,
                "bad-header: header {name:?} is refused — CR/LF injection, an empty name, or an engine-managed structural header (Content-Length / Range / Host stay engine-controlled)"
            ),
            DlError::DiskFull { free_bytes } => write!(
                f,
                "disk-full: {free_bytes} bytes free — at or below the low watermark ({}); download aborted before further writes, staging + journal kept for resume",
                FREE_SPACE_LOW_WATERMARK_BYTES
            ),
            DlError::BadProxy { reason } => {
                write!(f, "bad-proxy: {reason}")
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Segment {
    start: u64,
    end: u64, // inclusive
    pos: u64, // written watermark — persisted (source of truth); CONTIGUOUS
    #[serde(default, skip_serializing)]
    claim: u64, // transient claim pointer (== pos at load) — never rewinds
    #[serde(default, skip_serializing)]
    requeues: u32,
    #[serde(default, skip_serializing)]
    redo: Vec<(u64, u64)>, // transient: failed chunks waiting to be re-fetched
    #[serde(default, skip_serializing)]
    done: Vec<(u64, u64)>, // transient: completed chunks past a hole, folded into pos in order
}

/// Persisted resume journal — staging is the source of truth (01-MASTER §2).
/// version 2 (v2.10-R6 closure): pos carries the CONTIGUOUS-watermark
/// guarantee. Journals with version < 2 were written by the pre-R6 binary
/// whose pos could sit past an unfinished hole — they are refused by name on
/// load (see the gate in download()), never resumed.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Journal {
    url: String,
    etag: Option<String>,
    last_modified: Option<String>,
    size: u64,
    segments: Vec<Segment>,
    #[serde(default)]
    version: u32,
}

pub struct DownloadOptions {
    pub connections: usize,    // 1..=64
    pub retries: u32,          // default 3 (file-level budget)
    pub on_changed: OnChanged, // Restart | KeepPartial (dialog contract, CLI flag)
    pub expected_sha256: Option<String>,
    pub max_bytes: Option<u64>,
    /// Opt-in speed cap in kilobits/s (cycle-2). `None` = unlimited — zero
    /// behavior change. The engine stamps this from its effective limit
    /// (manual setting or alt-speed window) on add/resume.
    pub speed_limit_kbps: Option<u64>,
    /// HTTP Digest auth credentials (RFC 7616, cycle-3). BOTH must be set; a
    /// half-configured pair runs unauthenticated (named in the attempt trail).
    /// Basic auth is deliberately NOT implemented this round (named above).
    pub username: Option<String>,
    pub password: Option<String>,
    /// Mirror URLs tried IN ORDER at the probe stage when the primary fails
    /// with a fatal network error (connection refused / timeout / DNS) or a
    /// transient HTTP verdict (5xx / 429 / 408 — after the retry ladder). A
    /// real 4xx answer from the primary (404/403…) is respected: NO failover.
    /// Once a download has STARTED on a URL there is no mid-flight switching
    /// (documented future feature); journal identity follows the winner.
    pub mirrors: Vec<String>,
    /// Learned per-host discipline (contract §7-4.1, cycle-3): a 429/503 opens
    /// a per-host backoff (Retry-After or default 60s) and halves the learned
    /// connection cap for that host. Probes to a host under active backoff
    /// fail fast with a named error — honest, no waiting. In-process only.
    pub host_limiter: Option<Arc<HostLimiter>>,
    /// Stop policy (R8-2). `ResumeDefault` (the default): a stop keeps
    /// staging + journal for resume and surfaces as a named fatal — never a
    /// fake success. `FinalizePartial`: on stop, an UNKNOWN-length single
    /// stream with bytes already on disk is finalized as the complete file
    /// (no length ⇒ no SHA/size verification; named in the attempt trail).
    /// Ranged / known-size downloads ignore it (named) and keep the default.
    pub on_stop: OnStop,
    /// Mid-flight URL swap channel (R8-4): the owner may place a replacement
    /// URL for the SAME resource here while the download runs. The segmented
    /// runner drains it at the head of every chunk iteration — new fetches
    /// AND the journal identity follow the CURRENT url (a stale journal url
    /// would fabricate an identity mismatch on the next resume). Single
    /// streams honor it once, before the opening GET (the stream is never
    /// re-requested). `None` = feature unused, zero behavior change.
    pub url_update: Option<Arc<Mutex<Option<String>>>>,
    /// R9-2 content-type guard opt-OUT (default false = guard ON): when true,
    /// a web page served instead of a file is saved anyway. A caller-supplied
    /// expected checksum bypasses the guard too (checksum match ⇒ intended
    /// file), independent of this flag. Field added LAST so existing struct
    /// literals with `..Default::default()` keep compiling untouched.
    pub allow_html: bool,
    /// R9-1: per-download extra headers, applied IN ORDER after the
    /// engine-managed ones at EVERY request build of both write paths
    /// (segmented chunk GETs and the single stream). Refused by name
    /// ([`DlError::BadHeader`], BEFORE anything starts — nothing is probed
    /// or staged): names or values carrying CR/LF (header injection), an
    /// empty name, and the structurally-managed headers "Content-Length",
    /// "Range", "Host" — those stay engine-controlled because they encode
    /// the request target and the resume identity (Range + If-Range drive
    /// the contiguous-watermark resume; a caller override would corrupt
    /// both). A "Cookie" header IS deliberately allowed: it is the
    /// documented override path — its value travels VERBATIM and silences
    /// the jar merge for this download.
    pub headers: Vec<(String, String)>,
    /// R9-1: per-download explicit cookie entries (a mini-jar). Matched
    /// against the request with the same scope rule as the shared jar; a
    /// per-download entry WINS over a same-named shared-jar entry.
    pub cookies: Vec<CookieEntry>,
    /// R9-1: the shared persistent jar (engine-owned). httpdl reads it at
    /// every request build and absorbs Set-Cookie responses into it IN
    /// MEMORY — the engine persists on its own cadence; values never leave
    /// the jar struct. `None` = feature unused, zero behavior change.
    pub cookie_jar: Option<std::sync::Arc<std::sync::Mutex<CookieJar>>>,
    /// R9-3: free-disk provider seam — called with the destination
    /// directory on the write-path cadence (256 MiB written / 10 s elapsed,
    /// whichever first; an installed seam is consulted before the first
    /// write too). A reading at or below the low watermark aborts with
    /// [`DlError::DiskFull`]; an unmeasurable `None` warns once and never
    /// fails. `None` here = zero checks, zero behavior change.
    // The exact contract-pinned literal type (kept verbatim, not aliased).
    #[allow(clippy::type_complexity)]
    pub free_space: Option<std::sync::Arc<dyn Fn(&std::path::Path) -> Option<u64> + Send + Sync>>,
    /// R9-7 per-download proxy: `Some(url)` routes EVERY request of this
    /// download — the probe (primary + mirrors), the chunk GETs / single
    /// stream, and the sidecar companion fetch — through the proxy, so the
    /// whole download sees one consistent route. Scheme gate: only "http://"
    /// and "https://" proxies (validated BEFORE anything starts —
    /// [`DlError::BadProxy`], no request, no staging); socks:// is rejected
    /// by name (the socks-proxy feature is not enabled in this build). A
    /// transport-level failure while a proxy is configured is classified as
    /// "proxy-unreachable" in the attempt trail, distinct from origin
    /// failures. No-echo law: the URL (which may carry userinfo) is NEVER
    /// logged, errored, or echoed by this engine. `None` = zero behavior
    /// change (the pre-proxy global-agent path, byte-identical). Field added
    /// LAST so existing struct literals with `..Default::default()` keep
    /// compiling untouched.
    pub proxy_url: Option<String>,
    /// LIVE-RUN L51 fix (R9): the caller's explicit name IS the disk file's
    /// name (sanitized like any other). None → the URL-derived name (the
    /// pre-R9 behavior). Engine maps /add `name` here; the CLI keeps None.
    pub disk_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OnChanged {
    Restart,
    KeepPartial,
}

/// What a requested stop does to the staged bytes (R8-2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OnStop {
    /// Default: staging + journal are kept for resume and the stop surfaces
    /// as a named fatal (the pre-R8 behavior, unchanged).
    ResumeDefault,
    /// stop-keep: on stop, an unknown-length single stream with bytes
    /// already on disk is finalized as the file itself (no length ⇒ no
    /// SHA/size verification — named in the attempt trail). Applies ONLY to
    /// that path; ranged / known-size downloads keep the default behavior.
    FinalizePartial,
}

impl Default for DownloadOptions {
    fn default() -> Self {
        DownloadOptions {
            connections: MAX_CONNECTIONS,
            retries: 3,
            on_changed: OnChanged::Restart,
            expected_sha256: None,
            disk_name: None,
            max_bytes: None,
            speed_limit_kbps: None,
            username: None,
            password: None,
            mirrors: Vec::new(),
            host_limiter: None,
            on_stop: OnStop::ResumeDefault,
            url_update: None,
            allow_html: false,
            headers: Vec::new(),
            cookies: Vec::new(),
            cookie_jar: None,
            free_space: None,
            proxy_url: None,
        }
    }
}

// ---------------------------------------------------------------------------
// R9-1 cookies — a self-contained cookie jar + a per-download mini-jar.
// Cookie VALUES live only in these structs (and in the caller's persistence
// of them); they are never copied into events, logs, or attempt trails.
// ---------------------------------------------------------------------------

/// One cookie (R9-1). Created by [`CookieJar::absorb`] from a Set-Cookie
/// header or pushed directly by the caller (per-download mini-jar entries
/// ride in [`DownloadOptions::cookies`]).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CookieEntry {
    pub name: String,
    pub value: String,
    /// Registrable domain as stored — may be ".example.com" or "example.com"
    /// (a Domain attribute is stored verbatim; the default is the request
    /// host). Matching normalizes the leading dot away.
    pub domain: String,
    /// Request path scope — "/" when created from Set-Cookie without a Path.
    pub path: String,
    /// Unix seconds; `None` = session cookie (always matches — the expiry
    /// logic never retires it).
    pub expires_unix: Option<u64>,
    /// Frozen entries are NOT replaced by Set-Cookie absorb (pin law).
    pub frozen: bool,
}

/// The shared persistent jar (R9-1): a plain entry list. The engine owns
/// persistence (its own cadence); httpdl only READS via
/// [`CookieJar::match_for`] at request build and absorbs Set-Cookie
/// responses in memory via [`CookieJar::absorb`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CookieJar {
    pub entries: Vec<CookieEntry>,
}

impl CookieJar {
    /// Every entry that may travel with a request to `url`: the request
    /// host suffix-matches the entry domain (registrable-domain suffix
    /// match, dot-boundary aware; an exact host match also matches), the
    /// request path starts with the entry path, and the entry is not
    /// expired (now = current unix seconds; `Some(e)` is valid while
    /// now <= e, `None` is a session cookie — always valid). The Secure
    /// attribute is not modeled in v1 (named simplification).
    pub fn match_for(&self, url: &str) -> Vec<CookieEntry> {
        match_entries(&self.entries, url, now_secs())
    }

    /// Parse ONE Set-Cookie value and merge it into the jar (R9-1):
    /// - the Domain attribute must domain-suffix-match the request host,
    ///   else the entry is REFUSED entirely (cross-domain injection guard);
    /// - the default domain is the request's own host (entries land under
    ///   the request host only);
    /// - Path defaults to "/";
    /// - Max-Age wins over Expires (RFC 7231 IMF-fixdate);
    /// - an existing (name, domain, path) entry is replaced unless frozen.
    ///
    /// Values are never logged or stored anywhere outside the jar.
    pub fn absorb(&mut self, set_cookie_header: &str, request_url: &str) {
        let Some(entry) = parse_set_cookie(set_cookie_header, request_url) else {
            return; // malformed, or refused by the cross-domain guard
        };
        if let Some(i) = self
            .entries
            .iter()
            .position(|e| e.name == entry.name && e.domain == entry.domain && e.path == entry.path)
        {
            if self.entries[i].frozen {
                return; // frozen entries are NOT replaced by absorb
            }
            self.entries[i] = entry;
            return;
        }
        self.entries.push(entry);
    }

    /// Drop expired entries (now = unix seconds). Session entries stay.
    pub fn prune(&mut self, now_unix: u64) {
        self.entries
            .retain(|e| e.expires_unix.is_none_or(|exp| now_unix <= exp));
    }

    pub fn push_entry(&mut self, e: CookieEntry) {
        self.entries.push(e);
    }

    /// Remove every entry with this (name, domain); true if any was removed.
    pub fn remove(&mut self, name: &str, domain: &str) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|e| !(e.name == name && e.domain == domain));
        self.entries.len() != before
    }

    pub fn entries(&self) -> &[CookieEntry] {
        &self.entries
    }
}

/// Shared matching rule for jar and per-download entries (R9-1): host
/// suffix-match + path prefix + not expired at `now`.
fn match_entries(entries: &[CookieEntry], url: &str, now: u64) -> Vec<CookieEntry> {
    let Some(host) = cookie_host_of(url) else {
        return Vec::new();
    };
    let path = url_path_of(url);
    entries
        .iter()
        .filter(|e| domain_suffix_match(&host, &e.domain))
        .filter(|e| path.starts_with(e.path.as_str()))
        .filter(|e| e.expires_unix.is_none_or(|exp| now <= exp))
        .cloned()
        .collect()
}

/// Host WITHOUT the port of a URL (cookies are port-agnostic). Bracketed
/// IPv6 literals keep the bracket form minus any port/zone tail — the v1
/// scope rule is host-string based (named simplification).
fn cookie_host_of(url: &str) -> Option<String> {
    let auth = host_of(url)?;
    let h = if auth.starts_with('[') {
        auth.trim_start_matches('[')
            .split(']')
            .next()
            .unwrap_or(&auth)
            .to_string()
    } else {
        match auth.rsplit_once(':') {
            Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => h.to_string(),
            _ => auth,
        }
    };
    if h.is_empty() {
        None
    } else {
        Some(h)
    }
}

/// The request path of a URL (after the authority, before ?/#); an absent
/// path counts as "/".
fn url_path_of(url: &str) -> String {
    let after_scheme = url.split("://").nth(1).unwrap_or(url);
    let after_auth = match after_scheme.find('/') {
        Some(i) => &after_scheme[i..],
        None => "/",
    };
    let p = after_auth.split(['?', '#']).next().unwrap_or("/");
    if p.is_empty() {
        "/".to_string()
    } else {
        p.to_string()
    }
}

/// Registrable-domain suffix match with a DOT BOUNDARY: "www.example.com"
/// matches "example.com" and ".example.com" (both stored forms), but
/// "evilexample.com" matches NEITHER — a naive `ends_with` alone would hand
/// example.com's cookies to a look-alike host. The exact host matches
/// itself. ASCII case-insensitive (hosts are).
fn domain_suffix_match(host: &str, domain: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    let d = domain.trim().trim_start_matches('.').to_ascii_lowercase();
    if h.is_empty() || d.is_empty() {
        return false;
    }
    h == d || h.ends_with(&format!(".{d}"))
}

/// Parse ONE Set-Cookie value into an entry (R9-1). Returns None when the
/// value is malformed (no name) or the Domain attribute fails the
/// cross-domain injection guard against the request host.
fn parse_set_cookie(value: &str, request_url: &str) -> Option<CookieEntry> {
    let first = value.split(';').next()?.trim();
    let (name, val) = first.split_once('=')?;
    let name = name.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let host = cookie_host_of(request_url)?;
    let mut entry = CookieEntry {
        name,
        value: val.trim().to_string(),
        domain: host.clone(),
        path: "/".to_string(),
        expires_unix: None,
        frozen: false,
    };
    let mut max_age_seen = false; // Max-Age wins over Expires
    for attr in value.split(';').skip(1) {
        let (k, v) = match attr.split_once('=') {
            Some((k, v)) => (k.trim().to_ascii_lowercase(), v.trim().to_string()),
            None => (attr.trim().to_ascii_lowercase(), String::new()),
        };
        match k.as_str() {
            "domain" => {
                // Cross-domain injection guard: a Domain attribute that does
                // not suffix-match the request host refuses the WHOLE entry.
                if v.trim_start_matches('.').is_empty() || !domain_suffix_match(&host, &v) {
                    return None;
                }
                entry.domain = v;
            }
            "path" => {
                if v.starts_with('/') {
                    entry.path = v;
                }
            }
            "max-age" => {
                if let Ok(secs) = v.parse::<u64>() {
                    entry.expires_unix = Some(now_secs().saturating_add(secs));
                    max_age_seen = true;
                }
            }
            "expires" if !max_age_seen => {
                entry.expires_unix = parse_imf_fixdate(&v).or(entry.expires_unix);
            }
            _ => {} // HttpOnly / Secure / SameSite not modeled in v1
        }
    }
    Some(entry)
}

/// Parse an RFC 7231 IMF-fixdate ("Sun, 06 Nov 1994 08:49:37 GMT") into
/// unix seconds. In-house (zero new deps); unparsable input returns None —
/// the cookie then simply stays a session cookie (never an invented expiry).
fn parse_imf_fixdate(s: &str) -> Option<u64> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let body = s.trim();
    // Drop the optional leading weekday token ("Sun, ...").
    let body = body.split_once(',').map(|(_, b)| b.trim()).unwrap_or(body);
    let mut it = body.split_whitespace();
    let day: u32 = it.next()?.parse().ok()?;
    let mon = it.next()?;
    let month = MONTHS.iter().position(|m| mon.eq_ignore_ascii_case(m))? as u32 + 1;
    let year: i64 = it.next()?.parse().ok()?;
    let mut time = it.next()?.split(':');
    let h: i64 = time.next()?.parse().ok()?;
    let mi: i64 = time.next()?.parse().ok()?;
    let sec: i64 = time.next()?.parse().ok()?;
    let secs = days_from_civil(year, month, day)
        .checked_mul(86_400)?
        .checked_add(h * 3600 + mi * 60 + sec)?;
    u64::try_from(secs).ok()
}

/// Days since 1970-01-01 from a proleptic-Gregorian (year, month, day) —
/// Howard Hinnant's `days_from_civil` integer algorithm (no calendar dep).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let mp = (i64::from(m) + 9) % 12; // [0, 11]
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146_097 + doe - 719_468
}

/// Live progress snapshot (speed = real bytes in the trailing 2s window).
#[derive(Debug, Clone, Copy, Default)]
pub struct Progress {
    pub downloaded: u64,
    pub total: u64,
    pub bytes_per_sec: u64,
    pub connections_active: usize,
    pub done: bool,
}

struct SpeedWin {
    events: Mutex<Vec<(Instant, u64)>>,
}

impl SpeedWin {
    fn new() -> Self {
        SpeedWin {
            events: Mutex::new(Vec::new()),
        }
    }
    fn add(&self, n: u64) {
        self.events.lock().unwrap().push((Instant::now(), n));
    }
    /// Speed = actual bytes in the trailing 2s window, expressed per second
    /// (window sum ÷ 2) — the binding definition (STAGE 10 item 1).
    fn rate(&self) -> u64 {
        let e = self.events.lock().unwrap();
        let cutoff = Instant::now() - Duration::from_secs(2);
        e.iter()
            .filter(|(t, _)| *t >= cutoff)
            .map(|(_, n)| n)
            .sum::<u64>()
            / 2
    }
}

pub struct Downloader;

/// Pacer slack: exactly ONE read buffer (the 32KB read path) so bursty socket
/// reads are not slept for, while a sustained stream still averages at or
/// under the cap. Transfers smaller than slack+rate budget finish unslept —
/// the limit governs sustained throughput, not single-buffer bursts.
const PACER_SLACK_BYTES: u64 = 32 * 1024;
/// Max single sleep slice — a set stop flag ends pacing within one slice.
const PACER_SLICE_SECS: f64 = 0.2;

/// Opt-in speed-limit pacer (cycle-2): tracks session bytes against the
/// allowed budget (elapsed × kbps·1000/8) and sleeps the deficit when the
/// transfer runs ahead of the limit. Sleep ONLY — pacing never touches
/// journals, counters, or stop flags; `stop` merely bounds the sleep
/// (checked between slices, same pattern as the retry ladder).
/// Shared across all workers of one download: the cap is per download, not
/// per connection. `None`/0 kbps → the pacer is absent and behavior is
/// byte-identical to the unlimited path.
pub struct Pacer {
    bytes_per_sec: u64,
    core: Mutex<PacerCore>,
}

#[derive(Debug)]
struct PacerCore {
    start: Instant,
    written: u64,
}

impl Pacer {
    /// `Some(pacer)` only for a real (non-zero) cap; kbps = kilobits/s.
    /// The byte-rate math saturates instead of overflowing: a huge kbps
    /// value degrades to an effectively unlimited pace, never a worker panic
    /// (reviewer debt).
    pub fn new(kbps: Option<u64>) -> Option<Pacer> {
        let kbps = kbps?;
        if kbps == 0 {
            return None; // a zero rate is not a limit — treat as unset (honest)
        }
        Some(Pacer {
            bytes_per_sec: kbps.saturating_mul(1000) / 8,
            core: Mutex::new(PacerCore {
                start: Instant::now(),
                written: 0,
            }),
        })
    }

    /// Account `n` written bytes; when the session is over budget, sleep the
    /// deficit in bounded slices. The stop flag is READ only (never written)
    /// and ends the wait early so pause/stop stays responsive.
    pub fn pace(&self, n: u64, stop: &AtomicBool) {
        if self.bytes_per_sec == 0 {
            return;
        }
        let deficit_secs = {
            let mut g = self.core.lock().unwrap();
            g.written += n;
            let elapsed = g.start.elapsed().as_secs_f64();
            let allowed = elapsed * self.bytes_per_sec as f64 + PACER_SLACK_BYTES as f64;
            if g.written as f64 > allowed {
                (g.written as f64 - allowed) / self.bytes_per_sec as f64
            } else {
                0.0
            }
        };
        let mut remaining = deficit_secs;
        while remaining > 0.0 {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let slice = remaining.min(PACER_SLICE_SECS);
            std::thread::sleep(Duration::from_secs_f64(slice));
            remaining -= slice;
        }
    }
}

impl Downloader {
    /// HEAD pre-flight; falls back to a minimal GET Range probe when HEAD is
    /// blocked (R-7 HEAD-blocked → GET-minimal-range). 403/429/5xx climb the
    /// retry ladder before surfacing (STAGE 10 item 2).
    pub fn probe(url: &str, retries: u32) -> Result<ProbeInfo, DlError> {
        let attempts = retries.clamp(1, 8);
        let mut last: Option<String> = None;
        for i in 0..attempts {
            match ureq::head(url).timeout(Duration::from_secs(30)).call() {
                Ok(r) => return Ok(probe_from_response(url, r, None)),
                Err(ureq::Error::Status(code, _r)) if code == 405 || code == 501 => {
                    // HEAD blocked → GET bytes=0-0 (honest named fallback)
                    let r2 = ureq::get(url)
                        .set("Range", "bytes=0-0")
                        .timeout(Duration::from_secs(30))
                        .call()
                        .map_err(|e| {
                            DlError::Fatal(format!(
                                "HEAD blocked ({code}) and GET-range probe failed: {e}"
                            ))
                        })?;
                    let size_from_range = r2
                        .header("Content-Range")
                        .and_then(parse_content_range_total);
                    let mut info = probe_from_response(url, r2, size_from_range);
                    info.status = code; // remember the HEAD verdict honestly
                    return Ok(info);
                }
                Err(ureq::Error::Status(code, r))
                    if code == 429 || code == 403 || (500..600).contains(&code) =>
                {
                    last = Some(format!(
                        "HTTP {code} {}",
                        r.into_string()
                            .unwrap_or_default()
                            .chars()
                            .take(120)
                            .collect::<String>()
                    ));
                    if i + 1 < attempts {
                        ladder_sleep(i as usize);
                    }
                }
                Err(e) => return Err(DlError::Fatal(format!("probe failed: {e}"))),
            }
        }
        Err(DlError::RetriesExhausted(
            last.unwrap_or_else(|| "probe".into()),
        ))
    }

    /// Probe across the candidate chain (primary + mirrors) — the CLI's
    /// display probe with the SAME classification and failover law as the
    /// download path. Returns (winner_url, info, attempts).
    /// (live-run L35 fix: the CLI pre-probe used to die on a dead primary
    /// before the download path could consult any mirror.)
    pub fn probe_candidates(
        url: &str,
        mirrors: &[String],
        retries: u32,
    ) -> Result<(String, ProbeInfo, Vec<String>), DlError> {
        let mut candidates: Vec<String> = vec![url.to_string()];
        candidates.extend(mirrors.iter().cloned());
        let mut attempts: Vec<String> = Vec::new();
        let mut last_err: Option<DlError> = None;
        for (i, cand) in candidates.iter().enumerate() {
            // The CLI's display probe stays direct (this public signature
            // predates the proxy feature); the download path's probe is the
            // proxied one.
            match probe_classified(cand, retries, None, None, None) {
                Ok(info) => {
                    attempts.push(format!("{cand} -> ok"));
                    return Ok((cand.clone(), info, attempts));
                }
                Err(ProbeFailure::Fatal(e)) => {
                    attempts.push(format!("{cand} -> fatal"));
                    return Err(e);
                }
                Err(ProbeFailure::RealAnswer { code }) => {
                    attempts.push(format!("{cand} -> HTTP {code} (real answer)"));
                    if i == 0 {
                        return Err(DlError::Fatal(format!(
                            "probe failed: HTTP {code} — real answer from the primary URL; mirrors are not consulted for 4xx answers"
                        )));
                    }
                    last_err = Some(DlError::Fatal(format!("probe failed: HTTP {code}")));
                }
                Err(ProbeFailure::Transport(m)) => {
                    attempts.push(format!("{cand} -> {m}"));
                    last_err = Some(DlError::Fatal(m));
                }
                Err(ProbeFailure::AfterLadder { detail, .. }) => {
                    attempts.push(format!("{cand} -> {detail}"));
                    last_err = Some(DlError::RetriesExhausted(detail));
                }
            }
        }
        Err(last_err.unwrap_or_else(|| DlError::Fatal("probe failed".into())))
    }

    /// Full download to `dest_dir` (never overwrite — numbers the name on clash).
    /// Resume happens automatically when a staging part + matching journal exist.
    /// Thin wrapper over [`download_with_report`] preserving the cycle-2 tuple
    /// signature `(path, sha256, bytes)` for existing callers (the CLI).
    pub fn download(
        url: &str,
        dest_dir: &Path,
        opts: &DownloadOptions,
        stop: &AtomicBool,
        progress_cb: &dyn Fn(Progress),
    ) -> Result<(PathBuf, String, u64), DlError> {
        download_with_report(url, dest_dir, opts, stop, progress_cb)
            .map(|rep| (rep.path, rep.sha256, rep.bytes))
    }
}

/// Rich result of [`download_with_report`] (cycle-3, O-10): the winning URL,
/// the honest per-URL attempt trail (engine provenance `source_chain`), and
/// the sidecar fact. THIS IS THE DICTATED TYPE for the engine wiring:
/// `httpdl::download_with_report(&str, &Path, &DownloadOptions, &AtomicBool,
/// &dyn Fn(Progress)) -> Result<DownloadReport, DlError>`.
#[derive(Debug, Clone)]
pub struct DownloadReport {
    /// Final file on disk (never-overwrite numbered name applied).
    pub path: PathBuf,
    /// SHA-256 of the assembled bytes (hex, lowercase).
    pub sha256: String,
    /// Bytes on disk in staging at completion (the cycle-2 tuple's third
    /// field — for a resumed download this is the full on-disk watermark,
    /// not just the freshly fetched bytes). (review-P F6 reword)
    pub bytes: u64,
    /// The URL that ACTUALLY served the bytes (primary or mirror winner);
    /// journal identity follows this winner.
    pub final_url: String,
    /// One entry per probe attempt in order: `"<url> -> <outcome>"`, plus
    /// sidecar notes (H-4 named infos). Loss-report semantics: this trail is
    /// the provenance record — log/attach it verbatim, never rewrite it.
    pub attempts: Vec<String>,
    /// Sidecar URL whose digest was adopted for verification (H-4). `None` =
    /// no sidecar used (explicit user hash, or none found — the attempt trail
    /// then carries the named info note).
    pub sidecar: Option<String>,
    /// R8-1: a checksum-HEADER disagreement (soft state, MDM semantics) —
    /// the server's own md5 header did not match the assembled bytes. The
    /// download still COMPLETES; this names the doubt. `None` = matched, or
    /// no header carried an md5 payload, or a strong hash was verified.
    pub checksum_warning: Option<ChecksumNotice>,
}

/// R8-1 soft checksum verdict: the server's own md5 header disagreed with
/// the assembled bytes. The download still completes (the file is delivered
/// WITH the named doubt) — this is never a failure.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ChecksumNotice {
    /// Which header disagreed: "content-md5" | "x-goog-hash" | "digest".
    pub source: String,
    /// The base64 value exactly as received from the header.
    pub expected: String,
    /// The MD5 of the assembled bytes, standard-alphabet base64.
    pub actual: String,
}

// ---------------------------------------------------------------------------
// R9-1 request extras — custom headers + cookie scope, applied at EVERY
// request build of BOTH write paths (segmented chunk GETs and the single
// stream). The PROBE stays option-less by contract (its public signature
// predates this feature; the pre-flight identity headers are structural).
// ---------------------------------------------------------------------------

/// R9-3 seam cadence: consult the free-space provider after this many bytes
/// were written since the last check OR after this many seconds elapsed —
/// whichever comes first.
pub const FREE_SPACE_CHECK_BYTES: u64 = 256 * 1024 * 1024;
/// R9-3 seam cadence in seconds — see [`FREE_SPACE_CHECK_BYTES`].
pub const FREE_SPACE_CHECK_INTERVAL_SECS: u64 = 10;
/// R9-3 low watermark: a provider reading at or below this many free bytes
/// aborts the download with [`DlError::DiskFull`] before further writes.
pub const FREE_SPACE_LOW_WATERMARK_BYTES: u64 = 64 * 1024 * 1024;

/// Per-download request extras shared by both write paths (R9-1/R9-3) — a
/// bundle so the long run signatures stay manageable.
struct RequestExtras<'a> {
    /// Validated custom headers (gated before the download starts).
    headers: &'a [(String, String)],
    /// Per-download mini-jar entries.
    cookies: &'a [CookieEntry],
    /// The shared persistent jar (None = unused).
    jar: Option<&'a Arc<Mutex<CookieJar>>>,
    /// The shared free-disk watch (R9-3).
    disk: &'a Arc<DiskWatch>,
}

/// Early named gate (R9-1): validate the caller's custom headers BEFORE any
/// network or staging work — a bad header never starts a download. Refused:
/// CR/LF in the name or value (header injection), an empty name, and the
/// engine-managed structural headers Content-Length / Range / Host (they
/// encode the request target and the resume identity — Range + If-Range
/// drive the contiguous-watermark resume, and a caller override would
/// corrupt both). A "Cookie" header is deliberately ALLOWED: it is the
/// documented override path (its value travels verbatim and silences the
/// jar merge for that request).
fn validate_custom_headers(headers: &[(String, String)]) -> Result<(), DlError> {
    const MANAGED: [&str; 3] = ["content-length", "range", "host"];
    for (name, value) in headers {
        if name.is_empty()
            || name.contains(['\r', '\n'])
            || value.contains(['\r', '\n'])
            || MANAGED.contains(&name.to_ascii_lowercase().as_str())
        {
            return Err(DlError::BadHeader { name: name.clone() });
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// R9-7 proxy support — a per-download HTTP(S) proxy applied to EVERY request
// of the download (probe incl. mirrors, chunk GETs / single stream, and the
// sidecar companion fetch), so the whole download sees one consistent route.
// Availability verified in the vendored ureq 2.12.1: `ureq::Proxy::new(&str)`
// parses http:// proxy URLs without extra features (src/proxy.rs:110, not
// feature-gated); socks:// parsing exists too but the SOCKS transport is
// compiled out in this build (no "socks-proxy" feature) — socks URLs are
// rejected HERE by name before ureq is ever reached. No-echo law: the proxy
// URL may carry userinfo; this engine never logs, errors, or echoes it.
// ---------------------------------------------------------------------------

/// Early named gate (R9-7): validate the caller's proxy URL BEFORE any
/// network or staging work — a bad proxy never starts a download. Refused:
/// a scheme other than http:// / https:// (socks4/socks4a/socks/socks5 are
/// named explicitly — the socks-proxy feature is not enabled), an empty
/// URL, and a missing host. The reason strings NEVER contain the URL (it
/// may carry userinfo — no-echo law); only the scheme token is quoted.
fn validate_proxy_url(url: &str) -> Result<(), DlError> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(DlError::BadProxy {
            reason: "the proxy URL is empty".to_string(),
        });
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        let why = match trimmed.split_once("://") {
            None => "the proxy URL carries no scheme — an http:// or https:// proxy is required"
                .to_string(),
            Some((scheme, _)) => {
                let s = scheme.trim().to_ascii_lowercase();
                if matches!(s.as_str(), "socks" | "socks4" | "socks4a" | "socks5") {
                    format!(
                        "socks proxies ({s}:) are not supported — use an http:// or https:// proxy"
                    )
                } else {
                    format!("the proxy scheme {s:?} is not http:// or https://")
                }
            }
        };
        return Err(DlError::BadProxy { reason: why });
    }
    let after_scheme = trimmed.split_once("://").map(|(_, r)| r).unwrap_or(trimmed);
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    // userinfo (user:password@) is allowed but NEVER echoed — strip it
    // before any check that could name the host.
    let host = authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority);
    if host.is_empty() {
        return Err(DlError::BadProxy {
            reason: "the proxy URL has no host".to_string(),
        });
    }
    Ok(())
}

/// R9-7 failure classification: with a proxy in play, a transport-level
/// failure (no HTTP status) is a failure to REACH the proxy — every TCP
/// connect of the download targets the proxy, so a connection refused /
/// reset / timeout before any status means the proxy is unreachable
/// ("proxy-unreachable"), distinct from origin failures (which arrive as
/// HTTP statuses or mid-body errors through a live proxy). Without a proxy
/// the message is unchanged (zero behavior change). The note never echoes
/// the proxy URL (no-echo law).
fn proxy_unreachable(msg: &str, proxied: bool) -> String {
    if proxied {
        format!("proxy-unreachable: {msg}")
    } else {
        msg.to_string()
    }
}

/// Apply the per-request extras to a freshly built request (R9-1). Called
/// at EVERY request build of both write paths, so a mid-flight URL swap
/// also re-scopes the cookie merge to the CURRENT url: custom headers are
/// set in order after the engine-managed ones, then the shared-jar +
/// mini-jar Cookie merge runs — UNLESS the caller supplied an explicit
/// "Cookie" header, whose value travels VERBATIM (the override path).
/// Header validity was already gated by [`validate_custom_headers`]; this
/// site can trust the list.
fn apply_request_extras(
    mut req: ureq::Request,
    headers: &[(String, String)],
    cookies: &[CookieEntry],
    jar: Option<&Arc<Mutex<CookieJar>>>,
    url: &str,
) -> ureq::Request {
    let explicit_cookie = headers
        .iter()
        .any(|(n, _)| n.eq_ignore_ascii_case("cookie"));
    for (name, value) in headers {
        req = req.set(name, value);
    }
    if explicit_cookie {
        return req; // the explicit value overrides the jar merge entirely
    }
    // Merge order: shared-jar matches first, then the per-download entries
    // — a per-download entry wins over a same-named jar entry IN PLACE
    // (dedupe by name), the rest append.
    let mut merged = match jar {
        Some(j) => j.lock().unwrap().match_for(url),
        None => Vec::new(),
    };
    for c in match_entries(cookies, url, now_secs()) {
        match merged.iter_mut().find(|m| m.name == c.name) {
            Some(slot) => *slot = c,
            None => merged.push(c),
        }
    }
    if merged.is_empty() {
        return req;
    }
    let value = merged
        .iter()
        .map(|c| format!("{}={}", c.name, c.value))
        .collect::<Vec<_>>()
        .join("; ");
    req.set("Cookie", &value)
}

/// R9-1 mid-flight absorb: after ANY response in either write path, every
/// Set-Cookie value the response carried goes into the shared jar (in
/// memory — the engine persists on its own cadence). VALUES NEVER LEAVE
/// THE JAR: nothing here is logged, stored into events, or copied into the
/// attempt trail.
fn absorb_set_cookies(resp: &ureq::Response, url: &str, jar: Option<&Arc<Mutex<CookieJar>>>) {
    if let Some(j) = jar {
        for sc in resp.all("Set-Cookie") {
            j.lock().unwrap().absorb(sc, url);
        }
    }
}

/// The free-space provider seam (R9-3): `None` = unmeasurable (never
/// fails); `Some(bytes)` = free bytes measured for the destination dir.
type FreeSpaceProvider = Arc<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

/// Shared per-download free-space watch (R9-3). One instance is created per
/// download and shared across every worker of both write paths, so the
/// cadence and the ONE free-space-unknown note are download-wide facts.
/// The provider is the caller's seam (`None` = zero checks, zero behavior
/// change — byte-identical to the pre-R9-3 paths).
struct DiskWatch {
    provider: Option<FreeSpaceProvider>,
    dest_dir: PathBuf,
    state: Mutex<DiskWatchState>,
}

struct DiskWatchState {
    /// `None` = never checked — the first write attempt consults the
    /// provider immediately (an installed seam is honest from byte zero),
    /// then the cadence re-arms from the check instant.
    last_check: Option<Instant>,
    /// Bytes written since the last check (accounted BEFORE the write that
    /// carries them, so a watermark breach refuses those bytes too).
    bytes_since: u64,
    warned_unknown: bool,
    /// Attempt-trail notes ("free-space-unknown") — drained into the
    /// report's attempt trail after the run, on every exit path. Notes
    /// carry numbers, never cookie values.
    notes: Vec<String>,
}

impl DiskWatch {
    fn new(provider: Option<FreeSpaceProvider>, dest_dir: &Path) -> Arc<DiskWatch> {
        Arc::new(DiskWatch {
            provider,
            dest_dir: dest_dir.to_path_buf(),
            state: Mutex::new(DiskWatchState {
                last_check: None,
                bytes_since: 0,
                warned_unknown: false,
                notes: Vec::new(),
            }),
        })
    }

    /// Account `pending` bytes about to be written and consult the provider
    /// when the cadence is due. `Err(DlError::DiskFull)` aborts the caller
    /// BEFORE those bytes reach the disk; an unknown answer warns ONCE per
    /// download and never fails (unknown is not a refusal).
    fn gate(&self, pending: u64) -> Result<(), DlError> {
        let Some(provider) = &self.provider else {
            return Ok(()); // seam not installed — zero checks
        };
        let mut st = self.state.lock().unwrap();
        st.bytes_since = st.bytes_since.saturating_add(pending);
        let due = match st.last_check {
            None => true, // never checked — due now
            Some(t) => {
                st.bytes_since >= FREE_SPACE_CHECK_BYTES
                    || t.elapsed() >= Duration::from_secs(FREE_SPACE_CHECK_INTERVAL_SECS)
            }
        };
        if !due {
            return Ok(());
        }
        st.last_check = Some(Instant::now());
        st.bytes_since = 0;
        match provider(&self.dest_dir) {
            None => {
                if !st.warned_unknown {
                    st.warned_unknown = true;
                    st.notes.push(
                        "free-space-unknown: the provider could not measure free disk — continuing (never fails on unknown)"
                            .to_string(),
                    );
                }
                Ok(())
            }
            Some(free) if free <= FREE_SPACE_LOW_WATERMARK_BYTES => {
                Err(DlError::DiskFull { free_bytes: free })
            }
            Some(_) => Ok(()),
        }
    }

    /// Drain the collected notes into the attempt trail (once per download,
    /// on every exit path after the run).
    fn drain_notes(&self, attempts: &mut Vec<String>) {
        attempts.append(&mut self.state.lock().unwrap().notes);
    }
}

// ---------------------------------------------------------------------------
// R9-11 checkpoint ordering invariant — the journal must NEVER claim bytes
// that are not on disk. Data path: a durable `sync_data()` of the staged
// file happens at every journal checkpoint boundary BEFORE the persist;
// syncs that are NOT at a persist boundary (the single-stream write loop)
// are cadence-batched (at most one per second OR per 8 MiB written,
// whichever comes first) to keep throughput. Journal path: the journal
// itself is written to a temp file, `sync_all()`ed, then renamed over the
// live journal (atomic publish of a durable file). Load path: a journal
// claiming bytes beyond the real staged data is truncated to the disk truth
// and named in the attempt trail ("journal-tail-beyond-data") — never
// silently accepted.
// ---------------------------------------------------------------------------

/// R9-11 fsync cadence: at most one data sync per this many bytes written.
pub const FSYNC_CADENCE_BYTES: u64 = 8 * 1024 * 1024;
/// R9-11 fsync cadence in milliseconds — see [`FSYNC_CADENCE_BYTES`].
pub const FSYNC_CADENCE_MILLIS: u64 = 1000;

/// R9-11 cadence decision (pure, unit-tested): a data sync is due when
/// `bytes_since` bytes were written since the last sync OR `elapsed_ms`
/// milliseconds elapsed since it — whichever comes first.
pub fn should_sync(bytes_since: u64, elapsed_ms: u64) -> bool {
    bytes_since >= FSYNC_CADENCE_BYTES || elapsed_ms >= FSYNC_CADENCE_MILLIS
}

/// R9-11 cadence tracker for the write loops: decides when a durable data
/// sync is due at a given cumulative byte count, batching syncs so
/// throughput is preserved. Journal persist points do NOT consult the
/// cadence cap beyond the batched loop cadence — every persist is preceded
/// by a sync (the invariant outranks throughput at a boundary; journal
/// saves are ≥2 s apart, within the 1 s / 8 MiB budget).
struct SyncCadence {
    last_sync: Option<Instant>,
    last_bytes: u64,
}

impl SyncCadence {
    fn new() -> Self {
        SyncCadence {
            last_sync: None,
            last_bytes: 0,
        }
    }

    /// True when a durable sync is due at cumulative byte count `bytes_now`.
    fn due(&self, bytes_now: u64) -> bool {
        let since = bytes_now.saturating_sub(self.last_bytes);
        match self.last_sync {
            // Never synced: due as soon as any byte exists to sync.
            None => since > 0,
            Some(t) => should_sync(since, t.elapsed().as_millis() as u64),
        }
    }

    /// Record a completed sync at the current cumulative byte count.
    fn mark(&mut self, bytes_now: u64) {
        self.last_sync = Some(Instant::now());
        self.last_bytes = bytes_now;
    }
}

/// Full download with a rich report: mirrors failover at the probe stage
/// (D14-5), HTTP Digest auth (RFC 2617/7616, MD5 + SHA-256), learned per-host
/// limits (§7-4.1), and sidecar checksum auto-detection (H-4). The download
/// core below is the pre-cycle-3 body, extended additively.
pub fn download_with_report(
    url: &str,
    dest_dir: &Path,
    opts: &DownloadOptions,
    stop: &AtomicBool,
    progress_cb: &dyn Fn(Progress),
) -> Result<DownloadReport, DlError> {
    // ---- R9-1 custom-header gate: named refusal BEFORE anything starts —
    // no probe, no staging, no bytes on disk for a bad header. ----
    validate_custom_headers(&opts.headers)?;
    // ---- R9-7 proxy gate: scheme validation BEFORE anything starts — a
    // bad proxy never starts a download (named refusal, no probe, no
    // staging, no bytes). ----
    if let Some(p) = &opts.proxy_url {
        validate_proxy_url(p)?;
    }
    // R9-7: build the per-download proxy ONCE; every request of this
    // download — probe (primary + mirrors), chunk GETs / single stream, and
    // the sidecar companion fetch — rides it (one consistent route).
    // `ureq::Proxy::new` parses http:// proxy URLs without extra features
    // (verified in the vendored ureq 2.12.1, src/proxy.rs:110). The ureq
    // error Display is a fixed string ("Malformed proxy") — it never echoes
    // the URL (no-echo law holds here too).
    let proxy = match &opts.proxy_url {
        Some(p) => Some(ureq::Proxy::new(p).map_err(|e| DlError::BadProxy {
            reason: format!("the proxy URL was rejected ({e})"),
        })?),
        None => None,
    };
    // Digest credentials: BOTH must be configured. A half-configured pair is
    // named in the attempt trail and the run proceeds unauthenticated (the
    // server's own 401 then surfaces with its name — never a fake success).
    let half_configured = matches!(
        (&opts.username, &opts.password),
        (Some(_), None) | (None, Some(_))
    );
    let creds = if let (Some(u), Some(p)) = (&opts.username, &opts.password) {
        Some(DigestCreds {
            username: u.clone(),
            password: p.clone(),
        })
    } else {
        None
    };
    let limiter = opts.host_limiter.clone();

    // ---- mirrors failover (probe stage; D14-5) ----
    let mut candidates: Vec<String> = vec![url.to_string()];
    candidates.extend(opts.mirrors.iter().cloned());
    let mut attempts: Vec<String> = Vec::new();
    if half_configured {
        attempts.push(
            "digest auth skipped: username/password must BOTH be set — running unauthenticated"
                .to_string(),
        );
    }
    let mut last_probe_err: Option<DlError> = None;
    let mut winner: Option<ProbeInfo> = None;
    for (i, cand) in candidates.iter().enumerate() {
        // Learned per-host discipline: a host under active backoff fails fast
        // with a named error — honest, no waiting (contract §7-4.1).
        if let Some(l) = &limiter {
            if let Some(h) = host_of(cand) {
                if let Err(m) = l.can_probe(&h, now_secs()) {
                    attempts.push(format!("{cand} -> {m}"));
                    return Err(DlError::Fatal(m));
                }
            }
        }
        match probe_classified(
            cand,
            opts.retries,
            creds.as_ref(),
            limiter.as_deref(),
            proxy.as_ref(),
        ) {
            Ok(info) => {
                attempts.push(format!("{cand} -> ok"));
                winner = Some(info);
                break;
            }
            Err(ProbeFailure::Fatal(e)) => {
                attempts.push(format!("{cand} -> fatal"));
                return Err(e);
            }
            Err(ProbeFailure::RealAnswer { code }) => {
                attempts.push(format!("{cand} -> HTTP {code} (real answer)"));
                if i == 0 {
                    // The PRIMARY answered a real 4xx: that is an answer, not
                    // an outage — mirrors are not consulted (truth law).
                    return Err(DlError::Fatal(format!(
                        "probe failed: HTTP {code} — real answer from the primary URL; mirrors are not consulted for 4xx answers"
                    )));
                }
                // A mirror's own real answer: move on to the next mirror.
                last_probe_err = Some(DlError::Fatal(format!("probe failed: HTTP {code}")));
            }
            Err(ProbeFailure::Transport(m)) => {
                attempts.push(format!("{cand} -> {m}"));
                last_probe_err = Some(DlError::Fatal(m));
            }
            Err(ProbeFailure::AfterLadder { detail, .. }) => {
                attempts.push(format!("{cand} -> {detail}"));
                last_probe_err = Some(DlError::RetriesExhausted(detail));
            }
        }
    }
    let Some(info) = winner else {
        if opts.mirrors.is_empty() {
            // single-URL call: propagate the probe failure exactly as the
            // pre-failover code did (behavior compatibility).
            return Err(last_probe_err.unwrap_or_else(|| DlError::Fatal("probe failed".into())));
        }
        return Err(DlError::Fatal(format!(
            "probe failed on all {} URL(s) — {}",
            candidates.len(),
            attempts.join(" | ")
        )));
    };

    // ---- R9-2 content-type guard (header verdict, before ANY staging work) ----
    // Bypasses: allow_html=true, or a caller-supplied expected checksum (the
    // hard SHA gate — checksum match ⇒ intended file). With a decisive HTML
    // content-type from the probe the refusal fires HERE: no staging file is
    // ever created, no sidecar is fetched, zero bytes on disk by construction.
    let guard = PayloadGuard {
        active: !opts.allow_html && opts.expected_sha256.is_none(),
        probe_ct: info.content_type.clone(),
    };
    if guard.active && classify_payload(info.content_type.as_deref(), &[]) == PayloadClass::WebPage
    {
        attempts.push(webpage_refusal_note(info.content_type.as_deref()));
        return Err(DlError::WebPageInsteadOfFile {
            content_type: info.content_type.clone(),
        });
    }

    // ---- sidecar checksum auto-detection (H-4): explicit user hash wins ----
    let mut expected = opts.expected_sha256.clone();
    let mut sidecar_used: Option<String> = None;
    if expected.is_none() {
        match resolve_sidecar(&info.final_url, proxy.as_ref()) {
            SidecarOutcome::Found(digest, source) => {
                attempts.push(format!(
                    "sidecar {source} -> digest adopted for verification"
                ));
                expected = Some(digest);
                sidecar_used = Some(source);
            }
            SidecarOutcome::Missed(note) => {
                // Named info — a missing/broken sidecar NEVER blocks a download.
                attempts.push(note);
            }
        }
    }
    // LIVE-RUN L51 fix: the explicit per-download name wins over the URL
    // derivation (sanitized — hygiene applies to EVERY file name). None or
    // blank keeps the pre-R9 URL-derived behavior byte-for-byte.
    let name = opts
        .disk_name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(sanitize_file_name)
        .or_else(|| file_name_from_url(&info.final_url))
        .unwrap_or_else(|| "download.bin".into());
    fs::create_dir_all(dest_dir).map_err(|e| DlError::Fatal(format!("mkdir: {e}")))?;
    // The staging pair rides TWO suffixes — the base is capped so the pair
    // stays within the filesystem's 255-byte limit (live-run L52 finding;
    // the final rename below keeps the 255-capped `name`).
    let staged = dest_dir.join(format!("{}.a72part", staging_base_name(&name)));

    let known_size = info.size.unwrap_or(0);
    if let (Some(sz), Some(max)) = (info.size, opts.max_bytes) {
        if sz > max {
            return Err(DlError::Fatal(format!("size {sz} exceeds limit {max}")));
        }
    }
    // Disk-space gate (contract: free-space check before writing).
    disk_gate(free_space(dest_dir), known_size)?;

    // ---- staging journal: resume only if server identity matches ----
    // R9-11: the load hardens the journal against the disk truth — any
    // segment claiming bytes beyond the real staged data is truncated to
    // what is actually on disk and named here ("journal-tail-beyond-data").
    let mut journal: Option<Journal> = None;
    let journal_notes: Vec<String> = match load_journal(&staged) {
        Some((j, notes)) => {
            journal = Some(j);
            notes
        }
        None => Vec::new(),
    };
    attempts.extend(journal_notes);
    // Journal version gate (v2.10-R6 closure, review-X MAJOR): version 1
    // journals were saved by the pre-R6 binary whose pos could sit PAST an
    // unfinished intra-segment hole — resuming one would silently skip the
    // hole and assemble corrupt bytes. Refuse by name; the staging pair
    // stays on disk for manual inspection (never silently wiped).
    if journal.as_ref().is_some_and(|j| j.version < 2) {
        return Err(DlError::Fatal(
                "staging journal v1 (saved by an older binary) may carry a watermark past an unfinished hole — refusing to resume; delete the .a72part/.journal pair or start the download anew".into(),
            ));
    }
    let identity_ok = journal.as_ref().is_none_or(|j| {
        j.url == info.final_url
            && (known_size == 0 || j.size == known_size)
            && same_identity(j, &info)
    });
    if !identity_ok {
        match opts.on_changed {
            OnChanged::KeepPartial => {
                // Keeping a partial from DIFFERENT bytes would paste two files
                // together — refused honestly (never paste; shot 17 contract).
                return Err(DlError::ChangedOnServer {
                    snapshot: journal.map(|j| ident_string(&j)).unwrap_or_default(),
                    current: ident_string_probe(&info),
                });
            }
            OnChanged::Restart => {
                journal = None;
                let _ = fs::remove_file(&staged);
                let _ = fs::remove_file(journal_path(&staged));
            }
        }
    }

    let file = OpenOptions::new()
        // NEVER truncate: the staging part holds the partial bytes a resume
        // continues from (set_len below sizes a fresh file). Truncating here
        // silently destroyed resumes (caught by the resume-SHA test).
        .create(true)
        .truncate(false)
        .write(true)
        .read(true)
        .open(&staged)
        .map_err(|e| DlError::Fatal(format!("open staging: {e}")))?;
    if known_size > 0 {
        file.set_len(known_size)
            .map_err(|e| DlError::Fatal(format!("preallocate: {e}")))?;
    }

    let speed = Arc::new(SpeedWin::new());
    let written = Arc::new(AtomicU64::new(0));
    let active = Arc::new(AtomicU64::new(0));
    let pacer = Pacer::new(opts.speed_limit_kbps);

    let accept_ranges = info.accept_ranges && known_size > 0;
    let mut connections = opts.connections.clamp(1, MAX_CONNECTIONS);
    // Learned per-host cap (§7-4.1): effective connections =
    // min(requested, learned cap for this host) — never below 1.
    if let Some(l) = &limiter {
        if let Some(h) = host_of(&info.final_url) {
            connections = connections.min(l.learned_cap(&h)).max(1);
        }
    }
    // stop-keep scope guard (R8-2): FinalizePartial applies ONLY to an
    // unknown-length single stream — a ranged or known-size download is
    // verifiable, so the default stop semantics (staging + journal kept for
    // resume) stand; the ignored opt-in is named in the attempt trail.
    if opts.on_stop == OnStop::FinalizePartial && (accept_ranges || known_size > 0) {
        attempts
            .push("stop-keep ignored: applies to unknown-length single streams only".to_string());
    }

    // ---- run (segmented or single stream) ----
    // The CURRENT server identity (from the probe) is what If-Range must
    // carry — deriving it from an old journal let resumed requests skip the
    // validation header entirely (re-test discovery, review-X follow-up).
    let probe_etag = info.etag.clone();
    let probe_lm = info.last_modified.clone();
    // R9-2: the guard rides along BOTH write paths (None = fully bypassed).
    let guard_ref = if guard.active { Some(&guard) } else { None };
    // R9-1/R9-3 per-request extras: custom headers + cookie scope + the
    // shared free-disk watch (one watch per download — cadence and the ONE
    // free-space-unknown note are download-wide facts).
    let disk_watch = DiskWatch::new(opts.free_space.clone(), dest_dir);
    let extras = RequestExtras {
        headers: &opts.headers,
        cookies: &opts.cookies,
        jar: opts.cookie_jar.as_ref(),
        disk: &disk_watch,
    };
    let run_result = if accept_ranges {
        segmented_run(
            &info.final_url,
            known_size,
            connections,
            opts.retries,
            &journal,
            &probe_etag,
            &probe_lm,
            &staged,
            file,
            &speed,
            &active,
            stop,
            pacer.as_ref(),
            creds.as_ref(),
            opts.url_update.as_ref(),
            guard_ref,
            proxy.as_ref(),
            &extras,
            progress_cb,
        )
    } else {
        single_stream_run(
            &info.final_url,
            file,
            &speed,
            &written,
            &active,
            stop,
            pacer.as_ref(),
            creds.as_ref(),
            opts.url_update.as_ref(),
            guard_ref,
            proxy.as_ref(),
            &extras,
            progress_cb,
        )
    };

    let bytes_total = match run_result {
        Ok(n) => n,
        Err(e) => {
            // R9-3: drain the free-disk notes first — every exit path after
            // the run carries them into the attempt trail.
            disk_watch.drain_notes(&mut attempts);
            // R9-2 named cleanup: a web-page refusal leaves ZERO bytes on
            // disk — remove the staging part this attempt created plus its
            // journal, and record the refusal note in the attempt trail.
            if let DlError::WebPageInsteadOfFile { content_type } = &e {
                let _ = fs::remove_file(&staged);
                let _ = fs::remove_file(journal_path(&staged));
                attempts.push(webpage_refusal_note(content_type.as_deref()));
                attempts.push("cleanup: staging removed — zero bytes kept".to_string());
            }
            // R9-3 named note: the DiskFull abort kept staging + journal
            // (resume-safe — the journal carries the exact on-disk
            // watermark; persisted inside the run path).
            if let DlError::DiskFull { free_bytes } = &e {
                attempts.push(format!(
                    "disk-full: {free_bytes} bytes free — at or below the low watermark; aborted before further writes, staging + journal kept for resume (watermark intact)"
                ));
            }
            return Err(e);
        }
    };
    disk_watch.drain_notes(&mut attempts);
    // An honest stop never masquerades as a finished download: the staging
    // file is preallocated, so size/SHA would pass with zero holes — the
    // journal stays and the caller resumes later (R2/R3 semantics).
    // stop-keep (R8-2) exception: the caller opted into FinalizePartial and
    // the stream was a single UNKNOWN-length one with bytes already on disk
    // — there is no length to verify against, so the partial IS the file.
    if stop.load(Ordering::SeqCst) {
        if opts.on_stop == OnStop::FinalizePartial
            && !accept_ranges
            && known_size == 0
            && bytes_total > 0
        {
            let final_path = never_overwrite(dest_dir, &name);
            fs::rename(&staged, &final_path)
                .map_err(|e| DlError::Fatal(format!("stop-keep finalize: {e}")))?;
            let _ = fs::remove_file(journal_path(&staged));
            attempts.push(
                "stop-keep: finalized partial stream as complete (no length — no SHA/size verification)"
                    .to_string(),
            );
            return Ok(DownloadReport {
                path: final_path,
                // No length was ever known ⇒ no SHA/size verification is
                // possible — the empty SHA names that honestly.
                sha256: String::new(),
                bytes: bytes_total,
                final_url: info.final_url.clone(),
                attempts,
                sidecar: sidecar_used,
                checksum_warning: None,
            });
        }
        return Err(DlError::Fatal(
            "stopped by request — staging and journal kept for resume".into(),
        ));
    }

    progress_cb(Progress {
        downloaded: bytes_total,
        total: known_size,
        bytes_per_sec: 0,
        connections_active: 0,
        done: true,
    });

    // ---- verify: size + SHA-256 (01-MASTER §2) ----
    let mut f = File::open(&staged).map_err(|e| DlError::Fatal(format!("reopen staging: {e}")))?;
    if known_size > 0 {
        let meta = f
            .metadata()
            .map_err(|e| DlError::Fatal(format!("stat: {e}")))?;
        if meta.len() != known_size {
            return Err(DlError::Fatal(format!(
                "size mismatch after assembly: staged {} expected {known_size}",
                meta.len()
            )));
        }
    }
    let mut hasher = Sha256::new();
    // R8-1: with no strong expected hash (no user hash AND no sidecar
    // adopted), the MD5 of the assembled bytes is computed in the SAME read
    // pass for the checksum-header cross-check below (soft state).
    let mut md5_hasher = expected.is_none().then(crate::md5::Md5::new);
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| DlError::Fatal(format!("hash read: {e}")))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        if let Some(m) = md5_hasher.as_mut() {
            m.update(&buf[..n]);
        }
    }
    let actual = hex::encode(hasher.finalize());
    if let Some(expected_hash) = &expected {
        if !actual.eq_ignore_ascii_case(expected_hash) {
            if let Some(src) = &sidecar_used {
                // The hash came from a sidecar — name the source honestly.
                // HashMismatch stays reserved for user-supplied hashes so
                // callers can tell the two origins apart.
                return Err(DlError::Fatal(format!(
                    "sidecar sha mismatch (source {src}): expected {expected_hash}, got {actual}"
                )));
            }
            return Err(DlError::HashMismatch {
                expected: expected_hash.clone(),
                actual,
            });
        }
    }

    // ---- R8-1 header checksum cross-check (soft, never a failure) ----
    // Every md5 payload the probe received is compared against the computed
    // MD5. Match → a "matched" trail line and silence. Mismatch → the
    // download still completes; ChecksumNotice names the doubt (MDM
    // behavior — a lying header must not eat the user's bytes).
    let mut checksum_warning: Option<ChecksumNotice> = None;
    if let Some(md5) = md5_hasher {
        let computed_bytes = md5.finalize();
        let computed_b64 = b64_encode(&computed_bytes);
        for (source, received) in [
            ("content-md5", info.content_md5_b64.as_deref()),
            ("x-goog-hash", info.content_goog_md5_b64.as_deref()),
            ("digest", info.content_digest_md5_b64.as_deref()),
        ] {
            let Some(received) = received else {
                continue;
            };
            match b64_decode(received) {
                Some(d) if d == computed_bytes.as_slice() => {
                    attempts.push(format!("server checksum header: {source} → matched"));
                }
                Some(_) => {
                    attempts.push(format!("server checksum header: {source} → warning"));
                    if checksum_warning.is_none() {
                        checksum_warning = Some(ChecksumNotice {
                            source: source.to_string(),
                            expected: received.to_string(),
                            actual: computed_b64.clone(),
                        });
                    }
                }
                None => {
                    // An undecodable payload cannot be compared — named,
                    // never treated as a mismatch.
                    attempts.push(format!(
                        "server checksum header: {source} → undecodable base64 (not verified)"
                    ));
                }
            }
        }
    }

    // ---- finalize: never overwrite → numbered name; drop journal ----
    let final_path = never_overwrite(dest_dir, &name);
    fs::rename(&staged, &final_path).map_err(|e| DlError::Fatal(format!("finalize: {e}")))?;
    let _ = fs::remove_file(journal_path(&staged));
    // A clean completion heals the learned cap (+1, capped back at MAX).
    if let Some(l) = &limiter {
        if let Some(h) = host_of(&info.final_url) {
            l.record_success(&h);
        }
    }
    Ok(DownloadReport {
        path: final_path,
        sha256: actual,
        bytes: bytes_total,
        final_url: info.final_url.clone(),
        attempts,
        sidecar: sidecar_used,
        checksum_warning,
    })
}

// ---------------------------------------------------------------------------
// cycle-3 additions: mirrors failover (D14-5), HTTP Digest auth
// (RFC 2617/7616), learned per-host limits (§7-4.1), sidecar checksum
// auto-detection (H-4). Additive only — the segmented/single-stream/watermark/
// journal logic above is untouched except the extra `creds` parameter.
// ---------------------------------------------------------------------------

/// Classified probe failure driving the mirrors-failover decision (D14-5).
enum ProbeFailure {
    /// Transport-level failure (connection refused / timeout / DNS) —
    /// failover-eligible.
    Transport(String),
    /// Transient HTTP verdict AFTER the retry ladder (429/408/5xx) —
    /// failover-eligible. The detail already names the HTTP code.
    AfterLadder { detail: String },
    /// The server answered with a real 4xx — a REAL answer; the primary's
    /// real answer is respected and never fails over.
    RealAnswer { code: u16 },
    /// A named decision (digest-credentials refusals, named fallback failure).
    Fatal(DlError),
}

/// Non-auth-specific request outcome for the auth-aware call helper.
enum CallFailure {
    Transport(String),
    Status(u16),
    Fatal(DlError),
}

/// Classified probe: the SAME ladder as [`Downloader::probe`] (which stays
/// byte-identical for direct callers), extended additively with (a) the
/// 401-Digest single-retry decision, (b) a failover classification of the
/// final verdict, and (c) the per-host throttle hook on 429/503. 408 joins
/// the transient ladder here per the failover contract ("408 and 429 also
/// trigger failover"); 403 exhausts the ladder but classifies as a REAL
/// answer (no failover).
fn probe_classified(
    url: &str,
    retries: u32,
    auth: Option<&DigestCreds>,
    limiter: Option<&HostLimiter>,
    proxy: Option<&ureq::Proxy>,
) -> Result<ProbeInfo, ProbeFailure> {
    let attempts = retries.clamp(1, 8);
    // R9-7: with a proxy, ALL probe requests ride the proxied agent — the
    // probe sees the same route as the download (consistency law). None =
    // the global default agent exactly as before (zero behavior change).
    let proxied = proxy.map(|p| ureq::AgentBuilder::new().proxy(p.clone()).build());
    let head_of = |u: &str| match &proxied {
        Some(a) => a.head(u),
        None => ureq::head(u),
    };
    let get_of = |u: &str| match &proxied {
        Some(a) => a.get(u),
        None => ureq::get(u),
    };
    let mut last: Option<(u16, String)> = None;
    for i in 0..attempts {
        match head_of(url).timeout(Duration::from_secs(30)).call() {
            Ok(r) => return Ok(probe_from_response(url, r, None)),
            Err(ureq::Error::Status(401, r)) => {
                if r.header("WWW-Authenticate")
                    .is_some_and(is_digest_challenge)
                {
                    return probe_digest_401(url, "HEAD", r, auth, proxied.as_ref());
                }
                // Basic-only / unknown scheme — Basic auth is NOT implemented
                // this round (named in DlError::CredentialsRequired docs).
                // A non-Digest 401 is a real answer, no ladder.
                return Err(ProbeFailure::RealAnswer { code: 401 });
            }
            Err(ureq::Error::Status(code, _r)) if code == 405 || code == 501 => {
                // HEAD blocked → GET bytes=0-0 (honest named fallback, R-7)
                let r2 = match http_call_authed(
                    &|| {
                        get_of(url)
                            .set("Range", "bytes=0-0")
                            .timeout(Duration::from_secs(30))
                    },
                    "GET",
                    url,
                    auth,
                ) {
                    Ok(r) => r,
                    Err(CallFailure::Fatal(e)) => return Err(ProbeFailure::Fatal(e)),
                    Err(CallFailure::Transport(m)) => {
                        let m = format!("HEAD blocked ({code}) and GET-range probe failed: {m}");
                        note_reset_soft_limit(limiter, url, &m);
                        return Err(ProbeFailure::Transport(m));
                    }
                    Err(CallFailure::Status(code2)) => {
                        return Err(ProbeFailure::RealAnswer { code: code2 })
                    }
                };
                let size_from_range = r2
                    .header("Content-Range")
                    .and_then(parse_content_range_total);
                let mut info = probe_from_response(url, r2, size_from_range);
                info.status = code; // remember the HEAD verdict honestly
                return Ok(info);
            }
            Err(ureq::Error::Status(code, r))
                if code == 429 || code == 403 || code == 408 || (500..600).contains(&code) =>
            {
                // Learned per-host discipline: a 429/503 opens the host backoff
                // (Retry-After honored, default 60s) and halves the learned cap.
                // SCOPE (deliberate, review-P F4): throttle LEARNING happens at
                // the probe stage; a 429/503 arriving mid-transfer (chunk GETs)
                // fails that chunk through the ladder but does not open a new
                // backoff — the contract's learning surface is the probe.
                // Mid-transfer learning is named backlog, not silent absence.
                if code == 429 || code == 503 {
                    if let Some(l) = limiter {
                        if let Some(h) = host_of(url) {
                            let ra = r.header("Retry-After").and_then(|v| v.trim().parse().ok());
                            l.record_throttle(&h, ra, now_secs());
                        }
                    }
                }
                last = Some((
                    code,
                    format!(
                        "HTTP {code} {}",
                        r.into_string()
                            .unwrap_or_default()
                            .chars()
                            .take(120)
                            .collect::<String>()
                    ),
                ));
                if i + 1 < attempts {
                    ladder_sleep(i as usize);
                }
            }
            Err(ureq::Error::Status(code, _r)) => {
                // any other 4xx is a REAL answer from this server — no ladder
                return Err(ProbeFailure::RealAnswer { code });
            }
            Err(e) => {
                // R9-7: with a proxy, a transport-level failure (no HTTP
                // status) is a failure to REACH the proxy — every TCP connect
                // of this probe targets the proxy. Named so the attempt trail
                // distinguishes it from origin failures; the classification
                // itself is unchanged (transport, failover-eligible, and the
                // ladder behavior of the caller stands).
                let m = format!(
                    "probe failed: {}",
                    proxy_unreachable(&e.to_string(), proxy.is_some())
                );
                note_reset_soft_limit(limiter, url, &m);
                return Err(ProbeFailure::Transport(m));
            }
        }
    }
    match last {
        Some((code, detail)) if code == 429 || code == 408 || (500..600).contains(&code) => {
            Err(ProbeFailure::AfterLadder { detail })
        }
        // 403 (and anything else that climbed the ladder) is a REAL answer.
        Some((code, _)) => {
            // R8-3 learned-host discipline: a 403 AFTER a previous success on this
            // host is the learned-protection signal — halve the cap (gated
            // inside record_forbidden on saw_success). A 403 with no prior
            // success may just be the link's own answer — nothing learned.
            // The failover classification itself is unchanged (real answer).
            if code == 403 {
                if let Some(l) = limiter {
                    if let Some(h) = host_of(url) {
                        l.record_forbidden(&h);
                    }
                }
            }
            Err(ProbeFailure::RealAnswer { code })
        }
        None => Err(ProbeFailure::Transport("probe failed".into())),
    }
}

/// R8-3 transport learning: a "reset" before any byte (connection reset by
/// peer) halves the learned cap for the host — a soft load signal with NO
/// backoff (the server accepted the handshake; there is nothing to wait
/// out). Any other transport error is a plain outage — nothing learned.
fn note_reset_soft_limit(limiter: Option<&HostLimiter>, url: &str, msg: &str) {
    if msg.to_ascii_lowercase().contains("reset") {
        if let Some(l) = limiter {
            if let Some(h) = host_of(url) {
                l.record_soft_limit(&h);
            }
        }
    }
}

/// The 401-Digest decision at probe level: without credentials → named
/// CredentialsRequired; with credentials → compute the Authorization response
/// from THIS challenge and retry the request ONCE; a second 401 →
/// DigestAuthFailed (RFC 7616 single-retry discipline, documented).
fn probe_digest_401(
    url: &str,
    method: &str,
    resp401: ureq::Response,
    auth: Option<&DigestCreds>,
    agent: Option<&ureq::Agent>,
) -> Result<ProbeInfo, ProbeFailure> {
    let Some(creds) = auth else {
        let realm = parse_digest_challenge(resp401.header("WWW-Authenticate").unwrap_or(""))
            .map(|c| c.realm)
            .unwrap_or_default();
        return Err(ProbeFailure::Fatal(DlError::CredentialsRequired {
            url: url.to_string(),
            realm,
        }));
    };
    let hdr = match build_digest_header_from(&resp401, method, &digest_uri(url), creds) {
        Ok(h) => h,
        Err(m) => return Err(ProbeFailure::Fatal(DlError::Fatal(m))),
    };
    // R9-7: the authenticated retry rides the same (possibly proxied) route.
    let retry = match agent {
        Some(a) => a.head(url),
        None => ureq::head(url),
    };
    match retry
        .set("Authorization", &hdr)
        .timeout(Duration::from_secs(30))
        .call()
    {
        Ok(r) => {
            let mut info = probe_from_response(url, r, None);
            // R8-1 contract: the authenticated 401-retry probe does not
            // advertise checksum headers — the fields stay None here.
            info.content_md5_b64 = None;
            info.content_goog_md5_b64 = None;
            info.content_digest_md5_b64 = None;
            Ok(info)
        }
        Err(ureq::Error::Status(401, _)) => Err(ProbeFailure::Fatal(DlError::DigestAuthFailed {
            url: url.to_string(),
        })),
        Err(ureq::Error::Status(code, _)) => Err(ProbeFailure::RealAnswer { code }),
        Err(e) => Err(ProbeFailure::Transport(format!("probe failed: {e}"))),
    }
}

/// Auth-aware request runner: fires `make()`, and on a 401 carrying a Digest
/// challenge computes the Authorization response and retries ONCE with the
/// header. Used by the HEAD-blocked GET-range fallback and the single stream.
fn http_call_authed(
    make: &dyn Fn() -> ureq::Request,
    method: &str,
    url: &str,
    auth: Option<&DigestCreds>,
) -> Result<ureq::Response, CallFailure> {
    match make().call() {
        Ok(r) => Ok(r),
        Err(ureq::Error::Status(401, r))
            if r.header("WWW-Authenticate")
                .is_some_and(is_digest_challenge) =>
        {
            let Some(creds) = auth else {
                let realm = parse_digest_challenge(r.header("WWW-Authenticate").unwrap_or(""))
                    .map(|c| c.realm)
                    .unwrap_or_default();
                return Err(CallFailure::Fatal(DlError::CredentialsRequired {
                    url: url.to_string(),
                    realm,
                }));
            };
            let hdr = build_digest_header_from(&r, method, &digest_uri(url), creds)
                .map_err(DlError::Fatal)
                .map_err(CallFailure::Fatal)?;
            match make().set("Authorization", &hdr).call() {
                Ok(r2) => Ok(r2),
                Err(ureq::Error::Status(401, _)) => {
                    Err(CallFailure::Fatal(DlError::DigestAuthFailed {
                        url: url.to_string(),
                    }))
                }
                Err(ureq::Error::Status(code, _)) => Err(CallFailure::Status(code)),
                Err(e) => Err(CallFailure::Transport(e.to_string())),
            }
        }
        Err(ureq::Error::Status(code, _)) => Err(CallFailure::Status(code)),
        Err(e) => Err(CallFailure::Transport(e.to_string())),
    }
}

/// HTTP Digest credentials (RFC 7616 §5). Both fields required.
#[derive(Clone)]
struct DigestCreds {
    username: String,
    password: String,
}

/// A parsed `WWW-Authenticate: Digest` challenge.
struct DigestChallenge {
    realm: String,
    nonce: String,
    opaque: Option<String>,
    /// The server's qop option list (e.g. "auth" or "auth,auth-int"), if sent.
    qop: Option<String>,
    /// Normalized uppercase: "MD5" (default when absent) or "SHA-256".
    algorithm: String,
}

/// One authorized request per challenge response — nc stays "00000001" (each
/// request on this client's path is challenged fresh; documented
/// simplification, no nonce-count tracking across requests).
const DIGEST_NC: &str = "00000001";

fn is_digest_challenge(header_value: &str) -> bool {
    header_value
        .trim_start()
        .get(..6)
        .is_some_and(|p| p.eq_ignore_ascii_case("digest"))
}

/// Parse the parameter list after the "Digest" scheme token. Quoted values
/// may contain commas (qop lists) — a tiny quote-aware splitter.
fn parse_digest_challenge(header: &str) -> Option<DigestChallenge> {
    let lower = header.to_ascii_lowercase();
    let pos = lower.find("digest")?;
    let rest = &header[pos + "digest".len()..];
    let mut realm = None;
    let mut nonce = None;
    let mut opaque = None;
    let mut qop = None;
    let mut algorithm = "MD5".to_string(); // absent algorithm = MD5 (RFC 7616 §5)
    for (k, v) in split_challenge_pairs(rest) {
        match k.to_ascii_lowercase().as_str() {
            "realm" => realm = Some(v),
            "nonce" => nonce = Some(v),
            "opaque" => opaque = Some(v),
            "qop" => qop = Some(v),
            "algorithm" => algorithm = v.to_ascii_uppercase(),
            _ => {}
        }
    }
    Some(DigestChallenge {
        realm: realm?,
        nonce: nonce?,
        opaque,
        qop,
        algorithm,
    })
}

/// Quote-aware `k=v, k="v v"` splitter for challenge/authorization params.
fn split_challenge_pairs(rest: &str) -> Vec<(String, String)> {
    let mut raw = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for c in rest.chars() {
        match c {
            '"' => {
                in_quotes = !in_quotes;
                cur.push(c);
            }
            ',' if !in_quotes => {
                raw.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    raw.push(cur);
    raw.into_iter()
        .filter_map(|pair| {
            let (k, v) = pair.split_once('=')?;
            Some((k.trim().to_string(), unquote(v)))
        })
        .collect()
}

/// Strip surrounding quotes and unescape `\"` / `\\` (RFC 7616 quoted-string).
fn unquote(v: &str) -> String {
    let v = v.trim();
    let inner = v
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(v);
    let mut out = String::with_capacity(inner.len());
    let mut esc = false;
    for c in inner.chars() {
        if esc {
            out.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else {
            out.push(c);
        }
    }
    out
}

/// H() per the negotiated algorithm: MD5 (default, in-house RFC 1321 module)
/// or SHA-256 (RFC 7616 §5). The `-sess` variants are out of scope this round
/// (named honestly in the error — never silently downgraded).
fn digest_hash(algorithm: &str, data: &str) -> Result<String, String> {
    match algorithm {
        "MD5" => Ok(crate::md5::digest_hex(data.as_bytes())),
        "SHA-256" => {
            let mut h = Sha256::new();
            h.update(data.as_bytes());
            Ok(hex::encode(h.finalize()))
        }
        other => Err(format!(
            "digest algorithm {other:?} is not supported (implemented: MD5, SHA-256)"
        )),
    }
}

fn build_digest_header_from(
    resp: &ureq::Response,
    method: &str,
    uri: &str,
    creds: &DigestCreds,
) -> Result<String, String> {
    let header = resp.header("WWW-Authenticate").unwrap_or("");
    let ch = parse_digest_challenge(header)
        .ok_or_else(|| "no parsable Digest challenge in WWW-Authenticate".to_string())?;
    build_digest_header(&ch, method, uri, creds)
}

fn build_digest_header(
    ch: &DigestChallenge,
    method: &str,
    uri: &str,
    creds: &DigestCreds,
) -> Result<String, String> {
    let ha1 = digest_hash(
        &ch.algorithm,
        &format!("{}:{}:{}", creds.username, ch.realm, creds.password),
    )?;
    let ha2 = digest_hash(&ch.algorithm, &format!("{method}:{uri}"))?;
    // qop selection: prefer "auth" when offered (RFC 2617/7616). ABSENT qop =
    // legacy RFC 2069 response H(HA1:nonce:HA2) — kept deliberately for older
    // servers, documented here.
    let qop_offered = ch
        .qop
        .as_deref()
        .map(|q| q.split(',').any(|t| t.trim().eq_ignore_ascii_case("auth")));
    let (response, cnonce) = match qop_offered {
        Some(true) => {
            let cnonce = random_hex_cnonce();
            let r = digest_hash(
                &ch.algorithm,
                &format!("{ha1}:{}:{DIGEST_NC}:{cnonce}:auth:{ha2}", ch.nonce),
            )?;
            (r, Some(cnonce))
        }
        Some(false) => return Err(
            "the server's Digest qop options do not include \"auth\" (auth-int is out of scope)"
                .to_string(),
        ),
        None => (
            digest_hash(&ch.algorithm, &format!("{ha1}:{}:{ha2}", ch.nonce))?,
            None,
        ),
    };
    let mut parts = vec![
        format!("username=\"{}\"", quote_digest_value(&creds.username)),
        format!("realm=\"{}\"", quote_digest_value(&ch.realm)),
        format!("nonce=\"{}\"", quote_digest_value(&ch.nonce)),
        format!("uri=\"{uri}\""),
        format!("algorithm={}", ch.algorithm),
        format!("response=\"{response}\""),
    ];
    if let Some(cnonce) = cnonce {
        parts.push("qop=\"auth\"".to_string());
        parts.push(format!("nc=\"{DIGEST_NC}\""));
        parts.push(format!("cnonce=\"{cnonce}\""));
    }
    if let Some(op) = &ch.opaque {
        parts.push(format!("opaque=\"{}\"", quote_digest_value(op)));
    }
    Ok(format!("Digest {}", parts.join(", ")))
}

/// RFC 7616 §3.4.2: escape `"` and `\` inside quoted-string directives.
fn quote_digest_value(v: &str) -> String {
    v.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Random client nonce — 16 random bytes as lowercase hex (the `rand` crate
/// the workspace already ships; no new dependency).
fn random_hex_cnonce() -> String {
    use rand::RngCore;
    let mut b = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The `uri` directive: the request-target path (+query) of the URL
/// (RFC 7616 §3.4 — the absolute-path form).
fn digest_uri(url: &str) -> String {
    let after_scheme = url.split("://").nth(1).unwrap_or(url);
    match after_scheme.split_once('/') {
        Some((_, path)) => format!("/{path}"),
        None => "/".to_string(),
    }
}

/// host[:port] of a URL — the per-host key for the limiter.
fn host_of(url: &str) -> Option<String> {
    let after_scheme = url.split("://").nth(1)?;
    let authority = after_scheme.split(['/', '?', '#']).next()?;
    if authority.is_empty() {
        None
    } else {
        Some(authority.to_string())
    }
}

/// Default per-host backoff when a 429/503 arrives without Retry-After (§7-4.1).
const DEFAULT_THROTTLE_BACKOFF_SECS: u64 = 60;

/// Learned per-host discipline (contract §7-4.1): a 429/503 with Retry-After
/// (or without — default 60s) opens a per-host backoff; meanwhile the learned
/// connection cap for that host drops (halve, floor 1). Probes/gets to a host
/// under active backoff fail fast with a named error — honest, no waiting.
/// IN-PROCESS ONLY (not persisted): the discipline is session-local state and
/// a restart starts clean — documented, not an omission.
pub struct HostLimiter {
    hosts: Mutex<std::collections::HashMap<String, HostDiscipline>>,
}

#[derive(Clone, Copy)]
struct HostDiscipline {
    /// Unix seconds until which the host is under backoff (0 = none).
    backoff_until: u64,
    /// Learned connection cap: usize::MAX (never throttled), halves per
    /// throttle (floor 1), recovers +1 per clean success (capped at MAX).
    cap: usize,
    /// R8-3: the host completed at least one transfer in this process — a
    /// later 403 then means learned protection, not a dead link.
    saw_success: bool,
}

impl Default for HostLimiter {
    fn default() -> Self {
        Self::new()
    }
}

impl HostLimiter {
    pub fn new() -> Self {
        HostLimiter {
            hosts: Mutex::new(std::collections::HashMap::new()),
        }
    }

    /// Fast-fail gate: `Err` names "host backoff active … retry after Ns".
    pub fn can_probe(&self, host: &str, now_unix: u64) -> Result<(), String> {
        let g = self.hosts.lock().unwrap();
        match g.get(host) {
            Some(d) if now_unix < d.backoff_until => Err(format!(
                "host backoff active ({host}) — retry after {}s",
                d.backoff_until - now_unix
            )),
            _ => Ok(()),
        }
    }

    /// Open/extend the host backoff and halve the learned cap (floor 1).
    pub fn record_throttle(&self, host: &str, retry_after_secs: Option<u64>, now_unix: u64) {
        let mut g = self.hosts.lock().unwrap();
        let d = g.entry(host.to_string()).or_insert(HostDiscipline {
            backoff_until: 0,
            cap: usize::MAX,
            saw_success: false,
        });
        let wait = retry_after_secs.unwrap_or(DEFAULT_THROTTLE_BACKOFF_SECS);
        d.backoff_until = d.backoff_until.max(now_unix.saturating_add(wait));
        d.cap = (d.cap / 2).max(1);
    }

    /// The learned connection cap for `host` (starts usize::MAX).
    pub fn learned_cap(&self, host: &str) -> usize {
        self.hosts
            .lock()
            .unwrap()
            .get(host)
            .map(|d| d.cap)
            .unwrap_or(usize::MAX)
    }

    /// A clean completion heals the cap (+1; saturating — MAX is the ceiling)
    /// and marks the host as having SERVED BYTES (R8-3 saw_success): a later
    /// 403 on this host is then learned protection, not a dead link.
    /// Backoff expiry is purely time-based — success never shortens it.
    pub fn record_success(&self, host: &str) {
        let mut g = self.hosts.lock().unwrap();
        let d = g.entry(host.to_string()).or_insert(HostDiscipline {
            backoff_until: 0,
            cap: usize::MAX,
            saw_success: false,
        });
        d.cap = d.cap.saturating_add(1);
        d.saw_success = true;
    }

    /// R8-3: a 403 AFTER a previous success on the same host — the server
    /// started refusing a host that served bytes before (learned protection,
    /// learned style). Halve the cap (floor 1). A 403 with NO prior success is
    /// respected as the link's own answer — nothing learned, cap untouched.
    pub fn record_forbidden(&self, host: &str) {
        let mut g = self.hosts.lock().unwrap();
        let d = g.entry(host.to_string()).or_insert(HostDiscipline {
            backoff_until: 0,
            cap: usize::MAX,
            saw_success: false,
        });
        if d.saw_success {
            d.cap = (d.cap / 2).max(1);
        }
    }

    /// R8-3: a connection reset BEFORE any byte — the server accepted the
    /// handshake then dropped it: a soft load signal. Halve the cap (floor 1)
    /// ALWAYS, never a backoff (nothing to wait out — retry soon).
    pub fn record_soft_limit(&self, host: &str) {
        let mut g = self.hosts.lock().unwrap();
        let d = g.entry(host.to_string()).or_insert(HostDiscipline {
            backoff_until: 0,
            cap: usize::MAX,
            saw_success: false,
        });
        d.cap = (d.cap / 2).max(1);
    }

    /// Bootstrap/restore a learned cap (session restore and tests).
    pub fn seed_cap(&self, host: &str, cap: usize) {
        let mut g = self.hosts.lock().unwrap();
        g.entry(host.to_string())
            .or_insert(HostDiscipline {
                backoff_until: 0,
                cap: usize::MAX,
                saw_success: false,
            })
            .cap = cap;
    }
}

/// Sidecar resolution outcome (H-4). A miss is a NAMED INFO, never a blocker.
enum SidecarOutcome {
    /// (64-hex digest, source URL that provided it)
    Found(String, String),
    /// Honest note for the attempt trail — the download proceeds WITHOUT an
    /// expected hash.
    Missed(String),
}

enum SidecarFetch {
    Text(String),
    NotFound,
    Failed(String),
}

/// Small-timeout (10s) GET for sidecar documents; failover is NOT applied to
/// sidecars (they are best-effort companions of the winning URL). The body
/// read is bounded too (10s deadline + 64KB cap): a server that answers the
/// sidecar path with a huge body burns seconds, not the whole download —
/// and a real .sha256/SHA256SUMS document is tiny.
fn sidecar_fetch_text(url: &str, proxy: Option<&ureq::Proxy>) -> SidecarFetch {
    const SIDECAR_TIMEOUT_SECS: u64 = 10;
    const SIDECAR_MAX_BYTES: usize = 64 * 1024;
    // R8 live-found (same family as the silent-stream pause defect): a sidecar
    // served from an EOF-less stream (no Content-Length, never closes) used to
    // pin the read until the whole 10s budget — delaying the download start.
    // A 1s read timeout bounds every silence; a REAL sidecar (Content-Length
    // or prompt EOF) is untouched.
    // R9-7: the sidecar is origin-host traffic — it rides the same proxied
    // route as the download (an origin reachable only through the proxy must
    // not lose its sidecar companion to a direct attempt).
    let agent = match proxy {
        Some(p) => ureq::AgentBuilder::new()
            .timeout_read(Duration::from_secs(1))
            .proxy(p.clone())
            .build(),
        None => ureq::AgentBuilder::new()
            .timeout_read(Duration::from_secs(1))
            .build(),
    };
    // NOTE: no Request-level .timeout here — in ureq 2.12 the overall deadline
    // REPLACES the socket read timeout on every read (DeadlineStream), which
    // would silence our 1s read timeout exactly when we need it. The 10s
    // budget is enforced by the loop guard below instead.
    let resp = match agent.get(url).call() {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) | Err(ureq::Error::Status(410, _)) => {
            return SidecarFetch::NotFound
        }
        Err(ureq::Error::Status(code, _)) => return SidecarFetch::Failed(format!("HTTP {code}")),
        Err(e) => return SidecarFetch::Failed(e.to_string()),
    };
    if resp.status() != 200 {
        return SidecarFetch::Failed(format!("HTTP {}", resp.status()));
    }
    let started = Instant::now();
    let mut reader = resp.into_reader();
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        if started.elapsed() >= Duration::from_secs(SIDECAR_TIMEOUT_SECS) {
            return SidecarFetch::Failed(
                "sidecar read exceeded the 10s budget (server too slow)".to_string(),
            );
        }
        if buf.len() > SIDECAR_MAX_BYTES {
            return SidecarFetch::Failed("sidecar body exceeded the 64KB sanity cap".to_string());
        }
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e)
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock =>
            {
                // A silent (EOF-less, no-length) sidecar: the bytes that DID
                // arrive within the budget are what we inspect — the download
                // must never wait on a server that will not close.
                let _ = buf.len();
                break;
            }
            Err(e) => return SidecarFetch::Failed(format!("sidecar read failed: {e}")),
        }
    }
    match String::from_utf8(buf) {
        Ok(t) => SidecarFetch::Text(t),
        Err(_) => SidecarFetch::Failed("sidecar body is not UTF-8".to_string()),
    }
}

/// Sidecar checksum auto-detection (H-4): with NO explicit user hash, try
/// `U + ".sha256"`; on 404 fall back to a `SHA256SUMS` document in U's
/// directory and pick the line whose filename field matches U's last segment.
/// The caller only invokes this when `opts.expected_sha256` is None — the
/// explicit user hash ALWAYS wins (documented precedence).
fn resolve_sidecar(url: &str, proxy: Option<&ureq::Proxy>) -> SidecarOutcome {
    let direct = format!("{url}.sha256");
    match sidecar_fetch_text(&direct, proxy) {
        SidecarFetch::Text(text) => {
            return match extract_sidecar_digest(&text) {
                Some(d) => SidecarOutcome::Found(d, direct),
                None => SidecarOutcome::Missed(format!(
                    "sidecar {direct} present but malformed (no 64-hex digest) — proceeding WITHOUT an expected hash"
                )),
            };
        }
        SidecarFetch::NotFound => {} // fall through to the SHA256SUMS document
        SidecarFetch::Failed(e) => {
            return SidecarOutcome::Missed(format!(
                "sidecar {direct} unfetchable ({e}) — proceeding WITHOUT an expected hash"
            ));
        }
    }
    let sums = match url.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/SHA256SUMS"),
        None => "SHA256SUMS".to_string(),
    };
    match sidecar_fetch_text(&sums, proxy) {
        SidecarFetch::Text(text) => {
            let name = file_name_from_url(url).unwrap_or_default();
            for line in text.lines() {
                // Canonical SHA256SUMS lines are "<64-hex>  <name>" (two
                // spaces; binary-mode is "<64-hex> *<name>"). Split on the
                // FIRST two-space run so filenames containing spaces still
                // match exactly (split_whitespace could not). (review-P F5)
                let Some((d, fname)) = line.split_once("  ") else {
                    continue;
                };
                let d = d.trim();
                let fname = fname.strip_prefix('*').unwrap_or(fname).trim_end();
                if d.len() == 64 && d.chars().all(|c| c.is_ascii_hexdigit()) && fname == name {
                    return SidecarOutcome::Found(d.to_ascii_lowercase(), sums);
                }
            }
            SidecarOutcome::Missed(format!(
                "sidecar {sums} carries no 64-hex line for {name:?} — proceeding WITHOUT an expected hash"
            ))
        }
        SidecarFetch::NotFound => SidecarOutcome::Missed(format!(
            "no sidecar for {url} (tried {direct} and {sums}) — proceeding WITHOUT an expected hash"
        )),
        SidecarFetch::Failed(e) => SidecarOutcome::Missed(format!(
            "sidecar {sums} unfetchable ({e}) — proceeding WITHOUT an expected hash"
        )),
    }
}

/// First whitespace token, if it is exactly 64 hex chars (normalized to
/// lowercase — the digest comparison is case-insensitive anyway). Covers the
/// `<digest>  <filename>` and bare-digest forms.
fn extract_sidecar_digest(text: &str) -> Option<String> {
    let tok = text.split_whitespace().next()?;
    let is_hex = tok.len() == 64 && tok.chars().all(|c| c.is_ascii_hexdigit());
    is_hex.then(|| tok.to_ascii_lowercase())
}

/// O-10 loss report — live partial-loss numbers for a PARTIALLY downloaded
/// item, computed straight from the staging journal on disk (no caches — a
/// stale snapshot would be a lie).
#[derive(Debug, Clone, Copy)]
pub struct LossReport {
    pub total_bytes: u64,
    pub have_bytes: u64,
    pub missing_bytes: u64,
    /// Number of segments whose contiguous watermark has not reached their
    /// end — the count of separate missing spans.
    pub missing_spans: u64,
}

/// Compute the loss report for the staging journal of `url` inside
/// `dest_dir`. Named error when no journal exists for the URL on disk (or
/// the journal is the refused legacy v1 shape). The caller passes the URL the
/// bytes actually come from (`final_url` after a failover — never the entry
/// URL: the journal is keyed by the winning URL's staging name).
pub fn loss_report_for_url(url: &str, dest_dir: &Path) -> Result<LossReport, String> {
    let name = file_name_from_url(url)
        .ok_or_else(|| format!("no journal: cannot derive a staging name from {url}"))?;
    loss_report_for_staging_base(&name, dest_dir)
}

/// LIVE-RUN L51 fix (R9): the journal is keyed by the DISK name — the item's
/// decided name (explicit /add name, sanitized) when one exists, else the
/// URL-derived name. Callers that know the item pass its name directly.
pub fn loss_report_for_staging_base(name: &str, dest_dir: &Path) -> Result<LossReport, String> {
    // The SAME staging-base law as the download path (a >255-byte name
    // stages under the shortened base — live-run L52 finding).
    let staged = dest_dir.join(format!("{}.a72part", staging_base_name(name)));
    let (j, _notes) = load_journal(&staged)
        .ok_or_else(|| format!("no partial journal: {name}.a72part.journal not found"))?;
    if j.version < 2 {
        return Err(
            "partial journal v1 (pre-watermark-guarantee) — refusing to report losses from the poisoned shape"
                .to_string(),
        );
    }
    let total = j.size;
    let have: u64 = j
        .segments
        .iter()
        .map(|s| s.pos.saturating_sub(s.start))
        .sum();
    let spans = j.segments.iter().filter(|s| s.pos <= s.end).count() as u64;
    Ok(LossReport {
        total_bytes: total,
        have_bytes: have,
        missing_bytes: total.saturating_sub(have),
        missing_spans: spans,
    })
}

const CHUNK: u64 = 256 * 1024;

#[allow(clippy::too_many_arguments)]
fn segmented_run(
    url: &str,
    size: u64,
    connections: usize,
    retries: u32,
    journal: &Option<Journal>,
    probe_etag: &Option<String>,
    probe_lm: &Option<String>,
    staged: &Path,
    file: File,
    speed: &Arc<SpeedWin>,
    active: &Arc<AtomicU64>,
    stop: &AtomicBool,
    pacer: Option<&Pacer>,
    creds: Option<&DigestCreds>,
    url_update: Option<&Arc<Mutex<Option<String>>>>,
    guard: Option<&PayloadGuard>,
    proxy: Option<&ureq::Proxy>,
    extras: &RequestExtras<'_>,
    progress_cb: &dyn Fn(Progress),
) -> Result<u64, DlError> {
    // The unique on-disk watermark: sum of every segment's contiguous pos.
    // This — not a fetch counter — is the honest progress number (L21, v2.10-R6).
    let watermark = |q: &[Segment]| q.iter().map(|s| s.pos.saturating_sub(s.start)).sum::<u64>();
    let (segments, _already): (Vec<Segment>, u64) = match journal {
        Some(j) => {
            let already: u64 = j
                .segments
                .iter()
                .map(|s| s.pos.saturating_sub(s.start))
                .sum();
            let segs: Vec<Segment> = j
                .segments
                .iter()
                .map(|s| Segment {
                    start: s.start,
                    end: s.end,
                    pos: s.pos,
                    claim: s.pos,
                    requeues: 0,
                    redo: Vec::new(),
                    done: Vec::new(),
                })
                .collect();
            (segs, already)
        }
        None => (plan_segments(size, connections), 0),
    };

    // Identity = the probe's (current) values; the journal mirrors them.
    let etag = probe_etag.clone();
    let last_mod = probe_lm.clone();
    // R8-4: the CURRENT request URL — seeded from `url` and refreshed from
    // the caller's update channel at the head of every loop. Workers re-read
    // it per claim and the journal is written with it, so a mid-flight swap
    // never leaves a stale journal url behind (that would fabricate an
    // identity mismatch on the next resume). The channel slot is drained to
    // None on take (one swap per delivered value); the optional AtomicU64
    // counter just records how often that happened.
    let live_url = Arc::new(Mutex::new(url.to_string()));
    let url_swaps = AtomicU64::new(0);
    let take_url_update = || {
        if let Some(ch) = url_update {
            if let Some(new) = ch.lock().unwrap().take() {
                *live_url.lock().unwrap() = new;
                url_swaps.fetch_add(1, Ordering::SeqCst);
            }
        }
    };
    let segments = Arc::new(Mutex::new(segments));
    let file = Arc::new(Mutex::new(file));
    let budget = retries.max(1) * 2; // requeue budget per segment
                                     // R9-2: a web-page refusal aborts every worker promptly (no new claims).
    let refused = Arc::new(AtomicBool::new(false));

    let workers = connections.min(segments.lock().unwrap().len()).max(1);
    let mut last_tick = Instant::now();
    let mut last_journal = Instant::now();
    // R9-11 cadence state for the checkpoint syncs (see the journal loop).
    let mut fsync_cadence = SyncCadence::new();
    // R9-7: with a proxy, every chunk GET rides the proxied agent (built
    // once per download, shared across the workers — ureq::Agent is
    // Send + Sync). None = the global default agent, exactly as before.
    let proxied = proxy.map(|p| ureq::AgentBuilder::new().proxy(p.clone()).build());
    let agent_ref = proxied.as_ref();

    std::thread::scope(|scope| -> Result<u64, DlError> {
        let mut handles = Vec::new();
        for _ in 0..workers {
            let segments = Arc::clone(&segments);
            let file = Arc::clone(&file);
            let speed = Arc::clone(speed);
            let active = Arc::clone(active);
            let refused_w = Arc::clone(&refused);
            let live_url_w = Arc::clone(&live_url);
            let etag_c = etag.clone();
            let last_mod_c = last_mod.clone();
            handles.push(scope.spawn(move || -> Result<(), String> {
                loop {
                    if stop.load(Ordering::SeqCst) || refused_w.load(Ordering::SeqCst) {
                        return Ok(());
                    }
                    // R8-4: a mid-flight URL swap is drained BEFORE claiming,
                    // so the next fetch (and the journal) uses the new URL.
                    take_url_update();
                    let cur_url = live_url_w.lock().unwrap().clone();
                    // Claim work: re-queued (failed) chunks come first — LIFO,
                    // the freshest failure retries soonest. The claim pointer
                    // itself NEVER rewinds (the old claim-rollback re-fetched
                    // ranges other workers had completed and double-counted
                    // them — the live 100MB run displayed 102.0%); pos advances
                    // only after the bytes are on disk, contiguously.
                    let (c_start, c_end) = {
                        let mut q = segments.lock().unwrap();
                        let mut from_redo: Option<(u64, u64)> = None;
                        for s in q.iter_mut() {
                            if let Some(r) = s.redo.pop() {
                                from_redo = Some(r);
                                break;
                            }
                        }
                        if let Some((cs, ce)) = from_redo {
                            (cs, ce)
                        } else {
                            let seg = match q.iter_mut().find(|s| s.claim <= s.end) {
                                Some(s) => s,
                                None => return Ok(()), // queue drained
                            };
                            let remaining = seg.end.saturating_sub(seg.claim).saturating_add(1);
                            let take = CHUNK.min(remaining);
                            let cs = seg.claim;
                            let ce = cs.saturating_add(take) - 1;
                            seg.claim = ce.saturating_add(1);
                            (cs, ce)
                        }
                    };
                    active.fetch_add(1, Ordering::SeqCst);
                    let ctx = ChunkCtx {
                        url: &cur_url,
                        accept_ranges: true,
                        etag: &etag_c,
                        last_modified: &last_mod_c,
                        file: &file,
                        speed: &speed,
                        stop,
                        pacer,
                        creds,
                        guard,
                        agent: agent_ref,
                        extras,
                    };
                    let res = fetch_chunk(&ctx, c_start, c_end);
                    match res {
                        Ok(_) => {
                            let mut q = segments.lock().unwrap();
                            if let Some(s) = q
                                .iter_mut()
                                .find(|s| c_start >= s.start && c_start <= s.end)
                            {
                                // Fold into the CONTIGUOUS watermark: pos may
                                // never jump past a hole — a journal saved with a
                                // hole behind the watermark made resume skip the
                                // hole and assemble corrupt bytes (v2.10-R6 red).
                                s.done.push((c_start, c_end.saturating_add(1)));
                                loop {
                                    let i = s.done.iter().position(|r| r.0 == s.pos);
                                    match i {
                                        Some(i) => s.pos = s.done.remove(i).1,
                                        None => break,
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            // R9-2: a web-page refusal is a PERMANENT named
                            // verdict — the answer can never change on retry,
                            // so the chunk must NOT requeue through the redo
                            // ladder; abort the whole run now and let the
                            // join below re-raise the named error.
                            if e.starts_with(WEBPAGE_REFUSAL_PREFIX) {
                                refused_w.store(true, Ordering::SeqCst);
                                return Err(e);
                            }
                            // R9-3: a DiskFull verdict is equally permanent
                            // (re-requesting cannot free disk) — same
                            // discipline: no requeue, abort the whole run.
                            if e.starts_with(DISK_FULL_PREFIX) {
                                refused_w.store(true, Ordering::SeqCst);
                                return Err(e);
                            }
                            // The broken range requeues itself into the redo
                            // list — ONLY this range restarts; the claim pointer
                            // stays put so completed ranges are never re-fetched
                            // (STAGE 10-1, sharpened by the live L21 catch).
                            let mut q = segments.lock().unwrap();
                            let seg = q
                                .iter_mut()
                                .find(|s| c_start >= s.start && c_start <= s.end);
                            let mut attempt: u32 = 0;
                            let exhausted = match seg {
                                Some(s) => {
                                    s.requeues += 1;
                                    attempt = s.requeues;
                                    s.redo.push((c_start, c_end));
                                    s.requeues > budget
                                }
                                None => true,
                            };
                            drop(q);
                            active.fetch_sub(1, Ordering::SeqCst);
                            if exhausted {
                                return Err(e);
                            }
                            ladder_sleep_stoppable((attempt as usize).min(5), stop);
                            continue;
                        }
                    }
                    active.fetch_sub(1, Ordering::SeqCst);
                }
            }));
        }

        // ---- progress + journal loop (25ms batch cadence) ----
        loop {
            if stop.load(Ordering::SeqCst) || refused.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(BATCH_FLUSH_MS));
            let now = Instant::now();
            if now - last_tick >= Duration::from_millis(500) {
                let downloaded = watermark(&segments.lock().unwrap());
                progress_cb(Progress {
                    downloaded,
                    total: size,
                    bytes_per_sec: speed.rate(),
                    connections_active: active.load(Ordering::SeqCst) as usize,
                    done: false,
                });
                last_tick = now;
            }
            if now - last_journal >= Duration::from_secs(2) {
                let j = Journal {
                    url: live_url.lock().unwrap().clone(),
                    etag: etag.clone(),
                    last_modified: last_mod.clone(),
                    size,
                    segments: segments.lock().unwrap().clone(),
                    version: 2,
                };
                // R9-11 ordering invariant: the journal must NEVER claim
                // bytes that are not on disk — durable sync of the staged
                // file BEFORE the persist. The sync rides the checkpoint
                // cadence (saves are ≥2s apart, within the 1s / 8 MiB
                // budget; the first save with nothing written skips the
                // sync honestly — it claims zero bytes).
                let wm: u64 = j
                    .segments
                    .iter()
                    .map(|s| s.pos.saturating_sub(s.start))
                    .sum();
                // R9-11 invariant (review D6): EVERY journal persist is
                // preceded by a durable data sync — the journal must never
                // claim bytes that are not on disk. The cadence caps only
                // the EXTRA mid-loop syncs, never this mandatory one.
                let _ = file.lock().unwrap().sync_data();
                fsync_cadence.mark(wm);
                let _ = save_journal(staged, &j);
                last_journal = now;
            }
            let finished = segments.lock().unwrap().iter().all(|s| s.pos > s.end);
            if finished {
                break;
            }
            // Workers all dead without finishing → their errors surface below
            // (budget-exhausted abort; the journal is persisted for resume).
            if handles.iter().all(|h| h.is_finished()) {
                std::thread::sleep(Duration::from_millis(50));
                let still_unfinished = segments.lock().unwrap().iter().any(|s| s.pos <= s.end);
                if still_unfinished {
                    break;
                }
            }
        }

        let mut errs = Vec::new();
        for h in handles {
            match h.join() {
                Ok(Ok(())) => {}
                Ok(Err(e)) => errs.push(e),
                Err(_) => errs.push("worker panicked".into()),
            }
        }
        if !errs.is_empty() {
            // R9-2: a refusal re-raises NAMED (no journal saved, no retries —
            // download_with_report performs the named staging cleanup).
            if let Some(e) = errs.iter().find(|e| e.starts_with(WEBPAGE_REFUSAL_PREFIX)) {
                let ct = &e[WEBPAGE_REFUSAL_PREFIX.len()..];
                return Err(DlError::WebPageInsteadOfFile {
                    content_type: if ct.is_empty() {
                        None
                    } else {
                        Some(ct.to_string())
                    },
                });
            }
            // R9-3: a DiskFull abort re-raises NAMED and RESUME-SAFE — the
            // journal is persisted here with the exact on-disk watermark
            // (segments' pos) and the staging part stays; a resume continues
            // from the watermark when disk space frees up.
            if let Some(e) = errs.iter().find(|e| e.starts_with(DISK_FULL_PREFIX)) {
                let free = e[DISK_FULL_PREFIX.len()..].parse::<u64>().unwrap_or(0);
                let j = Journal {
                    url: live_url.lock().unwrap().clone(),
                    etag,
                    last_modified: last_mod,
                    size,
                    segments: segments.lock().unwrap().clone(),
                    version: 2,
                };
                // R9-11 terminal checkpoint: ONE final durable sync before
                // the resume journal persists — the cadence cap does not
                // apply at a terminal boundary (the journal must never claim
                // bytes that are not on disk, even at the tail).
                let _ = file.lock().unwrap().sync_data();
                let _ = save_journal(staged, &j);
                return Err(DlError::DiskFull { free_bytes: free });
            }
            let j = Journal {
                url: live_url.lock().unwrap().clone(),
                etag,
                last_modified: last_mod,
                size,
                segments: segments.lock().unwrap().clone(),
                version: 2,
            };
            // R9-11 terminal checkpoint (see above): final durable sync
            // before the resume journal persists.
            let _ = file.lock().unwrap().sync_data();
            let _ = save_journal(staged, &j);
            return Err(DlError::RetriesExhausted(errs[0].clone()));
        }
        // The happy path drains any still-queued swap too (kept coherent —
        // the value cannot change the finished download, only bookkeeping).
        take_url_update();
        Ok(watermark(&segments.lock().unwrap()))
    })
}

#[allow(clippy::too_many_arguments)]
fn single_stream_run(
    url: &str,
    file: File,
    speed: &Arc<SpeedWin>,
    written: &Arc<AtomicU64>,
    active: &Arc<AtomicU64>,
    stop: &AtomicBool,
    pacer: Option<&Pacer>,
    creds: Option<&DigestCreds>,
    url_update: Option<&Arc<Mutex<Option<String>>>>,
    guard: Option<&PayloadGuard>,
    proxy: Option<&ureq::Proxy>,
    extras: &RequestExtras<'_>,
    progress_cb: &dyn Fn(Progress),
) -> Result<u64, DlError> {
    // R8-4: a queued URL swap is honored ONCE, before the opening GET —
    // the stream itself is never re-requested, so a mid-stream swap would
    // tear the body in two; before GET is the only honest seam.
    let mut url = url.to_string();
    if let Some(ch) = url_update {
        if let Some(new) = ch.lock().unwrap().take() {
            url = new;
        }
    }
    // R8 live-found defect fix (L49, red/green in engine_http): a SILENT
    // stream (server stalls without closing) blocked the reader up to the 300s
    // timeout and pause could not reach the worker. A 1s read timeout turns
    // every silent second into a stop-flag check; an ACTIVE stream is untouched
    // (reads return as data arrives — the timeout only bounds silence).
    // R9-7: the opening GET rides the same (possibly proxied) route as the
    // probe and the rest of the download.
    let agent = match proxy {
        Some(p) => ureq::AgentBuilder::new()
            .timeout_read(Duration::from_secs(1))
            .proxy(p.clone())
            .build(),
        None => ureq::AgentBuilder::new()
            .timeout_read(Duration::from_secs(1))
            .build(),
    };
    // Same ureq law as the sidecar fetch: no Request-level .timeout — the
    // overall deadline would replace the 1s socket read timeout on every read
    // and re-introduce the silent-stream pause hang (L49). Transport errors
    // still surface from reads immediately; a stalled download is bounded by
    // the stop flag (pause) rather than a wall-clock cap.
    // R9-1: the extras (custom headers + cookie merge scoped to the CURRENT
    // url — a queued swap is honored above) ride the opening GET, and the
    // digest-retry request built from the same make() closure.
    let resp = http_call_authed(
        &|| {
            apply_request_extras(
                agent.get(&url),
                extras.headers,
                extras.cookies,
                extras.jar,
                &url,
            )
        },
        "GET",
        &url,
        creds,
    );
    // R9-2: capture the response's own Content-Type before into_reader moves
    // `resp` — the guard falls back to the probe's when the GET omits it.
    let (status, resp_ct, mut reader) = match resp {
        Ok(r) => {
            // R9-1: absorb every Set-Cookie this response carried into the
            // shared jar (in memory; values never leave the jar struct).
            absorb_set_cookies(&r, &url, extras.jar);
            (
                r.status(),
                r.header("Content-Type").map(|v| v.to_string()),
                r.into_reader(),
            )
        }
        Err(CallFailure::Status(code)) => {
            return Err(DlError::Fatal(format!("single-stream GET: HTTP {code}")));
        }
        Err(CallFailure::Transport(e)) => {
            // R9-7: with a proxy, a transport failure on the opening GET is
            // a failure to reach the proxy (named, distinct from origin
            // failures — see [`proxy_unreachable`]).
            return Err(DlError::Fatal(format!(
                "single-stream GET: {}",
                proxy_unreachable(&e, proxy.is_some())
            )));
        }
        Err(CallFailure::Fatal(e)) => return Err(e),
    };
    if status != 200 {
        return Err(DlError::Fatal(format!(
            "single-stream GET: unexpected status {status}"
        )));
    }
    // R9-2 header verdict: a decisive HTML content-type refuses BEFORE any
    // byte is read or written (zero bytes on the stream path by construction).
    if let Some(g) = guard {
        if g.active {
            let ct = resp_ct.clone().or_else(|| g.probe_ct.clone());
            if classify_payload(ct.as_deref(), &[]) == PayloadClass::WebPage {
                return Err(DlError::WebPageInsteadOfFile {
                    content_type: ct.filter(|s| !s.trim().is_empty()),
                });
            }
        }
    }
    // stop is honored between reads AND once per silent second (read timeout)
    active.fetch_add(1, Ordering::SeqCst);
    let mut f = file;
    let mut buf = [0u8; 32 * 1024];
    let mut total = 0u64;
    let mut last_tick = Instant::now();
    // R9-11 cadence state for the loop's durable data syncs.
    let mut fsync_cadence = SyncCadence::new();
    // R9-2: the body sniff verdict is made on the FIRST non-empty read,
    // before that read is written (single-threaded loop — no shared state).
    let mut first_read_checked = false;
    loop {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if !first_read_checked {
                    first_read_checked = true;
                    if let Some(g) = guard {
                        if g.active {
                            let ct = resp_ct.clone().or_else(|| g.probe_ct.clone());
                            if classify_payload(ct.as_deref(), &buf[..n]) == PayloadClass::WebPage {
                                return Err(DlError::WebPageInsteadOfFile {
                                    content_type: ct.filter(|s| !s.trim().is_empty()),
                                });
                            }
                        }
                    }
                }
                n
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock =>
            {
                // The 1s read timeout fired on a silent stream — re-check the
                // stop flag and keep waiting for data otherwise (NOT an error).
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                // R8: fire the progress tick on silent seconds too — the UI
                // must see liveness (0 B/s honest stall) even when no bytes
                // arrive, instead of a frozen snapshot until the next byte.
                let now_t = Instant::now();
                if now_t - last_tick >= Duration::from_millis(500) {
                    progress_cb(Progress {
                        downloaded: total,
                        total: 0,
                        bytes_per_sec: speed.rate(),
                        connections_active: 1,
                        done: false,
                    });
                    last_tick = now_t;
                }
                continue;
            }
            Err(e) => return Err(DlError::Fatal(format!("stream read: {e}"))),
        };
        // R9-3 free-disk seam: consult the provider BEFORE the pending bytes
        // are written — a watermark breach aborts with those bytes unwritten.
        if let Err(e) = extras.disk.gate(n as u64) {
            active.fetch_sub(1, Ordering::SeqCst);
            return Err(e);
        }
        f.write_all(&buf[..n])
            .map_err(|e| DlError::Fatal(format!("stream write: {e}")))?;
        total += n as u64;
        written.store(total, Ordering::SeqCst);
        speed.add(n as u64);
        // R9-11: cadence-batched durable sync of the staged bytes — data
        // reaches the disk at the checkpoint cadence, so a stop/failure
        // boundary can never leave a journal (or a finalize) claiming bytes
        // that are not on disk. The check is cheap (counter + Instant).
        if fsync_cadence.due(total) {
            let _ = f.sync_data();
            fsync_cadence.mark(total);
        }
        if let Some(p) = pacer {
            p.pace(n as u64, stop);
        }
        let now = Instant::now();
        if now - last_tick >= Duration::from_millis(500) {
            progress_cb(Progress {
                downloaded: total,
                total: 0,
                bytes_per_sec: speed.rate(),
                connections_active: 1,
                done: false,
            });
            last_tick = now;
        }
    }
    active.fetch_sub(1, Ordering::SeqCst);
    Ok(total)
}

fn ladder_sleep(attempt: usize) {
    let idx = attempt.min(RETRY_LADDER_SECS.len() - 1);
    std::thread::sleep(Duration::from_secs(RETRY_LADDER_SECS[idx]));
}

/// Stop-aware ladder sleep for the download workers (reviewer debt): the
/// step is slept in 1s slices and the loop exits at the first slice boundary
/// once stop is set — pause latency drops from a full ladder step (up to 30s)
/// to ≤1s. Behavior without a stop flag is identical to `ladder_sleep`.
fn ladder_sleep_stoppable(attempt: usize, stop: &AtomicBool) {
    let idx = attempt.min(RETRY_LADDER_SECS.len() - 1);
    let mut remaining = RETRY_LADDER_SECS[idx];
    while remaining > 0 {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let slice = remaining.min(1);
        std::thread::sleep(Duration::from_secs(slice));
        remaining -= slice;
    }
}

fn probe_from_response(url: &str, r: ureq::Response, size_override: Option<u64>) -> ProbeInfo {
    let size = size_override.or_else(|| r.header("Content-Length").and_then(|v| v.parse().ok()));
    let accept_ranges = r
        .header("Accept-Ranges")
        .is_some_and(|v| v.eq_ignore_ascii_case("bytes"))
        || size_override.is_some();
    ProbeInfo {
        url: url.to_string(),
        final_url: r.get_url().to_string(),
        status: r.status(),
        size,
        accept_ranges,
        etag: r.header("ETag").map(|s| s.to_string()),
        last_modified: r.header("Last-Modified").map(|s| s.to_string()),
        content_type: r.header("Content-Type").map(|s| s.to_string()),
        resumable: accept_ranges,
        // R8-1: checksum headers kept verbatim (base64 as received) for the
        // post-assembly cross-check. `x-goog-hash` carries "md5=<b64>,...";
        // `Digest`/`Repr-Digest` is RFC 3230 "md5=<b64>" (optionally with a
        // ";q=" weight) — the payload after "md5=" is what gets compared.
        content_md5_b64: r.header("Content-MD5").map(|v| v.trim().to_string()),
        content_goog_md5_b64: r.header("x-goog-hash").and_then(extract_md5_b64),
        content_digest_md5_b64: r
            .header("Digest")
            .or_else(|| r.header("Repr-Digest"))
            .and_then(extract_md5_b64),
    }
}

/// Pull the md5 base64 payload out of a composite checksum header value:
/// finds the case-insensitive `md5=` field and takes its value up to the
/// next `,` (another algorithm) or `;` (a q-weight). `Content-MD5` is raw
/// base64 and never routed through this (it cannot contain "md5=").
fn extract_md5_b64(header_value: &str) -> Option<String> {
    let lower = header_value.to_ascii_lowercase();
    let pos = lower.find("md5=")?;
    let rest = &header_value[pos + "md5=".len()..];
    let end = rest.find([',', ';']).unwrap_or(rest.len());
    let tok = rest[..end].trim();
    (!tok.is_empty()).then(|| tok.to_string())
}

/// Minimal standard-alphabet base64 decoder (R8-1, no new dependency): used
/// only to compare md5 checksum headers against the computed digest.
fn b64_decode(s: &str) -> Option<Vec<u8>> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = s.trim().as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for group in bytes.chunks(4) {
        let pad = group.iter().filter(|&&c| c == b'=').count();
        if pad > 2 || group[..4 - pad].contains(&b'=') {
            return None; // '=' lives only in the group's tail (≤2)
        }
        let mut vals = [0u32; 4];
        for (i, &c) in group.iter().enumerate() {
            vals[i] = if c == b'=' {
                0
            } else {
                ALPHABET.iter().position(|&a| a == c)? as u32
            };
        }
        let n = (vals[0] << 18) | (vals[1] << 12) | (vals[2] << 6) | vals[3];
        for i in 0..3 - pad {
            out.push(((n >> (16 - 8 * i)) & 0xFF) as u8);
        }
    }
    Some(out)
}

/// Standard-alphabet base64 encoder with padding (the wire form of every
/// md5 checksum header this engine compares against).
fn b64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = (chunk[0] as u32) << 16
            | (*chunk.get(1).unwrap_or(&0) as u32) << 8
            | (*chunk.get(2).unwrap_or(&0) as u32);
        out.push(ALPHABET[(n >> 18) as usize & 0x3F] as char);
        out.push(ALPHABET[(n >> 12) as usize & 0x3F] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 0x3F] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 0x3F] as char
        } else {
            '='
        });
    }
    out
}

fn parse_content_range_total(v: &str) -> Option<u64> {
    let total = v.rsplit('/').next()?;
    if total == "*" {
        None
    } else {
        total.trim().parse().ok()
    }
}

fn same_identity(j: &Journal, info: &ProbeInfo) -> bool {
    match (&j.etag, &info.etag) {
        (Some(a), Some(b)) => a == b,
        _ => j.last_modified == info.last_modified,
    }
}

fn ident_string(j: &Journal) -> String {
    format!("etag={:?} lm={:?}", j.etag, j.last_modified)
}

fn ident_string_probe(i: &ProbeInfo) -> String {
    format!("etag={:?} lm={:?}", i.etag, i.last_modified)
}

fn plan_segments(size: u64, connections: usize) -> Vec<Segment> {
    let n = connections.clamp(1, MAX_CONNECTIONS) as u64;
    let per = size / n;
    let rem = size % n;
    let mut out = Vec::with_capacity(n as usize);
    let mut start = 0u64;
    for i in 0..n {
        let len = per + if i < rem { 1 } else { 0 };
        if len == 0 {
            break;
        }
        let end = start + len - 1;
        out.push(Segment {
            start,
            end,
            pos: start,
            claim: start,
            requeues: 0,
            redo: Vec::new(),
            done: Vec::new(),
        });
        start = end + 1;
    }
    out
}

struct ChunkCtx<'a> {
    url: &'a str,
    accept_ranges: bool,
    etag: &'a Option<String>,
    last_modified: &'a Option<String>,
    file: &'a Arc<Mutex<File>>,
    speed: &'a Arc<SpeedWin>,
    stop: &'a AtomicBool,
    pacer: Option<&'a Pacer>,
    /// Digest credentials — a 401 with a Digest challenge mid-download is
    /// answered once (fresh challenge), a second 401 fails the chunk named.
    creds: Option<&'a DigestCreds>,
    /// R9-2 content-type guard (None = fully bypassed).
    guard: Option<&'a PayloadGuard>,
    /// R9-7 the proxied per-download agent (None = the global default
    /// agent — zero behavior change).
    agent: Option<&'a ureq::Agent>,
    /// R9-1/R9-3 per-request extras: custom headers, cookie scope, disk watch.
    extras: &'a RequestExtras<'a>,
}

fn fetch_chunk(ctx: &ChunkCtx<'_>, start: u64, end: u64) -> Result<u64, String> {
    let url = ctx.url;
    let accept_ranges = ctx.accept_ranges;
    let etag = ctx.etag;
    let last_modified = ctx.last_modified;
    let file = ctx.file;
    let speed = ctx.speed;
    let creds = ctx.creds;
    // R9-7: the chunk GET rides the per-download (possibly proxied) agent.
    let base = match ctx.agent {
        Some(a) => a.get(url),
        None => ureq::get(url),
    };
    let mut req = base.timeout(Duration::from_secs(120));
    if accept_ranges {
        req = req.set("Range", &format!("bytes={start}-{end}"));
        if let Some(e) = etag {
            req = req.set("If-Range", e);
        } else if let Some(lm) = last_modified {
            req = req.set("If-Range", lm);
        }
    }
    // R9-1: custom headers + cookie merge ride along EVERY chunk request —
    // scoped to the CURRENT url (a mid-flight swap re-scopes the merge).
    let extras = ctx.extras;
    let req = apply_request_extras(req, extras.headers, extras.cookies, extras.jar, url);
    let resp = match req.clone().call() {
        Ok(r) => r,
        Err(ureq::Error::Status(401, r))
            if creds.is_some()
                && r.header("WWW-Authenticate")
                    .is_some_and(is_digest_challenge) =>
        {
            // Digest challenge mid-download: answer THIS challenge (fresh
            // nonce) with a computed Authorization response and retry ONCE
            // (RFC 7616 discipline); a second 401 fails the chunk named.
            let c = creds.expect("guard checked creds.is_some()");
            let hdr = build_digest_header_from(&r, "GET", &digest_uri(url), c)
                .map_err(|m| format!("chunk {start}-{end}: digest auth: {m}"))?;
            match req.set("Authorization", &hdr).call() {
                Ok(r2) => r2,
                Err(ureq::Error::Status(401, _)) => {
                    return Err(format!(
                        "chunk {start}-{end}: digest-auth-failed: the server rejected the Authorization response"
                    ));
                }
                Err(e2) => {
                    return Err(format!(
                        "chunk {start}-{end}: {}",
                        proxy_unreachable(&e2.to_string(), ctx.agent.is_some())
                    ))
                }
            }
        }
        Err(e) => {
            return Err(format!(
                "chunk {start}-{end}: {}",
                proxy_unreachable(&e.to_string(), ctx.agent.is_some())
            ))
        }
    };
    // R9-1: absorb every Set-Cookie this response carried into the shared
    // jar (in memory; values never leave the jar struct).
    absorb_set_cookies(&resp, url, extras.jar);
    let status = resp.status();
    // Range-lying guard (live-run L37 finding): a server that answers a
    // ranged request with 206 but omits/mismatches Content-Range cannot be
    // verified to serve the requested slice — accepting it would paste
    // unverifiable bytes at a wrong offset and loop redo forever. Refuse
    // named; the retry budget then fails the download honestly.
    if accept_ranges && status == 206 {
        let want = format!("bytes {start}-{end}");
        let cr_ok = resp
            .header("Content-Range")
            .map(|cr| cr.starts_with(&want))
            .unwrap_or(false);
        if !cr_ok {
            return Err(format!(
                "chunk {start}-{end}: server answered 206 without a matching Content-Range (expected \"{want}/*\") — refusing unverifiable bytes"
            ));
        }
    }
    // R9-2: capture this response's own Content-Type BEFORE into_reader
    // moves `resp` — the guard falls back to the probe's when the GET omits
    // its own header.
    let resp_ct = resp.header("Content-Type").map(|v| v.to_string());
    let reader = resp.into_reader();
    if accept_ranges && status != 206 {
        // A mid-file ranged request answered 200/4xx would paste wrong bytes —
        // refuse and let the chunk requeue (truth law).
        return Err(format!("chunk {start}-{end}: expected 206, got {status}"));
    }
    let expect: u64 = (end - start).saturating_add(1);
    // R9-2 header verdict: a decisive HTML content-type refuses BEFORE any
    // byte of this chunk is written (position-independent — every chunk of
    // an HTML answer IS html).
    if let Some(g) = ctx.guard {
        if g.active {
            let ct = resp_ct.clone().or_else(|| g.probe_ct.clone());
            if classify_payload(ct.as_deref(), &[]) == PayloadClass::WebPage {
                return Err(webpage_refusal_marker(ct.as_deref()));
            }
        }
    }
    let mut reader = reader;
    let mut buf = [0u8; 32 * 1024];
    let mut written_here = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("chunk read: {e}"))?;
        if n == 0 {
            break;
        }
        let n = n as u64;
        if written_here + n > expect {
            return Err(format!("chunk overrun: beyond {expect} bytes"));
        }
        // R9-2 body sniff: only the chunk that STARTS the file (offset 0)
        // carries the document head — classify its first read before a
        // single byte is written. (A redo refetch of chunk 0 sniffs again;
        // the verdict is deterministic in the served bytes.)
        if start == 0 && written_here == 0 {
            if let Some(g) = ctx.guard {
                if g.active {
                    let ct = resp_ct.clone().or_else(|| g.probe_ct.clone());
                    if classify_payload(ct.as_deref(), &buf[..n as usize]) == PayloadClass::WebPage
                    {
                        return Err(webpage_refusal_marker(ct.as_deref()));
                    }
                }
            }
        }
        // R9-3 free-disk seam: consult the provider BEFORE the pending bytes
        // are written — a watermark breach aborts with those bytes unwritten.
        if let Err(e) = extras.disk.gate(n) {
            return Err(disk_full_marker(&e));
        }
        {
            let mut f = file.lock().unwrap();
            f.seek(SeekFrom::Start(start + written_here))
                .map_err(|e| format!("seek: {e}"))?;
            f.write_all(&buf[..n as usize])
                .map_err(|e| format!("write: {e}"))?;
        }
        speed.add(n);
        // Pacing is a pure sleep after the bytes are accounted — it can never
        // reorder the watermark, journal, or claim logic (write path only).
        if let Some(p) = ctx.pacer {
            p.pace(n, ctx.stop);
        }
        written_here += n;
    }
    if written_here != expect {
        return Err(format!(
            "short chunk: expected {expect}, got {written_here}"
        ));
    }
    Ok(written_here)
}

/// Last path segment of a URL as a file name (query/fragment stripped) —
/// published (R8 cross-review): the bridge reuses this instead of its own
/// copy so the naming rule can never drift between engine and bridge.
/// R9-10: the derived name passes through [`sanitize_file_name`] (control
/// characters, reserved device names, trailing dots/spaces, 255-byte cap,
/// never-empty fallback).
pub fn file_name_from_url(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let name = path.rsplit('/').next()?;
    if name.is_empty() {
        None
    } else {
        let cleaned: String = name
            .chars()
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
                c => c,
            })
            .collect();
        Some(sanitize_file_name(&cleaned))
    }
}

fn never_overwrite(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let ext = Path::new(name).extension().and_then(|s| s.to_str());
    for i in 1..1000u32 {
        let numbered = match ext {
            Some(e) => format!("{stem} ({i}).{e}"),
            None => format!("{stem} ({i})"),
        };
        let p = dir.join(numbered);
        if !p.exists() {
            return p;
        }
    }
    dir.join(format!("{stem}-{}.part-final", now_secs()))
}

fn journal_path(staged: &Path) -> PathBuf {
    let mut s = staged.as_os_str().to_os_string();
    s.push(".journal");
    PathBuf::from(s)
}

fn load_journal(staged: &Path) -> Option<(Journal, Vec<String>)> {
    let raw = fs::read_to_string(journal_path(staged)).ok()?;
    let mut j: Journal = serde_json::from_str(&raw).ok()?;
    // R9-11 load-path hardening: a journal whose watermark claims bytes
    // BEYOND the real staged data on disk is a corrupt (or stale) tail —
    // the claim is truncated to the disk truth and the repair is reported
    // as an attempt-trail note. Honest and explicit: never silently
    // accepted, never resumed past the real data (the invariant — the
    // journal never claims bytes that are not on disk — holds on LOAD too).
    // Normal resumes are unaffected: the segmented staging file is
    // preallocated to the full known size, so every pos is within disk.
    let on_disk = fs::metadata(staged).map(|m| m.len()).unwrap_or(0);
    let mut notes = Vec::new();
    let mut beyond: u64 = 0;
    for s in &mut j.segments {
        if s.pos > on_disk {
            beyond += s.pos - on_disk.max(s.start);
            // pos floors at the segment start (a segment never claims less
            // than nothing); the re-fetch continues from the real data.
            s.pos = s.start.max(on_disk);
        }
    }
    if beyond > 0 {
        notes.push(format!(
            "journal-tail-beyond-data: the journal claimed {beyond} byte(s) beyond the {on_disk} byte(s) staged on disk — claim truncated to the real data (no silent corruption acceptance)"
        ));
    }
    Some((j, notes))
}

/// R9-11: atomic journal save — write the journal to a TEMP file, `sync_all()`
/// it (the journal text must be durable BEFORE the swap publishes it), then
/// rename over the live journal. A reader (or a crash) only ever sees the
/// complete old or the complete new journal, and the published file is the
/// one whose bytes reached the disk first.
fn save_journal(staged: &Path, j: &Journal) -> std::io::Result<()> {
    let tmp = journal_path(staged).with_extension("tmp");
    let mut f = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&tmp)?;
    f.write_all(serde_json::to_string(j)?.as_bytes())?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, journal_path(staged))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The disk-space decision (pure, unit-tested): refuse when measured free
/// space is at/below the needed size; None (unsupported platform) proceeds —
/// ENOSPC then surfaces from the write itself (named in PORTING-MAP).
pub fn disk_gate(free: Option<u64>, needed: u64) -> Result<(), DlError> {
    if needed == 0 {
        return Ok(());
    }
    match free {
        Some(free) if free <= needed => Err(DlError::NotEnoughDiskSpace { needed, free }),
        _ => Ok(()),
    }
}

/// Free disk space in bytes (Linux: `df -Pnk`); None = unsupported in this build
/// (Windows path = GetDiskFreeSpaceExW — see PORTING-MAP).
pub fn free_space(dir: &Path) -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let out = std::process::Command::new("df")
            .arg("-Pnk")
            .arg(dir)
            .output()
            .ok()?;
        let txt = String::from_utf8_lossy(&out.stdout);
        let line = txt.lines().nth(1)?;
        let mut it = line.split_whitespace();
        let _fs = it.next()?;
        let _used = it.next()?;
        let avail_kb: u64 = it.next()?.parse().ok()?;
        Some(avail_kb * 1024)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = dir;
        None
    }
}

/// Human size formatting shared by the CLI (1.84 GB style).
pub fn human_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b >= KB * KB * KB {
        format!("{:.2} GB", b / (KB * KB * KB))
    } else if b >= KB * KB {
        format!("{:.2} MB", b / (KB * KB))
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

// ---------------------------------------------------------------------------
// R9-2 content-type guard — never save a web page as a file.
// ---------------------------------------------------------------------------

/// Verdict of [`classify_payload`] (R9-2): is the payload a real file or a
/// web page the server answered with instead?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PayloadClass {
    /// A real file payload — safe to save under the derived name.
    File,
    /// A web page was served where a file was expected — never saved.
    WebPage,
}

/// Lowercased media type of a Content-Type header value: the token before
/// the first ';', trimmed. Empty for a blank value.
fn media_type_of(content_type: &str) -> String {
    content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

/// Confident HTML-document detection in the first body bytes (R9-2): after an
/// optional UTF-8 BOM and ASCII whitespace, the payload must START with real
/// document markup — `<!doctype html`, `<html`, `<head` or `<body` — where
/// the tag name ends at '>', '/' or whitespace, so look-alikes like
/// `<header>` or `<htmlish>` do NOT count. Case-insensitive.
fn sniff_html_markup(first_chunk: &[u8]) -> bool {
    let mut b = first_chunk
        .strip_prefix([0xEF, 0xBB, 0xBF].as_slice())
        .unwrap_or(first_chunk);
    while let Some((&c, rest)) = b.split_first() {
        if c.is_ascii_whitespace() {
            b = rest;
        } else {
            break;
        }
    }
    for token in ["<!doctype html", "<html", "<head", "<body"] {
        if b.len() >= token.len() && b[..token.len()].eq_ignore_ascii_case(token.as_bytes()) {
            let ends = match b.get(token.len()) {
                None => true,
                Some(&c) => c == b'>' || c == b'/' || c.is_ascii_whitespace(),
            };
            if ends {
                return true;
            }
        }
    }
    false
}

/// Pure content-type guard decision (R9-2):
/// - a decisive markup content-type (`text/html`, `application/xhtml+xml`,
///   also `application/xhtml`) classifies as [`PayloadClass::WebPage`];
/// - any other concrete type (application/pdf, text/plain, image/*, json,
///   xml…) is a [`PayloadClass::File`] — the body is NEVER sniffed;
/// - an absent type, `application/octet-stream`, or a subtype-less bare
///   token (like `binary`) falls back to sniffing `first_chunk` for
///   confident HTML markup (see [`sniff_html_markup`]).
pub fn classify_payload(content_type: Option<&str>, first_chunk: &[u8]) -> PayloadClass {
    let mt = content_type.map(media_type_of).filter(|m| !m.is_empty());
    if matches!(
        mt.as_deref(),
        Some("text/html") | Some("application/xhtml+xml") | Some("application/xhtml")
    ) {
        return PayloadClass::WebPage;
    }
    let sniffable = match &mt {
        None => true,
        Some(m) => m == "application/octet-stream" || !m.contains('/'),
    };
    if sniffable && sniff_html_markup(first_chunk) {
        return PayloadClass::WebPage;
    }
    PayloadClass::File
}

/// Guard configuration for the two write paths (R9-2). The DECISION is the
/// pure [`classify_payload`]; this carries the bypass verdict (allow_html or
/// a caller-supplied expected checksum disables the guard entirely) and the
/// probe's Content-Type as the fallback when a body response omits its own.
struct PayloadGuard {
    /// False = guard fully bypassed (allow_html=true, or the caller supplied
    /// an expected checksum — checksum match ⇒ intended file).
    active: bool,
    /// Content-Type seen by the probe (None when the server sent none).
    probe_ct: Option<String>,
}

/// Internal error-channel marker for the segmented workers (workers speak
/// strings; a refusal is recognized by this prefix, never requeued, never
/// laddered, and re-raised named in [`segmented_run`]).
const WEBPAGE_REFUSAL_PREFIX: &str = "web-page-instead-of-file|ct=";

/// Internal error-channel marker for the segmented workers (R9-3): a
/// DiskFull verdict rides the string channel under this prefix — recognized
/// in the worker loop (no requeue, no ladder) and re-raised named in
/// [`segmented_run`], where the journal is persisted with the exact
/// watermark (resume-safe) before the error surfaces.
const DISK_FULL_PREFIX: &str = "disk-full|free=";

/// The marker error a DiskFull verdict returns through the segmented
/// workers' string channel, carrying the measured free bytes.
fn disk_full_marker(e: &DlError) -> String {
    match e {
        DlError::DiskFull { free_bytes } => format!("{DISK_FULL_PREFIX}{free_bytes}"),
        other => format!("disk-full|?{other}"),
    }
}

/// The marker error a refusing chunk fetch returns through the string
/// channel, carrying the effective content-type (empty = none known).
fn webpage_refusal_marker(content_type: Option<&str>) -> String {
    format!("{WEBPAGE_REFUSAL_PREFIX}{}", content_type.unwrap_or(""))
}

/// The refusal note (R9-2): names the verdict and carries the advice
/// sentence. Pushed to the attempt trail; the same verdict + advice also
/// surface through `DlError::WebPageInsteadOfFile`'s Display (the engine
/// records the error string on the item).
fn webpage_refusal_note(content_type: Option<&str>) -> String {
    let served = match content_type {
        Some(ct) if !ct.trim().is_empty() => format!("content-type {ct:?}"),
        _ => "HTML detected in the body".to_string(),
    };
    format!(
        "web-page-instead-of-file: refused to save a web page ({served}) as a file — open the page in the browser and re-capture the real download link"
    )
}

// ---------------------------------------------------------------------------
// R9-10 filename hygiene hardening.
// ---------------------------------------------------------------------------

/// Max file name size on disk — 255 BYTES (common filesystem limit), not
/// chars.
const MAX_FILE_NAME_BYTES: usize = 255;
/// The staging pair suffixes (".a72part" + ".journal") ride the SAME name —
/// the base must leave room for both or the on-disk staging name blows the
/// 255-byte filesystem limit (live-run L52 defect).
const STAGING_SUFFIX_BYTES: usize = ".a72part".len() + ".journal".len();
/// An extension segment longer than this is treated as part of the stem (not
/// a real extension worth preserving through truncation).
const MAX_EXTENSION_CHARS: usize = 20;
/// Fallback for a name that hygiene empties entirely.
const FALLBACK_FILE_NAME: &str = "download";

/// The staging base name: the caller's (already 255-capped) name shortened so
/// the WHOLE staging pair — `<base>.a72part` AND `<base>.a72part.journal` —
/// stays within the filesystem's 255-byte limit. GREEN (live-run L52 fix):
/// the plain 255 cap let the suffixes push the staging name to 263 bytes and
/// the download died with "open staging: File name too long (os error 36)"
/// before a single byte was written. The FINAL download name keeps its own
/// 255-byte cap (the scenario law: ≤255 bytes, extension preserved).
pub fn staging_base_name(name: &str) -> String {
    cap_file_name_bytes_to(
        name,
        MAX_FILE_NAME_BYTES.saturating_sub(STAGING_SUFFIX_BYTES),
    )
}

/// Windows reserved device names (case-insensitive) — refused by the
/// filesystem both bare AND as the stem before any extension.
const WINDOWS_RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Filename hygiene hardening (R9-10), applied to every name derived by
/// [`file_name_from_url`] and exported for reuse:
/// control characters (C0 + DEL) stripped, trailing dots/spaces trimmed
/// (repeatedly, both), Windows reserved device names (bare or as the stem
/// before an extension) prefixed with `file_`, length capped at 255 BYTES
/// (UTF-8-safe, extension preserved when possible), never empty (falls back
/// to `download`).
pub fn sanitize_file_name(name: &str) -> String {
    // 1) control characters (C0 0x00-0x1F + DEL 0x7F) never survive on disk
    let stripped: String = name
        .chars()
        .filter(|&c| c > '\u{1F}' && c != '\u{7F}')
        .collect();
    // 2) trailing dots and spaces — repeatedly, both (Windows trims the pair)
    let trimmed = stripped.trim_end_matches([' ', '.']);
    // 3) Windows reserved device names — the stem before the FIRST extension
    //    decides ("con.tar.gz" → reserved stem "con")
    let stem = trimmed.split('.').next().unwrap_or(trimmed);
    let reserved = WINDOWS_RESERVED
        .iter()
        .any(|r| stem.eq_ignore_ascii_case(r));
    let prefixed = if reserved {
        format!("file_{trimmed}")
    } else {
        trimmed.to_string()
    };
    // 4) the 255-byte cap (UTF-8-safe, extension preserved when possible)
    let capped = cap_file_name_bytes(&prefixed);
    // 5) never empty
    if capped.is_empty() {
        FALLBACK_FILE_NAME.to_string()
    } else {
        capped
    }
}

/// Cap a name at `max` BYTES (UTF-8-safe, extension preserved when possible).
/// [`cap_file_name_bytes`] is the 255-byte filesystem law; the staging pair
/// uses a smaller budget (see [`staging_base_name`]).
fn cap_file_name_bytes_to(name: &str, max: usize) -> String {
    if name.len() <= max {
        return name.to_string();
    }
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e)
        .filter(|e| !e.is_empty() && e.chars().count() <= MAX_EXTENSION_CHARS);
    match ext {
        Some(e) => {
            let ext_bytes = e.len() + 1; // the dot included
            let budget = max.saturating_sub(ext_bytes);
            let stem = truncate_at_boundary(&name[..name.len() - ext_bytes], budget);
            format!("{stem}.{e}")
        }
        None => truncate_at_boundary(name, max).to_string(),
    }
}

/// The 255-byte filesystem cap (final download names).
fn cap_file_name_bytes(name: &str) -> String {
    cap_file_name_bytes_to(name, MAX_FILE_NAME_BYTES)
}

/// Cut `s` to at most `max` BYTES at a UTF-8 char boundary.
fn truncate_at_boundary(s: &str, max: usize) -> &str {
    let mut end = max.min(s.len());
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Standard-alphabet base64 round trip plus the RFC 1321 linkage: the
    /// well-known `1B2M2Y8AsgTpgAmY7PhCfg==` is the Content-MD5 of the EMPTY
    /// entity — it must decode back to exactly the RFC's 16 digest bytes.
    #[test]
    fn base64_decode_known_values_and_md5_empty_string() {
        let md5_empty = crate::md5::Md5::new().finalize(); // MD5 of zero bytes
        assert_eq!(
            crate::md5::hex(&md5_empty),
            "d41d8cd98f00b204e9800998ecf8427e",
            "sanity: RFC 1321 empty-string digest"
        );
        assert_eq!(
            b64_decode("1B2M2Y8AsgTpgAmY7PhCfg=="),
            Some(md5_empty.to_vec()),
            "the known empty-entity Content-MD5 decodes to MD5(\"\")"
        );
        assert_eq!(b64_decode("QUJDRA=="), Some(b"ABCD".to_vec()));
        assert_eq!(b64_decode(""), Some(Vec::new()));
        // Round trip across every group-boundary size.
        for size in [0usize, 1, 2, 3, 4, 5, 16, 57] {
            let data: Vec<u8> = (0..size).map(|i| (i.wrapping_mul(37)) as u8).collect();
            assert_eq!(
                b64_decode(&b64_encode(&data)),
                Some(data),
                "round trip failed at size {size}"
            );
        }
        // Rejections: bad length, stray character, '=' inside a group.
        assert_eq!(b64_decode("ABC"), None, "length not a multiple of 4");
        assert_eq!(b64_decode("A@BC"), None, "character outside the alphabet");
        assert_eq!(b64_decode("A=BC"), None, "'=' only lives in the group tail");
    }

    /// Checksum-header payload extraction (R8-1): `x-goog-hash` may carry
    /// several comma-separated entries, `Digest`/`Repr-Digest` use RFC 3230
    /// `md5=<b64>` (optionally `;q=`-weighted, case-insensitive).
    #[test]
    fn checksum_header_md5_extraction() {
        assert_eq!(
            extract_md5_b64("md5=1B2M2Y8AsgTpgAmY7PhCfg=="),
            Some("1B2M2Y8AsgTpgAmY7PhCfg==".to_string())
        );
        assert_eq!(
            extract_md5_b64("crc32c=AAAAAA==,md5=QUJDRA=="),
            Some("QUJDRA==".to_string()),
            "the md5 field among several"
        );
        assert_eq!(
            extract_md5_b64("md5=QUJDRA==;q=0.5"),
            Some("QUJDRA==".to_string()),
            "a q-weight is stripped"
        );
        assert_eq!(
            extract_md5_b64("MD5=QUJDRA=="),
            Some("QUJDRA==".to_string()),
            "algorithm token is case-insensitive"
        );
        assert_eq!(extract_md5_b64("sha-256=abcd"), None, "no md5 field");
        assert_eq!(extract_md5_b64(""), None);
    }

    /// The stop-keep scope predicate matches the contract literally: ONLY an
    /// unknown-length single stream qualifies.
    #[test]
    fn on_stop_policy_is_copy_comparable_and_defaults_to_resume() {
        let o = DownloadOptions::default();
        assert_eq!(o.on_stop, OnStop::ResumeDefault);
        assert!(o.url_update.is_none());
        // Copy + PartialEq ergonomics the callers rely on.
        let s = o.on_stop;
        assert_eq!(s, OnStop::ResumeDefault);
        assert_ne!(OnStop::FinalizePartial, OnStop::ResumeDefault);
    }

    // ---- R9-10 filename hygiene (unit) ----

    /// Windows reserved device names are prefixed — bare AND as the stem
    /// before ANY extension, case-insensitive. Longer stems that merely start
    /// with a reserved word stay untouched.
    #[test]
    fn reserved_device_names_sanitized() {
        assert_eq!(sanitize_file_name("CON"), "file_CON");
        assert_eq!(sanitize_file_name("con"), "file_con");
        assert_eq!(sanitize_file_name("con.txt"), "file_con.txt");
        assert_eq!(sanitize_file_name("CON.TXT"), "file_CON.TXT");
        assert_eq!(sanitize_file_name("LPT9.tar.gz"), "file_LPT9.tar.gz");
        assert_eq!(sanitize_file_name("Aux"), "file_Aux");
        assert_eq!(sanitize_file_name("nul"), "file_nul");
        assert_eq!(sanitize_file_name("com1"), "file_com1");
        assert_eq!(sanitize_file_name("Prn.dat"), "file_Prn.dat");
        // NOT reserved: the stem before the first extension decides
        assert_eq!(sanitize_file_name("concourse.txt"), "concourse.txt");
        assert_eq!(sanitize_file_name("control.tar.gz"), "control.tar.gz");
        assert_eq!(sanitize_file_name("auxiliary.bin"), "auxiliary.bin");
    }

    /// Trailing dots and spaces are trimmed repeatedly, both.
    #[test]
    fn trailing_dot_space_trimmed() {
        assert_eq!(sanitize_file_name("report.doc. .. . "), "report.doc");
        assert_eq!(sanitize_file_name("name "), "name");
        assert_eq!(sanitize_file_name("name."), "name");
        assert_eq!(sanitize_file_name("na.me.."), "na.me");
        assert_eq!(sanitize_file_name("archive.tar.gz  "), "archive.tar.gz");
        // leading dots/spaces are NOT trimmed (spec: trailing only)
        assert_eq!(sanitize_file_name(" .lead.txt"), " .lead.txt");
    }

    /// Control characters (C0 + DEL) are stripped anywhere in the name;
    /// trailing controls disappear together with any trailing dots/spaces
    /// behind them.
    #[test]
    fn control_chars_stripped() {
        assert_eq!(sanitize_file_name("na\u{0001}me\u{007F}.txt"), "name.txt");
        assert_eq!(sanitize_file_name("a\u{0000}b\u{001F}c"), "abc");
        assert_eq!(sanitize_file_name("doc\u{0007}.txt"), "doc.txt");
        assert_eq!(sanitize_file_name("name\u{001B} "), "name");
        assert_eq!(
            sanitize_file_name("no\u{000D}new\u{000A}lines"),
            "nonewlines"
        );
    }

    /// The 255-BYTE cap truncates at a UTF-8 char boundary and preserves the
    /// extension (last '.' segment ≤ 20 chars) by cutting the stem instead.
    #[test]
    fn name_length_capped_255_utf8_safe() {
        // multibyte stem: 200 'é' (2 bytes each) + ".txt" → 404 bytes
        let name = format!("{}.txt", "é".repeat(200));
        let s = sanitize_file_name(&name);
        assert!(s.len() <= 255, "capped: {} bytes", s.len());
        assert!(s.ends_with(".txt"), "extension preserved: {s:?}");
        // stem budget 255-4=251 → boundary walk to 250 → 125 'é' + ".txt"
        assert_eq!(s.len(), 254);
        assert_eq!(s.matches('é').count(), 125);
        assert!(s.is_char_boundary(s.len()));
        // plain ASCII stem far over the cap: 251 + ".txt" = exactly 255
        let s2 = sanitize_file_name(&format!("{}.txt", "a".repeat(300)));
        assert_eq!(s2.len(), 255);
        assert!(s2.ends_with(".txt"));
        // extension of exactly 20 chars IS preserved
        let s3 = sanitize_file_name(&format!("{}.{}", "c".repeat(300), "d".repeat(20)));
        assert_eq!(s3.len(), 255);
        assert!(s3.ends_with(&"d".repeat(20)));
        // extension of 21 chars is NOT an extension — plain byte cap
        let s4 = sanitize_file_name(&format!("{}.{}", "b".repeat(300), "e".repeat(21)));
        assert_eq!(s4, "b".repeat(255));
        // multibyte name without a dot: truncation stays on a char boundary
        let s5 = sanitize_file_name(&"é".repeat(300));
        assert_eq!(s5.len(), 254);
        assert_eq!(s5.chars().count(), 127);
    }

    /// Table of the pure guard decision: decisive headers refuse without
    /// sniffing, concrete non-markup types stay files, absent/octet-stream/
    /// subtype-less types fall back to confident markup sniffing.
    #[test]
    fn classify_payload_unit_cases() {
        let wp = PayloadClass::WebPage;
        let f = PayloadClass::File;
        // decisive headers — the body is never consulted
        assert_eq!(classify_payload(Some("text/html"), b"<html>"), wp);
        assert_eq!(classify_payload(Some("Text/HTML; charset=utf-8"), b""), wp);
        assert_eq!(classify_payload(Some("application/xhtml+xml"), b""), wp);
        assert_eq!(classify_payload(Some("application/xhtml"), b""), wp);
        // concrete non-markup types are Files WITHOUT sniffing
        assert_eq!(classify_payload(Some("application/pdf"), b"<html>"), f);
        assert_eq!(classify_payload(Some("text/plain"), b"<html>"), f);
        assert_eq!(classify_payload(Some("image/png"), b""), f);
        assert_eq!(classify_payload(Some("application/json"), b"{"), f);
        assert_eq!(classify_payload(Some("text/xml"), b"<?xml"), f);
        // absent / octet-stream / subtype-less → sniff the first chunk
        assert_eq!(classify_payload(None, b"<!DOCTYPE HTML><html>"), wp);
        assert_eq!(classify_payload(None, b"\xEF\xBB\xBF<html>"), wp, "BOM");
        assert_eq!(classify_payload(None, b"  <html>"), wp, "leading ws");
        assert_eq!(classify_payload(None, b"<HTML><BODY>"), wp);
        assert_eq!(classify_payload(None, b"<head><title>"), wp);
        assert_eq!(classify_payload(None, b"<body class=\"x\">"), wp);
        assert_eq!(classify_payload(None, b"\x89PNG\r\n"), f);
        assert_eq!(classify_payload(None, b"%PDF-1.7"), f);
        assert_eq!(classify_payload(None, b""), f, "nothing to sniff");
        assert_eq!(classify_payload(None, b"<header>x"), f, "not <head");
        assert_eq!(classify_payload(None, b"<htmlish>"), f, "not a real tag");
        assert_eq!(
            classify_payload(Some("application/octet-stream"), b"<!doctype html>"),
            wp
        );
        assert_eq!(
            classify_payload(Some("application/octet-stream"), b"\x00\x01\x02"),
            f
        );
        assert_eq!(
            classify_payload(Some("binary"), b"<html>"),
            wp,
            "bare token"
        );
        assert_eq!(classify_payload(Some("binary"), b"\x89\x50"), f);
    }

    /// The wiring: every name derived from a URL passes through the hygiene
    /// hardening (reserved names, trailing trim, cap, fallback).
    #[test]
    fn file_name_from_url_applies_hygiene() {
        assert_eq!(
            file_name_from_url("http://x.test/con.txt"),
            Some("file_con.txt".to_string())
        );
        assert_eq!(
            file_name_from_url("http://x.test/page name. "),
            Some("page name".to_string())
        );
        assert_eq!(
            file_name_from_url("http://x.test/"),
            None,
            "empty last segment still yields None (caller falls back)"
        );
        // illegal-char map still applies before hygiene
        assert_eq!(
            file_name_from_url("http://x.test/a*b<c>"),
            Some("a_b_c_".to_string())
        );
    }

    // ---- R9-1 cookie jar (unit) ----

    fn entry(name: &str, value: &str, domain: &str) -> CookieEntry {
        CookieEntry {
            name: name.into(),
            value: value.into(),
            domain: domain.into(),
            path: "/".into(),
            expires_unix: None,
            frozen: false,
        }
    }

    /// Scope rule: exact host and registrable-domain suffix match (both
    /// stored forms), dot-boundary refusal for look-alike hosts, path
    /// prefix, and the expiry law (now <= e valid, now > e expired, None
    /// always valid).
    #[test]
    fn cookie_jar_match_for_scope_rules() {
        let mut jar = CookieJar::default();
        jar.push_entry(entry("a", "1", "example.com"));
        jar.push_entry(entry("b", "2", ".example.com"));
        jar.push_entry(entry("c", "3", "www.example.com"));
        jar.push_entry(entry("d", "4", "other.org"));
        // look-alike host must receive NEITHER example.com form
        jar.push_entry(entry("e", "5", "evilexample.com"));

        let hits = jar.match_for("http://www.example.com/dir/page?q=1");
        let names: Vec<&str> = hits.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "c"], "suffix (both forms) + exact host");
        assert!(
            !names.contains(&"e"),
            "evilexample.com must never match example.com cookies"
        );
        // a bare registrable domain matches the dot-form entry too
        let hits2 = jar.match_for("http://example.com/");
        let names2: Vec<&str> = hits2.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names2, ["a", "b"]);

        // path scope: an entry scoped to /dir does not match /
        let mut jar3 = CookieJar::default();
        jar3.push_entry(CookieEntry {
            path: "/dir".into(),
            ..entry("p", "v", "example.com")
        });
        assert!(jar3.match_for("http://example.com/dir/x").len() == 1);
        assert!(
            jar3.match_for("http://example.com/").is_empty(),
            "path prefix law"
        );

        // expiry law: Some(e) valid while now <= e, expired after; None valid
        let now = now_secs();
        let mut jar4 = CookieJar::default();
        jar4.push_entry(CookieEntry {
            expires_unix: Some(now),
            ..entry("edge", "v", "example.com")
        });
        jar4.push_entry(CookieEntry {
            expires_unix: Some(now.saturating_sub(1)),
            ..entry("past", "v", "example.com")
        });
        jar4.push_entry(CookieEntry {
            expires_unix: Some(now + 60),
            ..entry("future", "v", "example.com")
        });
        jar4.push_entry(entry("session", "v", "example.com"));
        let hits4 = jar4.match_for("http://example.com/");
        let names4: Vec<&str> = hits4.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names4, ["edge", "future", "session"], "now <= e is valid");
        // ports are irrelevant to the cookie scope
        assert_eq!(jar4.match_for("http://example.com:8080/").len(), 3);
        assert!(
            jar4.match_for("not a url").is_empty(),
            "no host -> no cookies"
        );
    }

    /// Absorb: default domain = request host (port stripped), Path defaults
    /// to "/", a cross-domain Domain attribute refuses the WHOLE entry,
    /// Max-Age wins over Expires, and the same (name,domain,path) entry is
    /// replaced (unless frozen).
    #[test]
    fn cookie_jar_absorb_rules() {
        let url = "http://www.example.com:8080/dir/page";
        let mut jar = CookieJar::default();
        // plain Set-Cookie: host domain (no port), "/" path, session
        jar.absorb("k1=v1", url);
        let e = &jar.entries()[0];
        assert_eq!((e.name.as_str(), e.value.as_str()), ("k1", "v1"));
        assert_eq!(e.domain, "www.example.com", "request host, no port");
        assert_eq!(e.path, "/");
        assert_eq!(e.expires_unix, None);
        // Path attribute honored
        jar.absorb("k2=v2; Path=/dir", url);
        assert_eq!(jar.entries()[1].path, "/dir");
        // Domain attribute that suffix-matches the host is accepted (stored
        // verbatim, leading dot included)
        jar.absorb("k3=v3; Domain=example.com", url);
        assert_eq!(jar.entries()[2].domain, "example.com");
        jar.absorb("k4=v4; Domain=.example.com", url);
        assert_eq!(jar.entries()[3].domain, ".example.com");
        // cross-domain injection guard: refused ENTIRELY
        jar.absorb("evil=x; Domain=other.org", url);
        jar.absorb("evil2=x; Domain=evilexample.com", url);
        assert!(
            !jar.entries().iter().any(|e| e.name.starts_with("evil")),
            "cross-domain Set-Cookie must be refused"
        );
        // Max-Age wins over Expires
        jar.absorb(
            "k5=v5; Max-Age=60; Expires=Sun, 06 Nov 1994 08:49:37 GMT",
            url,
        );
        let k5 = jar.entries().iter().find(|e| e.name == "k5").unwrap();
        assert!(k5.expires_unix.unwrap() > now_secs(), "max-age wins");
        // Expires alone (IMF-fixdate) is honored
        jar.absorb("k6=v6; Expires=Sun, 06 Nov 1994 08:49:37 GMT", url);
        let k6 = jar.entries().iter().find(|e| e.name == "k6").unwrap();
        assert_eq!(k6.expires_unix, Some(784_111_777), "RFC 7231 example");
        // replacement by (name,domain,path): k1 replaced, count stable
        let before = jar.entries().len();
        jar.absorb("k1=v1b", url);
        assert_eq!(jar.entries().len(), before);
        assert_eq!(
            jar.entries().iter().find(|e| e.name == "k1").unwrap().value,
            "v1b"
        );
        // frozen entries are NOT replaced
        let mut jar2 = CookieJar::default();
        let mut pinned = entry("k", "pinned", "www.example.com");
        pinned.frozen = true;
        jar2.push_entry(pinned);
        jar2.absorb("k=new", url);
        assert_eq!(
            jar2.entries()[0].value,
            "pinned",
            "frozen entries are never replaced by absorb"
        );
        // malformed values are ignored silently
        jar2.absorb("novalue", url);
        assert_eq!(jar2.entries().len(), 1);
        jar2.absorb("", url);
        assert_eq!(jar2.entries().len(), 1);
    }

    /// prune drops only expired entries (session entries survive); remove
    /// matches (name, domain) exactly and reports whether anything went.
    #[test]
    fn cookie_jar_prune_and_remove() {
        let now = now_secs();
        let mut jar = CookieJar::default();
        jar.push_entry(CookieEntry {
            expires_unix: Some(now - 10),
            ..entry("old", "v", "example.com")
        });
        jar.push_entry(CookieEntry {
            expires_unix: Some(now + 10),
            ..entry("new", "v", "example.com")
        });
        jar.push_entry(entry("sess", "v", "example.org"));
        jar.prune(now);
        let names: Vec<&str> = jar.entries().iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["new", "sess"], "expired dropped, session kept");

        assert!(jar.remove("new", "example.com"));
        assert!(!jar.remove("new", "example.com"), "second remove: nothing");
        assert!(!jar.remove("sess", "example.com"), "domain must match too");
        assert_eq!(jar.entries().len(), 1);
    }

    /// IMF-fixdate parsing: the RFC 7231 worked example, a no-weekday
    /// variant, case-insensitive month, and unparsable input.
    #[test]
    fn imf_fixdate_parsing() {
        assert_eq!(
            parse_imf_fixdate("Sun, 06 Nov 1994 08:49:37 GMT"),
            Some(784_111_777)
        );
        assert_eq!(
            parse_imf_fixdate("06 Nov 1994 08:49:37 GMT"),
            Some(784_111_777),
            "weekday token optional"
        );
        assert_eq!(
            parse_imf_fixdate("Sun, 06 NOV 1994 08:49:37 GMT"),
            Some(784_111_777),
            "month case-insensitive"
        );
        assert_eq!(parse_imf_fixdate("not a date"), None);
        assert_eq!(parse_imf_fixdate(""), None);
    }

    /// The early header gate: CR/LF injection, empty names, and the
    /// engine-managed structural headers are refused named; a Cookie header
    /// passes (the documented override path).
    #[test]
    fn custom_header_gate_refusals() {
        let ok = [("X-Test".to_string(), "1".to_string())];
        assert!(validate_custom_headers(&ok).is_ok());
        // explicit Cookie passes the gate (override path)
        let cookie = [("Cookie".to_string(), "k=h".to_string())];
        assert!(validate_custom_headers(&cookie).is_ok());
        for (name, value) in [
            ("X-Evil", "value\r\ninjected"),
            ("X-Evil\r\n", "value"),
            ("\r\n", "value"),
            ("", "value"),
            ("Range", "bytes=0-1"),
            ("range", "bytes=0-1"),
            ("Host", "evil.example"),
            ("Content-Length", "5"),
        ] {
            let bad = [(name.to_string(), value.to_string())];
            match validate_custom_headers(&bad) {
                Err(DlError::BadHeader { name: n }) => assert_eq!(n, name),
                other => panic!("expected BadHeader for {name:?}, got {other:?}"),
            }
        }
    }

    /// The request-build merge: custom headers ride in order, the jar +
    /// mini-jar merge produces one Cookie header (jar first, per-download
    /// winner by name), and an explicit Cookie header travels verbatim
    /// (the merge is silenced).
    #[test]
    fn apply_request_extras_merge_and_override() {
        let url = "http://www.example.com/x";
        let mut jar = CookieJar::default();
        jar.push_entry(entry("j1", "jarone", "example.com"));
        jar.push_entry(entry("j2", "jartwo", "example.com"));
        let jar = Arc::new(Mutex::new(jar));
        let mini = [
            entry("j2", "mini", "example.com"),
            entry("m1", "extra", "example.com"),
        ];

        let req = apply_request_extras(
            ureq::get(url),
            &[("X-Test".to_string(), "1".to_string())],
            &mini,
            Some(&jar),
            url,
        );
        assert_eq!(req.header("X-Test"), Some("1"));
        // jar matches first (j1), the mini-jar winner replaces j2 IN PLACE,
        // the remaining mini entry appends — the documented order.
        assert_eq!(req.header("Cookie"), Some("j1=jarone; j2=mini; m1=extra"));

        // explicit Cookie header: verbatim, merge silenced
        let req2 = apply_request_extras(
            ureq::get(url),
            &[("Cookie".to_string(), "k=h".to_string())],
            &mini,
            Some(&jar),
            url,
        );
        assert_eq!(req2.header("Cookie"), Some("k=h"));

        // no jar, no cookies, no headers -> no Cookie header at all
        let req3 = apply_request_extras(ureq::get(url), &[], &[], None, url);
        assert_eq!(req3.header("Cookie"), None);
        // out-of-scope cookies (cross-host) never merge
        let far = [entry("f", "v", "other.org")];
        let req4 = apply_request_extras(ureq::get(url), &[], &far, None, url);
        assert_eq!(req4.header("Cookie"), None, "scope law at request build");
    }

    // ---- R9-3 free-disk seam (unit) ----

    fn watch_with(provider: Option<u64>) -> Arc<DiskWatch> {
        let f: Option<FreeSpaceProvider> =
            provider.map(|free| Arc::new(move |_: &Path| Some(free)) as FreeSpaceProvider);
        DiskWatch::new(f, Path::new("/tmp"))
    }

    /// No provider = zero checks (the zero-behavior-change law); a provider
    /// below the watermark refuses BEFORE the first write (an installed
    /// seam is honest from byte zero — "never checked" is due immediately).
    #[test]
    fn disk_watch_gate_semantics() {
        let w0 = watch_with(None);
        assert!(w0.gate(1).is_ok(), "no provider -> zero checks, no notes");
        assert!(w0.state.lock().unwrap().notes.is_empty());

        let w = watch_with(Some(1_000_000)); // 1MB < 64MB watermark
        match w.gate(32 * 1024) {
            Err(DlError::DiskFull { free_bytes }) => assert_eq!(free_bytes, 1_000_000),
            other => panic!("expected DiskFull, got {other:?}"),
        }

        let w2 = watch_with(Some(u64::MAX / 2));
        assert!(w2.gate(32 * 1024).is_ok(), "healthy reading proceeds");
        // after the first check the cadence re-arms: small writes are not due
        assert!(w2.gate(1).is_ok());
    }

    /// An unmeasurable answer warns exactly ONCE per download and never
    /// fails — across cadence re-arms (many due checks, one note).
    #[test]
    fn disk_watch_unknown_warns_once() {
        let w = DiskWatch::new(Some(Arc::new(|_: &Path| None)), Path::new("/tmp"));
        for _ in 0..4 {
            // each gate with a full cadence budget forces a fresh check
            assert!(w.gate(FREE_SPACE_CHECK_BYTES).is_ok());
        }
        let st = w.state.lock().unwrap();
        assert_eq!(
            st.notes.len(),
            1,
            "exactly ONE free-space-unknown note per download"
        );
        assert!(st.notes[0].contains("free-space-unknown"));
    }

    // ---- R9-11 atomic journal save + fsync cadence (white-box unit) ----

    /// The journal save path: temp file → sync → atomic rename. White-box
    /// evidence of the ordering: after the save the live journal exists with
    /// the exact saved content and NO temp file is left behind (the rename
    /// consumed it); a second save replaces the live journal the same way.
    #[test]
    fn journal_save_atomic_temp_sync() {
        let dir = tempfile::tempdir().unwrap();
        let staged = dir.path().join("file.bin.a72part");
        std::fs::write(&staged, b"0123456789").unwrap();

        let journal = |pos: u64| Journal {
            url: "http://x/file.bin".into(),
            etag: None,
            last_modified: None,
            size: 10,
            segments: vec![Segment {
                start: 0,
                end: 9,
                pos,
                claim: pos,
                requeues: 0,
                redo: Vec::new(),
                done: Vec::new(),
            }],
            version: 2,
        };

        save_journal(&staged, &journal(6)).unwrap();
        let names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            names.iter().any(|n| n.ends_with(".a72part.journal")),
            "the live journal exists after the save: {names:?}"
        );
        assert!(
            !names.iter().any(|n| n.ends_with(".tmp")),
            "temp-then-rename leaves NO temp file behind: {names:?}"
        );
        // The published journal is complete and content-correct.
        let raw = std::fs::read_to_string(journal_path(&staged)).unwrap();
        let parsed: Journal = serde_json::from_str(&raw).expect("published journal is valid JSON");
        assert_eq!(parsed.version, 2);
        assert_eq!(parsed.segments[0].pos, 6);

        // A second save REPLACES the live journal the same atomic way.
        save_journal(&staged, &journal(9)).unwrap();
        let raw2 = std::fs::read_to_string(journal_path(&staged)).unwrap();
        let parsed2: Journal = serde_json::from_str(&raw2).unwrap();
        assert_eq!(parsed2.segments[0].pos, 9);
        let names2: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            !names2.iter().any(|n| n.ends_with(".tmp")),
            "still no temp leftover after the replace: {names2:?}"
        );
    }

    /// The cadence constants carry the contract literals, and the pure
    /// decision helper fires exactly at the budget boundaries (either
    /// trigger alone is sufficient; strictly-below values are not due).
    #[test]
    fn fsync_cadence_constants_sane() {
        assert_eq!(FSYNC_CADENCE_BYTES, 8 * 1024 * 1024);
        assert_eq!(FSYNC_CADENCE_MILLIS, 1000);
        assert!(!should_sync(0, 0), "nothing written, no time — not due");
        assert!(!should_sync(FSYNC_CADENCE_BYTES - 1, 0), "one byte short");
        assert!(should_sync(FSYNC_CADENCE_BYTES, 0), "byte budget exact");
        assert!(
            should_sync(FSYNC_CADENCE_BYTES + 1, 0),
            "byte budget exceeded"
        );
        assert!(!should_sync(0, FSYNC_CADENCE_MILLIS - 1), "one ms short");
        assert!(should_sync(0, FSYNC_CADENCE_MILLIS), "time budget exact");
        assert!(
            should_sync(0, FSYNC_CADENCE_MILLIS + 1),
            "time budget exceeded"
        );
        assert!(
            should_sync(1, FSYNC_CADENCE_MILLIS),
            "either trigger alone fires"
        );
        // The tracker wiring: never-synced + bytes on disk = due now; after
        // a sync the cadence re-arms (small delta = not due).
        let mut c = SyncCadence::new();
        assert!(!c.due(0), "nothing written since start: not due");
        assert!(c.due(1), "never synced + bytes on disk: due");
        c.mark(1);
        assert!(!c.due(2), "fresh sync, tiny delta: not due");
        assert!(
            c.due(1 + FSYNC_CADENCE_BYTES),
            "byte budget since sync: due"
        );
    }

    /// The proxy scheme gate: http/https (with optional port and userinfo)
    /// pass; the socks family, other schemes, scheme-less URLs, the empty
    /// URL, and missing hosts are refused by name — and a refused URL with
    /// credentials never echoes the userinfo (no-echo law).
    #[test]
    fn proxy_scheme_validation_unit() {
        for ok in [
            "http://127.0.0.1:8080",
            "http://proxy.corp",
            "https://127.0.0.1:3128",
            "HTTP://127.0.0.1:8080",
            "http://user:secret@127.0.0.1:8080",
        ] {
            assert!(validate_proxy_url(ok).is_ok(), "must accept {ok}");
        }
        for (bad, needle) in [
            ("socks5://127.0.0.1:1080", "socks"),
            ("socks4://127.0.0.1:1080", "socks"),
            ("socks4a://127.0.0.1:1080", "socks"),
            ("socks://127.0.0.1:1080", "socks"),
            ("ftp://127.0.0.1:21", "not http"),
            ("127.0.0.1:1080", "no scheme"),
            ("", "empty"),
            ("http://", "no host"),
            ("http://user:secret@", "no host"),
        ] {
            match validate_proxy_url(bad) {
                Err(DlError::BadProxy { reason }) => {
                    assert!(
                        reason.contains(needle),
                        "{bad:?} refused but the reason must name it ({needle}): {reason}"
                    );
                }
                other => panic!("expected BadProxy for {bad:?}, got {other:?}"),
            }
        }
        // No-echo law: userinfo never leaks into the reason.
        match validate_proxy_url("socks5://alice:hunter2@127.0.0.1:1080") {
            Err(DlError::BadProxy { reason }) => {
                assert!(!reason.contains("alice"), "userinfo echoed: {reason}");
                assert!(!reason.contains("hunter2"), "password echoed: {reason}");
            }
            other => panic!("expected BadProxy, got {other:?}"),
        }
    }
}
