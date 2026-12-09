//! BYTE-IDENTITY PIN — the behavior lock for the R10 owner mandate.
//!
//! Walks the LIVE shipped tree (installer/extension/2.6.0/{chrome,firefox}) and
//! asserts, per file:
//!   1. the bytes embedded in this crate via include_bytes! equal the shipped
//!      bytes exactly;
//!   2. no shipped file is missing from the embed, no extra name exists;
//!   3. `emit_ext` re-materializes a directory tree whose names AND bytes are
//!      identical to the shipped tree (no missing, no extra).
//!
//! If any assertion fires, someone hand-edited the JS/CSS/HTML/JSON/PNG without
//! going through the afraim72-ext-assets crate — restore byte-identity first
//! (the browsers ship exactly these bytes; there is no "close enough").

use afraim72_ext_assets::{emit_ext, ext_assets};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The shipped tree, relative to this crate (test binaries run with CWD =
/// crates/afraim72-ext-assets, but CARGO_MANIFEST_DIR is compile-time exact).
fn installer_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../installer/extension/2.6.0")
}

/// Recursive (rel_path, bytes) listing, sorted by rel_path.
fn walk(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn rec(dir: &Path, rel: &str, out: &mut Vec<(String, Vec<u8>)>) {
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
                out.push((child_rel, fs::read(&p).expect("file read")));
            }
        }
    }
    let mut out = Vec::new();
    rec(root, "", &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn unique_temp(prefix: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "{prefix}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ))
}

#[test]
fn emitted_tree_is_byte_identical_to_the_shipped_installer_tree() {
    let inst = installer_root();
    assert!(
        inst.is_dir(),
        "installer tree missing at {}",
        inst.display()
    );

    // the shipped tree, names prefixed with the browser root exactly like Asset.rel_path
    let shipped: Vec<(String, Vec<u8>)> = walk(&inst.join("chrome"))
        .into_iter()
        .map(|(p, b)| (format!("chrome/{p}"), b))
        .chain(
            walk(&inst.join("firefox"))
                .into_iter()
                .map(|(p, b)| (format!("firefox/{p}"), b)),
        )
        .collect();
    assert_eq!(shipped.len(), 26, "13 files per browser tree");

    // 1+2: every shipped file is embedded, byte-exact, no extra names
    let embedded: BTreeSet<&str> = ext_assets().iter().map(|a| a.rel_path).collect();
    let shipped_names: BTreeSet<&str> = shipped.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(
        embedded, shipped_names,
        "embedded name set != shipped name set"
    );
    for (rel, bytes) in &shipped {
        let asset = ext_assets()
            .iter()
            .find(|a| a.rel_path == *rel)
            .unwrap_or_else(|| panic!("embedded asset missing: {rel}"));
        assert_eq!(
            asset.bytes,
            bytes.as_slice(),
            "embedded bytes differ from shipped {rel}"
        );
    }

    // 3: emit_ext re-materializes the whole tree — names and bytes, both directions
    let dest = unique_temp("a72ext-pin");
    let n = emit_ext(&dest).expect("emit_ext");
    assert_eq!(n, 26);
    let emitted = walk(&dest);
    let emitted_names: BTreeSet<&str> = emitted.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(
        emitted_names, shipped_names,
        "emitted tree has missing/extra file names"
    );
    for (rel, bytes) in &emitted {
        let shipped_entry = shipped
            .iter()
            .find(|(p, _)| p == rel)
            .unwrap_or_else(|| panic!("emitted file not in shipped tree: {rel}"));
        assert_eq!(bytes, &shipped_entry.1, "emitted bytes differ for {rel}");
    }
    let _ = fs::remove_dir_all(&dest);
}

#[test]
fn emit_ext_survives_a_preexisting_partial_destination() {
    // re-emitting over a dirty destination must overwrite to byte-identity
    let dest = unique_temp("a72ext-partial");
    fs::create_dir_all(dest.join("chrome/icons")).expect("mkdir");
    fs::write(dest.join("chrome/icons/icon16.png"), b"stale junk").expect("write junk");
    fs::write(dest.join("chrome/leftover.tmp"), b"old file").expect("write leftover");
    emit_ext(&dest).expect("re-emit");
    let shipped = installer_root();
    let icon16 = fs::read(shipped.join("chrome/icons/icon16.png")).expect("read icon16");
    assert_eq!(
        fs::read(dest.join("chrome/icons/icon16.png")).expect("reread"),
        icon16
    );
    // note: emit does NOT delete unrelated files — it is additive-by-design
    assert!(dest.join("chrome/leftover.tmp").exists());
    let _ = fs::remove_dir_all(&dest);
}
