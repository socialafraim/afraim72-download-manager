//! Ported from DownloadNames.cs — safe file naming from URL + Content-Disposition.

/// Extracts a safe file name from a Content-Disposition header value (RFC 6266:
/// filename*, quoted filename, bare token).
pub fn from_content_disposition(value: &str) -> Option<String> {
    let v = value.trim();
    let lower = v.to_ascii_lowercase();
    let pick = |key: &str| -> Option<String> {
        let idx = lower.find(key)?;
        let rest = &v[idx + key.len()..];
        let rest = rest.trim_start().strip_prefix('=')?.trim();
        if let Some(stripped) = rest.strip_prefix('"') {
            let end = stripped.find('"')?;
            Some(stripped[..end].to_string())
        } else {
            let end = rest.find(';').unwrap_or(rest.len());
            Some(rest[..end].trim().to_string())
        }
    };
    // RFC 6266: filename* wins when present
    if let Some(name) = pick("filename*") {
        if let Some(clean) = sanitize(&decode_ext_value(&name)) {
            return Some(clean);
        }
    }
    let name = pick("filename")?;
    sanitize(&name)
}

/// RFC 5987 ext-value: charset'lang'percent-encoded.
fn decode_ext_value(v: &str) -> String {
    let mut parts = v.splitn(3, '\'');
    let _charset = parts.next().unwrap_or("");
    let _lang = parts.next().unwrap_or("");
    let raw = parts.next().unwrap_or(v);
    percent_decode(raw)
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Windows reserved device names (22): CON, PRN, AUX, NUL, COM1-9, LPT1-9. A file
/// whose base name (before the first dot) is one of these is refused on every OS —
/// the name would be unusable/broken when the download is moved to Windows.
const RESERVED_DEVICE_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// The name cap is 255 BYTES of UTF-8 (the common filesystem limit) — a cap counted
/// in chars would corrupt multi-byte names (Arabic/CJK) the moment bytes > chars.
const MAX_NAME_BYTES: usize = 255;

fn utf8_byte_truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

/// Mirrors the C# sanitizer: strip path tricks, control chars, reserved characters.
/// R3 transfer (R9 line: name sanity): the 22 reserved device names (base name
/// before the first dot, ASCII-case-insensitive) are refused, and the cap is 255
/// UTF-8 BYTES, not chars.
pub fn sanitize(name: &str) -> Option<String> {
    let mut cleaned: String = name
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect();
    cleaned = cleaned.trim().trim_matches('.').trim().to_string();
    let base = cleaned.split('.').next().unwrap_or("");
    if RESERVED_DEVICE_NAMES
        .iter()
        .any(|r| base.eq_ignore_ascii_case(r))
    {
        return None;
    }
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        None
    } else {
        Some(utf8_byte_truncate(&cleaned, MAX_NAME_BYTES))
    }
}

/// The full name decision: Content-Disposition first, then URL last segment, then a
/// timestamped default. Never empty.
pub fn decide(url: &str, content_disposition: Option<&str>) -> String {
    if let Some(cd) = content_disposition {
        if let Some(n) = from_content_disposition(cd) {
            return n;
        }
    }
    if let Ok(parsed) = url::Url::parse(url) {
        let last = parsed.path_segments().and_then(|segs| {
            let mut last: Option<String> = None;
            for seg in segs {
                last = Some(seg.to_string());
            }
            last
        });
        if let Some(seg) = last {
            if let Some(n) = sanitize(&percent_decode(&seg)) {
                return n;
            }
        }
    }
    format!(
        "download-{}.bin",
        chrono::Utc::now().format("%Y%m%d-%H%M%S")
    )
}

/// R5-TR-C (item 2 — canonicalize FAIL-CLOSED): the folder-level guard. `folder` is
/// created if missing, canonicalized (symlinks resolved by the filesystem itself) and
/// must stay INSIDE the canonical `root`; anything else is refused with BOTH paths
/// named — the canonical root and the escaping canonical folder — never a vague
/// refusal. Returns the canonical folder the caller must store and use.
/// Lexically resolve `p` against `base`, without touching the filesystem: `.` and empty
/// parts drop, `..` pops the last normal component and can never climb above the
/// filesystem root, and the result is absolute whenever `p` is.
pub fn lexical_resolve(base: &std::path::Path, p: &std::path::Path) -> std::path::PathBuf {
    use std::path::Component;
    let mut out = std::path::PathBuf::new();
    if !p.is_absolute() {
        out.push(base);
    }
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::RootDir | Component::Prefix(_) => out.push(c.as_os_str()),
            Component::Normal(s) => out.push(s),
        }
    }
    out
}

/// Whether `child` is `root` itself or sits under it, when the two may be spelled
/// differently.
///
/// `Path::starts_with` compares COMPONENTS, so `C:\root2` is not under `C:\root`. That is
/// the property this guard must keep, and it is the reason the fallback below splits into
/// components instead of comparing strings: a normalised string comparison would let a
/// sibling directory through and turn a path-escape guard into a guard that does nothing.
///
/// The fallback exists because one place has several spellings on Windows and the guard was
/// comparing two of them literally: `canonicalize` answers `\\?\C:\Users\runneradmin\...`
/// while the same folder can arrive as `C:\Users\RUNNER~1\...` (an 8.3 short name) or without
/// the verbatim prefix at all. A legitimate folder was therefore refused as an escape, and
/// a crash-leftover row could not resume.
///
/// It only ever recognises the same place written two ways. Deciding whether a symlink
/// leaves the root stays with the canonicalize check that follows, which is the authority.
fn same_or_under(child: &std::path::Path, root: &std::path::Path) -> bool {
    if child.starts_with(root) {
        return true;
    }
    // The same place can be spelled with an 8.3 short name, a different case or no verbatim
    // prefix, and no amount of text handling can know that two spellings are one directory:
    // only the filesystem can. So ask it about the deepest part of `child` that exists (the
    // guard runs BEFORE the folder is created, so the tail often does not exist yet) and
    // compare that. This only ever accepts a path that really resolves inside the root.
    if let Some(resolved) = canonical_prefix(child) {
        if resolved.starts_with(root) {
            return true;
        }
        // `cfg!` rather than `#[cfg]`: the comparison then compiles on both platforms, so
        // a lint or a mistake in it is caught by the Linux job too instead of waiting for a
        // Windows run to report it.
        if cfg!(windows)
            && same_or_under_with(&resolved.to_string_lossy(), &root.to_string_lossy(), true)
        {
            return true;
        }
    }
    // Unix paths are case-sensitive and have no verbatim prefix, so a component-wise
    // comparison is already exact there and nothing is added: two directories that differ
    // only in case are two different directories.
    cfg!(windows) && same_or_under_with(&child.to_string_lossy(), &root.to_string_lossy(), true)
}

/// The deepest existing part of `path`, canonicalized, with the not-yet-existing tail put
/// back on. `None` when no part of it exists.
fn canonical_prefix(path: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut cur = path.to_path_buf();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(canonical) = std::fs::canonicalize(&cur) {
            let mut out = canonical;
            // The tail never went through the filesystem, so `..` in it is still text: it
            // must pop, and a `..` that pops above the canonical part is an escape rather
            // than something to clamp. Appending it as written would let
            // `root\..\Windows` compare as under `root`.
            for name in tail.iter().rev() {
                if name == "." {
                    continue;
                }
                if name == ".." {
                    if !out.pop() {
                        return None;
                    }
                    continue;
                }
                out.push(name);
            }
            return Some(out);
        }
        let name = cur.file_name()?.to_os_string();
        tail.push(name);
        match cur.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => cur = parent.to_path_buf(),
            _ => return None,
        }
    }
}

/// The comparison itself, with no platform in it so it can be tested anywhere.
///
/// `fold_case` is the only platform-dependent input: Windows paths are case-insensitive,
/// Unix paths are not. The prefix forms are stripped first — `\\?\C:\...` to `C:\...` and
/// `\\?\UNC\server\share\...` to `\\server\share\...` — then both sides are split on
/// either separator and compared component by component, so a sibling that merely shares a
/// prefix (`C:\root2` against `C:\root`) is not under it.
fn same_or_under_with(child: &str, root: &str, fold_case: bool) -> bool {
    fn parts(p: &str, fold_case: bool) -> Vec<String> {
        let stripped = if let Some(rest) = p.strip_prefix(r"\\?\UNC\") {
            format!(r"\\{rest}")
        } else if let Some(rest) = p.strip_prefix(r"\\?\") {
            rest.to_string()
        } else {
            p.to_string()
        };
        let mut out: Vec<String> = Vec::new();
        for part in stripped.split(['\\', '/']).filter(|c| !c.is_empty()) {
            match part {
                "." => continue,
                // a `..` pops the component before it; one that pops past the start leaves
                // a shorter path, which then cannot match a longer root
                ".." => {
                    out.pop();
                    continue;
                }
                _ => out.push(if fold_case {
                    part.to_lowercase()
                } else {
                    part.to_string()
                }),
            }
        }
        out
    }
    let child_parts = parts(child, fold_case);
    let root_parts = parts(root, fold_case);
    !root_parts.is_empty()
        && child_parts.len() >= root_parts.len()
        && child_parts[..root_parts.len()] == root_parts[..]
}

pub fn ensure_folder_within_root(
    root: &std::path::Path,
    folder: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    std::fs::create_dir_all(root)
        .map_err(|e| format!("cannot create downloads root {}: {e}", root.display()))?;
    let root_c = std::fs::canonicalize(root)
        .map_err(|e| format!("cannot canonicalize downloads root {}: {e}", root.display()))?;
    // R5-TR-C-F (D-cwd): a RELATIVE folder is resolved against the downloads ROOT, never
    // against the process working directory. The landed guard handed the raw relative path
    // to create_dir_all/canonicalize, so the answer was a function of where the process
    // happened to be running from: `../../a72-escaped-target` was created relative to the
    // cwd and the OS refused it (EACCES) — or it landed somewhere else entirely — before
    // the containment check could ever run, and a plain relative subfolder was refused as
    // an escape whenever the cwd sat outside the root. Resolving lexically first makes the
    // verdict depend on the root alone, and refuses an escape BEFORE creating anything
    // outside the root (the landed order created the escaped folder and then refused it).
    let target = lexical_resolve(&root_c, folder);
    if !same_or_under(&target, &root_c) {
        // A refusal has to answer three questions in the order the person met them: what
        // did I pick, what did it turn out to be, and why am I being stopped. Naming only
        // the spelling hides the destination that made it an escape (the symlink case);
        // naming only the destination hides the folder the person actually chose.
        return Err(match canonical_prefix(&target) {
            Some(resolved) if resolved != target => format!(
                "path-escape: the folder {} leads to {}, which escapes the downloads root {}",
                target.display(),
                resolved.display(),
                root_c.display()
            ),
            _ => format!(
                "path-escape: destination folder {} escapes the downloads root {}",
                target.display(),
                root_c.display()
            ),
        });
    }
    std::fs::create_dir_all(&target)
        .map_err(|e| format!("cannot create folder {}: {e}", target.display()))?;
    let folder_c = std::fs::canonicalize(&target)
        .map_err(|e| format!("cannot canonicalize folder {}: {e}", target.display()))?;
    if !same_or_under(&folder_c, &root_c) {
        // the same three answers as the check above: this is the check that sees THROUGH a
        // symlink (it runs after the folder exists), so `target` is what was picked and
        // `folder_c` is where it leads
        return Err(if folder_c != target {
            format!(
                "path-escape: the folder {} leads to {}, which escapes the downloads root {}",
                target.display(),
                folder_c.display(),
                root_c.display()
            )
        } else {
            format!(
                "path-escape: destination folder {} escapes the downloads root {}",
                folder_c.display(),
                root_c.display()
            )
        });
    }
    Ok(folder_c)
}

/// R5-TR-C (item 2 — canonicalize FAIL-CLOSED): the final-path guard used at every
/// assemble/rename write. `target`'s parent is created and canonicalized and must be
/// inside the canonical `root`; the returned path is the canonical parent joined with
/// the target's own (sanitized) file name. The guard exists for the content that never
/// passed `sanitize` — an old or hand-crafted store carrying a traversal name — while
/// a sanitized name (`../evil.exe` → `_evil.exe`) passes untouched.
pub fn ensure_within_root(
    root: &std::path::Path,
    target: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let parent = match target.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => root.to_path_buf(),
    };
    let parent_c = ensure_folder_within_root(root, &parent)?;
    Ok(parent_c.join(target.file_name().unwrap_or_default()))
}

/// R5-TR-C-F (D3 — planted symlinks): per-component symlink refusal for a WRITE
/// target inside the root. `ensure_within_root` canonicalizes the parent, but a
/// symlink planted INSIDE the root (e.g. `f.bin.a72s0`, or a folder component of
/// the chain) resolves INSIDE the root too — canonicalize sees through it and can
/// happily pass while the next OPEN/write follows the link wherever it points
/// (the challenger's p1b escape). Same policy as TR-A's fix: walk every component
/// from the canonical root down, `symlink_metadata` each one that exists, and
/// refuse with a NAMED error at the first symbolic link — no writes through
/// links, not even links that currently point somewhere harmless (a swap between
/// the check and the write is exactly the attack). Residual TOCTOU between this
/// check and the actual write is stated and mitigated by re-checking at every
/// write seam (start/assemble/move) — never claimed to be airtight.
pub fn refuse_symlink_components(
    root: &std::path::Path,
    target: &std::path::Path,
) -> Result<(), String> {
    let root_c = std::fs::canonicalize(root)
        .map_err(|e| format!("cannot canonicalize downloads root {}: {e}", root.display()))?;
    // the chain to inspect = the target's components BELOW the root. A lexical
    // strip works when the target is spelled under the root; otherwise the parent
    // is canonicalized (the caller's ensure_within_root has already vetted THAT
    // chain against the root) and its suffix below the canonical root is walked.
    let rel: std::path::PathBuf = match target.strip_prefix(root) {
        Ok(r) => r.to_path_buf(),
        Err(_) => {
            let parent_c = match target.parent().and_then(|p| std::fs::canonicalize(p).ok()) {
                Some(pc) if pc.starts_with(&root_c) => pc,
                _ => return Ok(()), // outside the root — the root guard's jurisdiction
            };
            let name = match target.file_name() {
                Some(n) => n,
                None => return Ok(()),
            };
            match parent_c.join(name).strip_prefix(&root_c) {
                Ok(r) => r.to_path_buf(),
                Err(_) => return Ok(()),
            }
        }
    };
    let mut acc = root_c.clone();
    for comp in rel.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::Normal(name) => {
                acc = acc.join(name);
                if let Ok(md) = std::fs::symlink_metadata(&acc) {
                    if md.file_type().is_symlink() {
                        return Err(format!(
                            "symlink-escape: {} inside the downloads root {} is a symbolic link — refusing to write through it",
                            acc.display(),
                            root_c.display()
                        ));
                    }
                }
            }
            std::path::Component::ParentDir
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => {
                // `..` inside a vetted chain pops one level; a root/prefix mid-chain
                // is malformed input — the caller's root guard refuses escapes, this
                // guard only defends components INSIDE the root.
                if let Some(p) = acc.parent() {
                    acc = p.to_path_buf();
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_disposition_star_wins_and_is_decoded() {
        let cd = "attachment; filename=\"plain.bin\"; filename*=UTF-8''%D9%85%D9%84%D9%81.mp4";
        assert_eq!(from_content_disposition(cd).unwrap(), "ملف.mp4");
    }

    #[test]
    fn quoted_filename_is_extracted() {
        assert_eq!(
            from_content_disposition("attachment; filename=\"setup file.exe\"").unwrap(),
            "setup file.exe"
        );
    }

    #[test]
    fn sanitizer_blocks_path_tricks_and_reserved_names() {
        assert_eq!(sanitize("../evil.exe").unwrap(), "_evil.exe");
        assert!(sanitize("CON").is_none());
        assert!(sanitize("").is_none());
    }

    #[test]
    fn all_22_reserved_device_names_are_refused_with_or_without_extension() {
        for r in [
            "CON", "PRN", "AUX", "NUL", "COM1", "COM5", "COM9", "LPT1", "LPT4", "LPT9",
        ] {
            assert!(sanitize(r).is_none(), "bare {r} must be refused");
            assert!(
                sanitize(&format!("{r}.txt")).is_none(),
                "{r}.txt must be refused"
            );
        }
        assert_eq!(RESERVED_DEVICE_NAMES.len(), 22);
        // case-insensitive: con.txt too
        assert!(sanitize("con.txt").is_none());
        // and a normal name containing these letters still passes
        assert!(sanitize("contact.txt").is_some());
        assert!(sanitize("printer.txt").is_some());
    }

    #[test]
    fn the_name_cap_is_255_utf8_bytes_not_chars() {
        let arabic = "\u{0645}\u{0644}\u{0641}".repeat(200); // 3 bytes per char → 600 bytes
        let cleaned = sanitize(&arabic).unwrap();
        assert!(cleaned.len() <= 255, "cap is bytes: got {}", cleaned.len());
        assert!(std::str::from_utf8(cleaned.as_bytes()).is_ok());
        assert_eq!(cleaned.chars().count(), 127); // 254 bytes / 2 bytes per Arabic char
                                                  // a 300-char ASCII name is capped at 255 bytes too
        assert_eq!(sanitize(&"a".repeat(300)).unwrap().len(), 255);
    }

    #[test]
    fn decide_falls_back_to_url_segment_then_default() {
        assert_eq!(decide("https://x.test/a/b/c.zip", None), "c.zip");
        let d = decide("https://x.test/", None);
        assert!(d.ends_with(".bin"));
    }

    // ── R5-TR-C (item 2): canonicalize fail-closed guards ───────────────────

    #[test]
    fn the_same_place_written_two_ways_is_recognised_and_a_sibling_is_not() {
        // plain, identical
        assert!(same_or_under_with(r"C:\root", r"C:\root", true));
        assert!(same_or_under_with(r"C:\root\a\b", r"C:\root", true));
        // the sibling that merely shares a prefix is NOT under: component-wise, never string
        assert!(
            !same_or_under_with(r"C:\root2", r"C:\root", true),
            "C:\\root2 must not pass as under C:\\root"
        );
        assert!(!same_or_under_with(r"C:\root2\a", r"C:\root", true));
        // the verbatim prefix from canonicalize
        assert!(same_or_under_with(r"\\?\C:\root\a", r"C:\root", true));
        assert!(same_or_under_with(r"C:\root\a", r"\\?\C:\root", true));
        assert!(!same_or_under_with(r"\\?\C:\root2", r"C:\root", true));
        // UNC, in both spellings
        assert!(same_or_under_with(
            r"\\?\UNC\server\share\a",
            r"\\server\share",
            true
        ));
        assert!(same_or_under_with(
            r"\\server\share\a",
            r"\\?\UNC\server\share",
            true
        ));
        assert!(
            !same_or_under_with(r"\\?\UNC\server\share2\a", r"\\server\share", true),
            "a neighbouring share is not under this one"
        );
        // case folds on Windows and does not on a case-sensitive filesystem
        assert!(same_or_under_with(r"C:\ROOT\A", r"c:\root", true));
        assert!(
            !same_or_under_with(r"C:\ROOT\A", r"c:\root", false),
            "on a case-sensitive filesystem these are two different directories"
        );
        // both separators, and a trailing separator on the root
        assert!(same_or_under_with(r"C:\root/a", r"C:\root\", true));
        assert!(same_or_under_with("/a/b", "/a", false));
        assert!(!same_or_under_with("/a2/b", "/a", false));
        // an empty root cannot contain anything
        assert!(!same_or_under_with(r"C:\root", "", true));
    }

    #[test]
    fn a_dotdot_in_the_tail_is_resolved_before_anything_is_compared() {
        // leaves the root: refused, not clamped
        assert!(
            !same_or_under_with(r"C:\root\..\Windows", r"C:\root", true),
            "root\\..\\Windows leaves the root and must not pass as under it"
        );
        // stays inside: `a\..` drops out, so this is root\b
        assert!(same_or_under_with(r"C:\root\a\..\b", r"C:\root", true));
        assert!(!same_or_under_with(r"C:\root\a\..\..\b", r"C:\root", true));
        // leaves and comes back: the same place, accepted
        assert!(same_or_under_with(r"C:\root\..\root\a", r"C:\root", true));
        // a bare `..` above the root cannot climb into a match
        assert!(!same_or_under_with(r"C:\..\root", r"C:\root", true));
    }

    #[test]
    fn a_relative_folder_escaping_the_root_is_refused_with_both_paths_named() {
        let base = std::env::temp_dir().join(format!("a72-names-{}", uuid::Uuid::new_v4()));
        let root = base.join("root");
        std::fs::create_dir_all(&root).unwrap();
        // a clean relative folder passes and comes back canonical
        let ok = ensure_folder_within_root(&root, &root.join("Videos/2024")).unwrap();
        assert!(ok.starts_with(std::fs::canonicalize(&root).unwrap()));
        assert!(ok.ends_with("Videos/2024"));
        // a traversing relative folder is refused and NAMES both paths
        let err = ensure_folder_within_root(&root, &root.join("../outside")).unwrap_err();
        assert!(err.starts_with("path-escape:"), "{err}");
        assert!(
            err.contains(std::fs::canonicalize(&root).unwrap().to_str().unwrap()),
            "{err}"
        );
        assert!(err.contains("escapes the downloads root"), "{err}");
        // deep escape (a/../..) refused too
        let err2 =
            ensure_folder_within_root(&root, &root.join("a/b/../../../elsewhere")).unwrap_err();
        assert!(err2.starts_with("path-escape:"), "{err2}");
        std::fs::remove_dir_all(base).ok();
    }

    #[test]
    fn a_relative_folder_is_resolved_against_the_root_not_the_process_cwd() {
        // D-cwd: the guard used to hand the RAW relative path to create_dir_all, so a
        // relative folder was created against the process cwd and the verdict changed with
        // wherever the binary happened to run from (`../../a72-escaped-target` was refused
        // by the OS with EACCES from a shallow cwd, and reached the containment check from a
        // deeper one). Now the root alone decides.
        let base = std::env::temp_dir().join(format!("a72-names-cwd-{}", uuid::Uuid::new_v4()));
        let root = base.join("root");
        std::fs::create_dir_all(&root).unwrap();
        // a plain relative subfolder lands UNDER the root, whatever the cwd is
        let ok = ensure_folder_within_root(&root, std::path::Path::new("Videos/2024")).unwrap();
        assert!(
            ok.starts_with(std::fs::canonicalize(&root).unwrap()),
            "{ok:?}"
        );
        assert!(ok.ends_with("Videos/2024"), "{ok:?}");
        // a relative escape is refused by name and creates NOTHING in the cwd
        let rel = std::path::Path::new("../../a72-names-cwd-escape");
        let err = ensure_folder_within_root(&root, rel).unwrap_err();
        assert!(err.starts_with("path-escape:"), "{err}");
        assert!(err.contains("a72-names-cwd-escape"), "{err}");
        assert!(
            !rel.exists(),
            "the guard must not create the escaped folder in the process cwd"
        );
        std::fs::remove_dir_all(base).ok();
    }

    #[test]
    fn a_traversing_folder_via_symlink_canonicalizes_inside_the_root() {
        let base = std::env::temp_dir().join(format!("a72-names-sym-{}", uuid::Uuid::new_v4()));
        let root = base.join("root");
        let outside = base.join("outside-target");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        // a symlink INSIDE the root pointing OUTSIDE: canonicalize must see through it
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        #[cfg(windows)]
        if let Err(e) = std::os::windows::fs::symlink_dir(&outside, root.join("link")) {
            // Creating a directory symlink needs SeCreateSymbolicLinkPrivilege (an elevated
            // process, or Developer Mode). A machine without it cannot run this test at all,
            // and a test that always fails is a test everyone learns to ignore: say why and
            // stop, instead of failing for a reason that is not the product's.
            eprintln!("skipped: this machine cannot create a directory symlink ({e})");
            std::fs::remove_dir_all(&base).ok();
            return;
        }
        let err = ensure_folder_within_root(&root, &root.join("link/sub")).unwrap_err();
        assert!(err.starts_with("path-escape:"), "{err}");
        // all three, or the sentence can regress through either half: what was picked,
        // where it leads, and the rule it breaks
        assert!(
            err.contains(&root.join("link").join("sub").display().to_string())
                || err.contains("link"),
            "the folder the person picked is named: {err}"
        );
        assert!(
            err.contains("outside-target"),
            "where it leads is named: {err}"
        );
        assert!(
            err.contains("escapes the downloads root"),
            "the rule it breaks is named: {err}"
        );
        // a symlink that stays inside the root passes
        let inner = root.join("real-inner");
        std::fs::create_dir_all(&inner).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&inner, root.join("in-link")).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_dir(&inner, root.join("in-link")).unwrap();
        let ok = ensure_folder_within_root(&root, &root.join("in-link")).unwrap();
        assert!(ok.starts_with(std::fs::canonicalize(&root).unwrap()));
        std::fs::remove_dir_all(base).ok();
    }

    #[test]
    fn a_relative_folder_inside_the_root_canonicalizes_and_an_absolute_outside_one_is_refused_by_the_guard(
    ) {
        // R5-TR-C-F memo: this test landed as
        // `an_absolute_local_folder_still_passes_and_stores_its_canonical_form`
        // and was RED at landing — it called `ensure_folder_within_root` with an
        // absolute folder OUTSIDE the root and expected a pass, contradicting the
        // function's own contract ("must stay INSIDE the canonical root; anything
        // else is refused"). The documented ABSOLUTE allowance lives at the add()
        // seam (which canonicalizes absolute folders on its own branch) — the pure
        // guard refuses it. The test now expresses that contract: a relative folder
        // inside the root passes canonical, an absolute folder outside is refused
        // with both paths named.
        let base = std::env::temp_dir().join(format!("a72-names-abs-{}", uuid::Uuid::new_v4()));
        let root = base.join("root");
        let abs = base.join("elsewhere-local"); // deliberately OUTSIDE the root
        std::fs::create_dir_all(&root).unwrap();
        let ok = ensure_folder_within_root(&root, &root.join("Videos")).unwrap();
        assert!(ok.starts_with(std::fs::canonicalize(&root).unwrap()));
        let err = ensure_folder_within_root(&root, &abs).unwrap_err();
        assert!(err.starts_with("path-escape:"), "{err}");
        assert!(err.contains("escapes the downloads root"), "{err}");
        // and ensure_within_root resolves a target under the root
        let t = ensure_within_root(&root, &root.join("f.bin")).unwrap();
        assert!(t.ends_with("f.bin"));
        std::fs::remove_dir_all(base).ok();
    }

    #[test]
    fn a_planted_symlink_part_file_is_refused_by_the_component_guard() {
        // R5-TR-C-F (D3 — the challenger's p1b escape): a symlink planted at the
        // part-file name passes the canonicalize guards (it resolves INSIDE the
        // root) while the pump's create(true)/write follows it wherever it points.
        let base = std::env::temp_dir().join(format!("a72-names-sym2-{}", uuid::Uuid::new_v4()));
        let root = base.join("root");
        let dl = root.join("dl");
        let outside = base.join("stolen.bin");
        std::fs::create_dir_all(&dl).unwrap();
        std::fs::write(&outside, b"victim").unwrap();
        // the planted part symlink — exactly what the pump would open
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, dl.join("f.bin.a72s0")).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(&outside, dl.join("f.bin.a72s0")).unwrap();
        let err = refuse_symlink_components(&root, &dl.join("f.bin.a72s0")).unwrap_err();
        assert!(err.starts_with("symlink-escape:"), "{err}");
        assert!(err.contains("is a symbolic link"), "{err}");
        assert!(err.contains("f.bin.a72s0"), "{err}");
        // the victim file was never touched by the REFUSAL (no write happened)
        assert_eq!(std::fs::read(&outside).unwrap(), b"victim");
        // a clean chain (folder + missing part file) passes: fresh downloads work
        refuse_symlink_components(&root, &dl.join("g.bin.a72s3")).unwrap();
        std::fs::remove_dir_all(base).ok();
    }

    #[test]
    fn a_symlinked_folder_component_in_the_chain_is_refused_too() {
        // D3 covers the PARENT components as well: a symlink planted as a folder
        // component inside the root must refuse every write beneath it.
        let base = std::env::temp_dir().join(format!("a72-names-sym3-{}", uuid::Uuid::new_v4()));
        let root = base.join("root");
        let outside = base.join("elsewhere");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, root.join("link-dir")).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_dir(&outside, root.join("link-dir")).unwrap();
        let err = refuse_symlink_components(&root, &root.join("link-dir/f.bin")).unwrap_err();
        assert!(err.starts_with("symlink-escape:"), "{err}");
        assert!(err.contains("link-dir"), "{err}");
        std::fs::remove_dir_all(base).ok();
    }
}
