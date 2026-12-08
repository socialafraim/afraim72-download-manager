//! settings — Rust store with schema_version migrations + atomic save
//! (temp file → fsync → rename; V2-NOTE row: "a72-* localStorage → real Rust store
//! with schema_version migrations"). Never lose the dirty flag on failure
//! (j-round lesson): the mark clears only after the bytes are durable.
//! Schema v3 (D14-1/2/3 + H-6): categories become typed `CategoryCfg` rows
//! (subcategories, Auto-TMM, per-category save path) and `save_roots` bounds
//! where category paths may land (anti path-traversal, see organize.rs).
//! Schema v4 (D14 + O-3 + alt-speed): watched folders (`WatchedFolderCfg`,
//! .a72list/.txt drops), alt-speed windows (`sched::AltSpeedWindow`, H-5 civil
//! time) and the watched-scan interval.
//! Schema v5 (R8-5/6/7): the duplicate-URL policy (`duplicate_policy`, default
//! "allow" — the historical behavior, no new default gate) and the optional
//! post-completion command (`on_complete_command`, run shell-less after a
//! download finishes).
//! Schema v6 (R9 cycle-3): the optional download proxy (`proxy_url`, default
//! null = direct connections). Validation law: `Some(url)` must be an
//! http:// or https:// URL with a non-empty host (the SAME structural rule
//! the transport layer enforces before any request, reimplemented here —
//! settings never imports download internals); anything else is a NAMED
//! load/set error ("bad-proxy-url: …"). `None` is always valid.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: u64 = 6;

/// Duplicate-policy default (R8-5): "allow" — every duplicate URL just adds a
/// second item, exactly the pre-R8 behavior. Never a silent default change.
pub fn default_duplicate_policy() -> String {
    "allow".to_string()
}

/// Structural proxy-URL check (R9 cycle-3) — the BARE reasons, shared by the
/// named settings wrapper ([`validate_proxy_url_opt`]) and the engine's
/// per-add gate (engine::add_checked_with_proxy). The SAME rule the transport
/// layer enforces before any request: the scheme must be http:// or
/// https:// (socks named explicitly — not supported in this build), and a
/// non-empty host must follow (optional user:password@ userinfo allowed).
/// The URL value NEVER appears in a reason (no-echo law — it may carry
/// userinfo); only the scheme token is quoted.
pub(crate) fn proxy_url_reason(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("the proxy URL is empty".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err(match trimmed.split_once("://") {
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
        });
    }
    let after_scheme = trimmed.split_once("://").map(|(_, r)| r).unwrap_or(trimmed);
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    // userinfo (user:password@) is allowed but NEVER echoed — stripped
    // before any check that could name the host.
    let host = authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority);
    if host.is_empty() {
        return Err("the proxy URL has no host".to_string());
    }
    Ok(())
}

/// Named settings-level validation for `proxy_url` (R9 cycle-3). `None` is
/// always valid (direct connections). `Some(url)` must pass the structural
/// rule above — anything else refuses with "bad-proxy-url: <reason>",
/// consistent with the other named settings errors. Called from Store::load
/// (after typed deserialization) and from the engine's runtime setter, so a
/// runtime change can never drift from what a restart would accept.
pub fn validate_proxy_url_opt(v: &Option<String>) -> Result<(), String> {
    match v {
        None => Ok(()),
        Some(url) => proxy_url_reason(url).map_err(|why| format!("bad-proxy-url: {why}")),
    }
}

/// Named validation for `duplicate_policy` (R8-5): the only lawful values are
/// "ask" | "numbered" | "resume" | "allow" — the same set engine::DuplicatePolicy
/// parses. Unknown values are refused BY NAME at load time (never silently
/// coerced to a default). Called from Store::load after typed deserialization.
pub fn validate_duplicate_policy(v: &str) -> Result<(), String> {
    match v {
        "ask" | "numbered" | "resume" | "allow" => Ok(()),
        other => Err(format!(
            "unknown duplicate_policy: {other:?} (expected ask|numbered|resume|allow)"
        )),
    }
}

/// One category row (schema v3). `parent` names another category (tree),
/// `save_path` is the per-category destination (absolute or relative to
/// `downloads_dir`), `auto_tmm` marks the category as Auto-TMM-managed:
/// its save path follows the category definition automatically instead of
/// being chosen per download (H-6 policy field).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CategoryCfg {
    pub name: String,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub save_path: Option<String>,
    #[serde(default)]
    pub auto_tmm: bool,
}

/// One watched-folder row (schema v4, D14 + O-3): the scanner watches `path`
/// for dropped files whose extension is in `exts` (case-insensitive).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WatchedFolderCfg {
    pub path: String,
    /// Extensions to pick up, e.g. ".a72list", ".txt".
    #[serde(default = "default_watch_exts")]
    pub exts: Vec<String>,
}

/// Watched-folder default extensions: .a72list lists (O-3) + plain URL lists.
pub fn default_watch_exts() -> Vec<String> {
    [".a72list", ".txt"].iter().map(|s| s.to_string()).collect()
}

/// Watched-scan cadence default (60s) — the daemon re-reads it every tick.
pub fn default_watch_interval_secs() -> u64 {
    60
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QueueCfg {
    pub name: String,
    pub quota_gb: Option<f64>, // STAGE 10 item 6 — queue quota in GB
    pub on_finish: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub schema_version: u64,
    pub downloads_dir: String,
    pub max_connections: usize,        // cap 1..=64
    pub retries_per_file: u32,         // default 3 (01-MASTER §2)
    pub speed_limit_kbps: Option<u64>, // opt-in only — never silent throttle
    pub clipboard_exts: Vec<String>,   // default .mp4,.zip,.iso,.pdf,.exe
    pub queues: Vec<QueueCfg>,
    pub categories: Vec<CategoryCfg>,
    /// Allowed base directories for category save paths (H-6 guard; the
    /// enforcement lives in organize::ensure_path_under_root).
    pub save_roots: Vec<String>,
    /// Watched folders (D14 + O-3): .a72list/.txt drops imported by the
    /// scanner (watched.rs).
    #[serde(default)]
    pub watched_folders: Vec<WatchedFolderCfg>,
    /// Alt-speed windows (9-GUI-5): matched in civil time computed from unix
    /// + the configured UTC offset — the engine never invents local time (H-5).
    #[serde(default)]
    pub alt_speed_windows: Vec<crate::sched::AltSpeedWindow>,
    /// Watched-folder scan cadence in seconds (default 60).
    #[serde(default = "default_watch_interval_secs")]
    pub watch_interval_secs: u64,
    /// Duplicate-URL policy (R8-5): "ask" | "numbered" | "resume" | "allow".
    /// The engine parses it via engine::DuplicatePolicy; an unknown value is a
    /// named load error (validate_duplicate_policy).
    #[serde(default = "default_duplicate_policy")]
    pub duplicate_policy: String,
    /// Post-completion command (R8-7): an argv-style line whose {path} {name}
    /// {url} {sha256} {category} placeholders are substituted per completed
    /// download and which is spawned WITHOUT a shell. `None` = hook silent.
    #[serde(default)]
    pub on_complete_command: Option<String>,
    /// Optional download proxy (R9 cycle-3, schema v6): an http:// or
    /// https:// URL every download rides — the engine stamps it onto every
    /// spawn/resume (a per-add override wins, see engine::add_checked_with_proxy).
    /// `None`/null = direct connections. Validated BY NAME at load AND at set
    /// (validate_proxy_url_opt → "bad-proxy-url: …"); the value may carry
    /// userinfo and is never logged or echoed (no-echo law).
    #[serde(default)]
    pub proxy_url: Option<String>,
    pub bridge_token: Option<String>,             // 64-hex
    pub auto_pair_window_open_until: Option<u64>, // unix secs
    pub language: String, // "en" | "ar" (8 langs in the full build; live: en+ar)
}

impl Default for Settings {
    fn default() -> Self {
        let downloads_dir = "downloads".to_string();
        Settings {
            schema_version: SCHEMA_VERSION,
            downloads_dir: downloads_dir.clone(),
            max_connections: crate::MAX_CONNECTIONS,
            retries_per_file: 3,
            speed_limit_kbps: None,
            clipboard_exts: [".mp4", ".zip", ".iso", ".pdf", ".exe"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            queues: vec![QueueCfg {
                name: "main".into(),
                quota_gb: None,
                on_finish: None,
            }],
            categories: ["Video", "Documents", "Music", "Programs", "Torrents"]
                .iter()
                .map(|name| CategoryCfg {
                    name: (*name).to_string(),
                    parent: None,
                    save_path: None,
                    auto_tmm: false,
                })
                .collect(),
            save_roots: vec![downloads_dir],
            watched_folders: Vec::new(),
            alt_speed_windows: Vec::new(),
            watch_interval_secs: default_watch_interval_secs(),
            duplicate_policy: default_duplicate_policy(),
            on_complete_command: None,
            proxy_url: None,
            bridge_token: None,
            auto_pair_window_open_until: None,
            language: "en".into(),
        }
    }
}

pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn at(path: impl Into<PathBuf>) -> Store {
        Store { path: path.into() }
    }

    /// Load settings, migrating older schema versions forward (one direction
    /// only — AC-6). The raw JSON is parsed to a `Value` first so migrations
    /// run deterministically BEFORE typed deserialization (v1/v2 files carry
    /// categories as plain strings that v3 cannot deserialize directly).
    /// A MISSING file yields defaults; any OTHER read failure (e.g. the path
    /// is a directory, permissions) is a named error — never a silent reset.
    pub fn load(&self) -> std::io::Result<Settings> {
        let txt = match fs::read_to_string(&self.path) {
            Ok(txt) => txt,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Settings::default());
            }
            Err(e) => {
                return Err(std::io::Error::new(
                    e.kind(),
                    format!("settings unreadable: {e}"),
                ))
            }
        };
        let mut v: serde_json::Value =
            serde_json::from_str(&txt).map_err(|e| bad(&format!("corrupt settings: {e}")))?;
        let sv = schema_version_of(&v)?;
        if sv > SCHEMA_VERSION {
            return Err(bad(
                "settings from a newer version — refusing (one-way migrations)",
            ));
        }
        migrate_value(&mut v)?;
        let s: Settings =
            serde_json::from_value(v).map_err(|e| bad(&format!("corrupt settings: {e}")))?;
        validate_duplicate_policy(&s.duplicate_policy).map_err(|e| bad(&e))?;
        // R9 cycle-3: the proxy is validated by the SAME named rule here as at
        // the engine's runtime setter — a hand-edited file can never land a
        // value a restart of the setter would refuse.
        validate_proxy_url_opt(&s.proxy_url).map_err(|e| bad(&e))?;
        Ok(s)
    }

    /// Atomic save: write sibling temp file, fsync, rename over target.
    /// The "saved" result is returned only after durability.
    pub fn save(&self, s: &Settings) -> std::io::Result<()> {
        let tmp = self.path.with_extension("tmp");
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(serde_json::to_string_pretty(s).unwrap().as_bytes())?;
            f.sync_all()?;
        }
        fs::rename(&tmp, &self.path)?;
        // fsync the directory so the rename itself is durable (journal lesson).
        if let Some(parent) = self.path.parent() {
            if let Ok(d) = fs::File::open(parent) {
                let _ = d.sync_all();
            }
        }
        Ok(())
    }
}

fn schema_version_of(v: &serde_json::Value) -> std::io::Result<u64> {
    match v.get("schema_version") {
        None => Err(bad("settings file has no schema_version")),
        Some(x) => x
            .as_u64()
            .ok_or_else(|| bad("settings schema_version is not a number")),
    }
}

/// In-JSON migrations v1→v2→v3→v4→v5→v6, one-way, applied before typed deserialization.
fn migrate_value(v: &mut serde_json::Value) -> std::io::Result<()> {
    let mut sv = schema_version_of(v)?;
    if sv < 2 {
        // v1→v2: clipboard list defaults filled if missing/empty; token
        // migrated as-is.
        let obj = v
            .as_object_mut()
            .ok_or_else(|| bad("corrupt settings: not a JSON object"))?;
        let clipboard_empty = obj
            .get("clipboard_exts")
            .and_then(|x| x.as_array())
            .map(|a| a.is_empty())
            .unwrap_or(true);
        if clipboard_empty {
            let defaults = Settings::default().clipboard_exts;
            obj.insert("clipboard_exts".into(), serde_json::json!(defaults));
        }
        obj.insert("schema_version".into(), serde_json::json!(2));
        sv = 2;
    }
    if sv < 3 {
        // v2→v3: categories were an array of STRINGS → map each to a full
        // CategoryCfg row (parent/save_path unset, Auto-TMM off); save_roots
        // defaults from the file's downloads_dir. Objects already present are
        // kept verbatim (a hand-edited file may already carry typed rows).
        let obj = v
            .as_object_mut()
            .ok_or_else(|| bad("corrupt settings: not a JSON object"))?;
        if !obj.contains_key("categories") {
            obj.insert("categories".into(), serde_json::json!([]));
        }
        if let Some(arr) = obj.get_mut("categories").and_then(|x| x.as_array_mut()) {
            let converted: Vec<serde_json::Value> = arr
                .iter()
                .map(|c| match c {
                    serde_json::Value::String(name) => serde_json::json!({
                        "name": name,
                        "parent": null,
                        "save_path": null,
                        "auto_tmm": false,
                    }),
                    other => other.clone(),
                })
                .collect();
            *arr = converted;
        }
        if !obj.contains_key("save_roots") {
            let downloads_dir = obj
                .get("downloads_dir")
                .and_then(|x| x.as_str())
                .unwrap_or("downloads")
                .to_string();
            obj.insert("save_roots".into(), serde_json::json!([downloads_dir]));
        }
        obj.insert("schema_version".into(), serde_json::json!(3));
    }
    if sv < 4 {
        // v3→v4: watched folders, alt-speed windows and the scan interval did
        // not exist — insert the neutral defaults when missing (a hand-edited
        // file may already carry them; existing values are kept verbatim).
        let obj = v
            .as_object_mut()
            .ok_or_else(|| bad("corrupt settings: not a JSON object"))?;
        if !obj.contains_key("watched_folders") {
            obj.insert("watched_folders".into(), serde_json::json!([]));
        }
        if !obj.contains_key("alt_speed_windows") {
            obj.insert("alt_speed_windows".into(), serde_json::json!([]));
        }
        if !obj.contains_key("watch_interval_secs") {
            obj.insert("watch_interval_secs".into(), serde_json::json!(60));
        }
        obj.insert("schema_version".into(), serde_json::json!(4));
    }
    if sv < 5 {
        // v4→v5 (R8-5/7): duplicate policy and the post-completion command did
        // not exist — insert the neutral defaults when missing (a hand-edited
        // file may already carry them; existing values are kept verbatim).
        let obj = v
            .as_object_mut()
            .ok_or_else(|| bad("corrupt settings: not a JSON object"))?;
        if !obj.contains_key("duplicate_policy") {
            obj.insert("duplicate_policy".into(), serde_json::json!("allow"));
        }
        if !obj.contains_key("on_complete_command") {
            obj.insert("on_complete_command".into(), serde_json::Value::Null);
        }
        obj.insert("schema_version".into(), serde_json::json!(5));
    }
    if sv < 6 {
        // v5→v6 (R9 cycle-3): the download proxy did not exist — inject null
        // (direct connections) when missing; a hand-edited file may already
        // carry the key (even an explicit null) and is kept verbatim.
        let obj = v
            .as_object_mut()
            .ok_or_else(|| bad("corrupt settings: not a JSON object"))?;
        if !obj.contains_key("proxy_url") {
            obj.insert("proxy_url".into(), serde_json::Value::Null);
        }
        obj.insert("schema_version".into(), serde_json::json!(6));
    }
    Ok(())
}

fn bad(msg: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, msg)
}

pub fn default_dir_under(base: &Path) -> PathBuf {
    base.join("Afraim72")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_load_roundtrip_and_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("settings.json"));
        let mut s = store.load().unwrap();
        assert_eq!(s.max_connections, 64, "binding constant: 64 connections");
        assert_eq!(s.retries_per_file, 3);
        assert_eq!(s.schema_version, 6, "current schema v6");
        assert_eq!(s.proxy_url, None, "R9: direct connections by default");
        assert_eq!(s.watch_interval_secs, 60, "watched-scan default cadence");
        assert!(s.watched_folders.is_empty());
        assert!(s.alt_speed_windows.is_empty());
        assert_eq!(
            s.duplicate_policy, "allow",
            "R8-5 default: the historical allow behavior"
        );
        assert_eq!(s.on_complete_command, None, "R8-7 hook silent by default");
        assert_eq!(
            s.save_roots,
            vec!["downloads"],
            "save_roots default = downloads_dir"
        );
        assert_eq!(
            s.categories
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Video", "Documents", "Music", "Programs", "Torrents"],
            "same five default categories, now typed"
        );
        assert!(
            s.categories
                .iter()
                .all(|c| c.parent.is_none() && c.save_path.is_none() && !c.auto_tmm),
            "default rows carry no parent/path/Auto-TMM"
        );
        // Typed category fields survive a save/load roundtrip.
        s.downloads_dir = "/tmp/a72".into();
        s.categories[0].parent = Some("Documents".into());
        s.categories[0].save_path = Some("movies".into());
        s.categories[0].auto_tmm = true;
        store.save(&s).unwrap();
        let s2 = store.load().unwrap();
        assert_eq!(s2.downloads_dir, "/tmp/a72");
        assert_eq!(s2.categories[0].parent.as_deref(), Some("Documents"));
        assert_eq!(s2.categories[0].save_path.as_deref(), Some("movies"));
        assert!(s2.categories[0].auto_tmm);
        assert!(
            !dir.path().join("settings.json.tmp").exists(),
            "temp must be renamed away"
        );
    }

    #[test]
    fn migration_from_v1_is_one_way() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        // v1 fixture: categories are plain STRINGS, clipboard empty.
        std::fs::write(
            &p,
            r#"{"schema_version":1,"downloads_dir":"d","max_connections":64,"retries_per_file":3,"speed_limit_kbps":null,"clipboard_exts":[],"queues":[],"categories":["Video","Torrents"],"bridge_token":null,"auto_pair_window_open_until":null,"language":"en"}"#,
        )
        .unwrap();
        let store = Store::at(&p);
        let s = store.load().unwrap();
        assert_eq!(s.schema_version, 6, "v1 lands at the current schema");
        assert!(
            !s.clipboard_exts.is_empty(),
            "v1→v2 fills default clipboard exts"
        );
        assert_eq!(
            s.categories,
            vec![
                CategoryCfg {
                    name: "Video".into(),
                    parent: None,
                    save_path: None,
                    auto_tmm: false
                },
                CategoryCfg {
                    name: "Torrents".into(),
                    parent: None,
                    save_path: None,
                    auto_tmm: false
                },
            ],
            "v1 string categories become typed v3 rows"
        );
        assert_eq!(
            s.save_roots,
            vec!["d"],
            "save_roots default from downloads_dir"
        );
        // Newer-than-us must refuse.
        std::fs::write(&p, r#"{"schema_version":99}"#).unwrap();
        let err = store.load().unwrap_err();
        assert!(
            err.to_string().contains("newer version"),
            "refusal names the newer-version reason: {err}"
        );
    }

    #[test]
    fn migration_from_v2_types_categories_and_defaults_roots() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        // v2 fixture: clipboard already filled (post v1→v2), string categories,
        // no save_roots key at all (field did not exist in v2).
        std::fs::write(
            &p,
            r#"{"schema_version":2,"downloads_dir":"media/dl","max_connections":32,"retries_per_file":2,"speed_limit_kbps":null,"clipboard_exts":[".mp4"],"queues":[],"categories":["Series","Series HD"],"bridge_token":null,"auto_pair_window_open_until":null,"language":"ar"}"#,
        )
        .unwrap();
        let store = Store::at(&p);
        let s = store.load().unwrap();
        assert_eq!(s.schema_version, 6);
        assert_eq!(s.clipboard_exts, vec![".mp4"], "v2 clipboard kept as-is");
        assert_eq!(
            s.categories,
            vec![
                CategoryCfg {
                    name: "Series".into(),
                    parent: None,
                    save_path: None,
                    auto_tmm: false
                },
                CategoryCfg {
                    name: "Series HD".into(),
                    parent: None,
                    save_path: None,
                    auto_tmm: false
                },
            ],
        );
        assert_eq!(
            s.save_roots,
            vec!["media/dl"],
            "missing save_roots defaults from the file's downloads_dir"
        );
    }

    #[test]
    fn migration_from_v3_types_fills_v4_keys() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        // v3 fixture: typed category rows already present, save_roots set; the
        // v4 keys do not exist yet (schema v3 never had them).
        std::fs::write(
            &p,
            r#"{"schema_version":3,"downloads_dir":"dl","max_connections":64,"retries_per_file":3,"speed_limit_kbps":null,"clipboard_exts":[".mp4"],"queues":[],"categories":[{"name":"Series","parent":null,"save_path":"shows","auto_tmm":true}],"save_roots":["dl"],"bridge_token":null,"auto_pair_window_open_until":null,"language":"en"}"#,
        )
        .unwrap();
        let store = Store::at(&p);
        let s = store.load().unwrap();
        assert_eq!(s.schema_version, 6, "v3 lands at the current schema (v6)");
        assert_eq!(
            s.categories,
            vec![CategoryCfg {
                name: "Series".into(),
                parent: None,
                save_path: Some("shows".into()),
                auto_tmm: true,
            }],
            "typed v3 category rows survive the migration verbatim"
        );
        assert_eq!(s.watched_folders, vec![], "v4 watched_folders default");
        assert_eq!(s.alt_speed_windows, vec![], "v4 alt_speed_windows default");
        assert_eq!(s.watch_interval_secs, 60, "v4 scan interval default");
        assert_eq!(s.save_roots, vec!["dl"], "v3 save_roots kept");
        assert_eq!(
            s.duplicate_policy, "allow",
            "v5 duplicate_policy default filled by the migration"
        );
        assert_eq!(s.on_complete_command, None, "v5 hook default: silent");
        // The migrated document re-saves and reloads cleanly at v5.
        store.save(&s).unwrap();
        let s2 = store.load().unwrap();
        assert_eq!(s2, s);
    }

    #[test]
    fn v4_file_lands_at_current_schema_with_typed_values_kept() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        // A v4 file with watched folders + a window lands at v5 with the new
        // keys defaulted and NO migration clobbering existing v4 values.
        std::fs::write(
            &p,
            r#"{"schema_version":4,"downloads_dir":"dl","max_connections":64,"retries_per_file":3,"speed_limit_kbps":null,"clipboard_exts":[],"queues":[],"categories":[],"save_roots":["dl"],"watched_folders":[{"path":"/data/drops","exts":[".a72list"]}],"alt_speed_windows":[{"days":[1,3],"from_hhmm":2230,"to_hhmm":600,"kbps_limit":128}],"watch_interval_secs":15,"bridge_token":null,"auto_pair_window_open_until":null,"language":"en"}"#,
        )
        .unwrap();
        let s = Store::at(&p).load().unwrap();
        assert_eq!(s.schema_version, 6, "v4 file lands at the current schema");
        assert_eq!(s.proxy_url, None, "v4→v6 proxy default: direct");
        assert_eq!(s.watched_folders.len(), 1);
        assert_eq!(s.watched_folders[0].path, "/data/drops");
        assert_eq!(s.watched_folders[0].exts, vec![".a72list"]);
        assert_eq!(s.alt_speed_windows.len(), 1);
        assert_eq!(s.alt_speed_windows[0].kbps_limit, 128);
        assert_eq!(s.watch_interval_secs, 15);
        assert_eq!(s.duplicate_policy, "allow", "v4→v5 default");
        assert_eq!(s.on_complete_command, None, "v4→v5 default");
        // The migrated document re-saves and reloads cleanly at v5.
        let store = Store::at(&p);
        store.save(&s).unwrap();
        assert_eq!(store.load().unwrap(), s);
    }

    #[test]
    fn v5_duplicate_policy_unknown_value_is_a_named_load_error() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        // A hand-edited v5 file carrying an unknown policy is refused BY NAME
        // at load — never silently coerced to a default (truth law).
        std::fs::write(
            &p,
            r#"{"schema_version":5,"downloads_dir":"dl","max_connections":64,"retries_per_file":3,"speed_limit_kbps":null,"clipboard_exts":[],"queues":[],"categories":[],"save_roots":["dl"],"watched_folders":[],"alt_speed_windows":[],"watch_interval_secs":60,"duplicate_policy":"yolo","on_complete_command":null,"bridge_token":null,"auto_pair_window_open_until":null,"language":"en"}"#,
        )
        .unwrap();
        let err = Store::at(&p).load().unwrap_err();
        assert!(
            err.to_string().contains("duplicate_policy"),
            "refusal names the offending key: {err}"
        );
        // Every lawful value survives a save/load roundtrip (typed, not
        // re-defaulted) — the validation refuses only UNKNOWN values.
        for lawful in ["ask", "numbered", "resume", "allow"] {
            let s = Settings {
                duplicate_policy: lawful.to_string(),
                ..Settings::default()
            };
            let store = Store::at(dir.path().join(format!("{lawful}.json")));
            store.save(&s).unwrap();
            assert_eq!(store.load().unwrap().duplicate_policy, lawful);
        }
        // A v4 document that already carries a typed policy keeps it verbatim.
        std::fs::write(
            &p,
            r#"{"schema_version":4,"downloads_dir":"dl","max_connections":64,"retries_per_file":3,"speed_limit_kbps":null,"clipboard_exts":[],"queues":[],"categories":[],"save_roots":["dl"],"watched_folders":[],"alt_speed_windows":[],"watch_interval_secs":60,"duplicate_policy":"numbered","bridge_token":null,"auto_pair_window_open_until":null,"language":"en"}"#,
        )
        .unwrap();
        let s = Store::at(&p).load().unwrap();
        assert_eq!(s.schema_version, 6);
        assert_eq!(
            s.duplicate_policy, "numbered",
            "existing v4 policy is never clobbered by the migration"
        );
    }

    #[test]
    fn unreadable_settings_path_is_named_not_defaulted() {
        // Review fix 5: only a MISSING file falls back to defaults; an
        // existing-but-unreadable path (here: a directory) is a named error.
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path()); // read fails, non-NotFound kind
        let err = store.load().unwrap_err();
        assert!(err.to_string().contains("unreadable"), "{err}");
        // missing file still lands on defaults
        let missing = Store::at(dir.path().join("nope/settings.json"));
        let s = missing.load().unwrap();
        assert_eq!(s.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn failed_save_keeps_old_file_intact() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("s.json"));
        store.save(&Settings::default()).unwrap();
        // Saving under a regular FILE (not a dir) must fail and must not
        // clobber the original.
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let bad_store = Store::at(blocker.join("deep/s.json"));
        assert!(bad_store.save(&Settings::default()).is_err());
        assert!(store.load().is_ok());
    }
}
