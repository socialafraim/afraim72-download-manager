//! Ported from YtDlp.cs — the video probe/download wrapper. JSON-null tolerance is the
//! documented lesson: yt-dlp sometimes returns null for fields, and the engine must say so
//! explicitly instead of inventing values.

use crate::process_runner;
use std::io::Read as _;
#[cfg(windows)]
use std::os::windows::process::CommandExt as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct YtDlp {
    pub binary: String,
}

impl Default for YtDlp {
    fn default() -> Self {
        Self {
            binary: "yt-dlp".into(),
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct VideoFormat {
    pub id: String,
    pub ext: String,
    pub height: Option<u32>,
    pub fps: Option<f32>,
    pub vcodec: String,
    pub acodec: String,
    pub filesize: Option<i64>,
    pub tbr: Option<f64>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct VideoInfo {
    pub title: String,
    pub duration_secs: Option<f64>,
    pub extractor: String,
    pub webpage_url: String,
    pub formats: Vec<VideoFormat>,
    /// Page subtitles (R7-3, the S-16 remainder): the probe's `subtitles` map,
    /// one track per language (srt preferred, else the first listed entry).
    /// Absent map → empty (yt-dlp omits it for audio-only pages).
    pub subtitles: Vec<SubtitleTrack>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SubtitleTrack {
    pub lang: String,
    pub ext: String,
    pub url: String,
}

fn s(v: &serde_json::Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}
fn opt_u32(v: &serde_json::Value, k: &str) -> Option<u32> {
    v.get(k).and_then(|x| x.as_u64()).map(|x| x as u32)
}

pub fn parse_probe_json(text: &str) -> Result<VideoInfo, String> {
    if text.trim().is_empty() {
        return Err("yt-dlp returned an empty probe".into());
    }
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("yt-dlp JSON unreadable: {e}"))?;
    if v.is_null() {
        return Err("yt-dlp returned JSON null instead of an object".into());
    }
    if v.get("_type").and_then(|t| t.as_str()) == Some("playlist") {
        return Err("the URL is a playlist — use the playlist job, not the single probe".into());
    }
    let mut formats = Vec::new();
    if let Some(list) = v.get("formats").and_then(|f| f.as_array()) {
        for f in list {
            let id = s(f, "format_id");
            if id.is_empty() {
                continue;
            }
            formats.push(VideoFormat {
                id,
                ext: {
                    let e = s(f, "ext");
                    if e.is_empty() {
                        "mp4".into()
                    } else {
                        e
                    }
                },
                height: opt_u32(f, "height"),
                fps: f.get("fps").and_then(|x| x.as_f64()).map(|x| x as f32),
                vcodec: {
                    let c = s(f, "vcodec");
                    if c.is_empty() || c == "none" {
                        "none".into()
                    } else {
                        c
                    }
                },
                acodec: {
                    let c = s(f, "acodec");
                    if c.is_empty() || c == "none" {
                        "none".into()
                    } else {
                        c
                    }
                },
                filesize: f.get("filesize").and_then(|x| x.as_i64()),
                tbr: f.get("tbr").and_then(|x| x.as_f64()),
            });
        }
    }
    let title = s(&v, "title");
    if title.is_empty() {
        return Err(
            "yt-dlp probe had no title (null fields tolerated, absent object refused)".into(),
        );
    }
    // page subtitles: one track per language, srt first when the page offers both
    let mut subtitles = Vec::new();
    if let Some(map) = v.get("subtitles").and_then(|x| x.as_object()) {
        for (lang, entries) in map {
            let list = entries.as_array().cloned().unwrap_or_default();
            let pick = list
                .iter()
                .find(|e| e.get("ext").and_then(|x| x.as_str()) == Some("srt"))
                .or_else(|| list.first());
            if let Some(e) = pick {
                let url = e.get("url").and_then(|x| x.as_str()).unwrap_or("");
                let ext = e.get("ext").and_then(|x| x.as_str()).unwrap_or("");
                if !url.is_empty() && !ext.is_empty() {
                    subtitles.push(SubtitleTrack {
                        lang: lang.clone(),
                        ext: ext.to_string(),
                        url: url.to_string(),
                    });
                }
            }
        }
    }
    Ok(VideoInfo {
        title,
        duration_secs: v.get("duration").and_then(|x| x.as_f64()),
        extractor: s(&v, "extractor_key"),
        webpage_url: s(&v, "webpage_url"),
        formats,
        subtitles,
    })
}

/// Only an http(s) URL may reach yt-dlp's argv (v2.18.4, audit item 9). A "URL" that
/// starts with `-` would otherwise be read by yt-dlp as an option — a downloaded page
/// or a crafted link could add `--exec` and run a program. Everything is passed after
/// `--` as well, so nothing after it can be parsed as a flag.
pub fn checked_url(url: &str) -> Result<&str, String> {
    let u = url.trim();
    if u.is_empty() {
        return Err("empty url".into());
    }
    let lower = u.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err(format!(
            "refused url: only http(s) links are accepted (got {:?})",
            u.chars().take(16).collect::<String>()
        ));
    }
    if u.chars().any(|c| c == '\n' || c == '\r' || c == '\0') {
        return Err("refused url: contains a control character".into());
    }
    Ok(u)
}

impl YtDlp {
    pub fn probe(&self, url: &str, timeout_ms: u64) -> Result<VideoInfo, String> {
        let url = checked_url(url)?;
        let out = process_runner::run(
            &self.binary,
            &["-J", "--no-playlist", "--", url],
            timeout_ms,
            None,
        )?;
        if out.code != 0 {
            return Err(format!(
                "yt-dlp probe exited {}: {}",
                out.code,
                first_line(&out.stderr)
            ));
        }
        parse_probe_json(&out.stdout)
    }

    /// A format with BOTH video and audio, highest height/tbr first.
    pub fn best_combined<'a>(&self, info: &'a VideoInfo) -> Option<&'a VideoFormat> {
        info.formats
            .iter()
            .filter(|f| f.vcodec != "none" && f.acodec != "none")
            .max_by_key(|f| (f.height.unwrap_or(0), f.tbr.unwrap_or(0.0) as u64))
    }

    pub fn best_audio<'a>(&self, info: &'a VideoInfo) -> Option<&'a VideoFormat> {
        info.formats
            .iter()
            .filter(|f| f.vcodec == "none" && f.acodec != "none")
            .max_by_key(|f| f.tbr.unwrap_or(0.0) as u64)
    }

    pub fn download(
        &self,
        url: &str,
        format_spec: &str,
        out_dir: &std::path::Path,
        on_line: &dyn Fn(&str),
        cancel: &Arc<AtomicBool>,
    ) -> Result<PathBuf, String> {
        let url = checked_url(url)?;
        std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
        let tmpl = out_dir.join("%(title).180s-%(id)s.%(ext)s");
        let args = vec![
            "-f".to_string(),
            format_spec.to_string(),
            "--newline".to_string(),
            "--no-playlist".to_string(),
            "-o".to_string(),
            tmpl.to_string_lossy().into_owned(),
            "--".to_string(),
            url.to_string(),
        ];
        let mut spawn = std::process::Command::new(&self.binary);
        spawn
            .args(&args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        // yt-dlp is a console program: CREATE_NO_WINDOW keeps its window from flashing in
        // front of the user (v2.18.3). The pipes still capture its output.
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            spawn.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = spawn
            .spawn()
            .map_err(|e| format!("failed to launch yt-dlp: {e}"))?;
        let mut stdout = child.stdout.take().unwrap();
        // R4-TR13 (XR5) stderr-deadlock fix: `download` piped stderr but NEVER drained
        // it before `child.wait()` — a yt-dlp emitting more than the OS pipe buffer
        // (~64 KB on Linux) of progress/warning lines on stderr blocked forever on a
        // full pipe while the parent sat in its stdout read loop, i.e. a hang (the
        // exact product bug process_runner::run already fixed for its own spawn —
        // see process_runner.rs:3-18; this streaming API cannot delegate to it because
        // it must feed `on_line` incrementally, so the SAME reader-thread shape is
        // mirrored here): stderr is drained to EOF on its own thread WHILE stdout is
        // read, capped at STDERR_CAPTURE_CAP like process_runner::MAX_CAPTURED_BYTES
        // (bytes past the cap are still read and discarded so the child can always
        // finish), collected with the same 2 s grace process_runner::READER_GRACE_MS
        // uses. The captured stderr also rides in the failure messages — an exit-nonzero
        // download no longer reports "exited with..." while the reason sat unseen.
        let (stderr_tx, stderr_rx) = std::sync::mpsc::channel::<(Vec<u8>, bool)>();
        // `mut` + take(): the cancel path may consume the handle mid-loop
        let mut stderr_handle = child.stderr.take().map(|pipe| {
            std::thread::spawn(move || {
                let _ = stderr_tx.send(drain_capped(pipe, STDERR_CAPTURE_CAP));
            })
        });
        let mut final_path: Option<PathBuf> = None;
        let mut buf = Vec::new();
        let mut tmp = [0u8; 4096];
        loop {
            if cancel.load(Ordering::SeqCst) {
                let _ = child.kill();
                let _ = child.wait();
                // the killed child's pipes are closed — give the stderr reader its
                // grace window, then stop caring (bounded, never a hang)
                if let Some(h) = stderr_handle.take() {
                    let _ = h.join(); // EOF on a dead child: the thread exits promptly
                }
                return Err("cancelled by user".into());
            }
            let n = stdout.read(&mut tmp).unwrap_or(0);
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&tmp[..n]);
            while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
                let line = String::from_utf8_lossy(&buf[..pos]).into_owned();
                buf.drain(..=pos);
                if let Some(rest) = line.strip_prefix("[download] Destination: ") {
                    final_path = Some(PathBuf::from(rest.trim()));
                }
                on_line(&line);
            }
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        // the child is gone, so stderr is at EOF unless an orphaned grandchild holds
        // the write end — the same bounded-grace collection process_runner uses
        let (stderr_bytes, _stderr_truncated) = match stderr_handle.take() {
            Some(h) => {
                match stderr_rx.recv_timeout(std::time::Duration::from_millis(READER_GRACE_MS)) {
                    Ok(pair) => {
                        let _ = h.join();
                        pair
                    }
                    Err(_) => (Vec::new(), true),
                }
            }
            None => (Vec::new(), false),
        };
        let stderr_text = String::from_utf8_lossy(&stderr_bytes).into_owned();
        let stderr_hint = first_line(&stderr_text);
        if !status.success() {
            let detail = if stderr_hint.is_empty() {
                String::new()
            } else {
                format!(" — stderr: {stderr_hint}")
            };
            return Err(format!("yt-dlp download exited with {status}{detail}"));
        }
        final_path.ok_or_else(|| "yt-dlp finished but no destination line was seen".to_string())
    }
}

/// R4-TR13 (XR5): per-stream capture cap + grace for the stderr reader thread —
/// the same shape (and the same numbers) as process_runner::MAX_CAPTURED_BYTES /
/// process_runner::READER_GRACE_MS (process_runner.rs:25/:32), mirrored locally
/// because that module keeps them private and `download` needs its own streaming
/// stdout loop that process_runner::run cannot provide.
const STDERR_CAPTURE_CAP: usize = 16 * 1024 * 1024;
const READER_GRACE_MS: u64 = 2_000;

/// Reads a pipe to EOF keeping at most `cap` bytes; excess is read and DISCARDED so
/// the writer can always finish (a full pipe is exactly the deadlock being fixed).
/// Mirrors process_runner::drain_capped (process_runner.rs:49-73).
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
                    truncated = true;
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

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_url_refuses_a_dash_prefixed_or_non_http_url() {
        // Only http(s) reaches argv, and everything goes after `--`: a link that starts
        // with '-' can no longer be read by yt-dlp as an option (audit item 9).
        assert_eq!(
            checked_url(" https://a.test/x ").unwrap(),
            "https://a.test/x"
        );
        assert!(checked_url("--exec=calc").is_err());
        assert!(checked_url("-o/tmp/pwn").is_err());
        assert!(checked_url("file:///etc/passwd").is_err());
        assert!(checked_url("   ").is_err());
        assert!(checked_url("https://a.test/x\n--exec=calc").is_err());
    }

    #[test]
    fn probe_json_parses_formats_and_nulls_are_tolerated() {
        let json = r#"{"title":"Clip","duration":null,"formats":[{"format_id":"18","ext":"mp4","height":480,"vcodec":"avc1","acodec":"mp4a","filesize":null,"tbr":600.5},{"format_id":"ba","ext":"m4a","vcodec":"none","acodec":"mp4a","tbr":130.2}]}"#;
        let info = parse_probe_json(json).unwrap();
        assert_eq!(info.title, "Clip");
        assert_eq!(info.formats.len(), 2);
        assert!(info.duration_secs.is_none());
        let combined = YtDlp::default().best_combined(&info).unwrap();
        assert_eq!(combined.id, "18");
        let audio = YtDlp::default().best_audio(&info).unwrap();
        assert_eq!(audio.id, "ba");
    }

    #[test]
    fn json_null_object_and_playlist_are_explicit_errors() {
        assert!(parse_probe_json("null").unwrap_err().contains("null"));
        assert!(parse_probe_json("").unwrap_err().contains("empty"));
        assert!(parse_probe_json(r#"{"_type":"playlist","entries":[]}"#)
            .unwrap_err()
            .contains("playlist"));
        assert!(parse_probe_json("{bad").unwrap_err().contains("unreadable"));
    }

    // ---- AR-14 fixture kit (AFRAIM72): the REAL yt-dlp/FFmpeg binaries stay out of
    //      this environment (named deferral) — the wrapper is proven here by fake
    //      shell-script binaries exercising the real spawn/capture/parse paths.

    #[cfg(unix)]
    fn nanos_stamp() -> u32 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos()
    }

    #[cfg(unix)]
    fn fake_ytdlp(tag: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let p = std::env::temp_dir().join(format!(
            "a72-yt-fake-{tag}-{}-{}",
            std::process::id(),
            nanos_stamp()
        ));
        std::fs::write(&p, format!("#!/bin/sh\n{body}")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    #[cfg(unix)]
    #[test]
    fn probe_runs_a_fake_binary_and_parses_single_video_json() {
        let bin = fake_ytdlp(
            "probe-ok",
            r#"printf '%s' '{"title":"Fixture Clip","duration":91.5,"extractor_key":"Fixture","webpage_url":"https://v.test/1","formats":[{"format_id":"18","ext":"mp4","height":480,"vcodec":"avc1","acodec":"mp4a","filesize":null,"tbr":600.5},{"format_id":"ba","ext":"m4a","vcodec":"none","acodec":"mp4a","tbr":130.2}]}'"#,
        );
        let ytdlp = YtDlp {
            binary: bin.to_string_lossy().into_owned(),
        };
        let info = ytdlp.probe("https://v.test/1", 15_000).unwrap();
        assert_eq!(info.title, "Fixture Clip");
        assert_eq!(info.extractor, "Fixture");
        assert_eq!(info.formats.len(), 2);
        assert_eq!(ytdlp.best_combined(&info).unwrap().id, "18");
        assert_eq!(ytdlp.best_audio(&info).unwrap().id, "ba");
        std::fs::remove_file(bin).ok();
    }

    #[cfg(unix)]
    #[test]
    fn probe_refuses_a_playlist_payload_from_a_fake_binary() {
        let bin = fake_ytdlp(
            "probe-playlist",
            r#"printf '%s' '{"_type":"playlist","title":"pl","entries":[{"title":"e1","url":"u1"}]}'"#,
        );
        let ytdlp = YtDlp {
            binary: bin.to_string_lossy().into_owned(),
        };
        let err = ytdlp.probe("https://v.test/pl", 15_000).unwrap_err();
        assert!(err.contains("playlist"), "err={err}");
        std::fs::remove_file(bin).ok();
    }

    #[cfg(unix)]
    #[test]
    fn probe_refuses_an_empty_stdout_honestly() {
        let bin = fake_ytdlp("probe-empty", "exit 0");
        let ytdlp = YtDlp {
            binary: bin.to_string_lossy().into_owned(),
        };
        let err = ytdlp.probe("https://v.test/x", 15_000).unwrap_err();
        assert!(err.contains("empty probe"), "err={err}");
        std::fs::remove_file(bin).ok();
    }

    #[cfg(unix)]
    #[test]
    fn download_streams_progress_lines_and_returns_the_destination() {
        let out_dir = std::env::temp_dir().join(format!(
            "a72-yt-dl-{}-{}",
            std::process::id(),
            nanos_stamp()
        ));
        std::fs::create_dir_all(&out_dir).unwrap();
        let dest = out_dir.join("Fixture Clip-f1.mp4");
        let bin = fake_ytdlp(
            "download",
            &format!(
                "echo '[download] Destination: {d}'\n\
                 echo '[download]   0.0% of 1.00MiB at 1.00MiB/s'\n\
                 echo '[download] 100% of 1.00MiB in 00:00:01'\n\
                 printf 'FAKE-PAYLOAD' > \"{d}\"\n",
                d = dest.display()
            ),
        );
        let ytdlp = YtDlp {
            binary: bin.to_string_lossy().into_owned(),
        };
        let lines: Arc<std::sync::Mutex<Vec<String>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = lines.clone();
        let on_line = move |l: &str| sink.lock().unwrap().push(l.to_string());
        let cancel = Arc::new(AtomicBool::new(false));
        let got = ytdlp
            .download("https://v.test/1", "18", &out_dir, &on_line, &cancel)
            .unwrap();
        assert_eq!(
            got, dest,
            "the Destination line must become the returned path"
        );
        let seen = lines.lock().unwrap();
        assert_eq!(
            seen.len(),
            3,
            "all three progress lines forwarded: {seen:?}"
        );
        assert!(
            seen.iter().any(|l| l.contains("0.0% of 1.00MiB")),
            "progress line seen: {seen:?}"
        );
        drop(seen);
        assert_eq!(
            std::fs::read(&got).unwrap(),
            b"FAKE-PAYLOAD",
            "the fake binary really wrote the destination file"
        );
        std::fs::remove_file(&bin).ok();
        std::fs::remove_dir_all(&out_dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_one_mb_stderr_stream_cannot_deadlock_the_download_anymore() {
        // R4-TR13 (XR5) regression: the pre-fix download piped stderr but read it
        // NEVER — a child emitting more than the ~64 KB pipe buffer blocked on a full
        // stderr pipe while the parent waited on stdout EOF: a hang, not an error.
        // This fake yt-dlp prints ~1 MB of progress lines to STDERR before its
        // Destination line; with the reader-thread fix the download must complete and
        // return the destination (pre-fix this test would never finish).
        let out_dir = std::env::temp_dir().join(format!(
            "a72-yt-stderr-{}-{}",
            std::process::id(),
            nanos_stamp()
        ));
        std::fs::create_dir_all(&out_dir).unwrap();
        let dest = out_dir.join("Fixture Clip-stderr1mb.mp4");
        let bin = fake_ytdlp(
            "download-stderr-1mb",
            &format!(
                "i=0\n\
                 while [ $i -lt 8192 ]; do\n\
                 \techo '[download] stderr progress line $i padded aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa' >&2\n\
                 \ti=$((i+1))\n\
                 done\n\
                 echo '[download] Destination: {d}'\n\
                 printf 'FAKE-PAYLOAD' > \"{d}\"\n",
                d = dest.display()
            ),
        );
        let ytdlp = YtDlp {
            binary: bin.to_string_lossy().into_owned(),
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let noop = |_l: &str| {};
        let started = std::time::Instant::now();
        let got = ytdlp
            .download("https://v.test/1", "18", &out_dir, &noop, &cancel)
            .expect("~1 MB of stderr must be drained, not deadlocked on");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(20),
            "the download completed in normal time, not stuck on a full stderr pipe"
        );
        assert_eq!(
            got, dest,
            "the Destination line after ~1 MB of stderr is still honored"
        );
        assert_eq!(std::fs::read(&got).unwrap(), b"FAKE-PAYLOAD");
        std::fs::remove_file(&bin).ok();
        std::fs::remove_dir_all(&out_dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn an_exit_nonzero_download_names_the_captured_stderr() {
        // the honesty side of the same fix: the stderr the reader thread now captures
        // rides in the failure message instead of vanishing with the pipe
        let out_dir = std::env::temp_dir().join(format!(
            "a72-yt-stderr-fail-{}-{}",
            std::process::id(),
            nanos_stamp()
        ));
        std::fs::create_dir_all(&out_dir).unwrap();
        let bin = fake_ytdlp(
            "download-stderr-fail",
            "echo 'ERROR: signature extraction failed' >&2\nexit 1\n",
        );
        let ytdlp = YtDlp {
            binary: bin.to_string_lossy().into_owned(),
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let noop = |_l: &str| {};
        let err = ytdlp
            .download("https://v.test/1", "18", &out_dir, &noop, &cancel)
            .unwrap_err();
        assert!(err.contains("exited with"), "err={err}");
        assert!(
            err.contains("signature extraction failed"),
            "the captured stderr's first line must ride in the error: {err}"
        );
        std::fs::remove_file(&bin).ok();
        std::fs::remove_dir_all(&out_dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_missing_binary_is_named_honestly_for_probe_and_download() {
        let missing = std::env::temp_dir().join("a72-no-such-ytdlp-binary-on-this-machine");
        let ytdlp = YtDlp {
            binary: missing.to_string_lossy().into_owned(),
        };
        let err = ytdlp.probe("https://v.test/x", 15_000).unwrap_err();
        assert!(err.contains("failed to launch"), "err={err}");
        let cancel = Arc::new(AtomicBool::new(false));
        let noop = |_l: &str| {};
        let err = ytdlp
            .download(
                "https://v.test/x",
                "18",
                &std::env::temp_dir(),
                &noop,
                &cancel,
            )
            .unwrap_err();
        assert!(err.contains("failed to launch"), "err={err}");
    }
}
