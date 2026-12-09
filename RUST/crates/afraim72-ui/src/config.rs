//! Shell-owned preferences — `desktop.json` beside the engine's data.
//!
//! The ENGINE's writable settings are the nine keys in
//! `afraim72_core::browser_api::SETTINGS_WHITELIST` (downloads_dir, user_agent,
//! speed_limit_enabled, speed_limit_bps, categories, queues, scheduler,
//! saved_sites, language). Everything in this file is desktop-shell behaviour
//! that the engine has no key for, so it is stored here and never pretended to
//! be an engine setting.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct DesktopConfig {
    /// Watch the Windows clipboard for download links and offer them.
    pub clipboard_monitor: bool,
    /// Tray balloon when a download finishes or fails.
    pub notify_on_complete: bool,
    /// The window's X hides to the tray instead of quitting.
    pub close_to_tray: bool,
    /// The last value this file saw for the "Start with Windows" row. The real state is
    /// the engine's `start_with_windows` and the HKCU Run entry it writes; the shell reads
    /// neither, it only keeps the row's last value here so desktop.json stays shaped the
    /// same as before.
    pub autostart: bool,
    pub path: PathBuf,
}

impl DesktopConfig {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("desktop.json");
        let v: serde_json::Value = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(serde_json::Value::Null);
        let flag = |k: &str, d: bool| v.get(k).and_then(|x| x.as_bool()).unwrap_or(d);
        Self {
            clipboard_monitor: flag("clipboard_monitor", true),
            notify_on_complete: flag("notify_on_complete", true),
            close_to_tray: flag("close_to_tray", true),
            autostart: flag("autostart", false),
            path,
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let v = serde_json::json!({
            "clipboard_monitor": self.clipboard_monitor,
            "notify_on_complete": self.notify_on_complete,
            "close_to_tray": self.close_to_tray,
            "autostart": self.autostart,
        });
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(
            &self.path,
            serde_json::to_string_pretty(&v).unwrap_or_else(|_| "{}".into()),
        )
        .map_err(|e| e.to_string())
    }
}
