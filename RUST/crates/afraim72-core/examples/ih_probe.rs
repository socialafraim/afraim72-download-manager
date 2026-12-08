use afraim72_core::torrent_meta;
use afraim72_core::torrent_udp_tracker::*;
use afraim72_core::torrent_wire::{handshake_bytes, local_peer_id};
use std::net::{TcpStream, UdpSocket};
use std::time::Duration;
fn main() {
    let bytes = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let meta = torrent_meta::from_bytes(&bytes).expect("parse torrent");
    let ih = meta.infohash.clone();
    println!(
        "IH {} name={} total={} pieces={}",
        ih,
        meta.name,
        meta.total_size,
        meta.pieces.len()
    );
    let mut h = [0u8; 20];
    hex::decode_to_slice(&ih, &mut h).unwrap();
    // tracker announce for THIS infohash
    let sock = UdpSocket::bind("0.0.0.0:0").unwrap();
    for tr in [
        "tracker.opentrackr.org:1337",
        "tracker.openbittorrent.com:6969",
    ] {
        if let Ok(addr) = resolve_tracker(tr) {
            match announce_udp(
                &sock,
                addr,
                &h,
                &local_peer_id(),
                0,
                meta.total_size as u64,
                0,
                EVENT_STARTED,
                7777,
                -1,
                51413,
                &[1000, 2000, 4000],
            ) {
                Ok(r) => println!(
                    "TRACKER {tr} seeders={} leechers={} peers={}",
                    r.seeders,
                    r.leechers,
                    r.peers.len()
                ),
                Err(e) => println!("TRACKER {tr} ERR {e}"),
            }
        } else {
            println!("TRACKER {tr} RESOLVE-ERR");
        }
    }
    // fresh TRACKER peers (BEP 15 announce) + live handshake attempts against the first 8
    let sock = UdpSocket::bind("0.0.0.0:0").unwrap();
    let mut tracker_peers: Vec<std::net::SocketAddr> = Vec::new();
    if let Ok(addr) = resolve_tracker("tracker.opentrackr.org:1337") {
        if let Ok(r) = announce_udp(
            &sock,
            addr,
            &h,
            &local_peer_id(),
            0,
            meta.total_size as u64,
            0,
            EVENT_STARTED,
            4242,
            -1,
            51413,
            &[1000, 2000, 4000, 8000],
        ) {
            tracker_peers = r.peers;
            let n = tracker_peers.len();
            println!(
                "TRACKER-FRESH seeders={} leechers={} peers={}",
                r.seeders, r.leechers, n
            );
        }
    }
    for p in tracker_peers.iter().take(8) {
        let addr_str = p.to_string();
        match TcpStream::connect_timeout(p, Duration::from_secs(8)) {
            Ok(mut s) => {
                let hs = match handshake_bytes(&ih, &local_peer_id()) {
                    Ok(h) => h,
                    Err(e) => {
                        println!("PEER {addr_str} HS-BUILD-ERR {e}");
                        continue;
                    }
                };
                use std::io::{Read as _, Write as _};
                let res = s
                    .set_read_timeout(Some(Duration::from_secs(8)))
                    .and_then(|_| s.write_all(&hs))
                    .and_then(|_| s.read(&mut [0u8; 68]));
                println!("PEER {addr_str} connected handshake_bytes_read={:?}", res);
            }
            Err(e) => println!("PEER {addr_str} CONNECT-ERR {e}"),
        }
    }
}
