//! R7-9 (S-23, comparison row 68): video thumbnails + computed metadata from the
//! LOCAL file — FFmpeg-on-demand (owner D4), honest without the binary, and capped
//! on disk (count + total bytes, oldest evicted first).
//!
//! Truth law: the metadata (width/height/duration) is measured from the ACTUAL file
//! via ffprobe — never copied from the add's URL or invented. A refused thumbnail
//! writes nothing.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::download_engine::DownloadEngine;

/// Disk caps (the order's "cap حجم/عدد"): at most 50 thumbnails and 20 MB total
/// under <data_dir>/thumbnails — the OLDEST (mtime) are evicted when a cap bites.
pub const THUMBS_CAP_COUNT: usize = 50;
pub const THUMBS_CAP_TOTAL_BYTES: u64 = 20 * 1024 * 1024;

fn thumbnails_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("thumbnails")
}

/// Enforces both caps on a thumbnails dir; returns (files, total bytes) AFTER pruning.
/// Deletion order: oldest mtime first. A file that cannot be stat-ed is treated as
/// oldest (fail-safe eviction), never as exempt.
pub fn prune_thumbnails_with_caps(dir: &Path, cap_count: usize, cap_bytes: u64) -> (usize, u64) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut entries: Vec<(PathBuf, u64, std::time::SystemTime)> = rd
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file())
        .map(|e| {
            let meta = e.metadata().ok();
            let bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let mtime = meta
                .and_then(|m| m.modified().ok())
                .unwrap_or(std::time::UNIX_EPOCH);
            (e.path(), bytes, mtime)
        })
        .collect();
    // oldest first (a non-stat-able entry sorts as the epoch → evicted first)
    entries.sort_by_key(|(_, _, t)| *t);
    let total_all: u64 = entries.iter().map(|(_, b, _)| *b).sum();
    let mut total = total_all;
    let mut evict_from = 0usize; // prefix of `entries` already evicted
                                 // byte cap: evict oldest until the total fits (or the last file is gone)
    while total > cap_bytes && evict_from < entries.len() {
        let (p, b, _) = &entries[evict_from];
        let _ = std::fs::remove_file(p);
        total = total.saturating_sub(*b);
        evict_from += 1;
    }
    // count cap: evict further oldest entries beyond the cap
    while entries.len() - evict_from > cap_count && evict_from < entries.len() {
        let (p, b, _) = &entries[evict_from];
        let _ = std::fs::remove_file(p);
        total = total.saturating_sub(*b);
        evict_from += 1;
    }
    (entries.len() - evict_from, total)
}

struct LocalMeta {
    width: Option<u32>,
    height: Option<u32>,
    duration_secs: Option<f64>,
}

/// ffprobe on the ACTUAL file — the only honest metadata source.
fn probe_local(ffprobe: &str, file: &Path) -> Result<LocalMeta, String> {
    let out = crate::process_runner::run(
        ffprobe,
        &[
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            file.to_string_lossy().as_ref(),
        ],
        15_000,
        None,
    )?;
    if out.code != 0 {
        return Err(format!(
            "ffprobe exited {}: {}",
            out.code,
            out.stderr.lines().next().unwrap_or("")
        ));
    }
    let v: serde_json::Value =
        serde_json::from_str(&out.stdout).map_err(|e| format!("ffprobe output unreadable: {e}"))?;
    let video = v
        .get("streams")
        .and_then(|s| s.as_array())
        .and_then(|arr| {
            arr.iter()
                .find(|s| s.get("codec_type").and_then(|x| x.as_str()) == Some("video"))
        })
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    Ok(LocalMeta {
        width: video
            .get("width")
            .and_then(|x| x.as_u64())
            .map(|x| x as u32),
        height: video
            .get("height")
            .and_then(|x| x.as_u64())
            .map(|x| x as u32),
        duration_secs: v
            .get("format")
            .and_then(|f| f.get("duration"))
            .and_then(|d| d.as_str())
            .and_then(|d| d.parse::<f64>().ok()),
    })
}

/// The `thumbnailGet` arm: generates ONE JPEG thumbnail from the item's local video
/// file (a seek of 1s inside it, clamped to the measured duration), computes the
/// metadata from the file itself, enforces the disk caps, and answers AFTER the file
/// is on disk. Every refusal is named; nothing partial is left.
pub fn generate_for_item(
    engine: &Arc<Mutex<DownloadEngine>>,
    id: uuid::Uuid,
) -> Result<serde_json::Value, String> {
    let (item_file, folder, data_dir, ffmpeg_cfg) = {
        let e = engine.lock().unwrap();
        let it = e
            .store
            .find(id)
            .ok_or_else(|| format!("unknown item {id}"))?;
        (
            if it.folder.trim().is_empty() {
                e.data_dir.join(&it.file_name)
            } else {
                PathBuf::from(it.folder.trim()).join(&it.file_name)
            },
            it.folder.clone(),
            e.data_dir.clone(),
            e.settings.ffmpeg_path.clone(),
        )
    };
    let _ = folder;
    if !item_file.is_file() {
        return Err(format!(
            "the item's local file {} is not on disk yet — a thumbnail needs started bytes",
            item_file.display()
        ));
    }
    // the binary, measured like the product measures it (settings → managed → PATH)
    let st = crate::tools_install::detect_tool("ffmpeg", &ffmpeg_cfg, &data_dir);
    if !st.available {
        // The detector's own reason already says "ffmpeg is not installed in this
        // environment (...)" — wrapping it said the same thing twice and then a third time
        // inside its own parenthesis. This text lands in the window, so it reads as one
        // sentence: what is wrong, where it looked, and the fix.
        let reason = st
            .reason
            .unwrap_or_else(|| "ffmpeg was not found on PATH".to_string());
        return Err(format!(
            "{reason}; install it (D4 on-demand is available via ytDlpInstall) or set its path in settings — no thumbnail element is shown"
        ));
    }
    let ffmpeg = st
        .path
        .ok_or_else(|| "ffmpeg path vanished mid-call".to_string())?;
    let ffprobe = {
        // ffprobe sits next to ffmpeg in every real distribution; the managed dir
        // holds both when installed there. PATH lookup otherwise.
        let sibling = ffmpeg.trim_end_matches(".exe");
        let cand = format!(
            "{sibling}-probe{}",
            if ffmpeg.ends_with(".exe") { ".exe" } else { "" }
        );
        if Path::new(&cand).is_file() {
            cand
        } else if cfg!(windows) {
            "ffprobe.exe".to_string()
        } else {
            "ffprobe".to_string()
        }
    };

    let dir = thumbnails_dir(&data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("thumbnails dir: {e}"))?;
    let out = dir.join(format!("{id}.jpg"));

    // metadata first: the seek must clamp INSIDE the real duration (truth law)
    let meta = probe_local(&ffprobe, &item_file)?;
    let seek = meta
        .duration_secs
        .map(|d| (d * 0.25).clamp(0.0, 2.0))
        .unwrap_or(1.0);

    let gen = crate::process_runner::run(
        &ffmpeg,
        &[
            "-y",
            "-ss",
            &format!("{seek}"),
            "-i",
            item_file.to_string_lossy().as_ref(),
            "-frames:v",
            "1",
            "-vf",
            "scale=320:-2",
            "-q:v",
            "5",
            out.to_string_lossy().as_ref(),
        ],
        30_000,
        None,
    )?;
    if gen.code != 0 || !out.is_file() {
        // honest failure: the ffmpeg stderr line carries the real reason
        let reason = gen.stderr.lines().next().unwrap_or("").trim().to_string();
        let _ = std::fs::remove_file(&out);
        return Err(format!("thumbnail generation failed: {reason}"));
    }
    let bytes = std::fs::metadata(&out)
        .map_err(|e| format!("thumb stat: {e}"))?
        .len();
    if bytes == 0 {
        let _ = std::fs::remove_file(&out);
        return Err("thumbnail generation produced an empty file".into());
    }
    // the disk caps, enforced on every generation (oldest evicted first)
    let (_files, _total) =
        prune_thumbnails_with_caps(&dir, THUMBS_CAP_COUNT, THUMBS_CAP_TOTAL_BYTES);
    Ok(serde_json::json!({
        "ok": true,
        "path": out.to_string_lossy(),
        "bytes": bytes,
        "metadata": {
            "width": meta.width,
            "height": meta.height,
            "durationSecs": meta.duration_secs,
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_returns_zero_for_a_missing_dir() {
        let (files, total) =
            prune_thumbnails_with_caps(Path::new("/nonexistent-a72-thumb"), 10, 100);
        assert_eq!(files, 0);
        assert_eq!(total, 0);
    }
}
