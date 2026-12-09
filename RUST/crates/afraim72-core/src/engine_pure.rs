//! Ported from EnginePure.cs — pure helpers shared by engine and UI.

pub const VIDEO_EXTS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "webm", "m4v", "flv", "ts", "m3u8", "mp3", "m4a", "flac", "wav",
    "ogg", "opus", "aac",
];

pub fn fmt_size(bytes: i64) -> String {
    let b = bytes.max(0) as f64;
    for (unit, div) in [
        ("TB", 1_099_511_627_776.0),
        ("GB", 1_073_741_824.0),
        ("MB", 1_048_576.0),
        ("KB", 1024.0),
    ] {
        if b >= div {
            return format!("{:.1} {}", b / div, unit);
        }
    }
    format!("{b:.0} B")
}

pub fn fmt_speed(bps: u64) -> String {
    if bps == 0 {
        return "0 B/s".into();
    }
    format!("{}/s", fmt_size(bps as i64))
}

pub fn eta_seconds(received: i64, total: i64, speed_bps: u64) -> Option<u64> {
    if total <= 0 || received < 0 || speed_bps == 0 || received >= total {
        return None;
    }
    Some(((total - received) as f64 / speed_bps as f64).ceil() as u64)
}

/// "bytes 100-199/12345" -> (100, 199, 12345)
pub fn parse_content_range(v: &str) -> Option<(i64, i64, i64)> {
    let body = v.strip_prefix("bytes")?.trim();
    let (range, total) = body.split_once('/')?;
    let (s, e) = range.split_once('-')?;
    Some((
        s.trim().parse().ok()?,
        e.trim().parse().ok()?,
        total.trim().parse().ok()?,
    ))
}

/// Never overwrites: appends (1), (2) ... when the target exists.
pub fn next_free_name(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let stem_ext = |n: &str| -> (String, String) {
        match n.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s.to_string(), e.to_string()),
            _ => (n.to_string(), String::new()),
        }
    };
    let mut candidate = dir.join(name);
    let mut i = 1u32;
    while candidate.exists() {
        let (stem, ext) = stem_ext(name);
        let next = if ext.is_empty() {
            format!("{stem} ({i})")
        } else {
            format!("{stem} ({i}).{ext}")
        };
        candidate = dir.join(next);
        i += 1;
    }
    candidate
}

pub fn file_kind_for(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if VIDEO_EXTS.contains(&ext.as_str()) {
        "video"
    } else {
        "file"
    }
}

/// R5-TR-C (item 13 — loss_report): the REAL missing byte windows of one item's
/// segments. Rules (truth law):
/// - a `done` segment is never missing anything;
/// - an incomplete bounded segment reports the exact window
///   `(start + received, end)` — inclusive, matching the planner's convention;
/// - an open-ended segment (`end <= 0`, the planner's `(0,0)` shape) has NO known
///   window — it is skipped here and the caller must declare `openEnded: true`
///   instead of inventing a total;
/// - an empty segment list reports nothing (honest zeros, not guesses).
pub fn missing_ranges(seg: &[crate::models::SegmentState]) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    for s in seg {
        if s.done || s.end <= 0 {
            continue;
        }
        let have = s.received.max(0);
        if have < s.span() {
            out.push((s.start + have, s.end));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_speeds_format_honestly() {
        assert_eq!(fmt_size(0), "0 B");
        assert_eq!(fmt_size(1024), "1.0 KB");
        assert_eq!(fmt_size(1_048_576), "1.0 MB");
        assert_eq!(fmt_speed(0), "0 B/s");
        assert!(fmt_speed(2048).ends_with("2.0 KB/s"));
    }

    #[test]
    fn eta_is_none_for_unknown_total_or_zero_speed() {
        assert_eq!(eta_seconds(10, -1, 100), None);
        assert_eq!(eta_seconds(10, 100, 0), None);
        assert_eq!(eta_seconds(100, 100, 100), None);
        assert_eq!(eta_seconds(0, 100, 10), Some(10));
    }

    #[test]
    fn content_range_parses() {
        assert_eq!(
            parse_content_range("bytes 100-199/12345"),
            Some((100, 199, 12345))
        );
        assert_eq!(parse_content_range("items 1-2/3"), None);
    }

    #[test]
    fn next_free_name_never_collides() {
        let d = std::env::temp_dir().join(format!("a72-pure-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.bin"), b"x").unwrap();
        assert_eq!(next_free_name(&d, "a.bin"), d.join("a (1).bin"));
        assert_eq!(next_free_name(&d, "b"), d.join("b"));
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn video_kinds_map_by_extension() {
        assert_eq!(file_kind_for("x.mp4"), "video");
        assert_eq!(file_kind_for("x.bin"), "file");
    }

    #[test]
    fn missing_ranges_reports_only_incomplete_segments_exact_byte_windows() {
        use crate::models::SegmentState;
        // crafted partial item: seg0 done, seg1 half received, seg2 untouched
        let mut s0 = SegmentState::new(0, 0, 99);
        s0.received = 100;
        s0.done = true;
        let mut s1 = SegmentState::new(1, 100, 199);
        s1.received = 40;
        let s2 = SegmentState::new(2, 200, 299);
        let ranges = missing_ranges(&[s0, s1, s2]);
        // done → nothing; s1 missing exactly [140..199]; s2 missing [200..299]
        assert_eq!(ranges, vec![(140, 199), (200, 299)]);
        // a fully-received-but-not-flagged segment is NOT missing (received == span)
        let mut full = SegmentState::new(0, 0, 99);
        full.received = 100;
        assert!(missing_ranges(&[full]).is_empty());
        // honest zeros for an empty segment list
        assert!(missing_ranges(&[]).is_empty());
    }

    #[test]
    fn open_ended_items_declare_themselves_without_inventing_totals() {
        use crate::models::SegmentState;
        // the planner's open-ended shape is ONE segment (0,0): no known window, so
        // missing_ranges must not fabricate one — the caller declares openEnded
        let mut open = SegmentState::new(0, 0, 0);
        open.received = 4096;
        assert!(missing_ranges(&[open]).is_empty());
    }
}
