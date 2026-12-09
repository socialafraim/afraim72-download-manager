//! Integrity helpers — hashing, base64, and the expected-hash check used by the
//! post-download pipeline and by SecretStore/DPAPI encoding.

use md5::Md5;
use sha1::{Digest as _, Sha1};
use sha2::Sha256;
use std::path::Path;

pub fn b64_encode(data: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(data)
}

pub fn b64_decode(text: &str) -> Option<Vec<u8>> {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.decode(text).ok()
}

fn algo_of(expected: &str) -> Option<&'static str> {
    let e = expected.trim().to_ascii_lowercase();
    let e = e.split('=').next().unwrap_or("").trim();
    if e.len() == 64 {
        Some("sha256")
    } else if e.len() == 40 {
        Some("sha1")
    } else if e.len() == 32 {
        Some("md5")
    } else {
        None
    }
}

/// Computes the digest named by the length of `expected` and compares case-insensitively.
/// Returns Ok(true) when matched, Ok(false) when mismatched, Err when the algorithm is unknown.
pub fn verify_file(path: &Path, expected: &str) -> Result<bool, String> {
    let Some(algo) = algo_of(expected) else {
        return Err(format!(
            "unknown hash length for expected value (len {})",
            expected.trim().len()
        ));
    };
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let hexed = match algo {
        "sha256" => {
            let mut h = Sha256::new();
            h.update(&data);
            hex::encode(h.finalize())
        }
        "sha1" => {
            let mut h = Sha1::new();
            h.update(&data);
            hex::encode(h.finalize())
        }
        _ => {
            let mut h = Md5::new();
            h.update(&data);
            hex::encode(h.finalize())
        }
    };
    Ok(hexed.eq_ignore_ascii_case(expected.trim()))
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    hex::encode(h.finalize())
}

/// R5-TR-C (hash-failure paths): streaming sha256 of a file on disk, read in 256KB
/// chunks (the same buffer assemble.rs uses) so huge part files never load whole into
/// memory. The digest names the bytes ACTUALLY on disk at the call instant; a missing
/// or unreadable file is an honest `Err` naming the path — never an invented value.
pub fn sha256_file_hex(path: &Path) -> Result<String, String> {
    use std::io::Read as _;
    let mut f = std::fs::File::open(path).map_err(|e| format!("sha256 {}: {e}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| format!("sha256 {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b64_roundtrip() {
        let raw = b"AFRAIM72 integrity";
        assert_eq!(b64_decode(&b64_encode(raw)).unwrap(), raw);
    }

    #[test]
    fn sha256_hex_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sha256_file_hex_matches_sha256_hex_on_known_bytes() {
        let d = std::env::temp_dir().join(format!("a72-int-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("f.bin");
        std::fs::write(&p, b"abc").unwrap();
        // the streaming file digest equals the in-memory digest on the same bytes
        assert_eq!(sha256_file_hex(&p).unwrap(), sha256_hex(b"abc"));
        // a file larger than one 256KB chunk digests the whole stream
        let big = vec![0x5Au8; 256 * 1024 + 7];
        std::fs::write(&p, &big).unwrap();
        assert_eq!(sha256_file_hex(&p).unwrap(), sha256_hex(&big));
        // an unreadable path is an honest error, never an invented digest
        assert!(sha256_file_hex(&d.join("missing.bin")).is_err());
        std::fs::remove_dir_all(d).ok();
    }
}
