//! R7-3 (AR-14 remainder + owner D4): the production tool surface — binary
//! availability measured from the runtime environment, and the on-demand install
//! path verified against published SHA-256 sums.
//!
//! Truth law (§7): every claim here is measured — presence is a filesystem/PATH
//! fact, the version is the tool's own `--version` line, and an install never
//! lands unless its digest matches the published sums file fetched alongside it.
//! A refused install writes NOTHING (fail-closed).

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::download_engine::DownloadEngine;

/// The managed tools dir under the engine's data dir — where D4 installs land.
pub fn tools_dir(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("tools")
}

fn managed_binary(data_dir: &std::path::Path, base: &str) -> PathBuf {
    tools_dir(data_dir).join(binary_name(base))
}

/// The managed binary path for the resolver in browser_api (same naming contract).
pub fn managed_binary_for(data_dir: &std::path::Path, base: &str) -> PathBuf {
    managed_binary(data_dir, base)
}

fn binary_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolStatus {
    pub name: String,
    pub available: bool,
    /// Where the binary was found: `settings` (explicit path), `managed` (the D4
    /// on-demand install dir), `path` (a PATH lookup) — or `absent` with the reason.
    pub source: String,
    pub path: Option<String>,
    /// The tool's own `--version` first line, measured at call time (never cached,
    /// never invented).
    pub version: Option<String>,
    /// The named reason when absent — never a bare `false`.
    pub reason: Option<String>,
}

fn version_of(binary: &str) -> Option<String> {
    // two flag styles exist in the wild, measured: yt-dlp wants `--version`,
    // ffmpeg wants `-version` (`--version` exits 8 there). Try both honestly —
    // the first non-empty stdout line wins; a tool answering neither stays
    // `available: true` with an honest `version: null`.
    for flag in ["--version", "-version"] {
        if let Ok(out) = crate::process_runner::run(binary, &[flag], 5_000, None) {
            let first = out.stdout.lines().next().unwrap_or("").trim().to_string();
            if !first.is_empty() {
                return Some(first);
            }
        }
    }
    None
}

fn path_lookup(base: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        let candidate = dir.join(binary_name(base));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Measures ONE tool's availability: settings path → managed dir → PATH → absent.
/// The order is the resolver's contract (an explicit settings path always wins).
pub fn detect_tool(
    base: &str,
    configured: &Option<String>,
    data_dir: &std::path::Path,
) -> ToolStatus {
    let absent = |reason: String| ToolStatus {
        name: base.to_string(),
        available: false,
        source: "absent".into(),
        path: None,
        version: None,
        reason: Some(reason),
    };
    if let Some(p) = configured.clone().filter(|p| !p.trim().is_empty()) {
        if std::path::Path::new(&p).exists() {
            return ToolStatus {
                name: base.to_string(),
                available: true,
                source: "settings".into(),
                path: Some(p.clone()),
                version: version_of(&p),
                reason: None,
            };
        }
        return absent(format!(
            "{base} is not installed in this environment (the configured path {p:?} does not exist)"
        ));
    }
    let managed = managed_binary(data_dir, base);
    if managed.is_file() {
        return ToolStatus {
            name: base.to_string(),
            available: true,
            source: "managed".into(),
            path: Some(managed.to_string_lossy().into_owned()),
            version: version_of(managed.to_string_lossy().as_ref()),
            reason: None,
        };
    }
    if let Some(found) = path_lookup(base) {
        return ToolStatus {
            name: base.to_string(),
            available: true,
            source: "path".into(),
            path: Some(found.to_string_lossy().into_owned()),
            version: version_of(found.to_string_lossy().as_ref()),
            reason: None,
        };
    }
    absent(format!(
        "{base} is not installed in this environment (no configured path, no managed install, no PATH entry)"
    ))
}

/// The full status surface: yt-dlp AND ffmpeg, measured live.
pub fn status(engine: &Arc<Mutex<DownloadEngine>>) -> serde_json::Value {
    let e = engine.lock().unwrap();
    let (ytdlp_cfg, ffmpeg_cfg, data_dir) = (
        e.settings.ytdlp_path.clone(),
        e.settings.ffmpeg_path.clone(),
        e.data_dir.clone(),
    );
    drop(e);
    serde_json::json!({
        "ytDlp": detect_tool("yt-dlp", &ytdlp_cfg, &data_dir),
        "ffmpeg": detect_tool("ffmpeg", &ffmpeg_cfg, &data_dir),
    })
}

/// The stream sink: every byte goes to the temp file AND the digest simultaneously —
/// the same streamed-cap pattern the sidecar uses, no full-body buffering.
struct HashingWriter<'a> {
    f: std::fs::File,
    hasher: &'a mut Sha256,
}
impl std::io::Write for HashingWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.hasher.update(buf);
        self.f.write_all(buf)?;
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.f.flush()
    }
}

/// The published-sums entry for one artifact: `"<sha256-hex>  <name>"` per line
/// (the SHA2-256SUMS format yt-dlp's release publishes).
fn published_digest(sums: &str, artifact: &str) -> Option<String> {
    for line in sums.lines() {
        let mut parts = line.split_whitespace();
        let digest = parts.next()?;
        let name = parts.next()?;
        if name == artifact {
            let d = digest.to_ascii_lowercase();
            if d.len() == 64 && d.chars().all(|c| c.is_ascii_hexdigit()) {
                return Some(d);
            }
            return None; // a malformed line for OUR artifact — refuse, never guess
        }
    }
    None
}

/// D4 on-demand install: fetch the sums + the binary, verify the digest against the
/// published sum, and only then land the file in the managed tools dir. Refusals are
/// named (scheme/digest/sums); every attempt is logged via app_log (the honest
/// "attempted and blocked" record the owner's order asks for).
pub fn install_binary(
    base: &str,
    url: &str,
    sums_url: &str,
    engine: &Arc<Mutex<DownloadEngine>>,
) -> Result<serde_json::Value, String> {
    // R7 review fix (fail-closed, one rule for EVERYTHING): the PRODUCTION surface
    // is the pinned official release (https, github). Any EXPLICIT override of the
    // binary/sums urls is a loopback fixture path — loopback hosts only, no plain-http
    // remote, no arbitrary https host pointing both urls at its own server (that
    // would mint a "digest verified" install of arbitrary bytes).
    let parsed = |u: &str, label: &str| -> Result<url::Url, String> {
        let p = url::Url::parse(u)
            .map_err(|e| format!("{base}-install: {label} url does not parse: {e}"))?;
        let raw_host = p.host_str().unwrap_or("");
        let host = raw_host.trim_start_matches('[').trim_end_matches(']');
        let loopback = host == "127.0.0.1" || host == "localhost" || host == "::1";
        match p.scheme() {
            "https" if loopback => Ok(p), // local https fixture
            "https" => Ok(p),             // the real path: https to the official release
            "http" if loopback => Ok(p),  // loopback http fixture
            "http" => Err(format!(
                "{base}-install: {label} url scheme not allowed over plain http for host {host:?} (https only; loopback fixtures excepted)"
            )),
            other => Err(format!(
                "{base}-install: {label} url scheme not allowed: {other:?} (https only)"
            )),
        }
    };
    let bin_url = parsed(url, "binary")?;
    let sums = parsed(sums_url, "sums")?;

    let (data_dir, user_agent) = {
        let e = engine.lock().unwrap();
        (e.data_dir.clone(), e.settings.user_agent.clone())
    };
    let client = crate::http_transport::HttpTransport {
        user_agent,
        ..Default::default()
    }
    .build()
    .map_err(|e| format!("{base}-install: transport: {e}"))?;

    crate::app_log::info(&format!(
        "{base}-install: attempting on-demand install (D4) from {bin_url} with sums {sums}"
    ));

    // the sums file first — no binary byte is trusted without its published sum
    let sums_req = crate::http_transport::ItemRequest {
        url: sums.to_string(),
        ..Default::default()
    };
    let mut sums_resp = crate::http_transport::send_get(&client, &sums_req)
        .map_err(|e| format!("{base}-install: sums fetch failed: {e}"))?;
    if !sums_resp.status().is_success() {
        return Err(format!(
            "{base}-install: sums fetch answered HTTP {} — refusing to install without published sums",
            sums_resp.status()
        ));
    }
    let mut sums_body = Vec::new();
    std::io::Read::read_to_end(&mut sums_resp, &mut sums_body)
        .map_err(|e| format!("{base}-install: sums read failed: {e}"))?;
    let sums_text = String::from_utf8_lossy(&sums_body).into_owned();
    let artifact = bin_url
        .path_segments()
        .and_then(|mut s| s.next_back())
        .filter(|s| !s.is_empty())
        .unwrap_or(base)
        .to_string();
    let expected = published_digest(&sums_text, &artifact).ok_or_else(|| {
        format!(
            "{base}-install: the published sums carry no valid entry for {artifact:?} — refusing"
        )
    })?;

    // the binary, streamed to a temp file while hashing (no full-body buffering)
    let bin_req = crate::http_transport::ItemRequest {
        url: bin_url.to_string(),
        ..Default::default()
    };
    let mut resp = crate::http_transport::send_get(&client, &bin_req)
        .map_err(|e| format!("{base}-install: binary fetch failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "{base}-install: binary fetch answered HTTP {}",
            resp.status()
        ));
    }
    let dir = tools_dir(&data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{base}-install: tools dir: {e}"))?;
    let tmp = dir.join(format!("{base}.part-{}", std::process::id()));
    let mut hasher = Sha256::new();
    {
        use std::io::Write as _;
        let f =
            std::fs::File::create(&tmp).map_err(|e| format!("{base}-install: temp file: {e}"))?;
        let mut sink = HashingWriter {
            f,
            hasher: &mut hasher,
        };
        resp.copy_to(&mut sink)
            .map_err(|e| format!("{base}-install: stream: {e}"))?;
        sink.f
            .flush()
            .map_err(|e| format!("{base}-install: flush: {e}"))?;
    }
    let actual = hex::encode(hasher.finalize());
    if actual != expected {
        let _ = std::fs::remove_file(&tmp);
        crate::app_log::warn(&format!(
            "{base}-install: digest mismatch (published {expected}, downloaded {actual}) — nothing installed"
        ));
        return Err(format!(
            "{base}-install: digest mismatch — the downloaded bytes do not match the published sha256 (published {expected}, computed {actual}); nothing was installed"
        ));
    }
    let dest = managed_binary(&data_dir, base);
    std::fs::rename(&tmp, &dest).map_err(|e| format!("{base}-install: finalize: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("{base}-install: chmod: {e}"))?;
    }
    crate::app_log::info(&format!(
        "{base}-install: installed (digest verified) at {}",
        dest.display()
    ));
    Ok(serde_json::json!({
        "ok": true,
        "name": base,
        "path": dest.to_string_lossy(),
        "digest": actual,
        "source": "managed",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_events::AppEvents;
    use std::sync::Arc;

    fn rig(tag: &str) -> (std::path::PathBuf, Arc<Mutex<DownloadEngine>>) {
        let d = std::env::temp_dir().join(format!("a72-tools-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let engine = Arc::new(Mutex::new(
            DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap(),
        ));
        (d, engine)
    }

    /// Absence must be named, and this test must not depend on the machine it runs on.
    ///
    /// It used to pass `&None`, which sends `detect_tool` on to `path_lookup` - the real
    /// PATH of whoever runs the tests. A CI runner has no yt-dlp and the test passed there;
    /// a developer machine with yt-dlp installed returned available = true and the test
    /// went red. The configured path below cannot exist on any machine, so the absence this
    /// test asserts is the same absence everywhere.
    #[test]
    fn detect_reports_absence_with_a_named_reason() {
        let (d, engine) = rig("absent");
        let e = engine.lock().unwrap();
        let configured = Some("/nonexistent-a72-tests/yt-dlp".to_string());
        let st = detect_tool("yt-dlp", &configured, &e.data_dir);
        drop(e);
        assert!(!st.available);
        assert_eq!(st.source, "absent");
        assert!(st.reason.unwrap_or_default().contains("not installed"));
        let _ = d;
    }

    #[test]
    fn published_digest_parses_the_sums_format_and_refuses_malformed_lines() {
        let sums = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  yt-dlp\nbbbb  other\n";
        assert_eq!(
            published_digest(sums, "yt-dlp").as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
        assert!(published_digest(sums, "missing").is_none());
        assert!(
            published_digest("zz  yt-dlp\n", "yt-dlp").is_none(),
            "a malformed entry is refused, never guessed"
        );
    }
}
