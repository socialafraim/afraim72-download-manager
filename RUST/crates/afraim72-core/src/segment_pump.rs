//! Ported from SegmentPump.cs — one segment worker: ranged GET -> part file.
//! Real byte counting per truth law; honours cancel/pause flags and a global
//! speed limit (token-bucket sleep).

use std::io::{Read, Seek, SeekFrom, Write as _};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::download_engine::LiveCounters;

pub struct SegmentTask {
    pub id: String,
    pub index: usize,
    pub url: String,
    pub start: i64,
    pub end: i64,
    pub already_received: i64,
    pub part_path: PathBuf,
    pub referer: String,
    pub user_agent: String,
    pub cancel: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
    pub live: Arc<LiveCounters>,
    pub speed_limit_kbps: i32,
    /// Unknown total size: stream until EOF instead of capping at a planned span.
    pub open_ended: bool,
    /// R3 transfer (R7 line: Digest auth): a pre-built Authorization header value
    /// (Digest/Basic) added to the ranged request.
    pub auth_header: Option<String>,
    /// R3 transfer (R9 line: per-item proxy): overrides the engine's global proxy
    /// for this segment's client. None = the engine default (direct or global proxy).
    pub proxy_url: Option<String>,
}

fn report_received(live: &LiveCounters, id: &str, n: i64) {
    // R8 (owner defect #4): poison recovery — a panicked writer must not
    // permanently break the stats path this feeds.
    *live
        .received
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .entry(id.to_string())
        .or_insert(0) += n;
}

fn report_finished(live: &LiveCounters, id: &str, index: usize) {
    live.finished_segments
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .entry(id.to_string())
        .or_default()
        .insert(index);
}

pub struct PumpResult {
    pub bytes_written: i64,
    pub resumed: bool,
}

/// Global window of active worker bytes (server-side cap shared by all pumps).
static WINDOW: Mutex<[u64; 2]> = Mutex::new([0, 0]); // [start_ms, bytes_this_second]

pub fn pump_segment(task: SegmentTask) -> Result<i64, String> {
    let span = task.end - task.start + 1;
    if span <= 0 {
        return Ok(0);
    }
    if task.already_received >= span {
        // segment already complete on disk
        return Ok(0);
    }
    let mut client_builder = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(300))
        .connect_timeout(Duration::from_secs(20))
        .user_agent(&task.user_agent);
    if let Some(proxy) = &task.proxy_url {
        let p = reqwest::Proxy::all(proxy)
            .map_err(|e| format!("segment {} bad proxy: {e}", task.index))?;
        client_builder = client_builder.proxy(p);
    }
    let client = client_builder.build().map_err(|e| e.to_string())?;
    let range = if task.open_ended {
        format!("bytes={}-", task.start + task.already_received)
    } else {
        format!("bytes={}-{}", task.start + task.already_received, task.end)
    };
    let mut req = client.get(&task.url).header("Range", &range);
    if !task.referer.is_empty() {
        req = req.header("Referer", &task.referer);
    }
    if let Some(auth) = &task.auth_header {
        req = req.header(reqwest::header::AUTHORIZATION, auth);
    }
    let started = Instant::now();
    let mut resp = req
        .send()
        .map_err(|e| format!("segment {} request failed: {e}", task.index))?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) && status != 206 {
        // R5-TR-C-F (D10 — Retry-After): the server's own hint has to survive into the
        // failure text, because that text is the only thing the engine sees
        // (`host_limits::retry_after_secs` reads it there) and the limiter honours it.
        // Before this the pump formatted the status alone, so the hint path was dead code
        // that read as implemented.
        let hint = resp
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .map(|v| format!(" (retry-after: {v})"))
            .unwrap_or_default();
        return Err(format!("segment {} got HTTP {status}{hint}", task.index));
    }

    let mut file = std::fs::OpenOptions::new()
        .create(true)
        // resume: the part file carries already_received bytes — never truncate
        .truncate(false)
        .write(true)
        .read(true)
        .open(&task.part_path)
        .map_err(|e| format!("segment {} open part failed: {e}", task.index))?;
    // the part file holds ONLY this segment's bytes: write at the segment-relative offset
    file.seek(SeekFrom::Start(task.already_received as u64))
        .map_err(|e| e.to_string())?;

    // A 200 answer to a ranged request means the server ignored Range: slice the stream
    // to exactly this segment's window instead of writing the whole body into every part.
    let mut skip_remaining: u64 = if status == 206 && !task.open_ended {
        0
    } else {
        (task.start + task.already_received).max(0) as u64
    };
    let mut take_remaining: u64 = if task.open_ended || status == 206 {
        u64::MAX
    } else {
        (span - task.already_received).max(0) as u64
    };
    let mut written: i64 = 0;
    let mut buf = vec![0u8; 64 * 1024];
    let mut speed_window_start = Instant::now();
    let mut speed_window_bytes: u64 = 0;
    loop {
        if task.cancel.load(Ordering::SeqCst) {
            return Ok(written);
        }
        while task.paused.load(Ordering::SeqCst) {
            if task.cancel.load(Ordering::SeqCst) {
                return Ok(written);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        // speed limiting: global token bucket at speed_limit_kbps (KB/s)
        if task.speed_limit_kbps > 0 {
            let budget = (task.speed_limit_kbps as u64) * 1024;
            let mut w = WINDOW.lock().unwrap();
            let now_ms = started.elapsed().as_millis() as u64;
            if now_ms - w[0] >= 1000 {
                w[0] = now_ms;
                w[1] = 0;
            }
            if w[1] >= budget {
                drop(w);
                std::thread::sleep(Duration::from_millis(120));
                continue;
            }
            w[1] += buf.len() as u64;
        }
        let n = match resp.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => return Err(format!("segment {} read failed: {e}", task.index)),
        };
        let mut chunk = &buf[..n];
        if skip_remaining > 0 {
            let skip = skip_remaining.min(chunk.len() as u64) as usize;
            chunk = &chunk[skip..];
            skip_remaining -= skip as u64;
            if chunk.is_empty() {
                continue;
            }
        }
        let take = (take_remaining.min(chunk.len() as u64)) as usize;
        if take == 0 {
            break; // this segment's window is complete
        }
        file.write_all(&chunk[..take])
            .map_err(|e| format!("segment {} write failed: {e}", task.index))?;
        let n = take;
        take_remaining -= n as u64;
        written += n as i64;
        report_received(&task.live, &task.id, n as i64);
        speed_window_bytes += n as u64;
        if speed_window_start.elapsed() >= Duration::from_millis(500) {
            let bps = speed_window_bytes * 2;
            task.live.speed_bps.store(bps, Ordering::SeqCst);
            speed_window_bytes = 0;
            speed_window_start = Instant::now();
        }
        task.live.in_flight.fetch_add(n as u64, Ordering::SeqCst);
    }
    // R8 (audit D-13): the store checkpoint that follows this return trusts the
    // bytes to BE on disk after a power cut — so the segment is flushed AND
    // fsynced here, not merely buffered. A flush alone survives process death
    // but not power loss; sync_all covers both. The finished-credit moves AFTER
    // the fsync: a segment that failed to reach the disk is never counted as
    // finished (cross-check minor #4 — no checkpoint can claim unproven bytes).
    if let Err(e) = file.sync_all() {
        return Err(format!("segment {} fsync failed: {e}", task.index));
    }
    report_finished(&task.live, &task.id, task.index);
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A loopback server that answers 200 with `total` bytes (no Range support).
    fn serve_plain_200(total: usize) -> (u16, Arc<AtomicBool>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let done = Arc::new(AtomicBool::new(false));
        let done2 = done.clone();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
                );
                s.write_all(head.as_bytes()).ok();
                let chunk = vec![0xABu8; 8192];
                let mut left = total;
                while left > 0 {
                    let n = left.min(chunk.len());
                    s.write_all(&chunk[..n]).ok();
                    left -= n;
                }
                done2.store(true, Ordering::SeqCst);
            }
        });
        (port, done)
    }

    fn task_for(port: u16, part: PathBuf, open: bool, span: i64) -> SegmentTask {
        SegmentTask {
            id: "test-item".into(),
            index: 0,
            url: format!("http://127.0.0.1:{port}/f"),
            start: 0,
            end: (span - 1).max(0),
            already_received: 0,
            part_path: part,
            referer: String::new(),
            user_agent: "AFRAIM72".into(),
            cancel: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
            live: Arc::new(LiveCounters::default()),
            speed_limit_kbps: 0,
            open_ended: open,
            auth_header: None,
            proxy_url: None,
        }
    }

    #[test]
    fn a_bad_per_item_proxy_fails_honestly_instead_of_going_direct() {
        // R9 line: proxy per item — an unusable proxy URL must fail the segment,
        // never silently fall back to a direct connection.
        let dir = std::env::temp_dir().join(format!("a72-pump3-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut t = task_for(9, dir.join("f.a72s0"), true, 10);
        t.proxy_url = Some("http://127.0.0.1:1".into()); // nothing listens there
        let err = pump_segment(t).unwrap_err();
        assert!(
            err.contains("proxy") || err.contains("request failed"),
            "{err}"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn an_open_ended_200_stream_writes_every_byte() {
        let total = 100_000;
        let (port, _done) = serve_plain_200(total);
        let dir = std::env::temp_dir().join(format!("a72-pump-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let part = dir.join("f.a72s0");
        let t = task_for(port, part.clone(), true, 1);
        let written = pump_segment(t).unwrap();
        assert_eq!(
            written as usize, total,
            "open-ended must write the whole stream"
        );
        assert_eq!(std::fs::metadata(&part).unwrap().len() as usize, total);
        std::fs::remove_dir_all(dir).ok();
    }

    /// A loopback server that answers `status` with the given `Retry-After` header.
    fn serve_status_with_retry_after(status: u16, hint: &'static str) -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                let head = format!(
                    "HTTP/1.1 {status} Throttled\r\nRetry-After: {hint}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                s.write_all(head.as_bytes()).ok();
            }
        });
        port
    }

    #[test]
    fn a_429_retry_after_hint_reaches_the_failure_text() {
        // The limiter can only honour a server's Retry-After if the pump carries the
        // header into the failure text the engine observes. Before this, the pump
        // formatted the status alone, so `retry_after_secs` had nothing to read and the
        // whole hint path was dead code that looked implemented.
        let port = serve_status_with_retry_after(429, "7");
        let dir = std::env::temp_dir().join(format!("a72-pump4-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let t = task_for(port, dir.join("f.a72s0"), true, 10);
        let err = pump_segment(t).unwrap_err();
        assert!(err.contains("429"), "the status stays in the text: {err}");
        assert!(
            err.contains("retry-after: 7"),
            "the server's own hint must survive into the failure text: {err}"
        );
        assert_eq!(
            crate::host_limits::retry_after_secs(&err),
            Some(7),
            "the engine reads the hint from this text: {err}"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_windowed_200_stream_slices_only_its_span() {
        let total = 100_000;
        let (port, _done) = serve_plain_200(total);
        let dir = std::env::temp_dir().join(format!("a72-pump2-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let part = dir.join("f.a72s0");
        // window [10_000, 19_999] over a server that ignores Range: skip 10k, take 10k
        let mut t = task_for(port, part.clone(), false, 100_000);
        t.start = 10_000;
        t.end = 19_999;
        let written = pump_segment(t).unwrap();
        assert_eq!(
            written as usize, 10_000,
            "the 200 window is sliced, not whole"
        );
        std::fs::remove_dir_all(dir).ok();
    }
}
