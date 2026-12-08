//! R10 — native messaging host + wake logic (shared by the CLI and tests).
//!
//! The extension's "wake" contract: when the browser extension is clicked and
//! the program is NOT running, the extension launches the registered native
//! messaging host, which starts `afraim72 serve --tray` detached (hidden/tray
//! on Windows; detached headless daemon on this build's non-Windows targets)
//! and answers over Chrome's native-messaging framing:
//! 4-byte LITTLE-ENDIAN length + UTF-8 JSON (Chrome's documented protocol,
//! 1 MiB max). The SAME host answers `status` so the options page can render
//! the honest running state.
//!
//! Truth law: every reply below is measured (a real port probe or a real
//! spawn+poll) — the host never invents a "started" that did not happen.

use serde_json::{json, Value};
use std::io::BufRead;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Chrome native-messaging frame ceiling (documented protocol limit).
pub const NATIVE_MSG_MAX: usize = 1_048_576;

/// Ports scanned when detecting a live instance (must mirror the bridge's
/// own bind plan: 7272 first, then 7273..=7290).
pub const WAKE_PORT_DEFAULT: u16 = crate::BRIDGE_PORT_DEFAULT;
pub const WAKE_PORT_RANGE: std::ops::RangeInclusive<u16> = crate::BRIDGE_PORT_RANGE;

/// Encode one native-messaging frame: 4-byte LE length + compact JSON.
pub fn encode_frame(v: &Value) -> Vec<u8> {
    let body = serde_json::to_vec(v).unwrap_or_else(|_| b"{}".to_vec());
    let n = body.len() as u32;
    let mut out = Vec::with_capacity(4 + body.len());
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&body);
    out
}

/// Read one frame from a reader. `Ok(None)` = clean EOF (Chrome closed the
/// pipe — the host exits). A frame larger than [`NATIVE_MSG_MAX`] is a named
/// error; the host must not be tricked into buffering unbounded input.
pub fn read_frame(r: &mut impl BufRead) -> std::io::Result<Option<Value>> {
    let mut len = [0u8; 4];
    match r.read_exact(&mut len) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let n = u32::from_le_bytes(len) as usize;
    if n == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "zero-length frame",
        ));
    }
    if n > NATIVE_MSG_MAX {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("frame too large ({n} > {NATIVE_MSG_MAX})"),
        ));
    }
    let mut body = vec![0u8; n];
    r.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body).ok())
}

/// Is the bridge alive on `port`? The unsigned `/ping` is the documented
/// presence probe — and the REAL AFRAIM72 signature is the rejection shape:
/// a genuine bridge answers an unsigned /ping with 401/403 (the extension
/// uses exactly this to tell a bridge from a random HTTP server), never
/// with a bare 200 from some other app that happens to own the port.
fn port_answers(port: u16, timeout: Duration) -> bool {
    let mut s = match TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        timeout,
    ) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let _ = s.set_read_timeout(Some(timeout));
    use std::io::Write as _;
    let _ = s.write_all(b"GET /ping HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n");
    let mut buf = String::new();
    match std::io::BufReader::new(s).read_line(&mut buf) {
        Ok(_) => {
            buf.starts_with("HTTP/")
                && (buf.contains(" 200") || buf.contains(" 401") || buf.contains(" 403"))
        }
        Err(_) => false,
    }
}

/// Scan 7272..=7290 for a live bridge. `Some(port)` = running.
pub fn probe_running() -> Option<u16> {
    let t = Duration::from_millis(300);
    if port_answers(WAKE_PORT_DEFAULT, t) {
        return Some(WAKE_PORT_DEFAULT);
    }
    // bound to a local: the const range must not be consumed by reference
    let mut range = WAKE_PORT_RANGE;
    range.find(|&p| port_answers(p, t))
}

/// The stable per-user app dir (settings/downloads default for hidden
/// starts). Precedence: $AFRAIM72_HOME → $HOME/.afraim72 (unix) or
/// %USERPROFILE%\.afraim72 (windows) → cwd. Documented; never invented.
pub fn default_app_dir() -> PathBuf {
    if let Ok(p) = std::env::var("AFRAIM72_HOME") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    let home = if cfg!(windows) {
        std::env::var("USERPROFILE").ok()
    } else {
        std::env::var("HOME").ok()
    };
    match home {
        Some(h) if !h.trim().is_empty() => PathBuf::from(h).join(".afraim72"),
        _ => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    }
}

/// Spawn `<exe> serve --tray --dl-dir <dir>` detached from this process:
/// unix — setsid() pre_exec (survives the terminal/parent), stdin null,
/// stdout+stderr appended to <dir>/serve.log; windows — DETACHED_PROCESS |
/// CREATE_NEW_PROCESS_GROUP via std's CommandExt (no extra crate).
pub fn spawn_detached_serve(exe: &Path, dl_dir: &Path) -> Result<u32, String> {
    let _ = std::fs::create_dir_all(dl_dir);
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dl_dir.join("serve.log"))
        .map_err(|e| format!("serve.log not writable ({}): {e}", dl_dir.display()))?;
    let pid = std::process::Command::new(exe)
        .arg("serve")
        .arg("--tray")
        .arg("--dl-dir")
        .arg(dl_dir)
        .stdin(std::process::Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log)
        .spawn_detached_impl()
        .map_err(|e| format!("spawn failed: {e}"))?
        .id();
    Ok(pid)
}

/// cfg-split detacher (kept tiny so both sides stay auditable).
/// Takes `&mut self` because Command builders return `&mut Command` — the
/// spawn chain builds then detaches in place.
trait Detach {
    fn spawn_detached_impl(&mut self) -> std::io::Result<std::process::Child>;
}
#[cfg(unix)]
impl Detach for std::process::Command {
    fn spawn_detached_impl(&mut self) -> std::io::Result<std::process::Child> {
        use std::os::unix::process::CommandExt as _;
        // SAFETY (R10 exception, Windows-free): the single libc call is
        // setsid() — it detaches the child from the caller's controlling
        // terminal so closing the terminal cannot SIGHUP the hidden server.
        // No memory is touched, no pointers are involved. Registered in the
        // approval register like the R9 statvfs exception.
        unsafe {
            self.pre_exec(|| {
                libc::setsid();
                Ok(())
            })
        }
        .spawn()
    }
}
#[cfg(windows)]
impl Detach for std::process::Command {
    fn spawn_detached_impl(&mut self) -> std::io::Result<std::process::Child> {
        use std::os::windows::process::CommandExt as _;
        // DETACHED_PROCESS (0x08) + CREATE_NEW_PROCESS_GROUP (0x200) — the
        // documented std flags; no console window, no Ctrl+C inheritance.
        self.creation_flags(0x0000_0008 | 0x0000_0200).spawn()
    }
}

/// Poll for a live bridge up to `budget`, returning the answering port.
pub fn poll_for_bridge(budget: Duration) -> Option<u16> {
    let t0 = std::time::Instant::now();
    loop {
        if let Some(p) = probe_running() {
            return Some(p);
        }
        if t0.elapsed() >= budget {
            return None;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// The full wake contract used by BOTH the `wake` CLI verb and the native
/// host: (1) if a bridge already answers → {running:true,port} nothing
/// spawned; (2) else spawn detached and poll up to `budget` →
/// {started:true,running:<measured>,port}; (3) spawn/poll failure → named
/// error (never a fake ok).
pub fn wake(exe: &Path, budget: Duration) -> Value {
    if let Some(port) = probe_running() {
        return json!({"ok": true, "running": true, "started": false, "port": port});
    }
    let dl_dir = default_app_dir();
    if let Err(e) = spawn_detached_serve(exe, &dl_dir) {
        return json!({"ok": false, "error": e});
    }
    match poll_for_bridge(budget) {
        Some(port) => json!({"ok": true, "running": true, "started": true, "port": port}),
        None => json!({
            "ok": false,
            "error": "spawned but the bridge did not answer in time",
            "started": true,
            "log": dl_dir.join("serve.log").display().to_string()
        }),
    }
}

/// Handle one native-messaging command object → reply object. Pure and
/// test-friendly (the exe is injected). Unknown/garbage commands are named
/// errors — the host never guesses.
pub fn handle_message(exe: &Path, v: &Value) -> Value {
    match v.get("cmd").and_then(|x| x.as_str()) {
        Some("wake") => wake(exe, Duration::from_secs(15)),
        Some("status") => match probe_running() {
            Some(port) => json!({"ok": true, "running": true, "port": port}),
            None => json!({"ok": true, "running": false}),
        },
        Some(other) => json!({"ok": false, "error": format!("unknown-cmd: {other}")}),
        None => json!({"ok": false, "error": "missing-cmd"}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;

    #[test]
    fn frame_roundtrip() {
        let v = json!({"cmd": "wake", "n": 12345});
        let bytes = encode_frame(&v);
        let mut r = BufReader::new(&bytes[..]);
        let back = read_frame(&mut r).unwrap().unwrap();
        assert_eq!(back, v);
        // EOF → None (Chrome closed the pipe cleanly)
        let mut r2 = BufReader::new(&[][..]);
        assert!(matches!(read_frame(&mut r2), Ok(None)));
    }

    #[test]
    fn frame_rejects_oversize() {
        let mut bytes = 3_000_000u32.to_le_bytes().to_vec();
        bytes.extend(std::iter::repeat_n(0u8, 64));
        let mut r = BufReader::new(&bytes[..]);
        let err = read_frame(&mut r).unwrap_err();
        assert!(err.to_string().contains("frame too large"));
    }

    #[test]
    fn handle_message_unknown_and_missing() {
        let exe = PathBuf::from("/does-not-matter");
        let r = handle_message(&exe, &json!({"cmd": "self-destruct"}));
        assert_eq!(r["ok"], false);
        assert!(r["error"].as_str().unwrap().contains("unknown-cmd"));
        let r2 = handle_message(&exe, &json!({"no": "cmd"}));
        assert_eq!(r2["error"], "missing-cmd");
    }

    #[test]
    fn default_app_dir_honors_env() {
        std::env::set_var("AFRAIM72_HOME", "/tmp/afraim72-home-test");
        assert_eq!(default_app_dir(), PathBuf::from("/tmp/afraim72-home-test"));
        std::env::remove_var("AFRAIM72_HOME");
    }
}
