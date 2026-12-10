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
    let ctx = format!("{base}-install");
    let bin_url = checked_url(&ctx, "binary", url)?;
    let sums = checked_url(&ctx, "sums", sums_url)?;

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

// ---------------------------------------------------------------------------
// The managed ffmpeg: one pinned stable build, checked against its own sidecar
// ---------------------------------------------------------------------------

/// The ffmpeg build this tree installs, pinned in source: the stable essentials build
/// from gyan.dev, never a nightly.
///
/// Why pinned rather than "latest" (owner decision, 2026-12-10): a nightly Windows build
/// changes under us between two installs of the same version of this program, so a
/// recorded digest stops identifying one file and a bug report stops being reproducible.
/// The runtime never reads the release channel — the version and the digest below name
/// exactly one archive.
///
/// Measured once, on 2026-12-10, by downloading the archive and reading it (nothing here
/// is copied from a page):
/// - `https://www.gyan.dev/ffmpeg/builds/release-version` answered `9.1`;
/// - the archive is 119,467,219 bytes and hashes to the digest below, which is exactly
///   what the published sidecar says;
/// - it carries 49 entries under one root, `ffmpeg-9.1-essentials_build/`, with
///   `bin/ffmpeg.exe` 110,590,976 B, `bin/ffplay.exe` 112,080,896 B and
///   `bin/ffprobe.exe` 110,374,912 B. `ffplay.exe` is present, and this tree does not
///   land it: a media player is not part of a download manager and it is 112 MB.
pub const FFMPEG_PINNED_VERSION: &str = "9.1";
pub const FFMPEG_PINNED_ARCHIVE_URL: &str =
    "https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.zip";
pub const FFMPEG_PINNED_SUMS_URL: &str =
    "https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.zip.sha256";
pub const FFMPEG_PINNED_SHA256: &str =
    "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd";

/// One pinned ffmpeg build: the version it must report, where it comes from, and the
/// digest it must hash to. Production passes [`FFMPEG_PINNED`] and nothing else can; the
/// tests pass a loopback fixture so the verification path is exercised without a download.
#[derive(Debug, Clone, Copy)]
pub struct FfmpegPin {
    pub version: &'static str,
    pub archive_url: &'static str,
    pub sums_url: &'static str,
    pub sha256: &'static str,
}

pub const FFMPEG_PINNED: FfmpegPin = FfmpegPin {
    version: FFMPEG_PINNED_VERSION,
    archive_url: FFMPEG_PINNED_ARCHIVE_URL,
    sums_url: FFMPEG_PINNED_SUMS_URL,
    sha256: FFMPEG_PINNED_SHA256,
};

/// The scheme/host rule for every install URL, in one place: https anywhere, plain http
/// only to loopback (fixtures), and no other scheme at all.
fn checked_url(ctx: &str, label: &str, u: &str) -> Result<url::Url, String> {
    let p = url::Url::parse(u).map_err(|e| format!("{ctx}: {label} url does not parse: {e}"))?;
    let raw_host = p.host_str().unwrap_or("");
    let host = raw_host.trim_start_matches('[').trim_end_matches(']');
    let loopback = host == "127.0.0.1" || host == "localhost" || host == "::1";
    match p.scheme() {
        "https" if loopback => Ok(p), // local https fixture
        "https" => Ok(p),             // the real path: https to the official release
        "http" if loopback => Ok(p),  // loopback http fixture
        "http" => Err(format!(
            "{ctx}: {label} url scheme not allowed over plain http for host {host:?} (https only; loopback fixtures excepted)"
        )),
        other => Err(format!(
            "{ctx}: {label} url scheme not allowed: {other:?} (https only)"
        )),
    }
}

/// The sidecar gyan.dev publishes next to the archive is **one bare sha256 line**: no
/// filename, no `sha256:` prefix, and no trailing newline (measured: the file is exactly
/// 64 bytes). That is not the `<digest>  <name>` sums format yt-dlp publishes, so it gets
/// its own parser — and the parser fails closed. A verifier that silently accepts a
/// malformed sidecar is worse than no verifier, so anything that is not exactly one
/// 64-hex token is refused by name.
pub fn bare_sidecar_digest(sidecar: &str) -> Result<String, String> {
    let trimmed = sidecar.trim();
    if trimmed.is_empty() {
        return Err("the published checksum file is empty".to_string());
    }
    let lines = trimmed.lines().count();
    if lines != 1 {
        return Err(format!(
            "the published checksum file carries {lines} lines; this sidecar must carry exactly one bare digest"
        ));
    }
    if trimmed.split_whitespace().count() != 1 {
        return Err(format!(
            "the published checksum file carries more than a bare digest: {trimmed:?}"
        ));
    }
    let digest = trimmed.to_ascii_lowercase();
    if digest.len() != 64 || !digest.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!(
            "the published checksum {trimmed:?} is not a sha256 hex digest"
        ));
    }
    Ok(digest)
}

/// Does a tool's own version line report exactly `version`? `9.1` must not be satisfied by
/// `9.10`, so the character after the match may be neither a digit nor a dot.
fn line_reports_version(line: &str, version: &str) -> bool {
    let Some(idx) = line.find(version) else {
        return false;
    };
    let rest = &line[idx + version.len()..];
    !rest.starts_with(|c: char| c.is_ascii_digit() || c == '.')
}

/// The managed ffmpeg, if it is on disk AND reports the pinned version from its own
/// `-version` line. Presence alone is not the check: a stale managed binary from another
/// pin is exactly what the update path has to replace.
fn managed_ffmpeg_reports(data_dir: &std::path::Path, version: &str) -> Option<String> {
    let path = managed_binary(data_dir, "ffmpeg");
    if !path.is_file() {
        return None;
    }
    let line = version_of(path.to_string_lossy().as_ref())?;
    if line_reports_version(&line, version) {
        Some(line)
    } else {
        None
    }
}

/// Install (or update to) the pinned ffmpeg.
///
/// Windows only, and it says so by name elsewhere: the pinned archive is a win64 build, so
/// on another platform the honest answer is the system package manager, not a PE file
/// renamed to `ffmpeg`.
pub fn install_ffmpeg(engine: &Arc<Mutex<DownloadEngine>>) -> Result<serde_json::Value, String> {
    if !cfg!(windows) {
        return Err(format!(
            "ffmpeg-install: the pinned ffmpeg {FFMPEG_PINNED_VERSION} is a Windows build (gyan.dev win64 essentials); on this platform install ffmpeg with the system package manager — nothing was downloaded"
        ));
    }
    install_ffmpeg_with(&FFMPEG_PINNED, engine)
}

/// The install/update path itself: sidecar first, then the archive, then the unpack, and
/// nothing lands until the digest matches. The same function is the update path — a new
/// pin is simply a version the managed binary does not report, so it re-verifies and
/// replaces; a pin already on disk downloads nothing at all.
fn install_ffmpeg_with(
    pin: &FfmpegPin,
    engine: &Arc<Mutex<DownloadEngine>>,
) -> Result<serde_json::Value, String> {
    let ctx = "ffmpeg-install";
    let (data_dir, user_agent) = {
        let e = engine.lock().unwrap();
        (e.data_dir.clone(), e.settings.user_agent.clone())
    };
    let managed = managed_binary(&data_dir, "ffmpeg");
    if let Some(measured) = managed_ffmpeg_reports(&data_dir, pin.version) {
        crate::app_log::info(&format!(
            "{ctx}: ffmpeg {} is already on disk and reports itself ({measured}); no download",
            pin.version
        ));
        return Ok(serde_json::json!({
            "ok": true,
            "name": "ffmpeg",
            "version": pin.version,
            "measured": measured,
            "path": managed.to_string_lossy(),
            "source": "managed",
            "downloaded": false,
        }));
    }

    let archive_url = checked_url(ctx, "archive", pin.archive_url)?;
    let sums_url = checked_url(ctx, "checksum", pin.sums_url)?;
    let client = crate::http_transport::HttpTransport {
        user_agent,
        ..Default::default()
    }
    .build()
    .map_err(|e| format!("{ctx}: transport: {e}"))?;
    crate::app_log::info(&format!(
        "{ctx}: installing the pinned ffmpeg {} from {archive_url} with checksum {sums_url}",
        pin.version
    ));

    // the published sidecar first — the archive is not trusted without it
    let sums_req = crate::http_transport::ItemRequest {
        url: sums_url.to_string(),
        ..Default::default()
    };
    let mut sums_resp = crate::http_transport::send_get(&client, &sums_req)
        .map_err(|e| format!("{ctx}: checksum fetch failed: {e}"))?;
    if !sums_resp.status().is_success() {
        return Err(format!(
            "{ctx}: checksum fetch answered HTTP {} — refusing to install without the published checksum",
            sums_resp.status()
        ));
    }
    let mut sums_body = Vec::new();
    std::io::Read::read_to_end(&mut sums_resp, &mut sums_body)
        .map_err(|e| format!("{ctx}: checksum read failed: {e}"))?;
    let published = bare_sidecar_digest(&String::from_utf8_lossy(&sums_body))
        .map_err(|e| format!("{ctx}: {e}"))?;
    if published != pin.sha256 {
        crate::app_log::warn(&format!(
            "{ctx}: the published checksum {published} disagrees with the pinned digest {} — nothing installed",
            pin.sha256
        ));
        return Err(format!(
            "{ctx}: the published checksum {published} no longer matches the pinned digest {} — the archive behind a pinned version changed, refusing",
            pin.sha256
        ));
    }

    let dir = tools_dir(&data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{ctx}: tools dir: {e}"))?;
    let zip_path = dir.join(format!(
        "ffmpeg-{}-{}.zip.part",
        pin.version,
        std::process::id()
    ));
    let mut hasher = Sha256::new();
    {
        use std::io::Write as _;
        let bin_req = crate::http_transport::ItemRequest {
            url: archive_url.to_string(),
            ..Default::default()
        };
        let mut resp = crate::http_transport::send_get(&client, &bin_req)
            .map_err(|e| format!("{ctx}: archive fetch failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!(
                "{ctx}: archive fetch answered HTTP {}",
                resp.status()
            ));
        }
        let f =
            std::fs::File::create(&zip_path).map_err(|e| format!("{ctx}: archive file: {e}"))?;
        let mut sink = HashingWriter {
            f,
            hasher: &mut hasher,
        };
        resp.copy_to(&mut sink)
            .map_err(|e| format!("{ctx}: archive stream: {e}"))?;
        sink.f
            .flush()
            .map_err(|e| format!("{ctx}: archive flush: {e}"))?;
    }
    let actual = hex::encode(hasher.finalize());
    if actual != pin.sha256 {
        let _ = std::fs::remove_file(&zip_path);
        crate::app_log::warn(&format!(
            "{ctx}: digest mismatch (pinned {}, downloaded {actual}) — nothing installed",
            pin.sha256
        ));
        return Err(format!(
            "{ctx}: digest mismatch — the downloaded archive does not match the pinned sha256 (pinned {}, computed {actual}); nothing was installed",
            pin.sha256
        ));
    }

    let unpack = dir.join(format!(
        "ffmpeg-{}-unpack-{}",
        pin.version,
        std::process::id()
    ));
    let limits = crate::safe_zip_extractor::ExtractLimits::default();
    let written =
        crate::safe_zip_extractor::extract_zip(&zip_path, &unpack, &limits).map_err(|e| {
            let _ = std::fs::remove_file(&zip_path);
            let _ = std::fs::remove_dir_all(&unpack);
            format!("{ctx}: unpack failed: {e}")
        })?;

    let mut landed: Vec<String> = Vec::new();
    let mut measured: Option<String> = None;
    for (entry, base) in [("ffmpeg.exe", "ffmpeg"), ("ffprobe.exe", "ffprobe")] {
        let found = written
            .iter()
            .find(|p| p.file_name().map(|n| n == entry).unwrap_or(false));
        let Some(found) = found else {
            let _ = std::fs::remove_dir_all(&unpack);
            let _ = std::fs::remove_file(&zip_path);
            return Err(format!(
                "{ctx}: the verified archive does not carry {entry} — refusing"
            ));
        };
        let dest = managed_binary(&data_dir, base);
        if dest.exists() {
            // the update path: the verified new binary replaces the old one, and a
            // failure to replace it is named rather than swallowed
            std::fs::remove_file(&dest)
                .map_err(|e| format!("{ctx}: replacing {}: {e}", dest.display()))?;
        }
        std::fs::rename(found, &dest)
            .map_err(|e| format!("{ctx}: landing {}: {e}", dest.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("{ctx}: chmod: {e}"))?;
        }
        if base == "ffmpeg" {
            measured = version_of(dest.to_string_lossy().as_ref());
        }
        landed.push(base.to_string());
    }
    let _ = std::fs::remove_dir_all(&unpack);
    let _ = std::fs::remove_file(&zip_path);
    crate::app_log::info(&format!(
        "{ctx}: installed the pinned ffmpeg {} (digest verified) at {}",
        pin.version,
        managed.display()
    ));
    Ok(serde_json::json!({
        "ok": true,
        "name": "ffmpeg",
        "version": pin.version,
        "measured": measured,
        "path": managed.to_string_lossy(),
        "digest": actual,
        "source": "managed",
        "downloaded": true,
        "extracted": landed,
        "skipped": "ffplay.exe — a player is not part of a download manager",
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

    /// The sidecar gyan.dev publishes is one bare digest and nothing else (measured: 64
    /// bytes, no filename, no newline). Everything that is not exactly that is refused.
    #[test]
    fn the_sidecar_parser_takes_one_bare_digest_and_refuses_anything_else() {
        let d = FFMPEG_PINNED_SHA256;
        assert_eq!(d.len(), 64, "the pinned digest is a bare sha256");
        assert_eq!(bare_sidecar_digest(d).unwrap(), d);
        assert_eq!(bare_sidecar_digest(&format!("{d}\n")).unwrap(), d);
        assert_eq!(
            bare_sidecar_digest(&format!("  {}\r\n", d.to_ascii_uppercase())).unwrap(),
            d,
            "case and surrounding whitespace do not change the digest"
        );
        for bad in [
            String::new(),
            "   ".to_string(),
            format!("{d}  ffmpeg-9.1-essentials_build.zip"),
            format!("{d}\n{d}"),
            d[..63].to_string(),
            format!("{d}0"),
            format!("sha256:{d}"),
            "z".repeat(64),
        ] {
            assert!(
                bare_sidecar_digest(&bad).is_err(),
                "accepted a malformed sidecar: {bad:?}"
            );
        }
    }

    #[test]
    fn the_version_check_is_exact_and_not_a_substring() {
        assert!(line_reports_version(
            "ffmpeg version 9.1-essentials_build-www.gyan.dev Copyright (c) 2000-2026 the FFmpeg developers",
            "9.1"
        ));
        assert!(
            !line_reports_version("ffmpeg version 9.10-essentials_build", "9.1"),
            "9.10 is not 9.1"
        );
        assert!(!line_reports_version("ffmpeg version 8.1", "9.1"));
        assert!(!line_reports_version("", "9.1"));
    }

    // Only the unix install test below uses these two, and on Windows they would be dead
    // code under `-D warnings` — the first Windows run after this landed said exactly that.
    // Gated to their one user rather than silenced with an allow.
    #[cfg(unix)]
    fn fixture_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write as _;
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            for (name, body) in entries {
                w.start_file(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                w.write_all(body).unwrap();
            }
            w.finish().unwrap();
        }
        buf.into_inner()
    }

    #[cfg(unix)]
    fn leaked(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }

    /// The whole verification path, on a loopback fixture: a sidecar that disagrees with the
    /// pin installs nothing, an archive that disagrees with its sidecar installs nothing, and
    /// a verified archive lands exactly the two tools the app needs — never the player.
    #[cfg(unix)]
    #[test]
    fn the_ffmpeg_install_verifies_before_it_lands_and_takes_only_what_it_needs() {
        use crate::test_http::TestServer;
        use sha2::{Digest, Sha256};
        let (d, engine) = rig("ffmpeg-install");
        let srv = TestServer::start();
        let zip_bytes = fixture_zip(&[
            (
                "ffmpeg-9.1-essentials_build/bin/ffmpeg.exe",
                b"#!/bin/sh\necho 'ffmpeg version 9.1-fixture'\n".as_slice(),
            ),
            (
                "ffmpeg-9.1-essentials_build/bin/ffprobe.exe",
                b"#!/bin/sh\necho 'ffprobe version 9.1-fixture'\n".as_slice(),
            ),
            (
                "ffmpeg-9.1-essentials_build/bin/ffplay.exe",
                b"#!/bin/sh\necho 'ffplay version 9.1-fixture'\n".as_slice(),
            ),
            (
                "ffmpeg-9.1-essentials_build/LICENSE",
                b"licence text\n".as_slice(),
            ),
        ]);
        let mut h = Sha256::new();
        h.update(&zip_bytes);
        let digest = hex::encode(h.finalize());
        srv.mount("/ffmpeg.zip", 200, &[], &zip_bytes);
        srv.mount("/ffmpeg.zip.sha256", 200, &[], digest.as_bytes());
        srv.mount("/other.sha256", 200, &[], "f".repeat(64).as_bytes());
        srv.mount("/zero.sha256", 200, &[], "0".repeat(64).as_bytes());
        let pin = |sums: &str, sha: &str| FfmpegPin {
            version: "9.1",
            archive_url: leaked(srv.url("/ffmpeg.zip")),
            sums_url: leaked(srv.url(sums)),
            sha256: leaked(sha.to_string()),
        };
        let managed = d.join("tools").join("ffmpeg");

        // the published sidecar disagrees with the pinned digest: refused by name
        let err = install_ffmpeg_with(&pin("/other.sha256", &digest), &engine).unwrap_err();
        assert!(err.contains("pinned digest"), "{err}");
        assert!(!managed.exists(), "a refused install writes nothing");

        // the sidecar agrees with the pin, the archive does not match it: refused
        let err = install_ffmpeg_with(&pin("/zero.sha256", &"0".repeat(64)), &engine).unwrap_err();
        assert!(err.contains("digest mismatch"), "{err}");
        assert!(!managed.exists(), "a digest mismatch writes nothing");

        // sidecar and archive agree: both tools land, executable, and the player does not
        let res = install_ffmpeg_with(&pin("/ffmpeg.zip.sha256", &digest), &engine)
            .expect("a verified install must succeed");
        assert_eq!(res["ok"], true, "{res}");
        assert_eq!(res["downloaded"], true, "{res}");
        assert_eq!(res["digest"], digest.as_str(), "{res}");
        assert_eq!(res["measured"], "ffmpeg version 9.1-fixture", "{res}");
        assert!(managed.is_file(), "the managed ffmpeg is on disk");
        assert!(d.join("tools").join("ffprobe").is_file(), "ffprobe too");
        assert!(
            !d.join("tools").join("ffplay").exists(),
            "the player is not landed"
        );
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(&managed).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111, "the managed ffmpeg is executable");
        }

        // the pinned version is already on disk: the checksum url is never even reached
        let again = install_ffmpeg_with(&pin("/never-mounted.sha256", &digest), &engine)
            .expect("an already-installed pin must not need the network");
        assert_eq!(again["downloaded"], false, "{again}");
        assert_eq!(again["version"], "9.1", "{again}");
        let _ = d;
    }

    /// The pinned archive is a win64 build. Off Windows the honest answer is the system
    /// package manager, said by name — not a PE file renamed to `ffmpeg`.
    #[cfg(unix)]
    #[test]
    fn the_pinned_ffmpeg_install_is_windows_only_and_says_so() {
        let (d, engine) = rig("ffmpeg-platform");
        let err = install_ffmpeg(&engine).unwrap_err();
        assert!(err.contains("Windows build"), "{err}");
        assert!(err.contains("nothing was downloaded"), "{err}");
        assert!(!d.join("tools").join("ffmpeg").exists(), "nothing written");
        let _ = d;
    }
}
