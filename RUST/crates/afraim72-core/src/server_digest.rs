//! HTTP Digest (RFC 2617/7616) client-side response for authenticated downloads.
//! http_transport calls normalize_server_digest when a 401 carries a Digest challenge.

use std::collections::HashMap;

pub struct Challenge {
    pub realm: String,
    pub nonce: String,
    pub qop: Option<String>,
    pub algorithm: String,
    pub opaque: Option<String>,
}

pub fn parse_challenge(header: &str) -> Option<Challenge> {
    let lower = header.to_ascii_lowercase();
    if !lower.trim_start().starts_with("digest") {
        return None;
    }
    let body = header[6..].trim();
    let mut map = HashMap::new();
    let mut rest = body;
    while let Some(eq) = rest.find('=') {
        let key = rest[..eq].trim().to_ascii_lowercase();
        rest = &rest[eq + 1..];
        if rest.starts_with('"') {
            let end = rest[1..].find('"')? + 1;
            map.insert(key, rest[1..end].to_string());
            rest = rest[end + 1..].trim_start();
            if let Some(tail) = rest.strip_prefix(',') {
                rest = tail.trim_start();
            } else {
                break;
            }
        } else {
            let end = rest.find(',').unwrap_or(rest.len());
            map.insert(key, rest[..end].trim().to_string());
            rest = rest[end..].trim_start();
            if let Some(tail) = rest.strip_prefix(',') {
                rest = tail.trim_start();
            } else {
                break;
            }
        }
        if rest.is_empty() {
            break;
        }
    }
    Some(Challenge {
        realm: map.get("realm")?.clone(),
        nonce: map.get("nonce")?.clone(),
        qop: map.get("qop").cloned(),
        algorithm: map
            .get("algorithm")
            .cloned()
            .unwrap_or_else(|| "MD5".into()),
        opaque: map.get("opaque").cloned(),
    })
}

/// Generic hex digest for MD5 or SHA-256 chosen by the algorithm string.
fn digest_hex(algo: &str, input: &str) -> String {
    match algo {
        "SHA-256" | "SHA256" => {
            use sha2::Digest as _;
            let mut h = sha2::Sha256::new();
            h.update(input.as_bytes());
            hex::encode(h.finalize())
        }
        _ => {
            use md5::Digest as _;
            let mut h = md5::Md5::new();
            h.update(input.as_bytes());
            hex::encode(h.finalize())
        }
    }
}

/// Builds the Authorization header value for the Digest scheme.
pub fn respond(
    challenge: &Challenge,
    method: &str,
    uri: &str,
    user: &str,
    password: &str,
) -> String {
    let algo = challenge.algorithm.to_ascii_uppercase();
    let sha = algo.starts_with("SHA");
    let algo_key = if sha { "SHA-256" } else { "MD5" };
    let ha1 = digest_hex(algo_key, &format!("{user}:{}:{password}", challenge.realm));
    let ha2 = digest_hex(algo_key, &format!("{method}:{uri}"));
    let nc = "00000001";
    let cnonce = format!(
        "{:08x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u32
    );
    let (qop_used, response) = if challenge.qop.as_deref().unwrap_or("").contains("auth") {
        let mid = format!(
            "{ha1}:{nonce}:{nc}:{cnonce}:auth:{ha2}",
            nonce = challenge.nonce
        );
        ("auth".to_string(), digest_hex(algo_key, &mid))
    } else {
        let mid = format!("{ha1}:{nonce}:{ha2}", nonce = challenge.nonce);
        (String::new(), digest_hex(algo_key, &mid))
    };
    let mut out = format!(
        "Digest username=\"{user}\", realm=\"{realm}\", nonce=\"{nonce}\", uri=\"{uri}\", response=\"{response}\"",
        user = user,
        realm = challenge.realm,
        nonce = challenge.nonce,
        uri = uri,
        response = response
    );
    if let Some(op) = &challenge.opaque {
        out.push_str(&format!(", opaque=\"{op}\""));
    }
    if !qop_used.is_empty() {
        out.push_str(&format!(", qop=auth, nc={nc}, cnonce=\"{cnonce}\""));
    }
    if algo != "MD5" {
        out.push_str(&format!(", algorithm={}", challenge.algorithm));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_standard_challenge() {
        let c = parse_challenge(
            "Digest realm=\"testrealm@host.com\", qop=\"auth,auth-int\", nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0c093\", opaque=\"00000001\"",
        )
        .unwrap();
        assert_eq!(c.realm, "testrealm@host.com");
        assert_eq!(c.nonce, "dcd98b7102dd2f0e8b11d0f600bfb0c093");
        assert_eq!(c.opaque.as_deref(), Some("00000001"));
    }

    #[test]
    fn non_digest_is_refused() {
        assert!(parse_challenge("Basic realm=\"x\"").is_none());
    }

    #[test]
    fn response_contains_required_fields() {
        let c = parse_challenge("Digest realm=\"r\", nonce=\"n\", qop=\"auth\"").unwrap();
        let resp = respond(&c, "GET", "/d", "u", "p");
        assert!(resp.contains("username=\"u\""));
        assert!(resp.contains("qop=auth"));
        assert!(resp.contains("response=\""));
    }

    #[test]
    fn md5_response_matches_rfc_example_shape() {
        let c = parse_challenge("Digest realm=\"r\", nonce=\"abc\", qop=\"auth\"").unwrap();
        let resp = respond(&c, "GET", "/dir/index.html", "Mufasa", "Circle Of Life");
        assert!(!resp.contains("algorithm"));
        assert!(resp.contains("nc=00000001"));
    }
}
