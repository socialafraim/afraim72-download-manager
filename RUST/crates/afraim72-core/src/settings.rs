//! Ported from src/Afraim72.Core/Settings.cs — persisted application settings.
//! Field names follow the C# AppSettings contract (camelCase JSON via serde rename).

use crate::models::{Category, HostLimit, ProxySettings, QueueConfig, SiteLogin};
use crate::scheduler::Scheduler;
use crate::secret_store::{self, AtRestKeys};
use crate::store::Store;
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub language: String,
    pub theme: String,
    pub look: String,
    pub downloads_dir: String,
    pub max_downloads: i32,
    pub max_segments: i32,
    pub max_concurrent_per_host: i32,
    pub speed_limit_kbps: i32,
    /// R2-03: whether the global speed limit is on at all (C# parity had only the kbps
    /// number; the switch was added so an old limit is not silently re-armed).
    #[serde(default)]
    pub speed_limit_enabled: bool,
    pub user_agent: String,
    pub proxy: ProxySettings,
    pub queues: Vec<QueueConfig>,
    pub categories: Vec<Category>,
    pub site_logins: Vec<SiteLogin>,
    pub host_limits: Vec<HostLimit>,
    pub minimize_to_tray: bool,
    pub close_to_tray: bool,
    pub start_with_windows: bool,
    pub clipboard_monitor: bool,
    pub confirm_delete: bool,
    pub double_click_action: String,
    pub post_download_script: String,
    pub post_download_script_enabled: bool,
    pub auto_extract_archives: bool,
    pub max_extract_entries: u64,
    pub max_extract_bytes: i64,
    pub max_extract_depth: u32,
    pub mark_web_files: bool,
    pub auto_virus_scan: bool,
    pub virus_cmd: Option<String>,
    pub list_column_order: Vec<String>,
    pub ytdlp_enabled: bool,
    pub ytdlp_path: Option<String>,
    pub ffmpeg_enabled: bool,
    pub ffmpeg_path: Option<String>,
    pub bridge_port: i32,
    pub bridge_enabled: bool,
    pub scheduler_enabled: bool,
    /// R2-03: the alt-speed scheduler windows (scheduler.rs ScheduleWindow shape).
    #[serde(default)]
    pub scheduler: Scheduler,
    /// R2-03: saved site hosts written by the settings UI.
    #[serde(default)]
    pub saved_sites: Vec<String>,
    pub speed_unit: String,
    pub floating_button_size: i32,
    pub floating_button_position: String,
    pub floating_button_style: String,
    /// R3 transfer (R8 line: duplicate policies): applied by `add` when the same URL
    /// already exists in the store (see models::DuplicatePolicy).
    #[serde(default)]
    pub duplicate_policy: crate::models::DuplicatePolicy,
    /// R3 transfer (R9 line: disk guard): refuse to start a download when free space
    /// on the target volume would drop below this floor (MB). 0 = guard off.
    #[serde(default = "default_min_free_mb")]
    pub min_free_mb: u64,
    /// R3 transfer (R7 line: settings migrations): the schema the file was last
    /// written with. Old files load as v1 and are migrated to the current version at
    /// boot — the migration history lives in `migrate` below.
    #[serde(default)]
    pub schema_version: u32,
}

pub const SETTINGS_SCHEMA_VERSION: u32 = 2;

fn default_min_free_mb() -> u64 {
    100
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: "en".into(),
            theme: "dark".into(),
            look: "Default".into(),
            downloads_dir: String::new(),
            max_downloads: 3,
            max_segments: 8,
            max_concurrent_per_host: 4,
            speed_limit_kbps: 0,
            speed_limit_enabled: false,
            user_agent: "Mozilla/5.0 (compatible; AFRAIM72)".into(),
            proxy: ProxySettings::default(),
            queues: vec![QueueConfig::default()],
            categories: builtin_categories(),
            site_logins: Vec::new(),
            host_limits: Vec::new(),
            minimize_to_tray: true,
            close_to_tray: false,
            start_with_windows: false,
            clipboard_monitor: false,
            confirm_delete: true,
            double_click_action: "Open".into(),
            post_download_script: String::new(),
            post_download_script_enabled: true,
            auto_extract_archives: false,
            max_extract_entries: 100_000,
            max_extract_bytes: 20i64 * 1024 * 1024 * 1024,
            max_extract_depth: 64,
            mark_web_files: true,
            auto_virus_scan: false,
            virus_cmd: None,
            list_column_order: Vec::new(),
            ytdlp_enabled: true,
            ytdlp_path: None,
            ffmpeg_enabled: true,
            ffmpeg_path: None,
            bridge_port: 7272,
            bridge_enabled: true,
            scheduler_enabled: true,
            scheduler: Scheduler::default(),
            saved_sites: Vec::new(),
            speed_unit: "auto".into(),
            floating_button_size: 64,
            floating_button_position: "right".into(),
            floating_button_style: "pill".into(),
            duplicate_policy: crate::models::DuplicatePolicy::Resume,
            min_free_mb: default_min_free_mb(),
            schema_version: SETTINGS_SCHEMA_VERSION,
        }
    }
}

fn builtin_categories() -> Vec<Category> {
    vec![
        Category {
            name: "Video".into(),
            folder: "Video".into(),
            extensions: [
                "mp4", "mkv", "avi", "mov", "webm", "m4v", "flv", "ts", "m3u8",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            site_pattern: String::new(),
            parent: String::new(),
        },
        Category {
            name: "Music".into(),
            folder: "Music".into(),
            extensions: ["mp3", "m4a", "flac", "wav", "ogg", "opus", "aac"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            site_pattern: String::new(),
            parent: String::new(),
        },
        Category {
            name: "Documents".into(),
            folder: "Documents".into(),
            extensions: ["pdf", "doc", "docx", "txt", "md", "epub", "xlsx", "pptx"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            site_pattern: String::new(),
            parent: String::new(),
        },
        Category {
            name: "Archives".into(),
            folder: "Archives".into(),
            extensions: ["zip", "rar", "7z", "tar", "gz", "iso", "torrent"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            site_pattern: String::new(),
            parent: String::new(),
        },
        Category {
            name: "Programs".into(),
            folder: "Programs".into(),
            extensions: ["exe", "msi", "apk", "dmg", "deb", "rpm", "appimage"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            site_pattern: String::new(),
            parent: String::new(),
        },
        Category {
            name: "Images".into(),
            folder: "Images".into(),
            extensions: ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            site_pattern: String::new(),
            parent: String::new(),
        },
    ]
}

/// R5-TR-B-E2 (order B4 + challenge D3): build the machine-bound at-rest key material
/// for the settings boundary — same rule as `Store::new`: keys come from `data_dir`
/// (`keys/at-rest.key`, 0600, mixed with the machine-id); failure falls back HONESTLY
/// to the R4 keyless marker path with a warn carrying the literal reason — marker,
/// NOT encryption, never silent, never a fake cipher.
fn at_rest_keys_for(data_dir: &Path) -> Option<AtRestKeys> {
    match secret_store::at_rest_keys_from_data_dir(data_dir) {
        Ok(k) => Some(k),
        Err(e) => {
            crate::app_log::warn(&format!(
                "at-rest key unavailable; settings secrets fall back to the legacy marker path (marker, NOT encryption): {e}"
            ));
            None
        }
    }
}

fn protect_value(
    value: &str,
    keys: Option<&AtRestKeys>,
) -> Result<String, secret_store::SecretError> {
    // keyed boundary: real encryption on Linux (`a72enc:v1:`), real DPAPI on Windows;
    // documented no-keys fallback: the R4 marker path (marker, NOT encryption)
    match keys {
        Some(k) => secret_store::protect_with(Some(value), k),
        None => secret_store::protect(Some(value)),
    }
}

fn unprotect_value(
    stored: &str,
    keys: Option<&AtRestKeys>,
) -> Result<String, secret_store::SecretError> {
    match keys {
        Some(k) => secret_store::unprotect_with(Some(stored), k),
        None => secret_store::unprotect(Some(stored)),
    }
}

/// R4-TR8F (challenge 3-c) → R5-TR-B-E2: the site_logins half of the at-rest protection
/// boundary, mirroring store.rs's protect_items/unprotect_items for downloads.json. Every
/// non-empty `password_storage` passes the keyed boundary (`protect_with` — REAL
/// encryption on Linux, `a72enc:v1:`; real DPAPI on Windows) before settings.json is
/// written and the keyed unprotect when it is loaded, so site passwords never sit raw
/// on disk. Legacy unmarked values and R4 `a72plain:` markers load as-is (unprotect's
/// documented legacy behavior) and are re-protected to `a72enc:v1:` by the next save
/// (automatic upgrade, no data loss). A marker-prefixed REAL password roundtrips
/// byte-exactly. A protect/unprotect failure keeps the value as-is instead of losing
/// data and logs a warning.
fn protect_site_logins(logins: &[SiteLogin], keys: Option<&AtRestKeys>) -> Vec<SiteLogin> {
    let mut out = logins.to_vec();
    for l in out.iter_mut() {
        if l.password_storage.is_empty() {
            continue;
        }
        match protect_value(&l.password_storage, keys) {
            Ok(v) => l.password_storage = v,
            Err(e) => crate::app_log::warn(&format!(
                "secret store protect failed; site password kept as-is for host {}: {e}",
                l.host
            )),
        }
    }
    out
}

fn unprotect_site_logins(logins: &mut [SiteLogin], keys: Option<&AtRestKeys>) {
    for l in logins.iter_mut() {
        if l.password_storage.is_empty() {
            continue;
        }
        match unprotect_value(&l.password_storage, keys) {
            Ok(v) => l.password_storage = v,
            Err(e) => crate::app_log::warn(&format!(
                "secret store unprotect failed; site password kept as stored for host {}: {e}",
                l.host
            )),
        }
    }
}

/// R5-TR-B-E2 (challenge D3): `ProxySettings.password` is a secret class like any
/// other — it used to persist plaintext INSIDE the serialized proxy struct, outside
/// the protect boundary. It now passes the SAME keyed boundary at both edges of the
/// settings persist/load cycle (save/load below). Empty stays empty; legacy raw/marked
/// values load unchanged and upgrade on the next save; a failure keeps the value as-is
/// + warn (never data loss, never silent corruption).
fn protect_proxy_password(password: &str, keys: Option<&AtRestKeys>) -> String {
    if password.is_empty() {
        return String::new();
    }
    match protect_value(password, keys) {
        Ok(v) => v,
        Err(e) => {
            crate::app_log::warn(&format!(
                "secret store protect failed; proxy password kept as-is: {e}"
            ));
            password.to_string()
        }
    }
}

fn unprotect_proxy_password(stored: &str, keys: Option<&AtRestKeys>) -> String {
    if stored.is_empty() {
        return String::new();
    }
    match unprotect_value(stored, keys) {
        Ok(v) => v,
        Err(e) => {
            crate::app_log::warn(&format!(
                "secret store unprotect failed; proxy password kept as stored: {e}"
            ));
            stored.to_string()
        }
    }
}

impl AppSettings {
    /// Load settings.json; corrupt files fall back to defaults and are logged (settings_tests).
    pub fn load(data_dir: &Path, isolated: bool) -> Self {
        let path = data_dir.join("settings.json");
        let parsed = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<AppSettings>(&t).ok());
        match parsed {
            Some(mut s) => {
                // R4-TR8F (challenge 3-c) → R5-TR-B-E2 (D3): the load boundary — stored
                // (protected) site_logins passwords AND the proxy password become
                // plaintext in memory; legacy raw values pass through unchanged and are
                // re-protected by the next save. In-memory settings always hold
                // plaintext, exactly like the store's items (the resolver therefore
                // consumes site_logins verbatim).
                let keys = at_rest_keys_for(data_dir);
                unprotect_site_logins(&mut s.site_logins, keys.as_ref());
                s.proxy.password = unprotect_proxy_password(&s.proxy.password, keys.as_ref());
                // R3 transfer (R7 line: settings migrations): run the migration chain
                // and persist the bumped version — a migrated file records v2 on disk.
                s.migrate();
                s
            }
            None => {
                if path.exists() {
                    crate::app_log::warn("settings.json was corrupt; defaults applied");
                }
                let _ = isolated;
                Self::default()
            }
        }
    }

    /// R3 transfer (R7 line): the ordered migration chain. v1 → v2 fills the fields
    /// R3 added (duplicate_policy resume + a 100 MB disk-guard floor — both already
    /// covered by their serde defaults) and stamps the new schema version. Every
    /// future schema change appends a step here; nothing is ever silently dropped.
    pub fn migrate(&mut self) {
        if self.schema_version < 1 {
            // files written before the version marker existed: v1 semantics
            self.schema_version = 1;
        }
        if self.schema_version < SETTINGS_SCHEMA_VERSION {
            crate::app_log::info(&format!(
                "settings migrated v{} -> v{}",
                self.schema_version, SETTINGS_SCHEMA_VERSION
            ));
            self.schema_version = SETTINGS_SCHEMA_VERSION;
        }
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), String> {
        let path = data_dir.join("settings.json");
        std::fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
        // R4-TR8F (challenge 3-c) → R5-TR-B-E2 (challenge D3): the save boundary —
        // site_logins passwords AND the proxy password pass the keyed at-rest boundary
        // (`protect_with`: real AES-256-CBC + HMAC-SHA256 → `a72enc:v1:` on Linux, DPAPI
        // on Windows) before anything touches the disk. `self` (memory) keeps plaintext;
        // only the serialized copy is protected.
        let keys = at_rest_keys_for(data_dir);
        let mut out = self.clone();
        out.site_logins = protect_site_logins(&self.site_logins, keys.as_ref());
        out.proxy.password = protect_proxy_password(&self.proxy.password, keys.as_ref());
        // v2.18.4 (audit item 13): std::fs::write + rename flushed nothing, so a power
        // cut could leave an empty or half-written settings.json. The durable path
        // flushes the data, renames, then flushes the directory entry.
        let body = serde_json::to_vec_pretty(&out).map_err(|e| e.to_string())?;
        crate::durable::write_atomic(&path, &body)?;
        Ok(())
    }

    /// ensure_defaults: create the downloads dir, normalize the virus-scan switch,
    /// and guarantee the Main queue exists (settings_tests behaviors).
    pub fn ensure_defaults(&mut self, data_dir: &Path, isolated: bool) {
        if self.downloads_dir.trim().is_empty() {
            let base = if isolated {
                data_dir.join("Downloads")
            } else {
                dirs_user_downloads().unwrap_or_else(|| data_dir.join("Downloads"))
            };
            self.downloads_dir = base.to_string_lossy().into_owned();
        }
        std::fs::create_dir_all(&self.downloads_dir).ok();
        // a scan switch without a command is normalized off
        if self.auto_virus_scan
            && self
                .virus_cmd
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        {
            self.auto_virus_scan = false;
        }
        if !self.queues.iter().any(|q| q.name == "Main") {
            self.queues.insert(0, QueueConfig::default());
        }
    }

    pub fn category_for_file(&self, file_name: &str) -> Option<&Category> {
        let lower = file_name.to_ascii_lowercase();
        let ext = lower.rsplit('.').next().unwrap_or("");
        self.categories
            .iter()
            .find(|c| c.extensions.iter().any(|e| e.eq_ignore_ascii_case(ext)))
    }

    pub fn category_for_url(&self, url: Option<&str>) -> Option<&Category> {
        let url = url?;
        let host = url::Url::parse(url).ok()?.host_str()?.to_ascii_lowercase();
        // site_pattern match first (settings_tests: category_matching_by_host_and_extension)
        if let Some(c) = self.categories.iter().find(|c| {
            !c.site_pattern.is_empty() && host.contains(&c.site_pattern.to_ascii_lowercase())
        }) {
            return Some(c);
        }
        let last = url.rsplit('/').next().unwrap_or("");
        if last.contains('.') {
            return self.category_for_file(last);
        }
        None
    }

    /// R3 transfer (R7 line: multi-level categories + save_roots): the effective save
    /// path of a category is its own folder joined under its parent chain's folders.
    /// A parent that does not resolve stops the chain (refused silently — the caller
    /// gets whatever exists, never an invented path beyond the chain).
    pub fn category_save_root(&self, name: &str) -> Option<std::path::PathBuf> {
        let mut chain: Vec<&Category> = Vec::new();
        let mut cursor = self.categories.iter().find(|c| c.name == name)?;
        loop {
            chain.push(cursor);
            if cursor.parent.is_empty() {
                break;
            }
            match self.categories.iter().find(|c| c.name == cursor.parent) {
                Some(p) if !chain.iter().any(|c| c.name == p.name) => cursor = p,
                _ => break, // unknown or cyclic parent: stop the chain honestly
            }
        }
        let mut path = std::path::PathBuf::new();
        for c in chain.iter().rev() {
            if !c.folder.is_empty() {
                path = path.join(&c.folder);
            }
        }
        Some(path)
    }
}

/// The user's Downloads folder; None when it cannot be determined (the caller then
/// falls back to <data>/Downloads instead of guessing).
/// `<home>/Downloads`, resolved for the platform the home value came from.
///
/// Split out and pure so both branches are testable on one host. A Windows build must
/// never hand back a POSIX path: `HOME` can be set to something like `/home/<user>` by a
/// shell (Git Bash, MSYS), and a download folder there is not a folder Windows can open.
fn downloads_from_home(
    home: Option<&std::ffi::OsStr>,
    windows: bool,
) -> Option<std::path::PathBuf> {
    let home = std::path::PathBuf::from(home?);
    if windows {
        if home.to_string_lossy().starts_with('/') || !home.is_absolute() {
            return None;
        }
    }
    let p = home.join("Downloads");
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

fn dirs_user_downloads() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    {
        if let Some(p) = downloads_from_home(std::env::var_os("USERPROFILE").as_deref(), true) {
            return Some(p);
        }
        downloads_from_home(std::env::var_os("HOME").as_deref(), true)
    }
    #[cfg(not(windows))]
    {
        downloads_from_home(std::env::var_os("HOME").as_deref(), false)
    }
}

#[allow(dead_code)]
fn unused_uuid_helper() -> Uuid {
    Uuid::new_v4()
}

#[allow(dead_code)]
fn unused_secret_helper(v: &str) -> String {
    secret_store::protect(Some(v)).unwrap_or_default()
}

#[allow(dead_code)]
fn unused_store_helper(d: &Path) -> Store {
    Store::new(d)
}

#[cfg(test)]
mod downloads_home_tests {
    use super::downloads_from_home;
    use std::ffi::OsStr;

    /// The Windows build must refuse a POSIX home even when that folder exists: a Linux
    /// path in the download settings is what a Windows user saw, and `HOME=/home/<user>`
    /// set by a shell is exactly how it got there.
    #[cfg(unix)]
    #[test]
    fn a_windows_build_refuses_a_posix_home_and_a_unix_build_uses_it() {
        let home = std::env::temp_dir().join(format!("a72-home-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(home.join("Downloads")).expect("home dir");
        let text = home.to_string_lossy().into_owned();
        let value = OsStr::new(&text);
        assert!(
            downloads_from_home(Some(value), true).is_none(),
            "a POSIX home must never become a Windows download folder"
        );
        assert_eq!(
            downloads_from_home(Some(value), false),
            Some(home.join("Downloads")),
            "on unix the same home is the right answer"
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_home_without_a_downloads_folder_is_not_invented() {
        let home = std::env::temp_dir().join(format!("a72-nodl-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&home).expect("home dir");
        let text = home.to_string_lossy().into_owned();
        assert!(downloads_from_home(Some(OsStr::new(&text)), false).is_none());
        assert!(downloads_from_home(None, false).is_none());
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("a72-settings-{tag}-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn cleanup(d: std::path::PathBuf) {
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn defaults_include_builtin_categories() {
        let d = temp_dir("builtin");
        let mut s = AppSettings::load(&d, true);
        s.ensure_defaults(&d, true);
        assert!(!s.categories.is_empty());
        assert!(s.categories.iter().any(|c| c.name == "Video"));
        assert!(s.categories.iter().any(|c| c.name == "Music"));
        cleanup(d);
    }

    #[test]
    fn category_matching_by_host_and_extension() {
        let d = temp_dir("match");
        let mut s = AppSettings::default();
        s.ensure_defaults(&d, true);
        s.categories[0].site_pattern = "example.com".into();
        assert_eq!(
            s.category_for_url(Some("https://cdn.example.com/a"))
                .unwrap()
                .name,
            s.categories[0].name
        );
        cleanup(d);
    }

    #[test]
    fn category_for_file_maps_extension() {
        let d = temp_dir("extension");
        let mut s = AppSettings::load(&d, true);
        s.ensure_defaults(&d, true);
        assert_eq!(s.category_for_file("movie.mp4").unwrap().name, "Video");
        cleanup(d);
    }

    #[test]
    fn corrupt_settings_is_logged_and_defaults_used() {
        let d = temp_dir("corrupt");
        std::fs::write(d.join("settings.json"), "{ not valid json").unwrap();
        let s = AppSettings::load(&d, true);
        assert_eq!(s.language, "en");
        assert_eq!(s.max_segments, 8);
        cleanup(d);
    }

    #[test]
    fn a_scan_switch_without_a_command_is_normalized_off() {
        let d = temp_dir("av");
        let mut s = AppSettings {
            auto_virus_scan: true,
            ..Default::default()
        };
        s.ensure_defaults(&d, true);
        assert!(!s.auto_virus_scan);
        s.virus_cmd = Some("\"scan.exe\" \"{file}\"".into());
        s.auto_virus_scan = true;
        s.ensure_defaults(&d, true);
        assert!(s.auto_virus_scan);
        let mut blank = AppSettings {
            auto_virus_scan: true,
            virus_cmd: Some("   ".into()),
            ..Default::default()
        };
        blank.ensure_defaults(&d, true);
        assert!(!blank.auto_virus_scan);
        cleanup(d);
    }

    #[test]
    fn dpapi_roundtrip_protects_password() {
        let protected = secret_store::protect(Some("secret")).unwrap();
        assert_ne!(protected, "secret");
        assert_eq!(secret_store::unprotect(Some(&protected)).unwrap(), "secret");
    }

    // --- R4-TR8F (challenge 3-c) → R5-TR-B-E2: secrets pass the KEYED boundary ---

    /// The save/load pair protects site_logins passwords at rest and roundtrips them —
    /// including a real password that starts with a marker prefix (encrypted whole, so
    /// it stays byte-exact). R5-TR-B-E2 UPDATE (documented): the pinned observable moved
    /// from the R4 keyless marker (`a72plain:` — a tag, NOT encryption) to the keyed
    /// envelope `a72enc:v1:` — real AES-256-CBC + HMAC-SHA256 with the machine-bound
    /// `data_dir/keys/at-rest.key`; the raw file must not contain any plaintext and no
    /// legacy marker may survive the save.
    #[test]
    fn site_login_passwords_are_protected_at_rest_and_roundtrip() {
        let d = temp_dir("site-protect");
        let mut s = AppSettings::default();
        s.site_logins.push(crate::models::SiteLogin {
            host: "h.test".into(),
            user: "alice".into(),
            password_storage: "p@ss".into(),
        });
        s.site_logins.push(crate::models::SiteLogin {
            host: "m.test".into(),
            user: "bob".into(),
            password_storage: "a72plain:realpw".into(),
        });
        s.save(&d).unwrap();
        let raw = std::fs::read_to_string(d.join("settings.json")).unwrap();
        // plaintext absent in BOTH encodings for both passwords (utf8 + base64)
        for pw in ["p@ss", "a72plain:realpw"] {
            assert!(
                !raw.contains(pw),
                "the save path must run the keyed boundary — no plaintext at rest: {pw}; raw: {raw}"
            );
            let b64pw = crate::integrity::b64_encode(pw.as_bytes());
            assert!(
                !raw.contains(&b64pw),
                "the base64 form must not be on disk: {pw}; raw: {raw}"
            );
        }
        #[cfg(not(windows))]
        {
            assert!(
                raw.contains("a72enc:v1:"),
                "the save path must run the keyed boundary (a72enc:v1: envelope observable); raw: {raw}"
            );
            assert!(
                !raw.contains("a72plain:"),
                "the R4 keyless marker must be gone from new saves; raw: {raw}"
            );
        }
        #[cfg(windows)]
        assert!(
            raw.contains("a72dpapi:"),
            "the save path must run DPAPI on Windows; raw: {raw}"
        );
        let s2 = AppSettings::load(&d, true);
        assert_eq!(s2.site_logins[0].password_storage, "p@ss");
        assert_eq!(s2.site_logins[1].password_storage, "a72plain:realpw");
        cleanup(d);
    }

    /// Legacy settings.json written before this fix carries raw site passwords: they
    /// load unchanged (unprotect's documented legacy behavior — never destroyed) and
    /// are upgraded to the keyed envelope by the next save. R5-TR-B-E2 UPDATE
    /// (documented): the pinned observable moved from the `a72plain:` marker (R4 tag,
    /// NOT encryption) to the `a72enc:v1:` envelope — the name's "marked" wording is
    /// historical; since R5 the next save ENCRYPTS the legacy value.
    #[test]
    fn legacy_raw_site_logins_load_unchanged_and_are_marked_on_next_save() {
        let d = temp_dir("site-legacy");
        std::fs::write(
            d.join("settings.json"),
            r#"{"language":"en","site_logins":[{"host":"h.test","user":"u","password_storage":"old-plain"}]}"#,
        )
        .unwrap();
        let s = AppSettings::load(&d, true);
        assert_eq!(s.site_logins[0].password_storage, "old-plain");
        s.save(&d).unwrap();
        let raw = std::fs::read_to_string(d.join("settings.json")).unwrap();
        // R5-TR-B-E2: the next save ENCRYPTS the legacy value (keyed boundary) — no
        // plaintext, no base64 form, no legacy marker; the envelope marker is present.
        assert!(
            !raw.contains("old-plain"),
            "no plaintext may survive the save; raw: {raw}"
        );
        let b64pw = crate::integrity::b64_encode(b"old-plain");
        assert!(
            !raw.contains(&b64pw),
            "no base64 form may survive the save; raw: {raw}"
        );
        #[cfg(not(windows))]
        {
            assert!(
                raw.contains("a72enc:v1:"),
                "the next save must upgrade the legacy value to the keyed envelope; raw: {raw}"
            );
            assert!(
                !raw.contains("a72plain:"),
                "no R4 marker may remain after the keyed save; raw: {raw}"
            );
        }
        #[cfg(windows)]
        assert!(
            raw.contains("a72dpapi:"),
            "DPAPI wraps it whole on Windows; raw: {raw}"
        );
        let s2 = AppSettings::load(&d, true);
        assert_eq!(s2.site_logins[0].password_storage, "old-plain");
        cleanup(d);
    }

    #[test]
    fn main_queue_is_always_present_after_ensure_defaults() {
        let d = temp_dir("queue");
        let mut s = AppSettings {
            queues: vec![],
            ..Default::default()
        };
        s.ensure_defaults(&d, true);
        assert!(s.queues.iter().any(|q| q.name == "Main"));
        cleanup(d);
    }

    // --- R3 transfer: schema migration + multi-level categories ---

    #[test]
    fn an_old_v1_settings_file_loads_migrated_to_v2() {
        let d = temp_dir("migrate");
        // a v1 file: no schema_version, no duplicate_policy, no min_free_mb
        std::fs::write(
            d.join("settings.json"),
            r#"{"language":"en","downloads_dir":"/tmp/a72-mig"}"#,
        )
        .unwrap();
        let s = AppSettings::load(&d, true);
        assert_eq!(s.schema_version, SETTINGS_SCHEMA_VERSION);
        assert_eq!(s.duplicate_policy, crate::models::DuplicatePolicy::Resume);
        assert_eq!(s.min_free_mb, 100);
        // and the migrated version is stamped on disk (load() itself does not save;
        // engine boot = load + ensure_defaults + save — simulate exactly that)
        let mut s2 = AppSettings::load(&d, true);
        s2.ensure_defaults(&d, true);
        s2.save(&d).unwrap();
        let raw = std::fs::read_to_string(d.join("settings.json")).unwrap();
        assert!(raw.contains("\"schema_version\": 2"));
        cleanup(d);
    }

    #[test]
    fn category_save_root_joins_the_parent_chain_in_order() {
        let mut s = AppSettings::default();
        s.categories.push(Category {
            name: "Series".into(),
            folder: "Series".into(),
            extensions: vec![],
            site_pattern: String::new(),
            parent: "Video".into(),
        });
        let root = s.category_save_root("Series").unwrap();
        assert_eq!(root, std::path::PathBuf::from("Video").join("Series"));
        // unknown category: None, never invented
        assert!(s.category_save_root("Nope").is_none());
        // cyclic parent stops the chain instead of looping forever
        s.categories.push(Category {
            name: "A".into(),
            folder: "A".into(),
            extensions: vec![],
            site_pattern: String::new(),
            parent: "B".into(),
        });
        s.categories.push(Category {
            name: "B".into(),
            folder: "B".into(),
            extensions: vec![],
            site_pattern: String::new(),
            parent: "A".into(),
        });
        let root = s.category_save_root("A").unwrap();
        assert!(root.ends_with("A"));
    }
}
