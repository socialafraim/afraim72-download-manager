//! R8 (audit D-14): the `start_with_windows` setting was declared but never
//! read — a dead feature that shipped as if it worked. This module wires it to
//! the real Windows autostart entry (HKCU `...\CurrentVersion\Run`, written
//! through reg.exe with no console window) and answers honestly everywhere
//! else: the setting stores, the apply step reports what actually happened.

/// The pure command construction — testable on every platform. The registry
/// value lives under HKCU (per-user autostart, no elevation needed).
pub fn build_reg_args(enabled: bool, exe_path: &str) -> Vec<String> {
    let sub = r"Software\Microsoft\Windows\CurrentVersion\Run";
    if enabled {
        // R8 cross-check fix (major #2): the data is stored WITH literal quotes —
        // reg add /d stores the argument verbatim, and an UNQUOTED "C:\Users\John
        // Smith\..." Run value prefix-splits at the space (classic unquoted-path
        // hijack) or simply misfires. The quoted form is the documented one.
        vec![
            "add".into(),
            format!(r"HKCU\{sub}"),
            "/v".into(),
            "AFRAIM72".into(),
            "/t".into(),
            "REG_SZ".into(),
            "/d".into(),
            format!("\"{}\"", exe_path),
            "/f".into(),
        ]
    } else {
        vec![
            "delete".into(),
            format!(r"HKCU\{sub}"),
            "/v".into(),
            "AFRAIM72".into(),
            "/f".into(),
        ]
    }
}

/// The apply step behind `start_with_windows`. On Windows this REALLY writes
/// (or deletes) the HKCU Run value and verifies it by querying it back; on any
/// other platform it reports honestly that nothing was applied.
pub fn apply(enabled: bool) -> Result<serde_json::Value, String> {
    #[cfg(windows)]
    {
        use crate::process_runner::NoWindow as _;
        let exe =
            std::env::current_exe().map_err(|e| format!("autostart needs the exe path: {e}"))?;
        let exe_s = exe.to_string_lossy().into_owned();
        let args = build_reg_args(enabled, &exe_s);
        let out = std::process::Command::new("reg.exe")
            .args(&args)
            .apply_no_window()
            .output()
            .map_err(|e| format!("reg.exe failed to run: {e}"))?;
        if !out.status.success() {
            // Turning the setting OFF asks for the Run value to be gone. A machine that
            // never had it answers `reg delete` with exit 1 ("unable to find the
            // specified registry key or value"), and treating that as a failure refused
            // the whole settings write: a settings import carrying start_with_windows =
            // false could not be restored on any machine that had not enabled it first.
            // The question is not what reg.exe printed (its text is localized) but whether
            // the value is still there, so the proof is the query below.
            if !enabled && !run_value_present()? {
                return Ok(serde_json::json!({
                    "applied": true,
                    "enabled": false,
                    "verified": false,
                    "method": r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "value": serde_json::Value::Null,
                    "note": "the Run value was already absent, so there was nothing to remove",
                }));
            }
            return Err(format!(
                "reg.exe {} failed (exit {:?}): {}",
                args[0],
                out.status.code(),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        // verify by reading the value back — the side effect is the proof
        let present = run_value_present()?;
        let matches_expectation = if enabled { present } else { !present };
        Ok(serde_json::json!({
            "applied": matches_expectation,
            "enabled": enabled,
            "verified": present,
            "method": "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            "value": if enabled {
                serde_json::Value::String(exe_s)
            } else {
                serde_json::Value::Null
            },
        }))
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(serde_json::json!({
            "applied": false,
            "enabled": enabled,
            "reason": "autostart is a Windows registry feature — the setting is stored, nothing was applied on this platform",
        }))
    }
}

/// Whether the HKCU Run value is present right now — the query IS the verdict, so no
/// caller has to parse reg.exe's localized message.
#[cfg(windows)]
fn run_value_present() -> Result<bool, String> {
    use crate::process_runner::NoWindow as _;
    let sub = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let query = std::process::Command::new("reg.exe")
        .args(["query", &format!(r"HKCU\{sub}"), "/v", "AFRAIM72"])
        .apply_no_window()
        .output()
        .map_err(|e| format!("reg.exe query failed: {e}"))?;
    let text = String::from_utf8_lossy(&query.stdout).into_owned();
    Ok(query.status.success() && text.contains("AFRAIM72"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reg_command_construction_is_exact() {
        let add = build_reg_args(true, r"C:\Program Files\AFRAIM72\afraim72.exe");
        // the stored value carries literal quotes around a path with spaces
        assert_eq!(add[7], r#""C:\Program Files\AFRAIM72\afraim72.exe""#);
        assert_eq!(add[0], "add");
        assert!(add[1].ends_with(r"CurrentVersion\Run"));
        assert_eq!(add[2..4], ["/v", "AFRAIM72"]);
        assert_eq!(add[4..6], ["/t", "REG_SZ"]);
        assert_eq!(add[7], r#""C:\Program Files\AFRAIM72\afraim72.exe""#);
        assert_eq!(add[8], "/f");
        let del = build_reg_args(false, "ignored");
        assert_eq!(del[0], "delete");
        assert_eq!(del[2..4], ["/v", "AFRAIM72"]);
        assert_eq!(del[4], "/f");
    }

    #[cfg(not(windows))]
    #[test]
    fn off_windows_the_apply_reports_honestly_that_nothing_was_applied() {
        let r = apply(true).unwrap();
        assert_eq!(r.get("applied").and_then(|v| v.as_bool()), Some(false));
        assert!(r
            .get("reason")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .contains("Windows"));
    }

    /// The rule the settings import exposed: turning the setting OFF is a request for the
    /// value to be absent, not a request that a delete command succeed. On a machine that
    /// never had the Run value, `reg delete` exits 1 and this used to be an error — which
    /// refused the whole settings restore.
    #[cfg(windows)]
    #[test]
    fn turning_it_off_succeeds_even_when_the_run_value_was_never_there() {
        // start from "absent" so the delete really has nothing to remove
        let _ = super::apply(false);
        let off = super::apply(false).expect("turning it off must succeed when it is already off");
        assert_eq!(off["applied"], serde_json::json!(true));
        assert_eq!(off["enabled"], serde_json::json!(false));
        assert_eq!(
            off["verified"],
            serde_json::json!(false),
            "nothing is present, and that is the desired state"
        );
    }
}
