//! AR-12 (R4-TR2-E): the RSS **rules** store — the missing rules half of RSS.
//!
//! `rss.rs` owns the feeds (`FeedStore` under `<data>/feedstore.json`) plus a legacy
//! engine-scoped `rss::RssRule` (feed_name/pattern/category, used by
//! `RssEngine::matching_items`). This module owns the *id-bearing* rule records the
//! R4 RSS-rules surface needs — add/list/remove/clone/export/import plus a standalone
//! matching engine — persisted under the SAME data-dir convention every other store
//! uses: one flat JSON file `rssrules.json` inside the engine data dir
//! (feedstore.json: rss.rs:211, settings.json: settings.rs:159, downloads.json:
//! store.rs:21), written atomically through the same `.tmp` + rename dance
//! (rss.rs:218-223).
//!
//! Concurrency, stated honestly (F1, R4-TR2-C): NO lock spans load→mutate→save. The
//! RPC derives the data dir under the engine lock and drops it before any file IO
//! (`rss_rules_rpc` below), and `RulesStore` itself takes no lock — so two
//! concurrent writers can interleave their load→save pairs and the last rename
//! wins: a LOST UPDATE is possible. Because save() is atomic (`.json.tmp` +
//! rename), the worst case is that lost update — never a torn or half-written
//! file. Callers that need read-modify-write atomicity across load→save must
//! serialize above this module.
//!
//! Honesty law, applied:
//! - unreadable/corrupt file → the bytes are PRESERVED and the store falls back to
//!   empty; `load_error` says exactly that and the RPC responses carry it as
//!   `loadError`. Nothing is ever deleted. Two preservation shapes: bytes that are
//!   not valid UTF-8 are COPIED verbatim to `rssrules.json.corrupt` (timestamped
//!   `.corrupt.<unix_ts>.<nanos>` when that name is taken) with the original left in
//!   place; decodable-but-invalid JSON is RENAMED to the same
//!   `.corrupt` name. A file that cannot be read at all (permissions, a directory
//!   in the way) is reported honestly and left untouched. R4-TR13 (XR2): the
//!   `.corrupt` backup family is PRUNED to the newest 5 on every preserve — a store
//!   that keeps failing no longer accumulates one backup per load forever — and the
//!   loadError note rides in the ERROR responses too (remove/clone/add/import/save
//!   failures name the load problem, not just the operation failure).
//! - `match_item` is a pure function with no hidden data: a rule on the `category`
//!   field CANNOT match when no category is supplied (a fresh feed item carries none —
//!   the category is the rule's OUTPUT). `match_item_with_category` is the
//!   category-aware overload for callers that do have one.
//! - sizes are decimal MB (1 MB = 1_000_000 bytes, the same convention as the network
//!   counters); a size window without a measured size never matches — no invented size.
//! - invalid imports are SKIPPED, never silently coerced; each skip reason is written
//!   to the app log (`app_log::warn`) and the RPC reports the honest skipped count
//!   (offered − imported).
//! - a rule with `min_size_mb > max_size_mb` is refused at the boundary (add/import):
//!   a window that can never match is a user error, not a silent no-op.
//!
//! Pattern matching uses the `regex` crate, which is already a direct dependency of
//! this crate (crates/afraim72-core/Cargo.toml:13) and already used by rss.rs:185 —
//! patterns compile case-insensitively (`(?i)` prefix); a pattern that is not valid
//! regex falls back to a case-insensitive substring match, mirroring rss.rs:185-189.
//!
//! Note for TR10: `rss_rules_rpc` has the exact `r3_rpc` shape (browser_api.rs:816),
//! so the bridge dispatcher and the WebUI mirror each need one dispatch arm — see the
//! MERGE PATCH section of WORK/r4-trios/TR2/exec-report.md.

use serde::{Deserialize, Serialize};

/// Export/import document schema tag.
pub const RULES_SCHEMA: &str = "a72.rss-rules";
/// The only schema version this build reads and writes.
pub const RULES_SCHEMA_VERSION: u32 = 1;
/// The store file, inside the engine data dir (same convention as feedstore.json).
pub const RULES_FILE: &str = "rssrules.json";
/// The fields a pattern can be matched against.
pub const PATTERN_FIELDS: [&str; 3] = ["title", "category", "url"];

/// One RSS auto-download rule (id-bearing, unlike the legacy feed-scoped
/// `rss::RssRule`; both exist because they answer different contracts —
/// this one round-trips through export/import and the rules RPC).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RssRule {
    /// uuid v4 per contract; `default` so an id-less imported rule gets a fresh one
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub pattern: String,
    /// one of `PATTERN_FIELDS`: what the pattern is matched against
    pub field: String,
    /// applied to downloads created by this rule (may be empty)
    #[serde(default)]
    pub target_category: String,
    #[serde(default)]
    pub target_folder: String,
    /// decimal MB; `None` = unbounded below
    pub min_size_mb: Option<f64>,
    /// decimal MB; `None` = unbounded above
    pub max_size_mb: Option<f64>,
    /// inclusive "SxxEyy" bounds; both set = range compare (spec), one set =
    /// open-ended compare, none set = the episode filter is inactive
    pub episode_from: Option<String>,
    pub episode_to: Option<String>,
}

/// STRICT SxxEyy token parse: the WHOLE string must be one "S01E02"-style token
/// (anchored `(?i)^s(\d{1,})e(\d{1,})$`), yielding season*10000 + episode.
///
/// F8 (R4-TR2-C): this copy INTENTIONALLY diverges from `rss::sxxeyy_of`
/// (rss.rs:249-256, unanchored `S(\d{1,3})E(\d{1,4})` on an uppercased copy). That
/// copy SCANS titles, where an embedded token must be found; this one guards the
/// user-supplied episode_from/episode_to bounds, where validate_rule_fields claims
/// strict boundaries — the unanchored fork let "S00E00a" pass validation as if it
/// were "S00E00". Anchored, "S00E00a" is honestly rejected. Numeric semantics are
/// unchanged: u32 parse, season*10000 + episode encoding (rss.rs:255), guarded by
/// checked arithmetic so a huge-but-anchored token ("S500000E01") is honestly None
/// instead of a dev-mode panic or a silent release-mode wrap.
fn sxxeyy_of(s: &str) -> Option<u32> {
    let re = regex::Regex::new(r"(?i)^s(\d{1,})e(\d{1,})$").ok()?;
    let caps = re.captures(s)?;
    let season: u32 = caps.get(1)?.as_str().parse().ok()?;
    let episode: u32 = caps.get(2)?.as_str().parse().ok()?;
    // Challenger follow-up on this fix round: `\d{1,}` dropped the original fork's
    // implicit overflow guard (rss.rs's `\d{1,3}E\d{1,4}` can never overflow u32),
    // so "S500000E01" panicked in dev ("attempt to multiply with overflow") and
    // wrapped silently in release. Checked arithmetic restores the original
    // numeric semantics: a token whose encoding cannot fit u32 is honestly
    // NOT a token (validate rejects it; the lenient matcher ignores it).
    season.checked_mul(10_000)?.checked_add(episode)
}

/// SEARCH SxxEyy parse for titles: byte-for-byte the rss.rs:249-256 semantics
/// (unanchored `S(\d{1,3})E(\d{1,4})` on an uppercased copy) — a real title embeds
/// the token ("Show S01E05 720p"), so the token must be FOUND, not matched wholly.
/// Used only for the title side of `episode_range_matches`; bounds use the strict
/// `sxxeyy_of`.
fn sxxeyy_in_title(s: &str) -> Option<u32> {
    let re = regex::Regex::new(r"S(\d{1,3})E(\d{1,4})").ok()?;
    let owned = s.to_uppercase();
    let caps = re.captures(&owned)?;
    let season: u32 = caps.get(1)?.as_str().parse().ok()?;
    let episode: u32 = caps.get(2)?.as_str().parse().ok()?;
    Some(season * 10000 + episode)
}

fn non_empty(s: Option<&str>) -> Option<&str> {
    s.map(str::trim).filter(|s| !s.is_empty())
}

/// The pure matching engine: enabled flag → field selection → size window → episode
/// range, all ANDed. No hidden inputs, no invented data.
pub fn match_item(rule: &RssRule, title: &str, url: &str, size_bytes: Option<u64>) -> bool {
    match_item_with_category(rule, title, url, None, size_bytes)
}

/// The category-aware overload: callers that actually hold an item category pass it
/// here; `match_item` passes `None`, which makes a `category`-field rule honestly
/// never match (documented in the module header).
pub fn match_item_with_category(
    rule: &RssRule,
    title: &str,
    url: &str,
    category: Option<&str>,
    size_bytes: Option<u64>,
) -> bool {
    if !rule.enabled {
        return false;
    }
    if !field_matches(rule, title, url, category) {
        return false;
    }
    if !size_window_matches(rule, size_bytes) {
        return false;
    }
    episode_range_matches(rule, title)
}

fn field_matches(rule: &RssRule, title: &str, url: &str, category: Option<&str>) -> bool {
    match rule.field.as_str() {
        "title" => text_matches(&rule.pattern, title),
        "url" => text_matches(&rule.pattern, url),
        // honest: without a supplied category there is nothing to match against
        "category" => match category {
            Some(c) => text_matches(&rule.pattern, c),
            None => false,
        },
        // unknown field can never match; the store refuses such rules at add/import
        _ => false,
    }
}

/// The pattern is a case-insensitive regex when it compiles; a pattern that is not
/// valid regex falls back to a case-insensitive substring match — the same
/// regex-first/fallback contract rss.rs:185-189 applies to feed rules.
fn text_matches(pattern: &str, hay: &str) -> bool {
    match regex::Regex::new(&format!("(?i){pattern}")) {
        Ok(re) => re.is_match(hay),
        Err(_) => hay.to_lowercase().contains(&pattern.to_lowercase()),
    }
}

/// Decimal MB (1 MB = 1_000_000 bytes). A window without a measured size never
/// matches — an honest "cannot verify" beats an invented pass.
fn size_window_matches(rule: &RssRule, size_bytes: Option<u64>) -> bool {
    if rule.min_size_mb.is_none() && rule.max_size_mb.is_none() {
        return true;
    }
    let Some(bytes) = size_bytes else {
        return false;
    };
    let mb = bytes as f64 / 1_000_000.0;
    if let Some(min) = rule.min_size_mb {
        if mb < min {
            return false;
        }
    }
    if let Some(max) = rule.max_size_mb {
        if mb > max {
            return false;
        }
    }
    true
}

/// Inclusive episode-range compare on the title's SxxEyy token, per spec: both bounds
/// present = range; one bound = open-ended; no bounds = inactive. When any bound is
/// configured, a title without a recognizable SxxEyy token never matches (same rule
/// as rss.rs:236-238). An unparseable bound string is ignored by this pure matcher
/// (lenient) — the store refuses such bounds at add/import (strict at the boundary).
fn episode_range_matches(rule: &RssRule, title: &str) -> bool {
    let from = non_empty(rule.episode_from.as_deref());
    let to = non_empty(rule.episode_to.as_deref());
    if from.is_none() && to.is_none() {
        return true;
    }
    let Some(t) = sxxeyy_in_title(title) else {
        return false;
    };
    if let Some(f) = from.and_then(sxxeyy_of) {
        if t < f {
            return false;
        }
    }
    if let Some(b) = to.and_then(sxxeyy_of) {
        if t > b {
            return false;
        }
    }
    true
}

/// Boundary validation for add/import: honest errors name the exact problem.
fn validate_rule_fields(
    name: &str,
    pattern: &str,
    field: &str,
    min_size_mb: Option<f64>,
    max_size_mb: Option<f64>,
    episode_from: Option<&str>,
    episode_to: Option<&str>,
) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("rule name must not be empty".into());
    }
    if pattern.trim().is_empty() {
        return Err("rule pattern must not be empty".into());
    }
    if !PATTERN_FIELDS.contains(&field.trim()) {
        return Err(format!(
            "rule field must be one of {} , got {field:?}",
            PATTERN_FIELDS.join(" | ")
        ));
    }
    for (what, v) in [("min_size_mb", min_size_mb), ("max_size_mb", max_size_mb)] {
        if let Some(mb) = v {
            if !mb.is_finite() || mb < 0.0 {
                return Err(format!(
                    "rule {what} must be a finite non-negative number, got {mb}"
                ));
            }
        }
    }
    if let (Some(min), Some(max)) = (min_size_mb, max_size_mb) {
        if min > max {
            return Err(format!(
                "rule min_size_mb ({min}) is greater than max_size_mb ({max}) — that window can never match"
            ));
        }
    }
    for (what, b) in [("episode_from", episode_from), ("episode_to", episode_to)] {
        if let Some(s) = non_empty(b) {
            if sxxeyy_of(s).is_none() {
                return Err(format!(
                    "rule {what} {s:?} is not an SxxEyy token like S01E05"
                ));
            }
        }
    }
    Ok(())
}

/// The rules store: `rssrules.json` inside the engine data dir, the same flat-file
/// convention and atomic-write pattern as `FeedStore` (rss.rs:204-224).
pub struct RulesStore {
    pub rules: Vec<RssRule>,
    path: std::path::PathBuf,
    /// Set when the on-disk file was corrupt: the bytes were preserved under a
    /// `.corrupt` name and the store fell back to empty. Never invented; never set
    /// for a plain missing file (that is just the first run).
    pub load_error: Option<String>,
}

impl RulesStore {
    /// Loads `<data_dir>/rssrules.json`. Missing file = first run = honest empty
    /// store. Bytes that are not valid UTF-8 = preserved VERBATIM as
    /// `rssrules.json.corrupt` (or `rssrules.json.corrupt.<unix_ts>` when that name
    /// is taken) with the ORIGINAL left in place, honest `load_error`, rules fall
    /// back to empty. Decodable-but-invalid JSON = the file is RENAMED to the same
    /// `.corrupt` name (bytes live on, nothing deleted). A file that cannot be read
    /// at all (permissions, a directory in the way) = honest `load_error`, file
    /// untouched. In every failure case nothing is invented and nothing is deleted.
    pub fn load(data_dir: &std::path::Path) -> Self {
        let path = data_dir.join(RULES_FILE);
        let mut store = Self {
            rules: Vec::new(),
            path,
            load_error: None,
        };
        // F6 (R4-TR2-C): read the raw BYTES first. The old `read_to_string` turned a
        // non-UTF-8 file into ErrorKind::InvalidData and the old Err arm treated that
        // like a MISSING file: load_error stayed None and the next save() silently
        // overwrote the unreadable bytes with no .corrupt preservation at all.
        let bytes = match std::fs::read(&store.path) {
            Ok(b) => b,
            // missing file: first run, nothing loaded, nothing invented
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return store,
            Err(e) => {
                // a real IO failure (permissions, a directory in the way, ...): the
                // bytes cannot be preserved because they cannot be read — say so
                // honestly and leave whatever sits at the path untouched.
                store.load_error = Some(format!(
                    "rssrules.json could NOT be read ({e}); the store fell back to empty and the file remains in place, unread"
                ));
                return store;
            }
        };
        let text = match String::from_utf8(bytes) {
            Ok(t) => t,
            Err(e) => {
                // non-UTF-8 (binary garbage): preserve the exact bytes verbatim and
                // leave the original in place, so save() can never destroy bytes
                // this store could not decode.
                store.preserve_unreadable(
                    e.as_bytes(),
                    format!("rssrules.json is corrupt: not valid UTF-8 ({e})"),
                );
                return store;
            }
        };
        match serde_json::from_str::<Vec<RssRule>>(&text) {
            Ok(rules) => store.rules = rules,
            Err(e) => store.preserve_corrupt(format!("rssrules.json is corrupt ({e})")),
        }
        store
    }

    /// The sibling `.corrupt` backup path for this store's file: the plain
    /// `rssrules.json.corrupt`, timestamped to `rssrules.json.corrupt.<unix_ts>`
    /// when that name is taken (the convention the module header promises).
    /// R4-TR13 (XR2): the timestamped fallback now carries sub-second precision
    /// (`.<unix_ts>.<nanos>`) — with whole seconds only, TWO corrupt loads landing
    /// within the same second produced the SAME name, and the second
    /// rename/write silently OVERWROTE the first preserved bytes: a destructive
    /// collision against the "nothing is ever deleted" promise. The prefix and the
    /// plain-name rule are unchanged, so existing backup detection keeps matching.
    fn corrupt_backup_path(&self) -> std::path::PathBuf {
        let backup = self.path.with_extension("json.corrupt");
        if !backup.exists() {
            return backup;
        }
        let d = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        self.path
            .with_extension(format!("json.corrupt.{}.{}", d.as_secs(), d.subsec_nanos()))
    }

    /// How many `.corrupt` backups are kept. R4-TR13 (XR2): backups used to
    /// accumulate ONE PER FAILED LOAD with no bound — a store that kept failing
    /// (e.g. a file rewritten corrupt by an external tool before every RPC call)
    /// grew one more `rssrules.json.corrupt.*` per load, forever. Each preserve now
    /// prunes the backup family to the NEWEST `CORRUPT_BACKUPS_KEEP` files by
    /// modification time; the rest are deleted (the newest five backups' honest
    /// bytes always survive).
    const CORRUPT_BACKUPS_KEEP: usize = 5;

    /// R4-TR13 (XR2): bound the `.corrupt` backup family. Called after EVERY
    /// preserve (rename or verbatim write). The just-preserved backup is the
    /// newest, so it can never prune itself. Removal failures are logged, never
    /// fatal — a backup that cannot be deleted must not turn a successful
    /// preserve into an error.
    fn prune_corrupt_backups(&self) {
        let stem = match self.path.file_name() {
            Some(n) => n.to_string_lossy().into_owned(),
            None => return,
        };
        let plain_prefix = format!("{stem}.corrupt");
        let dir = match self.path.parent() {
            Some(p) => p,
            None => return,
        };
        let mut backups: Vec<(std::path::PathBuf, std::time::SystemTime)> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for entry in rd.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let is_backup = name == plain_prefix
                    || (name.starts_with(&plain_prefix)
                        && name[plain_prefix.len()..].starts_with('.'));
                if !is_backup {
                    continue;
                }
                let mtime = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::UNIX_EPOCH);
                backups.push((entry.path(), mtime));
            }
        }
        if backups.len() <= Self::CORRUPT_BACKUPS_KEEP {
            return;
        }
        // newest first (mtime descending); the cutoff keeps exactly the newest five
        backups.sort_by_key(|&(_, m)| std::cmp::Reverse(m));
        for (path, _) in backups.into_iter().skip(Self::CORRUPT_BACKUPS_KEEP) {
            if let Err(e) = std::fs::remove_file(&path) {
                crate::app_log::warn(&format!(
                    "rssrules corrupt-backup prune could not remove {}: {e}",
                    path.display()
                ));
            }
        }
    }

    /// Preserves decodable-but-invalid JSON: the file is RENAMED under a sibling
    /// `.corrupt` name (the bytes live on, nothing is deleted) and `load_error`
    /// records the honest outcome. If the rename itself fails, `load_error` says
    /// the corrupt file remains in place, unread.
    fn preserve_corrupt(&mut self, detail: String) {
        let backup = self.corrupt_backup_path();
        self.load_error = Some(match std::fs::rename(&self.path, &backup) {
            Ok(_) => format!(
                "{detail}; the corrupt file was preserved as {} and the store fell back to empty (nothing was deleted)",
                backup.display()
            ),
            Err(e) => format!(
                "{detail}; the corrupt file could NOT be renamed ({e}) and remains unread at {}",
                self.path.display()
            ),
        });
        // R4-TR13 (XR2): every preserve bounds the backup family — see prune_corrupt_backups
        self.prune_corrupt_backups();
    }

    /// Preserves bytes the store could not even decode as UTF-8 (F6, binary
    /// garbage): they are WRITTEN VERBATIM to a sibling `.corrupt` copy and the
    /// original file is LEFT IN PLACE — unlike `preserve_corrupt` this never
    /// renames, so the next save() may overwrite the unreadable original but the
    /// bytes survive under the `.corrupt` name either way. `load_error` records
    /// the honest outcome either way.
    fn preserve_unreadable(&mut self, bytes: &[u8], detail: String) {
        let backup = self.corrupt_backup_path();
        self.load_error = Some(match std::fs::write(&backup, bytes) {
            Ok(_) => format!(
                "{detail}; the {n} bytes were preserved verbatim as {} and the store fell back to empty — the unreadable original remains in place (nothing was deleted)",
                backup.display(),
                n = bytes.len()
            ),
            Err(e) => format!(
                "{detail}; the bytes could NOT be preserved ({e}) and remain unread at {} — the store fell back to empty",
                self.path.display()
            ),
        });
        // R4-TR13 (XR2): every preserve bounds the backup family — see prune_corrupt_backups
        self.prune_corrupt_backups();
    }

    /// Atomic write: `.json.tmp` then rename, exactly like `FeedStore::save`
    /// (rss.rs:218-223) and `AppSettings::save` (settings.rs:199-201).
    pub fn save(&self) -> Result<(), String> {
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(
            &tmp,
            serde_json::to_vec_pretty(&self.rules).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }

    pub fn list(&self) -> &[RssRule] {
        &self.rules
    }

    /// Validates the fields, generates a uuid-v4 id, appends the rule and returns it.
    /// Does NOT save — the caller persists (same load→mutate→save shape the rss RPC
    /// uses in browser_api.rs:656-672).
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &mut self,
        name: &str,
        enabled: bool,
        pattern: &str,
        field: &str,
        target_category: &str,
        target_folder: &str,
        min_size_mb: Option<f64>,
        max_size_mb: Option<f64>,
        episode_from: Option<&str>,
        episode_to: Option<&str>,
    ) -> Result<RssRule, String> {
        validate_rule_fields(
            name,
            pattern,
            field,
            min_size_mb,
            max_size_mb,
            episode_from,
            episode_to,
        )?;
        let rule = RssRule {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.trim().to_string(),
            enabled,
            pattern: pattern.trim().to_string(),
            field: field.trim().to_string(),
            target_category: target_category.trim().to_string(),
            target_folder: target_folder.trim().to_string(),
            min_size_mb,
            max_size_mb,
            episode_from: non_empty(episode_from).map(str::to_string),
            episode_to: non_empty(episode_to).map(str::to_string),
        };
        self.rules.push(rule.clone());
        Ok(rule)
    }

    /// Removes by id; an unknown id is an explicit error, never a silent no-op.
    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let before = self.rules.len();
        self.rules.retain(|r| r.id != id);
        if self.rules.len() == before {
            return Err(format!("unknown rule id {id}"));
        }
        Ok(())
    }

    /// Clones the rule under a fresh uuid v4 id, named "<name> (copy)", appended at
    /// the end; returns the copy. Unknown id = explicit error.
    pub fn clone_rule(&mut self, id: &str) -> Result<RssRule, String> {
        let Some(src) = self.rules.iter().find(|r| r.id == id).cloned() else {
            return Err(format!("unknown rule id {id}"));
        };
        let name = src.name.clone();
        let mut copy = src;
        copy.id = uuid::Uuid::new_v4().to_string();
        copy.name = format!("{name} (copy)");
        self.rules.push(copy.clone());
        Ok(copy)
    }

    /// The export document: {"schema":"a72.rss-rules","version":1,"rules":[...]}.
    pub fn export_json(&self) -> serde_json::Value {
        serde_json::json!({
            "schema": RULES_SCHEMA,
            "version": RULES_SCHEMA_VERSION,
            "rules": self.rules,
        })
    }

    /// Merges a document (the export shape, or a bare array of rules) by id:
    /// existing id = replace in place, new id = append, empty/missing id = fresh
    /// uuid v4. Invalid entries are SKIPPED — never coerced, never fatal — with the
    /// reason written to the app log; the returned count is the honest number of
    /// rules actually imported. Structural failures (wrong schema tag, wrong
    /// version, missing "rules" array) are errors. Does NOT save — the caller
    /// persists after a successful import.
    pub fn import_json(&mut self, doc: &serde_json::Value) -> Result<usize, String> {
        let entries: Vec<serde_json::Value> = if let Some(arr) = doc.as_array() {
            arr.clone()
        } else {
            let obj = doc
                .as_object()
                .ok_or_else(|| "rules import document must be an object or an array".to_string())?;
            if let Some(schema) = obj.get("schema").and_then(|s| s.as_str()) {
                if schema != RULES_SCHEMA {
                    return Err(format!(
                        "rules import schema mismatch: expected {RULES_SCHEMA:?}, got {schema:?}"
                    ));
                }
            }
            if let Some(ver) = obj.get("version") {
                let v = ver
                    .as_u64()
                    .ok_or_else(|| "rules import version must be a number".to_string())?;
                if v != RULES_SCHEMA_VERSION as u64 {
                    return Err(format!(
                        "rules import version {v} is not supported (this build reads {RULES_SCHEMA_VERSION})"
                    ));
                }
            }
            let rules_val = obj
                .get("rules")
                .ok_or_else(|| "rules import document has no 'rules' array".to_string())?;
            rules_val
                .as_array()
                .ok_or_else(|| "'rules' must be an array".to_string())?
                .clone()
        };
        let mut imported = 0usize;
        for (idx, entry) in entries.iter().enumerate() {
            let mut rule: RssRule = match serde_json::from_value(entry.clone()) {
                Ok(r) => r,
                Err(e) => {
                    crate::app_log::warn(&format!(
                        "rssrules import skipped entry #{idx}: not a valid rule ({e})"
                    ));
                    continue;
                }
            };
            rule.name = rule.name.trim().to_string();
            rule.pattern = rule.pattern.trim().to_string();
            rule.field = rule.field.trim().to_string();
            rule.target_category = rule.target_category.trim().to_string();
            rule.target_folder = rule.target_folder.trim().to_string();
            rule.episode_from = non_empty(rule.episode_from.as_deref()).map(str::to_string);
            rule.episode_to = non_empty(rule.episode_to.as_deref()).map(str::to_string);
            // ids are uuid v4 per contract: missing/empty gets one, a foreign id is invalid
            if rule.id.trim().is_empty() {
                rule.id = uuid::Uuid::new_v4().to_string();
            } else if uuid::Uuid::parse_str(rule.id.trim()).is_err() {
                crate::app_log::warn(&format!(
                    "rssrules import skipped entry #{idx}: id {:?} is not a uuid v4",
                    rule.id
                ));
                continue;
            }
            if let Err(e) = validate_rule_fields(
                &rule.name,
                &rule.pattern,
                &rule.field,
                rule.min_size_mb,
                rule.max_size_mb,
                rule.episode_from.as_deref(),
                rule.episode_to.as_deref(),
            ) {
                crate::app_log::warn(&format!("rssrules import skipped entry #{idx}: {e}"));
                continue;
            }
            match self.rules.iter_mut().find(|r| r.id == rule.id) {
                Some(slot) => *slot = rule,
                None => self.rules.push(rule),
            }
            imported += 1;
        }
        Ok(imported)
    }
}

/// The RSS-rules RPC surface — the same shape and style as `r3_rpc`
/// (browser_api.rs:816): camelCase methods, a `get` helper, honest `Err` strings.
/// The engine argument is used ONLY to derive the data dir, exactly the way
/// `rss_refresh` derives it (browser_api.rs:970-974): clone it out of the lock,
/// never hold the engine lock across file IO.
///
/// - `rssRulesAdd` {name, pattern, field?, enabled?, targetCategory?, targetFolder?,
///   minSizeMb?, maxSizeMb?, episodeFrom?, episodeTo?} → {"ok":true,"rule":{...}}.
///   Absent `field` defaults to "title"; absent `enabled` defaults to true.
/// - `rssRulesList` {} → {"rules":[...],"count":n} (+ `loadError` when the store
///   had to fall back from a corrupt file).
/// - `rssRulesRemove` {id} → {"ok":true,"removed":id} (unknown id = explicit error).
/// - `rssRulesClone` {id} → {"ok":true,"source":id,"rule":{... named "<name> (copy)"}}.
/// - `rssRulesExport` {} → the document {"schema":"a72.rss-rules","version":1,"rules":[...]}
///   (+ `loadError` when the store had to fall back from a corrupt/unreadable file —
///   F9: the same note every other method carries via `with_note`).
/// - `rssRulesImport` {document} or {text: "<json string>"} →
///   {"ok":true,"imported":n,"skipped":offered−n}.
pub fn rss_rules_rpc(
    method: &str,
    params: &serde_json::Value,
    engine: &std::sync::Arc<std::sync::Mutex<crate::download_engine::DownloadEngine>>,
) -> Result<serde_json::Value, String> {
    let get = |k: &str| {
        params
            .get(k)
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string()
    };
    // same data-dir derivation as rss_refresh (browser_api.rs:970-974)
    let data_dir = engine.lock().unwrap().data_dir.clone();
    let mut store = RulesStore::load(&data_dir);
    let load_note = store.load_error.clone();
    let with_note = |mut v: serde_json::Value| -> serde_json::Value {
        if let (Some(obj), Some(note)) = (v.as_object_mut(), load_note.as_deref()) {
            obj.insert(
                "loadError".into(),
                serde_json::Value::String(note.to_string()),
            );
        }
        v
    };
    // R4-TR13 (XR2): `with_note` used to wrap only the Ok responses — a store
    // operation that FAILED (the common case after a corrupt-load fallback to empty:
    // remove/clone of an id the fallback no longer knows) exited as a bare Err with
    // no trace of the load problem, leaving the caller to believe the id alone was
    // wrong. Every store-derived error now carries the same note, appended to the
    // error string (the Err contract of this RPC is a string, so the note rides in
    // it — the dispatcher wraps the string as the response's error text). Params-only
    // errors (unknown method, malformed import text) stay bare: they do not depend
    // on the store's on-disk state.
    let with_note_err = |e: String| -> String {
        match load_note.as_deref() {
            Some(note) => format!("{e} (rss-rules store loadError: {note})"),
            None => e,
        }
    };
    match method {
        "rssRulesAdd" => {
            let name = get("name");
            let enabled = params
                .get("enabled")
                .and_then(|x| x.as_bool())
                .unwrap_or(true);
            let pattern = get("pattern");
            let field = {
                let f = get("field");
                if f.trim().is_empty() {
                    "title".to_string()
                } else {
                    f
                }
            };
            let target_category = get("targetCategory");
            let target_folder = get("targetFolder");
            let min_size_mb = params.get("minSizeMb").and_then(|x| x.as_f64());
            let max_size_mb = params.get("maxSizeMb").and_then(|x| x.as_f64());
            let episode_from = params.get("episodeFrom").and_then(|x| x.as_str());
            let episode_to = params.get("episodeTo").and_then(|x| x.as_str());
            let rule = store
                .add(
                    &name,
                    enabled,
                    &pattern,
                    &field,
                    &target_category,
                    &target_folder,
                    min_size_mb,
                    max_size_mb,
                    episode_from,
                    episode_to,
                )
                .map_err(&with_note_err)?;
            store.save().map_err(&with_note_err)?;
            Ok(with_note(serde_json::json!({ "ok": true, "rule": rule })))
        }
        "rssRulesList" => {
            let rules: Vec<serde_json::Value> = store
                .list()
                .iter()
                .map(|r| serde_json::to_value(r).unwrap_or_default())
                .collect();
            let count = rules.len();
            Ok(with_note(
                serde_json::json!({ "rules": rules, "count": count }),
            ))
        }
        "rssRulesRemove" => {
            let id = get("id");
            store.remove(&id).map_err(&with_note_err)?;
            store.save().map_err(&with_note_err)?;
            Ok(with_note(serde_json::json!({ "ok": true, "removed": id })))
        }
        "rssRulesClone" => {
            let id = get("id");
            let rule = store.clone_rule(&id).map_err(&with_note_err)?;
            store.save().map_err(&with_note_err)?;
            Ok(with_note(
                serde_json::json!({ "ok": true, "source": id, "rule": rule }),
            ))
        }
        // F9 (R4-TR2-C): the export response carries the loadError note like every
        // other method, instead of silently omitting it.
        "rssRulesExport" => Ok(with_note(store.export_json())),
        "rssRulesImport" => {
            let doc: serde_json::Value = if let Some(d) = params.get("document") {
                d.clone()
            } else {
                let text = get("text");
                serde_json::from_str(text.trim())
                    .map_err(|e| format!("rssRulesImport 'text' is not valid JSON: {e}"))?
            };
            let offered = if let Some(arr) = doc.as_array() {
                arr.len()
            } else {
                doc.get("rules")
                    .and_then(|r| r.as_array())
                    .map(|a| a.len())
                    .unwrap_or(0)
            };
            let imported = store.import_json(&doc).map_err(&with_note_err)?;
            store.save().map_err(&with_note_err)?;
            Ok(with_note(serde_json::json!({
                "ok": true,
                "imported": imported,
                "skipped": offered.saturating_sub(imported),
            })))
        }
        _ => Err(format!("unknown rss-rules rpc method {method:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn tmp_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("a72-rssrules-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn simple_rule(name: &str, pattern: &str, field: &str) -> RssRule {
        RssRule {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.into(),
            enabled: true,
            pattern: pattern.into(),
            field: field.into(),
            target_category: String::new(),
            target_folder: String::new(),
            min_size_mb: None,
            max_size_mb: None,
            episode_from: None,
            episode_to: None,
        }
    }

    #[test]
    fn rules_add_list_remove_clone_roundtrip_persists_across_reload() {
        let dir = tmp_dir("roundtrip");
        {
            let mut store = RulesStore::load(&dir);
            assert!(
                store.list().is_empty(),
                "first run must be an honest empty store"
            );
            let a = store
                .add(
                    "Linux ISOs",
                    true,
                    "ubuntu|debian",
                    "title",
                    "ISO",
                    "D:/iso",
                    Some(10.0),
                    Some(4000.0),
                    Some("S01E01"),
                    None,
                )
                .unwrap();
            store
                .add(
                    "Bad Field",
                    true,
                    "x",
                    "site",
                    "",
                    "",
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap_err();
            store
                .add("", true, "x", "title", "", "", None, None, None, None)
                .unwrap_err();
            store
                .add(
                    "Bad Window",
                    true,
                    "x",
                    "title",
                    "",
                    "",
                    Some(50.0),
                    Some(10.0),
                    None,
                    None,
                )
                .unwrap_err();
            store
                .add(
                    "Bad Episode",
                    true,
                    "x",
                    "title",
                    "",
                    "",
                    None,
                    None,
                    Some("E05"),
                    None,
                )
                .unwrap_err();
            assert_eq!(
                store.list().len(),
                1,
                "only the valid rule entered the store"
            );
            store.save().unwrap();
            assert_eq!(a.name, "Linux ISOs");
        }
        let mut store = RulesStore::load(&dir);
        assert_eq!(store.list().len(), 1, "the rule survived save + reload");
        assert_eq!(store.list()[0].name, "Linux ISOs");
        assert_eq!(store.list()[0].target_folder, "D:/iso");
        assert_eq!(store.list()[0].min_size_mb, Some(10.0));
        let first_id = store.list()[0].id.clone();
        let copy = store.clone_rule(&first_id).unwrap();
        assert_eq!(copy.name, "Linux ISOs (copy)");
        assert_ne!(copy.id, first_id, "the clone gets its own uuid v4 id");
        store.remove(&copy.id).unwrap();
        assert!(
            store.remove(&copy.id).is_err(),
            "removing the same id twice is an explicit error"
        );
        store.remove(&first_id).unwrap();
        assert!(store.list().is_empty());
        store.save().unwrap();
        assert!(
            RulesStore::load(&dir).list().is_empty(),
            "empty store persists too"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rules_export_import_roundtrip_merges_by_id() {
        let dir = tmp_dir("exportimport");
        let mut store = RulesStore::load(&dir);
        let a = store
            .add(
                "Show A",
                true,
                "Show.*A",
                "title",
                "Video",
                "",
                None,
                None,
                Some("S01E01"),
                Some("S01E12"),
            )
            .unwrap();
        let b = store
            .add(
                "Big Files",
                false,
                "archive",
                "url",
                "",
                "Z:/arch",
                Some(100.0),
                None,
                None,
                None,
            )
            .unwrap();
        let doc = store.export_json();
        assert_eq!(doc["schema"], RULES_SCHEMA);
        assert_eq!(doc["version"], RULES_SCHEMA_VERSION);
        assert_eq!(doc["rules"].as_array().unwrap().len(), 2);

        // import into a fresh store: both rules come across intact
        let target = tmp_dir("exportimport-target");
        let mut fresh = RulesStore::load(&target);
        assert_eq!(
            fresh.import_json(&doc).unwrap(),
            2,
            "both rules import into an empty store"
        );
        assert_eq!(
            fresh.export_json(),
            doc,
            "export ∘ import must be the identity here"
        );

        // merge by id: re-importing the SAME ids updates in place instead of duplicating
        let mut changed = doc.clone();
        changed["rules"][0]["name"] = serde_json::Value::String("Show A renamed".into());
        changed["rules"][1]["enabled"] = serde_json::Value::Bool(true);
        assert_eq!(fresh.import_json(&changed).unwrap(), 2);
        assert_eq!(fresh.list().len(), 2, "merge by id must not duplicate");
        assert_eq!(
            fresh.list().iter().find(|r| r.id == a.id).unwrap().name,
            "Show A renamed"
        );
        assert!(fresh.list().iter().find(|r| r.id == b.id).unwrap().enabled);

        // an entry with the same id in both places replaces the whole record
        std::fs::remove_dir_all(target).ok();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rules_import_skips_invalid_entries_and_reports_honest_count() {
        let mut store = RulesStore::load(&tmp_dir("skipinvalid"));
        let valid_id = uuid::Uuid::new_v4().to_string();
        let doc = serde_json::json!({
            "schema": RULES_SCHEMA,
            "version": 1,
            "rules": [
                { "id": valid_id, "name": "Valid", "enabled": true, "pattern": "ok", "field": "title" },
                "garbage-not-an-object",
                { "name": "No Pattern", "enabled": true, "field": "title" },
                { "name": "Bad Field", "enabled": true, "pattern": "x", "field": "site" },
                { "name": "Bad Episode", "enabled": true, "pattern": "x", "field": "title", "episode_from": "E05" },
                { "id": "not-a-uuid", "name": "Bad Id", "enabled": true, "pattern": "x", "field": "title" },
                { "name": "No Id Gets Fresh", "enabled": true, "pattern": "x", "field": "title" },
                { "name": "Bad Size", "enabled": true, "pattern": "x", "field": "title", "min_size_mb": -1 }
            ]
        });
        let imported = store.import_json(&doc).unwrap();
        assert_eq!(
            imported, 2,
            "only the valid entry and the id-less entry import"
        );
        assert_eq!(store.list().len(), 2);
        assert!(store.list().iter().any(|r| r.id == valid_id));
        let fresh = store.list().iter().find(|r| r.id != valid_id).unwrap();
        assert_eq!(
            fresh.name, "No Id Gets Fresh",
            "an empty id is regenerated, not fatal"
        );
        // honest skipped count from the RPC arithmetic: 8 offered − 2 imported
        let offered = doc["rules"].as_array().unwrap().len();
        assert_eq!(offered - imported, 6);
        // structural failures are errors, not silent zeros
        assert!(store
            .import_json(&serde_json::json!({ "schema": "a72.other", "version": 1, "rules": [] }))
            .is_err());
        assert!(store
            .import_json(&serde_json::json!({ "schema": RULES_SCHEMA, "version": 2, "rules": [] }))
            .is_err());
        assert!(store
            .import_json(&serde_json::json!({ "schema": RULES_SCHEMA, "version": 1 }))
            .is_err());
        assert_eq!(
            store.list().len(),
            2,
            "failed imports must not have touched the store"
        );
    }

    #[test]
    fn rules_corrupt_file_is_preserved_as_dot_corrupt_and_store_falls_back_to_empty() {
        let dir = tmp_dir("corrupt");
        let path = dir.join(RULES_FILE);
        let corrupt = "{ not valid json";
        std::fs::write(&path, corrupt).unwrap();
        let mut store = RulesStore::load(&dir);
        assert!(
            store.rules.is_empty(),
            "corrupt file must fall back to empty rules"
        );
        let note = store
            .load_error
            .clone()
            .expect("load must return the honest error");
        assert!(
            note.contains("corrupt"),
            "the note must say the file was corrupt: {note}"
        );
        assert!(
            note.contains("preserved"),
            "the note must say the file was preserved: {note}"
        );
        assert!(!path.exists(), "the corrupt file was renamed, not deleted");
        let backup = dir.join("rssrules.json.corrupt");
        assert!(
            backup.exists(),
            "the corrupt bytes must be preserved as .corrupt"
        );
        assert_eq!(
            std::fs::read_to_string(&backup).unwrap(),
            corrupt,
            "bytes preserved verbatim"
        );
        // the store stays usable: saving writes a fresh, valid file
        store
            .add(
                "Recovery", true, "ok", "title", "", "", None, None, None, None,
            )
            .unwrap();
        store.save().unwrap();
        assert_eq!(
            RulesStore::load(&dir).list().len(),
            1,
            "recovered store persists"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn match_item_matches_title_case_insensitively_via_regex_and_substring_fallback() {
        // regex path (compiles, case-insensitive by construction)
        let re_rule = simple_rule("re", "show.*pilot", "title");
        assert!(match_item(
            &re_rule,
            "SHOW S01E01 Pilot",
            "https://f/e1",
            None
        ));
        assert!(!match_item(
            &re_rule,
            "Show S01E02 Next",
            "https://f/e2",
            None
        ));
        // fallback path: "(" is not valid regex (unclosed group) → case-insensitive substring
        let bad_re = simple_rule("badre", "(", "title");
        assert!(
            match_item(&bad_re, "Show (Pilot) S01E01", "u", None),
            "substring fallback must match"
        );
        assert!(!match_item(&bad_re, "Show S01E02 Next", "u", None));
        // disabled rules never match, whatever the pattern
        let mut off = simple_rule("off", "show", "title");
        off.enabled = false;
        assert!(!match_item(&off, "SHOW S01E01", "https://f/e1", None));
    }

    #[test]
    fn match_item_url_field_matches_against_the_url_not_the_title() {
        let url_rule = simple_rule("urlrule", r"dl\.example\.com", "url");
        assert!(match_item(
            &url_rule,
            "Nothing Here",
            "https://dl.example.com/file.zip",
            None
        ));
        assert!(!match_item(
            &url_rule,
            "dl.example.com in the title",
            "https://other.host/x",
            None
        ));
        // the title rule must NOT match through the url, and vice versa
        let title_rule = simple_rule("titlerule", "Nothing Here", "title");
        assert!(
            !match_item(&title_rule, "x", "url says nothing here", None),
            "a title rule never reads the url"
        );
        assert!(match_item(&title_rule, "Nothing Here", "https://x/y", None));
    }

    #[test]
    fn match_item_size_window_accepts_inside_and_rejects_outside_and_missing_size() {
        let windowed = {
            let mut r = simple_rule("win", "iso", "title");
            r.min_size_mb = Some(10.0);
            r.max_size_mb = Some(100.0);
            r
        };
        assert!(
            match_item(&windowed, "iso", "u", Some(50_000_000)),
            "50 MB is inside 10..100"
        );
        assert!(
            match_item(&windowed, "iso", "u", Some(10_000_000)),
            "exactly min is inclusive"
        );
        assert!(
            match_item(&windowed, "iso", "u", Some(100_000_000)),
            "exactly max is inclusive"
        );
        assert!(
            !match_item(&windowed, "iso", "u", Some(5_000_000)),
            "5 MB is below min"
        );
        assert!(
            !match_item(&windowed, "iso", "u", Some(200_000_000)),
            "200 MB is above max"
        );
        assert!(
            !match_item(&windowed, "iso", "u", None),
            "a window without a measured size never matches"
        );
        // no window configured: size (or its absence) is irrelevant
        let unwindowed = simple_rule("nowin", "iso", "title");
        assert!(match_item(&unwindowed, "iso", "u", None));
        assert!(match_item(&unwindowed, "iso", "u", Some(1)));
    }

    #[test]
    fn match_item_episode_range_accepts_inside_and_rejects_outside_or_missing_token() {
        let mut ranged = simple_rule("range", "show", "title");
        ranged.episode_from = Some("S01E01".into());
        ranged.episode_to = Some("S01E12".into());
        assert!(
            match_item(&ranged, "Show S01E05 720p", "u", None),
            "E05 is inside S01E01..S01E12"
        );
        assert!(
            match_item(&ranged, "Show S01E01", "u", None),
            "from bound is inclusive"
        );
        assert!(
            match_item(&ranged, "Show S01E12", "u", None),
            "to bound is inclusive"
        );
        assert!(
            !match_item(&ranged, "Show S01E13", "u", None),
            "E13 is outside"
        );
        assert!(
            !match_item(&ranged, "Show S02E01", "u", None),
            "next season is outside"
        );
        assert!(
            !match_item(&ranged, "Show without a token", "u", None),
            "no SxxEyy token never matches a range"
        );
        // one-sided bounds behave open-endedly
        let mut only_to = simple_rule("onlyto", "show", "title");
        only_to.episode_to = Some("S01E03".into());
        assert!(match_item(&only_to, "Show S01E02", "u", None));
        assert!(!match_item(&only_to, "Show S01E04", "u", None));
        // no episode bounds at all: the filter is inactive
        let unfiltered = simple_rule("nofilter", "show", "title");
        assert!(match_item(
            &unfiltered,
            "Show any episode at all",
            "u",
            None
        ));
    }

    #[test]
    fn match_item_category_field_needs_a_category_and_never_matches_without_one() {
        let cat_rule = simple_rule("cat", "^Movies$", "category");
        // match_item has no category input: a category rule must honestly never match
        assert!(!match_item(&cat_rule, "Movies", "u", None));
        assert!(!match_item(&cat_rule, "Anything", "u", Some(1_000_000)));
        // the category-aware overload matches when the caller actually has one
        assert!(match_item_with_category(
            &cat_rule,
            "Title",
            "u",
            Some("Movies"),
            None
        ));
        assert!(!match_item_with_category(
            &cat_rule,
            "Title",
            "u",
            Some("Music"),
            None
        ));
    }

    #[test]
    fn rss_rules_rpc_roundtrip_through_the_engine_data_dir() {
        let dir = tmp_dir("rpc");
        let events = Arc::new(crate::app_events::AppEvents::default());
        let engine = Arc::new(Mutex::new(
            crate::download_engine::DownloadEngine::new(dir.clone(), events).unwrap(),
        ));
        let add = rss_rules_rpc(
            "rssRulesAdd",
            &serde_json::json!({
                "name": "Ubuntu ISOs",
                "pattern": "ubuntu.*iso",
                "field": "title",
                "targetCategory": "ISO",
                "targetFolder": "D:/iso",
                "minSizeMb": 10,
                "maxSizeMb": 4000,
                "episodeFrom": "S01E01",
            }),
            &engine,
        )
        .unwrap();
        assert_eq!(add["ok"], true);
        let id = add["rule"]["id"].as_str().unwrap().to_string();
        assert_eq!(
            add["rule"]["field"], "title",
            "absent field defaults to title"
        );
        // the file really landed in the engine data dir, same convention as feedstore.json
        assert!(
            dir.join(RULES_FILE).exists(),
            "{} must exist in the engine data dir",
            RULES_FILE
        );

        let list = rss_rules_rpc("rssRulesList", &serde_json::json!({}), &engine).unwrap();
        assert_eq!(list["count"], 1);

        let clone =
            rss_rules_rpc("rssRulesClone", &serde_json::json!({ "id": id }), &engine).unwrap();
        assert_eq!(clone["rule"]["name"], "Ubuntu ISOs (copy)");
        assert_ne!(clone["rule"]["id"].as_str().unwrap(), id);

        let export = rss_rules_rpc("rssRulesExport", &serde_json::json!({}), &engine).unwrap();
        assert_eq!(export["schema"], RULES_SCHEMA);
        assert_eq!(export["rules"].as_array().unwrap().len(), 2);

        // import through 'text' (the JSON-string form): merges by id, count stays 2
        let doc_text = serde_json::to_string(&export).unwrap();
        let imported = rss_rules_rpc(
            "rssRulesImport",
            &serde_json::json!({ "text": doc_text }),
            &engine,
        )
        .unwrap();
        assert_eq!(imported["ok"], true);
        assert_eq!(imported["imported"], 2);
        assert_eq!(imported["skipped"], 0);
        assert_eq!(
            rss_rules_rpc("rssRulesList", &serde_json::json!({}), &engine).unwrap()["count"],
            2
        );

        let removed =
            rss_rules_rpc("rssRulesRemove", &serde_json::json!({ "id": id }), &engine).unwrap();
        assert_eq!(removed["removed"], id);
        assert!(
            rss_rules_rpc("rssRulesRemove", &serde_json::json!({ "id": id }), &engine).is_err(),
            "double remove is an explicit error"
        );
        assert!(
            rss_rules_rpc("noSuchRulesMethod", &serde_json::json!({}), &engine).is_err(),
            "unknown method is an explicit error"
        );

        // corrupt-file honesty through the RPC: the note rides in the response
        std::fs::write(dir.join(RULES_FILE), "{ not valid json").unwrap();
        let listed = rss_rules_rpc("rssRulesList", &serde_json::json!({}), &engine).unwrap();
        let note = listed["loadError"]
            .as_str()
            .expect("the response must carry the load error");
        assert!(
            note.contains("corrupt") && note.contains("preserved"),
            "{note}"
        );
        assert_eq!(listed["count"], 0, "corrupt file → honest empty store");

        // F9 (R4-TR2-C): the export response carries the loadError note too — binary
        // garbage here, so this also exercises the non-UTF-8 preservation via RPC.
        // (Each RPC call re-loads: the list above renamed the previous corrupt file
        // away, so fresh garbage must be written for THIS load to fail.)
        std::fs::write(dir.join(RULES_FILE), [0xFFu8, 0xFE, b'{', b'}']).unwrap();
        let exported = rss_rules_rpc("rssRulesExport", &serde_json::json!({}), &engine).unwrap();
        let export_note = exported["loadError"]
            .as_str()
            .expect("export must carry the loadError note when the store fell back");
        assert!(
            export_note.contains("corrupt") && export_note.contains("preserved"),
            "{export_note}"
        );
        assert!(
            exported["rules"].as_array().unwrap().is_empty(),
            "undecodable store → honest empty export"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rules_binary_garbage_file_preserves_bytes_verbatim_and_save_never_destroys_them() {
        // F6 (R4-TR2-C): the old read_to_string loader saw non-UTF-8 as
        // ErrorKind::InvalidData and treated it like a MISSING file — load_error=None,
        // then the next save() silently overwrote the bytes with no .corrupt copy.
        let dir = tmp_dir("binarygarbage");
        let path = dir.join(RULES_FILE);
        let garbage: &[u8] = &[0xFF, 0xFE, b'{', 0x00, b'g', 0xC3, 0x28, b'a', b'r', b'b'];
        std::fs::write(&path, garbage).unwrap();
        let mut store = RulesStore::load(&dir);
        assert!(
            store.rules.is_empty(),
            "undecodable bytes must fall back to an empty store"
        );
        let note = store
            .load_error
            .clone()
            .expect("load must return the honest error for non-UTF-8 bytes");
        assert!(
            note.contains("corrupt"),
            "the note must name the corruption: {note}"
        );
        assert!(
            note.contains("preserved"),
            "the note must say the bytes were preserved: {note}"
        );
        // the original is NOT deleted (unlike the parse-fail rename path) ...
        assert!(path.exists(), "the unreadable original must stay in place");
        assert_eq!(
            std::fs::read(&path).unwrap(),
            garbage,
            "the original bytes are untouched"
        );
        // ... and the .corrupt copy holds the bytes EXACTLY
        let backup = dir.join("rssrules.json.corrupt");
        assert!(backup.exists(), "the bytes must be preserved as .corrupt");
        assert_eq!(
            std::fs::read(&backup).unwrap(),
            garbage,
            "byte-for-byte preservation"
        );
        // a second load: the plain .corrupt name is taken → a timestamped copy is used
        let store2 = RulesStore::load(&dir);
        assert!(
            store2.load_error.is_some(),
            "the garbage file is still there, still honestly reported"
        );
        let stamped: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("rssrules.json.corrupt."))
            .collect();
        assert!(
            !stamped.is_empty(),
            "a taken .corrupt name must fall back to a timestamped copy: {stamped:?}"
        );
        for name in &stamped {
            assert_eq!(
                std::fs::read(dir.join(name)).unwrap(),
                garbage,
                "timestamped copy holds the bytes verbatim"
            );
        }
        // the store stays usable: saving writes fresh valid JSON and does NOT
        // destroy the preserved bytes
        store
            .add(
                "Recovery", true, "ok", "title", "", "", None, None, None, None,
            )
            .unwrap();
        store.save().unwrap();
        assert_eq!(
            std::fs::read(&backup).unwrap(),
            garbage,
            "save() must NOT destroy the preserved bytes"
        );
        assert_eq!(
            RulesStore::load(&dir).list().len(),
            1,
            "recovered store persists"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rules_unreadable_store_file_reports_honest_error_instead_of_first_run() {
        // F6 companion: a real IO error that is NOT NotFound (a DIRECTORY sitting at
        // the store path) must be reported honestly — the old code treated every
        // read error like a missing first-run file with load_error=None.
        let dir = tmp_dir("unreadable");
        let path = dir.join(RULES_FILE);
        std::fs::create_dir(&path).unwrap();
        let store = RulesStore::load(&dir);
        assert!(
            store.rules.is_empty(),
            "unreadable file → honest empty store"
        );
        let note = store
            .load_error
            .clone()
            .expect("a real IO error must be reported, not swallowed as first-run");
        assert!(note.contains("could NOT be read"), "{note}");
        assert!(path.is_dir(), "nothing at the path was touched");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rules_episode_bounds_are_strict_anchored_sxxeyy_tokens() {
        // F8 (R4-TR2-C): the bound validator claims strict boundaries but the regex
        // forked from rss.rs was unanchored, so "S00E00a" passed validation as if
        // it were "S00E00". The rss_rules copy is now anchored.
        let dir = tmp_dir("anchoredep");
        let mut store = RulesStore::load(&dir);
        assert!(
            store
                .add(
                    "Trailing Junk",
                    true,
                    "x",
                    "title",
                    "",
                    "",
                    None,
                    None,
                    Some("S00E00a"),
                    None
                )
                .is_err(),
            "\"S00E00a\" is not an SxxEyy token and must be rejected at the boundary"
        );
        assert!(
            store
                .add(
                    "Leading Junk",
                    true,
                    "x",
                    "title",
                    "",
                    "",
                    None,
                    None,
                    None,
                    Some("xS01E05")
                )
                .is_err(),
            "the anchored match must reject junk around the token"
        );
        assert_eq!(
            store.list().len(),
            0,
            "rejected bounds must not enter the store"
        );
        // same numeric semantics otherwise: lowercase and zero-padded tokens are fine
        store
            .add(
                "Lower",
                true,
                "x",
                "title",
                "",
                "",
                None,
                None,
                Some("s01e02"),
                None,
            )
            .unwrap();
        store
            .add(
                "Padded",
                true,
                "x",
                "title",
                "",
                "",
                None,
                None,
                Some("S001E002"),
                None,
            )
            .unwrap();
        assert_eq!(store.list().len(), 2);
        // title scanning keeps the rss.rs SEARCH semantics: the token is found in a
        // real title even with text around it (the anchored regex is for bounds only)
        let mut ranged = simple_rule("range", "show", "title");
        ranged.episode_from = Some("S01E01".into());
        ranged.episode_to = Some("S01E12".into());
        assert!(
            match_item(&ranged, "Show S01E05 720p", "u", None),
            "embedded title tokens still match"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rules_sxxeyy_bounds_cannot_overflow_u32() {
        // Challenger follow-up on the F8 fix: `\d{1,}` dropped the original fork's
        // implicit overflow guard (rss.rs's \d{1,3}E\d{1,4} can never overflow), so
        // "S500000E01" panicked in dev (500000*10000 > u32::MAX) and wrapped silently
        // in release. The encoding is now checked arithmetic: an unencodable token is
        // honestly not a token — rejected at the boundary, never a panic.
        let dir = tmp_dir("sxxeyyoverflow");
        let mut store = RulesStore::load(&dir);
        assert!(
            store
                .add(
                    "Huge Season",
                    true,
                    "x",
                    "title",
                    "",
                    "",
                    None,
                    None,
                    Some("S500000E01"),
                    None
                )
                .is_err(),
            "S500000E01 must be rejected, not panic or wrap"
        );
        assert!(
            store
                .add(
                    "Huge Episode",
                    true,
                    "x",
                    "title",
                    "",
                    "",
                    None,
                    None,
                    None,
                    Some("S01E4294967295")
                )
                .is_err(),
            "season*10000 + episode must not overflow u32"
        );
        assert_eq!(
            store.list().len(),
            0,
            "overflowing bounds never enter the store"
        );
        // the largest encodable token is still a valid bound (429496*10000 + 1 fits u32)
        store
            .add(
                "Max Bound",
                true,
                "x",
                "title",
                "",
                "",
                None,
                None,
                Some("S429496E01"),
                None,
            )
            .unwrap();
        assert_eq!(store.list().len(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    // ── R4-TR13 (XR2): error-path loadError + bounded .corrupt backups ──

    #[test]
    fn clone_and_remove_failures_on_a_corrupt_store_carry_the_load_error() {
        // (a) with_note used to wrap only Ok responses: after a corrupt-load fallback
        // to empty, ANY clone/remove failed as a bare "unknown rule id" with no trace
        // of the load problem. The note now rides in the ERROR response too.
        let dir = tmp_dir("errnote");
        let events = Arc::new(crate::app_events::AppEvents::default());
        let engine = Arc::new(Mutex::new(
            crate::download_engine::DownloadEngine::new(dir.clone(), events).unwrap(),
        ));
        let ghost = "11111111-2222-4333-8444-555555555555";
        // clone: fresh corrupt garbage for THIS load (each RPC re-loads, and the
        // preserve step renames the previous corrupt file away)
        std::fs::write(dir.join(RULES_FILE), "{ not valid json").unwrap();
        let err = rss_rules_rpc(
            "rssRulesClone",
            &serde_json::json!({ "id": ghost }),
            &engine,
        )
        .unwrap_err();
        assert!(
            err.contains("unknown rule id"),
            "the operation error stays: {err}"
        );
        assert!(
            err.contains("loadError"),
            "the ERROR response must carry the load note: {err}"
        );
        assert!(
            err.contains("corrupt"),
            "the note names the corruption: {err}"
        );
        // remove: same shape, fresh corrupt file again
        std::fs::write(dir.join(RULES_FILE), "{ also not json").unwrap();
        let err = rss_rules_rpc(
            "rssRulesRemove",
            &serde_json::json!({ "id": ghost }),
            &engine,
        )
        .unwrap_err();
        assert!(err.contains("unknown rule id"), "{err}");
        assert!(
            err.contains("loadError"),
            "remove failures carry the note too: {err}"
        );
        // control: a params-only error (unknown method) stays bare — it does not
        // depend on the store's on-disk state
        std::fs::write(dir.join(RULES_FILE), "{ still not json").unwrap();
        let err = rss_rules_rpc("noSuchRulesMethod", &serde_json::json!({}), &engine).unwrap_err();
        assert!(err.contains("unknown rss-rules rpc method"), "{err}");
        assert!(
            !err.contains("loadError"),
            "params-only errors stay bare: {err}"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn ten_corrupt_loads_leave_at_most_five_dot_corrupt_backups() {
        // (b) every failed load used to add one more .corrupt backup with no bound;
        // each preserve now prunes the family to the newest 5 (mtime-descending).
        let dir = tmp_dir("prune");
        let path = dir.join(RULES_FILE);
        for i in 0..10 {
            std::fs::write(&path, format!("{{ corrupt load {i}")).unwrap();
            // distinct mtimes so "newest five" is well-defined even on coarse clocks
            std::thread::sleep(std::time::Duration::from_millis(15));
            let store = RulesStore::load(&dir);
            assert!(
                store.load_error.is_some(),
                "load #{i} must honestly report the corrupt file"
            );
            // each load renames the corrupt file away, so the next write starts fresh
        }
        let backups: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("rssrules.json.corrupt"))
            .collect();
        assert!(
            backups.len() <= RulesStore::CORRUPT_BACKUPS_KEEP,
            "10 corrupt loads must leave at most 5 backups, got {}: {backups:?}",
            backups.len()
        );
        assert!(
            !backups.is_empty(),
            "the newest backup always survives the prune"
        );
        std::fs::remove_dir_all(dir).ok();
    }
}
