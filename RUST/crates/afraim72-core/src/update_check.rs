//! Ported from UpdateCheck.cs — real version comparison + official-source release query.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateInfo {
    pub latest: String,
    pub url: String,
    pub newer: bool,
    /// The published SHA256SUMS.txt asset, when the release carries one. The installer is
    /// only trusted after its digest matches a line in this file (v2.18.4, audit item 11).
    #[serde(default)]
    pub sums_url: String,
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

/// Download the installer and refuse it unless its SHA-256 matches the published
/// SHA256SUMS.txt. The installer is NOT launched here: running an elevated installer is
/// the owner's click, and a download path that launches things by itself is exactly the
/// class of behaviour this audit is about.
pub fn download_verified(
    installer_url: &str,
    sums_url: &str,
    dir: &std::path::Path,
    timeout_ms: u64,
) -> Result<(std::path::PathBuf, String), String> {
    if installer_url.trim().is_empty() {
        return Err("the release carries no installer asset".into());
    }
    if sums_url.trim().is_empty() {
        return Err(
            "the release carries no SHA256SUMS.txt — refusing an unverifiable download".into(),
        );
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_millis(timeout_ms))
        .user_agent("AFRAIM72")
        .build()
        .map_err(|e| e.to_string())?;
    let sums = client
        .get(sums_url)
        .send()
        .map_err(|e| format!("checksum list download failed: {e}"))?;
    if !sums.status().is_success() {
        return Err(format!("checksum list got HTTP {}", sums.status()));
    }
    let sums_text = sums
        .text()
        .map_err(|e| format!("checksum list read failed: {e}"))?;
    let file_name = installer_url
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("AFRAIM72-Setup.exe")
        .to_string();
    let want = digest_for(&sums_text, &file_name)
        .ok_or_else(|| format!("SHA256SUMS.txt carries no line for {file_name}"))?;
    let resp = client
        .get(installer_url)
        .send()
        .map_err(|e| format!("installer download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("installer got HTTP {}", resp.status()));
    }
    let bytes = resp
        .bytes()
        .map_err(|e| format!("installer read failed: {e}"))?;
    if bytes.is_empty() {
        return Err("installer download was empty".into());
    }
    std::fs::create_dir_all(crate::paths::for_io(dir))
        .map_err(|e| format!("create {}: {e}", dir.display()))?;
    let out = dir.join(&file_name);
    crate::durable::write_atomic(&out, &bytes)?;
    let got = verify_sha256(&out, &want)?;
    Ok((out, got))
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

/// The installer asset for a version: `AFRAIM72-Setup-<v>-win64.exe`. Picking
/// `assets.first()` (the old behaviour) could hand the user SHA256SUMS.txt or the
/// portable zip and call it the update.
fn pick_installer<'a>(assets: &'a [GhAsset], version: &str) -> Option<&'a GhAsset> {
    let v = version.trim().trim_start_matches('v');
    let exact = format!("AFRAIM72-Setup-{v}-win64.exe");
    assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(&exact))
        .or_else(|| {
            assets.iter().find(|a| {
                a.name.to_ascii_lowercase().contains("setup")
                    && a.name.to_ascii_lowercase().ends_with(".exe")
            })
        })
}

fn pick_sums(assets: &[GhAsset]) -> Option<&GhAsset> {
    assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
}

/// Compare a file's SHA-256 with a published hex digest (case-insensitive).
pub fn verify_sha256(path: &std::path::Path, expected_hex: &str) -> Result<String, String> {
    use sha2::{Digest as _, Sha256};
    let bytes = std::fs::read(crate::paths::for_io(path))
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let mut h = Sha256::new();
    h.update(&bytes);
    let got = h
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let want = expected_hex.trim().to_ascii_lowercase();
    if want.len() != 64 || !want.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("published digest {expected_hex:?} is not a sha256"));
    }
    if got != want {
        return Err(format!(
            "checksum mismatch: downloaded {got}, published {want}"
        ));
    }
    Ok(got)
}

/// The digest a SHA256SUMS.txt line list carries for `file_name` (`<hex>  <name>`).
pub fn digest_for(sums_text: &str, file_name: &str) -> Option<String> {
    for line in sums_text.lines() {
        let mut it = line.split_whitespace();
        let (Some(hex), Some(name)) = (it.next(), it.next()) else {
            continue;
        };
        let name = name.trim_start_matches('*');
        if name.eq_ignore_ascii_case(file_name) {
            return Some(hex.to_string());
        }
    }
    None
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
    let url = pick_installer(&rel.assets, &latest)
        .map(|a| a.browser_download_url.clone())
        .unwrap_or_default();
    let sums_url = pick_sums(&rel.assets)
        .map(|a| a.browser_download_url.clone())
        .unwrap_or_default();
    Ok(UpdateInfo {
        newer: is_newer(&latest, current),
        latest,
        url,
        sums_url,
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

    fn asset(name: &str) -> GhAsset {
        GhAsset {
            name: name.into(),
            browser_download_url: format!("https://example.test/{name}"),
        }
    }

    #[test]
    fn the_installer_asset_is_chosen_by_name_not_by_position() {
        let assets = vec![
            asset("SHA256SUMS.txt"),
            asset("AFRAIM72-portable-2.18.4-win64.zip"),
            asset("AFRAIM72-Setup-2.18.4-win64.exe"),
        ];
        let picked = pick_installer(&assets, "v2.18.4").expect("installer");
        assert_eq!(picked.name, "AFRAIM72-Setup-2.18.4-win64.exe");
        assert_eq!(
            pick_sums(&assets).map(|a| a.name.as_str()),
            Some("SHA256SUMS.txt")
        );
        // a release without the exact name still finds a Setup exe
        let other = vec![asset("AFRAIM72-Setup-9.9.9-win64.exe")];
        assert_eq!(
            pick_installer(&other, "v1.0.0").map(|a| a.name.as_str()),
            Some("AFRAIM72-Setup-9.9.9-win64.exe")
        );
        // and a release with neither is an honest None, not a wrong file
        assert!(pick_installer(&[asset("readme.txt")], "v1.0.0").is_none());
    }

    #[test]
    fn the_digest_line_is_found_for_the_exact_file() {
        let sums =
            "aaaa  AFRAIM72-Setup-2.18.4-win64.exe\nbbbb  AFRAIM72-portable-2.18.4-win64.zip\n";
        assert_eq!(
            digest_for(sums, "AFRAIM72-portable-2.18.4-win64.zip").as_deref(),
            Some("bbbb")
        );
        assert!(digest_for(sums, "other.exe").is_none());
        // a binary-mode star prefix is accepted
        assert_eq!(
            digest_for("cccc *file.exe\n", "file.exe").as_deref(),
            Some("cccc")
        );
    }

    #[test]
    fn a_checksum_mismatch_is_refused_and_a_match_is_returned() {
        let d = std::env::temp_dir().join(format!("a72-upd-{}", std::process::id() as u64 * 17));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("setup.exe");
        std::fs::write(&f, b"payload").unwrap();
        use sha2::{Digest as _, Sha256};
        let mut h = Sha256::new();
        h.update(b"payload");
        let good: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(verify_sha256(&f, &good).unwrap(), good);
        let bad = "0".repeat(64);
        let err = verify_sha256(&f, &bad).unwrap_err();
        assert!(err.contains("mismatch"), "{err}");
        let err2 = verify_sha256(&f, "not-a-digest").unwrap_err();
        assert!(err2.contains("not a sha256"), "{err2}");
        std::fs::remove_dir_all(d).ok();
    }
}
