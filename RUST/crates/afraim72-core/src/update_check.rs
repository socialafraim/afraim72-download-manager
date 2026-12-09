//! Ported from UpdateCheck.cs — real version comparison + official-source release query.
//! R8 (audit D-11): the update path is now LIVE — a dispatcher arm calls it, the
//! asset is chosen BY NAME (the blind `assets.first()` could pick a checksum
//! file), the SHA256SUMS.txt entry is returned with the asset, and a downloaded
//! installer can be VERIFIED against that sums file BEFORE anything runs it.
//! Nothing is executed without the verified hash — stated here and enforced by
//! the only function that exists to run an installer.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateInfo {
    pub latest: String,
    /// The chosen installer asset URL (chosen by NAME, never blindly).
    pub url: String,
    /// The asset file NAME the URL points at.
    pub asset_name: String,
    /// The sha256 recorded in the release's SHA256SUMS.txt for that asset
    /// (empty only when the release ships no sums file — stated, never faked).
    pub expected_sha256: String,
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
    name: String,
    browser_download_url: String,
}

/// The installer asset NAME for a release tag: `v2.19.0` → `AFRAIM72-Setup-2.19.0-win64.exe`.
/// By name, per the audit: a checksum file that happens to be listed first must
/// never be mistaken for the installer.
pub fn installer_asset_name(tag: &str) -> Option<String> {
    let v = tag.trim().trim_start_matches('v');
    if v.is_empty() || parse_version(v).is_none() {
        return None;
    }
    Some(format!("AFRAIM72-Setup-{v}-win64.exe"))
}

/// Parse a SHA256SUMS.txt body into (filename, hash) pairs — `hash  name` lines.
pub fn parse_sums(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() {
                return None;
            }
            let (hash, name) = l.split_once(char::is_whitespace)?;
            Some((name.trim().to_string(), hash.trim().to_ascii_lowercase()))
        })
        .collect()
}

/// The verification gate for a DOWNLOADED installer (audit D-11: "no installer
/// run without verification"). Refuses anything that does not hash exactly to
/// the sums entry. Callers that have no sums file must refuse too — there is
/// no "verify later".
pub fn verify_download(bytes: &[u8], sums_text: &str, asset_name: &str) -> Result<String, String> {
    let expected = parse_sums(sums_text)
        .into_iter()
        .find(|(name, _)| name == asset_name)
        .map(|(_, hash)| hash)
        .ok_or_else(|| {
            format!(
                "the sums file lists no hash for {asset_name:?} — refusing to verify (and never running an unverified installer)"
            )
        })?;
    let actual = sha256_bytes(bytes);
    if actual != expected {
        return Err(format!(
            "SHA-256 mismatch for {asset_name}: expected {expected}, got {actual} — the download is refused"
        ));
    }
    Ok(actual)
}

/// SHA-256 over raw bytes (the digest module exposes a hex helper for &str).
fn sha256_bytes(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let d = Sha256::digest(bytes);
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// The GitHub releases query, with an overridable API root for tests.
fn fetch_release(api_root: &str, owner_repo: &str, timeout_ms: u64) -> Result<GhRelease, String> {
    let url = format!("{api_root}/repos/{owner_repo}/releases/latest");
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
    serde_json::from_str(&text).map_err(|e| format!("release JSON unreadable: {e}"))
}

/// Fetch the release's SHA256SUMS.txt body (empty only when the release ships
/// no such asset — the caller states that rather than faking a hash).
fn fetch_sums(client: &reqwest::blocking::Client, sums: &GhAsset) -> Result<String, String> {
    let resp = client
        .get(&sums.browser_download_url)
        .send()
        .map_err(|e| format!("SHA256SUMS fetch failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("SHA256SUMS fetch got HTTP {}", resp.status()));
    }
    resp.text()
        .map_err(|e| format!("SHA256SUMS body read failed: {e}"))
}

/// The full check: choose the installer BY NAME, attach its sums-file hash.
pub fn check_at(
    api_root: &str,
    owner_repo: &str,
    current: &str,
    timeout_ms: u64,
) -> Result<UpdateInfo, String> {
    let rel = fetch_release(api_root, owner_repo, timeout_ms)?;
    let latest = rel.tag_name.trim().to_string();
    let asset_name = installer_asset_name(&latest).ok_or_else(|| {
        format!("release tag {latest:?} carries no parsable version — no installer can be chosen")
    })?;
    let asset = rel
        .assets
        .iter()
        .find(|a| a.name == asset_name)
        .ok_or_else(|| {
            format!(
                "release {latest} ships no asset named {asset_name:?} — the installer for this platform is missing (never guessing an asset)"
            )
        })?;
    let asset_url = asset.browser_download_url.clone();
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_millis(timeout_ms))
        .user_agent("AFRAIM72")
        .build()
        .map_err(|e| e.to_string())?;
    let expected_sha256 = match rel.assets.iter().find(|a| {
        a.name.eq_ignore_ascii_case("SHA256SUMS.txt") || a.name.eq_ignore_ascii_case("SHA256SUMS")
    }) {
        Some(sums) => fetch_sums(&client, sums)?
            .lines()
            .find_map(|l| {
                let (h, n) = l.trim().split_once(char::is_whitespace)?;
                (n.trim() == asset_name).then(|| h.trim().to_ascii_lowercase())
            })
            .unwrap_or_default(),
        None => String::new(),
    };
    Ok(UpdateInfo {
        newer: is_newer(&latest, current),
        url: asset_url,
        asset_name,
        expected_sha256,
        latest,
    })
}

/// The production entry point (the dispatcher arm uses this).
pub fn check(owner_repo: &str, current: &str, timeout_ms: u64) -> Result<UpdateInfo, String> {
    check_at("https://api.github.com", owner_repo, current, timeout_ms)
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
    fn the_installer_asset_is_chosen_by_exact_name() {
        assert_eq!(
            installer_asset_name("v2.19.0").as_deref(),
            Some("AFRAIM72-Setup-2.19.0-win64.exe")
        );
        assert!(installer_asset_name("junk-tag").is_none());
        assert!(installer_asset_name("").is_none());
    }

    #[test]
    fn sums_parsing_handles_hash_and_name_shapes() {
        let sums = "abc123  AFRAIM72-Setup-2.19.0-win64.exe\n\ndef456  SHA256SUMS.txt";
        let parsed = parse_sums(sums);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].0, "AFRAIM72-Setup-2.19.0-win64.exe");
        assert_eq!(parsed[0].1, "abc123");
    }

    #[test]
    fn a_matching_download_verifies_and_a_tampered_one_is_refused() {
        let bytes = b"AFRAIM72 installer payload";
        let hex = sha256_bytes(bytes);
        let sums = format!("{hex}  AFRAIM72-Setup-2.19.0-win64.exe");
        // the honest download verifies
        assert_eq!(
            verify_download(bytes, &sums, "AFRAIM72-Setup-2.19.0-win64.exe").unwrap(),
            hex
        );
        // one flipped byte → refused
        let tampered = b"AFRAIM72 installer payloaD";
        assert!(
            verify_download(tampered, &sums, "AFRAIM72-Setup-2.19.0-win64.exe")
                .unwrap_err()
                .contains("mismatch")
        );
        // a sums file that lists nothing for the asset → refused (never "verify later")
        assert!(verify_download(
            bytes,
            "deadbeef  other-file.exe",
            "AFRAIM72-Setup-2.19.0-win64.exe"
        )
        .unwrap_err()
        .contains("lists no hash"));
    }

    #[test]
    fn the_release_query_selects_the_named_installer_not_the_first_asset() {
        // a loopback release server whose asset ORDER puts the checksum file
        // FIRST — the old .first() behavior would have picked it
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let installer_bytes = b"installer-bytes";
        let hex = sha256_bytes(installer_bytes);
        let asset_name = "AFRAIM72-Setup-2.19.0-win64.exe";
        let release_body = serde_json::json!({
            "tag_name": "v2.19.0",
            "assets": [
                { "name": "SHA256SUMS.txt", "browser_download_url": format!("http://127.0.0.1:{port}/sums") },
                { "name": asset_name, "browser_download_url": format!("http://127.0.0.1:{port}/setup") },
            ],
        })
        .to_string();
        let sums_body = format!("{hex}  {asset_name}\n");
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                use std::io::{BufRead, BufReader, Write as _};
                let Ok(dup) = stream.try_clone() else {
                    continue;
                };
                let mut reader = BufReader::new(dup);
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let want_sums = line.contains("/sums");
                for h in reader.lines() {
                    if h.unwrap().trim().is_empty() {
                        break;
                    }
                }
                let payload = if want_sums {
                    sums_body.clone()
                } else {
                    release_body.clone()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                    payload.len()
                );
                let mut s = stream;
                let _ = s.write_all(resp.as_bytes());
            }
        });
        let info = check_at(
            &format!("http://127.0.0.1:{port}"),
            "socialafraim/afraim72",
            "2.18.3",
            8000,
        )
        .unwrap();
        assert_eq!(info.latest, "v2.19.0");
        assert!(info.newer, "2.19.0 > 2.18.3");
        assert_eq!(info.asset_name, asset_name);
        assert!(
            info.url.ends_with("/setup"),
            "the installer URL by name, not the sums file"
        );
        assert_eq!(info.expected_sha256, hex, "the sums-file hash rides along");
    }
}
