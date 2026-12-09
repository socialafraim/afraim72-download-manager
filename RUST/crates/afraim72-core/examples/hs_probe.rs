//! R4 handshake probe: send our handshake to a REAL libtorrent seeder at
//! 127.0.0.1:6881 and print the RAW reply bytes (honest evidence).
use afraim72_core::torrent_wire::{handshake_bytes, local_peer_id};
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::time::Duration;

fn main() {
    let ih = std::env::args().nth(1).expect("infohash hex arg");
    let mut stream = TcpStream::connect("127.0.0.1:6881").expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(8)))
        .unwrap();
    let hs = handshake_bytes(&ih, &local_peer_id()).unwrap();
    println!(
        "PROBE handshake_len={} first48hex={}",
        hs.len(),
        hex::encode(&hs[..48.min(hs.len())])
    );
    stream.write_all(&hs).expect("write handshake");
    let mut buf = [0u8; 68];
    let read = stream.read(&mut buf);
    println!("PROBE read_result={:?}", read);
    if let Ok(n) = read {
        println!("PROBE reply_hex({n})={}", hex::encode(&buf[..n]));
        if n >= 48 {
            println!(
                "PROBE reply pstr={} protocol={:?} reserved={:?}",
                buf[0],
                String::from_utf8_lossy(&buf[1..20]),
                &buf[20..28]
            );
        }
    }
}
