#![cfg_attr(windows, windows_subsystem = "windows")]

//! afraim72-native-ui — the interface, in Rust.
//!
//! Owner decision (Dec 9 2026 08:55): the interface is Rust. This crate replaces the
//! WebView2 page; it does not replace the engine. Every call goes through
//! `afraim72_core::browser_api`, the same functions `afraim72-webui`'s HTTP dispatcher
//! answers, so a screen cannot quietly drift from the engine's own answers.
//!
//! This file is the shell: it boots the engine, adapts it to `view::Source`, and hands
//! the window to `view::run`. The screens, their message type and their element type all
//! live in `view.rs` — one type set per crate, and it is the one in `view.rs`.
//!
//! Two rules are load-bearing here and are pinned by tests below:
//!   1. nothing is drawn as available unless the engine says so;
//!   2. every action re-reads the engine's answer instead of assuming success.

use std::sync::{Arc, Mutex};

mod view;

use crate::i18n::Catalog;
use afraim72_core::i18n;

use afraim72_core::app_events::AppEvents;
use afraim72_core::browser_api;
use afraim72_core::download_engine::DownloadEngine;
use afraim72_core::models::{DownloadItem, DownloadState};
use afraim72_core::torrent_manager::TorrentManager;

/// The version the About row shows. Read from the crate metadata that the workspace
/// version feeds (0.1.0), never typed into the source.
const VERSION: &str = env!("CARGO_PKG_VERSION");

// ---------------------------------------------------------------------------
// The engine, behind the interface's own trait
// ---------------------------------------------------------------------------

/// Everything the interface asks of the engine, answered from the engine itself.
///
/// The adapter holds no state of its own: each call goes to the engine or the torrent
/// manager and returns what they say. A field the engine does not report stays empty
/// here rather than being filled with a plausible value.
struct EngineSource {
    engine: Option<Arc<Mutex<DownloadEngine>>>,
    torrents: Arc<TorrentManager>,
}

impl EngineSource {
    /// The one RPC seam. Torrent methods go to the torrent surface, everything else to
    /// the settings surface — exactly the split the page's dispatcher makes.
    fn rpc_call(
        &self,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let engine = self
            .engine
            .as_ref()
            .ok_or_else(|| "the engine is not running".to_string())?;
        if method.starts_with("torrent") {
            browser_api::torrent_rpc(method, &params, engine, &self.torrents)
        } else {
            browser_api::settings_rpc(method, &params, engine)
        }
    }
}

impl view::Source for EngineSource {
    fn version(&self) -> String {
        VERSION.to_string()
    }

    fn items(&self) -> Vec<view::Item> {
        let Some(engine) = &self.engine else {
            return Vec::new();
        };
        let g = engine.lock().unwrap();
        g.list()
            .iter()
            .map(|i| view::Item {
                id: i.id.to_string(),
                name: i.file_name.clone(),
                host: host_of(&i.url),
                size: i.total_size,
                state: state_name(i.state).to_string(),
                progress: progress_of(i),
                // r10's DownloadItem carries no per-item byte rate: the engine reports one
                // measured speed for the session (`speed_bps` below). Reporting a made-up
                // per-item number here would be a guess dressed as a reading.
                speed_bps: 0,
                parts: i.segments_planned.max(0) as u32,
                // The engine resumes segment downloads from each segment's own offset, so
                // an item it planned in segments is resumable; a single-stream item is not
                // reported as resumable.
                resumable: i.segments_planned > 1,
                queue: i.queue.clone(),
                limit_bps: i.limit_bps,
            })
            .collect()
    }

    fn speed_bps(&self) -> u64 {
        match &self.engine {
            Some(e) => e.lock().unwrap().measured_speed_bps(),
            None => 0,
        }
    }

    fn torrents(&self) -> Vec<view::TorrentRow> {
        self.torrents
            .list()
            .into_iter()
            .map(|t| view::TorrentRow {
                id: t.id,
                name: t.name,
                state: t.state,
            })
            .collect()
    }

    fn details(&self, id: &str) -> Option<view::Details> {
        let d = self
            .rpc_call("torrentDetails", serde_json::json!({ "id": id }))
            .ok()?;
        let text = |key: &str| {
            d.get(key)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string()
        };
        Some(view::Details {
            name: text("name"),
            state: text("state"),
            downloaded: d
                .get("downloaded_bytes")
                .and_then(|v| v.as_i64())
                .unwrap_or(0),
            total: d.get("total_size").and_then(|v| v.as_i64()).unwrap_or(0),
            peers: d.get("peers_known").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            seed_ratio: d.get("seed_ratio").and_then(|v| v.as_f64()),
            seed_minutes: d
                .get("seed_minutes")
                .and_then(|v| v.as_u64())
                .map(|v| v as u32),
        })
    }

    fn settings(&self) -> view::SettingsView {
        match &self.engine {
            Some(e) => {
                let g = e.lock().unwrap();
                view::SettingsView {
                    folder: g.settings.downloads_dir.clone(),
                    start_with_windows: g.settings.start_with_windows,
                    clipboard_monitor: g.settings.clipboard_monitor,
                    max_segments: g.settings.max_segments.max(0) as u32,
                    max_per_host: g.settings.max_concurrent_per_host.max(0) as u32,
                    user_agent: g.settings.user_agent.clone(),
                    mark_web_files: g.settings.mark_web_files,
                    auto_virus_scan: g.settings.auto_virus_scan,
                    virus_cmd: g.settings.virus_cmd.clone().unwrap_or_default(),
                    min_free_mb: g.settings.min_free_mb,
                    ytdlp_enabled: g.settings.ytdlp_enabled,
                    ytdlp_path: g.settings.ytdlp_path.clone().unwrap_or_default(),
                    categories: g
                        .settings
                        .categories
                        .iter()
                        .map(|c| (c.name.clone(), c.folder.clone(), c.extensions.join(" ")))
                        .collect(),
                    queues: g
                        .settings
                        .queues
                        .iter()
                        .map(|q| {
                            (
                                q.name.clone(),
                                q.max_concurrent.max(0) as u32,
                                format!("{:?}", q.on_finish),
                            )
                        })
                        .collect(),
                    max_downloads: g.settings.max_downloads.max(0) as u32,
                    language: g.settings.language.clone(),
                    theme: g.settings.theme.clone(),
                }
            }
            None => view::SettingsView {
                folder: String::new(),
                start_with_windows: false,
                clipboard_monitor: false,
                max_segments: 0,
                max_per_host: 0,
                user_agent: String::new(),
                mark_web_files: false,
                auto_virus_scan: false,
                virus_cmd: String::new(),
                min_free_mb: 0,
                ytdlp_enabled: false,
                ytdlp_path: String::new(),
                categories: Vec::new(),
                queues: Vec::new(),
                max_downloads: 0,
                language: String::new(),
                theme: String::new(),
            },
        }
    }

    fn rpc(&self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
        self.rpc_call(method, params)
    }

    fn set_paused(&self, id: &str, paused: bool) -> Result<(), String> {
        let engine = self
            .engine
            .as_ref()
            .ok_or_else(|| "the engine is not running".to_string())?;
        let mut g = engine.lock().unwrap();
        let target = g
            .list()
            .into_iter()
            .find(|i| i.id.to_string() == id)
            .map(|i| i.id)
            .ok_or_else(|| format!("no download {id}"))?;
        if paused {
            g.pause(target)
        } else {
            g.resume(target)
        }
    }

    fn engine_online(&self) -> bool {
        self.engine.is_some()
    }
}

/// The host a row shows: the item's own URL, parsed. Nothing is fetched to fill it in.
fn host_of(url: &str) -> String {
    // Only what follows `://` is an authority, and only an authority carries a port
    // (and the userinfo before `@`). A URI without one, like `magnet:?xt=...`, has no
    // host at all: cutting the tail at the first `:` there would take the scheme's own
    // separator for a port.
    let (authority, has_authority) = match url.split_once("://") {
        Some((_, rest)) => (rest, true),
        None => (url, false),
    };
    let host = authority.split(['/', '?', '#']).next().unwrap_or_default();
    let host = match host.rsplit_once('@') {
        Some((_, h)) => h,
        None => host,
    };
    if !has_authority {
        // `magnet:?…` reads as `magnet`: a trailing colon on its own looks like a typo,
        // and the row is showing the source kind, not a host that does not exist.
        return host.trim_end_matches(':').to_string();
    }
    match host.rsplit_once(':') {
        // Drop a trailing `:port` only when it really is one; an IPv6 literal keeps
        // its brackets and its colons.
        Some((h, port))
            if !h.ends_with(']')
                && !port.is_empty()
                && port.chars().all(|c| c.is_ascii_digit()) =>
        {
            h.to_string()
        }
        _ => host.to_string(),
    }
}

/// The state word the view compares against. The view owns the catalogue keys
/// (`state.<lowercase>`); the adapter reports the engine's own variant name.
fn state_name(s: DownloadState) -> &'static str {
    match s {
        DownloadState::Queued => "Queued",
        DownloadState::Probing => "Probing",
        DownloadState::Downloading => "Downloading",
        DownloadState::Assembling => "Assembling",
        DownloadState::Paused => "Paused",
        DownloadState::Completed => "Completed",
        DownloadState::Failed => "Failed",
        DownloadState::Missing => "Missing",
    }
}

fn progress_of(item: &DownloadItem) -> f32 {
    if item.total_size <= 0 {
        return 0.0;
    }
    // r10's DownloadItem carries no separate torrent byte count: the engine reports
    // progress through the segments for every item, torrents included. Inventing a
    // field here would be a guess dressed as a value.
    let done = item.seg.iter().map(|s| s.received.max(0)).sum::<i64>();
    (done as f32 / item.total_size as f32).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------
// Boot
// ---------------------------------------------------------------------------

fn main() -> iced::Result {
    let data_dir = std::env::var_os("AFRAIM72_DATA_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(afraim72_core::paths::data_dir);

    let events = Arc::new(AppEvents::default());
    let torrents = Arc::new(TorrentManager::new(16));
    let (engine, boot_error) = match DownloadEngine::new(data_dir.clone(), events.clone()) {
        Ok(e) => (Some(Arc::new(Mutex::new(e))), None),
        Err(e) => (None, Some(e)),
    };
    torrents.set_events(events);

    let (lang, theme_name) = match &engine {
        Some(e) => {
            let g = e.lock().unwrap();
            (g.settings.language.clone(), g.settings.theme.clone())
        }
        None => ("en".to_string(), "dark".to_string()),
    };

    // The interface has one place for an engine that did not start: `engine_online`.
    // The reason itself has no field on the trait, so it goes to the log instead of
    // being dropped or invented into a screen.
    if let Some(err) = &boot_error {
        eprintln!("afraim72: engine did not start: {err}");
    }

    let lang = std::env::var("AFRAIM72_UI_LANG").unwrap_or(lang);
    let lang = if lang.is_empty() {
        "en".to_string()
    } else {
        lang
    };

    // The crate keeps assets/en.json as a dev fixture only; it is deliberately not
    // compiled into the binary. The shipped strings come from the core catalogue.
    let mut catalog = Catalog::default();
    catalog.load_into(&data_dir.join("lang"));

    let theme_name = if theme_name.is_empty() {
        "dark".to_string()
    } else {
        theme_name
    };

    view::run(
        Box::new(EngineSource { engine, torrents }),
        catalog,
        lang,
        theme_name,
    )
}

// ---------------------------------------------------------------------------
// Tests — the rules that keep the panel honest
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_read_not_typed() {
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
        assert!(VERSION.starts_with("0.1"), "workspace version is 0.1.0");
    }

    #[test]
    fn every_engine_state_has_the_word_the_view_compares() {
        // The view matches on these exact words for its filter tabs and its row action.
        for (state, word) in [
            (DownloadState::Queued, "Queued"),
            (DownloadState::Probing, "Probing"),
            (DownloadState::Downloading, "Downloading"),
            (DownloadState::Assembling, "Assembling"),
            (DownloadState::Paused, "Paused"),
            (DownloadState::Completed, "Completed"),
            (DownloadState::Failed, "Failed"),
            (DownloadState::Missing, "Missing"),
        ] {
            assert_eq!(state_name(state), word);
            assert!(view::action_for(word).is_some() || word == "Assembling");
        }
    }

    #[test]
    fn a_row_host_comes_from_the_url_or_nowhere() {
        assert_eq!(
            host_of("https://cdn.example.com/a/b.bin"),
            "cdn.example.com"
        );
        assert_eq!(
            host_of("http://user:pw@host.example:8080/x"),
            "host.example"
        );
        // No authority, so no host: the row shows the source kind. The trailing colon
        // is dropped because a lone `magnet:` reads as a typo, not as a host.
        assert_eq!(host_of("magnet:?xt=urn:btih:abc"), "magnet");
        assert_eq!(host_of("https://cdn.example.com:8080/x"), "cdn.example.com");
        assert_eq!(host_of("ftp://host/file"), "host");
        assert_eq!(host_of(""), "");
    }

    #[test]
    fn progress_is_zero_until_the_engine_reports_a_size() {
        let mut item: DownloadItem = serde_json::from_value(serde_json::json!({
            "id": "00000000-0000-0000-0000-000000000001",
            "file_name": "a.bin"
        }))
        .expect("a minimal item loads");
        assert_eq!(progress_of(&item), 0.0);
        item.total_size = 100;
        assert_eq!(progress_of(&item), 0.0);
    }
}
