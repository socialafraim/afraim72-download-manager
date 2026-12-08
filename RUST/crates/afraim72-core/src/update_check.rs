//! Ported from UpdateCheck.cs — real version comparison + official-source release query.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateInfo {
    pub latest: String,
    pub url: String,
    pub newer: bool,
}

/// "v2.10.3" -> [2,10,3]; non-numeric parts are refused honestly.
pub fn parse_version(s: &str) -> Option<Vec<u64>> {
    let t = s.trim().trim_start_matches('v');
    if t.is_empty() {
        return None;
    }
    let parts: Result<Vec<u64>, _> = t.split('.').map(|p| p.trim().parse()).collect();
    parts.ok().filter(|v| !v.is_empty())
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    assets: Vec<GhAsset>,
}
#[derive(Deserialize)]
struct GhAsset {
    browser_download_url: String,
}

pub fn check(owner_repo: &str, current: &str, timeout_ms: u64) -> Result<UpdateInfo, String> {
    let url = format!("https://api.github.com/repos/{owner_repo}/releases/latest");
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_millis(timeout_ms))
        .user_agent("AFRAIM72")
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(&url)
        .send()
        .map_err(|e| format!("release check failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("release check got HTTP {}", resp.status()));
    }
    let text = resp
        .text()
        .map_err(|e| format!("release body read failed: {e}"))?;
    let rel: GhRelease =
        serde_json::from_str(&text).map_err(|e| format!("release JSON unreadable: {e}"))?;
    let latest = rel.tag_name.trim().to_string();
    let url = rel
        .assets
        .first()
        .map(|a| a.browser_download_url.clone())
        .unwrap_or_default();
    Ok(UpdateInfo {
        newer: is_newer(&latest, current),
        latest,
        url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dotted_versions_parse_and_compare() {
        assert_eq!(parse_version("2.10.3"), Some(vec![2, 10, 3]));
        assert_eq!(parse_version("v2.10.3"), Some(vec![2, 10, 3]));
        assert_eq!(parse_version(""), None);
        assert!(is_newer("2.11.0", "2.10.3"));
        assert!(!is_newer("2.10.3", "2.10.3"));
        assert!(!is_newer("junk", "2.0.0"));
    }

    #[test]
    fn offline_check_is_an_explicit_error_not_a_fake_ok() {
        // gate honestly: try to bind a socket first
        let can_bind = std::net::TcpListener::bind("127.0.0.1:0").is_ok();
        if !can_bind {
            println!("SKIP: no sockets in this environment");
            return;
        }
        let r = check("afraim72/does-not-exist-xyz", "0.0.1", 4000);
        assert!(
            r.is_err(),
            "a nonexistent repo must error, never fake an ok"
        );
    }
}
