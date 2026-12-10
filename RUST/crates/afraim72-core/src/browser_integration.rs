//! Ported from BrowserIntegration.cs — where the extension installs are recorded and
//! where the "Copy extension" ZIP lands.
//!
//! R5-TR-E additions (items 39/42, matrix rows 62/65):
//!  - `install_native_host` — REAL native-messaging install: Linux writes the
//!    `afraim72.host.json` manifests into the five known `NativeMessagingHosts`
//!    dirs plus an executable launcher sh; Windows builds the exact HKCU
//!    `reg.exe add` commands (executed only on Windows, captured honestly).
//!  - the 2.6.0 extension package service (`extension_package_dir` /
//!    `serve_extension_package` / `copy_extension_package`) for "Copy extension".

use std::path::{Path, PathBuf};

// used by the cfg(windows) reg.exe spawn below — the import is platform-gated
#[cfg(windows)]
use crate::process_runner::NoWindow;
pub fn integration_dir(data_dir: &std::path::Path) -> PathBuf {
    let dir = data_dir.join("browser-integration");
    std::fs::create_dir_all(&dir).ok();
    dir
}

/// Writes the native-messaging host manifest for a browser (Chromium-family JSON).
pub fn write_host_manifest(
    data_dir: &std::path::Path,
    browser: &str,
    extension_id: &str,
    host_exe: &str,
) -> Result<PathBuf, String> {
    let dir = integration_dir(data_dir);
    let manifest = serde_json::json!({
        "name": "afraim72.host",
        "description": "AFRAIM72 Download Manager native messaging host",
        "path": host_exe,
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{extension_id}/")]
    });
    let path = dir.join(format!("{browser}-afraim72.host.json"));
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(path)
}

// ---------------------------------------------------------------------------
// R5-TR-E (item 39): the 2.6.0 extension identity + real native-messaging
// manifest writer. The Chrome id below is DERIVED from the public key embedded
// in installer/extension/2.6.0/chrome/manifest.json ("key" field) — SHA-256 of
// the SPKI DER, first 16 bytes, nibbles mapped to a..p. It is the REAL id the
// browser assigns to that unpacked package (deterministic); the private key is
// intentionally not stored (dev/unpacked distribution — a Web Store build would
// be assigned a different id and allowed_origins must be regenerated then).
// ---------------------------------------------------------------------------

pub const EXTENSION_PACKAGE_VERSION: &str = "2.6.0";
pub const CHROME_EXTENSION_ID_2_6_0: &str = "ncefmpafebomhmipfgdofadimieeckhn";
pub const FIREFOX_GECKO_ID: &str = "afraim72-connector@afraim72.dev";
pub const NATIVE_HOST_NAME: &str = "afraim72.host";

/// The five browser targets item 39 installs into (Linux NativeMessagingHosts
/// convention; order §3 step 1 names exactly these five).
pub const INSTALL_TARGETS: [&str; 5] = ["chromium", "chrome", "edge", "brave", "firefox"];

fn normalize_target(browser: &str) -> String {
    browser.trim().to_ascii_lowercase()
}

/// Pure mapping browser → its NativeMessagingHosts dir under a GIVEN home.
/// Tests always pass a temp home — the real user dirs are never touched from tests.
pub fn native_messaging_dir(browser: &str, home: &Path) -> PathBuf {
    match normalize_target(browser).as_str() {
        "chrome" => home.join(".config/google-chrome/NativeMessagingHosts"),
        "chromium" => home.join(".config/chromium/NativeMessagingHosts"),
        "edge" => home.join(".config/microsoft-edge/NativeMessagingHosts"),
        "brave" => home.join(".config/BraveSoftware/Brave-Browser/NativeMessagingHosts"),
        "firefox" => home.join(".mozilla/native-messaging-hosts"),
        // unknown browsers never reach here (refused by name upstream)
        other => home.join(format!(".config/{other}/NativeMessagingHosts")),
    }
}

/// Family-correct native-messaging manifest: Chromium uses `allowed_origins`,
/// Firefox uses `allowed_extensions`. Both carry name/path/type exactly as the
/// browser contract requires.
pub fn native_messaging_manifest(
    browser: &str,
    host_path: &str,
    chrome_extension_id: &str,
    firefox_extension_id: &str,
) -> serde_json::Value {
    let is_firefox = normalize_target(browser) == "firefox";
    let mut manifest = serde_json::json!({
        "name": NATIVE_HOST_NAME,
        "description": "AFRAIM72 Download Manager native messaging host",
        "path": host_path,
        "type": "stdio",
    });
    if is_firefox {
        manifest["allowed_extensions"] = serde_json::json!([firefox_extension_id]);
    } else {
        manifest["allowed_origins"] =
            serde_json::json!([format!("chrome-extension://{chrome_extension_id}/")]);
    }
    manifest
}

/// Writes the family-correct manifest to `dir` as `<name>.json` (the file name
/// browsers require inside NativeMessagingHosts dirs).
pub fn write_native_messaging_manifest(
    dir: &Path,
    browser: &str,
    host_path: &str,
    chrome_extension_id: &str,
    firefox_extension_id: &str,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("create_dir_all {} failed: {e}", dir.display()))?;
    let manifest = native_messaging_manifest(
        browser,
        host_path,
        chrome_extension_id,
        firefox_extension_id,
    );
    let path = dir.join(format!("{NATIVE_HOST_NAME}.json"));
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("write {} failed: {e}", path.display()))?;
    Ok(path)
}

/// The launcher the Linux manifests point at: it exports the data dir (defaulting
/// to ~/.afraim72-data) and execs the real host entry (`afraim72-cli --native-host`).
pub fn linux_launcher_script(host_exe: &Path) -> String {
    format!(
        "#!/bin/sh\n\
         # AFRAIM72 native-messaging host launcher (written by `install-native-host`, item 39).\n\
         export AFRAIM72_DATA_DIR=\"${{AFRAIM72_DATA_DIR:-$HOME/.afraim72-data}}\"\n\
         exec \"{}\" --native-host\n",
        host_exe.display()
    )
}

/// The exact HKCU `reg add` commands for one browser's NativeMessagingHosts key
/// (item 39, Windows half). Pure string builder — recorded verbatim in the report
/// and executed ONLY on Windows via std::process::Command (no unsafe anywhere).
pub fn windows_reg_add_commands(registry_root: &str, manifest_path: &Path) -> Vec<String> {
    let key = format!("{registry_root}\\{NATIVE_HOST_NAME}");
    vec![format!(
        r#"reg.exe add "{}" /ve /d "{}" /f"#,
        key,
        manifest_path.display()
    )]
}

/// Honest per-browser install report (Serialize → the CLI prints it as JSON).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct InstallReport {
    pub browser: String,
    pub manifest_path: Option<PathBuf>,
    pub registry_key: Option<String>,
    pub launcher_path: Option<PathBuf>,
    pub actions: Vec<String>,
    pub warnings: Vec<String>,
}

impl InstallReport {
    fn new(browser: &str) -> Self {
        Self {
            browser: browser.into(),
            manifest_path: None,
            registry_key: None,
            launcher_path: None,
            actions: Vec::new(),
            warnings: Vec::new(),
        }
    }
}

fn allowed_origin_warnings(browser: &str, chrome_id: &str, firefox_id: &str) -> Vec<String> {
    let is_firefox = normalize_target(browser) == "firefox";
    let empty = if is_firefox {
        firefox_id.is_empty()
    } else {
        chrome_id.is_empty()
    };
    if !empty {
        return Vec::new();
    }
    if is_firefox {
        vec!["allowed_extensions فارغة — أي إضافة بإسم المضيف يمكن أن تنادي (allowed_extensions empty — any extension may call the host)".into()]
    } else {
        vec!["allowed_origins فارغة — أي إضافة بإسم المضيف يمكن أن تنادي (allowed_origins empty — any extension may call the host)".into()]
    }
}

/// Item 39 core. `browser=None` installs for all five targets; an unknown browser
/// is refused BY NAME (the error lists the allowed targets). `host_exe` must exist
/// — an honest error names the missing path (the CLI passes `current_exe()`).
/// `home` is ALWAYS an explicit parameter (tests pass a temp home; the real dirs
/// are only touched when the real CLI action resolves them).
// R7 fix: `home` is consumed only by the #[cfg(unix)] branch below (measured: the
// unused-variable warning appears on x86_64-pc-windows-gnu only) — allowed there.
#[cfg_attr(windows, allow(unused_variables))]
pub fn install_native_host_with(
    data_dir: &Path,
    browser: Option<&str>,
    home: &Path,
    host_exe: &Path,
    chrome_extension_id: &str,
    firefox_extension_id: &str,
) -> Result<Vec<InstallReport>, String> {
    if !host_exe.is_file() {
        return Err(format!(
            "host exe not found at {} — the native host is the afraim72-cli binary itself (--native-host entry); build/install the workspace first (item 38)",
            host_exe.display()
        ));
    }
    let targets: Vec<String> = match browser {
        Some(b) => {
            let n = normalize_target(b);
            if !INSTALL_TARGETS.contains(&n.as_str()) {
                return Err(format!(
                    "unknown browser {b:?} — install-native-host accepts: {}",
                    INSTALL_TARGETS.join(", ")
                ));
            }
            vec![n]
        }
        None => INSTALL_TARGETS.iter().map(|s| s.to_string()).collect(),
    };
    let mut reports = Vec::new();
    for target in &targets {
        let mut report = InstallReport::new(target);
        for w in allowed_origin_warnings(target, chrome_extension_id, firefox_extension_id) {
            report.warnings.push(w);
        }
        // the record copy under the app integration dir (chrome+firefox), real ids
        match write_native_messaging_manifest(
            &integration_dir(data_dir),
            target,
            &host_exe.display().to_string(),
            chrome_extension_id,
            firefox_extension_id,
        ) {
            Ok(p) => {
                report
                    .actions
                    .push(format!("record manifest written: {}", p.display()));
                report.manifest_path = Some(p);
            }
            Err(e) => report.warnings.push(format!("record manifest failed: {e}")),
        }
        #[cfg(unix)]
        {
            // Linux: the manifest `path` points at an executable launcher; the
            // launcher exports AFRAIM72_DATA_DIR and execs the host entry.
            let dir = native_messaging_dir(target, home);
            let launcher = dir.join("afraim72-host-launcher.sh");
            std::fs::create_dir_all(&dir)
                .map_err(|e| format!("create_dir_all {} failed: {e}", dir.display()))?;
            std::fs::write(&launcher, linux_launcher_script(host_exe))
                .map_err(|e| format!("write launcher {} failed: {e}", launcher.display()))?;
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&launcher, std::fs::Permissions::from_mode(0o755))
                    .map_err(|e| format!("chmod +x {} failed: {e}", launcher.display()))?;
            }
            let manifest_path = write_native_messaging_manifest(
                &dir,
                target,
                &launcher.display().to_string(),
                chrome_extension_id,
                firefox_extension_id,
            )?;
            report.launcher_path = Some(launcher.clone());
            report.manifest_path = Some(manifest_path.clone());
            report.actions.push(format!(
                "launcher written (chmod 755): {}",
                launcher.display()
            ));
            report
                .actions
                .push(format!("manifest written: {}", manifest_path.display()));
            report.actions.push(format!(
                "guidance: if this browser profile reads another NativeMessagingHosts dir, symlink it: ln -s {} <profile-dir>/{NATIVE_HOST_NAME}.json",
                manifest_path.display()
            ));
        }
        #[cfg(windows)]
        {
            // Windows: the canonical manifest (afraim72.host.json) lives in the
            // integration dir and the HKCU key points AT THE MANIFEST (not the exe);
            // reg.exe runs for real with captured output (no unsafe anywhere).
            let manifest_path = write_native_messaging_manifest(
                &integration_dir(data_dir),
                target,
                &host_exe.display().to_string(),
                chrome_extension_id,
                firefox_extension_id,
            )?;
            report.manifest_path = Some(manifest_path.clone());
            let browsers = known_browsers();
            let entry = browsers
                .iter()
                .find(|b| b.name.eq_ignore_ascii_case(target));
            if let Some(entry) = entry {
                report.registry_key = Some(format!("{}\\{NATIVE_HOST_NAME}", entry.registry_hint));
                for cmd in windows_reg_add_commands(&entry.registry_hint, &manifest_path) {
                    report.actions.push(format!("reg: {cmd}"));
                }
                let mut cmd = std::process::Command::new("reg.exe");
                cmd.arg("add")
                    .arg(format!("{}\\{NATIVE_HOST_NAME}", entry.registry_hint))
                    .arg("/ve")
                    .arg("/d")
                    .arg(&manifest_path)
                    .arg("/f")
                    // R8 (owner defect #1): reg.exe is a worker call — no window.
                    .apply_no_window();
                match cmd.output() {
                    Ok(out) => {
                        report.actions.push(format!(
                            "reg.exe exit={} stdout={} stderr={}",
                            out.status,
                            String::from_utf8_lossy(&out.stdout).trim(),
                            String::from_utf8_lossy(&out.stderr).trim()
                        ));
                    }
                    Err(e) => report.warnings.push(format!("reg.exe failed: {e}")),
                }
            } else {
                report.warnings.push(format!(
                    "no registry hint for {target} — manifest written, key not registered"
                ));
            }
        }
        #[cfg(not(any(unix, windows)))]
        {
            report.warnings.push("unsupported platform for native-messaging install — only the record manifest was written".into());
        }
        reports.push(report);
    }
    Ok(reports)
}

/// Item 39 public entry — the REAL 2.6.0 extension ids, the real user home.
pub fn install_native_host(
    data_dir: &Path,
    browser: Option<&str>,
    host_exe: &Path,
) -> Result<Vec<InstallReport>, String> {
    install_native_host_with(
        data_dir,
        browser,
        &home_dir(),
        host_exe,
        CHROME_EXTENSION_ID_2_6_0,
        FIREFOX_GECKO_ID,
    )
}

/// `HOME`/`USERPROFILE` resolution (the order forbids a `dirs` dependency for this).
pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

// ---------------------------------------------------------------------------
// R5-TR-E (item 42): the 2.6.0 extension package service ("Copy extension").
// ---------------------------------------------------------------------------

/// Pure candidate list for the 2.6.0 package root. Precedence (order §3 step 5):
/// `AFRAIM72_EXT_DIR` → `<exe_dir>/extension/2.6.0` → (tests only) the crate-tree
/// `installer/extension/2.6.0` via CARGO_MANIFEST_DIR.
fn extension_dir_candidates(exe_dir: Option<&Path>, env_dir: Option<&str>) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(d) = env_dir {
        if !d.trim().is_empty() {
            candidates.push(PathBuf::from(d));
        }
    }
    if let Some(exe) = exe_dir {
        candidates.push(exe.join("extension").join(EXTENSION_PACKAGE_VERSION));
    }
    #[cfg(test)]
    {
        // compile-time, not the RUNTIME environment: `cargo test` does not put
        // CARGO_MANIFEST_DIR into the test process environment, so the landed
        // `std::env::var("CARGO_MANIFEST_DIR")` lookup silently dropped this candidate and
        // the package tests only passed where the exe dir happened to sit beside the
        // packages (or when someone remembered to export AFRAIM72_EXT_DIR). Resolving it
        // from the crate makes the answer independent of where the binary runs.
        candidates.push(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("..")
                .join("installer")
                .join("extension")
                .join(EXTENSION_PACKAGE_VERSION),
        );
    }
    candidates
}

/// The 2.6.0 package root — first existing candidate, else the first candidate
/// (callers report it honestly; `browser_package_dir` names every candidate).
pub fn extension_package_dir() -> PathBuf {
    let env_dir = std::env::var("AFRAIM72_EXT_DIR").ok();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let candidates = extension_dir_candidates(exe_dir.as_deref(), env_dir.as_deref());
    for c in &candidates {
        if c.is_dir() {
            return c.clone();
        }
    }
    candidates
        .first()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Resolved package dir for one browser, or an honest error listing every
/// candidate that was tried (order test: `extension_package_dir_reports_all_candidates_when_missing`).
pub fn browser_package_dir(browser: &str) -> Result<PathBuf, String> {
    let env_dir = std::env::var("AFRAIM72_EXT_DIR").ok();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    browser_package_dir_in(
        &extension_dir_candidates(exe_dir.as_deref(), env_dir.as_deref()),
        browser,
    )
}

/// Pure resolution over an explicit candidate list (testable without touching
/// process-global env — parallel tests must never race on AFRAIM72_EXT_DIR).
fn browser_package_dir_in(candidates: &[PathBuf], browser: &str) -> Result<PathBuf, String> {
    let name = normalize_target(browser);
    if name != "chrome" && name != "firefox" {
        return Err(format!(
            "unknown extension browser {browser:?} — expected \"chrome\" or \"firefox\""
        ));
    }
    for c in candidates {
        let dir = c.join(&name);
        if dir.is_dir() {
            return Ok(dir);
        }
    }
    Err(format!(
        "extension package dir for {name} not found; candidates tried: {candidates:?} — set AFRAIM72_EXT_DIR to the installer/extension/{EXTENSION_PACKAGE_VERSION} root"
    ))
}

/// Recursively collects the package files (relative, sorted — deterministic zips).
fn package_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in std::fs::read_dir(&current)
            .map_err(|e| format!("read_dir {} failed: {e}", current.display()))?
        {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Zips the 2.6.0 package for one browser IN MEMORY (Copy-extension payload).
/// The manifest inside the package must carry `"version":"2.6.0"` — anything
/// else is refused (a stale/partial package is never served). Arc names are
/// `<browser>/<relative path>` so unzipping yields a ready package folder.
pub fn serve_extension_package(browser: &str) -> Result<Vec<u8>, String> {
    serve_extension_package_from(&browser_package_dir(browser)?, browser)
}

/// Pure core of the zip service over an explicit package dir (the dir must be
/// the per-browser root, e.g. installer/extension/2.6.0/chrome).
pub fn serve_extension_package_from(package_dir: &Path, browser: &str) -> Result<Vec<u8>, String> {
    let name = normalize_target(browser);
    if name != "chrome" && name != "firefox" {
        return Err(format!(
            "unknown extension browser {browser:?} — expected \"chrome\" or \"firefox\""
        ));
    }
    let dir = package_dir.to_path_buf();
    let files = package_files(&dir)?;
    if files.is_empty() {
        return Err(format!(
            "extension package {} is empty — refusing to serve",
            dir.display()
        ));
    }
    let manifest_rel = Path::new("manifest.json");
    let manifest_path = dir.join(manifest_rel);
    let manifest_bytes = std::fs::read(&manifest_path).map_err(|e| {
        format!(
            "package manifest {} unreadable: {e}",
            manifest_path.display()
        )
    })?;
    let manifest: serde_json::Value = serde_json::from_slice(&manifest_bytes).map_err(|e| {
        format!(
            "package manifest {} is not valid JSON: {e}",
            manifest_path.display()
        )
    })?;
    if manifest["version"].as_str() != Some(EXTENSION_PACKAGE_VERSION) {
        return Err(format!(
            "package manifest version is {:?} — expected {EXTENSION_PACKAGE_VERSION}; refusing to serve a stale package from {}",
            manifest["version"].as_str().unwrap_or("(missing)"),
            dir.display()
        ));
    }
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for path in &files {
        let rel = path
            .strip_prefix(&dir)
            .map_err(|_| "package file escaped its root".to_string())?;
        if rel == manifest_rel {
            continue; // manifest written below at its canonical position
        }
        // ZIP entry names are '/'-separated by spec, whatever the host's separator is.
        // rel.display() gave "chrome\icons\icon16.png" when this ran on Windows, and a
        // reader that treats the backslash literally sees one flat file name, not a path.
        let rel_slash = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        let arc = format!("{name}/{rel_slash}");
        zip.start_file(arc, options)
            .map_err(|e| format!("zip start_file failed: {e}"))?;
        let bytes =
            std::fs::read(path).map_err(|e| format!("read {} failed: {e}", path.display()))?;
        std::io::Write::write_all(&mut zip, &bytes)
            .map_err(|e| format!("zip write failed: {e}"))?;
    }
    zip.start_file(format!("{name}/manifest.json"), options)
        .map_err(|e| format!("zip start_file failed: {e}"))?;
    std::io::Write::write_all(&mut zip, &manifest_bytes)
        .map_err(|e| format!("zip write failed: {e}"))?;
    zip.finish()
        .map_err(|e| format!("zip finish failed: {e}"))
        .map(|cursor| cursor.into_inner())
}

/// The "Copy extension" surface: writes the in-memory zip into the integration
/// dir and reports the file count it copied (order §3 step 5).
pub fn copy_extension_package(data_dir: &Path, browser: &str) -> Result<(PathBuf, usize), String> {
    let name = normalize_target(browser);
    let bytes = serve_extension_package(&name)?;
    let out = integration_dir(data_dir).join(format!(
        "afraim72-extension-{EXTENSION_PACKAGE_VERSION}-{name}.zip"
    ));
    std::fs::write(&out, &bytes).map_err(|e| format!("write {} failed: {e}", out.display()))?;
    let dir = browser_package_dir(&name)?;
    let count = package_files(&dir)?.len();
    Ok((out, count))
}

/// Registry entry describing one installed browser so the UI can target it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BrowserEntry {
    pub name: String,
    /// Where the browser stores its native-messaging registry key (HKCU path on Windows).
    pub registry_hint: String,
    pub detected: bool,
}

pub fn known_browsers() -> Vec<BrowserEntry> {
    vec![
        BrowserEntry {
            name: "Chrome".into(),
            registry_hint: r"HKCU\Software\Google\Chrome\NativeMessagingHosts".into(),
            detected: false,
        },
        BrowserEntry {
            name: "Edge".into(),
            registry_hint: r"HKCU\Software\Microsoft\Edge\NativeMessagingHosts".into(),
            detected: false,
        },
        BrowserEntry {
            name: "Brave".into(),
            registry_hint: r"HKCU\Software\BraveSoftware\Brave-Browser\NativeMessagingHosts".into(),
            detected: false,
        },
        BrowserEntry {
            name: "Firefox".into(),
            registry_hint: r"HKCU\Software\Mozilla\NativeMessagingHosts".into(),
            detected: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("a72-bint-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn integration_dir_is_created_on_demand() {
        let d = tmp("dir");
        let dir = integration_dir(&d);
        assert!(dir.exists());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn host_manifest_has_allowed_origin_and_stdio() {
        let d = tmp("man");
        let p =
            write_host_manifest(&d, "chrome", "abcdefabcdef", "/usr/bin/afraim72-host").unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
        assert_eq!(v["type"], "stdio");
        assert_eq!(v["allowed_origins"][0], "chrome-extension://abcdefabcdef/");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn the_five_target_browsers_are_listed() {
        let b = known_browsers();
        assert!(b.len() >= 4);
        assert!(b.iter().any(|x| x.name == "Firefox"));
        assert_eq!(
            INSTALL_TARGETS.len(),
            5,
            "item 39 installs into exactly five targets"
        );
    }

    // ---- R5-TR-E item 39 ------------------------------------------------------

    #[test]
    fn native_messaging_dir_maps_the_five_known_browsers_under_home() {
        let home = Path::new("/tmp/fake-home");
        assert_eq!(
            native_messaging_dir("chromium", home),
            home.join(".config/chromium/NativeMessagingHosts")
        );
        assert_eq!(
            native_messaging_dir("chrome", home),
            home.join(".config/google-chrome/NativeMessagingHosts")
        );
        assert_eq!(
            native_messaging_dir("edge", home),
            home.join(".config/microsoft-edge/NativeMessagingHosts")
        );
        assert_eq!(
            native_messaging_dir("brave", home),
            home.join(".config/BraveSoftware/Brave-Browser/NativeMessagingHosts")
        );
        assert_eq!(
            native_messaging_dir("firefox", home),
            home.join(".mozilla/native-messaging-hosts")
        );
        // case-insensitive on names
        assert_eq!(
            native_messaging_dir("Firefox", home),
            native_messaging_dir("firefox", home)
        );
    }

    #[test]
    #[cfg(unix)]
    fn install_native_host_writes_manifests_and_a_executable_launcher_on_linux() {
        let home = tmp("home");
        let data = tmp("data");
        let host_exe = home.join("afraim72-cli");
        std::fs::write(&host_exe, b"#!/bin/sh\nexit 0\n").unwrap();
        let reports = install_native_host_with(
            &data,
            None,
            &home,
            &host_exe,
            CHROME_EXTENSION_ID_2_6_0,
            FIREFOX_GECKO_ID,
        )
        .unwrap();
        assert_eq!(
            reports.len(),
            5,
            "browser=None installs for all five targets"
        );
        for report in &reports {
            let dir = native_messaging_dir(&report.browser, &home);
            let manifest_path = dir.join(format!("{NATIVE_HOST_NAME}.json"));
            assert!(
                manifest_path.is_file(),
                "manifest missing for {}: {}",
                report.browser,
                manifest_path.display()
            );
            let v: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&manifest_path).unwrap()).unwrap();
            assert_eq!(v["name"].as_str().unwrap(), NATIVE_HOST_NAME);
            assert_eq!(
                v["path"].as_str().unwrap(),
                launcher_path(&dir).display().to_string(),
                "manifest.path must point at the launcher"
            );
            assert_eq!(v["type"].as_str().unwrap(), "stdio");
            if report.browser == "firefox" {
                assert_eq!(
                    v["allowed_extensions"][0].as_str().unwrap(),
                    FIREFOX_GECKO_ID,
                    "firefox uses allowed_extensions with the REAL gecko id"
                );
                assert!(
                    v.get("allowed_origins").is_none(),
                    "firefox manifest must not carry chromium-only allowed_origins"
                );
            } else {
                assert_eq!(
                    v["allowed_origins"][0].as_str().unwrap(),
                    format!("chrome-extension://{CHROME_EXTENSION_ID_2_6_0}/"),
                    "chromium allowed_origins carry the REAL 2.6.0 id"
                );
                assert!(v.get("allowed_extensions").is_none());
            }
            let launcher = launcher_path(&dir);
            assert!(
                launcher.is_file(),
                "launcher missing for {}",
                report.browser
            );
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&launcher).unwrap().permissions().mode();
            assert_ne!(
                mode & 0o111,
                0,
                "launcher must be executable for {}",
                report.browser
            );
            let script = std::fs::read_to_string(&launcher).unwrap();
            assert!(
                script.contains("--native-host"),
                "launcher execs the real host entry"
            );
            assert!(script.contains(host_exe.display().to_string().as_str()));
            assert!(
                report.warnings.is_empty(),
                "real ids → no empty-origins warning: {:?}",
                report.warnings
            );
        }
        // idempotent re-run: same input → Ok again, files overwritten cleanly
        let again = install_native_host_with(
            &data,
            None,
            &home,
            &host_exe,
            CHROME_EXTENSION_ID_2_6_0,
            FIREFOX_GECKO_ID,
        )
        .unwrap();
        assert_eq!(again.len(), 5);
        // the record copies under the integration dir exist for every target
        // (canonical name afraim72.host.json — the name browsers require)
        let record = data
            .join("browser-integration")
            .join(format!("{NATIVE_HOST_NAME}.json"));
        assert!(record.is_file(), "{}", record.display());
        let rec: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
        assert_eq!(rec["type"].as_str().unwrap(), "stdio");
        std::fs::remove_dir_all(home).ok();
        std::fs::remove_dir_all(data).ok();
    }

    #[cfg(unix)]
    fn launcher_path(dir: &Path) -> PathBuf {
        dir.join("afraim72-host-launcher.sh")
    }

    #[test]
    #[cfg(unix)]
    fn install_native_host_warns_when_allowed_origins_are_empty() {
        let home = tmp("home-warn");
        let data = tmp("data-warn");
        let host_exe = home.join("afraim72-cli");
        std::fs::write(&host_exe, b"#!/bin/sh\nexit 0\n").unwrap();
        let reports =
            install_native_host_with(&data, Some("chrome"), &home, &host_exe, "", "").unwrap();
        assert_eq!(reports.len(), 1);
        let warning = &reports[0].warnings[0];
        assert!(
            warning.contains("allowed_origins"),
            "warning names the empty key: {warning}"
        );
        assert!(
            warning.contains("فارغة"),
            "warning is the honest order-file wording: {warning}"
        );
        // the manifest is still written (honest), but with an EMPTY origins list
        let v: serde_json::Value = serde_json::from_slice(
            &std::fs::read(
                native_messaging_dir("chrome", &home).join(format!("{NATIVE_HOST_NAME}.json")),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            v["allowed_origins"],
            serde_json::json!(["chrome-extension:///"])
        );
        std::fs::remove_dir_all(home).ok();
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    fn an_unknown_browser_is_refused_by_name() {
        let home = tmp("refuse");
        let host_exe = std::env::current_exe().unwrap(); // exists in tests
        let e = install_native_host_with(
            &tmp("refuse-data"),
            Some("opera"),
            &home,
            &host_exe,
            "id",
            "id",
        )
        .unwrap_err();
        assert!(e.contains("opera"), "error names the refused browser: {e}");
        for allowed in INSTALL_TARGETS {
            assert!(e.contains(allowed), "error lists every allowed target: {e}");
        }
        // and a missing host exe is refused honestly, naming the path
        let e2 = install_native_host_with(
            &tmp("nohost"),
            Some("chrome"),
            &home,
            Path::new("/no/such/host.exe"),
            "id",
            "id",
        )
        .unwrap_err();
        assert!(e2.contains("/no/such/host.exe"), "{e2}");
        assert!(e2.contains("not found"), "{e2}");
        std::fs::remove_dir_all(home).ok();
    }

    #[test]
    fn windows_reg_add_commands_target_the_known_hkcu_keys() {
        let cmds = windows_reg_add_commands(
            r"HKCU\Software\Google\Chrome\NativeMessagingHosts",
            Path::new(r"C:\bin\afraim72.host.json"),
        );
        assert_eq!(cmds.len(), 1);
        assert!(
            cmds[0].starts_with(
                r#"reg.exe add "HKCU\Software\Google\Chrome\NativeMessagingHosts\afraim72.host""#
            ),
            "{}",
            cmds[0]
        );
        assert!(
            cmds[0].contains(r#"/d "C:\bin\afraim72.host.json""#),
            "{}",
            cmds[0]
        );
        assert!(cmds[0].ends_with(" /f"), "{}", cmds[0]);
    }

    // ---- R5-TR-E item 42: the 2.6.0 package service ---------------------------

    #[test]
    fn extension_package_dir_reports_all_candidates_when_missing() {
        // pure candidate builder: env dir first, then exe dir, then the crate tree
        // (the CARGO_MANIFEST_DIR candidate exists only in test builds)
        let cands = extension_dir_candidates(Some(Path::new("/opt/afraim72")), Some("/custom/ext"));
        assert_eq!(
            cands.len(),
            3,
            "env + exe-dir + the test-only crate-tree candidate"
        );
        assert_eq!(
            cands[0],
            PathBuf::from("/custom/ext"),
            "AFRAIM72_EXT_DIR has precedence"
        );
        assert_eq!(cands[1], PathBuf::from("/opt/afraim72/extension/2.6.0"));
        assert!(
            cands[2].ends_with("installer/extension/2.6.0"),
            "test build resolves the crate tree: {:?}",
            cands[2]
        );
        assert!(
            cands[2].is_dir(),
            "the real 2.6.0 packages must exist in this tree"
        );
        // the honest error names every candidate tried
        let err = browser_package_dir("safari").unwrap_err();
        assert!(err.contains("chrome") && err.contains("firefox"), "{err}");
        let err2 = browser_package_dir_in(&[], "firefox").unwrap_err();
        assert!(err2.contains("not found"), "{err2}");
    }

    #[test]
    fn serve_extension_package_copies_the_full_2_6_0_tree_and_verifies_the_manifest_version() {
        // (test build) the crate-tree candidate resolves to the REAL 2.6.0 packages
        let bytes = serve_extension_package("chrome").expect("chrome package must serve");
        assert!(bytes.len() > 1000);
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_string())
            .collect();
        // A ZIP entry name is '/'-separated by spec. rel.display() rendered the host
        // separator, so a package built on Windows carried "chrome\\icons\\icon16.png"
        // and a reader that takes the backslash literally sees one flat file name.
        assert!(
            !names.iter().any(|n| n.contains('\\')),
            "no zip entry name may contain a backslash; got {names:?}"
        );
        for expected in [
            "chrome/manifest.json",
            "chrome/background.js",
            "chrome/popup.html",
            "chrome/popup.js",
            "chrome/a72_overlay.js",
            "chrome/a72_overlay.css",
            "chrome/icons/icon16.png",
        ] {
            assert!(
                names.iter().any(|n| n == expected),
                "zip must carry {expected}; got {names:?}"
            );
        }
        // the served manifest is verified 2.6.0
        let mut mf = archive.by_name("chrome/manifest.json").unwrap();
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut mf, &mut buf).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&buf).unwrap();
        assert_eq!(v["version"].as_str().unwrap(), EXTENSION_PACKAGE_VERSION);
        // a stale package (wrong version) is refused honestly — via the pure
        // core, so parallel tests never race on AFRAIM72_EXT_DIR
        let stale = tmp("stale");
        let stale_dir = stale.join("chrome");
        std::fs::create_dir_all(&stale_dir).unwrap();
        std::fs::write(
            stale_dir.join("manifest.json"),
            r#"{"manifest_version":3,"version":"2.5.0"}"#,
        )
        .unwrap();
        let err = serve_extension_package_from(&stale_dir, "chrome").unwrap_err();
        assert!(err.contains("2.6.0") && err.contains("refusing"), "{err}");
        // a truly missing candidate list is refused with every candidate named
        let err2 = browser_package_dir_in(
            &[PathBuf::from("/nope-a"), PathBuf::from("/nope-b")],
            "chrome",
        )
        .unwrap_err();
        assert!(
            err2.contains("/nope-a") && err2.contains("/nope-b"),
            "{err2}"
        );
        std::fs::remove_dir_all(stale).ok();
    }

    #[test]
    fn copy_extension_package_lands_a_zip_in_the_integration_dir_with_the_file_count() {
        let data = tmp("copy");
        let (path, count) = copy_extension_package(&data, "firefox").unwrap();
        assert!(path.is_file(), "{}", path.display());
        assert_eq!(
            count, 13,
            "11 baseline files + a72_overlay.js + a72_overlay.css"
        );
        assert!(path.to_string_lossy().contains("2.6.0-firefox"));
        std::fs::remove_dir_all(data).ok();
    }

    #[test]
    fn the_2_6_0_packages_carry_wake_exit_and_overlay_for_both_browsers() {
        for browser in ["chrome", "firefox"] {
            let dir = browser_package_dir(browser).unwrap();
            // the six expected files (brief) — plus the full 13-file completeness set
            for f in [
                "manifest.json",
                "background.js",
                "popup.html",
                "popup.js",
                "a72_overlay.js",
                "a72_overlay.css",
            ] {
                assert!(dir.join(f).is_file(), "{browser}: {f} missing");
            }
            for f in [
                "content.js",
                "content.css",
                "popup.css",
                "icons/icon16.png",
                "icons/icon32.png",
                "icons/icon48.png",
                "icons/icon128.png",
            ] {
                assert!(
                    dir.join(f).is_file(),
                    "{browser}: 2.5 baseline file {f} was dropped"
                );
            }
            let m: serde_json::Value =
                serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap();
            assert_eq!(m["version"], "2.6.0", "{browser}: manifest version");
            let js: Vec<String> = m["content_scripts"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|cs| cs["js"].as_array().unwrap().iter())
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect();
            assert!(
                js.iter().any(|s| s.contains("a72_overlay.js")),
                "{browser}: content_scripts must include a72_overlay.js"
            );
            if browser == "chrome" {
                assert_eq!(m["manifest_version"], 3);
                assert!(
                    m["background"]["service_worker"].is_string(),
                    "chrome: MV3 service_worker"
                );
            } else {
                assert_eq!(m["manifest_version"], 2);
                assert!(
                    m["background"]["scripts"].is_array(),
                    "firefox: MV2 background.scripts"
                );
                assert_eq!(
                    m["browser_specific_settings"]["gecko"]["id"],
                    FIREFOX_GECKO_ID
                );
            }
            let overlay = std::fs::read_to_string(dir.join("a72_overlay.js")).unwrap();
            assert!(
                overlay.contains("isTrusted"),
                "{browser}: overlay must guard synthetic clicks"
            );
            assert!(
                overlay.contains("attachShadow"),
                "{browser}: overlay must build a shadow root"
            );
            assert!(
                overlay.contains("mode: \"closed\""),
                "{browser}: the shadow root must be CLOSED"
            );
            let html = std::fs::read_to_string(dir.join("popup.html")).unwrap();
            assert!(
                html.contains("btnWake"),
                "{browser}: popup must carry btnWake"
            );
            assert!(
                html.contains("btnExitApp"),
                "{browser}: popup must carry btnExitApp"
            );
            assert!(
                html.contains("btnTray"),
                "{browser}: btnTray stays (hideToTray stays honest delivered:false)"
            );
        }
    }
}
