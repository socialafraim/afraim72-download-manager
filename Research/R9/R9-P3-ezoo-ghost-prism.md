# R9-P3 — Competitor research: Ezoo Download · Ghost Downloader 3 · Prism Download Manager

Research pair P3 (investigator + verifier). Research only — no product code was written.
All claims below were verified against fetched sources unless explicitly marked UNVERIFIED/reconstructed.
AFRAIM72 features already implemented (per prior rounds) are noted only as *overlap* and are NOT re-recommended.

---

## 1. Sources actually opened

### A) Ezoo Download — https://github.com/AhmedEzo686/ezoo-download
| Source | How opened | Notes |
|---|---|---|
| README.md (Arabic) | raw.githubusercontent.com/main | Features + behavior/connections tables |
| LICENSE | tarball (main) | Proprietary bilingual EN/AR |
| THIRD-PARTY-NOTICES.txt | tarball | Bundled component licenses |
| releases.atom | github.com/…/releases.atom | 5 releases, latest 1.0.14 |
| Source tree (file/dir names only) | tarball | crates/{engine,app,host,android}, extension/, installer/, tools/ |
| UI string catalogs (.po) + extension manifest.json | tarball | Feature-name verification (Site Grabber, "Preview the part") |

**Access constraint honored:** Ezoo LICENSE forbids copying/reuse of source; only structure, README/docs, release notes and UI label strings were inspected. No code content copied.

### B) Ghost Downloader 3 — https://github.com/XiaoYouChR/Ghost-Downloader-3
| Source | How opened | Notes |
|---|---|---|
| README.md (EN) + README_zh.md | raw.githubusercontent.com/main | Feature bullets, CLI table, references |
| LICENSE (GPL-3.0 per README; LICENSE in tree) | tarball | See §2 |
| releases.atom | github.com/…/releases.atom | 10 releases, latest v4.6.4 |
| Docs site https://gd.xychr.com/en/docs/ (features, network/tls-fingerprint, network/proxy, benchmark, editing-tasks, index) | curl HTML → text | Authoritative feature names incl. "Automatic Speed Boost" |
| Source tree (GPL — code readable): app/client.py, app/engine.py, app/engine services, app/platform/file_writer.py, app/models/task.py, features/http_pack/task.py, features/zip_pack/pack.py, features/github_pack/pack.py, features/huggingface_pack/config.py, app/services/aria2_rpc.py | tarball | Engine behavior verified |

**"VibeSpeed" re-check:** `rg -i "vibespeed"` over the entire repo + docs → **zero hits**. Term remains UNVERIFIED; do not use. Real documented names: **"Automatic Speed Boost"** (docs), 智能分块/自动适配带宽 (zh README), `autoSpeedUp` config item (code).

### C) Prism Download Manager — https://github.com/FortoGraphy/prism-download-manager
| Source | How opened | Notes |
|---|---|---|
| README.md | tarball (main) | Feature table, benchmarks summary, FAQ |
| ARCHITECTURE.md (full, incl. §4.2) | tarball | Engine algorithms; verified against code |
| LICENSE (MIT), THIRD_PARTY.md exists | tarball | See §2 |
| docs/benchmarks.md, docs/design-system.md, docs/guide/browser-extension.md, docs/guide/agents-and-command-line.md | tarball | Full read |
| releases.atom | github.com/…/releases.atom | 10 releases, latest v1.3.0 |
| Source tree (MIT — code readable): crates/prism-engine/src/segmented/{table,supervisor,worker,writer}.rs, hostlimits.rs, crates/prism-core/src listing | tarball | Work-stealing + learned host limits verified in code |

GitHub REST API was rate-limited (anonymous); raw.githubusercontent.com, codeload tarballs and releases.atom worked for all three. Docs-site pages fetched via direct curl.

---

## 2. License records

| Project | License (as written in repo) | Key terms | Source |
|---|---|---|---|
| **Ezoo Download** | **Proprietary, source-available** ("all rights reserved") | © 2026 Ezoo Tech (Ahmed Ezzat). Free to download from official page and use on your own computers. WITHOUT written permission you may NOT: copy/reuse/publish source (whole or part); redistribute or sell; change name/logo/author or claim attribution; publish modified versions or works made from the source. Third-party components keep their own licenses (THIRD-PARTY-NOTICES.txt). | https://github.com/AhmedEzo686/ezoo-download/blob/main/LICENSE |
| **Ghost Downloader 3** | **GPL-3.0** | README: "Distributed under the GPL v3.0 License. Copyright © 2023-2026 XiaoYouChR." References confirm heavy third-party reuse (cat-catch fork, libtorrent, N_m3u8DL-RE, yt-dlp, wreq, Nuitka/PySide6). Free code signing via SignPath. | https://github.com/XiaoYouChR/Ghost-Downloader-3/blob/main/LICENSE |
| **Prism** | **MIT** | "Copyright (c) 2026 Jan Sechovec and Prism contributors"; standard MIT grant; bundled/downloaded components keep own licenses (THIRD_PARTY.md; e.g. librqbit Apache-2.0). | https://github.com/FortoGraphy/prism-download-manager/blob/main/LICENSE |

Compliance consequence for AFRAIM72: behavior-level ideas from all three are safe to clean-room. Ezoo: no code/identifiers/strings reuse at all. Ghost (GPL): keep at behavior level unless AFRAIM72 intends to stay GPL-compatible (it is independent — treat as behavior-only). Prism (MIT): behavior-only practice is still the cleanest default.

---

## 3. Feature inventories

### A) Ezoo Download (Rust + Slint, Windows-first; also Windows 7/8.1 build and an Android build)

| Category | Feature | Evidence |
|---|---|---|
| Engine | Multi-connection download up to **32 connections**; resume incl. after full app restart | README feature table |
| Engine | FTP engine; HLS/m3u8 module (hls.rs, m3u8.rs, segments.rs, mux.rs) | tree metadata |
| Engine | Checksum verification (checksum.rs) | tree metadata |
| Formats | Video/audio via **bundled yt-dlp + own FFmpeg build (LGPL, +LAME, +OpenH264)**; auto-updated **daily** from their GitHub releases; QuickJS-NG fetched on demand for YouTube player script | README + THIRD-PARTY-NOTICES |
| Formats | Playlists (playlist.rs); **"Download a part of a video"** with preview ("Preview the part" — OpenH264 used to re-render the part's picture) | THIRD-PARTY-NOTICES + .po strings |
| Formats | **Remote ZIP** handling (unzip.rs) | tree metadata (behavior UNVERIFIED beyond name) |
| Lists | Site **Grabber** (grab.rs/grabber.rs; UI strings confirm "Site Grabber"); batch multi-link add; **list import/export incl. EF2** (ef2.rs) | README + strings + tree |
| Network | Browser extension (Chromium + Firefox manifests, yt-core.js); local listener **127.0.0.1:9614 default**, refuses non-extension requests; extension sends cookies + page title only for the requested file; in-app guided install; separate native host (crates/host, nativehost.rs) | README behavior table + manifest |
| Network | **Clipboard monitor** for file URLs, disableable | README |
| Network | Global + **per-file speed limit** | README |
| Automation | Queues, scheduled start, **shutdown device when done** | README |
| Organization | Auto-categorization by file type | README |
| UX | Multi-select (Ctrl/Shift/Ctrl+A/drag); tray; completion sound; file association; autostart; 8 languages | README + app file names |
| App lifecycle | **Self-update: on launch + every 6 h; mandatory; version.json from GitHub Releases; SHA-256 verified; silent install + self-restart** | README behavior table |
| Platform | Per-user installer (Inno Setup), no admin; data in `%APPDATA%\Ezoo\EzooDownload\data`; **credentials/proxy stored in plaintext (disclosed)**; no telemetry; unsigned (SmartScreen warning acknowledged) | README + installer/ |
| Android | Separate Android build; android crate contains adblock.rs | tree metadata + release 1.0.14 |
| Out of scope | BitTorrent (bt.rs, torrent.rs, torrent_ui.rs) | tree |

### B) Ghost Downloader 3 (Python/PySide6 via Nuitka; Win/macOS/Linux/Android; GPL-3.0)

| Category | Feature | Evidence |
|---|---|---|
| Engine | **"Smart chunking without file merging"**: all subworkers write into one file at offsets (part file `*.ghd`; async batched FileWriter ≈16 MB buffer / 4 MB batches / 512 KB flush, single write thread); per-subworker record file stores packed (start, position, end) triples, rewritten each second after flush → resume | README + features/http_pack/task.py + app/platform/file_writer.py |
| Engine | **"Automatic Speed Boost"** (docs name) — adaptive connection escalation with payoff verification; algorithm below in §4-C1 | docs/features + http_pack/task.py `_autoSpeedUp` |
| Engine | Work redistribution: split slowest subworker's remaining span; hand off to an empty (0-byte) neighbor | http_pack/task.py `_splitSlowest`, `_reassignSubworker`, `_emptyRightOf` |
| Engine | **Range-response validation**: each 206's Content-Range is checked against the requested span; N consecutive bad responses → server declared non-range → fall back to single stream; missing Content-Length → no ranges | http_pack/task.py `matchRange`, `MAX_BAD_RANGE_RESPONSES` |
| Engine | Default 8 subworkers (config range 1–256); small files get 1 | cfg.preBlockNum + task.py |
| Network | **TLS/HTTP client identity emulation ("Emulate Identity")**: engine families chrome/edge/firefox/opera/safari/okhttp (+Android/iOS variants) with version pinning; Automatic mode = extension tasks match source-browser UA, manual tasks use latest Chrome; "raw" disables; per-task switch via Edit | docs/network/tls-fingerprint + app/client.py (wreq) |
| Network | **Identity Presets**: per-host wildcards (`*.example.com`), priority by order (drag); a preset carries fingerprint AND per-domain proxy; presets matched in order | docs (both pages) + client.py `matchIdentityPreset` |
| Network | Global proxy http/https/socks4/socks5 with auth; per-protocol support matrix (FTP: socks-only); local extension↔app traffic never proxied; explicit no-proxy env handling | docs/network/proxy + client.py |
| Protocols | HTTP(S), FTP/FTPS, Magnet/BT (libtorrent), M3U8/DASH (N_m3u8DL-RE as external engine), **eD2k (own Kelpie engine)** | README references + features/ packs |
| Video | yt-dlp in **library mode with wreq** (ADR-0007); YouTube + Bilibili with **clip selection**, any quality, subtitles, playlists, multi-part episodes | README EN/ZH + ADR |
| Plugins | **Feature Packs** ecosystem (manifest.toml + python pack per protocol/site: arxiv, bili, bittorrent, ed2k, ffmpeg, ftp, github, huggingface, m3u8, wrapped_link, yt_dlp, zip); public plugin API pending (roadmap) | features/ tree + README roadmap |
| Formats | **Remote ZIP selective extraction** (zip_pack): Range-read archive tail → central directory (ZIP64) → list entries → user selects files → only needed byte spans downloaded (sparse view) → local extract; STORED/DEFLATE/BZIP2/LZMA/ZSTD | features/zip_pack/pack.py |
| Network | GitHub asset downloads with **per-step fallback URL ladder** (mirror/proxy prefixes) — failover inside one task step; HuggingFace pack with **mirror-site selection** (preset/custom) | github_pack/pack.py, huggingface_pack/config.py |
| Integration | **aria2-compatible RPC** (aria2.getVersion / getGlobalOption / getSessionInfo / addUri) on its own toggleable port — third-party tools (e.g. LinkSwift) push tasks | app/services/aria2_rpc.py + docs |
| Integration | Browser extension from **cat-catch** upstream: resource sniffing, popup lists all media, download takeover, recorder/WebRTC/cache-capture fallback, batch images, media control | README + browser_extension/ |
| Task editing | **Edit task mid-flight**: URL re-parse (progress kept if content matches, else re-prompt), filename, folder, **live subworker count**, per-task proxy, per-task fingerprint, request-headers editor with **cURL paste**, request-header presets; multi-file selection changeable in any state — unchecked files keep data, completed task "revives" when new files selected | docs/features/editing-tasks |
| Batch | Batch add with template syntax; batch images | docs index |
| Automation | Scheduler/Plan: auto shutdown/hibernate, added "Quit" action (v4.6) | releases + docs |
| Organization | Auto-categories by extension; remember last folder; name-conflict queue (disk is truth — ADR-0014); checksums incl. full-archive ZIP verify (v4.6.2) | releases + services |
| App lifecycle | Windows self-update updates "Installed Apps" version (v4.6.3); Linux in-app updates (non-AppImage, v4.6); Android incremental updates via hdiffpatch (ADR-0038); single-instance via local-socket argv forwarding (ADR-0020/21); `ghd` CLI: probe/add/tasks/task/pause/start/remove/wait, torrent `--select 0,3` | releases + ADRs + README |
| Benchmark | Public benchmark page vs IDM/Motrix Next/Gopeed with honest methodology (single run, time-of-day caveat, unequal-connection disclosure) | docs/benchmark |
| Overlap (already in AFRAIM72) | segmented downloading, resume, checksums, retry ladder, mirrors, categories, scheduler, shutdown-on-done, browser takeover, CLI, batch, clipboard | — |

### C) Prism (Rust + Tauri 2 + React 19; Win/macOS/Linux; MIT)

| Category | Feature | Evidence |
|---|---|---|
| Engine | **IDM-style dynamic segmentation / work stealing**: segment {start, pos, end} with atomically shrinkable end; idle worker claims the largest remainder; splits it at 4 KiB-aligned midpoint if remainder ≥ 2×min_split (512 KiB default); refined split point at the victim's current bounded-request end so the victim's socket survives; victim notices shrunk end on next chunk and drops its connection; **racing** of slow tails; single-segment mode for range-less servers | ARCHITECTURE §4.2 + segmented/table.rs |
| Engine | **Probe without extra round trip**: first request `Range: bytes=0-`; 206 proves ranges + size and its body becomes worker 0's stream; 200 → single connection | ARCHITECTURE §4.2 |
| Engine | **Per-worker dedicated HTTP client/connections** (own TCP, HTTP/1.1 default; HTTP/2 opt-in per download; HTTP/3 experimental); deterministic keep-alive reuse for the next range | ARCHITECTURE §4.2 |
| Engine | **Learned per-host connection limits (HostLimits)**: refused extra connection (429/503/403-after-probe/connect-reset) → lower target to active count, remember per host with TTL, so future downloads start below the cap; failed worker retried with backoff | ARCHITECTURE §4.2 + hostlimits.rs |
| Engine | Retries: exponential backoff + jitter (0.5 s·2ⁿ, cap 30 s); per-worker no-progress give-up; task fails only when no worker can progress; typed fatal errors | ARCHITECTURE §4.2 |
| Engine | **Resume integrity**: ResumeState {url, final URL, size, ETag, Last-Modified, segments}; resume request carries **If-Range** (strong ETag else Last-Modified); 200-or-changed → ValidatorMismatch → user asked to restart; **checkpoint order: snapshot → fsync data → persist snapshot** (state never claims bytes not on disk) | ARCHITECTURE §4.2 + resume.rs |
| Engine | **Straight-to-disk I/O**: positioned writes into final-name `.prismpart` (seek_write on Windows / write_all_at on Unix), 1 MiB worker buffers; **NTFS sparse before set_len** (avoids zero-fill stalls on out-of-order writes), `fallocate` on Linux; free-space pre-check; fsync + atomic rename | ARCHITECTURE §4.2 |
| Engine | **Hierarchical token-bucket speed limiting** [download ⊂ queue ⊂ global], ≤16 KiB grants, live-adjustable; quick status-bar presets (10 MB/s / 2 MB/s / 256 KB/s) + Ctrl+L toggle | ARCHITECTURE §4.2 + release v1.2.13 |
| Engine | Redirects (max 10) with final-URL reuse by workers + fallback if signed target expires; cookies/referer/UA/headers forwarded from browser; **Basic/Digest/NTLM auth** (NTLM works thanks to per-worker connection); proxy none/system/HTTP(S)/SOCKS5 per download or global | ARCHITECTURE §4.2 |
| Engine | Mirrors: workers round-robin across validated mirrors (same size/validators); failing mirror benched; `change_url` with size validation (IDM "Refresh download address") | ARCHITECTURE §4.2 |
| Protocols | FTP/FTPS multi-connection (REST+RETR); HLS (master/variant pick, parallel segments, AES-128, EXT-X-MAP, ffmpeg remux); DASH (dash-mpd, parallel fetch, mux) | ARCHITECTURE §4.2 |
| Video | Managed yt-dlp/ffmpeg (locate/download/SHA-256-verify/update); **accelerated path**: engine downloads HTTP formats, ffmpeg muxes; yt-dlp fallback; SponsorBlock; subtitles saved as SRT by default ("Original" keeps WebVTT); MP4 to 8K/HDR or MP3-only | ARCHITECTURE §5 + releases v1.2.13 + README |
| AI | **Hugging Face model downloader**: by name/link/search; picks files you need (one GGUF version, one weights format); per-file SHA-256; gated models via token (also reuses `hf auth login` token; token sent only to HF); hf-mirror.com mirror; LM Studio folder; dedicated queue | README + FAQ |
| Integration | **MCP server + CLI through the same native-messaging helper** (`prism-native-host mcp`): opt-in in Settings → MCP & CLI; when off, requests get an explanatory note; tools: add_download, list, get, wait_for_download (≤30 min), pause/resume, remove (**files are never deleted by agents**), get_statistics, queues, set_speed_limit, show_prism; CLI `--json`, exit codes 0/1/2; helper auto-starts Prism in background | docs/guide/agents-and-command-line.md + release v1.3.0 |
| Integration | Browser extension MV3 (Chrome Web Store + Firefox AMO, one TS codebase); native messaging → tiny host → loopback HTTP with 256-bit bearer token (ipc.json); host launches app if stale; **Alt-click bypass**; in-page video button (MP4/quality or MP3); popup lists every found stream with qualities; right-click "Download all links/images/videos" selection dialog; **Settings → Browser integration: per-browser status + one-click Repair**; measured takeover ≈257 ms | ARCHITECTURE §6 + browser-extension.md + benchmarks |
| Organization | Categories (builtin + custom, extension rules, per-category folders); multiple queues (concurrency, limit, ordering) with schedules (start/stop time, weekdays, once/daily) and **post-queue actions: exit/sleep/hibernate/shutdown/lock/command/sound**; batch pattern expansion `file[001-100].zip`, `[a-z]`, text import; site grabber (depth, same-domain, filters, login, project persistence); clipboard monitor | ARCHITECTURE §5 |
| Reliability/UX | **"File missing" state** for completed downloads whose file was moved/deleted (unplugged drive excluded, quiet presentation); "Already in your list" duplicate hint in download window; Keep-in-list lock; continue downloads on app start; recent-folders picker; toolbar button customization; interface size scaling; mini window; drop zone | releases v1.2.13–v1.2.17 |
| Data | **Statistics page**: today/7/30-day/all-time, per-day column for 30 days, top sites, per-category; local-only; removed downloads stay counted; Clear statistics | release v1.2.17 |
| Security | Antivirus hook post-download (Defender MpCmdRun / clamscan / custom); yt-dlp/ffmpeg binaries SHA-256 verified before use; loopback-only IPC | ARCHITECTURE §5/§10 |
| Tooling | `prism-testserver` (throttle per connection, drop %, no-range, redirects, auth, connection limits) used for reproducible SHA-256-verified benchmarks vs curl/aria2c; fuzzing module in engine | docs/benchmarks.md + tree |
| Overlap (already in AFRAIM72) | segmented ≤32 (AFRAIM72: 64), dynamic chunks, resume journal, checksums, retry ladder, mirrors w/ probe, per-host limiter, throttle, categories, scheduler, batch, grabber, clipboard, browser bridge + MV3, single-instance, CLI serve, URL change | — |

---

## 4. Deep analysis — TOP candidates (clean-room functional specs)

Priorities: P0 = next release, P1 = soon, P2 = planned, P3 = backlog, P4 = probably skip.

### C1. Adaptive connection escalation with payoff verification — "speed plateau boost" (Ghost)
- **Priority P0 · Complexity M · Category: engine/throughput**
- **What/why:** AFRAIM72's dynamic chunk queue reassigns work when segments finish; it never tests whether *more connections* would raise throughput. On per-connection-throttled servers (most CDNs), adding connections is the only lever; on saturating servers, adding connections wastes sockets and can trigger limits. Ghost's docs call this "Automatic Speed Boost" (detects bandwidth headroom, increases threads during download). Evidence: Ghost benchmark page (QGIS 550 MB: 6m14s vs IDM 18m22s on 1000 Mbit line) demonstrates plateau-escalation value.
- **Operational workflow (clean-room):** once per second, sample aggregate download speed; keep a small rolling window (≈5 samples). If the window is *stable* (every sample within ~15% of the window average), treat the connection count as the binding constraint: provision extra connections by splitting the largest remaining span, then mark the "experiment start". After a settle period (≈5 s), compare (a) relative growth in connection count vs (b) relative growth in speed. If speed gain < ~0.8× connection growth, escalation is not paying off → stop escalating for this task permanently. Otherwise reset the experiment clock and try again, up to the configured max connections.
- **Behavioral details worth copying (as ideas):** (i) the *stability gate* prevents acting on noise; (ii) the *payoff gate* learns per-task that extra connections don't help and stops retrying (prevents oscillation); (iii) escalation is implemented as *redistribution* (split the slowest/largest span), so work is never duplicated; (iv) entire feature is per-task and toggleable by a global setting.
- **Use cases:** throttled CDN/mirror downloads; "why is IDM faster than a plain browser" situations; automatic behavior for novice users (no manual connection tuning).
- **Acceptance criteria ideas:** on a per-connection-throttled local test server, aggregate speed rises to ≈N×limit with ≤2 escalation rounds; on an unthrottled server, connection count stays near the initial value (payoff gate trips); no oscillation (≤1 rollback per task); per-task + global toggle; metric logged (workers/10 s vs speed).
- **Risks:** interaction with AFRAIM72's per-host limiter and server 429s (escalation must stop on host-refusal signals); speed-meter noise on Wi-Fi (mitigate: stability gate); interacts with alt-speed (pause escalation while alt-speed active).
- **Dependencies:** existing dynamic chunk queue, speed meter, per-host limiter. No new crates.
- **Sources:** https://gd.xychr.com/en/docs/features/ ; http_pack/task.py (behavior read, GPL — spec is behavioral only)

### C2. Range-response validation with lying-server fallback (Ghost; Prism checks Content-Range too)
- **Priority P0 · Complexity S–M · Category: engine/reliability**
- **What/why:** some servers accept `Range` but answer 206 with a Content-Range that doesn't match the requested span (or 200), producing silently corrupt files. Ghost validates every 206 against the requested span and counts consecutive violations; after N bad responses the task is demoted to single-stream (and resume records dropped). Prism validates Content-Range on probe/resume.
- **Clean-room spec:** each ranged response must satisfy: status 206, unit `bytes`, returned span exactly equals the requested [start,end] (allow total as `*` or exact). Track consecutive mismatches per download; on threshold (e.g., 3): mark host as "range-unreliable", stop ranged mode for this download, restart the file from 0 in single-stream mode, and record the outcome in the per-host cache so future downloads probe more defensively. Missing Content-Length on the probe → treat as non-ranged from the start.
- **Use cases:** anti-crawler servers that fake 206; middleboxes that strip ranges; corrupted-file bug prevention.
- **Acceptance criteria ideas:** test server that returns wrong Content-Range 50% of the time → download completes byte-exact (SHA-256) via fallback; normal servers unaffected; event/warning surfaced in UI once per host.
- **Risks:** false positives on quirky-but-honest servers (mitigate: consecutive-count threshold, not single strike).
- **Dependencies:** existing segmented engine + journal; per-host cache (extend existing per-host limiter store).
- **Sources:** features/http_pack/task.py; https://gd.xychr.com/en/docs/network/tls-fingerprint/ (403 context); Prism ARCHITECTURE §4.2.

### C3. Checkpoint ordering invariant: data-fsync before state-persist (Prism)
- **Priority P0 · Complexity S · Category: engine/reliability**
- **What/why:** Prism states an explicit crash-safety invariant: persisted resume state is written **only after** the data it references is flushed/fsynced ("snapshot → fsync data → persist snapshot"), so the journal never claims bytes that aren't on disk. This is exactly the class of bug that ruins resume-after-power-loss.
- **Clean-room spec (verification + hardening task, not new code concept):** AFRAIM72's resume journal watermark must satisfy: for any crash point, replayed state ≤ durable bytes. Concrete checklist: (1) flush+fsync data file before appending/syncing the journal entry; (2) journal append is atomic (small sequential record + fsync); (3) on load, truncate/ignore any journal tail beyond validated data length; (4) property/fuzz test: random kill between write and journal steps → replay must never skip or claim phantom bytes; (5) document the ordering in the design doc.
- **Acceptance criteria ideas:** crash-injection test (kill -9 at randomized points during 2 GB download, 50 runs) → resume always yields SHA-256-correct file; journal never ahead of data.
- **Risks:** fsync frequency vs throughput (batch: fsync at ≥1 s cadence or N MB, always before journal sync).
- **Sources:** Prism ARCHITECTURE.md §4.2 "Resume"/"Disk I/O".

### C4. Resume validators: If-Range + explicit "file changed on server" flow (Prism)
- **Priority P1 · Complexity M · Category: engine/reliability**
- **What/why:** resuming against a changed remote file silently corrupts data. Prism carries ETag (strong) / Last-Modified from the original fetch and sends `If-Range` on the resume request; if the server answers 200 or validators changed → `ValidatorMismatch` → manager asks the user to restart (vs silently resuming wrong bytes).
- **Clean-room spec:** store validators (strong ETag preferred; else Last-Modified; size always) with each journal. On resume: first request includes `If-Range: <validator>`; interpret response: 206 → safe continue; 200 → server ignored If-Range (or file changed) → compare recorded size/validators if obtainable via HEAD; if changed → surface "File changed on server — resume or restart?" dialog with a "restart from scratch" default for mismatches; never auto-merge across a validator change.
- **Use cases:** multi-day downloads of mutable artifacts (installers, datasets); mirror failover (validators differ per mirror).
- **Acceptance criteria ideas:** test server mutating content between sessions → AFRAIM72 prompts instead of corrupting; unchanged server → resume proceeds with no extra round trip beyond the ranged GET.
- **Risks:** weak ETags (must detect `W/` and fall back to Last-Modified+size); mirrors with different validators (validator set per mirror).
- **Dependencies:** journal schema addition (v5→v6 settings/journal migration).
- **Sources:** Prism ARCHITECTURE.md §4.2 "Resume".

### C5. Learned per-host connection limits with TTL (Prism "server-aware")
- **Priority P1 · Complexity M · Category: engine/network**
- **What/why:** AFRAIM72 has a *configured* per-host limiter; Prism *learns* limits: when an extra connection is refused (429/503, 403 after a successful probe, connect refused/reset before any byte), the engine lowers that download's target to the currently-active count, remembers it per host (with TTL), and retries the failed worker later with backoff — later downloads start below the learned cap instead of rediscovering it painfully each time.
- **Clean-room spec:** per-host record {learned_max_connections, learned_at}; on refused extra connection → set learned_max = active_count - 1 (floor 1); subsequent downloads to that host cap at learned_max until TTL expires (e.g., 24 h) or a successful higher-connection download raises it; keep a manual override in settings ("never learn below 4"); UI surfacing optional (host info tooltip).
- **Acceptance criteria ideas:** test server accepting exactly 4 connections → first download settles at 4 without task failure; second download to same host starts ≤4 immediately; TTL expiry re-probes.
- **Risks:** mislearning from transient 503s (mitigate: only learn on *extra-connection* refusals after a good probe; require repeat before hard-learning); interplay with C1 escalation (escalation must respect learned cap).
- **Sources:** Prism ARCHITECTURE.md §4.2 "Server connection limits"; hostlimits.rs (MIT).

### C6. Remote ZIP selective extraction ("browse a ZIP on a server, download only some files") (Ghost)
- **Priority P2 · Complexity M–L · Category: formats/unique**
- **What/why:** huge archives (game patches, datasets) often needed only partially. Ghost range-reads just the archive tail (last ~64 KiB+EOCD) to locate the central directory (incl. ZIP64), lists entries, lets the user tick files, then downloads only the byte spans those entries occupy and extracts them locally. Supported methods: STORED/DEFLATE (+BZIP2/LZMA/ZSTD in Ghost).
- **Clean-room spec:** given a URL with a ZIP content type (or .zip name): (1) issue tail range request; (2) parse EOCD (and ZIP64 EOCD locator/record) to fetch the central directory; (3) show entry list (name, size, compressed size, date) in a picker dialog; (4) on confirm, compute minimal contiguous byte spans for selected entries (merge adjacent), download them as a special segmented task writing into a local temp file (or sparse target), then extract selected entries locally; (5) report which archive members were extracted; optional "extract everything" = normal download path. Method support: STORED + DEFLATE first; others later.
- **Use cases:** pulling one folder out of a 20 GB archive; saving bandwidth on metered links; preview-before-download.
- **Acceptance criteria ideas:** against a local test ZIP (ZIP64 + STORED/DEFLATE mix): select 2 of 500 entries → bytes downloaded ≈ spans only; extracted files byte-identical; corrupted EOCD → clear error.
- **Risks:** streaming-compressed member boundaries (need exact span math incl. local headers and descriptors); servers without range support → graceful degradation to full download; UI picker complexity.
- **Dependencies:** existing segmented engine; a ZIP central-directory parser (crate or minimal in-house parser).
- **Sources:** features/zip_pack/pack.py (GPL — behavior-only spec), https://github.com/XiaoYouChR/Ghost-Downloader-3.

### C7. Agent control surface: MCP + scriptable CLI through the existing helper (Prism)
- **Priority P2 · Complexity M · Category: integration/automation**
- **What/why:** Prism 1.3.0 exposes downloads to AI agents (MCP) and scripts via one binary (`prism-native-host mcp` / CLI subcommands), opt-in in Settings, with a safety rule: **agents/scripts can never delete files — remove only unlists**. AFRAIM72 already has `serve` on 127.0.0.1:7272; this candidate is an *interface layer*, not an engine change: an MCP stdio adapter + richer wait/limit/queue verbs + the no-delete rule.
- **Clean-room spec:** opt-in toggle in settings (default off; when off, requests answered with a note explaining where to enable). Tools/verbs: add (url, folder, name, start-now/later/queue, optional quality passthrough for video module later), list (filters: state/search/limit), get (state/progress/speed/eta/path), wait (id(s), timeout, returns terminal state), pause/resume (id(s)|all), remove (list-only, never deletes files; state this in tool description), stats, queue start/stop, limit (global rate or off), open/focus app. JSON output mode + documented exit codes (0 success / 1 refused-or-not-finished / 2 usage error). Reuse the existing bridge auth (token file); the MCP adapter runs locally as a thin stdio↔HTTP client of 7272.
- **Use cases:** "download X and tell me when it's done" agent workflows; scripted pipelines (`--wait`), CI artifact fetches.
- **Acceptance criteria ideas:** MCP config copyable from settings; wait returns promptly on completion/failure; remove with `--files` (destructive) exists only in the human CLI, never exposed to agents; all verbs covered by an integration test against a local server.
- **Risks:** prompt-injection via URLs/listings (mitigate: remove-only-unlists invariant, no shell exec verbs); duplicate concepts with existing serve API (map, don't fork).
- **Sources:** https://github.com/FortoGraphy/prism-download-manager/blob/main/docs/guide/agents-and-command-line.md ; release v1.3.0 notes.

### C8. Client identity / TLS-fingerprint emulation with per-host identity presets (Ghost)
- **Priority P2 · Complexity L · Category: engine/network/anti-blocking**
- **What/why:** some sites 403 non-browser clients by TLS/HTTP2 fingerprint. Ghost emulates real-browser fingerprints (engine families chrome/edge/firefox/opera/safari/okhttp + mobile, version-pinned), auto-matches the source browser for extension-originated tasks, defaults manual tasks to latest Chrome, allows "raw" mode, per-task switching in Edit, and **per-host Identity Presets** (wildcard host patterns, drag-priority) that also carry per-domain proxy.
- **Clean-room spec:** settings: emulation mode {automatic | none | fixed-family(+version)}; automatic = tasks arriving from the browser bridge reuse that browser's UA/family; manual tasks default to current Chrome profile. Host presets: ordered list {host patterns (wildcards), fingerprint choice, optional per-host proxy, optional header overrides}; first match wins. Per-task override in the edit dialog; a "no emulation" mode that stops masking UA/sec-ch-ua headers. Implementation note for Rust: fingerprint emulation requires a client crate that controls TLS handshake + HTTP/2 settings (e.g., rquest-family) — **heavy dependency weight**: expect binary size + tracking burden as browser versions march on; gate behind a feature flag.
- **Use cases:** 403/empty-file sites; per-domain proxies for geo-limited mirrors; privacy-consistent downloads.
- **Acceptance criteria ideas:** against a fingerprint-checking test endpoint, emulated profile passes, default client fails; preset with wildcard + proxy applies to matching hosts only; extension task inherits source-browser identity.
- **Risks:** large dependency; maintenance treadmill; legal/ToS gray zone on some sites (document honestly); interaction with header presets.
- **Dependencies:** HTTP client swap or wrapper for emulated tasks; preset store (fits existing per-host config).
- **Sources:** https://gd.xychr.com/en/docs/network/tls-fingerprint/ ; https://gd.xychr.com/en/docs/network/proxy/ ; app/client.py (behavior read).

### C9. Edit-in-place task options: live connection count, per-task proxy/headers, cURL paste, header presets (Ghost)
- **Priority P2 · Complexity M · Category: ux/task-editing**
- **What/why:** AFRAIM72 already supports URL change mid-flight (overlap). The *remaining* unique value from Ghost's Edit Task: (a) increasing/decreasing connections takes effect immediately on a running task; (b) per-task proxy and per-task fingerprint; (c) request-headers table editor that accepts **pasted cURL commands**; (d) saved request-header presets applied to new tasks; (e) multi-file selection changes in any state without deleting downloaded data ("revive" completed tasks by selecting more files).
- **Clean-room spec (behavior-only):** Edit dialog for running/waiting tasks: connection-count stepper applies live (grow: split largest span; shrink: stop workers at span boundaries and keep their partial work). Per-task proxy/identity override wins over global. Headers editor: table rows + "paste cURL" parser extracting method/URL/headers/cookies/data; preset store with apply-on-new-task. Changing a URL with matching content validators keeps progress; otherwise confirm re-download (matches existing AFRAIM72 URL-change behavior).
- **Acceptance criteria ideas:** shrink 16→4 connections mid-download: task continues, journal stays valid; cURL paste populates headers exactly; preset applied to next added task.
- **Risks:** live-count changes interacting with escalation (C1) and learned limits (C5) — define precedence (manual > learned > escalated).
- **Sources:** https://gd.xychr.com/en/docs/features/editing-tasks/

### C10. aria2-compatible RPC minimal surface (Ghost)
- **Priority P3 · Complexity M · Category: integration/interoperability**
- **What/why:** Ghost implements a *subset* of aria2's JSON-RPC (getVersion, getGlobalOption, getSessionInfo, addUri) so existing third-party front-ends (e.g., LinkSwift, web UIs) can push tasks with zero migration cost. For AFRAIM72 this is an interoperability play: many tools speak aria2 RPC; implementing the minimal add/query subset makes AFRAIM72 a drop-in backend.
- **Clean-room spec:** JSON-RPC 2.0 over HTTP (and optionally WebSocket) on a toggleable port; methods: describe version (as aria2-compatible string + AFRAIM72 suffix), addUri (single/multi with options subset: dir, out, header, proxy, max-connection-per-server where mappable), tellStatus/tellActive-style query if needed by the front-end (Ghost starts with only the four above — minimalism is the point), secret-token auth (existing token).
- **Acceptance criteria ideas:** a known aria2 front-end lists AFRAIM72 and adds a download successfully; non-implemented methods return proper RPC errors.
- **Risks:** protocol-compatibility rabbit hole (cap the subset explicitly); confusion with the native serve API (document both).
- **Sources:** app/services/aria2_rpc.py; https://gd.xychr.com/en/docs/ (Aria2 RPC page).

### C11. Persistent statistics with top sites/categories (Prism)
- **Priority P3 · Complexity S–M · Category: data/insights**
- **What/why:** Prism keeps local-only, persistent download statistics: today / last 7 / last 30 days / all-time; a per-day column for 30 days; most-downloaded sites; per-category totals; removed downloads stay counted; "Clear statistics" resets. AFRAIM72 has session stats only.
- **Clean-room spec:** daily rollup table (bytes, count, per category, per host) written on completion and on day rollover; retention window configurable; aggregation queries for ranges; UI page with bar columns; "clear" action; strictly local (no telemetry).
- **Acceptance criteria ideas:** restart survives; host/category drill-down matches raw rows; no performance regression on 10k-row DBs (index by day).
- **Sources:** Prism release v1.2.17 notes.

### C12. Extension pairing robustness + one-click repair/status page (Prism; Ghost candidate ports)
- **Priority P2 · Complexity S–M · Category: integration/browser**
- **What/why:** Prism ships a Settings → Browser integration page showing per-browser connection status with a one-click Repair (re-registers the native-messaging manifest, re-writes ipc config), plus first-run guided pairing that opens the store page and turns green when connected. Ghost's listener tries a list of candidate ports with auto-select fallback (ADR-0026) when the default is taken. AFRAIM72 has a bridge on a fixed port + token; pairing failures are a classic support burden.
- **Clean-room spec:** settings page lists each detected browser profile with status (last handshake time, extension id match); "Repair" re-writes native-messaging manifest + re-issues token; listener falls back to a small candidate-port list and reports the chosen port into the manifest; a "Test connection" button; troubleshooting hints (ComSpec issue on Windows, Flatpak/Snap browser limits as documented by Prism).
- **Acceptance criteria ideas:** breaking the manifest and pressing Repair restores connection without app restart; port conflict → auto-fallback + manifest updated; per-browser status accurate.
- **Risks:** per-browser manifest paths (registry/JSON) maintenance across browsers.
- **Sources:** https://github.com/FortoGraphy/prism-download-manager/blob/main/docs/guide/browser-extension.md ; ARCHITECTURE §6; Ghost ADR-0026.

### Also noted (short)
- **Ezoo mandatory silent self-update (P3, anti-pattern warning):** 6 h cadence, SHA-256-verified, silent install + self-restart — but *mandatory*. For AFRAIM72: opt-out checking + verified staged update is fine; never force. Source: Ezoo README behavior table.
- **Tool self-update (yt-dlp/FFmpeg auto-update daily) (P2 when video module lands):** both Ezoo (daily) and Prism (managed, SHA-256-verified) keep extractors fresh; matches AFRAIM72's partial HLS module future. Source: Ezoo README; Prism ARCHITECTURE §5.
- **Ghost "batch images" / Prism "download all links/images/videos" right-click (P3):** extension-side page-scan → selection dialog. Overlaps existing bridge but adds a mass-select UX.
- **Ghost completion sound decoupled from notifications (P4):** tiny; AFRAIM72 already has on-complete hook.
- **Prism "File missing" state (P3):** quiet re-check of completed files with drive-away exclusion. Nice polish; cheap.
- **Prism post-download antivirus presets (P4):** overlaps AFRAIM72's on-complete hook (specialization only).

---

## 5. Common-problem solutions (cross-project)

| Problem | Ezoo | Ghost | Prism |
|---|---|---|---|
| Slow/throttled segments | Up to 32 connections; per-file + global limits | Default 8 subworkers (1–256); "Automatic Speed Boost" escalates connections after stable speed plateau with payoff gate; split slowest / reassign to idle | Dynamic work stealing: split largest remainder at midpoint/victim-request-end; race slow tails; per-worker TCP connections (HTTP/1.1) |
| Resume integrity | Resume across app restarts; checksums module | Per-subworker (start,position,end) record rewritten each second after writer flush; `*.ghd` single-file part; range-revalidation (`matchRange`) | Snapshot → fsync data → persist snapshot; If-Range (ETag/Last-Modified); ValidatorMismatch → ask restart; `.prismpart` atomic rename |
| Multi-URL/mirrors | — (not evidenced) | GitHub pack per-step fallback URL ladder; HF mirror site selection (preset/custom) | Workers round-robin over validated mirrors; failing mirror benched; change_url with size validation |
| Proxies | Global proxy (plaintext-stored, disclosed) | Global http(s)/socks4/socks5+auth; **per-domain proxy via identity presets**; per-task override; ext↔app never proxied | Per-download or global; none/system/HTTP(S)/SOCKS5(h); Basic/Digest/NTLM per connection |
| Per-task options | Per-file speed limit | Edit dialog: URL, filename, folder, live subworker count, proxy, fingerprint, headers (+cURL paste, presets), file re-selection | set_connections/set_speed_limit/change_url on handle; per-download proxy/auth; queue-level limits |
| Disk space / slow disks | — (not evidenced) | Space preallocation + async batched I/O (v4.6.2) prevents UI freezes on slow drives | Free-space check before allocation; NTFS sparse before set_len; fallocate on Linux; positioned writes, no merge step |
| Notifications | Completion sound (sound.rs); tray | desktop-notifier; taskbar progress; completion sound independent of notifications (v4.6.3) | Desktop notifications; post-queue action "sound"; completion dialog with verify/open |
| Extension pairing | In-app guided install; fixed port 9614, strict request filtering; cookies+title only | Candidate ports + auto-select (ADR-0026); takeover via downloads API + webRequest sniffing; cat-catch fallbacks | Native messaging host + loopback bearer token; auto-launch app; per-browser status + one-click Repair; guided onboarding |
| TLS fingerprinting | — (not evidenced) | "Emulate Identity": browser-engine fingerprints, auto-match source browser, version pinning, per-host presets (heavy wreq dependency) | — (not implemented; relies on reqwest/rustls default) |
| Archive/preview | ZIP module (unzip.rs — behavior UNVERIFIED); video-part preview via OpenH264 re-render | **Remote ZIP selective extraction** (tail+central dir via Range, sparse spans, STORED/DEFLATE/BZIP2/LZMA/ZSTD) | Media tools: convert/shrink/ZIP jobs for finished files (local) |
| Site grabber | Site Grabber (grab.rs + UI) | Batch images grab; cat-catch sniffing incl. recorder/WebRTC/cache | Crawler with depth/same-domain/filters/login; "Download all links/images/videos" from extension |
| Video detection | yt-dlp + FFmpeg bundled, daily auto-update; playlists; part download | yt-dlp library mode; extension popup lists all media; quality/subtitle pickers; Bilibili/YouTube clip selection | Managed yt-dlp/ffmpeg w/ SHA-256; in-page video button; accelerated HTTP-format path + mux; SRT subtitles default |
| Update delivery | Mandatory silent self-update, 6 h, SHA-256 | Windows self-update w/ Installed-Apps version; Linux in-app; Android incremental | Release page + SHA256SUMS.txt; website badges (no in-app updater evidenced) |
| AI/automation | CLI (cli.rs) | `ghd` CLI (probe/add/wait…); aria2 RPC subset | MCP + CLI via native host; wait/limit/queues; agents can't delete |

---

## 6. Risks and open questions

1. **Ezoo behavioral knowledge is README/strings/tree-level only** (license forbids code reuse; we did not read code). Anything marked UNVERIFIED above (e.g., Ezoo's ZIP behavior, exact grabber depth options, Android adblock scope) needs a behavior probe via the public installer if pursued.
2. **"VibeSpeed" remains unverified** — zero occurrences in repo, docs, release notes. The correct term for the acceleration feature is **"Automatic Speed Boost"** (docs) / smart chunking + auto bandwidth adaptation (README). Do not use the term in AFRAIM72 docs.
3. **Ghost benchmark claims are single-run, self-published** (their own page admits sensitivity). Treat ratios (esp. QGIS 6m14s vs 18m22s) as directional, not reproducible targets. Prism's benchmarks are reproducible (script + test server) and SHA-256 verified — a model worth imitating if AFRAIM72 publishes benchmarks.
4. **Dependency weight for TLS emulation (C8):** Ghost pays with wreq (Rust core via Python, Nuitka bundle). In AFRAIM72 the equivalent is a large Rust HTTP-client swap; decide behind a cargo feature flag and confirm MSRV/binary-size budget before committing.
5. **C1 + C5 interplay:** escalation (add connections) and learned host limits (refuse to add) can fight; define precedence: manual > learned cap > escalation; escalation must hard-stop on 429/503 signals.
6. **Open question — Ezoo EF2 scope:** Ezoo's ef2.rs suggests EF2 import/export like AFRAIM72's; whether their EF2 covers the same fields is UNVERIFIED (interop check worth doing if .ef2 ecosystem matters).
7. **Open question — Ghost Feature Packs public API:** roadmap says API stabilizing; if AFRAIM72 ever wants a plugin system, monitor their final shape rather than copying now.
8. **Prism racing semantics** (duplicate-download of slow tails) are documented in code comments; the exact race-abort policy (winner keeps, loser aborts at which point) is inferable but not fully spelled out in ARCHITECTURE — treat our C6-adjacent "race" idea as P2 with own design.
9. **Rate limits:** GitHub REST API anonymous access was rate-limited during research; raw/codeload/atom worked. Future rounds should prefer tarballs + atom feeds.
10. **License hygiene:** all specs above are behavior-only. Ezoo additionally forbids *derivative publication*, so even structural mirroring of its UI must be avoided; nothing in the candidates above derives from Ezoo code.
