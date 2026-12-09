//! Ported from src/Afraim72.Core/SecretStore.cs.
//!
//! R5-TR-B (owner directive 3): REAL at-rest protection keyed by the OS/machine.
//!
//! - Windows: DPAPI (CryptProtectData/CryptUnprotectData via windows-sys) is REAL code
//!   and stays. In THIS environment it is compile-only tested (there is no Windows
//!   runner here); that honesty is documented, not hidden — testing it is deferred by
//!   an explicit owner decision, not a new blocker.
//! - Linux: R4's `a72plain:` prefix-tagging is REPLACED at the keyed boundary
//!   (`protect_with`/`unprotect_with`) by real encryption: AES-256-CBC + HMAC-SHA256
//!   encrypt-then-MAC, marker `a72enc:v1:` = base64(IV || ciphertext || HMAC-tag),
//!   fresh OS-RNG IV per record, constant-time MAC verification (hmac crate's
//!   `verify_slice`, subtle-backed) BEFORE any byte is decrypted. Key material is a
//!   machine-bound key file `data_dir/keys/at-rest.key`: 32 random OS-RNG bytes, mode
//!   0600, created on first use, mixed with /etc/machine-id at derivation time, so a
//!   copied store file fails MAC verification honestly on another machine.
//!
//! حرفيًا (توجيه المالك): «التشفير على Linux بمفتاح ملف 0600 مربوط بالجهاز — ليس DPAPI؛
//! DPAPI حقيقي على ويندوز (compile-only في هذه البيئة)».
//! صياغة خلية المقارنة المفروضة: «علامة/تشويش → الآن: تشفير بمفتاح الجهاز على Linux ·
//! DPAPI فعلي على ويندوز». (سجل «قبل»: «علامة/تشويش — ليس تشفيرًا على Linux».)
//! In English: on Linux this is REAL encryption with a machine-bound 0600 key file —
//! it is NOT DPAPI; DPAPI is real on Windows (compile-only tested in this environment).
//!
//! Legacy compatibility (never destroy data): values marked `a72plain:b64:` /
//! `a72plain:`, raw unmarked values, and `a72dpapi:` records all load unchanged through
//! `unprotect_with`'s legacy path; every keyed save re-protects from plaintext memory,
//! so legacy values upgrade to `a72enc:v1:` on the next save automatically.
//!
//! RETIREMENT (stated, not left open-ended): this legacy read path lives only until every
//! store file written by R4 has passed through ONE save cycle. One save is enough by
//! construction, because `Store::save` re-protects from plaintext memory, and
//! `store.rs::legacy_a72plain_values_load_and_upgrade_on_save` already proves an R4 file
//! upgrades to `a72enc:v1:` with no marker, no plaintext and no base64 form left on disk.
//! What retires it: the first release that can assume no supported install still writes
//! these three shapes. At that point the shapes below are deleted together with that test,
//! and a store still carrying them fails honestly at load instead of being read. Until
//! that release ships, deleting them would destroy a real user's passwords on load, which
//! is the one outcome this path exists to prevent. Do not extend this list: a new legacy
//! shape needs its own retirement line here.
//!
//! The keyless `protect`/`unprotect` below keep R4's marker scheme verbatim: they are
//! the documented no-keys path (emergency/fallback and callers that have no data_dir —
//! e.g. settings.rs until it is wired to `AtRestKeys`), NOT the primary save path any
//! more. Honest label: that path is a marker, NOT encryption.

#[derive(Debug)]
pub struct SecretError(pub String);

impl std::fmt::Display for SecretError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "secret store: {}", self.0)
    }
}

// Windows: REAL DPAPI. Compile-only tested in this environment (Linux container, no
// Windows target/runner) — per the explicit owner decision this testing stays deferred;
// we do NOT fake DPAPI tests on Linux.
#[cfg(windows)]
mod imp {
    use super::SecretError;
    // R7 fix: HANDLE was imported but never used (unused import on x86_64-pc-windows-gnu).
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    pub fn protect(secret: Option<&str>) -> Result<String, SecretError> {
        let Some(s) = secret else {
            return Ok(String::new());
        };
        if s.is_empty() {
            return Ok(String::new());
        }
        // Idempotency, decided by evidence rather than by a prefix. The store save
        // boundary re-protects on every persist, so an already-wrapped value must not be
        // wrapped again — but a value that merely STARTS with the marker is not evidence
        // of that: it is whatever the user typed. Until 2026-12-09 this returned any
        // `a72dpapi:`-prefixed string unchanged, so a password beginning with the marker
        // reached downloads.json in clear text on Windows, which is the same defect
        // R4-TR8F closed on the non-Windows twin by escaping marker-prefixed values.
        // The test is now an actual unprotect: a genuine blob under this user's key
        // decodes (keep it), anything else is a typed password that looks like a blob and
        // is wrapped whole below — DPAPI is content-agnostic, so it round-trips
        // byte-exactly. A typed password that IS a valid blob under this user's key
        // remains the only unhandled case, and it is not a value anyone can type.
        // Windows has no cheap structural check for a DPAPI blob, so the test is the
        // decode itself: a genuine blob under this user's key unwraps, anything else is a
        // typed password and is wrapped below. Re-wrapping a non-blob loses nothing — it
        // decrypts back to exactly the same string — so unlike the envelope path there is
        // no corrupt record to preserve here.
        if s.starts_with("a72dpapi:") && unprotect(Some(s)).is_ok() {
            return Ok(s.to_string());
        }
        let bytes = s.as_bytes();
        // R7 fix (windows-sys 0.61): CRYPTOAPI_BLOB was renamed CRYPT_INTEGER_BLOB in the
        // windows-rs 0.58+ API — same layout (cbData/pbData), same DPAPI contract.
        let blob_in = CRYPT_INTEGER_BLOB {
            cbData: bytes.len() as u32,
            pbData: bytes.as_ptr() as *mut u8,
        };
        let mut blob_out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &blob_in,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut blob_out,
            )
        };
        if ok == 0 {
            return Err(SecretError("CryptProtectData failed".into()));
        }
        let out = unsafe { std::slice::from_raw_parts(blob_out.pbData, blob_out.cbData as usize) };
        let encoded = crate::integrity::b64_encode(out);
        unsafe {
            LocalFree(blob_out.pbData as _);
        }
        Ok(format!("a72dpapi:{encoded}"))
    }

    pub fn unprotect(stored: Option<&str>) -> Result<String, SecretError> {
        let Some(s) = stored else {
            return Ok(String::new());
        };
        if s.is_empty() {
            return Ok(String::new());
        }
        // R4-TR8F (challenge 3-b): files moved from the non-Windows fallback also speak
        // the marker scheme. `a72plain:b64:` is the ESCAPED form — the base64 payload is
        // the whole original, byte-exact. `a72plain:` without b64 is the legacy fallback
        // marker (files written before the escape existed) — strip the prefix.
        if let Some(b64) = s.strip_prefix("a72plain:b64:") {
            let bytes = crate::integrity::b64_decode(b64)
                .ok_or_else(|| SecretError("bad base64 in a72plain:b64 marker".into()))?;
            return Ok(String::from_utf8_lossy(&bytes).into_owned());
        }
        if let Some(plain) = s.strip_prefix("a72plain:") {
            return Ok(plain.to_string());
        }
        let Some(encoded) = s.strip_prefix("a72dpapi:") else {
            // legacy plain value: return as-is (C# compat)
            return Ok(s.to_string());
        };
        let bytes = crate::integrity::b64_decode(encoded)
            .ok_or_else(|| SecretError("bad base64".into()))?;
        let blob_in = CRYPT_INTEGER_BLOB {
            cbData: bytes.len() as u32,
            pbData: bytes.as_ptr() as *mut u8,
        };
        let mut blob_out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &blob_in,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut blob_out,
            )
        };
        if ok == 0 {
            return Err(SecretError("CryptUnprotectData failed".into()));
        }
        let out = unsafe { std::slice::from_raw_parts(blob_out.pbData, blob_out.cbData as usize) };
        let plain = String::from_utf8_lossy(out).to_string();
        unsafe {
            LocalFree(blob_out.pbData as _);
        }
        Ok(plain)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::SecretError;

    /// R5-TR-B: this is now the KEYLESS path only — R4's marker scheme kept VERBATIM for
    /// compatibility. It is NOT encryption (honest label: علامة/تشويش) and it is NOT the
    /// primary save path any more: the keyed save boundary uses `protect_with` (real
    /// AES-256-CBC + HMAC-SHA256 on Linux, DPAPI on Windows). This path remains for:
    /// (a) callers that have no data_dir (settings.rs until it is wired to AtRestKeys),
    /// (b) the documented fallback when the machine-bound key is unavailable (see
    /// store.rs — failure to load keys falls back here with a warn, never silent).
    ///
    /// R4-TR8 (AR-18): the marker scheme. R4-TR8F (challenge 3-b, probe D1): the old
    /// already-marked pass-through guard corrupted a REAL password that happens to start
    /// with the marker — `a72plain:realpw` was stored raw, then the loader stripped the
    /// prefix and sent `realpw` on the wire. The marker has an ESCAPED form:
    /// - protect: a value already starting with a marker prefix (`a72plain:` or
    ///   `a72dpapi:`) is wrapped whole as `a72plain:b64:<base64(original)>`; anything
    ///   else as `a72plain:<value>` (legacy behavior unchanged).
    /// - unprotect: `a72plain:b64:<rest>` → base64-decode (the escaped original,
    ///   byte-exact); `a72plain:<rest>` without b64 → strip the prefix (legacy compat
    ///   with files written before the escape existed); unmarked → unchanged.
    ///   otect/unprotect are exact inverses for EVERY input, so a marker-prefixed
    ///   ssword roundtrips byte-exactly and arbitrary nesting survives.
    ///
    /// Honest residue: a LEGACY file (pre-escape) that stored a real password which
    /// itself started with `a72plain:` is already ambiguous on disk — the old scheme
    /// wrote it unwrapped, so no reader can reconstruct it. New writes never produce
    /// that shape. A legacy `a72plain:b64:<invalid base64>` fails with Err (the caller
    /// keeps the stored value and warns) instead of guessing.
    pub fn protect(secret: Option<&str>) -> Result<String, SecretError> {
        match secret {
            None | Some("") => Ok(String::new()),
            Some(s) if s.starts_with("a72plain:") || s.starts_with("a72dpapi:") => Ok(format!(
                "a72plain:b64:{}",
                crate::integrity::b64_encode(s.as_bytes())
            )),
            Some(s) => Ok(format!("a72plain:{s}")),
        }
    }

    pub fn unprotect(stored: Option<&str>) -> Result<String, SecretError> {
        match stored {
            None | Some("") => Ok(String::new()),
            Some(s) => {
                if let Some(b64) = s.strip_prefix("a72plain:b64:") {
                    let bytes = crate::integrity::b64_decode(b64)
                        .ok_or_else(|| SecretError("bad base64 in a72plain:b64 marker".into()))?;
                    return Ok(String::from_utf8_lossy(&bytes).into_owned());
                }
                match s.strip_prefix("a72plain:") {
                    Some(plain) => Ok(plain.to_string()),
                    None => Ok(s.to_string()),
                }
            }
        }
    }
}

// ==================== R5-TR-B: real at-rest protection ====================

/// Machine-bound key material for at-rest protection.
///
/// - Linux (and other unix): derived from `data_dir/keys/at-rest.key` (32 OS-RNG bytes,
///   mode 0600) mixed with the machine-id — see `at_rest_keys_from_data_dir`.
/// - Windows: empty marker struct — DPAPI derives per-user keys inside the OS, so no
///   key file is needed; `protect_with`/`unprotect_with` delegate straight to DPAPI.
///
/// Debug is implemented manually and REDACTED: raw key bytes must never leak into logs.
#[derive(Clone)]
#[cfg(not(windows))]
pub struct AtRestKeys {
    enc_key: [u8; 32],
    mac_key: [u8; 32],
}

#[cfg(not(windows))]
impl std::fmt::Debug for AtRestKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AtRestKeys(<redacted>)")
    }
}

#[cfg(windows)]
#[derive(Clone)]
pub struct AtRestKeys;

#[cfg(windows)]
impl std::fmt::Debug for AtRestKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AtRestKeys(dpapi)")
    }
}

use std::path::Path;

/// Loads (or creates on first use) the machine-bound at-rest key material for `data_dir`.
///
/// - Windows: always succeeds — DPAPI needs no key file.
/// - Linux: creates `data_dir/keys/at-rest.key` (32 OS-RNG bytes, 0600) on first use and
///   refuses honestly when the machine-id is unavailable, the existing key file has a
///   wrong length, or its permissions are looser than 0600 (owner directive: refuse, do
///   not silently fix or regenerate — a regenerated key would make stored secrets
///   unrecoverable).
#[cfg(windows)]
pub fn at_rest_keys_from_data_dir(data_dir: &Path) -> Result<AtRestKeys, SecretError> {
    let _ = data_dir; // DPAPI keys are per-user inside the OS; nothing to load here.
    Ok(AtRestKeys)
}

#[cfg(not(windows))]
pub fn at_rest_keys_from_data_dir(data_dir: &Path) -> Result<AtRestKeys, SecretError> {
    at_rest::at_rest_keys_from_data_dir(data_dir)
}

/// Keyed at-rest protection. `protect_with` is the SAVE-boundary entry point: it maps a
/// plaintext value to its at-rest form.
///
/// - Windows: real DPAPI (`a72dpapi:` marker; idempotency guard for `a72dpapi:`-prefixed
///   values — see `imp::protect` and its documented residual class).
/// - Linux: real encryption — `a72enc:v1:` + base64(IV || ciphertext || HMAC-tag),
///   AES-256-CBC with PKCS7 padding from the cbc crate, HMAC-SHA256 encrypt-then-MAC.
///
/// Idempotency (owner directive): an already-protected value is not wrapped twice — but
/// "already protected" is decided by VERIFYING it, never by its prefix. A value that
/// merely starts with `a72enc:v1:` (or, on Windows, `a72dpapi:`) is what the user typed,
/// and treating the prefix as proof wrote such a password to disk in the clear on the
/// shipping platform (found 2026-12-09; the Linux twin had the same shape). The rule now:
/// pass a value through only when `unprotect_with` verifies it as ours — the HMAC for the
/// envelope, a real DPAPI decode for the Windows blob — and encrypt everything else, which
/// round-trips a typed marker-looking password byte-exactly.
#[cfg(windows)]
pub fn protect_with(secret: Option<&str>, keys: &AtRestKeys) -> Result<String, SecretError> {
    let _ = keys; // DPAPI derives its keys inside the OS.
    imp::protect(secret)
}

#[cfg(not(windows))]
pub fn protect_with(secret: Option<&str>, keys: &AtRestKeys) -> Result<String, SecretError> {
    at_rest::protect_with(secret, keys)
}

/// Keyed at-rest unprotection (LOAD-boundary entry point). Order of checks:
/// 1. `a72enc:v1:<rest>` → decode; if `rest` is NOT a valid envelope (bad base64, < 64
///    bytes, ciphertext not a whole number of AES blocks) it was never written by
///    `protect_with` — literal fallback returns the WHOLE original value (the escape
///    strategy that keeps a real marker-prefixed password byte-exact, and keeps legacy
///    raw files loading). If it IS a valid envelope: verify the MAC FIRST (constant
///    time), then decrypt. MAC failure ⇒ `Err("at-rest record failed MAC verification")`
///    — no byte is decrypted, no garbage returned. Pad failure after a verified MAC ⇒
///    honest textual refusal.
/// 2. `a72plain:b64:` / `a72plain:` / unmarked raw values → EXACT R4 legacy behavior.
/// - Windows: delegates to real DPAPI.
#[cfg(windows)]
pub fn unprotect_with(stored: Option<&str>, keys: &AtRestKeys) -> Result<String, SecretError> {
    let _ = keys;
    imp::unprotect(stored)
}

#[cfg(not(windows))]
pub fn unprotect_with(stored: Option<&str>, keys: &AtRestKeys) -> Result<String, SecretError> {
    at_rest::unprotect_with(stored, keys)
}

#[cfg(not(windows))]
mod at_rest {
    use super::{AtRestKeys, SecretError};
    use crate::integrity::{b64_decode, b64_encode};
    use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
    use hmac::{Hmac, Mac};
    use rand::RngCore as _;
    use sha2::Sha256;
    use std::fs;
    use std::path::{Path, PathBuf};

    /// The R5 at-rest marker: `a72enc:v1:` + base64(IV || ciphertext || HMAC-tag).
    pub(super) const MARKER: &str = "a72enc:v1:";
    pub(super) const MAC_FAIL: &str = "at-rest record failed MAC verification";
    const IV_LEN: usize = 16;
    const TAG_LEN: usize = 32;
    /// iv(16) + at least one AES block of ciphertext(16) + tag(32).
    const MIN_ENVELOPE: usize = IV_LEN + 16 + TAG_LEN;

    type HmacSha256 = Hmac<Sha256>;
    type Aes256CbcEnc = cbc::Encryptor<aes::Aes256>;
    type Aes256CbcDec = cbc::Decryptor<aes::Aes256>;

    fn hmac_sha256(key: &[u8], msg: &[u8]) -> Vec<u8> {
        // HMAC-SHA256 accepts ANY key length; new_from_slice cannot fail here
        // (the returned error exists for length-restricted MACs only).
        let mut mac = HmacSha256::new_from_slice(key)
            .expect("HMAC-SHA256 accepts any key length — infallible by construction");
        mac.update(msg);
        mac.finalize().into_bytes().to_vec()
    }

    /// Machine-binding derivation chain — the owner order's LITERAL formula (§B2-2):
    ///   enc_key  = HMAC-SHA256(key = keyfile_bytes, msg = b"a72enc-v1-enc" || machine_id_bytes)
    ///   mac_key  = HMAC-SHA256(key = keyfile_bytes, msg = b"a72enc-v1-mac" || machine_id_bytes)
    /// (R5-TR-B-E2 recalibration: the first executor's mixed-form derivation deviated from
    /// the order's letter — key separation now uses exactly the order's two HMAC domains
    /// `"a72enc-v1-enc"` / `"a72enc-v1-mac"` over the keyfile, byte-identical to the
    /// verifier's independent replica `scratch/probe_a72enc.py`.)
    /// Key separation: two distinct HMAC domains over the SAME keyfile key. Machine
    /// binding: the TRIMMED machine-id bytes inside the message make the derived keys
    /// machine-bound — a store file moved to another machine fails MAC verification
    /// honestly (tested). The trim policy is PINNED (challenge D6): machine-id bytes
    /// are the file text with surrounding ASCII whitespace stripped ONCE (a trailing
    /// `\n` must NOT enter the derivation); `machine_id_bytes_is_trimmed_and_stable`
    /// pins this.
    pub(super) fn derive_at_rest_keys(keyfile_bytes: &[u8], machine_id: &[u8]) -> AtRestKeys {
        let mut enc_msg = Vec::with_capacity(13 + machine_id.len());
        enc_msg.extend_from_slice(b"a72enc-v1-enc");
        enc_msg.extend_from_slice(machine_id);
        let mut enc_key = [0u8; 32];
        enc_key.copy_from_slice(&hmac_sha256(keyfile_bytes, &enc_msg));
        let mut mac_msg = Vec::with_capacity(13 + machine_id.len());
        mac_msg.extend_from_slice(b"a72enc-v1-mac");
        mac_msg.extend_from_slice(machine_id);
        let mut mac_key = [0u8; 32];
        mac_key.copy_from_slice(&hmac_sha256(keyfile_bytes, &mac_msg));
        AtRestKeys { enc_key, mac_key }
    }

    fn default_machine_id_candidates() -> Vec<PathBuf> {
        vec![
            PathBuf::from("/etc/machine-id"),
            PathBuf::from("/var/lib/dbus/machine-id"),
        ]
    }

    /// PINNED trim policy (challenge D6): the machine-id bytes entering the derivation
    /// are the file text with surrounding ASCII whitespace stripped ONCE (`str::trim`) —
    /// on this class of hosts `/etc/machine-id` is 32 hex chars + a trailing `\n`, and
    /// that newline must NOT enter the HMAC. The policy is frozen: changing it in a
    /// later release would make every stored record fail its MAC (data loss, not
    /// corruption) — see `machine_id_bytes_is_trimmed_and_stable`.
    fn machine_id_from(candidates: &[PathBuf]) -> Result<Vec<u8>, SecretError> {
        for p in candidates {
            if let Ok(text) = fs::read_to_string(p) {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    return Ok(trimmed.as_bytes().to_vec());
                }
            }
        }
        // No invented fallback: refusal is the owner-mandated behavior (B2-2 / §9-4).
        Err(SecretError(
            "machine-id unavailable for at-rest key binding".into(),
        ))
    }

    pub(super) fn at_rest_keys_from_data_dir(data_dir: &Path) -> Result<AtRestKeys, SecretError> {
        at_rest_keys_from_parts(data_dir, &default_machine_id_candidates())
    }

    /// Testable variant: the machine-id candidate paths are injectable (work order §6
    /// `at_rest_keys_refuse_missing_machine_id` — tested by injection, not by mangling
    /// the real filesystem). Order matters: machine-id is resolved BEFORE any key file
    /// is created, so an unsupported machine refuses without leaving stray files.
    pub(super) fn at_rest_keys_from_parts(
        data_dir: &Path,
        machine_id_candidates: &[PathBuf],
    ) -> Result<AtRestKeys, SecretError> {
        let machine_id = machine_id_from(machine_id_candidates)?;
        let keyfile = load_or_create_key_file(&data_dir.join("keys").join("at-rest.key"))?;
        Ok(derive_at_rest_keys(&keyfile, &machine_id))
    }

    fn load_or_create_key_file(path: &Path) -> Result<Vec<u8>, SecretError> {
        match fs::read(path) {
            Ok(bytes) => checked_existing(path, bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => create_key_file(path),
            Err(e) => Err(SecretError(format!("at-rest key file unreadable: {e}"))),
        }
    }

    /// An EXISTING key file must be exactly 32 bytes and no looser than 0600.
    /// Owner directive (R5): a loose-permission file is REFUSED, not silently fixed;
    /// a wrong-length file is REFUSED, never regenerated over (regeneration would make
    /// every stored secret unrecoverable — the refusal is the honest behavior).
    fn checked_existing(path: &Path, bytes: Vec<u8>) -> Result<Vec<u8>, SecretError> {
        if bytes.len() != 32 {
            return Err(SecretError(format!(
                "at-rest key file has wrong length: got {} bytes, want 32 — refusing (regenerating would make stored secrets unrecoverable)",
                bytes.len()
            )));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(path)
                .map_err(|e| SecretError(format!("at-rest key file stat failed: {e}")))?
                .permissions()
                .mode();
            if mode & 0o077 != 0 {
                return Err(SecretError(format!(
                    "at-rest key file permissions are too loose: {:o} (want 0600) — refusing to use it",
                    mode & 0o777
                )));
            }
        }
        Ok(bytes)
    }

    /// First-use creation: 32 OS-RNG bytes, written atomically (tmp → fsync → rename),
    /// mode 0600 from birth on unix (`OpenOptionsExt::mode`), then set EXPLICITLY again
    /// with `PermissionsExt` after the rename (owner directive) so the mode holds
    /// regardless of umask.
    fn create_key_file(path: &Path) -> Result<Vec<u8>, SecretError> {
        let parent = path
            .parent()
            .ok_or_else(|| SecretError("at-rest key path has no parent".into()))?;
        fs::create_dir_all(parent)
            .map_err(|e| SecretError(format!("cannot create keys directory: {e}")))?;
        let mut key = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut key);
        let tmp = path.with_extension("tmp");
        match write_key_tmp(&tmp, &key) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                // A concurrent creator won the race — their key file is authoritative.
                return load_existing(path);
            }
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                return Err(SecretError(format!("cannot create at-rest key file: {e}")));
            }
        }
        fs::rename(&tmp, path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            SecretError(format!("cannot move at-rest key file into place: {e}"))
        })?;
        enforce_0600(path)?;
        Ok(key.to_vec())
    }

    fn write_key_tmp(tmp: &Path, key: &[u8]) -> std::io::Result<()> {
        use std::io::Write as _;
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            let mut f = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(tmp)?;
            f.write_all(key)?;
            f.sync_all()?;
        }
        #[cfg(not(unix))]
        {
            let _ = tmp;
            let _ = key;
            unimplemented!(
                "non-unix at-rest key creation is unreachable: machine-id refusal fires first"
            );
        }
        Ok(())
    }

    /// Explicit 0600 via `std::os::unix::fs::PermissionsExt` (owner directive). Applied
    /// after creation. On LOAD the mode is checked and a looser file is REFUSED (see
    /// `checked_existing`) — per the owner directive we refuse, we do not silently fix.
    fn enforce_0600(path: &Path) -> Result<(), SecretError> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))
                .map_err(|e| SecretError(format!("cannot set 0600 on at-rest key file: {e}")))?;
        }
        #[cfg(not(unix))]
        {
            let _ = path;
        }
        Ok(())
    }

    fn load_existing(path: &Path) -> Result<Vec<u8>, SecretError> {
        match fs::read(path) {
            Ok(bytes) => checked_existing(path, bytes),
            Err(e) => Err(SecretError(format!("at-rest key file unreadable: {e}"))),
        }
    }

    pub(super) fn protect_with(
        secret: Option<&str>,
        keys: &AtRestKeys,
    ) -> Result<String, SecretError> {
        match secret {
            None | Some("") => Ok(String::new()),
            // Idempotency guard (owner directive): an already-encrypted record is passed
            // through, NOT double-wrapped. Residual class documented at the public
            // `protect_with` (real passwords starting with the marker round-trip via
            // unprotect_with's literal fallback).
            // Idempotency by evidence, not by prefix (2026-12-09): a value that merely
            // STARTS with the marker is whatever the user typed, and returning it raw put
            // a typed password on disk in the clear. It is kept only when it verifies as
            // one of our envelopes — the HMAC decides, not the text — and anything else is
            // encrypted below, which still keeps the persist boundary from double-wrapping.
            // "Ours" is decided by the envelope's own structure, not by the prefix and not
            // by `unprotect_with` returning Ok: that function deliberately falls back to
            // returning the whole value when the remainder is not envelope-shaped, so its
            // Ok cannot tell a real record from a typed lookalike. valid_envelope is the
            // same predicate it uses, which also keeps a corrupt-but-envelope-shaped record
            // byte-exact on the next save instead of re-encrypting it.
            Some(s) if s.starts_with(MARKER) && valid_envelope(&s[MARKER.len()..]).is_some() => {
                Ok(s.to_string())
            }
            Some(s) => {
                // Fresh OS-RNG IV per record — CBC with a repeated IV is detectable, so
                // this is non-negotiable (work order §5; tested: fresh-IV test).
                let mut iv = [0u8; IV_LEN];
                rand::rngs::OsRng.fill_bytes(&mut iv);
                let ct = Aes256CbcEnc::new((&keys.enc_key).into(), (&iv).into())
                    .encrypt_padded_vec_mut::<Pkcs7>(s.as_bytes());
                let mut mac = HmacSha256::new_from_slice(&keys.mac_key)
                    .expect("HMAC-SHA256 accepts any key length — infallible by construction");
                mac.update(&iv);
                mac.update(&ct);
                let tag = mac.finalize().into_bytes();
                let mut envelope = Vec::with_capacity(IV_LEN + ct.len() + TAG_LEN);
                envelope.extend_from_slice(&iv);
                envelope.extend_from_slice(&ct);
                envelope.extend_from_slice(&tag);
                Ok(format!("{MARKER}{}", b64_encode(&envelope)))
            }
        }
    }

    pub(super) fn unprotect_with(
        stored: Option<&str>,
        keys: &AtRestKeys,
    ) -> Result<String, SecretError> {
        let Some(s) = stored else {
            return Ok(String::new());
        };
        if s.is_empty() {
            return Ok(String::new());
        }
        if let Some(rest) = s.strip_prefix(MARKER) {
            // Escape strategy (owner directive): if the remainder does not decode as a
            // VALID envelope (bad base64, < 64 bytes, ct not a whole number of AES
            // blocks), this value was never written by protect_with — it is a real
            // password that starts with the marker (or a legacy raw value): return the
            // WHOLE original string. Trade-off documented: a record whose corruption
            // breaks its base64 also lands here and is kept as-stored (never fabricated,
            // never destroyed); a corruption that survives base64 is refused by the MAC.
            let Some(envelope) = valid_envelope(rest) else {
                return Ok(s.to_string());
            };
            let (iv, tail) = envelope.split_at(IV_LEN);
            let (ct, tag) = tail.split_at(tail.len() - TAG_LEN);
            // Encrypt-then-MAC: the MAC covers IV||ciphertext and is verified FIRST,
            // in constant time (hmac crate's verify_slice, subtle-backed) — a failed tag
            // never decrypts a single byte, never returns garbage as success.
            let mut mac = HmacSha256::new_from_slice(&keys.mac_key)
                .expect("HMAC-SHA256 accepts any key length — infallible by construction");
            mac.update(iv);
            mac.update(ct);
            if mac.verify_slice(tag).is_err() {
                return Err(SecretError(MAC_FAIL.into()));
            }
            let pt = Aes256CbcDec::new((&keys.enc_key).into(), iv.into())
                .decrypt_padded_vec_mut::<Pkcs7>(ct)
                .map_err(|_| {
                    // A verified MAC with a broken pad means the record was written by a
                    // different scheme/bug — refuse textually, never panic, never guess.
                    SecretError(
                        "at-rest record failed PKCS7 unpadding after MAC verification".into(),
                    )
                })?;
            return Ok(String::from_utf8_lossy(&pt).into_owned());
        }
        // Legacy markers (`a72plain:b64:`, `a72plain:`) and raw unmarked values: EXACT
        // R4 behavior — compatibility, never destroyed.
        super::imp::unprotect(stored)
    }

    /// Accepts ONLY a structurally valid envelope: valid base64, ≥ 64 bytes
    /// (iv + ≥1 AES block + tag) and ciphertext a whole number of AES blocks.
    fn valid_envelope(rest: &str) -> Option<Vec<u8>> {
        let env = b64_decode(rest)?;
        if env.len() < MIN_ENVELOPE || !(env.len() - IV_LEN - TAG_LEN).is_multiple_of(16) {
            return None;
        }
        Some(env)
    }
}

// Keyless legacy path (marker scheme, NOT encryption) — kept verbatim, see imp docs.
pub fn protect(secret: Option<&str>) -> Result<String, SecretError> {
    imp::protect(secret)
}

pub fn unprotect(stored: Option<&str>) -> Result<String, SecretError> {
    imp::unprotect(stored)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_stays_empty() {
        assert_eq!(protect(Some("")).unwrap(), "");
        assert_eq!(unprotect(Some("")).unwrap(), "");
        assert_eq!(unprotect(None).unwrap(), "");
    }

    #[test]
    fn roundtrip_returns_the_original_value() {
        let stored = protect(Some("p@ss")).unwrap();
        assert_ne!(stored, "p@ss");
        assert_eq!(unprotect(Some(&stored)).unwrap(), "p@ss");
    }

    /// R4-TR8 (AR-18) → R4-TR8F (challenge 3-b): the old "already-marked pass-through"
    /// guard is replaced by the ESCAPE form. A marker-prefixed value is opaque data —
    /// it must survive the roundtrip byte-exactly, so it is wrapped whole
    /// (`a72plain:b64:<base64(original)>`) instead of being collapsed. The Windows
    /// branch of the scheme compiles only on Windows; its behavior is platform-deferred
    /// and verified only by code review here (the `a72dpapi:` guard intentionally stays
    /// on Windows; see imp::protect there).
    #[cfg(not(windows))] // (the `imp::` path below is the non-Windows fallback)
    #[test]
    fn marker_prefixed_passwords_roundtrip_exactly() {
        for pw in [
            "a72plain:realpw",
            "a72dpapi:AAAA",
            "a72plain:b64:nested-marker",
        ] {
            let stored = protect(Some(pw)).unwrap();
            assert_ne!(
                stored, pw,
                "a marker-prefixed password must be escaped, not stored raw"
            );
            assert!(
                stored.starts_with("a72plain:b64:"),
                "escaped form: {stored}"
            );
            assert_eq!(
                unprotect(Some(&stored)).unwrap(),
                pw,
                "byte-exact roundtrip for {pw}"
            );
        }
    }

    /// Normal passwords keep the legacy marker behavior; legacy marked values (files
    /// written before the escape form existed) and legacy raw values still load.
    #[cfg(not(windows))]
    #[test]
    fn normal_and_legacy_values_keep_their_documented_behavior() {
        let stored = protect(Some("normalpw")).unwrap();
        assert_eq!(stored, "a72plain:normalpw");
        assert_eq!(unprotect(Some(&stored)).unwrap(), "normalpw");
        // legacy marked value (old protect wrote `a72plain:<pw>` unwrapped-payload)
        assert_eq!(unprotect(Some("a72plain:old-pw")).unwrap(), "old-pw");
        // legacy raw value: unchanged
        assert_eq!(unprotect(Some("raw-pw")).unwrap(), "raw-pw");
    }

    /// protect/unprotect stay exact inverses: re-protecting a protected value escapes it
    /// (never collapses), so nesting survives; the keyless save boundary (settings.rs
    /// until wired to AtRestKeys) always protects from plaintext memory (no wrap growth).
    #[cfg(not(windows))]
    #[test]
    fn re_protecting_a_protected_value_escapes_it_without_losing_the_roundtrip() {
        let once = protect(Some("p@ss")).unwrap();
        let twice = protect(Some(&once)).unwrap();
        assert_ne!(
            twice, once,
            "a marked-looking value is escaped, not passed through"
        );
        assert_eq!(unprotect(Some(&twice)).unwrap(), once);
        assert_eq!(unprotect(Some(&once)).unwrap(), "p@ss");
    }

    // ==================== R5-TR-B: at-rest encryption tests ====================
    // These tests are Linux-gated on purpose and honestly: the machine-bound keyfile
    // scheme (0600 + /etc/machine-id) is the Linux at-rest design; Windows is real DPAPI
    // (compile-only tested in this environment by explicit owner decision) and other
    // platforms refuse at the machine-id check rather than faking a key.

    #[cfg(target_os = "linux")]
    use super::at_rest::{derive_at_rest_keys, MAC_FAIL, MARKER};

    #[cfg(target_os = "linux")]
    fn at_rest_temp_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("a72-atrest-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[cfg(target_os = "linux")]
    fn key_file_path(d: &std::path::Path) -> std::path::PathBuf {
        d.join("keys").join("at-rest.key")
    }

    /// Owner-mandated test: first use creates `keys/at-rest.key` — 32 bytes, mode 0600 —
    /// and a second load reads the SAME key (no regeneration over a live key).
    #[cfg(target_os = "linux")]
    #[test]
    fn at_rest_key_file_is_created_with_0600() {
        use std::os::unix::fs::PermissionsExt;
        let d = at_rest_temp_dir("key0600");
        let keys = at_rest_keys_from_data_dir(&d).unwrap();
        let kp = key_file_path(&d);
        let bytes = std::fs::read(&kp).unwrap();
        assert_eq!(bytes.len(), 32, "key file must be exactly 32 random bytes");
        let mode = std::fs::metadata(&kp).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "key file must be 0600, got {:o}", mode);
        // second load: same machine, same key file, same derived keys — never regenerated
        let keys2 = at_rest_keys_from_data_dir(&d).unwrap();
        assert_eq!(
            std::fs::read(&kp).unwrap(),
            bytes,
            "key file bytes must not change on reload"
        );
        assert_eq!(
            keys2.enc_key, keys.enc_key,
            "derived enc key must be stable"
        );
        assert_eq!(
            keys2.mac_key, keys.mac_key,
            "derived mac key must be stable"
        );
        // and the loaded keys actually work
        let rec = protect_with(Some("p@ss"), &keys2).unwrap();
        assert_eq!(unprotect_with(Some(&rec), &keys).unwrap(), "p@ss");
        std::fs::remove_dir_all(d).ok();
    }

    /// Work order §6: a key file of any length other than 32 is refused with the literal
    /// message — no silent regeneration over a live key.
    #[cfg(target_os = "linux")]
    #[test]
    fn at_rest_keys_refuse_a_wrong_length_key_file() {
        for len in [16usize, 64] {
            let d = at_rest_temp_dir("badlen");
            std::fs::create_dir_all(key_file_path(&d).parent().unwrap()).unwrap();
            std::fs::write(key_file_path(&d), vec![0u8; len]).unwrap();
            let err = at_rest_keys_from_data_dir(&d).unwrap_err();
            assert!(
                err.0.contains("at-rest key file has wrong length"),
                "len {len} must be refused honestly, got: {err:?}"
            );
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// Owner directive: a key file looser than 0600 is REFUSED (not silently fixed).
    #[cfg(target_os = "linux")]
    #[test]
    fn at_rest_keys_refuse_a_loose_permission_key_file() {
        use std::os::unix::fs::PermissionsExt;
        let d = at_rest_temp_dir("loose");
        std::fs::create_dir_all(key_file_path(&d).parent().unwrap()).unwrap();
        std::fs::write(key_file_path(&d), vec![7u8; 32]).unwrap();
        std::fs::set_permissions(key_file_path(&d), std::fs::Permissions::from_mode(0o644))
            .unwrap();
        let err = at_rest_keys_from_data_dir(&d).unwrap_err();
        assert!(
            err.0.contains("too loose"),
            "loose-permission key file must be refused, got: {err:?}"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// Work order §6: machine-id absence refuses with the literal message — tested via
    /// an injected (empty) candidate list, NOT by mangling the real filesystem. No key
    /// file may be created on the refusal path.
    #[cfg(target_os = "linux")]
    #[test]
    fn at_rest_keys_refuse_missing_machine_id() {
        let d = at_rest_temp_dir("nomid");
        let err = super::at_rest::at_rest_keys_from_parts(&d, &[]).unwrap_err();
        assert!(
            err.0
                .contains("machine-id unavailable for at-rest key binding"),
            "got: {err:?}"
        );
        assert!(
            !d.join("keys").exists(),
            "a refused derivation must not leave a key file behind"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// Owner-mandated test: the CBC+HMAC envelope round-trips byte-exactly for normal,
    /// Arabic (multi-byte UTF-8), marker-prefixed and spaced values; the record carries
    /// neither the plaintext nor its base64 form.
    #[cfg(target_os = "linux")]
    #[test]
    fn roundtrip_through_cbc_hmac_envelope() {
        let d = at_rest_temp_dir("roundtrip");
        let keys = at_rest_keys_from_data_dir(&d).unwrap();
        for pw in [
            "p@ss-normal",
            "كلمة-السر-العربية-٣",
            "a72plain:realpw",
            "a72dpapi:AAAA",
            "  spaced  ",
        ] {
            let rec = protect_with(Some(pw), &keys).unwrap();
            assert!(
                rec.starts_with(MARKER),
                "record must carry the a72enc:v1: marker: {rec}"
            );
            assert_ne!(rec, pw);
            assert!(!rec.contains(pw), "plaintext must not appear in the record");
            let b64pw = crate::integrity::b64_encode(pw.as_bytes());
            assert!(
                !rec.contains(&b64pw),
                "base64 form must not appear in the record"
            );
            assert_eq!(
                unprotect_with(Some(&rec), &keys).unwrap(),
                pw,
                "byte-exact roundtrip for {pw}"
            );
        }
        // empty semantics unchanged
        assert_eq!(protect_with(Some(""), &keys).unwrap(), "");
        assert_eq!(unprotect_with(Some(""), &keys).unwrap(), "");
        assert_eq!(unprotect_with(None, &keys).unwrap(), "");
        std::fs::remove_dir_all(d).ok();
    }

    /// Fresh OS-RNG IV per record: the same plaintext never yields the same record, and
    /// both records decrypt to the same original.
    #[cfg(target_os = "linux")]
    #[test]
    fn a72enc_records_use_fresh_ivs_so_two_records_differ() {
        let d = at_rest_temp_dir("ivs");
        let keys = at_rest_keys_from_data_dir(&d).unwrap();
        let r1 = protect_with(Some("same-pw"), &keys).unwrap();
        let r2 = protect_with(Some("same-pw"), &keys).unwrap();
        assert_ne!(r1, r2, "a repeated IV would make CBC equality-detectable");
        assert_eq!(unprotect_with(Some(&r1), &keys).unwrap(), "same-pw");
        assert_eq!(unprotect_with(Some(&r2), &keys).unwrap(), "same-pw");
        std::fs::remove_dir_all(d).ok();
    }

    /// Owner-mandated test: flipping ONE byte in the IV, the ciphertext or the tag is
    /// refused with the literal MAC error — never silent corruption, never garbage-Ok.
    #[cfg(target_os = "linux")]
    #[test]
    fn tampered_ciphertext_fails_mac_not_silent_corruption() {
        let d = at_rest_temp_dir("tamper");
        let keys = at_rest_keys_from_data_dir(&d).unwrap();
        let rec = protect_with(Some("p@ss"), &keys).unwrap();
        let env = crate::integrity::b64_decode(rec.strip_prefix(MARKER).unwrap()).unwrap();
        // regions: iv[0], ct[0], ct[mid], tag[0], tag[last]
        let iv_len = 16usize;
        let ct_len = env.len() - iv_len - 32;
        let mut spots = vec![
            0usize,
            iv_len,
            iv_len + ct_len / 2,
            env.len() - 32,
            env.len() - 1,
        ];
        spots.sort_unstable();
        spots.dedup();
        for idx in spots {
            let mut e = env.clone();
            e[idx] ^= 0x01;
            let tampered = format!("{MARKER}{}", crate::integrity::b64_encode(&e));
            let err = unprotect_with(Some(&tampered), &keys).unwrap_err();
            assert_eq!(
                err.0, MAC_FAIL,
                "byte {idx} must be refused by the MAC, not corrupted silently"
            );
        }
        // truncation that keeps envelope SHAPE (≥ 64 bytes, whole ct blocks) is also a
        // MAC failure — note a SHORTER-than-minimum remnant (e.g. 48 bytes) is by design
        // a literal-fallback value, covered by the idempotency/escape test below.
        let rec_long = protect_with(Some("p@ss-longer-than-sixteen-bytes!!"), &keys).unwrap();
        let env_long =
            crate::integrity::b64_decode(rec_long.strip_prefix(MARKER).unwrap()).unwrap();
        assert_eq!(env_long.len() % 16, 0);
        let mut truncated = env_long.clone();
        truncated.truncate(env_long.len() - 16); // drop 16 bytes: still ≥ 64, ct stays whole blocks
        let trunc_rec = format!("{MARKER}{}", crate::integrity::b64_encode(&truncated));
        assert_eq!(
            unprotect_with(Some(&trunc_rec), &keys).unwrap_err().0,
            MAC_FAIL,
            "shape-valid truncation must be a MAC failure, not a literal fallback"
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// Owner-mandated test: a store (key file) moved to ANOTHER machine must fail MAC
    /// verification honestly — Err, never garbage success. Here: two key files
    /// (= two machines), encrypt under A, decrypt under B.
    #[cfg(target_os = "linux")]
    #[test]
    fn machine_binding_refuses_a_store_moved_to_another_machine_key() {
        let da = at_rest_temp_dir("machine-a");
        let db = at_rest_temp_dir("machine-b");
        let ka = at_rest_keys_from_data_dir(&da).unwrap();
        let kb = at_rest_keys_from_data_dir(&db).unwrap();
        assert_ne!(
            ka.enc_key, kb.enc_key,
            "different key files must derive different keys"
        );
        let rec = protect_with(Some("p@ss"), &ka).unwrap();
        let err = unprotect_with(Some(&rec), &kb).unwrap_err();
        assert_eq!(err.0, MAC_FAIL, "the moved store must be refused honestly");
        // the original machine still reads it fine
        assert_eq!(unprotect_with(Some(&rec), &ka).unwrap(), "p@ss");
        std::fs::remove_dir_all(da).ok();
        std::fs::remove_dir_all(db).ok();
    }

    /// Work order §6: the SAME key file with a DIFFERENT machine-id produces different
    /// keys — the machine-id binding is real, not decorative.
    #[cfg(target_os = "linux")]
    #[test]
    fn wrong_machine_key_fails_the_mac_honestly() {
        let d = at_rest_temp_dir("mid-bind");
        let keys_a = at_rest_keys_from_data_dir(&d).unwrap();
        let keyfile = std::fs::read(key_file_path(&d)).unwrap();
        let keys_b = derive_at_rest_keys(&keyfile, b"different-machine-id");
        let rec = protect_with(Some("p@ss"), &keys_a).unwrap();
        let err = unprotect_with(Some(&rec), &keys_b).unwrap_err();
        assert_eq!(
            err.0, MAC_FAIL,
            "another machine-id must fail the MAC honestly"
        );
        assert_eq!(unprotect_with(Some(&rec), &keys_a).unwrap(), "p@ss");
        std::fs::remove_dir_all(d).ok();
    }

    /// Owner-mandated test: already-encrypted values are NOT double-wrapped
    /// (protect_with is the identity on `a72enc:v1:`-prefixed values), and a REAL
    /// password that starts with the marker still round-trips via the literal fallback.
    #[cfg(target_os = "linux")]
    #[test]
    fn protect_is_idempotent_for_already_encrypted_values() {
        let d = at_rest_temp_dir("idem");
        let keys = at_rest_keys_from_data_dir(&d).unwrap();
        let rec = protect_with(Some("p@ss"), &keys).unwrap();
        let again = protect_with(Some(&rec), &keys).unwrap();
        assert_eq!(
            again, rec,
            "an already-encrypted value must not be double-wrapped"
        );
        // RULE CHANGE (2026-12-09): a typed password that merely STARTS with the marker is
        // now WRAPPED, not stored as-is. This test used to assert the opposite — "the
        // idempotency guard stores the marker-prefixed password as-is" — and that is
        // exactly the hole that put a user's password on disk in the clear. Pass-through
        // now requires the value to be one of our envelopes (valid_envelope), so both
        // lookalikes below are encrypted and still round-trip byte-exactly.
        let real = "a72enc:v1:this-is-not-an-envelope!!";
        let stored = protect_with(Some(real), &keys).unwrap();
        assert_ne!(
            stored, real,
            "a typed password that looks like a marker must be wrapped, never stored raw"
        );
        assert!(
            stored.starts_with("a72enc:v1:"),
            "and it is wrapped as one of our records: {stored}"
        );
        assert_eq!(
            unprotect_with(Some(&stored), &keys).unwrap(),
            real,
            "the wrapped lookalike still round-trips byte-exactly"
        );
        // a remainder that is valid base64 but NOT envelope-shaped is a typed value too
        let shapeless = "a72enc:v1:c2hvcnQ="; // decodes to 6 bytes — too short for an envelope
        let stored_shapeless = protect_with(Some(shapeless), &keys).unwrap();
        assert_ne!(stored_shapeless, shapeless, "wrapped, not stored raw");
        assert_eq!(
            unprotect_with(Some(&stored_shapeless), &keys).unwrap(),
            shapeless
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// Work order §6: legacy `a72plain:b64:` / `a72plain:` / raw values load unchanged
    /// through the KEYED unprotect path — compatibility is preserved, and the keyed
    /// save boundary upgrades them (store.rs tests prove the upgrade on save).
    #[cfg(target_os = "linux")]
    #[test]
    fn legacy_a72plain_values_still_load_through_unprotect_with() {
        let d = at_rest_temp_dir("legacy");
        let keys = at_rest_keys_from_data_dir(&d).unwrap();
        let escaped = crate::integrity::b64_encode(b"a72plain:realpw");
        assert_eq!(
            unprotect_with(Some(&format!("a72plain:b64:{escaped}")), &keys).unwrap(),
            "a72plain:realpw"
        );
        assert_eq!(
            unprotect_with(Some("a72plain:old-pw"), &keys).unwrap(),
            "old-pw"
        );
        assert_eq!(
            unprotect_with(Some("raw-legacy"), &keys).unwrap(),
            "raw-legacy"
        );
        // empty/None semantics unchanged
        assert_eq!(unprotect_with(Some(""), &keys).unwrap(), "");
        assert_eq!(unprotect_with(None, &keys).unwrap(), "");
        std::fs::remove_dir_all(d).ok();
    }

    /// Challenge D6 (pinned): the machine-id bytes entering the derivation are TRIMMED
    /// (surrounding ASCII whitespace stripped once — a trailing `\n` must not enter the
    /// HMAC) and the policy is stable across loads. Injected candidate file (not the
    /// real filesystem), derived keys compared against a direct derivation over the
    /// trimmed bytes.
    #[cfg(target_os = "linux")]
    #[test]
    fn machine_id_bytes_is_trimmed_and_stable() {
        let d = at_rest_temp_dir("mid-trim");
        let mid_path = d.join("machine-id-test");
        // 32 hex + surrounding spaces + trailing newline — exactly the shape of
        // /etc/machine-id on this host class (33 bytes with '\n')
        std::fs::write(&mid_path, b"  0123456789abcdef0123456789abcdef\n").unwrap();
        let keys_file =
            super::at_rest::at_rest_keys_from_parts(&d, std::slice::from_ref(&mid_path)).unwrap();
        let keyfile = std::fs::read(key_file_path(&d)).unwrap();
        let keys_trimmed = derive_at_rest_keys(&keyfile, b"0123456789abcdef0123456789abcdef");
        assert_eq!(
            keys_file.enc_key, keys_trimmed.enc_key,
            "the machine-id MUST be trimmed before derivation (newline/spaces excluded)"
        );
        assert_eq!(
            keys_file.mac_key, keys_trimmed.mac_key,
            "the machine-id MUST be trimmed before derivation (newline/spaces excluded)"
        );
        // stability: same candidate file → same derived keys (no per-call variation)
        let keys_again = super::at_rest::at_rest_keys_from_parts(&d, &[mid_path]).unwrap();
        assert_eq!(keys_again.enc_key, keys_file.enc_key);
        assert_eq!(keys_again.mac_key, keys_file.mac_key);
        std::fs::remove_dir_all(d).ok();
    }
}
