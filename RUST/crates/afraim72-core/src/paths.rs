//! One path resolver for every entry point (R8: closes audit item D-1) and the
//! Windows extended-length helper (R8: closes audit item D-10).
//!
//! Resolution order for the data directory:
//! 1. `AFRAIM72_DATA_DIR` when set and non-empty (relative values are anchored
//!    under the home directory — the working directory is NEVER a data root),
//! 2. a `portable.marker` file beside the executable → `<exe dir>/.afraim72-data`,
//! 3. the platform per-user application-data base (`%LOCALAPPDATA%` on Windows,
//!    `XDG_DATA_HOME`/`$HOME/.local/share` on Unix) → `<base>/Afraim72`,
//! 4. `<exe dir>/.afraim72-data` (absolute, next to the exe — the last resort is
//!    never the cwd, enforced by a test),
//! 5. `<home>/.afraim72-data`, and if even the home directory is unknown,
//!    `<temp dir>/.afraim72-data` (always absolute).
//!
//! Every entry point (CLI, web server, desktop surface, protocol handler) calls
//! the same resolver, so the same profile is found from any working directory.

use std::path::{Path, PathBuf};

fn non_empty(p: Option<std::ffi::OsString>) -> Option<PathBuf> {
    match p {
        Some(v) if !v.is_empty() => Some(PathBuf::from(v)),
        _ => None,
    }
}

/// Directory holding the running executable (None if `current_exe` fails).
pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(|p| p.to_path_buf())
}

fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        non_empty(std::env::var_os("USERPROFILE")).filter(|p| p.is_absolute())
    }
    #[cfg(not(windows))]
    {
        non_empty(std::env::var_os("HOME")).filter(|p| p.is_absolute())
    }
}

#[cfg(windows)]
fn platform_base() -> Option<PathBuf> {
    non_empty(std::env::var_os("LOCALAPPDATA")).filter(|p| p.is_absolute())
}

#[cfg(not(windows))]
fn platform_base() -> Option<PathBuf> {
    if let Some(xdg) = non_empty(std::env::var_os("XDG_DATA_HOME")) {
        if xdg.is_absolute() {
            return Some(xdg);
        }
    }
    home_dir().map(|h| h.join(".local/share"))
}

fn app_subdir() -> &'static str {
    #[cfg(windows)]
    {
        "Afraim72"
    }
    #[cfg(not(windows))]
    {
        "afraim72"
    }
}

fn absolutize(p: PathBuf) -> PathBuf {
    if p.is_absolute() {
        return p;
    }
    // A relative override is anchored under the home directory (then temp):
    // never silently against the working directory (audit D-1).
    if let Some(home) = home_dir() {
        return home.join(p);
    }
    std::env::temp_dir().join(p)
}

/// The pure decision the env wrappers drive — testable on every platform.
pub fn resolve_data_dir(
    env_override: Option<PathBuf>,
    exe_dir: Option<PathBuf>,
    platform_dir: Option<PathBuf>,
) -> PathBuf {
    if let Some(d) = env_override.filter(|p| !p.as_os_str().is_empty()) {
        return absolutize(d);
    }
    if let Some(ed) = &exe_dir {
        if ed.join("portable.marker").is_file() {
            return absolutize(ed.join(".afraim72-data"));
        }
    }
    if let Some(base) = platform_dir {
        return absolutize(base.join(app_subdir()));
    }
    if let Some(ed) = &exe_dir {
        return absolutize(ed.join(".afraim72-data"));
    }
    if let Some(home) = home_dir() {
        return home.join(".afraim72-data");
    }
    std::env::temp_dir().join(".afraim72-data")
}

/// The one resolver every entry point uses.
pub fn data_dir() -> PathBuf {
    resolve_data_dir(
        non_empty(std::env::var_os("AFRAIM72_DATA_DIR")),
        exe_dir(),
        platform_base(),
    )
}

/// Pure string transform behind [`to_extended`]: adds the Windows
/// extended-length prefix `\\?\` (UNC form `\\?\UNC\`), normalizes `/` to `\`,
/// leaves already-extended and relative paths untouched.
// reason: used by to_extended on Windows; tested on every platform (the pure
// transform is cross-platform testable by design)
#[allow(dead_code)]
fn extended_str(s: &str) -> String {
    if s.starts_with(r"\\?\") {
        return s.to_string();
    }
    if let Some(rest) = s.strip_prefix(r"\\") {
        return format!(r"\\?\UNC\{}", rest.replace('/', r"\"));
    }
    if s.starts_with('\\')
        || s.contains(':') && {
            // drive-absolute like C:\... or C:/... (a bare "C" without ":" never matches)
            let bytes = s.as_bytes();
            bytes.len() >= 2 && bytes[1] == b':'
        }
    {
        return format!(r"\\?\{}", s.replace('/', r"\"));
    }
    s.to_string()
}

/// Adds `\\?\` on Windows so paths beyond MAX_PATH (260 chars) reach the
/// filesystem; identity elsewhere. Relative paths pass through unchanged —
/// callers hand this ABSOLUTE user-facing paths only.
pub fn to_extended(p: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(extended_str(&p.as_os_str().to_string_lossy()))
    }
    #[cfg(not(windows))]
    {
        p.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ed(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("a72-paths-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn env_override_wins_and_relative_override_is_anchored_away_from_the_cwd() {
        let abs = ed("env-abs");
        let got = resolve_data_dir(Some(abs.clone()), Some(ed("unused")), None);
        assert_eq!(got, abs);
        let got2 = resolve_data_dir(Some(PathBuf::from("rel-profile")), Some(ed("unused")), None);
        assert!(
            got2.is_absolute(),
            "relative env override must be absolutized"
        );
        assert!(
            !got2.starts_with(std::env::current_dir().unwrap()),
            "the cwd is never a data root"
        );
        assert!(got2.ends_with("rel-profile"));
    }

    #[test]
    fn portable_marker_beside_the_exe_beats_the_platform_dir() {
        let d = ed("portable");
        std::fs::write(d.join("portable.marker"), b"").unwrap();
        let got = resolve_data_dir(None, Some(d.clone()), Some(ed("platform-base")));
        assert_eq!(got, d.join(".afraim72-data"));
    }

    #[test]
    fn platform_dir_is_used_when_no_override_and_no_marker() {
        let base = ed("platform-base");
        let got = resolve_data_dir(None, Some(ed("no-marker")), Some(base.clone()));
        assert_eq!(got, base.join(app_subdir()));
    }

    #[test]
    fn the_last_resort_is_next_to_the_exe_not_the_cwd() {
        let d = ed("last-resort");
        let got = resolve_data_dir(None, Some(d.clone()), None);
        assert_eq!(got, d.join(".afraim72-data"));
        assert!(got.is_absolute());
    }

    #[test]
    fn the_answer_is_always_absolute_even_with_no_environment_at_all() {
        // neither exe dir nor platform dir nor home — temp dir must catch it
        let got = resolve_data_dir(None, None, None);
        assert!(got.is_absolute(), "got {got:?}");
    }

    #[cfg(not(windows))]
    #[test]
    fn to_extended_is_identity_off_windows() {
        let p = PathBuf::from("/tmp/a/nice/path.bin");
        assert_eq!(to_extended(&p), p);
    }

    #[test]
    fn extended_str_handles_root_unc_extended_and_relative() {
        assert_eq!(extended_str(r"\\?\C:\long\path"), r"\\?\C:\long\path");
        assert_eq!(
            extended_str(r"\\server\share\f.bin"),
            r"\\?\UNC\server\share\f.bin"
        );
        assert_eq!(
            extended_str(r"C:/Users/x/very long/f.bin"),
            r"\\?\C:\Users\x\very long\f.bin"
        );
        assert_eq!(extended_str(r"C:\Users\x\f.bin"), r"\\?\C:\Users\x\f.bin");
        assert_eq!(extended_str("relative/f.bin"), "relative/f.bin");
    }
}
