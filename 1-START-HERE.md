# AFRAIM72 Download Manager — ALL-IN-ONE **v2 (RUST EDITION)**

> **For the owner:** this single package contains everything. Send it as-is to the AI
> (or drop it whole into an agentic tool like Cursor).
> **For the AI:** start with `8-MASTER-BUILD-PLAN-RUST.md` (the everything-file,
> Arabic + EN appendix contract), then `0-START-HERE-V2.md`, then
> `7-V2-DELTA-SHEET.md`, then the kit specs 00–03 and `2-AI-REBUILD-PROMPT.txt`
> (STAGE 10 binding) with the v2 notes at their top.
> **Basis (owner, 2026-11-30):** «صحيح البرنامج هنبنيه من الصفر كامل بالغه rust» —
> from-scratch Rust (`afraim72-core` + `afraim72-ui`). **Primary target: Windows 10 & 11.**
> This v2 supersedes the v1 package; every change is itemized in `7-V2-DELTA-SHEET.md`.

---

## Package Contents — In Order

| # | Path | What it is | Who uses it |
|---|---|---|---|
| 0 | `0-START-HERE-V2.md` | v2 map: read order, fixed precedence, what changed, first step | Both — read first |
| 1 | `1-START-HERE.md` | This index | Both |
| 2 | `2-AI-REBUILD-PROMPT.txt` | **The 10-stage rebuild contract (English)** — STAGE 10 owner feature-parity baseline is BINDING (64 conns, robust links/servers, native torrent tab, extension launches the app, batch summary, power safety, keyboard, simplified UI, multi-DPI). Carries the v2 note + fixes | The AI |
| 3 | `3-AI-EXECUTE-PROMPT.txt` | Execution prompt — the mandatory per-screen comparison loop (v2 note: M0→M6, 03 timings) | The AI (optional) |
| 4 | `4-AI-KICKOFF-MESSAGE.txt` | Kickoff message (v2 note: Rust UI engineer, not WPF) | The AI (optional) |
| 5 | `5-LIVE-PROTOTYPE-AFRAIM72-UI.html` | The live prototype — the declared v1 mirror of the kit prototype: it differs from the kit copy ONLY in the declared edit lines (7-DELTA §C9/§K-C9 + §J + §L + §N + §O + §Q + §R = +547/−48 declared lines). Official reference = kit copy | Both — open in a browser |
| 6 | `6-EXTENSIONS-GUIDE.md` | **Connector 2.5 complete guide** — signed bridge (7272), 352px popup ×3 tabs, Pill/Tab, §13 roadmap (14 binding items), §14 v2 review | Both |
| 7 | `7-V2-DELTA-SHEET.md` | **NEW — the authoritative v1→v2 amendment sheet** (authority overrides, new contract items, applied kit edits, verified baseline) | The AI — binding |
| 8 | `8-MASTER-BUILD-PLAN-RUST.md` | **NEW — the everything-file**: recorded owner decisions, embedded visual/motion contract, full functional contract, approved additions, engine discipline, phases 0–6, gates, gui&ui review summary, packaging | Both — the master plan |
| 9 | `9-GUI-UI-REVIEW.md` | **NEW — the owner-requested gui&ui review** (Arabic): what was found & fixed in v2, add/improve/modify suggestions with placements | Owner + AI |
| 10 | `AFRAIM72-AI-Build-Kit/` | **The official package (v2-corrected):** specs 00–03 + `src/` (7 files, re-synced to prototype: #dlg-delete, #lookGrid, language submenu, real export/import, 64-conn, reduced-motion, dark-contrast fix) + `prototype/` + 38 captures `shots/` (all 1680×1000 — the §K2 exceptions closed in v2.8; 31 prototype captures (incl. 33-pairwizard) + the 3 preview-sheet captures 30/31/32 from `snapshots/extension-ui-preview.html` + the 4 REAL-BUILD captures 34..37 shot from `12-EXTENSION-MV3/chrome` files themselves) + assets (3 SVG logos + 42 animation files) | The AI — source of truth |
| 11 | `Research/` | **NEW — the research base:** DOWNLOAD-MANAGER-MASTER-HANDOFF (45 feature cards, anti-patterns, licenses) + research-notes (4 products inspected at source, clean-room map §7) | The AI — clean-room evidence |
| 12 | `Docs/AFRAIM72-Visual-Guide.pdf` · `AFRAIM72-Animations-Catalog.pdf/.docx` · `README.md` | Human references (the machine authorities are 02/03 and src) | Human reference |
| 13 | `0-FULL-BUILD-RUST-ZERO-TO-END.md` | The build-from-zero roadmap — every step anchored to its file/section (read FIRST with 0-START) | The builder AI |
| 14 | `10-UI-TRACEABILITY.md` | Every documented surface ↔ its GUI shape + status (the v2.10 answer to «anything written with no UI shape») | Coordinator + builder |
| 15 | `11-COMPARISON-DETAILED.md` (+ mirror `AFRAIM72-COMPARISON-DETAILED.md`) · `8-MASTER-BUILD-PLAN-RUST.md` (+ mirror `AFRAIM72-ALL-IN-ONE-V2-RUST.md`) | The 8-sender comparison + the master Rust build plan (byte-identical mirrors) | Coordinator |
| 16 | `important do.txt` · `LICENSE` · `verification/` · `snapshots/` · `7-EXTENSIONS-PACKAGE/` · `_extract_*` | Truth ledger · Apache-2.0 · verify script + raw log · preview sheets · the declared v1-era extension reference (read-only) | Coordinator |
| 17 | `12-EXTENSION-MV3/` | **NEW (v2.10 completion — owner word «اعملهم»): the REAL MV3 build of §15** — manifest on the §0 model (+ documented amendments A-1/A-2), background (HMAC bridge client, state machine, §15.4 badge, §5+§15.5 menus incl. the owner-approved sub-menu, §13-1 chain), popup 352×520 (five honest strip states, literal empties, full/part slice, wizard screens 2/3), options §15.7 (five real sections), README-V2 (law + wire amendments) — live shots 34..37 | The AI — build from here, never from 7-EXTENSIONS-PACKAGE (read-only) |
| 18 | `13-RUST-LIVE-EXPERIMENT/` | **NEW (v2.10-R5 → R6 → R7 → R8 → R9 — the executor's live experiment + the competitor-harvest rounds):** README-V2 (R7 header) · `PROGRESS-R7.md` (the R7 record: 4 paired-agent cycles + cross-reviews + the live run) · `LIVE-RUN-LOG.txt` (raw L1..L41 — real downloads SHA-256-verified, kill+resume watermarks, full signed BRIDGE-API session incl. the announced 7272→7273 hop, sintel infohash matching the canonical published value; R7: sidecar auto-detection, real-internet mirror failover, live Digest, live throttle + the live-caught range-lying guard, **100MB kill→resume→resume across THREE processes completed with the exact published hash cc844cac…**, the extended bridge session (categories/tags/search/a72list/trash-restore/speed-windows/watched/rss-rules), live loss report (33 spans · 48.9%) + sweep, token-file H-19) · `PORTING-MAP.md` (built vs not-built, every gap named — +§6/§7/§8 for the five R7 modules) · `GATE-ROUND32.log` (198/198 — fmt 0 · clippy -D warnings 0; replaces GATE-ROUND28.log) · `source/` (the buildable 100% Rust tree: afraim72-core — 17+2 src modules incl. the R7 organize/listio/rssrules/watched/md5 AND the R8 batch/ef2 — + afraim72-cli + 10 test suites incl. r8_engine_gate + common + tools) **R8 (2026-12-03 — the seven-competitor live harvest):** `PROGRESS-R8.md` (opened sources + Approval Record + 4 cycles) · `GATE-R8.log` (**261/261** — fmt 0 · clippy -D warnings 0; GATE-ROUND32 198/198 stays historical) · LIVE-RUN-LOG extended with **L42..L50** (duplicate policies ask/resume/numbered · runtime settings routes · the on-complete hook REALLY fired with {path} substituted · add-batch + cap · ef2 export/import with headers_dropped disclosure · mid-flight URL change completed 6.9s · /stats · **stop-keep: live.bin finalized 348,160 bytes on disk** · soft header checksum) + TWO live-caught defects fixed red/green (silent-stream pause hang · EOF-less sidecar wait; the ureq Request-.timeout-replaces-read-timeout law documented) **R9 (2026-12-03 — the SECOND harvest of the same seven links):** `PROGRESS-R9.md` (3 research pairs → 96 candidates → P4 code-verified every candidate → 11 features approved & implemented · review defects D1–D13 fixed red/green · the L51 disk_name law) · `GATE-R9.log` (**355/355** — fmt 0 · clippy -D warnings 0 · ONE sanctioned FFI extern site: the statvfs shim; GATE-R8 261/261 and GATE-ROUND32 198/198 stay historical) · `source/tests/r9_gate.rs` (38 tests) · `source/THIRD_PARTY_NOTICES` (114 crates) · `source/tools/live_servers_r9.py` + `bridge_client_live_r9.py` · LIVE-RUN-LOG extended with **L51..L61** (web-page refusal zero bytes then 43-byte override on disk · 403 banned retry_after_secs:600 · disk_free byte-identical with df · through-proxy sha ce7a3866… · SIGKILL at 45% → journal adopted → 64MiB SHA MATCH) · PORTING-MAP +§11/§12 — the folder now holds **53 files** measured from disk (40 at R7, 47 after R8) | The AI/owner — run it, then continue the phases |

---

## Reference Precedence on Any Conflict (Fixed — Never Violate)

```
1) STAGE 10 + 7-V2-DELTA-SHEET.md
2) prototype/AFRAIM72-UI.html            (markup authority)
3) AFRAIM72-AI-Build-Kit/src/            (JS/CSS behavior — re-synced in v2)
4) shots/*.png                           (visual comparison)
5) documentation
Animation timings: 03-ANIMATIONS.md EXCLUSIVELY.
Constants: 64 connections · dlg-addurl 780px · 30 data-shot values (v2.10 §O — were 29 after v2.8 §L) · app 1500×942 · dlg-pairwizard 660px.
```

## Golden Laws (Summary — Details in the Prompts, Docs and 8-MASTER §0/§12)

- Literal 1:1 matching — redesign or "improvement" is forbidden; STAGE 10 + the delta
  sheet win where they speak.
- Tokens are law: background `#EDEFF7` · navy `#0A1E41` (only on LIVE SPEED + bottom
  bar + Setup sidebar + dark themes) · blue `#1B70DB` · Segoe UI ·
  `cubic-bezier(.22,.75,.25,1)` · `--t1/--t2/--t3` = 160/260/420ms, and every non-catalog duration exactly as the 03 §1 table (win-in/bar-in 500ms · ctx-in 180/160 · toast-in 500/350 · fade-up 0.3–0.4s · spin 0.8s · blink 1s steps(1)).
- The captures in `shots/` are the final visual reference — every screen is compared
  with its capture (pixel-compare loop + PrintWindow/PW_RENDERFULLCONTENT in Rust)
  before moving to the next.
- The 21 animations are implemented with their exact names and durations from
  `03-ANIMATIONS.md` (the single authority — v2).
- Official About links: YouTube `@afraim72` · Facebook `afraim72` · GitHub `Afraim72` ·
  InstaPay `ipn.eg/S/afraim70/instapay/2v4YXN` + `afraim70@instapay`.
- The dual minimize is mandatory: minimize the download only (window stays open) and
  minimize the window only (download keeps running in the pill).
- **Functional reality:** the app never fakes an outcome — probes before claims, real
  handshakes before "Connected", real files behind Export/Import, success only after
  the work is done. In Rust this is enforced by explicit-error RPCs + ui_claims gate.
- **Truth law for reports:** raw `test result:` lines + raw parity line or it didn't
  happen. Gate (`gate.sh` + `parity.sh`) before every commit on `rust-port`.
- **Clean-room:** behavior specs + public standards only; competitor code/strings/
  icons/keys are never copied (Research §7 is the protected-vs-rebuildable map).
- **Assists policy (owner D4, recorded):** yt-dlp/FFmpeg downloaded on demand +
  SHA-256 verified against published sums; "bundled" is an optional non-default item.

## One Single First Step

Read `8-MASTER-BUILD-PLAN-RUST.md` §12 → finish **Phase 0** (batch-6 item 7: honest
RPCs + Inno installer + porting-closure + tray capture + start of screen comparison),
**adopting this v2 package as the kit reference inside `afraim72-ui`** (re-verify the
a72:// byte-for-byte test after the swap) → then Phase 1 screen-by-screen.
