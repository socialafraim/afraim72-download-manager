//! Ported from Afraim72.Core/AppLog.cs — structured engine log to disk + memory ring.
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
    DateTime::<Utc>::from_timestamp(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64,
        0,
    )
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

pub fn line(level: &str, msg: &str) {
    let n = SEQ.fetch_add(1, Ordering::SeqCst);
    // Owner decision (2026-12-08): nothing reaches the ring or the disk log unredacted.
    // The C# original redacted only the first token of a sensitive `key: value` pair and
    // leaked `Authorization: Bearer <token>` (KNOWN_BUGS #2); this port redacts the whole
    // value, URL userinfo, and sensitive query parameters.
    let msg = redact(msg);
    let entry = format!("[{}] #{:05} {}: {}", stamp(), n, level, msg);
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

// ---------------------------------------------------------------------------
// Redaction (owner decision 2026-12-08 · KNOWN_BUGS #2 · DIFFERENCES #1)
// ---------------------------------------------------------------------------

/// Keys whose value is a credential or a token. Matched case-insensitively at a word
/// boundary, followed by `:` or `=`.
const SENSITIVE_KEYS: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "password",
    "passwd",
    "pwd",
    "pass",
    "token",
    "access_token",
    "refresh_token",
    "api_key",
    "apikey",
    "secret",
    "client_secret",
    "cookie",
    "set-cookie",
    "session",
    "sessionid",
    "sig",
    "signature",
    "auth",
    "credential",
];

/// Redact a log line: URL userinfo (`scheme://user:pass@host`), then every sensitive
/// `key: value` / `key=value` pair. Over-redaction is deliberate - a lost detail in a log
/// line is cheaper than a credential on disk.
pub fn redact(msg: &str) -> String {
    redact_pairs(&redact_userinfo(msg))
}

/// `ftp://demo:secret@host/x` -> `ftp://***@host/x` (the whole authority before `@`).
fn redact_userinfo(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut last = 0usize;
    let mut i = 0usize;
    while i + 3 <= b.len() {
        if &b[i..i + 3] == b"://" {
            let auth_start = i + 3;
            let mut end = auth_start;
            while end < b.len() && !matches!(b[end], b'/' | b'?' | b'#' | b' ' | b'\t') {
                end += 1;
            }
            if let Some(at) = b[auth_start..end].iter().rposition(|c| *c == b'@') {
                let at = auth_start + at;
                out.push_str(&s[last..auth_start]);
                out.push_str("***");
                last = at;
            }
            i = end.max(i + 3);
            continue;
        }
        i += 1;
    }
    out.push_str(&s[last..]);
    out
}

fn redact_pairs(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut last = 0usize;
    let mut i = 0usize;
    while i < b.len() {
        let mut hit: Option<u8> = None;
        for k in SENSITIVE_KEYS {
            let kl = k.len();
            if i + kl > b.len() || !b[i..i + kl].eq_ignore_ascii_case(k.as_bytes()) {
                continue;
            }
            let prev_ok = i == 0 || (!b[i - 1].is_ascii_alphanumeric() && b[i - 1] != b'_');
            if !prev_ok {
                continue;
            }
            let mut j = i + kl;
            while j < b.len() && b[j] == b' ' {
                j += 1;
            }
            if j >= b.len() || (b[j] != b':' && b[j] != b'=') {
                continue;
            }
            let sep = b[j];
            // `a == b` is a comparison, not a credential
            if sep == b'=' && j + 1 < b.len() && b[j + 1] == b'=' {
                continue;
            }
            hit = Some(sep);
            break;
        }
        match hit {
            Some(sep) => {
                // the value starts after the separator and any spaces
                let mut v = i;
                while v < b.len() && b[v] != sep {
                    v += 1;
                }
                v += 1;
                while v < b.len() && b[v] == b' ' {
                    v += 1;
                }
                let start = v;
                let mut e = v;
                while e < b.len() {
                    let c = b[e];
                    let stop = match sep {
                        b'=' => {
                            matches!(c, b'&' | b' ' | b'"' | b'\'' | b',' | b';' | b'\r' | b'\n')
                        }
                        // No space stop here: `Authorization: Bearer <token>` puts the real
                        // credential in the SECOND token, so stopping at the first space
                        // redacted the word "Bearer" and leaked the token (exactly the C#
                        // bug). The value runs to the end of the line on purpose.
                        _ => matches!(c, b'"' | b'\'' | b'\r' | b'\n' | b'&' | b',' | b';'),
                    };
                    if stop {
                        break;
                    }
                    e += 1;
                }
                out.push_str(&s[last..start]);
                if e > start {
                    out.push_str("***");
                }
                last = e;
                i = e.max(start);
            }
            None => i += 1,
        }
    }
    out.push_str(&s[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bearer_token_is_fully_redacted() {
        let r = redact("request Authorization: Bearer abc.def.ghi done");
        assert!(!r.contains("abc.def.ghi"), "{r}");
        assert!(r.contains("Authorization: ***"), "{r}");
        // The whole tail goes, and that is deliberate: the credential is the second token
        // here, so anything after it could be part of it. A lost log detail is cheaper
        // than a leaked token.
        assert_eq!(r, "request Authorization: ***");
    }

    #[test]
    fn url_userinfo_never_survives() {
        let r = redact("ftp get ftp://demo:hunter2@test.rebex.net/readme.txt");
        assert!(!r.contains("hunter2"), "{r}");
        assert!(!r.contains("demo:"), "{r}");
        assert!(r.contains("ftp://***@test.rebex.net/readme.txt"), "{r}");
    }

    #[test]
    fn query_parameters_are_redacted_and_the_rest_survives() {
        let r = redact("GET https://h.test/f?token=zzz&name=a&api_key=kkk&page=2");
        assert!(!r.contains("zzz") && !r.contains("kkk"), "{r}");
        assert!(r.contains("name=a") && r.contains("page=2"), "{r}");
    }

    #[test]
    fn an_ordinary_line_is_untouched() {
        let line = "[download] a.mp4 42% at 1.2 MB/s";
        assert_eq!(redact(line), line);
    }

    #[test]
    fn a_comparison_is_not_mistaken_for_a_credential() {
        let line = "if token == expected then ok";
        assert_eq!(redact(line), line);
    }

    #[test]
    fn the_disk_log_and_ring_carry_the_redacted_form() {
        let dir = std::env::temp_dir().join(format!("a72-log-{}", uuid::Uuid::new_v4()));
        init(&dir);
        let path = LOG_PATH
            .lock()
            .unwrap()
            .clone()
            .expect("init() sets the log path");
        info("login with password: s3cret-value ok");
        let ring = recent(1);
        assert!(!ring[0].contains("s3cret-value"), "{:?}", ring);
        assert!(ring[0].contains("password: ***"), "{:?}", ring);
        // The ring is not the log: the whole point of `line()` is the file on disk, so read
        // it back and check the same redaction landed there.
        let disk = fs::read_to_string(&path).expect("the log file must exist after init+line");
        assert!(
            !disk.contains("s3cret-value"),
            "disk log leaked the value: {disk}"
        );
        assert!(disk.contains("password: ***"), "disk log: {disk}");
        assert!(
            disk.lines().any(|l| l == ring[0]),
            "the ring line {:?} is not on disk: {disk}",
            ring[0]
        );
        std::fs::remove_dir_all(dir).ok();
    }
}
