//! torrent_files — piece↔file-span mapping for multi-file torrents, refusal-based
//! path safety, and per-file disk I/O on the verified global byte space.
//!
//! Owner directive 2 (round v2.10-R5, executor R5-TR-A-E). The wire layer and the
//! SHA-1 verification never know about files: a torrent is one global byte space
//! `[0, total_size)`, assembled piece by piece and verified against `meta.pieces`.
//! File i simply occupies the global bytes
//!
//! ```text
//! [Σ_{j<i} size_j , Σ_{j<i} size_j + size_i)
//! ```
//!
//! and piece p occupies `[p·L, min((p+1)·L, total))`. This module owns that mapping
//! ([`spans`], [`piece_file_ranges`]), the refusal-based path safety for the
//! per-file layout ([`validate_rel_path`], [`safe_join`]), and the disk side of the
//! global space ([`flush_selected_files`], [`read_global_range`],
//! [`read_piece_from_files`]).
//!
//! Spanning-piece rule (documented, no room for interpretation): a piece that
//! intersects several files is written/read across ALL of them, in global byte
//! order — it is never truncated to its first file. A file is downloaded iff its
//! priority is not [`SKIP`] (-1); a piece is requested iff ANY file it touches is
//! downloaded; the bytes of skipped files are verified on the wire and then dropped
//! at flush time — never written to disk, never deleted from disk after the fact.
//!
//! Honesty rules: no byte here is invented. [`flush_selected_files`] writes only
//! from the verified contiguous payload, [`read_global_range`] returns exactly what
//! is on disk, and every malicious path is REFUSED with a literal named error —
//! never rewritten (`download_names::sanitize` stays reserved for its existing
//! single-component uses).
//!
//! R5-TR-A-F (fix round) hardening, all named and tested here:
//! - **Arabic-first filenames (challenge C14)** — non-ASCII components are NOT
//!   blanket-refused anymore: any Unicode letters/digits/space/punctuation pass,
//!   only the explicit refuse-list below is rejected (control characters, NUL,
//!   separators, `..`, Windows-reserved names, trailing dot/space, U+FFFD).
//! - **Planted-symlink escape (challenge C6)** — before any write, every component
//!   of every target path is checked with `std::fs::symlink_metadata`; an existing
//!   symlink component is refused (`symlink-escape:`) instead of being followed out
//!   of the torrent root. std has no O_NOFOLLOW, so this is an lstat-per-component
//!   gate: it closes the planted-before-download vector the challenger proved; a
//!   TOCTOU window against an adversary racing the flush remains possible and is
//!   documented here honestly.
//! - **Layout pre-flight (challenges C5/C12)** — duplicate decoded paths and
//!   file-vs-directory collisions (`alpha.bin` AND `alpha.bin/x`) are refused by
//!   [`validate_layout`] BEFORE any byte is written and BEFORE any peer is
//!   contacted, so a hostile layout can never leave a partial tree.
//! - **Zero-size files** — a zero-size entry maps to an empty span (never a
//!   zero-length range, never a panic) and is skipped honestly at flush time.

use crate::torrent_meta::TorrentMeta;
use std::fs;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};

/// Priority meaning "do not download this file". Any other value (clamped into
/// 0..=2 by `torrent_meta::clamp_priority`) downloads the file. A priority change
/// never deletes an existing file from disk — only `remove` does.
pub const SKIP: i32 = -1;

/// One file's span in the global byte space. `spans(meta)[i]` is the span of
/// `meta.files[i]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileSpan {
    pub global_start: u64,
    pub len: u64,
}

/// The file layout: file i occupies global bytes
/// `[Σ_{j<i} size_j, Σ_{j<i} size_j + size_i)`. The returned vector has one entry
/// per entry of `meta.files`, in file order, and its total length is the layout
/// total (re-derivable via `TorrentMeta::total_size()`).
pub fn spans(meta: &TorrentMeta) -> Vec<FileSpan> {
    let mut out = Vec::with_capacity(meta.files.len());
    let mut start: u64 = 0;
    for f in &meta.files {
        let len = f.size.max(0) as u64;
        out.push(FileSpan {
            global_start: start,
            len,
        });
        start = start.saturating_add(len);
    }
    out
}

/// Intersects piece `piece_index` (`[p·L, min((p+1)·L, total))`) with the file
/// layout and returns every intersection as `(file_index, offset_in_file,
/// range_len)`, in global byte order. A piece that spans two files yields TWO
/// ranges — one per file — and is never truncated to the first file. Returns an
/// empty vector for an out-of-range piece or a non-positive piece length.
pub fn piece_file_ranges(
    meta: &TorrentMeta,
    piece_len: i32,
    piece_index: usize,
) -> Vec<(usize, u64, u64)> {
    let mut out = Vec::new();
    if piece_len <= 0 {
        return out;
    }
    let l = piece_len as u64;
    let total = meta.total_size.max(0) as u64;
    let start = piece_index as u64 * l;
    if piece_index >= meta.pieces.len() || start >= total {
        return out;
    }
    let end = ((piece_index as u64 + 1) * l).min(total);
    let mut cursor = start;
    for (i, s) in spans(meta).iter().enumerate() {
        let file_end = s.global_start.saturating_add(s.len);
        if file_end <= cursor || s.global_start >= end {
            continue;
        }
        let lo = cursor.max(s.global_start);
        let hi = end.min(file_end);
        if hi > lo {
            out.push((i, lo - s.global_start, hi - lo));
            cursor = hi;
        }
        if cursor >= end {
            break;
        }
    }
    out
}

/// Validates a torrent-relative file path and returns its components. REFUSAL-BASED:
/// nothing is ever rewritten — every suspicious construct is refused with a literal
/// named error, tested verbatim in this module.
///
/// R5-TR-A-F (challenge C14): non-ASCII filenames are NOT blanket-refused — this is
/// an Arabic-first product, and the old strict ASCII-only policy rejected every
/// Arabic name (`فایل.bin`); that blanket refusal is gone. A component is accepted
/// when it holds Unicode letters, digits, spaces or punctuation, EXCEPT this explicit
/// refuse-list (each with its literal, tested error):
/// - empty path / absolute path / empty component;
/// - `.` and `..` components (traversal);
/// - a backslash, a drive-letter `:` or NUL inside a component (kept verbatim — the
///   four mandatory refusal classes of the order keep their literal texts);
/// - Windows-reserved names (CON/PRN/AUX/NUL/COM1-9/LPT1-9, case-insensitive, with
///   or without extension);
/// - a trailing dot or space (Windows silently rewrites `evil.` into `evil`, so the
///   refusal is documented here once instead of a silent rewrite — REFUSE, not strip);
/// - control characters (Unicode Cc, includes NUL);
/// - the UTF-8 replacement character U+FFFD — a lossy decode already destroyed the
///   real name, and two distinct files could collapse onto one path.
pub fn validate_rel_path(relative: &str) -> Result<Vec<String>, String> {
    if relative.is_empty() {
        return Err("torrent file path is empty".into());
    }
    if relative.starts_with('/') {
        return Err("torrent file path is absolute".into());
    }
    let mut out = Vec::new();
    for comp in relative.split('/') {
        if comp.is_empty() {
            return Err("torrent file path has an empty component".into());
        }
        if comp == "." {
            return Err("torrent file path has '.' component".into());
        }
        if comp == ".." {
            return Err("torrent file path has '..' component".into());
        }
        if comp.bytes().any(|b| b == b'\\' || b == 0 || b == b':') {
            return Err("torrent file path has a drive-letter/NUL/backslash component".into());
        }
        if is_windows_reserved(comp) {
            return Err("torrent file path has a Windows-reserved component".into());
        }
        if comp.ends_with('.') || comp.ends_with(' ') {
            return Err("torrent file path has a component with a trailing dot or space".into());
        }
        if comp.contains('\u{FFFD}') {
            return Err("torrent file path contains invalid UTF-8 (replacement character)".into());
        }
        if comp.chars().any(char::is_control) {
            return Err("torrent file path contains a control character".into());
        }
        out.push(comp.to_string());
    }
    Ok(out)
}

fn is_windows_reserved(comp: &str) -> bool {
    let base = comp.split('.').next().unwrap_or("").to_ascii_uppercase();
    matches!(
        base.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// PURE join of already-validated components under `root` — no filesystem side
/// effects. R5-TR-A-F (challenge N2): the old join created directories, and it was
/// also called from READ paths (recheck/seed serving), silently recreating deleted
/// directories while supposedly just reading. Only [`flush_selected_files`] creates
/// directories now, via [`create_parents_under_root`].
fn join_components_under_root(root: &Path, comps: &[String]) -> PathBuf {
    let mut path = root.to_path_buf();
    for c in comps {
        path.push(c);
    }
    path
}

/// Creates the parent directories of a validated path UNDER the root (the only
/// place in this module allowed to touch the filesystem's directory tree).
fn create_parents_under_root(path: &Path, root: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create directories under {}: {e}", root.display()))?;
    }
    Ok(())
}

/// Refusal-based filesystem gate (challenge C6, planted-symlink escape): walks `root`
/// and every component below it and refuses when an EXISTING component is a symlink
/// (`std::fs::symlink_metadata` never follows the final link, and every prefix is
/// checked individually, so a link at any depth is caught at its own level before the
/// walk descends through it). Named refusal: `symlink-escape: <path> is a symlink`.
/// Honest limit (documented in the module header): no O_NOFOLLOW in std, so an
/// adversary racing the flush keeps a TOCTOU window — this gate closes the
/// planted-before-download vector the challenger proved.
fn check_symlink_escape(root: &Path, comps: &[String]) -> Result<(), String> {
    let mut cur = root.to_path_buf();
    if let Ok(md) = fs::symlink_metadata(&cur) {
        if md.file_type().is_symlink() {
            return Err(format!("symlink-escape: {} is a symlink", cur.display()));
        }
    }
    for c in comps {
        cur.push(c);
        if let Ok(md) = fs::symlink_metadata(&cur) {
            if md.file_type().is_symlink() {
                return Err(format!("symlink-escape: {} is a symlink", cur.display()));
            }
        }
    }
    Ok(())
}

/// Layout pre-flight (R5-TR-A-F, challenges C5/C12 + owner fix list 6): validates
/// every file path of the layout and refuses — BEFORE any byte is written and BEFORE
/// any peer is contacted — with a literal named error:
/// - any [`validate_rel_path`] refusal (traversal, separators, reserved names, …);
/// - duplicate final paths — two entries decoding to the same relative path would
///   silently let the second write destroy the first ("torrent file paths collide
///   after decoding: <path>");
/// - a file/dir collision — one file's components being a strict prefix of another's
///   (`alpha.bin` as a file AND `alpha.bin/x` as a file) guarantees a mid-flush
///   io error and a partial tree ("torrent layout collision: '<p>' is both a file
///   and a directory");
/// - a planted symlink on the way to any target ([`check_symlink_escape`]).
///
/// Returns the validated per-file components (callers reuse them instead of
/// re-validating).
pub fn validate_layout(meta: &TorrentMeta, root: &Path) -> Result<Vec<Vec<String>>, String> {
    let comps_list: Vec<Vec<String>> = meta
        .files
        .iter()
        .map(|f| validate_rel_path(&f.name))
        .collect::<Result<_, _>>()?;
    // duplicate final paths (a degenerate but writable layout — refusal, not rewrite)
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for comps in &comps_list {
        let joined = comps.join("/");
        if !seen.insert(joined.clone()) {
            return Err(format!(
                "torrent file paths collide after decoding: {joined}"
            ));
        }
    }
    // file/dir collision: one file's path is a strict prefix of another file's path
    for a in 0..comps_list.len() {
        for b in 0..comps_list.len() {
            if a == b {
                continue;
            }
            let (short, long) = (&comps_list[a], &comps_list[b]);
            if short.len() < long.len() && long[..short.len()] == short[..] {
                return Err(format!(
                    "torrent layout collision: '{}' is both a file and a directory",
                    short.join("/")
                ));
            }
        }
    }
    // planted symlinks on the way to any target (checked against the REAL filesystem)
    for comps in &comps_list {
        check_symlink_escape(root, comps)?;
    }
    Ok(comps_list)
}

/// Joins a validated relative torrent path under `root` — PURELY (no directories are
/// created; only [`flush_selected_files`] writes). Refuses — never rewrites — absolute
/// paths, `..`, `.` and empty components, drive letters, backslashes, NUL bytes,
/// Windows-reserved names, trailing dot/space, control characters and the UTF-8
/// replacement character, with literal named errors (see [`validate_rel_path`]).
pub fn safe_join(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let comps = validate_rel_path(relative)?;
    Ok(join_components_under_root(root, &comps))
}

/// Writes each SELECTED file's byte range from the verified contiguous `payload`
/// under `root` (the torrent-name folder). Files whose priority is [`SKIP`] are NOT
/// created — their (already SHA-1-verified) bytes are dropped at flush. Zero-size
/// files are skipped honestly too (never created, never a panic; they contribute 0
/// bytes to every counter by construction). Every file path is validated — together
/// with the duplicate/collision/symlink pre-flight of [`validate_layout`] — BEFORE
/// any byte is written, so a hostile layout can never half-write a torrent. Returns
/// the paths actually written, in file order.
pub fn flush_selected_files(
    payload: &[u8],
    meta: &TorrentMeta,
    root: &Path,
    priorities: &[i32],
) -> Result<Vec<PathBuf>, String> {
    let total = meta.total_size.max(0) as usize;
    if payload.len() < total {
        return Err(format!(
            "payload is {} bytes but the torrent totals {} bytes; refusing to flush a short payload",
            payload.len(),
            total
        ));
    }
    // 1) layout pre-flight — validate EVERY path, refuse duplicates, file/dir
    //    collisions and planted symlinks BEFORE any write
    let comps_list = validate_layout(meta, root)?;
    // 2) write the selected files from the verified payload
    let layout = spans(meta);
    let mut written = Vec::new();
    for (i, comps) in comps_list.iter().enumerate() {
        let priority = priorities.get(i).copied().unwrap_or(2);
        if priority == SKIP {
            continue;
        }
        let size = meta.files[i].size.max(0) as usize;
        let start = layout[i].global_start as usize;
        if size == 0 {
            // R5-TR-A-F: a zero-size file is an honest skip — no bytes exist for it,
            // so nothing is created and nothing is counted. Never a panic.
            continue;
        }
        let path = join_components_under_root(root, comps);
        create_parents_under_root(&path, root)?;
        fs::write(&path, &payload[start..start + size])
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        written.push(path);
    }
    Ok(written)
}

/// Reads the global byte range `[start, start+len)` by opening each intersecting
/// file and reading exactly its share — file boundaries are never visible to the
/// caller. Returns exactly the bytes found on disk (honest reads, never synthesis);
/// a missing or short file is a named error, not a zero-fill.
pub fn read_global_range(
    meta: &TorrentMeta,
    root: &Path,
    start: u64,
    len: usize,
) -> Result<Vec<u8>, String> {
    if len == 0 {
        return Ok(Vec::new());
    }
    let end = start.saturating_add(len as u64);
    let mut out = vec![0u8; len];
    let mut filled = 0usize;
    for (i, s) in spans(meta).iter().enumerate() {
        let file_end = s.global_start.saturating_add(s.len);
        if file_end <= start || s.global_start >= end || s.len == 0 {
            continue;
        }
        let lo = start.max(s.global_start);
        let hi = end.min(file_end);
        let rel = meta
            .files
            .get(i)
            .map(|f| f.name.as_str())
            .ok_or_else(|| format!("file index {i} is outside the torrent layout"))?;
        let path = safe_join(root, rel)?;
        let mut f =
            fs::File::open(&path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
        f.seek(SeekFrom::Start(lo - s.global_start))
            .map_err(|e| format!("cannot seek {}: {e}", path.display()))?;
        let n = (hi - lo) as usize;
        f.read_exact(&mut out[filled..filled + n])
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        filled += n;
        if filled == len {
            break;
        }
    }
    if filled != len {
        return Err(format!(
            "global range {start}..{end} is not fully covered by the file layout (read {filled} of {len} bytes)"
        ));
    }
    Ok(out)
}

/// Reads one full piece — its exact global span (the last piece is short) — across
/// file boundaries. Guarded honestly: an out-of-range piece or a zero piece length
/// is a named error, never a panic.
pub fn read_piece_from_files(
    meta: &TorrentMeta,
    root: &Path,
    piece_index: usize,
) -> Result<Vec<u8>, String> {
    if piece_index >= meta.pieces.len() {
        return Err(format!(
            "piece {piece_index} does not exist (torrent has {} pieces)",
            meta.pieces.len()
        ));
    }
    let l = meta.piece_length.max(0) as u64;
    if l == 0 {
        return Err("torrent has an invalid piece length".into());
    }
    let total = meta.total_size.max(0) as u64;
    let start = piece_index as u64 * l;
    if start >= total {
        return Err(format!(
            "piece {piece_index} is beyond the torrent's {total} bytes"
        ));
    }
    let end = ((piece_index as u64 + 1) * l).min(total);
    read_global_range(meta, root, start, (end - start) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::torrent_meta::hand_built_multi_file_torrent;
    use sha1::{Digest as _, Sha1};

    // ───────────────────── piece ↔ file mapping ─────────────────────

    #[test]
    fn multi_file_piece_one_spans_both_files() {
        // the numeric heart of owner directive 2: piece 1 of the fixture is
        // alpha[16384..20000] (3616 B) + beta[0..12768] (12768 B) — 3616 + 12768
        // = 16384 = the piece length — and the mapping returns BOTH ranges with
        // the correct file indices and offsets, never truncating to alpha.
        let fx = hand_built_multi_file_torrent();
        assert_eq!(fx.meta.pieces.len(), 2);
        let ranges = piece_file_ranges(&fx.meta, 16384, 1);
        assert_eq!(
            ranges.len(),
            2,
            "the spanning piece must map into both files"
        );
        assert_eq!(
            ranges[0],
            (0, 16384, 3616),
            "alpha tail: file 0, offset 16384, 3616 bytes"
        );
        assert_eq!(
            ranges[1],
            (1, 0, 12768),
            "beta whole: file 1, offset 0, 12768 bytes"
        );
        // piece 0 lives entirely in alpha
        let ranges0 = piece_file_ranges(&fx.meta, 16384, 0);
        assert_eq!(ranges0, vec![(0, 0, 16384)]);
        // out-of-range and degenerate inputs are empty, never panics
        assert!(piece_file_ranges(&fx.meta, 16384, 2).is_empty());
        assert!(piece_file_ranges(&fx.meta, 0, 0).is_empty());
        assert!(piece_file_ranges(&fx.meta, -5, 0).is_empty());
    }

    #[test]
    fn piece_ranges_map_to_files_and_back() {
        // every byte of the torrent lies in exactly one file range, and per piece
        // the mapped ranges concatenate back to the exact piece span.
        let fx = hand_built_multi_file_torrent();
        let layout = spans(&fx.meta);
        assert_eq!(layout.len(), 2);
        assert_eq!(
            layout[0],
            FileSpan {
                global_start: 0,
                len: 20000
            }
        );
        assert_eq!(
            layout[1],
            FileSpan {
                global_start: 20000,
                len: 12768
            }
        );
        let total: u64 = layout.iter().map(|s| s.len).sum();
        assert_eq!(total, 32768);
        assert_eq!(total, fx.meta.total_size as u64);
        assert_eq!(total, fx.meta.total_size() as u64);

        let piece_len = fx.meta.piece_length;
        for p in 0..fx.meta.pieces.len() {
            let ranges = piece_file_ranges(&fx.meta, piece_len, p);
            assert!(!ranges.is_empty());
            let p_start = p as u64 * piece_len as u64;
            let p_end = ((p as u64 + 1) * piece_len as u64).min(total);
            // contiguous coverage of exactly the piece span
            let mut cursor = p_start;
            for (file_idx, off, len) in &ranges {
                let s = layout[*file_idx];
                let g = s.global_start + off;
                assert_eq!(g, cursor, "ranges are contiguous in global order");
                assert!(
                    g >= s.global_start && g + len <= s.global_start + s.len,
                    "range inside its file"
                );
                assert!(g >= p_start && g + len <= p_end, "range inside the piece");
                cursor += len;
            }
            assert_eq!(cursor, p_end, "the ranges cover the whole piece span");
            // every byte in exactly one range: no overlap between the piece's ranges
            for a in 0..ranges.len() {
                for b in (a + 1)..ranges.len() {
                    assert_ne!(
                        ranges[a].0, ranges[b].0,
                        "one file appears at most once per piece"
                    );
                }
            }
        }
    }

    // ───────────────────── refusal-based path safety ─────────────────────

    #[test]
    fn safe_join_refuses_traversal_vectors() {
        let root = std::env::temp_dir().join("afraim72-tf-refusal-check");
        fs::create_dir_all(&root).expect("root dir");
        // (relative, expected literal refusal) — the four mandatory refusal classes of
        // the order keep their literal texts; the C14 fix-round adds control chars and
        // U+FFFD, and UN-lists plain punctuation (accepted now — see the acceptance test)
        let vectors: &[(&str, &str)] = &[
            ("../etc/passwd", "torrent file path has '..' component"),
            ("good/../../evil", "torrent file path has '..' component"),
            ("..", "torrent file path has '..' component"),
            ("a/..", "torrent file path has '..' component"),
            ("/etc/passwd", "torrent file path is absolute"),
            ("/abs", "torrent file path is absolute"),
            (
                "C:/x",
                "torrent file path has a drive-letter/NUL/backslash component",
            ),
            (
                "a\\0b",
                "torrent file path has a drive-letter/NUL/backslash component",
            ),
            (
                "a\\..\\b",
                "torrent file path has a drive-letter/NUL/backslash component",
            ),
            (
                "a\\b",
                "torrent file path has a drive-letter/NUL/backslash component",
            ),
            (
                "a\0b",
                "torrent file path has a drive-letter/NUL/backslash component",
            ),
            ("", "torrent file path is empty"),
            ("a//b", "torrent file path has an empty component"),
            (".", "torrent file path has '.' component"),
            (
                "beta.",
                "torrent file path has a component with a trailing dot or space",
            ),
            (
                "beta ",
                "torrent file path has a component with a trailing dot or space",
            ),
            ("CON", "torrent file path has a Windows-reserved component"),
            (
                "aux.txt",
                "torrent file path has a Windows-reserved component",
            ),
            ("com7", "torrent file path has a Windows-reserved component"),
            (
                "lpt4.dll",
                "torrent file path has a Windows-reserved component",
            ),
            ("a\u{7}b", "torrent file path contains a control character"),
            (
                "x\u{FFFD}y",
                "torrent file path contains invalid UTF-8 (replacement character)",
            ),
        ];
        for (rel, want) in vectors {
            let err = safe_join(&root, rel).expect_err(&format!("vector {rel:?} must be refused"));
            assert_eq!(err, *want, "vector {rel:?} must carry its literal refusal");
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn arabic_component_is_accepted() {
        // R5-TR-A-F (challenge C14): the blanket non-ASCII refusal is GONE — an
        // Arabic-first product accepts Arabic filenames. Both the pure validator and a
        // REAL flush accept them; the file lands byte-exact under its Arabic name.
        let root = std::env::temp_dir().join(format!(
            "afraim72-tf-arabic-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let comps = validate_rel_path("مجلد/ملف.bin").expect("Arabic path accepted");
        assert_eq!(comps, vec!["مجلد".to_string(), "ملف.bin".to_string()]);
        // the exact name the challenger probed (`فایل.bin`) is accepted too
        assert!(validate_rel_path("فایل.bin").is_ok());
        // a real document with an Arabic file name flushes and reads back byte-exact
        let data: Vec<u8> = (0..1000u32).map(|k| k as u8).collect();
        let mut piece_hashes = Vec::new();
        piece_hashes.extend_from_slice(Sha1::digest(&data).as_slice());
        let info = crate::torrent_meta::BValue::Dict(vec![
            (
                b"files".to_vec(),
                crate::torrent_meta::BValue::List(vec![crate::torrent_meta::BValue::Dict(vec![
                    (b"length".to_vec(), crate::torrent_meta::BValue::Int(1000)),
                    (
                        b"path".to_vec(),
                        crate::torrent_meta::BValue::List(vec![
                            crate::torrent_meta::BValue::Bytes("مجلد".as_bytes().to_vec()),
                            crate::torrent_meta::BValue::Bytes("ملف.bin".as_bytes().to_vec()),
                        ]),
                    ),
                ])]),
            ),
            (
                b"name".to_vec(),
                crate::torrent_meta::BValue::Bytes(b"arabic-root".to_vec()),
            ),
            (
                b"piece length".to_vec(),
                crate::torrent_meta::BValue::Int(16384),
            ),
            (
                b"pieces".to_vec(),
                crate::torrent_meta::BValue::Bytes(piece_hashes),
            ),
        ]);
        let doc = crate::torrent_meta::encode(&crate::torrent_meta::BValue::Dict(vec![(
            b"info".to_vec(),
            info,
        )]));
        let meta = crate::torrent_meta::from_bytes(&doc).expect("Arabic torrent parses");
        let written = flush_selected_files(&data, &meta, &root, &[2]).expect("Arabic flush");
        assert_eq!(written.len(), 1);
        let landed = root.join("مجلد").join("ملف.bin");
        assert!(landed.is_file(), "the Arabic name lands verbatim on disk");
        assert_eq!(fs::read(&landed).expect("read back"), data, "byte-exact");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn punctuation_and_dotfile_components_are_accepted() {
        // R5-TR-A-F (challenge C14): punctuation and dot-prefixed names are harmless on
        // the refusal policy — `..`-TRAVERSAL is refused as a COMPONENT, not as a
        // substring; `a..b` and literal `%2E%2E` were never decoded (no percent-decode
        // on torrent paths) and stay accepted.
        for rel in [
            "a|b",
            "a*b",
            "a..b",
            ".hidden",
            "~x",
            " leading-space",
            "%2E%2E",
            "(1) [x] ت",
        ] {
            assert!(validate_rel_path(rel).is_ok(), "{rel:?} must be accepted");
        }
    }

    #[test]
    fn nested_parents_are_created_under_the_root() {
        let fx = hand_built_multi_file_torrent();
        let root = std::env::temp_dir().join(format!(
            "afraim72-tf-nested-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let written = flush_selected_files(&fx.payload, &fx.meta, &root, &[2, 2]).expect("flush");
        assert_eq!(written.len(), 2);
        // both files exist UNDER the root — the nested parent was really created
        assert!(root.join("alpha.bin").is_file());
        assert!(root.join("nested").join("beta.bin").is_file());
        // and NOTHING was created outside the root
        let entries: Vec<String> = fs::read_dir(&root)
            .expect("root listing")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            entries.len(),
            2,
            "root holds exactly alpha.bin and nested/: {entries:?}"
        );
        assert!(entries.contains(&"alpha.bin".to_string()));
        assert!(entries.contains(&"nested".to_string()));
        let _ = fs::remove_dir_all(&root);
    }

    // ───────────────────── flush / read roundtrips ─────────────────────

    #[test]
    fn flush_writes_every_file_and_bytes_match_layout() {
        let fx = hand_built_multi_file_torrent();
        let root = std::env::temp_dir().join(format!(
            "afraim72-tf-flush-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        // byte-for-byte: each flushed file equals its slice of the verified payload
        let written = flush_selected_files(&fx.payload, &fx.meta, &root, &[2, 2]).expect("flush");
        assert_eq!(written.len(), 2);
        assert_eq!(
            fs::read(root.join("alpha.bin")).expect("alpha"),
            fx.alpha,
            "alpha byte-exact"
        );
        assert_eq!(
            fs::read(root.join("nested").join("beta.bin")).expect("beta"),
            fx.beta,
            "beta byte-exact"
        );
        // a skipped file is NOT created — and its absence never touches alpha
        let root2 = root.with_extension("skip");
        let written2 = flush_selected_files(&fx.payload, &fx.meta, &root2, &[2, SKIP])
            .expect("flush with skip");
        assert_eq!(written2.len(), 1, "only alpha.bin is written");
        assert!(root2.join("alpha.bin").is_file());
        assert!(
            !root2.join("nested").join("beta.bin").exists(),
            "skipped file not created"
        );
        // a short payload is refused, never half-written
        let err = flush_selected_files(&fx.payload[..100], &fx.meta, &root, &[2, 2]).unwrap_err();
        assert!(err.contains("refusing to flush a short payload"), "{err}");
        // a hostile layout fails BEFORE any byte is written
        let mut evil = fx.meta.clone();
        evil.files[1].name = "../../evil.bin".into();
        let before = fs::read_dir(&root).expect("root intact").count();
        let err = flush_selected_files(&fx.payload, &evil, &root, &[2, 2]).unwrap_err();
        assert!(err.contains("'..'"), "early refusal: {err}");
        assert_eq!(
            fs::read_dir(&root).expect("root intact").count(),
            before,
            "nothing was written"
        );
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&root2);
    }

    #[test]
    fn read_piece_from_files_roundtrips_the_flush() {
        let fx = hand_built_multi_file_torrent();
        let root = std::env::temp_dir().join(format!(
            "afraim72-tf-roundtrip-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        flush_selected_files(&fx.payload, &fx.meta, &root, &[2, 2]).expect("flush");
        // piece 0 and the SPANNING piece 1 read back exactly the payload bytes —
        // piece 1 crosses the alpha/beta boundary through both files
        for p in 0..fx.meta.pieces.len() {
            let got = read_piece_from_files(&fx.meta, &root, p).expect("piece read");
            let begin = p * fx.piece_len;
            let end = ((p + 1) * fx.piece_len).min(fx.payload.len());
            assert_eq!(
                got,
                fx.payload[begin..end],
                "piece {p} reads back byte-exact across files"
            );
            let mut h = Sha1::new();
            h.update(&got);
            assert_eq!(
                h.finalize().as_slice(),
                fx.meta.pieces[p].as_slice(),
                "piece {p} SHA-1 matches"
            );
        }
        // global-range reads hit the same files (spanning range)
        let got = read_global_range(&fx.meta, &root, 19000, 2000).expect("global read");
        assert_eq!(
            got,
            fx.payload[19000..21000],
            "global range crosses the boundary byte-exact"
        );
        // out-of-range pieces are named errors, not panics
        let err = read_piece_from_files(&fx.meta, &root, 2).unwrap_err();
        assert!(err.contains("piece 2 does not exist"), "{err}");
        let _ = fs::remove_dir_all(&root);
    }

    // ───────────────── R5-TR-A-F fix-round regressions ─────────────────

    /// Builds a real parsed meta from `(relative path, size)` entries through the REAL
    /// `from_bytes` parser, with one piece hash per 16384-byte chunk of `payload`.
    fn meta_from_entries(name: &str, payload: &[u8], entries: &[(&str, i64)]) -> TorrentMeta {
        let mut piece_hashes = Vec::new();
        for chunk in payload.chunks(16384) {
            piece_hashes.extend_from_slice(Sha1::digest(chunk).as_slice());
        }
        let files = entries
            .iter()
            .map(|(rel, size)| {
                let parts: Vec<crate::torrent_meta::BValue> = rel
                    .split('/')
                    .map(|p| crate::torrent_meta::BValue::Bytes(p.as_bytes().to_vec()))
                    .collect();
                crate::torrent_meta::BValue::Dict(vec![
                    (b"length".to_vec(), crate::torrent_meta::BValue::Int(*size)),
                    (b"path".to_vec(), crate::torrent_meta::BValue::List(parts)),
                ])
            })
            .collect();
        let info = crate::torrent_meta::BValue::Dict(vec![
            (b"files".to_vec(), crate::torrent_meta::BValue::List(files)),
            (
                b"name".to_vec(),
                crate::torrent_meta::BValue::Bytes(name.as_bytes().to_vec()),
            ),
            (
                b"piece length".to_vec(),
                crate::torrent_meta::BValue::Int(16384),
            ),
            (
                b"pieces".to_vec(),
                crate::torrent_meta::BValue::Bytes(piece_hashes),
            ),
        ]);
        let doc = crate::torrent_meta::encode(&crate::torrent_meta::BValue::Dict(vec![(
            b"info".to_vec(),
            info,
        )]));
        crate::torrent_meta::from_bytes(&doc).expect("test meta parses through the real parser")
    }

    #[test]
    fn a_planted_symlink_escape_is_refused_not_written() {
        // R5-TR-A-F (challenge C6, the challenger's live vector p6): `safe_join` is
        // string-wise clean for "data/nested/beta.bin", but a PRE-PLANTED symlink
        // component made create_dir_all/fs::write follow it and write OUTSIDE the
        // torrent root. The flush now walks every component with symlink_metadata and
        // refuses with the named error — nothing is written at the escape site.
        let work = std::env::temp_dir().join(format!(
            "afraim72-tf-symlink-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let root = work.join("root");
        let escape = work.join("ESCAPED-TARGET");
        fs::create_dir_all(&root).expect("root dir");
        fs::create_dir_all(escape.join("nested")).expect("escape target");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&escape, root.join("data")).expect("plant the symlink");
        }
        #[cfg(not(unix))]
        {
            let _ = &escape; // the symlink-planting API is unix-only in std; on other
                             // targets the walk simply sees no symlink and the flush
                             // proceeds INSIDE the root (documented platform limit)
        }
        let payload = vec![0x41u8; 300];
        let meta = meta_from_entries("sym-root", &payload, &[("data/nested/beta.bin", 300)]);
        let result = flush_selected_files(&payload, &meta, &root, &[2]);
        #[cfg(unix)]
        {
            let err = result.expect_err("the planted symlink must be refused");
            assert!(
                err.starts_with("symlink-escape:"),
                "the named refusal: {err}"
            );
            assert!(
                err.contains(root.join("data").to_str().unwrap()),
                "the offending component is named: {err}"
            );
            // nothing was written at the escape site
            assert!(
                !escape.join("nested").join("beta.bin").exists(),
                "the escape target stayed empty"
            );
            // and the honest root itself is also refused when IT is the planted link
            let root2 = work.join("root2");
            fs::create_dir_all(&root2).expect("root2");
            std::os::unix::fs::symlink(&escape, root2.join("alpha.bin"))
                .expect("plant a file symlink");
            let flat_meta = meta_from_entries("sym-root2", &payload, &[("alpha.bin", 300)]);
            let err = flush_selected_files(&payload, &flat_meta, &root2, &[2])
                .map(|_| ())
                .expect_err("a symlinked FINAL file is refused too");
            assert!(err.starts_with("symlink-escape:"), "{err}");
        }
        #[cfg(not(unix))]
        {
            let _ =
                result.expect("no symlink on this platform: the flush proceeds inside the root");
        }
        let _ = fs::remove_dir_all(&work);
    }

    #[test]
    fn duplicate_file_paths_are_refused_before_any_write() {
        // R5-TR-A-F (challenge C5 residual): two entries decoding to the SAME final
        // path used to let the second write silently destroy the first and still
        // return Ok (data loss discovered only by a later recheck). Refused now,
        // before any byte is written.
        let payload = vec![0x42u8; 500];
        let meta = meta_from_entries("dup-root", &payload, &[("a.bin", 300), ("a.bin", 200)]);
        let root = std::env::temp_dir().join(format!(
            "afraim72-tf-dup-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let err = flush_selected_files(&payload, &meta, &root, &[2, 2]).unwrap_err();
        assert_eq!(
            err, "torrent file paths collide after decoding: a.bin",
            "the literal refusal: {err}"
        );
        assert!(!root.join("a.bin").exists(), "nothing was written");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_and_directory_collision_is_refused_before_any_write() {
        // R5-TR-A-F (challenge C12 + owner fix list 6): `alpha.bin` as a file AND
        // `alpha.bin/x.bin` as another file is a layout where SOME write is guaranteed
        // to fail mid-flush and leave a partial tree. The pre-flight refuses it with
        // the named error before anything touches the disk.
        let payload = vec![0x43u8; 160];
        let meta = meta_from_entries(
            "coll-root",
            &payload,
            &[("alpha.bin", 100), ("alpha.bin/x.bin", 60)],
        );
        let root = std::env::temp_dir().join(format!(
            "afraim72-tf-coll-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let err = flush_selected_files(&payload, &meta, &root, &[2, 2]).unwrap_err();
        assert_eq!(
            err, "torrent layout collision: 'alpha.bin' is both a file and a directory",
            "the literal refusal: {err}"
        );
        assert!(!root.join("alpha.bin").exists(), "nothing was written");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_short_last_piece_and_a_zero_size_file_are_handled_honestly() {
        // R5-TR-A-F (challenge C9 + owner fix list 7): the standard fixture's total
        // (32768) is an exact multiple of the piece length, so the short-last-piece
        // clamp was dead in every test, and zero-size entries were untested. This
        // fixture makes piece 1 the SHORT last piece (11616 bytes, not a multiple of
        // 16384) and adds a zero-size file: the mapping yields NO zero-length range,
        // the flush skips the zero-size file honestly, and nothing panics.
        let alpha: Vec<u8> = (0..20000usize).map(|k| (k % 251) as u8).collect();
        let beta: Vec<u8> = (0..8000usize).map(|k| (255 - (k % 253)) as u8).collect();
        let mut payload = alpha.clone();
        payload.extend_from_slice(&beta); // total 28000 → 2 pieces: 16384 + SHORT 11616
        let meta = meta_from_entries(
            "short-root",
            &payload,
            &[
                ("alpha.bin", 20000),
                ("nested/beta.bin", 8000),
                ("empty/zero.bin", 0),
            ],
        );
        assert_eq!(meta.total_size, 28000);
        assert_eq!(meta.pieces.len(), 2, "ceil(28000/16384) = 2 pieces");
        // spans: the zero-size file maps to an EMPTY span, never a bogus range
        let layout = spans(&meta);
        assert_eq!(layout.len(), 3);
        assert_eq!(
            layout[2],
            FileSpan {
                global_start: 28000,
                len: 0
            }
        );
        // piece 1 = alpha tail 3616 + beta 8000 = 11616 (the SHORT last piece)
        let ranges = piece_file_ranges(&meta, 16384, 1);
        assert_eq!(ranges, vec![(0, 16384, 3616), (1, 0, 8000)]);
        assert!(
            ranges.iter().all(|(_, _, len)| *len > 0),
            "NO zero-length range, ever (C9)"
        );
        // flush: the zero-size file is an honest skip — not created, never a panic
        let root = std::env::temp_dir().join(format!(
            "afraim72-tf-short-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let written = flush_selected_files(&payload, &meta, &root, &[2, 2, 2]).expect("flush");
        assert_eq!(
            written.len(),
            2,
            "alpha + beta written; the zero-size file is skipped"
        );
        assert_eq!(
            fs::read(root.join("alpha.bin")).expect("alpha"),
            alpha,
            "byte-exact"
        );
        assert_eq!(
            fs::read(root.join("nested").join("beta.bin")).expect("beta"),
            beta,
            "byte-exact"
        );
        assert!(
            !root.join("empty").exists(),
            "the zero-size file's parent is never created"
        );
        // the SHORT last piece reads back byte-exact across the alpha/beta boundary
        let got = read_piece_from_files(&meta, &root, 1).expect("short piece read");
        assert_eq!(got.len(), 11616, "the short last piece is its real size");
        assert_eq!(got, payload[16384..28000], "byte-exact");
        let mut h = Sha1::new();
        h.update(&got);
        assert_eq!(
            h.finalize().as_slice(),
            meta.pieces[1].as_slice(),
            "piece 1 SHA-1 matches"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
