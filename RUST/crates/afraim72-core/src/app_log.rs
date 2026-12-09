//! Ported from Afraim72.Core/AppLog.cs — structured engine log to disk + memory ring.
//! R8 (audit D-6): `redact()` runs on EVERY line before the ring and before disk —
//! URL userinfo and sensitive `key: value` / `key=value` pairs lose their whole
//! value (no first-token-only redaction, no bearer leakage). A test reads the log
//! back from DISK to prove the same redaction landed in the file.
use chrono::{DateTime, Utc};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

static SEQ: AtomicU64 = AtomicU64::new(0);
static RING: Mutex<Vec<String>> = Mutex::new(Vec::new());
static LOG_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

fn stamp() -> String {
    // E-6e (MIN-10): a pre-epoch system clock (VM rollback, RTC reset) is CLAMPED
    // to the epoch — the shipped unwrap panicked on the very first log line, before
    // any error handling existed.
    stamp_from_secs(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0),
    )
}

/// E-6e (MIN-10): the stamped clock is CLAMPED at the epoch — a system clock set
/// before 1970 (VM rollback, RTC reset) must never panic the very first log line,
/// before any error handling exists.
fn stamp_from_secs(secs: i64) -> String {
    DateTime::<Utc>::from_timestamp(secs.max(0), 0)
        .unwrap_or_default()
        .format("%Y-%m-%d %H:%M:%S%.3f")
        .to_string()
}

pub fn init(data_dir: &Path) {
    let dir = data_dir.join("logs");
    fs::create_dir_all(&dir).ok();
    *LOG_PATH.lock().unwrap() = Some(dir.join(format!(
        "engine-{}.log",
        chrono::Utc::now().format("%Y%m%d-%H%M%S")
    )));
}

/// Case-insensitive sensitive keys whose whole value is redacted. Longer keys
/// first so `authorization=` beats `auth=`, `access_token=` beats `token=`.
const SENSITIVE_KEYS: [&str; 11] = [
    "proxy-authorization",
    "authorization",
    "access-token",
    "refresh-token",
    "api-key",
    "apikey",
    "password",
    "passwd",
    "secret",
    "cookie",
    "token",
];

/// Redact one log message in place of trusting callers to do it:
/// 1. URL userinfo `scheme://user:pass@host` → `scheme://***@host`,
/// 2. sensitive `key: value` / `key=value` (value quoted or bare) → `key=***` /
///    `key: ***` — the WHOLE value never survives.
pub fn redact(msg: &str) -> String {
    // char-based walk: log lines carry real text (Arabic, em-dashes) — byte
    // indexing would panic inside multi-byte characters (caught by a test).
    let chars: Vec<char> = msg.chars().collect();
    let lower: Vec<char> = chars.iter().flat_map(|c| c.to_lowercase()).collect();
    let is_key_char = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let sensitive: Vec<&str> = SENSITIVE_KEYS.to_vec();
    let mut out = String::with_capacity(msg.len());
    let n = chars.len();
    let mut i = 0usize;
    while i < n {
        // (1) URL userinfo: "://" then user[:pass]@ before the next "/?#" —
        // the whole authority's credential part dies, the host survives.
        if i + 3 <= n && lower[i] == ':' && lower[i + 1] == '/' && lower[i + 2] == '/' {
            let mut j = i + 3;
            // E-6b (MIN-2): the walk runs to the LAST '@' before the next /?#
            // — credentials may THEMSELVES contain an '@'
            // (`https://user:p@ss@host/f`): the shipped first-'@' stop leaked the
            // whole tail after the embedded '@' (in ring AND on disk).
            let mut at: Option<usize> = None;
            while j < n {
                match lower[j] {
                    '@' => {
                        at = Some(j);
                        j += 1;
                    }
                    '/' | '?' | '#' => break,
                    _ => j += 1,
                }
            }
            if let Some(at_pos) = at {
                let mut end = at_pos + 1;
                while end < n && !matches!(chars[end], '/' | '?' | '#') {
                    end += 1;
                }
                out.push_str("://***");
                for c in &chars[at_pos..end] {
                    out.push(*c);
                }
                i = end;
                continue;
            }
        }
        // (2) sensitive key at its value separator, or right before a quoted value
        let is_sep = chars[i] == ':' || chars[i] == '=';
        let quoted_after_key = (chars[i] == ' ' || chars[i] == '\t')
            && i + 1 < n
            && (chars[i + 1] == '"' || chars[i + 1] == '\'');
        if is_sep || quoted_after_key {
            let mut k = i;
            while k > 0 && is_key_char(chars[k - 1]) {
                k -= 1;
            }
            let key_starts_token = k == 0 || !is_key_char(chars[k - 1]);
            let key: String = lower[k..i].iter().collect();
            // R8 cross-check fix (minor #8): compound keys leak under exact
            // matching (`auth_token=`, `session_token=`, `x-api-key:` are not
            // in the list). The rule: the key EQUALS a sensitive key, or ENDS
            // with one at a `-`/`_`/space boundary (`auth_token` ends with
            // `token`; `notetoken` does not end with `token` at a boundary).
            let key_is_sensitive = sensitive.iter().any(|sk| {
                key == *sk
                    || (key.len() > sk.len()
                        && key.ends_with(&sk[..])
                        && matches!(key.as_bytes()[key.len() - sk.len() - 1], b'-' | b'_' | b' '))
            });
            if key_starts_token && key_is_sensitive {
                if quoted_after_key {
                    let q = chars[i + 1];
                    let mut end = i + 2;
                    while end < n && chars[end] != q {
                        end += 1;
                    }
                    if end < n {
                        end += 1;
                    }
                    out.push_str(" ***");
                    i = end;
                    continue;
                }
                if chars[i] == ':' {
                    // header/log style — the whole value (both bearer tokens) dies
                    let mut j = i + 1;
                    if j < n && (chars[j] == ' ' || chars[j] == '\t') {
                        j += 1;
                    }
                    for c in &chars[i..j] {
                        out.push(*c);
                    }
                    out.push_str("***");
                    i = n;
                    continue;
                }
                // '=' style (query/body form): one value token; a Basic/Bearer
                // scheme word plus its credential token count as one value
                let mut j = i + 1;
                while j < n && (chars[j] == ' ' || chars[j] == '\t') {
                    j += 1;
                }
                let mut scheme_end = j;
                while scheme_end < n && is_key_char(chars[scheme_end]) {
                    scheme_end += 1;
                }
                let scheme: String = lower[j..scheme_end].iter().collect();
                if matches!(scheme.as_str(), "basic" | "bearer" | "digest") {
                    j = scheme_end;
                    while j < n && (chars[j] == ' ' || chars[j] == '\t') {
                        j += 1;
                    }
                    while j < n && !matches!(chars[j], ' ' | '\t' | '&' | ';' | ',' | '"' | '\'') {
                        j += 1;
                    }
                } else {
                    while j < n && !matches!(chars[j], ' ' | '\t' | '&' | ';' | ',' | '"' | '\'') {
                        j += 1;
                    }
                }
                out.push('=');
                out.push_str("***");
                i = j;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn line(level: &str, msg: &str) {
    let n = SEQ.fetch_add(1, Ordering::SeqCst);
    let safe = redact(msg);
    let entry = format!("[{}] #{:05} {}: {}", stamp(), n, level, safe);
    let mut ring = RING.lock().unwrap();
    ring.push(entry.clone());
    let len = ring.len();
    if len > 2000 {
        ring.drain(0..len - 2000);
    }
    drop(ring);
    if let Some(p) = LOG_PATH.lock().unwrap().clone() {
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(p) {
            writeln!(f, "{entry}").ok();
        }
    }
}

pub fn info(msg: &str) {
    line("INFO", msg);
}
pub fn warn(msg: &str) {
    line("WARN", msg);
}
pub fn error(msg: &str) {
    line("ERROR", msg);
}

pub fn recent(count: usize) -> Vec<String> {
    let ring = RING.lock().unwrap();
    ring.iter().rev().take(count).rev().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("a72-applog-{tag}-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn url_userinfo_and_token_values_lose_their_whole_value() {
        let out = redact("fetch https://user:pass@host/f?token=abc123 done");
        assert_eq!(out, "fetch https://***@host/f?token=*** done");
        assert!(!out.contains("user"), "username must not survive: {out}");
        assert!(!out.contains("abc123"));
    }

    #[test]
    fn bearer_shaped_authorization_is_fully_redacted() {
        let out = redact("hdr Authorization: Bearer eyJ.abc.def");
        assert_eq!(out, "hdr Authorization: ***");
        assert!(!out.contains("eyJ"));
        // the key=value shape too
        let out2 = redact("proxy-authorization=Basic dXNlcjpwYXNz");
        assert_eq!(out2, "proxy-authorization=***");
        assert!(!out2.contains("dXNlcjpwYXNz"));
    }

    #[test]
    fn ordinary_urls_and_words_pass_through_untouched() {
        let plain = "GET https://example.com/path/file.bin 200 (65536 bytes)";
        assert_eq!(redact(plain), plain);
        // a bare colon that is not a sensitive key stays
        let note = "resume at offset 12:34";
        assert_eq!(redact(note), note);
    }

    #[test]
    fn quoted_sensitive_values_are_redacted_including_the_quotes() {
        let out = redact("set cookie \"sid=secret; path=/\" refused");
        assert_eq!(out, "set cookie *** refused");
        assert!(!out.contains("sid=secret"));
    }

    #[test]
    fn redact_survives_multibyte_text() {
        // byte-index slicing panicked here before the char-based walk (caught by
        // the store quarantine test's em-dash log line) — this pins it down.
        let plain = "حفظ الملف — resume at 12:34 نهاية";
        assert_eq!(redact(plain), plain);
        let mixed = "تم token=abc123 — المتابعة";
        let out = redact(mixed);
        assert!(out.contains("token=***"), "{out}");
        assert!(!out.contains("abc123"), "{out}");
        assert!(out.contains("— المتابعة"), "{out}");
    }

    #[test]
    fn a_logged_line_is_redacted_before_the_ring() {
        let before = recent(1).len();
        line("INFO", "https://alice:pw@host/f?token=tok1");
        let ring = recent(before + 1);
        let last = ring.last().unwrap();
        assert!(!last.contains("alice"), "{last}");
        assert!(!last.contains("tok1"), "{last}");
        assert!(last.contains("***"), "{last}");
    }

    #[test]
    fn a_credential_tail_after_an_embedded_at_sign_is_redacted() {
        // E-6b (MIN-2): the userinfo walk must run to the LAST '@' before the next
        // /?# — the shipped first-'@' stop leaked the tail after an embedded '@'
        // (`https://user:p@ss@host/f` kept `ss` in ring AND on disk).
        let out = redact("login https://alice:pw@stolen@host/f done");
        assert_eq!(out, "login https://***@host/f done");
        assert!(!out.contains("stolen"), "credential tail leaked: {out}");
        assert!(!out.contains("alice"), "username leaked: {out}");
        assert!(!out.contains("pw"), "password fragment leaked: {out}");
        // the plain single-@ shape is unchanged
        assert_eq!(redact("x https://bob:pw2@host/f"), "x https://***@host/f");
    }

    #[test]
    fn stamp_clamps_a_pre_epoch_clock_instead_of_panicking() {
        // E-6e (MIN-10): a pre-epoch system clock (VM rollback, RTC reset) must
        // clamp to the epoch — the shipped unwrap panicked on the very first log
        // line, before any error handling existed.
        assert_eq!(stamp_from_secs(-100), "1970-01-01 00:00:00.000");
        assert_eq!(stamp_from_secs(0), "1970-01-01 00:00:00.000");
        assert_eq!(stamp_from_secs(1_700_000_000), "2023-11-14 22:13:20.000");
    }

    #[test]
    fn the_log_file_on_disk_carries_the_same_redaction() {
        let dir = temp_dir("disk");
        init(&dir);
        info("POST https://bob:hunter2@host/f?token=disktok ok");
        let mut found = None;
        for entry in fs::read_dir(dir.join("logs")).unwrap().flatten() {
            let text = fs::read_to_string(entry.path()).unwrap_or_default();
            if text.contains("bob") || text.contains("disktok") || text.contains("***") {
                found = Some(text);
            }
        }
        let text = found.expect("the engine log file must exist on disk");
        assert!(!text.contains("bob"), "username on disk: {text}");
        assert!(!text.contains("hunter2"), "password on disk: {text}");
        assert!(!text.contains("disktok"), "token on disk: {text}");
        assert!(text.contains("://***@host"), "{text}");
        assert!(text.contains("token=***"), "{text}");
    }
}
