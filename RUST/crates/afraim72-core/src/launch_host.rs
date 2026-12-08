//! Ported from LaunchHost.cs — afraim72:// protocol handling (IDM-style launch).

use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub enum LaunchCommand {
    AddUrl(String),
    AddMagnet(String),
    ShowWindow,
}

pub fn parse(uri: &str) -> Result<LaunchCommand, String> {
    let lower = uri.trim().to_ascii_lowercase();
    if !lower.starts_with("afraim72://") {
        return Err(format!("not an afraim72:// URI: {uri}"));
    }
    let rest = &uri["afraim72://".len()..];
    let (host, query) = match rest.find('?') {
        Some(q) => (&rest[..q], &rest[q + 1..]),
        None => (rest, ""),
    };
    let params: Vec<(String, String)> = query
        .split('&')
        .filter(|p| !p.is_empty())
        .filter_map(|p| {
            let (k, v) = p.split_once('=')?;
            Some((
                k.to_ascii_lowercase(),
                crate::download_names::percent_decode(&v.replace('+', "%20")),
            ))
        })
        .collect();
    let get = |name: &str| {
        params
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    };
    match host.to_ascii_lowercase().as_str() {
        "add" => {
            let url =
                get("url").ok_or_else(|| "afraim72://add requires a url parameter".to_string())?;
            if url.is_empty() {
                return Err("afraim72://add got an empty url".into());
            }
            Ok(LaunchCommand::AddUrl(url))
        }
        "magnet" => {
            let magnet = get("uri")
                .ok_or_else(|| "afraim72://magnet requires a uri parameter".to_string())?;
            if !magnet.to_ascii_lowercase().starts_with("magnet:?") {
                return Err(format!(
                    "afraim72://magnet expects a magnet: URI, got: {magnet}"
                ));
            }
            Ok(LaunchCommand::AddMagnet(magnet))
        }
        "show" => Ok(LaunchCommand::ShowWindow),
        other => Err(format!("unknown afraim72:// host: {other}")),
    }
}

/// AR-20 (AFRAIM72) — the deferred Windows registration, kept as an honest GENERATOR:
/// produces the exact `.reg` file content that registers the `afraim72://` protocol
/// under HKCU\Software\Classes\afraim72, pointing at
///     "<binary_path>" --native-host "%1"
/// This function does NOT touch any registry (no OS call at all): the owner imports
/// the generated text on Windows (`regedit /i file.reg` or double-click) per
/// installer/protocol/README-AR-20.md. .reg escaping rules apply inside quoted
/// values: `\` becomes `\\` and `"` becomes `\"`; `%1` stays literal (the shell
/// passes the clicked URL as the native-host argument).
/// R4-TR12 (TR11-C BROKEN 1): the .reg format is LINE-ORIENTED and the escaping
/// above covers only `\` and `"` — a raw `\n`/`\r` inside the path would start a
/// new .reg line and could forge `[HKEY_...]` entries into the generated file.
/// Therefore ANY interior control character (byte < 0x20, or 0x7F DEL) in the path
/// is refused with an honest error naming the exact byte position; nothing control-
/// byte is ever embedded in the generated .reg.
pub fn windows_protocol_reg(binary_path: &str) -> Result<String, String> {
    let path = binary_path.trim();
    if path.is_empty() {
        return Err("binary_path is empty — nothing to register afraim72:// against".into());
    }
    for (pos, ch) in path.char_indices() {
        if (ch as u32) < 0x20 || (ch as u32) == 0x7F {
            return Err(format!(
                "binary_path contains control character U+{:04X} at byte {pos} — refusing: a raw \\n/\\r inside the path could forge [HKEY_...] lines in the generated .reg",
                ch as u32
            ));
        }
    }
    let esc = path.replace('\\', "\\\\").replace('"', "\\\"");
    Ok(format!(
        "Windows Registry Editor Version 5.00\r\n\
         \r\n\
         [HKEY_CURRENT_USER\\Software\\Classes\\afraim72]\r\n\
         @=\"URL:afraim72 Protocol\"\r\n\
         \"URL Protocol\"=\"\"\r\n\
         \r\n\
         [HKEY_CURRENT_USER\\Software\\Classes\\afraim72\\shell\\open\\command]\r\n\
         @=\"\\\"{esc}\\\" --native-host \\\"%1\\\"\"\r\n"
    ))
}

// ---------------------------------------------------------------------------
// R5-TR-E (item 40, matrix row 63): the afraim72:// SYSTEM REGISTRAR.
// Linux: a real .desktop file + xdg-mime default (honest skip when absent).
// Windows: REUSES the locked AR-20 generator above — the .reg file it produces
// is written for the owner to import; nothing else touches any registry.
// ---------------------------------------------------------------------------

/// Honest per-step report for protocol installation (Serialize → CLI JSON).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct ProtocolInstallReport {
    pub desktop_path: Option<std::path::PathBuf>,
    pub regfile_path: Option<std::path::PathBuf>,
    pub handler_registered: bool,
    pub actions: Vec<String>,
    pub warnings: Vec<String>,
}

pub const DESKTOP_FILE_NAME: &str = "afraim72-wake.desktop";
pub const A72_SCHEME: &str = "x-scheme-handler/afraim72";

/// The XDG `applications/afraim72-wake.desktop` content for `binary_path`.
/// Same AR-20 strictness as the .reg generator: ANY interior control byte
/// (< 0x20 or 0x7F) is refused with an error naming the byte position — a raw
/// newline inside Exec would forge a second desktop-file section. `"` and `\`
/// are escaped per the Desktop Entry spec; `%u` stays literal (the OS passes
/// the clicked afraim72:// URL there).
pub fn linux_desktop_file(binary_path: &str) -> Result<String, String> {
    let path = binary_path.trim();
    if path.is_empty() {
        return Err("binary_path is empty — nothing to register afraim72:// against".into());
    }
    for (pos, ch) in path.char_indices() {
        if (ch as u32) < 0x20 || (ch as u32) == 0x7F {
            return Err(format!(
                "binary_path contains control character U+{:04X} at byte {pos} — refusing: a raw \\n/\\r inside Exec could forge a second desktop-file section",
                ch as u32
            ));
        }
    }
    let esc = path.replace('\\', "\\\\").replace('"', "\\\"");
    Ok(format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=AFRAIM72\n\
         Exec=\"{esc}\" protocol-launch %u\n\
         Terminal=false\n\
         NoDisplay=true\n\
         MimeType={A72_SCHEME};\n"
    ))
}

/// Item 40 Linux path: writes `<xdg data>/applications/afraim72-wake.desktop`
/// then registers the handler via `xdg-mime default` (child env pointed at the
/// given XDG dirs so tests stay contained). An ABSENT xdg-mime is an honest,
/// NAMED partial success: the desktop file IS on disk, the handler step is
/// reported skipped with the exact manual command — never a full "installed".
pub fn install_protocol_linux(
    home: &Path,
    binary_path: &Path,
    xdg_data_home: Option<&Path>,
    xdg_config_home: Option<&Path>,
) -> Result<ProtocolInstallReport, String> {
    let data_root = xdg_data_home
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| home.join(".local/share"));
    let applications = data_root.join("applications");
    std::fs::create_dir_all(&applications)
        .map_err(|e| format!("create_dir_all {} failed: {e}", applications.display()))?;
    let content = linux_desktop_file(&binary_path.display().to_string())?;
    let desktop_path = applications.join(DESKTOP_FILE_NAME);
    std::fs::write(&desktop_path, &content)
        .map_err(|e| format!("write {} failed: {e}", desktop_path.display()))?;
    let mut report = ProtocolInstallReport {
        desktop_path: Some(desktop_path.clone()),
        ..Default::default()
    };
    report
        .actions
        .push(format!("desktop file written: {}", desktop_path.display()));
    // the handler step — honest in BOTH directions (registered / named skip)
    let mut xdg = std::process::Command::new("xdg-mime");
    xdg.arg("default").arg(DESKTOP_FILE_NAME).arg(A72_SCHEME);
    if let Some(d) = xdg_data_home {
        xdg.env("XDG_DATA_HOME", d);
    }
    if let Some(c) = xdg_config_home {
        xdg.env("XDG_CONFIG_HOME", c);
    }
    match xdg.output() {
        Ok(out) if out.status.success() => {
            report.handler_registered = true;
            report.actions.push(format!(
                "xdg-mime default {DESKTOP_FILE_NAME} {A72_SCHEME} — registered (exit {})",
                out.status
            ));
        }
        Ok(out) => {
            report.warnings.push(format!(
                "xdg-mime exited {} — the scheme handler was NOT registered; run manually: xdg-mime default {DESKTOP_FILE_NAME} {A72_SCHEME} (stderr: {})",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            report.warnings.push(format!(
                "xdg-mime not found on PATH — the scheme handler was NOT registered (headless/minimal system); run manually: xdg-mime default {DESKTOP_FILE_NAME} {A72_SCHEME}"
            ));
        }
        Err(e) => report
            .warnings
            .push(format!("xdg-mime could not be spawned: {e}")),
    }
    // best-effort desktop database refresh, recorded either way
    match std::process::Command::new("xdg-desktop-menu")
        .arg("forceupdate")
        .output()
    {
        Ok(out) if out.status.success() => report
            .actions
            .push("xdg-desktop-menu forceupdate — done".into()),
        Ok(out) => report.warnings.push(format!(
            "xdg-desktop-menu forceupdate exited {}",
            out.status
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => report
            .warnings
            .push("xdg-desktop-menu not found — skipped (menus refresh on next login)".into()),
        Err(e) => report
            .warnings
            .push(format!("xdg-desktop-menu could not be spawned: {e}")),
    }
    Ok(report)
}

/// Item 40 Windows path: REUSES `windows_protocol_reg` verbatim (AR-20-locked)
/// and writes the .reg file for the owner to import. This touches NO registry —
/// the import (`regedit /i file.reg` or double-click) is the owner's manual step,
/// exactly as installer/protocol/README-AR-20.md documents.
pub fn install_protocol_windows_regfile(
    out_path: &Path,
    binary_path: &str,
) -> Result<ProtocolInstallReport, String> {
    let content = windows_protocol_reg(binary_path)?;
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create_dir_all {} failed: {e}", parent.display()))?;
    }
    std::fs::write(out_path, content.as_bytes())
        .map_err(|e| format!("write {} failed: {e}", out_path.display()))?;
    Ok(ProtocolInstallReport {
        regfile_path: Some(out_path.to_path_buf()),
        handler_registered: false,
        actions: vec![
            format!(".reg file written: {}", out_path.display()),
            "import it on Windows: regedit /i \"<file>\" (or double-click) — this tool never touches the registry itself".into(),
        ],
        warnings: Vec::new(),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_parses_and_percent_decodes() {
        let cmd = parse("afraim72://add?url=https%3A%2F%2Fx.test%2Fa%20b.zip").unwrap();
        match cmd {
            LaunchCommand::AddUrl(u) => assert_eq!(u, "https://x.test/a b.zip"),
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn magnet_requires_a_real_magnet_uri() {
        assert!(parse("afraim72://magnet?uri=magnet:?xt=urn:btih:abc").is_ok());
        assert!(parse("afraim72://magnet?uri=https://nope").is_err());
        assert!(parse("afraim72://magnet").is_err());
    }

    #[test]
    fn non_a72_and_unknown_hosts_are_refused() {
        assert!(parse("https://x.test").is_err());
        assert!(parse("afraim72://nope").is_err());
        assert!(parse("afraim72://show").is_ok());
    }

    // ---- AR-20 golden tests: the afraim72:// .reg GENERATOR -------------------

    #[test]
    fn ar20_reg_contains_scheme_root_key_url_protocol_and_quoted_command() {
        let reg = windows_protocol_reg(r"C:\Program Files\Afraim72\afraim72.exe").unwrap();
        assert!(
            reg.starts_with("Windows Registry Editor Version 5.00"),
            "reg={reg}"
        );
        // the scheme root key
        assert!(
            reg.contains(r"[HKEY_CURRENT_USER\Software\Classes\afraim72]"),
            "reg={reg}"
        );
        assert!(
            reg.contains(r"[HKEY_CURRENT_USER\Software\Classes\afraim72\shell\open\command]"),
            "reg={reg}"
        );
        // the URL Protocol value (both the friendly default and the empty marker)
        assert!(reg.contains(r#"@="URL:afraim72 Protocol""#), "reg={reg}");
        assert!(reg.contains(r#""URL Protocol"="""#), "reg={reg}");
        // the command quoting with %1 and the .reg-escaped binary path
        assert!(reg.contains(r#"--native-host \"%1\""#), "reg={reg}");
        assert!(
            reg.contains(r#""\"C:\\Program Files\\Afraim72\\afraim72.exe\" --native-host \"%1\"""#),
            "reg={reg}"
        );
        // CRLF line endings only (regedit refuses bare-LF .reg files)
        assert_eq!(
            reg.matches('\n').count(),
            reg.matches("\r\n").count(),
            "every newline must be CRLF: reg={reg}"
        );
    }

    #[test]
    fn ar20_reg_escapes_backslashes_and_quotes_of_the_path() {
        let reg = windows_protocol_reg(r#"C:\Tools\a"72.exe"#).unwrap();
        assert!(
            reg.contains(r#""\"C:\\Tools\\a\"72.exe\" --native-host \"%1\"""#),
            "reg={reg}"
        );
    }

    #[test]
    fn ar20_rejects_an_empty_binary_path_with_an_error() {
        let e = windows_protocol_reg("").unwrap_err();
        assert!(e.contains("empty"), "err={e}");
        let e = windows_protocol_reg("   ").unwrap_err();
        assert!(e.contains("empty"), "err={e}");
    }

    // ---- R4-TR12 (TR11-C BROKEN 1): reg-injection refusal ---------------------

    #[test]
    fn ar20_rejects_a_path_with_a_newline_injection_attempt() {
        // the classic forge: end the quoted command, then add attacker-chosen keys
        let poison =
            "C:\\Tools\\x.exe\n[HKEY_LOCAL_MACHINE\\Software\\Classes\\pwned]\n@=\"pwned\"";
        let e = windows_protocol_reg(poison).unwrap_err();
        assert!(e.contains("control character"), "err={e}");
        assert!(e.contains("U+000A"), "err={e}");
        // the position is named: C, :, \, T, o, o, l, s, \, x, ., e, x, e = 14 bytes, \n sits at 14
        assert!(e.contains("byte 14"), "err={e}");
        assert!(e.contains("forge [HKEY_"), "err={e}");
    }

    #[test]
    fn ar20_rejects_a_path_with_an_interior_carriage_return() {
        let poison = "C:\\x.exe\r[HKEY_CURRENT_USER\\Software\\Classes\\evil]";
        let e = windows_protocol_reg(poison).unwrap_err();
        assert!(e.contains("control character"), "err={e}");
        assert!(e.contains("U+000D"), "err={e}");
        assert!(e.contains("byte 8"), "err={e}");
    }

    #[test]
    fn ar20_rejects_other_interior_control_bytes_including_del() {
        let poison = "C:\\to\u{7F}ol\\x.exe"; // 0x7F DEL at byte 5
        let e = windows_protocol_reg(poison).unwrap_err();
        assert!(e.contains("U+007F"), "err={e}");
        assert!(e.contains("byte 5"), "err={e}");
        let poison2 = "C:\\Pro\u{1}gram\\x.exe"; // 0x01 SOH at byte 6
        let e2 = windows_protocol_reg(poison2).unwrap_err();
        assert!(e2.contains("U+0001"), "err={e2}");
        assert!(e2.contains("byte 6"), "err={e2}");
    }

    #[test]
    fn ar20_a_clean_windows_path_with_backslashes_quotes_and_spaces_still_registers() {
        let reg = windows_protocol_reg(r#"C:\Program Files (x86)\Afraim72\af"raim72.exe"#).unwrap();
        assert!(
            reg.contains(
                r#""\"C:\\Program Files (x86)\\Afraim72\\af\"raim72.exe\" --native-host \"%1\"""#
            ),
            "reg={reg}"
        );
    }

    // ---- R5-TR-E item 40: the afraim72:// system registrar ---------------------

    #[test]
    fn linux_desktop_file_rejects_control_bytes_like_the_reg_generator() {
        // the same injection class as AR-20: a forged second section
        let poison = "/opt/a72/afraim72-cli\n[Desktop Entry]\nExec=pwned";
        let e = linux_desktop_file(poison).unwrap_err();
        assert!(e.contains("control character"), "err={e}");
        assert!(e.contains("U+000A"), "err={e}");
        assert!(e.contains("byte 21"), "err={e}"); // /opt/a72/afraim72-cli is 21 bytes
                                                   // carriage return and DEL are refused with positions too
        let e2 = linux_desktop_file("/opt/\r/x").unwrap_err();
        assert!(e2.contains("U+000D") && e2.contains("byte 5"), "err={e2}");
        let e3 = linux_desktop_file("/opt/\u{7F}x").unwrap_err();
        assert!(e3.contains("U+007F") && e3.contains("byte 5"), "err={e3}");
        // empty is refused with an error, like the reg generator
        assert!(linux_desktop_file("").unwrap_err().contains("empty"));
        assert!(linux_desktop_file("   ").unwrap_err().contains("empty"));
    }

    #[test]
    fn linux_desktop_file_declares_the_afraim72_scheme_mime() {
        let content = linux_desktop_file("/opt/afraim72/afraim72-cli").unwrap();
        assert!(content.starts_with("[Desktop Entry]"), "{content}");
        assert!(content.contains("Type=Application"), "{content}");
        assert!(content.contains("Name=AFRAIM72"), "{content}");
        assert!(
            content.contains("Exec=\"/opt/afraim72/afraim72-cli\" protocol-launch %u"),
            "{content}"
        );
        assert!(
            content.contains("MimeType=x-scheme-handler/afraim72;"),
            "{content}"
        );
        assert!(content.contains("Terminal=false"), "{content}");
        // quoting/escaping survives Desktop Entry rules
        let quoted = linux_desktop_file(r#"/op"t/x\\a72"#).unwrap();
        assert!(
            quoted.contains(r#"Exec="/op\"t/x\\\\a72" protocol-launch %u"#),
            "{quoted}"
        );
    }

    #[test]
    fn windows_regfile_install_round_trips_through_windows_protocol_reg_unchanged() {
        let out = std::env::temp_dir().join(format!("a72-reg-{}.reg", uuid::Uuid::new_v4()));
        let report =
            install_protocol_windows_regfile(&out, r"C:\Program Files\Afraim72\afraim72.exe")
                .unwrap();
        assert_eq!(report.regfile_path.as_deref(), Some(out.as_path()));
        let written = std::fs::read(&out).unwrap();
        // the file is EXACTLY the locked AR-20 generator output — byte for byte
        assert_eq!(
            written,
            windows_protocol_reg(r"C:\Program Files\Afraim72\afraim72.exe")
                .unwrap()
                .as_bytes()
        );
        assert!(
            report.actions.iter().any(|a| a.contains("regedit")),
            "import instructions recorded: {:?}",
            report.actions
        );
        std::fs::remove_file(out).ok();
    }

    #[test]
    #[cfg(unix)]
    fn install_protocol_writes_the_desktop_file_even_without_xdg_mime() {
        // headless sandbox (measured: xdg-mime absent) — the REAL honest-skip case
        let home = std::env::temp_dir().join(format!("a72-proto-{}", uuid::Uuid::new_v4()));
        let xdg_data = home.join("xdg-data");
        let xdg_cfg = home.join("xdg-cfg");
        std::fs::create_dir_all(&home).unwrap();
        let report = install_protocol_linux(
            &home,
            Path::new("/opt/a72/afraim72-cli"),
            Some(&xdg_data),
            Some(&xdg_cfg),
        )
        .unwrap();
        let desktop = xdg_data.join("applications").join(DESKTOP_FILE_NAME);
        assert_eq!(report.desktop_path.as_deref(), Some(desktop.as_path()));
        let content = std::fs::read_to_string(&desktop).unwrap();
        assert!(
            content.contains("Exec=\"/opt/a72/afraim72-cli\" protocol-launch %u"),
            "{content}"
        );
        assert!(
            content.contains("MimeType=x-scheme-handler/afraim72;"),
            "{content}"
        );
        assert!(content.contains("Type=Application"), "{content}");
        if report.handler_registered {
            assert!(
                report.actions.iter().any(|a| a.contains("registered")),
                "{:?}",
                report.actions
            );
        } else {
            // honest, NAMED partial success — never a full "installed"
            assert!(
                report.warnings.iter().any(|w| w.contains("xdg-mime")),
                "{:?}",
                report.warnings
            );
            assert!(
                report
                    .warnings
                    .iter()
                    .any(|w| w.contains("NOT registered") || w.contains("not found")),
                "{:?}",
                report.warnings
            );
        }
        // idempotent: a second run rewrites the same file, no error
        let again = install_protocol_linux(
            &home,
            Path::new("/opt/a72/afraim72-cli"),
            Some(&xdg_data),
            Some(&xdg_cfg),
        )
        .unwrap();
        assert_eq!(again.desktop_path, report.desktop_path);
        std::fs::remove_dir_all(home).ok();
    }
}
