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
