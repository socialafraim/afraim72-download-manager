//! Ported from ProcessRunner.cs — external command execution with timeout and capture.
//!
//! TR4 FIX ROUND (R4-TR4F-E): stdout AND stderr are now drained CONCURRENTLY with
//! the exit wait, on reader threads. Before this fix both pipes were read only
//! AFTER the child exited (the old try_wait loop, snapshot kept in
//! WORK/r4-trios/TR4/evidence/process_runner.rs.prefix), so any child emitting more
//! than the OS pipe buffer (~64 KB on Linux) blocked forever on a full pipe while
//! the parent sat in its wait loop — surfacing as a fake "timed out after N ms".
//! A 10k-entry `yt-dlp -J --flat-playlist` payload is ~800 KB and hit exactly that
//! (product bug behind playlistProbe/playlistDownload on large playlists; proven by
//! TR4-C with pipe_deadlock_demo.py, threshold between 57814 B ok and 69814 B
//! deadlocked). Capture is now capped per stream (MAX_CAPTURED_BYTES): bytes beyond
//! the cap are read and DISCARDED (so the writer can always finish) and the fact is
//! reported through `RunResult::truncated` — bounded memory, no invented data.
//!
//! The public surface is unchanged: same `run` signature, same `RunResult` fields
//! (one new honest flag added: `truncated`) — callers yt_dlp.rs:106, playlist_job.rs
//! and post_download_pipeline.rs:71/92 only read the fields.

// R7 fix (measured): `creation_flags` lives in `std::os::windows::process::CommandExt` —
// without this trait in scope the Windows target failed E0599 and the crate would not
// compile there (Linux is unaffected — the use site is #[cfg(windows)]).
#[cfg(windows)]
use std::os::windows::process::CommandExt as _;
use std::sync::mpsc;

/// Per-stream capture cap. Far above any yt-dlp `-J` payload this app parses
/// (a 10k-entry flat playlist is ~800 KB) while keeping memory bounded per run.
const MAX_CAPTURED_BYTES: usize = 16 * 1024 * 1024;

/// R8 (owner defect #1): one no-window extension for EVERY child spawn —
/// CREATE_NO_WINDOW on Windows (a worker tool must never flash a console),
/// identity elsewhere. Applied at the yt-dlp, reg.exe and meta-write spawn sites.
pub trait NoWindow {
    fn apply_no_window(&mut self) -> &mut Self;
}

impl NoWindow for std::process::Command {
    #[cfg(windows)]
    fn apply_no_window(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        self.creation_flags(CREATE_NO_WINDOW);
        self
    }
    #[cfg(not(windows))]
    fn apply_no_window(&mut self) -> &mut Self {
        self
    }
}

/// How long the parent waits for a reader thread to hit EOF once the child is
/// gone. Normally instant (a dead child closes the pipe). The only case that can
/// exceed it is an orphaned grandchild still holding the write end — then the
/// partial data is reported with `truncated:true` instead of hanging the caller
/// forever.
const READER_GRACE_MS: u64 = 2_000;

#[derive(Debug, Clone)]
pub struct RunResult {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    /// Fix round: true when bytes were discarded because a stream exceeded
    /// MAX_CAPTURED_BYTES, or when a stream could not be fully collected within
    /// READER_GRACE_MS. Callers needing the whole payload must check this flag.
    pub truncated: bool,
}

/// Reads a pipe to EOF, keeping at most `cap` bytes. Returns (bytes, truncated).
/// Bytes past the cap are still read (and dropped) so the child can never block
/// on a full pipe — that is the whole point of the fix.
fn drain_capped<R: std::io::Read>(mut pipe: R, cap: usize) -> (Vec<u8>, bool) {
    let mut buf: Vec<u8> = Vec::new();
    let mut truncated = false;
    let mut chunk = [0u8; 8192];
    loop {
        match pipe.read(&mut chunk) {
            Ok(0) => break, // EOF
            Ok(n) => {
                let room = cap.saturating_sub(buf.len());
                if room == 0 {
                    truncated = true; // keep draining, discard the excess
                } else {
                    let take = n.min(room);
                    buf.extend_from_slice(&chunk[..take]);
                    if take < n {
                        truncated = true;
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break, // a dead pipe is EOF for capture purposes
        }
    }
    (buf, truncated)
}

/// Collects a reader thread's result within READER_GRACE_MS. A missing result
/// means the pipe was still open (an orphaned grandchild holds it): the partial
/// data is kept and `truncated` says so — never an invented full stream, never a
/// hang.
fn collect_reader(rx: Option<mpsc::Receiver<(Vec<u8>, bool)>>) -> (Vec<u8>, bool) {
    match rx {
        Some(rx) => match rx.recv_timeout(std::time::Duration::from_millis(READER_GRACE_MS)) {
            Ok(pair) => pair,
            Err(_) => (Vec::new(), true),
        },
        None => (Vec::new(), false),
    }
}

/// Spawns `command`, retrying only on the one transient OS refusal that a tool written a
/// moment ago can answer: ETXTBSY, "Text file busy".
///
/// Linux refuses to exec a file that any process still holds open for writing. This program
/// hits that window for real — an install writes a managed yt-dlp or ffmpeg and runs it
/// straight away — and so does a test suite that writes a fake tool while other threads are
/// forking. The retry is bounded (five attempts, 20/40/60/80 ms apart) and returns the real
/// error unchanged when the window does not close.
pub(crate) fn spawn_retrying_text_busy(
    command: &mut std::process::Command,
) -> std::io::Result<std::process::Child> {
    let mut last: Option<std::io::Error> = None;
    for attempt in 0..5u64 {
        match command.spawn() {
            Ok(child) => return Ok(child),
            Err(e) if is_text_busy(&e) => {
                last = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(20 * (attempt + 1)));
            }
            Err(e) => return Err(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("spawn failed with no error recorded")))
}

fn is_text_busy(e: &std::io::Error) -> bool {
    #[cfg(unix)]
    {
        e.raw_os_error() == Some(26) // ETXTBSY
    }
    #[cfg(not(unix))]
    {
        let _ = e;
        false
    }
}

pub fn run(
    cmd: &str,
    args: &[&str],
    timeout_ms: u64,
    working_dir: Option<&std::path::Path>,
) -> Result<RunResult, String> {
    let mut command = std::process::Command::new(cmd);
    command.args(args);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    if let Some(dir) = working_dir {
        command.current_dir(dir);
    }
    command.stdout(std::process::Stdio::piped());
    command.stderr(std::process::Stdio::piped());
    command.stdin(std::process::Stdio::null());
    let mut child = spawn_retrying_text_busy(&mut command)
        .map_err(|e| format!("failed to launch {cmd}: {e}"))?;

    // FIX: each pipe is drained to EOF (capped) on its own thread WHILE the parent
    // waits for the child below — a chatty child can no longer block on a full pipe.
    let stdout_rx = child.stdout.take().map(|pipe| {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(drain_capped(pipe, MAX_CAPTURED_BYTES));
        });
        rx
    });
    let stderr_rx = child.stderr.take().map(|pipe| {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(drain_capped(pipe, MAX_CAPTURED_BYTES));
        });
        rx
    });

    let started = std::time::Instant::now();
    let deadline = std::time::Duration::from_millis(timeout_ms);
    let mut status = None;
    let mut timed_out = false;
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) => {
                status = Some(s);
                break;
            }
            None => {
                if started.elapsed() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait(); // reap the killed child — no zombie
                    timed_out = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        }
    }

    // the child is gone (reaped on both paths), so the pipes are closed — readers
    // are at EOF unless an orphaned grandchild still holds the write end (that is
    // what READER_GRACE_MS bounds)
    let (stdout_bytes, stdout_trunc) = collect_reader(stdout_rx);
    let (stderr_bytes, stderr_trunc) = collect_reader(stderr_rx);
    let truncated = stdout_trunc || stderr_trunc;

    if timed_out {
        // parity with the pre-fix behavior (old process_runner.rs:55): the timeout
        // message IS the stderr, captured output is not reported, code -1 — the
        // timed_out flag carries the signal. The only addition is the honest
        // `truncated` flag.
        return Ok(RunResult {
            code: -1,
            stdout: String::new(),
            stderr: format!("timed out after {timeout_ms} ms"),
            timed_out: true,
            truncated,
        });
    }
    let status = status.expect("exit path always sets the status");
    Ok(RunResult {
        code: status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&stdout_bytes).into_owned(),
        stderr: String::from_utf8_lossy(&stderr_bytes).into_owned(),
        timed_out: false,
        truncated,
    })
}

#[cfg(test)]
mod tests {
    // every test below is #[cfg(unix)] (they spawn real echo processes) — measured on
    // x86_64-pc-windows-gnu: with no unix tests compiled there, `super::*` was unused.
    #[cfg(unix)]
    use super::*;

    #[cfg(unix)]
    #[test]
    fn echo_is_captured() {
        let r = run("/bin/echo", &["AFRAIM72"], 5000, None).unwrap();
        assert_eq!(r.code, 0);
        assert!(r.stdout.trim().ends_with("AFRAIM72"));
    }

    #[cfg(unix)]
    #[test]
    fn nonzero_exit_is_reported_not_swallowed() {
        let r = run("/bin/sh", &["-c", "exit 3"], 5000, None).unwrap();
        assert_eq!(r.code, 3);
    }

    #[cfg(unix)]
    #[test]
    fn timeout_kills_the_child_and_reports() {
        let r = run("/bin/sleep", &["5"], 300, None).unwrap();
        assert!(r.timed_out);
    }

    #[cfg(unix)]
    #[test]
    fn one_mb_of_output_no_longer_fake_times_out() {
        // THE FIX-ROUND REGRESSION TEST: the pre-fix runner read stdout only AFTER
        // the child exited, so ~1 MB in a 64 KB pipe blocked the child forever and
        // surfaced as a fake "timed out after 20000 ms" (the 10k-entry yt-dlp
        // flat-playlist case, ~800 KB). The fake binary here prints ~1 MB of real
        // flat-playlist JSON; it must complete with the payload intact.
        let dir = std::env::temp_dir().join(format!("a72-pr-1mb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("big.json");
        let mut body = String::with_capacity(1 << 20);
        body.push_str("{\"_type\":\"playlist\",\"title\":\"big\",\"entries\":[");
        for i in 0..10_000usize {
            if i > 0 {
                body.push(',');
            }
            body.push_str(&format!(
                "{{\"title\":\"entry {i} padded aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\",\"url\":\"https://v.test/{i}\"}}"
            ));
        }
        body.push_str("]}");
        std::fs::write(&path, &body).unwrap();
        let r = run("/bin/cat", &[path.to_str().unwrap()], 20_000, None).unwrap();
        println!("one_mb_test: source file = {} bytes", body.len());
        println!(
            "one_mb_test: captured stdout = {} bytes (>> 65536 pipe capacity)",
            r.stdout.len()
        );
        assert!(
            !r.timed_out,
            "~1 MB payload must complete, not fake-timeout: {r:?}"
        );
        assert_eq!(r.code, 0);
        assert!(!r.truncated, "~1 MB is far below the 16 MB cap");
        let v: serde_json::Value =
            serde_json::from_str(&r.stdout).expect("the full ~1 MB payload arrived intact");
        assert_eq!(v["_type"], "playlist");
        assert_eq!(v["entries"].as_array().map(Vec::len), Some(10_000));
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn output_past_the_cap_is_reported_truncated_not_hung() {
        // 17 MB streamed through a pipe (no disk usage): the run completes, the
        // excess is discarded, and `truncated` says so honestly. On the pre-fix
        // runner this same payload would have deadlocked like the 1 MB case.
        let r = run(
            "/bin/sh",
            &["-c", "head -c 17000000 /dev/zero | tr '\\0' 'x'"],
            20_000,
            None,
        )
        .unwrap();
        println!(
            "cap_test: captured stdout = {} bytes (cap = {MAX_CAPTURED_BYTES})",
            r.stdout.len()
        );
        assert!(!r.timed_out, "{r:?}");
        assert!(r.truncated, "17 MB > the 16 MB cap must be flagged");
        assert_eq!(r.stdout.len(), MAX_CAPTURED_BYTES);
    }

    /// A tool that is still open for writing cannot be exec'd: Linux answers ETXTBSY. The
    /// product hits that window for real (an install writes a managed tool and runs it at
    /// once) and so does this suite, which writes a fake yt-dlp while other threads fork.
    /// The spawn path retries that one refusal instead of failing the whole call.
    #[cfg(unix)]
    #[test]
    fn a_tool_still_open_for_writing_is_retried_not_failed() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = std::env::temp_dir().join(format!("a72-txtbusy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fake-tool");
        std::fs::write(&path, "#!/bin/sh\necho ok\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();

        // a second descriptor held open for writing: exactly the condition execve refuses
        let held = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        let mut direct = std::process::Command::new(&path);
        direct.stdout(std::process::Stdio::null());
        assert!(
            direct.spawn().is_err(),
            "this test must reproduce the refusal it exists to survive"
        );

        // the writer lets go a moment later: the retry is what turns that into a run
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(60));
            drop(held);
        });
        let mut retried = std::process::Command::new(&path);
        retried.stdout(std::process::Stdio::null());
        let mut child = super::spawn_retrying_text_busy(&mut retried)
            .expect("the retry must run the tool once the writer lets go");
        assert!(child.wait().unwrap().success(), "the tool really ran");
        release.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
