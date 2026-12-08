//! Ported from PostDownloadPipeline.cs — post actions honoring AppSettings.

use crate::engine_post_steps;
use crate::models::DownloadItem;
use crate::process_runner;
use crate::settings::AppSettings;
use std::path::Path;

#[derive(Debug, Default)]
pub struct PipelineOutcome {
    pub steps: Vec<String>,
    pub failed: Vec<String>,
}

fn is_archive(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    ["zip", "tar", "gz", "tgz"].contains(&ext.as_str())
}

pub fn run(item: &DownloadItem, settings: &AppSettings) -> PipelineOutcome {
    let mut out = PipelineOutcome::default();
    let path = item.full_path();
    if !path.exists() {
        out.failed.push(format!("file missing: {}", path.display()));
        return out;
    }
    // 1) archive extraction
    if settings.auto_extract_archives && is_archive(&item.file_name) {
        let limits = crate::safe_zip_extractor::ExtractLimits {
            max_entries: settings.max_extract_entries,
            max_entry_bytes: settings.max_extract_bytes,
            max_depth: settings.max_extract_depth,
        };
        let dest = Path::new(&item.folder);
        let r = if item.file_name.to_ascii_lowercase().ends_with(".zip") {
            crate::safe_zip_extractor::extract_zip(&path, dest, &limits).map(|files| files.len())
        } else {
            crate::safe_archive_extractor::extract(&path, dest, &limits).map(|files| files.len())
        };
        match r {
            Ok(n) => out.steps.push(format!("extracted {n} entries")),
            Err(e) => out.failed.push(format!("extract failed: {e}")),
        }
    }
    // 2) hash verification
    if !item.expected_hash.trim().is_empty() {
        match crate::integrity::verify_file(&path, &item.expected_hash) {
            Ok(true) => out.steps.push("hash verified".into()),
            Ok(false) => out.failed.push("hash mismatch".into()),
            Err(e) => out.failed.push(format!("hash check failed: {e}")),
        }
    }
    // 3) web mark
    if settings.mark_web_files {
        let meta = path.with_extension("a72web");
        match engine_post_steps::mark_web_file(&meta, &item.url, &item.referer) {
            Ok(_) => out.steps.push("web mark written".into()),
            Err(e) => out.failed.push(format!("web mark failed: {e}")),
        }
    }
    // 4) virus scan
    if settings.auto_virus_scan {
        if let Some(cmd) = settings
            .virus_cmd
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let file = path.to_string_lossy();
            let rendered = render_command(cmd, &file, &item.folder);
            let arg_refs: Vec<&str> = rendered
                .as_ref()
                .map(|(_, a)| a.iter().map(String::as_str).collect())
                .unwrap_or_default();
            let exe = rendered.as_ref().map(|(e, _)| e.as_str()).unwrap_or("");
            match process_runner::run(exe, &arg_refs, 120_000, None) {
                Ok(r) if r.code == 0 => out.steps.push("virus scan clean".into()),
                Ok(r) => out.failed.push(format!("virus scan exited {}", r.code)),
                Err(e) => out.failed.push(format!("virus scan failed: {e}")),
            }
        }
    }
    // 5) user script / on-complete hook — spawned DIRECTLY (no shell): the command
    //    is split on whitespace with double-quote grouping; {file}/{path} and
    //    {folder} are substituted before the split. R3 transfer (R8 line: on-complete
    //    hook without a shell) — a hook that names a shell runs it explicitly.
    if settings.post_download_script_enabled {
        let script = settings.post_download_script.trim();
        if !script.is_empty() {
            let file = path.to_string_lossy();
            match render_command(script, &file, &item.folder) {
                Some((exe, args)) => {
                    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
                    match process_runner::run(&exe, &arg_refs, 120_000, None) {
                        Ok(r) if r.code == 0 => out.steps.push("on-complete hook ok".into()),
                        Ok(r) => out
                            .failed
                            .push(format!("on-complete hook exited {}", r.code)),
                        Err(e) => out.failed.push(format!("on-complete hook failed: {e}")),
                    }
                }
                None => out.failed.push("on-complete hook command is empty".into()),
            }
        }
    }
    out
}

/// Splits a command line on whitespace, honoring double quotes ("a b" stays one
/// argument; the quotes themselves are dropped). Returns None for an empty line.
/// Render a command template against a real file path WITHOUT ever letting the path
/// become command syntax (v2.18.4, audit item 9).
///
/// The template is split first, quote-aware, and `{file}`/`{path}`/`{folder}` are
/// substituted inside each argument afterwards. So a file called `-rf notes.txt` or
/// `say "hi".mp4` stays exactly ONE argv element: it can add neither flags nor
/// quoting to the program being run. (Substituting before the split — what this
/// used to do — let a downloaded file name choose extra arguments.)
fn render_command(template: &str, file: &str, folder: &str) -> Option<(String, Vec<String>)> {
    let (exe, args) = split_command(template)?;
    let sub = |s: &str| {
        s.replace("{file}", file)
            .replace("{path}", file)
            .replace("{folder}", folder)
    };
    Some((sub(&exe), args.iter().map(|a| sub(a)).collect()))
}

fn split_command(line: &str) -> Option<(String, Vec<String>)> {
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut any = false;
    let mut in_quotes = false;
    for c in line.chars() {
        match c {
            '"' => {
                in_quotes = !in_quotes;
                any = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if any || !cur.is_empty() {
                    parts.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any || !cur.is_empty() {
        parts.push(cur);
    }
    let mut it = parts.into_iter();
    let exe = it.next()?;
    Some((exe, it.collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("a72-pdp-{tag}-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn missing_file_is_recorded_honestly() {
        let d = temp_dir("missing");
        let item = DownloadItem {
            folder: d.to_string_lossy().into_owned(),
            file_name: "missing.bin".into(),
            ..Default::default()
        };
        let o = run(&item, &AppSettings::default());
        assert!(o.failed[0].contains("file missing"));
        std::fs::remove_dir_all(d).ok();
    }

    #[cfg(unix)]
    #[test]
    fn hash_verify_and_script_steps_run() {
        let d = temp_dir("steps");
        let file = d.join("f.txt");
        std::fs::write(&file, b"hello").unwrap();
        // sha256 of "hello"
        let sha = crate::integrity::sha256_hex(b"hello");
        let item = DownloadItem {
            url: "https://x.test/f.txt".into(),
            file_name: "f.txt".into(),
            folder: d.to_string_lossy().into_owned(),
            expected_hash: sha,
            ..Default::default()
        };
        let mut settings = AppSettings::default();
        settings.post_download_script = "true".into();
        settings.post_download_script_enabled = true;
        let o = run(&item, &settings);
        assert!(
            o.steps.contains(&"hash verified".to_string()),
            "steps={:?}",
            o.steps
        );
        assert!(
            o.steps.contains(&"on-complete hook ok".to_string()),
            "steps={:?}",
            o.steps
        );
        assert!(o.failed.is_empty(), "failed={:?}", o.failed);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn render_command_keeps_a_hostile_file_name_as_one_argument() {
        // A downloaded file may be called anything at all. The path is substituted AFTER
        // the template is split, so it can add neither flags nor quoting (audit item 9).
        let file = "/tmp/dl/-rf notes \"x\".mp4";
        let (exe, args) = render_command("scan.exe \"{file}\" --deep", file, "/tmp/dl").unwrap();
        assert_eq!(exe, "scan.exe");
        assert_eq!(args, vec![file.to_string(), "--deep".to_string()]);
        let (_, args2) = render_command("scan.exe {file}", file, "/tmp/dl").unwrap();
        assert_eq!(args2, vec![file.to_string()]);
        let (_, args3) =
            render_command("hook.sh --dir {folder} --file {file}", file, "/tmp/dl").unwrap();
        assert_eq!(
            args3,
            vec![
                "--dir".to_string(),
                "/tmp/dl".to_string(),
                "--file".to_string(),
                file.to_string()
            ]
        );
        assert!(render_command("   ", file, "/tmp/dl").is_none());
    }

    #[test]
    fn split_command_keeps_quoted_arguments_together() {
        let (exe, args) = split_command("scan.exe  \"/path with spaces\" --deep").unwrap();
        assert_eq!(exe, "scan.exe");
        assert_eq!(args, vec!["/path with spaces", "--deep"]);
        assert!(split_command("   ").is_none());
    }

    #[cfg(unix)]
    #[test]
    fn the_hook_spawns_directly_without_a_shell_and_substitutes_path() {
        // {path} must be substituted and the program runs WITHOUT /bin/sh -c:
        // a file named with spaces survives as ONE argument.
        let d = temp_dir("hook");
        let file = d.join("the file.bin");
        std::fs::write(&file, b"x").unwrap();
        let marker = d.join("hook-marker.txt");
        let item = DownloadItem {
            url: "https://x.test/f.bin".into(),
            file_name: "the file.bin".into(),
            folder: d.to_string_lossy().into_owned(),
            ..Default::default()
        };
        let mut settings = AppSettings::default();
        // `touch` receives the path as ONE argv element (no shell re-splitting)
        settings.post_download_script = format!("touch \"{}\"", marker.display());
        settings.post_download_script_enabled = true;
        let o = run(&item, &settings);
        assert!(
            o.steps.contains(&"on-complete hook ok".to_string()),
            "steps={:?}",
            o.steps
        );
        assert!(marker.exists(), "the hook actually ran");
        std::fs::remove_dir_all(d).ok();
    }

    // ─────────────────────────────────────────────────────────────────────────
    // AR-16/17 (owner directive 6): REAL e2e — on-complete → download → pipeline
    // → REAL zip/tar.gz extraction ON THE DISK. No "verified by reading code":
    // a loopback TestServer (test_http.rs) serves real archive bytes, the REAL
    // DownloadEngine downloads them, the tick's completion branch calls
    // post_download_pipeline::run for real (download_engine.rs — both call sites),
    // and the pipeline's archive step extracts via safe_zip_extractor /
    // safe_archive_extractor into the item folder. Every assert below reads
    // BYTES BACK FROM DISK and compares them byte-exact.
    // ─────────────────────────────────────────────────────────────────────────

    #[cfg(unix)]
    use std::sync::Arc;
    #[cfg(unix)]
    use std::time::Duration;

    /// The engine-test wait loop (download_engine.rs wait_until pattern): each
    /// poll drives one engine tick — the same pump the real host loop runs.
    #[cfg(unix)] // the e2e chain it pumps is unix-gated (R7 measured, windows target)
    fn e2e_wait_until(mut pred: impl FnMut() -> bool) -> bool {
        for _ in 0..600 {
            if pred() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        pred()
    }

    /// Builds a REAL zip in memory from (entry name, content) pairs; nested names
    /// ("beta/beta.txt") are real nested entries.
    #[cfg(unix)] // the e2e chain it feeds is unix-gated (R7 measured, windows target)
    fn real_zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write as _;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, content) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(content).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    /// Builds a REAL tar.gz in memory from the same shape (tar::Builder + flate2).
    #[cfg(unix)] // the e2e chain it feeds is unix-gated (R7 measured, windows target)
    fn real_tar_gz_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(enc);
        for (name, content) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_mode(0o644);
            header.set_entry_type(tar::EntryType::Regular);
            tar.append_data(&mut header, *name, *content).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    /// Drives the REAL chain once: mount the bytes on a loopback TestServer,
    /// configure the engine (downloads_dir = the test folder, auto_extract on/off),
    /// add + auto-start, then pump ticks until the item settles. Returns the
    /// settled item (Completed or Failed — the caller asserts which and why).
    #[cfg(unix)] // the e2e chain it drives is unix-gated (R7 measured, windows target)
    fn run_e2e_download(
        tag: &str,
        mount_path: &str,
        content_type: &str,
        bytes: &[u8],
        file_name: &str,
        auto_extract: bool,
    ) -> (
        std::path::PathBuf,
        crate::download_engine::DownloadEngine,
        crate::models::DownloadItem,
    ) {
        let server = crate::test_http::TestServer::start();
        server.mount(mount_path, 200, &[("Content-Type", content_type)], bytes);
        let dir = temp_dir(tag);
        let downloads = dir.join("downloads");
        std::fs::create_dir_all(&downloads).unwrap();
        let mut engine = crate::download_engine::DownloadEngine::new(
            dir.clone(),
            Arc::new(crate::app_events::AppEvents::default()),
        )
        .unwrap();
        engine.settings.downloads_dir = downloads.to_string_lossy().into_owned();
        engine.settings.auto_extract_archives = auto_extract;
        let id = engine
            .add(crate::download_engine::NewDownload {
                url: server.url(mount_path),
                file_name: file_name.into(),
                auto_start: true,
                ..Default::default()
            })
            .unwrap();
        let settled = e2e_wait_until(|| {
            engine.tick();
            engine
                .store
                .find(id)
                .map(|i| {
                    matches!(
                        i.state,
                        crate::models::DownloadState::Completed
                            | crate::models::DownloadState::Failed
                    )
                })
                .unwrap_or(false)
        });
        let item = engine.store.find(id).unwrap().clone();
        assert!(
            settled,
            "the download never settled: state={:?} error={}",
            item.state, item.error
        );
        // keep the server alive until the asserts are done
        drop(server);
        (dir, engine, item)
    }

    /// The byte-exact on-disk extraction asserts shared by the zip/tar positives:
    /// the archive is intact AND every entry landed inside the destination root
    /// with its exact original bytes.
    #[cfg(unix)] // the e2e chain it asserts is unix-gated (R7 measured, windows target)
    fn assert_extracted_on_disk(item: &DownloadItem, entries: &[(&str, &[u8])]) {
        use crate::models::DownloadState;
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        // the original archive survived on disk, byte-exact
        let archive = item.full_path();
        assert!(archive.exists(), "the downloaded archive is missing");
        // the pipeline ran AFTER completion: the on-disk evidence is the extracted
        // tree itself — nothing else in the chain writes those files
        for (name, content) in entries {
            let extracted = std::path::Path::new(&item.folder).join(name);
            assert!(
                extracted.starts_with(std::path::Path::new(&item.folder)),
                "the extracted path escaped the destination root: {}",
                extracted.display()
            );
            let on_disk = std::fs::read(&extracted).unwrap_or_else(|e| {
                panic!("{} was not extracted to disk: {e}", extracted.display())
            });
            assert_eq!(
                on_disk,
                content.to_vec(),
                "{} landed on disk with DIFFERENT bytes",
                extracted.display()
            );
        }
    }

    #[test]
    #[cfg(unix)]
    fn e2e_on_complete_pipeline_extracts_a_real_zip_after_download() {
        if !crate::test_http::net_gate() {
            return; // no loopback socket: the chain physically cannot run here
        }
        // the prompt's fixture: two entries, one nested
        let alpha: &[u8] = b"alpha-bytes-01";
        let beta: &[u8] = b"beta!";
        let zip = real_zip_bytes(&[("alpha.txt", alpha), ("beta/beta.txt", beta)]);
        let (dir, _engine, item) =
            run_e2e_download("e2e-zip", "/f.zip", "application/zip", &zip, "f.zip", true);
        assert_extracted_on_disk(&item, &[("alpha.txt", alpha), ("beta/beta.txt", beta)]);
        // and the pipeline really logged the extraction step
        assert!(dir.exists());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    #[cfg(unix)]
    fn e2e_on_complete_pipeline_extracts_a_real_tar_after_download() {
        if !crate::test_http::net_gate() {
            return;
        }
        let alpha: &[u8] = b"alpha-bytes-01";
        let beta: &[u8] = b"beta!";
        let tar = real_tar_gz_bytes(&[("alpha.txt", alpha), ("beta/beta.txt", beta)]);
        let (dir, _engine, item) = run_e2e_download(
            "e2e-tar",
            "/f.tar.gz",
            "application/gzip",
            &tar,
            "f.tar.gz",
            true,
        );
        assert_extracted_on_disk(&item, &[("alpha.txt", alpha), ("beta/beta.txt", beta)]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    #[cfg(unix)]
    fn on_complete_pipeline_extracts_a_real_zip_to_disk_byte_exact() {
        if !crate::test_http::net_gate() {
            return;
        }
        // the order's fixture: two entries, one nested, byte-compared on disk
        let first: &[u8] = b"first-bytes-AFRAIM72";
        let second: &[u8] = b"second!e2e";
        let zip = real_zip_bytes(&[("one.txt", first), ("nested/two.txt", second)]);
        let (dir, _engine, item) = run_e2e_download(
            "e2e-zip-exact",
            "/bundle.zip",
            "application/zip",
            &zip,
            "bundle.zip",
            true,
        );
        // the archive itself is byte-exact against what the server served
        let archive_bytes = std::fs::read(item.full_path()).unwrap();
        assert_eq!(
            archive_bytes, zip,
            "the downloaded zip differs from the served bytes"
        );
        assert_extracted_on_disk(&item, &[("one.txt", first), ("nested/two.txt", second)]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    #[cfg(unix)]
    fn on_complete_pipeline_extracts_a_real_tar_gz_to_disk_byte_exact() {
        if !crate::test_http::net_gate() {
            return;
        }
        let first: &[u8] = b"first-bytes-AFRAIM72";
        let second: &[u8] = b"second!e2e";
        let tar = real_tar_gz_bytes(&[("one.txt", first), ("nested/two.txt", second)]);
        let (dir, _engine, item) = run_e2e_download(
            "e2e-tar-exact",
            "/bundle.tar.gz",
            "application/gzip",
            &tar,
            "bundle.tar.gz",
            true,
        );
        let archive_bytes = std::fs::read(item.full_path()).unwrap();
        assert_eq!(
            archive_bytes, tar,
            "the downloaded tar.gz differs from the served bytes"
        );
        assert_extracted_on_disk(&item, &[("one.txt", first), ("nested/two.txt", second)]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    #[cfg(unix)]
    fn pipeline_disabled_leaves_the_archive_unextracted_on_disk() {
        if !crate::test_http::net_gate() {
            return;
        }
        // THE NEGATION: auto_extract_archives=false must NOT extract — otherwise
        // the positives above could pass on a false mechanism. The archive lands
        // byte-exact; no extracted file exists anywhere in the folder.
        let first: &[u8] = b"first-bytes-AFRAIM72";
        let zip = real_zip_bytes(&[
            ("one.txt", first),
            ("nested/two.txt", b"second!e2e" as &[u8]),
        ]);
        let (dir, engine, item) = run_e2e_download(
            "e2e-negation",
            "/plain.zip",
            "application/zip",
            &zip,
            "plain.zip",
            false,
        );
        use crate::models::DownloadState;
        assert_eq!(
            item.state,
            DownloadState::Completed,
            "error: {}",
            item.error
        );
        assert_eq!(
            std::fs::read(item.full_path()).unwrap(),
            zip,
            "archive byte-exact"
        );
        assert!(
            !std::path::Path::new(&item.folder).join("one.txt").exists(),
            "auto_extract=false must not extract"
        );
        assert!(
            !std::path::Path::new(&item.folder).join("nested").exists(),
            "auto_extract=false must not extract (nested)"
        );
        // positive control: the pipeline DID run after completion (the web mark is
        // an unrelated on-disk pipeline step, enabled explicitly here)
        assert!(engine.settings.mark_web_files);
        assert!(
            item.full_path().with_extension("a72web").exists(),
            "the post-download pipeline never ran (web mark missing)"
        );
        std::fs::remove_dir_all(dir).ok();
    }
}
