//! afraim72-ext-assets — the single source of truth for the AFRAIM72 Connector
//! 2.6.0 browser extension (chrome/ + firefox/ trees).
//!
//! R10 owner mandate: ALL project code is authored in Rust. Browsers cannot run
//! Rust, so the extension JS/CSS/HTML/JSON/PNG files keep shipping BYTE-IDENTICAL
//! (pinned by `tests/byte_identity.rs` against installer/extension/2.6.0/) — but
//! Rust owns them: every shipped byte is embedded here via `include_bytes!` and
//! re-materialized on disk with [`emit_ext`]. Do NOT hand-edit the files under
//! installer/extension/2.6.0/ or files/ — treat this crate as the editor of record.
//!
//! The pure decision logic of the extension (URL capture eligibility, classify,
//! filename derivation, message routing, badge mapping, …) is ported to
//! `parity.rs` with vectors derived from the JS, cross-checked against the
//! server side (afraim72-core/src/browser_api.rs + bridge_signing.rs).

pub mod parity;

/// One embedded extension asset. `rel_path` is `<browser>/<original subpath>`,
/// e.g. `"chrome/manifest.json"`, `"firefox/icons/icon32.png"` — exactly the
/// layout used under installer/extension/2.6.0/ and `files/` in this crate.
pub struct Asset {
    pub rel_path: &'static str,
    pub bytes: &'static [u8],
}

macro_rules! ext_file {
    ($browser:literal, $sub:literal) => {
        Asset {
            rel_path: concat!($browser, "/", $sub),
            bytes: include_bytes!(concat!("../files/", $browser, "/", $sub)),
        }
    };
}

/// Every shipped extension file, byte-exact, both browser trees (26 assets).
/// NEVER `include_str!` — binary PNGs and byte-identity demand `include_bytes!`.
static ASSETS: &[Asset] = &[
    ext_file!("chrome", "a72_overlay.css"),
    ext_file!("chrome", "a72_overlay.js"),
    ext_file!("chrome", "background.js"),
    ext_file!("chrome", "content.css"),
    ext_file!("chrome", "content.js"),
    ext_file!("chrome", "manifest.json"),
    ext_file!("chrome", "popup.css"),
    ext_file!("chrome", "popup.html"),
    ext_file!("chrome", "popup.js"),
    ext_file!("chrome", "icons/icon128.png"),
    ext_file!("chrome", "icons/icon16.png"),
    ext_file!("chrome", "icons/icon32.png"),
    ext_file!("chrome", "icons/icon48.png"),
    ext_file!("firefox", "a72_overlay.css"),
    ext_file!("firefox", "a72_overlay.js"),
    ext_file!("firefox", "background.js"),
    ext_file!("firefox", "content.css"),
    ext_file!("firefox", "content.js"),
    ext_file!("firefox", "manifest.json"),
    ext_file!("firefox", "popup.css"),
    ext_file!("firefox", "popup.html"),
    ext_file!("firefox", "popup.js"),
    ext_file!("firefox", "icons/icon128.png"),
    ext_file!("firefox", "icons/icon16.png"),
    ext_file!("firefox", "icons/icon32.png"),
    ext_file!("firefox", "icons/icon48.png"),
];

/// All embedded extension assets (chrome + firefox), in stable order.
pub fn ext_assets() -> &'static [Asset] {
    ASSETS
}

/// Write every asset to `<dest_root>/<rel_path>`, creating parent directories as
/// needed. Returns the number of files written. Byte-identity is guaranteed by
/// construction (the bytes come straight from `include_bytes!`) and pinned by
/// `tests/byte_identity.rs`.
///
/// # Errors
/// Propagates any I/O error from creating directories or writing files.
pub fn emit_ext(dest_root: &std::path::Path) -> std::io::Result<usize> {
    let mut written = 0usize;
    for asset in ASSETS {
        let path = dest_root.join(asset.rel_path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, asset.bytes)?;
        written += 1;
    }
    Ok(written)
}

/// Byte-compare `<dest_root>/<rel_path>` against the embedded asset.
/// `Ok(true)` = identical, `Ok(false)` = present but differs,
/// `Err(_)` = unreadable/missing.
pub fn verify_asset(dest_root: &std::path::Path, rel_path: &str) -> std::io::Result<bool> {
    let embedded = ASSETS
        .iter()
        .find(|a| a.rel_path == rel_path)
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("no embedded asset {rel_path:?}"),
            )
        })?;
    let on_disk = std::fs::read(dest_root.join(rel_path))?;
    Ok(on_disk == embedded.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embeds_exactly_the_26_shipped_files() {
        let assets = ext_assets();
        assert_eq!(assets.len(), 26, "13 files per browser tree");
        let chrome = assets.iter().filter(|a| a.rel_path.starts_with("chrome/"));
        let firefox = assets.iter().filter(|a| a.rel_path.starts_with("firefox/"));
        assert_eq!(chrome.count(), 13);
        assert_eq!(firefox.count(), 13);
    }

    #[test]
    fn rel_paths_have_no_leading_or_trailing_slash() {
        for a in ext_assets() {
            assert!(!a.rel_path.starts_with('/'), "{}", a.rel_path);
            assert!(!a.rel_path.ends_with('/'), "{}", a.rel_path);
            assert!(!a.rel_path.is_empty());
        }
    }

    #[test]
    fn every_asset_is_nonempty() {
        for a in ext_assets() {
            assert!(!a.bytes.is_empty(), "{} embedded as empty", a.rel_path);
        }
    }

    #[test]
    fn pngs_start_with_the_png_magic() {
        for a in ext_assets() {
            if a.rel_path.ends_with(".png") {
                assert!(
                    a.bytes
                        .starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
                    "{} does not look like a PNG",
                    a.rel_path
                );
            }
        }
    }

    #[test]
    fn emit_ext_writes_all_files_then_verify_passes() {
        let dest = std::env::temp_dir().join(format!(
            "a72ext-emit-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let n = emit_ext(&dest).expect("emit");
        assert_eq!(n, 26);
        for a in ext_assets() {
            assert!(
                verify_asset(&dest, a.rel_path).expect("verify"),
                "{} mismatch right after emit",
                a.rel_path
            );
        }
        // a mutated byte must be caught
        let victim = dest.join("chrome/manifest.json");
        let mut bytes = std::fs::read(&victim).unwrap();
        bytes[0] ^= 0xFF;
        std::fs::write(&victim, &bytes).unwrap();
        assert!(!verify_asset(&dest, "chrome/manifest.json").unwrap());
        let _ = std::fs::remove_dir_all(&dest);
    }

    #[test]
    fn verify_asset_unknown_rel_path_is_an_error() {
        let dest = std::env::temp_dir();
        assert!(verify_asset(&dest, "safari/manifest.json").is_err());
    }
}
