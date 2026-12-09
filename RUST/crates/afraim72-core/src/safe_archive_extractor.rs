//! Ported from src/Afraim72.Core/SafeArchiveExtractor.cs — tar / tar.gz / tgz extraction
//! with the same safety contract as the zip extractor.
//!
//! Claimed containers: `.zip` (delegated to `safe_zip_extractor`), `.tar`, `.tar.gz`,
//! `.tgz`, and plain single-file `.gz`. `.tar.bz2` / `.bz2` are refused with an explicit
//! "bz2 support not built" error — the workspace dependency set has no bzip2 crate, and an
//! honest refusal beats a garbage extraction. Everything else is refused as unsupported.

/// Re-exported so callers deal with one limit type across both extractors.
pub use crate::safe_zip_extractor::ExtractLimits;
use crate::safe_zip_extractor::{extract_zip_file_into, safe_relative, ExtractSession};
// R7 fix: the original had a duplicate (named `Read` + `Read as _`) — rustc flagged the
// first as a redundant duplicate import. One named import provides BOTH the `Read` name
// (used by `Box<dyn Read>` / `R: Read`) and the trait-in-scope for method calls.
use std::io::Read;
use std::path::{Path, PathBuf};

/// True when this module (including the zip delegation) claims the file.
pub fn handles(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    ["zip", "tar", "tar.gz", "tgz", "gz", "tar.bz2", "bz2"]
        .iter()
        .any(|ext| name.ends_with(ext))
}

/// The extraction target name for an archive name: strips every archive suffix
/// ("data.zip" -> "data", "bundle.tar.gz" -> "bundle", "notes.txt.gz" -> "notes.txt").
pub fn archive_stem(name: &str) -> String {
    let mut stem = name.to_string();
    loop {
        let lower = stem.to_ascii_lowercase();
        if lower.ends_with(".tar.gz") {
            stem.truncate(stem.len() - ".gz".len()); // keep ".tar" for the next pass
        } else if lower.ends_with(".tar.bz2") {
            stem.truncate(stem.len() - ".bz2".len());
        } else if lower.ends_with(".tgz")
            || lower.ends_with(".tar")
            || lower.ends_with(".zip")
            || lower.ends_with(".bz2")
        {
            stem.truncate(stem.len() - 4);
        } else if lower.ends_with(".gz") {
            stem.truncate(stem.len() - 3);
        } else {
            break;
        }
    }
    stem
}

/// The output file name for a single-file gzip: `output_name("notes.txt.gz") == "notes.txt"`.
pub fn output_name(path: &str) -> Option<String> {
    let stem = archive_stem(path);
    if stem.is_empty() || stem == path {
        return None;
    }
    Some(stem)
}

/// The unified entry point kept from the C# extractor: dispatches by extension.
/// For tree archives `dest` is the destination folder; for a plain `.gz` file `dest`
/// is the output file path.
pub fn extract(
    archive: &Path,
    dest: &Path,
    limits: &ExtractLimits,
) -> Result<Vec<PathBuf>, String> {
    let name = archive
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if name.ends_with(".zip") {
        return crate::safe_zip_extractor::extract_zip(archive, dest, limits);
    }
    if name.ends_with(".tar") || name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        return extract_tar(archive, dest, limits);
    }
    if name.ends_with(".tar.bz2") || name.ends_with(".bz2") {
        return Err(
            "bz2 support not built: .tar.bz2/.bz2 archives cannot be extracted by this port"
                .to_string(),
        );
    }
    if name.ends_with(".gz") {
        return gunzip_single_file(archive, dest, limits);
    }
    Err(format!(
        "unsupported archive type: {}",
        archive
            .extension()
            .map(|e| e.to_string_lossy())
            .unwrap_or_else(|| archive.to_string_lossy())
    ))
}

fn extract_tar(
    archive: &Path,
    dest: &Path,
    limits: &ExtractLimits,
) -> Result<Vec<PathBuf>, String> {
    let file = std::fs::File::open(archive)
        .map_err(|e| format!("cannot open the archive '{}': {e}", archive.display()))?;
    let name = archive
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    // flate2 covers gzip; there is deliberately no bzip2 branch here (no bzip2 crate).
    let source: Box<dyn Read> = if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        Box::new(flate2::read::GzDecoder::new(file))
    } else {
        Box::new(file)
    };
    let mut tar = tar::Archive::new(source);
    let mut session = ExtractSession::begin(dest)?;
    let result = extract_tar_into(&mut tar, &mut session, limits, 0, Path::new(""));
    match result {
        Ok(()) => session.commit(dest),
        Err(e) => {
            session.abort();
            Err(e)
        }
    }
}

fn extract_tar_into<R: Read>(
    tar: &mut tar::Archive<R>,
    session: &mut ExtractSession,
    limits: &ExtractLimits,
    depth: u32,
    prefix: &Path,
) -> Result<(), String> {
    let entries = tar
        .entries()
        .map_err(|e| format!("the archive is not a readable tar: {e}"))?;
    for entry in entries {
        let mut entry = entry.map_err(|e| format!("bad tar entry: {e}"))?;
        let raw_name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        if raw_name.ends_with('/') || entry.header().entry_type().is_dir() {
            continue;
        }
        // Only real files are materialized: links, device nodes, FIFOs and PAX/GNU
        // metadata records are skipped, never written (the C# reader's rule).
        let kind = entry.header().entry_type();
        if !matches!(kind, tar::EntryType::Regular | tar::EntryType::Continuous) {
            continue;
        }
        let name = raw_name.replace('\\', "/");
        let Some(relative) = safe_relative(&name) else {
            return Err(format!("unsafe entry path: {name}"));
        };
        let full = if prefix.as_os_str().is_empty() {
            relative.clone()
        } else {
            prefix.join(&relative)
        };
        let declared = entry.size().min(i64::MAX as u64) as i64;
        session.write_entry(&full, &mut entry, declared, limits, &name)?;
        drop(entry);

        if name.to_ascii_lowercase().ends_with(".zip") {
            if depth >= limits.max_depth {
                return Err(format!(
                    "the nested zip depth limit of {} is exceeded at '{name}'",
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

fn gunzip_single_file(
    archive: &Path,
    dest: &Path,
    limits: &ExtractLimits,
) -> Result<Vec<PathBuf>, String> {
    let file = std::fs::File::open(archive)
        .map_err(|e| format!("cannot open the archive '{}': {e}", archive.display()))?;
    let mut decoder = flate2::read::GzDecoder::new(file);
    if dest.exists() {
        return Ok(Vec::new()); // never overwrite, matching the tree extractor
    }
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create '{}': {e}", dir.display()))?;
    }
    let mut out = std::fs::File::create(dest)
        .map_err(|e| format!("cannot create '{}': {e}", dest.display()))?;
    if limits.max_entry_bytes > 0 {
        let mut capped = (&mut decoder).take(limits.max_entry_bytes as u64 + 1);
        let copied = std::io::copy(&mut capped, &mut out)
            .map_err(|e| format!("cannot decompress '{}': {e}", archive.display()))?;
        if copied > limits.max_entry_bytes as u64 {
            drop(out);
            let _ = std::fs::remove_file(dest);
            return Err(format!(
                "entry '{}' exceeds the size limit of {} bytes per entry while being read",
                archive.display(),
                limits.max_entry_bytes
            ));
        }
    } else {
        std::io::copy(&mut decoder, &mut out)
            .map_err(|e| format!("cannot decompress '{}': {e}", archive.display()))?;
    }
    Ok(vec![dest.to_path_buf()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("a72arc-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_octal(header: &mut [u8], offset: usize, length: usize, value: u64) {
        let text = format!("{:0width$o}\0", value, width = length - 1);
        header[offset..offset + length].copy_from_slice(text.as_bytes());
    }

    /// One TAR member with a caller-controlled name and typeflag, so the tests can feed the
    /// traversal and symlink shapes a writer would sanitize. Mirrors the C# `RawTar` helper.
    fn raw_tar(name: &str, data: &[u8], typeflag: u8) -> Vec<u8> {
        let mut header = [0u8; 512];
        header[..name.len()].copy_from_slice(name.as_bytes());
        write_octal(&mut header, 100, 8, 0o644);
        write_octal(&mut header, 108, 8, 0);
        write_octal(&mut header, 116, 8, 0);
        write_octal(
            &mut header,
            124,
            12,
            if typeflag == b'2' {
                0
            } else {
                data.len() as u64
            },
        );
        write_octal(&mut header, 136, 12, 1_700_000_000);
        header[156] = typeflag;
        if typeflag == b'2' {
            header[157..157 + data.len()].copy_from_slice(data); // the link target
        }
        header[257..262].copy_from_slice(b"ustar");
        header[263] = b'0';
        header[264] = b'0';
        header[148..156].fill(b' ');
        let sum: u64 = header.iter().map(|b| *b as u64).sum();
        let checksum = format!("{sum:06o}\0 ");
        header[148..156].copy_from_slice(checksum.as_bytes());

        let mut out = header.to_vec();
        if typeflag != b'2' {
            out.extend_from_slice(data);
            let padding = (512 - data.len() % 512) % 512;
            out.extend(std::iter::repeat_n(0u8, padding));
        }
        out
    }

    fn write_archive(path: &Path, name: &str, data: &[u8]) {
        let lower = path.to_string_lossy().to_ascii_lowercase();
        if lower.ends_with(".zip") {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data).unwrap();
            std::fs::write(path, zip.finish().unwrap().into_inner()).unwrap();
            return;
        }
        let tar = raw_tar(name, data, b'0');
        if lower.ends_with(".gz") || lower.ends_with(".tgz") {
            let file = std::fs::File::create(path).unwrap();
            let mut gz = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
            gz.write_all(&tar).unwrap();
            drop(gz.finish().unwrap());
        } else {
            std::fs::write(path, tar).unwrap();
        }
    }

    // ── ArchiveExtractionTests, ported by name ────────────────────────────────

    #[test]
    fn every_supported_container_extracts_next_to_the_archive() {
        let dir = scratch("containers");
        for extension in [".zip", ".tar", ".tar.gz", ".tgz"] {
            let archive = dir.join(format!("bundle{extension}"));
            write_archive(&archive, "inside.txt", b"hello-archive");
            assert!(handles(&archive), "{extension} must be claimed");
            let destination = dir.join("bundle");
            let _ = std::fs::remove_dir_all(&destination);
            let extracted = extract(&archive, &destination, &ExtractLimits::default())
                .unwrap_or_else(|e| panic!("{extension}: {e}"));
            assert_eq!(extracted.len(), 1, "{extension}");
            assert_eq!(
                std::fs::read_to_string(destination.join("inside.txt")).unwrap(),
                "hello-archive",
                "{extension}"
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn single_file_gz_becomes_the_file_without_the_suffix() {
        let dir = scratch("gzip");
        let archive = dir.join("notes.txt.gz");
        let payload = b"plain gzip payload";
        {
            let file = std::fs::File::create(&archive).unwrap();
            let mut gz = flate2::write::GzEncoder::new(file, flate2::Compression::best());
            gz.write_all(payload).unwrap();
            drop(gz.finish().unwrap());
        }
        assert_eq!(output_name("notes.txt.gz").as_deref(), Some("notes.txt"));
        let destination = dir.join("notes.txt");
        let extracted = extract(&archive, &destination, &ExtractLimits::default()).unwrap();
        assert_eq!(extracted.len(), 1);
        assert_eq!(std::fs::read(&destination).unwrap(), payload);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_tar_entry_that_climbs_out_is_refused_and_nothing_is_written() {
        let dir = scratch("traversal");
        let archive = dir.join("evil.tar");
        std::fs::write(&archive, raw_tar("../escaped.txt", b"nope", b'0')).unwrap();
        let destination = dir.join("evil");
        let error = extract(&archive, &destination, &ExtractLimits::default())
            .expect_err("the traversal must be refused");
        assert!(error.contains("unsafe entry path"), "{error}");
        assert!(
            !dir.join("escaped.txt").exists(),
            "the traversal target must not exist"
        );
        assert!(
            !destination.exists(),
            "a rejected archive must not leave a folder behind"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_tar_symlink_is_skipped_and_the_regular_file_still_lands() {
        let dir = scratch("symlink");
        let archive = dir.join("link.tar");
        let mut bytes = raw_tar("link", b"/etc/passwd", b'2');
        bytes.extend(raw_tar("inside.txt", b"kept", b'0'));
        std::fs::write(&archive, bytes).unwrap();
        let destination = dir.join("link");
        let extracted = extract(&archive, &destination, &ExtractLimits::default()).unwrap();
        assert_eq!(extracted.len(), 1);
        assert_eq!(
            std::fs::read_to_string(destination.join("inside.txt")).unwrap(),
            "kept"
        );
        assert!(!destination.join("link").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_tar_beyond_the_size_limit_is_refused_before_anything_moves() {
        // The C# whole-archive budget became the stronger per-entry cap in this port.
        let dir = scratch("limit");
        let archive = dir.join("big.tar");
        write_archive(&archive, "big.bin", &[0u8; 4096]);
        let destination = dir.join("big");
        let limits = ExtractLimits {
            max_entry_bytes: 1024,
            ..Default::default()
        };
        let error = extract(&archive, &destination, &limits)
            .expect_err("the size limit must refuse the archive");
        assert!(error.contains("size limit"), "{error}");
        assert!(!destination.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn existing_files_are_never_overwritten() {
        let dir = scratch("existing");
        let archive = dir.join("keep.tar");
        write_archive(&archive, "keep.txt", b"new");
        let destination = dir.join("keep");
        std::fs::create_dir_all(&destination).unwrap();
        std::fs::write(destination.join("keep.txt"), "old").unwrap();
        let extracted = extract(&archive, &destination, &ExtractLimits::default()).unwrap();
        assert!(extracted.is_empty(), "an existing target is skipped");
        assert_eq!(
            std::fs::read_to_string(destination.join("keep.txt")).unwrap(),
            "old"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unsupported_extensions_are_named_honestly() {
        let dir = scratch("unsupported");
        assert!(!handles(&dir.join("movie.7z")));
        assert!(!handles(&dir.join("movie.rar")));
        let error = extract(
            &dir.join("movie.7z"),
            &dir.join("movie"),
            &ExtractLimits::default(),
        )
        .expect_err("an unsupported container must be refused");
        assert!(error.contains("unsupported archive type"), "{error}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_tar_bz2_is_refused_with_an_honest_error() {
        let dir = scratch("bz2");
        let archive = dir.join("movie.tar.bz2");
        std::fs::write(&archive, b"BZh91AY not really").unwrap();
        let error = extract(&archive, &dir.join("movie"), &ExtractLimits::default())
            .expect_err("bz2 must be refused");
        assert!(error.contains("bz2 support not built"), "{error}");
        assert!(!dir.join("movie").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_nested_zip_inside_a_tar_is_extracted() {
        let dir = scratch("tar-nested");
        let inner = dir.join("inner.zip");
        let mut zip_writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip_writer
            .start_file("from_zip.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip_writer.write_all(b"zip inside tar").unwrap();
        std::fs::write(&inner, zip_writer.finish().unwrap().into_inner()).unwrap();
        let archive = dir.join("outer.tar");
        let mut tar_bytes = raw_tar("plain.txt", b"plain", b'0');
        tar_bytes.extend(raw_tar("inner.zip", &std::fs::read(&inner).unwrap(), b'0'));
        std::fs::write(&archive, tar_bytes).unwrap();

        let destination = dir.join("outer");
        let extracted = extract(&archive, &destination, &ExtractLimits::default()).unwrap();
        assert_eq!(extracted.len(), 3, "plain.txt, inner.zip and its member");
        assert_eq!(
            std::fs::read_to_string(destination.join("inner/from_zip.txt")).unwrap(),
            "zip inside tar"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn archive_stem_strips_every_archive_suffix() {
        assert_eq!(archive_stem("data.zip"), "data");
        assert_eq!(archive_stem("bundle.tar.gz"), "bundle");
        assert_eq!(archive_stem("bundle.tgz"), "bundle");
        assert_eq!(archive_stem("movie.tar.bz2"), "movie");
        assert_eq!(archive_stem("notes.txt.gz"), "notes.txt");
    }
}
