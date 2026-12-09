//! R5 (owner matrix item 7) — watched folders: a periodic scanner that imports
//! address-list files dropped into configured folders and renames them
//! `<name>.imported` on full success (the R7 rename-to-imported line).
//!
//! ## How the import reaches the engine WITHOUT any engine edit
//! `download_engine::DownloadEngine::add` is a pub API and the folder is derived
//! inside `add` from settings (downloads_dir / the category chain). This is the
//! exact path the bridge's `a72listImport` rides (browser_api.rs:979-996 — read
//! here as reference only, that file is not ours): `engine.add(NewDownload
//! { auto_start: false, .. })`. The RPC/webui layer therefore hands `scan_once`
//! a CLOSURE (see [`engine_add_closure`]); nothing in download_engine.rs,
//! browser_api.rs or webui/main.rs is touched by this module.
//!
//! ## Config + state — one document, no secrets
//! Everything lives in `<data_dir>/watched.json`: the config (enabled /
//! intervalSecs / extensions / dirs[{path, extensions, action}]) plus the seen-set.
//! The file NEVER holds secrets — only folder paths and already-imported file
//! paths. Invalid values are refused with named errors, never guessed
//! (`validate_config`); a corrupt (unparseable) file is preserved as evidence and
//! reset honestly — the F6 pattern from trash.rs: the raw bytes are renamed to
//! `watched.json.corrupt.<ts>` (newest 5 kept) and the watcher starts empty with
//! the failure named in the load note.
//!
//! ## scan semantics (honesty rules)
//! * one level per watched folder — no recursion, no escaping the prepared dirs;
//! * only regular files matching the configured extensions (per-dir list wins,
//!   then the global list, then `.a72list`/`.txt`); symlinks are never followed
//!   and each gets a named record; any OTHER non-file (a subdirectory, a fifo,
//!   a socket) is silently ignored — no per-scan log noise (D-10);
//! * a per-SCAN cap of [`MAX_FILES_PER_SCAN`] (100) matched files — the total
//!   across ALL watched dirs in one scan, not per dir (D-10); beyond it the
//!   file stays untouched and a named record says so (nothing is silently lost);
//! * hostile dir paths are refused, never explored (D-9): `watched.json` is
//!   user-writable, so a relative path, a `..` component or a symlinked folder
//!   is rejected with a named error — at validate time (the whole config starts
//!   empty) and again at scan time (that dir alone is skipped with a record +
//!   log, so one poisoned entry cannot disable the others);
//! * a write-stability gate (C-round W4, D-7): a file whose mtime is younger
//!   than `stabilitySecs` (default 2, 0 disables) is still being written —
//!   importing a half-list and renaming it `.imported` would hide the rest
//!   forever. The skip is HONEST, not silent: a named record ("still being
//!   written") plus a log line, and the file is retried on the next scan. The
//!   gate is stateless (mtime age), so it cannot drift out of sync with the disk;
//! * file content goes through `url_list::read_text` + `url_list::import_sourced`
//!   (pub — use, not edit): encoding detection, comment/blank rules and the
//!   `[a-b]` range expansion are the import's own, never re-invented here;
//! * every parsed address is handed to the add closure (one engine.add with
//!   autoStart=false each). FULL success (at least one address, zero bad lines,
//!   zero add refusals) is the only condition for the `<name>.imported` rename;
//! * ANY failure — an unreadable file, a bad line, an add refusal — keeps the
//!   original file exactly where it is, does NOT mark it seen, and reports the
//!   reason (line + url + cause). Addresses that were already added stay in the
//!   engine; a retry after the file is fixed re-imports through the store's own
//!   duplicate policy instead of inventing a skip reason here;
//! * the seen-set (absolute paths) is the duplicate guard for the window where
//!   the adds succeeded but the rename failed: those paths are marked seen so a
//!   rescan never double-adds. A path is marked seen ONLY after successful adds.
//!   It cannot grow forever (D-8): [`prune_seen`] runs at persist time —
//!   entries whose path vanished WITHOUT an `.imported` sibling are stale
//!   (the folder was cleaned up) and are dropped, entries whose `.imported`
//!   sibling exists keep their re-drop protection, and past
//!   [`WATCHED_SEEN_CAP`] the set is evicted deterministically.
//!
//! ## The spawn hook (TR-E wires it; zero webui edits from this trio)
//! [`Watcher::spawn`] runs the interval loop (`intervalSecs`, stop-flag, 250 ms
//! slices so stop is honored promptly). Each round reloads watched.json as the
//! LIVE config (edits on disk are picked up), scans when enabled, and persists
//! the state when the scan produced records. This round calls `scan_once`
//! directly in the tests; the hook ships ready for the integration wave.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Cap on configured watched dirs (the order's ceiling: 20).
pub const MAX_DIRS: usize = 20;
/// Cap on files processed per SCAN (the order's ceiling: 100/scan — the total
/// across all watched dirs in one scan, D-10).
pub const MAX_FILES_PER_SCAN: usize = 100;
/// The seen-set ceiling (D-8): past it the oldest-by-iteration entries are
/// evicted at persist time, after the stale-path prune.
pub const WATCHED_SEEN_CAP: usize = 5000;
/// The default extension set when neither the dir nor the config lists one.
pub const DEFAULT_EXTENSIONS: [&str; 2] = [".a72list", ".txt"];
/// The only action supported in this round; others are refused, not guessed.
pub const ACTION_AUTO_ADD: &str = "auto-add";

fn default_interval_secs() -> u64 {
    60
}
fn default_action() -> String {
    ACTION_AUTO_ADD.into()
}

/// One watched folder. `extensions` overrides the global list when non-empty;
/// `action` must be [`ACTION_AUTO_ADD`] (validated, never guessed).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchedDir {
    pub path: String,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default = "default_action")]
    pub action: String,
}

/// The watched-folders config (the order's shape: enabled / intervalSecs / dirs /
/// extensions, camelCase JSON — plus the write-stability window `stabilitySecs`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WatchedConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_interval_secs")]
    pub interval_secs: u64,
    /// Files younger than this many seconds are considered still-being-written
    /// and are skipped silently (C-round W4 — 0 disables the gate).
    #[serde(default = "default_stability_secs")]
    pub stability_secs: u64,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub dirs: Vec<WatchedDir>,
}

fn default_stability_secs() -> u64 {
    2
}

/// The persisted seen-set: absolute paths this watcher has already imported.
/// Serializes as a sorted array, so the JSON is stable and diff-friendly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct WatchedState {
    #[serde(default)]
    pub seen: BTreeSet<String>,
}

/// The whole watched.json document: config + state. NEVER secrets — paths only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WatchedDoc {
    #[serde(default)]
    pub config: WatchedConfig,
    #[serde(default)]
    pub state: WatchedState,
}

/// Refuses invalid values with named errors (the order: refuse, don't guess).
pub fn validate_config(config: &WatchedConfig) -> Result<(), String> {
    if config.interval_secs == 0 {
        return Err("watched intervalSecs must be at least 1".into());
    }
    if config.dirs.len() > MAX_DIRS {
        return Err(format!(
            "watched dirs cap is {MAX_DIRS}; the config carries {}",
            config.dirs.len()
        ));
    }
    for dir in &config.dirs {
        if dir.path.trim().is_empty() {
            return Err("watched dir path is empty".into());
        }
        // D-9 (hostile watched.json): the path must be absolute and must not
        // climb with `..` — a relative or escaping path would make the scanner
        // explore folders nobody prepared for it.
        let p = Path::new(&dir.path);
        if !p.is_absolute() {
            return Err(format!(
                "watched dir path {:?} must be absolute (relative paths are refused)",
                dir.path
            ));
        }
        if p.components().any(|c| c == Component::ParentDir) {
            return Err(format!(
                "watched dir path {:?} must not contain \"..\" components",
                dir.path
            ));
        }
        if dir.action != ACTION_AUTO_ADD {
            return Err(format!(
                "watched dir action {:?} is not supported (only {:?})",
                dir.action, ACTION_AUTO_ADD
            ));
        }
        for ext in &dir.extensions {
            if !ext.starts_with('.') || ext.len() < 2 {
                return Err(format!(
                    "watched extension {ext:?} must look like \".a72list\" (leading dot)"
                ));
            }
        }
    }
    for ext in &config.extensions {
        if !ext.starts_with('.') || ext.len() < 2 {
            return Err(format!(
                "watched extension {ext:?} must look like \".a72list\" (leading dot)"
            ));
        }
    }
    Ok(())
}

/// Loads `<data_dir>/watched.json` — the F6 pattern (trash.rs):
/// * missing file → defaults, no note;
/// * corrupt (unparseable) → raw bytes preserved as `watched.json.corrupt.<ts>`
///   (newest 5 kept), defaults, note naming the parse error AND the preserved path;
/// * parseable but INVALID values → defaults, note carrying the named refusal
///   (the file itself is left in place for the user to fix — it is not corrupt).
pub fn load_doc(data_dir: &Path) -> (WatchedDoc, Option<String>) {
    let path = data_dir.join("watched.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return (WatchedDoc::default(), None);
    };
    let (doc, note) = match serde_json::from_str::<WatchedDoc>(&text) {
        Ok(doc) => match validate_config(&doc.config) {
            Ok(()) => (doc, None),
            Err(e) => (
                WatchedDoc::default(),
                Some(format!("watched.json rejected (starting empty): {e}")),
            ),
        },
        Err(e) => {
            // preserve the raw bytes as evidence BEFORE anything overwrites them
            let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S%3f");
            let corrupt = data_dir.join(format!("watched.json.corrupt.{ts}"));
            let preserved = match std::fs::rename(&path, &corrupt) {
                Ok(()) => corrupt.display().to_string(),
                Err(re) => {
                    crate::app_log::error(&format!(
                        "watched.json corrupt-byte preservation failed: {re}"
                    ));
                    String::new()
                }
            };
            // trim the `.corrupt.*` evidence set to the newest 5 files
            let mut corrupts: Vec<PathBuf> = std::fs::read_dir(data_dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|x| x.path())
                .filter(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy().starts_with("watched.json.corrupt."))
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
                    "watched.json unreadable, watcher reset (evidence preservation FAILED): {e}"
                )
            } else {
                format!(
                    "watched.json unreadable, watcher reset — raw bytes preserved at {preserved}: {e}"
                )
            };
            (WatchedDoc::default(), Some(note))
        }
    };
    (doc, note)
}

/// Atomic persist: write `watched.json.tmp`, then rename over the document
/// (trash.rs convention — a crash never leaves a half-written file). Invalid
/// values are refused BEFORE anything is written.
pub fn save_doc(data_dir: &Path, doc: &WatchedDoc) -> Result<(), String> {
    validate_config(&doc.config)?;
    let path = data_dir.join("watched.json");
    let tmp = data_dir.join("watched.json.tmp");
    let text =
        serde_json::to_string_pretty(doc).map_err(|e| format!("watched.json write failed: {e}"))?;
    std::fs::write(&tmp, text).map_err(|e| format!("watched.json write failed: {e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("watched.json rename failed: {e}"))?;
    Ok(())
}

/// D-8: the seen-set cannot grow forever. Two prune rules, applied at persist
/// time:
/// * a path that no longer exists on disk AND has no `<name>.imported` sibling
///   is STALE (the folder was cleaned up) and is dropped — it guards nothing;
/// * a path whose `.imported` sibling exists keeps its entry: that is the
///   successful-import case, and the entry is what refuses a re-drop of a
///   file at the same path (idempotence beyond the rename itself);
/// * a path that still exists is kept — that is the honest "adds landed, the
///   rename failed" window the seen-set exists for.
///   st [`WATCHED_SEEN_CAP`] entries are evicted from the front of the
///   eration order. BTreeSet has no insertion order, so this is a
///   terministic lexicographic FIFO APPROXIMATION (named honestly here); the
///   istence prune above already removes the stale bulk first.
pub fn prune_seen(seen: &mut BTreeSet<String>) {
    seen.retain(|p| {
        let path = PathBuf::from(p);
        if path.exists() {
            return true;
        }
        let mut sib = path.clone().into_os_string();
        sib.push(".imported");
        PathBuf::from(sib).exists()
    });
    cap_seen(seen);
}

/// The cap half of [`prune_seen`], split out so the eviction order is testable
/// without 5000 real files on disk.
fn cap_seen(seen: &mut BTreeSet<String>) {
    if seen.len() <= WATCHED_SEEN_CAP {
        return;
    }
    let excess = seen.len() - WATCHED_SEEN_CAP;
    let evict: Vec<String> = seen.iter().take(excess).cloned().collect();
    for e in evict {
        seen.remove(&e);
    }
}

/// One processed (or refused) file from a scan. `added`/`urls` list what the add
/// closure accepted; `error` is the honest failure reason (None = fully
/// imported, and `renamed_to` names the `.imported` path when the rename landed).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AddedRecord {
    pub file: String,
    pub urls: Vec<String>,
    pub added: Vec<String>,
    pub renamed_to: Option<String>,
    pub error: Option<String>,
}

/// The effective extension list for one dir: per-dir → global → defaults.
fn effective_extensions(dir: &WatchedDir, config: &WatchedConfig) -> Vec<String> {
    let raw = if dir.extensions.is_empty() {
        if config.extensions.is_empty() {
            DEFAULT_EXTENSIONS.iter().map(|s| s.to_string()).collect()
        } else {
            config.extensions.clone()
        }
    } else {
        dir.extensions.clone()
    };
    raw.iter()
        .filter(|e| !e.trim().is_empty())
        .map(|e| {
            let e = e.trim().to_ascii_lowercase();
            if e.starts_with('.') {
                e
            } else {
                format!(".{e}")
            }
        })
        .collect()
}

/// `<name>.imported` — the original full name plus the suffix, so the original
/// extension survives as evidence and the result never re-matches the
/// configured extensions (idempotence by construction).
fn imported_sibling(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_os_string();
    s.push(".imported");
    PathBuf::from(s)
}

/// What one file's import produced: the accepted addresses/ids and the honest
/// failure (if any). Partial adds are REAL adds — they stay in the engine; the
/// error still blocks the rename so nothing is dressed up as fully imported.
struct FileImport {
    urls: Vec<String>,
    added: Vec<String>,
    error: Option<String>,
}

fn import_one_file(
    path: &Path,
    add_fn: &mut dyn FnMut(&str) -> Result<String, String>,
) -> FileImport {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            return FileImport {
                urls: Vec::new(),
                added: Vec::new(),
                error: Some(format!("the file is unreadable: {e}")),
            }
        }
    };
    let text = crate::url_list::read_text(&bytes);
    let sourced = crate::url_list::import_sourced(&text);
    let mut urls = Vec::new();
    let mut added = Vec::new();
    let mut first_error: Option<String> = None;
    for item in &sourced.items {
        match add_fn(&item.url) {
            Ok(id) => {
                urls.push(item.url.clone());
                added.push(id);
            }
            Err(e) => {
                // the add closure's own reason rides verbatim (e.g. "duplicate-ask:")
                first_error.get_or_insert_with(|| {
                    format!("line {}: {} failed to import: {}", item.line, item.url, e)
                });
                break;
            }
        }
    }
    if first_error.is_none() && !sourced.errors.is_empty() {
        let shown: Vec<String> = sourced
            .errors
            .iter()
            .take(3)
            .map(|e| format!("line {}: {}", e.line, e.reason))
            .collect();
        first_error = Some(format!(
            "{} bad line(s): {}",
            sourced.errors.len(),
            shown.join("; ")
        ));
    }
    if first_error.is_none() && sourced.items.is_empty() {
        first_error = Some("the file carries no importable addresses".into());
    }
    FileImport {
        urls,
        added,
        error: first_error,
    }
}

/// One scan over every configured dir. `state.seen` is updated in place — the
/// caller persists it (the [`Watcher`] helpers do; the spawn loop saves after
/// each productive round). `add_fn` receives one address per call and returns
/// the record id (engine.add with autoStart=false — no engine edits needed).
/// A disabled config scans nothing. Non-matching extensions are ignored; seen
/// paths are skipped silently (that IS the idempotence); everything else that
/// was examined gets an [`AddedRecord`], whatever the outcome.
pub fn scan_once(
    config: &WatchedConfig,
    state: &mut WatchedState,
    add_fn: &mut dyn FnMut(&str) -> Result<String, String>,
) -> Vec<AddedRecord> {
    let mut records = Vec::new();
    if !config.enabled {
        return records;
    }
    // D-10: the 100-file ceiling is per SCAN — ONE counter across every watched
    // dir in this call, not a fresh one per dir (the order: 100 files/scan).
    let mut processed = 0usize;
    for dir in &config.dirs {
        // D-9 scan-time guard (validate_config already refuses these at
        // load/save; watched.json is reloaded LIVE, so a hand-poisoned
        // document must not be explored and must not disable the other dirs):
        // relative paths, `..` components and symlinked folders are skipped
        // with a named record + log.
        let dir_path = Path::new(&dir.path);
        if !dir_path.is_absolute() || dir_path.components().any(|c| c == Component::ParentDir) {
            let reason = if dir_path.is_absolute() {
                "the watched dir path contains \"..\" components and is refused"
            } else {
                "the watched dir path is not absolute and is refused"
            };
            crate::app_log::warn(&format!("watched: {} — {reason}", dir.path));
            records.push(AddedRecord {
                file: dir.path.clone(),
                urls: Vec::new(),
                added: Vec::new(),
                renamed_to: None,
                error: Some(reason.into()),
            });
            continue;
        }
        if let Ok(m) = std::fs::symlink_metadata(dir_path) {
            if m.is_symlink() {
                let reason = "the watched dir is a symlink — never followed, never explored";
                crate::app_log::warn(&format!("watched: {} — {reason}", dir.path));
                records.push(AddedRecord {
                    file: dir.path.clone(),
                    urls: Vec::new(),
                    added: Vec::new(),
                    renamed_to: None,
                    error: Some(reason.into()),
                });
                continue;
            }
        }
        let exts = effective_extensions(dir, config);
        let entries = match std::fs::read_dir(&dir.path) {
            Ok(e) => e,
            Err(e) => {
                records.push(AddedRecord {
                    file: dir.path.clone(),
                    urls: Vec::new(),
                    added: Vec::new(),
                    renamed_to: None,
                    error: Some(format!("the watched folder is unreadable: {e}")),
                });
                continue;
            }
        };
        let mut candidates: Vec<PathBuf> = Vec::new();
        for entry in entries.flatten() {
            let p = entry.path();
            // symlinks and non-files are refused, never followed (order §3-ج-3)
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.is_symlink() {
                records.push(AddedRecord {
                    file: p.to_string_lossy().into_owned(),
                    urls: Vec::new(),
                    added: Vec::new(),
                    renamed_to: None,
                    error: Some("not a regular file (symlinks are never followed)".into()),
                });
                continue;
            }
            if !meta.is_file() {
                // a subdirectory (or fifo/socket) inside a watched folder is not
                // a candidate — silently ignored, no per-scan record noise (D-10)
                continue;
            }
            let Some(name) = p
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
            else {
                continue;
            };
            if exts.iter().any(|ext| name.ends_with(ext.as_str())) {
                candidates.push(p);
            }
        }
        candidates.sort(); // deterministic processing order
        for p in candidates {
            let path_str = p.to_string_lossy().into_owned();
            if state.seen.contains(&path_str) {
                continue; // already imported once — the idempotence guard
            }
            // the write-stability gate (C-round W4, D-7): a file still being
            // written is left for the NEXT scan, HONESTLY (named record + log)
            // — importing a half-list and renaming it `.imported` would hide
            // the rest forever. Stateless (mtime age), so it cannot drift.
            if config.stability_secs > 0 {
                if let Ok(m) = std::fs::metadata(&p) {
                    if let Ok(modified) = m.modified() {
                        let age = modified.elapsed().unwrap_or_default();
                        if age < Duration::from_secs(config.stability_secs) {
                            crate::app_log::info(&format!(
                                "watched: {path_str} is still being written — skipped this scan, retried next scan"
                            ));
                            records.push(AddedRecord {
                                file: path_str,
                                urls: Vec::new(),
                                added: Vec::new(),
                                renamed_to: None,
                                error: Some(
                                    "file is still being written; left for the next scan".into(),
                                ),
                            });
                            continue;
                        }
                    }
                }
            }
            if processed >= MAX_FILES_PER_SCAN {
                records.push(AddedRecord {
                    file: path_str,
                    urls: Vec::new(),
                    added: Vec::new(),
                    renamed_to: None,
                    error: Some(format!(
                        "skipped: the scan cap is {MAX_FILES_PER_SCAN} files per scan"
                    )),
                });
                continue;
            }
            processed += 1;
            let fimp = import_one_file(&p, add_fn);
            match fimp.error {
                None => {
                    // full success ONLY now: the rename-to-imported line (R7)
                    let dest = imported_sibling(&p);
                    let rename = if dest.exists() {
                        Err(format!(
                            "the imported copy already exists: {}",
                            dest.display()
                        ))
                    } else {
                        std::fs::rename(&p, &dest)
                            .map_err(|e| format!("rename to imported failed: {e}"))
                    };
                    match rename {
                        Ok(()) => {
                            state.seen.insert(path_str.clone());
                            records.push(AddedRecord {
                                file: path_str,
                                urls: fimp.urls,
                                added: fimp.added,
                                renamed_to: Some(dest.to_string_lossy().into_owned()),
                                error: None,
                            });
                        }
                        Err(e) => {
                            // the adds SUCCEEDED — mark seen so no rescan double-adds
                            state.seen.insert(path_str.clone());
                            records.push(AddedRecord {
                                file: path_str,
                                urls: fimp.urls,
                                added: fimp.added,
                                renamed_to: None,
                                error: Some(e),
                            });
                        }
                    }
                }
                Some(e) => {
                    // honest failure: original kept, NOT seen (a fixed file is
                    // retried next scan), the reason rides with the record
                    records.push(AddedRecord {
                        file: path_str,
                        urls: fimp.urls,
                        added: fimp.added,
                        renamed_to: None,
                        error: Some(e),
                    });
                }
            }
        }
    }
    records
}

/// The add closure factory: one `engine.add` per address with `auto_start:false`
/// and a probe-free name (download_names::decide, the playlist RPC's pattern).
/// The folder/category are derived inside `add` from settings — the same path
/// the bridge's `a72listImport` rides, WITHOUT touching browser_api.rs.
pub fn engine_add_closure(
    engine: &Arc<std::sync::Mutex<crate::download_engine::DownloadEngine>>,
) -> impl FnMut(&str) -> Result<String, String> {
    let engine = Arc::clone(engine);
    move |url: &str| {
        let mut e = engine.lock().unwrap();
        e.add(crate::download_engine::NewDownload {
            url: url.to_string(),
            file_name: crate::download_names::decide(url, None),
            auto_start: false,
            ..Default::default()
        })
        .map(|id| id.to_string())
    }
}

/// The webui-side handle: load/persist the document and run scans.
pub struct Watcher {
    pub data_dir: PathBuf,
    pub doc: WatchedDoc,
    pub last_note: Option<String>,
}

impl Watcher {
    /// Loads the document (F6 corruption handling inside) and names any load note.
    pub fn load(data_dir: &Path) -> Watcher {
        let (doc, note) = load_doc(data_dir);
        if let Some(n) = &note {
            crate::app_log::warn(n);
        }
        Watcher {
            data_dir: data_dir.to_path_buf(),
            doc,
            last_note: note,
        }
    }

    /// Persists the document atomically — after the D-8 seen-set prune (stale
    /// paths dropped, the 5000 cap enforced), so watched.json never swells
    /// without bound.
    pub fn persist(&mut self) -> Result<(), String> {
        prune_seen(&mut self.doc.state.seen);
        save_doc(&self.data_dir, &self.doc)
    }

    /// One scan + persist-on-mutation: the seen-set changes are never left only
    /// in memory (a crash must not re-import what was already added).
    pub fn scan_once(
        &mut self,
        add_fn: &mut dyn FnMut(&str) -> Result<String, String>,
    ) -> Vec<AddedRecord> {
        let records = scan_once(&self.doc.config, &mut self.doc.state, add_fn);
        if !records.is_empty() {
            if let Err(e) = self.persist() {
                crate::app_log::error(&format!("watched.json persist failed after a scan: {e}"));
            }
        }
        records
    }

    /// The spawn hook for the webui loop (TR-E wires it — zero webui edits from
    /// this trio): every `intervalSecs` the LIVE watched.json is reloaded (disk
    /// edits are honored), and when enabled the scan runs with
    /// [`engine_add_closure`]; any produced state is persisted. The stop flag is
    /// honored in 250 ms slices, so a shutdown never waits a full interval.
    pub fn spawn(
        self: &Arc<Self>,
        engine: Arc<std::sync::Mutex<crate::download_engine::DownloadEngine>>,
        stop: Arc<AtomicBool>,
    ) -> std::thread::JoinHandle<()> {
        let watcher = Arc::clone(self);
        std::thread::spawn(move || {
            let mut interval = watcher.doc.config.interval_secs.max(1);
            while !stop.load(Ordering::SeqCst) {
                for _ in 0..interval.saturating_mul(4) {
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                let (doc, note) = load_doc(&watcher.data_dir);
                if let Some(n) = &note {
                    crate::app_log::warn(n);
                }
                interval = doc.config.interval_secs.max(1);
                if !doc.config.enabled {
                    continue;
                }
                let mut doc = doc;
                let mut add = engine_add_closure(&engine);
                let records = scan_once(&doc.config, &mut doc.state, &mut add);
                if !records.is_empty() {
                    crate::app_log::info(&format!(
                        "watched: {} file(s) handled this scan",
                        records.len()
                    ));
                    prune_seen(&mut doc.state.seen); // D-8: bounded seen-set
                    if let Err(e) = save_doc(&watcher.data_dir, &doc) {
                        crate::app_log::error(&format!("watched.json persist failed: {e}"));
                    }
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("a72-watched-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn dir_cfg(path: &Path, extensions: &[&str]) -> WatchedDir {
        WatchedDir {
            path: path.to_string_lossy().into_owned(),
            extensions: extensions.iter().map(|s| s.to_string()).collect(),
            action: ACTION_AUTO_ADD.into(),
        }
    }

    fn cfg(dirs: Vec<WatchedDir>) -> WatchedConfig {
        WatchedConfig {
            enabled: true,
            interval_secs: 60,
            stability_secs: 0, // tests write+scan instantly; the gate has its own test
            extensions: Vec::new(),
            dirs,
        }
    }

    /// A counting closure standing in for the engine add: every accepted URL gets
    /// a fake id; URLs containing `block` are refused with a named reason.
    // reason: impl FnMut cannot sit inside a stable type alias, so the tuple stays inline
    #[allow(clippy::type_complexity)]
    fn counting_add() -> (
        impl FnMut(&str) -> Result<String, String>,
        Arc<Mutex<Vec<String>>>,
    ) {
        let calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let calls2 = Arc::clone(&calls);
        (
            move |url: &str| {
                if url.contains("block") {
                    calls2.lock().unwrap().push(url.to_string());
                    return Err(format!("duplicate-ask: {url} is already in the list"));
                }
                calls2.lock().unwrap().push(url.to_string());
                Ok(format!("id-{}", calls2.lock().unwrap().len()))
            },
            calls,
        )
    }

    fn engine_rig(
        tag: &str,
    ) -> (
        PathBuf,
        PathBuf,
        Arc<Mutex<crate::download_engine::DownloadEngine>>,
    ) {
        let data = scratch(tag);
        let watch = data.join("watch");
        std::fs::create_dir_all(&watch).unwrap();
        let dl = data.join("downloads");
        std::fs::create_dir_all(&dl).unwrap();
        let mut engine = crate::download_engine::DownloadEngine::new(
            data.clone(),
            Arc::new(crate::app_events::AppEvents::default()),
        )
        .unwrap();
        engine.settings.downloads_dir = dl.to_string_lossy().into_owned();
        (data, watch, Arc::new(Mutex::new(engine)))
    }

    #[test]
    fn watched_scan_imports_an_a72list_and_renames_it_to_imported() {
        // the REAL path: engine_add_closure → engine.add(autoStart=false)
        let (data, watch, engine) = engine_rig("import");
        let list = watch.join("list.a72list");
        std::fs::write(
            &list,
            "# two addresses\nhttps://host/one.zip\nhttps://host/two.zip\n",
        )
        .unwrap();
        let mut state = WatchedState::default();
        let mut add = engine_add_closure(&engine);
        let records = scan_once(&cfg(vec![dir_cfg(&watch, &[])]), &mut state, &mut add);
        assert_eq!(records.len(), 1, "{records:?}");
        let rec = &records[0];
        assert!(rec.error.is_none(), "{:?}", rec.error);
        assert_eq!(
            rec.urls,
            vec!["https://host/one.zip", "https://host/two.zip"]
        );
        assert_eq!(rec.added.len(), 2);
        let imported = watch.join("list.a72list.imported");
        assert_eq!(
            rec.renamed_to.as_deref(),
            Some(imported.to_str().unwrap()),
            "the rename-to-imported line: {rec:?}"
        );
        assert!(!list.exists(), "the original file is gone after the rename");
        assert!(imported.exists(), "the imported copy exists");
        // the engine holds both records, autoStart=false, nothing fetched
        let items = engine.lock().unwrap().list();
        assert_eq!(items.len(), 2);
        assert!(items.iter().all(|i| !i.auto_start));
        assert!(items
            .iter()
            .all(|i| i.state == crate::models::DownloadState::Queued));
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    fn watched_scan_takes_only_configured_extensions_and_caps_files() {
        let (data, watch, _engine) = engine_rig("ext-cap");
        std::fs::write(watch.join("notes.md"), "https://host/no.md\n").unwrap();
        std::fs::write(watch.join("data.a72list"), "https://host/yes.zip\n").unwrap();
        std::fs::write(watch.join("plain"), "https://host/nope\n").unwrap();
        // a symlink must never be followed
        #[cfg(unix)]
        std::os::unix::fs::symlink(watch.join("data.a72list"), watch.join("link.a72list")).unwrap();
        // and the cap: 101 matching .txt files + data.a72list = 102 candidates
        for i in 0..101 {
            std::fs::write(
                watch.join(format!("f{i:03}.txt")),
                format!("https://host/f{i}.zip\n"),
            )
            .unwrap();
        }
        let mut state = WatchedState::default();
        let (mut add, calls) = counting_add();
        let records = scan_once(
            &cfg(vec![dir_cfg(&watch, &[".a72list", ".txt"])]),
            &mut state,
            &mut add,
        );
        // non-matching: notes.md and plain were ignored entirely (no record)
        assert!(
            records.iter().all(|r| !r.file.ends_with("notes.md")),
            "{records:?}"
        );
        assert!(
            records.iter().all(|r| !r.file.ends_with("/plain")),
            "{records:?}"
        );
        assert!(watch.join("notes.md").exists());
        // the symlink got a named refusal
        #[cfg(unix)]
        {
            let link = records
                .iter()
                .find(|r| r.file.ends_with("link.a72list"))
                .expect("symlink record");
            assert!(
                link.error.as_deref().unwrap().contains("never followed"),
                "{link:?}"
            );
        }
        // the cap: exactly 100 processed (renamed), the other 2 named and kept
        let renamed = records.iter().filter(|r| r.renamed_to.is_some()).count();
        assert_eq!(renamed, MAX_FILES_PER_SCAN, "the cap is 100 files per scan");
        let capped: Vec<&AddedRecord> = records
            .iter()
            .filter(|r| {
                r.error
                    .as_deref()
                    .map(|e| e.contains("scan cap"))
                    .unwrap_or(false)
            })
            .collect();
        assert_eq!(capped.len(), 2, "{capped:?}");
        assert!(capped
            .iter()
            .all(|r| r.renamed_to.is_none() && r.urls.is_empty()));
        // and the add closure ran exactly once per processed file
        assert_eq!(
            calls.lock().unwrap().len(),
            MAX_FILES_PER_SCAN,
            "{:?}",
            calls.lock().unwrap().len()
        );
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    fn watched_partial_failure_keeps_the_file_and_reports_the_reason() {
        // (a) a bad line inside the file: parsed addresses still import, but the
        //     rename is BLOCKED and the reason names line + cause
        let (data, watch, _engine) = engine_rig("partial-badline");
        let file = watch.join("mixed.a72list");
        std::fs::write(&file, "https://host/good.zip\nC:\\bad\n").unwrap();
        let mut state = WatchedState::default();
        let (mut add, calls) = counting_add();
        let records = scan_once(&cfg(vec![dir_cfg(&watch, &[])]), &mut state, &mut add);
        assert_eq!(records.len(), 1, "{records:?}");
        let rec = &records[0];
        assert!(
            rec.error.as_deref().unwrap().contains("bad line(s)"),
            "{rec:?}"
        );
        assert!(
            rec.error
                .as_deref()
                .unwrap()
                .contains("not a download address"),
            "{rec:?}"
        );
        assert_eq!(
            rec.urls.len(),
            1,
            "the good address still imported: {rec:?}"
        );
        assert!(rec.renamed_to.is_none(), "a partial file is never renamed");
        assert!(file.exists(), "the original stays in place");
        assert_eq!(
            calls.lock().unwrap().len(),
            1,
            "only the good address reached add"
        );

        // (b) an add-closure refusal: the reason rides verbatim, file kept
        let file2 = watch.join("refused.a72list");
        std::fs::write(&file2, "https://host/ok.zip\nhttps://host/block.zip\n").unwrap();
        let records = scan_once(&cfg(vec![dir_cfg(&watch, &[])]), &mut state, &mut add);
        let rec = records
            .iter()
            .find(|r| r.file.ends_with("refused.a72list"))
            .unwrap();
        assert!(
            rec.error
                .as_deref()
                .unwrap()
                .contains("failed to import: duplicate-ask:"),
            "the closure's own refusal rides verbatim: {rec:?}"
        );
        assert!(rec.renamed_to.is_none());
        assert!(file2.exists(), "the refused file keeps its name");
        // and it was NOT marked seen — a fixed file is honestly retried
        let path_str = file2.to_string_lossy().into_owned();
        assert!(
            !state.seen.contains(&path_str),
            "a failed file is never seen-marked"
        );
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    fn watched_scan_is_idempotent_after_rename() {
        let (data, watch, _engine) = engine_rig("idempotent");
        std::fs::write(watch.join("once.a72list"), "https://host/one.zip\n").unwrap();
        let mut state = WatchedState::default();
        let (mut add, calls) = counting_add();
        let first = scan_once(&cfg(vec![dir_cfg(&watch, &[])]), &mut state, &mut add);
        assert_eq!(first.len(), 1);
        assert!(first[0].renamed_to.is_some(), "{first:?}");
        assert!(watch.join("once.a72list.imported").exists());
        // second scan: the renamed file no longer matches → zero records, zero adds
        let second = scan_once(&cfg(vec![dir_cfg(&watch, &[])]), &mut state, &mut add);
        assert!(second.is_empty(), "{second:?}");
        // the seen-set guard: re-dropping a file at an ALREADY-imported path
        // (simulating a rename that failed after the adds landed) never re-adds
        std::fs::write(watch.join("once.a72list"), "https://host/one.zip\n").unwrap();
        state
            .seen
            .insert(watch.join("once.a72list").to_string_lossy().into_owned());
        let third = scan_once(&cfg(vec![dir_cfg(&watch, &[])]), &mut state, &mut add);
        assert!(
            third.is_empty(),
            "seen paths are never re-imported: {third:?}"
        );
        assert_eq!(
            calls.lock().unwrap().len(),
            1,
            "add ran exactly once across all scans"
        );
        // C-round W1: a rename over an EXISTING .imported target must never
        // clobber it — the adds stay, the target survives, the reason is named,
        // and the path is seen-marked so no rescan ever double-adds
        std::fs::write(watch.join("clobber.a72list"), "https://host/c.zip\n").unwrap();
        std::fs::write(
            watch.join("clobber.a72list.imported"),
            b"OLD-IMPORTED-EVIDENCE",
        )
        .unwrap();
        let fourth = scan_once(&cfg(vec![dir_cfg(&watch, &[])]), &mut state, &mut add);
        assert_eq!(fourth.len(), 1, "{fourth:?}");
        assert!(
            fourth[0]
                .error
                .as_deref()
                .unwrap()
                .contains("already exists"),
            "{fourth:?}"
        );
        assert!(fourth[0].renamed_to.is_none(), "{fourth:?}");
        assert_eq!(
            fourth[0].urls,
            vec!["https://host/c.zip"],
            "the adds did land: {fourth:?}"
        );
        assert_eq!(
            std::fs::read(watch.join("clobber.a72list.imported")).unwrap(),
            b"OLD-IMPORTED-EVIDENCE"
        );
        assert!(
            watch.join("clobber.a72list").exists(),
            "the original survives the failed rename"
        );
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    fn watched_config_round_trips_json_and_refuses_bad_values() {
        let data = scratch("roundtrip");
        // A watched dir must be an ABSOLUTE path (the loader refuses otherwise), and
        // "/tmp/w" is not absolute on Windows — Path::is_absolute wants a drive prefix
        // there, so the fixture was refused on the runner and the round-trip never
        // happened. The temp dir is absolute on every platform and keeps the test's
        // intent (one dir entry plus one seen path under it).
        let w = std::env::temp_dir().join("a72-watched-w");
        let doc = WatchedDoc {
            config: WatchedConfig {
                enabled: true,
                interval_secs: 30,
                stability_secs: 2,
                extensions: vec![".a72list".into()],
                dirs: vec![WatchedDir {
                    path: w.to_string_lossy().into_owned(),
                    extensions: vec![".txt".into()],
                    action: ACTION_AUTO_ADD.into(),
                }],
            },
            state: WatchedState {
                seen: {
                    let mut s = BTreeSet::new();
                    s.insert(w.join("old.a72list").to_string_lossy().into_owned());
                    s
                },
            },
        };
        save_doc(&data, &doc).unwrap();
        let (back, note) = load_doc(&data);
        assert!(note.is_none(), "{note:?}");
        assert_eq!(back, doc, "the whole document round-trips (config + seen)");

        // named refusals for invalid values — on save AND on load
        let mut bad = doc.clone();
        bad.config.interval_secs = 0;
        assert!(
            save_doc(&data, &bad).unwrap_err().contains("intervalSecs"),
            "interval 0 refused"
        );
        let (loaded, note) = load_doc(&data_with(&data, &bad));
        assert!(
            note.as_deref().unwrap().contains("intervalSecs"),
            "{note:?}"
        );
        assert!(
            !loaded.config.enabled,
            "an invalid config starts empty, not guessed"
        );

        let mut bad = doc.clone();
        for i in 0..MAX_DIRS + 1 {
            bad.config
                .dirs
                .push(dir_cfg(Path::new(&format!("/w{i}")), &[]));
        }
        assert!(
            save_doc(&data, &bad).unwrap_err().contains("cap is 20"),
            "21 dirs refused"
        );

        let mut bad = doc.clone();
        bad.config.dirs[0].action = "delete".into();
        assert!(
            save_doc(&data, &bad).unwrap_err().contains("auto-add"),
            "unknown action refused"
        );

        let mut bad = doc.clone();
        bad.config.dirs[0].extensions = vec!["txt".into()];
        assert!(
            save_doc(&data, &bad).unwrap_err().contains("leading dot"),
            "extension without a dot refused"
        );

        let mut bad = doc.clone();
        bad.config.dirs[0].path = "  ".into();
        assert!(
            save_doc(&data, &bad).unwrap_err().contains("path is empty"),
            "empty dir path refused"
        );

        // F6 corruption: garbage bytes are preserved as evidence, watcher starts empty
        let corrupt_bytes = b"{ this is not json at all";
        std::fs::write(data.join("watched.json"), corrupt_bytes).unwrap();
        let (doc2, note) = load_doc(&data);
        assert!(
            note.as_deref().unwrap().contains("watched.json unreadable"),
            "{note:?}"
        );
        assert!(
            note.as_deref().unwrap().contains("preserved at"),
            "{note:?}"
        );
        assert_eq!(doc2, WatchedDoc::default(), "empty start");
        assert!(
            !data.join("watched.json").exists(),
            "the corrupt file was renamed away"
        );
        let corrupts: Vec<PathBuf> = std::fs::read_dir(&data)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.to_string_lossy().contains(".corrupt."))
            .collect();
        assert_eq!(corrupts.len(), 1);
        assert_eq!(
            std::fs::read(&corrupts[0]).unwrap(),
            corrupt_bytes,
            "raw bytes preserved"
        );
        std::fs::remove_dir_all(data).ok();
    }

    /// Writes `doc`'s JSON into the rig's watched.json (a load-side helper).
    fn data_with(data: &Path, doc: &WatchedDoc) -> PathBuf {
        std::fs::write(
            data.join("watched.json"),
            serde_json::to_string(doc).unwrap(),
        )
        .unwrap();
        data.to_path_buf()
    }

    #[test]
    fn watched_seen_set_persists_across_reload_and_a_disabled_config_scans_nothing() {
        let (data, watch, _engine) = engine_rig("seen-persist");
        let file = watch.join("import-me.a72list");
        std::fs::write(&file, "https://host/x.zip\n").unwrap();
        let mut watcher = Watcher::load(&data);
        watcher.doc.config = cfg(vec![dir_cfg(&watch, &[])]);
        let (mut add, calls) = counting_add();
        // disabled first: a disabled config scans NOTHING
        watcher.doc.config.enabled = false;
        let none = watcher.scan_once(&mut add);
        assert!(none.is_empty(), "disabled = no scan: {none:?}");
        // enabled: import, rename, seen-marked, persisted by scan_once itself
        watcher.doc.config.enabled = true;
        let recs = watcher.scan_once(&mut add);
        assert_eq!(recs.len(), 1);
        assert!(recs[0].renamed_to.is_some(), "{recs:?}");
        assert_eq!(calls.lock().unwrap().len(), 1);
        // a FRESH Watcher reads the persisted seen-set from watched.json
        let mut fresh = Watcher::load(&data);
        assert!(
            fresh
                .doc
                .state
                .seen
                .contains(&file.to_string_lossy().into_owned()),
            "the seen-set persisted: {:?}",
            fresh.doc.state.seen
        );
        // re-dropping a file at the SAME path is not re-imported after a reload
        std::fs::write(&file, "https://host/x.zip\n").unwrap();
        fresh.doc.config = watcher.doc.config.clone();
        let (mut add2, calls2) = counting_add();
        let recs = fresh.scan_once(&mut add2);
        assert!(recs.is_empty(), "seen survives the reload: {recs:?}");
        assert_eq!(calls2.lock().unwrap().len(), 0, "no double import");
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    #[cfg(unix)]
    fn watched_unstable_files_wait_out_the_write_window_and_say_so() {
        // D-7 (C-round W4 + the fix round's honesty): a file mid-write (fresh
        // mtime) is never imported+renamed — that would hide the rest of the
        // list forever. The skip is HONEST: a named record says the file is
        // still being written and the scan will retry. Once the mtime leaves
        // the window, the very next scan imports the file WHOLE.
        let (data, watch, _engine) = engine_rig("stability");
        let file = watch.join("growing.a72list");
        std::fs::write(&file, "https://host/part-one.zip\n").unwrap();
        let mut config = cfg(vec![dir_cfg(&watch, &[])]);
        config.stability_secs = 600; // the file is seconds old: far inside the window
        let mut state = WatchedState::default();
        let (mut add, calls) = counting_add();
        let records = scan_once(&config, &mut state, &mut add);
        // the honest skip: exactly one record, naming the still-being-written state
        assert_eq!(
            records.len(),
            1,
            "an in-window file is reported honestly: {records:?}"
        );
        assert_eq!(
            records[0].file,
            file.to_string_lossy().into_owned(),
            "{records:?}"
        );
        assert!(
            records[0]
                .error
                .as_deref()
                .unwrap()
                .contains("still being written"),
            "{records:?}"
        );
        assert!(
            records[0].renamed_to.is_none() && records[0].urls.is_empty(),
            "{records:?}"
        );
        assert!(
            calls.lock().unwrap().is_empty(),
            "nothing was added from a half-written file"
        );
        assert!(file.exists(), "no rename happened either");
        // the file GROWS (the challenger's exact half-write probe p4-W4: the
        // same path measured twice, 16 → 32 bytes) — the first scan must not
        // have imported the first line already
        {
            use std::io::Write as _;
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&file)
                .unwrap();
            writeln!(f, "https://host/part-two.zip").unwrap();
        }
        // backdate the mtime (same trick the gate protects against, inverted)
        {
            let f = std::fs::File::options().write(true).open(&file).unwrap();
            let old = std::time::SystemTime::now() - std::time::Duration::from_secs(1200);
            f.set_times(std::fs::FileTimes::new().set_modified(old))
                .unwrap();
        }
        let records = scan_once(&config, &mut state, &mut add);
        assert_eq!(
            records.len(),
            1,
            "out of the window the file imports: {records:?}"
        );
        assert!(records[0].renamed_to.is_some(), "{records:?}");
        // BOTH lines imported together — no partial import ever happened
        assert_eq!(
            records[0].urls,
            vec!["https://host/part-one.zip", "https://host/part-two.zip"],
            "the growing file imported whole: {records:?}"
        );
        assert_eq!(calls.lock().unwrap().len(), 2);
        // 0 disables the gate entirely (a fresh file imports immediately)
        std::fs::write(watch.join("fresh.a72list"), "https://host/fresh.zip\n").unwrap();
        config.stability_secs = 0;
        let records = scan_once(&config, &mut state, &mut add);
        let fresh = records
            .iter()
            .find(|r| r.file.ends_with("fresh.a72list"))
            .unwrap();
        assert!(
            fresh.renamed_to.is_some(),
            "stability 0 = no gate: {fresh:?}"
        );
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    fn watched_seen_set_is_pruned_and_capped_at_persist() {
        // D-8: the seen-set cannot grow forever. At persist time:
        // * a vanished path WITHOUT an `.imported` sibling is stale — dropped;
        // * a vanished path WITH an `.imported` sibling (the successful-import
        //   case) is KEPT — it still refuses a re-drop at the same path;
        // * an existing path (the "adds landed, rename failed" window) is kept;
        // * past WATCHED_SEEN_CAP the set is evicted (deterministic order).
        let (data, watch, _engine) = engine_rig("seen-prune");
        let imported = watch.join("kept.a72list");
        std::fs::write(&imported, "https://host/kept.zip\n").unwrap();
        let mut watcher = Watcher::load(&data);
        watcher.doc.config = cfg(vec![dir_cfg(&watch, &[])]);
        let (mut add, _calls) = counting_add();
        assert_eq!(watcher.scan_once(&mut add).len(), 1, "the import happened");
        assert!(watch.join("kept.a72list.imported").exists());

        // a stale path (never existed, no sibling) and an existing path
        watcher
            .doc
            .state
            .seen
            .insert("/definitely/gone/never-was.a72list".into());
        let alive = watch.join("alive.a72list");
        std::fs::write(&alive, "https://host/alive.zip\n").unwrap();
        watcher
            .doc
            .state
            .seen
            .insert(alive.to_string_lossy().into_owned());
        watcher.persist().unwrap();
        let seen = &watcher.doc.state.seen;
        assert!(
            !seen.contains("/definitely/gone/never-was.a72list"),
            "a stale path is pruned: {seen:?}"
        );
        assert!(
            seen.contains(&alive.to_string_lossy().into_owned()),
            "an existing path is kept (rename-failed window)"
        );
        assert!(
            seen.contains(&imported.to_string_lossy().into_owned()),
            "the renamed import keeps its re-drop protection (.imported sibling exists)"
        );

        // the cap: past WATCHED_SEEN_CAP entries the set is evicted
        // deterministically. cap_seen is the eviction half of prune_seen (the
        // existence prune would drop these never-existing paths first), so it
        // is exercised directly here.
        let mut bloated = watcher.doc.state.seen.clone();
        for i in 0..(WATCHED_SEEN_CAP + 3) {
            bloated.insert(format!("/device/never/{i:06}.a72list"));
        }
        assert_eq!(bloated.len(), WATCHED_SEEN_CAP + 5);
        cap_seen(&mut bloated);
        assert_eq!(
            bloated.len(),
            WATCHED_SEEN_CAP,
            "the cap holds after eviction"
        );
        // the eviction is deterministic: the lexicographically-first 5 entries
        // are gone, the rest survive — no panic, no partial cap
        assert!(
            !bloated.contains("/device/never/000000.a72list"),
            "the front was evicted"
        );
        assert!(
            bloated.contains("/device/never/000005.a72list"),
            "only the front was evicted"
        );
        assert!(
            bloated.contains(&alive.to_string_lossy().into_owned()),
            "the real guards survive the eviction"
        );
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    fn watched_hostile_dir_paths_are_refused_not_explored() {
        // D-9: watched.json is user-writable — a relative path, a `..`
        // component or a symlinked folder must never be explored.
        // (a) config-level: named refusals, on save AND on load
        let rel = cfg(vec![dir_cfg(Path::new("relative/watch"), &[])]);
        let err = validate_config(&rel).unwrap_err();
        assert!(err.contains("absolute"), "{err}");
        let climbing = cfg(vec![dir_cfg(Path::new("/tmp/w/../etc"), &[])]);
        let err = validate_config(&climbing).unwrap_err();
        assert!(err.contains(".."), "{err}");
        let data = scratch("hostile-load");
        let doc = WatchedDoc {
            config: cfg(vec![dir_cfg(Path::new("relative/watch"), &[])]),
            ..Default::default()
        };
        std::fs::write(
            data.join("watched.json"),
            serde_json::to_string(&doc).unwrap(),
        )
        .unwrap();
        let (loaded, note) = load_doc(&data);
        assert!(
            note.as_deref().unwrap().contains("absolute"),
            "the load note names the refusal: {note:?}"
        );
        assert!(
            !loaded.config.enabled,
            "a hostile config starts empty, never guessed"
        );

        // (b) a `..` path reaching scan_once (hand-built config) is skipped
        // with a named record — and NOTHING inside is imported
        let base = scratch("hostile-dotdot");
        let jail = base.join("jail");
        std::fs::create_dir_all(&jail).unwrap();
        std::fs::write(jail.join("escape.a72list"), "https://host/escape.zip\n").unwrap();
        let sneaky = format!("{}/../jail", jail.to_string_lossy());
        let mut state = WatchedState::default();
        let (mut add, calls) = counting_add();
        let records = scan_once(
            &cfg(vec![dir_cfg(Path::new(&sneaky), &[])]),
            &mut state,
            &mut add,
        );
        assert_eq!(records.len(), 1, "{records:?}");
        assert!(
            records[0].error.as_deref().unwrap().contains(".."),
            "the record names the `..` refusal: {records:?}"
        );
        assert!(
            calls.lock().unwrap().is_empty(),
            "nothing was imported through the climbing path"
        );
        assert!(
            jail.join("escape.a72list").exists(),
            "the file was never touched"
        );

        // (c) scan-level: a symlinked DIR is skipped with a named record
        #[cfg(unix)]
        {
            let real = scratch("hostile-real");
            std::fs::write(real.join("evil.a72list"), "https://host/evil.zip\n").unwrap();
            let link_root = scratch("hostile-link");
            let link = link_root.join("points-elsewhere");
            std::os::unix::fs::symlink(&real, &link).unwrap();
            let mut state = WatchedState::default();
            let (mut add, calls) = counting_add();
            let records = scan_once(&cfg(vec![dir_cfg(&link, &[])]), &mut state, &mut add);
            assert_eq!(records.len(), 1, "{records:?}");
            assert!(
                records[0].error.as_deref().unwrap().contains("symlink"),
                "{records:?}"
            );
            assert!(
                calls.lock().unwrap().is_empty(),
                "nothing was imported through the symlinked dir"
            );
            assert!(
                real.join("evil.a72list").exists(),
                "the real folder was not touched"
            );
            std::fs::remove_dir_all(real).ok();
            std::fs::remove_dir_all(link_root).ok();
        }
        std::fs::remove_dir_all(data).ok();
        std::fs::remove_dir_all(base).ok();
    }

    #[test]
    fn watched_scan_cap_is_per_scan_total_and_subdirs_are_silent() {
        // D-10: the 100-file ceiling is per SCAN — the total across ALL watched
        // dirs in one call, not per dir: 100 candidates in each of two dirs
        // process exactly 100 in total. A subdirectory inside a watched folder
        // is silently ignored (no record, no per-scan log noise).
        let (data, watch_a, _engine) = engine_rig("cap-total");
        let watch_b = data.join("watch-b");
        std::fs::create_dir_all(&watch_b).unwrap();
        let sub = watch_a.join("subdir");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("inner.a72list"), "https://host/inner.zip\n").unwrap();
        for i in 0..MAX_FILES_PER_SCAN {
            std::fs::write(
                watch_a.join(format!("a{i:03}.txt")),
                format!("https://host/a{i}.zip\n"),
            )
            .unwrap();
            std::fs::write(
                watch_b.join(format!("b{i:03}.txt")),
                format!("https://host/b{i}.zip\n"),
            )
            .unwrap();
        }
        let mut state = WatchedState::default();
        let (mut add, calls) = counting_add();
        let records = scan_once(
            &cfg(vec![
                dir_cfg(&watch_a, &[".txt"]),
                dir_cfg(&watch_b, &[".txt"]),
            ]),
            &mut state,
            &mut add,
        );
        let renamed = records.iter().filter(|r| r.renamed_to.is_some()).count();
        assert_eq!(
            renamed, MAX_FILES_PER_SCAN,
            "exactly 100 processed ACROSS both dirs (per-scan, not per-dir)"
        );
        let capped = records
            .iter()
            .filter(|r| {
                r.error
                    .as_deref()
                    .map(|e| e.contains("scan cap"))
                    .unwrap_or(false)
            })
            .count();
        assert_eq!(
            capped, MAX_FILES_PER_SCAN,
            "the other 100 are named and kept"
        );
        assert_eq!(calls.lock().unwrap().len(), MAX_FILES_PER_SCAN);
        // subdirectories get NO record — silence, not per-scan noise
        assert!(
            records.iter().all(|r| !r.file.contains("subdir")),
            "a subdirectory is silently ignored: {records:?}"
        );
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    #[cfg(unix)]
    fn watched_spawn_loop_scans_and_stops_on_the_flag() {
        let (data, watch, engine) = engine_rig("spawn");
        std::fs::write(watch.join("spawned.a72list"), "https://host/spawned.zip\n").unwrap();
        let mut watcher = Watcher::load(&data);
        watcher.doc.config = cfg(vec![dir_cfg(&watch, &[])]);
        watcher.doc.config.interval_secs = 1;
        watcher.persist().unwrap();
        let watcher = Arc::new(watcher);
        let stop = Arc::new(AtomicBool::new(false));
        let handle = watcher.spawn(Arc::clone(&engine), Arc::clone(&stop));
        // the loop picks the file up within its first round
        let mut settled = false;
        for _ in 0..40 {
            let items = engine.lock().unwrap().list().len();
            if items == 1 && !watch.join("spawned.a72list").exists() {
                settled = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        assert!(
            settled,
            "the spawn loop imported the watched file within 10s"
        );
        stop.store(true, Ordering::SeqCst);
        handle
            .join()
            .expect("the loop exits promptly on the stop flag");
        std::fs::remove_dir_all(data).ok();
    }
}
