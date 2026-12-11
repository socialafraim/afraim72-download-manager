//! Ported from YtDlp.cs — the video probe/download wrapper. JSON-null tolerance is the
//! documented lesson: yt-dlp sometimes returns null for fields, and the engine must say so
//! explicitly instead of inventing values.

use crate::process_runner;
use crate::process_runner::NoWindow;
use std::io::Read as _;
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
}

fn s(v: &serde_json::Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}
fn opt_u32(v: &serde_json::Value, k: &str) -> Option<u32> {
    v.get(k).and_then(|x| x.as_u64()).map(|x| x as u32)
}
// reason: documented tolerated list (R7-ORDER-ADDENDUM §أ-2 leg 4) — reserved parser used by platform-gated callers
#[allow(dead_code)]
fn opt_f64(v: &serde_json::Value, k: &str) -> Option<f64> {
    v.get(k).and_then(|x| x.as_f64())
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
    Ok(VideoInfo {
        title,
        duration_secs: v.get("duration").and_then(|x| x.as_f64()),
        extractor: s(&v, "extractor_key"),
        webpage_url: s(&v, "webpage_url"),
        formats,
    })
}

impl YtDlp {
    pub fn probe(&self, url: &str, timeout_ms: u64) -> Result<VideoInfo, String> {
        self.probe_rung(url, timeout_ms, &[])
    }

    /// One probe with one rung's flags. `probe` is exactly this with no flags at all, so
    /// the plain call every other caller makes cannot drift from the ladder's first rung.
    pub fn probe_rung(
        &self,
        url: &str,
        timeout_ms: u64,
        extra: &[String],
    ) -> Result<VideoInfo, String> {
        let mut owned: Vec<String> = vec!["-J".into(), "--no-playlist".into()];
        owned.extend(extra.iter().cloned());
        owned.push(url.to_string());
        let args: Vec<&str> = owned.iter().map(String::as_str).collect();
        let out = process_runner::run(&self.binary, &args, timeout_ms, None)?;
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
        // the old call shape is the new request with one explicit selector: the argv is the
        // same, flag for flag, so every existing caller keeps the behaviour it was tested with
        let options = DownloadOptions {
            selector: Selector::Explicit(format_spec.to_string()),
            ..Default::default()
        };
        self.download_with(url, &options, out_dir, on_line, cancel)
    }

    /// Downloads what `options` asks for: a quality cap, sound only, subtitles, a clip range,
    /// a merge container. Every option is a documented yt-dlp flag and nothing else; an option
    /// left at its default adds no flag at all. A clip range and an audio extraction both need
    /// ffmpeg, which this program already requires.
    pub fn download_with(
        &self,
        url: &str,
        options: &DownloadOptions,
        out_dir: &std::path::Path,
        on_line: &dyn Fn(&str),
        cancel: &Arc<AtomicBool>,
    ) -> Result<PathBuf, String> {
        std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
        let args = download_args(url, options, out_dir);
        let mut command = std::process::Command::new(&self.binary);
        command
            .args(&args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            // R8 (owner defect #1): the yt-dlp console must never surface a
            // window — the CLI tool is a worker, not a surface.
            .apply_no_window();
        // a binary that was written a moment ago can answer ETXTBSY on Linux; the shared
        // spawn path retries that one refusal instead of failing the download (see
        // process_runner::spawn_retrying_text_busy)
        let mut child = crate::process_runner::spawn_retrying_text_busy(&mut command)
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

// ── the download request: what to fetch, not how to spawn it ─────────────────

/// Which format selector a download asks yt-dlp for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Selector {
    /// No `-f` at all: yt-dlp's own documented default (best combined).
    #[default]
    Default,
    /// A selector used exactly as given: a format id ("18") or a yt-dlp selector string.
    Explicit(String),
    /// A height cap: `bv*[height<=H]+ba/b[height<=H]`. A cap is a ceiling, never a promise
    /// that H exists — the probe's format list is what says what does.
    MaxHeight(u32),
    /// Sound only: the best audio, extracted into `format` (an ffmpeg muxer name such as
    /// "mp3" or "m4a").
    AudioOnly { format: String },
}

impl Selector {
    fn flags(&self, out: &mut Vec<String>) {
        match self {
            Selector::Default => {}
            Selector::Explicit(spec) => {
                out.push("-f".into());
                out.push(spec.clone());
            }
            Selector::MaxHeight(height) => {
                out.push("-f".into());
                out.push(format!("bv*[height<={height}]+ba/b[height<={height}]"));
            }
            Selector::AudioOnly { format } => {
                out.push("-f".into());
                out.push("ba/b".into());
                out.push("-x".into());
                out.push("--audio-format".into());
                out.push(format.clone());
            }
        }
    }
}

/// Which subtitle files a download asks for, if any.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Subtitles {
    #[default]
    None,
    /// `--write-subs --sub-langs all`: every language the extractor offers.
    All,
    /// `--write-subs --sub-langs a,b`: the languages named, and only those. An empty list is
    /// no request at all, not a request for every language.
    Languages(Vec<String>),
}

/// A clip range in the `*from-to` shape `--download-sections` documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clip {
    pub from: String,
    pub to: String,
}

/// One download request.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DownloadOptions {
    pub selector: Selector,
    pub subtitles: Subtitles,
    pub clip: Option<Clip>,
    /// `--merge-output-format`: the container a separate video+audio pair is merged into.
    pub container: Option<String>,
    /// The attempt ladder's flags for the rung this request runs under (an extractor
    /// client, and the signed-in session when the user allowed one). Empty for every
    /// request that names no rung, which is every caller that predates the ladder.
    pub client_args: Vec<String>,
}

/// The argv for one download. Pure, so the exact flags a request produces can be read and
/// pinned without running anything; the spawn path adds nothing of its own.
pub fn download_args(
    url: &str,
    options: &DownloadOptions,
    out_dir: &std::path::Path,
) -> Vec<String> {
    download_args_with_name(url, options, out_dir, None)
}

/// The same argv, but into a name the user chose in a save dialog. `None` is the derived
/// `title-id` template every other caller already gets, so an absent name changes nothing.
pub fn download_args_with_name(
    url: &str,
    options: &DownloadOptions,
    out_dir: &std::path::Path,
    name: Option<&str>,
) -> Vec<String> {
    let template = match name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) => out_dir.join(format!("{n}.%(ext)s")),
        None => out_dir.join("%(title).180s-%(id)s.%(ext)s"),
    };
    let mut args: Vec<String> = Vec::new();
    options.selector.flags(&mut args);
    // the rung's own flags: an extractor client, and the session that answers an age gate
    // when the user turned one on. A request with no rung adds nothing at all.
    args.extend(options.client_args.iter().cloned());
    args.push("--newline".into());
    args.push("--no-playlist".into());
    if let Some(clip) = &options.clip {
        args.push("--download-sections".into());
        args.push(format!("*{}-{}", clip.from, clip.to));
    }
    match &options.subtitles {
        Subtitles::None => {}
        Subtitles::All => {
            args.push("--write-subs".into());
            args.push("--sub-langs".into());
            args.push("all".into());
            // The reference hands a person SRT, not whatever container the extractor
            // happened to publish (yt-dlp's own default is VTT). Converting needs ffmpeg,
            // which a clip and an audio extraction already need.
            args.push("--convert-subs".into());
            args.push("srt".into());
        }
        Subtitles::Languages(languages) => {
            if !languages.is_empty() {
                args.push("--write-subs".into());
                args.push("--sub-langs".into());
                args.push(languages.join(","));
                args.push("--convert-subs".into());
                args.push("srt".into());
            }
        }
    }
    if let Some(container) = &options.container {
        args.push("--merge-output-format".into());
        args.push(container.clone());
    }
    args.push("-o".into());
    args.push(template.to_string_lossy().into_owned());
    args.push(url.to_string());
    args
}

/// The fields a `videoDownload` call carries, in the words the page sends them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoRequestFields {
    pub format: String,
    pub quality: String,
    pub audio_only: bool,
    pub audio_format: String,
    pub subtitles: String,
    pub clip: String,
    pub clip_from: String,
    pub clip_to: String,
    pub container: String,
}

/// Turns the page's words into one request. Every branch is a documented yt-dlp flag; a
/// field the page did not send adds no flag at all, and a half-specified clip is refused by
/// name instead of quietly downloading the whole video.
///
/// A quality row is `<height>p<fps>` (`1080p60`) and becomes a height cap; anything else in
/// `quality` is used exactly as given, because a bare number is a format id to yt-dlp
/// (`18`), not a height.
pub fn video_download_options(f: &VideoRequestFields) -> Result<DownloadOptions, String> {
    let wants_audio = f.audio_only || f.quality.trim().eq_ignore_ascii_case("audio only");
    let selector = if wants_audio {
        let format = if f.audio_format.trim().is_empty() {
            "mp3".to_string()
        } else {
            f.audio_format.trim().to_string()
        };
        Selector::AudioOnly { format }
    } else {
        let quality = f.quality.trim();
        if !quality.is_empty() {
            let digits: String = quality.chars().take_while(|c| c.is_ascii_digit()).collect();
            let rest = &quality[digits.len()..];
            let height_like =
                !digits.is_empty() && (rest.starts_with('p') || rest.starts_with('P'));
            match (height_like, digits.parse::<u32>()) {
                (true, Ok(height)) => Selector::MaxHeight(height),
                _ => Selector::Explicit(quality.to_string()),
            }
        } else if !f.format.trim().is_empty() {
            Selector::Explicit(f.format.trim().to_string())
        } else {
            // yt-dlp's own documented default selection spec, passed rather than invented
            Selector::Explicit("bv*+ba/b".to_string())
        }
    };
    let subtitles = match f.subtitles.trim() {
        "" | "none" => Subtitles::None,
        "all" => Subtitles::All,
        other => {
            let languages: Vec<String> = other
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if languages.is_empty() {
                Subtitles::None
            } else {
                Subtitles::Languages(languages)
            }
        }
    };
    let clip = {
        let named = !f.clip.trim().is_empty();
        let halves = !f.clip_from.trim().is_empty() || !f.clip_to.trim().is_empty();
        if named {
            let raw = f.clip.trim();
            match raw.split_once('-') {
                Some((from, to)) if !from.trim().is_empty() && !to.trim().is_empty() => {
                    Some(Clip {
                        from: from.trim().to_string(),
                        to: to.trim().to_string(),
                    })
                }
                _ => {
                    return Err(format!(
                        "clip {raw:?} is not a from-to range (expected something like 00:30-01:00)"
                    ))
                }
            }
        } else if halves {
            if f.clip_from.trim().is_empty() || f.clip_to.trim().is_empty() {
                return Err("a clip needs both a start and an end; only one was given".to_string());
            }
            Some(Clip {
                from: f.clip_from.trim().to_string(),
                to: f.clip_to.trim().to_string(),
            })
        } else {
            None
        }
    };
    let container = if f.container.trim().is_empty() {
        None
    } else {
        Some(f.container.trim().to_string())
    };
    Ok(DownloadOptions {
        selector,
        subtitles,
        clip,
        container,
        // the rung is chosen by the ladder at run time, never by the page's words here
        client_args: Vec::new(),
    })
}

/// One row of a quality list: what a person chooses from, in the words a person reads.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct QualityChoice {
    /// `1080p60`, `720p`, `audio only` — the row as it is shown.
    pub label: String,
    /// The selector to hand back as `Selector::Explicit` when this row is picked.
    pub selector: String,
    pub height: Option<u32>,
    pub fps: Option<u32>,
    /// The video codec, `"none"` for the audio-only row.
    pub vcodec: String,
    /// The audio codec, `"none"` when the extractor published no sound stream with the video.
    pub acodec: String,
    /// Real bytes when the extractor published a size. `None` is "unknown" and is never
    /// reported as `0`, which would read as "empty".
    pub filesize: Option<i64>,
}

/// The quality list for a probe result: one row per height (the best stream at that height),
/// tallest first, plus a single audio-only row when the extractor offers a sound stream on its
/// own. Formats with no height are not video qualities and get no row.
pub fn quality_choices(info: &VideoInfo) -> Vec<QualityChoice> {
    let mut rows: Vec<QualityChoice> = Vec::new();
    for format in &info.formats {
        let Some(height) = format.height else {
            continue;
        };
        if format.vcodec == "none" || height == 0 {
            continue;
        }
        let fps = format.fps.map(|f| f.round() as u32).filter(|f| *f > 0);
        let row = QualityChoice {
            label: match fps {
                Some(fps) if fps >= 48 => format!("{height}p{fps}"),
                _ => format!("{height}p"),
            },
            selector: format!("bv*[height<={height}]+ba/b[height<={height}]"),
            height: Some(height),
            fps,
            vcodec: format.vcodec.clone(),
            acodec: format.acodec.clone(),
            filesize: format.filesize.filter(|size| *size > 0),
        };
        match rows.iter_mut().find(|r| r.height == row.height) {
            // the best stream at a height wins: more frames first, then the higher bitrate
            Some(existing) => {
                let better = (row.fps.unwrap_or(0), format.tbr.unwrap_or(0.0))
                    > (existing.fps.unwrap_or(0), 0.0);
                if better {
                    *existing = row;
                }
            }
            None => rows.push(row),
        }
    }
    rows.sort_by_key(|row| std::cmp::Reverse(row.height));
    let audio = info
        .formats
        .iter()
        .filter(|f| f.vcodec == "none" && f.acodec != "none")
        .max_by(|a, b| {
            a.tbr
                .unwrap_or(0.0)
                .partial_cmp(&b.tbr.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    if let Some(audio) = audio {
        rows.push(QualityChoice {
            label: "audio only".to_string(),
            selector: "ba/b".to_string(),
            height: None,
            fps: None,
            vcodec: "none".to_string(),
            acodec: audio.acodec.clone(),
            filesize: audio.filesize.filter(|size| *size > 0),
        });
    }
    rows
}

// ---------------------------------------------------------------------------
// The attempt ladder: the client contexts the reference's video window tries in order
// ---------------------------------------------------------------------------

/// One rung of the ladder the reference draws as chips: `anonymous` → `tv_embedded` →
/// `android_vr` → `cookies`. The first three are extractor client contexts; the last is a
/// signed-in session, and it exists only when the user turned one on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum ClientRung {
    Anonymous,
    TvEmbedded,
    AndroidVr,
    Cookies,
}

impl ClientRung {
    pub fn name(self) -> &'static str {
        match self {
            ClientRung::Anonymous => "anonymous",
            ClientRung::TvEmbedded => "tv_embedded",
            ClientRung::AndroidVr => "android_vr",
            ClientRung::Cookies => "cookies",
        }
    }

    /// The name a page sends back to pin the rung that won. An unknown name is `None`: a
    /// client that invents a rung does not get a made-up one.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "anonymous" => Some(ClientRung::Anonymous),
            "tv_embedded" => Some(ClientRung::TvEmbedded),
            "android_vr" => Some(ClientRung::AndroidVr),
            "cookies" => Some(ClientRung::Cookies),
            _ => None,
        }
    }

    /// The extractor client this rung asks yt-dlp for. `anonymous` asks for nothing at all:
    /// it is yt-dlp's own default, and naming it would change what the default means.
    /// `cookies` is the default clients plus a session, not a client of its own.
    pub fn player_client(self) -> Option<&'static str> {
        match self {
            ClientRung::Anonymous | ClientRung::Cookies => None,
            ClientRung::TvEmbedded => Some("tv_embedded"),
            ClientRung::AndroidVr => Some("android_vr"),
        }
    }
}

/// Where a signed-in session comes from, when the user allowed one. Off unless he turned it
/// on: reading his logged-in sessions is his decision, never a default.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CookieSource {
    /// Nothing: the ladder stops at `android_vr`.
    #[default]
    None,
    /// `--cookies-from-browser <name>`: yt-dlp reads that browser's own store.
    Browser(String),
    /// `--cookies <path>`: a cookies file he exported himself.
    File(PathBuf),
}

impl CookieSource {
    /// The settings string: "" (off), `browser:<name>`, or a path to a cookies file.
    pub fn from_setting(raw: &str) -> Self {
        let t = raw.trim();
        if t.is_empty() {
            return CookieSource::None;
        }
        match t.strip_prefix("browser:") {
            Some(name) if !name.trim().is_empty() => CookieSource::Browser(name.trim().to_string()),
            Some(_) => CookieSource::None,
            None => CookieSource::File(PathBuf::from(t)),
        }
    }

    /// What goes on the command line. `None` adds nothing, so a rung that reaches here
    /// without a session cannot invent one.
    fn flags(&self) -> Vec<String> {
        match self {
            CookieSource::None => Vec::new(),
            CookieSource::Browser(name) => vec!["--cookies-from-browser".into(), name.clone()],
            CookieSource::File(path) => {
                vec!["--cookies".into(), path.to_string_lossy().into_owned()]
            }
        }
    }
}

/// The rungs to try, in order, and where a session comes from when there is one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ladder {
    pub cookies: CookieSource,
}

impl Ladder {
    pub fn anonymous() -> Self {
        Self::default()
    }

    /// The rungs in the reference's order. `cookies` is absent unless the user turned a
    /// session on, so the switch cannot be walked around by a retry.
    pub fn rungs(&self) -> Vec<ClientRung> {
        let mut rungs = vec![
            ClientRung::Anonymous,
            ClientRung::TvEmbedded,
            ClientRung::AndroidVr,
        ];
        if self.cookies != CookieSource::None {
            rungs.push(ClientRung::Cookies);
        }
        rungs
    }

    /// The flags one rung adds to a probe or a download.
    pub fn rung_args(&self, rung: ClientRung) -> Vec<String> {
        let mut args = Vec::new();
        if let Some(client) = rung.player_client() {
            args.push("--extractor-args".into());
            args.push(format!("youtube:player_client={client}"));
        }
        if rung == ClientRung::Cookies {
            args.extend(self.cookies.flags());
        }
        args
    }
}

/// One rung's outcome, in the shape the window draws as a chip.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Attempt {
    pub rung: &'static str,
    pub ok: bool,
    /// Why it failed, already safe to show: the cookies rung's own output never rides here.
    pub reason: String,
}

/// Everything one ladder-run download needs, in one value: the call had grown to eight
/// arguments, and a list of positional arguments that long is how two of them get swapped
/// without the compiler saying anything.
pub struct LadderRun<'a> {
    pub url: &'a str,
    pub options: &'a DownloadOptions,
    pub out_dir: &'a std::path::Path,
    pub on_line: &'a dyn Fn(&str),
    pub cancel: &'a Arc<AtomicBool>,
    /// The rung the probe found, when there is one: it goes first.
    pub prefer: Option<ClientRung>,
}

/// A probe that found a rung that answers.
#[derive(Debug, Clone)]
pub struct Probed {
    pub info: VideoInfo,
    pub rung: ClientRung,
    pub attempts: Vec<Attempt>,
}

/// A download a rung carried to the end.
#[derive(Debug, Clone)]
pub struct Downloaded {
    pub path: PathBuf,
    pub rung: ClientRung,
    pub attempts: Vec<Attempt>,
}

/// What one rung's failure may say out loud.
///
/// The cookies rung's child output is dropped whole: the step failed, and that is all a
/// message may carry. What a session holds never leaves this process — not into an error
/// string, not into a log, not into a reply — so a failure after using cookies reports the
/// step, never what was in them. For the other rungs the first line of the child's stderr
/// is kept, with the cookies file's own path replaced by `<cookies>`: a path is not a
/// secret, but it names the file that holds one.
fn failure_reason(rung: ClientRung, ladder: &Ladder, err: &str) -> String {
    if rung == ClientRung::Cookies {
        return "the signed-in session was refused (its details are not shown)".into();
    }
    let mut text = first_line(err).replace(['\n', '\r'], " ");
    if let CookieSource::File(path) = &ladder.cookies {
        let shown = path.to_string_lossy();
        if !shown.is_empty() {
            text = text.replace(shown.as_ref(), "<cookies>");
        }
    }
    text.chars().take(200).collect()
}

impl YtDlp {
    /// Probes with the ladder: the first rung that answers wins, and every rung's outcome
    /// comes back so the window can draw the chips the reference draws.
    pub fn probe_with_ladder(
        &self,
        url: &str,
        timeout_ms: u64,
        ladder: &Ladder,
    ) -> Result<Probed, String> {
        let mut attempts: Vec<Attempt> = Vec::new();
        let mut reasons: Vec<String> = Vec::new();
        for rung in ladder.rungs() {
            let args = ladder.rung_args(rung);
            match self.probe_rung(url, timeout_ms, &args) {
                Ok(info) => {
                    attempts.push(Attempt {
                        rung: rung.name(),
                        ok: true,
                        reason: String::new(),
                    });
                    return Ok(Probed {
                        info,
                        rung,
                        attempts,
                    });
                }
                Err(err) => {
                    let reason = failure_reason(rung, ladder, &err);
                    reasons.push(format!("{}: {reason}", rung.name()));
                    attempts.push(Attempt {
                        rung: rung.name(),
                        ok: false,
                        reason,
                    });
                }
            }
        }
        Err(format!(
            "every client in the ladder failed — {}",
            reasons.join("; ")
        ))
    }

    /// Downloads under the ladder. A rung that answered the probe goes first, so the
    /// download keeps the context the analysis found; a preference the ladder does not
    /// offer (the cookies rung with the switch off) is not honoured, and a cancelled run
    /// stops the ladder instead of climbing it.
    pub fn download_with_ladder(
        &self,
        ladder: &Ladder,
        run: &LadderRun<'_>,
    ) -> Result<Downloaded, String> {
        let mut order = ladder.rungs();
        if let Some(wanted) = run.prefer {
            if let Some(pos) = order.iter().position(|r| *r == wanted) {
                order.remove(pos);
                order.insert(0, wanted);
            }
        }
        let mut attempts: Vec<Attempt> = Vec::new();
        let mut reasons: Vec<String> = Vec::new();
        for rung in order {
            let mut attempt = run.options.clone();
            attempt.client_args = ladder.rung_args(rung);
            match self.download_with(run.url, &attempt, run.out_dir, run.on_line, run.cancel) {
                Ok(path) => {
                    attempts.push(Attempt {
                        rung: rung.name(),
                        ok: true,
                        reason: String::new(),
                    });
                    return Ok(Downloaded {
                        path,
                        rung,
                        attempts,
                    });
                }
                Err(err) => {
                    if run.cancel.load(Ordering::SeqCst) || err == "cancelled by user" {
                        return Err(err);
                    }
                    let reason = failure_reason(rung, ladder, &err);
                    reasons.push(format!("{}: {reason}", rung.name()));
                    attempts.push(Attempt {
                        rung: rung.name(),
                        ok: false,
                        reason,
                    });
                }
            }
        }
        Err(format!(
            "every client in the ladder failed — {}",
            reasons.join("; ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── the attempt ladder ─────────────────────────────────────────────────

    #[test]
    fn the_ladder_is_the_reference_order_and_the_switch_owns_the_last_rung() {
        let off = Ladder::anonymous();
        assert_eq!(
            off.rungs(),
            vec![
                ClientRung::Anonymous,
                ClientRung::TvEmbedded,
                ClientRung::AndroidVr
            ],
            "the three anonymous rungs, in the reference's order"
        );
        let on = Ladder {
            cookies: CookieSource::Browser("chrome".into()),
        };
        assert_eq!(on.rungs().len(), 4);
        assert_eq!(
            on.rungs().last(),
            Some(&ClientRung::Cookies),
            "the session is the last rung, never the first"
        );
    }

    #[test]
    fn each_rung_adds_its_documented_flags_and_nothing_else() {
        let off = Ladder::anonymous();
        assert!(
            off.rung_args(ClientRung::Anonymous).is_empty(),
            "anonymous is yt-dlp's own default: naming a client would change what it means"
        );
        assert_eq!(
            off.rung_args(ClientRung::TvEmbedded),
            vec!["--extractor-args", "youtube:player_client=tv_embedded"]
        );
        assert_eq!(
            off.rung_args(ClientRung::AndroidVr),
            vec!["--extractor-args", "youtube:player_client=android_vr"]
        );
        assert!(
            off.rung_args(ClientRung::Cookies).is_empty(),
            "a cookies rung with no session adds nothing at all"
        );
        let browser = Ladder {
            cookies: CookieSource::Browser("firefox".into()),
        };
        assert_eq!(
            browser.rung_args(ClientRung::Cookies),
            vec!["--cookies-from-browser", "firefox"]
        );
        let file = Ladder {
            cookies: CookieSource::File(PathBuf::from("/tmp/a72-cookies.txt")),
        };
        assert_eq!(
            file.rung_args(ClientRung::Cookies),
            vec!["--cookies", "/tmp/a72-cookies.txt"]
        );
    }

    #[test]
    fn the_settings_string_is_a_location_and_never_a_secret() {
        assert_eq!(CookieSource::from_setting(""), CookieSource::None);
        assert_eq!(CookieSource::from_setting("   "), CookieSource::None);
        assert_eq!(
            CookieSource::from_setting("browser:chrome"),
            CookieSource::Browser("chrome".into())
        );
        assert_eq!(
            CookieSource::from_setting("browser:"),
            CookieSource::None,
            "an empty browser name is off, not a rung"
        );
        assert_eq!(
            CookieSource::from_setting("/home/u/cookies.txt"),
            CookieSource::File(PathBuf::from("/home/u/cookies.txt"))
        );
        assert_eq!(
            ClientRung::from_name(" tv_embedded "),
            Some(ClientRung::TvEmbedded)
        );
        assert_eq!(
            ClientRung::from_name("quantum"),
            None,
            "an invented rung is not mapped onto a real one"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_probe_climbs_the_ladder_and_names_the_rung_that_answered() {
        // the first two rungs are refused the way a bot check refuses them; the third answers
        let bin = fake_ytdlp(
            "ladder-probe",
            r#"case "$*" in
  *tv_embedded*) printf '%s' '{"title":"Gated Clip","duration":60,"extractor_key":"Fixture","webpage_url":"https://v.test/1","formats":[]}' ;;
  *) echo "ERROR: Sign in to confirm you are not a bot" >&2; exit 1 ;;
esac"#,
        );
        let ytdlp = YtDlp {
            binary: bin.to_string_lossy().into_owned(),
        };
        let probed = ytdlp
            .probe_with_ladder("https://v.test/1", 15_000, &Ladder::anonymous())
            .unwrap();
        assert_eq!(probed.info.title, "Gated Clip");
        assert_eq!(probed.rung, ClientRung::TvEmbedded);
        assert_eq!(probed.attempts.len(), 2);
        assert_eq!(probed.attempts[0].rung, "anonymous");
        assert!(!probed.attempts[0].ok);
        assert!(
            probed.attempts[0].reason.contains("not a bot"),
            "a person can act on this reason: {:?}",
            probed.attempts[0]
        );
        assert!(probed.attempts[1].ok);
        std::fs::remove_file(bin).ok();
    }

    #[cfg(unix)]
    #[test]
    fn the_download_climbs_the_ladder_and_reports_the_rung_that_carried_it() {
        let dir = std::env::temp_dir().join(format!("a72-ladder-dl-{}", nanos_stamp()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("clip.mp4");
        let body = format!(
            r#"case "$*" in
  *android_vr*) printf '%s' 'bytes' > '{}'; echo "[download] Destination: {}" ;;
  *) echo "ERROR: unsupported client" >&2; exit 1 ;;
esac"#,
            target.display(),
            target.display()
        );
        let bin = fake_ytdlp("ladder-dl", &body);
        let ytdlp = YtDlp {
            binary: bin.to_string_lossy().into_owned(),
        };
        let options = DownloadOptions {
            selector: Selector::Default,
            ..Default::default()
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let done = ytdlp
            .download_with_ladder(
                &Ladder::anonymous(),
                &LadderRun {
                    url: "https://v.test/1",
                    options: &options,
                    out_dir: &dir,
                    on_line: &|_line| {},
                    cancel: &cancel,
                    prefer: None,
                },
            )
            .unwrap();
        assert_eq!(done.rung, ClientRung::AndroidVr);
        assert_eq!(
            done.attempts.len(),
            3,
            "two refusals, then the rung that worked"
        );
        assert!(done.path.ends_with("clip.mp4"), "{:?}", done.path);
        std::fs::remove_file(bin).ok();
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn the_rung_that_answered_the_probe_goes_first_in_the_download() {
        // only android_vr answers, and the probe says so: the download must start there
        // instead of spending two failing attempts to rediscover it
        let dir = std::env::temp_dir().join(format!("a72-ladder-prefer-{}", nanos_stamp()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("order.log");
        let target = dir.join("clip.mp4");
        let body = format!(
            r#"echo "$*" >> '{}'
case "$*" in
  *android_vr*) printf '%s' 'bytes' > '{}'; echo "[download] Destination: {}" ;;
  *) echo "ERROR: unsupported client" >&2; exit 1 ;;
esac"#,
            log.display(),
            target.display(),
            target.display()
        );
        let bin = fake_ytdlp("ladder-prefer", &body);
        let ytdlp = YtDlp {
            binary: bin.to_string_lossy().into_owned(),
        };
        let options = DownloadOptions {
            selector: Selector::Default,
            ..Default::default()
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let done = ytdlp
            .download_with_ladder(
                &Ladder::anonymous(),
                &LadderRun {
                    url: "https://v.test/1",
                    options: &options,
                    out_dir: &dir,
                    on_line: &|_line| {},
                    cancel: &cancel,
                    prefer: Some(ClientRung::AndroidVr),
                },
            )
            .unwrap();
        assert_eq!(done.rung, ClientRung::AndroidVr);
        let first = std::fs::read_to_string(&log).unwrap();
        let first_line = first.lines().next().unwrap_or("");
        assert!(
            first_line.contains("android_vr"),
            "the winning context travels with the download: {first_line:?}"
        );
        std::fs::remove_file(bin).ok();
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_failure_after_the_session_is_used_never_carries_the_session() {
        let dir = std::env::temp_dir().join(format!("a72-cookie-leak-{}", nanos_stamp()));
        std::fs::create_dir_all(&dir).unwrap();
        let jar = dir.join("cookies.txt");
        std::fs::write(
            &jar,
            "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t0\tSID\tSUPERSECRETSESSIONVALUE\n",
        )
        .unwrap();
        // a binary that echoes the whole jar to stderr on every rung: exactly the shape of
        // a tool that leaks what it was handed
        let body = format!(
            r#"cat '{}' >&2; echo "ERROR: login required" >&2; exit 1"#,
            jar.display()
        );
        let bin = fake_ytdlp("cookie-leak", &body);
        let ytdlp = YtDlp {
            binary: bin.to_string_lossy().into_owned(),
        };
        let ladder = Ladder {
            cookies: CookieSource::File(jar.clone()),
        };
        let err = ytdlp
            .probe_with_ladder("https://v.test/1", 15_000, &ladder)
            .unwrap_err();
        assert!(
            !err.contains("SUPERSECRETSESSIONVALUE"),
            "a session value must never ride in an error: {err}"
        );
        assert!(
            !err.contains(&jar.to_string_lossy().into_owned()),
            "not even the jar's path is echoed: {err}"
        );
        assert!(
            err.contains("the signed-in session was refused"),
            "the step is named, the contents are not: {err}"
        );
        // the same rule on the download path
        let options = DownloadOptions {
            selector: Selector::Default,
            ..Default::default()
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let err = ytdlp
            .download_with_ladder(
                &ladder,
                &LadderRun {
                    url: "https://v.test/1",
                    options: &options,
                    out_dir: &dir,
                    on_line: &|_line| {},
                    cancel: &cancel,
                    prefer: None,
                },
            )
            .unwrap_err();
        assert!(!err.contains("SUPERSECRETSESSIONVALUE"), "{err}");
        std::fs::remove_file(bin).ok();
        std::fs::remove_dir_all(&dir).ok();
    }

    // ── the quality list a person chooses from ──────────────────────────────

    fn format(
        id: &str,
        height: Option<u32>,
        fps: Option<f32>,
        vcodec: &str,
        acodec: &str,
        filesize: Option<i64>,
        tbr: Option<f64>,
    ) -> VideoFormat {
        VideoFormat {
            id: id.to_string(),
            ext: "mp4".to_string(),
            height,
            fps,
            vcodec: vcodec.to_string(),
            acodec: acodec.to_string(),
            filesize,
            tbr,
        }
    }

    fn info_with(formats: Vec<VideoFormat>) -> VideoInfo {
        VideoInfo {
            title: "t".into(),
            duration_secs: Some(60.0),
            extractor: "test".into(),
            webpage_url: "https://v.test/1".into(),
            formats,
        }
    }

    #[test]
    fn the_quality_list_is_one_row_per_height_tallest_first_and_the_best_stream_wins() {
        let info = info_with(vec![
            format(
                "137",
                Some(1080),
                Some(30.0),
                "avc1",
                "none",
                Some(50_000_000),
                Some(4000.0),
            ),
            format(
                "299",
                Some(1080),
                Some(60.0),
                "avc1",
                "none",
                Some(80_000_000),
                Some(6000.0),
            ),
            format(
                "136",
                Some(720),
                Some(30.0),
                "avc1",
                "none",
                Some(20_000_000),
                Some(2000.0),
            ),
            format(
                "140",
                None,
                None,
                "none",
                "mp4a",
                Some(1_000_000),
                Some(128.0),
            ),
        ]);
        let rows = quality_choices(&info);
        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(
            labels,
            vec!["1080p60", "720p", "audio only"],
            "one row per height, tallest first, then sound only"
        );
        assert_eq!(
            rows[0].filesize,
            Some(80_000_000),
            "the 60 fps stream at 1080 is the one offered, and its real size comes with it"
        );
        assert_eq!(rows[0].selector, "bv*[height<=1080]+ba/b[height<=1080]");
        assert_eq!(
            rows[2].selector, "ba/b",
            "the audio row selects the best audio"
        );
        assert_eq!(rows[2].acodec, "mp4a");
        assert_eq!(rows[2].vcodec, "none");
    }

    #[test]
    fn an_unknown_size_is_unknown_and_never_zero() {
        let info = info_with(vec![format(
            "22",
            Some(720),
            Some(30.0),
            "avc1",
            "mp4a",
            None,
            Some(1000.0),
        )]);
        let rows = quality_choices(&info);
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].filesize, None,
            "a size the extractor did not publish is unknown, not an empty file"
        );
    }

    #[test]
    fn a_stream_with_no_height_gets_no_quality_row_and_no_audio_row_without_audio() {
        let info = info_with(vec![
            format(
                "hls-1",
                None,
                None,
                "avc1",
                "mp4a",
                Some(9_000_000),
                Some(900.0),
            ),
            format(
                "137",
                Some(1080),
                Some(30.0),
                "avc1",
                "mp4a",
                Some(50_000_000),
                Some(4000.0),
            ),
        ]);
        let rows = quality_choices(&info);
        assert_eq!(
            rows.len(),
            1,
            "a stream with no height is not a quality a person can choose: {rows:?}"
        );
        assert_eq!(rows[0].label, "1080p");
        assert_eq!(
            rows[0].acodec, "mp4a",
            "a muxed stream keeps its own audio codec, so the row can say what it carries"
        );
    }

    #[test]
    fn a_probe_with_only_a_sound_stream_lists_only_sound() {
        let info = info_with(vec![format(
            "251",
            None,
            None,
            "none",
            "opus",
            Some(2_000_000),
            Some(160.0),
        )]);
        let rows = quality_choices(&info);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].label, "audio only");
        assert_eq!(rows[0].acodec, "opus");
    }

    // ── the download request: exact flags, and that they reach the child ─────

    fn out_dir() -> std::path::PathBuf {
        std::env::temp_dir().join("afraim72-ytdlp-args")
    }

    #[test]
    fn a_save_as_name_replaces_the_derived_template() {
        let dir = out_dir();
        let plain = download_args("https://v.test/1", &DownloadOptions::default(), &dir);
        let at = plain.iter().position(|a| a == "-o").expect("an -o");
        assert!(
            plain[at + 1].contains("%(title).180s"),
            "the derived template stays the default: {}",
            plain[at + 1]
        );
        let named = download_args_with_name(
            "https://v.test/1",
            &DownloadOptions::default(),
            &dir,
            Some("Lecture Series Ep12"),
        );
        let at = named.iter().position(|a| a == "-o").expect("an -o");
        assert!(
            named[at + 1].ends_with("Lecture Series Ep12.%(ext)s"),
            "the chosen name is the template, the extension is yt-dlp's: {}",
            named[at + 1]
        );
    }

    #[test]
    fn an_explicit_selector_produces_exactly_the_old_argv() {
        let dir = out_dir();
        let args = download_args(
            "https://v.test/1",
            &DownloadOptions {
                selector: Selector::Explicit("18".into()),
                ..Default::default()
            },
            &dir,
        );
        let template = dir.join("%(title).180s-%(id)s.%(ext)s");
        assert_eq!(
            args,
            vec![
                "-f".to_string(),
                "18".to_string(),
                "--newline".to_string(),
                "--no-playlist".to_string(),
                "-o".to_string(),
                template.to_string_lossy().into_owned(),
                "https://v.test/1".to_string(),
            ],
            "the old call shape must keep the exact argv it was tested with"
        );
    }

    #[test]
    fn a_request_with_no_options_names_no_selector_and_no_extras() {
        let args = download_args("https://v.test/1", &DownloadOptions::default(), &out_dir());
        assert!(
            !args.iter().any(|a| a == "-f"),
            "yt-dlp's own default is asked for by naming no selector: {args:?}"
        );
        for flag in [
            "--write-subs",
            "--sub-langs",
            "--download-sections",
            "--merge-output-format",
            "-x",
        ] {
            assert!(
                !args.contains(&flag.to_string()),
                "{flag} is not in {args:?}"
            );
        }
    }

    #[test]
    fn a_height_cap_is_a_ceiling_and_says_so_in_the_selector() {
        let args = download_args(
            "https://v.test/1",
            &DownloadOptions {
                selector: Selector::MaxHeight(1080),
                ..Default::default()
            },
            &out_dir(),
        );
        let position = args
            .iter()
            .position(|a| a == "-f")
            .expect("a selector is named");
        assert_eq!(
            args[position + 1],
            "bv*[height<=1080]+ba/b[height<=1080]",
            "the cap has to be in the selector itself, or yt-dlp picks whatever it likes"
        );
    }

    #[test]
    fn audio_only_asks_for_extraction_into_the_named_container() {
        let args = download_args(
            "https://v.test/1",
            &DownloadOptions {
                selector: Selector::AudioOnly {
                    format: "mp3".into(),
                },
                ..Default::default()
            },
            &out_dir(),
        );
        let position = args.iter().position(|a| a == "-f").expect("-f");
        assert_eq!(
            args[position + 1],
            "ba/b",
            "audio-only starts from the best audio"
        );
        assert!(
            args.contains(&"-x".to_string()),
            "-x is what makes it sound only: {args:?}"
        );
        let format_at = args
            .iter()
            .position(|a| a == "--audio-format")
            .expect("--audio-format");
        assert_eq!(args[format_at + 1], "mp3");
    }

    #[test]
    fn subtitles_a_clip_and_a_container_all_reach_the_argv_in_order() {
        let args = download_args(
            "https://v.test/1",
            &DownloadOptions {
                selector: Selector::MaxHeight(720),
                subtitles: Subtitles::Languages(vec!["ar".into(), "en".into()]),
                clip: Some(Clip {
                    from: "00:01:30".into(),
                    to: "00:02:00".into(),
                }),
                container: Some("mp4".into()),
                client_args: Vec::new(),
            },
            &out_dir(),
        );
        let positions: Vec<usize> = [
            "-f",
            "--newline",
            "--no-playlist",
            "--download-sections",
            "--write-subs",
            "--sub-langs",
            "--merge-output-format",
            "-o",
        ]
        .iter()
        .map(|flag| {
            args.iter()
                .position(|a| a == flag)
                .unwrap_or_else(|| panic!("{flag} is missing from {args:?}"))
        })
        .collect();
        let mut sorted = positions.clone();
        sorted.sort_unstable();
        assert_eq!(
            positions, sorted,
            "the flags are emitted in the documented order"
        );
        let sections = positions[3];
        assert_eq!(
            args[sections + 1],
            "*00:01:30-00:02:00",
            "a clip range travels in --download-sections' own shape"
        );
        let langs = positions[5];
        assert_eq!(
            args[langs + 1],
            "ar,en",
            "the languages named, in the order asked"
        );
        let merge = positions[6];
        assert_eq!(args[merge + 1], "mp4");
        assert_eq!(
            args.last().map(String::as_str),
            Some("https://v.test/1"),
            "the URL is the last argument, as yt-dlp requires"
        );
    }

    #[test]
    fn subtitles_arrive_as_srt_and_no_subtitle_request_adds_no_conversion() {
        let named = download_args(
            "https://v.test/1",
            &DownloadOptions {
                selector: Selector::Default,
                subtitles: Subtitles::Languages(vec!["ar".into(), "en".into()]),
                clip: None,
                container: None,
                client_args: Vec::new(),
            },
            &out_dir(),
        );
        let at = named
            .iter()
            .position(|a| a == "--convert-subs")
            .expect("--convert-subs");
        assert_eq!(named[at + 1], "srt", "the reference hands a person SRT");
        assert_eq!(
            named[named.iter().position(|a| a == "--sub-langs").unwrap() + 1],
            "ar,en"
        );
        let every = download_args(
            "https://v.test/1",
            &DownloadOptions {
                selector: Selector::Default,
                subtitles: Subtitles::All,
                clip: None,
                container: None,
                client_args: Vec::new(),
            },
            &out_dir(),
        );
        assert!(every.contains(&"--convert-subs".to_string()));
        // a request with no subtitles converts nothing: the flag is a subtitle request's
        // own business, never a default
        let none = download_args("https://v.test/1", &DownloadOptions::default(), &out_dir());
        assert!(!none
            .iter()
            .any(|a| a == "--convert-subs" || a == "--write-subs"));
    }

    #[test]
    fn an_empty_language_list_asks_for_no_subtitles_at_all() {
        let args = download_args(
            "https://v.test/1",
            &DownloadOptions {
                subtitles: Subtitles::Languages(Vec::new()),
                ..Default::default()
            },
            &out_dir(),
        );
        assert!(
            !args.iter().any(|a| a == "--write-subs"),
            "an empty list is not a request for every language: {args:?}"
        );
    }

    /// The flags are only real if they reach the child. A fake yt-dlp records the argv it was
    /// given, so this checks the spawn path, not the builder.
    #[cfg(unix)]
    #[test]
    fn the_request_reaches_the_child_argv_and_the_destination_comes_back() {
        use std::io::Write as _;
        use std::os::unix::fs::PermissionsExt as _;
        let dir = std::env::temp_dir().join(format!("afraim72-ytdlp-spawn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let recorded = dir.join("argv.txt");
        let produced = dir.join("clip.mp4");
        let script = dir.join("fake-yt-dlp.sh");
        let body = format!(
            "#!/bin/sh\n: > '{}'\nfor a in \"$@\"; do printf '%s\\n' \"$a\" >> '{}'; done\nprintf '%s\\n' '[download] Destination: {}'\n: > '{}'\nexit 0\n",
            recorded.display(),
            recorded.display(),
            produced.display(),
            produced.display()
        );
        // the tmp-then-rename shape: a script that is executed while its write handle is still
        // open is ETXTBSY on a machine with other threads forking
        let staging = dir.join("fake-yt-dlp.sh.tmp");
        {
            let mut file = std::fs::File::create(&staging).expect("write the fake");
            file.write_all(body.as_bytes()).expect("write the body");
            file.sync_all().expect("flush");
        }
        std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o755))
            .expect("make it executable");
        std::fs::rename(&staging, &script).expect("publish the fake");

        let options = DownloadOptions {
            selector: Selector::MaxHeight(480),
            subtitles: Subtitles::All,
            clip: Some(Clip {
                from: "00:00:10".into(),
                to: "00:00:20".into(),
            }),
            container: Some("mkv".into()),
            client_args: Vec::new(),
        };
        let ytdlp = YtDlp {
            binary: script.to_string_lossy().into_owned(),
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let noop = |_: &str| {};
        let path = ytdlp
            .download_with("https://v.test/1", &options, &dir, &noop, &cancel)
            .expect("the fake yt-dlp runs");
        assert_eq!(
            path, produced,
            "the destination line is what names the file"
        );
        let seen = std::fs::read_to_string(&recorded).expect("the fake recorded its argv");
        let expected = download_args("https://v.test/1", &options, &dir);
        assert_eq!(
            seen.lines().map(str::to_string).collect::<Vec<String>>(),
            expected,
            "the child was given exactly the argv the builder produced"
        );
        let _ = std::fs::remove_dir_all(&dir);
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

#[cfg(test)]
mod video_request_tests {
    use super::*;

    fn fields() -> VideoRequestFields {
        VideoRequestFields::default()
    }

    fn argv(f: &VideoRequestFields) -> Vec<String> {
        let opts = video_download_options(f).unwrap();
        download_args(
            "https://example.invalid/v",
            &opts,
            std::path::Path::new("/out"),
        )
    }

    fn has(args: &[String], needle: &str) -> bool {
        args.iter().any(|a| a == needle)
    }

    fn after(args: &[String], flag: &str) -> String {
        let i = args
            .iter()
            .position(|a| a == flag)
            .unwrap_or_else(|| panic!("{flag} is not in the argv"));
        args[i + 1].clone()
    }

    /// No field at all is the old call: yt-dlp's own default selector, flag for flag.
    #[test]
    fn an_empty_request_is_the_documented_default_and_nothing_else() {
        let a = argv(&fields());
        assert_eq!(after(&a, "-f"), "bv*+ba/b");
        assert!(!has(&a, "-x"));
        assert!(!has(&a, "--write-subs"));
        assert!(!has(&a, "--download-sections"));
        assert!(!has(&a, "--merge-output-format"));
    }

    #[test]
    fn a_quality_row_is_a_height_cap_and_a_bare_number_is_a_format_id() {
        let mut f = fields();
        f.quality = "1080p60".into();
        assert_eq!(
            after(&argv(&f), "-f"),
            "bv*[height<=1080]+ba/b[height<=1080]"
        );
        let mut f = fields();
        f.quality = "18".into();
        assert_eq!(after(&argv(&f), "-f"), "18");
        let mut f = fields();
        f.format = "bestvideo".into();
        assert_eq!(after(&argv(&f), "-f"), "bestvideo");
    }

    #[test]
    fn audio_only_extracts_to_the_named_format() {
        let mut f = fields();
        f.audio_only = true;
        let a = argv(&f);
        assert_eq!(after(&a, "-f"), "ba/b");
        assert!(has(&a, "-x"));
        assert_eq!(after(&a, "--audio-format"), "mp3");
        let mut f = fields();
        f.quality = "audio only".into();
        f.audio_format = "m4a".into();
        assert_eq!(after(&argv(&f), "--audio-format"), "m4a");
    }

    #[test]
    fn subtitles_are_the_languages_named_and_never_a_silent_all() {
        let mut f = fields();
        f.subtitles = "en, ar".into();
        let a = argv(&f);
        assert!(has(&a, "--write-subs"));
        assert_eq!(after(&a, "--sub-langs"), "en,ar");
        let mut f = fields();
        f.subtitles = "all".into();
        assert_eq!(after(&argv(&f), "--sub-langs"), "all");
        let mut f = fields();
        f.subtitles = "none".into();
        assert!(!has(&argv(&f), "--write-subs"));
    }

    #[test]
    fn a_clip_needs_both_ends_and_is_refused_otherwise() {
        let mut f = fields();
        f.clip = "00:30-01:00".into();
        assert_eq!(after(&argv(&f), "--download-sections"), "*00:30-01:00");
        let mut f = fields();
        f.clip = "00:30".into();
        assert!(
            video_download_options(&f).is_err(),
            "a one-ended clip is refused"
        );
        let mut f = fields();
        f.clip_from = "00:30".into();
        assert!(
            video_download_options(&f).is_err(),
            "half a clip is refused"
        );
        let mut f = fields();
        f.clip_from = "00:30".into();
        f.clip_to = "01:00".into();
        assert_eq!(after(&argv(&f), "--download-sections"), "*00:30-01:00");
    }

    #[test]
    fn the_container_is_the_merge_format() {
        let mut f = fields();
        f.container = "mp4".into();
        assert_eq!(after(&argv(&f), "--merge-output-format"), "mp4");
    }
}
