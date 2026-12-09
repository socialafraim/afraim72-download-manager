//! Ported from src/Afraim72.Core/Store.cs — the persisted download list.
//!
//! C# behavior kept: SaveList never swallows exceptions; Persist clears the dirty flag
//! only after a successful atomic write (fsync before replace); a failed write restores
//! the flag (fix from round j of the C# tree).

use crate::models::DownloadItem;
use crate::secret_store::AtRestKeys;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// R5-TR-B (owner directive 3) → R5-TR-B-E2 (challenge D2): the at-rest protection
/// boundary. EVERY secret class a `DownloadItem` carries passes the keyed secret_store
/// boundary (`protect_with`/`unprotect_with`) before the list is serialized to disk and
/// when the file is loaded, so downloads.json never carries a raw secret where the
/// platform can help:
/// - `password_storage` (since R4-TR8/AR-18).
/// - `cookies` (R5-TR-B-E2, challenge D2): session cookies are a BEARER credential —
///   a leaked cookie hijacks the session just like a password — so they pass the SAME
///   boundary instead of persisting plaintext outside it.
/// - Windows: REAL DPAPI (`a72dpapi:`) — compile-only tested in this environment by an
///   explicit owner decision.
/// - Linux: REAL encryption (`a72enc:v1:` = base64(IV || ciphertext || HMAC-tag),
///   AES-256-CBC + HMAC-SHA256 encrypt-then-MAC) with a machine-bound key file at
///   `data_dir/keys/at-rest.key` (32 OS-RNG bytes, mode 0600, mixed with machine-id).
///   حرفيًا: «التشفير على Linux بمفتاح ملف 0600 مربوط بالجهاز — ليس DPAPI؛
///   DPAPI حقيقي على ويندوز (compile-only في هذه البيئة)» —
///   «علامة/تشويش → الآن: تشفير بمفتاح الجهاز على Linux · DPAPI فعلي على ويندوز».
/// - If the machine-bound key cannot be established (e.g. no machine-id on an exotic
///   platform), the boundary falls back HONESTLY to the R4 keyless marker path and logs
///   a warn — a documented fallback, never silent, never a fake cipher.
///   -memory items always hold plaintext; legacy unmarked values and R4 `a72plain:`
///   rkers on disk load as-is (unprotect's documented legacy behavior) and are
///   -protected to `a72enc:v1:` by the next save (automatic upgrade, no data loss).
///   protect/unprotect failure keeps the stored value as-is instead of losing data and
///   gs a warning.
fn protect_value(
    value: &str,
    keys: Option<&AtRestKeys>,
) -> Result<String, crate::secret_store::SecretError> {
    match keys {
        // keyed boundary: real encryption on Linux, DPAPI on Windows
        Some(k) => crate::secret_store::protect_with(Some(value), k),
        // documented no-keys fallback: the R4 marker path (marker, NOT encryption)
        None => crate::secret_store::protect(Some(value)),
    }
}

fn unprotect_value(
    stored: &str,
    keys: Option<&AtRestKeys>,
) -> Result<String, crate::secret_store::SecretError> {
    match keys {
        Some(k) => crate::secret_store::unprotect_with(Some(stored), k),
        None => crate::secret_store::unprotect(Some(stored)),
    }
}

fn protect_items(items: &[DownloadItem], keys: Option<&AtRestKeys>) -> Vec<DownloadItem> {
    let mut out = items.to_vec();
    for it in out.iter_mut() {
        // password_storage: the R4-TR8 protected class (boundary unchanged).
        if !it.password_storage.is_empty() {
            match protect_value(&it.password_storage, keys) {
                Ok(v) => it.password_storage = v,
                Err(e) => crate::app_log::warn(&format!(
                    "secret store protect failed; password kept as-is for item {}: {e}",
                    it.id
                )),
            }
        }
        // R5-TR-B-E2 (challenge D2): cookies pass the SAME keyed boundary — they are a
        // bearer credential and must never sit as plaintext next to the 0600 key file
        // that exists to protect less than that.
        if !it.cookies.is_empty() {
            match protect_value(&it.cookies, keys) {
                Ok(v) => it.cookies = v,
                Err(e) => crate::app_log::warn(&format!(
                    "secret store protect failed; cookies kept as-is for item {}: {e}",
                    it.id
                )),
            }
        }
    }
    out
}

fn unprotect_items(items: &mut [DownloadItem], keys: Option<&AtRestKeys>) {
    for it in items.iter_mut() {
        if !it.password_storage.is_empty() {
            match unprotect_value(&it.password_storage, keys) {
                Ok(v) => it.password_storage = v,
                Err(e) => crate::app_log::warn(&format!(
                    "secret store unprotect failed; password kept as stored for item {}: {e}",
                    it.id
                )),
            }
        }
        // R5-TR-B-E2 (challenge D2): the load twin of the cookies save boundary above.
        if !it.cookies.is_empty() {
            match unprotect_value(&it.cookies, keys) {
                Ok(v) => it.cookies = v,
                Err(e) => crate::app_log::warn(&format!(
                    "secret store unprotect failed; cookies kept as stored for item {}: {e}",
                    it.id
                )),
            }
        }
    }
}

pub struct Store {
    path: PathBuf,
    items: Vec<DownloadItem>,
    dirty: AtomicBool,
    /// Machine-bound at-rest key material loaded once per store lifetime; `None` means
    /// the honest no-keys fallback (marker path) is active — see `Store::new`.
    keys: Option<AtRestKeys>,
}

impl Store {
    pub fn new(data_dir: &Path) -> Self {
        let path = data_dir.join("downloads.json");
        // R5-TR-B: establish the machine-bound at-rest key (created on first use under
        // data_dir/keys/, 0600). Failure falls back honestly to the R4 marker path with
        // a warn carrying the literal reason — never a silent downgrade.
        let keys = match crate::secret_store::at_rest_keys_from_data_dir(data_dir) {
            Ok(k) => Some(k),
            Err(e) => {
                crate::app_log::warn(&format!(
                    "at-rest key unavailable; passwords fall back to the legacy marker path (marker, NOT encryption): {e}"
                ));
                None
            }
        };
        let mut items = Self::load_items(&path);
        // R4-TR8 (AR-18): the load boundary — stored (protected) passwords become
        // plaintext in memory; legacy plain values pass through unchanged.
        unprotect_items(&mut items, keys.as_ref());
        Self {
            path,
            items,
            dirty: AtomicBool::new(false),
            keys,
        }
    }

    /// R8 (audit D-8): the corrupt-file policy. A missing file is a normal first
    /// run — empty, silent. A CORRUPT file is never silently wiped:
    /// 1. the raw bytes are preserved as `downloads.json.corrupt.<ts>` (the same
    ///    F6 pattern trash.rs already uses), the `.corrupt.*` set trimmed to 5,
    /// 2. an error is logged naming the parse failure and the preserved path,
    /// 3. `downloads.json.bak` (refreshed on every healthy load) is restored when
    ///    it still parses — the user keeps their list,
    /// 4. only then does the store start from what survived, so the next persist
    ///    cannot overwrite the evidence (the original was renamed away).
    fn load_items(path: &Path) -> Vec<DownloadItem> {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(_) => return Vec::new(),
        };
        match serde_json::from_str::<Vec<DownloadItem>>(&text) {
            Ok(items) => {
                // a healthy load refreshes the .bak snapshot (best effort)
                let bak = bak_path(path);
                if fs::copy(path, &bak).is_err() {
                    crate::app_log::warn(&format!(
                        "downloads.json.bak refresh failed at {}",
                        bak.display()
                    ));
                }
                items
            }
            Err(e) => {
                let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S%3f");
                let corrupt = path.with_file_name(format!(
                    "{}.corrupt.{ts}",
                    path.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "downloads.json".into())
                ));
                // R8 cross-check fix (minor #12): same-millisecond collisions
                // produce identical names — retry with a counter suffix so the
                // evidence preservation never silently loses to the clock.
                let mut preserved = String::new();
                for attempt in 0..8 {
                    let candidate = if attempt == 0 {
                        corrupt.clone()
                    } else {
                        path.with_file_name(format!(
                            "{}.corrupt.{ts}-{}",
                            path.file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "downloads.json".into()),
                            attempt
                        ))
                    };
                    match fs::rename(path, &candidate) {
                        Ok(()) => {
                            preserved = candidate.display().to_string();
                            break;
                        }
                        Err(_) if attempt < 7 => continue,
                        Err(re) => {
                            crate::app_log::error(&format!(
                                "downloads.json corrupt-byte preservation failed: {re}"
                            ));
                            break;
                        }
                    }
                }
                // trim the `.corrupt.*` evidence set to the newest 5 files
                if let Some(parent) = path.parent() {
                    let mut corrupts: Vec<std::path::PathBuf> = fs::read_dir(parent)
                        .into_iter()
                        .flatten()
                        .flatten()
                        .map(|x| x.path())
                        .filter(|p| {
                            p.file_name()
                                .map(|n| {
                                    n.to_string_lossy().starts_with(&format!(
                                        "{}.corrupt.",
                                        path.file_name()
                                            .map(|n| n.to_string_lossy().into_owned())
                                            .unwrap_or_else(|| "downloads.json".into())
                                    ))
                                })
                                .unwrap_or(false)
                        })
                        .collect();
                    if corrupts.len() > 5 {
                        corrupts.sort();
                        let excess = corrupts.len() - 5;
                        for old in corrupts.iter().take(excess) {
                            fs::remove_file(old).ok();
                        }
                    }
                }
                crate::app_log::error(&format!(
                    "downloads.json unreadable ({}): {e} — {}",
                    path.display(),
                    if preserved.is_empty() {
                        "evidence preservation FAILED; the list starts empty".into()
                    } else {
                        format!("raw bytes preserved at {preserved}; the list starts empty")
                    }
                ));
                // restore from the .bak snapshot when it still parses
                let bak = bak_path(path);
                if let Ok(bak_text) = fs::read_to_string(&bak) {
                    if let Ok(items) = serde_json::from_str::<Vec<DownloadItem>>(&bak_text) {
                        if !items.is_empty() {
                            crate::app_log::error(&format!(
                                "downloads.json restored {} item(s) from {}",
                                items.len(),
                                bak.display()
                            ));
                            return items;
                        }
                    }
                }
                Vec::new()
            }
        }
    }

    pub fn items(&self) -> &[DownloadItem] {
        &self.items
    }

    pub fn items_mut(&mut self) -> &mut [DownloadItem] {
        self.dirty.store(true, Ordering::SeqCst);
        &mut self.items
    }

    pub fn add(&mut self, item: DownloadItem) {
        self.items.push(item);
        self.dirty.store(true, Ordering::SeqCst);
    }

    pub fn find(&self, id: uuid::Uuid) -> Option<&DownloadItem> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn find_mut(&mut self, id: uuid::Uuid) -> Option<&mut DownloadItem> {
        self.dirty.store(true, Ordering::SeqCst);
        self.items.iter_mut().find(|i| i.id == id)
    }

    pub fn remove(&mut self, id: uuid::Uuid) -> bool {
        let before = self.items.len();
        self.items.retain(|i| i.id != id);
        let changed = self.items.len() != before;
        if changed {
            self.dirty.store(true, Ordering::SeqCst);
        }
        changed
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty.load(Ordering::SeqCst)
    }

    /// Persist with atomic replace. Returns whether a write happened.
    pub fn persist(&mut self) -> Result<bool, String> {
        if !self.is_dirty() {
            return Ok(false);
        }
        // clear the flag BEFORE writing; restore on failure (round j fix)
        self.dirty.store(false, Ordering::SeqCst);
        if let Err(e) = self.write_atomic() {
            self.dirty.store(true, Ordering::SeqCst);
            return Err(format!("persist failed: {e}"));
        }
        // R8 cross-check fix (major #1): the .bak snapshot must reflect the
        // LAST GOOD WRITE, not the last app start — otherwise a restore after
        // a later corruption resurrects a stale session's list. The snapshot
        // copies the file we just atomically renamed into place.
        let bak = bak_path(&self.path);
        if fs::copy(&self.path, &bak).is_err() {
            crate::app_log::warn(&format!(
                "downloads.json.bak refresh failed at {}",
                bak.display()
            ));
        }
        Ok(true)
    }

    /// Force a save regardless of the dirty flag (used on shutdown).
    pub fn save(&mut self) -> Result<(), String> {
        self.dirty.store(false, Ordering::SeqCst);
        if let Err(e) = self.write_atomic() {
            self.dirty.store(true, Ordering::SeqCst);
            return Err(format!("save failed: {e}"));
        }
        Ok(())
    }

    fn write_atomic(&self) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        // R4-TR8 (AR-18) → R5-TR-B: the save boundary — passwords are protected with the
        // machine-bound key before anything touches the disk (real AES-256-CBC + HMAC
        // encryption → `a72enc:v1:` on Linux; real DPAPI → `a72dpapi:` on Windows; honest
        // R4 marker fallback only when no key could be established, documented above).
        let body = serde_json::to_vec_pretty(&protect_items(&self.items, self.keys.as_ref()))
            .map_err(|e| e.to_string())?;
        // F4: one durable writer for the whole tree. The old body here was tmp + sync_all +
        // rename, which is atomic for readers but not durable: without a flush of the
        // directory entry a power cut can leave the renamed file with zero length, which is
        // exactly the corrupt-downloads.json class the owner reported. `durable::write_atomic`
        // also names the temp file per process (a fixed `json.tmp` let two writers share one)
        // and passes every path through the extended-length form on Windows.
        crate::durable::write_atomic(&self.path, &body)
    }
}

/// Path of the rolling `.bak` snapshot that sits beside a store file.
fn bak_path(path: &Path) -> PathBuf {
    path.with_file_name(format!(
        "{}.bak",
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "downloads.json".into())
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("a72-store-{tag}-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Raw-byte search (mission): assertions run on file BYTES, not on a decoded string.
    fn bytes_contain(hay: &[u8], needle: &[u8]) -> bool {
        if needle.is_empty() {
            return true;
        }
        hay.windows(needle.len()).any(|w| w == needle)
    }

    #[test]
    fn a_fresh_store_is_empty_and_not_dirty() {
        let d = temp_dir("fresh");
        let mut s = Store::new(&d);
        assert!(s.items().is_empty());
        assert!(!s.is_dirty());
        assert!(!s.persist().unwrap());
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn add_marks_dirty_and_persist_writes_then_clears() {
        let d = temp_dir("dirty");
        let mut s = Store::new(&d);
        s.add(DownloadItem::default());
        assert!(s.is_dirty());
        assert!(s.persist().unwrap());
        assert!(!s.is_dirty());
        let s2 = Store::new(&d);
        assert_eq!(s2.items().len(), 1);
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_corrupt_downloads_json_is_quarantined_and_logged_not_silently_wiped() {
        let d = temp_dir("corrupt");
        fs::write(d.join("downloads.json"), "{ not json").unwrap();
        let s = Store::new(&d);
        assert!(s.items().is_empty(), "the in-memory list starts empty");
        // the raw bytes survive as evidence — nothing is silently wiped
        let evidence: Vec<_> = fs::read_dir(&d)
            .unwrap()
            .flatten()
            .map(|x| x.path())
            .filter(|p| {
                p.file_name()
                    .map(|n| n.to_string_lossy().starts_with("downloads.json.corrupt."))
                    .unwrap_or(false)
            })
            .collect();
        assert_eq!(evidence.len(), 1, "exactly one .corrupt.<ts> file expected");
        assert_eq!(
            fs::read_to_string(&evidence[0]).unwrap(),
            "{ not json",
            "the preserved bytes must be the original file"
        );
        // the error names the file and the preserved path
        let logged = crate::app_log::recent(30).join("\n");
        assert!(logged.contains("downloads.json unreadable"), "{logged}");
        assert!(logged.contains("raw bytes preserved at"), "{logged}");
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn a_healthy_load_refreshes_the_bak_and_a_later_corruption_restores_from_it() {
        let d = temp_dir("bak");
        // healthy run: one item persisted
        let mut s = Store::new(&d);
        s.add(DownloadItem {
            url: "https://h.test/keep.bin".into(),
            file_name: "keep.bin".into(),
            ..Default::default()
        });
        s.persist().unwrap();
        // the next healthy load refreshes the .bak snapshot
        let s2 = Store::new(&d);
        assert_eq!(s2.items().len(), 1);
        let bak = d.join("downloads.json.bak");
        let bak_text = fs::read_to_string(&bak).unwrap_or_default();
        assert!(
            bak_text.contains("keep.bin"),
            "the .bak must carry the items: {bak_text}"
        );
        // corruption after a healthy session: the evidence is quarantined AND the
        // list is restored from the .bak instead of silently starting empty
        fs::write(d.join("downloads.json"), "{ corrupted now").unwrap();
        let s3 = Store::new(&d);
        assert_eq!(s3.items().len(), 1, "the .bak must restore the user's list");
        assert_eq!(s3.items()[0].file_name, "keep.bin");
        fs::remove_dir_all(d).ok();
    }

    // --- R4-TR8 (AR-18) → R5-TR-B: password at rest passes the keyed secret_store boundary ---

    /// The pinned save-path test: the persisted file shows the value went through the
    /// keyed boundary. On Linux the observable is now REAL encryption (`a72enc:v1:`,
    /// machine-bound key file — the R4 `a72plain:` marker is gone); on Windows DPAPI
    /// ciphertext. Loading the same store returns the original plaintext in memory.
    #[test]
    fn persist_protects_password_storage_at_rest_and_load_unprotects_it() {
        let d = temp_dir("protect");
        let mut s = Store::new(&d);
        let item = DownloadItem {
            url: "https://h.test/f.bin".into(),
            file_name: "f.bin".into(),
            user: "alice".into(),
            password_storage: "p@ss".into(),
            ..Default::default()
        };
        s.add(item);
        s.persist().unwrap();
        let raw = fs::read(d.join("downloads.json")).unwrap();
        assert!(
            !bytes_contain(&raw, b"p@ss"),
            "the at-rest value must not contain the plaintext; raw: {}",
            String::from_utf8_lossy(&raw)
        );
        #[cfg(not(windows))]
        {
            assert!(
                bytes_contain(&raw, b"a72enc:v1:"),
                "the save path must run the keyed boundary (a72enc:v1: envelope observable); raw: {}",
                String::from_utf8_lossy(&raw)
            );
            assert!(
                !bytes_contain(&raw, b"a72plain:"),
                "R4's marker must be gone from new saves; raw: {}",
                String::from_utf8_lossy(&raw)
            );
        }
        #[cfg(windows)]
        assert!(
            bytes_contain(&raw, b"a72dpapi:"),
            "the save path must run DPAPI on Windows; raw: {}",
            String::from_utf8_lossy(&raw)
        );
        let s2 = Store::new(&d);
        assert_eq!(s2.items()[0].password_storage, "p@ss");
        fs::remove_dir_all(d).ok();
    }

    /// Legacy files written before AR-18 carry unmarked (plain) passwords: they load
    /// unchanged (unprotect's documented legacy behavior — never destroyed) and are
    /// re-protected by the next save. R5: the observable is the `a72enc:v1:` envelope
    /// (real encryption on Linux / DPAPI on Windows), no plaintext, no legacy marker.
    /// (The test name's "marked" wording is historical — since R5 the next save
    /// ENCRYPTS the legacy value, not merely marks it.)
    #[test]
    fn legacy_plain_passwords_load_unchanged_and_are_marked_on_next_save() {
        let d = temp_dir("legacy");
        let item = serde_json::json!([{
            "id": uuid::Uuid::new_v4().to_string(),
            "url": "https://h.test/legacy.bin",
            "file_name": "legacy.bin",
            "user": "bob",
            "password_storage": "old-plain",
        }]);
        fs::write(
            d.join("downloads.json"),
            serde_json::to_string_pretty(&item).unwrap(),
        )
        .unwrap();
        let mut s = Store::new(&d);
        assert_eq!(s.items()[0].password_storage, "old-plain");
        // a loaded-but-untouched store is not dirty, so persist() would skip it; the
        // shutdown path (save()) force-writes — exactly where the legacy value gets
        // upgraded to the keyed at-rest form
        s.save().unwrap();
        let raw = fs::read(d.join("downloads.json")).unwrap();
        assert!(
            !bytes_contain(&raw, b"old-plain"),
            "the legacy plaintext must be gone from disk; raw: {}",
            String::from_utf8_lossy(&raw)
        );
        assert!(
            !bytes_contain(
                &raw,
                &crate::integrity::b64_encode(b"old-plain").into_bytes()
            ),
            "the base64 form must be gone too; raw: {}",
            String::from_utf8_lossy(&raw)
        );
        #[cfg(not(windows))]
        assert!(
            bytes_contain(&raw, b"a72enc:v1:"),
            "next save must upgrade the legacy value to the keyed envelope; raw: {}",
            String::from_utf8_lossy(&raw)
        );
        let s2 = Store::new(&d);
        assert_eq!(s2.items()[0].password_storage, "old-plain");
        fs::remove_dir_all(d).ok();
    }

    /// R4-TR8F (challenge 3-b, probe D1): a REAL password that starts with the marker
    /// prefix must roundtrip EXACTLY through the at-rest boundary. R5: the value is now
    /// encrypted WHOLE (opaque data under the keyed envelope), so neither the raw value
    /// nor its R4 escape form appears on disk and the load returns it byte-exact.
    #[test]
    fn a_marker_prefixed_password_roundtrips_exactly_through_the_store() {
        let d = temp_dir("marked-pw");
        let mut s = Store::new(&d);
        let item = DownloadItem {
            url: "https://h.test/m.bin".into(),
            file_name: "m.bin".into(),
            user: "alice".into(),
            password_storage: "a72plain:realpw".into(),
            ..Default::default()
        };
        s.add(item);
        s.persist().unwrap();
        let raw = fs::read(d.join("downloads.json")).unwrap();
        assert!(
            !bytes_contain(&raw, b"realpw"),
            "the raw value must never appear on disk; raw: {}",
            String::from_utf8_lossy(&raw)
        );
        assert!(
            !bytes_contain(
                &raw,
                &crate::integrity::b64_encode(b"a72plain:realpw").into_bytes()
            ),
            "the R4 base64 escape form must be gone; raw: {}",
            String::from_utf8_lossy(&raw)
        );
        #[cfg(not(windows))]
        {
            assert!(
                !bytes_contain(&raw, b"a72plain:"),
                "no legacy marker may remain on disk; raw: {}",
                String::from_utf8_lossy(&raw)
            );
            assert!(
                bytes_contain(&raw, b"a72enc:v1:"),
                "the marker-prefixed password is encrypted whole under the keyed envelope; raw: {}",
                String::from_utf8_lossy(&raw)
            );
        }
        #[cfg(windows)]
        assert!(
            bytes_contain(&raw, b"a72dpapi:"),
            "DPAPI wraps it whole on Windows"
        );
        let s2 = Store::new(&d);
        assert_eq!(s2.items()[0].password_storage, "a72plain:realpw");
        fs::remove_dir_all(d).ok();
    }

    /// RED-FIRST for the Windows tag hole (2026-12-09): a tag is not evidence of
    /// encryption. On Windows `secret_store::protect` returned any value starting with
    /// `a72dpapi:` unchanged, so a password the USER typed that begins with that marker
    /// was written to downloads.json in clear text — the same defect R4-TR8F fixed on
    /// the Linux twin, still present on the platform that ships. The assertion is on the
    /// bytes on disk, not on the round-trip: a round-trip test passes while the disk
    /// holds plaintext, which is how this survived.
    #[test]
    fn a_marker_prefixed_password_is_never_stored_in_the_clear() {
        for pw in [
            "a72dpapi:typed-by-the-user",
            "a72plain:typed-by-the-user",
            // the keyed-envelope marker: the at-rest twin had the same prefix-as-proof
            // guard, so this case is red on Linux as well as Windows
            "a72enc:v1:typed-by-the-user",
        ] {
            let d = temp_dir("marker-clear");
            let mut s = Store::new(&d);
            s.add(DownloadItem {
                url: "https://h.test/m.bin".into(),
                file_name: "m.bin".into(),
                user: "alice".into(),
                password_storage: (*pw).into(),
                ..Default::default()
            });
            s.persist().unwrap();
            let raw = fs::read(d.join("downloads.json")).unwrap();
            assert!(
                !bytes_contain(&raw, pw.as_bytes()),
                "the typed password starts with a marker and reached the disk in the clear: {pw}; raw: {}",
                String::from_utf8_lossy(&raw)
            );
            let s2 = Store::new(&d);
            assert_eq!(
                s2.items()[0].password_storage,
                pw,
                "and it must still round-trip byte-exact after the wrap"
            );
            fs::remove_dir_all(d).ok();
        }
    }

    /// R5-TR-B (owner-mandated test): protect → serialize a store payload → read the RAW
    /// file bytes → the password must be absent in UTF-8 AND base64 form, the R4 marker
    /// upgraded away, the `a72enc:v1:` envelope present, the key file 0600×32, and the
    /// reload returns every password byte-exact. Covers all password shapes at once:
    /// normal, Arabic UTF-8, marker-prefixed (`a72plain:`), `a72dpapi:`-prefixed.
    #[test]
    fn stored_file_bytes_do_not_contain_the_password_plaintext() {
        let d = temp_dir("no-plaintext");
        let pws = [
            "S3cret!pw",
            "كلمة-السر-العربية-٣",
            "a72plain:realpw",
            "a72dpapi:AAAA",
        ];
        let mut s = Store::new(&d);
        for (i, pw) in pws.iter().enumerate() {
            let item = DownloadItem {
                url: format!("https://h.test/{i}.bin"),
                file_name: format!("{i}.bin"),
                user: "alice".into(),
                password_storage: (*pw).into(),
                ..Default::default()
            };
            s.add(item);
        }
        s.persist().unwrap();
        let raw = fs::read(d.join("downloads.json")).unwrap();
        for pw in pws {
            assert!(
                !bytes_contain(&raw, pw.as_bytes()),
                "plaintext password must not be on disk: {pw}; raw: {}",
                String::from_utf8_lossy(&raw)
            );
            let b64pw = crate::integrity::b64_encode(pw.as_bytes());
            assert!(
                !bytes_contain(&raw, b64pw.as_bytes()),
                "base64 form of the password must not be on disk: {pw}; raw: {}",
                String::from_utf8_lossy(&raw)
            );
        }
        #[cfg(not(windows))]
        {
            assert!(
                bytes_contain(&raw, b"a72enc:v1:"),
                "the file must carry the keyed envelope marker; raw: {}",
                String::from_utf8_lossy(&raw)
            );
            assert!(
                !bytes_contain(&raw, b"a72plain:"),
                "the legacy marker must be upgraded away; raw: {}",
                String::from_utf8_lossy(&raw)
            );
        }
        #[cfg(all(unix, not(windows)))]
        {
            use std::os::unix::fs::PermissionsExt;
            let kp = d.join("keys").join("at-rest.key");
            let kb = fs::read(&kp).unwrap();
            assert_eq!(kb.len(), 32, "key file must be 32 bytes");
            let mode = fs::metadata(&kp).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "key file must be 0600, got {:o}", mode);
        }
        let s2 = Store::new(&d);
        for (i, pw) in pws.iter().enumerate() {
            assert_eq!(
                s2.items()[i].password_storage,
                *pw,
                "byte-exact reload for {pw}"
            );
        }
        fs::remove_dir_all(d).ok();
    }

    /// Raw-byte absence scan for a secret across the encodings a naive observer would
    /// try: utf8, base64 (standard, padded — the engine's b64), hex lower, hex upper.
    /// Panics with the raw content on the FIRST hit for honest failure messages.
    fn assert_secret_absent_everywhere(hay: &[u8], secret: &str) {
        let raw_str = String::from_utf8_lossy(hay);
        assert!(
            !bytes_contain(hay, secret.as_bytes()),
            "plaintext secret must not be on disk: {secret}; raw: {raw_str}"
        );
        let b64 = crate::integrity::b64_encode(secret.as_bytes());
        assert!(
            !bytes_contain(hay, b64.as_bytes()),
            "base64 form must not be on disk: {secret}; raw: {raw_str}"
        );
        let hexl = hex::encode(secret.as_bytes());
        for hx in [hexl.as_str(), hexl.to_ascii_uppercase().as_str()] {
            assert!(
                !bytes_contain(hay, hx.as_bytes()),
                "hex form must not be on disk: {secret} ({hx}); raw: {raw_str}"
            );
        }
    }

    /// R5-TR-B-E2 (challenge D2 + D3): the boundary EXTENSION test — the two secret
    /// classes that used to persist plaintext OUTSIDE the protect boundary now pass the
    /// SAME keyed boundary at the persist/load edges:
    /// - `DownloadItem.cookies` (downloads.json) — bearer credential, session-hijack class;
    /// - `ProxySettings.password` (settings.json).
    ///   Raw bytes of BOTH files are scanned for the secrets in utf8/base64/hex; both
    ///   files carry `a72enc:v1:` and no legacy `a72plain:` marker; reloading returns
    ///   every secret byte-exact in memory.
    #[test]
    fn cookies_and_proxy_password_are_protected_at_persist_boundary() {
        // ---- downloads.json surface (challenge D2): cookies ----
        let d = temp_dir("cookies");
        let mut s = Store::new(&d);
        let item = DownloadItem {
            url: "https://h.test/c.bin".into(),
            file_name: "c.bin".into(),
            user: "alice".into(),
            password_storage: "p@ss".into(),
            cookies: "SID=COOKIE-SECRET-a72; Theme=dark".into(),
            ..Default::default()
        };
        s.add(item);
        s.persist().unwrap();
        let raw = fs::read(d.join("downloads.json")).unwrap();
        for secret in ["COOKIE-SECRET-a72", "p@ss"] {
            assert_secret_absent_everywhere(&raw, secret);
        }
        #[cfg(not(windows))]
        {
            assert!(
                bytes_contain(&raw, b"a72enc:v1:"),
                "cookies must go through the keyed envelope boundary; raw: {}",
                String::from_utf8_lossy(&raw)
            );
            assert!(
                !bytes_contain(&raw, b"a72plain:"),
                "no legacy marker may remain; raw: {}",
                String::from_utf8_lossy(&raw)
            );
        }
        let s2 = Store::new(&d);
        assert_eq!(s2.items()[0].cookies, "SID=COOKIE-SECRET-a72; Theme=dark");
        assert_eq!(s2.items()[0].password_storage, "p@ss");
        fs::remove_dir_all(d).ok();

        // ---- settings.json surface (challenge D3): proxy.password ----
        let d2 = temp_dir("proxy");
        let mut st = crate::settings::AppSettings::default();
        st.proxy.enabled = true;
        st.proxy.host = "127.0.0.1".into();
        st.proxy.port = 8080;
        st.proxy.user = "alice".into();
        st.proxy.password = "PROXY-SECRET-b72".into();
        st.site_logins.push(crate::models::SiteLogin {
            host: "h.test".into(),
            user: "bob".into(),
            password_storage: "sitepw".into(),
        });
        st.save(&d2).unwrap();
        let raw2 = fs::read(d2.join("settings.json")).unwrap();
        for secret in ["PROXY-SECRET-b72", "sitepw"] {
            assert_secret_absent_everywhere(&raw2, secret);
        }
        #[cfg(not(windows))]
        {
            assert!(
                bytes_contain(&raw2, b"a72enc:v1:"),
                "proxy.password must go through the keyed envelope boundary; raw: {}",
                String::from_utf8_lossy(&raw2)
            );
            assert!(
                !bytes_contain(&raw2, b"a72plain:"),
                "no legacy marker may remain; raw: {}",
                String::from_utf8_lossy(&raw2)
            );
        }
        let st2 = crate::settings::AppSettings::load(&d2, true);
        assert_eq!(st2.proxy.password, "PROXY-SECRET-b72");
        assert_eq!(st2.site_logins[0].password_storage, "sitepw");
        fs::remove_dir_all(d2).ok();
    }

    #[test]
    fn a_save_goes_through_the_durable_writer_and_leaves_no_temp_file() {
        // F4: the save path is one durable writer (tmp in the same directory, data flushed
        // before the rename, directory flushed after it, per-process temp name). What a
        // reader can check without pulling the power is that the file is complete, parses
        // back, and that no temp file survives beside it.
        let d = temp_dir("durable-save");
        let mut s = Store::new(&d);
        s.items = vec![DownloadItem {
            url: "https://h.test/d.bin".into(),
            file_name: "d.bin".into(),
            user: "alice".into(),
            ..Default::default()
        }];
        s.save().unwrap();
        let raw = fs::read(d.join("downloads.json")).unwrap();
        assert!(raw.len() > 2, "the file must not be empty");
        let parsed: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        assert!(
            parsed.is_array(),
            "downloads.json stays the documented array"
        );
        let leftovers: Vec<String> = fs::read_dir(&d)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".tmp"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "no temp file may survive: {leftovers:?}"
        );
        let s2 = Store::new(&d);
        assert_eq!(s2.items().len(), 1);
        fs::remove_dir_all(d).ok();
    }

    /// R5-TR-B (owner-mandated test): a legacy R4 store (escaped `a72plain:b64:`,
    /// marked `a72plain:`, and unmarked raw values) loads byte-exact into memory and is
    /// fully upgraded to `a72enc:v1:` on the next save — no legacy marker, no plaintext,
    /// no base64 form left on disk.
    #[test]
    fn legacy_a72plain_values_load_and_upgrade_on_save() {
        let d = temp_dir("legacy-upgrade");
        let legacy_b64 = crate::integrity::b64_encode(b"legacy-b64-pw");
        let mk = |pw: String| {
            serde_json::json!({
                "id": uuid::Uuid::new_v4().to_string(),
                "url": "https://h.test/legacy.bin",
                "file_name": "legacy.bin",
                "user": "bob",
                "password_storage": pw,
            })
        };
        let items = serde_json::json!([
            mk(format!("a72plain:b64:{legacy_b64}")),
            mk("a72plain:legacy-marked".into()),
            mk("raw-legacy-plain".into()),
        ]);
        fs::write(
            d.join("downloads.json"),
            serde_json::to_string_pretty(&items).unwrap(),
        )
        .unwrap();
        let mut s = Store::new(&d);
        // all three legacy shapes load unchanged, byte-exact
        assert_eq!(s.items()[0].password_storage, "legacy-b64-pw");
        assert_eq!(s.items()[1].password_storage, "legacy-marked");
        assert_eq!(s.items()[2].password_storage, "raw-legacy-plain");
        s.save().unwrap();
        let raw = fs::read(d.join("downloads.json")).unwrap();
        #[cfg(not(windows))]
        assert!(
            bytes_contain(&raw, b"a72enc:v1:"),
            "the upgrade must produce keyed envelopes; raw: {}",
            String::from_utf8_lossy(&raw)
        );
        assert!(
            !bytes_contain(&raw, b"a72plain:"),
            "no legacy marker may survive the upgrade; raw: {}",
            String::from_utf8_lossy(&raw)
        );
        for pw in ["legacy-b64-pw", "legacy-marked", "raw-legacy-plain"] {
            assert!(
                !bytes_contain(&raw, pw.as_bytes()),
                "upgraded value must not be plaintext on disk: {pw}; raw: {}",
                String::from_utf8_lossy(&raw)
            );
            let b64pw = crate::integrity::b64_encode(pw.as_bytes());
            assert!(
                !bytes_contain(&raw, b64pw.as_bytes()),
                "upgraded value must not be base64 on disk: {pw}; raw: {}",
                String::from_utf8_lossy(&raw)
            );
        }
        let s2 = Store::new(&d);
        assert_eq!(s2.items()[0].password_storage, "legacy-b64-pw");
        assert_eq!(s2.items()[1].password_storage, "legacy-marked");
        assert_eq!(s2.items()[2].password_storage, "raw-legacy-plain");
        fs::remove_dir_all(d).ok();
    }

    /// R5-TR-B: a record whose ciphertext is tampered fails MAC verification at load —
    /// the honest fail-open keeps THAT record as stored (warn logged), the other records
    /// stay intact, and the next save PRESERVES the corrupt bytes exactly: repairing or
    /// dropping them would destroy the only copy (recovery on the original machine stays
    /// possible). This is the honest counterpart of the work-order name
    /// `corrupted_..._next_save_rewrites_encrypted`: re-encrypting a MAC-failed record
    /// would DESTROY the corrupt bytes, so preservation (per §9-5 of the order) wins —
    /// documented deviation, see the R5-TR-B-E exec report.
    #[cfg(target_os = "linux")]
    #[test]
    fn corrupted_record_fails_mac_at_load_kept_as_stored_and_preserved_on_next_save() {
        let d = temp_dir("corrupt-rec");
        let path = d.join("downloads.json");
        let mut s = Store::new(&d);
        let good = DownloadItem {
            url: "https://h.test/g.bin".into(),
            file_name: "g.bin".into(),
            user: "alice".into(),
            password_storage: "good-pw".into(),
            ..Default::default()
        };
        let victim = DownloadItem {
            url: "https://h.test/v.bin".into(),
            file_name: "v.bin".into(),
            user: "bob".into(),
            password_storage: "victim-pw".into(),
            ..Default::default()
        };
        s.add(good);
        s.add(victim);
        s.persist().unwrap();

        // tamper ONE byte inside the second record's ciphertext (base64 stays valid)
        let text = fs::read_to_string(&path).unwrap();
        let marker = "a72enc:v1:";
        let mut payloads: Vec<String> = Vec::new();
        let mut search = 0usize;
        while let Some(pos) = text[search..].find(marker) {
            let start = search + pos;
            let rest_start = start + marker.len();
            let end = rest_start + text[rest_start..].find('"').unwrap();
            payloads.push(text[start..end].to_string());
            search = end;
        }
        assert_eq!(payloads.len(), 2, "both records must be keyed envelopes");
        let victim_rec = payloads[1].clone();
        let mut env = crate::integrity::b64_decode(&victim_rec[marker.len()..]).unwrap();
        env[20] ^= 0x01; // inside the first ciphertext block (iv is 0..16, ct starts at 16)
        let tampered = format!("{marker}{}", crate::integrity::b64_encode(&env));
        assert_ne!(tampered, victim_rec);
        fs::write(&path, text.replacen(&victim_rec, &tampered, 1)).unwrap();

        // load: the tampered record fails its MAC and is kept AS STORED (honest
        // fail-open + warn); the untouched record decrypts normally.
        let mut s2 = Store::new(&d);
        assert_eq!(
            s2.items()[0].password_storage,
            "good-pw",
            "untampered record intact"
        );
        assert_eq!(
            s2.items()[1].password_storage,
            tampered,
            "the MAC-failed record is kept as stored — never fabricated, never dropped"
        );
        // next save: the corrupt record is preserved byte-exact
        let _ = s2.items_mut();
        s2.save().unwrap();
        let raw2 = fs::read_to_string(&path).unwrap();
        assert!(
            raw2.contains(&tampered),
            "the corrupt record's bytes must be preserved exactly on the next save"
        );
        let s3 = Store::new(&d);
        assert_eq!(
            s3.items()[1].password_storage,
            tampered,
            "still loads as stored after resave"
        );
        fs::remove_dir_all(d).ok();
    }
}
