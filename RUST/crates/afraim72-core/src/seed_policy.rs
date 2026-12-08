//! seed_policy — the seeding rules (C# `SeedPolicy.cs`) and the app-level seed-options store.
//!
//! Three layers, all honest about who owns what:
//!
//! 1. The pure rule functions (`enabled`, `ratio`, `should_stop`) are the per-item engine rule:
//!    seeding continues until the upload reaches the ratio **or** the clock reaches the minute
//!    budget, whichever comes first; elapsed time alone never stops a session that has no rule;
//!    an unknown size (`<= 0`) simply cannot be measured against a ratio, so only the time rule
//!    can stop it. `normalize` is the picker rule the UI dialog speaks: negatives are "off", not
//!    "unlimited", non-finite ratios are off, and the advertised caps are 100.0x / 10080 minutes.
//! 2. `SeedOption`/`SeedOptions` is the app-level default persisted in `seed-options.json`
//!    (`load`/`save`/`reset`), in the same style as `settings.rs`: a missing or corrupt file
//!    falls back to defaults, and `reset` puts the picker back to those defaults by deleting the
//!    file — missing file is not an error.
//! 3. `RemoveScope`/`remove_with_scope` is the app-level half of C# `TorrentJob.RemoveWithScope`.
//!
//! DIFFERENCES note (belongs in `RUST/DIFFERENCES.md`, which this module's owner must not edit —
//! the coordinator should append it): `RemoveWithScope`'s engine path — the item row and the
//! payload files — stays with `download_engine` (its existing remove tests already cover it, see
//! the SeedResetTests ledger in `PORTING_STATUS.md`). `seed_policy::remove_with_scope` owns only
//! the app-level side file `seed-options.json`: `Item` and `ItemAndFiles` have no app-level file
//! to clean and return `Ok` after doing nothing (the engine's removal is the actual work and is
//! never claimed here); `ItemAndSeedOptions` additionally deletes `seed-options.json`, which
//! returns the app's default seed options for the next item.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

// ── The pure per-item rule ───────────────────────────────────────────────────

/// C# `SeedPolicy.Enabled`: a seeding rule exists only when a positive ratio or a positive
/// minute budget is set.
pub fn enabled(seed_ratio: f64, seed_minutes: i32) -> bool {
    seed_ratio > 0.0 || seed_minutes > 0
}

/// C# `SeedPolicy.Ratio`: uploaded/total, but an unknown size (`<= 0`) can never reach a ratio,
/// so it reports 0.0 instead of dividing by zero or inventing a progress number.
pub fn ratio(seeded_bytes: i64, total_size: i64) -> f64 {
    if total_size <= 0 {
        0.0
    } else {
        seeded_bytes as f64 / total_size as f64
    }
}

/// C# `SeedPolicy.ShouldStop`: the session ends when the ratio is reached or the time budget is
/// spent. With no rule set the answer is always "continue" — elapsed time alone is not a rule.
/// An unknown size leaves only the time rule able to stop the session.
pub fn should_stop(
    seeded_bytes: i64,
    total_size: i64,
    seed_ratio: f64,
    seed_minutes: i32,
    elapsed_minutes: f64,
) -> bool {
    let ratio_reached =
        seed_ratio > 0.0 && total_size > 0 && ratio(seeded_bytes, total_size) >= seed_ratio;
    let time_reached = seed_minutes > 0 && elapsed_minutes >= seed_minutes as f64;
    ratio_reached || time_reached
}

/// C# `TorrentJob` picker normalization: negatives are "off" (0), not "unlimited"; non-finite
/// ratios are off rather than a NaN stored on the item; the caps the fields advertise are
/// 100.0x and 10080 minutes (one week). The minute value survives even when the ratio is off —
/// that is what the C# dialog does.
pub fn normalize(ratio: Option<f64>, minutes: Option<i32>) -> (f64, i32) {
    let normalized_ratio = match ratio {
        Some(value) if value.is_finite() && value > 0.0 => value.min(100.0),
        _ => 0.0,
    };
    let normalized_minutes = match minutes {
        Some(value) if value > 0 => value.min(10080),
        _ => 0,
    };
    (normalized_ratio, normalized_minutes)
}

// ── The app-level seed-options store ─────────────────────────────────────────

/// What the picker writes for the app as a whole: unlimited, a time budget, or a ratio target.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum SeedOption {
    Unlimited,
    Time(i32),
    Ratio(f64),
}

/// The `seed-options.json` document: the default seed option for new items plus whether a
/// finished item is removed once its seed rule is met. The per-item rule on `DownloadItem`
/// always wins when the item carries one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeedOptions {
    option: SeedOption,
    remove_when_done: bool,
}

impl Default for SeedOptions {
    fn default() -> Self {
        // Unlimited seeding, nothing removed — the safe default for a policy the user has not
        // configured yet.
        SeedOptions {
            option: SeedOption::Unlimited,
            remove_when_done: false,
        }
    }
}

impl SeedOptions {
    pub fn new(option: SeedOption, remove_when_done: bool) -> SeedOptions {
        SeedOptions {
            option,
            remove_when_done,
        }
    }

    pub fn option(&self) -> SeedOption {
        self.option
    }

    pub fn remove_when_done(&self) -> bool {
        self.remove_when_done
    }

    /// Whether this option actually keeps a session alive: a `Time(0)` or `Ratio(0.0)` value is
    /// "off" exactly like `Unlimited` (the picker's negatives normalize into these forms).
    pub fn enabled(&self) -> bool {
        match self.option {
            SeedOption::Unlimited => false,
            SeedOption::Time(minutes) => minutes > 0,
            SeedOption::Ratio(value) => value > 0.0,
        }
    }

    /// The honest one-line description of the rule, for lists and tooltips.
    pub fn describe(&self) -> String {
        let rule = match self.option {
            SeedOption::Unlimited => "unlimited seeding".to_string(),
            SeedOption::Time(minutes) => format!("seeding limited to {minutes} minutes"),
            SeedOption::Ratio(value) => format!("seeding limited to ratio {:.2}x", value),
        };
        if self.remove_when_done {
            format!("{rule}; the item is removed when the rule is met")
        } else {
            rule
        }
    }
}

const SEED_OPTIONS_FILE: &str = "seed-options.json";

fn seed_options_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SEED_OPTIONS_FILE)
}

/// Loads `seed-options.json`; a missing or corrupt file falls back to defaults (with a logged
/// warning for the corrupt case), exactly like `settings.rs`.
pub fn load(data_dir: &Path) -> SeedOptions {
    match std::fs::read_to_string(seed_options_path(data_dir)) {
        Ok(text) => match serde_json::from_str::<SeedOptions>(&text) {
            Ok(options) => options,
            Err(error) => {
                crate::app_log::warn(&format!(
                    "seed-options.json was corrupt ({error}); defaults applied"
                ));
                SeedOptions::default()
            }
        },
        Err(_) => SeedOptions::default(),
    }
}

/// Saves the options atomically (temp file + rename), with explicit errors on failure.
pub fn save(data_dir: &Path, options: &SeedOptions) -> Result<(), String> {
    let path = seed_options_path(data_dir);
    std::fs::create_dir_all(data_dir)
        .map_err(|error| format!("cannot create {} : {error}", data_dir.display()))?;
    let bytes = serde_json::to_vec_pretty(options)
        .map_err(|error| format!("cannot serialize the seed options: {error}"))?;
    let tmp = data_dir.join("seed-options.json.tmp");
    std::fs::write(&tmp, bytes)
        .map_err(|error| format!("cannot write {} : {error}", tmp.display()))?;
    std::fs::rename(&tmp, &path)
        .map_err(|error| format!("cannot replace {} : {error}", path.display()))
}

/// Puts the picker back to the defaults by deleting `seed-options.json`. A file that is not
/// there is not an error — resetting twice is as good as resetting once.
pub fn reset(data_dir: &Path) -> Result<(), String> {
    let path = seed_options_path(data_dir);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "cannot reset the seed options ({}): {error}",
            path.display()
        )),
    }
}

// ── RemoveWithScope: the app-level half ──────────────────────────────────────

/// The C# `RemoveWithScope` choices for removing a finished item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RemoveScope {
    /// Remove the item only.
    Item,
    /// Remove the item and its payload files.
    ItemAndFiles,
    /// Remove the item, its payload files, and the app's seed options.
    ItemAndSeedOptions,
}

/// The app-level half of C# `TorrentJob.RemoveWithScope` (see this module's DIFFERENCES note):
/// the item row and the payload files belong to `download_engine`, so `Item` and `ItemAndFiles`
/// do the engine's work there and have no app-level side file to clean here. `ItemAndSeedOptions`
/// also deletes `seed-options.json`, resetting the app's seed options for the next item; a file
/// that is already gone is not an error.
pub fn remove_with_scope(data_dir: &Path, scope: RemoveScope) -> Result<(), String> {
    match scope {
        RemoveScope::Item | RemoveScope::ItemAndFiles => Ok(()),
        RemoveScope::ItemAndSeedOptions => reset(data_dir),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("a72seed-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const MB: i64 = 1024 * 1024;

    // ── SeedPolicyTests, ported by name (the pure states; the four item-bound states live with
    //    `models::DownloadItem`, which this module must not depend on) ──────────────────────

    #[test]
    fn no_rule_means_no_seeding_session() {
        assert!(!enabled(0.0, 0));
        // (the C# test also asserts `DownloadItem::default()` carries no rule; that default is
        // the models module's to assert — the pure rule here is the same predicate)
        assert!(enabled(2.0, 0));
        assert!(enabled(0.0, 30));
        assert!(enabled(1.5, 15));
    }

    #[test]
    fn ratio_limit_keeps_seeding_until_the_upload_reaches_it_then_stops() {
        let size = 100 * MB;
        let ratio = 2.0;
        let minutes = 0;
        // Nothing uploaded yet: a 2.0 ratio is far away, so the session must continue.
        assert!(!should_stop(0, size, ratio, minutes, 0.0));
        assert!(!should_stop(150 * MB, size, ratio, minutes, 5.0));
        // Exactly at 2.0 the rule is met — not "one byte later".
        assert!(should_stop(200 * MB, size, ratio, minutes, 6.0));
        assert!(should_stop(201 * MB, size, ratio, minutes, 6.0));
    }

    #[test]
    fn time_limit_stops_a_session_that_the_ratio_would_have_kept_alive() {
        let size = 100 * MB;
        let ratio = 0.0;
        let minutes = 10;
        assert!(!should_stop(0, size, ratio, minutes, 9.5));
        assert!(should_stop(0, size, ratio, minutes, 10.0));
        assert!(should_stop(0, size, ratio, minutes, 11.0));
    }

    #[test]
    fn either_limit_applies_when_both_are_set() {
        let size = 100 * MB;
        // Ratio first: the clock has not expired but the upload target is reached.
        assert!(should_stop(100 * MB, size, 1.0, 60, 2.0));
        // Time first: the upload target is still far away but the hour is up.
        assert!(should_stop(0, size, 5.0, 60, 60.0));
        // Neither: keep going.
        assert!(!should_stop(10 * MB, size, 5.0, 60, 5.0));
    }

    #[test]
    fn unknown_size_only_stops_through_the_time_limit() {
        // A magnet whose size never became known must not divide by zero or stop instantly when
        // a ratio is the only rule: the ratio simply cannot be evaluated.
        assert!(!should_stop(10 * MB, 0, 1.0, 0, 5.0));
        assert!(!should_stop(10 * MB, -1, 1.0, 0, 5.0));
        assert!(should_stop(10 * MB, -1, 1.0, 5, 5.0));
        assert_eq!(ratio(10 * MB, 0), 0.0);
        assert_eq!(ratio(50 * MB, 100 * MB), 0.5);
    }

    // ── SeedOptionsStoreTests: the picker inputs, ported by name ─────────────

    #[test]
    fn the_picker_values_become_exactly_the_item_values() {
        for (ratio, minutes, expect_ratio, expect_minutes) in [
            (Some(2.0), Some(30), 2.0, 30), // what the dialog sends for "2" and "30"
            (Some(0.0), Some(0), 0.0, 0),   // off
            (Some(-3.0), Some(-5), 0.0, 0), // negatives are "off", not "unlimited"
            (Some(250.0), Some(999999), 100.0, 10080), // the caps the fields advertise
            (None, None, 0.0, 0),
        ] {
            assert_eq!(
                normalize(ratio, minutes),
                (expect_ratio, expect_minutes),
                "ratio {ratio:?} minutes {minutes:?}"
            );
        }
    }

    #[test]
    fn non_finite_ratios_are_off_rather_than_a_nan_stored_on_the_item() {
        assert_eq!(normalize(Some(f64::NAN), Some(10)).0, 0.0);
        assert_eq!(normalize(Some(f64::INFINITY), Some(10)).0, 0.0);
        assert_eq!(normalize(Some(f64::NAN), Some(10)).1, 10);
    }

    // ── SeedResetTests: reset / load / save states (the six pure C# cases,
    //    reconstructed — the C# file is not in this tree, so the names are ours) ──────────

    #[test]
    fn unlimited_with_no_removal_is_the_default() {
        let dir = scratch("default");
        assert_eq!(load(&dir), SeedOptions::default());
        assert_eq!(load(&dir).option(), SeedOption::Unlimited);
        assert!(!load(&dir).remove_when_done());
        assert!(!load(&dir).enabled());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_store_roundtrips_time_and_ratio_options() {
        let dir = scratch("roundtrip");
        for option in [
            SeedOption::Time(45),
            SeedOption::Ratio(2.5),
            SeedOption::Unlimited,
        ] {
            let options = SeedOptions::new(option, true);
            save(&dir, &options).unwrap();
            let loaded = load(&dir);
            assert_eq!(loaded, options, "{option:?}");
            assert!(loaded.remove_when_done());
            assert_eq!(
                loaded.enabled(),
                option != SeedOption::Unlimited,
                "{option:?}"
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_corrupt_store_falls_back_to_defaults() {
        let dir = scratch("corrupt");
        std::fs::write(dir.join("seed-options.json"), "not json at all").unwrap();
        assert_eq!(load(&dir), SeedOptions::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reset_restores_the_defaults_after_a_save() {
        let dir = scratch("reset");
        save(&dir, &SeedOptions::new(SeedOption::Ratio(1.5), true)).unwrap();
        assert_ne!(load(&dir), SeedOptions::default());
        reset(&dir).unwrap();
        assert_eq!(load(&dir), SeedOptions::default());
        assert!(!dir.join("seed-options.json").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reset_is_quiet_when_no_file_exists() {
        let dir = scratch("reset-empty");
        reset(&dir).expect("resetting an empty dir must succeed");
        reset(&dir).expect("and resetting twice must succeed too");
        assert_eq!(load(&dir), SeedOptions::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reset_leaves_other_files_alone() {
        let dir = scratch("reset-scope");
        let neighbour = dir.join("store.json");
        std::fs::write(&neighbour, "{}").unwrap();
        save(&dir, &SeedOptions::new(SeedOption::Time(30), false)).unwrap();
        reset(&dir).unwrap();
        assert!(neighbour.is_file());
        assert!(!dir.join("seed-options.json").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_time_budget_of_zero_is_as_good_as_unlimited() {
        let dir = scratch("zero-option");
        save(&dir, &SeedOptions::new(SeedOption::Time(0), false)).unwrap();
        let loaded = load(&dir);
        assert_eq!(loaded.option(), SeedOption::Time(0));
        assert!(!loaded.enabled(), "Time(0) must not fake a seeding session");
        assert!(loaded.describe().contains("0 minutes"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    // ── RemoveWithScope: the app-level half ──────────────────────────────────

    #[test]
    fn item_and_seed_options_scope_deletes_the_store() {
        let dir = scratch("scope-delete");
        save(&dir, &SeedOptions::new(SeedOption::Ratio(3.0), true)).unwrap();
        remove_with_scope(&dir, RemoveScope::ItemAndSeedOptions).unwrap();
        assert!(!dir.join("seed-options.json").exists());
        assert_eq!(load(&dir), SeedOptions::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn item_and_files_scope_keeps_the_seed_options() {
        let dir = scratch("scope-files");
        let options = SeedOptions::new(SeedOption::Time(20), false);
        save(&dir, &options).unwrap();
        remove_with_scope(&dir, RemoveScope::ItemAndFiles).unwrap();
        assert_eq!(
            load(&dir),
            options,
            "the item's removal is the engine's work"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn item_scope_keeps_the_seed_options() {
        let dir = scratch("scope-item");
        let options = SeedOptions::new(SeedOption::Ratio(1.0), false);
        save(&dir, &options).unwrap();
        remove_with_scope(&dir, RemoveScope::Item).unwrap();
        assert_eq!(load(&dir), options);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn removing_a_missing_store_is_not_an_error() {
        let dir = scratch("scope-empty");
        for scope in [
            RemoveScope::Item,
            RemoveScope::ItemAndFiles,
            RemoveScope::ItemAndSeedOptions,
        ] {
            remove_with_scope(&dir, scope)
                .unwrap_or_else(|error| panic!("{scope:?} must not fail on an empty dir: {error}"));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
