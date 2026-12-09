//! rssrules — RSS auto-rules store + matching (owner harvest H-8): a rules file
//! with schema_version + atomic save, per-rule seen-links memory, deterministic
//! matching against a fetched feed. Honest: a rule never invents episodes.
//!
//! EXPORT FORMAT NOTE (state portability): `export_rules` deliberately keeps
//! each rule's `seen` links in the emitted JSON — moving rules between installs
//! must not re-download everything already handled on the source install.
//! The schema marker is `RULES_SCHEMA` ("a72rss-rules"), version `RULES_VERSION`.

use crate::rss::Feed;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

pub const RULES_SCHEMA: &str = "a72rss-rules";
pub const RULES_VERSION: u64 = 1;
/// Per-rule seen-link memory cap; oldest links are drained beyond it.
pub const SEEN_CAP: usize = 500;
/// Rule-name length cap (chars, after trim) — mirrors category-name hygiene.
pub const NAME_MAX_CHARS: usize = 64;

/// One RSS auto-rule. Everything except `name` and `feed_url` defaults on
/// deserialize so hand-written/imported files stay forward-compatible.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RssRule {
    /// Unique in the store, stored in the TRIMMED canonical form:
    /// `clone_rule` and `import_rules` canonicalize with `trim()` and
    /// uniqueness is judged on the trimmed form (length checks in
    /// `validate_rule` are likewise judged after trim).
    pub name: String,
    pub feed_url: String,
    #[serde(default)]
    pub season: Option<u32>,
    #[serde(default)]
    pub episode: Option<u32>, // both Some → rss::episode_filter on the title
    #[serde(default)]
    pub must_contain: Vec<String>, // ALL substrings required (case-insensitive)
    #[serde(default)]
    pub must_not_contain: Vec<String>, // ANY substring refuses (case-insensitive)
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default = "default_queue")]
    pub queue: String, // default "main"
    #[serde(default)]
    pub save_path: Option<String>, // relative under downloads_dir; validated by bridge via organize
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub seen: Vec<String>, // persisted seen links (bounded SEEN_CAP)
}

fn default_queue() -> String {
    "main".to_string()
}

fn default_true() -> bool {
    true
}

/// On-disk rules document. Written by `RulesStore::save`, read by `load`.
#[derive(Debug, Serialize, Deserialize)]
struct RulesDoc {
    schema: String,
    version: u64,
    rules: Vec<RssRule>,
}

/// Monotonic counter giving every `save` a unique temp file (combined with
/// the process id) so concurrent bridge threads never share one temp path —
/// a fixed shared temp name could interleave create/truncate/partial-write
/// between two threads and the rename would publish the other writer's
/// corrupt bytes.
static SAVE_SEQ: AtomicU64 = AtomicU64::new(0);

pub struct RulesStore {
    path: PathBuf,
}

impl RulesStore {
    pub fn at(path: impl Into<PathBuf>) -> RulesStore {
        RulesStore { path: path.into() }
    }

    /// Load the rules file. A MISSING file is an empty store; a CORRUPT file,
    /// a foreign schema, or a newer version is a named error (truth law).
    /// Every stored rule is validated and names must be unique — a file that
    /// would fail `save` must not sneak back in through `load`.
    pub fn load(&self) -> Result<Vec<RssRule>, String> {
        let txt = match fs::read_to_string(&self.path) {
            Ok(txt) => txt,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("rss rules unreadable: {e}")),
        };
        let doc: RulesDoc =
            serde_json::from_str(&txt).map_err(|e| format!("corrupt rss rules: {e}"))?;
        if doc.schema != RULES_SCHEMA {
            return Err(format!(
                "rss rules file has wrong schema {:?} — expected {:?}",
                doc.schema, RULES_SCHEMA
            ));
        }
        if doc.version > RULES_VERSION {
            return Err("rss rules from a newer version — refusing".to_string());
        }
        ensure_unique_names(&doc.rules)?;
        for r in &doc.rules {
            validate_rule(r)?;
        }
        Ok(doc.rules)
    }

    /// Atomic save (unique per-writer temp file → fsync → rename → directory
    /// fsync) — the settings::Store::save pattern hardened for concurrent
    /// bridge threads: every write gets its own temp path (pid + counter, see
    /// `SAVE_SEQ`), so each rename publishes only that writer's fully-synced
    /// bytes. Enforces unique names and validates every rule before any byte
    /// is written. Names should already be the canonical trimmed form (see
    /// `RssRule::name`).
    pub fn save(&self, rules: &[RssRule]) -> Result<(), String> {
        ensure_unique_names(rules)?;
        for r in rules {
            validate_rule(r)?;
        }
        let doc = RulesDoc {
            schema: RULES_SCHEMA.to_string(),
            version: RULES_VERSION,
            rules: rules.to_vec(),
        };
        let txt =
            serde_json::to_string_pretty(&doc).map_err(|e| format!("rss rules encode: {e}"))?;
        // Unique temp name per write (pid + monotonic counter): a shared
        // fixed temp file would let two concurrent writers truncate each
        // other mid-write and publish garbage on rename.
        let file_name = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "rssrules".to_string());
        let tmp = self.path.with_file_name(format!(
            "{file_name}.tmp{}-{}",
            std::process::id(),
            SAVE_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("rss rules save failed: {e}"))?;
        }
        let write = || -> std::io::Result<()> {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(txt.as_bytes())?;
            f.sync_all()?;
            Ok(())
        };
        write().map_err(|e| format!("rss rules save failed: {e}"))?;
        fs::rename(&tmp, &self.path).map_err(|e| format!("rss rules save failed: {e}"))?;
        // fsync the directory so the rename itself is durable (journal lesson).
        if let Some(parent) = self.path.parent() {
            if let Ok(d) = fs::File::open(parent) {
                let _ = d.sync_all();
            }
        }
        Ok(())
    }
}

/// Shared name rules (used by `validate_rule` and `clone_rule`): 1..=64 chars
/// after trim, no path separators, no ASCII control characters.
fn validate_name(name: &str) -> Result<(), String> {
    let t = name.trim();
    if t.is_empty() {
        return Err("rule name is empty".to_string());
    }
    let n = t.chars().count();
    if n > NAME_MAX_CHARS {
        return Err(format!(
            "rule name too long ({n} chars, max {NAME_MAX_CHARS})"
        ));
    }
    if let Some(ch) = t
        .chars()
        .find(|c| matches!(c, '/' | '\\') || c.is_ascii_control())
    {
        return Err(format!("rule name contains forbidden character {ch:?}"));
    }
    Ok(())
}

/// Validate one rule: name hygiene, http(s) feed URL, non-empty queue, no
/// blank filter entries, and season/episode set together or not at all
/// (numbering itself is NOT capped beyond u32 — a named error only when
/// exactly one of the pair is set).
/// A rule with NO filters (empty must_contain/must_not_contain and no
/// season/episode) is valid and matches every feed item — match-all is
/// legal. Stored names are the trimmed canonical form (see `RssRule::name`);
/// length and character checks are judged AFTER trim.
pub fn validate_rule(rule: &RssRule) -> Result<(), String> {
    validate_name(&rule.name)?;
    if !rule.feed_url.starts_with("http://") && !rule.feed_url.starts_with("https://") {
        return Err(format!(
            "rule {} feed_url must start http:// or https://",
            rule.name
        ));
    }
    if rule.queue.trim().is_empty() {
        return Err(format!("rule {} queue is empty", rule.name));
    }
    if let Some(bad) = rule.must_contain.iter().find(|s| s.trim().is_empty()) {
        return Err(format!(
            "rule {} has a blank must_contain entry {:?}",
            rule.name, bad
        ));
    }
    if let Some(bad) = rule.must_not_contain.iter().find(|s| s.trim().is_empty()) {
        return Err(format!(
            "rule {} has a blank must_not_contain entry {:?}",
            rule.name, bad
        ));
    }
    if rule.season.is_some() != rule.episode.is_some() {
        return Err(format!(
            "rule {} season/episode must both be set or both be unset",
            rule.name
        ));
    }
    Ok(())
}

/// Does `item_title` pass this rule's filters? `enabled` is deliberately NOT
/// checked here — the caller (`apply_rule` consumers in the bridge) decides
/// whether a disabled rule runs at all. must_contain is ALL (substring,
/// unicode-aware case-insensitive via `str::to_lowercase` on BOTH sides —
/// ÉCOLE matches école), must_not_contain is ANY-refuses (same folding);
/// when season+episode are set the title must additionally carry that SxxEyy
/// token (rss::episode_filter). A rule with no filters matches every title
/// (match-all is legal — see `validate_rule`).
pub fn rule_matches(rule: &RssRule, item_title: &str) -> bool {
    let t = item_title.to_lowercase();
    for needle in &rule.must_contain {
        if !t.contains(&needle.to_lowercase()) {
            return false;
        }
    }
    for needle in &rule.must_not_contain {
        if t.contains(&needle.to_lowercase()) {
            return false;
        }
    }
    if let (Some(s), Some(e)) = (rule.season, rule.episode) {
        return crate::rss::episode_filter(item_title, s, e);
    }
    true
}

/// Items of `feed` this rule wants RIGHT NOW: link not already in
/// `rule.seen` and `rule_matches` true, in feed order. The SAME link
/// appearing twice in one feed yields only its FIRST occurrence, so a check
/// pass never double-enqueues. Does NOT mutate `seen` — the caller persists
/// via `record_seen` only after a successful enqueue, so a failed download
/// is retried on the next pass (never lost).
pub fn apply_rule(rule: &RssRule, feed: &Feed) -> Vec<crate::rss::FeedItem> {
    let mut out: Vec<crate::rss::FeedItem> = Vec::new();
    for item in &feed.items {
        if rule.seen.iter().any(|l| l == &item.link) {
            continue;
        }
        if !rule_matches(rule, &item.title) {
            continue;
        }
        if out.iter().any(|k| k.link == item.link) {
            continue; // duplicate link inside this feed — first occurrence wins
        }
        out.push(item.clone());
    }
    out
}

/// Append `links` to the rule's seen memory, dedupe (first occurrence wins,
/// existing order kept), and drain the OLDEST entries beyond `SEEN_CAP`.
pub fn record_seen(rule: &mut RssRule, links: &[String]) {
    for l in links {
        if !rule.seen.contains(l) {
            rule.seen.push(l.clone());
        }
    }
    if rule.seen.len() > SEEN_CAP {
        let overflow = rule.seen.len() - SEEN_CAP;
        rule.seen.drain(0..overflow);
    }
}

/// Duplicate `name`'s rule as `new_name`. The source is looked up by exact
/// name (stored names are canonical/trimmed), `new_name` must pass name
/// validation and be unique among `rules` (uniqueness judged on the trimmed
/// form). The clone STORES the trimmed canonical name and carries the same
/// config but an EMPTY seen — a fresh start, honestly reported as such.
pub fn clone_rule(rules: &[RssRule], name: &str, new_name: &str) -> Result<RssRule, String> {
    let src = rules
        .iter()
        .find(|r| r.name == name)
        .ok_or_else(|| format!("rule not found: {name}"))?;
    validate_name(new_name)?;
    let canonical = new_name.trim().to_string();
    if rules.iter().any(|r| r.name.trim() == canonical) {
        return Err(format!("duplicate rule name: {canonical}"));
    }
    let mut cloned = src.clone();
    cloned.name = canonical;
    cloned.seen = Vec::new();
    Ok(cloned)
}

/// Serialize rules for portability as pretty JSON:
/// `{"schema":"a72rss-rules","version":1,"exported_unix":<unix secs>,"rules":[...]}`.
/// `seen` is INCLUDED on purpose (state portability — see module comment).
pub fn export_rules(rules: &[RssRule]) -> Result<String, String> {
    let exported_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| format!("clock before unix epoch: {e}"))?
        .as_secs();
    let doc = serde_json::json!({
        "schema": RULES_SCHEMA,
        "version": RULES_VERSION,
        "exported_unix": exported_unix,
        "rules": rules,
    });
    serde_json::to_string_pretty(&doc).map_err(|e| format!("rss rules export: {e}"))
}

/// Parse an `export_rules` payload back into rules. Schema and version are
/// checked first (newer version → named refusal), then unique names, then
/// every rule is validated. An empty `rules` array is valid.
pub fn import_rules(text: &str) -> Result<Vec<RssRule>, String> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("rss rules import corrupt: {e}"))?;
    let schema = v
        .get("schema")
        .and_then(|x| x.as_str())
        .ok_or_else(|| "rss rules import: missing-or-invalid schema".to_string())?;
    if schema != RULES_SCHEMA {
        return Err(format!(
            "rss rules import: wrong schema {schema:?} — expected {RULES_SCHEMA:?}"
        ));
    }
    let version = v
        .get("version")
        .and_then(|x| x.as_u64())
        .ok_or_else(|| "rss rules import: missing-or-invalid version".to_string())?;
    if version > RULES_VERSION {
        return Err("rss rules from a newer version — refusing".to_string());
    }
    let mut rules: Vec<RssRule> = serde_json::from_value(
        v.get("rules")
            .cloned()
            .ok_or_else(|| "rss rules import: missing-or-invalid rules array".to_string())?,
    )
    .map_err(|e| format!("rss rules import corrupt: {e}"))?;
    // Stored names are the trimmed canonical form (see `RssRule::name`), so
    // an import of "  spaced  " lands as "spaced" and uniqueness is judged
    // on the trimmed form right after canonicalization.
    for r in &mut rules {
        r.name = r.name.trim().to_string();
    }
    ensure_unique_names(&rules)?;
    for r in &rules {
        validate_rule(r)?;
    }
    Ok(rules)
}

/// Names are unique keys of the store (case-sensitive), same policy as the
/// category tree in organize.rs — but judged on the TRIMMED canonical form,
/// so "same" and " same " collide exactly like the stored canonical name.
fn ensure_unique_names(rules: &[RssRule]) -> Result<(), String> {
    for (i, r) in rules.iter().enumerate() {
        let name = r.name.trim();
        if rules[..i].iter().any(|o| o.name.trim() == name) {
            return Err(format!("duplicate rule name: {}", r.name));
        }
    }
    Ok(())
}
