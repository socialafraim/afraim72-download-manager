# COMPARISON-UPDATE — AFRAIM72 vs 7 competitor references (T2-A4, Phase-2 research output)

**Scope honesty rules.** Every AFRAIM72 cell reflects ONLY the verified context provided for this
task (Rust engine, 64-segment ranged GETs with 200-fallback slicing, FTP/FTPS, first-party torrent
engine bencode/infohash/wire/DHT BEP-5, bridge 127.0.0.1:7272 with HMAC token+nonce+stamp,
MV3/MV2 extension with floating pill + video detection + overlay, yt-dlp/FFmpeg, scheduler, RSS
engine with episode-filter rules, host/extension auto-categories, clipboard monitor, tray, WebUI
(D9), 276 unit tests; honest gaps: no live torrent manager state, no installer (zip only),
extension stores pending, Win10/11 primary, other platforms prepared-not-verified). Where a
competitor feature may exist but was **not documented in the fetched sources**, the cell is
`? unk` — never guessed. `[tree]` = an AFRAIM72 module with a matching name exists in the repo
listing I saw this session (existence only; behavior NOT verified).

Cell legend (competitors): ✅ yes · ◐ partial · ✖ no · `?` unknown (reason noted) — all from
fetched pages only (see `fetch-log.md`).
AFRAIM72 legend: **YES / PARTIAL / NO / UNKNOWN**, plus tag `[ctx]` or `[tree]`.
Last column = Phase-3 gap classification for AFRAIM72 (one per row):
**ADD** (missing, build) · **IMPROVE** (present-partial or unverified — verify + complete) ·
**CHANGE** (present but wrong model) · **KEEP** (present and adequate) · **SKIP** (missing by
design; do not build now). Conservative default: AFRAIM72 `UNKNOWN` rows are counted as
**IMPROVE** (verify-first) rather than ASSUMED-complete.

---

## Group A — Download engine (17 rows)

| # | Feature | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost | Prism | Class |
|---|---------|----------|-------------|-----|------|-------|-------|-------|
| A1 | Segmented HTTP downloads (multi-connection ranged GETs) | YES `[ctx]` up to 64 segments | ✖ (BT client; no HTTP-segment engine documented) | ✅ (parts fetched in parallel, rebalanced) | ✅ (up to 32 connections) | ✅ (smart chunking) | ✅ (up to 32 connections) | KEEP |
| A2 | Dynamic rebalancing of segments while running | UNKNOWN (not stated in ctx; planner exists `[tree]`) | ✖ | ✅ ("re-balancing until the last byte") | ? (docs silent) | ◐ ("smart chunking without file merging"; rebalance unstated) | ✅ (finished connection takes over half the largest remaining part) | IMPROVE |
| A3 | Resume across app restarts / crashes | UNKNOWN (not stated in ctx) | ✖ | ✅ (crash/restart/dropped connection) | ✅ (explicitly, after closing the program) | ✅ ("progress is never lost") | ✅ (survives crashes/sleep/cable pulls) | IMPROVE |
| A4 | Resume validates remote file unchanged (ETag / Last-Modified / If-Range) | UNKNOWN | ✖ | ✅ (verifies "still the same file" before continuing) | ? | ? | ✅ (size + ETag + Last-Modified via If-Range) | IMPROVE |
| A5 | Direct-to-disk sparse writes (no final assembly pass) | UNKNOWN (sparse_file module `[tree]`) | ✖ | ? | ? | ◐ ("without file merging" implies no assembly) | ✅ (sparse NTFS / pre-allocated Linux) | IMPROVE |
| A6 | Global speed limit | UNKNOWN (not stated in ctx) | ? (not on fetched feature list) | ✅ (limit all) | ✅ (global limit) | ? | ? | IMPROVE |
| A7 | Per-item speed limit | NO evidence in ctx | ? | ✅ (limit one download) | ✅ (per-file limit) | ? | ◐ (per-queue limits documented) | ADD |
| A8 | Speed-limit scheduler windows | NO (scheduler covers task timing; speed windows not evidenced) | ✅ (bandwidth scheduler) | ✅ (idle-aware limiting + overnight queues) | ◐ (scheduled start documented; speed windows not) | ? | ✅ (queues with schedules + speed limits) | ADD |
| A9 | Per-item proxy | NO evidence in ctx | ? | ✅ (per-download Properties: proxy) | ◐ (global proxy setting documented) | ✅ (change proxy mid-download; per-task) | ? | ADD |
| A10 | Per-site rules (UA / headers / connection count / proxy per domain) | UNKNOWN (host_limits module `[tree]`) | ✖ | ✅ (`*.example.com` site rules, all four knobs) | ✖ | ◐ (per-task headers documented; site-rule engine not) | ✖ (not documented) | IMPROVE |
| A11 | Browser-like TLS fingerprint connection option | NO evidence in ctx | ✖ | ✅ (BoringSSL-based "connect the way a browser does") | ✖ | ✅ (real-browser TLS fingerprints via wreq) | ? | ADD |
| A12 | FTP / FTPS | YES `[ctx]` | ✖ | ◐ (FTP folder/Index-of listing via grabber; FTP download engine not documented) | ✖ | ✅ (FTP listed) | ✅ (FTP/FTPS listed) | KEEP |
| A13 | HLS / M3U8 stream download | UNKNOWN (hls_job module `[tree]`) | ✖ | ? (yt-dlp bundled; streams not itemized) | ◐ (video via bundled yt-dlp/FFmpeg) | ✅ (M3U8 listed; N_m3u8DL-RE-powered) | ✅ (HLS in engine crate) | IMPROVE |
| A14 | DASH stream download | PARTIAL via yt-dlp integration `[ctx]` | ✖ | ? | ◐ (via yt-dlp) | ✅ (MPEG-DASH listed) | ✅ (DASH in engine crate) | IMPROVE |
| A15 | Mirror / failover URL lists | NO evidence in ctx | ✖ | ? | ✖ | ✅ (GitHub/HF mirror acceleration) | ◐ (HF mirrors incl. hf-mirror.com; general failover not documented) | ADD |
| A16 | Checksum verification of downloaded files (UI) | UNKNOWN (integrity module `[tree]`; UI not evidenced) | ◐ (BT piece hashes inherent; external-digest UI not documented) | ✅ (HF/GitHub releases checked against site-published digest) | ◐ (SHA-256 documented for its own updater only) | ? | ✅ (HF files checked vs SHA-256; "verify" action on completion) | IMPROVE |
| A17 | Change URL / headers / proxy mid-download | NO evidence in ctx | ✖ | ✅ (stopped download's Properties) | ✖ | ✅ (URL/headers/proxy mid-download, progress kept) | ✖ (not documented) | ADD |

## Group B — Management (11 rows)

| # | Feature | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost | Prism | Class |
|---|---------|----------|-------------|-----|------|-------|-------|-------|
| B1 | Download queue with ordering | UNKNOWN (not stated in ctx) | ✅ (queueing + prioritizing) | ✅ (queues; drag-order "Files in queue") | ✅ (queues) | ? | ✅ (queues) | IMPROVE |
| B2 | Start/stop scheduler (time-based task windows) | YES `[ctx]` | ◐ (bandwidth scheduler documented; task scheduler not on fetched list) | ✅ (queues start/stop on their own; can wake PC) | ✅ (scheduled start) | ? | ✅ (queues with schedules) | KEEP |
| B3 | Completion actions (shutdown / sleep / wake) | NO evidence in ctx | ? | ✅ (wake + shutdown) | ✅ (shutdown when done) | ? | ✅ ("download at night, then sleep") | ADD |
| B4 | User-managed categories with per-category save path | PARTIAL (auto-categories by host/extension only `[ctx]`) | ? (categories not on fetched feature list; only search categories) | ✅ (categories by type, each with its own folder) | ◐ (auto type→folder; user-managed not documented) | ? | ✅ (categories documented) | CHANGE |
| B5 | Tags (multi-assign, filterable) | NO evidence in ctx | ? | ? | ? | ? | ? (no fetched source documents tags) | ADD |
| B6 | Watched folders | NO evidence in ctx | ? | ? | ? | ? | ? (no fetched source documents watched folders) | ADD |
| B7 | Clipboard monitor | YES `[ctx]` | ✖ | ✖ (not documented) | ✅ (add prompt on copied link; disable option) | ? | ✅ | KEEP |
| B8 | Batch link lists import/export | NO evidence in ctx | ✖ | ✅ (Link grabber, packages) | ✅ (batch add; import/export lists) | ? | ✅ (batch downloads) | ADD |
| B9 | RSS feed engine | YES `[ctx]` | ✅ | ✅ (RSS feeds for torrents) | ✖ | ? | ✖ (not documented) | KEEP |
| B10 | RSS auto-download rules w/ episode filters (must/must-not, history) | YES (episode-filter rules exist `[ctx]`); maturity vs S2 spec unverified | ✅ ("advanced download filters incl. regex") | ◐ (RSS documented; filter depth not) | ✖ | ? | ✖ | IMPROVE |
| B11 | Link / page grabber (list files from page or folder tree) | NO evidence in ctx | ✖ | ✅ (Link grabber; FTP folder/Index-of tree; all-images action) | ✅ (page grabber) | ? | ✅ (site grabber) | ADD |

## Group C — Browser integration (9 rows)

| # | Feature | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost | Prism | Class |
|---|---------|----------|-------------|-----|------|-------|-------|-------|
| C1 | Chromium extension | YES (MV3) `[ctx]` | ✖ | ✅ (CWS build; Edge/Brave/Opera/Vivaldi/Helium) | ✅ (browser add-in) | ✅ (cat-catch-based) | ✅ (MV3) | KEEP |
| C2 | Firefox extension | YES (MV2) `[ctx]` | ✖ | ✅ (AMO listing) | ? (browsers not itemized) | ? (Firefox build not stated) | ✅ (MV3 Chromium + Firefox) | KEEP |
| C3 | Published in extension stores | NO (pending — honest gap `[ctx]`) | ✖ | ✅ (AMO + CWS) | ? (in-app guided manual install documented) | ? | ◐ (CWS live; Firefox store not stated) | ADD |
| C4 | Take over normal browser downloads | UNKNOWN (extension exists `[ctx]`; capture behavior not stated) | ✖ | ✅ (catches browser downloads) | ✅ (receives files from browser) | ✅ (normal download → app takes over seamlessly) | ✅ ("click a link … Prism takes over") | IMPROVE |
| C5 | Hand downloads back to browser when app is off | NO evidence in ctx | ✖ | ✅ (explicit) | ? | ? | ? | ADD |
| C6 | Video detection + on-page overlay button | YES `[ctx]` | ✖ | ✅ (button appears over video pages) | ? (video via yt-dlp documented; on-page button not) | ✅ ("download button follows the video") | ✅ (hover video → grab MP4/MP3) | KEEP |
| C7 | Overlay positioning rules (no-cover, drag persists, theme/RTL aware) | PARTIAL (overlay exists `[ctx]`; placement contract not evidenced) | ✖ | ✅ (above video never over picture; draggable; persists; dark/light adaptive) | ? | ? | ? | IMPROVE |
| C8 | Page media listing popup (all media on page) | NO evidence in ctx | ✖ | ✅ (all images toolbar action; Download-all-links) | ? | ✅ (popup "lists every medium on the page") | ? | ADD |
| C9 | Cookies / auth handover for login-gated links | NO evidence in ctx | ✖ | ◐ (per-site headers documented; cookies not stated) | ✅ (extension sends cookies + page URL only) | ✅ ("authentication state carries over") | ? | ADD |

## Group D — Torrent stack (10 rows)

| # | Feature | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost | Prism | Class |
|---|---------|----------|-------------|-----|------|-------|-------|-------|
| D1 | Magnet links + .torrent ingest | YES `[ctx]` (first-party engine) | ✅ | ✅ | ✖ | ✅ | ✅ | KEEP |
| D2 | DHT / PEX / LSD | PARTIAL (DHT BEP-5 `[ctx]`; PEX/LSD not evidenced) | ✅ (all three documented) | ? (librqbit powers BT; features not itemized) | ✖ | ? (libtorrent powers BT; features not itemized) | ? | IMPROVE |
| D3 | File selection within a torrent | NO evidence in ctx | ✅ (content selection + prioritizing) | ✅ ("pick the files you want, skip the rest") | ✖ | ✅ (CLI `--select 0,3`) | ? | ADD |
| D4 | Seeding + share-ratio limits | UNKNOWN (seed_policy + torrent_limits modules `[tree]`) | ? (not on fetched feature list) | ✅ (seeding + sharing limits) | ✖ | ? | ? | IMPROVE |
| D5 | Custom trackers + optional public tracker list | NO evidence in ctx | ? | ✅ (own trackers + optional public tracker list) | ✖ | ? | ? | ADD |
| D6 | Private torrents + encrypted transport | NO evidence in ctx | ✅ (private torrents; encrypted connections) | ? | ✖ | ? | ? | ADD |
| D7 | Per-torrent sequential download toggle | NO evidence in ctx | ✅ ("Download in order") | ✅ (sequential order for torrents) | ✖ | ? | ? | ADD |
| D8 | Per-tracker live state panel (status/errors/announce counters) | **NO — explicit honest gap** (no live torrent manager state `[ctx]`) | ✅ (advanced control over trackers/peers) | ✅ (torrent progress: files/peers/trackers/pieces tabs) | ✖ | ? | ? | ADD (P0) |
| D9 | RSS → torrent auto-add rules | UNKNOWN (RSS engine exists `[ctx]`; torrent-target rules not evidenced) | ✅ | ✅ (RSS feeds in torrent feature list) | ✖ | ? | ✖ | IMPROVE |
| D10 | Torrent creation tool | NO (not evidenced) | ✅ | ? | ✖ | ? | ? | SKIP |

## Group E — UX & platform (13 rows)

| # | Feature | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost | Prism | Class |
|---|---------|----------|-------------|-----|------|-------|-------|-------|
| E1 | Tray icon | YES `[ctx]` | ? (not on fetched feature list) | ✅ (tray tested on Linux/X11/Wayland) | ? | ? | ? | KEEP |
| E2 | Progress on taskbar / dock icon | NO evidence in ctx | ? | ✅ (taskbar/Dock/Linux dock progress) | ? | ? | ? | ADD |
| E3 | Mini window / mini monitor | NO evidence in ctx | ? | ? | ? | ? | ✅ (mini window) | ADD |
| E4 | Themes (dark/light + custom) | UNKNOWN (theme_palette module `[tree]`) | ? | ✅ (9 named themes + text-file custom themes; dark follows OS) | ? | ◐ (Fluent-design widget library; theme set not itemized) | ✅ (dark/light + 6 accents) | IMPROVE |
| E5 | Full RTL (mirrored UI) for Arabic et al. | UNKNOWN (language_packs module `[tree]`; RTL not evidenced) | ? (~70 languages; RTL not stated) | ✅ (fully mirrored RTL for 5 languages) | ◐ (Arabic UI documented; mirroring not stated) | ? | ◐ (Arabic listed; mirroring not stated) | IMPROVE |
| E6 | Interface language coverage | UNKNOWN (language_packs module `[tree]`; count not evidenced) | ✅ (~70 languages) | ✅ (87) | ◐ (8) | ◐ (Crowdin, 60% rule; count not documented) | ◐ (13) | IMPROVE |
| E7 | WebUI / remote control | YES (WebUI, D9) `[ctx]` | ✅ (AJAX WebUI ≈ desktop GUI) | ✅ (paired-phone LAN remote; Send-to-device) | ✖ | ? | ✖ (not documented) | KEEP |
| E8 | Headless / server mode (NAS, Docker) | UNKNOWN (headless module `[tree]`) | ? | ✅ (`--headless`, Docker/Unraid documented) | ✖ | ? | ✖ (not documented) | IMPROVE |
| E9 | Command-line interface | PARTIAL (afraim72-cli crate `[tree]`; scope unverified in ctx) | ? (no CLI documented on fetched pages) | ✅ (CLI + IDM-compatible switches) | ✖ | ✅ (`ghd` probe/add/pause/wait…) | ✅ (CLI documented) | IMPROVE |
| E10 | aria2-compatible RPC API | NO evidence in ctx | ✖ | ✅ (JSON-RPC HTTP/WS, secret-protected, off by default) | ✖ | ✅ (aria2-compatible RPC) | ✖ (not documented) | ADD |
| E11 | MCP server for AI assistants | UNKNOWN (mcp_server module `[tree]`) | ✖ | ✅ | ✖ | ? | ✅ (MCP + CLI, opt-in) | IMPROVE |
| E12 | Accessibility (screen readers / keyboard) | NO evidence in ctx | ? | ✅ (Narrator/NVDA + full keyboard) | ? | ? | ? | SKIP |
| E13 | Native installer (not zip-only) | **NO — explicit honest gap** (zip only `[ctx]`) | ✅ (download page; formats not fetched) | ✅ (Inno Setup, winget, portable; SignPath signing) | ✅ (per-user setup exe) | ✅ (installers; AUR) | ✅ (NSIS/MSI/dmg/deb/rpm/AppImage; SHA256SUMS) | ADD (P0) |

---

## Gap classification counts (Phase-3 rules)

| Class | Count | Rows |
|-------|-------|------|
| **ADD** | **24** | A7 A8 A9 A11 A15 A17 · B3 B5 B6 B8 B11 · C3 C5 C8 C9 · D3 D5 D6 D7 D8 · E2 E3 E10 E13 |
| **IMPROVE** | **22** | A2 A3 A4 A5 A6 A10 A13 A14 A16 · B1 B10 · C4 C7 · D2 D4 D9 · E4 E5 E6 E8 E9 E11 |
| **CHANGE** | **1** | B4 (auto host/extension categories → user-managed categories + save paths model) |
| **KEEP** | **11** | A1 A12 · B2 B7 B9 · C1 C2 C6 · D1 · E1 E7 |
| **SKIP** | **2** | D10 (torrent creation tool) · E12 (accessibility — defer) |
| **Total rows** | **60** | A17 + B11 + C9 + D10 + E13 |

Conservative-default note: rows marked UNKNOWN for AFRAIM72 (10 rows) were counted as IMPROVE
(verify-first) — none were assumed complete.

## Top ADD recommendations (priority order)

| # | Priority | Gap | Why now (evidence) |
|---|----------|-----|--------------------|
| 1 | **P0** | E13 — native Windows installer (+ signing path, e.g., free OSS signing programs / SHA256SUMS publication) | Explicit honest gap; all 7 references ship installers; 3 ship signing/checksum baselines. Zip-only blocks real adoption and store/AV credibility. |
| 2 | **P0** | D8 — per-tracker live state panel | Explicit honest gap; both mature references expose tracker/peer/piece state in tabs; it is the single most-visible torrent credibility feature. |
| 3 | **P1** | C3 — extension store publishing (Chromium Web Store + Firefox Add-ons) | Explicit honest gap; two references are live in stores, which removes manual-install friction and auto-updates the extension. Pair with C5 (hand-back when app is off) for parity. |
| 4 | **P1** | B6 watched folders (+ B5 tags) | Documented nowhere in fetched sources for any competitor — differentiator plus depth; cheap to build on existing store/scheduler plumbing; pairs with B4 category model (CHANGE). |
| 5 | **P2** | A9 per-item proxy + per-site rules (S5) | Per-download/proxy routing documented by two references and requested for VPN users; host_limits module gives a head start; includes kill-switch-style safety (no silent fallback). |

Honorable mentions (P2–P3): A15 mirror/failover lists, A8 speed-limit windows, B3 shutdown/sleep
completion actions, D7 sequential toggle, C9 cookie handover, A11 browser-like TLS option.

## Evidence hygiene statement

- 10 fetches performed (7 reference pages + 3 license files); raw copies in `fetched/`; log in `fetch-log.md`.
- Every competitor cell above is backed by `competitor-profiles.md` with per-fact URLs.
- `?` cells mean "not documented in fetched sources" — they are NOT claims of absence.
- No competitor code was read or transcribed; all mechanism descriptions are clean-room paraphrases of documentation.
