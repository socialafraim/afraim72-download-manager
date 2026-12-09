//! `a72-lt-loopback-multifile` — Rust port of `crates/tools/lt_loopback_multifile.py`
//! (R5-TR-A-E, 215 lines) — the REAL multi-file loopback swarm proof, now running the
//! workspace's OWN native engine (`afraim72-core`) instead of python-libtorrent.
//!
//! # What the python tool did → what this bin does
//!
//! | crates/tools/lt_loopback_multifile.py | here |
//! |---|---|
//! | fixture bytes `alpha[k]=k%251`, `beta[k]=255-(k%253)`, piece 16384 → 2 pieces, piece 1 SPANS both files (L44-L52) | the very same patterns, built by [`alpha_bytes`]/[`beta_bytes`] and cross-checked against the engine's own fixture builder `afraim72_core::torrent_meta::hand_built_multi_file_torrent` (documented around torrent_meta.rs:504) |
//! | real .torrent via `lt.create_torrent` + `set_piece_hashes` (L109-L129) | the engine fixture's bencoded document ([`MultiFileFixture::doc`]) written verbatim to `mfx.torrent`, then re-parsed through the REAL parser `torrent_meta::from_bytes` — the SHA-1 piece hashes are the fixture's own |
//! | real libtorrent seeder session on 127.0.0.1 (L132-L143) | a REAL `TorrentManager` job seeded through `TorrentManager::seed()` — which refuses to serve until every piece SHA-1-verifies from disk, then binds a real BitTorrent listener |
//! | `leech.connect_peer(("127.0.0.1", seed_port))` (L156) | a minimal REAL loopback HTTP tracker ([`LoopTracker`], BEP 3 announce subset) — the native engine discovers peers through trackers, not direct connects; the seeder announces itself to it via `seed()`, the leecher discovers the seeder through a real announce |
//! | `leech.file_priority(1, 0)` — libtorrent's 0 = SKIP (L154-L155) | `TorrentManager::set_files_priority(infohash, [(1, SKIP)])` with `torrent_files::SKIP = -1` (the engine's do-not-download value); `file_priority(0, 4)` = Normal is the engine default |
//! | phase 1: alpha byte-exact, beta not downloaded (L145-L182) | phase 1 of [`swarm_body`]: alpha SHA-256-verified byte-exact, beta must be absent/empty — a full copy while skipped is a FAIL |
//! | phase 2: re-prioritize beta → completes and matches (L184-L207) | phase 2 of [`swarm_body`]: the same observable result (beta byte-exact SHA-256) |
//!
//! # Honest divergences (documented, not hidden)
//!
//! - **Engine identity**: the python tool used libtorrent as an INDEPENDENT peer
//!   implementation cross-checking the native engine. The Rust port uses the native
//!   engine on BOTH sides of the loopback swarm — same-implementation seeding. Whether
//!   to spend a cross-implementation seeding story (e.g. a libtorrent python peer
//!   against the native seeder) is a FUTURE OWNER DECISION; nothing here claims it.
//! - **Phase 2 is a fresh job**: the python re-prioritized the live libtorrent handle
//!   in place. The native manager marks a multi-file job `Completed` when the WANTED
//!   piece set verified and its worker never re-enters the download loop, so phase 2
//!   registers a fresh leech job over the SAME download folder while the seed keeps
//!   running — the observable contract (beta completes, byte-exact) is identical.
//! - **file_progress**: the python polled libtorrent's per-file progress counters; the
//!   native manager exposes no per-file counter, so the port reports the DISK truth
//!   (bytes present per file, capped at the file size) — what the counters claim,
//!   measured at the only place that cannot lie.
//! - **Full swarm run = CLI action only**: `cargo test` runs only the fast fixture and
//!   tracker tests below; the swarm itself needs sockets, threads and wall time and
//!   runs exclusively through this binary (the python tool had no test either).
//!
//! # CLI (the python tool took no flags)
//!
//! ```text
//! a72-lt-loopback-multifile [--timeout-secs N]     # default 120 (the python wait_for budget)
//! ```
//! Exit 0 = `RESULT: PASS`, 1 = FAIL. Every printed fact is measured, never invented.

use std::collections::BTreeMap;
use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use afraim72_core::integrity::sha256_hex;
use afraim72_core::torrent_files::SKIP;
use afraim72_core::torrent_manager::TorrentManager;
use afraim72_core::torrent_meta::{
    self, encode, from_bytes, BValue, MultiFileFixture, TorrentMeta,
};

/// The documented fixture constants (python L38-L41, torrent_meta.rs:504-L511).
const ALPHA_SIZE: usize = 20000;
const BETA_SIZE: usize = 12768;
const PIECE_SIZE: usize = 16384;
const NAME: &str = "mfx-root";
const TRACKER_INTERVAL: i64 = 60;

/// python `alpha_bytes` (L44-L46): `bytes(k % 251 for k in range(20000))` — identical
/// pattern to torrent_meta.rs::hand_built_multi_file_torrent.
fn alpha_bytes() -> Vec<u8> {
    (0..ALPHA_SIZE).map(|k| (k % 251) as u8).collect()
}

/// python `beta_bytes` (L49-L51): `bytes(255 - (k % 253) for k in range(12768))`.
fn beta_bytes() -> Vec<u8> {
    (0..BETA_SIZE).map(|k| (255 - (k % 253)) as u8).collect()
}

/// The swarm fixture: the engine's hand-built multi-file torrent, cross-checked here
/// against the python patterns byte-for-byte (the python fixture assertion, L100).
fn fixture() -> MultiFileFixture {
    let fx = torrent_meta::hand_built_multi_file_torrent();
    assert_eq!(
        fx.alpha,
        alpha_bytes(),
        "alpha pattern matches the python tool"
    );
    assert_eq!(
        fx.beta,
        beta_bytes(),
        "beta pattern matches the python tool"
    );
    fx
}

/// The per-info_hash peer table one real tracker keeps: `(port, left)` per announced
/// peer; a `stopped` event removes the peer.
type PeerTable = BTreeMap<String, Vec<(u16, i64)>>;

/// A minimal REAL loopback HTTP tracker (BEP 3 announce subset): records announced
/// peers per info_hash (the `port` announce param; port 0 is ignored as unusable) and
/// answers every GET with a bencoded `d8:completei…e10:incompletei…8:intervali…e5:peers
/// <compact 4-byte ip + 2-byte port>e` reply — the same reply shape the engine's own
/// loop-tracker test double produces. The python tool did not need this (libtorrent
/// takes a direct `connect_peer`); the native engine discovers peers through trackers.
pub struct LoopTracker {
    pub url: String,
    pub port: u16,
    table: Arc<Mutex<PeerTable>>,
    stop: Arc<AtomicBool>,
}

impl LoopTracker {
    /// Binds 127.0.0.1:0, spawns the accept loop, returns the announce URL.
    pub fn start() -> LoopTracker {
        let listener = TcpListener::bind("127.0.0.1:0").expect("loopback tracker bind");
        let port = listener.local_addr().expect("tracker addr").port();
        let table: Arc<Mutex<PeerTable>> = Arc::new(Mutex::new(BTreeMap::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (t2, s2) = (table.clone(), stop.clone());
        std::thread::Builder::new()
            .name("a72-lt-loop-tracker".into())
            .spawn(move || tracker_accept_loop(listener, t2, s2))
            .expect("spawn tracker thread");
        LoopTracker {
            url: format!("http://127.0.0.1:{port}/announce"),
            port,
            table,
            stop,
        }
    }

    /// The peers the tracker currently holds for one infohash (for the honest log line).
    pub fn peers_for(&self, infohash_hex: &str) -> Vec<u16> {
        self.table
            .lock()
            .map(|t| {
                t.get(infohash_hex)
                    .map(|v| v.iter().map(|(p, _)| *p).collect())
                    .unwrap_or_default()
            })
            .unwrap_or_default()
    }
}

impl Drop for LoopTracker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // one connect to wake the accept loop out of a poll-sleep
        let _ = TcpStream::connect(("127.0.0.1", self.port));
    }
}

fn tracker_accept_loop(listener: TcpListener, table: Arc<Mutex<PeerTable>>, stop: Arc<AtomicBool>) {
    listener.set_nonblocking(true).ok();
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let t2 = table.clone();
                std::thread::spawn(move || {
                    let _ = tracker_reply(stream, &t2);
                });
            }
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// Reads one HTTP announce request, records the peer, answers with the current
/// swarm state for that info_hash.
fn tracker_reply(mut s: TcpStream, table: &Arc<Mutex<PeerTable>>) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(10)))?;
    s.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 2048];
    loop {
        let n = s.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() > 16384 {
            break;
        }
    }
    let head = String::from_utf8_lossy(&buf);
    let request_target = head.split_whitespace().nth(1);
    let query: Option<String> = request_target
        .and_then(|t| t.split_once('?'))
        .map(|(_, q)| q.to_string());
    let Some(query) = query else {
        let body = encode(&BValue::Dict(vec![(
            b"failure reason".to_vec(),
            BValue::Bytes(b"announce query missing".to_vec()),
        )]));
        return http_reply(&mut s, &body);
    };
    let mut params: BTreeMap<&str, Vec<u8>> = BTreeMap::new();
    for kv in query.split('&') {
        if let Some((k, v)) = kv.split_once('=') {
            params.insert(k, percent_decode(v));
        }
    }
    let infohash = params.get("info_hash").map(hex::encode).unwrap_or_default();
    let port_param: u16 = params
        .get("port")
        .and_then(|p| std::str::from_utf8(p).ok())
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    let left: i64 = params
        .get("left")
        .and_then(|p| std::str::from_utf8(p).ok())
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    let event = params
        .get("event")
        .map(|e| String::from_utf8_lossy(e).into_owned())
        .unwrap_or_default();
    if !infohash.is_empty() && port_param != 0 {
        // port 0 is an unusable peer (a job that has not bound a listener yet) — ignored
        let mut t = table.lock().expect("tracker table lock");
        let entry = t.entry(infohash.clone()).or_default();
        if event == "stopped" {
            entry.retain(|(p, _)| *p != port_param);
        } else if !entry.iter().any(|(p, _)| *p == port_param) {
            entry.push((port_param, left));
        }
    }
    let (peers, complete, incomplete) = {
        let t = table.lock().expect("tracker table lock");
        let entry = t.get(&infohash);
        let mut compact = Vec::new();
        let mut complete = 0i64;
        let mut incomplete = 0i64;
        for (p, l) in entry.into_iter().flatten() {
            if *l == 0 {
                complete += 1;
            } else {
                incomplete += 1;
            }
            compact.extend_from_slice(&[127, 0, 0, 1]);
            compact.extend_from_slice(&p.to_be_bytes());
        }
        (compact, complete, incomplete)
    };
    let body = encode(&BValue::Dict(vec![
        (b"complete".to_vec(), BValue::Int(complete)),
        (b"incomplete".to_vec(), BValue::Int(incomplete)),
        (b"interval".to_vec(), BValue::Int(TRACKER_INTERVAL)),
        (b"peers".to_vec(), BValue::Bytes(peers)),
    ]));
    http_reply(&mut s, &body)
}

fn http_reply(s: &mut TcpStream, body: &[u8]) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.0 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes())?;
    s.write_all(body)?;
    s.flush()
}

/// `%XX` percent-decoding for the announce query values, returned as RAW BYTES —
/// `info_hash` travels as 20 arbitrary bytes and must never pass through a UTF-8
/// lossy conversion (bytes ≥ 0x80 would be silently replaced with U+FFFD, so the
/// tracker would index the swarm under a corrupted infohash). `port`/`left`/`event`
/// are decoded from these bytes as ASCII text where the caller needs them.
fn percent_decode(v: &str) -> Vec<u8> {
    let bytes = v.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

/// What [`prepare_swarm_files`] hands to the swarm: the parsed meta plus where the
/// `.torrent` document was written (both printed honestly).
struct SwarmFiles {
    meta: TorrentMeta,
    torrent_file: PathBuf,
}

/// Writes the seeder's REAL files (`work/<NAME>/alpha.bin` +
/// `work/<NAME>/nested/beta.bin`) and the real `.torrent` document
/// (`work/mfx.torrent`), then re-parses the document through the real parser — the
/// metainfo the whole swarm runs on (python L98-L129).
fn prepare_swarm_files(work: &Path, fx: &MultiFileFixture) -> Result<SwarmFiles, String> {
    let seed_dir = work.join(NAME);
    std::fs::create_dir_all(seed_dir.join("nested"))
        .map_err(|e| format!("cannot create the seed layout: {e}"))?;
    std::fs::write(seed_dir.join("alpha.bin"), &fx.alpha)
        .map_err(|e| format!("cannot write alpha.bin: {e}"))?;
    std::fs::write(seed_dir.join("nested").join("beta.bin"), &fx.beta)
        .map_err(|e| format!("cannot write nested/beta.bin: {e}"))?;
    let torrent_file = work.join("mfx.torrent");
    std::fs::write(&torrent_file, &fx.doc).map_err(|e| format!("cannot write mfx.torrent: {e}"))?;
    // the .torrent is parsed back through the REAL parser, not trusted from memory
    let doc_bytes =
        std::fs::read(&torrent_file).map_err(|e| format!("cannot re-read mfx.torrent: {e}"))?;
    let meta = from_bytes(&doc_bytes).map_err(|e| format!("mfx.torrent does not parse: {e}"))?;
    Ok(SwarmFiles { meta, torrent_file })
}

/// Bytes of one fixture file present on disk, capped at its real size — the honest
/// stand-in for libtorrent's `file_progress()` counter (see module divergences).
fn file_progress_bytes(path: &Path, full_size: usize) -> usize {
    std::fs::metadata(path)
        .map(|m| m.len() as usize)
        .unwrap_or(0)
        .min(full_size)
}

/// Polls `manager.details(id)` until the job reaches `Completed`/`Failed` or the
/// deadline expires (python `wait_for`, L82-L91, at the same 0.2 s cadence).
fn wait_for_terminal(mgr: &TorrentManager, id: &str, timeout: Duration) -> Result<String, String> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(s) = mgr.details(id) {
            if s.state == "Completed" || s.state == "Failed" {
                return Ok(s.state);
            }
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "timeout after {}s waiting for job {id} to reach a terminal state (python wait_for budget exhausted)",
                timeout.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Polls the REAL disk until `beta.bin` carries its full payload (python L190-L196:
/// "poll the REAL file, not the counter").
fn wait_beta_on_disk(beta_path: &Path, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if file_progress_bytes(beta_path, BETA_SIZE) == BETA_SIZE {
            return true;
        }
        if Instant::now() >= deadline {
            return file_progress_bytes(beta_path, BETA_SIZE) == BETA_SIZE;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Registers a leech job against `tracker_url` in `leech_dir`, paused, applies
/// `(index, priority)` file selections, then resumes — the pause/configure/resume
/// ordering makes the selection deterministic (the download path re-reads the stored
/// priorities at the start of each download round, torrent_manager.rs:1563-1576).
fn add_leech_job(
    mgr: &TorrentManager,
    meta: &TorrentMeta,
    tracker_url: &str,
    leech_dir: &Path,
    priorities: &[(usize, i32)],
) -> Result<String, String> {
    let mut job_meta = meta.clone();
    // python L152: `latp.trackers = []` + a direct connect_peer; the engine's route is
    // a real announce, so the job carries exactly this loopback tracker.
    job_meta.trackers = vec![tracker_url.to_string()];
    let dir = leech_dir.to_str().ok_or("leech dir is not valid UTF-8")?;
    let id = mgr.add_from_meta(job_meta, dir)?;
    mgr.pause(&id)?; // deterministic configuration window (worker generation bumped)
    mgr.set_files_priority(&meta.infohash, priorities.to_vec())?;
    mgr.resume(&id)?;
    Ok(id)
}

/// The whole loopback swarm (python `main`, L94-L211). Every print is a measurement.
/// Returns `Err(msg)` on the first honest failure; `Ok(())` after `RESULT: PASS`.
fn swarm_body(work: &Path, timeout: Duration) -> Result<(), String> {
    // ── 1. fixture bytes + real metainfo (python L98-L129) ────────────────────────
    let fx = fixture();
    let total = ALPHA_SIZE + BETA_SIZE; // 32768 = 2 pieces of 16384
    let prepared = prepare_swarm_files(work, &fx)?;
    let meta = prepared.meta;
    println!(
        "torrent=2 files alpha.bin({ALPHA_SIZE}) + nested/beta.bin({BETA_SIZE}) piece_size={PIECE_SIZE} pieces={} total={total}",
        meta.pieces.len()
    );
    println!("infohash={}", meta.infohash);
    println!("torrent_file={}", prepared.torrent_file.display());

    // ── 2. the loopback tracker (the engine's peer-discovery route) ───────────────
    let tracker = LoopTracker::start();
    println!(
        "tracker={} (loopback BEP 3 announce; the python tool connect_peer'ed directly — documented divergence)",
        tracker.url
    );

    // ── 3. real seeder: verify-from-disk, then serve (python L132-L143) ───────────
    let seeder = TorrentManager::new(4);
    let mut seed_meta = meta.clone();
    seed_meta.trackers = vec![tracker.url.clone()];
    let seed_id = seeder
        .add_from_meta(
            seed_meta,
            work.to_str().ok_or("work dir is not valid UTF-8")?,
        )
        .map_err(|e| format!("seeder job refused: {e}"))?;
    seeder
        .pause(&seed_id)
        .map_err(|e| format!("seeder pause failed: {e}"))?;
    let seed_port = seeder
        .seed(&seed_id)
        .map_err(|e| format!("seeder seed() refused: {e}"))?;
    let seed_state = seeder
        .details(&seed_id)
        .map(|s| s.state)
        .unwrap_or_default();
    println!("seeder listening on 127.0.0.1:{seed_port} (state={seed_state})");

    // ── 4. leech with file priority SKIP on beta.bin (python L145-L182) ───────────
    let leech_dir = work.join("leech");
    std::fs::create_dir_all(&leech_dir).map_err(|e| format!("cannot create the leech dir: {e}"))?;
    let leecher = TorrentManager::new(4);
    let leech_id = add_leech_job(&leecher, &meta, &tracker.url, &leech_dir, &[(1, SKIP)])
        .map_err(|e| format!("leecher job refused: {e}"))?;
    let stored = leecher
        .files_priority(&meta.infohash)
        .map_err(|e| format!("cannot read back the stored priorities: {e}"))?;
    if stored != vec![2, SKIP] {
        return Err(format!(
            "stored file priorities are {stored:?}, expected [2, -1] (alpha Normal, beta SKIP) — refusing to measure a wrong selection"
        ));
    }
    let state1 = wait_for_terminal(&leecher, &leech_id, timeout)?;
    let s1 = leecher.details(&leech_id).ok_or("leech job vanished")?;
    let alpha_path = leech_dir.join(NAME).join("alpha.bin");
    let beta_path = leech_dir.join(NAME).join("nested").join("beta.bin");
    let alpha_prog = file_progress_bytes(&alpha_path, ALPHA_SIZE);
    let beta_prog = file_progress_bytes(&beta_path, BETA_SIZE);
    let ok_phase1 = state1 == "Completed" && alpha_prog == ALPHA_SIZE;
    println!(
        "phase1 skip-beta: finished={} file_progress=[{alpha_prog}/{ALPHA_SIZE}, {beta_prog}/{BETA_SIZE}] ok={ok_phase1} (state={}) error={:?}",
        s1.state == "Completed",
        s1.state,
        s1.error
    );
    if !ok_phase1 {
        return Err(format!(
            "phase1 FAIL: state={} alpha on disk {alpha_prog}/{ALPHA_SIZE} (job error: {:?})",
            s1.state, s1.error
        ));
    }
    let got_alpha = std::fs::read(&alpha_path)
        .map_err(|e| format!("phase1 FAIL: alpha.bin unreadable: {e}"))?;
    let match_alpha = got_alpha == fx.alpha;
    println!(
        "file[0] alpha.bin sha256 {} (expected {})",
        if match_alpha { "MATCH" } else { "MISMATCH" },
        sha256_hex(&fx.alpha)
    );
    if !match_alpha {
        return Err("phase1 FAIL: alpha.bin bytes differ from the fixture".into());
    }
    match std::fs::read(&beta_path) {
        Err(_) => {
            println!("file[1] beta.bin ABSENT on disk (priority {SKIP} honored — never created)")
        }
        Ok(v) if v.is_empty() => {
            println!(
                "file[1] beta.bin EMPTY on disk (priority {SKIP} honored — payload never written)"
            )
        }
        Ok(v) if v == fx.beta => {
            return Err("file[1] beta.bin UNEXPECTED full copy while skipped — FAIL".into());
        }
        Ok(v) => println!(
            "file[1] beta.bin placeholder of {} bytes (not the payload) — skipped honestly",
            v.len()
        ),
    }

    // ── 5. beta back to Normal → it completes and matches (python L184-L207) ──────
    // Divergence: the python re-prioritized the live handle; the native manager's
    // completed job never re-enters the download loop, so this is a FRESH job over
    // the same folder while the seed keeps running (module docs, divergence 2).
    let _ = leecher.remove(&leech_id);
    let leech_id2 = add_leech_job(&leecher, &meta, &tracker.url, &leech_dir, &[(0, 2), (1, 2)])
        .map_err(|e| format!("phase2 job refused: {e}"))?;
    let state2 = wait_for_terminal(&leecher, &leech_id2, timeout)?;
    let s2 = leecher.details(&leech_id2).ok_or("phase2 job vanished")?;
    let ok_phase2 = state2 == "Completed";
    let beta_on_disk = wait_beta_on_disk(&beta_path, Duration::from_secs(60));
    let alpha_prog2 = file_progress_bytes(&alpha_path, ALPHA_SIZE);
    let beta_prog2 = file_progress_bytes(&beta_path, BETA_SIZE);
    println!(
        "phase2 unskip-beta: finished={} file_progress=[{alpha_prog2}/{ALPHA_SIZE}, {beta_prog2}/{BETA_SIZE}] ok={ok_phase2} beta_on_disk={beta_on_disk} (state={}) error={:?}",
        s2.state == "Completed",
        s2.state,
        s2.error
    );
    let got_beta =
        std::fs::read(&beta_path).map_err(|e| format!("phase2 FAIL: beta.bin unreadable: {e}"))?;
    let match_beta = got_beta == fx.beta;
    println!(
        "file[1] beta.bin sha256 {} (expected {})",
        if match_beta { "MATCH" } else { "MISMATCH" },
        sha256_hex(&fx.beta)
    );
    if !beta_on_disk {
        return Err("phase2 FAIL: beta.bin never reached its full size on disk".into());
    }
    if !(ok_phase2 && match_beta) {
        return Err("phase2 FAIL".into());
    }
    let _ = leecher.remove(&leech_id2);
    let _ = seeder.remove(&seed_id);
    println!(
        "tracker swarm members at end: {:?}",
        tracker.peers_for(&meta.infohash)
    );
    println!("RESULT: PASS");
    Ok(())
}

/// The CLI action: fresh temp workspace (python `tempfile.mkdtemp`, L96), run, then
/// the `finally: shutil.rmtree(work)` cleanup (L210-L211) — best effort either way.
fn run_swarm(timeout: Duration) -> Result<(), String> {
    println!("engine=afraim72-core (native Rust BitTorrent engine; the python tool ran libtorrent as an independent peer — cross-implementation seeding is a future owner decision)");
    let work = work_dir()?;
    println!("work={}", work.display());
    let outcome = swarm_body(&work, timeout);
    let cleaned = std::fs::remove_dir_all(&work).is_ok();
    if !cleaned {
        println!(
            "cleanup: work dir {} could not be fully removed (kept for inspection)",
            work.display()
        );
    }
    outcome
}

/// Fresh temp workspace root, unique per process.
fn work_dir() -> Result<PathBuf, String> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let base =
        std::env::temp_dir().join(format!("afraim72-lt-mf-{}-{}", std::process::id(), nanos));
    std::fs::create_dir_all(&base).map_err(|e| format!("cannot create the work dir: {e}"))?;
    Ok(base)
}

fn print_usage() {
    println!("usage: a72-lt-loopback-multifile [--timeout-secs N]");
    println!("runs the REAL multi-file loopback swarm on the native engine: seed → leech (beta skipped) → verify alpha byte-exact → unskip beta → verify byte-exact. Exit 0 = PASS, 1 = FAIL. Default per-phase timeout 120 s (the python wait_for budget).");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut timeout_secs: u64 = 120;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--timeout-secs" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("a72-lt-loopback-multifile: --timeout-secs needs a value");
                    std::process::exit(1);
                };
                match v.parse::<u64>() {
                    Ok(n) if n > 0 => timeout_secs = n,
                    _ => {
                        eprintln!("a72-lt-loopback-multifile: --timeout-secs must be a positive integer, got {v}");
                        std::process::exit(1);
                    }
                }
                i += 1;
            }
            "--help" | "-h" => {
                print_usage();
                return;
            }
            other => {
                eprintln!(
                    "a72-lt-loopback-multifile: unknown argument {other} (--help shows usage)"
                );
                std::process::exit(1);
            }
        }
        i += 1;
    }
    if let Err(msg) = run_swarm(Duration::from_secs(timeout_secs)) {
        println!("RESULT: FAIL");
        eprintln!("a72-lt-loopback-multifile: {msg}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha1::{Digest as _, Sha1};
    use sha2::Sha256;
    use std::net::SocketAddr;

    /// The fixture byte patterns are exactly the documented ones (python L44-L51 /
    /// torrent_meta.rs:504-L511): sizes 20000/12768, `alpha[k]=k%251`,
    /// `beta[k]=255-(k%253)`, total 32768 = 2 pieces of 16384, and piece 1 SPANS both
    /// files (alpha tail 3616 B + beta head 12768 B).
    #[test]
    fn fixture_byte_patterns_match_the_documented_patterns() {
        let alpha = alpha_bytes();
        let beta = beta_bytes();
        assert_eq!(alpha.len(), ALPHA_SIZE);
        assert_eq!(beta.len(), BETA_SIZE);
        for k in [0usize, 1, 250, 251, 999, 5000, 19999] {
            assert_eq!(alpha[k], (k % 251) as u8, "alpha[{k}] = k % 251");
        }
        for k in [0usize, 1, 252, 253, 999, 6000, 12767] {
            assert_eq!(
                beta[k],
                (255 - (k % 253)) as u8,
                "beta[{k}] = 255 - (k % 253)"
            );
        }
        // spanning-piece arithmetic: alpha's tail + beta's head fill piece 1 exactly
        assert_eq!(ALPHA_SIZE + BETA_SIZE, 2 * PIECE_SIZE);
        assert_eq!(ALPHA_SIZE % PIECE_SIZE, 3616, "alpha tail inside piece 1");
        assert_eq!(
            (ALPHA_SIZE % PIECE_SIZE) + BETA_SIZE,
            PIECE_SIZE,
            "piece 1 spans both files (alpha tail 3616 B + beta head 12768 B)"
        );
        // the engine's own fixture builder agrees byte-for-byte
        let fx = torrent_meta::hand_built_multi_file_torrent();
        assert_eq!(fx.alpha, alpha);
        assert_eq!(fx.beta, beta);
        assert_eq!(fx.piece_len, PIECE_SIZE);
        assert_eq!(fx.meta.name, NAME);
    }

    /// The metainfo really carries the SHA-1 piece hashes of the payload chunks: the
    /// parsed meta's `pieces` must equal SHA-1 over each 16384-byte chunk of the
    /// contiguous payload (python: `lt.set_piece_hashes` + `t.generate()`, L118-L121).
    #[test]
    fn metainfo_piece_hashes_match_sha1_of_payload_chunks() {
        let fx = fixture();
        let payload = &fx.payload;
        assert_eq!(payload.len(), ALPHA_SIZE + BETA_SIZE);
        assert_eq!(fx.meta.pieces.len(), 2);
        for (index, want) in fx.meta.pieces.iter().enumerate() {
            let begin = index * PIECE_SIZE;
            let end = ((index + 1) * PIECE_SIZE).min(payload.len());
            let got = Sha1::digest(&payload[begin..end]);
            assert_eq!(
                got.as_slice(),
                want,
                "piece {index} hash matches the payload chunk"
            );
        }
        // the written .torrent document round-trips through the REAL parser and keeps
        // the documented shape (2 files, nested path, piece length, infohash)
        let work = work_dir().expect("work dir");
        let prepared = prepare_swarm_files(&work, &fx).expect("swarm files");
        let m = &prepared.meta;
        assert_eq!(m.files.len(), 2);
        assert_eq!(m.files[0].name, "alpha.bin");
        assert_eq!(m.files[0].size, ALPHA_SIZE as i64);
        assert_eq!(m.files[1].name, "nested/beta.bin");
        assert_eq!(m.files[1].size, BETA_SIZE as i64);
        assert_eq!(m.piece_length, PIECE_SIZE as i32);
        assert_eq!(m.total_size, (ALPHA_SIZE + BETA_SIZE) as i64);
        assert!(
            m.from_files_list,
            "a files-list document is the multi-file route"
        );
        assert_eq!(m.infohash, fx.meta.infohash);
        assert!(prepared.torrent_file.is_file());
        let _ = std::fs::remove_dir_all(&work);
    }

    /// The loop tracker really speaks the BEP 3 announce subset the engine parses: a
    /// raw HTTP GET announce is answered with a bencoded reply whose `peers` field
    /// parses back through the REAL compact-peer parser, a `left=0` announce counts as
    /// a seed (`complete`), and a `stopped` announce removes the peer.
    #[test]
    fn loop_tracker_answers_a_real_announce_the_engine_can_parse() {
        let tracker = LoopTracker::start();
        let ih = "11223344556677889900aabbccddeeff00112233";
        let raw_ih = hex::decode(ih).expect("20-byte infohash");
        let encoded: String = raw_ih.iter().map(|b| format!("%{b:02X}")).collect();
        let req = format!(
            "GET /announce?info_hash={encoded}&peer_id=-AF72-TESTPEER00001&port=40401&uploaded=0&downloaded=0&left=0&event=started&compact=1 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"
        );
        let mut s = TcpStream::connect(("127.0.0.1", tracker.port)).expect("tracker connect");
        s.write_all(req.as_bytes()).expect("announce sent");
        let mut reply = Vec::new();
        s.read_to_end(&mut reply).expect("tracker reply");
        let body_start = reply
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("HTTP header end")
            + 4;
        let v = torrent_meta::parse(&reply[body_start..]).expect("bencoded tracker reply");
        assert_eq!(
            v.dict_get("complete").and_then(|x| x.as_int()),
            Some(1),
            "left=0 is a seed"
        );
        assert_eq!(v.dict_get("incomplete").and_then(|x| x.as_int()), Some(0));
        assert_eq!(
            v.dict_get("interval").and_then(|x| x.as_int()),
            Some(TRACKER_INTERVAL)
        );
        let peers =
            afraim72_core::torrent_wire::parse_compact_peers(&v).expect("compact peers parse");
        assert_eq!(peers, vec![SocketAddr::from(([127, 0, 0, 1], 40401))]);
        // the peer table is queryable, and a stopped announce removes the peer
        assert_eq!(tracker.peers_for(ih), vec![40401u16]);
        let stop_req = format!(
            "GET /announce?info_hash={encoded}&peer_id=-AF72-TESTPEER00001&port=40401&left=0&event=stopped HTTP/1.1\r\nHost: x\r\n\r\n"
        );
        let mut s2 = TcpStream::connect(("127.0.0.1", tracker.port)).expect("tracker connect 2");
        s2.write_all(stop_req.as_bytes()).expect("stopped announce");
        let mut reply2 = Vec::new();
        s2.read_to_end(&mut reply2).expect("stopped reply");
        let body2_start = reply2
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("HTTP header end 2")
            + 4;
        let v2 = torrent_meta::parse(&reply2[body2_start..]).expect("stopped reply parses");
        let peers2 = afraim72_core::torrent_wire::parse_compact_peers(&v2).expect("stopped peers");
        assert!(peers2.is_empty(), "the stopped peer left the table");
        assert!(tracker.peers_for(ih).is_empty());
    }

    /// A port-0 announce (a job with no listener yet) is ignored — a real tracker
    /// cannot hand out an unusable peer.
    #[test]
    fn loop_tracker_ignores_port_zero_announces() {
        let tracker = LoopTracker::start();
        let ih = "0102030405060708090a0b0c0d0e0f1011121314";
        let raw_ih = hex::decode(ih).expect("infohash");
        let encoded: String = raw_ih.iter().map(|b| format!("%{b:02X}")).collect();
        let req = format!(
            "GET /announce?info_hash={encoded}&peer_id=-AF72-PORTZERO00001&port=0&left=100&event=started HTTP/1.1\r\nHost: x\r\n\r\n"
        );
        let mut s = TcpStream::connect(("127.0.0.1", tracker.port)).expect("tracker connect");
        s.write_all(req.as_bytes()).expect("announce sent");
        let mut reply = Vec::new();
        s.read_to_end(&mut reply).expect("tracker reply");
        let body_start = reply
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("header end")
            + 4;
        let v = torrent_meta::parse(&reply[body_start..]).expect("reply parses");
        assert_eq!(
            v.dict_get("complete").and_then(|x| x.as_int()),
            Some(0),
            "the port-0 announce was not recorded as a seed"
        );
        assert!(
            tracker.peers_for(ih).is_empty(),
            "port 0 stays out of the table"
        );
    }

    /// The SHA-256 verification lines the tool prints carry the REAL digests.
    #[test]
    fn sha256_lines_carry_the_real_digests() {
        let fx = fixture();
        assert_eq!(sha256_hex(&fx.alpha), sha256_hex(&alpha_bytes()));
        assert_eq!(sha256_hex(&fx.beta), sha256_hex(&beta_bytes()));
        // the two files hash differently, and the digest is 64 hex chars
        assert_ne!(sha256_hex(&fx.alpha), sha256_hex(&fx.beta));
        assert_eq!(sha256_hex(&fx.alpha).len(), 64);
        // the payload fingerprint (whole-file digest) is stable as well
        let mut h = Sha256::new();
        h.update(&fx.payload);
        assert_eq!(hex::encode(h.finalize()), sha256_hex(&fx.payload));
    }
}
