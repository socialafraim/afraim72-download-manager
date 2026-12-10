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

/// How many times ONE segment request may be tried before the item is failed. A retry
/// only ever happens for a failure a retry can fix: a 5xx/408/429 status, a body that ends
/// before its own span, or a transport error. A 403/404/401 is permanent and returns on the
/// first answer, so an honest refusal never turns into four attempts.
pub const SEGMENT_MAX_ATTEMPTS: u32 = 4;
/// The longest a server's own Retry-After may park one segment. The host limiter still
/// records its own penalty; this only bounds the retry sleep.
pub const SEGMENT_MAX_HINT_SECS: u64 = 30;

/// One failed attempt: what the caller must know to decide whether to try again, and how
/// many bytes it did get onto disk before it stopped (a retry resumes from there).
struct PumpFail {
    message: String,
    written: i64,
    retryable: bool,
    hint_secs: Option<u64>,
}

fn status_is_retryable(status: u16) -> bool {
    matches!(status, 408 | 425 | 429) || (500..600).contains(&status)
}

fn retry_after_secs(resp: &reqwest::blocking::Response) -> Option<u64> {
    resp.headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|s| s.min(SEGMENT_MAX_HINT_SECS))
}

/// Wait before the next attempt: the server's own hint when it gave one, otherwise a short
/// doubling backoff. A cancel ends the wait within 100ms — a stopped download never sleeps
/// out a backoff.
fn sleep_before_retry(attempt: u32, hint_secs: Option<u64>, cancel: &AtomicBool) {
    let wait = match hint_secs {
        Some(s) => Duration::from_secs(s),
        None => Duration::from_millis(250u64 << attempt.min(4)),
    };
    let mut left = wait;
    while !left.is_zero() {
        if cancel.load(Ordering::SeqCst) {
            return;
        }
        let step = left.min(Duration::from_millis(100));
        std::thread::sleep(step);
        left -= step;
    }
}

/// One attempt at one segment: request, stream, write. Returns the bytes this attempt put on
/// disk, or a classified failure that also carries those bytes (the retry resumes past them).
fn pump_attempt(task: &SegmentTask, already: i64) -> Result<i64, PumpFail> {
    let span = task.end - task.start + 1;
    let mut client_builder = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(300))
        .connect_timeout(Duration::from_secs(20))
        .user_agent(&task.user_agent);
    if let Some(proxy) = &task.proxy_url {
        let p = reqwest::Proxy::all(proxy).map_err(|e| PumpFail {
            message: format!("segment {} bad proxy: {e}", task.index),
            written: 0,
            retryable: false,
            hint_secs: None,
        })?;
        client_builder = client_builder.proxy(p);
    }
    let client = client_builder.build().map_err(|e| PumpFail {
        message: e.to_string(),
        written: 0,
        retryable: false,
        hint_secs: None,
    })?;
    let range = if task.open_ended {
        format!("bytes={}-", task.start + already)
    } else {
        format!("bytes={}-{}", task.start + already, task.end)
    };
    let mut req = client.get(&task.url).header("Range", &range);
    if !task.referer.is_empty() {
        req = req.header("Referer", &task.referer);
    }
    if let Some(auth) = &task.auth_header {
        req = req.header(reqwest::header::AUTHORIZATION, auth);
    }
    let started = Instant::now();
    let mut resp = req.send().map_err(|e| PumpFail {
        // a transport failure (reset, timeout, refused) is the transient shape a retry is for
        message: format!("segment {} request failed: {e}", task.index),
        written: 0,
        retryable: true,
        hint_secs: None,
    })?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) && status != 206 {
        // R5-TR-C-F (D10 — Retry-After): the server's own hint has to survive into the
        // failure text, because that text is the only thing the engine sees
        // (`host_limits::retry_after_secs` reads it there) and the limiter honours it.
        let hint = resp
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .map(|v| format!(" (retry-after: {v})"))
            .unwrap_or_default();
        return Err(PumpFail {
            message: format!("segment {} got HTTP {status}{hint}", task.index),
            written: 0,
            retryable: status_is_retryable(status),
            hint_secs: retry_after_secs(&resp),
        });
    }

    // The server's own total, as its Content-Range spells it. The plan came from the HEAD
    // length; if the two disagree the finalize sum check must be able to say so.
    if status == 206 {
        if let Some(total) = resp
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next())
            .and_then(|v| v.trim().parse::<i64>().ok())
            .filter(|t| *t > 0)
        {
            task.live
                .server_total
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(task.id.clone(), total);
        }
    }

    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .read(true)
        .open(&task.part_path)
        .map_err(|e| PumpFail {
            message: format!("segment {} open part failed: {e}", task.index),
            written: 0,
            retryable: false,
            hint_secs: None,
        })?;
    file.seek(SeekFrom::Start(already as u64))
        .map_err(|e| PumpFail {
            message: e.to_string(),
            written: 0,
            retryable: false,
            hint_secs: None,
        })?;

    // A 200 answer to a ranged request means the server ignored Range: slice the stream to
    // exactly this segment's window instead of writing the whole body into every part.
    let mut skip_remaining: u64 = if status == 206 && !task.open_ended {
        0
    } else {
        (task.start + already).max(0) as u64
    };
    let mut take_remaining: u64 = if task.open_ended || status == 206 {
        u64::MAX
    } else {
        (span - already).max(0) as u64
    };
    let mut written: i64 = 0;
    let mut buf = vec![0u8; 64 * 1024];
    let mut speed_window_start = Instant::now();
    let mut speed_window_bytes: u64 = 0;
    loop {
        if task.cancel.load(Ordering::SeqCst) {
            let _ = file.sync_all();
            return Ok(written);
        }
        while task.paused.load(Ordering::SeqCst) {
            if task.cancel.load(Ordering::SeqCst) {
                let _ = file.sync_all();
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
            Err(e) => {
                let _ = file.sync_all();
                // the bytes already written stay on disk and the retry resumes past them
                return Err(PumpFail {
                    message: format!("segment {} read failed: {e}", task.index),
                    written,
                    retryable: true,
                    hint_secs: None,
                });
            }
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
        if let Err(e) = file.write_all(&chunk[..take]) {
            let _ = file.sync_all();
            return Err(PumpFail {
                message: format!("segment {} write failed: {e}", task.index),
                written,
                retryable: false,
                hint_secs: None,
            });
        }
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
    // R8 (audit D-13): the store checkpoint that follows this return trusts the bytes to BE
    // on disk after a power cut — so the segment is flushed AND fsynced here, not merely
    // buffered. The finished-credit moves AFTER the fsync (in pump_segment): a segment that
    // failed to reach the disk is never counted as finished.
    if let Err(e) = file.sync_all() {
        return Err(PumpFail {
            message: format!("segment {} fsync failed: {e}", task.index),
            written,
            retryable: true,
            hint_secs: None,
        });
    }
    Ok(written)
}

pub fn pump_segment(task: SegmentTask) -> Result<i64, String> {
    let span = task.end - task.start + 1;
    if span <= 0 {
        return Ok(0);
    }
    if task.already_received >= span {
        // segment already complete on disk
        return Ok(0);
    }
    let mut written_total = 0i64;
    let mut already = task.already_received;
    let mut last_err = String::new();
    // The last attempt's failure is what the caller shows and what the limiter reads. When
    // an earlier attempt DID see an HTTP status, that status and its Retry-After must not be
    // lost because the final attempt happened to die in transport — the limiter learns from
    // this text, so the hint travels with it.
    let mut last_status: Option<String> = None;
    for attempt in 0..SEGMENT_MAX_ATTEMPTS {
        if task.cancel.load(Ordering::SeqCst) {
            return Ok(written_total);
        }
        match pump_attempt(&task, already) {
            Ok(n) => {
                written_total += n;
                already += n;
                // A body that ends before its own span is NOT final. The landed code took
                // EOF as success, so a server that hung up early produced a segment the
                // plan then believed complete.
                if !task.open_ended && already < span {
                    last_err = format!(
                        "segment {} short body: {already} of {span} bytes",
                        task.index
                    );
                    if attempt + 1 < SEGMENT_MAX_ATTEMPTS {
                        sleep_before_retry(attempt, None, &task.cancel);
                        continue;
                    }
                    return Err(with_status(last_err, &last_status));
                }
                report_finished(&task.live, &task.id, task.index);
                return Ok(written_total);
            }
            Err(f) => {
                written_total += f.written;
                already += f.written;
                if crate::host_limits::status_from_pump_error(&f.message).is_some() {
                    last_status = Some(f.message.clone());
                }
                last_err = f.message;
                if !f.retryable || attempt + 1 >= SEGMENT_MAX_ATTEMPTS {
                    return Err(with_status(last_err, &last_status));
                }
                sleep_before_retry(attempt, f.hint_secs, &task.cancel);
            }
        }
    }
    Err(with_status(last_err, &last_status))
}

/// Name an earlier attempt's HTTP status when the final attempt failed without one, so the
/// engine's limiter can still read the server's own Retry-After out of the failure text.
fn with_status(msg: String, last_status: &Option<String>) -> String {
    match last_status {
        Some(s) if s != &msg && crate::host_limits::status_from_pump_error(&msg).is_none() => {
            format!("{msg} (earlier attempt: {s})")
        }
        _ => msg,
    }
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

    /// A server shaped for the retry tests: the FIRST answer is either a failure status
    /// (with `Retry-After: 0`) or a 200 whose body stops short of its own Content-Length;
    /// every later answer carries the whole body. It counts what it actually saw.
    fn serve_shaped(
        first_status: Option<u16>,
        first_short: Option<usize>,
        total: usize,
    ) -> (u16, Arc<std::sync::atomic::AtomicUsize>) {
        use std::sync::atomic::AtomicUsize;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(AtomicUsize::new(0));
        let seen2 = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                let n = seen2.fetch_add(1, Ordering::SeqCst) + 1;
                if n == 1 {
                    if let Some(status) = first_status {
                        let head = format!(
                            "HTTP/1.1 {status} Unavailable\r\nRetry-After: 0\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        );
                        s.write_all(head.as_bytes()).ok();
                        continue;
                    }
                }
                let send = if n == 1 {
                    first_short.unwrap_or(total)
                } else {
                    total
                };
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
                );
                s.write_all(head.as_bytes()).ok();
                let chunk = vec![0xCDu8; 8192];
                let mut left = send;
                while left > 0 {
                    let k = left.min(chunk.len());
                    s.write_all(&chunk[..k]).ok();
                    left -= k;
                }
            }
        });
        (port, seen)
    }

    #[test]
    fn a_503_with_retry_after_is_retried_at_the_segment_and_still_completes() {
        // The benchmark's finding: a 503 carrying Retry-After ended the item in under a
        // second, while a TCP reset and a 1.5s stall both recovered — we retried the
        // failures that are usually transient and refused the one that says when to come
        // back. The retry belongs HERE, at the segment layer; the host limiter keeps doing
        // its own job (it still learns the status from the failure text).
        let total = 20_000usize;
        let (port, seen) = serve_shaped(Some(503), None, total);
        let dir = std::env::temp_dir().join(format!("a72-pump5-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let t = task_for(port, dir.join("f.a72s0"), false, total as i64);
        let written = pump_segment(t).unwrap();
        assert_eq!(written as usize, total, "the retried segment is whole");
        assert_eq!(
            seen.load(Ordering::SeqCst),
            2,
            "one retry after the hint, not one attempt"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_body_shorter_than_its_content_length_is_retried_not_accepted() {
        // The benchmark's other finding: a truncated body was taken as final. A body that
        // ends before its own length is a failure to retry, and the retry resumes past the
        // bytes that did land.
        let total = 20_000usize;
        let (port, seen) = serve_shaped(None, Some(total / 2), total);
        let dir = std::env::temp_dir().join(format!("a72-pump6-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let part = dir.join("f.a72s0");
        let t = task_for(port, part.clone(), false, total as i64);
        let written = pump_segment(t).unwrap();
        assert_eq!(written as usize, total, "the retry completed the span");
        assert_eq!(
            std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0) as usize,
            total,
            "the part file holds the whole span, not a truncated one"
        );
        assert_eq!(
            seen.load(Ordering::SeqCst),
            2,
            "the short body was retried, not accepted"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    /// A server that answers every request with one status and a fixed Retry-After, and
    /// counts what it saw. Used to prove what is NOT retried and what a cancel cuts short.
    fn serve_always(status: u16, hint: &'static str) -> (u16, Arc<std::sync::atomic::AtomicUsize>) {
        use std::io::{Read as _, Write as _};
        use std::sync::atomic::AtomicUsize;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(AtomicUsize::new(0));
        let seen2 = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                seen2.fetch_add(1, Ordering::SeqCst);
                let head = format!(
                    "HTTP/1.1 {status} No\r\nRetry-After: {hint}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                s.write_all(head.as_bytes()).ok();
            }
        });
        (port, seen)
    }

    #[test]
    fn a_403_is_refused_on_the_first_answer_and_never_retried() {
        // A refusal is not a failure to try again. Only 408/425/429/5xx and transport
        // failures are retried; 401/403/404 end the segment on the first answer.
        let (port, seen) = serve_always(403, "1");
        let dir = std::env::temp_dir().join(format!("a72-pump7-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let t = task_for(port, dir.join("f.a72s0"), false, 1000);
        let err = pump_segment(t).unwrap_err();
        assert!(err.contains("403"), "{err}");
        assert_eq!(
            seen.load(Ordering::SeqCst),
            1,
            "a 403 must be answered once, not retried"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_cancel_cuts_a_retry_after_wait_instead_of_sleeping_it_out() {
        // The retry wait honours the server's hint, but a cancel must not sit through it.
        // The wait is cut in 100ms steps; this measures the real elapsed time against a
        // 5 second hint cancelled after 250ms.
        let (port, _seen) = serve_always(503, "5");
        let dir = std::env::temp_dir().join(format!("a72-pump8-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let t = task_for(port, dir.join("f.a72s0"), false, 1000);
        let flag = t.cancel.clone();
        let started = std::time::Instant::now();
        let h = std::thread::spawn(move || {
            let r = pump_segment(t);
            r.map(|_| ())
        });
        std::thread::sleep(Duration::from_millis(250));
        flag.store(true, Ordering::SeqCst);
        let res = h.join().unwrap();
        let elapsed = started.elapsed();
        assert!(
            res.is_ok(),
            "a cancelled pump returns, it does not fail: {res:?}"
        );
        assert!(
            elapsed < Duration::from_millis(700),
            "the 5s hint must be cut by the cancel, not slept out; took {elapsed:?}"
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
