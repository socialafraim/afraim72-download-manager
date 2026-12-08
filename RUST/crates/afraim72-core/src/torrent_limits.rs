//! torrent_limits — seeding and transfer policy limits (C# `TorrentLimits.cs` + the seed-policy
//! settings half of `SeedPolicy.cs`), no torrent crate (decision D6).
//!
//! The guard half that used to live here (the size/depth/token ceilings, `read_file`,
//! `copy_bounded`, `validate`) belongs to the metadata picker and moved with
//! `crate::torrent_meta` — the pre-rewrite fragment's guard tests drifted into this file and
//! are the metadata module's tests now. What stays here is the policy the engine applies to
//! torrent traffic: transfer caps (`TorrentLimits`, 0 = unlimited), the app-level seeding rule
//! (`SeedPolicySettings`), and the `torrent-policy.json` document that persists both
//! (`TorrentPolicy`), following the same load/save style as `settings.rs`.
//!
//! Honesty rules: a negative cap cannot exist after `validate` (it is clamped to 0, and 0 means
//! unlimited exactly as `TorrentJob.LimitBps` treats it), `done_rule` describes the rule in
//! words instead of hiding it behind fields, and a corrupt policy file falls back to defaults
//! with a logged warning rather than half-applied values.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Transfer caps for torrent traffic; every field uses `0` as "unlimited", the convention
/// `TorrentJob.LimitBps` (non-positive limit ⇒ no cap) already established for the engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TorrentLimits {
    /// Download cap in KB/s; 0 = unlimited.
    pub max_download_kbps: i32,
    /// Upload (seed) cap in KB/s; 0 = unlimited.
    pub max_upload_kbps: i32,
    /// Peer connections per torrent; 0 = unlimited.
    pub max_peers: i32,
    /// Torrents running at the same time; 0 = unlimited.
    pub max_active_torrents: i32,
}

impl TorrentLimits {
    /// Clamps every negative field to 0, so a hand-edited or hostile `torrent-policy.json` can
    /// never produce a negative cap; positive values pass through untouched.
    pub fn validate(&mut self) {
        if self.max_download_kbps < 0 {
            self.max_download_kbps = 0;
        }
        if self.max_upload_kbps < 0 {
            self.max_upload_kbps = 0;
        }
        if self.max_peers < 0 {
            self.max_peers = 0;
        }
        if self.max_active_torrents < 0 {
            self.max_active_torrents = 0;
        }
    }

    /// The cap in KB/s as the engine should apply it: never negative, 0 = unlimited.
    pub fn effective_kbps(value: i32) -> i32 {
        value.max(0)
    }
}

/// The app-level seeding rule (C# `SeedPolicy`): when a finished torrent may keep seeding and
/// what happens when the rule is met. The per-item rule on `DownloadItem` always wins when the
/// item carries one; these settings are the default for new items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeedPolicySettings {
    seed_ratio: f64,
    seed_minutes: i32,
    pause_when_done: bool,
}

impl Default for SeedPolicySettings {
    fn default() -> Self {
        // "No rule" and pause (nothing is deleted by default) — the safe choice for a policy the
        // user has not configured yet.
        SeedPolicySettings {
            seed_ratio: 0.0,
            seed_minutes: 0,
            pause_when_done: true,
        }
    }
}

impl SeedPolicySettings {
    /// Builds the settings through the same picker normalization the item-level dialog uses
    /// (`crate::seed_policy::normalize`): negatives and non-finite ratios are "off", not
    /// unlimited, and the advertised caps (100.0x / 10080 min) are applied.
    pub fn new(seed_ratio: f64, seed_minutes: i32, pause_when_done: bool) -> Self {
        let (ratio, minutes) = crate::seed_policy::normalize(Some(seed_ratio), Some(seed_minutes));
        SeedPolicySettings {
            seed_ratio: ratio,
            seed_minutes: minutes,
            pause_when_done,
        }
    }

    /// The ratio part of the rule; 0.0 means the ratio is not a stop condition.
    pub fn seed_ratio(&self) -> f64 {
        self.seed_ratio
    }

    /// The minute budget of the rule; 0 means time is not a stop condition.
    pub fn seed_minutes(&self) -> i32 {
        self.seed_minutes
    }

    /// Whether the engine pauses (instead of just stopping) once the rule is met.
    pub fn pause_when_done(&self) -> bool {
        self.pause_when_done
    }

    /// The honest description of when seeding stops — the same words the settings page shows,
    /// and the same semantics `crate::seed_policy::should_stop` applies per item.
    pub fn done_rule(&self) -> String {
        let has_ratio = self.seed_ratio > 0.0;
        let has_minutes = self.seed_minutes > 0;
        if !has_ratio && !has_minutes {
            return "no seed rule: seeding stops as soon as the download finishes".to_string();
        }
        let when = if has_ratio && has_minutes {
            format!(
                "seed until ratio {:.2}x or {} minutes, whichever comes first",
                self.seed_ratio, self.seed_minutes
            )
        } else if has_ratio {
            format!("seed until ratio {:.2}x", self.seed_ratio)
        } else {
            format!("seed for {} minutes", self.seed_minutes)
        };
        if self.pause_when_done {
            format!("{when}; then pause the torrent")
        } else {
            format!("{when}; then stop without pausing")
        }
    }
}

/// The `torrent-policy.json` document: transfer limits plus the default seed policy.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TorrentPolicy {
    pub limits: TorrentLimits,
    pub seed: SeedPolicySettings,
}

impl TorrentPolicy {
    const FILE: &'static str = "torrent-policy.json";

    fn path(data_dir: &Path) -> PathBuf {
        data_dir.join(Self::FILE)
    }

    /// Loads `torrent-policy.json`; a missing or corrupt file falls back to defaults (with a
    /// logged warning for the corrupt case), exactly like `settings.rs`. Loaded limits are
    /// validated, so negative caps cannot survive a round trip.
    pub fn load(data_dir: &Path) -> TorrentPolicy {
        let path = Self::path(data_dir);
        let parsed = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<TorrentPolicy>(&text).ok());
        match parsed {
            Some(mut policy) => {
                policy.limits.validate();
                policy
            }
            None => {
                if path.exists() {
                    crate::app_log::warn("torrent-policy.json was corrupt; defaults applied");
                }
                TorrentPolicy::default()
            }
        }
    }

    /// Saves the policy atomically (temp file + rename), with explicit errors on failure.
    pub fn save(&self, data_dir: &Path) -> Result<(), String> {
        let path = Self::path(data_dir);
        std::fs::create_dir_all(data_dir)
            .map_err(|error| format!("cannot create {} : {error}", data_dir.display()))?;
        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|error| format!("cannot serialize the torrent policy: {error}"))?;
        let tmp = data_dir.join("torrent-policy.json.tmp");
        std::fs::write(&tmp, bytes)
            .map_err(|error| format!("cannot write {} : {error}", tmp.display()))?;
        std::fs::rename(&tmp, &path)
            .map_err(|error| format!("cannot replace {} : {error}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("a72limits-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    // ── TorrentLimitsTests: the caps, ported states ──────────────────────────
    // (The pre-rewrite fragment carried the bencode-guard tests here; those belong to the
    // metadata picker and moved with `torrent_meta` — see this module's header.)

    #[test]
    fn zero_means_unlimited_everywhere() {
        let limits = TorrentLimits::default();
        assert_eq!(limits.max_download_kbps, 0);
        assert_eq!(limits.max_upload_kbps, 0);
        assert_eq!(limits.max_peers, 0);
        assert_eq!(limits.max_active_torrents, 0);
        assert_eq!(TorrentLimits::effective_kbps(0), 0);
    }

    #[test]
    fn negative_limits_are_clamped_to_zero() {
        let mut limits = TorrentLimits {
            max_download_kbps: -1,
            max_upload_kbps: -2048,
            max_peers: -3,
            max_active_torrents: -7,
        };
        limits.validate();
        assert_eq!(limits, TorrentLimits::default());
        assert_eq!(TorrentLimits::effective_kbps(-100), 0);
    }

    #[test]
    fn positive_limits_survive_validation_unchanged() {
        let mut limits = TorrentLimits {
            max_download_kbps: 2048,
            max_upload_kbps: 512,
            max_peers: 60,
            max_active_torrents: 4,
        };
        limits.validate();
        assert_eq!(limits.max_download_kbps, 2048);
        assert_eq!(limits.max_upload_kbps, 512);
        assert_eq!(limits.max_peers, 60);
        assert_eq!(limits.max_active_torrents, 4);
        assert_eq!(TorrentLimits::effective_kbps(512), 512);
    }

    #[test]
    fn limits_roundtrip_through_json() {
        let limits = TorrentLimits {
            max_download_kbps: 1024,
            max_upload_kbps: 256,
            max_peers: 40,
            max_active_torrents: 2,
        };
        let json = serde_json::to_string(&limits).unwrap();
        let back: TorrentLimits = serde_json::from_str(&json).unwrap();
        assert_eq!(back, limits);
        assert!(json.contains("\"max_download_kbps\":1024"), "{json}");
    }

    // ── SeedPolicySettings: the done rule in words ───────────────────────────

    #[test]
    fn a_ratio_and_a_minute_budget_make_a_combined_done_rule() {
        let policy = SeedPolicySettings::new(2.0, 30, true);
        assert_eq!(policy.seed_ratio(), 2.0);
        assert_eq!(policy.seed_minutes(), 30);
        let rule = policy.done_rule();
        assert!(rule.contains("ratio 2.00x"), "{rule}");
        assert!(rule.contains("30 minutes"), "{rule}");
        assert!(rule.contains("whichever comes first"), "{rule}");
        assert!(rule.contains("then pause"), "{rule}");
    }

    #[test]
    fn a_ratio_only_rule_mentions_only_the_ratio() {
        let rule = SeedPolicySettings::new(1.5, 0, false).done_rule();
        assert!(rule.contains("ratio 1.50x"), "{rule}");
        assert!(!rule.contains("minutes"), "{rule}");
        assert!(rule.contains("stop without pausing"), "{rule}");
    }

    #[test]
    fn a_time_only_rule_mentions_only_the_minutes() {
        let rule = SeedPolicySettings::new(0.0, 45, true).done_rule();
        assert!(rule.contains("45 minutes"), "{rule}");
        assert!(!rule.contains("ratio"), "{rule}");
    }

    #[test]
    fn no_rule_says_so_honestly() {
        let rule = SeedPolicySettings::default().done_rule();
        assert!(rule.contains("no seed rule"), "{rule}");
        assert!(!rule.contains("then"), "{rule}");
    }

    #[test]
    fn new_normalizes_picker_values() {
        // the same caps and the "negatives are off, not unlimited" rule the dialog advertises
        let off = SeedPolicySettings::new(-3.0, -5, true);
        assert_eq!(off.seed_ratio(), 0.0);
        assert_eq!(off.seed_minutes(), 0);
        assert_eq!(off.done_rule(), SeedPolicySettings::default().done_rule());
        let capped = SeedPolicySettings::new(250.0, 999999, false);
        assert_eq!(capped.seed_ratio(), 100.0);
        assert_eq!(capped.seed_minutes(), 10080);
    }

    // ── TorrentPolicy: the torrent-policy.json document ──────────────────────

    #[test]
    fn policy_saves_and_loads_from_torrent_policy_json() {
        let dir = scratch("roundtrip");
        let mut policy = TorrentPolicy::default();
        policy.limits.max_download_kbps = 2048;
        policy.limits.max_peers = 50;
        policy.seed = SeedPolicySettings::new(2.0, 30, false);
        policy
            .save(&dir)
            .expect("a policy must save into an existing dir");
        assert!(dir.join("torrent-policy.json").is_file());

        let loaded = TorrentPolicy::load(&dir);
        assert_eq!(loaded, policy);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_policy_file_loads_defaults() {
        let dir = scratch("missing");
        assert_eq!(TorrentPolicy::load(&dir), TorrentPolicy::default());
        assert!(!dir.join("torrent-policy.json").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_corrupt_policy_file_loads_defaults() {
        let dir = scratch("corrupt");
        std::fs::write(dir.join("torrent-policy.json"), "this is not json").unwrap();
        assert_eq!(TorrentPolicy::load(&dir), TorrentPolicy::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_loaded_policy_is_validated() {
        let dir = scratch("negative");
        let hostile = "{\"limits\":{\"max_download_kbps\":-9,\"max_upload_kbps\":8,\"max_peers\":\
                       -1,\"max_active_torrents\":2},\"seed\":{\"seed_ratio\":1.0,\"seed_minutes\":\
                       15,\"pause_when_done\":true}}";
        std::fs::write(dir.join("torrent-policy.json"), hostile).unwrap();
        let loaded = TorrentPolicy::load(&dir);
        assert_eq!(loaded.limits.max_download_kbps, 0);
        assert_eq!(loaded.limits.max_peers, 0);
        assert_eq!(loaded.limits.max_upload_kbps, 8);
        assert_eq!(loaded.limits.max_active_torrents, 2);
        assert_eq!(loaded.seed.seed_ratio(), 1.0);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
