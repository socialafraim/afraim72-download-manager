//! Real-client interop proof.
//!
//! Every test here puts a genuine BitTorrent client on the other end of the wire — the
//! libtorrent library that qBittorrent, Deluge and others are built on, installed by
//! `.github/workflows/linux-interop.yml` on ubuntu-latest. Nothing in this file is a
//! loopback stand-in: if the real client cannot be started, the test fails with the
//! exact error rather than falling back to our own peer.
//!
//! Gated by `A72_INTEROP=1` so the Windows workflows keep running only the unit suite.
//! Run with:
//!   A72_INTEROP=1 cargo test -p afraim72-core --test interop_real_client -- --nocapture --test-threads=1

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use afraim72_core::torrent_manager::TorrentManager;
use afraim72_core::torrent_meta::{encode, BValue};
use sha1::{Digest, Sha1};

const PIECE_LEN: usize = 16 * 1024;
const PAYLOAD_LEN: usize = 2 * 1024 * 1024;
const WAIT: Duration = Duration::from_secs(180);

fn enabled() -> bool {
    std::env::var("A72_INTEROP").ok().as_deref() == Some("1")
}

/// Deterministic payload, so a mismatch names the byte it happened at.
fn payload(len: usize) -> Vec<u8> {
    (0..len).map(|i| ((i * 31 + 7) % 251) as u8).collect()
}

fn temp_dir(tag: &str) -> PathBuf {
    let base = std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".to_string());
    let dir = PathBuf::from(base).join(format!("a72-interop-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

/// A one-file .torrent document, built here and handed to both sides so the real client
/// and our engine agree on the info dict byte for byte.
fn build_torrent(name: &str, data: &[u8], announce: &str) -> Vec<u8> {
    let mut pieces = Vec::new();
    for chunk in data.chunks(PIECE_LEN) {
        pieces.extend_from_slice(&Sha1::digest(chunk));
    }
    let info = BValue::Dict(vec![
        (b"length".to_vec(), BValue::Int(data.len() as i64)),
        (b"name".to_vec(), BValue::Bytes(name.as_bytes().to_vec())),
        (b"piece length".to_vec(), BValue::Int(PIECE_LEN as i64)),
        (b"pieces".to_vec(), BValue::Bytes(pieces)),
    ]);
    encode(&BValue::Dict(vec![
        (
            b"announce".to_vec(),
            BValue::Bytes(announce.as_bytes().to_vec()),
        ),
        (b"info".to_vec(), info),
    ]))
}

/// A one-file .torrent whose only source is a BEP 19 `url-list` root and which carries
/// no tracker at all: if the bytes arrive, they came over HTTP.
fn build_torrent_with_web_seed(name: &str, data: &[u8], seed_root: &str) -> Vec<u8> {
    let mut pieces = Vec::new();
    for chunk in data.chunks(PIECE_LEN) {
        pieces.extend_from_slice(&Sha1::digest(chunk));
    }
    let info = BValue::Dict(vec![
        (b"length".to_vec(), BValue::Int(data.len() as i64)),
        (b"name".to_vec(), BValue::Bytes(name.as_bytes().to_vec())),
        (b"piece length".to_vec(), BValue::Int(PIECE_LEN as i64)),
        (b"pieces".to_vec(), BValue::Bytes(pieces)),
    ]);
    encode(&BValue::Dict(vec![
        (b"info".to_vec(), info),
        (
            b"url-list".to_vec(),
            BValue::Bytes(seed_root.as_bytes().to_vec()),
        ),
    ]))
}

/// Minimal HTTP tracker that hands out one peer address, so a real client and our engine
/// meet each other the way they would in a swarm. The tracker is ours; the peer is not.
struct Tracker {
    url: String,
}

impl Tracker {
    fn start(peer: Arc<std::sync::Mutex<Option<SocketAddr>>>) -> Tracker {
        let listener = TcpListener::bind("127.0.0.1:0").expect("tracker bind");
        let port = listener.local_addr().expect("tracker addr").port();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let peer = peer.clone();
                std::thread::spawn(move || {
                    let _ = reply(stream, &peer);
                });
            }
        });
        Tracker {
            url: format!("http://127.0.0.1:{port}/announce"),
        }
    }
}

fn reply(
    mut s: TcpStream,
    peer: &Arc<std::sync::Mutex<Option<SocketAddr>>>,
) -> std::io::Result<()> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 1024];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") && buf.len() < 16384 {
        let n = s.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    let mut compact = Vec::new();
    if let Some(a) = *peer.lock().unwrap() {
        if let SocketAddr::V4(v4) = a {
            compact.extend_from_slice(&v4.ip().octets());
            compact.extend_from_slice(&a.port().to_be_bytes());
        }
    }
    let body = encode(&BValue::Dict(vec![
        (b"complete".to_vec(), BValue::Int(1)),
        (b"incomplete".to_vec(), BValue::Int(0)),
        (b"interval".to_vec(), BValue::Int(5)),
        (b"peers".to_vec(), BValue::Bytes(compact)),
    ]));
    let head = format!(
        "HTTP/1.0 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes())?;
    s.write_all(&body)?;
    s.flush()
}

/// A real client process. Killing it on drop keeps a failed test from leaving a seeder
/// behind on the runner.
struct Client {
    child: Child,
    stdout: BufReader<std::process::ChildStdout>,
    script: String,
}

impl Client {
    fn spawn(script: &str, args: &[&str]) -> Client {
        let mut child = Command::new("python3")
            .arg("-c")
            .arg(script)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("python3 with libtorrent must be installed on the runner");
        let stdout = BufReader::new(child.stdout.take().expect("stdout"));
        Client {
            child,
            stdout,
            script: script.lines().next().unwrap_or("").to_string(),
        }
    }

    /// Reads stdout until a line starts with `prefix`, or fails with what it saw instead.
    fn wait_for(&mut self, prefix: &str, timeout: Duration) -> String {
        let deadline = Instant::now() + timeout;
        let mut seen = Vec::new();
        let mut line = String::new();
        while Instant::now() < deadline {
            line.clear();
            match self.stdout.read_line(&mut line) {
                Ok(0) => {
                    let code = self.child.wait().map(|s| s.code()).ok().flatten();
                    panic!(
                        "the real client exited ({code:?}) before saying {prefix}; it said: {seen:?}"
                    );
                }
                Ok(_) => {
                    let text = line.trim_end().to_string();
                    println!("[real client] {text}");
                    if text.starts_with(prefix) {
                        return text;
                    }
                    seen.push(text);
                }
                Err(e) => panic!("reading the real client's stdout failed: {e}"),
            }
        }
        panic!("the real client never said {prefix} inside {timeout:?}; it said: {seen:?}");
    }

    fn wait_exit(&mut self, timeout: Duration) -> i32 {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(status) = self.child.try_wait().expect("try_wait") {
                return status.code().unwrap_or(-1);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("the real client did not finish inside {timeout:?}");
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = &self.script;
    }
}

/// A seeder that is the libtorrent library itself: it loads the same .torrent, verifies
/// the payload on disk and serves it. `SEEDING` on stdout means it is ready to be asked.
fn libtorrent_seeder_script() -> &'static str {
    r#"
import sys, time
import libtorrent as lt
torrent_path, save_path, listen = sys.argv[1], sys.argv[2], sys.argv[3]
print("LIBTORRENT", lt.version, flush=True)
ses = lt.session({
    "listen_interfaces": listen,
    "enable_dht": False, "enable_lsd": False, "enable_upnp": False, "enable_natpmp": False,
    "enable_outgoing_utp": False, "enable_incoming_utp": False,
})
info = lt.torrent_info(torrent_path)
# no seed_mode: libtorrent hashes the file that is already on disk and becomes a seed on
# its own, which is what a real seeder does when it restarts on finished data
handle = ses.add_torrent({"ti": info, "save_path": save_path})
print("INFOHASH", str(info.info_hash()), flush=True)
deadline = time.time() + 90
while time.time() < deadline:
    status = handle.status()
    if status.is_seeding:
        print("SEEDING", status.num_peers, flush=True)
        break
    time.sleep(0.2)
else:
    print("NOT_SEEDING", handle.status().state, flush=True)
    sys.exit(2)
while True:
    for alert in ses.pop_alerts():
        # stderr reaches the job log even when the test panics before reading stdout, so a
        # peer the real client refused leaves its reason behind instead of dying in a pipe
        print("ALERT", alert.message(), file=sys.stderr, flush=True)
    time.sleep(0.5)
"#
}

/// A leecher that is the libtorrent library itself: it downloads the torrent from
/// whatever peer the tracker hands it and reports how many bytes it wrote.
fn libtorrent_leecher_script() -> &'static str {
    r#"
import sys, time
import libtorrent as lt
torrent_path, save_path = sys.argv[1], sys.argv[2]
print("LIBTORRENT", lt.version, flush=True)
ses = lt.session({
    "listen_interfaces": "127.0.0.1:0",
    "enable_dht": False, "enable_lsd": False, "enable_upnp": False, "enable_natpmp": False,
    "enable_outgoing_utp": False, "enable_incoming_utp": False,
})
info = lt.torrent_info(torrent_path)
handle = ses.add_torrent({"ti": info, "save_path": save_path})
print("INFOHASH", str(info.info_hash()), flush=True)
deadline = time.time() + 150
last_report = 0.0
while time.time() < deadline:
    for alert in ses.pop_alerts():
        print("ALERT", alert.message(), flush=True)
    status = handle.status()
    if status.progress >= 1.0:
        print("LEECHED", status.total_done, flush=True)
        sys.exit(0)
    if time.time() - last_report > 5:
        last_report = time.time()
        print("STATUS", status.state, status.num_peers, status.total_done, flush=True)
    time.sleep(0.2)
print("TIMEOUT", handle.status().state, flush=True)
sys.exit(3)
"#
}

/// A leecher that refuses plaintext: both encryption policies are forced, so libtorrent
/// will not connect at all to a peer that cannot complete the MSE/PE handshake.
fn libtorrent_leecher_encrypted_script() -> &'static str {
    r#"
import sys, time
import libtorrent as lt
torrent_path, save_path = sys.argv[1], sys.argv[2]
print("LIBTORRENT", lt.version, flush=True)
ses = lt.session({
    "listen_interfaces": "127.0.0.1:0",
    "enable_dht": False, "enable_lsd": False, "enable_upnp": False, "enable_natpmp": False,
    "enable_outgoing_utp": False, "enable_incoming_utp": False,
    "in_enc_policy": lt.enc_policy.forced,
    "out_enc_policy": lt.enc_policy.forced,
    "allowed_enc_level": lt.enc_level.both,
    "prefer_rc4": False,
})
info = lt.torrent_info(torrent_path)
handle = ses.add_torrent({"ti": info, "save_path": save_path})
print("INFOHASH", str(info.info_hash()), flush=True)
deadline = time.time() + 150
last_report = 0.0
while time.time() < deadline:
    for alert in ses.pop_alerts():
        print("ALERT", alert.message(), flush=True)
    status = handle.status()
    if status.progress >= 1.0:
        print("LEECHED", status.total_done, flush=True)
        sys.exit(0)
    if time.time() - last_report > 5:
        last_report = time.time()
        print("STATUS", status.state, status.num_peers, status.total_done, flush=True)
    time.sleep(0.2)
print("TIMEOUT", handle.status().state, flush=True)
sys.exit(3)
"#
}

/// A minimal HTTP/1.1 server that honours `Range` and answers 206 with a Content-Range
/// header, which is what BEP 19 requires of a web seed. Python's `-m http.server`
/// ignores Range and answers 200 with the whole document, so it is not a web seed at
/// all — using it here proved nothing about our side.
const RANGE_SERVER: &str = r#"
import sys, socketserver
from http.server import BaseHTTPRequestHandler
port = int(sys.argv[1])
data = open(sys.argv[2], "rb").read()
size = len(data)
class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def do_GET(self):
        spec = self.headers.get("Range", "")
        if not spec.startswith("bytes="):
            self.send_response(200)
            self.send_header("Content-Length", str(size))
            self.end_headers()
            self.wfile.write(data)
            return
        first, _, last = spec[len("bytes="):].partition("-")
        start = int(first)
        end = min(int(last) if last else size - 1, size - 1)
        part = data[start:end + 1]
        self.send_response(206)
        self.send_header("Content-Range", "bytes %d-%d/%d" % (start, end, size))
        self.send_header("Content-Length", str(len(part)))
        self.end_headers()
        self.wfile.write(part)
    def log_message(self, *args):
        pass
socketserver.TCPServer.allow_reuse_address = True
with socketserver.TCPServer(("127.0.0.1", port), Handler) as server:
    server.serve_forever()
"#;

fn read_all(path: &Path) -> Vec<u8> {
    let mut f =
        std::fs::File::open(path).unwrap_or_else(|e| panic!("open {}: {e}", path.display()));
    let mut out = Vec::new();
    f.read_to_end(&mut out).expect("read");
    out
}

fn wait_state(manager: &TorrentManager, id: &str, want: &str, timeout: Duration) -> String {
    let deadline = Instant::now() + timeout;
    let mut last = String::new();
    while Instant::now() < deadline {
        if let Some(s) = manager.details(id) {
            if s.error.is_some() {
                panic!("our engine failed the job: {:?}", s.error);
            }
            last = format!(
                "state={} done={}/{} peers={}",
                s.state, s.pieces_done, s.pieces_total, s.peers_known
            );
            if s.state == want {
                println!("[afraim72] {last}");
                return last;
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    panic!("our engine never reached {want}; last seen: {last}");
}

/// Direction A: our engine leeches from a real client.
#[test]
fn our_engine_leeching_from_libtorrent_over_tcp() {
    if !enabled() {
        eprintln!("skipped: A72_INTEROP is not set (this test needs a real torrent client)");
        return;
    }
    let dir = temp_dir("leech");
    let seed_dir = dir.join("seed");
    let grab_dir = dir.join("grab");
    std::fs::create_dir_all(&seed_dir).expect("seed dir");
    std::fs::create_dir_all(&grab_dir).expect("grab dir");
    let data = payload(PAYLOAD_LEN);
    let name = "interop-leech.bin";
    std::fs::write(seed_dir.join(name), &data).expect("payload");

    let peer = Arc::new(std::sync::Mutex::new(None));
    let tracker = Tracker::start(peer.clone());
    let torrent = build_torrent(name, &data, &tracker.url);
    let torrent_path = dir.join("leech.torrent");
    std::fs::write(&torrent_path, &torrent).expect("torrent file");

    let listen = "127.0.0.1:6891";
    *peer.lock().unwrap() = Some("127.0.0.1:6891".parse().expect("addr"));
    let mut seeder = Client::spawn(
        libtorrent_seeder_script(),
        &[
            torrent_path.to_str().unwrap(),
            seed_dir.to_str().unwrap(),
            listen,
        ],
    );
    let version = seeder.wait_for("LIBTORRENT", Duration::from_secs(30));
    let their_infohash = seeder.wait_for("INFOHASH", Duration::from_secs(30));
    seeder.wait_for("SEEDING", Duration::from_secs(90));
    println!("[evidence] {version} is seeding {name} on {listen}");

    let manager = TorrentManager::new(4);
    let id = manager
        .add_from_bytes(&torrent, grab_dir.to_str().unwrap())
        .expect("our engine accepts the torrent");
    // The handshake we send names an infohash; if it is not the one the real client is
    // seeding, the client drops the connection and our read looks like a broken frame.
    let ours = manager.details(&id).expect("job listed").infohash;
    let theirs = their_infohash
        .trim()
        .trim_start_matches("INFOHASH")
        .trim()
        .to_string();
    println!("[evidence] infohash: our engine {ours}, the real client {theirs}");
    assert_eq!(
        ours, theirs,
        "the handshake we send must name the torrent the real client is seeding"
    );
    wait_state(&manager, &id, "Completed", WAIT);

    let got = read_all(&grab_dir.join(name));
    assert_eq!(
        got.len(),
        data.len(),
        "our engine wrote {} bytes, the torrent says {}",
        got.len(),
        data.len()
    );
    assert!(
        got == data,
        "the bytes our engine wrote differ from the payload the real client served"
    );
    println!(
        "[evidence] our engine leeched {} bytes from libtorrent and the bytes match",
        got.len()
    );
    let _ = manager.remove(&id);
}

/// Direction B: our engine seeds to a real client.
#[test]
fn our_engine_seeding_to_libtorrent_over_tcp() {
    if !enabled() {
        eprintln!("skipped: A72_INTEROP is not set (this test needs a real torrent client)");
        return;
    }
    let dir = temp_dir("seed");
    let serve_dir = dir.join("serve");
    let grab_dir = dir.join("grab");
    std::fs::create_dir_all(&serve_dir).expect("serve dir");
    std::fs::create_dir_all(&grab_dir).expect("grab dir");
    let data = payload(PAYLOAD_LEN);
    let name = "interop-seed.bin";
    std::fs::write(serve_dir.join(name), &data).expect("payload");

    let peer = Arc::new(std::sync::Mutex::new(None));
    let tracker = Tracker::start(peer.clone());
    let torrent = build_torrent(name, &data, &tracker.url);
    let torrent_path = dir.join("seed.torrent");
    std::fs::write(&torrent_path, &torrent).expect("torrent file");

    let manager = TorrentManager::new(4);
    let id = manager
        .add_from_bytes(&torrent, serve_dir.to_str().unwrap())
        .expect("our engine accepts the torrent");
    let port = manager.seed(&id).expect("our engine seeds the file");
    *peer.lock().unwrap() = Some(format!("127.0.0.1:{port}").parse().expect("seed addr"));
    println!("[evidence] our engine is seeding on 127.0.0.1:{port}");
    wait_state(&manager, &id, "Seeding", Duration::from_secs(60));

    let mut leecher = Client::spawn(
        libtorrent_leecher_script(),
        &[torrent_path.to_str().unwrap(), grab_dir.to_str().unwrap()],
    );
    let version = leecher.wait_for("LIBTORRENT", Duration::from_secs(30));
    leecher.wait_for("INFOHASH", Duration::from_secs(30));
    let done = leecher.wait_for("LEECHED", WAIT);
    let code = leecher.wait_exit(Duration::from_secs(30));
    assert_eq!(code, 0, "the real client did not finish cleanly");

    let got = read_all(&grab_dir.join(name));
    assert!(
        got == data,
        "the bytes the real client wrote differ from what our engine served"
    );
    println!(
        "[evidence] {version} {done}: it leeched {} bytes from our engine and the bytes match",
        got.len()
    );
    let _ = manager.remove(&id);
}

/// Gap 1, web seeds (BEP 19): our engine completes a torrent whose only source is a real
/// HTTP origin server, then the real client re-checks what we wrote and becomes a seed on
/// it — so a client we did not write vouches for the bytes as valid torrent data.
#[test]
fn our_engine_leeches_from_a_real_http_web_seed() {
    if !enabled() {
        eprintln!("skipped: A72_INTEROP is not set (this test needs a real torrent client)");
        return;
    }
    let dir = temp_dir("webseed");
    let serve_dir = dir.join("serve");
    let grab_dir = dir.join("grab");
    std::fs::create_dir_all(&serve_dir).expect("serve dir");
    std::fs::create_dir_all(&grab_dir).expect("grab dir");
    let data = payload(PAYLOAD_LEN);
    let name = "interop-webseed.bin";
    std::fs::write(serve_dir.join(name), &data).expect("payload");

    // A real HTTP server that honours Range (BEP 19 requires it of a web seed), not our
    // own loopback fixture and not python's `-m http.server`, which ignores Range.
    let port = {
        let l = TcpListener::bind("127.0.0.1:0").expect("pick a port");
        l.local_addr().expect("addr").port()
    };
    let server = dir.join("range_server.py");
    std::fs::write(&server, RANGE_SERVER).expect("write the range server");
    let mut http = Command::new("python3")
        .args([
            server.to_str().unwrap(),
            &port.to_string(),
            serve_dir.join(name).to_str().unwrap(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("python3 must run on the runner");
    let deadline = Instant::now() + Duration::from_secs(20);
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(
            Instant::now() < deadline,
            "the web seed server never came up"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    println!(
        "[evidence] a Range-capable python3 HTTP server is serving {name} on 127.0.0.1:{port}"
    );

    let root = format!("http://127.0.0.1:{port}/");
    let torrent = build_torrent_with_web_seed(name, &data, &root);
    let manager = TorrentManager::new(4);
    let id = manager
        .add_from_bytes(&torrent, grab_dir.to_str().unwrap())
        .expect("our engine accepts a torrent with no tracker and a web seed");
    let state = wait_state(&manager, &id, "Completed", WAIT);

    let got = read_all(&grab_dir.join(name));
    assert!(
        got == data,
        "the bytes our engine wrote from the web seed differ from the payload served over HTTP"
    );
    println!("[evidence] our engine completed from the web seed alone: {state}");
    assert!(
        state.contains("peers=0"),
        "the proof is only about HTTP if no BitTorrent peer was involved: {state}"
    );

    // The real client hashes the file we produced and, if it is correct, becomes a seed.
    let check_dir = dir.join("check");
    std::fs::create_dir_all(&check_dir).expect("check dir");
    std::fs::copy(grab_dir.join(name), check_dir.join(name)).expect("copy the downloaded file");
    let torrent_path = dir.join("webseed.torrent");
    std::fs::write(&torrent_path, &torrent).expect("torrent file");
    let mut verifier = Client::spawn(
        libtorrent_seeder_script(),
        &[
            torrent_path.to_str().unwrap(),
            check_dir.to_str().unwrap(),
            "127.0.0.1:6895",
        ],
    );
    let version = verifier.wait_for("LIBTORRENT", Duration::from_secs(30));
    verifier.wait_for("INFOHASH", Duration::from_secs(30));
    verifier.wait_for("SEEDING", Duration::from_secs(90));
    println!("[evidence] {version} hashed our web-seed download and seeded it: the bytes are valid torrent data");
    let _ = manager.remove(&id);
    let _ = http.kill();
    let _ = http.wait();
}

/// Gap 2, MSE/PE: our engine requires encryption and a real client refuses plaintext, so a
/// completed transfer cannot have happened without the encrypted handshake and stream.
#[test]
fn a_real_client_downloads_from_us_over_an_encrypted_connection() {
    if !enabled() {
        eprintln!("skipped: A72_INTEROP is not set (this test needs a real torrent client)");
        return;
    }
    let dir = temp_dir("mse");
    let serve_dir = dir.join("serve");
    let grab_dir = dir.join("grab");
    std::fs::create_dir_all(&serve_dir).expect("serve dir");
    std::fs::create_dir_all(&grab_dir).expect("grab dir");
    let data = payload(PAYLOAD_LEN);
    let name = "interop-mse.bin";
    std::fs::write(serve_dir.join(name), &data).expect("payload");

    let peer = Arc::new(std::sync::Mutex::new(None));
    let tracker = Tracker::start(peer.clone());
    let torrent = build_torrent(name, &data, &tracker.url);
    let torrent_path = dir.join("mse.torrent");
    std::fs::write(&torrent_path, &torrent).expect("torrent file");

    let manager = TorrentManager::new(4);
    manager.set_crypto_policy(afraim72_core::torrent_wire::PeerCrypto::RequireEncrypted);
    let id = manager
        .add_from_bytes(&torrent, serve_dir.to_str().unwrap())
        .expect("our engine accepts the torrent");
    let port = manager.seed(&id).expect("our engine seeds the file");
    *peer.lock().unwrap() = Some(format!("127.0.0.1:{port}").parse().expect("seed addr"));
    wait_state(&manager, &id, "Seeding", Duration::from_secs(60));
    println!("[evidence] our engine seeds on 127.0.0.1:{port} and requires encryption");

    let mut leecher = Client::spawn(
        libtorrent_leecher_encrypted_script(),
        &[torrent_path.to_str().unwrap(), grab_dir.to_str().unwrap()],
    );
    let version = leecher.wait_for("LIBTORRENT", Duration::from_secs(30));
    leecher.wait_for("INFOHASH", Duration::from_secs(30));
    let done = leecher.wait_for("LEECHED", WAIT);
    let code = leecher.wait_exit(Duration::from_secs(30));
    assert_eq!(code, 0, "the real client did not finish cleanly");

    let got = read_all(&grab_dir.join(name));
    assert_eq!(
        got, data,
        "the bytes that crossed the encrypted connection differ from the payload"
    );
    println!(
        "[evidence] {version} with in_enc_policy=forced downloaded {done} over MSE/PE from us"
    );
    let _ = manager.remove(&id);
}
