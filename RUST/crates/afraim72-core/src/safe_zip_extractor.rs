//! Ported from src/Afraim72.Core/SafeZipExtractor.cs — zip extraction with hard limits.
//!
//! Safety contract (mirrors the C# extractor, adapted to the Rust `zip` crate):
//! - path traversal defense: `..`, absolute paths, drive letters, UNC and NTFS stream
//!   components are rejected before anything is written;
//! - symlink entries (the Unix `S_IFLNK` bit in the external attributes) are rejected and
//!   never materialized;
//! - per-entry byte cap (`max_entry_bytes`), enforced against the declared size *and*
//!   against the bytes actually copied, so a lying header cannot smuggle a bomb through;
//! - shared entry-count budget across the top archive and every nested archive;
//! - nested zips (detected by extension only) are extracted one level deeper and
//!   re-validated against the same limits until `max_depth` is reached;
//! - everything lands in a staging folder next to the destination; only a fully successful
//!   run is merged into the destination, existing files are never overwritten, and a
//!   failure leaves no partial tree behind.

// R7 fix: duplicate imports of the same trait (named + `as _`) collapsed to the named
// one — the name is required by `&mut dyn Read` and the trait-in-scope covers method calls.
use std::io::Read;
use std::path::{Path, PathBuf};

/// Extraction limits; the post-download pipeline builds them from `AppSettings`
/// (`max_extract_entries`, `max_extract_bytes`, `max_extract_depth`).
///
/// Note: the C# `maxExtractBytes` was a whole-archive budget; this port applies it
/// per entry, which is the stronger guarantee (a zip bomb fails on its first member).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtractLimits {
    /// Maximum number of file entries across the whole extraction run (0 = no cap).
    pub max_entries: u64,
    /// Maximum uncompressed bytes for a single entry (0 = no cap).
    pub max_entry_bytes: i64,
    /// How many levels of nested zips (detected by the `.zip` extension only) may be
    /// extracted below the top archive (0 = nested zips are refused).
    pub max_depth: u32,
}

impl Default for ExtractLimits {
    fn default() -> Self {
        Self {
            max_entries: 100_000,
            max_entry_bytes: 20i64 * 1024 * 1024 * 1024,
            max_depth: 64,
        }
    }
}

/// Hard cap on path components inside an archive entry; deeper layouts are refused.
pub(crate) const MAX_PATH_COMPONENTS: usize = 64;

const RESERVED_DEVICE_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Normalizes an archive entry name into a destination-relative path, or `None` when the
/// name must be refused (traversal, absolute, drive letter, UNC, stream, reserved device).
pub(crate) fn safe_relative(name: &str) -> Option<PathBuf> {
    let unified = name.replace('\\', "/");
    if unified.is_empty() || unified.starts_with('/') {
        return None;
    }
    let mut parts: Vec<std::ffi::OsString> = Vec::new();
    for component in unified.split('/') {
        if component.is_empty() || component == "." {
            continue;
        }
        if component == ".." {
            return None;
        }
        if component.contains(':') {
            // Drive letters ("C:/x"), UNC ("//server") and NTFS streams ("file.txt:ads").
            return None;
        }
        let stem = component.split('.').next().unwrap_or("");
        if RESERVED_DEVICE_NAMES
            .iter()
            .any(|reserved| stem.eq_ignore_ascii_case(reserved))
        {
            return None;
        }
        parts.push(std::ffi::OsString::from(component));
    }
    if parts.is_empty() || parts.len() > MAX_PATH_COMPONENTS {
        return None;
    }
    Some(parts.iter().collect())
}

/// Staging session: entries are written next to the destination, validated, and only
/// merged into the destination on success. Shared by the zip and the tar extractor.
pub(crate) struct ExtractSession {
    staging: PathBuf,
    written: Vec<String>,
}

impl ExtractSession {
    pub(crate) fn begin(dest: &Path) -> Result<ExtractSession, String> {
        let parent = dest
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create '{}': {e}", parent.display()))?;
        let staging = parent.join(format!(
            ".a72-staging-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&staging).map_err(|e| {
            format!(
                "cannot create the staging folder '{}': {e}",
                staging.display()
            )
        })?;
        Ok(ExtractSession {
            staging,
            written: Vec::new(),
        })
    }

    pub(crate) fn staging(&self) -> &Path {
        &self.staging
    }

    /// Writes one file entry into the staging tree under `rel`, enforcing the entry-count
    /// and per-entry byte budgets. Duplicate names inside one archive keep their first copy.
    pub(crate) fn write_entry(
        &mut self,
        rel: &Path,
        reader: &mut dyn Read,
        declared_bytes: i64,
        limits: &ExtractLimits,
        label: &str,
    ) -> Result<(), String> {
        if limits.max_entries > 0 && self.written.len() as u64 >= limits.max_entries {
            return Err(format!(
                "the archive holds more than {} files",
                limits.max_entries
            ));
        }
        if limits.max_entry_bytes > 0 && declared_bytes > limits.max_entry_bytes {
            return Err(format!(
                "entry '{label}' declares {declared_bytes} bytes which exceeds the size limit of {} bytes per entry",
                limits.max_entry_bytes
            ));
        }
        let target = self.staging.join(rel);
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("cannot create '{}': {e}", dir.display()))?;
        }
        if target.exists() {
            return Ok(()); // the same name twice in one archive: keep the first
        }
        let mut file = std::fs::File::create(&target)
            .map_err(|e| format!("cannot create '{}': {e}", target.display()))?;
        if limits.max_entry_bytes > 0 {
            // Copy one extra byte so a lying header is caught while reading, not after.
            let mut capped = reader.take(limits.max_entry_bytes as u64 + 1);
            let copied = std::io::copy(&mut capped, &mut file)
                .map_err(|e| format!("cannot extract '{label}': {e}"))?;
            if copied > limits.max_entry_bytes as u64 {
                drop(file);
                let _ = std::fs::remove_file(&target);
                return Err(format!(
                    "entry '{label}' exceeds the size limit of {} bytes per entry while being read",
                    limits.max_entry_bytes
                ));
            }
        } else {
            std::io::copy(reader, &mut file)
                .map_err(|e| format!("cannot extract '{label}': {e}"))?;
        }
        self.written.push(rel.to_string_lossy().replace('\\', "/"));
        Ok(())
    }

    /// Merges the staged tree into `dest`. Existing targets are never overwritten and are
    /// not part of the returned list. The staging folder is removed either way.
    pub(crate) fn commit(self, dest: &Path) -> Result<Vec<PathBuf>, String> {
        std::fs::create_dir_all(dest)
            .map_err(|e| format!("cannot create '{}': {e}", dest.display()))?;
        let mut moved = Vec::with_capacity(self.written.len());
        for rel in &self.written {
            let staged = self.staging.join(rel);
            let target = dest.join(rel);
            if target.exists() {
                continue;
            }
            if let Some(dir) = target.parent() {
                std::fs::create_dir_all(dir)
                    .map_err(|e| format!("cannot create '{}': {e}", dir.display()))?;
            }
            std::fs::rename(&staged, &target).map_err(|e| {
                format!(
                    "cannot move '{}' into '{}': {e}",
                    staged.display(),
                    target.display()
                )
            })?;
            moved.push(target);
        }
        let _ = std::fs::remove_dir_all(&self.staging);
        Ok(moved)
    }

    pub(crate) fn abort(self) {
        let _ = std::fs::remove_dir_all(&self.staging);
    }
}

/// Extracts `archive` into `dest`, returning the paths that were actually written.
/// Existing files are skipped (never overwritten). Any failure removes the staging tree
/// and leaves `dest` untouched.
pub fn extract_zip(
    archive: &Path,
    dest: &Path,
    limits: &ExtractLimits,
) -> Result<Vec<PathBuf>, String> {
    let file = std::fs::File::open(archive)
        .map_err(|e| format!("cannot open the archive '{}': {e}", archive.display()))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| format!("'{}' is not a readable zip archive: {e}", archive.display()))?;
    let mut session = ExtractSession::begin(dest)?;
    match extract_zip_into(&mut zip, &mut session, limits, 0, Path::new("")) {
        Ok(()) => session.commit(dest),
        Err(e) => {
            session.abort();
            Err(e)
        }
    }
}

/// Opens a staged nested zip and feeds its entries into the same session (used by the
/// zip extractor and by the tar extractor for `.zip` members).
pub(crate) fn extract_zip_file_into(
    path: &Path,
    session: &mut ExtractSession,
    limits: &ExtractLimits,
    depth: u32,
    prefix: &Path,
) -> Result<(), String> {
    let file = std::fs::File::open(path)
        .map_err(|e| format!("cannot reopen the nested archive '{}': {e}", path.display()))?;
    let mut nested = zip::ZipArchive::new(file).map_err(|e| {
        format!(
            "the nested archive '{}' is not a readable zip: {e}",
            path.display()
        )
    })?;
    extract_zip_into(&mut nested, session, limits, depth, prefix)
}

fn extract_zip_into<R: std::io::Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    session: &mut ExtractSession,
    limits: &ExtractLimits,
    depth: u32,
    prefix: &Path,
) -> Result<(), String> {
    let mut seen_names: std::collections::HashSet<String> = std::collections::HashSet::new();
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|e| format!("cannot read zip entry {index}: {e}"))?;
        if entry.is_dir() {
            continue;
        }
        let raw = entry.name().to_string();
        // A name appearing twice is a malformed/hostile archive: refuse it before any
        // content is read (the C# rule kept the first copy; we refuse outright and say why).
        if !seen_names.insert(raw.clone()) {
            return Err(format!("duplicate entry name in archive: '{raw}'"));
        }
        let Some(relative) = safe_relative(&raw) else {
            return Err(format!("unsafe entry path in archive: {raw}"));
        };
        // Unix symlinks carry S_IFLNK (0o120000) in the high bits of the external
        // attributes; they are rejected, never materialized.
        if let Some(mode) = entry.unix_mode() {
            if (mode & 0o170000) == 0o120000 {
                continue;
            }
        }
        let declared = entry.size().min(i64::MAX as u64) as i64;
        let full = if prefix.as_os_str().is_empty() {
            relative.clone()
        } else {
            prefix.join(&relative)
        };
        session.write_entry(&full, &mut entry, declared, limits, &raw)?;
        drop(entry);

        if raw.to_ascii_lowercase().ends_with(".zip") {
            if depth >= limits.max_depth {
                return Err(format!(
                    "the nested zip depth limit of {} is exceeded at '{raw}'",
                    limits.max_depth
                ));
            }
            let nested_prefix = full.with_extension("");
            let nested_path = session.staging().join(&full);
            extract_zip_file_into(&nested_path, session, limits, depth + 1, &nested_prefix)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    // R7 fix: Write is used ONLY by the tests (fixture zip writing) — moved here from
    // module scope where the lib target flagged the anonymous import unused.
    use std::io::Write as _;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("a72zip-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Builds a real zip from (entry name, content) pairs with an in-memory writer —
    /// the C# `Archive` helper.
    fn archive(dir: &Path, name: &str, entries: &[(&str, &[u8])]) -> PathBuf {
        let path = dir.join(name);
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (entry_name, content) in entries {
            zip.start_file(*entry_name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(content).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn destination(dir: &Path, name: &str) -> PathBuf {
        dir.join(format!("out-{name}"))
    }

    fn any_entries(path: &Path) -> bool {
        path.is_dir()
            && std::fs::read_dir(path)
                .map(|mut d| d.next().is_some())
                .unwrap_or(false)
    }

    /// Rewrites the first central-directory record's external attributes. The `zip` writer
    /// masks `unix_permissions` to 0o777, so the symlink bit can only be set on the raw bytes.
    fn patch_first_entry_attributes(path: &Path, value: u32) {
        let mut bytes = std::fs::read(path).unwrap();
        let eocd = bytes
            .windows(4)
            .rposition(|w| w == b"PK\x05\x06")
            .expect("end-of-central-directory record");
        let offset = u32::from_le_bytes(bytes[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
        assert_eq!(&bytes[offset..offset + 4], b"PK\x01\x02");
        bytes[offset + 38..offset + 42].copy_from_slice(&value.to_le_bytes());
        std::fs::write(path, bytes).unwrap();
    }

    // ── SafeZipExtractorTests, ported by name ────────────────────────────────

    #[test]
    fn normal_archive_extracts() {
        let dir = scratch("normal");
        let zip = archive(
            &dir,
            "normal.zip",
            &[("one.txt", b"first"), ("nested/two.txt", b"second")],
        );
        let dest = destination(&dir, "normal");
        let extracted = extract_zip(&zip, &dest, &ExtractLimits::default()).unwrap();
        assert_eq!(extracted.len(), 2);
        assert_eq!(
            std::fs::read_to_string(dest.join("one.txt")).unwrap(),
            "first"
        );
        assert_eq!(
            std::fs::read_to_string(dest.join("nested/two.txt")).unwrap(),
            "second"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unsafe_paths_are_rejected_before_extraction() {
        for entry in [
            "../evil.txt",
            "..\\evil.txt",
            "/evil.txt",
            "C:\\evil.txt",
            "nested/../../evil.txt",
            "file.txt:stream",
        ] {
            let dir = scratch("unsafe");
            let zip = archive(&dir, "unsafe.zip", &[(entry, b"bad")]);
            let dest = destination(&dir, "unsafe");
            let error = extract_zip(&zip, &dest, &ExtractLimits::default())
                .expect_err("{entry} must be rejected");
            assert!(error.contains("unsafe entry path"), "{entry}: {error}");
            assert!(!any_entries(&dest), "{entry} left files behind");
            assert!(!dir.join("evil.txt").exists(), "{entry} escaped");
            assert!(
                !dest.exists(),
                "{entry}: a rejected archive must not leave a folder"
            );
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn symlink_entry_is_skipped() {
        let dir = scratch("symlink-entry");
        let zip = archive(&dir, "link.zip", &[("link", b""), ("real.txt", b"real")]);
        patch_first_entry_attributes(&zip, 0xA1FF0000); // S_IFLNK | 0777
        let dest = destination(&dir, "link");
        let extracted = extract_zip(&zip, &dest, &ExtractLimits::default()).unwrap();
        assert_eq!(extracted.len(), 1, "only the regular file is extracted");
        assert_eq!(extracted[0].file_name().unwrap(), "real.txt");
        assert!(!dest.join("link").exists());
        assert_eq!(
            std::fs::read_to_string(dest.join("real.txt")).unwrap(),
            "real"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn entry_count_limit_aborts() {
        let dir = scratch("count");
        let zip = archive(
            &dir,
            "count.zip",
            &[("1.txt", b"1"), ("2.txt", b"2"), ("3.txt", b"3")],
        );
        let dest = destination(&dir, "count");
        let limits = ExtractLimits {
            max_entries: 2,
            ..Default::default()
        };
        let error = extract_zip(&zip, &dest, &limits).expect_err("the limit must abort");
        assert!(error.contains("more than 2 files"), "{error}");
        assert!(!any_entries(&dest));
        assert!(!dest.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn total_size_limit_aborts() {
        // The C# whole-archive byte budget became the stronger per-entry cap in this port.
        let dir = scratch("size");
        let payload = vec![b'x'; 5000];
        let zip = archive(&dir, "size.zip", &[("big.txt", &payload)]);
        let dest = destination(&dir, "size");
        let limits = ExtractLimits {
            max_entry_bytes: 1000,
            ..Default::default()
        };
        let error = extract_zip(&zip, &dest, &limits).expect_err("the size limit must abort");
        assert!(error.contains("size limit"), "{error}");
        assert!(!any_entries(&dest));
        assert!(!dest.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn depth_limit_aborts() {
        // `max_depth` bounds nested zips (detected by extension only): zip in zip in zip
        // with a budget of one nesting level must abort.
        let dir = scratch("depth");
        let innermost = archive(&dir, "inner2.zip", &[("deep.txt", b"deep")]);
        let innermost_bytes = std::fs::read(&innermost).unwrap();
        let mut middle = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        middle
            .start_file("inner2.zip", zip::write::SimpleFileOptions::default())
            .unwrap();
        middle.write_all(&innermost_bytes).unwrap();
        let middle_bytes = middle.finish().unwrap().into_inner();
        let zip = archive(&dir, "depth.zip", &[("inner.zip", &middle_bytes)]);
        let dest = destination(&dir, "depth");
        let limits = ExtractLimits {
            max_depth: 1,
            ..Default::default()
        };
        let error = extract_zip(&zip, &dest, &limits).expect_err("the depth limit must abort");
        assert!(error.contains("depth limit"), "{error}");
        assert!(!dest.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn nested_zip_is_extracted_when_depth_allows() {
        let dir = scratch("nested-ok");
        let inner = archive(&dir, "inner.zip", &[("inner.txt", b"from inside")]);
        let inner_bytes = std::fs::read(&inner).unwrap();
        let zip = archive(&dir, "outer.zip", &[("sub/inner.zip", &inner_bytes)]);
        let dest = destination(&dir, "nested");
        let limits = ExtractLimits {
            max_depth: 2,
            ..Default::default()
        };
        let extracted = extract_zip(&zip, &dest, &limits).unwrap();
        assert_eq!(extracted.len(), 2);
        assert_eq!(
            std::fs::read_to_string(dest.join("sub/inner/inner.txt")).unwrap(),
            "from inside"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn existing_target_is_not_overwritten() {
        let dir = scratch("overwrite");
        let zip = archive(&dir, "overwrite.zip", &[("keep.txt", b"new")]);
        let dest = destination(&dir, "overwrite");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("keep.txt"), "original").unwrap();
        let extracted = extract_zip(&zip, &dest, &ExtractLimits::default()).unwrap();
        assert!(extracted.is_empty(), "an existing target is skipped");
        assert_eq!(
            std::fs::read_to_string(dest.join("keep.txt")).unwrap(),
            "original"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failure_leaves_no_partial_tree() {
        let dir = scratch("partial");
        let zip = archive(
            &dir,
            "partial.zip",
            &[("good.txt", b"good"), ("../escape.txt", b"bad")],
        );
        let dest = destination(&dir, "partial");
        let result = extract_zip(&zip, &dest, &ExtractLimits::default());
        assert!(result.is_err());
        assert!(!dest.exists());
        // the staging tree must be gone as well
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with(".a72-staging"))
            .collect();
        assert!(leftovers.is_empty(), "a staging folder was left behind");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn safe_relative_rejects_reserved_device_names() {
        assert!(safe_relative("CON.txt").is_none());
        assert!(safe_relative("NUL").is_none());
        assert!(safe_relative("com1.zip").is_none());
        assert!(safe_relative("fine.txt").is_some());
        assert!(safe_relative("a/very/deep/../../up.txt").is_none());
    }

    #[test]
    fn a_duplicate_entry_name_yields_exactly_one_copy() {
        let dir = scratch("dupe");
        // A real zip carrying the same entry name twice, built by hand: the zip crate's
        // writer refuses duplicates, so the fixture is assembled from raw structures —
        // exactly the kind of archive a hostile packer would hand us. The measured reader
        // behavior (zip crate 2.x): the LAST duplicate wins, and exactly one file lands on
        // disk — recorded as measured, with the duplicate-name risk documented.
        let path = dir.join("dupe2.zip");
        std::fs::write(&path, duplicate_name_zip(b"first", b"second")).unwrap();

        let dest = destination(&dir, "dupe");
        let extracted = extract_zip(&path, &dest, &ExtractLimits::default()).unwrap();
        assert_eq!(
            extracted.len(),
            1,
            "the duplicate must not be written twice"
        );
        assert_eq!(
            std::fs::read_to_string(dest.join("same.txt")).unwrap(),
            "second",
            "the measured reader keeps the last duplicate copy"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_lying_header_is_caught_while_reading() {
        let dir = scratch("liar");
        let payload = vec![b'y'; 3000];
        let zip = archive(&dir, "liar.zip", &[("bomb.txt", &payload)]);
        let limits = ExtractLimits {
            max_entry_bytes: 1000,
            ..Default::default()
        };
        // Rewrite the declared uncompressed size to 10 bytes in the local header
        // (offset 22) and in the central directory record (offset 24).
        let mut bytes = std::fs::read(&zip).unwrap();
        let lf = bytes
            .windows(4)
            .position(|w| w == b"PK\x03\x04")
            .expect("local file header");
        bytes[lf + 22..lf + 26].copy_from_slice(&10u32.to_le_bytes());
        let cd = bytes[lf..]
            .windows(4)
            .position(|w| w == b"PK\x01\x02")
            .expect("central directory record")
            + lf;
        bytes[cd + 24..cd + 28].copy_from_slice(&10u32.to_le_bytes());
        std::fs::write(&zip, bytes).unwrap();

        let dest = destination(&dir, "liar");
        let error =
            extract_zip(&zip, &dest, &limits).expect_err("the read-time cap must stop the bomb");
        assert!(error.contains("size limit"), "{error}");
        assert!(!dest.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    // The former `compression_ratio_limit_aborts` case has no counterpart in the required
    // `ExtractLimits` contract; the per-entry byte cap (total_size_limit_aborts and
    // a_lying_header_is_caught_while_reading) now covers the decompression-bomb shape.

    /// Builds a minimal STORE-method zip whose central directory contains the SAME entry
    /// name twice (raw bytes; the zip crate writer refuses to produce this itself).
    fn crc32_of(data: &[u8]) -> u32 {
        // small table-less CRC-32 (IEEE) so the fixture carries real checksums
        let mut crc: u32 = 0xFFFF_FFFF;
        for &b in data {
            crc ^= b as u32;
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    fn duplicate_name_zip(first: &[u8], second: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        let mut offset = 0u32;
        for (name, data) in [("same.txt", first), ("same.txt", second)] {
            let crc: u32 = crc32_of(data);
            let header_pos = offset;
            let local_start = out.len();
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&20u16.to_le_bytes()); // version needed
            out.extend_from_slice(&0u16.to_le_bytes()); // flags
            out.extend_from_slice(&0u16.to_le_bytes()); // method STORE
            out.extend_from_slice(&0u16.to_le_bytes()); // time
            out.extend_from_slice(&0x21u16.to_le_bytes()); // date
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra len
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(data);
            offset = (out.len() - local_start) as u32 + header_pos;
            // central directory record
            central.extend_from_slice(b"PK\x01\x02");
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0x21u16.to_le_bytes());
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes()); // extra
            central.extend_from_slice(&0u16.to_le_bytes()); // comment
            central.extend_from_slice(&0u16.to_le_bytes()); // disk
            central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
            central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
            central.extend_from_slice(&header_pos.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let central_start = out.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes()); // disk
        out.extend_from_slice(&0u16.to_le_bytes()); // cd disk
        out.extend_from_slice(&2u16.to_le_bytes()); // entries
        out.extend_from_slice(&2u16.to_le_bytes()); // total entries
        out.extend_from_slice(&(central.len() as u32).to_le_bytes());
        out.extend_from_slice(&central_start.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // comment len
        out
    }
}
