//! Tests for `afraim72-web-assets`.
//!
//! Two families:
//! 1. BYTE-IDENTITY PIN — the emitted tree must be byte-equal to the files
//!    currently shipped at `installer/bin/web/` (read from disk at test time),
//!    and the shipped dir must contain exactly the same file-name set. This is
//!    the "as if untouched" proof: it fails if anyone edits either side.
//! 2. LOGIC PARITY PORTS — each test mirrors one JS decision from the shipped
//!    `app.js` / `bridge-real.js` with concrete vectors derived from the JS
//!    source. Every test carries a `// parity: <js file>::<jsFunctionName>`
//!    comment.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::parity::*;
use crate::{
    app_js_bytes, bridge_js_bytes, emit_web, shipped_web_dir, verify_web, web_assets, APP_JS,
    BRIDGE_REAL_JS, INDEX_HTML,
};

static TMP_SEQ: AtomicUsize = AtomicUsize::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "a72webassets-{}-{}-{}",
        tag,
        std::process::id(),
        TMP_SEQ.fetch_add(1, Ordering::SeqCst)
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}
fn js_contains(bytes: &[u8], needle: &str) -> bool {
    let n = needle.as_bytes();
    bytes.windows(n.len()).any(|w| w == n)
}

const EXPECTED_NAMES: [&str; 9] = [
    "index.html",
    "p1_shell.html",
    "p2_dialogs.html",
    "p3_panels.html",
    "app.js",
    "bridge-real.js",
    "styles-core.css",
    "styles-screens.css",
    "styles-ui.css",
];

// ============================ 1. byte-identity pin ============================

#[test]
fn byte_identity_emit_matches_shipped_files() {
    // parity: (asset pin) emitted/embedded bytes == installer/bin/web bytes read at test time
    let root = temp_dir("emit");
    let dest = root.join("nested/root"); // emit_web must create directories as needed
    emit_web(&dest).expect("emit into a not-yet-existing nested dest");

    let shipped = shipped_web_dir();
    let shipped_names: BTreeSet<String> = fs::read_dir(&shipped)
        .expect("shipped web dir must exist")
        .map(|e| {
            e.expect("read dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let embedded: BTreeSet<&str> = web_assets().iter().map(|a| a.rel_path).collect();
    let embedded_owned: BTreeSet<String> = embedded.iter().copied().map(str::to_string).collect();
    assert_eq!(
        shipped_names, embedded_owned,
        "shipped dir and embedded asset set must be identical"
    );

    assert_eq!(web_assets().len(), 9);
    for asset in web_assets() {
        let shipped_bytes = fs::read(shipped.join(asset.rel_path)).expect("read shipped file");
        let emitted_bytes = fs::read(dest.join(asset.rel_path)).expect("read emitted file");
        assert_eq!(
            emitted_bytes, shipped_bytes,
            "emitted bytes differ from shipped installer file: {}",
            asset.rel_path
        );
        assert_eq!(
            asset.bytes, shipped_bytes,
            "embedded bytes differ from shipped installer file: {}",
            asset.rel_path
        );
        assert!(!asset.bytes.is_empty());
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn shipped_files_have_expected_names() {
    // parity: (asset pin) the 9 shipped WebUI file names are pinned explicitly
    let embedded: BTreeSet<&str> = web_assets().iter().map(|a| a.rel_path).collect();
    let expected: BTreeSet<&str> = EXPECTED_NAMES.into_iter().collect();
    assert_eq!(embedded, expected);
}

#[test]
fn verify_roundtrip_detects_drift_and_missing() {
    // parity: (asset pin) verify_web flags drift/missing, passes on a fresh emit
    let dest = temp_dir("verify");
    emit_web(&dest).expect("emit");
    let rows = verify_web(&dest);
    assert_eq!(rows.len(), 9);
    assert!(
        rows.iter().all(|r| r.identical && !r.missing),
        "fresh emit must verify 9/9"
    );

    // drift: overwrite one file with different bytes
    fs::write(dest.join("styles-ui.css"), b"drifted bytes").expect("corrupt");
    let rows = verify_web(&dest);
    let drifted: Vec<_> = rows
        .iter()
        .filter(|r| !r.identical)
        .map(|r| r.rel_path)
        .collect();
    assert_eq!(
        drifted,
        ["styles-ui.css"],
        "only the corrupted file must be flagged"
    );

    // missing: remove another file
    fs::remove_file(dest.join("app.js")).expect("remove");
    let rows = verify_web(&dest);
    let missing: Vec<_> = rows
        .iter()
        .filter(|r| r.missing)
        .map(|r| r.rel_path)
        .collect();
    let bad: Vec<_> = rows
        .iter()
        .filter(|r| !r.identical)
        .map(|r| r.rel_path)
        .collect();
    assert_eq!(missing, ["app.js"]);
    assert_eq!(
        bad.len(),
        2,
        "missing file must also count as not identical"
    );

    let _ = fs::remove_dir_all(&dest);
}

// ============================ 2. parity ports: formatting ============================

#[test]
fn parity_fmt_size_app() {
    // parity: app.js::fmtSize
    let gb = 1024.0 * 1024.0 * 1024.0;
    let mb = 1024.0 * 1024.0;
    let kb = 1024.0;
    assert_eq!(fmt_size_app(1.84 * gb), "1.84 GB"); // demo item 1
    assert_eq!(fmt_size_app(4.70 * gb), "4.70 GB"); // demo item 2
    assert_eq!(fmt_size_app(2.30 * gb), "2.30 GB"); // demo item 3
    assert_eq!(fmt_size_app(2.10 * gb), "2.10 GB"); // demo item 4
    assert_eq!(fmt_size_app(86.0 * mb), "86 MB"); // exact integer -> toFixed(0)
    assert_eq!(fmt_size_app(230.0 * mb), "230 MB"); // mkParts default segment size
    assert_eq!(fmt_size_app(15.2 * mb), "15.2 MB"); // demo item 7
    assert_eq!(fmt_size_app(1.5 * mb), "1.5 MB"); // fractional < 100
    assert_eq!(fmt_size_app(120.5 * mb), "121 MB"); // v >= 100 -> toFixed(0), tie -> larger
    assert_eq!(fmt_size_app(1023.0 * kb), "1023 KB");
    assert_eq!(fmt_size_app(999.0 * kb), "999 KB");
    assert_eq!(fmt_size_app(2.5 * kb), "3 KB"); // (2.5).toFixed(0) ties -> "3"
    assert_eq!(fmt_size_app(0.0), "0 KB");
}

#[test]
fn parity_fmt_size_bridge() {
    // parity: bridge-real.js::fmtSize
    let mb = 1024.0 * 1024.0;
    let kb = 1024.0;
    assert_eq!(fmt_size_bridge(86.0 * mb), "86 MB");
    assert_eq!(fmt_size_bridge(15938355.0), "15.2 MB"); // 15.2*MB floor bytes
    assert_eq!(fmt_size_bridge(999.0 * kb), "999 KB");
    assert_eq!(fmt_size_bridge(0.0), "0 KB");
    assert_eq!(fmt_size_bridge(f64::NAN), "0 KB"); // b = +b || 0 coercion
}

#[test]
fn parity_fmt_speed() {
    // parity: app.js::fmtSpeed + bridge-real.js::fmtSpeed
    let mb = 1024.0 * 1024.0;
    let kb = 1024.0;
    assert_eq!(fmt_speed_app(18.2 * mb), "18.2 MB/s"); // demo item 1
    assert_eq!(fmt_speed_app(21.4 * mb), "21.4 MB/s"); // demo item 2
    assert_eq!(fmt_speed_app(9.0 * mb), "9.0 MB/s"); // demo item 3
    assert_eq!(fmt_speed_app(mb), "1.0 MB/s");
    assert_eq!(fmt_speed_app(999.0 * kb), "999 KB/s");
    assert_eq!(fmt_speed_app(0.0), "0 KB/s");
    assert_eq!(fmt_speed_bridge(f64::NAN), "0 KB/s"); // bridge coerces NaN -> 0
}

#[test]
fn parity_fmt_eta() {
    // parity: app.js::fmtEta (+ identical bridge-real.js::fmtEta)
    assert_eq!(fmt_eta(f64::NAN), "00:00");
    assert_eq!(fmt_eta(f64::INFINITY), "00:00");
    assert_eq!(fmt_eta(0.0), "00:00");
    assert_eq!(fmt_eta(-5.0), "00:00");
    assert_eq!(fmt_eta(59.4), "00:59");
    assert_eq!(fmt_eta(59.5), "01:00"); // Math.round tie -> 60
    assert_eq!(fmt_eta(60.0), "01:00");
    assert_eq!(fmt_eta(61.0), "01:01");
    assert_eq!(fmt_eta(107.5), "01:48");
    assert_eq!(fmt_eta(3600.0), "1:00:00");
    assert_eq!(fmt_eta(3661.0), "1:01:01");
    assert_eq!(fmt_eta(7325.0), "2:02:05");
    assert_eq!(fmt_eta(45296.0), "12:34:56");
    assert_eq!(fmt_eta(86399.0), "23:59:59");
}

#[test]
fn parity_esc_html() {
    // parity: app.js::esc (+ identical bridge-real.js::esc)
    assert_eq!(esc_html("a&b<c"), "a&amp;b&lt;c");
    assert_eq!(esc_html("<img onerror=x>"), "&lt;img onerror=x>");
    assert_eq!(esc_html("&&"), "&amp;&amp;");
    assert_eq!(esc_html("plain"), "plain");
}

#[test]
fn parity_fmt_uptime() {
    // parity: bridge-real.js::paintStats (stRun rows)
    assert_eq!(fmt_uptime(-5.0), "00:00"); // Math.max(0, run)
    assert_eq!(fmt_uptime(0.0), "00:00");
    assert_eq!(fmt_uptime(59.9), "00:59");
    assert_eq!(fmt_uptime(60.0), "01:00");
    assert_eq!(fmt_uptime(3599.0), "59:59");
    assert_eq!(fmt_uptime(3600.0), "1:00:00");
    assert_eq!(fmt_uptime(7325.7), "2:02:05");
    assert_eq!(fmt_uptime(45296.0), "12:34:56");
    assert_eq!(fmt_uptime(90061.0), "25:01:01");
}

// ============================ parity ports: version / updates ============================

#[test]
fn parity_upd_newer() {
    // parity: app.js::updNewer
    assert!(upd_newer("v1.1.0", "1.0.0"));
    assert!(!upd_newer("1.0.0", "1.0.0"));
    assert!(!upd_newer("v1.2", "1.2.0")); // missing segments compare as 0
    assert!(upd_newer("v1.2.1", "1.2.0"));
    assert!(upd_newer("v2.19.0", "2.18.9"));
    assert!(!upd_newer("v7.1", "7.1")); // ffmpeg pair from UPD
    assert!(!upd_newer("", "1.0.0")); // no numeric parts in tag -> false
    assert!(upd_newer("stable@2026.11.01", "2026.10.30")); // yt-dlp pair, non [0-9.] stripped
    assert!(upd_newer("v1.0.0-beta.1", "1.0.0")); // "beta" stripped -> extra .1 wins
    assert!(!upd_newer("v01.02", "1.2")); // Number("01") === 1
    assert!(upd_newer("V2.0", "1.9.9")); // ^v/i strips uppercase V
    assert!(upd_newer("release-2.0", "1.5"));
}

#[test]
fn parity_upd_pretty() {
    // parity: app.js::UPD (pretty formatters, lines 477-479)
    assert_eq!(upd_pretty("app", "1.2.3"), Some("v1.2.3".to_string()));
    assert_eq!(
        upd_pretty("ytdlp", "2026.10.30"),
        Some("stable@2026.10.30".to_string())
    );
    assert_eq!(upd_pretty("ffmpeg", "7.1"), Some("7.1".to_string()));
    assert_eq!(upd_pretty("other", "1.0"), None);
}

// ============================ parity ports: queue/filter logic ============================

#[test]
fn parity_queue_visible() {
    // parity: app.js::queueList
    // never downloading rows
    assert!(!queue_visible("downloading", "a.mp4", "h", "queued", ""));
    // "queued" chip shows everything else (queue + recent completions)
    assert!(queue_visible(
        "paused",
        "os-img-amd64.iso",
        "mirror.example.org",
        "queued",
        ""
    ));
    assert!(queue_visible(
        "queued",
        "podcast-ep45.mp3",
        "audio.example.com",
        "queued",
        ""
    ));
    assert!(queue_visible(
        "failed",
        "clip-720p.mp4",
        "vod.example.net",
        "queued",
        ""
    ));
    assert!(queue_visible(
        "complete",
        "annual-report.pdf",
        "docs.example.com",
        "queued",
        ""
    ));
    // explicit filters
    assert!(queue_visible(
        "paused",
        "b.tar",
        "backup.example.com",
        "paused",
        ""
    ));
    assert!(!queue_visible(
        "complete",
        "annual-report.pdf",
        "docs.example.com",
        "failed",
        ""
    ));
    assert!(queue_visible(
        "complete",
        "annual-report.pdf",
        "docs.example.com",
        "complete",
        ""
    ));
    assert!(!queue_visible("queued", "x", "h", "complete", ""));
    assert!(queue_visible("paused", "x", "h", "all", "")); // unlisted filter -> true
                                                           // search matches the lowercased name+host concatenation (JS: (name+host).includes(q))
    assert!(queue_visible(
        "paused",
        "backup-2026.tar",
        "backup.example.com",
        "paused",
        "tar"
    ));
    assert!(!queue_visible(
        "paused",
        "backup-2026.tar",
        "backup.example.com",
        "paused",
        "xyz"
    ));
    // search is applied before the filter and wins
    assert!(!queue_visible(
        "complete",
        "annual-report.pdf",
        "docs.example.com",
        "complete",
        "nomatch"
    ));
    assert!(queue_visible(
        "paused",
        "Annual-Report.pdf",
        "docs.example.com",
        "all",
        "annual-report"
    ));
}

#[test]
fn parity_bulk_action_filter_and_filter_chip_count() {
    // parity: bridge-real.js::HANDLED_ACT (opAll filters, lines 877-881)
    assert!(bulk_action_filter("resume-all", "paused"));
    assert!(bulk_action_filter("resume-all", "queued"));
    assert!(bulk_action_filter("resume-all", "failed"));
    assert!(!bulk_action_filter("resume-all", "complete"));
    assert!(!bulk_action_filter("resume-all", "downloading"));
    assert!(bulk_action_filter("pause-all", "downloading"));
    assert!(!bulk_action_filter("pause-all", "paused"));
    assert!(bulk_action_filter("retry-failed", "failed"));
    assert!(!bulk_action_filter("retry-failed", "queued"));
    assert!(bulk_action_filter("del-done", "complete"));
    assert!(!bulk_action_filter("del-done", "downloading"));
    assert!(!bulk_action_filter("unknown", "complete"));

    // parity: bridge-real.js::paintCounts (filter chip counts, lines 341-348)
    let statuses = [
        "downloading",
        "queued",
        "paused",
        "failed",
        "complete",
        "queued",
    ];
    assert_eq!(filter_chip_count("paused", &statuses), 1);
    assert_eq!(filter_chip_count("failed", &statuses), 1);
    assert_eq!(filter_chip_count("complete", &statuses), 1);
    assert_eq!(filter_chip_count("all", &statuses), 6);
    assert_eq!(filter_chip_count("queued", &statuses), 3); // queued||paused
    assert_eq!(filter_chip_count("anything-else", &statuses), 3);
}

// ============================ parity ports: chips / row actions ============================

#[test]
fn parity_stat_chip_app() {
    // parity: app.js::statChip
    let gb = 1024.0 * 1024.0 * 1024.0;
    let mb = 1024.0 * 1024.0;
    assert_eq!(
        stat_chip_app("downloading", 1.23 * gb, 1.84 * gb, ""),
        (ChipTone::Acc, "Downloading".to_string())
    );
    assert_eq!(
        stat_chip_app("paused", 1.23 * gb, 1.84 * gb, ""),
        (ChipTone::Warn, "Paused 67%".to_string())
    );
    assert_eq!(
        stat_chip_app("paused", 0.95 * gb, 2.10 * gb, ""),
        (ChipTone::Warn, "Paused 45%".to_string())
    );
    assert_eq!(
        stat_chip_app("queued", 0.0, 86.0 * mb, ""),
        (ChipTone::Neutral, "Queued".to_string())
    );
    assert_eq!(
        stat_chip_app("missing", 0.0, 0.0, ""),
        (ChipTone::Bad, "Missing — files deleted".to_string())
    );
    assert_eq!(
        stat_chip_app("failed", 12.0 * mb, 49.0 * mb, "Connection reset"),
        (ChipTone::Bad, "Connection reset".to_string())
    );
    assert_eq!(
        stat_chip_app("failed", 12.0 * mb, 49.0 * mb, ""),
        (ChipTone::Bad, "Failed".to_string())
    ); // it.err || "Failed"
    assert_eq!(
        stat_chip_app("complete", 15.2 * mb, 15.2 * mb, ""),
        (ChipTone::Good, "Complete".to_string())
    );
}

#[test]
fn parity_stat_chip_bridge() {
    // parity: bridge-real.js (window.statChip override, lines 482-491)
    let gb = 1024.0 * 1024.0 * 1024.0;
    assert_eq!(
        stat_chip_bridge("paused", "paused", 1.6 * gb, 4.7 * gb, ""),
        (ChipTone::Warn, "Paused 34%".to_string())
    );
    assert_eq!(
        stat_chip_bridge("paused", "paused", 0.0, 0.0, ""),
        (ChipTone::Warn, "Paused — size unknown".to_string())
    );
    assert_eq!(
        stat_chip_bridge("fetchingmetadata", "fetchingMetadata", 0.0, 0.0, ""),
        (ChipTone::Neutral, "fetchingMetadata".to_string()) // honest raw engine state
    );
    assert_eq!(
        stat_chip_bridge("failed", "failed", 0.0, 0.0, "HTTP 403 from mirror"),
        (ChipTone::Bad, "HTTP 403 from mirror".to_string())
    );
    assert_eq!(
        stat_chip_bridge("complete", "completed", 1.0, 1.0, ""),
        (ChipTone::Good, "Complete".to_string())
    );
}

#[test]
fn parity_row_action() {
    // parity: app.js::rowAction
    assert_eq!(row_action("downloading"), ("pause", "Pause"));
    assert_eq!(row_action("paused"), ("resume", "Resume"));
    assert_eq!(row_action("queued"), ("resume", "Start"));
    assert_eq!(row_action("failed"), ("retry", "Retry"));
    assert_eq!(row_action("missing"), ("retry", "Redownload"));
    assert_eq!(row_action("complete"), ("open", "Open"));
    assert_eq!(row_action("unknown-status"), ("open", "Open")); // JS fall-through
}

// ============================ parity ports: connection map / parts ============================

#[test]
fn parity_conn_state_info_seg() {
    // parity: app.js::connState, app.js::connInfo, app.js::seg8Html
    for (frac, state, info, seg) in [
        (1.0, "done", "Completed", "on"),
        (0.44, "act", "Receiving data…", "on act"),
        (0.7, "act", "Receiving data…", "on act"),
        (0.9999, "act", "Receiving data…", "on act"),
        (0.0, "wait", "Send GET…", ""),
    ] {
        assert_eq!(conn_state(frac), state);
        assert_eq!(conn_info(frac), info);
        assert_eq!(seg_class(frac), seg);
    }
}

#[test]
fn parity_mk_fr_and_default_part_frac() {
    // parity: app.js::mkFr, app.js::mkParts (default fractions)
    let fr = mk_fr(16, 5, 0.44); // demo item 2: mkFr(16,5,.44)
    assert_eq!(fr.len(), 16);
    for (i, v) in fr.iter().enumerate() {
        let want = if i < 5 {
            1.0
        } else if i == 5 {
            0.44
        } else {
            0.0
        };
        assert_eq!(*v, want, "index {}", i);
    }
    assert_eq!(mk_fr(3, 3, 0.0), vec![1.0, 1.0, 1.0]); // i === full never hit when full >= n
    assert_eq!(mk_fr(4, 1, 0.5), vec![1.0, 0.5, 0.0, 0.0]);
    assert_eq!(default_part_frac(0), 1.0);
    assert_eq!(default_part_frac(1), 0.7);
    assert_eq!(default_part_frac(2), 0.35);
    assert_eq!(default_part_frac(3), 0.0);
    assert_eq!(default_part_frac(7), 0.0);
}

#[test]
fn parity_folder_tristate() {
    // parity: app.js::taUpdate (folder checkbox tri-state)
    assert_eq!(folder_tristate(5, 5), TriState::Checked);
    assert_eq!(folder_tristate(2, 5), TriState::Indeterminate);
    assert_eq!(folder_tristate(0, 5), TriState::Unchecked);
    assert_eq!(folder_tristate(0, 0), TriState::Unchecked); // kids.length>0 required
    assert_eq!(folder_tristate(4, 4), TriState::Checked);
}

// ============================ parity ports: filename/host derivation ============================

#[test]
fn parity_derive_start_now_name() {
    // parity: app.js "start-now" handler (filename derivation, line 805)
    assert_eq!(
        derive_start_now_name("https://rr5---sn-uajaxvhxbt2u-j5pez.googlevideo.com/videoplayback?expire=1762489200&ei=a72…&source=youtube")
            .expect("decode ok"),
        "videoplayback"
    );
    assert_eq!(
        derive_start_now_name(
            "https://cdn.example.com/videos/longest valorant game ever (actually).mp4"
        )
        .expect("decode ok"),
        "longest valorant game ever (actually).mp4"
    );
    assert_eq!(
        derive_start_now_name("https://host/path/my%20video.mp4").expect("decode ok"),
        "my video.mp4"
    );
    let long = "x".repeat(70);
    assert_eq!(
        derive_start_now_name(&format!("https://h/{}?q=1", long)).expect("decode ok"),
        "x".repeat(64)
    );
    assert_eq!(
        derive_start_now_name("https://host/path/").expect("no segment"),
        "download.bin"
    );
    assert_eq!(
        derive_start_now_name("").expect("empty url"),
        "download.bin"
    );
    assert_eq!(
        derive_start_now_name("ftp://h/file.zip").expect("decode ok"),
        "file.zip"
    ); // scheme not checked here
    assert_eq!(
        derive_start_now_name("https://h/file%2Fname.mp4").expect("decode ok"),
        "file/name.mp4"
    );
    assert!(
        derive_start_now_name("https://h/50%off.mp4").is_none(),
        "malformed % escape throws URIError in JS"
    );
}

#[test]
fn parity_derive_host_and_kind() {
    // parity: app.js "start-now" handler (host + kind derivation, lines 807-808)
    assert_eq!(
        derive_host("https://cdn.example.com/a.mp4"),
        "cdn.example.com"
    );
    assert_eq!(
        derive_host("http://mirror.example.org:8080/x.iso"),
        "mirror.example.org:8080"
    );
    assert_eq!(derive_host("https://h/"), "h");
    assert_eq!(derive_host("notaurl"), "unknown-host");
    assert_eq!(derive_host("mailto:a@b"), "unknown-host");
    assert_eq!(derive_host("https://"), "unknown-host"); // split("/")[2] is ""

    assert_eq!(derive_kind("video.mp4"), "MP4");
    assert_eq!(derive_kind("archive.tar.gz"), "GZ");
    assert_eq!(derive_kind("noext"), "NOEX"); // split(".").pop() returns the whole name
    assert_eq!(derive_kind(".profile"), "PROF");
    assert_eq!(derive_kind("a."), "BIN"); // pop() is "" -> || "bin"
    assert_eq!(derive_kind(""), "BIN");
    assert_eq!(derive_kind("setup.exe"), "EXE");
}

#[test]
fn parity_bridge_display_name_host_cls() {
    // parity: bridge-real.js::adapt (file_name/url/host/ext/cls chain, lines 171-177)
    assert_eq!(derive_display_name("", "https://h/d/a.mp4?x=1"), "a.mp4");
    assert_eq!(derive_display_name("", ""), "download.bin");
    assert_eq!(derive_display_name("", "https://h/d/"), "download.bin");
    assert_eq!(
        derive_display_name("keep.mkv", "https://h/a.mp4"),
        "keep.mkv"
    );
    assert_eq!(derive_display_name("", "https://h/a.mp4"), "a.mp4");

    assert_eq!(
        display_host("cdn.example.com", "ignored"),
        "cdn.example.com"
    );
    assert_eq!(display_host("", "D:\\Downloads"), "D:\\Downloads");
    assert_eq!(display_host("", ""), "—"); // folder || "—"

    assert_eq!(css_cls_for_name("os-img-amd64.iso"), "iso");
    assert_eq!(css_cls_for_name("stream-1080p.mp4"), ""); // MP4 is not in the cls table
    assert_eq!(css_cls_for_name("podcast-ep45.mp3"), "mp3");
    assert_eq!(css_cls_for_name("setup-builder.exe"), "exe");
    assert_eq!(css_cls_for_name("backup-2026.tar"), "tar");
    assert_eq!(css_cls_for_name("stream.m3u8"), "");
    assert_eq!(css_cls_for_name("video.HLS"), "hls");
    assert_eq!(ext_upper4("stream.m3u8"), "M3U8");
}

// ============================ parity ports: engine adaptation ============================

#[test]
fn parity_engine_state_to_status() {
    // parity: bridge-real.js::adapt (state table, lines 158-162)
    assert_eq!(engine_state_to_status("Downloading"), "downloading");
    assert_eq!(engine_state_to_status("COMPLETED"), "complete");
    assert_eq!(engine_state_to_status("probing"), "downloading");
    assert_eq!(engine_state_to_status("assembling"), "downloading");
    assert_eq!(engine_state_to_status("Paused"), "paused");
    assert_eq!(engine_state_to_status("missing"), "missing");
    assert_eq!(engine_state_to_status("failed"), "failed");
    assert_eq!(engine_state_to_status("weird"), "queued"); // || "queued" fallback
    assert_eq!(engine_state_to_status(""), "queued");
}

#[test]
fn parity_adapt_parts_and_conns() {
    // parity: bridge-real.js::adapt (seg -> parts, lines 150-157, 177)
    let segs = vec![
        RawSeg {
            start: 0.0,
            end: 99.0,
            received: 50.0,
        }, // span 100, frac 0.5
        RawSeg {
            start: 100.0,
            end: 199.0,
            received: 200.0,
        }, // clamped to 1
        RawSeg {
            start: 200.0,
            end: 299.0,
            received: 0.0,
        },
        RawSeg {
            start: 300.0,
            end: 299.0,
            received: 10.0,
        }, // span max(0, 0) = 0 -> frac 0
    ];
    let (parts, recv) = adapt_parts(&segs);
    assert_eq!(parts.len(), 4);
    assert_eq!(
        parts[0],
        Part {
            size: 100.0,
            frac: 0.5
        }
    );
    assert_eq!(
        parts[1],
        Part {
            size: 100.0,
            frac: 1.0
        }
    );
    assert_eq!(
        parts[2],
        Part {
            size: 100.0,
            frac: 0.0
        }
    );
    assert_eq!(
        parts[3],
        Part {
            size: 0.0,
            frac: 0.0
        }
    );
    assert_eq!(recv, 260.0);
    assert_eq!(active_conn_count(&parts), 1); // only the 0 < frac < 1 part

    let (nan_parts, nan_recv) = adapt_parts(&[RawSeg {
        start: 0.0,
        end: 9.0,
        received: f64::NAN,
    }]);
    assert_eq!(nan_recv, 0.0); // +s.received || 0
    assert_eq!(
        nan_parts[0],
        Part {
            size: 10.0,
            frac: 0.0
        }
    );
}

#[test]
fn parity_ring_pct_and_sample_speed() {
    // parity: bridge-real.js::ringPct
    let gb = 1024.0 * 1024.0 * 1024.0;
    assert_eq!(ring_pct(1.6 * gb, 4.7 * gb), (1.6 * gb) / (4.7 * gb));
    assert_eq!(ring_pct(2.0, 1.0), 1.0); // clamp high
    assert_eq!(ring_pct(-1.0, 100.0), 0.0); // clamp low
    assert_eq!(ring_pct(0.0, 0.0), 0.0); // size <= 0
    assert_eq!(ring_pct(5.0, -10.0), 0.0);

    // parity: bridge-real.js::adapt (speed sampling, lines 165-169)
    assert_eq!(sample_speed(false, true, 100.0, 200.0, 1.0), 0.0); // not downloading
    assert_eq!(sample_speed(true, false, 100.0, 200.0, 1.0), 0.0); // no previous sample
    assert_eq!(sample_speed(true, true, 100.0, 200.0, 0.25), 0.0); // dt > 0.25 is strict
    assert_eq!(sample_speed(true, true, 100.0, 200.0, 0.5), 200.0);
    assert_eq!(sample_speed(true, true, 100.0, 50.0, 1.0), 0.0); // Math.max(0, recv-pr)
    assert_eq!(sample_speed(true, true, 100.0, 101.0, 10.0), 0.0); // speed < 1 -> 0
    assert_eq!(sample_speed(true, true, 100.0, 1050.0, 1.0), 950.0);
}

#[test]
fn parity_paused_chip_bridge() {
    // parity: bridge-real.js::paintQueueChipsInPlace (line 310)
    let gb = 1024.0 * 1024.0 * 1024.0;
    assert_eq!(paused_chip_label_bridge(1.6 * gb, 4.7 * gb), "Paused 34%");
    assert_eq!(paused_chip_label_bridge(0.0, 0.0), "Paused — size unknown");
}

#[test]
fn parity_added_label_choice() {
    // parity: bridge-real.js::fmtAdded (decision skeleton; calendar math is browser-bound)
    assert_eq!(
        added_label(true, true, true, false, "14:02", "10/12/2026"),
        "—"
    );
    assert_eq!(
        added_label(false, false, true, false, "14:02", "10/12/2026"),
        "—"
    ); // isNaN(d)
    assert_eq!(
        added_label(false, true, true, false, "14:02", "10/12/2026"),
        "Today 14:02"
    );
    assert_eq!(
        added_label(false, true, false, true, "14:02", "10/12/2026"),
        "Yesterday"
    );
    assert_eq!(
        added_label(false, true, false, false, "14:02", "10/12/2026"),
        "10/12/2026"
    );
}

// ============================ parity ports: progress-dialog labels/colors ============================

#[test]
fn parity_pd_status_labels_and_colors() {
    // parity: app.js tick() status map + color (lines 259-263)
    assert_eq!(pd_status_label_app("downloading"), "Receiving data…");
    assert_eq!(pd_status_label_app("paused"), "Paused — resume to continue");
    assert_eq!(pd_status_label_app("complete"), "Completed — verified ✓");
    assert_eq!(pd_status_label_app("queued"), "Waiting in queue…");
    assert_eq!(
        pd_status_label_app("failed"),
        "Connection failed — retrying"
    );
    assert_eq!(pd_status_label_app("weird"), "weird"); // map[status] || status
    assert_eq!(pd_status_color_app("downloading"), "var(--accInk)");
    assert_eq!(pd_status_color_app("complete"), "var(--good)");
    assert_eq!(pd_status_color_app("failed"), "var(--bad)");
    assert_eq!(pd_status_color_app("queued"), "var(--warn)");
    assert_eq!(pd_status_color_app("paused"), "var(--warn)");

    // parity: bridge-real.js::paintProgressNow status map + suffix + color (lines 369-376)
    assert_eq!(
        pd_status_label_bridge("failed", "failed"),
        "Connection failed — see the engine error"
    );
    assert_eq!(
        pd_status_label_bridge("missing", "missing"),
        "Files deleted from disk"
    );
    assert_eq!(
        pd_status_label_bridge("downloading", "DOWNLOADING"),
        "Receiving data…"
    ); // same state, no suffix
    assert_eq!(
        pd_status_label_bridge("complete", "assembling"),
        "Completed — verified ✓ · engine: assembling"
    );
    assert_eq!(
        pd_status_label_bridge("complete", ""),
        "Completed — verified ✓"
    ); // empty engineState -> no suffix
    assert_eq!(pd_status_label_bridge("exotic", "EXOTIC"), "exotic");
    assert_eq!(pd_status_color_bridge("missing"), "var(--bad)"); // failed || missing
    assert_eq!(pd_status_color_bridge("failed"), "var(--bad)");
    assert_eq!(pd_status_color_bridge("queued"), "var(--warn)");
}

#[test]
fn parity_bg_pill_state() {
    // parity: bridge-real.js::paintMiniNow (line 417) + app.js tick() (line 272)
    assert_eq!(bg_pill_state_bridge("complete"), "completed");
    assert_eq!(
        bg_pill_state_bridge("downloading"),
        "downloading in background"
    );
    assert_eq!(bg_pill_state_bridge("failed"), "failed"); // bridge passes the raw status through
    assert_eq!(bg_pill_state_app("complete"), "completed");
    assert_eq!(bg_pill_state_app("failed"), "downloading in background"); // app has only the two labels
}

// ============================ parity ports: settings / language ============================

#[test]
fn parity_settings_subtitle() {
    // parity: app.js::switchSet (subtitle map, line 396)
    assert_eq!(
        settings_subtitle("general"),
        "General — startup, tray, clipboard"
    );
    assert_eq!(
        settings_subtitle("connection"),
        "Connection — concurrency, proxy, headers"
    );
    assert_eq!(
        settings_subtitle("downloads"),
        "Downloads — integrity, staging, disk checks"
    );
    assert_eq!(
        settings_subtitle("categories"),
        "Categories — folders and extensions"
    );
    assert_eq!(settings_subtitle("queues"), "Queues & scheduler — defaults");
    assert_eq!(
        settings_subtitle("browser"),
        "Browser integration — Connector 2.5"
    );
    assert_eq!(
        settings_subtitle("language"),
        "Language — 8 packs · live switch · RTL"
    );
    assert_eq!(
        settings_subtitle("appearance"),
        "Appearance — themes · mini-monitor · RTL"
    );
    assert_eq!(
        settings_subtitle("security"),
        "Security & tools — DPAPI · video engine"
    );
    assert_eq!(settings_subtitle("nope"), ""); // sub || ""
}

#[test]
fn parity_lang_is_rtl() {
    // parity: app.js::LANGS + applyLanguage dir decision (lines 549-573)
    assert_eq!(lang_is_rtl("ar"), Some(true)); // the only RTL pack
    for code in ["en", "fr", "es", "de", "pt", "tr", "ru"] {
        assert_eq!(lang_is_rtl(code), Some(false));
    }
    assert_eq!(lang_is_rtl("xx"), None); // if(!conf) return
}

// ============================ parity ports: URL eligibility / probes ============================

#[test]
fn parity_url_eligibility_and_probe_urls() {
    // parity: app.js::senseClipboard / setClipMonitor (/^https?:\/\//i, lines 466, 626)
    assert!(is_http_url_strict("https://example.com/f.zip"));
    assert!(is_http_url_strict("HTTP://EXAMPLE.COM"));
    // JS tests the trimmed text upstream, so leading spaces are not part of the contract here
    assert!(!is_http_url_strict(" https://x "));
    assert!(!is_http_url_strict("ftp://h/f"));
    assert!(!is_http_url_strict("magnet:?xt=urn:btih:abc"));
    assert!(!is_http_url_strict("https:/single-slash"));

    // parity: bridge-real.js::probePageLinks (/^https?:/i — loose, line 453)
    assert!(is_http_scheme_loose("https:/single-slash")); // one slash after the colon suffices
    assert!(is_http_scheme_loose("http:"));
    assert!(!is_http_scheme_loose("magnet:?x"));

    // parity: bridge-real.js::probePageLinks (URL collection, lines 451-454)
    let got = collect_probe_urls(&[
        "https://a/1",
        "http://b/2",
        "https://a/1",
        "ftp://c/3",
        "https:/single",
    ]);
    assert_eq!(got, ["https://a/1", "http://b/2", "https:/single"]); // dedup, order kept, scheme-only match kept
}

#[test]
fn parity_probe_row_num_and_title() {
    // parity: bridge-real.js::probePageLinks (row text, lines 466-467)
    assert_eq!(
        probe_row_num(Some(15938355.0), 200, 87.0),
        "15.2 MB · HTTP 200 · 87 ms"
    );
    assert_eq!(probe_row_num(None, 200, 87.0), "size ? · HTTP 200 · 87 ms");
    assert_eq!(
        probe_row_num(None, 404, 12.5),
        "size ? · HTTP 404 · 12.5 ms"
    );
    assert_eq!(
        probe_row_title(true, Some("video/mp2t")),
        "resumable · video/mp2t"
    );
    assert_eq!(probe_row_title(false, None), "no range support · type ?");
    assert_eq!(
        probe_row_title(false, Some("")),
        "no range support · type ?"
    ); // || "type ?"
}

#[test]
fn parity_suggested_filename() {
    // parity: bridge-real.js::realProbe (Content-Disposition suggestion, lines 565-573)
    assert_eq!(
        suggested_filename("attachment; filename=\"report.pdf\""),
        Some("report.pdf".to_string())
    );
    assert_eq!(
        suggested_filename("attachment; filename*=UTF-8''caf%C3%A9%20menu.pdf"),
        Some("café menu.pdf".to_string())
    );
    assert_eq!(
        suggested_filename("attachment; filename=bin.dat; size=5"),
        Some("bin.dat".to_string())
    );
    assert_eq!(
        suggested_filename("attachment; filename=100%lead.txt"),
        Some("100%lead.txt".to_string()) // decodeURIComponent throws -> raw value kept
    );
    assert_eq!(suggested_filename("attachment"), None);
    assert_eq!(suggested_filename("inline; filename=\"\""), None); // [^";]+ needs 1+ chars
    assert_eq!(
        suggested_filename("attachment; FILENAME=\"Up.TXT\""),
        Some("Up.TXT".to_string())
    ); // /i
}

// ============================ parity ports: EF2 export/import ============================

#[test]
fn parity_ef2_export_text() {
    // parity: app.js::exportList (EF2 text, line 657)
    let rows = vec![
        (
            "https://cdn.example.com/a.mp4".to_string(),
            "a.mp4".to_string(),
        ),
        (
            "http://mirror.example.org:8080/x.iso".to_string(),
            "x.iso".to_string(),
        ),
    ];
    let want = "https://cdn.example.com/a.mp4\r\nReferer: https://cdn.example.com/\r\nFilename: a.mp4\r\n"
        .to_string()
        + "\r\n"
        + "http://mirror.example.org:8080/x.iso\r\nReferer: https://mirror.example.org:8080/\r\nFilename: x.iso\r\n";
    assert_eq!(ef2_export_text(&rows), want);
    assert_eq!(
        ef2_export_entry("ftp-only", "n"),
        "ftp-only\r\nReferer: https://undefined/\r\nFilename: n\r\n"
    );
}

#[test]
fn parity_ef2_parse() {
    // parity: app.js::importList (EF2 branch, lines 675-679)
    let rows = ef2_parse("https://h1/a.mp4\r\nReferer: https://h1/\r\nFilename: file name.mp4\r\n");
    assert_eq!(
        rows,
        [("https://h1/a.mp4".to_string(), "file name.mp4".to_string())]
    );

    let rows = ef2_parse("https://h/x/y.mp4\n\n\n"); // no Filename line -> URL tail
    assert_eq!(
        rows,
        [("https://h/x/y.mp4".to_string(), "y.mp4".to_string())]
    );

    assert!(ef2_parse("ftp://h/f\nA\nB\n").is_empty()); // non-http first line skipped
    let rows = ef2_parse("HTTP://H/f\n\nFilename: X\n"); // /^https?:\/\//i is case-insensitive
    assert_eq!(rows, [("HTTP://H/f".to_string(), "X".to_string())]);
    let rows = ef2_parse("https://h/f\n\nFilename:   spaced  \n");
    assert_eq!(rows, [("https://h/f".to_string(), "spaced".to_string())]);
    let rows = ef2_parse("https://h/\n\n\n"); // empty URL tail -> "imported-file"
    assert_eq!(
        rows,
        [("https://h/".to_string(), "imported-file".to_string())]
    );
    let rows = ef2_parse("https://a/1\nr\nFilename: n1\nhttps://b/2\nr2\nFilename: n2\n");
    assert_eq!(
        rows,
        [
            ("https://a/1".to_string(), "n1".to_string()),
            ("https://b/2".to_string(), "n2".to_string())
        ]
    ); // 3-line block stride
}

// ============================ parity ports: add-flow decisions ============================

#[test]
fn parity_save_as_split_and_limit_bps() {
    // parity: bridge-real.js::addFlow (Save-As split, lines 681-686)
    let (fname, folder) = save_as_split(
        "C:\\Users\\Afraim\\Downloads\\Video\\longest valorant game ever (actually).mp4",
    );
    assert_eq!(
        fname,
        Some("longest valorant game ever (actually).mp4".to_string())
    );
    assert_eq!(
        folder,
        Some("C:\\Users\\Afraim\\Downloads\\Video".to_string())
    );
    let (fname, folder) = save_as_split("C:/Users/x/f.mp4"); // / separators, folder joined with \
    assert_eq!(fname, Some("f.mp4".to_string()));
    assert_eq!(folder, Some("C:\\Users\\x".to_string()));
    let (fname, folder) = save_as_split("f.mp4"); // no directory part
    assert_eq!(fname, Some("f.mp4".to_string()));
    assert_eq!(folder, None);
    let (fname, folder) = save_as_split("C:\\Users\\"); // trailing \ stripped, last seg becomes fileName
    assert_eq!(fname, Some("Users".to_string()));
    assert_eq!(folder, Some("C:".to_string()));
    assert_eq!(save_as_split(""), (None, None));
    assert_eq!(save_as_split("   "), (None, None));
    assert_eq!(
        save_as_split("/f.mp4"),
        (Some("f.mp4".to_string()), Some(String::new()))
    ); // JS sets folder ""

    // parity: bridge-real.js::addFlow (per-download limit, lines 692-701)
    assert_eq!(per_item_limit_bps(Some(4.0), 0.0), Some(4194304)); // Math.round(4 * MB)
    assert_eq!(per_item_limit_bps(Some(0.5), 0.0), Some(524288));
    assert_eq!(per_item_limit_bps(Some(-2.0), 0.0), None); // mb > 0 required
    assert_eq!(per_item_limit_bps(Some(f64::NAN), 0.0), None); // isNaN -> fall through
    assert_eq!(per_item_limit_bps(None, 8000.0), Some(8192000)); // kbps * 1024 fallback
    assert_eq!(per_item_limit_bps(None, 0.0), None); // UI refuses: engine rejects a zero limit
}

// ============================ parity ports: RPC surface ============================

#[test]
fn parity_rpc_envelope() {
    // parity: bridge-real.js::rpc (POST /rpc envelope, lines 113-121)
    let add_params = jobj(vec![
        ("url", jstr("https://h/f.mp4")),
        ("autoStart", JsVal::Bool(false)),
    ]);
    assert_eq!(
        rpc_request_body(1, "add", &add_params),
        "{\"id\":1,\"method\":\"add\",\"params\":{\"url\":\"https://h/f.mp4\",\"autoStart\":false}}"
    );
    assert_eq!(
        rpc_request_body(2, "pause", &jobj(vec![("id", jstr("abc-1"))])),
        "{\"id\":2,\"method\":\"pause\",\"params\":{\"id\":\"abc-1\"}}"
    );
    let probe_links = jobj(vec![(
        "urls",
        JsVal::Arr(vec![jstr("https://a"), jstr("https://b")]),
    )]);
    assert_eq!(
        rpc_request_body(3, "probeLinks", &probe_links),
        "{\"id\":3,\"method\":\"probeLinks\",\"params\":{\"urls\":[\"https://a\",\"https://b\"]}}"
    );
    assert_eq!(
        rpc_request_body(4, "state", &JsVal::Obj(vec![])),
        "{\"id\":4,\"method\":\"state\",\"params\":{}}"
    );
    // round-trip through the shipped-shape parser
    match parse_json(&rpc_request_body(
        7,
        "settingsWrite",
        &jobj(vec![("patch", JsVal::Obj(vec![]))]),
    )) {
        Some(JsVal::Obj(pairs)) => {
            assert_eq!(pairs[0].0, "id");
            assert_eq!(pairs[0].1, JsVal::Num(7.0));
            assert_eq!(pairs[1].0, "method");
            assert_eq!(pairs[1].1, JsVal::Str("settingsWrite".to_string()));
            assert_eq!(pairs[2].0, "params");
        }
        other => panic!("expected object, got {:?}", other),
    }
    assert_eq!(rpc_http_error(404), "HTTP 404 from /rpc");
}

#[test]
fn parity_rpc_reply_parsing() {
    // parity: bridge-real.js::rpc (reply decision, lines 123-126)
    let ok = rpc_parse_reply("{\"id\":1,\"result\":{\"version\":\"2.19.0\",\"items\":[]}}");
    match ok {
        Ok(Some(v)) => assert_eq!(v.get("version"), Some(&jstr("2.19.0"))),
        other => panic!("expected result object, got {:?}", other),
    }
    let err = rpc_parse_reply("{\"id\":2,\"error\":{\"code\":404,\"message\":\"no such item\"}}");
    assert_eq!(
        err,
        Err(RpcFailure::Rpc {
            code: Some(JsVal::Num(404.0)),
            message: "no such item".to_string()
        })
    );
    let err = rpc_parse_reply("{\"id\":3,\"error\":{\"code\":7}}"); // no message -> "rpc error "+code
    assert_eq!(
        err,
        Err(RpcFailure::Rpc {
            code: Some(JsVal::Num(7.0)),
            message: "rpc error 7".to_string()
        })
    );
    let err = rpc_parse_reply("{\"id\":4,\"error\":{\"message\":\"\",\"code\":\"E9\"}}"); // empty message -> fallback
    assert_eq!(
        err,
        Err(RpcFailure::Rpc {
            code: Some(jstr("E9")),
            message: "rpc error E9".to_string()
        })
    );
    let err = rpc_parse_reply("{\"id\":5,\"error\":\"boom\"}"); // non-object error -> undefined fields
    assert_eq!(
        err,
        Err(RpcFailure::Rpc {
            code: None,
            message: "rpc error undefined".to_string()
        })
    );
    // JS truthiness: `j && j.error` — a NULL error is not an error; the reply
    // resolves with j.result (undefined here)
    assert_eq!(rpc_parse_reply("{\"id\":7,\"error\":null}"), Ok(None));
    // message 0 is falsy in JS -> "rpc error "+code fallback
    let err = rpc_parse_reply("{\"id\":8,\"error\":{\"code\":5,\"message\":0}}");
    assert_eq!(
        err,
        Err(RpcFailure::Rpc {
            code: Some(JsVal::Num(5.0)),
            message: "rpc error 5".to_string()
        })
    );
    // a TRUTHY non-string message stringifies like `""+v` (new Error(42) -> "42")
    let err = rpc_parse_reply("{\"id\":9,\"error\":{\"code\":\"E1\",\"message\":42}}");
    assert_eq!(
        err,
        Err(RpcFailure::Rpc {
            code: Some(jstr("E1")),
            message: "42".to_string()
        })
    );
    assert_eq!(rpc_parse_reply("null"), Ok(None)); // j falsy -> null
    assert_eq!(rpc_parse_reply("{\"id\":6}"), Ok(None)); // no result -> undefined -> None
    assert_eq!(rpc_parse_reply("not json"), Err(RpcFailure::Json)); // r.json() rejection
}

#[test]
fn parity_rpc_method_names_pinned_to_shipped_bytes() {
    // parity: bridge-real.js (RPC surface: header lines 3-8, window.A72 lines 1125-1169, statsGet line 1757)
    let bridge = bridge_js_bytes();
    assert_eq!(RPC_METHODS.len(), 34);
    for method in RPC_METHODS {
        assert!(
            js_contains(bridge, method),
            "RPC method {} not found in shipped bridge-real.js",
            method
        );
    }
    // the transport and fallback endpoints are pinned too
    assert!(js_contains(bridge, "fetch(\"/rpc\""));
    assert!(js_contains(bridge, "\"/api/state\""));
}

#[test]
fn parity_item_action_and_ctx_maps() {
    // parity: bridge-real.js::itemAction (op map, line 652)
    assert_eq!(item_action_method("open"), "openFile");
    assert_eq!(item_action_method("openFolder"), "openFolder");
    assert_eq!(item_action_method("pause"), "pause");
    assert_eq!(item_action_method("resume"), "resume");
    assert_eq!(item_action_method("retry"), "retry");
    assert_eq!(item_action_method("list"), "list"); // map[op] || op

    // parity: bridge-real.js::CTX_ACT (row ctx-menu map, lines 922-928)
    assert_eq!(ctx_action_method("ctxOpen"), Some("open"));
    assert_eq!(ctx_action_method("ctxOpenFolder"), Some("openFolder"));
    assert_eq!(ctx_action_method("ctxRedownload"), Some("retry"));
    assert_eq!(ctx_action_method("ctxResume"), Some("resume"));
    assert_eq!(ctx_action_method("ctxStop"), Some("pause"));
    assert_eq!(ctx_action_method("ctxPeek"), None);
}

// ============================ parity ports: drops / toasts / scheduler ============================

#[test]
fn parity_drop_route() {
    // parity: bridge-real.js::handleLinkDrop (lines 1600-1607)
    assert_eq!(
        drop_route("magnet:?xt=urn:btih:ABCDEF0123456789"),
        Some(DropRoute::Magnet)
    );
    assert_eq!(drop_route("MAGNET:?xt=1"), Some(DropRoute::Magnet)); // /i
    assert_eq!(drop_route("https://x/f.zip"), Some(DropRoute::Url));
    assert_eq!(drop_route("http://x"), Some(DropRoute::Url));
    assert_eq!(drop_route("ftp://x"), None);
    assert_eq!(drop_route(""), None);
}

#[test]
fn parity_classify_toast() {
    // parity: bridge-real.js::classifyToast (lines 929-938) — vectors are the
    // shipped data-toast strings in index.html / p3_panels.html
    assert_eq!(classify_toast("This is a UI prototype 🙂"), "keep");
    assert_eq!(
        classify_toast("Drop zone active — links, .torrent and magnet files"),
        "torrent"
    );
    assert_eq!(classify_toast("Tag picker (prototype)"), "torrent"); // "Tag picker" lives in the torrent regex
    assert_eq!(classify_toast("Save-As file dialog (prototype)"), "native");
    assert_eq!(classify_toast("Opens in a new tab (prototype)"), "native");
    assert_eq!(
        classify_toast("Chrome “Save link as…” (prototype)"),
        "native"
    );
    assert_eq!(
        classify_toast("Imported community pack: italiano.zip ✓ (drop-in install)"),
        "packs"
    );
    assert_eq!(
        classify_toast("a72_it.zip downloaded — pack installed ✓"),
        "packs"
    );
    assert_eq!(classify_toast("Subtitles (prototype)"), "ytdlp");
    assert_eq!(classify_toast("Quality menu (prototype)"), "ytdlp");
    assert_eq!(
        classify_toast(
            "Queue changes are real only through the engine (queueMove) — nothing was sent"
        ),
        "engine-write"
    );
    assert_eq!(
        classify_toast("Bridge token regenerated — browsers re-pair automatically"),
        "engine-write"
    );
    assert_eq!(classify_toast("Opening Firefox Add-ons…"), "generic");
    assert_eq!(classify_toast("Extension already installed ✓"), "generic");
}

#[test]
fn parity_msg_kind() {
    // parity: bridge-real.js::msg (catalog key decision, line 62; AR/EN choice is DOM-bound)
    assert_eq!(msg_kind("torrent"), "torrent");
    assert_eq!(msg_kind("offline"), "offline");
    assert_eq!(msg_kind("engine-write"), "engine-write");
    assert_eq!(msg_kind("nonexistent"), "generic"); // MSG[key] || MSG.generic
}

#[test]
fn parity_scheduler_days_and_config() {
    // parity: bridge-real.js::schedulerDayIndices (lines 1353-1357)
    assert_eq!(scheduler_days_or_all(&[]), vec![0, 1, 2, 3, 4, 5, 6]); // no chip selected = every day
    assert_eq!(scheduler_days_or_all(&[1, 3, 5]), vec![1, 3, 5]);

    // parity: bridge-real.js::schedulerConfigFromDialog (lines 1358-1363)
    assert_eq!(
        scheduler_config(None, None, &[]).to_json(),
        "{\"windows\":[{\"start_hm\":\"23:00\",\"end_hm\":\"07:30\",\"days\":[0,1,2,3,4,5,6],\"speed_limit_kbps\":0}]}"
    );
    assert_eq!(
        scheduler_config(Some("22:00"), Some(""), &[0]).to_json(), // empty value is falsy in JS -> default end
        "{\"windows\":[{\"start_hm\":\"22:00\",\"end_hm\":\"07:30\",\"days\":[0],\"speed_limit_kbps\":0}]}"
    );
}

// ============================ parity ports: cadence constants ============================

#[test]
fn cadence_constants_match_shipped_bytes() {
    // parity: app.js / bridge-real.js polling cadence constants — each value is
    // pinned to the exact literal in the shipped bytes so drift fails loudly.
    let app = app_js_bytes();
    let bridge = bridge_js_bytes();
    // app.js
    assert!(js_contains(app, "setInterval(tick, 800)"));
    assert!(js_contains(app, "const HIST_MAX = 120"));
    assert!(js_contains(app, "slice(-60)"));
    assert!(js_contains(app, "2*Math.PI*26"));
    assert!(js_contains(app, "2*Math.PI*59"));
    assert!(js_contains(app, "81.7*(1-pct1)"));
    assert!(js_contains(app, "of 64"));
    assert!(js_contains(app, "i*45"));
    assert!(js_contains(app, "25*MB"));
    assert!(js_contains(app, "0.64*SIM_SCALE"));
    assert!(js_contains(app, "0.22 : 1"));
    assert!(js_contains(app, "}, 1400);"));
    assert!(js_contains(app, "}, 3200);"));
    assert!(js_contains(app, "t.remove(),300)"));
    // bridge-real.js
    assert!(js_contains(bridge, "POLL_MS = 800"));
    assert!(js_contains(bridge, "HIST_MAX = 120"));
    assert!(js_contains(bridge, "slice(-60)"));
    assert!(js_contains(bridge, "2*Math.PI*26"));
    assert!(js_contains(bridge, "2*Math.PI*59"));
    assert!(js_contains(bridge, "dt>0.25"));
    assert!(js_contains(bridge, "speed<1"));
    assert!(js_contains(bridge, "}, 4200);"));
    assert!(js_contains(bridge, "}, 300);"));
    assert!(js_contains(bridge, "}, 2000);"));
    // the Rust constants carry the same values
    use crate::parity::parity_cadence as c;
    assert_eq!(c::TICK_INTERVAL_MS, 800);
    assert_eq!(c::STATE_POLL_MS, 800);
    assert_eq!(c::HIST_MAX, 120);
    assert_eq!(c::GRAPH_WINDOW, 60);
    assert_eq!(c::PROBE_RESULT_DELAY_MS, 1400);
    assert_eq!(c::TOAST_LIFETIME_MS, 3200);
    assert_eq!(c::TOAST_OUT_MS, 300);
    assert_eq!(c::BRIDGE_TOAST_LIFETIME_MS, 4200);
    assert_eq!(c::BRIDGE_TOAST_OUT_MS, 300);
    assert_eq!(c::STATS_POLL_MS, 2000);
    assert_eq!(c::SPEED_CALC_MIN_DT_S, 0.25);
    assert_eq!(c::SPEED_FLOOR_BPS, 1.0);
    assert_eq!(c::DEMO_SPEED_CAP_MBPS, 25.0);
    assert_eq!(c::SIM_SCALE_SHOT, 0.22);
    assert_eq!(c::DONE_RATE_FACTOR, 0.64);
    assert_eq!(c::RING_RADIUS, 26.0);
    assert_eq!(c::PD_RING_RADIUS, 59.0);
    assert_eq!(c::MINIMON_RING_VAL, 81.7);
    assert_eq!(c::PD_CONNS_MAX, 64);
    assert_eq!(c::CONN_ROW_STAGGER_MS, 45);
}

// ==================== 3. truth law (505cc4a, ported to r10) ====================

/// Four places where the shipped kit said something nothing had measured. The fixes are
/// text, so the pin is text: each assertion below fails on the pre-fix kit.
#[test]
fn truth_law_the_kit_invents_no_version_no_url_and_no_cause() {
    let index = String::from_utf8_lossy(INDEX_HTML).into_owned();
    let bridge = String::from_utf8_lossy(BRIDGE_REAL_JS).into_owned();
    let app = String::from_utf8_lossy(APP_JS).into_owned();

    // T1 — the window title is the product's name, not a prototype label.
    assert!(
        index.contains("<title>AFRAIM72 Download Manager</title>"),
        "index.html:6 must carry the product title"
    );
    assert!(
        !index.contains("<title>AFRAIM72 Download Manager — UI Prototype</title>"),
        "the taskbar title still calls the product a UI prototype"
    );

    // T5 — the heading inside the page says the product's name too; the title alone was
    // the taskbar, this is the one a user reads on the screen.
    assert!(
        index.contains("<h1>AFRAIM72 Download Manager</h1>"),
        "the page heading must name the product"
    );
    assert!(
        !index.contains("<h1>AFRAIM72 · UI Prototype</h1>"),
        "the page heading still calls the product a UI prototype"
    );

    // T2 — the export carries the engine's version, and an empty string when there is none.
    assert!(
        bridge.contains("version:version"),
        "bridge-real.js must write the engine's version into the export"
    );
    assert!(
        !bridge.contains("version||\"1.0.0\""),
        "the export still falls back to an invented 1.0.0"
    );

    // T3 — the kit's dead exportList (fake https://host/name urls) is gone from both copies.
    for (name, src) in [("index.html", &index), ("app.js", &app)] {
        assert!(
            !src.contains("function exportList"),
            "{name} still defines the kit exportList that fabricates https://host/name urls"
        );
        assert!(
            !src.contains("\"https://\"+it.host+\"/\"+it.name"),
            "{name} still builds a url from the host and name fields"
        );
    }

    // T4 — the badge names the state; the engine does not report who removed the file.
    for (name, src) in [
        ("index.html", &index),
        ("app.js", &app),
        ("bridge-real.js", &bridge),
    ] {
        assert!(
            src.contains("Missing — file not on disk"),
            "{name} must name the state"
        );
        assert!(
            !src.contains("Missing — files deleted"),
            "{name} still asserts a cause the engine never reported"
        );
    }
}
