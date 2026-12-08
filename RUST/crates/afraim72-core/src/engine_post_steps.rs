//! Ported from EnginePostSteps.cs — post-download OS actions and metadata marks.

pub fn open_file(path: &std::path::Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("file does not exist: {}", path.display()));
    }
    #[cfg(windows)]
    {
        // ShellExecuteW takes the path as ONE UTF-16 string: no shell, no quoting rules,
        // so a file called `a&calc.exe&.txt` opens itself and nothing else. The old
        // `cmd /C start "" <path>` ran the file name through cmd.exe, where `&` starts a
        // new command — the Open file button was a command-injection surface (audit
        // item 9). A path that is not valid UTF-16-representable is refused, never
        // replaced with an empty string.
        use std::os::windows::ffi::OsStrExt as _;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        if wide.len() <= 1 {
            return Err(format!(
                "refusing to open an empty path: {}",
                path.display()
            ));
        }
        let verb: Vec<u16> = "open\0".encode_utf16().collect();
        let rc = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                wide.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        } as isize;
        // ShellExecuteW documents a return value above 32 as success.
        if rc <= 32 {
            return Err(format!(
                "ShellExecuteW could not open {} (code {rc})",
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
