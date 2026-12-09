//! secret — SecretStore (DPAPI ProtectedData replacement per V2-NOTE).
//! Sandbox reality: Windows DPAPI is not available on Linux; this build uses a
//! local key file (0600) + AES-256-GCM with an authentication tag. Wrong key or
//! tampered blob = hard error, never silent plaintext (R-11). The Windows build
//! binds the same trait to DPAPI and migrates the v1 vault into it (one-way).

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 12;
pub const SCHEMA: u64 = 2;

#[derive(Serialize, Deserialize)]
struct Vault {
    schema: u64,
    nonce_b64: String,
    blob_b64: String, // AES-256-GCM over JSON map
}

#[derive(Serialize, Deserialize, Default)]
struct Secrets(BTreeMap<String, String>);

pub struct SecretStore {
    dir: PathBuf,
}

impl SecretStore {
    pub fn open(dir: impl Into<PathBuf>) -> std::io::Result<SecretStore> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        Ok(SecretStore { dir })
    }

    fn key_path(&self) -> PathBuf {
        self.dir.join("secret.key")
    }
    fn vault_path(&self) -> PathBuf {
        self.dir.join("secrets.vault")
    }

    fn load_or_create_key(&self) -> std::io::Result<Key32> {
        match fs::read(self.key_path()) {
            Ok(bytes) if bytes.len() == KEY_LEN => {
                Ok(Key32(bytes.try_into().expect("length checked above")))
            }
            _ => {
                let mut k = [0u8; KEY_LEN];
                rand::thread_rng().fill_bytes(&mut k);
                fs::write(self.key_path(), k)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(self.key_path(), fs::Permissions::from_mode(0o600))?;
                }
                Ok(Key32(k))
            }
        }
    }

    fn load_vault(&self, key: &Key32) -> std::io::Result<Secrets> {
        let path = self.vault_path();
        if !path.exists() {
            return Ok(Secrets::default());
        }
        let raw = fs::read_to_string(&path)?;
        let vault: Vault =
            serde_json::from_str(&raw).map_err(|e| io(&format!("vault corrupt: {e}")))?;
        if vault.schema > SCHEMA {
            return Err(io("vault from a newer version — refusing"));
        }
        let nonce_bytes = b64d(&vault.nonce_b64)?;
        let blob = b64d(&vault.blob_b64)?;
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key.0));
        let pt = cipher
            .decrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: &blob,
                    aad: b"a72-secretstore-v2",
                },
            )
            .map_err(|_| io("secret vault authentication failed — wrong key or tampered blob"))?;
        serde_json::from_slice(&pt).map_err(|e| io(&format!("secret map corrupt: {e}")))
    }

    fn store_vault(&self, key: &Key32, secrets: &Secrets) -> std::io::Result<()> {
        let mut nonce = [0u8; NONCE_LEN];
        rand::thread_rng().fill_bytes(&mut nonce);
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key.0));
        let pt = serde_json::to_vec(secrets)?;
        let blob = cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: &pt,
                    aad: b"a72-secretstore-v2",
                },
            )
            .map_err(|e| io(&format!("encrypt failed: {e}")))?;
        let vault = Vault {
            schema: SCHEMA,
            nonce_b64: b64e(&nonce),
            blob_b64: b64e(&blob),
        };
        fs::write(self.vault_path(), serde_json::to_string(&vault)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(self.vault_path(), fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }

    pub fn set(&self, name: &str, value: &str) -> std::io::Result<()> {
        let key = self.load_or_create_key()?;
        let mut s = self.load_vault(&key)?;
        s.0.insert(name.to_string(), value.to_string());
        self.store_vault(&key, &s)
    }

    pub fn get(&self, name: &str) -> std::io::Result<Option<String>> {
        let key = self.load_or_create_key()?;
        let s = self.load_vault(&key)?;
        Ok(s.0.get(name).cloned())
    }

    /// v1 plaintext vault migration (one-way): read legacy entries, re-store
    /// encrypted, delete the plaintext file.
    pub fn migrate_plaintext_v1(&self, legacy_path: &Path) -> std::io::Result<usize> {
        if !legacy_path.exists() {
            return Ok(0);
        }
        let raw = fs::read_to_string(legacy_path)?;
        let legacy: BTreeMap<String, String> =
            serde_json::from_str(&raw).map_err(|e| io(&format!("legacy vault corrupt: {e}")))?;
        let n = legacy.len();
        for (k, v) in legacy {
            self.set(&k, &v)?;
        }
        fs::remove_file(legacy_path)?;
        Ok(n)
    }
}

struct Key32([u8; KEY_LEN]);

fn io(msg: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, msg)
}

fn b64e(b: &[u8]) -> String {
    // Small base64 (std alphabet, padded) to avoid an extra dependency.
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for chunk in b.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64d(s: &str) -> std::io::Result<Vec<u8>> {
    let mut vals = Vec::with_capacity(s.len());
    for c in s.bytes() {
        if c == b'=' {
            break;
        }
        let v = B64
            .iter()
            .position(|&x| x == c)
            .ok_or_else(|| io("bad base64"))? as u32;
        vals.push(v);
    }
    let mut out = Vec::with_capacity(vals.len() * 3 / 4);
    for chunk in vals.chunks(4) {
        let n = chunk.iter().fold(0u32, |acc, &v| (acc << 6) | v) << (6 * (4 - chunk.len()) as u32);
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_wrong_key_fails() {
        let dir = tempfile::tempdir().unwrap();
        let store = SecretStore::open(dir.path()).unwrap();
        store.set("ftp.user", "demo").unwrap();
        store.set("ftp.pass", "password").unwrap();
        assert_eq!(store.get("ftp.user").unwrap().as_deref(), Some("demo"));

        // A fresh store (new key) cannot authenticate the old vault.
        let dir2 = tempfile::tempdir().unwrap();
        let store2 = SecretStore::open(dir2.path()).unwrap();
        std::fs::copy(store.vault_path(), dir2.path().join("secrets.vault")).unwrap();
        let err = store2.get("ftp.user").unwrap_err();
        assert!(err.to_string().contains("authentication failed"), "{err}");
    }

    #[test]
    fn tampered_blob_fails_loudly() {
        let dir = tempfile::tempdir().unwrap();
        let store = SecretStore::open(dir.path()).unwrap();
        store.set("k", "v").unwrap();
        let p = store.vault_path();
        let mut raw = fs::read_to_string(&p).unwrap();
        // flip one blob char in place (safe string surgery)
        let pos = raw.find("blob_b64").unwrap() + 15;
        let ch = raw.as_bytes()[pos];
        let flipped = if ch == b'A' { 'B' } else { 'A' };
        raw.replace_range(pos..pos + 1, &flipped.to_string());
        fs::write(&p, &raw).unwrap();
        assert!(
            store.get("k").is_err(),
            "tampering must be rejected, not ignored"
        );
    }

    #[test]
    fn plaintext_v1_migrates_one_way() {
        let dir = tempfile::tempdir().unwrap();
        let legacy = dir.path().join("legacy.json");
        std::fs::write(&legacy, r#"{"proxy.user":"u","proxy.pass":"p"}"#).unwrap();
        let store = SecretStore::open(dir.path().join("ss")).unwrap();
        assert_eq!(store.migrate_plaintext_v1(&legacy).unwrap(), 2);
        assert_eq!(store.get("proxy.pass").unwrap().as_deref(), Some("p"));
        assert!(
            !legacy.exists(),
            "plaintext file must be removed after migration"
        );
        assert_eq!(store.migrate_plaintext_v1(&legacy).unwrap(), 0);
    }

    #[test]
    fn key_file_is_0600_on_unix() {
        let dir = tempfile::tempdir().unwrap();
        let store = SecretStore::open(dir.path()).unwrap();
        store.set("a", "b").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let m = fs::metadata(store.key_path()).unwrap().permissions().mode();
            assert_eq!(m & 0o077, 0, "key file must not be group/world accessible");
        }
    }
}
