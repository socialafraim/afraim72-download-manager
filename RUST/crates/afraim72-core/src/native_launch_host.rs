//! Ported from NativeLaunchHost.cs — the extension's native-messaging host
//! (afraim72-host): 4-byte LE length-prefixed JSON over stdio (6-EXT §2).
//! `{"type":"show"}` publishes `AppEvent::ShowRequested` — the desktop/webui loop owns
//! the actual window; core only reports that the launch request was published.

use crate::app_events::{AppEvent, AppEvents};
// R7 fix: only Write is used at module scope (Read was unused — the reader side
// imports its own trait bounds where needed).
use std::io::Write as _;
use std::sync::{Arc, Mutex};

/// R3 transfer (R10 line: wake): the ports the bridge probes for a live instance
/// (7272..=7290 — the documented bridge port family).
pub const WAKE_PROBE_PORTS: std::ops::RangeInclusive<u16> = 7272..=7290;

/// R3 transfer (R10 line: wake): is an instance alive on any of the bridge ports?
/// `/ping` answers with an HTTP status line — any response proves a listener.
pub fn probe_running(timeout_ms: u64) -> Option<u16> {
    for port in WAKE_PROBE_PORTS {
        let addr = format!("127.0.0.1:{port}");
        let Ok(mut stream) = std::net::TcpStream::connect_timeout(
            &addr.parse().ok()?,
            Duration::from_millis(timeout_ms.min(300)),
        ) else {
            continue;
        };
        // one quick HTTP request; ANY response means the bridge is alive
        let _ = stream.write_all(
            format!("GET /ping HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        );
        let mut buf = [0u8; 256];
        let _ = stream.set_read_timeout(Some(Duration::from_millis(timeout_ms.min(300))));
        match std::io::Read::read(&mut stream, &mut buf) {
            Ok(n) if n > 0 => return Some(port),
            _ => continue,
        }
    }
    None
}

/// R3 transfer (R10 line: wake): spawn a detached webui host next to the current
/// executable (the packaged layout keeps afraim72-cli and afraim72-webui side by
/// side). unix: setsid so the child survives the host process; the environment is
/// inherited (AFRAIM72_* carry the data dir and ports). Returns the child pid.
pub fn spawn_detached_serve(webui_exe: &std::path::Path) -> Result<u32, String> {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(webui_exe);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        // SAFETY exception registered like the parallel line's: pre_exec runs setsid
        // (libc) once in the forked child, before exec — one registered site.
        use std::os::unix::process::CommandExt;
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        // CREATE_NO_WINDOW as well: the child must never get a console of its own, even
        // if it is ever built as a console binary again (v2.18.3, the CMD-window fix).
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
    }
    let child = cmd
        .spawn()
        .map_err(|e| format!("spawn {} failed: {e}", webui_exe.display()))?;
    Ok(child.id())
}

/// R3 transfer (R10 line: wake): the shared wake decision — probe first; when no
/// instance answers, spawn the sibling webui host. The reply states exactly what
/// happened (already-running / spawned / refused) and never pretends.
pub fn wake_now() -> serde_json::Value {
    if let Some(port) = probe_running(300) {
        return serde_json::json!({ "ok": true, "action": "already-running", "port": port });
    }
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            return serde_json::json!({ "ok": false, "error": format!("current_exe failed: {e}") })
        }
    };
    let dir = exe.parent().unwrap_or_else(|| std::path::Path::new("."));
    let webui = dir.join("afraim72-webui");
    let webui_exe = if webui.is_file() {
        webui
    } else if cfg!(windows) {
        dir.join("afraim72-webui.exe")
    } else {
        webui
    };
    if !webui_exe.is_file() {
        return serde_json::json!({
            "ok": false,
            "action": "refused",
            "error": format!("no sibling afraim72-webui host next to {}", exe.display()),
        });
    }
    match spawn_detached_serve(&webui_exe) {
        Ok(pid) => serde_json::json!({ "ok": true, "action": "spawned", "pid": pid }),
        Err(e) => serde_json::json!({ "ok": false, "action": "refused", "error": e }),
    }
}

pub fn read_message(reader: &mut dyn std::io::Read) -> Option<Vec<u8>> {
    let mut len_bytes = [0u8; 4];
    match reader.read_exact(&mut len_bytes) {
        Ok(_) => {}
        Err(_) => return None,
    }
    let len = u32::from_le_bytes(len_bytes) as usize;
    if len == 0 || len > 10 * 1024 * 1024 {
        return None;
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).ok()?;
    Some(buf)
}

pub fn write_message(w: &mut dyn std::io::Write, msg: &[u8]) -> Result<(), String> {
    let len = (msg.len() as u32).to_le_bytes();
    w.write_all(&len).map_err(|e| e.to_string())?;
    w.write_all(msg).map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())
}

/// The host loop: reads requests, answers from the real engine, exits on "exit"/EOF.
/// `{"type":"show"}` (BRIDGE-API.md §2) publishes `AppEvent::ShowRequested` so the
/// app-owner loop can start/raise the window (tray-launch is desktop-side behavior);
/// the host itself only confirms the request was delivered.
pub fn host_main(
    engine: Arc<Mutex<crate::download_engine::DownloadEngine>>,
    events: Arc<AppEvents>,
    input: &mut dyn std::io::Read,
    output: &mut dyn std::io::Write,
) -> i32 {
    loop {
        let Some(raw) = read_message(input) else {
            return 0;
        };
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(&raw) else {
            let _ = write_message(output, br#"{"error":"bad json"}"#);
            continue;
        };
        let t = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        let reply = match t {
            "exit" => return 0,
            "state" => {
                let e = engine.lock().unwrap();
                serde_json::json!({ "items": e.list(), "speedBps": e.measured_speed_bps() })
            }
            "add" => {
                let url = v
                    .get("url")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                let mut e = engine.lock().unwrap();
                match e.add(crate::download_engine::NewDownload {
                    url,
                    ..Default::default()
                }) {
                    Ok(id) => serde_json::json!({ "id": id.to_string() }),
                    Err(err) => serde_json::json!({ "error": err }),
                }
            }
            "show" => {
                events.publish(AppEvent::ShowRequested);
                serde_json::json!({ "ok": true, "action": "show-published" })
            }
            // R3 transfer (R10 line: wake): the extension's btnWake lands here —
            // probe the documented bridge ports and, when nothing is alive, spawn
            // the detached host. The reply says exactly which of the three happened.
            "wake" => wake_now(),
            other => serde_json::json!({ "error": format!("unknown type {other}") }),
        };
        if write_message(
            output,
            serde_json::to_vec(&reply).unwrap_or_default().as_slice(),
        )
        .is_err()
        {
            return 1;
        }
    }
}

use std::time::Duration;

#[cfg(test)]
mod tests {
    use super::*;

    /// R5-TR-E-E2 (reserve): serializes every test that touches the REAL
    /// 7272..=7290 probe-port family. `wake_replies_already_running…` binds
    /// 127.0.0.1:7272 as a stand-in bridge while `the_wake_message…` requires
    /// the family EMPTY — run concurrently they race each other (one observes
    /// the other's listener: "already-running" where "refused" was due, or an
    /// AddrInUse on the bind). Test-only infrastructure; production code and
    /// every asserted contract stay exactly as they were.
    static PORT_TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn port_guard() -> std::sync::MutexGuard<'static, ()> {
        // poison-recovering: a panicking sibling test must never wedge the rest
        PORT_TESTS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[test]
    fn framing_roundtrips_exact_bytes() {
        let payload = br#"{"hello":"world"}"#;
        let mut buf = Vec::new();
        write_message(&mut buf, payload).unwrap();
        assert_eq!(&buf[..4], &(payload.len() as u32).to_le_bytes());
        let mut reader: &[u8] = &buf;
        assert_eq!(read_message(&mut reader).unwrap(), payload);
        assert!(read_message(&mut reader).is_none(), "EOF ends the stream");
    }

    #[test]
    fn zero_and_oversized_lengths_are_refused() {
        let zero = 0u32.to_le_bytes();
        let mut r: &[u8] = &zero;
        assert!(read_message(&mut r).is_none());
        let huge = (50u32 * 1024 * 1024).to_le_bytes();
        let mut r2: &[u8] = &huge;
        assert!(read_message(&mut r2).is_none());
    }

    #[test]
    fn wake_replies_already_running_when_a_bridge_answers_on_the_probed_ports() {
        let _guard = port_guard();
        // a stand-in bridge on the FIRST probed port answers anything
        let listener = std::net::TcpListener::bind("127.0.0.1:7272").unwrap();
        std::thread::spawn(move || {
            for s in listener.incoming() {
                let Ok(mut s) = s else { break };
                use std::io::{Read as _, Write as _};
                let mut buf = [0u8; 128];
                let _ = s.read(&mut buf);
                let _ = s.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                );
            }
        });
        let reply = wake_now();
        assert_eq!(
            reply["action"], "already-running",
            "the probe found the live bridge: {reply}"
        );
        assert_eq!(reply["port"], 7272);
    }

    #[test]
    fn the_wake_message_replies_with_an_explicit_action_word() {
        let _guard = port_guard();
        let d = std::env::temp_dir().join(format!("a72-host-wake-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let engine = Arc::new(Mutex::new(
            crate::download_engine::DownloadEngine::new(
                d.clone(),
                Arc::new(crate::app_events::AppEvents::default()),
            )
            .unwrap(),
        ));
        let events = Arc::new(AppEvents::default());
        let mut framed = Vec::new();
        write_message(&mut framed, br#"{"type":"wake"}"#).unwrap();
        let mut input = std::io::Cursor::new(framed);
        let mut output = Vec::new();
        let code = host_main(engine, events, &mut input, &mut output);
        assert_eq!(code, 0);
        let mut reader: &[u8] = &output;
        let reply = read_message(&mut reader).unwrap();
        let reply: serde_json::Value = serde_json::from_slice(&reply).unwrap();
        // inside the test process there is no sibling afraim72-webui — the reply must
        // be an explicit refusal, never a fake success
        assert_eq!(
            reply["action"], "refused",
            "honest refusal without a sibling host: {reply}"
        );
        assert!(
            reply["error"]
                .as_str()
                .unwrap_or("")
                .contains("afraim72-webui"),
            "{reply}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn show_message_publishes_show_requested() {
        let d = std::env::temp_dir().join(format!("a72-host-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let engine = Arc::new(Mutex::new(
            crate::download_engine::DownloadEngine::new(
                d.clone(),
                Arc::new(crate::app_events::AppEvents::default()),
            )
            .unwrap(),
        ));
        let events = Arc::new(AppEvents::default());
        let rx = events.subscribe();
        // frame the launch request exactly as the browser would send it
        let mut framed = Vec::new();
        write_message(&mut framed, br#"{"type":"show"}"#).unwrap();
        let mut input = std::io::Cursor::new(framed);
        let mut output = Vec::new();
        let code = host_main(engine, events, &mut input, &mut output);
        assert_eq!(code, 0);
        let mut reader: &[u8] = &output;
        let reply = read_message(&mut reader).unwrap();
        let reply: serde_json::Value = serde_json::from_slice(&reply).unwrap();
        assert_eq!(
            reply["ok"],
            serde_json::json!(true),
            "host must confirm delivery: {reply}"
        );
        assert_eq!(
            reply["action"], "show-published",
            "honest wording: a request, not a window"
        );
        assert!(
            matches!(
                rx.try_recv(),
                Ok(crate::app_events::AppEvent::ShowRequested)
            ),
            "ShowRequested must reach the AppEvents bus"
        );
        std::fs::remove_dir_all(d).ok();
    }
}
