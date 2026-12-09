# Task 3-c — afraim72-tools (implementation report, R10)

Agent: tools conversion (resumed once after a mid-work timeout; finished by 3-c2).

## Conversions delivered (all four bins)
1. `a72-gen-strings` ← tools/gen_strings.py — faithful port: serde_json escaping (= json.dumps ensure_ascii=False for &str), bidi replacement list 0x200E,0x200F,0x2066..0x2069,0x202A..0x202E → \u{…}, header + `pub static EN/AR` table shape, `en=N ar=M` to stderr. Plus a real round-trip fix (Rust \u{h…} → JSON \uXXXX incl. surrogate pairs) the python could not do. Golden tests on synthetic input.
2. `a72-lt-loopback-multifile` ← crates/tools/lt_loopback_multifile.py — same fixture (alpha=k%251, beta=255-(k%253), 20000/12768 B, spanning piece), real metainfo + SHA-1 piece hashes, a minimal real BEP-3 loopback HTTP tracker, real seed via TorrentManager::seed(), phase-1 SKIP beta (file never created, priority honored), phase-2 fresh leech → beta byte-exact; same print shape; `--timeout-secs`. LIVE RUN (twice): `RESULT: PASS`, exit 0, 0.455 s. Honest divergence documented: python used libtorrent as an independent peer; the port uses the native engine on both sides (cross-implementation seeding = future owner decision).
3. `a72-build-windows` ← installer/BUILD-ON-WINDOWS.ps1 (348 lines) — 10 ordered steps (cross-check insert at 6), fail-fast with the ps1's exact STOP line, WINDOWS-RUN-REPORT.txt with the same `[HH:mm:ss] [LEVEL]` format, portable-zip contract + SHA256SUMS self-verify, `--list/--only/--from/--report`. Step list pinned by test against the ps1 runbook; cheapest real step (fmt --check) runs green through the library API.
4. `a72-webview2-check` ← AFRAIM72-Setup.iss [Code] (L123-160) — OR over the three exact EdgeUpdate registry keys (pinned by test), the EXACT bilingual warning message (Evergreen URL + Arabic lines, CRLF shape tested), warn-never-block (exit 0 always), honest non-Windows probe (returns false, says so).

## Deletions + docs
`git rm tools/gen_strings.py`, `crates/tools/lt_loopback_multifile.py`, `installer/BUILD-ON-WINDOWS.ps1` (empty dirs removed). torrent_meta.rs comment now points at the Rust bin. BUILD-ON-WINDOWS.md rewritten to the Rust flow (steps/flags/env vars 1:1 with build_steps.rs, honest "where it runs" column).

## Verification (raw lines)
```
test result: ok. 9 passed; 0 failed (lib)
test result: ok. 0 (a72-build-windows) · ok. 4 (a72-gen-strings) · ok. 5 (a72-lt-loopback-multifile) · ok. 1 (a72-webview2-check)
test result: ok. 0 (doc-tests)
```
= 19/19 green. fmt clean; clippy -D warnings clean; `cargo check --workspace --all-targets` green.

NOTE (post-review): gate 4 (windows-gnullvm check) later caught one target-specific defect in this crate — `HKEY` is a raw pointer in windows-sys 0.61; fixed (`std::ptr::null_mut()`), gate re-run EXIT=0.

VERDICT: SATISFIED
