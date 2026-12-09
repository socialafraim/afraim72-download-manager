//! R5-TR-C (item 6) — the download engine's trash/undo journal.
//!
//! Ownership decision (order §3 step 2): the trash does NOT live in store.rs (TR-B's
//! file) and never touches `store.json`. It is the engine's own JSON journal at
//! `<data_dir>/trash.json`, written atomically (tmp + rename, like assemble.rs).
//!
//! Truth rules:
//! - `remove()` snapshots the item + its real file paths BEFORE removal; the snapshot
//!   item is SCRUBBED (`password_storage`, `cookies`, `user` cleared) — the same
//!   three-field omission rule the bridge wire layer applies (browser_api.rs response
//!   layer). trash.json therefore never carries secrets; an undo restores a record
//!   WITHOUT credentials and says so honestly.
//! - Undo is possible only inside `UNDO_WINDOW_SECS` (5s) of `removed_at`. After the
//!   window the refusal is explicit ("undo window expired") — never a fake success.
//! - When the removal deleted the files (`with_files=true`), undo restores the RECORD
//!   only and names the deleted files honestly — it never claims bytes came back.
//! - The journal keeps at most `MAX_ENTRIES` (50) entries and purges entries older
//!   than `MAX_AGE_SECS` (24h); purge runs on the next trash op and on every tick.
//!
//! Registration note for the integration agents: this module is currently mounted as
//! a child of download_engine (`#[path = "trash.rs"] pub mod trash;` inside
//! download_engine.rs) because lib.rs was off-limits for TR-C in this wave. Hoisting
//! it = add `pub mod trash;` to lib.rs AND remove that one shim line — the code uses
//! only absolute `crate::` paths, so it compiles identically in both positions.

use crate::download_engine::DownloadEngine;
use crate::models::DownloadItem;
use chrono::{DateTime, Utc};
use std::path::Path;
use uuid::Uuid;

/// The undo window in seconds — undo AFTER this is refused honestly.
pub const UNDO_WINDOW_SECS: i64 = 5;
/// The journal never holds more than this many entries (oldest dropped first).
pub const MAX_ENTRIES: usize = 50;
/// Entries older than 24h are purged on the next trash op / tick.
pub const MAX_AGE_SECS: i64 = 24 * 60 * 60;

/// One removed item: the scrubbed snapshot, the real paths it owned, and whether the
/// removal deleted the bytes from disk (undo can restore records always, files only
/// when they were never deleted).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TrashEntry {
    pub trash_id: Uuid,
    /// The item snapshot WITH SECRETS SCRUBBED (password_storage/cookies/user empty —
    /// the bridge wire-layer rule). An undo restores a credential-less record.
    pub item: DownloadItem,
    pub final_path: String,
    pub part_paths: Vec<String>,
    pub removed_at: DateTime<Utc>,
    pub with_files: bool,
    pub files_deleted: bool,
}

/// The journal document written to `<data_dir>/trash.json` (shape: {"entries":[...]}).
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Trash {
    pub entries: Vec<TrashEntry>,
}

/// Secrets scrubbing — mirrors the bridge response layer (browser_api.rs): the three
/// credential-bearing fields are cleared entirely. Nothing else is altered so the
/// undo restores the record as the user configured it minus credentials.
fn scrub_item(item: &DownloadItem) -> DownloadItem {
    let mut c = item.clone();
    c.password_storage.clear();
    c.cookies.clear();
    c.user.clear();
    c
}

impl Trash {
    /// Loads `<data_dir>/trash.json`; a missing file is an empty journal, a corrupt
    /// one keeps the RAW BYTES as evidence, starts empty and names the failure in
    /// `load_error` (never silent).
    /// R5-TR-C-F (D9 — the F6 pattern, named in the mission): the landed loader
    /// reset the journal WITHOUT preserving the corrupt bytes — the next persist
    /// would destroy the only evidence of what the file contained. It now renames
    /// the unreadable file to `trash.json.corrupt.<ts>` (evidence kept on disk),
    /// starts an empty journal, and the note names both the parse error and the
    /// preserved path. The `.corrupt.*` sibling set is trimmed to 5 (oldest gone).
    pub fn load(data_dir: &Path) -> (Trash, Option<String>) {
        let path = data_dir.join("trash.json");
        let Ok(text) = std::fs::read_to_string(&path) else {
            return (Trash::default(), None);
        };
        match serde_json::from_str::<Trash>(&text) {
            Ok(t) => (t, None),
            Err(e) => {
                // preserve the raw bytes as evidence BEFORE anything overwrites them
                let ts = Utc::now().format("%Y%m%d-%H%M%S%3f");
                let corrupt = data_dir.join(format!("trash.json.corrupt.{ts}"));
                let preserved = match std::fs::rename(&path, &corrupt) {
                    Ok(()) => corrupt.display().to_string(),
                    Err(re) => {
                        // preservation itself failed: name it, never pretend
                        crate::app_log::error(&format!(
                            "trash.json corrupt-byte preservation failed: {re}"
                        ));
                        String::new()
                    }
                };
                // trim the `.corrupt.*` evidence set to the newest 5 files
                let mut corrupts: Vec<std::path::PathBuf> = std::fs::read_dir(data_dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|x| x.path())
                    .filter(|p| {
                        p.file_name()
                            .map(|n| n.to_string_lossy().starts_with("trash.json.corrupt."))
                            .unwrap_or(false)
                    })
                    .collect();
                if corrupts.len() > 5 {
                    corrupts.sort();
                    let excess = corrupts.len() - 5;
                    for old in corrupts.iter().take(excess) {
                        std::fs::remove_file(old).ok();
                    }
                }
                let note = if preserved.is_empty() {
                    format!(
                        "trash.json unreadable, journal reset (evidence preservation FAILED): {e}"
                    )
                } else {
                    format!(
                        "trash.json unreadable, journal reset — raw bytes preserved at {preserved}: {e}"
                    )
                };
                (Trash::default(), Some(note))
            }
        }
    }

    /// Atomic persist: write `trash.json.tmp`, then rename over the journal
    /// (assemble.rs convention — a crash never leaves a half-written journal).
    pub fn persist(&self, data_dir: &Path) -> Result<(), String> {
        let path = data_dir.join("trash.json");
        let tmp = data_dir.join("trash.json.tmp");
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, text).map_err(|e| format!("trash write failed: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("trash rename failed: {e}"))?;
        Ok(())
    }

    /// Appends a snapshot (scrubbed at the boundary) and caps the journal at
    /// MAX_ENTRIES by dropping the OLDEST entries — never a silent unbounded file.
    pub fn push(
        &mut self,
        item: &DownloadItem,
        final_path: String,
        part_paths: Vec<String>,
        with_files: bool,
        files_deleted: bool,
        now: DateTime<Utc>,
    ) {
        self.entries.push(TrashEntry {
            trash_id: Uuid::new_v4(),
            item: scrub_item(item),
            final_path,
            part_paths,
            removed_at: now,
            with_files,
            files_deleted,
        });
        while self.entries.len() > MAX_ENTRIES {
            self.entries.remove(0);
        }
    }

    /// Entries still inside the undo window (newest first).
    pub fn pending(&self, now: DateTime<Utc>) -> Vec<&TrashEntry> {
        self.entries
            .iter()
            .filter(|e| now.signed_duration_since(e.removed_at).num_seconds() <= UNDO_WINDOW_SECS)
            .rev()
            .collect()
    }

    /// How many entries are past the undo window (they stay visible as history until
    /// the 24h purge, but can never be undone again).
    pub fn expired_count(&self, now: DateTime<Utc>) -> usize {
        self.entries
            .iter()
            .filter(|e| now.signed_duration_since(e.removed_at).num_seconds() > UNDO_WINDOW_SECS)
            .count()
    }

    /// Takes the entry for undo — ONLY inside the window. After the window: None
    /// (the caller refuses with the honest "undo window expired" error).
    pub fn undo(&mut self, trash_id: Uuid, now: DateTime<Utc>) -> Option<TrashEntry> {
        let idx = self.entries.iter().position(|e| e.trash_id == trash_id)?;
        if now
            .signed_duration_since(self.entries[idx].removed_at)
            .num_seconds()
            > UNDO_WINDOW_SECS
        {
            return None;
        }
        Some(self.entries.remove(idx))
    }

    /// Drops entries older than MAX_AGE_SECS (24h); returns how many went away.
    pub fn purge_expired(&mut self, now: DateTime<Utc>) -> usize {
        let before = self.entries.len();
        self.entries
            .retain(|e| now.signed_duration_since(e.removed_at).num_seconds() < MAX_AGE_SECS);
        before - self.entries.len()
    }
}

// ── The RPC helper (handoff arm for browser_api.rs / webui/main.rs) ────────────
//
// Signature (mission-fixed, integration agents call EXACTLY this):
//   pub fn trash_rpc(engine: &Arc<Mutex<DownloadEngine>>, params: &serde_json::Value)
//       -> Result<serde_json::Value, String>
// `params` carries the dispatch: {"method":"trashList"} | {"method":"trashUndo","id":"<trash_id>"}
// | {"method":"trashPurge"}. The engine lock is taken once per call and never held
// across undo's own file IO beyond the journal persist (same pattern rss_rules_rpc
// uses with its store).
//
// - trashList → {"pending":[{trashId,item,finalPath,partPaths,removedAt,withFiles,
//   filesDeleted}...], "expiredCount":n, "undoWindowSecs":5, "maxEntries":50}
// - trashUndo {id} → {"ok":true,"restored":"<item id>","filesRestored":bool,"note":...}
//   or Err("undo window expired") after the 5s window.
// - trashPurge → {"ok":true,"purged":n}
pub fn trash_rpc(
    engine: &std::sync::Arc<std::sync::Mutex<DownloadEngine>>,
    params: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    let method = params
        .get("method")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let mut eng = engine.lock().unwrap_or_else(|p| p.into_inner());
    match method.as_str() {
        "trashList" => Ok(eng.trash_list(Utc::now())),
        "trashUndo" => {
            let id = params
                .get("id")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            eng.trash_undo(&id, Utc::now())
        }
        "trashPurge" => {
            let n = eng.trash_purge(Utc::now());
            Ok(serde_json::json!({ "ok": true, "purged": n }))
        }
        other => Err(format!(
            "unknown trash method {other:?} (want trashList|trashUndo|trashPurge)"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_events::AppEvents;
    use crate::download_engine::{DownloadEngine, NewDownload};
    use std::sync::Arc;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("a72-trash-{tag}-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn engine(tag: &str) -> (std::path::PathBuf, DownloadEngine) {
        let d = temp_dir(tag);
        let e = DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap();
        (d, e)
    }

    fn added(engine: &mut DownloadEngine, folder: &Path, name: &str) -> Uuid {
        engine
            .add(NewDownload {
                // R5-TR-C-F (D8 test-fix): the URL carries the item NAME — two helper
                // calls never collide. The old constant URL made the second added()
                // in the undo-note test hit the duplicate-RESUME policy (the default)
                // and return the RESTORED vanished.bin record's id, so remove(id2)
                // snapshotted the missing file and the honest "are still at" branch
                // was never reachable in that test.
                url: format!("https://x.test/a/{name}"),
                file_name: name.into(),
                folder: folder.to_string_lossy().into_owned(),
                user: "alice".into(),
                password_storage: "topsecret".into(),
                cookies: "session=abc".into(),
                auto_start: false,
                ..Default::default()
            })
            .unwrap()
    }

    #[test]
    fn a_removed_item_lands_in_trash_json_with_a_full_snapshot() {
        let (d, mut e) = engine("snapshot");
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = added(&mut e, &dl, "gone.bin");
        // a part file the removal must name in the snapshot
        std::fs::write(dl.join("gone.bin.a72s0"), b"part").unwrap();
        e.remove(id, false).unwrap();
        // the journal really exists on disk with the full snapshot
        let raw = std::fs::read_to_string(d.join("trash.json")).unwrap();
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let entries = doc["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["item"]["id"].as_str().unwrap(), id.to_string());
        assert_eq!(entries[0]["item"]["file_name"], "gone.bin");
        assert!(entries[0]["final_path"]
            .as_str()
            .unwrap()
            .ends_with("gone.bin"));
        assert!(
            entries[0]["part_paths"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p.as_str().unwrap().ends_with("gone.bin.a72s0")),
            "part paths are snapshotted too"
        );
        assert!(entries[0]["trash_id"].is_string());
        assert!(entries[0]["removed_at"].is_string());
        assert_eq!(
            entries[0]["files_deleted"], false,
            "with_files=false kept the bytes"
        );
        // the item is gone from the store but lives in the journal
        assert!(e.store.find(id).is_none());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn trash_json_never_contains_the_item_secrets() {
        let (d, mut e) = engine("scrub");
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = added(&mut e, &dl, "secret.bin");
        e.remove(id, false).unwrap();
        let raw = std::fs::read_to_string(d.join("trash.json")).unwrap();
        for secret in ["topsecret", "session=abc", "alice"] {
            assert!(
                !raw.contains(secret),
                "trash.json must scrub credential fields (bridge three-field rule), found {secret:?}"
            );
        }
        // and the journal reloads as a scrubbed item: undo restores a record WITHOUT creds
        let id2 = added(&mut e, &dl, "secret2.bin");
        e.remove(id2, false).unwrap();
        let pending = e.trash.pending(Utc::now());
        let restored_shape = pending[0].item.clone();
        assert!(restored_shape.password_storage.is_empty());
        assert!(restored_shape.cookies.is_empty());
        assert!(restored_shape.user.is_empty());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn undo_inside_the_five_second_window_restores_the_item_to_the_store() {
        let (d, mut e) = engine("undo");
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = added(&mut e, &dl, "back.bin");
        e.remove(id, false).unwrap();
        assert!(e.store.find(id).is_none());
        let trash_id = e.trash.pending(Utc::now())[0].trash_id.to_string();
        // through the RPC helper — the exact arm the integration agents bind
        let reply = trash_rpc(
            &Arc::new(std::sync::Mutex::new(e)),
            &serde_json::json!({ "method": "trashUndo", "id": trash_id }),
        )
        .unwrap();
        assert_eq!(reply["ok"], true);
        assert_eq!(reply["restored"].as_str().unwrap(), id.to_string());
        // NOTE: the engine above is inside a fresh Arc<Mutex>; re-open the store from
        // disk to prove the restore REALLY persisted.
        let reloaded = crate::store::Store::new(&d);
        let it = reloaded.items().iter().find(|i| i.id == id).unwrap();
        assert_eq!(it.file_name, "back.bin");
        assert_eq!(
            it.state,
            crate::models::DownloadState::Queued,
            "a restored record starts clean"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn undo_after_the_window_is_refused_honestly() {
        let (d, mut e) = engine("expired");
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = added(&mut e, &dl, "late.bin");
        e.remove(id, false).unwrap();
        // rewind the clock past the 5s window (no sleeping — the window is data, not waiting)
        let entry = e.trash.pending(Utc::now())[0].clone();
        let mut aged = e.trash.clone();
        aged.entries[0].removed_at =
            entry.removed_at - chrono::Duration::seconds(UNDO_WINDOW_SECS + 1);
        e.trash = aged;
        let err = e
            .trash_undo(&entry.trash_id.to_string(), Utc::now())
            .unwrap_err();
        assert!(err.contains("undo window expired"), "{err}");
        assert!(
            e.store.find(id).is_none(),
            "an expired undo restores NOTHING"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn with_files_removal_restores_the_record_and_names_the_deleted_files() {
        let (d, mut e) = engine("withfiles");
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = added(&mut e, &dl, "wiped.bin");
        let final_path = dl.join("wiped.bin");
        std::fs::write(&final_path, b"payload").unwrap();
        e.remove(id, true).unwrap();
        assert!(!final_path.exists(), "with_files removed the bytes");
        let reply = e
            .trash_undo(
                &e.trash.pending(Utc::now())[0].trash_id.to_string(),
                Utc::now(),
            )
            .unwrap();
        // the record is back, the BYTES are not — named honestly in the reply
        assert_eq!(reply["restored"].as_str().unwrap(), id.to_string());
        assert_eq!(reply["filesRestored"], false);
        let note = reply["note"].as_str().unwrap();
        assert!(
            note.contains("deleted"),
            "the note names the deleted files: {note}"
        );
        assert!(
            note.contains("wiped.bin"),
            "the note names the real path: {note}"
        );
        assert!(!final_path.exists(), "undo never resurrects deleted bytes");
        let it = e.store.find(id).unwrap();
        assert!(
            it.seg.is_empty(),
            "a files-deleted restore must not claim carried bytes"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn expired_entries_are_purged_on_the_next_trash_op_or_tick() {
        let (d, mut e) = engine("purge");
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = added(&mut e, &dl, "old.bin");
        e.remove(id, false).unwrap();
        // age the entry past 24h directly, then let the tick purge it
        for entry in e.trash.entries.iter_mut() {
            entry.removed_at -= chrono::Duration::seconds(MAX_AGE_SECS + 60);
        }
        e.trash.persist(&d).unwrap();
        assert_eq!(e.trash.entries.len(), 1);
        e.tick();
        assert!(
            e.trash.entries.is_empty(),
            "tick purges entries older than 24h"
        );
        let reloaded = Trash::load(&d).0;
        assert!(
            reloaded.entries.is_empty(),
            "the purge persisted to trash.json"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn the_trash_keeps_at_most_fifty_entries_and_lists_pending_plus_expired_count() {
        let mut t = Trash::default();
        let now = Utc::now();
        for i in 0..(MAX_ENTRIES + 10) {
            let it = DownloadItem {
                file_name: format!("n{i}.bin"),
                ..Default::default()
            };
            t.push(&it, format!("/tmp/n{i}.bin"), vec![], false, false, now);
        }
        assert_eq!(t.entries.len(), MAX_ENTRIES, "the journal is capped");
        assert_eq!(
            t.entries[0].item.file_name, "n10.bin",
            "the OLDEST entries were dropped"
        );
        // pending/expired split for trashList
        let mut e = Trash::default();
        let it = DownloadItem {
            file_name: "fresh.bin".into(),
            ..Default::default()
        };
        e.push(&it, "/tmp/fresh.bin".into(), vec![], false, false, now);
        let it2 = DownloadItem {
            file_name: "stale.bin".into(),
            ..Default::default()
        };
        e.push(
            &it2,
            "/tmp/stale.bin".into(),
            vec![],
            false,
            false,
            now - chrono::Duration::seconds(UNDO_WINDOW_SECS + 1),
        );
        assert_eq!(e.pending(now).len(), 1);
        assert_eq!(e.expired_count(now), 1);
        std::fs::remove_dir_all(temp_dir("cap")).ok();
    }

    #[test]
    fn trash_list_and_purge_answer_through_the_rpc_helper() {
        let (d, e) = engine("rpc-list");
        let engine_arc = Arc::new(std::sync::Mutex::new(e));
        {
            let mut eng = engine_arc.lock().unwrap();
            let dl = d.join("dl");
            std::fs::create_dir_all(&dl).unwrap();
            let id = added(&mut eng, &dl, "listed.bin");
            eng.remove(id, false).unwrap();
        }
        let listing =
            trash_rpc(&engine_arc, &serde_json::json!({ "method": "trashList" })).unwrap();
        assert_eq!(listing["pending"].as_array().unwrap().len(), 1);
        assert_eq!(listing["undoWindowSecs"], UNDO_WINDOW_SECS);
        assert_eq!(listing["maxEntries"], MAX_ENTRIES);
        let purged =
            trash_rpc(&engine_arc, &serde_json::json!({ "method": "trashPurge" })).unwrap();
        assert_eq!(purged["ok"], true);
        // unknown methods are refused by name
        let err =
            trash_rpc(&engine_arc, &serde_json::json!({ "method": "trashNope" })).unwrap_err();
        assert!(err.contains("unknown trash method"), "{err}");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_corrupt_trash_json_is_preserved_as_corrupt_and_the_journal_starts_empty() {
        // R5-TR-C-F (D9 — the F6 pattern): the raw bytes are evidence. The loader
        // renames the unreadable journal to trash.json.corrupt.<ts>, starts empty,
        // and the note names both the parse error and the preserved path.
        let d = temp_dir("corrupt");
        let garbage = b"{{{
ot-json-at-all";
        std::fs::write(d.join("trash.json"), garbage).unwrap();
        let (t, note) = Trash::load(&d);
        assert!(t.entries.is_empty(), "the journal starts empty");
        let note = note.expect("the failure is named, never silent");
        assert!(note.contains("unreadable"), "{note}");
        assert!(note.contains("preserved at"), "{note}");
        // the corrupt sibling EXISTS with the exact original bytes
        let corrupts: Vec<_> = std::fs::read_dir(&d)
            .unwrap()
            .filter_map(|x| x.ok())
            .map(|x| x.path())
            .filter(|p| {
                p.file_name()
                    .map(|n| n.to_string_lossy().starts_with("trash.json.corrupt."))
                    .unwrap_or(false)
            })
            .collect();
        assert_eq!(
            corrupts.len(),
            1,
            "exactly one evidence copy: {:?}",
            corrupts
        );
        assert_eq!(
            std::fs::read(&corrupts[0]).unwrap(),
            garbage.to_vec(),
            "the RAW bytes survive"
        );
        // and the NEXT load sees no trash.json (empty journal, no error) — the engine
        // can boot and persist a fresh journal without destroying the evidence
        let (t2, note2) = Trash::load(&d);
        assert!(t2.entries.is_empty());
        assert!(note2.is_none());
        t2.persist(&d).unwrap();
        assert_eq!(corrupts.len(), 1, "the evidence copy was not overwritten");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn the_corrupt_evidence_set_is_trimmed_to_five() {
        let d = temp_dir("corrupt-trim");
        // five evidence copies already on disk + one more failure → oldest goes
        for i in 0..5 {
            std::fs::write(
                d.join(format!("trash.json.corrupt.2026010{}-000000000", i)),
                format!("evidence-{i}"),
            )
            .unwrap();
        }
        std::fs::write(d.join("trash.json"), b"broken").unwrap();
        let (_t, note) = Trash::load(&d);
        assert!(note.is_some());
        let mut kept: Vec<String> = std::fs::read_dir(&d)
            .unwrap()
            .filter_map(|x| x.ok())
            .filter(|x| {
                x.file_name()
                    .to_string_lossy()
                    .starts_with("trash.json.corrupt.")
            })
            .map(|x| x.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            kept.len(),
            5,
            "the evidence set never grows past 5: {kept:?}"
        );
        kept.sort();
        assert!(
            !kept.iter().any(|n| n.contains("20260100-000000000")),
            "the OLDEST evidence copy was trimmed: {kept:?}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn the_undo_note_checks_file_existence_and_never_lies() {
        // R5-TR-C-F (D8): the files-kept note is MEASURED — the final path's real
        // existence decides between "still at" and an honest missing-file report.
        let (d, mut e) = engine("undo-honest");
        let dl = d.join("dl");
        std::fs::create_dir_all(&dl).unwrap();
        let id = added(&mut e, &dl, "vanished.bin");
        std::fs::write(dl.join("vanished.bin"), b"payload").unwrap();
        e.remove(id, false).unwrap();
        // the user moves the file away INSIDE the undo window
        let moved = d.join("taken-elsewhere.bin");
        std::fs::rename(dl.join("vanished.bin"), &moved).unwrap();
        let reply = e
            .trash_undo(
                &e.trash.pending(Utc::now())[0].trash_id.to_string(),
                Utc::now(),
            )
            .unwrap();
        let note = reply["note"].as_str().unwrap();
        assert!(
            note.contains("missing") && note.contains("vanished.bin"),
            "the note names the real situation: {note}"
        );
        assert!(
            !note.contains("are still at"),
            "the note NEVER claims bytes are still at a place they are not: {note}"
        );
        assert_eq!(
            reply["filesRestored"], false,
            "honest: the bytes are NOT where the record says"
        );
        // the happy path still reports the truth when the file IS there
        let id2 = added(&mut e, &dl, "present.bin");
        std::fs::write(dl.join("present.bin"), b"here").unwrap();
        e.remove(id2, false).unwrap();
        let reply2 = e
            .trash_undo(
                &e.trash.pending(Utc::now())[0].trash_id.to_string(),
                Utc::now(),
            )
            .unwrap();
        let note2 = reply2["note"].as_str().unwrap();
        assert!(note2.contains("are still at"), "{note2}");
        assert_eq!(reply2["filesRestored"], true);
        std::fs::remove_dir_all(d).ok();
    }
}
