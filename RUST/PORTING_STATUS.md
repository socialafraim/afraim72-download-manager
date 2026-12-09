# PORTING_STATUS.md — regenerated from the actual tree (R9, 2026-12-09)

> **Why this file keeps being rewritten:** the project's recurring audit failure
> class is documents claiming artifacts the tree does not have (R8 audit D-12,
> R9 agent B round). Every line below is measured on this tree at the R9 stamp.
> Nothing is inherited from another copy.

## What the tree actually contains (measured 2026-12-09, R9)

- Workspace members (Cargo.toml): `crates/afraim72-core`, `crates/afraim72-cli`,
  `crates/afraim72-webui`, `crates/afraim72-ui` — and since R10 also
  `crates/afraim72-web-assets`, `crates/afraim72-ext-assets`,
  `crates/afraim72-tools` (seven at the R10 stamp).
  `tools/` no longer holds a script: its `gen_strings.py` became the
  `afraim72-tools` crate with four bins (see the R10 section below);
  the R9 statement "`tools/` holds one script and is NOT a crate" described
  the R9 stamp and is superseded by that section.
  The old empty `crates/a72-move-escape` directory was removed at R9 (it was
  never a workspace member and contained nothing; the "2 passed" tests named
  after it in an older gate line are actually afraim72-cli's, in
  `crates/afraim72-cli/src/main.rs`).
- `afraim72-core/src/lib.rs` declares **69 `pub mod`** (first `app_events`,
  last `yt_dlp`, plus the test-only fixture module content). Count it:
  `rg -c '^pub mod' crates/afraim72-core/src/lib.rs` → 69.
- Tests at the R9 stamp (raw lines, this source state):
  `ok. 2 passed; 0 failed` (afraim72-cli) ·
  `ok. 765 passed; 0 failed; 2 ignored` (afraim72-core) ·
  `ok. 17 passed; 0 failed` (afraim72-webui)
  — **784 passed / 0 failed / 2 ignored** total.
- Gate: `cargo fmt --all -- --check` EXIT=0 ·
  `cargo clippy --workspace --all-targets -- -D warnings` EXIT=0.
- Windows: `cargo build --release --target x86_64-pc-windows-gnullvm
  -p afraim72-cli -p afraim72-webui` EXIT=0 with llvm-mingw
  (linker `x86_64-w64-mingw32-gcc`). The R8-H "x86_64-pc-windows-gnu cargo
  check EXIT=0" was a CHECK (no link); R9 proves the full LINK and produces
  real PE32+ binaries. Why gnullvm: llvm-mingw ships compiler-rt/libunwind,
  not libgcc, and the GNU target links `-lgcc` — gnullvm is the Rust target
  made for llvm-mingw. Binaries + hashes are in README.md and
  `installer/portable/SHA256SUMS`.
- The C# parity harness does not exist here; no parity evidence is claimed.

## Round history (what closed when)

- R8 audit closures D-1..D-15 and owner defects #1/#4/#5/#6/#7: see
  `KNOWN_BUGS.md` (each with its test names).
- R8-G live-run fixes (probe 206 total, duplicate-resume arming, HLS wiring)
  and R8-H package closure: see `KNOWN_BUGS.md` and `PROGRESS_LOG-R8.md`.
- **R9 (this stamp) — the multi-agent round:** four review agents (code,
  docs-truth, live-QA, package) reviewed the sealed R8-FIXED package; two fix
  agents closed the findings; every fix is red-before-green. Fixed: all-pump
  failure → Failed; HLS resume double-extension; FTP/HLS zombie re-launch;
  FTP/HLS symlink confinement; cross-URL (folder,file_name) uniquify;
  206-without-Content-Range honesty; redact @-tail; assemble fsync; zero-byte
  symlink refusal; pre-epoch stamp clamp; short probe budget at automatic
  seams; WebUI serves SANITIZED items; settings sanitizer masks real secrets;
  bridge /ping keys honest + /pair implemented. See `KNOWN_BUGS.md` R9 section
  for the exact list and remaining open items.

## R10 language conversion (measured on this tree, in progress)

- Principle: every piece of authored program logic is Rust. Anything found in
  another language is converted to Rust with zero behavior change ("as if
  untouched"). Browsers and Inno Setup impose their own input formats
  (manifest.json / .iss / html / css / js), so those ship as byte-identical
  assets generated from Rust, and their decision logic is additionally ported
  to Rust with parity tests.
- Three crates were registered this round (workspace now has seven members):
  - `crates/afraim72-web-assets` — single source of truth for the 9 WebUI
    files in `installer/bin/web` (666,909 B per set); embedded via
    `include_bytes!`, emitted byte-identically, byte-identity pinned by tests.
  - `crates/afraim72-ext-assets` — same pattern for
    `installer/extension/2.6.0/{chrome,firefox}` (13 files per browser; the 12
    non-manifest files are byte-identical across the two browsers; only
    `manifest.json` differs: chrome MV3 1,554 B vs firefox MV2 1,244 B).
  - `crates/afraim72-tools` — four bins replacing the former non-Rust tools:
    `a72-gen-strings` ← `tools/gen_strings.py`,
    `a72-lt-loopback-multifile` ← `crates/tools/lt_loopback_multifile.py`,
    `a72-build-windows` ← `installer/BUILD-ON-WINDOWS.ps1`,
    `a72-webview2-check` ← the PascalScript `[Code]` section of
    `installer/AFRAIM72-Setup.iss` (the `.iss` itself stays as Inno config).
    The three former source files are deleted this round by the conversion.
- Conversion status (measured): the implementation landed in commit `316df4e` —
  the four `a72-*` bins are real code with tests (19 test cases in
  `afraim72-tools`), the two assets crates carry their embed/emit code and the
  byte-identity/parity tests, and the three former source files
  (`tools/gen_strings.py`, `crates/tools/lt_loopback_multifile.py`,
  `installer/BUILD-ON-WINDOWS.ps1`) are DELETED from the tree — the mapping
  list above is the historical ledger of what they were, not a claim that they
  still exist. The audit in `agentqa/LANG-AUDIT-R10.md` pins its snapshot
  numbers to the pre-deletion instant (184 files / 95 non-Rust-code rows) and
  carries dated delta notes with the post-deletion measurement (216 files /
  97 `.rs` / 0 non-Rust sources) — read both together.

## Honest open items (not fixed, not claimed)

- MAJ-7 (full fix): probes can still run under the engine Mutex on explicit
  user `start()` paths (15 s budget); the AUTOMATIC seams got a 3 s budget.
  A fully out-of-lock probe is an architectural change, recorded, not done.
- R7-order items still open: R7-1 (extension linkFilter/chrome.downloads),
  R7-6 (ListQuery sort/pagination), R7-8 (settings backup/export),
  R7-9 (thumbnails). Partial: R7-3/R7-4/R7-5/R7-7 (see agent B report in
  `agentqa/reports/B-docs-truth.md` inside the package).
- KNOWN_BUGS #1 (Ef2Import UTF-16-first) kept for C# parity — owner decision.
