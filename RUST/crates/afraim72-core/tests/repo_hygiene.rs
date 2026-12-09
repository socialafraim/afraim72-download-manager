//! v2.18.4 — repository hygiene the audit asked for (item 7): the bridge token is a
//! bearer credential for the local RPC surface, so it must never reach the repository,
//! and the file the app writes when it runs from the tree must be ignored by name
//! rather than only by its parent folder.
//!
//! These are compile-time reads of the real files, so a future edit that drops the
//! ignore rules fails here instead of leaking a token in a commit.

const GITIGNORE: &str = include_str!("../../../../.gitignore");

#[test]
fn the_bridge_token_and_runtime_data_are_ignored_by_name() {
    for pattern in [
        "bridge-token.txt",
        "downloads.json",
        "downloads.json.corrupt-*",
        "settings.json",
        "desktop.json",
        "feedstore.json",
        "watched.json",
        "feedback.log",
        "bridge-token.txt.tmp",
        "**/bridge-token.txt.tmp",
        "**/keys/at-rest.key",
    ] {
        assert!(
            GITIGNORE.lines().any(|l| l.trim() == pattern),
            ".gitignore no longer names {pattern:?} — a run from the tree would commit it"
        );
    }
    assert!(
        GITIGNORE.lines().any(|l| l.trim() == ".afraim72-data/"),
        "the runtime data folder itself must stay ignored"
    );
}

#[cfg(unix)]
#[test]
fn the_token_file_is_owner_only_and_replaced_atomically() {
    use std::os::unix::fs::PermissionsExt as _;
    let d = std::env::temp_dir().join(format!("a72-token-{}", std::process::id() as u64 * 13 + 7));
    std::fs::create_dir_all(&d).unwrap();
    let first = afraim72_core::browser_api::generate_token();
    let path = afraim72_core::browser_api::write_bridge_token(&d, &first).unwrap();
    assert_eq!(
        path.file_name().unwrap().to_string_lossy(),
        "bridge-token.txt"
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        mode, 0o600,
        "the token must be readable by its owner only, got {mode:o}"
    );
    // a second write replaces the file in place (temp + rename, no half-written token)
    let second = afraim72_core::browser_api::generate_token();
    afraim72_core::browser_api::write_bridge_token(&d, &second).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), second);
    assert!(
        !d.join("bridge-token.txt.tmp").exists(),
        "the temp file must not be left behind"
    );
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600,
        "the replacement keeps the restriction"
    );
    std::fs::remove_dir_all(d).ok();
}

#[test]
fn the_generated_token_is_256_bits_of_hex() {
    let t = afraim72_core::browser_api::generate_token();
    assert_eq!(t.len(), 64, "{t}");
    assert!(t.chars().all(|c| c.is_ascii_hexdigit()), "{t}");
    assert_ne!(t, afraim72_core::browser_api::generate_token());
}

/// The 2.6.0 browser extension has one source (`14-EXTENSION-2.6.0`) and one copy for the
/// installer (`RUST/installer/extension/2.6.0`, which the engine also resolves next to the
/// crate when the app runs from the tree). Two hand-kept trees drift, and the drift would be
/// silent: the copy is what the installer ships. This fails on the first byte that differs.
#[test]
fn the_installer_extension_copy_matches_its_single_source() {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    fn walk(root: &Path, skip: &str) -> BTreeMap<String, Vec<u8>> {
        let mut out = BTreeMap::new();
        let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let entries = std::fs::read_dir(&dir)
                .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()));
            for entry in entries {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    if path.file_name().and_then(|n| n.to_str()) == Some(skip) {
                        continue;
                    }
                    stack.push(path);
                } else if let Ok(rel) = path.strip_prefix(root) {
                    let key = rel.to_string_lossy().replace('\\', "/");
                    out.insert(key, std::fs::read(&path).expect("read file"));
                }
            }
        }
        out
    }

    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let source = repo.join("14-EXTENSION-2.6.0");
    let copy = repo.join("RUST/installer/extension/2.6.0");
    assert!(
        source.is_dir(),
        "the extension source tree is missing: {}",
        source.display()
    );
    assert!(
        copy.is_dir(),
        "the installer's extension copy is missing: {}",
        copy.display()
    );
    let src = walk(&source, "tests");
    let dst = walk(&copy, "tests");
    let src_files: Vec<&String> = src.keys().collect();
    let dst_files: Vec<&String> = dst.keys().collect();
    assert_eq!(
        src_files, dst_files,
        "the installer's extension copy has a different file set than its source"
    );
    for (name, bytes) in &src {
        assert!(
            dst.get(name) == Some(bytes),
            "installer/extension/2.6.0/{name} differs from 14-EXTENSION-2.6.0/{name} — \
             copy the source over it instead of editing the copy"
        );
    }
}

/// Every file under the repository, minus build output and the git store.
fn repo_files(skip: &[&str]) -> Vec<(String, std::path::PathBuf)> {
    use std::path::PathBuf;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read_dir") {
            let path = entry.expect("dir entry").path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if path.is_dir() {
                if skip.contains(&name) {
                    continue;
                }
                stack.push(path);
            } else if let Ok(rel) = path.strip_prefix(&root) {
                out.push((rel.to_string_lossy().replace('\\', "/"), path));
            }
        }
    }
    out
}

/// The archive holds an older Rust experiment whose crates reuse the shipped package names
/// (`afraim72-core`, `afraim72-cli`) and whose CLI declares the binary name `afraim72` — the
/// same name the desktop shell ships under. Building it would produce an afraim72.exe that is
/// a command-line tool where the installer expects the desktop app. The archive keeps its
/// sources without any manifest, and this fails if a manifest comes back.
#[test]
fn no_manifest_outside_rust_declares_an_afraim72_package_or_binary() {
    let mut offenders = Vec::new();
    for (rel, path) in repo_files(&["target", ".git", "bin", "node_modules", ".afraim72-data"]) {
        if !rel.ends_with("Cargo.toml") || rel.starts_with("RUST/") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read manifest");
        for line in text.lines() {
            let l = line.trim();
            if l.starts_with("name = ") && l.contains("afraim72") {
                offenders.push(format!("{rel}: {l}"));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "a Cargo manifest outside RUST/ declares an afraim72 name: {offenders:?} — \
         a build there produces a binary that collides with the shipped one"
    );
}

/// Two files named `index.html` or `bridge-real.js` outside the archive means a reader (or a
/// build) can resolve to the wrong kit: the older copy was the larger one.
#[test]
fn the_shipped_kit_file_names_are_unique() {
    let files = repo_files(&["target", ".git", "bin", "node_modules", ".afraim72-data"]);
    for wanted in ["index.html", "bridge-real.js"] {
        let hits: Vec<&String> = files
            .iter()
            .filter(|(rel, _)| !rel.starts_with("archive/") && rel.ends_with(wanted))
            .map(|(rel, _)| rel)
            .collect();
        assert_eq!(
            hits.len(),
            1,
            "{wanted} must name exactly one shipped file outside archive/, found {hits:?}"
        );
    }
}

/// The program version is one number: the workspace version the engine reads through
/// `env!("CARGO_PKG_VERSION")` (About row, CLI, MCP, crash reports, web-seed user agent).
/// A build passes it to the installer with `/DAppVersion`, so the installer's own default
/// is what a build without that flag ships — it must be the same number, not a stale one.
#[test]
fn the_program_version_is_the_workspace_version_and_nothing_else() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let v = env!("CARGO_PKG_VERSION");
    assert_eq!(
        v, "0.1.0",
        "the program version is 0.1.0 (the Rust-native line); this tree reports {v}"
    );
    let iss = std::fs::read_to_string(repo.join("RUST/installer/AFRAIM72-Setup.iss"))
        .expect("read RUST/installer/AFRAIM72-Setup.iss");
    let default = iss
        .lines()
        .find_map(|l| l.trim().strip_prefix("#define AppVersion \""))
        .and_then(|rest| rest.split('"').next())
        .expect("AFRAIM72-Setup.iss must define a default AppVersion");
    assert_eq!(
        default, v,
        "the installer's default AppVersion ({default}) is not the program version ({v}): \
         a build that does not pass /DAppVersion would ship a number the About row never shows"
    );
}
