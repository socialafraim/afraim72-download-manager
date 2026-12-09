# Task 3-b — afraim72-ext-assets (implementation report, R10)

Agent: extension-assets implementation (single run, no resume needed).

## Scope honored
Only `crates/afraim72-ext-assets/**` + a short "GENERATED FROM RUST (R10)" section appended to `installer/extension/2.6.0/README.md`. Verified via `git diff --numstat`.

## What the crate does
- Embeds 26 files (chrome 13 + firefox 13, incl. icons) via include_bytes!; `ext_assets()` + `emit_ext(dest_root)`; CLI emit/verify/list.
- src/parity.rs: 23 ports / 33 parity tests of content.js, background.js, popup.js, a72_overlay.js decision logic — classify_url kinds/labels, fileNameOf, pageLinks eligibility+dedupe+300 cap, quality tiers, video visibility floor (40×40), pill placement math, badge map, rpc reply classification, nonce/stamp shapes, the full 13-arm message router, bridgeStatus staleness (>3 s), launch/ensure decision tree, context-menu URL priority, add payload `{url, referer, autoStart:true}`, link groups, state chips, size labels, pause/resume targets, origin patterns, overlay actionable-URLs/TTL/placement.
- Server cross-checks (honest, via afraim72-core dev-dep): add payload fields pinned against `browser_api.rs::add_rpc`; stamp window pinned against `bridge_signing` constants; exit RPC method names tied to browser_api.rs dispatch.

## Skipped (DOM/browser-API-bound, documented in parity.rs header)
walkDeep/collectVideoElements/MutationObserver wiring, native/protocol launch ports, scripting-API injections, fetch in rpc, storage.local, tabs.query/messaging, permissions.request, closed-shadow-root DOM writes, clipboard, rAF/interval wiring.

## Verification (raw lines)
```
test result: ok. 39 passed; 0 failed (parity lib)
test result: ok. 2 passed (tests/byte_identity.rs)   /  ok. 2 passed (tests/tree_parity.rs)
test result: ok. 0 passed (bin)  /  ok. 0 passed (doc-tests)
```
= 43/43 green. fmt clean; clippy -D warnings clean (7 findings fixed en route).
- Byte identity: md5 diff at copy time 26/26 identical; live test walks the installer tree (names+bytes both directions); CLI verify → "26 identical, 0 mismatched, 0 missing", exit 0; 1-byte drift → MISMATCH exit 1.
- Recorded observations (report-only): 403 semantics can be imprecise for banned/non-loopback peers (cosmetic); the 2.6 extension sends no X-A72-Signature (TokenOnly mode, consistent with the ms-stamp window); the pageLinks `{2,5}` ext regex can never match `.torrent` (a faithfully-ported live JS quirk).

VERDICT: SATISFIED
