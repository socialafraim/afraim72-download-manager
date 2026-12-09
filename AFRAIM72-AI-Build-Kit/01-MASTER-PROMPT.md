# AFRAIM72 Download Manager — Master Build Prompt (AI Handoff v3.0 — EXACT REPLICATION)

> **How to use this file:** paste this entire document as the first prompt / project rules to the AI agent (Cursor, Claude Code, Copilot Workspace, Windsurf, …) that will implement the real application. It is self-contained: exactness contract, product spec, design system, screen inventory with exact dimensions, engine rules, and acceptance criteria. **The kit also ships the actual working source code — see §0.**

---

## 0. The Exactness Contract (read first — overrides everything)

This kit ships **the approved, final visual implementation** — not sketches, not ideas:

| Artifact | Role |
|---|---|
| `src/styles-core.css` (307 lines) | Tokens + base + frame + shell styles — **copy verbatim as the style foundation** |
| `src/styles-ui.css` (449 lines) | Component library: buttons, cards, dialogs, tabs, context menu, About updates card + update-result dialog |
| `src/styles-screens.css` (390 lines) | Scheduler, Settings ×10, video scene, extension popup, torrent picker |
| `src/p1_shell.html` (290 lines) | Titlebar + pill nav + main window + dashboard markup + Help menu (3 Check-for-updates items) |
| `src/p2_dialogs.html` (880 lines) | Add URL, Torrent, **Torrent content picker**, Progress, nospace, changed, About (real links + live GitHub updates card), update-result dialog, minimon, CLI dialogs |
| `src/p3_panels.html` (632 lines) | Scheduler, Settings pages, video scene, **Add Torrent — content picker** |
| `src/app.js` (1,281 lines) | Screen switching, live simulation (engine tick), interactions, **real GitHub update checks (UPD / runUpdateCheck / updNewer / showUpdResult)** |
| `prototype/AFRAIM72-UI.html` | The single-file interactive build (30 surfaces · 31 captures) — **visual source of truth** (total captures 38 incl. the 3 preview-sheet + the 4 real-build shots 34..37) |
| `shots/01..37-*.png` | Full-resolution captures — 38 files, all 1680×1000 (v2.8 §L: the 26-* pair re-shot, §K2 closed · v2.10 §15: 30/31/32 = the extension shape, rendered from `snapshots/extension-ui-preview.html` · §O: +33-pairwizard + the four REAL-BUILD shots 34..37 from `12-EXTENSION-MV3/chrome` themselves) — QA ground truth |
| `assets/afraim72-logo.svg` | Official logo: letter **A** (gradient `#5FB9F5→#155FC9`) + download arrow inside |

**Binding rules:**
1. **Do NOT redesign.** Reproduce exactly: same tokens, same measurements, same spacing, same copy (English UI text verbatim), same animations, same icon set (`<symbol id="i-…">` sprite in the prototype).
2. **Precedence when anything seems ambiguous:** `prototype/AFRAIM72-UI.html` (markup) → `src/` code (behavior) → `shots/*.png` → this document. Never resolve ambiguity by inventing. (v2.10-R4: aligned with the package-wide chain in 0-START-HERE-V2.)
3. You may re-platform the markup (WPF/Avalonia/WebView2), but the rendered result must be **pixel-faithful** to the prototype: same layout metrics, same visual hierarchy, same states. The CSS custom properties in §1 / `styles-core.css` are law.
4. The prototype's fake data (names, speeds, sizes) is the **approved demo copy** — ship it as-is for development states; do not re-word.
5. Adding features beyond this spec is forbidden until every screen matches its shot.


### 0-أ. The Honest-State Laws (H1–H6) — codified in v2.10

Codified in round v2.10 from the sender-v1 batch-3 laws (9-AI-BATCH-3: honest-state H1–H6 +
placeholder law) — the comparison proved the codified text was absent from every later package
(comparison gap G-2), so it is now binding here and summarized in `00-READ-ME-FIRST.md`/`-AR` §4/§5:

- **H1 Truth law:** any number or string shown in the UI is computed or measured. An untested
  feature is described as untested. No "supported / works" claim without a measurement.
- **H2 Placeholder law (no silent swallows):** every failure surfaces an honest message naming the
  cause (log + toast). Empty catch blocks that hide failure are forbidden.
- **H3 Live within 5 seconds:** anything presented as live updates from a real source within
  5 seconds — or it is explicitly labeled as sample/simulated.
- **H4 Verified-only:** the kit's own state disclosures (probe = simulated, stats `sample` chips,
  peers honesty gate, bridge "Connected" only after a real answer) are the required pattern,
  not optional polish.
- **H5 Self-truthing surfaces:** a surface writes its own state from the data source; it never
  invents or caches a flattering value.
- **H6 Menus never lie:** every menu item either performs its action or is a declared, labeled
  state display (the unwired ctx state rows and the two popup filter inputs are recorded
  build-time wiring rows in `10-UI-TRACEABILITY.md` §4).

Enforcement: kit `00` §4 · `verification/verify_v2kit.py` (sample labels, honesty
footnotes, bridge truth) · `10-UI-TRACEABILITY.md`.

## 1. Tech Stack (recommended)

| Layer | Choice |
|---|---|
| App framework | **Rust: afraim72-ui** (tao + wry WebView2 shell) — markup re-platform allowed, pixel-faithful |
| Segmented engine | `HttpClient` × up to **64** connections, dynamic range split + slow-part redistribution, `SocketsHttpHandler`, per-request proxy/headers |
| Torrent | **AFRAIM72 BT engine** — first-party (DHT, magnet, picker) |
| Video | **yt-dlp** (managed on demand + SHA-256 verified against published sums — owner policy D4) + **FFmpeg** downloaded on demand (merge MP4, trim, SRT) — both updatable live via the About "Check for updates" rows |
| Secrets | **SecretStore** (DPAPI via Win32) for site logins / proxy credentials |
| Integrity | SHA-256 after assembly + assembled-size check + **MotW** (`Zone.Identifier`) |
| Local storage | SQLite (library, categories, queues, schedules) + staging folder `%APPDATA%\Afraim72\staging\` |
| Browser bridge | Local HTTP listener **port 7272**, HMAC-signed (port + token + nonce + origin check + local-only), protocol handler `afraim72://` |
| Extension | Chrome + Edge + Firefox "AFRAIM72 Connector 2.5" (MV3) — **v2 (7-DELTA §F4/§J4): Connector 2.5 unified everywhere, Chrome + Edge + Firefox, least-privilege §0 of 6-EXTENSIONS-GUIDE (`<all_urls>` rejected forever)** |

> **v2 amendment (binding, 7-DELTA §F4):** Browser bridge = extension ⇄ **afraim72-host** (Rust native messaging, registered per-user HKCU) ⇄ loopback **port 7272** HMAC end-to-end; host is the primary app launcher and `afraim72://` is the fallback. Capture runs on **allowed sites only** (per-site opt-in) — see §4 note below.

## 2. Download Engine — exact rules

1. **Segmentation:** up to **64 connections** per download (owner update; older 32 references are outdated). Dynamic split: when a segment finishes, its remaining range is redistributed among active segments (completed bytes preserved — model after `tick()` in `src/app.js`).
2. **Resume:** staging files in `%APPDATA%\Afraim72\staging\` are the **source of truth**; resume uses `Range` + `If-Range` with **ETag / Last-Modified**. If the server file changed → dialog **"The file changed on server"** with `Restart` / `Keep partial` (screen `17-changed.png`).
3. **Retry:** exponential ladder **1 → 2 → 4 → 8 → 16 → 30 s**; per-file attempts configurable (default 3).
4. **Pre-flight:** probe with `HEAD` → probe chip (Accept-Ranges + ETag + size + type, animated scan→✓); **free-disk-space check** → if insufficient show **"Not enough disk space"** dialog with `Choose folder` (`16-nospace.png`).
5. **Safety:** SHA-256 after assembly + size check + MotW; optional antivirus auto-scan with configurable command `%f`.
6. **Network:** manual proxy (host/port/user/pass, DPAPI-encrypted), custom UA, per-download Headers / Cookies / Referrer; **speed limits are strictly opt-in** (Global or Per-item) — never throttle silently.
7. **Clipboard monitor:** catches copied links matching auto-capture extensions (default `.mp4, .zip, .iso, .pdf, .exe`).

## 3. Video engine (yt-dlp + FFmpeg)

- PAGE URL + **Analyze** → formats list with sizes; best quality by default; merge video+audio to MP4 via FFmpeg (downloaded on demand, show size before download).
- **Smart attempt ladder:** `anonymous` → `tv_embedded` → `android_vr` → `cookies` (age-gate). The winning client context **travels with the download** (pause/resume keeps it).
- Subtitles → **SRT** (ar, en …); playlists down to 144p/240p; **MP3 default 128 kbps**; clip **trim** (start → end).
- **Arabic UTF-8 filenames must survive end-to-end** (probe → staging → assembly → disk).
- Video downloads appear as **real items in the main list** with live bytes + speed + pause/resume (`--continue`).
- CLI: `Afraim72.exe --headless -o <dir> [-q best|720p|audio] <url>` printing `[probe] → [video] → [get] → [done]` lines ending with the **SHA-256** (`20-cli.png`).

## 4. Browser integration (Connector 2.5 — Chrome + Edge + Firefox)

> **v2 (7-DELTA §F4): Connector 2.5 — Chrome + Edge + Firefox.** Security row below reads:
> HMAC-signed bridge **through the afraim72-host native-messaging host (HKCU)**, and
> "capture from any tab" reads **"capture from allowed sites only (per-site opt-in —
> §0 of 6-EXTENSIONS-GUIDE)"**. Shadow-root scanning applies to allowed sites.
- **Floating button** on videos: styles **Pill** (expands on hover) or **Tab** (pinned to video corner); sizes S/M/L; position selectable (global + per-site override); drag to move; `✕` hides for **5 minutes**; state machine **detect → pulse → downloading → ✓**; style syncs from app settings (`21-browser-scene.png`).
- Popup 3 tabs: **Video** (Full download + quality select + Add to queue), **Page links** (filter + counter chips All/Video/Files/Torrents/Other + extension badges + Select all), **Downloads** (live from engine: 8-segment bars + pause/resume/open). Popup width **352px** (`04-video.png` right panel, `25-browser-ctx.png`).
- Page video scanning walks **open shadow roots** (x.com / facebook / instagram…).
- App auto-launch when closed via `afraim72://` with one-time "Always allow".
- Security: HMAC-signed local bridge (port + token + nonce + origin + local-only) with **Regenerate** in Settings; capture `.torrent` + magnet from any tab; **adopt completed browser downloads** automatically.

## 5. Torrent / HLS

- BitTorrent via AFRAIM72 BT engine: magnet + .torrent (protocol association + drag & drop on window), **per-file selection checklist** ("Selected X of Y · size"), **DHT** status (nodes count) (`03-torrent.png`).
- **Add Torrent — content picker** (`26-torrent-add.png`, states in `26-torrent-add-states.png`): proven desktop content-picker layout (header + content tree + priority grid) with AFRAIM72 identity — **window 1180×820**; header carries the **AFRAIM72 logo + torrent name on top**; body grid **446px + 1fr, gap 13**; left column 3 panels (`#FBFCFE`, r13): Save location (management mode ▾, save path + browse, ☐ separate incomplete path → accent-dashed staging row `%APPDATA%\Afraim72\staging\<name>\`, ☑ remember path) · Torrent options (Category Games + Tags, 2-col: ☑ Start torrent / Stop condition None ▾ / ☐ top of queue / ☐ seed mode / ☐ sequential / ☐ first+last / Content layout Original ▾) · Torrent info read-only (Size 1.77 GiB + green "(Free on disk: 77.55 GiB)", info-hash v1 mono). **Right panel = content tree:** uppercase column header row NAME / TOTAL SIZE / DOWNLOAD PRIORITY; toolbar Select All/None + filter; rows grid `20/24/22/1fr/84/130` gap 7, indent +28/+46; folders amber `#EFB654`, twisty chevrons (MD5 subfolder collapsed ▸); every leaf: blue checkbox + **priority select** Normal/High/Maximum/Do not download (skip = strikethrough + red chip; folder checkbox = tri-state cascade). Bottom: **signature 8-segment bar** for the selection fraction + "8 of 8 files selected · 1.77 GiB of 1.77 GiB". Footer: ☐ Never show again · green "Metadata retrieval complete" · Save as .torrent file… · **OK (primary)** / Cancel.
- HLS (m3u8): **AES-128** decryption (explicit IV and sequential), parallel segments, resume across app restart.

## 6. Screens (31 prototype captures · 38 png total) — exact dimensions & placement

All screens are implemented in `prototype/AFRAIM72-UI.html` (screen ids = `data-shot` values, listed under each). Window chrome: white title bar **54px** = hamburger (grouped menu Tasks/File/Downloads/View/Help) + logo mark **26px** + **center pill nav** (Downloads · Queues · Video grabber · Browser · Settings — active = white pill + shadow) + right: `Bridge connected` chip (`#E9F1FE`, pulsing dot), expanding search (0→210px), min/max/close. Body `#EDEFF7`, padding 20px; **floating bottom bar** (navy pill, centered, 18px from bottom): Pause all · Resume all · Scheduler · **+ Add URL**.

| # | Shot file | data-shot | Type | Size (px) | Key regions |
|---|---|---|---|---|---|
| 1 | `01-dashboard.png` | `dashboard` | window | 1500×942 | **Hero row** (grid 1.35/1.02/0.82, gap 14, min-h 178): navy LIVE SPEED card (38px/800 value, 26 animated eq bars, chips "3 active · 5 queued · 2.4 GB today") · ADD A DOWNLOAD card (dashed dropzone + Paste link/Video/Torrent) · DISK & LIMITS card (62% ring 62px, "412 GB free of 1 TB", Speed limit + Clipboard monitor toggles) · **Active now** (header + "See all 3"): 3 cards = badge 42 + name/host + pause circle 30, ring 64 + speed 17px/800 + "of 1.84 GB · ETA", chips (resumable·ETag, 8 parts), seg8 · **Duo row** (1.9/1): QUEUE & RECENT (chips Queued 5·Paused 2·Failed 1·Complete 17·All 120 — active navy; rows grid 36/1fr/76/108/88 with state actions) + BY CATEGORY bars (Video 46 · Documents 33 · Music 21 · Programs 16 · Torrents 4) |
| 1b | `23-empty.png` | `dashboard-empty` | window | 1500×942 | Empty state: animated logo orb, "No downloads yet", clipboard note, **Add URL / Add Torrent** |
| 2 | `02-addurl.png` | `addurl` | dialog | 780×~620 (v2: width aligned to src; older 640 note stale) | URL → probe chip (Accept-Ranges + ETag, scan→✓) → Save to + File name → Category (+ add) + Queue → connections slider 1–64 → segments Speed-limit/Login(DPAPI)/Cookies/Referrer → disk-space note → **Download later / Start download / Cancel** |
| 3 | `03-torrent.png` | `torrent` | dialog | 660×~600 | magnet textarea → Check now → meta card (name · size · files · seeders/peers · DHT ✓) → files checklist + "Selected X of Y" → DHT chip → **Add / Cancel** |
| 3b | `26-torrent-add.png` (+states) | `torrentfiles` | dialog | **1180×820** | Full content picker — spec in §5; states shot: staging row open, MD5 expanded, one file Do-not-download |
| 4 | `04-video.png` | `video` | scene | 1080×660 | Browser (3 dots + url pill + ext icon w/ badge "3") · dark player (twinkling stars + "Sent to AFRAIM72 · 8 parts · resumable" toast) · **white stream card 342px** (tabs Video/Audio/Subtitles/Clip · quality chips 4K 14GB / 1080p 128MB selected / 720p / 480p / 240p) · **white download bar 408px** (logo + "Lecture Series – Ep 12 · 1080p · MP4 · 128 MB" + split Download▾) · **Right 352px = extension popup**: header logo+AFRAIM72+toggle, tabs Video/Page links/Downloads (active blue underline), format rows (1080p·MP4 selected `#E9F1FE`+check), Subtitles SRT toggle, Trim 00:00:30→00:02:10, **Download video** (primary wide) + **Add to queue** |
| 4b | `24-videoinfo.png` | `videoinfo` | dialog | 680×700 | Analyze row + status card ("5 formats · 11:33 · age-gate via cookies") · attempt ladder chips (anonymous ✓ → tv_embedded ✓ → android_vr — → cookies ✓ winner pulses) · URL fixed · Category + Save As + Browse · "Remember this path for category Video" · Description · Trim panel · chips MP4/1080p/128 MB/Resumable/8 parts · footer **Download later / Start download / Cancel** |
| 5 | `05-progress.png` | `progress` | dialog | 640×~640, **3 tabs like IDM**, resizable | Head: MP4 badge 40 + name/host + "• Downloading" pulse chip · segmented tabs **Status / Speed limit / When done** (track `#EEF1F7`, active white pill) · Status: ring 138px stroke 11 (67%) + 2×3 stat grid (File size 1.84 GB / Downloaded 1.23 GB / Transfer rate 18.2 MB/s / Time left live / Resumable Yes·ETag verified / Connections 8 of 64 — owner update: the cap is 64, older shots show 32, code wins) + URL row + linear segmented bar + **8 part rows** (grid 48/1fr/62: Part 1–8 striped bars, 235/221/207/179/150/122/80/66 MB) + "Start positions & download progress by connections" strip + connections table (N./Downloaded/Info, live thousands separators) + collapsible details (60s speed canvas) · Speed limit tab: opt-in toggle + Global/Per-item + slider · When done tab: SHA-256 ✓ / antivirus ✓ / MotW ✓ / completion select / run command · footer **Hide details / Pause (primary) / Cancel** |
| 6 | `06-scheduler.png` | `scheduler` | dialog | 1000×648 | Left queues list 252 `#FAFBFE` (Main "Running · 5 items"/Synchronization/Video/Nightly backups) + New/Delete · segmented tabs **Schedule / Files in the queue / Data quota** · One-time/Periodic · "Start when AFRAIM72 starts" · Start at/Stop at + enabled · "Start again every N hours" · 7 weekday chips 46×42 · retries per failed file (ladder shown) · quota GB · "Open this file when done" · on completion select · footer **Start now / Stop / Apply / Close** |
| 7–15 | `07..15-set-*.png` | `set-general` … `set-security` | dialog | 1100×706 | Left nav 238 `#FAFBFE`, 9 pages (active `#E9F1FE` + `#0B3E8F`): **General** (startup, tray, balloons, sounds, clipboard monitor, drop zone) · **Connection** (64-conn slider, per-server, timeout, retry ladder, proxy+DPAPI, UA) · **Downloads** (disk pre-check, server-change detect, SHA-256, MotW, staging path, part size) · **Categories** (folder+extensions rows, add, antivirus) · **Queues & scheduler** · **Browser integration** (Chrome/Firefox cards Connected+Reconnect+Install; floating Pill/Tab + size + position + per-site; hide-5-min; adopt; bridge rows + Regenerate; afraim72:// always-allow) · **Language** (8 languages table + Arabic RTL ✓ + **community packs table** Language/Download a72_xx.zip/What is translated/Translated by/Date + import .zip dropzone, live switch) · **Appearance** (**14 theme chips = 7 light + 7 dark**, live accent swap; mini-monitor settings; RTL demo) · **Security & tools** (DPAPI logins Test/Remove, yt-dlp card, FFmpeg on-demand, wipe staging, reset) |
| 16 | `16-nospace.png` | `nospace` | dialog | 480×~200 (v2.7: 470 was stale) | warning icon · needs X GB · has Y GB free · **Choose folder / Disk cleanup / Cancel** |
| 17 | `17-changed.png` | `changed` | dialog | 520×~230 | ETag old→new + Last-Modified → **Restart / Keep partial / Cancel** |
| 18 | `18-about.png` | `about` | dialog | 440 (v2.7: 430 was stale) | logo, version "1.0.0 Build 72", engine chips (Bridge 2.4.1 / yt-dlp / FFmpeg / AFRAIM72 BT engine — v2 §J3: the build shows the first-party engine name in this chips row; the ONLY verbatim-rule exception is the frozen capture `18-about.png` itself, which still carries the old "MonoTorrent" chip — superseded, do not copy it), **Updates card** (3 live rows — AFRAIM72 / Video downloader yt-dlp / FFmpeg — each with installed version, live status line and a "Check for updates" button that really queries GitHub Releases: up-to-date / update-available / unreachable verdicts + `#dlg-upd` result dialog with "Download update" link), **Feedback box** (textarea + attach log + send), links, copyright. **Menu rules (binding):** Help carries "Check for updates" ×3; Language ▸ lists all 8 languages and switching applies live (RTL flip + persistence); Online documentation is a real browser link; Export writes real .a72list/.ef2; Import reads a real file; Remove opens `#dlg-delete` with the 3 scopes (list only / downloads folder / both); Add URL starts EMPTY and probes only after a real link; Appearance ▸ Looks = **10 modes** (Flat · Soft · Paper · Ivory · Slate · Glass · 3D · Clay · Neon · Carbon) with preview chips + persisted preferences; 14 themes swap live (dark flips surfaces). Full baseline: **STAGE 10 of 2-AI-REBUILD-PROMPT.txt** |
| 19 | `19-minimon.png` | `minimon` | floating | 284×~150 (v2.7: 280 was stale) | draggable: item name, big speed, 8-seg bar, 60s sparkline, ✕ hide |
| 20 | `20-cli.png` | `cli` | window | 800×auto (v2.7: 780 was stale) | terminal: exact command + `[probe][video][get][done]` + SHA-256 + blinking cursor |
| 21 | `21-browser-scene.png` | `browser` | scene | 1100×660 (v2.7: 680 was stale) | browser with floating Pill (hover expands, pulse ring) + popup 352px (3 tabs) |
| 22 | `22-ctxmenu.png` | `ctxmenu` | menu | 252 wide, white r13 | Open (disabled) / Open folder / — / Move / Rename / — / Redownload (disabled) / **Resume** (highlighted `--accSoft` #E9F1FE + `#0B3E8F`) / Stop (disabled) / — / Refresh download address / Remove / Move to queue ▸ (Main/Synchronization/Video/Nightly backups + DeQueue) / — / Properties — items adapt to item state |
| 23 | `25-browser-ctx.png` | `browserctx` | scene | 1100×660 (v2.7: 680 was stale) | Chrome tab + page + native right-click menu with **"Download with AFRAIM72"** (pulse) + status-bar target URL + Connector 2.5 explainer card (the frozen capture shows the old «2.4.1» — declared exception §J2) |
| 24 | `26-torrent-add-states.png` | — | states | 1180×820 ×3 | picker states: staging row open · MD5 folder expanded · file set to Do-not-download (strikethrough + red chip) |
| 25 | `27-set-rss.png` | `set-rss` | settings page | 1100×706 | **RSS — 10th settings page** (v2.8 §L): Feeds (status dots · last check · items) + Auto-rules with episode filter `SxxEyy` + 3 check options — «Check now» is a real request to the engine on 127.0.0.1:7272 with an honest unreachable state |
| 26 | `28-stats.png` | `stats` | dialog | 1000×648 | **Statistics** (v2.8 §L, 9-GUI-9 contract): totals (sample-labeled) + live session bar (down/up/ratio/time/active) + live throughput curve (last 60 s) + category bars + monthly volume calendar (today = real session bytes) + run log with filter chips (All/Downloads/Torrents/System) + mono timestamps |
| 27 | `29-torrentdetails.png` | `torrentdetails` | dialog | 1000×auto | **Torrent details** (v2.8 §L, owner-approved preview): Files · Trackers · Peers · **Torrent** — static source data verbatim (.torrent trackers + magnet `tr=`); live state gated on the live torrent manager and never invented |
| 28 | `shots/30..32-extension-*.png` | extension | preview sheet | 1680×1000 | The extension UI shape (guide §15) — rendered from `snapshots/extension-ui-preview.html`; the REAL build landed in `12-EXTENSION-MV3/chrome` (§O, owner word «اعملهم») |
| 29 | `shots/33-pairwizard.png` | `33-pairwizard` | dialog | 660×auto | **Pairing wizard screen 1** (9-GUI-11, §O): real crypto 6-digit code + a REAL port probe on 127.0.0.1:7272 — engine checklist steps stay honest «•» |
| 30 | `shots/34..37-extension-*-real.png` | — | real build | 1680×1000 | The four REAL-BUILD shots (§O): popup honest-offline · popup connected (EARNED by a real HMAC handshake) · options with a real port-check answer · pairing success after a real wrong-code 403 |

## 7. Organization, i18n, themes, shortcuts

- **Categories** (folder + extensions each): All / Incomplete / Complete / Programs / Music / Video / Games / Documents / Compressed / Torrents / Unspecified + custom.
- **8 languages**: English, العربية (full RTL mirror), Français, Español, Deutsch, Português, Türkçe, Русский — **live switch without restart**; community packs as `.zip` import (Language page table, like IDM).
- **Themes**: 14 total — 7 light (Ocean default `#1B70DB`, Emerald, Teal, Violet, Amber, Indigo, Graphite) + 7 dark (Navy, Teal, Violet, Cyan, Amber, Indigo, Slate). Accent swap touches only the `--acc` family.
- **Menus**: Tasks / File (Export/Import `.a72list` + `.ef2`) / Downloads / View / Help. **Shortcuts:** Ctrl+M add URL, Ctrl+Q queues, Ctrl+O open file (contract: 8-MASTER §5-أ-8 — the options shortcut stays Ctrl+P-free; fixed in v2.10 C-9), Ctrl+F search, Shift+Del permanent delete, Alt+↵ properties, Ctrl+A select all.
- **Tray**: quick menu (Show / Resume / Stop / Exit), balloon notifications, per-event sounds.

## 8. Distribution (build targets)

| Artifact | Notes |
|---|---|
| `AFRAIM72-Setup.exe` | Inno Setup wizard **with navy sidebar (#0A1E41) + AFRAIM72 logo**, options: desktop shortcut / start with Windows / associate `.torrent`+magnet / install extension bridge; uninstall asks to wipe data |
| `AFRAIM72-Portable.zip` | Self-contained portable build |
| `AFRAIM72-SourceCode.zip` | Full source + docs |
| `Afraim72.exe` | Single-file publish |

## 9. Milestones

- **M0** Shell + tokens + Dashboard read-only with fake data (match prototype pixel-faithful)
- **M1** Segmented engine (dynamic split, staging resume, If-Range) + Add URL + Progress dialog
- **M2** Scheduler + queues + quota + completion actions wired to engine
- **M3** Video engine (yt-dlp ladder, FFmpeg merge, SRT, trim, Arabic names) + list integration
- **M4** Torrent/AFRAIM72 BT engine + DHT + HLS/AES-128 + clipboard monitor
- **M5** Bridge + Connector 2.5 (floating pill, 3-tab popup, shadow-roots scan, adopt downloads)
- **M6** i18n + RTL + themes + tray + shortcuts + packaging (Setup/Portable/Source/one-file)

## 10. Acceptance criteria (QA gate)

1. Dashboard matches `shots/01-dashboard.png` — same cards, same demo copy, same animations.
2. Pause → kill app → reopen → resume continues from staging bytes (byte-exact).
3. Server ETag change mid-download → "file changed" dialog → both paths work.
4. Disk-full pre-check blocks start with the chooser dialog.
5. Arabic filename download end-to-end + SHA-256 verify passes.
6. Age-gated video via cookies ladder; pause/resume keeps context.
7. Extension popup Downloads tab mirrors engine live; bridge rejects unsigned/foreign-origin requests.
8. Arabic switch flips RTL instantly; no layout breakage across all 30 screens.
9. Speed limit OFF by default; enabling Global/Per-item actually caps throughput.
10. All 14 themes switch live; accent changes only the `--acc` family.
11. `prefers-reduced-motion` disables non-essential animation.
12. Navy `#0A1E41` appears on: LIVE SPEED card, floating bottom bar, Setup wizard sidebar, dark themes and the dark scene contexts (CLI terminal · video sky · Navy·dark theme chip) + navy micro-accents — v2.7 alignment with the prototype census (7-DELTA §K5).

**Design source of truth:** open `prototype/AFRAIM72-UI.html` — every screen, color, spacing and animation in this prompt is visible and interactive there. When in doubt, match the prototype; when still in doubt, match `src/`.
