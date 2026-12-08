//! Native dialogs — the kit calls for real Windows pickers (Add torrent →
//! choose .torrent, Save As for the video grabber, settings backup/restore,
//! the downloads folder). WebView2's own file input would give a dialog styled
//! by the browser and a fake path, so the page asks the shell over IPC and the
//! shell answers with a real Win32 picker through `rfd`.
//!
//! These run on the UI thread inside the IPC callback. A modal dialog pumps its
//! own message loop, which is exactly how native Windows apps behave.

use serde_json::Value;

pub type Filters = Vec<(String, Vec<String>)>;

/// `[{ "name": "Torrent", "exts": [".torrent", "torrent"] }, ...]`
pub fn parse_filters(v: Option<&Value>) -> Filters {
    let mut out: Filters = Vec::new();
    let Some(arr) = v.and_then(|x| x.as_array()) else {
        return out;
    };
    for f in arr {
        let Some(o) = f.as_object() else { continue };
        let name = o
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or("Files")
            .to_string();
        let exts: Vec<String> = o
            .get("exts")
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|e| e.as_str())
                    .map(|s| s.trim_start_matches('.').to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        if !exts.is_empty() {
            out.push((name, exts));
        }
    }
    out
}

fn build(
    mut d: rfd::FileDialog,
    filters: &Filters,
    start: Option<String>,
    default_name: Option<String>,
) -> rfd::FileDialog {
    for (name, exts) in filters {
        let refs: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
        d = d.add_filter(name, &refs);
    }
    if let Some(s) = start {
        if !s.trim().is_empty() {
            d = d.set_directory(s);
        }
    }
    if let Some(n) = default_name {
        if !n.trim().is_empty() {
            d = d.set_file_name(n);
        }
    }
    d
}

pub fn open_files(filters: &Filters, start: Option<String>, multiple: bool) -> Vec<String> {
    let d = build(rfd::FileDialog::new(), filters, start, None);
    if multiple {
        d.pick_files()
            .unwrap_or_default()
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect()
    } else {
        d.pick_file()
            .map(|p| vec![p.to_string_lossy().to_string()])
            .unwrap_or_default()
    }
}

pub fn open_folder(start: Option<String>) -> Option<String> {
    build(rfd::FileDialog::new(), &Vec::new(), start, None)
        .pick_folder()
        .map(|p| p.to_string_lossy().to_string())
}

pub fn save_file(
    filters: &Filters,
    start: Option<String>,
    default_name: Option<String>,
) -> Option<String> {
    build(rfd::FileDialog::new(), filters, start, default_name)
        .save_file()
        .map(|p| p.to_string_lossy().to_string())
}
