//! Port of `installer/BUILD-ON-WINDOWS.ps1` (hardened v3, R5-WI-1) — the ordered
//! build/packaging runbook — as an executable Rust flow (`a72-build-windows`).
//!
//! Step order is the ps1 v3 order (owner directive 15-д): tool gates → package sha256
//! → release build → fmt check → clippy → tests → installer compile → portable zip →
//! SHA256SUMS + self-verify. ONE documented step is inserted between the test step and
//! the iscc step: the Windows cross CHECK with the target/linker env this tree already
//! documents (README.md / PORTING_STATUS.md / PROGRESS_LOG-R8 / VERIFY-LOG-R8H:
//! `--target x86_64-pc-windows-gnu` with `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=
//! x86_64-w64-mingw32-gcc` via llvm-mingw). It exists so the runbook proves the
//! Windows-facing surface compiles even when the executor runs on a non-Windows host.
//!
//! Behavior mapping (ps1 → here): every step prints a START/PASS/FAIL banner with its
//! step name, every native command's output is logged verbatim under `[OUT]`, the
//! first failing step stops the run with `STOP: fix the failure above, then re-run`,
//! and the whole run lands in `WINDOWS-RUN-REPORT.txt` (same line format
//! `[HH:mm:ss] [LEVEL] message`). Honest divergences are documented on the steps:
//! - the report file is flushed per step boundary (the ps1 appended per line);
//! - the package sha256 expectation moves from an in-script literal to the
//!   `A72_EXPECTED_PACKAGE_SHA256` env var (the ps1 default placeholder is kept);
//! - the cross check step is new (see above) and honors `A72_SKIP_CROSS=1` with an
//!   explicit WARN line — the same honesty pattern as the ps1's `SKIP_SHA=1`;
//! - the portable zip version is pinned to the workspace version (`0.1.0`, the owner's
//!   decision at 08:56; the R lineage stamped 2.19.0 and the ps1 before it pinned 2.15).
//!   `repo_hygiene` compares this constant with Cargo.toml and the .iss so the three
//!   cannot drift;
//! - artifact presence checks look at the host-appropriate release binary names, and
//!   the portable zip REQUIRES win64 PE `.exe` names (the ps1 ran on Windows where
//!   those are the host binaries; on a non-Windows host they only exist after the
//!   documented cross build — the refusal message says exactly that).

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use chrono::Local;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use crate::webview2;

pub const REPORT_FILE_NAME: &str = "WINDOWS-RUN-REPORT.txt";
pub const PORTABLE_VERSION: &str = "0.1.0";
/// The documented Windows cross-check target + linker env (llvm-mingw).
pub const CROSS_TARGET: &str = "x86_64-pc-windows-gnu";
pub const CROSS_LINKER_ENV: &str = "CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER";
pub const CROSS_LINKER: &str = "x86_64-w64-mingw32-gcc";
const CROSS_BUILD_HINT: &str =
    "cargo build --release --target x86_64-pc-windows-gnullvm -p afraim72-cli -p afraim72-webui";
const PLACEHOLDER_SHA: &str = "REPLACE_WITH_EXPECTED_ZIP_SHA256_OR_SET_SKIP_SHA=1";

/// The exact cargo invocations of the gate steps (pinned here so the step bodies and
/// the tests cannot drift apart).
pub const FMT_ARGS: [&str; 4] = ["fmt", "--all", "--", "--check"];
pub const CLIPPY_ARGS: [&str; 6] = [
    "clippy",
    "--workspace",
    "--all-targets",
    "--",
    "-D",
    "warnings",
];
pub const TEST_ARGS: [&str; 3] = ["test", "--workspace", "--no-fail-fast"];
pub const CROSS_CHECK_ARGS: [&str; 5] = [
    "check",
    "--workspace",
    "--all-targets",
    "--target",
    CROSS_TARGET,
];

/// One runbook step: number, stable CLI name, the printed title, and the body.
pub struct Step {
    pub num: usize,
    pub name: &'static str,
    pub title: &'static str,
    pub run: fn(&mut RunCtx) -> Result<(), String>,
}

/// The ps1-derived step list, complete and ordered (ps1 v3 steps 0..8, with the
/// documented cross-check step inserted at index 6). Tests pin this list.
pub static STEPS: [Step; 10] = [
    Step { num: 0, name: "tool-gates", title: "tool gates (rustc / cargo / iscc / WebView2)", run: step_tool_gates },
    Step { num: 1, name: "package-sha256", title: "verify source package sha256", run: step_package_sha256 },
    Step { num: 2, name: "build-release", title: "cargo build --release --workspace", run: step_build_release },
    Step {
        num: 3,
        name: "fmt-check",
        title: "cargo fmt --check (record the diff, name offending files, do NOT auto-fix)",
        run: step_fmt_check,
    },
    Step {
        num: 4,
        name: "clippy",
        title: "cargo clippy --workspace --all-targets -- -D warnings (record the exact failing lint)",
        run: step_clippy,
    },
    Step {
        num: 5,
        name: "test",
        title: "cargo test --workspace --no-fail-fast (expect: all passed / 0 failed / few ignored)",
        run: step_test,
    },
    Step {
        num: 6,
        name: "windows-cross-check",
        title: "cargo check --workspace --all-targets --target x86_64-pc-windows-gnu (documented cross target + llvm-mingw linker env)",
        run: step_windows_cross_check,
    },
    Step {
        num: 7,
        name: "iscc-installer",
        title: "iscc AFRAIM72-Setup.iss (skips with an explicit line when iscc is absent)",
        run: step_iscc_installer,
    },
    Step {
        num: 8,
        name: "portable-zip",
        title: "build portable package AFRAIM72-portable-v0.1.0-win64.zip",
        run: step_portable_zip,
    },
    Step {
        num: 9,
        name: "sha256sums",
        title: "SHA256SUMS.txt for every produced artifact + self-verify (read back, recompute, compare)",
        run: step_sha256sums,
    },
];

/// Run state for one invocation: paths, report lines, lazily-known tool facts.
pub struct RunCtx {
    pub ws_root: PathBuf,
    pub installer_dir: PathBuf,
    pub report_path: PathBuf,
    /// `None` until the tool-gates step probes for iscc (keeps `--only` honest).
    pub iscc_available: Option<bool>,
    pub report: Vec<String>,
    started: Instant,
}

impl RunCtx {
    /// Builds a context. `report_path` defaults to `<ws_root>/WINDOWS-RUN-REPORT.txt`.
    pub fn new(ws_root: PathBuf, report_path: Option<PathBuf>) -> RunCtx {
        let installer_dir = ws_root.join("installer");
        let report_path = report_path.unwrap_or_else(|| ws_root.join(REPORT_FILE_NAME));
        let host = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "unknown-host".into());
        let header = format!(
            "[{}] [INFO] AFRAIM72 WINDOWS-RUN-REPORT — started {} on {host} (a72-build-windows: Rust port of BUILD-ON-WINDOWS.ps1 v3)",
            Local::now().format("%H:%M:%S"),
            Local::now().format("%Y-%m-%d %H:%M:%S"),
        );
        println!("{header}");
        let started = Instant::now();
        RunCtx {
            ws_root,
            installer_dir,
            report_path,
            iscc_available: None,
            report: vec![header],
            started,
        }
    }

    fn stamp(&self) -> String {
        Local::now().format("%H:%M:%S").to_string()
    }

    /// One report line: print + record (ps1 `Log`).
    pub fn log(&mut self, level: &str, msg: &str) {
        let line = format!("[{}] [{}] {}", self.stamp(), level, msg);
        println!("{line}");
        self.report.push(line);
    }
}

/// CLI selection: `--only <name>` picks exactly one step; `--from <n|name>` resumes.
pub fn select_steps(only: Option<&str>, from: Option<&str>) -> Result<Vec<usize>, String> {
    let valid_names: Vec<&str> = STEPS.iter().map(|s| s.name).collect();
    if let Some(name) = only {
        let idx = STEPS.iter().position(|s| s.name == name).ok_or_else(|| {
            format!(
                "unknown step '{name}' — valid steps: {}",
                valid_names.join(", ")
            )
        })?;
        return Ok(vec![idx]);
    }
    if let Some(from) = from {
        let idx = if let Ok(n) = from.parse::<usize>() {
            STEPS.iter().position(|s| s.num == n).ok_or_else(|| {
                format!(
                    "unknown step number {from} — valid numbers: 0..={}",
                    STEPS.len() - 1
                )
            })?
        } else {
            STEPS.iter().position(|s| s.name == from).ok_or_else(|| {
                format!(
                    "unknown step '{from}' — valid steps: {}",
                    valid_names.join(", ")
                )
            })?
        };
        return Ok((idx..STEPS.len()).collect());
    }
    Ok((0..STEPS.len()).collect())
}

/// Runs the selected steps in order, fail-fast, then writes the report file and the
/// final DONE line. Returns the process exit code (0 = all selected steps passed).
pub fn run_selected(ctx: &mut RunCtx, selection: &[usize], only: bool) -> i32 {
    let mut ran = 0;
    for &idx in selection {
        let step = &STEPS[idx];
        ctx.log(
            "STEP",
            &format!("=== STEP {}: {} — START ===", step.num, step.title),
        );
        match (step.run)(ctx) {
            Ok(()) => {
                ctx.log(
                    "OK",
                    &format!("=== STEP {}: {} — PASS ===", step.num, step.title),
                );
                ran += 1;
            }
            Err(msg) => {
                ctx.log(
                    "FAIL",
                    &format!("=== STEP {}: {} — FAIL: {} ===", step.num, step.title, msg),
                );
                ctx.log(
                    "FAIL",
                    &format!(
                        "STOP: fix the failure above, then re-run. The report is {}",
                        ctx.report_path.display()
                    ),
                );
                flush_report(ctx);
                return 1;
            }
        }
        flush_report(ctx);
    }
    if ctx.iscc_available == Some(false) && !only && selection.len() > 1 {
        ctx.log("INFO", "honesty line: the installer *.exe was NOT built in this run (iscc absent — the STEP iscc-installer SKIP line above is the record); everything else completed.");
    }
    let elapsed = ctx.started.elapsed();
    ctx.log(
        "DONE",
        &format!(
            "ALL SELECTED STEPS COMPLETED ({ran} step(s)) in {}:{:02} — key artifacts: target/release/afraim72-*.exe · installer/portable/AFRAIM72-portable-v{PORTABLE_VERSION}-win64.zip · SHA256SUMS.txt (self-verified) — WINDOWS-RUN-REPORT.txt is at {}",
            elapsed.as_secs() / 60,
            elapsed.as_secs() % 60,
            ctx.report_path.display()
        ),
    );
    flush_report(ctx);
    0
}

/// One step banner + body, for `--only` and tests. Returns pass/fail.
pub fn run_step(ctx: &mut RunCtx, idx: usize) -> bool {
    let step = &STEPS[idx];
    ctx.log(
        "STEP",
        &format!("=== STEP {}: {} — START ===", step.num, step.title),
    );
    let result = (step.run)(ctx);
    let ok = result.is_ok();
    if ok {
        ctx.log(
            "OK",
            &format!("=== STEP {}: {} — PASS ===", step.num, step.title),
        );
    } else {
        let msg = result.err().unwrap_or_default();
        ctx.log(
            "FAIL",
            &format!("=== STEP {}: {} — FAIL: {} ===", step.num, step.title, msg),
        );
        ctx.log(
            "FAIL",
            &format!(
                "STOP: fix the failure above, then re-run. The report is {}",
                ctx.report_path.display()
            ),
        );
    }
    flush_report(ctx);
    ok
}

fn flush_report(ctx: &RunCtx) {
    let mut out = Vec::new();
    for line in &ctx.report {
        out.extend_from_slice(line.as_bytes());
        out.push(b'\n');
    }
    let _ = std::fs::write(&ctx.report_path, out);
}

// ───────────────────────────── shared helpers ─────────────────────────────

/// `which`-style PATH lookup (ps1 `Get-Command <name> -ErrorAction SilentlyContinue`).
pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exe_suffix = if cfg!(windows) { ".exe" } else { "" };
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(format!("{name}{exe_suffix}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// ps1 `Invoke-Native`: run a command, log every output line under `[OUT]`, log the
/// exit code, and hand the lines back to the caller. `Err` on non-zero exit.
fn run_native(
    ctx: &mut RunCtx,
    title: &str,
    exe: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
    cwd: Option<&Path>,
) -> Result<Vec<String>, String> {
    ctx.log("CMD", &format!("run: {title}"));
    ctx.log("CMD", &format!("> {} {}", exe.display(), args.join(" ")));
    let mut cmd = Command::new(exe);
    cmd.args(args);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("cannot run {}: {e}", exe.display()))?;
    let mut lines: Vec<String> = Vec::new();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    for raw in stdout.lines().chain(stderr.lines()) {
        let line = raw.trim_end();
        ctx.log("OUT", line);
        lines.push(line.to_string());
    }
    let code = out.status.code().unwrap_or(-1);
    ctx.log("CMD", &format!("exit code: {code}"));
    if !out.status.success() {
        return Err(format!("non-zero exit code {code}"));
    }
    Ok(lines)
}

fn sha256_file_hex(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut file =
        std::fs::File::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = std::io::Read::read(&mut file, &mut buf)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Host-appropriate release binary name (the ps1 ran on Windows: `name.exe`).
fn host_binary_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("?")
        .to_string()
}

// ───────────────────────────── STEP 0: tool gates ─────────────────────────────

fn step_tool_gates(ctx: &mut RunCtx) -> Result<(), String> {
    // rustc gate — ps1: "rustc NOT FOUND on PATH — install Rust 1.100.0 (rustup) first"
    let rustc = which("rustc").ok_or_else(|| {
        "rustc NOT FOUND on PATH — install Rust 1.100.0 (rustup) first".to_string()
    })?;
    let lines = run_native(ctx, "rustc --version", &rustc, &["--version"], &[], None)?;
    ctx.log(
        "OK",
        &format!("rustc: {}", lines.first().map(String::as_str).unwrap_or("")),
    );

    let cargo = which("cargo").ok_or_else(|| "cargo NOT FOUND on PATH".to_string())?;
    let lines = run_native(ctx, "cargo --version", &cargo, &["--version"], &[], None)?;
    ctx.log(
        "OK",
        &format!("cargo: {}", lines.first().map(String::as_str).unwrap_or("")),
    );

    // iscc gate: absent ⇒ explicit WARN, the installer step will SKIP honestly
    match which("iscc") {
        None => {
            ctx.log(
                "WARN",
                "iscc NOT on PATH — installer step will be SKIPPED with an explicit line (portable zip still builds)",
            );
            ctx.iscc_available = Some(false);
        }
        Some(iscc) => {
            ctx.iscc_available = Some(true);
            let lines = run_native(ctx, "iscc /?", &iscc, &["/?"], &[], None)?;
            ctx.log(
                "OK",
                &format!("iscc: {}", lines.first().map(String::as_str).unwrap_or("")),
            );
        }
    }

    // v3 fix (kept): the real keys are GUIDs — the three documented EdgeUpdate client
    // keys are probed (the Setup.iss [Code] port in crate::webview2 carries them).
    match webview2::first_installed_key(&webview2::real_probe) {
        Some(key) => ctx.log("OK", &format!("WebView2 runtime detected at {key}")),
        None => ctx.log(
            "WARN",
            "WebView2 runtime registry key not found (3 documented EdgeUpdate client keys probed) — WebUI desktop shell needs it; record this line for the owner",
        ),
    }
    Ok(())
}

// ─────────────────────── STEP 1: package sha256 ───────────────────────

fn step_package_sha256(ctx: &mut RunCtx) -> Result<(), String> {
    if std::env::var("SKIP_SHA").as_deref() == Ok("1") {
        ctx.log(
            "WARN",
            "STEP package-sha256 SKIPPED by SKIP_SHA=1 (owner choice) — recorded honestly",
        );
        return Ok(());
    }
    // ps1 search: the script dir, the workspace root, two parents, and WORK/ next to
    // those two parents
    let mut search_dirs: Vec<PathBuf> = vec![ctx.installer_dir.clone(), ctx.ws_root.clone()];
    let ws_parent = ctx.ws_root.parent().map(Path::to_path_buf);
    let ws_grandparent = ctx
        .ws_root
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf);
    if let Some(p) = ws_parent.as_ref() {
        search_dirs.push(p.clone());
        search_dirs.push(p.join("WORK"));
    }
    if let Some(p) = ws_grandparent.as_ref() {
        search_dirs.push(p.clone());
        search_dirs.push(p.join("WORK"));
    }
    let searched: Vec<String> = search_dirs
        .iter()
        .map(|d| d.display().to_string())
        .collect();
    let mut zip: Option<PathBuf> = None;
    for dir in &search_dirs {
        if let Ok(entries) = std::fs::read_dir(dir) {
            let mut hits: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                            n.starts_with("AFRAIM72-ALL-IN-ONE-V2-v") && n.ends_with(".zip")
                        })
                })
                .collect();
            hits.sort();
            if let Some(hit) = hits.into_iter().next() {
                zip = Some(hit);
                break;
            }
        }
    }
    let zip = zip.ok_or_else(|| format!(
        "no AFRAIM72-ALL-IN-ONE-V2-v*.zip found near the script (searched: {}) — place the package there or set SKIP_SHA=1",
        searched.join("; ")
    ))?;
    let expected = std::env::var("A72_EXPECTED_PACKAGE_SHA256")
        .unwrap_or_else(|_| PLACEHOLDER_SHA.to_string());
    let meta =
        std::fs::metadata(&zip).map_err(|e| format!("cannot stat {}: {e}", zip.display()))?;
    ctx.log(
        "OK",
        &format!(
            "zip: {} ({}) at {}",
            file_name(&zip),
            meta.len(),
            zip.display()
        ),
    );
    let actual = sha256_file_hex(&zip)?;
    ctx.log("OK", &format!("sha256 actual:   {actual}"));
    ctx.log("OK", &format!("sha256 expected: {expected}"));
    if actual != expected.to_lowercase() {
        return Err("SHA256 MISMATCH — this is not the package the owner fingerprinted (pin the real hash in A72_EXPECTED_PACKAGE_SHA256, or set SKIP_SHA=1)".into());
    }
    Ok(())
}

// ─────────────────────── STEP 2: release build ───────────────────────

fn step_build_release(ctx: &mut RunCtx) -> Result<(), String> {
    let cargo = which("cargo").ok_or_else(|| "cargo NOT FOUND on PATH".to_string())?;
    let ws = ctx.ws_root.clone();
    run_native(
        ctx,
        "cargo build --release --workspace",
        &cargo,
        &["build", "--release", "--workspace"],
        &[],
        Some(&ws),
    )
    .map_err(|e| format!("cargo build --release --workspace failed ({e}) — see OUT lines above"))?;
    // artifact presence checks (ps1 logged OK/WARN per expected binary)
    for name in ["afraim72-cli", "afraim72-webui", "afraim72-ui"] {
        let p = ctx
            .ws_root
            .join("target")
            .join("release")
            .join(host_binary_name(name));
        if p.is_file() {
            let len = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            ctx.log(
                "OK",
                &format!("built: {} ({len} bytes)", host_binary_name(name)),
            );
        } else {
            ctx.log(
                "WARN",
                &format!(
                    "expected binary missing after build: {} — STEP portable-zip will record this honestly",
                    host_binary_name(name)
                ),
            );
        }
    }
    Ok(())
}

// ─────────────────────── STEP 3: fmt check ───────────────────────

fn step_fmt_check(ctx: &mut RunCtx) -> Result<(), String> {
    let cargo = which("cargo").ok_or_else(|| "cargo NOT FOUND on PATH".to_string())?;
    let ws = ctx.ws_root.clone();
    let result = run_native(
        ctx,
        "cargo fmt --all -- --check",
        &cargo,
        &FMT_ARGS,
        &[],
        Some(&ws),
    );
    match result {
        Ok(_) => {
            ctx.log("OK", "cargo fmt --check: clean.");
            Ok(())
        }
        Err(_) => {
            // ps1: name the offending files from rustfmt's "Diff in <file> at line N:" headers
            let mut offending: Vec<String> = Vec::new();
            for line in &ctx.report {
                if let Some(pos) = line.find("[OUT] Diff in ") {
                    let rest = &line[pos + "[OUT] Diff in ".len()..];
                    let file = match rest.find(" at line ") {
                        Some(at) => rest[..at].trim_end().to_string(),
                        None => rest.trim_end().to_string(),
                    };
                    if !file.is_empty() && !offending.contains(&file) {
                        offending.push(file);
                    }
                }
            }
            if offending.is_empty() {
                return Err("cargo fmt --check FAILED — full rustfmt diff is in the OUT lines above (no 'Diff in' headers parsed) — NOT auto-fixed".into());
            }
            Err(format!(
                "cargo fmt --check FAILED — the rustfmt diff is recorded verbatim in the OUT lines above; offending file(s): {} — NOT auto-fixed (owner rule: report only)",
                offending.into_iter().take(20).collect::<Vec<_>>().join(", ")
            ))
        }
    }
}

// ─────────────────────── STEP 4: clippy gate ───────────────────────

fn step_clippy(ctx: &mut RunCtx) -> Result<(), String> {
    let cargo = which("cargo").ok_or_else(|| "cargo NOT FOUND on PATH".to_string())?;
    let ws = ctx.ws_root.clone();
    let result = run_native(
        ctx,
        "cargo clippy --workspace --all-targets -- -D warnings",
        &cargo,
        &CLIPPY_ARGS,
        &[],
        Some(&ws),
    );
    match result {
        Ok(_) => {
            ctx.log(
                "OK",
                "cargo clippy (--workspace, --all-targets, -D warnings): clean.",
            );
            Ok(())
        }
        Err(_) => {
            // ps1: record the exact failing lint(s) + first error lines
            let mut lints: BTreeSet<String> = BTreeSet::new();
            let mut first_err: Vec<String> = Vec::new();
            for line in &ctx.report {
                let mut rest = line.as_str();
                while let Some(pos) = rest.find("clippy::") {
                    let after = &rest[pos + "clippy::".len()..];
                    let token: String = after
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    if !token.is_empty() {
                        lints.insert(token);
                    }
                    rest = after;
                }
                if first_err.len() < 3 {
                    if let Some(pos) = line.find("[OUT] error") {
                        first_err.push(line[pos + "[OUT] ".len()..].to_string());
                    }
                }
            }
            let lint_text = if lints.is_empty() {
                "(no clippy::lint token parsed — the exact diagnostic is in the OUT lines above)"
                    .to_string()
            } else {
                lints.into_iter().collect::<Vec<_>>().join(", ")
            };
            let err_text = if first_err.is_empty() {
                "(no 'error*' lines parsed — see OUT lines above)".to_string()
            } else {
                first_err.join(" | ")
            };
            Err(format!(
                "cargo clippy FAILED — failing lint(s): {lint_text} — first error line(s): {err_text}"
            ))
        }
    }
}

// ─────────────────────── STEP 5: tests ───────────────────────

fn step_test(ctx: &mut RunCtx) -> Result<(), String> {
    let cargo = which("cargo").ok_or_else(|| "cargo NOT FOUND on PATH".to_string())?;
    let ws = ctx.ws_root.clone();
    let result = run_native(
        ctx,
        "cargo test --workspace --no-fail-fast",
        &cargo,
        &TEST_ARGS,
        &[],
        Some(&ws),
    );
    if result.is_err() {
        return Err("cargo test exited with a non-zero code — see OUT lines above".into());
    }
    // ps1: sum the REAL "test result:" lines — no hardcoded expectation (honesty pattern)
    let mut tp = 0u64;
    let mut tf = 0u64;
    let mut ti = 0u64;
    let mut failed_suites = 0u64;
    let mut suite_lines = 0u64;
    for line in &ctx.report {
        let Some(pos) = line.find("test result: ") else {
            continue;
        };
        let rest = &line[pos + "test result: ".len()..];
        let Some((status, rest)) = rest.split_once(". ") else {
            continue;
        };
        let mut passed = None;
        let mut failed = None;
        let mut ignored = None;
        for part in rest.split(';') {
            let part = part.trim();
            if let Some(n) = part.strip_suffix(" passed") {
                passed = n.trim().parse::<u64>().ok();
            } else if let Some(n) = part.strip_suffix(" failed") {
                failed = n.trim().parse::<u64>().ok();
            } else if let Some(n) = part.strip_suffix(" ignored") {
                ignored = n.trim().parse::<u64>().ok();
            }
        }
        if let (Some(p), Some(f), Some(i)) = (passed, failed, ignored) {
            suite_lines += 1;
            tp += p;
            tf += f;
            ti += i;
            if status == "FAILED" {
                failed_suites += 1;
            }
        }
    }
    if suite_lines == 0 {
        return Err("no \"test result:\" lines found in cargo test output — cannot verify honestly (see OUT lines above)".into());
    }
    ctx.log(
        "OK",
        &format!("REAL test totals on this machine: {tp} passed / {tf} failed / {ti} ignored across {suite_lines} suite line(s) — no hardcoded expectation (honesty pattern)"),
    );
    if failed_suites > 0 || tf > 0 {
        return Err(format!(
            "cargo test reported {failed_suites} FAILED suite line(s) and {tf} failed test(s) — see OUT lines above"
        ));
    }
    Ok(())
}

// ─────────────── STEP 6: Windows cross check (documented insert) ───────────────

fn step_windows_cross_check(ctx: &mut RunCtx) -> Result<(), String> {
    if std::env::var("A72_SKIP_CROSS").as_deref() == Ok("1") {
        ctx.log(
            "WARN",
            "STEP windows-cross-check SKIPPED by A72_SKIP_CROSS=1 (owner choice) — recorded honestly",
        );
        return Ok(());
    }
    let cargo = which("cargo").ok_or_else(|| "cargo NOT FOUND on PATH".to_string())?;
    let ws = ctx.ws_root.clone();
    run_native(
        ctx,
        "cargo check --workspace --all-targets --target x86_64-pc-windows-gnu",
        &cargo,
        &CROSS_CHECK_ARGS,
        &[(CROSS_LINKER_ENV, CROSS_LINKER)],
        Some(&ws),
    )
    .map(|_| ())
    .map_err(|e| format!(
        "cargo check --target {CROSS_TARGET} failed ({e}) — this tree documents the check with {CROSS_LINKER_ENV}={CROSS_LINKER} (llvm-mingw); see OUT lines above"
    ))
}

// ─────────────────────── STEP 7: iscc installer ───────────────────────

fn step_iscc_installer(ctx: &mut RunCtx) -> Result<(), String> {
    let iscc_available = ctx
        .iscc_available
        .unwrap_or_else(|| which("iscc").is_some());
    ctx.iscc_available = Some(iscc_available);
    if !iscc_available {
        ctx.log(
            "SKIP",
            "STEP iscc-installer (iscc) — iscc not on PATH; the portable path still builds; run the installer compile later",
        );
        return Ok(());
    }
    let iscc = which("iscc").ok_or_else(|| "iscc NOT FOUND on PATH".to_string())?;
    let iss = ctx.installer_dir.join("AFRAIM72-Setup.iss");
    if !iss.is_file() {
        return Err(format!("AFRAIM72-Setup.iss not found at {}", iss.display()));
    }
    let iss_arg = iss.display().to_string();
    run_native(
        ctx,
        "iscc AFRAIM72-Setup.iss",
        &iscc,
        &[iss_arg.as_str()],
        &[],
        None,
    )
    .map_err(|e| format!("iscc exited non-zero ({e}) — see OUT lines above"))?;
    // artifact presence check (ps1: newest *.exe in installer\Output)
    let out_dir = ctx.installer_dir.join("Output");
    let mut built: Vec<(std::time::Duration, PathBuf)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&out_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            let is_exe = p
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
            if p.is_file() && is_exe {
                let age = std::fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .map(|t| t.elapsed().unwrap_or_default())
                    .unwrap_or_default();
                built.push((age, p));
            }
        }
    }
    built.sort_by_key(|(age, _)| *age); // newest (smallest age) first, like ps1
    if let Some((_, first)) = built.first() {
        let len = std::fs::metadata(first).map(|m| m.len()).unwrap_or(0);
        ctx.log(
            "OK",
            &format!("installer output: {} ({len} bytes)", first.display()),
        );
    } else {
        ctx.log(
            "WARN",
            &format!(
                "no *.exe found in {} although iscc exited 0 — verify [Setup] OutputDir/OutputBaseFilename by hand",
                out_dir.display()
            ),
        );
    }
    Ok(())
}

// ─────────────────────── STEP 8: portable zip ───────────────────────

fn step_portable_zip(ctx: &mut RunCtx) -> Result<(), String> {
    let stage_name = format!("AFRAIM72-portable-v{PORTABLE_VERSION}-win64");
    let portable_dir = ctx.installer_dir.join("portable");
    let stage = portable_dir.join(&stage_name);
    let zip_path = portable_dir.join(format!("{stage_name}.zip"));
    if stage.exists() {
        std::fs::remove_dir_all(&stage)
            .map_err(|e| format!("cannot remove old staging folder {}: {e}", stage.display()))?;
        ctx.log(
            "INFO",
            &format!("removed old staging folder: {}", stage.display()),
        );
    }
    if zip_path.exists() {
        std::fs::remove_file(&zip_path)
            .map_err(|e| format!("cannot remove old zip {}: {e}", zip_path.display()))?;
        ctx.log("INFO", &format!("removed old zip: {}", zip_path.display()));
    }
    std::fs::create_dir_all(stage.join("web"))
        .map_err(|e| format!("cannot create staging folder {}: {e}", stage.display()))?;

    // required release binaries: the portable contract ships win64 PE binaries, so the
    // .exe names are REQUIRED on every host (on non-Windows they only exist after the
    // documented cross build — the error below names it instead of lying with ELF files)
    let rel_dir = ctx.ws_root.join("target").join("release");
    let mut ui_staged = false;
    let mut license_staged = false;
    for b in ["afraim72-cli.exe", "afraim72-webui.exe"] {
        let Some(src) = release_win64_binary(&rel_dir, b) else {
            return Err(format!(
                "required release binary missing: {b} — STEP build-release must pass first (win64 PE binaries; on a non-Windows host build them with: {CROSS_BUILD_HINT})"
            ));
        };
        let len = std::fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
        std::fs::copy(&src, stage.join(b)).map_err(|e| format!("cannot stage {b}: {e}"))?;
        ctx.log("OK", &format!("staged: {b} ({len} bytes)"));
    }
    match release_win64_binary(&rel_dir, "afraim72-ui.exe") {
        Some(src) => {
            let len = std::fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
            std::fs::copy(&src, stage.join("afraim72-ui.exe"))
                .map_err(|e| format!("cannot stage afraim72-ui.exe: {e}"))?;
            ui_staged = true;
            ctx.log(
                "OK",
                &format!("staged: afraim72-ui.exe ({len} bytes) — it was built, so it rides along"),
            );
        }
        None => {
            ctx.log(
                "WARN",
                "afraim72-ui.exe was NOT built — the desktop surface is NOT in this portable zip (honest line; the reference portable contract ships cli+webui)",
            );
        }
    }

    // web kit: copied verbatim from installer\bin\web; index.html + bridge-real.js required
    let bin_web = ctx.installer_dir.join("bin").join("web");
    if !bin_web.is_dir() {
        return Err(format!("web kit folder missing: {}", bin_web.display()));
    }
    let mut web_names: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(&bin_web)
        .map_err(|e| format!("web kit folder missing: {}: {e}", bin_web.display()))?
        .flatten()
    {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let name = file_name(&p);
        std::fs::copy(&p, stage.join("web").join(&name))
            .map_err(|e| format!("cannot stage web kit file {name}: {e}"))?;
        web_names.push(name);
    }
    for req in ["index.html", "bridge-real.js"] {
        if !web_names.iter().any(|n| n == req) {
            return Err(format!(
                "required web kit file missing in {}: {req}",
                bin_web.display()
            ));
        }
    }
    ctx.log(
        "OK",
        &format!(
            "staged web kit: {} file(s) copied verbatim from installer\\bin\\web",
            web_names.len()
        ),
    );

    let readme_src = ctx.installer_dir.join("bin").join("README-first.txt");
    if !readme_src.is_file() {
        return Err(format!("README source missing: {}", readme_src.display()));
    }
    std::fs::copy(&readme_src, stage.join("README-FIRST.txt"))
        .map_err(|e| format!("cannot stage README-FIRST.txt: {e}"))?;
    ctx.log(
        "OK",
        "staged: README-FIRST.txt (from installer\\bin\\README-first.txt)",
    );

    let lic_src = ctx.installer_dir.join("license").join("LICENSE");
    if lic_src.is_file() {
        std::fs::copy(&lic_src, stage.join("LICENSE"))
            .map_err(|e| format!("cannot stage LICENSE: {e}"))?;
        license_staged = true;
        ctx.log("OK", "staged: LICENSE (Apache-2.0)");
    } else {
        ctx.log(
            "WARN",
            &format!(
                "LICENSE not found at {} — the zip ships without it (honest line)",
                lic_src.display()
            ),
        );
    }

    // build the zip with the zip crate (ps1: Compress-Archive -CompressionLevel Optimal)
    write_portable_zip(&stage, &zip_path)?;
    let zip_len = std::fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0);
    if zip_len == 0 {
        return Err(format!("zip is zero bytes: {}", zip_path.display()));
    }
    // self-check: every contract file present inside the zip (ps1: ZipFile::OpenRead)
    let contract = portable_contract(&ui_staged, &license_staged);
    let entry_count = verify_zip_contract(&zip_path, &contract)?;
    ctx.log(
        "OK",
        &format!(
            "zip self-check: {entry_count} entries — all {} contract files present",
            contract.len()
        ),
    );
    ctx.log(
        "OK",
        &format!(
            "portable package: {} ({zip_len} bytes) — staging folder kept at {}",
            zip_path.display(),
            stage.display()
        ),
    );
    Ok(())
}

/// Where a release win64 PE binary can live: the host release dir, or the cross build
/// output dir for one of the documented windows targets.
fn release_win64_binary(rel_dir: &Path, exe_name: &str) -> Option<PathBuf> {
    let direct = rel_dir.join(exe_name);
    if direct.is_file() {
        return Some(direct);
    }
    let target_root = rel_dir.parent()?;
    for t in ["x86_64-pc-windows-gnullvm", "x86_64-pc-windows-gnu"] {
        let cross = target_root.join(t).join("release").join(exe_name);
        if cross.is_file() {
            return Some(cross);
        }
    }
    None
}

/// The zip entry contract (ps1 v3 list), given what was actually staged.
fn portable_contract(ui_staged: &bool, license_staged: &bool) -> Vec<String> {
    let mut required = vec![
        "afraim72-cli.exe".to_string(),
        "afraim72-webui.exe".to_string(),
        "README-FIRST.txt".to_string(),
        "web/index.html".to_string(),
        "web/bridge-real.js".to_string(),
    ];
    if *ui_staged {
        required.push("afraim72-ui.exe".to_string());
    }
    if *license_staged {
        required.push("LICENSE".to_string());
    }
    required
}

fn write_portable_zip(stage: &Path, zip_path: &Path) -> Result<(), String> {
    let file = std::fs::File::create(zip_path)
        .map_err(|e| format!("zip was not created: {}: {e}", zip_path.display()))?;
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default();
    let mut files: Vec<PathBuf> = Vec::new();
    collect_files_recursive(stage, &mut files)
        .map_err(|e| format!("cannot walk the staging folder: {e}"))?;
    files.sort();
    for path in &files {
        let rel = path
            .strip_prefix(stage)
            .map_err(|e| format!("cannot relativize {}: {e}", path.display()))?;
        let parts: Vec<String> = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        let name = parts.join("/");
        writer
            .start_file(name.clone(), options)
            .map_err(|e| format!("cannot add zip entry {name}: {e}"))?;
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read {name}: {e}"))?;
        writer
            .write_all(&bytes)
            .map_err(|e| format!("cannot write zip entry {name}: {e}"))?;
    }
    writer
        .finish()
        .map_err(|e| format!("cannot finalize the zip: {e}"))?;
    Ok(())
}

fn collect_files_recursive(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_files_recursive(&path, out)?;
        } else if path.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

fn verify_zip_contract(zip_path: &Path, contract: &[String]) -> Result<usize, String> {
    let file = std::fs::File::open(zip_path)
        .map_err(|e| format!("zip was not created: {}: {e}", zip_path.display()))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("cannot read the zip back: {e}"))?;
    let count = archive.len();
    let names: Vec<String> = (0..count)
        .filter_map(|i| archive.by_index(i).ok().map(|f| f.name().to_string()))
        .collect();
    for req in contract {
        let hit = names
            .iter()
            .any(|n| n.to_lowercase().ends_with(&req.to_lowercase()));
        if !hit {
            return Err(format!(
                "required file missing inside the zip: {req} — zip contains: {}",
                names.join(", ")
            ));
        }
    }
    Ok(count)
}

// ─────────────────────── STEP 9: SHA256SUMS + self-verify ───────────────────────

fn step_sha256sums(ctx: &mut RunCtx) -> Result<(), String> {
    let rel_dir = ctx.ws_root.join("target").join("release");
    let out_dir = ctx.installer_dir.join("Output");
    let zip_path = ctx
        .installer_dir
        .join("portable")
        .join(format!("AFRAIM72-portable-v{PORTABLE_VERSION}-win64.zip"));
    if !zip_path.is_file() {
        return Err(format!(
            "portable zip from STEP portable-zip is missing: {} — STEP sha256sums depends on it",
            zip_path.display()
        ));
    }
    let mut artifacts: BTreeSet<PathBuf> = BTreeSet::new();
    for dir in [rel_dir, out_dir] {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                let is_exe = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
                if p.is_file() && is_exe {
                    artifacts.insert(p);
                }
            }
        }
    }
    artifacts.insert(zip_path.clone());
    let ws = ctx.ws_root.display().to_string();
    let mut lines: Vec<String> = Vec::new();
    for artifact in &artifacts {
        let full = artifact.display().to_string();
        let rel = full
            .strip_prefix(ws.as_str())
            .unwrap_or(full.as_str())
            .trim_start_matches(['\\', '/'])
            .replace('\\', "/");
        let hash = sha256_file_hex(artifact)?;
        ctx.log("OK", &format!("{hash}  {rel}"));
        lines.push(format!("{hash}  {rel}"));
    }
    if lines.is_empty() {
        return Err("no artifacts found to hash — nothing built? (this should be impossible after build-release and portable-zip)".into());
    }
    let sums = ctx.ws_root.join("SHA256SUMS.txt");
    let mut bytes = Vec::new();
    for line in &lines {
        bytes.extend_from_slice(line.as_bytes());
        bytes.push(b'\n');
    }
    std::fs::write(&sums, bytes).map_err(|e| format!("cannot write {}: {e}", sums.display()))?;
    ctx.log(
        "OK",
        &format!(
            "SHA256SUMS.txt written: {} ({} artifact lines, UTF-8 no BOM, paths relative to the workspace root)",
            sums.display(),
            lines.len()
        ),
    );
    ctx.log("INFO", "self-verify: re-reading SHA256SUMS.txt and recomputing every line from disk (reverse read + compare)...");
    let back = std::fs::read_to_string(&sums)
        .map_err(|e| format!("cannot re-read {}: {e}", sums.display()))?;
    let valid: Vec<&str> = back
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
        .collect();
    if valid.is_empty() {
        return Err(format!(
            "SHA256SUMS.txt has no valid lines after write: {}",
            sums.display()
        ));
    }
    let mut ok_count = 0usize;
    let mut problems: Vec<String> = Vec::new();
    for raw in &valid {
        let t = raw.trim();
        let Some((hash, rest)) = t.split_once(char::is_whitespace) else {
            ctx.log("FAIL", &format!("self-verify FAIL (malformed line): {t}"));
            problems.push(format!("malformed: {t}"));
            continue;
        };
        let hash = hash.to_lowercase();
        let rel = rest.trim_start_matches('*').trim();
        let is_hash = hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit());
        if !is_hash || rel.is_empty() {
            ctx.log("FAIL", &format!("self-verify FAIL (malformed line): {t}"));
            problems.push(format!("malformed: {t}"));
            continue;
        }
        let target = ctx
            .ws_root
            .join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !target.is_file() {
            ctx.log(
                "FAIL",
                &format!(
                    "self-verify FAIL (missing file): {rel} -> {}",
                    target.display()
                ),
            );
            problems.push(format!("missing: {rel}"));
            continue;
        }
        let actual = sha256_file_hex(&target)?;
        if actual == hash {
            ctx.log("OK", &format!("self-verify OK: {rel}"));
            ok_count += 1;
        } else {
            ctx.log(
                "FAIL",
                &format!("self-verify FAIL (hash mismatch): {rel} expected={hash} actual={actual}"),
            );
            problems.push(format!("mismatch: {rel}"));
        }
    }
    if !problems.is_empty() {
        return Err(format!(
            "SHA256SUMS.txt self-verify FAILED with {} problem(s): {}",
            problems.len(),
            problems.join(" | ")
        ));
    }
    ctx.log(
        "OK",
        &format!(
            "self-verify PASSED: {ok_count}/{} lines recomputed from disk and matched",
            valid.len()
        ),
    );
    Ok(())
}

// ───────────────────────────── tests ─────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// The ps1-derived ordered list (BUILD-ON-WINDOWS.ps1 v3, STEP 0..8): the Rust
    /// step list must cover every ps1 step, in order, with the documented cross-check
    /// insertion between the test step and the iscc step.
    #[test]
    fn step_list_is_complete_and_ordered_against_the_ps1_runbook() {
        // (ps1 step number, ps1 title fragment, expected Rust step name)
        let ps1_steps: [(usize, &str, &str); 9] = [
            (0, "tool gates", "tool-gates"),
            (1, "verify source package sha256", "package-sha256"),
            (2, "cargo build --release --workspace", "build-release"),
            (3, "cargo fmt --check", "fmt-check"),
            (4, "cargo clippy", "clippy"),
            (5, "cargo test", "test"),
            (6, "iscc AFRAIM72-Setup.iss", "iscc-installer"),
            (7, "build portable package", "portable-zip"),
            (8, "SHA256SUMS.txt", "sha256sums"),
        ];
        assert_eq!(
            STEPS.len(),
            10,
            "9 ps1 steps + the documented cross-check step"
        );
        let rust_names: Vec<&str> = STEPS.iter().map(|s| s.name).collect();
        // ps1 0..=5 map 1:1 onto Rust 0..=5, in order
        for (i, (_, title, name)) in ps1_steps.iter().enumerate().take(6) {
            assert_eq!(
                rust_names[i], *name,
                "ps1 step {i} ({title}) must stay at index {i}"
            );
        }
        // the documented insertion
        assert_eq!(rust_names[6], "windows-cross-check");
        assert!(STEPS[6].title.contains("x86_64-pc-windows-gnu"));
        assert!(STEPS[6].title.contains("llvm-mingw"));
        assert_eq!(
            CROSS_CHECK_ARGS,
            [
                "check",
                "--workspace",
                "--all-targets",
                "--target",
                "x86_64-pc-windows-gnu"
            ]
        );
        // ps1 6..=8 map onto Rust 7..=9, in order
        for (ps1_idx, (n, title, name)) in ps1_steps.iter().enumerate().skip(6) {
            let rust_idx = *n + 1;
            assert_eq!(
                rust_names[rust_idx], *name,
                "ps1 step {ps1_idx} ({title}) must land at index {rust_idx}"
            );
        }
        // numbering is dense and the CLI names are unique (--only keys)
        for (i, s) in STEPS.iter().enumerate() {
            assert_eq!(s.num, i);
        }
        let mut uniq = rust_names.clone();
        uniq.sort_unstable();
        uniq.dedup();
        assert_eq!(uniq.len(), rust_names.len());
    }

    /// The exact gate commands the runbook pins (mission wording included).
    #[test]
    fn gate_commands_match_the_pinned_invocations() {
        assert_eq!(FMT_ARGS, ["fmt", "--all", "--", "--check"]);
        assert_eq!(
            CLIPPY_ARGS,
            [
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings"
            ]
        );
        assert_eq!(TEST_ARGS, ["test", "--workspace", "--no-fail-fast"]);
        assert_eq!(
            CROSS_LINKER_ENV,
            "CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER"
        );
        assert_eq!(CROSS_LINKER, "x86_64-w64-mingw32-gcc");
    }

    /// CLI selection logic: `--only`, numeric and name `--from`, and the full run.
    #[test]
    fn select_steps_covers_only_from_and_full() {
        assert_eq!(
            select_steps(None, None).unwrap(),
            (0..10).collect::<Vec<_>>()
        );
        assert_eq!(select_steps(Some("clippy"), None).unwrap(), vec![4]);
        assert!(select_steps(Some("nope"), None).is_err());
        assert_eq!(select_steps(None, Some("7")).unwrap(), vec![7, 8, 9]);
        assert_eq!(select_steps(None, Some("sha256sums")).unwrap(), vec![9]);
        assert_eq!(
            select_steps(None, Some("0")).unwrap(),
            (0..10).collect::<Vec<_>>()
        );
        assert!(select_steps(None, Some("10")).is_err());
    }

    /// The portable zip contract grows honestly with what was staged.
    #[test]
    fn portable_contract_tracks_staging() {
        assert_eq!(
            portable_contract(&false, &false),
            [
                "afraim72-cli.exe",
                "afraim72-webui.exe",
                "README-FIRST.txt",
                "web/index.html",
                "web/bridge-real.js"
            ]
        );
        assert!(portable_contract(&true, &false).contains(&"afraim72-ui.exe".to_string()));
        assert!(portable_contract(&false, &true).contains(&"LICENSE".to_string()));
        assert_eq!(PORTABLE_VERSION, "0.1.0");
    }

    /// Integration smoke: the cheapest REAL step (fmt --check) runs green through the
    /// library API with a workspace-root parameter pointing at this real tree, and the
    /// report file it writes carries the step banners.
    #[test]
    fn cheapest_step_fmt_check_runs_green_on_this_tree() {
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let ws = manifest
            .parent()
            .and_then(Path::parent)
            .expect("crate lives at <workspace>/crates/afraim72-tools")
            .to_path_buf();
        assert!(
            ws.join("Cargo.toml").is_file(),
            "workspace root found at {}",
            ws.display()
        );
        let report =
            std::env::temp_dir().join(format!("a72-bw-smoke-fmt-{}.txt", std::process::id()));
        let mut ctx = RunCtx::new(ws, Some(report.clone()));
        assert!(
            run_step(&mut ctx, 3),
            "fmt --check must be green on the gated tree: {:?}",
            ctx.report
        );
        let written = std::fs::read_to_string(&report).expect("report written");
        assert!(
            written.contains("=== STEP 3: cargo fmt --check"),
            "banners land in the report"
        );
        assert!(written.contains("cargo fmt --check: clean."));
        let _ = std::fs::remove_file(&report);
    }
}
