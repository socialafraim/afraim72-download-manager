//! Ported from Afraim72.Core/AppLog.cs — structured engine log to disk + memory ring.
use chrono::{DateTime, Utc};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

static SEQ: AtomicU64 = AtomicU64::new(0);
static RING: Mutex<Vec<String>> = Mutex::new(Vec::new());
static LOG_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

fn stamp() -> String {
    DateTime::<Utc>::from_timestamp(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64,
        0,
    )
    .unwrap_or_default()
    .format("%Y-%m-%d %H:%M:%S%.3f")
    .to_string()
}

pub fn init(data_dir: &Path) {
    let dir = data_dir.join("logs");
    fs::create_dir_all(&dir).ok();
    *LOG_PATH.lock().unwrap() = Some(dir.join(format!(
        "engine-{}.log",
        chrono::Utc::now().format("%Y%m%d-%H%M%S")
    )));
}

pub fn line(level: &str, msg: &str) {
    let n = SEQ.fetch_add(1, Ordering::SeqCst);
    let entry = format!("[{}] #{:05} {}: {}", stamp(), n, level, msg);
    let mut ring = RING.lock().unwrap();
    ring.push(entry.clone());
    let len = ring.len();
    if len > 2000 {
        ring.drain(0..len - 2000);
    }
    drop(ring);
    if let Some(p) = LOG_PATH.lock().unwrap().clone() {
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(p) {
            writeln!(f, "{entry}").ok();
        }
    }
}

pub fn info(msg: &str) {
    line("INFO", msg);
}
pub fn warn(msg: &str) {
    line("WARN", msg);
}
pub fn error(msg: &str) {
    line("ERROR", msg);
}

pub fn recent(count: usize) -> Vec<String> {
    let ring = RING.lock().unwrap();
    ring.iter().rev().take(count).rev().cloned().collect()
}
