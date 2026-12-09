//! Autostart: one HKCU Run value, exactly what the installer's optional
//! `autostart` task sets up (`{userstartup}` shortcut). The app writes its own
//! value so the settings toggle works without re-running the installer, and it
//! always writes the CURRENT exe path (an installer-time shortcut goes stale if
//! the app is moved; a Run value we rewrite on every launch does not).

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "AFRAIM72";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn open(sam: u32) -> Option<HKEY> {
    let sub = wide(RUN_KEY);
    let mut key: HKEY = std::ptr::null_mut();
    let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, sam, &mut key) };
    if rc == ERROR_SUCCESS && !key.is_null() {
        Some(key)
    } else {
        None
    }
}

pub fn read_value() -> Option<String> {
    let key = open(KEY_QUERY_VALUE)?;
    let name = wide(VALUE_NAME);
    let mut ty: u32 = 0;
    let mut len: u32 = 0;
    let rc = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            std::ptr::null_mut(),
            &mut len,
        )
    };
    if rc != ERROR_SUCCESS || len == 0 {
        unsafe { RegCloseKey(key) };
        return None;
    }
    let mut buf = vec![0u8; len as usize];
    let rc = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            buf.as_mut_ptr(),
            &mut len,
        )
    };
    unsafe { RegCloseKey(key) };
    if rc != ERROR_SUCCESS {
        return None;
    }
    // Pairs of little-endian u16 up to the first zero, which is what RegQueryValueExW
    // writes for REG_SZ. An explicit walk keeps the behaviour of the chunks_exact chain it
    // replaces (a trailing odd byte is dropped, a zero ends the string) without the
    // clippy::chunks_exact_to_as_chunks error that chain raised under -D warnings.
    let mut units: Vec<u16> = Vec::with_capacity(buf.len() / 2);
    let mut i = 0;
    while i + 1 < buf.len() {
        let c = u16::from_le_bytes([buf[i], buf[i + 1]]);
        if c == 0 {
            break;
        }
        units.push(c);
        i += 2;
    }
    Some(String::from_utf16_lossy(&units))
}

pub fn enabled() -> bool {
    read_value().is_some()
}

/// Writes (or removes) the Run value for the current executable.
pub fn set_enabled(on: bool) -> Result<(), String> {
    let key = open(KEY_SET_VALUE).ok_or_else(|| "cannot open HKCU Run key".to_string())?;
    let name = wide(VALUE_NAME);
    let rc = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let cmd = format!("\"{}\" --autostart", exe.display());
        let data: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                (data.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteValueW(key, name.as_ptr()) }
    };
    unsafe { RegCloseKey(key) };
    if rc == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("registry write failed (code {rc})"))
    }
}
