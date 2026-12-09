# Task 3-a — afraim72-web-assets (implementation report, R10)

Agent: web-assets implementation (resumed once after a mid-work timeout; finished and verified by 3-a2).

## Scope honored
Only `crates/afraim72-web-assets/**`. No root Cargo.toml, no other crate, no installer file touched.

## What the crate does
- Embeds all 9 shipped WebUI files (`installer/bin/web/`: index.html, p1_shell.html, p2_dialogs.html, p3_panels.html, app.js, bridge-real.js, styles-core.css, styles-screens.css, styles-ui.css) via `include_bytes!` (zero `include_str!`) — byte-exact copies under `files/web/`.
- `Asset { rel_path, bytes }` + `web_assets()` + `emit_web(dest_root)`; CLI `afraim72-web-assets emit <dest>` / `verify <dest>` (byte-compare, exit 0 only when identical).
- src/parity.rs (1691 lines): Rust ports of the pure decision logic of app.js + bridge-real.js — fmt helpers, JS numeric primitives (js_to_fixed/js_round/js_num_string), URL eligibility, filename derivation, EF2 import/export, chip/status mapping, adapt() engine adaptation, RPC envelope/reply parsing + 34 RPC method names, toast classifier, scheduler config, cadence constants.
- src/tests.rs (1333 lines, 46 tests) including the BYTE-IDENTITY PIN (`byte_identity_emit_matches_shipped_files`) and `verify_roundtrip_detects_drift_and_missing`.

## Verification (raw lines)
```
test result: ok. 46 passed; 0 failed; 0 ignored (lib)
test result: ok. 0 passed; 0 failed (bin)  /  ok. 0 passed (doc-tests)
```
- fmt --check clean; clippy -D warnings clean (no #[allow] anywhere).
- CLI: `verify installer/bin/web` → `verify: 9/9 identical`, exit 0. Drift (1-byte edit in a temp copy) → MISMATCH, exit 1; missing file → `8/9 identical`, exit 1.
- Parity deep-check by the finisher: all 1125 lines of app.js + 1782 lines of bridge-real.js traced line-by-line; every port verified faithful (incl. quirks: `pop()||"bin"`, `"undefined"` referer, 3-line EF2 stride, Math.round ties, case-sensitive `prototype` toast bucket).

VERDICT: SATISFIED
