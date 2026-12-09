//! chrome/ ↔ firefox/ tree parity — the extension ships ONE feature set to two
//! browser targets. The two trees must contain the SAME relative file names.
//!
//! Known, documented exceptions (verified by these tests, not assumed):
//! - NAME level: none — both trees carry exactly the same 13 names.
//! - BYTE level: manifest.json differs (Chrome MV3 vs Firefox MV2 — different
//!   manifest_version/background keys by design). Every other file is
//!   byte-identical between the two browsers (one-source, api-alias JS).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn installer_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../installer/extension/2.6.0")
}

fn names(root: &Path) -> BTreeSet<String> {
    fn rec(dir: &Path, rel: &str, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).expect("read_dir") {
            let entry = entry.expect("dir entry");
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let child_rel = if rel.is_empty() {
                name
            } else {
                format!("{rel}/{name}")
            };
            if p.is_dir() {
                rec(&p, &child_rel, out);
            } else {
                out.push(child_rel);
            }
        }
    }
    let mut out = Vec::new();
    rec(root, "", &mut out);
    out.into_iter().collect()
}

#[test]
fn chrome_and_firefox_trees_have_the_same_relative_file_names() {
    // parity guard: no browser drift in the file inventory (13 names each)
    let root = installer_root();
    let chrome = names(&root.join("chrome"));
    let firefox = names(&root.join("firefox"));
    assert_eq!(chrome.len(), 13, "chrome tree inventory");
    assert_eq!(firefox.len(), 13, "firefox tree inventory");
    let only_in_chrome: Vec<_> = chrome.difference(&firefox).collect();
    let only_in_firefox: Vec<_> = firefox.difference(&chrome).collect();
    assert!(
        only_in_chrome.is_empty() && only_in_firefox.is_empty(),
        "name drift — chrome-only: {only_in_chrome:?}, firefox-only: {only_in_firefox:?}"
    );
}

#[test]
fn shared_files_are_byte_identical_except_the_documented_manifest_exception() {
    let root = installer_root();
    for name in names(&root.join("chrome")) {
        let c = fs::read(root.join("chrome").join(&name)).expect("read chrome");
        let f = fs::read(root.join("firefox").join(&name)).expect("read firefox");
        if name == "manifest.json" {
            // EXPECTED EXCEPTION: MV3 (chrome.action, service_worker) vs MV2
            // (browser.browserAction-ish keys) — by design, one browser each.
            assert_ne!(
                c, f,
                "manifest.json is expected to differ between the targets"
            );
        } else {
            assert_eq!(
                c, f,
                "{name} must stay byte-identical across chrome/ and firefox/"
            );
        }
    }
}
