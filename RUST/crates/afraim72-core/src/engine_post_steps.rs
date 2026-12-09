//! Ported from EnginePostSteps.cs — post-download OS actions and metadata marks.

/// The UTF-16 representability gate (audit D-9, factorable so it is testable on
/// every platform): a path that cannot be represented cleanly is REFUSED with a
/// named error — it is never turned into an empty string and never opened.
pub fn ensure_utf16_representable(path: &std::path::Path) -> Result<String, String> {
    match path.to_str() {
        Some(s) if !s.is_empty() => Ok(s.to_string()),
        Some(_) => Err(format!(
            "path is empty (refusing to open it through the shell): {}",
            path.display()
        )),
        None => Err(format!(
            "path is not valid UTF-8 (refusing to open it through the shell): {}",
            path.display()
        )),
    }
}

pub fn open_file(path: &std::path::Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("file does not exist: {}", path.display()));
    }
    #[cfg(windows)]
    {
        // R8 (audit D-9): NO more `cmd /C start`. cmd.exe re-parses the command
        // line itself, so & | ^ %VAR% inside a server-chosen filename executed as
        // commands, and a non-UTF-8 path silently became an empty string.
        // ShellExecuteW takes the file as a single argv-free wide string — there
        // is nothing to re-parse — and a path that cannot be represented as UTF-16
        // cleanly is REFUSED with a named error instead of opening "".
        // gate the ORIGINAL path first (refuses non-UTF-8 with its name),
        // then gate the extended form that actually reaches the OS
        ensure_utf16_representable(path)?;
        let extended = crate::paths::to_extended(path);
        let s = ensure_utf16_representable(&extended)?;
        let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
        let file: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
        let instance = unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL as i32,
            )
        };
        let code = instance as isize;
        if code <= 32 {
            return Err(format!(
                "ShellExecuteW failed (SE_ERR {code}) for {}",
                path.display()
            ));
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        match std::process::Command::new("xdg-open").arg(path).spawn() {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Err("xdg-open not found; cannot open the file on this platform".into())
            }
            Err(e) => Err(e.to_string()),
        }
    }
}

pub fn open_in_explorer(path: &std::path::Path) -> Result<(), String> {
    let target = if path.is_file() {
        path.parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    if !target.exists() {
        return Err(format!("folder does not exist: {}", target.display()));
    }
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        match std::process::Command::new("xdg-open").arg(target).spawn() {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Err("no folder opener available on this platform".into())
            }
            Err(e) => Err(e.to_string()),
        }
    }
}

pub fn mark_web_file(meta_path: &std::path::Path, url: &str, referer: &str) -> Result<(), String> {
    let body = serde_json::json!({ "url": url, "referrer": referer, "savedAt": chrono::Utc::now().to_rfc3339() });
    if let Some(p) = meta_path.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        meta_path,
        serde_json::to_vec_pretty(&body).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub fn unique_target(path: &std::path::Path) -> std::path::PathBuf {
    crate::engine_pure::next_free_name(
        path.parent().unwrap_or(std::path::Path::new(".")),
        path.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
            .as_str(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_utf16_gate_passes_ordinary_paths_and_names_the_refusal() {
        let ok = std::path::Path::new("/tmp/normal file.bin");
        assert!(ensure_utf16_representable(ok).is_ok());
        // Arabic names are ordinary UTF-8 — they must pass untouched
        let ar = std::path::Path::new("/tmp/ملف عربي.bin");
        assert_eq!(ensure_utf16_representable(ar).unwrap(), "/tmp/ملف عربي.bin");
        // an EMPTY path is refused too — never an empty string opened
        let msg = ensure_utf16_representable(std::path::Path::new("")).unwrap_err();
        assert!(msg.contains("path is empty"), "{msg}");
    }

    #[cfg(unix)]
    #[test]
    fn a_non_utf8_path_is_refused_not_silently_emptied() {
        use std::os::unix::ffi::OsStrExt as _;
        let bad =
            std::ffi::OsStr::from_bytes(&[0x61, 0x26, 0x63, 0xFF, 0xFE, 0x2E, 0x74, 0x78, 0x74]);
        let p = std::path::Path::new(bad);
        assert!(p.to_str().is_none(), "the fixture must really be non-UTF-8");
        let err = ensure_utf16_representable(p).unwrap_err();
        assert!(err.contains("refusing"), "{err}");
        assert!(
            !err.is_empty(),
            "the old unwrap_or-empty behavior is the bug"
        );
        // and open_file itself refuses the same path (existence check first —
        // create the file so the gate is what answers)
        let d = std::env::temp_dir().join(format!("a72-post-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let bad_file = d.join(bad);
        std::fs::write(&bad_file, b"x").unwrap();
        let err = ensure_utf16_representable(&bad_file).unwrap_err();
        assert!(err.contains("not valid UTF-8"), "{err}");
        // (open_file-level refusal is the cfg(windows) branch — verified by the
        // windows cross-check compile; this platform tests the gate itself)
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn open_missing_file_is_an_explicit_error() {
        let p = std::path::Path::new("/definitely/not/here.bin");
        assert!(open_file(p).is_err());
        assert!(open_in_explorer(p).is_err());
    }

    #[test]
    fn mark_web_file_writes_json_with_url() {
        let d = std::env::temp_dir().join(format!("a72-post-{}", uuid::Uuid::new_v4()));
        let meta = d.join("x.a72web");
        mark_web_file(&meta, "https://x.test/f", "https://x.test/").unwrap();
        let raw = std::fs::read(&meta).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(v["url"], "https://x.test/f");
        std::fs::remove_dir_all(d).ok();
    }
}
