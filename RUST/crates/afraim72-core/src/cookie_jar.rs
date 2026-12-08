//! R5-TR-D (owner item 30) — the cookie jar: an RFC 6265 subset, standalone.
//!
//! Hard scope (declared, owner directive): this module is SELF-CONTAINED. It parses
//! Set-Cookie, answers Cookie headers for a URL, and persists under the data dir
//! through the SAME at-rest boundary as store.rs (secret_store protect/unprotect —
//! values at rest are never plaintext). **NO wiring into http_transport.rs /
//! download_engine.rs in this round** — attaching the jar to `apply_item_headers`
//! is an explicit integration-wave reserve, recorded in the exec report.
//!
//! Declared subset: name/value/Domain/Path/Expires/Max-Age/Secure/HttpOnly;
//! host-only matching when no Domain was sent; Max-Age wins over Expires
//! (§5.3 step 3); domain-match §5.1.3; path-match §5.1.4; Cookie header order §5.4
//! (longer paths first, ties by creation time); caps 50 cookies per host and 1000
//! total with FIFO eviction of the oldest (declared decision, not invented).

use crate::secret_store::AtRestKeys;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Declared caps (owner directive).
pub const MAX_PER_HOST: usize = 50;
pub const MAX_TOTAL: usize = 1000;
pub const JAR_FILE: &str = "cookiejar.bin";

/// One stored cookie (RFC 6265 §5.3 storage record).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    /// Lowercase registrable domain; empty means "use the request host" is NOT allowed —
    /// parse always fills it (host-only cookies carry the exact request host).
    pub domain: String,
    /// Always starts with "/" (default-path computed per §5.1.4 when absent).
    pub path: String,
    /// Expires attribute, unix seconds (None = session cookie).
    pub expires: Option<i64>,
    /// Max-Age attribute, seconds (None = absent). WINS over `expires`.
    pub max_age: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
    /// True when no Domain attribute was sent: the cookie matches ONLY the exact host.
    pub host_only: bool,
    /// Creation time, unix seconds (retained on overwrite per §5.3 step 11).
    pub creation_unix: i64,
}

impl Cookie {
    /// Effective expiry (unix secs): Max-Age beats Expires; None = session cookie.
    pub fn expiry_unix(&self, now: i64) -> Option<i64> {
        self.max_age.map(|m| now + m).or(self.expires)
    }
}

// ────────────────────────────── date parsing (§5.1.1) ──────────────────────────────

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

fn is_delimiter(c: char) -> bool {
    // RFC 6265 §5.1.1 delimiter: %x09 / %x20-2F / %x3B-40 / %x5B-60 / %x7B-7E.
    // NOTE ':' (0x3A) is NOT a delimiter, so "07:28:00" stays one token.
    matches!(c, '\t' | '\u{20}'..='\u{2F}' | '\u{3B}'..='\u{40}' | '\u{5B}'..='\u{60}' | '\u{7B}'..='\u{7E}')
}

/// RFC 6265 §5.1.1 cookie date — the common forms (IMF-fixdate
/// "Wed, 21 Oct 2015 07:28:00 GMT" and asctime "Sun Nov  6 08:49:37 1994")
/// via the token algorithm. Returns unix seconds, or None when the date is unparseable.
pub fn parse_cookie_date(s: &str) -> Option<i64> {
    let tokens: Vec<&str> = s
        .trim()
        .split(is_delimiter)
        .filter(|t| !t.is_empty())
        .collect();
    let mut time: Option<(i64, i64, i64)> = None;
    let mut day: Option<i64> = None;
    let mut month: Option<u32> = None;
    let mut year: Option<i64> = None;
    for t in &tokens {
        let low = t.to_ascii_lowercase();
        if time.is_none() {
            let parts: Vec<&str> = low.split(':').collect();
            if parts.len() == 3
                && parts
                    .iter()
                    .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
            {
                let (h, m, sec) = (
                    parts[0].parse::<i64>().ok()?,
                    parts[1].parse::<i64>().ok()?,
                    parts[2].parse::<i64>().ok()?,
                );
                // RFC: out-of-range time components fail the whole parse
                if (0..=23).contains(&h) && (0..=59).contains(&m) && (0..=59).contains(&sec) {
                    time = Some((h, m, sec));
                    continue;
                }
                return None;
            }
        }
        if month.is_none() && low.len() >= 3 {
            if let Some(idx) = MONTHS.iter().position(|m| low.starts_with(m)) {
                month = Some(idx as u32 + 1);
                continue;
            }
        }
        if day.is_none() && low.len() <= 2 && low.chars().all(|c| c.is_ascii_digit()) {
            let d = low.parse::<i64>().ok()?;
            if (1..=31).contains(&d) {
                day = Some(d);
                continue;
            }
        }
        if year.is_none() && (2..=4).contains(&low.len()) && low.chars().all(|c| c.is_ascii_digit())
        {
            let mut y = low.parse::<i64>().ok()?;
            // RFC: 2-digit years — 70..=99 → 1900s, 0..=69 → 2000s
            if low.len() <= 2 {
                y = if y >= 70 { y + 1900 } else { y + 2000 };
            }
            if (1601..=9999).contains(&y) {
                year = Some(y);
            }
        }
    }
    let (h, m, sec) = time?;
    let d = day?;
    let mo = month?;
    let y = year?;
    let date = chrono::NaiveDate::from_ymd_opt(y as i32, mo, d as u32)?;
    let dt = date.and_hms_opt(h as u32, m as u32, sec as u32)?;
    Some(dt.and_utc().timestamp())
}

// ───────────────────────── matching helpers (§5.1.3 / §5.1.4) ─────────────────────────

/// True when `host` is an IP-literal (domain-match refuses IP hosts).
fn is_ip_host(host: &str) -> bool {
    host.parse::<std::net::IpAddr>().is_ok()
}

/// RFC 6265 §5.1.3 domain-match.
pub fn domain_match(host: &str, domain: &str) -> bool {
    let host = host.to_ascii_lowercase();
    let domain = domain.trim_start_matches('.').to_ascii_lowercase();
    if host == domain {
        return true;
    }
    !is_ip_host(&host) && host.ends_with(&format!(".{domain}"))
}

/// RFC 6265 §5.1.4 path-match.
pub fn path_match(request_path: &str, cookie_path: &str) -> bool {
    let rp = if request_path.is_empty() || !request_path.starts_with('/') {
        "/"
    } else {
        request_path
    };
    if rp == cookie_path {
        return true;
    }
    if rp.starts_with(cookie_path) {
        if cookie_path.ends_with('/') {
            return true;
        }
        // the request path must continue with '/' right after the cookie path
        return rp
            .strip_prefix(cookie_path)
            .is_some_and(|rest| rest.starts_with('/'));
    }
    false
}

/// RFC 6265 §5.1.4 default-path: everything up to the last "/" (excluded), else "/".
fn default_path(request_path: &str) -> String {
    let p = if request_path.is_empty() || !request_path.starts_with('/') {
        "/"
    } else {
        request_path
    };
    match p.rfind('/') {
        Some(0) => "/".to_string(),
        Some(i) => p[..i].to_string(),
        None => "/".to_string(),
    }
}

// ─────────────────────────────── Set-Cookie parsing ───────────────────────────────

/// Parse one Set-Cookie header value against the request URL. Named errors:
/// `bad-syntax` (no name=value pair), `bad-domain` (a Domain attribute that does not
/// domain-match the request host — cross-domain writes are refused), `bad-expires`
/// (an unparseable Expires date). Max-Age wins over Expires (§5.3 step 3).
pub fn parse_set_cookie(header: &str, req_url: &url::Url) -> Result<Cookie, String> {
    let (nv, attrs) = match header.split_once(';') {
        Some((nv, rest)) => (nv, rest),
        None => (header, ""),
    };
    let (name, value) = match nv.split_once('=') {
        Some((n, v)) => (n.trim(), v.trim()),
        None => {
            return Err(format!(
                "bad-syntax: no name=value pair in Set-Cookie {header:?}"
            ))
        }
    };
    if name.is_empty() || name.contains(['=', ';', ',']) {
        return Err(format!(
            "bad-syntax: empty/invalid cookie name in {header:?}"
        ));
    }
    let host = req_url
        .host_str()
        .ok_or_else(|| "bad-syntax: request url has no host".to_string())?
        .to_ascii_lowercase();
    let req_path = if req_url.path().is_empty() {
        "/"
    } else {
        req_url.path()
    };
    let now = now_unix();
    let mut cookie = Cookie {
        name: name.to_string(),
        value: value.to_string(),
        domain: host.clone(),
        path: default_path(req_path),
        expires: None,
        max_age: None,
        secure: false,
        http_only: false,
        host_only: true,
        creation_unix: now,
    };
    for attr in attrs.split(';') {
        let attr = attr.trim();
        if attr.is_empty() {
            continue;
        }
        let (key, val) = match attr.split_once('=') {
            Some((k, v)) => (k.trim().to_ascii_lowercase(), v.trim().to_string()),
            None => (attr.to_ascii_lowercase(), String::new()),
        };
        match key.as_str() {
            "domain" => {
                let d = val.trim_start_matches('.').to_ascii_lowercase();
                if d.is_empty() {
                    // RFC 5.2.3: an empty Domain is ignored
                    continue;
                }
                if !domain_match(&host, &d) {
                    return Err(format!(
                        "bad-domain: Domain={d:?} does not domain-match request host {host:?} — cross-domain writes are refused"
                    ));
                }
                cookie.domain = d;
                cookie.host_only = false;
            }
            "path" => {
                if val.starts_with('/') {
                    cookie.path = val.clone();
                }
                // RFC 5.2.4: a relative/empty Path keeps the default-path
            }
            "expires" => {
                let ts = parse_cookie_date(&val)
                    .ok_or_else(|| format!("bad-expires: unparseable cookie date {val:?}"))?;
                cookie.expires = Some(ts);
            }
            "max-age" => {
                // RFC 5.2.2: only a (optionally signed) digest is valid; otherwise ignored
                if let Ok(secs) = val.parse::<i64>() {
                    cookie.max_age = Some(secs);
                }
            }
            "secure" => cookie.secure = true,
            "httponly" => cookie.http_only = true,
            _ => {}
        }
    }
    Ok(cookie)
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

// ─────────────────────────────────── the jar ───────────────────────────────────

/// The jar: one flat store, per-host and total caps enforced with FIFO eviction.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct CookieJar {
    pub cookies: Vec<Cookie>,
}

impl CookieJar {
    pub fn new() -> Self {
        Self::default()
    }

    /// §5.3 storage: same (name, domain, path) replaces the old record (creation time
    /// retained), expired entries are swept first, then the caps are enforced FIFO.
    pub fn store(&mut self, cookie: Cookie, now: i64) {
        self.sweep(now);
        // overwrite-or-insert (§5.3 step 11): same name+domain+path = same cookie
        let creation = self
            .cookies
            .iter()
            .find(|c| c.name == cookie.name && c.domain == cookie.domain && c.path == cookie.path)
            .map(|c| c.creation_unix)
            .unwrap_or(cookie.creation_unix);
        let mut cookie = cookie;
        cookie.creation_unix = creation;
        self.cookies.retain(|c| {
            !(c.name == cookie.name && c.domain == cookie.domain && c.path == cookie.path)
        });
        self.cookies.push(cookie);
        self.enforce_caps();
    }

    /// Drop expired cookies; returns how many went away.
    pub fn sweep(&mut self, now: i64) -> usize {
        let before = self.cookies.len();
        self.cookies
            .retain(|c| c.expiry_unix(now).map(|e| e > now).unwrap_or(true));
        before - self.cookies.len()
    }

    /// Declared caps: 50 per host (grouped by cookie domain), 1000 total — the OLDEST
    /// (by creation) are evicted first, FIFO.
    fn enforce_caps(&mut self) {
        // per-host cap, oldest first
        loop {
            let mut counts: std::collections::HashMap<String, usize> =
                std::collections::HashMap::new();
            for c in &self.cookies {
                *counts.entry(c.domain.to_ascii_lowercase()).or_default() += 1;
            }
            let over = counts.into_iter().find(|(_, n)| *n > MAX_PER_HOST);
            let Some((host, _)) = over else { break };
            let oldest = self
                .cookies
                .iter()
                .enumerate()
                .filter(|(_, c)| c.domain.to_ascii_lowercase() == host)
                .min_by_key(|(_, c)| c.creation_unix)
                .map(|(i, _)| i);
            match oldest {
                Some(i) => {
                    self.cookies.remove(i);
                }
                None => break,
            }
        }
        // total cap, oldest first
        while self.cookies.len() > MAX_TOTAL {
            let oldest = self
                .cookies
                .iter()
                .enumerate()
                .min_by_key(|(_, c)| c.creation_unix)
                .map(|(i, _)| i);
            match oldest {
                Some(i) => {
                    self.cookies.remove(i);
                }
                None => break,
            }
        }
    }

    /// The Cookie header for a URL, §5.4 order (longer paths first, ties by creation
    /// time), Secure cookies only over https. Empty string when nothing matches.
    pub fn cookies_for(&self, url: &url::Url) -> String {
        self.header_for(url).unwrap_or_default()
    }

    /// Same as `cookies_for` but None when no cookie matches.
    pub fn header_for(&self, url: &url::Url) -> Option<String> {
        let host = url.host_str()?.to_ascii_lowercase();
        let path = if url.path().is_empty() {
            "/"
        } else {
            url.path()
        };
        let secure_transport = url.scheme().eq_ignore_ascii_case("https");
        let now = now_unix();
        let mut matched: Vec<&Cookie> = self
            .cookies
            .iter()
            .filter(|c| c.expiry_unix(now).map(|e| e > now).unwrap_or(true))
            .filter(|c| {
                if c.host_only {
                    host == c.domain
                } else {
                    domain_match(&host, &c.domain)
                }
            })
            .filter(|c| path_match(path, &c.path))
            // §5.4 step 6: Secure cookies travel over https only
            .filter(|c| !c.secure || secure_transport)
            .collect();
        matched.sort_by(|a, b| {
            b.path
                .len()
                .cmp(&a.path.len())
                .then(a.creation_unix.cmp(&b.creation_unix))
        });
        if matched.is_empty() {
            return None;
        }
        Some(
            matched
                .iter()
                .map(|c| format!("{}={}", c.name, c.value))
                .collect::<Vec<_>>()
                .join("; "),
        )
    }

    /// Number of cookies stored for one host (per-host cap bookkeeping for tests).
    pub fn count_for_host(&self, host: &str) -> usize {
        let host = host.to_ascii_lowercase();
        self.cookies
            .iter()
            .filter(|c| c.domain.to_ascii_lowercase() == host)
            .count()
    }

    // ─────────────── persistence — the SAME at-rest boundary as store.rs ───────────────

    /// store.rs's protect_value pattern verbatim: keyed at-rest protection when the
    /// data dir provides keys, the marker scheme otherwise. Values at rest are never
    /// plaintext outside the boundary.
    fn protect_value(value: &str, keys: Option<&AtRestKeys>) -> Result<String, String> {
        match keys {
            Some(k) => crate::secret_store::protect_with(Some(value), k)
                .map_err(|e| format!("cookie jar protect failed: {e}")),
            None => crate::secret_store::protect(Some(value))
                .map_err(|e| format!("cookie jar protect failed: {e}")),
        }
    }

    fn unprotect_value(stored: &str, keys: Option<&AtRestKeys>) -> Result<String, String> {
        match keys {
            Some(k) => crate::secret_store::unprotect_with(Some(stored), k)
                .map_err(|e| format!("cookie jar unprotect failed: {e}")),
            None => crate::secret_store::unprotect(Some(stored))
                .map_err(|e| format!("cookie jar unprotect failed: {e}")),
        }
    }

    /// Serialize to JSON at `<dir>/cookiejar.bin` with every cookie VALUE passing the
    /// at-rest boundary first (same class of secret as store.rs's cookies field).
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("cookie jar dir: {e}"))?;
        let keys = crate::secret_store::at_rest_keys_from_data_dir(dir).ok();
        let protected: Vec<Cookie> = self
            .cookies
            .iter()
            .map(|c| {
                let mut c = c.clone();
                c.value = Self::protect_value(&c.value, keys.as_ref())?;
                Ok(c)
            })
            .collect::<Result<Vec<Cookie>, String>>()?;
        let json =
            serde_json::to_vec(&protected).map_err(|e| format!("cookie jar serialize: {e}"))?;
        let path = dir.join(JAR_FILE);
        let tmp = dir.join(format!("{JAR_FILE}.tmp"));
        std::fs::write(&tmp, &json).map_err(|e| format!("cookie jar write: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("cookie jar commit: {e}"))
    }

    /// Load from `<dir>/cookiejar.bin`, unprotecting the values through the same
    /// boundary. A missing file is an empty jar (fresh session), not an error.
    pub fn load(dir: &Path) -> Result<CookieJar, String> {
        let path = dir.join(JAR_FILE);
        if !path.exists() {
            return Ok(CookieJar::new());
        }
        let json = std::fs::read(&path).map_err(|e| format!("cookie jar read: {e}"))?;
        let mut protected: Vec<Cookie> =
            serde_json::from_slice(&json).map_err(|e| format!("cookie jar parse: {e}"))?;
        let keys = crate::secret_store::at_rest_keys_from_data_dir(dir).ok();
        for c in protected.iter_mut() {
            c.value = Self::unprotect_value(&c.value, keys.as_ref())?;
        }
        Ok(CookieJar { cookies: protected })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(s: &str) -> url::Url {
        url::Url::parse(s).unwrap()
    }

    fn jar_with(header: &str, on: &str) -> (CookieJar, Cookie) {
        let u = url(on);
        let c = parse_set_cookie(header, &u).unwrap();
        let mut j = CookieJar::new();
        j.store(c.clone(), now_unix());
        (j, c)
    }

    #[test]
    fn set_cookie_parses_attributes_and_defaults_host_only() {
        let u = url("https://shop.example.com/products/list?page=2");
        let c = parse_set_cookie(
            "SID=abc123; Domain=.example.com; Path=/products; Secure; HttpOnly; Expires=Wed, 21 Oct 2026 07:28:00 GMT",
            &u,
        )
        .unwrap();
        assert_eq!(c.name, "SID");
        assert_eq!(c.value, "abc123");
        assert_eq!(c.domain, "example.com");
        assert_eq!(c.path, "/products");
        assert!(c.secure && c.http_only);
        assert!(!c.host_only, "an explicit Domain clears host_only");
        assert_eq!(
            c.expires,
            Some(parse_cookie_date("Wed, 21 Oct 2026 07:28:00 GMT").unwrap())
        );
        // no Domain attribute → host-only + default-path (§5.1.4: "/products/list" → "/products")
        let c2 = parse_set_cookie("theme=dark", &u).unwrap();
        assert!(c2.host_only);
        assert_eq!(c2.domain, "shop.example.com");
        assert_eq!(c2.path, "/products", "default-path drops the last segment");
        assert_eq!(c2.expires, None, "no expiry = session cookie");
    }

    #[test]
    fn max_age_wins_over_expires_and_expired_cookies_are_swept() {
        let (_, c) = jar_with(
            "a=1; Max-Age=3600; Expires=Wed, 21 Oct 2020 07:28:00 GMT",
            "https://h.test/",
        );
        let now = now_unix();
        assert_eq!(
            c.expiry_unix(now),
            Some(now + 3600),
            "Max-Age beats the past Expires (§5.3 step 3)"
        );
        // sweep drops an expired cookie (RFC 5.3 stores it; expiry applies at sweep/
        // retrieval — that is the honest flow, no insert-time guessing)
        let mut j = CookieJar::new();
        let mut expired = parse_set_cookie("gone=1; Max-Age=1", &url("https://h.test/")).unwrap();
        expired.max_age = Some(-1); // already expired at any now
        j.store(expired, now);
        assert_eq!(j.cookies.len(), 1);
        assert_eq!(j.sweep(now), 1, "the expired cookie is swept");
        j.store(
            parse_set_cookie("live=1", &url("https://h.test/")).unwrap(),
            now,
        );
        assert_eq!(j.cookies.len(), 1);
        assert_eq!(j.cookies[0].name, "live");
        assert_eq!(j.sweep(now), 0);
    }

    #[test]
    fn domain_match_is_suffix_scoped_and_cross_domain_is_refused() {
        assert!(domain_match("www.example.com", "example.com"));
        assert!(domain_match("example.com", "example.com"));
        assert!(
            !domain_match("notexample.com", "example.com"),
            "suffix must be dot-scoped"
        );
        assert!(!domain_match("other.com", "example.com"));
        // an IP host never domain-matches a domain
        assert!(!domain_match("127.0.0.1", "0.0.1"));
        // the jar refuses a Set-Cookie whose Domain does not match the request host
        let u = url("https://evil.test/");
        let e = parse_set_cookie("a=1; Domain=good.test", &u).unwrap_err();
        assert!(e.contains("bad-domain"), "named error: {e}");
        // and the jar does not hand a foreign host's cookie out
        let (j, _) = jar_with("a=1", "https://shop.example.com/x");
        assert!(j.header_for(&url("https://www.example.com/x")).is_none());
    }

    #[test]
    fn path_match_follows_rfc_6265_514() {
        assert!(path_match("/", "/"));
        assert!(path_match("/products", "/products"));
        assert!(path_match("/products/electronics/42", "/products"));
        assert!(
            path_match("/products/electronics/42", "/products/"),
            "trailing slash"
        );
        assert!(
            !path_match("/productsX", "/products"),
            "no mid-segment prefix match"
        );
        assert!(!path_match("/other", "/products"));
        // request path "/" matches everything by prefix rules
        assert!(!path_match("/", "/products"));
        // default-path derivation from the request
        let c = parse_set_cookie("p=1", &url("https://h.test/a/b/c")).unwrap();
        assert_eq!(c.path, "/a/b");
    }

    #[test]
    fn secure_cookies_only_travel_over_https() {
        let (j, _) = jar_with("sid=secret; Secure", "https://bank.test/login");
        assert!(
            j.header_for(&url("https://bank.test/x")).is_some(),
            "https gets the secure cookie"
        );
        assert!(
            j.header_for(&url("http://bank.test/x")).is_none(),
            "http must NOT receive a Secure cookie"
        );
        // non-secure cookies travel over both
        let (j2, _) = jar_with("sid=plain", "http://plain.test/x");
        assert!(j2.header_for(&url("http://plain.test/x")).is_some());
        assert!(j2.header_for(&url("https://plain.test/x")).is_some());
    }

    #[test]
    fn jar_header_for_a_host_orders_longest_paths_first() {
        let u = url("https://h.test/a/b/c");
        let mut j = CookieJar::new();
        // stored deliberately out of the §5.4 order
        j.store(
            parse_set_cookie("short=1", &url("https://h.test/")).unwrap(),
            now_unix(),
        );
        j.store(
            parse_set_cookie("mid=2; Path=/a", &url("https://h.test/a")).unwrap(),
            now_unix(),
        );
        j.store(
            parse_set_cookie("long=3; Path=/a/b", &url("https://h.test/a/b")).unwrap(),
            now_unix(),
        );
        j.store(
            parse_set_cookie("nomatch=4; Path=/z", &url("https://h.test/z")).unwrap(),
            now_unix(),
        );
        let hdr = j.header_for(&u).unwrap();
        assert_eq!(
            hdr, "long=3; mid=2; short=1",
            "longest path first, ties by creation: {hdr}"
        );
        // section 5.4: same path length → earlier creation first (creations pinned for
        // determinism; store() retains them because these are different cookie names)
        let mut j2 = CookieJar::new();
        let mut second = parse_set_cookie("second=2", &url("https://h.test/")).unwrap();
        second.creation_unix = 200;
        let mut first = parse_set_cookie("first=1", &url("https://h.test/")).unwrap();
        first.creation_unix = 100;
        j2.store(second, now_unix());
        j2.store(first, now_unix());
        assert_eq!(
            j2.header_for(&url("https://h.test/x")).unwrap(),
            "first=1; second=2"
        );
    }

    #[test]
    fn jar_evicts_oldest_beyond_the_caps() {
        let mut j = CookieJar::new();
        let base = now_unix();
        // 51 cookies on one host → the first-created one is evicted (cap 50/host)
        for i in 0..(MAX_PER_HOST as i64 + 1) {
            let c = parse_set_cookie(&format!("k{i}=v{i}"), &url("https://h.test/")).unwrap();
            j.store(c, base + i);
        }
        assert_eq!(
            j.count_for_host("h.test"),
            MAX_PER_HOST,
            "per-host cap enforced"
        );
        assert!(
            j.cookies.iter().all(|c| c.name != "k0"),
            "the OLDEST cookie was evicted FIFO"
        );
        assert!(
            j.cookies.iter().any(|c| c.name == "k1"),
            "newer cookies survive"
        );
        // total cap: spread across hosts, the global FIFO wins above MAX_TOTAL
        let mut j2 = CookieJar::new();
        let hosts = MAX_TOTAL / MAX_PER_HOST; // 20 hosts fill exactly to MAX_TOTAL
        let mut n = 0i64;
        'outer: for h in 0..hosts {
            for _ in 0..MAX_PER_HOST as i64 {
                let c =
                    parse_set_cookie(&format!("k{n}={n}"), &url(&format!("https://h{h}.test/")))
                        .unwrap();
                j2.store(c, base + n);
                n += 1;
                if j2.cookies.len() > MAX_TOTAL {
                    break 'outer;
                }
            }
        }
        // one more on a NEW host must evict the global oldest
        let c = parse_set_cookie(&format!("k{n}={n}"), &url("https://overflow.test/")).unwrap();
        j2.store(c, base + n);
        assert!(
            j2.cookies.len() <= MAX_TOTAL,
            "total cap holds: {}",
            j2.cookies.len()
        );
        let oldest_name = "k0".to_string();
        assert!(
            j2.cookies.iter().all(|c| c.name != oldest_name),
            "global FIFO evicted the oldest"
        );
    }

    #[test]
    fn jar_persists_through_secret_store_round_trip() {
        let d = std::env::temp_dir().join(format!("a72-cjar-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let mut j = CookieJar::new();
        j.store(
            parse_set_cookie(
                "sid=super-secret-value; Secure; HttpOnly",
                &url("https://s.test/in"),
            )
            .unwrap(),
            now_unix(),
        );
        j.save(&d).unwrap();
        // the file NEVER carries the plaintext value (same boundary as store.rs)
        let raw = std::fs::read_to_string(d.join(JAR_FILE)).unwrap();
        assert!(
            !raw.contains("super-secret-value"),
            "no plaintext cookie value at rest: {raw}"
        );
        assert!(
            raw.contains("sid"),
            "the cookie name and metadata still ride the JSON"
        );
        let loaded = CookieJar::load(&d).unwrap();
        assert_eq!(loaded.cookies.len(), 1);
        assert_eq!(
            loaded.cookies[0].value, "super-secret-value",
            "round trip restores the value"
        );
        assert_eq!(loaded.cookies[0].name, "sid");
        assert!(loaded.cookies[0].secure && loaded.cookies[0].http_only);
        // a missing file is an empty jar, not an error
        let d2 = std::env::temp_dir().join(format!("a72-cjar-empty-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d2).unwrap();
        assert!(CookieJar::load(&d2).unwrap().cookies.is_empty());
        std::fs::remove_dir_all(&d).ok();
        std::fs::remove_dir_all(&d2).ok();
    }

    #[test]
    fn malformed_set_cookie_is_refused_with_a_named_error() {
        let u = url("https://h.test/");
        // no '=' at all
        let e = parse_set_cookie("justatoken", &u).unwrap_err();
        assert!(e.contains("bad-syntax"), "{e}");
        // empty name
        let e = parse_set_cookie("=value", &u).unwrap_err();
        assert!(e.contains("bad-syntax"), "{e}");
        // unparseable Expires date
        let e = parse_set_cookie("a=1; Expires=never-ever", &u).unwrap_err();
        assert!(e.contains("bad-expires"), "{e}");
        // out-of-range time components fail the whole date parse (§5.1.1)
        assert!(parse_cookie_date("Wed, 21 Oct 2026 99:28:00 GMT").is_none());
        // cross-domain write refused
        let e = parse_set_cookie("a=1; Domain=other.test", &u).unwrap_err();
        assert!(e.contains("bad-domain"), "{e}");
    }
}
