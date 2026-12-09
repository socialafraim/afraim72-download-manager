//! video — yt-dlp/FFmpeg bridge (D4 policy): tools are used if present; on-demand
//! download exists but is NOT auto-executed in this sandbox build (named honestly);
//! the ladder anonymous → tv_embedded → android_vr → cookies is implemented as
//! progressive player-client attempts, and the winning client context is reported
//! (it travels with the download — 01-MASTER §3).

use serde::{Deserialize, Serialize};
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VideoFormat {
    pub id: String,
    pub ext: String,
    pub height: Option<u64>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub filesize: Option<u64>,
    pub tbr: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoProbe {
    pub title: String,
    pub duration: Option<f64>,
    pub extractor: String,
    pub formats: Vec<VideoFormat>,
    pub subtitles: Vec<String>,
    pub ladder_stage_used: &'static str,
}

pub const LADDER: [&str; 4] = ["anonymous", "tv_embedded", "android_vr", "cookies"];

pub struct ToolsCheck {
    pub ytdlp: Option<String>,
    pub ffmpeg: Option<String>,
}

/// Presence + versions of the external helpers (honest, measured).
pub fn tools_check() -> ToolsCheck {
    let ytdlp = run_version(&["yt-dlp", "--version"]);
    let ffmpeg = run_version(&["ffmpeg", "-version"]);
    ToolsCheck { ytdlp, ffmpeg }
}

fn run_version(argv: &[&str]) -> Option<String> {
    let out = Command::new(argv[0]).args(&argv[1..]).output().ok()?;
    let txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if txt.is_empty() {
        None
    } else {
        Some(txt.lines().next().unwrap_or("").to_string())
    }
}

/// Player-client extractor args per ladder stage (clean-room mapping of public
/// yt-dlp documented behavior — behavior spec only, no competitor code).
fn stage_args(stage: &str) -> Vec<String> {
    match stage {
        "anonymous" => vec![],
        "tv_embedded" => vec![
            "--extractor-args".into(),
            "youtube:player_client=tv_embedded".into(),
        ],
        "android_vr" => vec![
            "--extractor-args".into(),
            "youtube:player_client=android_vr".into(),
        ],
        "cookies" => vec!["--cookies-from-browser".into(), "firefox".into()],
        _ => vec![],
    }
}

/// Probe a video page via yt-dlp -J, climbing the ladder; the stage that won
/// is recorded (the context travels with the download — contract §3).
pub fn probe(url: &str, cookies_browser: Option<&str>) -> Result<VideoProbe, String> {
    let tools = tools_check();
    if tools.ytdlp.is_none() {
        return Err(
            "yt-dlp not installed on this machine — policy D4 is download-on-demand \
             (+SHA-256 against a published hash); refusing to fake a probe. \
             Install yt-dlp or wire the on-demand fetcher to proceed."
                .to_string(),
        );
    }
    let mut stages: Vec<&'static str> = LADDER.to_vec();
    if cookies_browser.is_none() {
        // cookies stage requires a browser profile; without one it is skipped
        // honestly (named), not silently "succeeding".
        stages.retain(|s| *s != "cookies");
    }
    let mut last_err = String::new();
    for stage in stages {
        let mut cmd = Command::new("yt-dlp");
        cmd.arg("-J").arg("--no-warnings").arg(url);
        for a in stage_args(stage) {
            cmd.arg(&a);
        }
        if stage == "cookies" {
            if let Some(b) = cookies_browser {
                cmd.arg("--cookies-from-browser").arg(b);
            }
        }
        let out = match cmd.output() {
            Ok(o) => o,
            Err(e) => return Err(format!("yt-dlp spawn failed: {e}")),
        };
        let stdout = String::from_utf8_lossy(&out.stdout);
        if out.status.success() && !stdout.trim().is_empty() {
            let v: serde_json::Value = serde_json::from_str(stdout.trim())
                .map_err(|e| format!("yt-dlp JSON parse failed: {e}"))?;
            if v.is_null() {
                // Known defect class: yt-dlp sometimes prints bare null (j-round).
                last_err = "yt-dlp returned JSON null instead of an object".into();
                continue;
            }
            let formats = v
                .get("formats")
                .and_then(|f| f.as_array())
                .map(|arr| {
                    arr.iter()
                        .map(|f| VideoFormat {
                            id: f
                                .get("format_id")
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .into(),
                            ext: f.get("ext").and_then(|x| x.as_str()).unwrap_or("").into(),
                            height: f.get("height").and_then(|x| x.as_u64()),
                            vcodec: f.get("vcodec").and_then(|x| x.as_str()).map(|s| s.into()),
                            acodec: f.get("acodec").and_then(|x| x.as_str()).map(|s| s.into()),
                            filesize: f
                                .get("filesize")
                                .or_else(|| f.get("filesize_approx"))
                                .and_then(|x| x.as_u64()),
                            tbr: f.get("tbr").and_then(|x| x.as_f64()),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let subs = v
                .get("subtitles")
                .and_then(|s| s.as_object())
                .map(|m| m.keys().cloned().collect())
                .unwrap_or_default();
            return Ok(VideoProbe {
                title: v.get("title").and_then(|x| x.as_str()).unwrap_or("").into(),
                duration: v.get("duration").and_then(|x| x.as_f64()),
                extractor: v
                    .get("extractor_key")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .into(),
                formats,
                subtitles: subs,
                ladder_stage_used: stage,
            });
        }
        last_err = String::from_utf8_lossy(&out.stderr)
            .lines()
            .last()
            .unwrap_or("yt-dlp failed (no stderr)")
            .chars()
            .take(200)
            .collect();
    }
    Err(format!(
        "ladder exhausted — no stage succeeded. last error: {last_err}"
    ))
}

/// Map -q best|720p|audio → format selector (public yt-dlp selector syntax).
pub fn quality_selector(q: &str) -> &'static str {
    match q {
        "720p" => "bestvideo[height<=720]+bestaudio/best[height<=720]/best",
        "audio" => "bestaudio/best",
        _ => "bestvideo+bestaudio/best",
    }
}

/// Duration formatting for the CLI output contract.
pub fn fmt_duration(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

// ---------------------------------------------------------------------------
// O-6 playlist planner — PURE (no network, no filesystem): the caller feeds
// the entry list and the existence predicate; the planner only partitions and
// reorders. Honesty law: skipped entries are RETURNED (with their dest names),
// never silently dropped — the caller can account for every input entry.
// ---------------------------------------------------------------------------

/// One playlist entry prepared for planning. `dest_file_name` is derived by
/// the caller from the yt-dlp title (dest_file_name_for_title) — the planner
/// never invents names, it only trusts what it is given.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistEntry {
    pub url: String,
    pub title: String,
    pub dest_file_name: String,
}

/// O-6: plan a playlist run — skip entries whose target file already exists
/// (skip-downloaded) and optionally reverse the remaining order. Pure: the
/// caller supplies the existence predicate; nothing is invented.
/// Returns (planned, skipped) — skipped carries the entries skipped with
/// their dest names (honest accounting).
/// Existence is consulted at most ONCE per entry, and only when
/// `skip_downloaded` is set (with the flag off no probe is needed at all —
/// counting tests pin both counts).
pub fn plan_playlist(
    entries: &[PlaylistEntry],
    exists: &dyn Fn(&str) -> bool,
    skip_downloaded: bool,
    reverse: bool,
) -> (Vec<PlaylistEntry>, Vec<PlaylistEntry>) {
    let mut planned = Vec::with_capacity(entries.len());
    let mut skipped = Vec::new();
    for e in entries {
        if skip_downloaded && exists(&e.dest_file_name) {
            skipped.push(e.clone());
        } else {
            planned.push(e.clone());
        }
    }
    if reverse {
        // Reverse flips ONLY the planned remainder — skipped entries already
        // sit on disk, their relative "order" is meaningless for scheduling.
        planned.reverse();
    }
    (planned, skipped)
}

/// dest_file_name derivation for playlist entries: the yt-dlp title sanitized
/// to a safe single-line file name. Path separators, control characters and
/// Windows-hostile characters are replaced with spaces, whitespace folds to
/// single spaces, trailing dots/spaces are dropped (Windows law), reserved
/// device names are defused, and the result is capped so a later extension
/// still fits. Empty/degenerate titles become "video" (never an empty name).
pub fn dest_file_name_for_title(title: &str) -> String {
    const MAX_STEM: usize = 120;
    let mut out = String::with_capacity(title.len().min(MAX_STEM));
    let mut last_space = false;
    for c in title.chars() {
        let mapped = match c {
            '/' | '\\' | '\0' => ' ',
            c if (c as u32) < 0x20 || c == '\u{7f}' => ' ',
            '<' | '>' | ':' | '"' | '|' | '?' | '*' => ' ',
            c => c,
        };
        let is_space = mapped == ' ' || mapped == '\t';
        if is_space && last_space {
            continue; // fold runs of whitespace into one space
        }
        out.push(if is_space { ' ' } else { mapped });
        last_space = is_space;
    }
    let mut stem: String = out.trim().to_string();
    loop {
        let trimmed = stem.trim_end_matches(['.', ' ']).to_string();
        if trimmed == stem {
            break;
        }
        stem = trimmed;
    }
    if stem.len() > MAX_STEM {
        stem = stem.chars().take(MAX_STEM).collect();
        let trimmed = stem.trim_end().to_string();
        stem = trimmed;
    }
    const RESERVED: [&str; 11] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "LPT1", "LPT2", "LPT3",
    ];
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(&stem)) {
        stem = format!("_{stem}");
    }
    if stem.is_empty() {
        stem = "video".into();
    }
    stem
}

#[allow(dead_code)]
fn unused_timeout_helper() -> Duration {
    Duration::from_secs(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_selector_mapping() {
        assert_eq!(quality_selector("best"), "bestvideo+bestaudio/best");
        assert_eq!(
            quality_selector("720p"),
            "bestvideo[height<=720]+bestaudio/best[height<=720]/best"
        );
        assert_eq!(quality_selector("audio"), "bestaudio/best");
    }

    #[test]
    fn ladder_stages_order_is_the_contract() {
        assert_eq!(
            LADDER,
            ["anonymous", "tv_embedded", "android_vr", "cookies"]
        );
    }

    #[test]
    fn duration_formatting() {
        assert_eq!(fmt_duration(98.0), "00:01:38");
        assert_eq!(fmt_duration(3725.0), "01:02:05");
    }

    // ---- O-6 playlist planner (pure) ----

    fn entry(url: &str, title: &str) -> PlaylistEntry {
        PlaylistEntry {
            url: url.to_string(),
            title: title.to_string(),
            dest_file_name: title.to_string(),
        }
    }

    #[test]
    fn planner_skips_exactly_the_existing_entries_preserving_order() {
        let entries = vec![
            entry("u1", "ep1"),
            entry("u2", "ep2"),
            entry("u3", "ep3"),
            entry("u4", "ep4"),
        ];
        let exists = |n: &str| n == "ep2" || n == "ep4";
        let (planned, skipped) = plan_playlist(&entries, &exists, true, false);
        assert_eq!(
            planned.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(),
            ["ep1", "ep3"],
            "only the missing entries stay planned, order kept"
        );
        assert_eq!(
            skipped.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(),
            ["ep2", "ep4"],
            "skipped entries are RETURNED (honest accounting) in input order"
        );
        assert_eq!(skipped[0].dest_file_name, "ep2");
    }

    #[test]
    fn planner_reverse_flips_only_the_planned_remainder() {
        let entries = vec![entry("u1", "a"), entry("u2", "b"), entry("u3", "c")];
        let exists = |n: &str| n == "a";
        let (planned, skipped) = plan_playlist(&entries, &exists, true, true);
        assert_eq!(
            planned.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(),
            ["c", "b"],
            "reverse applies to the remainder only, never the skipped"
        );
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].title, "a");
    }

    #[test]
    fn planner_skip_and_reverse_together_stay_consistent() {
        let entries = vec![
            entry("u1", "one"),
            entry("u2", "two"),
            entry("u3", "three"),
            entry("u4", "four"),
        ];
        let exists = |n: &str| n == "three";
        let (planned, skipped) = plan_playlist(&entries, &exists, true, true);
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].dest_file_name, "three");
        assert_eq!(
            planned.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(),
            ["four", "two", "one"]
        );
        // Every input entry lands in exactly one bucket — nothing vanishes.
        assert_eq!(planned.len() + skipped.len(), entries.len());
    }

    #[test]
    fn planner_empty_input_yields_two_empty_buckets() {
        let (planned, skipped) = plan_playlist(&[], &|_| true, true, true);
        assert!(planned.is_empty());
        assert!(skipped.is_empty());
    }

    #[test]
    fn planner_calls_exists_at_most_once_per_entry() {
        let entries = vec![entry("u1", "a"), entry("u2", "b"), entry("u3", "c")];
        let calls = std::cell::Cell::new(0usize);
        let exists = |n: &str| {
            calls.set(calls.get() + 1);
            n == "b"
        };
        let _ = plan_playlist(&entries, &exists, true, false);
        assert_eq!(
            calls.get(),
            entries.len(),
            "exactly one existence probe per entry (no extra I/O, no double asks)"
        );
        calls.set(0);
        let (planned, skipped) = plan_playlist(&entries, &exists, false, false);
        assert_eq!(
            calls.get(),
            0,
            "skip-downloaded off → no existence probe at all"
        );
        assert_eq!(planned.len(), 3);
        assert!(skipped.is_empty());
    }

    #[test]
    fn title_sanitizer_is_safe_and_deterministic() {
        assert_eq!(dest_file_name_for_title("My Cat Video"), "My Cat Video");
        assert_eq!(
            dest_file_name_for_title("a/b\\c:d*e?f\"g<h>i|j"),
            "a b c d e f g h i j",
            "path separators and Windows-hostile chars become spaces"
        );
        assert_eq!(
            dest_file_name_for_title("  spaced\t\nout   name  "),
            "spaced out name",
            "whitespace folds to single spaces"
        );
        assert_eq!(
            dest_file_name_for_title("trailing dots..."),
            "trailing dots"
        );
        assert_eq!(dest_file_name_for_title(""), "video");
        assert_eq!(dest_file_name_for_title("///"), "video");
        assert_eq!(
            dest_file_name_for_title("CON"),
            "_CON",
            "reserved device names are defused"
        );
        let long = "x".repeat(500);
        assert_eq!(
            dest_file_name_for_title(&long).len(),
            120,
            "stems are capped so an extension still fits"
        );
        assert_eq!(
            dest_file_name_for_title("ctrl\u{0007}char"),
            "ctrl char",
            "control characters become spaces"
        );
    }
}
