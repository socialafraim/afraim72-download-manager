//! organize — the organizational layer helpers (D14-1/2/3 + H-6): category
//! tree validation, save-path root guard (anti path-traversal), tag
//! normalization. Pure functions; the engine/bridge own the state.

use crate::settings::{CategoryCfg, Settings};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

/// Category name cap (chars, after trim).
pub const CATEGORY_NAME_MAX_CHARS: usize = 64;
/// Tag cap (chars).
pub const TAG_MAX_CHARS: usize = 32;

/// A category name must be 1..=64 chars after trim and must never carry path
/// semantics: no '/' or '\\', never exactly "..", no ASCII control chars
/// (the name ends up as a directory label and a tree key — H-6 hygiene).
pub fn validate_category_name(name: &str) -> Result<(), String> {
    let t = name.trim();
    if t.is_empty() {
        return Err("category name is empty".to_string());
    }
    let n = t.chars().count();
    if n > CATEGORY_NAME_MAX_CHARS {
        return Err(format!(
            "category name too long ({n} chars, max {CATEGORY_NAME_MAX_CHARS})"
        ));
    }
    if t == ".." {
        return Err("category name '..' is reserved (path traversal)".to_string());
    }
    if let Some(ch) = t
        .chars()
        .find(|c| matches!(c, '/' | '\\') || c.is_ascii_control())
    {
        return Err(format!("category name contains forbidden character {ch:?}"));
    }
    Ok(())
}

/// Whole-tree validation: names must be individually valid and unique
/// (case-sensitive), a parent (when set) must exist and differ from the
/// child, and the parent chain must never close a cycle (walked explicitly).
pub fn validate_category_tree(cats: &[CategoryCfg]) -> Result<(), String> {
    for c in cats {
        validate_category_name(&c.name)?;
    }
    for (i, c) in cats.iter().enumerate() {
        if cats[..i].iter().any(|o| o.name == c.name) {
            return Err(format!("duplicate category name: {}", c.name));
        }
    }
    for c in cats {
        if let Some(p) = &c.parent {
            if p == &c.name {
                return Err(format!("category {} is its own parent", c.name));
            }
            if !cats.iter().any(|o| &o.name == p) {
                return Err(format!(
                    "category {} references missing parent {}",
                    c.name, p
                ));
            }
        }
    }
    // Cycle walk: with unique, existing parents any revisit of the chain
    // above `cats.len()` hops means a closed loop (self-parents already
    // refused above; this catches A→B→A and longer rings).
    for c in cats {
        let mut cur = c.parent.clone();
        let mut hops = 0usize;
        while let Some(p) = cur {
            if p == c.name {
                return Err(format!("category cycle involving {}", c.name));
            }
            hops += 1;
            if hops > cats.len() {
                return Err(format!("category cycle involving {}", c.name));
            }
            cur = cats
                .iter()
                .find(|o| o.name == p)
                .and_then(|o| o.parent.clone());
        }
    }
    Ok(())
}

/// H-6 guard: `path` must land inside one of `roots`.
///
/// Step 1 (before any filesystem access) is a pure component check: a path
/// containing a ".." that climbs above every configured root is refused even
/// when the directories do not exist (canonicalization alone could not see
/// it). Step 2 canonicalizes `path` — when it does not exist yet, the deepest
/// existing ancestor is canonicalized and the remainder appended verbatim —
/// and requires the result to start with one canonicalized root; the refusal
/// error names the closest root. A resolved root must be a directory (or not
/// exist yet); a regular file as a save root is refused by name.
pub fn ensure_path_under_root(path: &Path, roots: &[PathBuf]) -> Result<(), String> {
    if roots.is_empty() {
        return Err("no save-path roots configured — every save path refused".to_string());
    }
    let abs_path = absolutize(path);
    if !roots
        .iter()
        .any(|r| lexically_under(&abs_path, &absolutize(r)))
    {
        return Err(format!(
            "save path {} escapes the save roots (closest root: {})",
            path.display(),
            closest_root(&abs_path, roots)
        ));
    }
    let resolved = canonical_best_effort(&abs_path)?;
    for r in roots {
        let rc = canonical_best_effort(&absolutize(r))?;
        if rc.exists() && !rc.is_dir() {
            return Err(format!("save root is not a directory: {}", rc.display()));
        }
        if resolved.starts_with(&rc) {
            return Ok(());
        }
    }
    Err(format!(
        "save path {} resolves outside the save roots (closest root: {})",
        path.display(),
        closest_root(&resolved, roots)
    ))
}

/// Resolve a category's destination directory (Auto-TMM baseline):
/// absolute save_path used verbatim; relative joined under downloads_dir;
/// none → downloads_dir itself.
pub fn category_save_path(cat: &CategoryCfg, settings: &Settings) -> PathBuf {
    match &cat.save_path {
        Some(p) if Path::new(p).is_absolute() => PathBuf::from(p),
        Some(p) => PathBuf::from(&settings.downloads_dir).join(p),
        None => PathBuf::from(&settings.downloads_dir),
    }
}

/// The category's resolved save path must stay inside the configured roots.
pub fn validate_save_path(cat: &CategoryCfg, settings: &Settings) -> Result<(), String> {
    let p = category_save_path(cat, settings);
    let roots: Vec<PathBuf> = settings.save_roots.iter().map(PathBuf::from).collect();
    ensure_path_under_root(&p, &roots)
}

/// Trim, collapse internal whitespace runs to single spaces, cap at
/// `TAG_MAX_CHARS` chars. Case is kept (tags are user-facing labels).
pub fn normalize_tag(raw: &str) -> String {
    let mut out = String::new();
    let mut pending_ws = false;
    for ch in raw.trim().chars() {
        if ch.is_whitespace() {
            // collapse runs; never emit a leading space
            pending_ws = !out.is_empty();
        } else {
            if pending_ws {
                out.push(' ');
                pending_ws = false;
            }
            out.push(ch);
        }
    }
    if out.chars().count() > TAG_MAX_CHARS {
        out.chars().take(TAG_MAX_CHARS).collect()
    } else {
        out
    }
}

/// Exact (case-sensitive) lookup by name — mirrors tree uniqueness rules.
pub fn find_category<'a>(cats: &'a [CategoryCfg], name: &str) -> Option<&'a CategoryCfg> {
    cats.iter().find(|c| c.name == name)
}

/// Absolute form of `p` (CWD-relative when needed) so lexical comparisons of
/// mixed absolute/relative inputs stay consistent.
fn absolutize(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(p),
            Err(_) => p.to_path_buf(),
        }
    }
}

/// Lexical containment test — pure component walk, no filesystem access.
/// Both inputs are absolute (see `absolutize`): a ".." may reduce into `root`
/// but never escape it (or climb above the filesystem root).
fn lexically_under(path: &Path, root: &Path) -> bool {
    let root_comps: Vec<Component> = root.components().collect();
    let mut stack: Vec<Component> = Vec::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if stack.pop().is_none() {
                    return false; // climbs above the filesystem root
                }
            }
            other => stack.push(other),
        }
    }
    stack.len() >= root_comps.len()
        && stack[..root_comps.len()]
            .iter()
            .zip(&root_comps)
            .all(|(a, b)| a == b)
}

/// Canonicalize `path`; when it does not exist (yet), canonicalize the
/// deepest existing ancestor and append the remaining components verbatim.
/// `.`/`..` pairs are reduced lexically against the walk stack first, so a
/// non-existent segment followed by `..` (e.g. `root/ghost/../b` with an
/// existing `root`) resolves instead of erroring — its literal ancestors do
/// not exist, but its resolved form does stay under the existing root. A
/// `..` that underflows the reduced stack is kept verbatim; `ensure_path_under_root`
/// refuses such escapes before this helper ever sees them. Canonicalize-first
/// semantics are kept: real symlinks still resolve through the OS.
fn canonical_best_effort(path: &Path) -> Result<PathBuf, String> {
    if let Ok(c) = path.canonicalize() {
        return Ok(c);
    }
    let mut reduced: Vec<OsString> = Vec::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if reduced.pop().is_none() {
                    // climbs above the deepest anchor — kept verbatim
                    reduced.push(comp.as_os_str().to_owned());
                }
            }
            other => reduced.push(other.as_os_str().to_owned()),
        }
    }
    let mut anc = PathBuf::new();
    for comp in &reduced {
        anc.push(comp);
    }
    let mut tail: Vec<OsString> = Vec::new();
    loop {
        match anc.parent() {
            Some(parent) => {
                let name = anc
                    .file_name()
                    .ok_or_else(|| format!("cannot resolve path {}", path.display()))?
                    .to_os_string();
                tail.push(name);
                anc = parent.to_path_buf();
                if let Ok(c) = anc.canonicalize() {
                    let mut out = c;
                    for comp in tail.iter().rev() {
                        out.push(comp);
                    }
                    return Ok(out);
                }
            }
            None => {
                return Err(format!(
                    "cannot resolve path {} — no existing ancestor",
                    path.display()
                ))
            }
        }
    }
}

/// The configured root sharing the longest component prefix with `path`
/// (ties → first listed). Used to make refusals actionable.
fn closest_root(path: &Path, roots: &[PathBuf]) -> String {
    let mut best = roots[0].display().to_string();
    let mut best_n = 0usize;
    for r in roots {
        let n = path
            .components()
            .zip(r.components())
            .take_while(|(a, b)| a == b)
            .count();
        if n > best_n {
            best_n = n;
            best = r.display().to_string();
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat(name: &str, parent: Option<&str>) -> CategoryCfg {
        CategoryCfg {
            name: name.to_string(),
            parent: parent.map(|p| p.to_string()),
            save_path: None,
            auto_tmm: false,
        }
    }

    #[test]
    fn category_name_rules() {
        assert!(validate_category_name("Video").is_ok());
        assert!(
            validate_category_name("  Video  ").is_ok(),
            "length is judged after trim"
        );
        assert!(validate_category_name("").is_err());
        assert!(validate_category_name("   ").is_err());
        assert!(validate_category_name("a/b").is_err());
        assert!(validate_category_name("a\\b").is_err());
        assert!(validate_category_name("..").is_err());
        assert!(validate_category_name(" .. ").is_err(), "judged after trim");
        assert!(
            validate_category_name("a..b").is_ok(),
            "only the exact name .. is reserved"
        );
        assert!(validate_category_name("a\nb").is_err());
        assert!(validate_category_name("a\u{7f}b").is_err(), "DEL refused");
        let long = "x".repeat(CATEGORY_NAME_MAX_CHARS + 1);
        let err = validate_category_name(&long).unwrap_err();
        assert!(err.contains("too long"), "{err}");
        assert!(validate_category_name(&"x".repeat(CATEGORY_NAME_MAX_CHARS)).is_ok());
    }

    #[test]
    fn tree_chain_ok_cycle_and_missing_parent_refused() {
        let chain = vec![
            cat("TV", None),
            cat("TV HD", Some("TV")),
            cat("TV HD 4K", Some("TV HD")),
        ];
        assert!(validate_category_tree(&chain).is_ok());

        let cycle = vec![cat("A", Some("B")), cat("B", Some("A"))];
        let err = validate_category_tree(&cycle).unwrap_err();
        assert!(err.contains("cycle"), "{err}");

        let long_cycle = vec![
            cat("A", Some("B")),
            cat("B", Some("C")),
            cat("C", Some("A")),
        ];
        assert!(validate_category_tree(&long_cycle).is_err());

        let missing = vec![cat("X", Some("Ghost"))];
        let err = validate_category_tree(&missing).unwrap_err();
        assert!(err.contains("missing parent"), "{err}");

        let self_parent = vec![cat("A", Some("A"))];
        assert!(validate_category_tree(&self_parent).is_err());

        let dup = vec![cat("A", None), cat("A", None)];
        let err = validate_category_tree(&dup).unwrap_err();
        assert!(err.contains("duplicate"), "{err}");

        assert!(validate_category_tree(&[]).is_ok(), "empty tree is valid");
    }

    #[test]
    fn path_guard_accepts_inside_and_refuses_escape() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();

        // inside, not yet existing (best-effort canonicalization)
        assert!(
            ensure_path_under_root(&root.join("sub").join("f.txt"), std::slice::from_ref(&root))
                .is_ok(),
            "non-existent paths under a root are accepted"
        );
        // nested existing dir
        std::fs::create_dir_all(root.join("a/b")).unwrap();
        assert!(ensure_path_under_root(&root.join("a/b"), std::slice::from_ref(&root)).is_ok());
        // the root itself is acceptable
        assert!(ensure_path_under_root(&root, std::slice::from_ref(&root)).is_ok());

        // existing escape via ..
        let err = ensure_path_under_root(&root.join("../escape"), std::slice::from_ref(&root))
            .unwrap_err();
        assert!(err.contains("closest root"), "{err}");
        // non-existent escape — refused by the component pre-check alone
        assert!(
            ensure_path_under_root(&root.join("../nope/deeper"), std::slice::from_ref(&root))
                .is_err(),
            "lexical escape refused without existing dirs"
        );
        // deep upward traversal
        assert!(
            ensure_path_under_root(&root.join("../../.."), std::slice::from_ref(&root)).is_err()
        );
        // no roots configured → refuse everything (H-6 fail-closed)
        assert!(ensure_path_under_root(&root, &[]).is_err());
    }

    #[test]
    fn path_guard_joined_paths_and_escapes() {
        // The engine joins downloads_dir onto every save_path; an escape that
        // resolves above the configured root is refused, inside paths pass.
        let base = tempfile::tempdir().unwrap();
        let rel_root = base.path().join("downloads");
        std::fs::create_dir_all(&rel_root).unwrap();
        std::fs::create_dir_all(rel_root.join("Video")).unwrap();

        assert!(
            ensure_path_under_root(&rel_root.join("Video"), std::slice::from_ref(&rel_root))
                .is_ok()
        );
        let err = ensure_path_under_root(
            &rel_root.join("../outside"),
            std::slice::from_ref(&rel_root),
        )
        .unwrap_err();
        assert!(err.contains("closest root"), "{err}");
    }

    #[test]
    fn ghost_dotdot_resolves_lexically_inside_root() {
        // Review fix 1: `root/ghost/../b` has no existing literal ancestor
        // (ghost is missing), but it reduces to root/b — under an existing
        // root it must PASS, not error.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        assert!(
            ensure_path_under_root(&root.join("ghost/../b"), std::slice::from_ref(&root)).is_ok(),
            "ghost/../b reduces lexically to root/b"
        );
        assert!(
            ensure_path_under_root(&root.join("ghost/sub/../b"), std::slice::from_ref(&root))
                .is_ok(),
            "deeper non-existent run with .. still reduces inside"
        );
        // escapes keep refusing after the change
        assert!(ensure_path_under_root(
            &root.join("ghost/../../outside"),
            std::slice::from_ref(&root)
        )
        .is_err());
    }

    #[test]
    fn file_as_save_root_is_refused() {
        // Review fix 2: a resolved save root that is a regular FILE is named
        // and refused — both as the root itself and for paths under it.
        let dir = tempfile::tempdir().unwrap();
        let file_root = dir.path().join("rootfile");
        std::fs::write(&file_root, b"x").unwrap();
        let e = ensure_path_under_root(&file_root, std::slice::from_ref(&file_root)).unwrap_err();
        assert!(e.contains("save root is not a directory"), "{e}");
        let e = ensure_path_under_root(&file_root.join("sub"), std::slice::from_ref(&file_root))
            .unwrap_err();
        assert!(e.contains("save root is not a directory"), "{e}");
        // a real directory root keeps working
        let dir_root = dir.path().join("rootdir");
        std::fs::create_dir_all(&dir_root).unwrap();
        assert!(ensure_path_under_root(&dir_root, std::slice::from_ref(&dir_root)).is_ok());
    }

    #[test]
    fn tag_normalization_rules() {
        assert_eq!(normalize_tag("  New   Series  "), "New Series");
        assert_eq!(normalize_tag("\tA\n\nB\t"), "A B");
        assert_eq!(normalize_tag("linux"), "linux", "case kept");
        assert_eq!(normalize_tag("LINUX Iso"), "LINUX Iso");
        assert_eq!(normalize_tag(""), "");
        assert_eq!(normalize_tag("   "), "");
        let long = "x".repeat(TAG_MAX_CHARS + 10);
        assert_eq!(normalize_tag(&long), "x".repeat(TAG_MAX_CHARS));
        let spaced = format!("{}  tail", "y".repeat(TAG_MAX_CHARS));
        assert_eq!(normalize_tag(&spaced), "y".repeat(TAG_MAX_CHARS));
    }

    #[test]
    fn category_save_path_relative_vs_absolute() {
        let settings = Settings::default(); // downloads_dir "downloads", roots ["downloads"]
        let rel = CategoryCfg {
            name: "Movies".into(),
            parent: None,
            save_path: Some("movies".into()),
            auto_tmm: true,
        };
        assert_eq!(
            category_save_path(&rel, &settings),
            PathBuf::from("downloads").join("movies"),
            "relative save_path joins downloads_dir"
        );
        let abs = CategoryCfg {
            name: "Incoming".into(),
            parent: None,
            save_path: Some("/data/incoming".into()),
            auto_tmm: false,
        };
        assert_eq!(
            category_save_path(&abs, &settings),
            PathBuf::from("/data/incoming"),
            "absolute save_path used verbatim"
        );
        let none = CategoryCfg {
            name: "Video".into(),
            parent: None,
            save_path: None,
            auto_tmm: false,
        };
        assert_eq!(
            category_save_path(&none, &settings),
            PathBuf::from("downloads"),
            "no save_path → downloads_dir"
        );
        // Guard integration: relative path under the root passes, traversal
        // and out-of-root absolutes are refused.
        assert!(validate_save_path(&rel, &settings).is_ok());
        assert!(validate_save_path(&none, &settings).is_ok());
        let escape = CategoryCfg {
            name: "Sneak".into(),
            parent: None,
            save_path: Some("../../etc".into()),
            auto_tmm: false,
        };
        assert!(
            validate_save_path(&escape, &settings).is_err(),
            "relative traversal out of downloads_dir refused"
        );
        assert!(validate_save_path(&abs, &settings).is_err());
    }

    #[test]
    fn find_category_is_exact_case_sensitive() {
        let cats = vec![cat("TV", None), cat("TV HD", Some("TV"))];
        assert!(find_category(&cats, "TV HD").is_some());
        assert!(find_category(&cats, "tv hd").is_none());
        assert!(find_category(&cats, "Nope").is_none());
    }
}
