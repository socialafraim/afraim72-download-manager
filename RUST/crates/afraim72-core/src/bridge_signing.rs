//! AR-9 (S-07): HMAC-SHA256 request signing for the local bridge (127.0.0.1:7272).
//!
//! Backward compatible with the existing paired-token scheme: today the bridge
//! (browser_api.rs) authenticates with X-A72-Token (64-hex, `generate_token`
//! browser_api.rs:24) + X-A72-Nonce + X-A72-Stamp, constant-time compare
//! (`ct_eq` browser_api.rs:30) and NonceCache replay protection with a ±120s
//! stamp window (browser_api.rs:37-60, REPLAY_WINDOW_MS browser_api.rs:18).
//!
//! The compat contract (`compat_mode`): a client that sends NO signature still
//! authenticates via token+nonce+stamp (existing scheme, CompatMode::TokenOnly);
//! a client that DOES send X-A72-Signature MUST have it verified
//! (CompatMode::HmacVerified).
//!
//! Signature wire format: `v1=<64 hex>` where hex = HMAC-SHA256
//! (key = token, message = canonical_message(method, body, nonce, stamp)).

use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// 120s in ms — must mirror browser_api.rs:18 (REPLAY_WINDOW_MS) so the two
/// schemes can never drift apart.
const REPLAY_WINDOW_MS: i64 = 120_000;

/// Signature version prefix in the X-A72-Signature header.
const SIG_PREFIX: &str = "v1=";
/// HMAC-SHA256 tag = 32 bytes = 64 hex chars.
const SIG_HEX_LEN: usize = 64;

/// F-3 (BRIDGE-API.md §2): the doc v1 scheme (Connector 2.4.1) stamps requests with
/// unix SECONDS and rejects anything outside ±120 s.
pub const DOC_V1_WINDOW_SECS: i64 = 120;

type HmacSha256 = Hmac<Sha256>;

/// The exact bytes covered by the signature, agreed with the webui/client side.
/// method + "\n" + body + "\n" + nonce + "\n" + stamp-as-decimal-string.
pub fn canonical_message(method: &str, body: &str, nonce: &str, stamp: i64) -> String {
    format!("{method}\n{body}\n{nonce}\n{stamp}")
}

/// Returns `v1=<hex>`: HMAC-SHA256(key = token, message = canonical_message(...)).
pub fn sign_request(token: &str, method: &str, body: &str, nonce: &str, stamp: i64) -> String {
    let message = canonical_message(method, body, nonce, stamp);
    let tag = hmac_sha256(token.as_bytes(), message.as_bytes());
    format!("{SIG_PREFIX}{}", hex::encode(tag))
}

/// Verify an `X-A72-Signature` header against method/body/nonce/stamp.
///
/// Errors (exact strings, stable contract for the dispatcher):
/// - `bad-format`      — header missing `v1=` prefix, wrong length, non-hex, or empty nonce
/// - `expired-stamp`   — stamp outside the ±120s window (stale OR future, mirrors browser_api.rs:56)
/// - `bad-sig`         — constant-time compare of computed HMAC vs header failed
/// - `replayed-nonce`  — nonce already seen inside the replay window
///
/// Note: the token itself is the HMAC key — a wrong token yields `bad-sig`,
/// so no separate token gate is needed inside this function. The dispatcher
/// must consult `compat_mode` FIRST and only call this for a present signature
/// (an empty header is `bad-format` here by design).
pub fn verify_request(
    token: &str,
    sig_header: &str,
    method: &str,
    body: &str,
    nonce: &str,
    stamp: i64,
) -> Result<(), &'static str> {
    let now = now_ms();
    verify_with_cache(
        global_nonce_cache(),
        token,
        sig_header,
        method,
        body,
        nonce,
        stamp,
        now,
    )
}

/// Deterministic core of `verify_request` (injectable cache + clock) so tests
/// and TR10 integration can drive it without racing the process-global cache.
///
/// Check order is deliberate:
/// 1. format (cheap fail-fast),
/// 2. stamp window (cheap),
/// 3. signature — verified BEFORE the nonce is consumed, so a failed signature
///    can never burn a fresh nonce (replay-DoS hygiene),
/// 4. replay (consumes the nonce on success only).
// reason: arguments mirror the canonical HMAC signing inputs; a struct would hide the wire mapping
#[allow(clippy::too_many_arguments)]
pub(crate) fn verify_with_cache(
    cache: &NonceCache,
    token: &str,
    sig_header: &str,
    method: &str,
    body: &str,
    nonce: &str,
    stamp: i64,
    now: i64,
) -> Result<(), &'static str> {
    // 1) format: exactly `v1=` + 64 hex chars
    let Some(hexsig) = sig_header.strip_prefix(SIG_PREFIX) else {
        return Err("bad-format");
    };
    if hexsig.len() != SIG_HEX_LEN {
        return Err("bad-format");
    }
    let sig_bytes: [u8; 32] = match hex::decode(hexsig) {
        Ok(v) if v.len() == 32 => v.try_into().unwrap_or([0u8; 32]),
        _ => return Err("bad-format"),
    };
    if nonce.is_empty() {
        // the nonce is part of the signed canonical message — absent = malformed
        return Err("bad-format");
    }
    // 2) stamp window — mirrors browser_api.rs:56 (stale AND future rejected)
    if stamp + REPLAY_WINDOW_MS < now || stamp > now + REPLAY_WINDOW_MS {
        return Err("expired-stamp");
    }
    // 3) signature — constant-time (never leak where the bytes differ)
    let message = canonical_message(method, body, nonce, stamp);
    let tag = hmac_sha256(token.as_bytes(), message.as_bytes());
    if !ct_eq_32(&tag, &sig_bytes) {
        return Err("bad-sig");
    }
    // 4) replay — consumes the nonce only after a valid signature
    if !cache.remember(nonce, stamp, now) {
        return Err("replayed-nonce");
    }
    Ok(())
}

/// Compat contract (S-07): absent/blank signature → TokenOnly (the existing
/// token+nonce+stamp scheme in browser_api.rs:180-192 keeps working); any
/// non-empty signature → HmacVerified (MUST be verified by verify_request).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatMode {
    HmacVerified,
    TokenOnly,
}

pub fn compat_mode(sig_header: Option<&str>) -> CompatMode {
    match sig_header.map(str::trim) {
        None | Some("") => CompatMode::TokenOnly,
        Some(_) => CompatMode::HmacVerified,
    }
}

// ─────── F-3: the BRIDGE-API.md §2 v1 scheme (Connector 2.4.1 compat) ───────

/// The exact §2 v1 signing string: METHOD + "\n" + PATH + "\n" + TIME + "\n" + NONCE,
/// with TIME in unix SECONDS and PATH the request target (the 2.4.1 extension signs
/// the path it fetches, body-less for GETs).
pub fn doc_v1_message(method: &str, path: &str, time_secs: i64, nonce: &str) -> String {
    format!("{method}\n{path}\n{time_secs}\n{nonce}")
}

/// The §2 v1 signature: bare-hex (NO version prefix) HMAC-SHA256 keyed with the
/// bridge token — this is what travels in the `X-A72-Sign` header.
pub fn doc_v1_sign(token: &str, method: &str, path: &str, time_secs: i64, nonce: &str) -> String {
    let message = doc_v1_message(method, path, time_secs, nonce);
    hex::encode(hmac_sha256(token.as_bytes(), message.as_bytes()))
}

/// Verify a doc §2 v1 `X-A72-Sign` header (Connector 2.4.1 generation).
///
/// Named decline reasons (the V2 hardening block's law):
/// - `bad-format` — nonce shorter than 16 chars or non-hex (doc: "random hex ≥ 16 chars")
/// - `clock-skew` — time outside ±120 s (doc §2: "requests older than ±120 s are rejected")
/// - `bad-token`  — signature mismatch (the token IS the HMAC key)
///
/// Replay is the CALLER's nonce cache (browser_api NonceCache → 401 "replay"),
/// mirroring how verify_request leaves replay to its dispatcher.
pub fn verify_doc_v1(
    token: &str,
    method: &str,
    path: &str,
    time_secs: i64,
    nonce: &str,
    sign_hex: &str,
    now_secs: i64,
) -> Result<(), &'static str> {
    if nonce.len() < 16 || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("bad-format");
    }
    if time_secs.abs_diff(now_secs) > DOC_V1_WINDOW_SECS as u64 {
        return Err("clock-skew");
    }
    let expected = doc_v1_sign(token, method, path, time_secs, nonce);
    if !ct_eq_hex(&expected, sign_hex) {
        return Err("bad-token");
    }
    Ok(())
}

/// Constant-time compare of two same-length hex strings (the length is not secret —
/// an HMAC-SHA256 tag is always 64 hex chars; a length mismatch is simply a failure).
fn ct_eq_hex(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Mirrors browser_api.rs:44-61 NonceCache semantics exactly:
/// retain-on-remember inside the window; reject stale AND future stamps;
/// insert-and-return-first-time.
pub struct NonceCache {
    seen: Mutex<HashSet<(String, i64)>>,
}

impl NonceCache {
    pub fn new() -> Self {
        Self {
            seen: Mutex::new(HashSet::new()),
        }
    }
    /// true = first time within the window; false = replay / out-of-window.
    pub fn remember(&self, nonce: &str, stamp: i64, now_ms: i64) -> bool {
        let mut seen = self.seen.lock().unwrap();
        seen.retain(|(_, s)| now_ms - *s < REPLAY_WINDOW_MS);
        if stamp + REPLAY_WINDOW_MS < now_ms || stamp > now_ms + REPLAY_WINDOW_MS {
            return false;
        }
        seen.insert((nonce.to_string(), stamp))
    }
}

impl Default for NonceCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Process-global replay cache backing the public `verify_request` (its spec
/// signature has no cache parameter). Distinct from browser_api's Arc<NonceCache>:
/// the two schemes' branches are exclusive, so nonces never double-consume.
fn global_nonce_cache() -> &'static NonceCache {
    static CACHE: OnceLock<NonceCache> = OnceLock::new();
    CACHE.get_or_init(NonceCache::new)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(msg);
    let out = mac.finalize().into_bytes();
    out.as_slice()
        .try_into()
        .expect("HMAC-SHA256 tag is 32 bytes")
}

/// Constant-time compare of two 32-byte tags — same style as browser_api.rs:37-41
/// (XOR-accumulate over the full length, no early exit).
fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    // 64-hex token, same shape as generate_token (browser_api.rs:24-28)
    const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const TOKEN_B: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

    /// Globally-unique nonce per call — the public verify_request path uses the
    /// process-global cache and tests run in parallel in one process.
    fn unique_nonce(tag: &str) -> String {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        format!("{tag}-{}-{n}", now_ms())
    }

    #[test]
    fn hmac_sha256_matches_rfc4231_jefe_vector() {
        // RFC 4231 test case 2: key="Jefe", data="what do ya want for nothing?"
        // (vector cross-checked with: openssl dgst -sha256 -hmac "Jefe")
        let tag = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            hex::encode(tag),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn sign_request_output_is_v1_prefixed_with_64_hex_chars() {
        let sig = sign_request(TOKEN, "POST", "{}", "n1", 1_700_000_000_000);
        assert!(sig.starts_with("v1="), "must be v1-prefixed: {sig}");
        assert_eq!(sig.len(), 3 + 64, "v1= + 64 hex chars, got {}", sig.len());
        let sig2 = sign_request(TOKEN, "POST", "{}", "n1", 1_700_000_000_000);
        assert_eq!(sig, sig2, "same inputs must be deterministic");
    }

    #[test]
    fn sign_then_verify_roundtrip_succeeds() {
        let nonce = unique_nonce("rt");
        let stamp = now_ms();
        let sig = sign_request(TOKEN, "POST", r#"{"id":1,"method":"list"}"#, &nonce, stamp);
        let r = verify_request(
            TOKEN,
            &sig,
            "POST",
            r#"{"id":1,"method":"list"}"#,
            &nonce,
            stamp,
        );
        assert_eq!(r, Ok(()), "roundtrip must verify: {r:?}");
    }

    #[test]
    fn different_stamp_changes_signature() {
        let a = sign_request(TOKEN, "POST", "b", "n", 1_000);
        let b = sign_request(TOKEN, "POST", "b", "n", 2_000);
        assert_ne!(a, b, "stamp is part of the signed message");
    }

    #[test]
    fn signature_requires_v1_prefix_and_64_hex_chars() {
        let nonce = unique_nonce("fmt");
        let stamp = now_ms();
        let good = sign_request(TOKEN, "POST", "{}", &nonce, stamp);
        // wrong version prefix
        let wrong_prefix = format!("v2={}", &good[3..]);
        assert_eq!(
            verify_request(TOKEN, &wrong_prefix, "POST", "{}", &nonce, stamp),
            Err("bad-format")
        );
        // truncated hex
        let short = format!("v1={}", &good[3..60]);
        assert_eq!(
            verify_request(TOKEN, &short, "POST", "{}", &nonce, stamp),
            Err("bad-format")
        );
        // non-hex characters
        let nonhex = format!("v1={}", "z".repeat(64));
        assert_eq!(
            verify_request(TOKEN, &nonhex, "POST", "{}", &nonce, stamp),
            Err("bad-format")
        );
        // empty header (dispatcher must have branched on compat_mode first)
        assert_eq!(
            verify_request(TOKEN, "", "POST", "{}", &nonce, stamp),
            Err("bad-format")
        );
    }

    #[test]
    fn tampered_body_is_rejected_with_bad_sig() {
        let nonce = unique_nonce("tamper");
        let stamp = now_ms();
        let sig = sign_request(TOKEN, "POST", r#"{"method":"list"}"#, &nonce, stamp);
        let r = verify_request(
            TOKEN,
            &sig,
            "POST",
            r#"{"method":"wipeDisk"}"#,
            &nonce,
            stamp,
        );
        assert_eq!(
            r,
            Err("bad-sig"),
            "body is signed — tampering must fail: {r:?}"
        );
    }

    #[test]
    fn wrong_token_is_rejected_with_bad_sig() {
        let nonce = unique_nonce("wtk");
        let stamp = now_ms();
        let sig = sign_request(TOKEN, "POST", "{}", &nonce, stamp);
        let r = verify_request(TOKEN_B, &sig, "POST", "{}", &nonce, stamp);
        assert_eq!(
            r,
            Err("bad-sig"),
            "token is the HMAC key — wrong token must fail: {r:?}"
        );
    }

    #[test]
    fn tampered_method_is_rejected_with_bad_sig() {
        let nonce = unique_nonce("meth");
        let stamp = now_ms();
        let sig = sign_request(TOKEN, "POST", "{}", &nonce, stamp);
        let r = verify_request(TOKEN, &sig, "GET", "{}", &nonce, stamp);
        assert_eq!(r, Err("bad-sig"), "method is signed too: {r:?}");
    }

    #[test]
    fn expired_stamp_is_rejected() {
        let nonce = unique_nonce("stale");
        // stamp = 1ms after epoch — far outside the ±120s window at any real "now"
        let sig = sign_request(TOKEN, "POST", "{}", &nonce, 1);
        let r = verify_request(TOKEN, &sig, "POST", "{}", &nonce, 1);
        assert_eq!(r, Err("expired-stamp"));
    }

    #[test]
    fn future_stamp_is_rejected() {
        let nonce = unique_nonce("future");
        let stamp = now_ms() + 86_400_000; // +1 day, outside +120s
        let sig = sign_request(TOKEN, "POST", "{}", &nonce, stamp);
        let r = verify_request(TOKEN, &sig, "POST", "{}", &nonce, stamp);
        assert_eq!(
            r,
            Err("expired-stamp"),
            "future stamps mirror browser_api.rs:56"
        );
    }

    #[test]
    fn replayed_nonce_is_rejected_on_second_use() {
        let cache = NonceCache::new();
        let nonce = unique_nonce("replay");
        let stamp = now_ms();
        let now = stamp;
        let sig = sign_request(TOKEN, "POST", "{}", &nonce, stamp);
        let first = verify_with_cache(&cache, TOKEN, &sig, "POST", "{}", &nonce, stamp, now);
        assert_eq!(first, Ok(()), "first use must pass");
        let second = verify_with_cache(&cache, TOKEN, &sig, "POST", "{}", &nonce, stamp, now);
        assert_eq!(
            second,
            Err("replayed-nonce"),
            "same nonce twice must be a replay"
        );
    }

    #[test]
    fn failed_signature_does_not_burn_the_nonce() {
        let cache = NonceCache::new();
        let nonce = unique_nonce("noburn");
        let stamp = now_ms();
        let now = stamp;
        let wrong_sig = sign_request(TOKEN_B, "POST", "{}", &nonce, stamp); // signed with wrong key
        assert_eq!(
            verify_with_cache(&cache, TOKEN, &wrong_sig, "POST", "{}", &nonce, stamp, now),
            Err("bad-sig")
        );
        let good_sig = sign_request(TOKEN, "POST", "{}", &nonce, stamp);
        let r = verify_with_cache(&cache, TOKEN, &good_sig, "POST", "{}", &nonce, stamp, now);
        assert_eq!(
            r,
            Ok(()),
            "nonce must survive a failed signature attempt: {r:?}"
        );
    }

    #[test]
    fn nonce_cache_mirrors_browser_api_window_semantics() {
        let c = NonceCache::new();
        assert!(c.remember("k1", 1000, 2000), "fresh nonce in window");
        assert!(!c.remember("k1", 1000, 2000), "same nonce = replay");
        assert!(!c.remember("k2", -999_999, 0), "stale stamp rejected");
        assert!(c.remember("k3", 2000, 2000), "boundary: stamp == now ok");
    }

    #[test]
    fn compat_mode_maps_absent_or_blank_signature_to_token_only() {
        assert_eq!(
            compat_mode(None),
            CompatMode::TokenOnly,
            "no header = old scheme"
        );
        assert_eq!(
            compat_mode(Some("")),
            CompatMode::TokenOnly,
            "empty header = old scheme"
        );
        assert_eq!(
            compat_mode(Some("   ")),
            CompatMode::TokenOnly,
            "blank header = old scheme"
        );
    }

    #[test]
    fn compat_mode_maps_present_signature_to_hmac_verified() {
        assert_eq!(compat_mode(Some("v1=ab")), CompatMode::HmacVerified);
        assert_eq!(
            compat_mode(Some(
                "v1=5bdcc146bf60754e6a0464264609c4b18a3d2b8ab4ff80f4b02ba20f6f7e8ea9"
            )),
            CompatMode::HmacVerified
        );
    }

    #[test]
    fn public_verify_request_consumes_nonce_in_global_cache() {
        let nonce = unique_nonce("global");
        let stamp = now_ms();
        let sig = sign_request(TOKEN, "POST", "{}", &nonce, stamp);
        assert_eq!(
            verify_request(TOKEN, &sig, "POST", "{}", &nonce, stamp),
            Ok(()),
            "public path (global cache) must verify"
        );
        assert_eq!(
            verify_request(TOKEN, &sig, "POST", "{}", &nonce, stamp),
            Err("replayed-nonce"),
            "second public use must hit the replay guard"
        );
    }

    // ─────── F-3: the BRIDGE-API.md §2 v1 scheme (Connector 2.4.1) ───────

    #[test]
    fn doc_v1_roundtrip_verifies_and_is_prefix_free_hex() {
        let now = now_ms() / 1000;
        let nonce = "9f2c1b6d4ae85703"; // the doc's own example shape
        let sign = doc_v1_sign(TOKEN, "GET", "/ping", now, nonce);
        assert_eq!(sign.len(), 64, "bare hex, no v1= prefix");
        assert_eq!(
            verify_doc_v1(TOKEN, "GET", "/ping", now, nonce, &sign, now),
            Ok(()),
            "the §2 v1 roundtrip must verify"
        );
        // the message is the documented METHOD\nPATH\nTIME\nNONCE string
        assert_eq!(
            doc_v1_message("GET", "/ping", 1_763_100_000, "nonce"),
            "GET\n/ping\n1763100000\nnonce"
        );
    }

    #[test]
    fn doc_v1_named_declines_match_the_doc() {
        let now = now_ms() / 1000;
        let nonce = "0123456789abcdef";
        let sign = doc_v1_sign(TOKEN, "GET", "/ping", now, nonce);
        // wrong token (the HMAC key) → bad-token
        assert_eq!(
            verify_doc_v1(TOKEN_B, "GET", "/ping", now, nonce, &sign, now),
            Err("bad-token")
        );
        // tampered path → bad-token (the path is signed)
        assert_eq!(
            verify_doc_v1(TOKEN, "GET", "/queue", now, nonce, &sign, now),
            Err("bad-token")
        );
        // stale AND future time → clock-skew
        assert_eq!(
            verify_doc_v1(TOKEN, "GET", "/ping", now - 121, nonce, &sign, now),
            Err("clock-skew")
        );
        assert_eq!(
            verify_doc_v1(TOKEN, "GET", "/ping", now + 121, nonce, &sign, now),
            Err("clock-skew")
        );
        // boundary: exactly ±120 s stays inside the window (signed AT that time)
        let edge = doc_v1_sign(TOKEN, "GET", "/ping", now - 120, nonce);
        assert_eq!(
            verify_doc_v1(TOKEN, "GET", "/ping", now - 120, nonce, &edge, now),
            Ok(())
        );
        // nonce below 16 chars / non-hex → bad-format
        assert_eq!(
            verify_doc_v1(TOKEN, "GET", "/ping", now, "shortnonce", &sign, now),
            Err("bad-format")
        );
        assert_eq!(
            verify_doc_v1(TOKEN, "GET", "/ping", now, "zzzzzzzzzzzzzzzz", &sign, now),
            Err("bad-format")
        );
    }

    #[test]
    fn doc_v1_sign_matches_an_independent_hmac_computation() {
        // cross-check the helper against a raw HMAC-SHA256 (openssl-equivalent shape)
        use hmac::Mac as _;
        let message = doc_v1_message("GET", "/ping", 1_763_100_000, "9f2c1b6d4ae85703");
        let mut mac = <HmacSha256 as hmac::Mac>::new_from_slice(TOKEN.as_bytes()).unwrap();
        mac.update(message.as_bytes());
        let tag = mac.finalize().into_bytes();
        assert_eq!(
            doc_v1_sign(TOKEN, "GET", "/ping", 1_763_100_000, "9f2c1b6d4ae85703"),
            hex::encode(tag)
        );
    }
}
