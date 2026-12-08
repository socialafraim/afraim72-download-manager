//! R4 real-client test leech: add a real .torrent to the manager, poll until the
//! payload file exists and is complete; print honest state each second.
//! Usage: cargo run -p afraim72-core --example leech_r4 -- <torrent> <out_dir>
use afraim72_core::torrent_manager::TorrentManager;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let torrent = args.get(1).cloned().unwrap_or_default();
    let out_dir = args.get(2).cloned().unwrap_or_else(|| "/tmp/leech".into());
    std::fs::create_dir_all(&out_dir).unwrap();
    let bytes = std::fs::read(&torrent).expect("read torrent");
    let meta = afraim72_core::torrent_meta::from_bytes(&bytes).expect("parse torrent");
    println!(
        "LEECH_META infohash={} name={} pieces={}",
        meta.infohash,
        meta.name,
        meta.pieces.len()
    );
    let manager = TorrentManager::new(2);
    let id = manager
        .add_from_bytes(&bytes, &out_dir)
        .expect("add torrent");
    println!("LEECH_ADDED id={id}");
    let deadline = Instant::now() + Duration::from_secs(150);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_secs(1));
        if let Some(s) = manager.details(&id) {
            println!(
                "LEECH state={} pieces={}/{} bytes={} peers={} trackers={:?} error={:?}",
                s.state,
                s.pieces_done,
                s.pieces_total,
                s.downloaded_bytes,
                s.peers_known,
                s.trackers
                    .iter()
                    .map(|t| (t.url.clone(), t.status.clone()))
                    .collect::<Vec<_>>(),
                s.error
            );
            if s.state == "Completed" {
                println!("LEECH_COMPLETED");
                return;
            }
            if s.state == "Failed" {
                println!("LEECH_FAILED");
                return;
            }
        }
    }
    println!("LEECH_TIMEOUT");
}
