//! Port of the ONLY code in `installer/AFRAIM72-Setup.iss` — the PascalScript `[Code]`
//! section (lines ~123-160): `IsWebView2RuntimeInstalled` (an OR over three documented
//! EdgeUpdate registry keys) and `InitializeSetup` (a bilingual warning message).
//!
//! Honesty notes:
//! - The `.iss` file itself is NOT edited and stays the Inno Setup configuration; this
//!   module is its tested Rust mirror (the `.iss [Code]` section now has this mirror).
//! - On Windows the real probe opens the exact key paths with `RegOpenKeyExW`
//!   (`windows-sys`, same keys the PascalScript reads with `RegKeyExists`).
//! - On non-Windows the real probe is UNIMPLEMENTED and always returns `false`: the
//!   host has no Windows registry, so the tool honestly behaves as "not installed"
//!   (it prints the warning, exit 0 — mirroring `InitializeSetup`, which warns but
//!   never blocks: `Result := True` in every path).
//!
//! Sincerity comment translated from the `.iss`: the absence of WebView2 neither
//! prevents nor interrupts installation — the afraim72-cli and afraim72-webui surfaces
//! do not need WebView2 at all (local HTTP surface). Only the (future) desktop shell
//! would need it, hence warning-only with a pointer to the official Evergreen installer.

/// The three documented EdgeUpdate client keys, verbatim from the `.iss [Code]`
/// section: `(root hive, subkey)` pairs, in the same OR order.
pub const WEBVIEW2_REG_KEYS: [(&str, &str); 3] = [
    (
        "HKEY_LOCAL_MACHINE",
        r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    ),
    (
        "HKEY_LOCAL_MACHINE",
        r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    ),
    (
        "HKEY_CURRENT_USER",
        r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    ),
];

/// The Evergreen runtime download link carried verbatim in the warning message.
pub const WEBVIEW2_EVERGREEN_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

/// `IsWebView2RuntimeInstalled` port: an OR over the three documented keys, with the
/// actual existence check injected as `probe` (a `Fn(&str) -> bool` over the FULL key
/// path `ROOT\subkey`). Injection keeps the truth table testable on every host — the
/// real probe is [`real_probe`].
pub fn is_webview2_runtime_installed(probe: &dyn Fn(&str) -> bool) -> bool {
    WEBVIEW2_REG_KEYS
        .iter()
        .any(|(root, subkey)| probe(&full_key(root, subkey)))
}

/// The first installed key (same probe contract), for honest logging that names WHICH
/// of the three documented keys answered — mirrors the ps1 tool-gate step that logs
/// "WebView2 runtime detected at <key>".
pub fn first_installed_key(probe: &dyn Fn(&str) -> bool) -> Option<String> {
    WEBVIEW2_REG_KEYS
        .iter()
        .map(|(root, subkey)| full_key(root, subkey))
        .find(|full| probe(full))
}

/// `ROOT\subkey` — the exact path shape PascalScript's `RegKeyExists` takes.
pub fn full_key(root: &str, subkey: &str) -> String {
    format!("{root}\\{subkey}")
}

/// The EXACT `InitializeSetup` warning text (MsgBox body, `.iss` lines 149-157),
/// including the CRLF line endings (`#13#10`), the English paragraph, the Arabic
/// paragraph and the Evergreen URL. Built with `concat!` so it is a `const &str`.
pub const WEBVIEW2_MISSING_WARNING: &str = concat!(
    "WebView2 Runtime was not detected on this machine.",
    "\r\n\r\n",
    "Only the future desktop shell would need the Microsoft WebView2 Runtime.",
    "\r\n",
    "The CLI and the WebUI (browser) surfaces you are installing do NOT need it.",
    "\r\n\r\n",
    "If you need the desktop shell, install the Evergreen Runtime later from:",
    "\r\n",
    "https://go.microsoft.com/fwlink/p/?LinkId=2124703",
    "\r\n\r\n",
    "فحص WebView2: لم يُكتشف رانتايم على الجهاز. التثبيت سيكمل عادي،",
    "\r\n",
    "وسطح المكتب فقط هو المتأثر (CLI وWebUI يعملان بدونه).",
    "\r\n",
    "حمّل المثبّت الرسمي دائم التحديث من الرابط أعلاه إن احتجت سطح المكتب.",
);

/// The real existence probe. On Windows: `RegOpenKeyExW` over the exact key path
/// (opened with `KEY_READ`, then closed — existence check only, nothing is read).
/// On any other host: `false` — there is no Windows registry to ask, and the tool
/// documents this as "probe says not installed" (see module honesty notes).
pub fn real_probe(full_key: &str) -> bool {
    #[cfg(windows)]
    {
        windows_registry_probe(full_key)
    }
    #[cfg(not(windows))]
    {
        let _ = full_key; // no Windows registry on this host — honest "not installed"
        false
    }
}

#[cfg(windows)]
fn windows_registry_probe(full: &str) -> bool {
    use windows_sys::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, HKEY, KEY_READ};
    let (root, sub) = match full.split_once('\\') {
        Some(pair) => pair,
        None => return false,
    };
    let root: HKEY = match root {
        "HKEY_LOCAL_MACHINE" => 0x8000_0002usize as _,
        "HKEY_CURRENT_USER" => 0x8000_0001usize as _,
        _ => return false,
    };
    let wide: Vec<u16> = sub.encode_utf16().chain(std::iter::once(0)).collect();
    // windows-sys 0.61 types HKEY as a raw pointer (toolchain-dependent in older
    // revisions) — a null pointer is the only correct "no key yet" initial value.
    let mut handle: HKEY = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(root, wide.as_ptr(), 0, KEY_READ, &mut handle) };
    if status == 0 {
        unsafe {
            RegCloseKey(handle);
        }
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// OR truth table over synthetic probes (the injection contract of
    /// `IsWebView2RuntimeInstalled`): any single installed key ⇒ installed.
    #[test]
    fn or_truth_table_over_synthetic_probes() {
        let probe_all_absent = |_: &str| false;
        assert!(!is_webview2_runtime_installed(&probe_all_absent));
        assert_eq!(first_installed_key(&probe_all_absent), None);

        let probe_all_present = |_: &str| true;
        assert!(is_webview2_runtime_installed(&probe_all_present));
        assert_eq!(
            first_installed_key(&probe_all_present),
            Some(full_key(WEBVIEW2_REG_KEYS[0].0, WEBVIEW2_REG_KEYS[0].1))
        );

        // exactly one key installed, exercised for each of the three documented keys
        for (i, (root, subkey)) in WEBVIEW2_REG_KEYS.iter().enumerate() {
            let want = full_key(root, subkey);
            let probe_want = want.clone();
            let probe = move |full: &str| full == probe_want;
            assert!(
                is_webview2_runtime_installed(&probe),
                "key index {i} alone must satisfy the OR"
            );
            assert_eq!(first_installed_key(&probe), Some(want));
        }
    }

    /// The warning message keeps the EXACT `.iss` markers: the Evergreen URL, the
    /// English surface clauses, the Arabic paragraph substring, and the CRLF shape
    /// (`#13#10`) of the PascalScript string.
    #[test]
    fn warning_message_carries_the_key_markers() {
        let msg = WEBVIEW2_MISSING_WARNING;
        assert!(msg.contains("WebView2 Runtime was not detected on this machine."));
        assert!(msg.contains(WEBVIEW2_EVERGREEN_URL));
        assert!(msg.contains("https://go.microsoft.com/fwlink/p/?LinkId=2124703"));
        assert!(msg.contains(
            "The CLI and the WebUI (browser) surfaces you are installing do NOT need it."
        ));
        // Arabic substrings (bilingual message is part of the owner-facing contract)
        assert!(msg.contains("لم يُكتشف رانتايم على الجهاز"));
        assert!(msg.contains("التثبيت سيكمل عادي"));
        assert!(msg.contains("حمّل المثبّت الرسمي دائم التحديث"));
        // PascalScript line endings preserved exactly (#13#10): the blank-line
        // separator exists and every LF is preceded by a CR (no bare LF anywhere)
        assert!(msg.contains("\r\n\r\n"));
        for (idx, ch) in msg.char_indices() {
            if ch == '\n' {
                assert!(msg[..idx].ends_with('\r'), "bare LF at byte {idx}");
            }
        }
    }

    /// The three registry key paths are byte-identical to the ones in the `.iss [Code]`
    /// section (fixed Microsoft EdgeUpdate WebView2 GUID included).
    #[test]
    fn the_three_registry_keys_match_the_iss_code_section() {
        let got: Vec<String> = WEBVIEW2_REG_KEYS
            .iter()
            .map(|(r, k)| full_key(r, k))
            .collect();
        assert_eq!(
            got,
            vec![
                r"HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}".to_string(),
                r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}".to_string(),
                r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}".to_string(),
            ]
        );
    }

    /// On a non-Windows host the real probe honestly reports "not installed".
    #[test]
    fn real_probe_on_this_host() {
        // The assertion below is written for BOTH hosts honestly:
        // - non-Windows: the probe must answer false (no registry to ask);
        // - Windows: the probe answers whatever the registry really holds — we only
        //   assert the OR contract holds for the real probe too.
        let installed = is_webview2_runtime_installed(&real_probe);
        assert_eq!(installed, first_installed_key(&real_probe).is_some());
        if cfg!(not(windows)) {
            assert!(
                !installed,
                "no Windows registry on this host ⇒ not installed"
            );
        }
    }
}
