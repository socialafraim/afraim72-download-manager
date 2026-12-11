//! Ported from src/Afraim72.Core/Models.cs — engine data models.
//! C# Guid -> uuid::Uuid; DateTime -> chrono DateTime<Utc>.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

/// Ported from Models.cs::DownloadState
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DownloadState {
    #[default]
    Queued,
    Probing,
    Downloading,
    Assembling,
    Paused,
    Completed,
    Failed,
    Missing,
}

/// Ported from Models.cs::FinishAction
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FinishAction {
    #[default]
    Nothing,
    ExitApp,
    ShutdownPc,
    Hibernate,
}

/// Ported from Models.cs::SegmentState — one byte range of the item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SegmentState {
    pub index: i32,
    pub start: i64,
    pub end: i64,
    pub received: i64,
    pub done: bool,
}

impl SegmentState {
    pub fn new(index: i32, start: i64, end: i64) -> Self {
        Self {
            index,
            start,
            end,
            received: 0,
            done: false,
        }
    }
    /// Inclusive byte span length.
    pub fn span(&self) -> i64 {
        self.end - self.start + 1
    }
    /// Bytes still missing in this segment.
    pub fn remaining(&self) -> i64 {
        (self.span() - self.received).max(0)
    }
}

/// Ported from Models.cs::ProxySettings.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProxySettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: i32,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub password: String,
}

impl ProxySettings {
    /// Ported from ProxyAddressTests: plain host -> http://host:port/; a scheme typed in the
    /// host field survives; a port written in the host field wins over the port field;
    /// unsupported schemes are refused instead of guessed; empty host refused.
    pub fn address(&self) -> Result<Url, String> {
        let host = self.host.trim();
        if host.is_empty() {
            return Err("proxy host is empty".into());
        }
        let (scheme, rest) = match host.split_once("://") {
            Some((s, r)) => (s.to_ascii_lowercase(), r.to_string()),
            None => ("http".to_string(), host.to_string()),
        };
        if !matches!(scheme.as_str(), "http" | "https" | "socks4" | "socks5") {
            return Err(format!("unsupported proxy scheme: {scheme}"));
        }
        // port written in the host field wins over the port field
        let (host_part, port) = match rest.rsplit_once(':') {
            Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty() => {
                let parsed: i32 = p.parse().map_err(|_| "bad proxy port".to_string())?;
                (h.to_string(), parsed)
            }
            _ => (rest.clone(), self.port),
        };
        if !(1..=65535).contains(&port) {
            return Err(format!("impossible proxy port: {port}"));
        }
        if host_part.trim().is_empty() {
            return Err("proxy host is empty".into());
        }
        Url::parse(&format!("{scheme}://{host_part}:{port}")).map_err(|e| e.to_string())
    }
}

/// Ported from Models.cs::QueueConfig.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueConfig {
    /// R7: the stable id an item points at. `builtin:main` for the queue that ships with
    /// the app, `custom:<slug>` for one the user adds. A name is only a label.
    #[serde(default)]
    pub id: String,
    #[serde(default = "default_queue_name")]
    pub name: String,
    #[serde(default)]
    pub max_concurrent: i32,
    #[serde(default)]
    pub speed_limit_kbps: i32,
    #[serde(default)]
    pub on_finish: FinishAction,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_queue_name() -> String {
    "Main".into()
}
fn default_true() -> bool {
    true
}

impl Default for QueueConfig {
    fn default() -> Self {
        Self {
            id: "builtin:main".into(),
            name: default_queue_name(),
            max_concurrent: 3,
            speed_limit_kbps: 0,
            on_finish: FinishAction::Nothing,
            enabled: true,
        }
    }
}

/// Ported from Models.cs::Category — download categories with site/extension rules.
/// R3 transfer (R7 line: multi-level categories): `parent` names the parent category
/// (empty = top level); nested folders derive by joining the parent's folder chain.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    /// R7: the stable id an item points at (`builtin:video`, `custom:<slug>`). Renaming a
    /// category must not move anything that already points at it, so the pointer is this
    /// id and the name is only a label.
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub site_pattern: String,
    #[serde(default)]
    pub parent: String,
}

/// Ported from Models.cs::SiteLogin — per-host credentials.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteLogin {
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub password_storage: String,
}

/// Ported from Models.cs::HostLimit — per-host concurrency/speed caps.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostLimit {
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub max_connections: i32,
    #[serde(default)]
    pub speed_limit_kbps: i32,
}

/// Ported from Models.cs::DownloadItem — one download job with its segments.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadItem {
    #[serde(default = "new_guid")]
    pub id: Uuid,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub password_storage: String,
    #[serde(default)]
    pub state: DownloadState,
    #[serde(default)]
    pub total_size: i64,
    #[serde(default)]
    pub kind: String,
    #[serde(default = "default_queue")]
    pub queue: String,
    #[serde(default = "default_true")]
    pub auto_start: bool,
    #[serde(default = "default_segments")]
    pub segments_planned: i32,
    #[serde(default = "default_sync")]
    pub sync_interval_hours: i64,
    #[serde(default)]
    pub referer: String,
    #[serde(default)]
    pub cookies: String,
    #[serde(default)]
    pub expected_hash: String,
    /// True once the checksum-sidecar search has run for this item (found or not), so a
    /// resume does not repeat it against the same host.
    #[serde(default)]
    pub sidecar_searched: bool,
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub finished_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub error: String,
    #[serde(default)]
    pub seg: Vec<SegmentState>,
    #[serde(default)]
    pub in_flight: i64,
    #[serde(default)]
    pub video_received: i64,
    #[serde(default)]
    pub is_torrent: bool,
    #[serde(default)]
    pub infohash: String,
    #[serde(default)]
    pub priority: i32,
    /// R2-03: per-item speed cap in bytes/sec; 0 = unlimited (engine default). The
    /// serde default keeps old downloads.json files loadable.
    #[serde(default)]
    pub limit_bps: i64,
    /// R3 transfer (R7 line: tags + set_category + advanced search): user tags on one
    /// item; the serde default keeps old downloads.json files loadable.
    #[serde(default)]
    pub tags: Vec<String>,
    /// R3 transfer (R7 line: mirrors failover): fallback URLs tried in order when the
    /// primary URL fails at the worker level. Empty = no failover.
    #[serde(default)]
    pub mirrors: Vec<String>,
    /// R3 transfer (R9 line: per-item proxy): a proxy URL that overrides the global
    /// settings.proxy for this item only. Empty = use the global proxy.
    #[serde(default)]
    pub proxy: String,
    /// The sources that actually served bytes for this item, in the order the engine
    /// recorded them. Written from the worker's own success path — a source that was
    /// merely planned and never served is not listed.
    #[serde(default)]
    pub sources_used: Vec<String>,
    /// True when this item ran on mirrors that could not be proven to be the same file as
    /// anything else (no original link to compare against and no expected hash), so it was
    /// served by ONE unverified source rather than mixed with another. Visible on the item
    /// instead of being silent.
    #[serde(default)]
    pub unverified_single: bool,
    /// True once a dead-link re-resolve has been tried for this item, so one expiry is
    /// handled once instead of on every retry.
    #[serde(default)]
    pub refresh_attempted: bool,
    /// True when the address died and no re-resolve could find the same file: the item is
    /// waiting for the browser to hand over a new address, and says so.
    #[serde(default)]
    pub needs_refresh: bool,
    /// R5-TR-C (item 23 — pending_name): a rename queued for an ACTIVE item. Written by
    /// move_rename while the item is downloading (name-only change, disk untouched) and
    /// applied to file_name ONLY after a verified assembly in tick(); old downloads.json
    /// files without the field load unchanged (serde default).
    #[serde(default)]
    pub pending_name: String,
    /// R5-TR-C (AR-13 — honest pause authorship): who last paused the item —
    /// "schedule" (the start seam refused to spawn under an active 0-kbps window),
    /// "user" (a manual pause), or "" (never paused / running). The tick auto-resume
    /// restores ONLY `schedule` items when the window ends; a `user` item is never
    /// auto-resumed. serde default keeps old JSON loadable.
    #[serde(default)]
    pub paused_by: String,
}

/// R3 transfer (R8 line: duplicate policies): what `add` does when the same URL
/// already exists in the store. `Ask` refuses with an explicit `duplicate-ask:`
/// prefix so a UI can present the question; `Resume` re-uses the existing record;
/// `Numbered` picks a fresh `(n)`-numbered file name; `Allow` stores a second record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DuplicatePolicy {
    Ask,
    #[default]
    Resume,
    Numbered,
    Allow,
}

impl DuplicatePolicy {
    /// Parses the RPC/CLI spelling (case-insensitive); unknown names are refused,
    /// never guessed.
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "ask" => Ok(Self::Ask),
            "resume" => Ok(Self::Resume),
            "numbered" => Ok(Self::Numbered),
            "allow" => Ok(Self::Allow),
            other => Err(format!(
                "unknown duplicate policy {other:?} (expected ask|resume|numbered|allow)"
            )),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Resume => "resume",
            Self::Numbered => "numbered",
            Self::Allow => "allow",
        }
    }
}

fn new_guid() -> Uuid {
    Uuid::new_v4()
}
fn default_queue() -> String {
    "Main".into()
}
fn default_segments() -> i32 {
    1
}
fn default_sync() -> i64 {
    24
}

impl Default for DownloadItem {
    fn default() -> Self {
        Self {
            id: new_guid(),
            url: String::new(),
            file_name: String::new(),
            folder: String::new(),
            category: "Unspecified".into(),
            description: String::new(),
            user: String::new(),
            password_storage: String::new(),
            state: DownloadState::Queued,
            total_size: -1,
            kind: "file".into(),
            queue: default_queue(),
            auto_start: true,
            segments_planned: 1,
            sync_interval_hours: default_sync(),
            referer: String::new(),
            cookies: String::new(),
            sources_used: Vec::new(),
            unverified_single: false,
            refresh_attempted: false,
            needs_refresh: false,
            expected_hash: String::new(),
            sidecar_searched: false,
            created_at: Some(Utc::now()),
            finished_at: None,
            error: String::new(),
            seg: Vec::new(),
            in_flight: 0,
            video_received: 0,
            is_torrent: false,
            infohash: String::new(),
            priority: 0,
            limit_bps: 0,
            tags: Vec::new(),
            mirrors: Vec::new(),
            proxy: String::new(),
            pending_name: String::new(),
            paused_by: String::new(),
        }
    }
}

impl DownloadItem {
    /// R3 transfer (R8 line: numbered duplicate policy): the first free variant of
    /// `base(name).(n)ext` that is neither on disk nor already used by another item
    /// writing into the same folder. Pure function; the caller owns persistence.
    pub fn numbered_name(&self, taken: &dyn Fn(&str) -> bool) -> String {
        let name = &self.file_name;
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
            _ => (name.clone(), String::new()),
        };
        for n in 1..=999u32 {
            let candidate = format!("{stem}({n}){ext}");
            if !taken(&candidate) {
                return candidate;
            }
        }
        format!("{stem}({}){ext}", chrono::Utc::now().format("%Y%m%d%H%M%S"))
    }
}

impl DownloadItem {
    pub fn is_active(&self) -> bool {
        matches!(
            self.state,
            DownloadState::Probing | DownloadState::Downloading | DownloadState::Assembling
        )
    }
    /// Aggregates segment bytes plus in-flight bytes (models_tests).
    pub fn received(&self) -> i64 {
        if self.kind == "video" {
            return self.video_received;
        }
        self.seg.iter().map(|s| s.received).sum::<i64>() + self.in_flight
    }
    /// Percent 0..=100 computed from real measured bytes only.
    pub fn percent(&self) -> f64 {
        if self.total_size <= 0 {
            return 0.0;
        }
        ((self.received() as f64 / self.total_size as f64) * 100.0).clamp(0.0, 100.0)
    }
    /// Full destination path.
    pub fn full_path(&self) -> std::path::PathBuf {
        std::path::Path::new(&self.folder).join(&self.file_name)
    }
    /// The C# builder used by the add dialog (Models.cs ctor overload).
    pub fn new(
        url: &str,
        file_name: &str,
        folder: &str,
        category: &str,
        description: &str,
        user: Option<&str>,
        pass: Option<&str>,
    ) -> Self {
        Self {
            url: url.into(),
            file_name: file_name.into(),
            folder: folder.into(),
            category: category.into(),
            description: description.into(),
            user: user.map(str::to_string).unwrap_or_default(),
            password_storage: pass.map(str::to_string).unwrap_or_default(),
            ..Self::default()
        }
    }
}

/// R7: the slug an id is built from — lowercased, letters and digits kept (Arabic names
/// keep their letters), every other run of characters collapsed to one dash. Two names
/// that slug alike are disambiguated by the caller, never silently merged.
pub fn slug_of(name: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for ch in name.trim().chars() {
        if ch.is_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
        } else {
            pending_dash = true;
        }
    }
    if out.is_empty() {
        "item".to_string()
    } else {
        out
    }
}

/// The six categories that ship with the app, by canonical name.
pub const BUILTIN_CATEGORY_NAMES: [&str; 6] = [
    "Video",
    "Music",
    "Documents",
    "Archives",
    "Programs",
    "Images",
];

/// The built-in id a name belongs to, when it is one of the six shipped names.
pub fn builtin_category_id(name: &str) -> Option<String> {
    BUILTIN_CATEGORY_NAMES
        .iter()
        .find(|n| n.eq_ignore_ascii_case(name.trim()))
        .map(|n| format!("builtin:{}", slug_of(n)))
}

/// The built-in id the main queue's name belongs to.
pub fn builtin_queue_id(name: &str) -> Option<String> {
    if name.trim().eq_ignore_ascii_case("Main") {
        Some("builtin:main".to_string())
    } else {
        None
    }
}

fn unique_custom(name: &str, taken: &[String]) -> String {
    let base = format!("custom:{}", slug_of(name));
    if !taken.contains(&base) {
        return base;
    }
    let mut n = 2u32;
    loop {
        let candidate = format!("{base}-{n}");
        if !taken.contains(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

impl Category {
    /// The id an item points at. A file written before ids existed has an empty one here
    /// and falls back to its own slug; `assign_category_ids` is what freezes a real id.
    pub fn id_or_slug(&self) -> String {
        if self.id.trim().is_empty() {
            format!("custom:{}", slug_of(&self.name))
        } else {
            self.id.clone()
        }
    }
}

impl QueueConfig {
    pub fn id_or_slug(&self) -> String {
        if self.id.trim().is_empty() {
            format!("custom:{}", slug_of(&self.name))
        } else {
            self.id.clone()
        }
    }
}

/// Fills in every missing category id. A built-in name takes the built-in id only while
/// nothing else holds it, so a user's own "Video" lands on `custom:video` instead of
/// silently becoming the shipped category; two custom entries that slug alike get -2, -3.
pub fn assign_category_ids(cats: &mut [Category]) {
    let mut taken: Vec<String> = cats
        .iter()
        .filter(|c| !c.id.trim().is_empty())
        .map(|c| c.id.clone())
        .collect();
    for c in cats.iter_mut() {
        if !c.id.trim().is_empty() {
            continue;
        }
        let id = match builtin_category_id(&c.name) {
            Some(builtin) if !taken.contains(&builtin) => builtin,
            _ => unique_custom(&c.name, &taken),
        };
        taken.push(id.clone());
        c.id = id;
    }
}

/// The same rule for queues.
pub fn assign_queue_ids(queues: &mut [QueueConfig]) {
    let mut taken: Vec<String> = queues
        .iter()
        .filter(|q| !q.id.trim().is_empty())
        .map(|q| q.id.clone())
        .collect();
    for q in queues.iter_mut() {
        if !q.id.trim().is_empty() {
            continue;
        }
        let id = match builtin_queue_id(&q.name) {
            Some(builtin) if !taken.contains(&builtin) => builtin,
            _ => unique_custom(&q.name, &taken),
        };
        taken.push(id.clone());
        q.id = id;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // reason: test helper consumed by platform-gated tests, unused on this platform
    #[allow(dead_code)]
    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("a72-models-{tag}-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_default_item_is_unspecified_file_in_main_queue() {
        let it = DownloadItem::default();
        assert_eq!(it.category, "Unspecified");
        assert_eq!(it.total_size, -1);
        assert_eq!(it.kind, "file");
        assert_eq!(it.queue, "Main");
        assert!(it.auto_start);
        assert_eq!(it.segments_planned, 1);
        assert_eq!(it.sync_interval_hours, 24);
        assert!(!it.is_active());
    }

    #[test]
    fn received_aggregates_segments_and_inflight() {
        let mut it = DownloadItem {
            total_size: 100,
            seg: vec![SegmentState::new(0, 0, 49), SegmentState::new(1, 50, 99)],
            ..Default::default()
        };
        it.seg[0].received = 10;
        it.seg[1].received = 20;
        it.in_flight = 5;
        assert_eq!(it.received(), 35);
    }

    #[test]
    fn item_roundtrips_through_json_with_guid_and_state() {
        let it = DownloadItem::default();
        let json = serde_json::to_string(&it).unwrap();
        let back: DownloadItem = serde_json::from_str(&json).unwrap();
        assert_eq!(back.id, it.id);
        assert_eq!(back.state, DownloadState::Queued);
    }

    // --- ProxyAddressTests, ported by name ---

    fn proxy(host: &str, port: i32) -> ProxySettings {
        ProxySettings {
            host: host.into(),
            port,
            ..Default::default()
        }
    }

    #[test]
    fn a_plain_host_stays_an_http_proxy_on_the_port_field() {
        assert_eq!(
            proxy("127.0.0.1", 8099).address().unwrap().as_str(),
            "http://127.0.0.1:8099/"
        );
    }

    #[test]
    fn the_scheme_typed_in_the_host_field_survives() {
        let address = proxy("socks5://127.0.0.1", 1080).address().unwrap();
        assert_eq!(address.scheme(), "socks5");
        assert_eq!(address.port(), Some(1080));
        assert_eq!(address.host_str(), Some("127.0.0.1"));
    }

    #[test]
    fn a_port_written_in_the_host_field_wins_over_the_port_field() {
        let address = proxy("socks4://proxy.local:9050", 8080).address().unwrap();
        assert_eq!(address.port(), Some(9050));
        assert_eq!(address.scheme(), "socks4");
    }

    #[test]
    fn an_unsupported_scheme_is_refused_instead_of_guessed() {
        for host in ["ftp://proxy.local", "gopher://proxy.local"] {
            assert!(proxy(host, 8080)
                .address()
                .unwrap_err()
                .contains("unsupported proxy scheme"));
        }
    }

    #[test]
    fn an_empty_host_is_refused() {
        assert!(proxy("  ", 8080).address().is_err());
    }

    #[test]
    fn an_impossible_port_is_refused() {
        assert!(proxy("127.0.0.1", 70000).address().is_err());
    }

    // --- R3 transfer: duplicate policy + tags/mirrors/proxy fields ---

    #[test]
    fn duplicate_policy_parses_the_four_names_and_refuses_others() {
        assert_eq!(DuplicatePolicy::parse("Ask").unwrap(), DuplicatePolicy::Ask);
        assert_eq!(
            DuplicatePolicy::parse("resume").unwrap(),
            DuplicatePolicy::Resume
        );
        assert_eq!(
            DuplicatePolicy::parse("numbered").unwrap(),
            DuplicatePolicy::Numbered
        );
        assert_eq!(
            DuplicatePolicy::parse("ALLOW").unwrap(),
            DuplicatePolicy::Allow
        );
        assert!(DuplicatePolicy::parse("overwrite").is_err());
        assert!(DuplicatePolicy::parse("").is_err());
    }

    #[test]
    fn new_fields_roundtrip_through_json_for_old_files() {
        // an old downloads.json row without tags/mirrors/proxy must still load
        let old = r#"{"url":"https://x.test/a.zip","file_name":"a.zip","folder":"/tmp","category":"Unspecified"}"#;
        let item: DownloadItem = serde_json::from_str(old).unwrap();
        assert!(item.tags.is_empty());
        assert!(item.mirrors.is_empty());
        assert!(item.proxy.is_empty());
        let it = DownloadItem {
            tags: vec!["work".into(), "مهم".into()],
            mirrors: vec!["https://mirror.test/a.zip".into()],
            proxy: "socks5://127.0.0.1:9050".into(),
            ..Default::default()
        };
        let json = serde_json::to_string(&it).unwrap();
        let back: DownloadItem = serde_json::from_str(&json).unwrap();
        assert_eq!(back.tags, vec!["work", "مهم"]);
        assert_eq!(back.mirrors.len(), 1);
        assert_eq!(back.proxy, "socks5://127.0.0.1:9050");
    }

    #[test]
    fn numbered_name_skips_taken_variants_and_is_stable() {
        let taken = |n: &str| n == "a(1).zip";
        let mut it = DownloadItem {
            file_name: "a.zip".into(),
            ..Default::default()
        };
        assert_eq!(it.numbered_name(&taken), "a(2).zip");
        let none = |_: &str| false;
        assert_eq!(it.numbered_name(&none), "a(1).zip");
        it.file_name = "noext".into();
        assert_eq!(it.numbered_name(&none), "noext(1)");
    }
}
