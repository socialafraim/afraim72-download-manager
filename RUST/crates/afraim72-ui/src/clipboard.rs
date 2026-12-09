//! Clipboard watcher — the IDM behaviour the review asked for: copy a link
//! anywhere in Windows and the app offers to download it.
//!
//! Polling (700 ms) instead of a clipboard-viewer chain: it needs no window, it
//! cannot wedge another app's clipboard open, and a missed frame costs nothing.
//! Only plain text that parses as a download URL is ever surfaced.
//!
//! Event loop: this thread owns nothing but its timer. A found link is posted as
//! `ShellEvent::ClipboardUrl` on the shell's channel; the window decides whether to
//! offer it. If nobody is listening the send fails and the link is dropped — the same
//! "nothing was invented" rule the rest of the shell follows.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

use afraim72_native_ui::ShellEvent;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};

const CF_UNICODETEXT: u32 = 13;

fn read_clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let h = GetClipboardData(CF_UNICODETEXT);
        let mut out = None;
        if !h.is_null() {
            let p = GlobalLock(h) as *const u16;
            if !p.is_null() {
                let mut len = 0usize;
                while len < 8192 && *p.add(len) != 0 {
                    len += 1;
                }
                out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)));
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        out
    }
}

/// A link we are willing to offer. Deliberately strict: one token, a scheme we
/// can actually download, nothing that could be a whole paragraph.
pub fn is_download_url(s: &str) -> bool {
    let t = s.trim();
    if t.len() < 12 || t.len() > 4096 {
        return false;
    }
    if t.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    (lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("ftp://")
        || lower.starts_with("magnet:?"))
        && !lower.contains("javascript:")
}

pub fn start(tx: Sender<ShellEvent>, enabled: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let mut last = String::new();
        loop {
            std::thread::sleep(Duration::from_millis(700));
            if !enabled.load(Ordering::Relaxed) {
                continue;
            }
            let Some(text) = read_clipboard_text() else {
                continue;
            };
            let text = text.trim().to_string();
            if text.is_empty() || text == last {
                continue;
            }
            last = text.clone();
            if is_download_url(&text) {
                let _ = tx.send(ShellEvent::ClipboardUrl(text));
            }
        }
    });
}
