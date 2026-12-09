# AFRAIM72 Download Manager — AI Handoff Package (Build Exactly What Is Here)

> **One rule governs this kit:** the AI must implement the visual result **literally 1:1** from the attached source — without "improving" it or changing colors or inventing a new design. Everything needed is here: the actual code + the live prototype + the captures + the specification.

---

## 1) Package Contents

| Path | What it is | Why it is here |
|---|---|---|
| `01-MASTER-PROMPT.md` | **The main prompt** — paste it first into any AI tool | The full execution contract: the product + the engines + the screens + acceptance conditions |
| `02-DESIGN-TOKENS.md` | The pixel-measured tokens sheet | The official numbers reference: colors, sizes, shadows, animations |
| `03-ANIMATIONS.md` | **The complete technical catalog of the 21 animations** | Per animation: what it does, where it appears, its in-code line position, dimensions, properties, literal code + a 2x image and GIF in `assets/animations/` |
| `src/` | **The complete actual implementation code** (7 CSS/HTML/JS files) | This is "what is here" that the AI must implement literally — not a description, the code itself |
| `prototype/AFRAIM72-UI.html` | The live interactive prototype (single file — 30 screens, 31 captures incl. the 26-B states shot + the three v2.8 surfaces + the v2.10-completion pairing wizard) | **The visual source of truth** — open it in a browser and watch every screen alive |
| `shots/01..37-*.png` | 38 captures at 1680×1000 (31 prototype + 3 extension shape + 4 REAL-BUILD shots 34..37 from the `12-EXTENSION-MV3/chrome` files themselves — connected state EARNED by a real HMAC handshake against a BRIDGE-API-faithful test bridge with an honestly-EMPTY queue; raw log VERIFY-LOG round 14) | The fixed reference for comparison and QA — **exception (v2.6, 7-DELTA §J2):** the *strings* «8 of 32 / 1–32 / 8/32» (shots 05, 08, 20, 22, 11-blink preview), «MonoTorrent» in the Add-torrent subtitle (shot 03), and «Connector 2.4.1» (shots 12, 25) are v1 leftovers superseded by the v2 contract (64 connections · AFRAIM72 BT engine · Connector 2.5). Shot 18-about keeps the old engine chip + the bridge chip «Bridge 2.4.1» — the build shows the first-party engine name there (01-MASTER §6), the bridge chip version stays as written. Do not pixel-compare those specific strings; everything else in the captures stays the pixel authority. **v2.8 (7-DELTA §L):** the §K2 exceptions are **closed** — the `26-*` pair was re-shot at **1680×1000** and `23-empty.png` now shows the real forced empty state; new captures `27-set-rss.png` / `28-stats.png` / `29-torrentdetails.png` cover the three owner-adopted surfaces. **v2.10 (7-DELTA §N):** captures `30-extension-popup.png` / `31-extension-states.png` / `32-extension-wizard-options.png` render the extension UI shape from `snapshots/extension-ui-preview.html` (guide §15) — the prototype itself keeps its 31 captures (incl. 33-pairwizard). **v2.10-completion (7-DELTA §O):** `34-extension-popup-real.png` / `35-extension-popup-connected.png` / `36-extension-options.png` / `37-extension-pairing.png` are shot from the REAL build files (`12-EXTENSION-MV3/chrome`) with a declared chrome.* test shim routing the real wire protocol — 38 files total, all 1680×1000 |
| `assets/afraim72-logo.svg` | Official standalone AFRAIM72 logo (gradient letter A + download arrow) | The origin logo used across all screens |
| `assets/afraim72-logo-lockup.svg` | The logo + app name lockup | For the Setup wizard, About and documentation |
| `assets/afraim72-logo-lockup-white.svg` | The dark-surface lockup (white text) | For navy/dark contexts |
| `assets/animations/` | 21 animation previews (2x PNG + live GIF per animation) | The visual proof of the 21 animations — cataloged in `03-ANIMATIONS.md` |

## 2) Inside `src/` — What Each File Is

```
src/
├─ styles-core.css      307 lines — tokens + base + frame + shell (paste first)
├─ styles-ui.css        449 lines — component library: buttons, cards, dialogs, tabs, context menu, toast + About updates card / update-result + remove-scope dialogs / 10 looks / dark themes
├─ styles-screens.css   390 lines — special-screen CSS: scheduler, settings, video, ext popup, torrent + content picker
├─ p1_shell.html        290 lines — structure: titlebar + nav pills + main window + dashboard + Help menu (3 Check-for-updates items)
├─ p2_dialogs.html      880 lines — dialogs: Add URL (starts EMPTY), Torrent, Torrent content picker, Progress, nospace, changed, About (real links + live GitHub updates card + #dlg-upd result), CLI, Statistics, Torrent details
├─ p3_panels.html       632 lines — panels: scheduler, settings 10 pages (incl. RSS + browser integration with Chrome/Edge/Firefox cards), video scene, torrent picker, minimon, context menu
└─ app.js             1,281 lines — live simulation + navigation + interactions + REAL GitHub update checks + REAL menus (language RTL switch, exports/import, remove scopes, layout, looks, themes, bridge verify, clipboard sense)
```

## 3) How to Use, Per Tool

### A) Cursor / Windsurf / Claude Code (agentic tools)
1. Open a new project and drop the whole kit folder into it.
2. Open the AI chat and paste the full content of `01-MASTER-PROMPT.md` as the first message (or as Project Rules / `.cursorrules`).
3. Write: **"src/ is the exact visual implementation. Port it 1:1. Start with M0."**
4. After each milestone, ask it to open `prototype/AFRAIM72-UI.html` and compare screen by screen with the matching capture from `shots/`.

### B) Plain chat (ChatGPT / Claude / Gemini)
1. Paste the full `01-MASTER-PROMPT.md`.
2. Then upload the `src/` files one by one (or paste them) in this order: `styles-core.css` → `styles-ui.css` → `styles-screens.css` → `p1_shell.html` → `p2_dialogs.html` → `p3_panels.html` → `app.js`.
3. Upload each screen's capture from `shots/` along with it and say: **"Build this screen to match the code and the capture"**.

### C) Very important — if the AI tries to "innovate"
Reply with this mandatory text (it also exists inside the main prompt):

> "Do NOT redesign. `src/` + `prototype/AFRAIM72-UI.html` + `shots/` are the approved, final visual specification. Reproduce them exactly: same tokens, same measurements, same copy (text), same animations. If anything is ambiguous, the prototype HTML wins."

## 4) Execution Order (Milestones) — Same Order as the Prompt

| Stage | Deliverable |
|---|---|
| M0 | Shell + tokens + dashboard with demo data — pixel-matching the prototype |
| M1 | Segmentation engine (64 connections + staging + If-Range) + Add URL + Progress |
| M2 | Scheduler + queues + quota + completion actions |
| M3 | Video engine (yt-dlp + FFmpeg + retry ladder + SRT + Arabic filenames) |
| M4 | Torrent/AFRAIM72 BT engine + DHT + HLS/AES-128 + clipboard monitor |
| M5 | Bridge + browser extension Connector 2.5 (Chrome + Edge + Firefox — v2 §F4/§J4) |
| M6 | 8 languages + RTL + 14 themes + tray + packaging (Setup/Portable/Source/Single) |

## 5) Final Acceptance Gate

Before you consider the work deliverable, confirm all of the following (full details in the main prompt §10):
1. The dashboard matches `shots/01-dashboard.png` — same cards, same numbers, same animations.
2. The **8-segment** progress bar with animated 45° stripes exists everywhere required.
3. Navy `#0A1E41` appears on: the LIVE SPEED card + the floating bottom bar + the Setup sidebar + dark themes and dark scene contexts (CLI terminal, video sky, Navy·dark theme chip) + navy micro-accents — the sanctioned set per 02 §1 (v2.7 wording alignment).
4. No color outside the approved family (one blue + neutrals + 3 status colors).
5. Resume continues exactly from the staging bytes, and an ETag change raises the "file changed" dialog.
6. Arabic flips the UI to RTL instantly without breaking any of the screens (the 30 data-shot surfaces; 38 captures total).
7. The 14 themes switch live and only touch the `--acc` family.
8. FUNCTIONAL REALITY: probe-before-download, real bridge handshake, real clipboard copy, real GitHub Releases update checks (app · yt-dlp · FFmpeg), and MENUS NEVER LIE — language applies live (RTL flip), exports write real files, import reads real files, remove offers list/folder/both scopes, Add URL starts empty, 10 looks + 14 themes persist.
9. STAGE 10 feature-parity baseline of 2-AI-REBUILD-PROMPT.txt is delivered (64 connections, robust links/servers, native torrent tab, extension launches the app, batch summary, power safety, keyboard shortcuts, simplified UI, multi-DPI).
10. RUNTIME RELEASE TESTS R1–R4 pass and are recorded in `RELEASE_TEST_REPORT.md` (1 GB multi-segment SHA-256 match · internet-cut resume · abrupt kill + reopen · 5 parallel) — contract adopted in v2.10 from sender S7 Addition-D; text: `0-FULL-BUILD-RUST-ZERO-TO-END.md` §10.

**If any item fails → the work is not deliverable.** Go back to the live prototype and compare by the pixel.
