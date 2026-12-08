//! The one data folder every AFRAIM72 binary uses.
//!
//! Owner decision (2026-12-08): the data folder is ABSOLUTE and never depends on the
//! current working directory. Before this module each binary answered the question
//! differently - the web server used `%LOCALAPPDATA%\Afraim72`, the desktop shell used
//! `<exe dir>\.afraim72-data`, and the CLI used a cwd-relative `.afraim72-data` - so a
//! CLI started from any other folder guarded a pidfile nobody wrote, and the shell could
//! show an empty list while the server held the downloads.
//!
//! Resolution order:
//! 1. `AFRAIM72_DATA_DIR` (explicit wins, even when it is relative);
//! 2. a `portable` marker next to the executable -> `<exe dir>\.afraim72-data`;
//! 3. `%LOCALAPPDATA%\Afraim72` on Windows, `$XDG_DATA_HOME/afraim72` then
//!    `~/.local/share/afraim72` elsewhere;
//! 4. last resort, when none of those variables is set: `<exe dir>\.afraim72-data`.
//!    Absolute like every other answer, so the folder never follows the current
//!    working directory.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Environment variable that overrides the data folder.
pub const DATA_DIR_ENV: &str = "AFRAIM72_DATA_DIR";
/// Environment variable that overrides the web kit folder.
pub const WEB_DIR_ENV: &str = "AFRAIM72_WEB_DIR";
/// Folder name used for a portable copy and as the last-resort default (always joined to
/// the executable's folder, never to the current working directory).
pub const PORTABLE_DIR: &str = ".afraim72-data";

/// Directory the running executable lives in, or `.` when it cannot be read.
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The data folder for this process: the override when set and non-empty, otherwise the
/// default for the executable's folder.
pub fn data_dir() -> PathBuf {
    resolve(&exe_dir(), std::env::var_os(DATA_DIR_ENV))
}

/// Default data folder for a given executable folder (no environment involved).
pub fn default_data_dir_for(exe_dir: &Path) -> PathBuf {
    if exe_dir.join("portable").exists() || exe_dir.join("portable.txt").exists() {
        return exe_dir.join(PORTABLE_DIR);
    }
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("Afraim72");
        }
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(profile)
                .join("AppData")
                .join("Local")
                .join("Afraim72");
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(xdg).join("afraim72");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("afraim72");
        }
    }
    // Neither LOCALAPPDATA nor USERPROFILE (a stripped-down or service environment): the
    // honest last resort is the folder the executable lives in, NOT a cwd-relative path,
    // which would put the data wherever the process happened to be started.
    fallback_data_dir_for(exe_dir)
}

/// The last-resort data folder: `<exe dir>\.afraim72-data`, always absolute for an
/// absolute executable folder. Split out so the fallback is testable without mutating the
/// process environment.
pub fn fallback_data_dir_for(exe_dir: &Path) -> PathBuf {
    exe_dir.join(PORTABLE_DIR)
}

/// Pure resolver: `override_dir` is what `AFRAIM72_DATA_DIR` held, if anything.
pub fn resolve(exe_dir: &Path, override_dir: Option<OsString>) -> PathBuf {
    match override_dir {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => default_data_dir_for(exe_dir),
    }
}

/// The default data folder of this process.
pub fn default_data_dir() -> PathBuf {
    default_data_dir_for(&exe_dir())
}

/// Web kit folder for a given executable folder: `<exe dir>\web` when it holds an
/// `index.html`, otherwise a plain `web` (the historical cwd-relative answer).
pub fn default_web_dir_for(exe_dir: &Path) -> PathBuf {
    let beside_exe = exe_dir.join("web");
    if beside_exe.join("index.html").is_file() {
        return beside_exe;
    }
    PathBuf::from("web")
}

/// The web kit folder for this process: the override when set and non-empty, otherwise
/// the kit next to the executable.
pub fn web_dir() -> PathBuf {
    resolve_web_dir(&exe_dir(), std::env::var_os(WEB_DIR_ENV))
}

/// Pure web-dir resolver: `override_dir` is what `AFRAIM72_WEB_DIR` held, if anything.
pub fn resolve_web_dir(exe_dir: &Path, override_dir: Option<OsString>) -> PathBuf {
    match override_dir {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => default_web_dir_for(exe_dir),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "a72-paths-{tag}-{}",
            std::process::id() as u64 * 31 + tag.len() as u64
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_override_wins_over_every_default() {
        let exe = temp_dir("override");
        let got = resolve(&exe, Some(OsString::from("D:\\afraim-data")));
        assert_eq!(got, PathBuf::from("D:\\afraim-data"));
        std::fs::remove_dir_all(&exe).ok();
    }

    #[test]
    fn an_empty_override_is_not_an_override() {
        let exe = temp_dir("empty-override");
        assert_eq!(
            resolve(&exe, Some(OsString::new())),
            default_data_dir_for(&exe)
        );
        std::fs::remove_dir_all(&exe).ok();
    }

    #[test]
    fn the_last_resort_is_next_to_the_exe_not_the_cwd() {
        let exe = temp_dir("last-resort");
        let d = fallback_data_dir_for(&exe);
        assert_eq!(d, exe.join(PORTABLE_DIR));
        assert!(d.is_absolute(), "{d:?} must be absolute");
        assert_ne!(
            d,
            PathBuf::from(PORTABLE_DIR),
            "{d:?} must not be cwd-relative"
        );
        std::fs::remove_dir_all(&exe).ok();
    }

    #[test]
    fn a_portable_marker_keeps_the_data_next_to_the_exe() {
        let exe = temp_dir("portable");
        std::fs::write(exe.join("portable"), b"").unwrap();
        assert_eq!(resolve(&exe, None), exe.join(PORTABLE_DIR));
        std::fs::remove_dir_all(&exe).ok();
    }

    #[test]
    fn the_default_never_points_at_the_current_working_directory() {
        // No marker, no override: on Windows that is an absolute LOCALAPPDATA path, and
        // anywhere else an absolute XDG/HOME path. A relative answer would silently
        // depend on where the process was started.
        let exe = temp_dir("plain");
        let d = default_data_dir_for(&exe);
        assert!(d.is_absolute(), "{d:?} must be absolute");
        assert_ne!(
            d,
            PathBuf::from(PORTABLE_DIR),
            "{d:?} must not be cwd-relative"
        );
        std::fs::remove_dir_all(&exe).ok();
    }

    #[test]
    fn the_web_kit_is_found_next_to_the_exe_not_the_cwd() {
        // The CLI spawns the server without setting a working directory, so a
        // cwd-relative "web" made the page 404 whenever the user started the app from
        // anywhere but its own folder.
        let exe = temp_dir("webdir");
        assert_eq!(default_web_dir_for(&exe), PathBuf::from("web"));
        std::fs::create_dir_all(exe.join("web")).unwrap();
        std::fs::write(exe.join("web").join("index.html"), b"<html></html>").unwrap();
        assert_eq!(default_web_dir_for(&exe), exe.join("web"));
        assert_eq!(
            resolve_web_dir(&exe, Some(OsString::from("D:\\kit"))),
            PathBuf::from("D:\\kit")
        );
        std::fs::remove_dir_all(&exe).ok();
    }
}
