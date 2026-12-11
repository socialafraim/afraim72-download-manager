//! The engine, behind the interface's own trait.
//!
//! Moved here from `main.rs` without a behavioural change when the switchover made this
//! crate a library: the desktop shell boots the engine and passes the handle in, so the
//! adapter has to be reachable from outside the binary.

use std::sync::{Arc, Mutex};

use afraim72_core::browser_api;
use afraim72_core::download_engine::DownloadEngine;
use afraim72_core::models::{DownloadItem, DownloadState};
use afraim72_core::torrent_manager::TorrentManager;

use crate::view;

/// Everything the interface asks of the engine, answered from the engine itself.
///
/// The adapter holds no state of its own: each call goes to the engine or the torrent
/// manager and returns what they say. A field the engine does not report stays empty
/// here rather than being filled with a plausible value.
pub struct EngineSource {
    engine: Option<Arc<Mutex<DownloadEngine>>>,
    torrents: Arc<TorrentManager>,
}

impl EngineSource {
    /// The engine handle the shell boots and hands over.
    pub fn new(engine: Option<Arc<Mutex<DownloadEngine>>>, torrents: Arc<TorrentManager>) -> Self {
        Self { engine, torrents }
    }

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
        // `add` is the one method the settings and r3 surfaces do not answer: the browser
        // bridge's dispatcher owns it. It reaches the same function from here.
        if method == "add" {
            return browser_api::add_to_engine(&params, engine).map_err(|(_, m)| m);
        }
        if method.starts_with("torrent") {
            return browser_api::torrent_rpc(method, &params, engine, &self.torrents);
        }
        // Two engine surfaces: the settings one, and r3_rpc behind it for statsGet, the list
        // export and import, itemSetTags and updateCheck. Falling through on "unknown" is how
        // the page's own dispatcher reaches the second one.
        match browser_api::settings_rpc(method, &params, engine) {
            Err(e) if e.starts_with("unknown settings/engine rpc method") => {
                browser_api::r3_rpc(method, &params, engine)
            }
            other => other,
        }
    }
}

impl view::Source for EngineSource {
    /// Read a .torrent document and answer the content picker it describes. The bytes and the
    /// base64 envelope are this adapter's business; the engine parses the document in
    /// `torrentProbe` and nothing is registered until the picker is confirmed.
    fn probe_torrent_file(&self, path: &str) -> Result<view::TorrentContent, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        use base64::Engine as _;
        let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
        let v = self.rpc_call("torrentProbe", serde_json::json!({ "base64": b64 }))?;
        Ok(content_from_probe(&v))
    }

    /// The About links and the docs opener hand their address to the platform's own opener.
    /// The address is a URL string, so `open_file`'s per-platform path handling carries it:
    /// ShellExecuteW on Windows, `open` on macOS, `xdg-open` elsewhere.
    fn open_url(&self, url: &str) -> Result<(), String> {
        afraim72_core::engine_post_steps::open_file(std::path::Path::new(url))
    }

    fn version(&self) -> String {
        crate::VERSION.to_string()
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
                url: i.url.clone(),
                // `DownloadItem.folder` is the item's own destination, not the global one:
                // the row menu's Open folder opens what the engine says, or stays disabled
                // when it says nothing.
                folder: i.folder.clone(),
                size: i.total_size,
                state: state_name(i.state).to_string(),
                progress: progress_of(i),
                // r10's DownloadItem carries no per-item byte rate: the engine reports one
                // measured speed for the session (`speed_bps` below). Reporting a made-up
                // per-item number here would be a guess dressed as a reading.
                speed_bps: 0,
                parts: i.segments_planned.max(0) as u32,
                // Each part's own fraction, from the engine's segments: the row's bars are
                // painted from these, the way the reference paints them from `parts[].frac`.
                seg_frac: i
                    .seg
                    .iter()
                    .map(|s| (s.received as f32 / s.span().max(1) as f32).clamp(0.0, 1.0))
                    .collect(),
                // The same segments, as bytes: the progress dialog's connections table prints
                // what each one has received against its own span.
                seg_bytes: i
                    .seg
                    .iter()
                    .map(|s| (s.received.max(0), s.span().max(0)))
                    .collect(),
                // `DownloadItem` carries no resumability field, so there is nothing here to
                // report and the flag is false: the part count is not evidence, because a
                // single-stream item with range support resumes and a segmented item is not
                // otherwise marked. The card keeps the reference's chip for the day the engine
                // reports one; nothing sets this true today.
                resumable: false,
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

    /// A torrent lives in two records: the job the torrent manager owns and the download the
    /// engine mirrors it as. `torrentRemove` clears both (browser_api.rs:2427) - it finds the
    /// mirror by infohash - while the plain `remove` clears only the download, so a torrent
    /// removed that way came back on the next refresh and the interface had already said the
    /// removal worked. The engine's own item fields decide which call is used; nothing here
    /// leaks `is_torrent` to the interface.
    fn remove_download(&self, id: &str) -> Result<(), String> {
        let infohash = match &self.engine {
            Some(e) => {
                let g = e.lock().unwrap();
                g.list()
                    .into_iter()
                    .find(|i| i.id.to_string() == id)
                    .filter(|i| i.is_torrent)
                    .map(|i| i.infohash)
            }
            None => None,
        };
        if let Some(h) = infohash {
            if let Some(job) = self
                .torrents
                .list()
                .into_iter()
                .find(|t| t.infohash == h)
                .map(|t| t.id)
            {
                self.rpc_call("torrentRemove", serde_json::json!({ "id": job }))?;
                return Ok(());
            }
        }
        self.rpc_call(
            "remove",
            serde_json::json!({ "id": id, "withFiles": false }),
        )?;
        Ok(())
    }

    fn torrents(&self) -> Vec<String> {
        self.torrents.list().into_iter().map(|t| t.id).collect()
    }

    fn settings(&self) -> view::SettingsView {
        match &self.engine {
            Some(e) => {
                let g = e.lock().unwrap();
                view::SettingsView {
                    folder: g.settings.downloads_dir.clone(),
                    start_with_windows: g.settings.start_with_windows,
                    clipboard_monitor: g.settings.clipboard_monitor,
                    capture_extensions: g.settings.capture_extensions.join(", "),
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
                    theme: g.settings.theme.clone(),
                }
            }
            None => view::SettingsView {
                folder: String::new(),
                start_with_windows: false,
                clipboard_monitor: false,
                capture_extensions: String::new(),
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
pub fn host_of(url: &str) -> String {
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
pub fn state_name(s: DownloadState) -> &'static str {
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

pub fn progress_of(item: &DownloadItem) -> f32 {
    if item.total_size <= 0 {
        return 0.0;
    }
    // r10's DownloadItem carries no separate torrent byte count: the engine reports
    // progress through the segments for every item, torrents included. Inventing a
    // field here would be a guess dressed as a value.
    let done = item.seg.iter().map(|s| s.received.max(0)).sum::<i64>();
    (done as f32 / item.total_size as f32).clamp(0.0, 1.0)
}

/// The content picker's rows from the engine's own probe answer: the document's name, its
/// total size and its files. Every size is the byte count the engine reported, printed the way
/// the interface prints every other size; nothing here invents a figure.
fn content_from_probe(v: &serde_json::Value) -> view::TorrentContent {
    let text = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let total = v.get("totalSize").and_then(|x| x.as_i64()).unwrap_or(0);
    let name = text("name");
    let mut files: Vec<view::TorrentFile> = Vec::new();
    let listed = v.get("files").and_then(|x| x.as_array());
    // A multi-file document lists its own root first, the way the reference's tree does; a
    // single-file document has no root row, because the file is the whole torrent.
    let rooted = listed.map(|a| a.len()).unwrap_or(0) > 1;
    if rooted {
        files.push(view::TorrentFile {
            depth: 0,
            selected: true,
            name: name.clone(),
            size: view::human_bytes(total),
        });
    }
    for f in listed.into_iter().flatten() {
        files.push(view::TorrentFile {
            depth: if rooted { 1 } else { 0 },
            selected: true,
            name: f
                .get("name")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
            size: view::human_bytes(f.get("size").and_then(|x| x.as_i64()).unwrap_or(0)),
        });
    }
    view::TorrentContent {
        name,
        size: view::human_bytes(total),
        files,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Source;
    use afraim72_core::app_events::AppEvents;

    fn source() -> (EngineSource, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("a72-src-{}", uuid::Uuid::new_v4()));
        let events = Arc::new(AppEvents::default());
        let engine = DownloadEngine::new(dir.clone(), events.clone()).expect("engine boots");
        let torrents = Arc::new(TorrentManager::new(16));
        torrents.set_events(events);
        (
            EngineSource::new(Some(Arc::new(Mutex::new(engine))), torrents),
            dir,
        )
    }

    /// The window's Start download sends `add` through `Source::rpc`. That method used to
    /// fall through the settings and r3 surfaces and come back as `unknown r3 method "add"`,
    /// because only the browser bridge's dispatcher answered it. The test goes through the
    /// same seam the window does and looks at what the window paints from, `items()`; a test
    /// of the extracted function alone would pass while this seam still failed.
    #[test]
    fn add_through_the_window_seam_puts_a_row_in_the_list() {
        let (src, dir) = source();
        assert!(src.items().is_empty(), "a fresh engine starts with no rows");
        let folder = dir.join("chosen");
        let reply = src
            .rpc(
                "add",
                serde_json::json!({
                    "url": "http://127.0.0.1:9/payload.bin",
                    "autoStart": false,
                    "folder": folder.to_string_lossy(),
                    "queue": "Main",
                }),
            )
            .expect("the window's add must be answered, not 'unknown method'");
        let id = reply["id"].as_str().expect("a reply carries the new id");
        let items = src.items();
        assert_eq!(items.len(), 1, "the row the window paints from is there");
        assert_eq!(items[0].id, id, "and it is the one that was added");
        println!(
            "WINDOW ADD PROOF: rpc(add) -> id={id}, items() {} -> {}",
            0,
            items.len()
        );
    }

    #[test]
    fn add_through_the_window_seam_refuses_an_empty_link_by_name() {
        let (src, _dir) = source();
        let err = src
            .rpc("add", serde_json::json!({ "url": "", "autoStart": false }))
            .expect_err("an empty link is refused");
        assert!(
            !err.contains("unknown"),
            "the refusal must come from the engine, not from a missing method: {err}"
        );
        assert!(src.items().is_empty(), "and nothing is left behind");
    }

    /// A one-file HTTP server on a loopback port: answers HEAD, GET and ranged GET, which is
    /// everything the engine's probe and its segment workers send.
    fn serve(body: Vec<u8>) -> String {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let body = body.clone();
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut line = String::new();
                    while reader.read_line(&mut line).unwrap_or(0) > 0 {
                        let method = line.split(' ').next().unwrap_or("").to_string();
                        let mut range: Option<(usize, usize)> = None;
                        loop {
                            let mut h = String::new();
                            if reader.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
                                break;
                            }
                            if let Some(r) = h.to_ascii_lowercase().strip_prefix("range: bytes=") {
                                let mut it = r.trim().splitn(2, '-');
                                let a = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                                let b = it
                                    .next()
                                    .and_then(|x| x.parse().ok())
                                    .unwrap_or(body.len() - 1);
                                range = Some((a, b.min(body.len() - 1)));
                            }
                        }
                        let (a, b, code) = match range {
                            Some((a, b)) => (a, b, "206 Partial Content"),
                            None => (0, body.len() - 1, "200 OK"),
                        };
                        let mut out = format!(
                            "HTTP/1.1 {code}\r\nAccept-Ranges: bytes\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n",
                            b - a + 1
                        );
                        if range.is_some() {
                            out.push_str(&format!(
                                "Content-Range: bytes {a}-{b}/{}\r\n",
                                body.len()
                            ));
                        }
                        out.push_str("Connection: keep-alive\r\n\r\n");
                        let mut s = stream.try_clone().unwrap();
                        if s.write_all(out.as_bytes()).is_err() {
                            return;
                        }
                        if method != "HEAD" && s.write_all(&body[a..=b]).is_err() {
                            return;
                        }
                        line.clear();
                    }
                    let mut sink = Vec::new();
                    let _ = reader.read_to_end(&mut sink);
                });
            }
        });
        format!("http://127.0.0.1:{port}/payload.bin")
    }

    /// The window's whole path for a download, with the window's own seams: `rpc("add")`
    /// through `Source`, the pump `run_window` starts, and `items()` read the way the one
    /// second refresh reads it. The row must leave 0 % and reach Completed with the bytes on
    /// disk equal to what the server sent. Without the pump this fails: bytes arrive and the
    /// row never moves, which is what the shipped window did.
    #[test]
    fn a_download_added_through_the_window_seam_moves_and_completes() {
        let body: Vec<u8> = (0..(3 * 1024 * 1024u32)).map(|i| (i % 251) as u8).collect();
        let url = serve(body.clone());
        let (src, dir) = source();
        crate::spawn_engine_pump(src.engine.clone().expect("engine"));
        let folder = dir.join("Downloads");
        src.rpc(
            "add",
            serde_json::json!({
                "url": url,
                "autoStart": true,
                "folder": folder.to_string_lossy(),
                "fileName": "payload.bin",
                "queue": "Main",
            }),
        )
        .expect("add is answered");
        let started = std::time::Instant::now();
        let mut seen: Vec<String> = Vec::new();
        let mut last = None;
        while started.elapsed() < std::time::Duration::from_secs(40) {
            let items = src.items();
            if let Some(it) = items.first() {
                if seen.last() != Some(&it.state) {
                    seen.push(it.state.clone());
                }
                last = Some((it.state.clone(), it.progress));
                if it.state == "Completed" {
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        println!("WINDOW PUMP PROOF: states seen {seen:?}, last {last:?}");
        let (state, progress) = last.expect("a row existed");
        assert_eq!(state, "Completed", "the row never completed: {seen:?}");
        assert!((progress - 1.0).abs() < f32::EPSILON, "progress {progress}");
        let on_disk = std::fs::read(folder.join("payload.bin")).expect("the file was assembled");
        assert_eq!(on_disk.len(), body.len());
        assert!(
            on_disk == body,
            "the assembled bytes differ from the served ones"
        );
    }
}
