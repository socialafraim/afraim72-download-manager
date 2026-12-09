//! afraim72-cli — the headless command line. Delegates to afraim72_core::cli which
//! implements the C#-parity CLI contract (schemes, exit codes, refusal messages).
//!
//! R5-TR-E additions (items 40/41):
//!  - `--protocol <url>` / `protocol-launch <url>` — the afraim72:// entry point
//!    (matrix row 63): parses via launch_host::parse and dispatches honestly
//!    (live bridge → real rpc hand-over; no bridge → safe single-owner engine add).
//!  - `serve [--tray] [--hidden] [--port N]` — parses the flags and forwards to the
//!    SIBLING afraim72-webui binary via spawn_detached_serve (decision 1: webui
//!    owns the engine+bridge startup; cli only parses and launches).

use afraim72_core::cli::{Refusal, EXIT_IO, EXIT_OK, EXIT_USAGE};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // One data folder for every binary (afraim72_core::paths): absolute, never the cwd,
    // so this pidfile guard and the server it spawns look at the same place.
    let data_dir = match afraim72_core::paths::data_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("afraim72: {e}");
            std::process::exit(EXIT_IO);
        }
    };
    std::fs::create_dir_all(&data_dir).ok();
    // MCP JSON-RPC over stdio (§9.5) and the extension native-messaging host (6-EXT §2)
    // are real entry points of this binary, not dead library code.
    if args.iter().any(|a| a == "--mcp") {
        let events = std::sync::Arc::new(afraim72_core::app_events::AppEvents::default());
        let engine = std::sync::Arc::new(std::sync::Mutex::new(
            match afraim72_core::download_engine::DownloadEngine::new(data_dir, events.clone()) {
                Ok(e) => e,
                Err(e) => {
                    eprintln!("engine init failed: {e}");
                    std::process::exit(4);
                }
            },
        ));
        let code = afraim72_core::mcp_server::run_stdio(engine);
        std::process::exit(code);
    }
    if args.iter().any(|a| a == "--native-host") {
        let events = std::sync::Arc::new(afraim72_core::app_events::AppEvents::default());
        let engine = std::sync::Arc::new(std::sync::Mutex::new(
            match afraim72_core::download_engine::DownloadEngine::new(data_dir, events.clone()) {
                Ok(e) => e,
                Err(e) => {
                    eprintln!("engine init failed: {e}");
                    std::process::exit(4);
                }
            },
        ));
        let code = afraim72_core::native_launch_host::host_main(
            engine,
            events,
            &mut std::io::stdin(),
            &mut std::io::stdout(),
        );
        std::process::exit(code);
    }
    // R5-TR-E (item 40): the afraim72:// entry point — `protocol-launch <url>` is
    // what the .desktop Exec line calls (launch_host.rs linux_desktop_file), and
    // `--protocol <url>` is the generic form (matrix row 63: "نقطة إدخال تستدعي
    // launch_host::parse من cli/main.rs").
    if let Some(url) = protocol_url(&args) {
        std::process::exit(run_protocol_launch(&data_dir, &url));
    }
    // R5-TR-E (item 41): `serve [--tray] [--hidden] [--port N]` — parse here,
    // forward to the sibling webui (decision 1).
    // The browser extension launches `Afraim72.exe --background`: engine and tray only, no
    // window and no focus steal (CHANGELOG 2.6.0). That is the hidden serve start this tree
    // already has, so the flag maps onto it instead of being refused as an unknown option.
    if wants_background(&args) {
        match parse_serve_args(&["--tray".to_string(), "--hidden".to_string()]) {
            Ok(plan) => std::process::exit(serve_launch(&plan)),
            Err(r) => {
                eprintln!("{}", r.message);
                std::process::exit(r.code);
            }
        }
    }
    if args.first().map(|a| a == "serve").unwrap_or(false) {
        match parse_serve_args(&args[1..]) {
            Ok(plan) => std::process::exit(serve_launch(&plan)),
            Err(r) => {
                eprintln!("{}", r.message);
                std::process::exit(r.code);
            }
        }
    }
    let code = afraim72_core::cli::run_cli(&args, &data_dir);
    std::process::exit(code);
}

// ---------------------------------------------------------------------------
// item 40: the afraim72:// dispatch
// ---------------------------------------------------------------------------

/// The extension's `--background` flag, recognized anywhere on the command line. A pure
/// predicate so the acceptance rule is testable without starting a serve.
fn wants_background(args: &[String]) -> bool {
    args.iter().any(|a| a == "--background")
}

fn protocol_url(args: &[String]) -> Option<String> {
    if args
        .first()
        .map(|a| a == "protocol-launch")
        .unwrap_or(false)
    {
        return args.get(1).cloned();
    }
    args.iter()
        .position(|a| a == "--protocol")
        .and_then(|i| args.get(i + 1).cloned())
}

fn now_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Minimal loopback POST /rpc (no new dependencies; the bridge contract is
/// X-A72-Token + X-A72-Nonce + X-A72-Stamp with a JSON body — browser_api.rs).
/// Returns the raw JSON body text, honest errors on every failure kind.
fn bridge_rpc(method: &str, params: &str, token: &str, port: u16) -> Result<String, String> {
    use std::io::{Read as _, Write as _};
    let body = format!(r#"{{"id":1,"method":"{method}","params":{params}}}"#);
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port))
        .map_err(|e| format!("connect 127.0.0.1:{port} failed: {e}"))?;
    let nonce = format!("proto-{}-{}", now_millis(), std::process::id());
    let req = format!(
        "POST /rpc HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nX-A72-Token: {token}\r\nX-A72-Nonce: {nonce}\r\nX-A72-Stamp: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        now_millis(),
        body.len()
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("POST /rpc write failed: {e}"))?;
    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|e| format!("POST /rpc read failed: {e}"))?;
    let text = String::from_utf8_lossy(&raw).into_owned();
    let body = text.split("\r\n\r\n").nth(1).ok_or_else(|| {
        format!(
            "bridge answered without an HTTP body: {}",
            text.lines().next().unwrap_or("")
        )
    })?;
    Ok(body.to_string())
}

/// The add/show half of the afraim72:// dispatch. Honesty rules:
///  - a LIVE bridge is the ONLY owner of the store — the URL is handed over via
///    a real rpc add (token from the bridge token file, never invented);
///  - with NO live instance this process is the single owner: engine add with
///    auto_start, the record persists in the store, and the message says exactly
///    what will happen next;
///  - show = ensure the webui surface is up (wake_now's three literal words) and
///    print its URL — there is no separate window host in this tree, and the
///    message says so instead of pretending a window opened.
fn run_protocol_launch(data_dir: &std::path::Path, url: &str) -> i32 {
    let cmd = match afraim72_core::launch_host::parse(url) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("afraim72:// refused: {e}");
            return EXIT_USAGE;
        }
    };
    match cmd {
        afraim72_core::launch_host::LaunchCommand::ShowWindow => {
            match afraim72_core::native_launch_host::probe_running(300) {
                Some(port) => {
                    println!("app already running — surface: http://127.0.0.1:{port} (the webui IS the window surface in this tree)");
                    EXIT_OK
                }
                None => {
                    let reply = afraim72_core::native_launch_host::wake_now();
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&reply).unwrap_or_default()
                    );
                    if reply["ok"].as_bool().unwrap_or(false) {
                        std::thread::sleep(std::time::Duration::from_millis(1200));
                        match afraim72_core::native_launch_host::probe_running(300) {
                            Some(port) => println!("surface: http://127.0.0.1:{port}"),
                            None => {
                                eprintln!(
                                    "spawned but no bridge answered within the confirm window"
                                );
                                return EXIT_IO;
                            }
                        }
                        EXIT_OK
                    } else {
                        eprintln!(
                            "wake refused: {}",
                            reply["error"].as_str().unwrap_or("unknown")
                        );
                        EXIT_IO
                    }
                }
            }
        }
        afraim72_core::launch_host::LaunchCommand::AddUrl(link) => {
            dispatch_add(data_dir, &link, "url")
        }
        afraim72_core::launch_host::LaunchCommand::AddMagnet(magnet) => {
            dispatch_add(data_dir, &magnet, "uri")
        }
    }
}

fn dispatch_add(data_dir: &std::path::Path, link: &str, param_name: &str) -> i32 {
    if let Some(port) = afraim72_core::native_launch_host::probe_running(300) {
        // a live bridge owns the store — hand the link over, print its literal reply
        let token_path = data_dir.join(afraim72_core::browser_api::BRIDGE_TOKEN_FILE);
        let token = std::fs::read_to_string(&token_path)
            .map(|t| t.trim().to_string())
            .ok()
            .filter(|t| t.len() >= 16);
        let Some(token) = token else {
            eprintln!("bridge is live on 127.0.0.1:{port} but no readable token file at {} — pair the extension first, or stop the app and retry so this handler can add directly", token_path.display());
            return EXIT_IO;
        };
        let params = format!(
            r#"{{"{param_name}":{},"autoStart":true}}"#,
            serde_json::to_string(link).unwrap_or_default()
        );
        match bridge_rpc("add", &params, &token, port) {
            Ok(reply) => {
                println!("handed to the live bridge on 127.0.0.1:{port}: {reply}");
                EXIT_OK
            }
            Err(e) => {
                eprintln!("bridge hand-over refused: {e}");
                EXIT_IO
            }
        }
    } else {
        // no live instance — this process is the single store owner
        let events = std::sync::Arc::new(afraim72_core::app_events::AppEvents::default());
        let mut engine = match afraim72_core::download_engine::DownloadEngine::new(
            data_dir.to_path_buf(),
            events,
        ) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("engine init failed: {e}");
                return EXIT_IO;
            }
        };
        let nd = afraim72_core::download_engine::NewDownload {
            url: link.to_string(),
            auto_start: true,
            ..Default::default()
        };
        match engine.add(nd) {
            Ok(id) => {
                println!("added to the engine store: {id} (auto-start; a later `afraim72-cli serve`/webui run owns it from here)");
                EXIT_OK
            }
            Err(e) => {
                eprintln!("add refused by the engine: {e}");
                EXIT_USAGE
            }
        }
    }
}

// ---------------------------------------------------------------------------
// item 41: serve — parse + forward to the sibling webui
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
pub struct ServePlan {
    pub port: u16,
    pub hidden: bool,
    pub tray: bool,
}

fn serve_refusal(msg: &str) -> Refusal {
    Refusal {
        code: EXIT_USAGE,
        message: format!(
            "afraim72-cli serve — headless serve of the sibling webui host\n\nUSAGE:\n  afraim72-cli serve [--tray] [--hidden] [--port N]\n\n--tray   = hidden + serve.pid (NO desktop tray exists in this tree — the real tray is\n           pending on the Windows shell: installer/BUILD-ON-WINDOWS.md)\n--hidden = quiet startup, no browser is ever opened by serve\n--port N = webui port (default 8080)\n\nerror: {msg}"
        ),
    }
}

/// Pure parser for the serve arm (test name: serve_args_parse_tray_hidden_port_and_reject_junk).
pub fn parse_serve_args(args: &[String]) -> Result<ServePlan, Refusal> {
    let mut port: Option<u16> = None;
    let mut hidden = false;
    let mut tray = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--tray" => tray = true,
            "--hidden" => hidden = true,
            "--port" => {
                let raw = args
                    .get(index + 1)
                    .ok_or_else(|| serve_refusal("--port requires a numeric port value"))?;
                let parsed: u16 = raw.parse().map_err(|_| {
                    serve_refusal(&format!("--port {raw} is not a valid port (0..=65535)"))
                })?;
                port = Some(parsed);
                index += 1;
            }
            other => {
                return Err(serve_refusal(&format!(
                    "unknown serve flag {other:?} — serve accepts only --tray, --hidden, --port N"
                )))
            }
        }
        index += 1;
    }
    Ok(ServePlan {
        port: port.unwrap_or(8080),
        hidden,
        tray,
    })
}

/// The sibling afraim72-webui next to THIS binary (the packaged layout keeps the
/// two side by side — same resolution wake_now uses).
pub fn resolve_sibling_webui(exe_dir: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let unix = exe_dir.join("afraim72-webui");
    let windows = exe_dir.join("afraim72-webui.exe");
    if unix.is_file() {
        Ok(unix)
    } else if windows.is_file() {
        Ok(windows)
    } else {
        Err(format!(
            "no sibling afraim72-webui next to {} — `afraim72-cli serve` launches the webui host binary (build it: cargo build -p afraim72-webui); refusing honestly instead of faking a serve",
            exe_dir.display()
        ))
    }
}

fn serve_launch(plan: &ServePlan) -> i32 {
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("serve refused: current_exe failed: {e}");
            return EXIT_IO;
        }
    };
    // early declarative refusal: if THIS data dir's pidfile holds a live afraim72
    // process, refuse BEFORE spawning (the child re-checks after its bind — bind
    // remains the final arbiter, the pidfile the declarative one)
    // One data folder for every binary (afraim72_core::paths): absolute, never the cwd,
    // so this pidfile guard and the server it spawns look at the same place.
    let data_dir = match afraim72_core::paths::data_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("serve refused: {e}");
            return EXIT_IO;
        }
    };
    if let Err(e) = precheck_serve_pidfile(&data_dir) {
        eprintln!("serve refused: {e}");
        return EXIT_IO;
    }
    let webui =
        match resolve_sibling_webui(exe.parent().unwrap_or_else(|| std::path::Path::new("."))) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("serve refused: {e}");
                return EXIT_IO;
            }
        };
    // the child inherits this environment (spawn_detached_serve contract)
    std::env::set_var(
        "AFRAIM72_SERVE_HIDDEN",
        if plan.hidden || plan.tray { "1" } else { "0" },
    );
    std::env::set_var("AFRAIM72_SERVE_TRAY", if plan.tray { "1" } else { "0" });
    std::env::set_var("AFRAIM72_WEBUI_PORT", plan.port.to_string());
    let pid = match afraim72_core::native_launch_host::spawn_detached_serve(&webui) {
        Ok(pid) => pid,
        Err(e) => {
            eprintln!("serve refused: {e}");
            return EXIT_IO;
        }
    };
    println!(
        "serve: detached afraim72-webui spawned (pid {pid}, port {}, tray {}, hidden {})",
        plan.port,
        plan.tray,
        plan.hidden || plan.tray
    );
    // confirm THIS serve's own surface (the exact requested port), not just any
    // bridge in the 7272..=7290 family — precision beats a generic probe here
    std::thread::sleep(std::time::Duration::from_millis(1200));
    match confirm_webui_surface(plan.port) {
        Ok(()) => {
            println!("confirmed: webui surface answering on http://127.0.0.1:{} (serve.pid written by the child)", plan.port);
            EXIT_OK
        }
        Err(e) => {
            let extra = match afraim72_core::native_launch_host::probe_running(300) {
                Some(port) => format!(
                    " (a bridge IS alive on 127.0.0.1:{port} — check AFRAIM72_WEBUI_PORT env)"
                ),
                None => String::new(),
            };
            eprintln!("serve: spawned but the webui surface did not answer on port {} within the confirm window: {e}{extra}", plan.port);
            EXIT_IO
        }
    }
}

/// One HTTP GET against 127.0.0.1:`port` — ANY response proves the surface.
fn confirm_webui_surface(port: u16) -> Result<(), String> {
    use std::io::Read as _;
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port))
        .map_err(|e| format!("connect refused: {e}"))?;
    stream
        .set_read_timeout(Some(std::time::Duration::from_millis(500)))
        .ok();
    std::io::Write::write_all(
        &mut stream,
        format!("GET /api/state HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")
            .as_bytes(),
    )
    .map_err(|e| format!("write failed: {e}"))?;
    let mut buf = [0u8; 128];
    match stream.read(&mut buf) {
        Ok(n) if n > 0 => Ok(()),
        _ => Err("no response bytes".into()),
    }
}

/// Parent-side early refusal (mirror of the webui's own rule): a live afraim72
/// pid in the data dir's serve.pid means an instance is already serving. The
/// message names the pidfile, the pid, and its recorded port. A dead/foreign pid
/// is left to the child to replace (documented stale recovery).
fn precheck_serve_pidfile(data_dir: &std::path::Path) -> Result<(), String> {
    let path = data_dir.join("serve.pid");
    let Ok(bytes) = std::fs::read(&path) else {
        return Ok(());
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return Ok(());
    };
    let Some(pid) = value.get("pid").and_then(|x| x.as_u64()) else {
        return Ok(());
    };
    let recorded_port = value.get("port").and_then(|x| x.as_u64()).unwrap_or(0);
    let alive = std::path::Path::new(&format!("/proc/{pid}")).exists();
    let cmdline_afraim72 = std::fs::read(format!("/proc/{pid}/cmdline")).ok().map(|b| {
        b.split(|c| *c == 0)
            .any(|p| String::from_utf8_lossy(p).contains("afraim72"))
    });
    if alive && (cmdline_afraim72 == Some(true) || pid as u32 == std::process::id()) {
        return Err(format!(
            "instance already serving — serve.pid at {} holds live pid {pid} (recorded port {recorded_port}, cmdline is an afraim72 process); stop it first or point AFRAIM72_DATA_DIR elsewhere",
            path.display()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    fn tmp(tag: &str) -> std::path::PathBuf {
        // uuid is not a dependency of this crate — a nanos+pid tag is unique enough
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let d = std::env::temp_dir().join(format!("a72-cli-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn background_flag_is_recognized_and_maps_to_the_hidden_tray_plan() {
        assert!(wants_background(&s(&["--background"])));
        assert!(!wants_background(&s(&["--backgrounds"])));
        assert!(!wants_background(&s(&["serve", "--hidden"])));
        let plan = parse_serve_args(&s(&["--tray", "--hidden"])).expect("background plan");
        assert!(plan.hidden, "--background must start hidden");
        assert!(plan.tray, "--background keeps the tray");
    }

    #[test]
    fn serve_args_parse_tray_hidden_port_and_reject_junk() {
        let plan = parse_serve_args(&s(&["--tray"])).unwrap();
        assert_eq!(
            plan,
            ServePlan {
                port: 8080,
                hidden: false,
                tray: true
            }
        );
        let plan = parse_serve_args(&s(&["--hidden", "--port", "9000"])).unwrap();
        assert_eq!(
            plan,
            ServePlan {
                port: 9000,
                hidden: true,
                tray: false
            }
        );
        // junk is refused with the serve usage and a named reason
        let e = parse_serve_args(&s(&["--port", "abc"])).unwrap_err();
        assert_eq!(e.code, EXIT_USAGE);
        assert!(e.message.contains("not a valid port"), "{}", e.message);
        let e = parse_serve_args(&s(&["--port"])).unwrap_err();
        assert!(
            e.message.contains("requires a numeric port"),
            "{}",
            e.message
        );
        let e = parse_serve_args(&s(&["--bogus"])).unwrap_err();
        assert!(e.message.contains("unknown serve flag"), "{}", e.message);
        let e = parse_serve_args(&s(&["extra-positional"])).unwrap_err();
        assert!(e.message.contains("unknown serve flag"), "{}", e.message);
    }

    #[test]
    fn serve_without_a_sibling_webui_is_refused_honestly() {
        let empty = tmp("serve");
        let e = resolve_sibling_webui(&empty).unwrap_err();
        assert!(e.contains("afraim72-webui"), "{e}");
        assert!(e.contains("refusing honestly"), "{e}");
        // the happy path finds the sibling when it exists
        let dir = tmp("serve2");
        std::fs::write(dir.join("afraim72-webui"), b"binary").unwrap();
        assert_eq!(
            resolve_sibling_webui(&dir).unwrap(),
            dir.join("afraim72-webui")
        );
        std::fs::remove_dir_all(empty).ok();
        std::fs::remove_dir_all(dir).ok();
    }
}
