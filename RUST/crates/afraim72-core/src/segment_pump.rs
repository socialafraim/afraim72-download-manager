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
    *live
        .received
        .lock()
        .unwrap()
        .entry(id.to_string())
        .or_insert(0) += n;
}

fn report_finished(live: &LiveCounters, id: &str, index: usize) {
    live.finished_segments
        .lock()
        .unwrap()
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
        return Err(format!("segment {} got HTTP {status}", task.index));
    }

    let mut file = std::fs::OpenOptions::new()
        .create(true)
        // explicit: the part file holds already-received bytes; truncating would destroy resume
        .truncate(false)
        .write(true)
        .read(true)
        .open(crate::paths::for_io(&task.part_path))
        .map_err(|e| format!("segment {} open part failed: {e}", task.index))?;
    clamp_part_to_counted(&mut file, task.already_received.max(0) as u64)
        .map_err(|e| format!("segment {} clamp part failed: {e}", task.index))?;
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
            Err(e) => {
                // Audit item 15 (mid-stream disconnect): reqwest reports a dropped
                // connection as a read error, not as EOF. The bytes that did arrive must
                // reach the disk and stay counted before the failure is reported, or the
                // next attempt would ask for bytes we already hold and the store would
                // count bytes that are not in the part file.
                let _ = file.flush().and_then(|_| file.sync_data());
                // bytes written here are no longer in flight: subtract them so the live
                // counter cannot drift upward on every failed attempt
                task.live
                    .in_flight
                    .fetch_sub(written as u64, Ordering::SeqCst);
                return Err(format!(
                    "segment {} read failed after {written} bytes: {e}",
                    task.index
                ));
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
    // The bytes must be ON the disk before the store counts them: a cut that leaves
    // received=N over a shorter file is the silent gap this closes (audit item 13).
    if let Err(e) = file.flush().and_then(|_| file.sync_data()) {
        task.live
            .in_flight
            .fetch_sub(written as u64, Ordering::SeqCst);
        return Err(format!("segment {} sync failed: {e}", task.index));
    }
    // Audit item 15 (mid-stream disconnect): a body that ended early is NOT a finished
    // segment. This used to report every pump as finished, so a server that closed the
    // socket halfway made the engine count the segment as done and assemble a file with
    // a hole in it. The bytes that did arrive are on disk and in the store's count, and
    // the next request continues from there with `Range: bytes=<count>-`.
    let complete =
        task.open_ended || task.already_received + written >= (task.end - task.start + 1);
    if complete {
        report_finished(&task.live, &task.id, task.index);
    }
    Ok(written)
}

/// A part may never hold MORE than the store counted: a stale tail past the resume point
/// would sit between the resumed bytes and the ones written now. Returns whether the file
/// was shortened. It never extends — `set_len` to a larger size would zero-fill the exact
/// silent gap this function exists to close (audit item 13).
fn clamp_part_to_counted(file: &mut std::fs::File, counted: u64) -> std::io::Result<bool> {
    let on_disk = file.metadata().map(|m| m.len()).unwrap_or(0);
    if on_disk > counted {
        file.set_len(counted)?;
        return Ok(true);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_clamped_down_to_the_counted_bytes_and_never_extended() {
        // Audit item 13: the store counts bytes, the disk holds what survived the cut.
        // A part may be shortened to the count, never grown to it: growing would
        // zero-fill exactly the silent gap this guards against.
        let d = std::env::temp_dir().join(format!("a72-clamp-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("part.a72s0");
        std::fs::write(&p, vec![7u8; 10]).unwrap();
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .read(true)
            .open(&p)
            .unwrap();
        assert!(
            clamp_part_to_counted(&mut f, 4).unwrap(),
            "a longer part is shortened"
        );
        assert_eq!(std::fs::metadata(&p).unwrap().len(), 4);
        assert!(
            !clamp_part_to_counted(&mut f, 8).unwrap(),
            "a short part is left alone"
        );
        assert_eq!(
            std::fs::metadata(&p).unwrap().len(),
            4,
            "set_len must never extend the file with zeros"
        );
        assert!(
            !clamp_part_to_counted(&mut f, 4).unwrap(),
            "an equal part is untouched"
        );
        std::fs::remove_dir_all(&d).ok();
    }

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

    /// Audit item 15, scenario 1: the server closes the socket in the MIDDLE of the body.
    /// What arrived must be committed and on disk, the segment must NOT be reported as
    /// finished, and the next request must continue with `Range: bytes=<count>-`.
    #[test]
    fn a_disconnect_in_the_middle_of_the_body_commits_the_bytes_and_resumes_from_there() {
        use std::io::{BufRead, BufReader, Write as _};
        let payload: Arc<Vec<u8>> = Arc::new((0..50_000u32).map(|i| (i % 251) as u8).collect());
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let ranges: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let ranges2 = ranges.clone();
        let payload2 = payload.clone();
        std::thread::spawn(move || {
            let mut first = true;
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let mut range = String::new();
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).is_err() || h.trim_end().is_empty() {
                        break;
                    }
                    if h.to_ascii_lowercase().starts_with("range:") {
                        range = h.trim_end().to_string();
                    }
                }
                ranges2.lock().unwrap().push(range.clone());
                let mut s = stream;
                let p = payload2.clone();
                let start: usize = range
                    .to_ascii_lowercase()
                    .strip_prefix("range: bytes=")
                    .and_then(|spec| spec.split_once('-').map(|(a, _)| a.parse().unwrap_or(0)))
                    .unwrap_or(0);
                let slice = &p[start.min(p.len())..];
                let head = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    start,
                    p.len() - 1,
                    p.len(),
                    slice.len()
                );
                let _ = s.write_all(head.as_bytes());
                if first {
                    first = false;
                    // half of the promised body, then the socket dies
                    let cut = slice.len() / 2;
                    let _ = s.write_all(&slice[..cut]);
                    let _ = s.flush();
                    continue; // dropping `s` closes the connection with the body unfinished
                }
                let _ = s.write_all(slice);
                let _ = s.flush();
            }
        });
        let dir = std::env::temp_dir().join(format!("a72-pump-cut-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let part = dir.join("f.a72s0");
        let span = payload.len() as i64;
        let t = task_for(port, part.clone(), false, span);
        let live = t.live.clone();
        let err = pump_segment(t).unwrap_err();
        assert!(
            err.contains("read failed after"),
            "a socket that dies mid-body is a named failure, got: {err}"
        );
        let first_written = std::fs::metadata(&part).unwrap().len() as i64;
        assert!(
            first_written > 0 && first_written < span,
            "the bytes that arrived before the cut are on disk, got {first_written} of {span}"
        );
        assert_eq!(
            live.received
                .lock()
                .unwrap()
                .get("test-item")
                .copied()
                .unwrap_or(0),
            first_written,
            "the store count matches what is on the disk, not what was promised"
        );
        assert_eq!(
            std::fs::metadata(&part).unwrap().len(),
            first_written as u64,
            "the bytes that arrived are on disk"
        );
        assert!(
            live.finished_segments
                .lock()
                .unwrap()
                .get("test-item")
                .map(|s| s.is_empty())
                .unwrap_or(true),
            "a body that ended early must never be reported as a finished segment"
        );
        // the next request continues exactly where the socket died
        let mut t2 = task_for(port, part.clone(), false, span);
        t2.already_received = first_written;
        let rest = pump_segment(t2).unwrap();
        assert_eq!(
            first_written + rest,
            span,
            "the remainder completes the span"
        );
        let got = std::fs::read(&part).unwrap();
        assert_eq!(
            got, *payload,
            "the resumed file is the source byte for byte"
        );
        let seen = ranges.lock().unwrap().clone();
        assert!(seen.len() >= 2, "{seen:?}");
        assert_eq!(
            seen[0].to_ascii_lowercase(),
            format!("range: bytes=0-{}", span - 1),
            "{seen:?}"
        );
        assert_eq!(
            seen[1].to_ascii_lowercase(),
            format!("range: bytes={first_written}-{}", span - 1),
            "the resume continues at the committed byte: {seen:?}"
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
