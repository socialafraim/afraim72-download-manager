//! Where a video download lands, and which part of it is kept.
//!
//! The save dialog asks two questions before a video starts: the file it should become, and
//! the from-to range to keep. Both are answered here, in pure code with nothing but `std`, so
//! the rules can be tested without Windows, yt-dlp or a live probe.

use std::path::PathBuf;

/// The from-to pair as yt-dlp writes a section: `HH:MM:SS`, with a fractional part only when
/// the seconds are not whole. Seconds in, the strings the cut is made with out.
pub fn trim_bounds(from: f64, to: f64, duration: Option<f64>) -> Result<(String, String), String> {
    if !from.is_finite() || !to.is_finite() {
        return Err("the trim range must be a pair of real seconds".to_string());
    }
    if from < 0.0 {
        return Err(format!(
            "the trim cannot start before the video does ({from})"
        ));
    }
    if to <= from {
        return Err(format!(
            "the trim must end after it starts (start {from}, end {to})"
        ));
    }
    if let Some(d) = duration {
        // A duration the probe did not know arrives as 0 or absent, never as a bound to
        // enforce: only a real length can refuse a range that runs past it.
        if d > 0.0 && to > d {
            return Err(format!(
                "the trim ends past the end of the video (end {to}, video {d})"
            ));
        }
    }
    Ok((hhmmss(from), hhmmss(to)))
}

/// `93.5` → `00:01:33.5`, `120.0` → `00:02:00`.
pub fn hhmmss(secs: f64) -> String {
    let whole = secs.trunc();
    let frac = secs - whole;
    let total = whole as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if frac > 0.0 {
        let mut f = format!("{frac:.3}");
        while f.ends_with('0') {
            f.pop();
        }
        format!("{h:02}:{m:02}:{s:02}{}", f.trim_start_matches('0'))
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}

/// The Save As path split into the folder yt-dlp writes into and the name it should use.
///
/// The extension is the downloader's business (`%(ext)s`), so it is stripped from the name:
/// what the dialog's Save As field carries is a file the user recognises, and the real
/// container is decided by the format that was picked.
pub fn output_target(path: &str) -> Result<(PathBuf, String), String> {
    let t = path.trim();
    if t.is_empty() {
        return Err("the save path is empty".to_string());
    }
    let p = PathBuf::from(t);
    let Some(name) = p.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return Err(format!("{t:?} names a folder, not a file"));
    };
    let Some(parent) = p.parent().filter(|d| !d.as_os_str().is_empty()) else {
        return Err(format!("{t:?} has no folder to save into"));
    };
    let stem = match name.rsplit_once('.') {
        Some((stem, _ext)) if !stem.trim().is_empty() => stem.to_string(),
        _ => name,
    };
    let stem = stem.trim();
    if stem.is_empty() {
        return Err(format!("{t:?} has no file name"));
    }
    Ok((parent.to_path_buf(), stem.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_inside_the_video_is_accepted() {
        assert_eq!(
            trim_bounds(30.0, 130.0, Some(600.0)).unwrap(),
            ("00:00:30".to_string(), "00:02:10".to_string())
        );
    }

    #[test]
    fn a_start_before_zero_is_refused_by_name() {
        let e = trim_bounds(-1.0, 10.0, Some(600.0)).unwrap_err();
        assert!(e.contains("before the video"), "{e}");
    }

    #[test]
    fn an_end_that_does_not_follow_its_start_is_refused() {
        for (from, to) in [(10.0, 10.0), (10.0, 5.0)] {
            let e = trim_bounds(from, to, Some(600.0)).unwrap_err();
            assert!(e.contains("end after it starts"), "{e}");
        }
    }

    #[test]
    fn an_end_past_the_video_is_refused_only_when_the_length_is_known() {
        let e = trim_bounds(10.0, 700.0, Some(600.0)).unwrap_err();
        assert!(e.contains("past the end"), "{e}");
        // an unknown length (0 or absent) is not a bound: the range stands
        assert!(trim_bounds(10.0, 700.0, None).is_ok());
        assert!(trim_bounds(10.0, 700.0, Some(0.0)).is_ok());
    }

    #[test]
    fn fractional_seconds_keep_their_fraction_and_whole_ones_do_not() {
        assert_eq!(hhmmss(93.5), "00:01:33.5");
        assert_eq!(hhmmss(120.0), "00:02:00");
        assert_eq!(hhmmss(0.0), "00:00:00");
        assert_eq!(hhmmss(3725.25), "01:02:05.25");
    }

    #[test]
    fn a_save_path_becomes_a_folder_and_a_name() {
        let (dir, name) = output_target("/downloads/Lecture Series Ep12.mp4").unwrap();
        assert_eq!(dir, PathBuf::from("/downloads"));
        assert_eq!(
            name, "Lecture Series Ep12",
            "the extension is the downloader's"
        );
        let (dir, name) = output_target("/downloads/nested/clip").unwrap();
        assert_eq!(dir, PathBuf::from("/downloads/nested"));
        assert_eq!(name, "clip");
    }

    #[test]
    fn a_path_that_names_no_file_or_no_folder_is_refused() {
        assert!(output_target("").unwrap_err().contains("empty"));
        assert!(output_target("   ").unwrap_err().contains("empty"));
        assert!(output_target("/")
            .unwrap_err()
            .contains("folder, not a file"));
        assert!(output_target("clip.mp4").unwrap_err().contains("no folder"));
    }
}
