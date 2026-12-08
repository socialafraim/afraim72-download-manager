//! R4 live session (owner order 9): legal many-seeded torrent (Blender's Sintel,
//! CC-BY) over the REAL public network — DHT converging lookup (BEP 5 iterative),
//! BEP 15 UDP tracker announce, then a REAL TorrentManager session until at least
//! ONE COMPLETE SHA-1-VERIFIED PIECE is downloaded from real peers.
//!
//! Run: cargo run -p afraim72-core --example live_r4 --
//! Everything prints honest raw numbers; failures print honest errors.

use afraim72_core::torrent_dht::{
    DhtClient, LOOKUP_ALPHA, LOOKUP_K, LOOKUP_MAX_QUERIES, LOOKUP_MAX_ROUNDS,
};
use afraim72_core::torrent_manager::TorrentManager;
use afraim72_core::torrent_udp_tracker::*;
use afraim72_core::torrent_wire::local_peer_id;
use std::net::UdpSocket;
use std::time::{Duration, Instant};

const SINTEL_INFOHASH: &str = "08ada5a7a6183aae1e09d831df6748d566095a10";
const MAGNET: &str = "magnet:?xt=urn:btih:08ada5a7a6183aae1e09d831df6748d566095a10&dn=Sintel&tr=udp%3A%2F%2Ftracker.opentrackr.org%3A1337%2Fannounce&tr=udp%3A%2F%2Fopen.demonii.com%3A1337%2Fannounce&tr=udp%3A%2F%2Ftracker.openbittorrent.com%3A6969%2Fannounce&tr=http%3A%2F%2Ftracker.opentrackr.org%3A1337%2Fannounce";

fn main() {
    println!("T-000 LIVE SESSION START infohash={SINTEL_INFOHASH} (Sintel, Blender Foundation — legal, CC-BY)");

    // ── 1) BEP 5 iterative converging lookup over the public DHT ──
    let t0 = Instant::now();
    match DhtClient::from_hints(&[], 6881) {
        Ok(mut client) => match client.lookup_peers_iterative(SINTEL_INFOHASH, 15000) {
            Ok(lookup) => {
                println!(
                    "T-010 DHT_OK converged={} peers={} nodes_visited={} queries_sent={} rounds={} caps(K={},alpha={},max_rounds={},max_queries={}) wall_ms={} tokens={}",
                    lookup.converged,
                    lookup.peers.len(),
                    lookup.nodes_visited_count(),
                    lookup.queries_sent,
                    lookup.rounds,
                    LOOKUP_K,
                    LOOKUP_ALPHA,
                    LOOKUP_MAX_ROUNDS,
                    LOOKUP_MAX_QUERIES,
                    t0.elapsed().as_millis(),
                    lookup.tokens.len()
                );
                for peer in lookup.peers.iter().take(10) {
                    println!("T-011 DHT_PEER {peer}");
                }
            }
            Err(error) => println!("T-012 DHT_ERR {error} (honest — recorded, not invented)"),
        },
        Err(error) => println!("T-013 DHT_BOOTSTRAP_ERR {error}"),
    }

    // ── 2) BEP 15 UDP tracker announce (production ladder 1,2,4,8,15,30s) ──
    let mut hash = [0u8; 20];
    hex::decode_to_slice(SINTEL_INFOHASH, &mut hash).expect("40-hex infohash");
    match resolve_tracker("tracker.opentrackr.org:1337") {
        Ok(addr) => {
            let sock = UdpSocket::bind("0.0.0.0:0").unwrap();
            let t1 = Instant::now();
            match announce_udp_default(
                &sock,
                addr,
                &hash,
                &local_peer_id(),
                0,
                1_100_000_000,
                0,
                EVENT_STARTED,
                rand::random(),
                -1,
                51413,
            ) {
                Ok(reply) => println!(
                    "T-020 TRACKER_OK tracker={addr} interval={}s leechers={} seeders={} peers_returned={} wall_ms={} wire_bytes=16+98+{}",
                    reply.interval,
                    reply.leechers,
                    reply.seeders,
                    reply.peers.len(),
                    t1.elapsed().as_millis(),
                    20 + 6 * reply.peers.len()
                ),
                Err(error) => println!("T-021 TRACKER_ERR {error}"),
            }
        }
        Err(error) => println!("T-022 TRACKER_RESOLVE_ERR {error}"),
    }

    // ── 3) REAL manager session until one complete piece from a real peer ──
    let dir = std::env::temp_dir().join("afraim72-r4-live");
    std::fs::create_dir_all(&dir).unwrap();
    let manager = TorrentManager::new(2);
    // Optional arg 1: path to a real .torrent file (skips magnet metadata fetch —
    // honest fallback when the metadata window is the bottleneck). Default: magnet.
    let arg = std::env::args().nth(1);
    let added = match arg.as_deref() {
        Some(m) if m.starts_with("magnet:") => manager.add_from_magnet(m, dir.to_str().unwrap()),
        Some(path) => {
            let bytes = std::fs::read(path).expect("read the .torrent file");
            println!("T-030 TORNET_ADD path={path} bytes={}", bytes.len());
            manager.add_from_bytes(&bytes, dir.to_str().unwrap())
        }
        None => manager.add_from_magnet(MAGNET, dir.to_str().unwrap()),
    };
    let Ok(id) = added else {
        println!("T-031 ADD_ERR {}", added.err().unwrap());
        return;
    };
    println!("T-032 MANAGER_ADDED id={id}");

    let deadline = Instant::now() + Duration::from_secs(300);
    let mut poll: u32 = 0;
    let mut peer_samples: Vec<usize> = Vec::new();
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_secs(3));
        poll += 1;
        if let Some(s) = manager.details(&id) {
            peer_samples.push(s.peers_known);
            println!(
                "T-100 POLL={poll} state={} pieces={}/{} downloaded_bytes={} peers_known={} trackers={} error={:?} last_activity={:?}",
                s.state,
                s.pieces_done,
                s.pieces_total,
                s.downloaded_bytes,
                s.peers_known,
                s.trackers.len(),
                s.error,
                s.last_activity
            );
            for tr in s.trackers.iter() {
                println!("T-101   tracker {} status={}", tr.url, tr.status);
            }
            if s.pieces_done >= 1 {
                println!(
                    "T-200 PIECE_DONE pieces_done={} downloaded_bytes={} total_size={} peers_seen_max={} polls={} wall_s={:.1} — piece SHA-1 verified by the manager before counting (download_pieces integrity rule)",
                    s.pieces_done,
                    s.downloaded_bytes,
                    s.total_size,
                    peer_samples.iter().max().unwrap_or(&0),
                    poll,
                    t0.elapsed().as_secs_f32()
                );
                let _ = manager.remove(&id);
                println!("T-201 SESSION_CLOSED cleanly (job removed)");
                return;
            }
        }
    }
    println!(
        "T-299 TIMEOUT after 300s — honest negative: no complete piece in this environment window; peer samples seen: {:?}",
        peer_samples
    );
    let _ = manager.remove(&id);
}
