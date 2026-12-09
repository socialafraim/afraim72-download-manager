//! watched — watched-folders scanner (D14 + O-3): .a72list drops are imported
//! into the engine; any other watched extension (.txt by default) carries one
//! URL per line. Consumed files are renamed to "<name>.imported" — visible,
//! truthful, never re-processed. Import failures leave the original in place
//! and are named in the scan report.

use crate::engine::Engine;
use crate::httpdl::DownloadOptions;
use crate::settings::Settings;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What one scan pass actually did — every number measured, never estimated.
#[derive(Debug, Default)]
pub struct ScanReport {
    /// Files picked up (matched extensions), in scan order.
    pub scanned: Vec<String>,
    /// .a72list drops successfully imported AND consumed (renamed).
    pub imported_lists: usize,
    /// URLs added from .txt-style drops (files fully processed + renamed).
    pub imported_urls: usize,
    /// Named failures: missing folders, unreadable files, bad list documents,
    /// per-line URL errors (with line numbers), rename failures.
    pub errors: Vec<String>,
}

/// Pure listing helper: files directly inside `path` (non-recursive) whose
/// extension matches one of `exts` case-insensitively. A missing directory
/// yields an empty vec — the scanner reports that gap by name; callers that
/// only want "what is there" get silence, not an error.
pub fn scan_dir_readonly(path: &Path, exts: &[String]) -> Vec<PathBuf> {
    let wanted: Vec<String> = exts
        .iter()
        .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
        .filter(|e| !e.is_empty())
        .collect();
    let Ok(entries) = std::fs::read_dir(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Some(ext) = p.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if wanted.iter().any(|w| ext.eq_ignore_ascii_case(w)) {
            out.push(p);
        }
    }
    out.sort(); // deterministic scan order (import order is observable)
    out
}

/// One scan pass over every configured watched folder. Per folder:
/// - missing dir → named error entry, skipped;
/// - .a72list file → engine.import_a72list(text, false); success renames the
///   file to "<name>.imported" and counts as one imported list;
/// - any other watched extension (.txt by default) → one URL per line:
///   blanks skipped, only http:// or https:// accepted (invalid lines are
///   named errors with their line number); after ALL lines are processed the
///   file is renamed to "<name>.imported" and the added-URL count grows.
///
/// A failed import or a failed rename leaves the original file in place —
/// never re-processed is achieved by the rename, not by bookkeeping.
pub fn scan(engine: &Arc<Engine>, settings: &Settings) -> ScanReport {
    let mut report = ScanReport::default();
    for cfg in &settings.watched_folders {
        let dir = PathBuf::from(&cfg.path);
        if !dir.is_dir() {
            report
                .errors
                .push(format!("watched folder missing: {}", cfg.path));
            continue;
        }
        for f in scan_dir_readonly(&dir, &cfg.exts) {
            let display = f.display().to_string();
            report.scanned.push(display.clone());
            let ext = f
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let text = match std::fs::read_to_string(&f) {
                Ok(t) => t,
                Err(e) => {
                    report.errors.push(format!("{display}: read failed: {e}"));
                    continue;
                }
            };
            if ext == "a72list" {
                match engine.import_a72list(&text, false) {
                    Ok((_imported, _merged)) => match mark_imported(&f) {
                        Ok(()) => report.imported_lists += 1,
                        Err(e) => report
                            .errors
                            .push(format!("{display}: imported but rename failed: {e}")),
                    },
                    Err(e) => report.errors.push(format!("{display}: {e}")),
                }
            } else {
                // URL-list semantics for every non-.a72list watched extension
                // (.txt by default): process ALL lines, then consume the file.
                let mut added = 0usize;
                for (i, raw) in text.lines().enumerate() {
                    let line = raw.trim();
                    if line.is_empty() {
                        continue;
                    }
                    if line.starts_with("http://") || line.starts_with("https://") {
                        // No explicit speed stamp here (reviewer debt): the
                        // engine stamps the effective limit onto every add
                        // from its own settings snapshot — the single source.
                        engine.add(
                            line.to_string(),
                            None,
                            "main".into(),
                            DownloadOptions::default(),
                        );
                        added += 1;
                    } else {
                        report.errors.push(format!(
                            "{display}: line {}: not an http(s) URL ({line})",
                            i + 1
                        ));
                    }
                }
                match mark_imported(&f) {
                    Ok(()) => report.imported_urls += added,
                    Err(e) => report.errors.push(format!("{display}: rename failed: {e}")),
                }
            }
        }
    }
    // Log real events only: an empty scan is not an event.
    if report.imported_lists > 0 || report.imported_urls > 0 || !report.errors.is_empty() {
        engine.log(
            "sys",
            &format!(
                "watched scan: {} lists imported, {} urls added, {} errors",
                report.imported_lists,
                report.imported_urls,
                report.errors.len()
            ),
        );
    }
    report
}

/// Consume a processed drop: rename to "<name>.imported" (visible, truthful,
/// never re-processed). The rename is deliberately the LAST step — a failed
/// import always leaves the original in place for the next scan.
/// Never clobbers an existing "<name>.imported" (Linux rename would silently
/// overwrite it; Windows rename would then fail on EVERY scan): numbered
/// fallback "<name> (i).imported" — the httpdl::never_overwrite pattern.
fn mark_imported(f: &Path) -> std::io::Result<()> {
    let base = f.as_os_str().to_os_string();
    let first = pushed(&base, ".imported");
    let target = if first.exists() {
        let mut i = 1u32;
        loop {
            let cand = pushed(&base, &format!(" ({i}).imported"));
            if !cand.exists() {
                break cand;
            }
            if i >= 1000 {
                // Practically unreachable; still honest — a wall-clock name.
                let unix = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                break pushed(&base, &format!("-{unix}.imported"));
            }
            i += 1;
        }
    } else {
        first
    };
    std::fs::rename(f, target)
}

fn pushed(base: &std::ffi::OsString, suffix: &str) -> PathBuf {
    let mut s = base.clone();
    s.push(suffix);
    PathBuf::from(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exts(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn scan_dir_readonly_matches_extensions_case_insensitive() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("drop.a72list"), "{}").unwrap();
        std::fs::write(dir.path().join("links.txt"), "http://x/1").unwrap();
        std::fs::write(dir.path().join("UPPER.TXT"), "http://x/2").unwrap();
        std::fs::write(dir.path().join("skip.zip"), "nope").unwrap();
        std::fs::write(dir.path().join("noext"), "nope").unwrap();
        std::fs::create_dir(dir.path().join("subdir.a72list")).unwrap();
        let found = scan_dir_readonly(dir.path(), &exts(&[".a72list", ".txt"]));
        let names: Vec<String> = found
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec!["UPPER.TXT", "drop.a72list", "links.txt"],
            "extension match is case-insensitive; dirs and other exts skipped; sorted order"
        );
    }

    #[test]
    fn scan_dir_readonly_missing_dir_is_empty_not_panic() {
        let found = scan_dir_readonly(Path::new("/definitely/not/here"), &exts(&[".txt"]));
        assert!(found.is_empty(), "missing dir → empty listing");
    }

    #[test]
    fn imported_rename_never_clobbers_a_previous_drop() {
        let dir = tempfile::tempdir().unwrap();
        let drops = dir.path().join("drops");
        std::fs::create_dir_all(&drops).unwrap();
        let rec = crate::listio::A72Record {
            id: "d-8001".into(),
            url: "https://example.org/x.iso".into(),
            name: "x.iso".into(),
            category: None,
            tags: vec![],
            queue: "main".into(),
            state: "done".into(),
            bytes_total: 1,
            bytes_done: 1,
            dest: None,
            sha256: None,
        };
        let doc = crate::listio::export(&[rec]).unwrap();
        // A stale consumed drop from a previous run sits in the way.
        std::fs::write(drops.join("sync.a72list.imported"), "previous run").unwrap();
        std::fs::write(drops.join("sync.a72list"), &doc).unwrap();

        let engine = std::sync::Arc::new(crate::engine::Engine::new(dir.path().join("dl")));
        let settings = crate::settings::Settings {
            watched_folders: vec![crate::settings::WatchedFolderCfg {
                path: drops.display().to_string(),
                exts: crate::settings::default_watch_exts(),
            }],
            ..Default::default()
        };
        let report = scan(&engine, &settings);
        assert_eq!(report.imported_lists, 1);
        // The stale .imported survived UNTOUCHED (no clobber, no Windows-style
        // permanent rename failure); the fresh drop landed on the numbered
        // variant — httpdl::never_overwrite pattern.
        assert_eq!(
            std::fs::read_to_string(drops.join("sync.a72list.imported")).unwrap(),
            "previous run"
        );
        assert!(drops.join("sync.a72list (1).imported").exists());
        assert!(!drops.join("sync.a72list").exists(), "original consumed");
    }
}
