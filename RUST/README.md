> ## 0.1.0 — read this before anything below
>
> The version of this build is **0.1.0** (owner decision, 08:56). Everything below was
> written at the R9 stamp and describes that older state; its numbers are history, not this
> build's numbers. This build's numbers live in the CI runs, and this file does not restate
> them.
>
> **What the 0.1.0 installer ships:** `afraim72-webui.exe` (the local interface you open in a
> browser) and `afraim72-cli.exe` (headless, `--mcp`, `--native-host`). That is the entry
> point the Start-menu shortcut opens.
>
> **What it does not ship: the native desktop shell.** `crates/afraim72-ui` is still a stub:
> on Windows it prints "restore the full tao+wry body from the owner tree before shipping"
> and exits 3, and the crate is `windows_subsystem = "windows"`, so a user who double-clicked
> a shortcut to it would see nothing at all. The installer's entry point therefore stays on
> `afraim72-webui.exe`, and `crates/afraim72-core/tests/repo_hygiene.rs` fails if the
> installer is ever pointed at a stub. The shell moves to `afraim72-ui.exe` in the same
> commit that gives it a real body.

# AFRAIM72 — Rust port (R9 stamp, 2.19.0)

This folder is the AFRAIM72 download-manager Rust workspace (version **2.19.0**,
the R8/R9 line; the 2.18.x desktop-shell lineage lives in the owner's tree).

What is here (all measured on this tree, 2026-12-09):

- Workspace members: `crates/afraim72-core` (69 `pub mod` engine/library modules),
  `crates/afraim72-cli` (headless CLI + `--mcp` + `--native-host` + install actions),
  `crates/afraim72-webui` (local HTTP interface server + browser bridge),
  `crates/afraim72-ui` (desktop-shell stub — the real tao/wry body lives in the
  owner's 2.18.x tree; the stub is NOT shipped, and the installer must not point at it:
  see the 0.1.0 note at the top of this file).
- Gate (raw `test result:` lines at the R9 stamp, this exact source state):
  `cargo fmt --all -- --check` EXIT=0 ·
  `cargo clippy --workspace --all-targets -- -D warnings` EXIT=0 ·
  `cargo test --workspace --no-fail-fast` →
  `ok. 2 passed; 0 failed` (cli) + `ok. 765 passed; 0 failed; 2 ignored` (core)
  + `ok. 17 passed; 0 failed` (webui) — **784 passed / 0 failed / 2 ignored**
  (incl. the round-3 cross-review closures `an_hls_output_colliding_with_a_different_items_target_is_uniquified`
  and `the_all_pump_failure_fold_clears_the_stale_live_counters`).
- Windows binaries at the R9 stamp (cross-built with llvm-mingw via the
  `x86_64-pc-windows-gnullvm` target, `cargo build --release --target
  x86_64-pc-windows-gnullvm -p afraim72-cli -p afraim72-webui` EXIT=0):
  `installer/bin/afraim72-cli.exe` 5,346,816 B ·
  sha256 `92a16534119bb48c3c33a2655076878b580c4a6cdb8decbd448263a234cb5cb7`,
  `installer/bin/afraim72-webui.exe` 9,183,232 B ·
  sha256 `cba03c6c3f4868ae7904b7de5fe0fa21e06652b18032401a607bc3b662d1ee4f`
  (both PE32+ with the longPathAware + UTF-8 manifest embedded and the 2.19.0
  string inside; copies under `evidence/afraim72-*-win64-R9.exe`).

Read in this order: `PORTING_STATUS.md` (what the tree is and is not),
`KNOWN_BUGS.md` (parity bugs kept + R9 closures), `DIFFERENCES.md`,
`DECISIONS.md`, `MAPPING.md` (module inventory), `PROGRESS_LOG-R8.md`
(round history incl. the R9 multi-agent round).
There is no C# tree, no parity harness and no gate.sh script in this sandbox —
no document here claims differential C# parity; the tests are the evidence.

## RUST-ONLY SOURCE RULE (R10)

Measured and classified in `agentqa/LANG-AUDIT-R10.md` (184 files / 89
`*.rs` at its 02:57 UTC snapshot; after the conversion landed in commit
`316df4e`: 216 files / 97 `*.rs` / 0 non-Rust sources — the audit's dated
delta notes carry the fresh measurement). The rule this tree now follows:

- **All program logic is Rust.** Every piece of authored logic lives in the
  workspace crates; the former Python/PowerShell tools are now the four
  `a72-*` Rust bins of `crates/afraim72-tools` (`a72-gen-strings`,
  `a72-lt-loopback-multifile`, `a72-build-windows`, `a72-webview2-check`),
  and their old sources (`tools/gen_strings.py`,
  `crates/tools/lt_loopback_multifile.py`, `installer/BUILD-ON-WINDOWS.ps1`)
  are deleted (landed in commit `316df4e`; the conversion ledger in
  `agentqa/LANG-AUDIT-R10.md` keeps the historical record).
- **All shipped JS/HTML/CSS assets are Rust-generated.** The 9 WebUI files
  (`installer/bin/web`, 666,909 B per set) and all extension files
  (`installer/extension/2.6.0/{chrome,firefox}`, 13 files each) are embedded
  in and emitted byte-identically from `crates/afraim72-web-assets` and
  `crates/afraim72-ext-assets`; byte-identity is pinned by tests inside those
  crates. **Do not hand-edit the shipped assets** — edit the crate-side copy
  and re-emit (the crates are the single source of truth; the emitted files
  must come out byte-identical or the tests fail).
- **Browsers and Inno impose their input formats.** `manifest.json` and the
  `.iss` are the formats chrome/firefox/Inno physically require; they are
  classified as CONFIG, their decision logic (the Setup.iss `[Code]` WebView2
  check, and the JS decision logic in the web kit and the extension) is
  mirrored in Rust — parity-ported into `afraim72-tools` and the two assets
  crates and covered by parity tests there.
- Zero behavior change is the conversion contract: assets are emitted
  byte-identically (sha256-equal — the audit measured all web-kit copies
  identical 9/9 and the 12 shared extension files identical chrome↔firefox),
  and the ported logic is tested against the same observable decisions as the
  former sources.
