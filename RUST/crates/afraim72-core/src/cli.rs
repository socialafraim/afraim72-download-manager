//! Ported from Cli.cs — headless command line with the C#-parity contract.

pub const EXIT_OK: i32 = 0;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_NETWORK: i32 = 3;
pub const EXIT_IO: i32 = 4;

#[derive(Debug)]
pub struct Refusal {
    pub code: i32,
    pub message: String,
}

impl Refusal {
    fn usage(message: impl Into<String>) -> Self {
        Self {
            code: EXIT_USAGE,
            message: message.into(),
        }
    }
}

pub const USAGE: &str = "afraim72-cli — headless AFRAIM72 download runner\n\nUSAGE:\n  afraim72-cli [options] <url>\n\nOPTIONS:\n  -o <dir>   destination folder (default: settings downloads dir)\n  -q <q>     quality for media links (default: best)\n  -h/--help  show this help\n\nThe URL must be http, https, ftp, or ftps — the C# scheme rule accepts WEB and\nFTP links only, never an arbitrary file path.\n\nINSTALL ACTIONS (R5, items 39/40):\n  install-native-host [--browser <name>]  write the afraim72.host native-messaging manifests\n  install-protocol                        register the afraim72:// handler (.desktop/.reg)";

/// The C# scheme rule: WEB and FTP links only, never an arbitrary file path.
pub fn accepted_scheme(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["http://", "https://", "ftp://", "ftps://"]
        .iter()
        .any(|s| lower.starts_with(s))
}

pub fn wants_help(args: &[String]) -> bool {
    args.iter()
        .any(|a| a == "-h" || a == "--help" || a == "help")
}

/// Reads `--flag <value>` out of an arg list (item 39/40 arm parsing). Returns
/// a usage refusal when the flag is present without a value.
fn flag_value(args: &[String], flag: &str) -> Result<Option<String>, Refusal> {
    let mut index = 0;
    while index < args.len() {
        if args[index] == flag {
            return match args.get(index + 1) {
                Some(v) if !v.starts_with("--") => Ok(Some(v.clone())),
                _ => Err(Refusal::usage(format!(
                    "{USAGE}\n\nerror: {flag} requires a value"
                ))),
            };
        }
        index += 1;
    }
    Ok(None)
}

/// R5-TR-E item 39 action: `install-native-host [--browser <name>]`.
/// Resolves the native host to the CURRENT binary (the `--native-host` entry is
/// inside afraim72-cli — no invention), delegates to browser_integration, and
/// prints the InstallReport array as JSON. `home` is a parameter so tests never
/// touch the real user dirs.
pub fn install_native_host_action(
    data_dir: &std::path::Path,
    browser: Option<&str>,
    home: &std::path::Path,
    host_exe: &std::path::Path,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> i32 {
    match crate::browser_integration::install_native_host_with(
        data_dir,
        browser,
        home,
        host_exe,
        crate::browser_integration::CHROME_EXTENSION_ID_2_6_0,
        crate::browser_integration::FIREFOX_GECKO_ID,
    ) {
        Ok(reports) => {
            let json = serde_json::to_string_pretty(&reports).unwrap_or_default();
            let _ = writeln!(out, "{json}");
            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(err, "install-native-host refused: {e}");
            EXIT_IO
        }
    }
}

/// The platform this process can actually install the protocol on (honest cfg
/// dispatch; tests inject a fake platform string to pin the refusal).
fn protocol_platform() -> &'static str {
    if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(windows) {
        "windows"
    } else {
        "other"
    }
}

/// R5-TR-E item 40 action: `install-protocol`. linux → .desktop + xdg-mime;
/// windows → the AR-20-locked .reg generator written to a file + import
/// instructions; anything else → an honest refusal naming what IS supported.
// reason: arguments mirror the CLI subcommand context; a struct would obscure the call sites
#[allow(clippy::too_many_arguments)]
pub fn install_protocol_dispatch(
    platform: &str,
    data_dir: &std::path::Path,
    home: &std::path::Path,
    xdg_data_home: Option<&std::path::Path>,
    xdg_config_home: Option<&std::path::Path>,
    binary_path: &std::path::Path,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> i32 {
    let result = match platform {
        "linux" => crate::launch_host::install_protocol_linux(
            home,
            binary_path,
            xdg_data_home,
            xdg_config_home,
        )
        .map(|r| serde_json::to_value(&r).unwrap_or_default()),
        "windows" => {
            let reg_path =
                crate::browser_integration::integration_dir(data_dir).join("afraim72-protocol.reg");
            crate::launch_host::install_protocol_windows_regfile(
                &reg_path,
                &binary_path.display().to_string(),
            )
            .map(|r| serde_json::to_value(&r).unwrap_or_default())
        }
        other => {
            let _ = writeln!(
                err,
                "install-protocol refused on platform {other:?} — this tree implements linux (.desktop + xdg-mime) and windows (.reg file via the AR-20 generator) only"
            );
            return EXIT_IO;
        }
    };
    match result {
        Ok(value) => {
            let _ = writeln!(
                out,
                "{}",
                serde_json::to_string_pretty(&value).unwrap_or_default()
            );
            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(err, "install-protocol refused: {e}");
            EXIT_IO
        }
    }
}

pub fn install_protocol_action(
    data_dir: &std::path::Path,
    home: &std::path::Path,
    xdg_data_home: Option<&std::path::Path>,
    xdg_config_home: Option<&std::path::Path>,
    binary_path: &std::path::Path,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> i32 {
    install_protocol_dispatch(
        protocol_platform(),
        data_dir,
        home,
        xdg_data_home,
        xdg_config_home,
        binary_path,
        out,
        err,
    )
}

#[derive(Debug, Clone)]
pub struct HeadlessArgs {
    pub out_dir: Option<String>,
    pub quality: String,
    pub url: Option<String>,
}

pub fn parse_args(args: &[String]) -> Result<HeadlessArgs, Refusal> {
    let mut out_dir: Option<String> = None;
    let mut quality = String::from("best");
    let mut url: Option<String> = None;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg.eq_ignore_ascii_case("-o") && index + 1 < args.len() {
            index += 1;
            out_dir = Some(args[index].clone());
        } else if arg.eq_ignore_ascii_case("-q") && index + 1 < args.len() {
            index += 1;
            quality = args[index].to_ascii_lowercase();
        } else if !arg.starts_with('-') && url.is_none() {
            url = Some(arg.clone());
        }
        index += 1;
    }
    let Some(url) = url else {
        return Err(Refusal::usage(format!("{USAGE}\n\nerror: no <url> given")));
    };
    if !accepted_scheme(&url) {
        return Err(Refusal::usage(format!(
            "{USAGE}\n\nerror: unsupported scheme. The engine accepts WEB and FTP links only."
        )));
    }
    Ok(HeadlessArgs {
        out_dir,
        quality,
        url: Some(url),
    })
}

/// Runs the CLI and reports its exit code. `out`/`err` are the two streams so a test can
/// read them instead of a console.
///
/// Ported from `HeadlessRunner.RunAsync` (direct-link half). The polling loop is replaced by a
/// synchronous job — see `DIFFERENCES.md` item 34.
pub fn run(
    args: &[String],
    data_dir: &std::path::Path,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> i32 {
    if wants_help(args) {
        let _ = writeln!(out, "{USAGE}");
        return EXIT_OK;
    }
    // R3 transfer (R10 line: wake): `afraim72-cli wake` — probe the documented bridge
    // ports and, when nothing is alive, spawn the detached webui host from the sibling
    // binary. The reply says exactly which of the three happened; never a fake start.
    if args.first().map(|a| a == "wake").unwrap_or(false) {
        let reply = crate::native_launch_host::wake_now();
        let _ = writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(&reply).unwrap_or_default()
        );
        let ok = reply["ok"].as_bool().unwrap_or(false);
        if !ok {
            let _ = writeln!(
                err,
                "wake refused: {}",
                reply["error"].as_str().unwrap_or("unknown")
            );
            return EXIT_IO;
        }
        // give the spawned host a moment, then confirm a listener actually exists
        if reply["action"].as_str() == Some("spawned") {
            std::thread::sleep(std::time::Duration::from_millis(1200));
            match crate::native_launch_host::probe_running(300) {
                Some(port) => {
                    let _ = writeln!(out, "confirmed: bridge answering on 127.0.0.1:{port}");
                }
                None => {
                    let _ = writeln!(err, "spawned but no bridge answered within 300ms — check AFRAIM72_* env and logs");
                    return EXIT_IO;
                }
            }
        }
        return EXIT_OK;
    }
    // R5-TR-E (item 39): `install-native-host [--browser <name>]` — REAL install
    // of the afraim72.host manifests (Linux: the five NativeMessagingHosts dirs +
    // an executable launcher; Windows: HKCU reg.exe with captured output). The
    // host exe is THIS binary (write path from current_exe, honest error when
    // absent). Additive arm — the wake/headless paths above are untouched.
    if args
        .first()
        .map(|a| a == "install-native-host")
        .unwrap_or(false)
    {
        let browser = match flag_value(&args[1..], "--browser") {
            Ok(b) => b,
            Err(r) => {
                let _ = writeln!(err, "{}", r.message);
                return r.code;
            }
        };
        let host_exe =
            std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("afraim72-cli"));
        let home = crate::browser_integration::home_dir();
        return install_native_host_action(
            data_dir,
            browser.as_deref(),
            &home,
            &host_exe,
            out,
            err,
        );
    }
    // R5-TR-E (item 40): `install-protocol` — the afraim72:// system registrar.
    if args
        .first()
        .map(|a| a == "install-protocol")
        .unwrap_or(false)
    {
        let home = crate::browser_integration::home_dir();
        let host_exe =
            std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("afraim72-cli"));
        let xdg_data = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from);
        let xdg_cfg = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from);
        return install_protocol_action(
            data_dir,
            &home,
            xdg_data.as_deref(),
            xdg_cfg.as_deref(),
            &host_exe,
            out,
            err,
        );
    }
    let parsed = match parse_args(args) {
        Ok(a) => a,
        Err(r) => {
            let _ = writeln!(err, "{}", r.message);
            return r.code;
        }
    };
    let url = parsed.url.unwrap_or_default();
    let events = std::sync::Arc::new(crate::app_events::AppEvents::default());
    let mut engine =
        match crate::download_engine::DownloadEngine::new(data_dir.to_path_buf(), events) {
            Ok(e) => e,
            Err(e) => {
                let _ = writeln!(err, "engine init failed: {e}");
                return EXIT_IO;
            }
        };
    // Live-user fix (R7): the D1 assembly backstop (download_engine assemble path)
    // confines the final write to the ENGINE downloads root — an item folder outside
    // it can never complete ("assemble refused: path-escape"). An explicit `-o <dir>`
    // is the same trust level as typing the folder in settings, so adopt it as the
    // downloads ROOT of THIS run (in-memory; the stored default stays untouched).
    // Without this, `afraim72-cli -o ~/Downloads <url>` downloaded all segments at
    // 100% and then failed at assembly — a stranded .a72s* set and exit 3.
    if let Some(out_dir) = parsed
        .out_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let root = std::path::PathBuf::from(out_dir);
        if let Err(e) = std::fs::create_dir_all(&root) {
            let _ = writeln!(
                err,
                "-o {}: cannot create the destination folder: {e}",
                root.display()
            );
            return EXIT_IO;
        }
        match std::fs::canonicalize(&root) {
            Ok(canon) => engine.settings.downloads_dir = canon.to_string_lossy().into_owned(),
            Err(_) => engine.settings.downloads_dir = root.to_string_lossy().into_owned(),
        }
    }
    let nd = crate::download_engine::NewDownload {
        url: url.clone(),
        folder: parsed.out_dir.clone().unwrap_or_default(),
        auto_start: true,
        ..Default::default()
    };
    let id = match engine.add(nd) {
        Ok(id) => id,
        Err(e) => {
            let _ = writeln!(err, "add failed: {e}");
            return EXIT_USAGE;
        }
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30 * 60);
    loop {
        let items = engine.list();
        let Some(item) = items.iter().find(|i| i.id == id) else {
            let _ = writeln!(err, "item vanished");
            return EXIT_IO;
        };
        match item.state {
            crate::models::DownloadState::Completed => {
                let _ = writeln!(out, "completed: {}", item.full_path().display());
                let _ = engine.store.save();
                return EXIT_OK;
            }
            crate::models::DownloadState::Failed => {
                let _ = writeln!(err, "failed: {}", item.error);
                return EXIT_NETWORK;
            }
            _ => {
                let _ = writeln!(
                    out,
                    "{} | {}/{} | {}",
                    item.file_name,
                    crate::engine_pure::fmt_size(item.received()),
                    crate::engine_pure::fmt_size(item.total_size),
                    crate::engine_pure::fmt_speed(engine.measured_speed_bps())
                );
            }
        }
        if std::time::Instant::now() > deadline {
            let _ = writeln!(err, "timeout after 30 minutes");
            let _ = engine.pause(id);
            return EXIT_NETWORK;
        }
        std::thread::sleep(std::time::Duration::from_millis(800));
        engine.tick();
    }
}

/// Entry used by the afraim72-cli binary.
pub fn run_cli(args: &[String], data_dir: &std::path::Path) -> i32 {
    let mut out = std::io::stdout();
    let mut err = std::io::stderr();
    run(args, data_dir, &mut out, &mut err)
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- Live-user fix (R7): `-o` outside the data dir completes ------------

    #[test]
    fn cli_download_with_out_dir_outside_the_data_root_completes_and_lands_there() {
        // RED first (on the shipped tree): `-o` outside settings.downloads_dir
        // downloaded every segment, then the D1 assembly backstop refused the
        // final write (path-escape) — exit 3 and stranded .a72s* segments.
        let net_ok = crate::test_http::net_gate();
        if !net_ok {
            return; // loopback-only harness; nothing network-external here
        }
        let f = crate::test_http::TestServer::start();
        let body: Vec<u8> = (0..64u32).flat_map(|b| b.to_le_bytes()).collect();
        let len = body.len().to_string();
        f.mount("/f.bin", 200, &[("Content-Length", len.as_str())], &body);
        let data = std::env::temp_dir().join(format!("a72-cli-o-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&data).unwrap();
        // the engine default root (<data>/Downloads) and the explicit -o are
        // deliberately DIFFERENT trees — that is the case the shipped tree failed
        let out_dir = std::env::temp_dir().join(format!("a72-cli-out-{}", uuid::Uuid::new_v4()));
        let args: Vec<String> = [
            "-o".to_string(),
            out_dir.to_string_lossy().into_owned(),
            f.url("/f.bin"),
        ]
        .to_vec();
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run(&args, &data, &mut out, &mut err);
        assert_eq!(
            code,
            EXIT_OK,
            "out={} err={}",
            String::from_utf8_lossy(&out),
            String::from_utf8_lossy(&err)
        );
        let landed = out_dir.join("f.bin");
        assert!(
            landed.is_file(),
            "the file must land inside -o: {out_dir:?}"
        );
        assert_eq!(std::fs::read(&landed).unwrap(), body, "byte-exact assembly");
        // no stranded segment files next to the landed file
        let stray: Vec<_> = std::fs::read_dir(&out_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".a72s0"))
            .collect();
        assert!(stray.is_empty(), "no stranded segment part: {stray:?}");
        // the stored default downloads dir is NOT rewritten by the run
        let e = crate::download_engine::DownloadEngine::new(
            data.clone(),
            std::sync::Arc::new(crate::app_events::AppEvents::default()),
        )
        .unwrap();
        assert_ne!(
            e.settings.downloads_dir,
            out_dir.to_string_lossy().into_owned(),
            "the run must adopt -o in-memory only, never persist it as the default"
        );
        std::fs::remove_dir_all(data).ok();
        std::fs::remove_dir_all(out_dir).ok();
    }

    #[test]
    fn scheme_rules_match_the_csharp_contract() {
        assert!(accepted_scheme("https://x.test/a"));
        assert!(accepted_scheme("HTTP://x.test/a"));
        assert!(accepted_scheme("ftp://host/f"));
        assert!(!accepted_scheme("C:\\file.exe"));
        assert!(!accepted_scheme("gopher://x.test"));
    }

    #[test]
    fn parse_args_reads_o_and_q_and_positional() {
        let args: Vec<String> = ["-o", "/tmp/x", "-q", "1080", "https://y.test/f.bin"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let a = parse_args(&args).unwrap();
        assert_eq!(a.out_dir.as_deref(), Some("/tmp/x"));
        assert_eq!(a.quality, "1080");
        assert_eq!(a.url.as_deref(), Some("https://y.test/f.bin"));
    }

    #[test]
    fn missing_url_and_bad_scheme_are_usage_refusals() {
        let r = parse_args(&[]).unwrap_err();
        assert_eq!(r.code, EXIT_USAGE);
        let args: Vec<String> = ["C:\\evil.exe"].iter().map(|s| s.to_string()).collect();
        let r2 = parse_args(&args).unwrap_err();
        assert!(r2.message.contains("unsupported scheme"));
    }

    // ---- R5-TR-E items 39/40: the install actions ------------------------------

    #[test]
    fn install_native_host_action_prints_an_install_report_json() {
        // everything under temp dirs — the REAL user dirs are never touched
        let data = std::env::temp_dir().join(format!("a72-cli-act-{}", uuid::Uuid::new_v4()));
        let home = std::env::temp_dir().join(format!("a72-cli-home-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&home).unwrap();
        let host_exe = home.join("afraim72-cli");
        std::fs::write(&host_exe, b"#!/bin/sh\nexit 0\n").unwrap();
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code =
            install_native_host_action(&data, Some("chrome"), &home, &host_exe, &mut out, &mut err);
        assert_eq!(code, EXIT_OK);
        assert!(
            err.is_empty(),
            "stderr must stay empty on success: {}",
            String::from_utf8_lossy(&err)
        );
        let parsed: serde_json::Value =
            serde_json::from_slice(&out).expect("stdout must be the InstallReport JSON");
        assert_eq!(parsed[0]["browser"], "chrome");
        assert!(parsed[0]["manifest_path"].is_string(), "{parsed}");
        assert!(parsed[0]["actions"].is_array(), "{parsed}");
        // --browser without a value is a usage refusal naming the flag
        let args: Vec<String> = ["install-native-host".into(), "--browser".into()]
            .into_iter()
            .collect();
        let mut out2 = Vec::new();
        let mut err2 = Vec::new();
        let code2 = run(&args, &data, &mut out2, &mut err2);
        assert_eq!(code2, EXIT_USAGE);
        assert!(String::from_utf8_lossy(&err2).contains("--browser requires a value"));
        std::fs::remove_dir_all(data).ok();
        std::fs::remove_dir_all(home).ok();
    }

    #[test]
    fn install_protocol_action_refuses_on_unsupported_platforms_honestly() {
        let data = std::env::temp_dir().join(format!("a72-cli-proto-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&data).unwrap();
        let mut out = Vec::new();
        let mut err = Vec::new();
        // a fake non-implemented platform → honest refusal, EXIT_IO, both halves named
        let code = install_protocol_dispatch(
            "sunos",
            &data,
            &data,
            None,
            None,
            std::path::Path::new("/opt/a72/afraim72-cli"),
            &mut out,
            &mut err,
        );
        assert_eq!(code, EXIT_IO);
        assert!(out.is_empty(), "nothing is claimed on stdout");
        let msg = String::from_utf8_lossy(&err);
        assert!(msg.contains("sunos"), "{msg}");
        assert!(
            msg.contains("linux") && msg.contains("windows"),
            "the supported set is named: {msg}"
        );
        // the real windows dispatch writes the AR-20 .reg file (generator reuse,
        // importable — no registry call from here on ANY platform)
        let mut out2 = Vec::new();
        let mut err2 = Vec::new();
        let code2 = install_protocol_dispatch(
            "windows",
            &data,
            &data,
            None,
            None,
            std::path::Path::new(r"C:\Program Files\Afraim72\afraim72.exe"),
            &mut out2,
            &mut err2,
        );
        assert_eq!(code2, EXIT_OK);
        let reg_file = data
            .join("browser-integration")
            .join("afraim72-protocol.reg");
        assert!(reg_file.is_file(), "{}", reg_file.display());
        assert_eq!(
            std::fs::read(&reg_file).unwrap(),
            crate::launch_host::windows_protocol_reg(r"C:\Program Files\Afraim72\afraim72.exe")
                .unwrap()
                .as_bytes(),
            "the .reg is byte-identical to the locked AR-20 generator output"
        );
        std::fs::remove_dir_all(data).ok();
    }
}
