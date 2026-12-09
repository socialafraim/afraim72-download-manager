//! R3 transfer (R9 line: disk guard).
//!
//! One question: how many bytes are free on the volume holding a path? The unix
//! answer is `statvfs` (the single registered FFI site of this feature, mirroring
//! the parallel line's registered pattern); the Windows answer is
//! `GetDiskFreeSpaceExW`. When the volume cannot be measured the answer is `None`
//! and the caller proceeds WITHOUT a fabricated number.

/// Free bytes on the volume of `path`, or None when it cannot be measured.
pub fn free_bytes(path: &std::path::Path) -> Option<u64> {
    #[cfg(unix)]
    {
        free_bytes_unix(path)
    }
    #[cfg(windows)]
    {
        free_bytes_windows(path)
    }
}

#[cfg(unix)]
fn free_bytes_unix(path: &std::path::Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut fs: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY (single registered FFI site): statvfs only reads the path buffer and
    // fills our own struct — no pointers outlive the call.
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut fs) };
    if rc != 0 {
        return None;
    }
    Some((fs.f_bavail as u64) * (fs.f_frsize as u64))
}

#[cfg(windows)]
fn free_bytes_windows(path: &std::path::Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    let mut free_to_caller: u64 = 0;
    // SAFETY (single registered FFI site on Windows): GetDiskFreeSpaceExW fills our
    // own u64; the path buffer outlives the call only within this function.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut free_to_caller,
        )
    };
    if ok == 0 {
        None
    } else {
        Some(free_to_caller)
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetDiskFreeSpaceExW(
        lpDirectoryName: *const u16,
        lpFreeBytesAvailableToCaller: *mut u64,
        lpTotalNumberOfBytes: *mut u64,
        lpTotalNumberOfFreeBytes: *mut u64,
    ) -> i32;
}

/// The start() guard: refuse when `needed_bytes` plus the configured floor would not
/// fit on `path`'s volume. `min_free_mb == 0` disables the guard; an unmeasurable
/// volume never fabricates a refusal.
pub fn check_room(
    path: &std::path::Path,
    needed_bytes: i64,
    min_free_mb: u64,
) -> Result<(), String> {
    if min_free_mb == 0 {
        return Ok(());
    }
    let Some(free) = free_bytes(path) else {
        return Ok(()); // honestly unknown — the guard refuses to guess
    };
    let floor = min_free_mb.saturating_mul(1024 * 1024);
    let need = (needed_bytes.max(0) as u64).saturating_add(floor);
    if free < need {
        return Err(format!(
            "disk guard: {} needed (download {} + floor {}) but only {} bytes free on {}",
            need,
            needed_bytes.max(0),
            floor,
            free,
            path.display()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_bytes_measures_a_real_volume_on_this_platform() {
        let d = std::env::temp_dir();
        // on a normal machine this always measures; the None path is honest-unknown
        if let Some(free) = free_bytes(&d) {
            assert!(free > 0);
        }
    }

    #[test]
    fn the_guard_refuses_when_the_floor_would_not_fit() {
        let d = std::env::temp_dir();
        // a floor so large no volume carries it: measurable → refuse; unmeasurable → pass
        let huge_floor = u64::MAX / (1024 * 1024);
        match free_bytes(&d) {
            Some(_) => {
                let err = check_room(&d, 1, huge_floor).unwrap_err();
                assert!(err.contains("disk guard"), "{err}");
            }
            None => {
                assert!(check_room(&d, 1, huge_floor).is_ok());
            }
        }
    }

    #[test]
    fn the_guard_passes_with_room_and_is_disabled_at_zero() {
        let d = std::env::temp_dir();
        assert!(check_room(&d, 1024, 0).is_ok(), "0 disables the guard");
        if free_bytes(&d).is_some() {
            assert!(
                check_room(&d, 1024, 1).is_ok(),
                "1MB floor passes on a real volume"
            );
        }
    }
}
