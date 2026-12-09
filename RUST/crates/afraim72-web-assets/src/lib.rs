//! afraim72-web-assets — single source of truth for the WebUI asset files.
//!
//! The 9 files a browser requires as-is (HTML/JS/CSS under `installer/bin/web/`)
//! are embedded here byte-exactly via [`include_bytes!`] and can be re-emitted
//! to disk so the WebUI serves them **as if untouched**. Rust is the only
//! authoring surface: the copies under `files/web/` are pinned by a byte-identity
//! test against the shipped installer tree, so any edit on either side fails CI.
//!
//! * [`web_assets()`] — the embedded asset list.
//! * [`emit_web()`]   — write the tree under a destination root.
//! * [`verify_web()`] — byte-compare an emitted tree (used by the CLI `verify`
//!   subcommand and by the identity tests).
//! * [`parity`]       — pure decision logic ported 1:1 from the shipped JS
//!   (`app.js`, `bridge-real.js`), unit-tested against vectors derived from
//!   the JS source. DOM/browser-bound glue stays JS-only by design.

pub mod parity;

/// One embedded web asset, byte-identical to the shipped installer file.
#[derive(Clone, Copy, Debug)]
pub struct Asset {
    /// Path relative to the web root, e.g. `"index.html"`, `"app.js"`.
    pub rel_path: &'static str,
    /// Full byte content of the file (embedded at compile time).
    pub bytes: &'static [u8],
}

const INDEX_HTML: &[u8] = include_bytes!("../files/web/index.html");
const P1_SHELL_HTML: &[u8] = include_bytes!("../files/web/p1_shell.html");
const P2_DIALOGS_HTML: &[u8] = include_bytes!("../files/web/p2_dialogs.html");
const P3_PANELS_HTML: &[u8] = include_bytes!("../files/web/p3_panels.html");
const APP_JS: &[u8] = include_bytes!("../files/web/app.js");
const BRIDGE_REAL_JS: &[u8] = include_bytes!("../files/web/bridge-real.js");
const STYLES_CORE_CSS: &[u8] = include_bytes!("../files/web/styles-core.css");
const STYLES_SCREENS_CSS: &[u8] = include_bytes!("../files/web/styles-screens.css");
const STYLES_UI_CSS: &[u8] = include_bytes!("../files/web/styles-ui.css");

/// The complete embedded WebUI tree (9 files), in ship order.
const ASSETS: [Asset; 9] = [
    Asset {
        rel_path: "index.html",
        bytes: INDEX_HTML,
    },
    Asset {
        rel_path: "p1_shell.html",
        bytes: P1_SHELL_HTML,
    },
    Asset {
        rel_path: "p2_dialogs.html",
        bytes: P2_DIALOGS_HTML,
    },
    Asset {
        rel_path: "p3_panels.html",
        bytes: P3_PANELS_HTML,
    },
    Asset {
        rel_path: "app.js",
        bytes: APP_JS,
    },
    Asset {
        rel_path: "bridge-real.js",
        bytes: BRIDGE_REAL_JS,
    },
    Asset {
        rel_path: "styles-core.css",
        bytes: STYLES_CORE_CSS,
    },
    Asset {
        rel_path: "styles-screens.css",
        bytes: STYLES_SCREENS_CSS,
    },
    Asset {
        rel_path: "styles-ui.css",
        bytes: STYLES_UI_CSS,
    },
];

/// All embedded web assets (relative paths like `"index.html"`, `"app.js"`).
pub fn web_assets() -> &'static [Asset] {
    &ASSETS
}

/// Byte content of one embedded JS asset, for parity pins in [`parity`] tests.
pub fn app_js_bytes() -> &'static [u8] {
    APP_JS
}

/// Byte content of the embedded bridge JS asset, for parity pins in [`parity`] tests.
pub fn bridge_js_bytes() -> &'static [u8] {
    BRIDGE_REAL_JS
}

/// Directory the webui currently serves from disk (the byte-identity pin target).
///
/// Resolved relative to this crate so tests find the shipped tree in any checkout:
/// `<workspace>/installer/bin/web`.
pub fn shipped_web_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../installer/bin/web")
}

/// Write every embedded asset to `dest_root/<rel_path>`, creating directories as needed.
pub fn emit_web(dest_root: &std::path::Path) -> std::io::Result<()> {
    for asset in web_assets() {
        let path = dest_root.join(asset.rel_path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, asset.bytes)?;
    }
    Ok(())
}

/// Result row of [`verify_web`]: one asset compared against the file on disk.
#[derive(Clone, Copy, Debug)]
pub struct VerifyRow {
    /// Path relative to the web root that was checked.
    pub rel_path: &'static str,
    /// The file did not exist (or was unreadable) at the destination.
    pub missing: bool,
    /// The on-disk bytes are exactly the embedded bytes.
    pub identical: bool,
}

/// Byte-compare every embedded asset against `dest_root/<rel_path>`.
///
/// `identical` is `true` only when the on-disk file exists and matches byte-for-byte.
pub fn verify_web(dest_root: &std::path::Path) -> Vec<VerifyRow> {
    web_assets()
        .iter()
        .map(
            |asset| match std::fs::read(dest_root.join(asset.rel_path)) {
                Ok(bytes) => VerifyRow {
                    rel_path: asset.rel_path,
                    missing: false,
                    identical: bytes == asset.bytes,
                },
                Err(_) => VerifyRow {
                    rel_path: asset.rel_path,
                    missing: true,
                    identical: false,
                },
            },
        )
        .collect()
}

#[cfg(test)]
mod tests;
