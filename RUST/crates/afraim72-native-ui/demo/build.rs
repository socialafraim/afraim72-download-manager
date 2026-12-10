//! The demo compiles files that live outside its own package: view.rs is pulled in with
//! `#[path = "../../src/view.rs"]`. Cargo's dep tracking does not follow that reliably, so
//! the demo binary could be rebuilt while still linking an older view.rs - which is exactly
//! what happened, and a stale frame is worse than no frame. Every outside file is declared
//! here, and the same pass prints a content hash so a render can prove which source it came
//! from.
use std::fs;

/// FNV-1a, 64-bit: no dependencies, and all this needs to do is change when a byte changes.
fn hash(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn main() {
    // Paths are relative to this package's own directory (demo/), joined onto the manifest
    // dir so the script does not depend on the working directory cargo gives it.
    let root = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets the manifest dir");
    let outside = [
        "../src/view.rs",
        "../src/engine_source.rs",
        "../src/lib.rs",
        "fixtures/torrent-content.json",
    ];
    let mut combined = String::new();
    for rel in outside {
        let p = format!("{root}/{rel}");
        println!("cargo:rerun-if-changed={p}");
        match fs::read(&p) {
            Ok(bytes) => combined.push_str(&format!("{rel}:{:016x}\n", hash(&bytes))),
            Err(e) => combined.push_str(&format!("{rel}:MISSING({e})\n")),
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!(
        "cargo:rustc-env=AFRAIM72_SRC_HASH={:016x}",
        hash(combined.as_bytes())
    );
    for line in combined.lines() {
        println!("cargo:warning=src {line}");
    }
}
