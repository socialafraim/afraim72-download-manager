//! v2.18.4 (audit item 13) — durable writes in one place.
//!
//! The persisted state that matters (downloads.json, settings.json, the bridge token)
//! is written through `write_atomic`: a temp file in the same directory, `sync_all` on
//! the data, a rename over the target, then a flush of the DIRECTORY entry on Unix.
//!
//! Why the directory flush matters: `rename` is atomic for readers, but the new name is
//! not durable until the directory itself is flushed. Without it a power cut can leave
//! the old file, a missing file, or — worse for a download list — a file that exists in
//! the journal but with zero length, which is exactly the "corrupt downloads.json" class
//! of failure the owner reported.
//!
//! Windows: `std::fs::File::open` on a directory fails, and the NTFS journal already
//! orders the rename against the data flush that happened before it, so the directory
//! flush is a Unix-only step here. That limitation is stated rather than hidden: on
//! Windows the guarantee is "data flushed before the rename", not "directory entry
//! flushed after it".

use std::fs;
use std::io::Write as _;
use std::path::Path;

/// Write `bytes` to `path` so a crash leaves either the old file or the new one — never
/// a half-written file and never an empty one.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("{} has no parent directory", path.display()))?;
    fs::create_dir_all(crate::paths::to_extended(parent))
        .map_err(|e| format!("create {}: {e}", parent.display()))?;
    // a per-process temp name: two writers must never share one temp file
    let tmp = path.with_file_name(format!(
        ".{}.tmp-{}",
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "a72".into()),
        std::process::id()
    ));
    {
        let io_tmp = crate::paths::to_extended(&tmp);
        let mut f =
            fs::File::create(&io_tmp).map_err(|e| format!("create {}: {e}", tmp.display()))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {}: {e}", tmp.display()))?;
        // the data must be on the device BEFORE the name points at it
        f.sync_all()
            .map_err(|e| format!("flush {}: {e}", tmp.display()))?;
    }
    // audit item 10: the OS gets the verbatim form when the path is long
    let io_tmp = crate::paths::to_extended(&tmp);
    let io_target = crate::paths::to_extended(path);
    if let Err(e) = fs::rename(&io_tmp, &io_target) {
        let _ = fs::remove_file(&io_tmp);
        return Err(format!("rename onto {}: {e}", path.display()));
    }
    sync_dir(parent)?;
    Ok(())
}

/// Flush the directory entry so the rename itself survives a power cut (Unix).
#[cfg(unix)]
pub(crate) fn sync_dir(dir: &Path) -> Result<(), String> {
    match fs::File::open(dir) {
        Ok(f) => f
            .sync_all()
            .map_err(|e| format!("flush directory {}: {e}", dir.display())),
        Err(e) => Err(format!("open directory {}: {e}", dir.display())),
    }
}

/// Windows has no directory flush through std; the NTFS journal orders the rename after
/// the data flush above (see the module comment — stated, not implied).
#[cfg(not(unix))]
pub(crate) fn sync_dir(_dir: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!(
            "a72-durable-{tag}-{}",
            std::process::id() as u64 * 31 + 11
        ));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_write_replaces_the_file_and_leaves_no_temp_behind() {
        let d = temp_dir("replace");
        let p = d.join("downloads.json");
        write_atomic(&p, b"[1]").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"[1]");
        write_atomic(&p, b"[1,2]").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"[1,2]");
        let leftovers: Vec<String> = fs::read_dir(&d)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "temp files left: {leftovers:?}");
        fs::remove_dir_all(d).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_write_leaves_the_previous_file_untouched() {
        let d = temp_dir("renamefail");
        let p = d.join("settings.json");
        write_atomic(&p, b"{\"a\":1}").unwrap();
        // a non-empty directory cannot be replaced by a file, so the rename fails
        let blocker = d.join("blocker");
        fs::create_dir_all(blocker.join("x")).unwrap();
        let err = write_atomic(&blocker, b"{\"a\":2}").unwrap_err();
        assert!(err.contains("rename"), "{err}");
        assert_eq!(
            fs::read(&p).unwrap(),
            b"{\"a\":1}",
            "the previous content must survive a failed write"
        );
        let leftovers: Vec<String> = fs::read_dir(&d)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "temp files left: {leftovers:?}");
        fs::remove_dir_all(d).ok();
    }

    /// audit item 10: a download folder deeper than MAX_PATH is writable. On Windows
    /// this only works because the path is handed to the OS in verbatim form (and the
    /// binaries carry the longPathAware manifest); before this it failed with
    /// "The filename or extension is too long".
    #[test]
    fn a_path_longer_than_max_path_is_writable() {
        let d = temp_dir("longpath");
        let mut p = d.clone();
        for i in 0..6 {
            p.push(format!("segment-{}-{i}", "a".repeat(40)));
        }
        p.push("file.bin");
        assert!(
            p.as_os_str().len() > 260,
            "the test path must exceed MAX_PATH: {}",
            p.display()
        );
        write_atomic(&p, b"ok").unwrap();
        assert_eq!(fs::read(crate::paths::to_extended(&p)).unwrap(), b"ok");
        fs::remove_dir_all(crate::paths::to_extended(&d)).ok();
    }
}
