//! The demo binary: the real view code and the real text layer, a fixture engine.
//!
//! # The harness's own variables, in one place
//!
//! Every AFRAIM72_* variable below exists for the side-by-side pair (see the harness that
//! drives it) and none of them is read unless it is set, so the shipped binary ignores all
//! of them.
//!
//! - `AFRAIM72_WINDOW` - `WxH`, the window size the pair is composed at (1200x923).
//! - `AFRAIM72_UI_LANG` - the interface language for the run, `en` or `ar`.
//! - `AFRAIM72_LANG_DIR` - the catalogue directory, so the demo reads the same packs.
//! - `AFRAIM72_DATA_DIR` - where the fixture keeps its own files.
//! - `AFRAIM72_SCENE=1` - the reference's sample values in the dialogs, so a pair is one
//!   picture rather than two.
//! - `AFRAIM72_DIALOG` - which dialog opens on the first frame: 1 URL, 2 torrent,
//!   3 torrent content, 5 video info, 6 grabber, 7 no space, 8 changed, 9 progress,
//!   10 settings, 11 scheduler.
//! - `AFRAIM72_PD_TAB` / `AFRAIM72_SET_PAGE` - which tab of the progress dialog or which
//!   settings page opens with it.
//! - `AFRAIM72_MINI=1` - the mini monitor's own sample rate history.
//! - `AFRAIM72_CTX` - `x,y[,confirm]`: opens the row context menu on the first item at that
//!   point in the frame, its Remove ask when the third field is `confirm`, or its queue list
//!   when it is `queue`. The page places
//!   its menu from the app rect, which the crop does not start at, so the position belongs to
//!   the harness and not to the interface.

#[path = "../../../afraim72-core/src/i18n/mod.rs"]
pub mod i18n;

pub mod paths {
    pub fn data_dir() -> std::path::PathBuf {
        std::env::var("AFRAIM72_DATA_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::path::PathBuf::from("/tmp/data"))
    }
}

#[path = "../../src/view.rs"]
mod view;

use std::path::Path;

struct Fixture;

impl view::Source for Fixture {
    fn version(&self) -> String {
        "0.1.0".to_string()
    }

    fn items(&self) -> Vec<view::Item> {
        if std::env::var("AFRAIM72_MINI").is_ok() {
            // 18.2 MB/s with 67% done and 01:42 left (102.4 s of payload absorbs the f32 rounding): the arithmetic is the engine's
            // (size - done) / rate, so the size is derived from the two figures shown.
            let rate = 19_084_083f64;
            let size = (102.4 * rate / 0.33).round() as i64;
            return vec![view::Item {
                id: "1".into(),
                name: "documents_0.bin".into(),
                host: "cdn.example.com".into(),
                url: "https://cdn.example.com/media/documents_0.bin".into(),
                size,
                state: "Downloading".into(),
                progress: 0.67,
                speed_bps: 19_084_083,
                parts: 8,
                // The reference's own demo row: five parts done, one transferring, two waiting.
                seg_frac: vec![1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 0.0, 0.0],
                seg_bytes: seg_bytes(size, &[1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 0.0, 0.0]),
                resumable: true,
                queue: "Main".into(),
                folder: "D:\\Downloads".into(),
                limit_bps: 0,
            }];
        }
        vec![
            view::Item {
                id: "3".into(),
                name: "documents_0.bin".into(),
                host: "cdn.example.com".into(),
                url: "https://cdn.example.com/media/documents_0.bin".into(),
                size: 104857600,
                state: "Downloading".into(),
                progress: 0.1,
                speed_bps: 0,
                parts: 1,
                seg_frac: vec![0.1],
                seg_bytes: seg_bytes(104857600, &[0.1]),
                resumable: true,
                queue: "Main".into(),
                folder: "D:\\Downloads".into(),
                limit_bps: 0,
            },
            view::Item {
                id: "2".into(),
                name: "music_1.bin".into(),
                host: "cdn.example.com".into(),
                url: "https://cdn.example.com/media/music_1.bin".into(),
                size: 104857600,
                state: "Downloading".into(),
                progress: 0.1,
                speed_bps: 0,
                parts: 1,
                seg_frac: vec![0.1],
                seg_bytes: seg_bytes(104857600, &[0.1]),
                resumable: true,
                queue: "Main".into(),
                folder: "D:\\Downloads".into(),
                limit_bps: 0,
            },
            view::Item {
                id: "1".into(),
                name: "video_2.bin".into(),
                host: "cdn.example.com".into(),
                url: "https://cdn.example.com/media/video_2.bin".into(),
                size: 104857600,
                state: "Downloading".into(),
                progress: 0.1,
                speed_bps: 0,
                parts: 1,
                seg_frac: vec![0.1],
                seg_bytes: seg_bytes(104857600, &[0.1]),
                resumable: true,
                queue: "Main".into(),
                folder: "D:\\Downloads".into(),
                limit_bps: 0,
            },
            view::Item {
                id: "5".into(),
                name: "unspecified_3.bin".into(),
                host: "cdn.example.com".into(),
                url: "https://cdn.example.com/media/unspecified_3.bin".into(),
                size: 104857600,
                state: "Downloading".into(),
                progress: 0.1,
                speed_bps: 0,
                parts: 1,
                seg_frac: vec![0.1],
                seg_bytes: seg_bytes(104857600, &[0.1]),
                resumable: true,
                queue: "Main".into(),
                folder: "D:\\Downloads".into(),
                limit_bps: 0,
            },
            view::Item {
                id: "4".into(),
                name: "fixture.bin".into(),
                host: "—".into(),
                url: "https://cdn.example.com/media/fixture.bin".into(),
                size: 33554432,
                state: "Downloading".into(),
                progress: 0.5,
                speed_bps: 0,
                parts: 2,
                // One part finished, one not started: 50% with two parts.
                seg_frac: vec![1.0, 0.0],
                seg_bytes: seg_bytes(33554432, &[1.0, 0.0]),
                resumable: false,
                queue: "Video".into(),
                folder: "D:\\Downloads".into(),
                limit_bps: 0,
            },
        ]
    }

    fn speed_bps(&self) -> u64 {
        // AFRAIM72_MINI carries the reference markup's own figure so the Mini Monitor's
        // graph has something to plot; otherwise the fixture engine is offline and the
        // honest figure is zero.
        if std::env::var("AFRAIM72_MINI").is_ok() {
            19_084_083
        } else {
            0
        }
    }

    /// The content picker's fixture. It lives in fixtures/torrent-content.json so the
    /// render harness can build the reference page's tree from the same file: one fixture
    /// feeds both halves of the pair.
    fn torrent_content(&self) -> view::TorrentContent {
        let raw = include_str!("../fixtures/torrent-content.json");
        let v: serde_json::Value =
            serde_json::from_str(raw).expect("the content fixture is the demo's own file");
        let text = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let files = v
            .get("files")
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .map(|f| view::TorrentFile {
                        depth: f.get("depth").and_then(|x| x.as_u64()).unwrap_or(0) as u8,
                        selected: f.get("selected").and_then(|x| x.as_bool()).unwrap_or(false),
                        name: f
                            .get("name")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                        size: f
                            .get("size")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        view::TorrentContent {
            name: text("name"),
            size: text("size"),
            files,
        }
    }

    fn torrents(&self) -> Vec<String> {
        vec!["t1".to_string()]
    }

    fn details(&self, id: &str) -> Option<view::Details> {
        if id != "t1" {
            return None;
        }
        Some(view::Details {
            name: "debian-13-netinst".into(),
            state: "Seeding".into(),
            downloaded: 682_000_000,
            total: 682_000_000,
            peers: 6,
            seed_ratio: Some(1.5),
            seed_minutes: Some(30),
        })
    }

    fn engine_online(&self) -> bool {
        // The fixture is the stand-in for a running engine, so the pair shows the screen
        // the reference shows. AFRAIM72_OFFLINE=1 keeps the error path in the harness:
        // the warning banner is shipped UI, so it must stay rendered and covered.
        std::env::var("AFRAIM72_OFFLINE").is_err()
    }

    fn categories(&self) -> Vec<(String, u64)> {
        vec![
            ("unspecified".into(), 2),
            ("documents".into(), 1),
            ("music".into(), 1),
        ]
    }

    fn settings(&self) -> view::SettingsView {
        view::SettingsView {
            folder: r"D:\Downloads".into(),
            start_with_windows: true,
            clipboard_monitor: true,
            max_segments: 64,
            max_per_host: 8,
            user_agent: "AFRAIM72/1.0 (+https://afraim72.example)".into(),
            mark_web_files: true,
            auto_virus_scan: true,
            virus_cmd: String::new(),
            min_free_mb: 100,
            ytdlp_enabled: true,
            ytdlp_path: String::new(),
            categories: vec![
                (
                    "Video".into(),
                    r"D:\Downloads\Video".into(),
                    ".mp4 .mkv .webm .mov".into(),
                ),
                (
                    "Music".into(),
                    r"D:\Downloads\Music".into(),
                    ".mp3 .flac .m4a".into(),
                ),
                (
                    "Programs".into(),
                    r"D:\Downloads\Programs".into(),
                    ".exe .msi".into(),
                ),
                (
                    "Documents".into(),
                    r"D:\Downloads\Documents".into(),
                    ".pdf .docx .epub".into(),
                ),
                (
                    "Compressed".into(),
                    r"D:\Downloads\Archives".into(),
                    ".zip .rar .7z".into(),
                ),
                (
                    "Games".into(),
                    r"D:\Downloads\Games".into(),
                    ".iso .pak".into(),
                ),
            ],
            queues: vec![
                ("Main download queue".into(), 5, "Nothing".into()),
                ("Synchronization queue".into(), 2, "Nothing".into()),
                ("Video queue".into(), 2, "Nothing".into()),
                ("Nightly backups".into(), 1, "Hibernate".into()),
            ],
            max_downloads: 4,
            language: "ar".into(),
            theme: "dark".into(),
        }
    }

    fn rpc(&self, method: &str, _params: serde_json::Value) -> Result<serde_json::Value, String> {
        // The record of what the window asked for. A proof run reads this file and checks the
        // method name and the JSON against the engine's own dispatcher, which is the only way
        // to see the call without the engine on this machine.
        if let Ok(path) = std::env::var("AFRAIM72_RPC_LOG") {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
            {
                let _ = writeln!(f, "{} {}", method, _params);
            }
        }
        // The engine's settings reply, in its own shape (browser_api.rs "settings"): the keys
        // the Options dialog reads and writes. Without it the dialog has nothing to snapshot.
        if method == "settings" {
            return Ok(serde_json::Value::Object(settings_store()));
        }
        // The engine's write path (browser_api.rs settingsWrite -> apply_settings_patch):
        // it validates the whole patch first, refuses an unknown key by name, then replies
        // with the settings as saved. The demo keeps them so a read after a write - which is
        // what Cancel does - sees what the last write put there.
        if method == "settingsWrite" {
            let Some(patch) = _params.get("patch").and_then(|p| p.as_object()) else {
                return Err("settingsWrite needs a 'patch' object".to_string());
            };
            let unknown: Vec<&String> = patch
                .keys()
                .filter(|k| !SETTINGS_KEYS.contains(&k.as_str()))
                .collect();
            if !unknown.is_empty() {
                return Err(format!(
                    "unknown settings keys: {}",
                    unknown
                        .iter()
                        .map(|k| k.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            let mut store = settings_store();
            for (k, v) in patch {
                store.insert(k.clone(), v.clone());
            }
            *SETTINGS.lock().unwrap() = Some(store.clone());
            return Ok(serde_json::Value::Object(store));
        }
        // The engine's own reply to "add" (browser_api.rs add_rpc): the new item's id.
        if method == "add" {
            return Ok(serde_json::json!({ "id": "fixture-0001" }));
        }
        // Layout fixture only: two windows so the scheduler editor has something to draw.
        if method == "statsGet" {
            // The five fields the engine really returns (download_engine.rs session_stats).
            return Ok(serde_json::json!({
                "bootAt": "2026-12-09T11:05:12+00:00",
                "itemsByState": { "downloading": 1 },
                "sessionReceivedBytes": 1_946_576_466u64,
                "speedBps": 19_084_083u64,
                "inFlightBytes": 1_048_576u64
            }));
        }
        // The engine's own answer to bridgeRegenerate (browser_api.rs `bridge_regenerate`),
        // so the row can be seen in a render: the shape is the engine's, not the demo's. There
        // is no `note` any more - the token is live in the process that regenerated it, so the
        // row has nothing to warn about.
        if method == "bridgeRegenerate" {
            return Ok(serde_json::json!({
                "regenerated": true,
                "tokenFile": "C:\\Users\\demo\\AppData\\Roaming\\AFRAIM72\\bridge-token.txt",
                "live": true
            }));
        }
        // The four list calls behind the file picker, with the shape the engine answers
        // (browser_api.rs:2725 export, :2750 import): the export carries the document text,
        // the import the number of addresses it queued. Fixtures, so a render can show the
        // sentence that reports a finished import instead of a red error line.
        if method == "a72listExport" || method == "ef2Export" {
            return Ok(serde_json::json!({
                "ok": true,
                "count": 0,
                "text": "{\"version\":1,\"items\":[]}"
            }));
        }
        if method == "a72listImport" || method == "ef2Import" {
            return Ok(serde_json::json!({ "ok": true, "added": 3 }));
        }
        if method == "schedulerGet" {
            return Ok(serde_json::json!({ "scheduler": { "windows": [
                { "start_hm": "01:00", "end_hm": "06:00", "days": [0, 1, 2, 3, 4], "speed_limit_kbps": 512 },
                { "start_hm": "23:00", "end_hm": "07:30", "days": [5, 6], "speed_limit_kbps": 2048 }
            ]}}));
        }
        // The demo's own words, not a note to the person reading a screenshot: a fixture
        // error should read like an engine that is not there, which is what it is.
        Err(format!("{method}: no engine in this demo build"))
    }

    // The engine reads the volume's free space; the demo answers with a number so the
    // sentence that carries it can be seen in a render.
    fn disk_free(&self) -> Option<i64> {
        Some(83_268_678_451)
    }

    fn set_paused(&self, _id: &str, _paused: bool) -> Result<(), String> {
        Ok(())
    }
}

/// The keys this demo answers for, matching the shape browser_api.rs `settings` returns.
const SETTINGS_KEYS: [&str; 4] = ["language", "theme", "downloads_dir", "mark_web_files"];

static SETTINGS: std::sync::Mutex<Option<serde_json::Map<String, serde_json::Value>>> =
    std::sync::Mutex::new(None);

/// The settings as last written, in the engine's own shape (browser_api.rs "settings").
/// The demo's segment bytes: the item's size split evenly across its parts, with each part's
/// received bytes taken from its own fraction. Real numbers, from the demo's own data, so the
/// progress dialog's connections table has something true to print.
fn seg_bytes(size: i64, fracs: &[f32]) -> Vec<(i64, i64)> {
    let n = fracs.len().max(1) as i64;
    let span = size / n;
    fracs
        .iter()
        .map(|f| ((span as f64 * *f as f64) as i64, span))
        .collect()
}

fn settings_store() -> serde_json::Map<String, serde_json::Value> {
    let mut held = SETTINGS.lock().unwrap();
    held.get_or_insert_with(|| {
        serde_json::json!({
            "language": "en",
            "theme": "dark",
            "downloads_dir": "D:\\Downloads",
            "mark_web_files": true
        })
        .as_object()
        .cloned()
        .unwrap_or_default()
    })
    .clone()
}

/// Which sources this binary was built from: printed once at start so a render can carry
/// proof of the code that produced it, instead of a promise that the build was fresh.
fn source_stamp() -> &'static str {
    env!("AFRAIM72_SRC_HASH")
}

fn main() -> iced::Result {
    let dir = std::env::var("AFRAIM72_LANG_DIR").unwrap_or_else(|_| "/tmp/data/lang".into());
    let catalog = i18n::Catalog::load(Path::new(&dir));
    let lang = std::env::var("AFRAIM72_UI_LANG").unwrap_or_else(|_| "en".into());
    println!("SOURCE-HASH {}", source_stamp());
    println!("{}", catalog.drift_line(&["en", "ar", "fr"]));
    println!("locales loaded: {}", catalog.locales().len());
    // A channel nobody writes to: the window without a shell, exactly as lib.rs describes.
    // The demo has no tray, so it names the four events once to keep the seam's
    // vocabulary compiled in this target; the real shell sends them from its threads.
    let _seam = [
        view::ShellEvent::Show,
        view::ShellEvent::Hide,
        view::ShellEvent::Quit,
        view::ShellEvent::ClipboardUrl(String::new()),
    ];
    let (_shell_tx, shell_rx) = std::sync::mpsc::channel();
    view::run(
        Box::new(Fixture),
        catalog,
        lang,
        "dark".into(),
        view::ShellPrefs::default(),
        shell_rx,
    )
}

#[cfg(test)]
mod rpc_log_tests {
    use super::Fixture;

    /// The proof run's RPC log must not exist when nothing asks for it: a fixture that writes
    /// files during an ordinary run is the same defect as a guard that is always on. The second
    /// half sets the variable and checks the same call DOES write, which is what makes the
    /// first half a test rather than an assertion about a file nobody would have written.
    #[test]
    fn the_rpc_log_is_written_only_when_it_is_asked_for() {
        let dir = std::env::temp_dir().join(format!("a72-rpc-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("rpc.log");
        std::env::remove_var("AFRAIM72_RPC_LOG");
        let _ = crate::view::Source::rpc(&Fixture, "settings", serde_json::json!({}));
        assert!(
            !path.exists(),
            "an unset AFRAIM72_RPC_LOG must not create a log file"
        );
        std::env::set_var("AFRAIM72_RPC_LOG", &path);
        let _ = crate::view::Source::rpc(&Fixture, "settings", serde_json::json!({}));
        std::env::remove_var("AFRAIM72_RPC_LOG");
        let written = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            written.contains("settings"),
            "a set AFRAIM72_RPC_LOG must record the call, else the first half proves nothing: {written:?}"
        );
        println!(
            "RPC LOG GUARD: unset=no file set=wrote {}",
            written.lines().count()
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
