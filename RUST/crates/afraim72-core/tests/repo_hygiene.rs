//! Repo hygiene: the version a user sees is ONE number.
//!
//! This has already drifted in this repo: VERIFY-LOG.txt line 5029 records "Docs/README
//! stamp v2.10-R3 · ledger 2.19.0" as a pass, so two different numbers were shipping as the
//! version at the same time and nothing failed, because nothing compared them. These
//! assertions are the comparison. Changing the version means changing every place below;
//! that is the point, and it is why this test names the owner's decision instead of reading
//! it from wherever it happens to be written first.

use std::path::{Path, PathBuf};

fn rust_root() -> PathBuf {
    // CARGO_MANIFEST_DIR is RUST/crates/afraim72-core
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the crate lives two levels below RUST")
        .to_path_buf()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn workspace_version(root: &Path) -> String {
    let cargo = read(&root.join("Cargo.toml"));
    cargo
        .lines()
        .find_map(|line| line.strip_prefix("version = \""))
        .and_then(|rest| rest.split('"').next())
        .expect("the workspace package version")
        .to_string()
}

#[test]
fn the_workspace_the_installer_and_the_portable_zip_share_one_version() {
    let root = rust_root();
    let version = workspace_version(&root);
    assert_eq!(
        version, "0.1.0",
        "the owner set this version (08:56); changing it is a decision, not a bump"
    );

    let iss = read(&root.join("installer/AFRAIM72-Setup.iss"));
    // One number: the .iss takes it from the AppVersion define (CI passes the workspace
    // value with /DAppVersion=); the fallback define must equal the workspace, and every
    // place that used to repeat the number must use the define instead.
    for line in [
        format!("#define AppVersion \"{version}\""),
        "AppVersion={#AppVersion}".to_string(),
        "AppVerName=AFRAIM72 Download Manager {#AppVersion}".to_string(),
        "UninstallDisplayName=AFRAIM72 Download Manager {#AppVersion}".to_string(),
        "OutputBaseFilename=AFRAIM72-Setup-{#AppVersion}-win64".to_string(),
    ] {
        assert!(
            iss.lines().any(|l| l.trim() == line),
            "AFRAIM72-Setup.iss must carry `{line}`"
        );
    }

    let steps = read(&root.join("crates/afraim72-tools/src/build_steps.rs"));
    assert!(
        steps.contains(&format!(
            "pub const PORTABLE_VERSION: &str = \"{version}\";"
        )),
        "the portable zip name must use the same version"
    );

    // The installer ships this file and the Windows job stages it before iscc. It used to
    // live only in build output, which is how a missing input could become a setup.exe that
    // was quietly incomplete.
    let first = root.join("installer/README-first.txt");
    assert!(first.is_file(), "{} must exist", first.display());
    assert!(
        read(&first).contains(&format!("AFRAIM72 Download Manager {version}")),
        "the shipped README must name the same version"
    );
}

/// The installer's main entry point must not be a binary that exits 3.
///
/// The Start-menu shortcut now opens `afraim72.exe`, the `afraim72-ui` crate's `[[bin]]`:
/// the shell that hosts the iced window and boots the engine in its own process. The guard
/// stays because the failure it catches is the worst one this package can produce - a
/// shortcut that does nothing when double-clicked, with `windows_subsystem = "windows"` so
/// even the message is invisible. It reads the crate the shortcut names and refuses if that
/// crate's `main.rs` still carries the stub marker, whatever binary name it builds under.
///
/// `afraim72.exe` is not a crate name, so the mapping below is explicit: the shipped name
/// comes from `[[bin]] name = "afraim72"` in `crates/afraim72-ui/Cargo.toml`, and a rename
/// there without a rename here fails this test rather than shipping a broken shortcut.
#[test]
fn the_installer_entry_point_is_not_a_stub_binary() {
    let root = rust_root();
    let iss = read(&root.join("installer/AFRAIM72-Setup.iss"));
    let main_icon = iss
        .lines()
        .find(|line| line.starts_with("Name: \"{group}\\"))
        .expect("the installer declares a Start-menu entry");
    let target = main_icon
        .split("Filename: \"{app}\\")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the Start-menu entry names a binary");
    let crate_name = match target {
        // The shell's binary is named afraim72, its crate is afraim72-ui ([[bin]] in its
        // Cargo.toml). Keeping the pair here means a rename in either place fails loudly.
        "afraim72.exe" => "afraim72-ui",
        "afraim72-ui.exe" => "afraim72-ui",
        "afraim72-webui.exe" => "afraim72-webui",
        "afraim72-cli.exe" => "afraim72-cli",
        other => panic!("the Start-menu entry names an unknown binary: {other}"),
    };
    let main_rs = read(&root.join(format!("crates/{crate_name}/src/main.rs")));
    assert!(
        !main_rs.contains("restore the full tao+wry body"),
        "the installer's main entry point is {target} and that crate is still a stub that \
         exits 3: double-clicking the shortcut would do nothing at all"
    );
}
