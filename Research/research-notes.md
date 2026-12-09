# RESEARCH NOTES — Download Manager Competitive Research (Stage 1 cumulative record)

- Research date: 2026-11-30
- Mode: `STANDALONE` (no target project files were provided; see Open Questions Q1 re: ezoo-download)
- Method: 4 parallel research agents; gold-standard inspection = git clone of actual source + official sites + GitHub API + issue trackers. All claims below carry evidence labels per the evidence-label policy (defined at HANDOFF §0 rule 4; clean-room §7.5): `VERIFIED` (read directly in source/pages), `VERIFIED (visual)`, `CORROBORATED`, `INFERRED`, `UNVERIFIED (marketing)`.
- Note: One agent initially inspected the wrong repo for C-06; C-06 was re-inspected properly (confirmed live via GitHub page fetch, then cloned). All digests below refer to the verified inspections.

---

## 1. Reference Inventory

| ID | Reference | Type | Status | Evidence quality |
|----|-----------|------|--------|------------------|
| C-01 | https://github.com/AhmedEzo686/ezoo-download | Competitor repo (product: "Ezoo Download") | Inspected — cloned `main` @ `351889d` (v1.0.13) | VERIFIED from source code |
| C-02 | https://github.com/anefzaoui/misterdownloadmanager | Competitor repo (product: "Mister Download Manager" / MDM) | Inspected — partial clone (blob:none), 2,776 files, 849 commits | VERIFIED from source code |
| C-03 | https://misterdownloadmanager.com/ | Official site of C-02 | Inspected — live fetch + repo build scripts (`tools/website/build.py`) | VERIFIED (site) + marketing claims labeled separately |
| C-04 | https://github.com/qbittorrent/qbittorrent | Competitor repo (product: qBittorrent) | Inspected — partial clone @ `9e9bb585c` (v5.3.1 released; v5.4.0 in development) | VERIFIED from source code |
| C-05 | https://www.qbittorrent.org/ | Official site of C-04 | Inspected — desktop-UA fetch (apex domain sits behind a Cloudflare managed challenge) | VERIFIED (site); `CORROBORATED` vs repo tags |
| C-06 | https://github.com/FortoGraphy/prism-download-manager | Competitor repo (product: Prism) | Inspected — cloned @ `698b47d` (v1.2.11), 948 tracked files | VERIFIED from source code |

Note: C-02/C-03 are one product (repo + site, verified consistent: deployed version 0.5.2 matches `Cargo.toml`; 21 site languages match `i18n/site/*.json`). C-04/C-05 are one product (site v5.3.1 matches repo tag).

---

## 2. Reference Digests

### C-01 — Ezoo Download (AhmedEzo686/ezoo-download)

**Overview**
- Windows desktop download manager written from scratch in Rust; 463 stars / 87 forks; v1.0.13 (tags v1.0.11–v1.0.13); ~50 commits, single branch `main`; README in Arabic; UI localized in 8 languages. `VERIFIED`
- Cargo workspace, 3 crates (~67k LOC Rust, 3 Slint UI files) + MV3 browser extension + Inno Setup installer + embedded Python 3.13 + bundled custom ffmpeg. `VERIFIED`

**Tech stack & architecture** (`VERIFIED`, file paths from clone)
| Component | Details |
|---|---|
| `crates/engine` (`swiftget-engine`) | Dynamic segmented HTTP downloads (up to 32 connections, work-stealing half of the largest remaining segment), resume/retries, HLS (.m3u8 + AES-128, refuses DRM-protected streams), DASH video+audio merge, torrents via `librqbit`, FTP, yt-dlp integration (link discovery only — download goes through own engine), grabber, queue/scheduler, rate limiting, self-update, clip cutting, local ffmpeg streaming (`clipserve`) |
| `crates/app` (`swiftget`, bin `EzooDownload`) | Slint GUI, tray, clipboard monitor, scheduler, i18n (8 languages, gettext `.po` + JSON), local HTTP API on `127.0.0.1:9614`, native-messaging bridge, Win32 specifics (registry, file associations, Win7 thunks) |
| `crates/host` (`ezoo-host`) | Native-messaging helper launched by the browser — avoids port conflicts; forwards signed requests; can start the app |
| `extension/` | MV3 Chrome/Edge + Firefox add-on: intercepts downloads (sends cookies/referrer), video/HLS sniffing, YouTube itag logic (`yt-core.js`, Node-testable), context menus, native messaging |
| `tools/`, `installer/` | Windows 7/8/8.1 legacy 32-bit build (`i686-win7-windows-gnu`, std built from source), custom minimal ffmpeg built from pinned FFmpeg commit + LAME + OpenH264 |

**Feature inventory (candidates)** — all `VERIFIED` from code unless noted
- Core download ops: multi-connection segmented HTTP (32 conns) [differentiated]; resume + retries; HLS + AES-128 (DRM refused by design); DASH merge; FTP; torrent via `librqbit`; yt-dlp discovery integration; grabber; clip cutting (`clipserve`).
- Queue & automation: queue/scheduler; clipboard monitor; time scheduler; rate limiting.
- UX: Slint GUI; tray; 8-language i18n (incl. Arabic); Win7-compatible UI thunks.
- Integrations: MV3 extension (download interception + video/HLS sniffing + YouTube itag logic); native-messaging host; local HTTP API (signed).
- Security: Ed25519-signed `version.json` updates (public key baked into binary + SHA-256 check); HMAC-SHA256 request signatures verified in constant time (`ring`); DPAPI-encrypted secrets (site passwords, proxy password); local-only bind + `X-SwiftGet` header + extension-origin checks + DNS-rebinding Host check; nonce-replay protection. `VERIFIED`
- Ops/quality: CI with SHA-pinned actions, cargo-audit, engine tests, extension tests, yt-dlp verified against published `SHA2-256SUMS`, own ffmpeg regression-tested, release gating on signed Firefox XPI, `SHA256SUMS.txt` per release. 127 engine tests; extension Node suites ran and passed. `VERIFIED`

**Observed weaknesses / pain points** (from code inspection; `VERIFIED`)
1. License mismatch: workspace `Cargo.toml` declares `license = "MIT"` but the `LICENSE` file is a proprietary all-rights-reserved "Ezoo Tech" license (GitHub shows "Other / NOASSERTION").
2. README outdated on privacy: says credentials/proxy are "saved as plain text without encryption", but code DPAPI-encrypts them (`config.rs` lines 222/393/437 via `secret::string`).
3. Legacy naming debt: internal crates still `swiftget` / `swiftget-engine` vs public brand "Ezoo Download".
4. `extension-signed/` holds a v1.0.4 XPI while manifest is 1.0.13; CI throws if a release lacks the signed XPI of the current version (release friction).
5. Rust toolchain not available in the research sandbox — tests could not be re-run locally for the Rust side (extension Node tests WERE run and passed).

**License / IP flags**: proprietary LICENSE + erroneous MIT metadata (see above). Reuse of code NOT permitted; independent behavior re-implementation only. Bundled yt-dlp/ffmpeg/OpenH264 licensing considerations apply (yt-dlp is UNLICENSE public domain `CORROBORATED` generally; ffmpeg/OpenH264 have their own terms — `NEEDS_RESEARCH` for the final MD).

---

### C-02/C-03 — Mister Download Manager (anefzaoui/misterdownloadmanager + official site)

**Overview**
- Free, clean-room IDM alternative written in pure Rust; GPL-3.0-or-later; v0.5.2; 849 commits; 19.5k stars; last push 2026-11-29; sole maintainer per `GOVERNANCE.md` (Ahmed Nefzaoui). Windows/Linux stable, macOS experimental, Android port in-repo. `VERIFIED`
- Ecosystem: ~15 satellite repos (org mirror, Android/iOS ports, Arch, RPi-Docker, portable builders). `VERIFIED` (repo listing)

**Tech stack & architecture** (`VERIFIED`)
| Crate | LOC | Role |
|---|---|---|
| `app` | 166k | egui 0.37 UI on heavily patched forks (egui/winit/wgpu); themes; i18n; tray |
| `engine` | 39k | Multi-connection HTTP(S); "browser-like" TLS/HTTP2 via `wreq` + BoringSSL; cookies; FTP/FTPS; custom DNS (hickory); NIC binding; checksum verify |
| `torrent` | 13k | Forked `librqbit` with MDM patches (rate limits, uTP, network resume) |
| `debrid`, `extract`, `remote`, `mcp`, `nmhost`, `ipc`, `cli`, `crash`, `labserver`, `tools`, `geo`, `filedialog` | — | Debrid services; archive extraction; remote control; MCP server for AI assistants; native-messaging host; localhost+token IPC; test FTP lab; runtime-helper signature checks (yt-dlp/ffmpeg/gallery-dl) |

- `unsafe_code = deny` (only Win32 FFI exempt); fat LTO + `opt-level="s"`; fuzz workspace (libFuzzer) + OSS-Fuzz/CodeQL/Scorecard/supply-chain CI; ~90 i18n catalogs; site in 21 languages. `VERIFIED`
- Site (C-03): fully static, built from the repo itself by `tools/website/build.py` → GitHub Pages; rebuilt on push + daily cron; external scripts only Statcounter + Cloudflare Turnstile; star ratings via Cloudflare Worker on D1. `VERIFIED`
- Site content: hero claim "5.4× faster than IDM" (presented as reproducible loopback benchmark vs IDM 6.42) `UNVERIFIED (marketing)`; download matrix (installer/portable/DMG/AppImage/deb/rpm) `VERIFIED`; 27 feature pages; FAQ; contributors wall (~800); `/agents.html` page addressed to AI agents. `VERIFIED` (pages exist)

**Feature inventory (candidates)**
- Core download ops: multi-connection HTTP(S) engine [standard]; browser-like TLS/HTTP2 fingerprint (wreq+BoringSSL) [differentiated — helps against servers that block non-browser TLS]; cookies; FTP/FTPS; custom DNS resolver; NIC binding; checksum verification [standard].
- Torrents: forked librqbit with MDM-specific patches [differentiated vs plain librqbit].
- Unique capabilities: Debrid service integration [differentiated]; archive extraction after download [differentiated]; MCP server for AI assistants + `/agents.html` [differentiated, emerging DX]; remote control [differentiated]; gallery-dl helper (image galleries) [differentiated].
- Integrations: browser extension Chrome/Firefox/Safari with native messaging; broad permissions incl. `<all_urls>` `VERIFIED` (flagged below).
- DX: CLI crate; localhost+token IPC; crash reporting.
- Distribution: installer/portable/DMG/AppImage/deb/rpm matrix; Android port; RPi Docker.

**Marketing vs Reality (spot-checks)** `VERIFIED`
| Site claim | Corroborated in code? | Verdict |
|---|---|---|
| Pure Rust IDM alternative | Yes — 303k LOC Rust workspace | VERIFIED |
| ~90 UI languages / 21 site languages | Yes — catalogs present | VERIFIED |
| "5.4× faster than IDM" | Benchmark script claimed reproducible; not independently re-run | UNVERIFIED (marketing) |
| Free / open source | Yes — GPL-3.0+, no paywall found | VERIFIED |

**Observed weaknesses / pain points**
- Extension requests very broad permissions (`<all_urls>`) — maximal attack surface; a least-privilege alternative (optional permission on click, or per-site opt-in) is a differentiation opportunity. `VERIFIED`
- Single-maintainer project (bus factor 1). `INFERRED` from GOVERNANCE.md
- Performance marketing numbers not independently verified. `UNVERIFIED (marketing)`

**License / IP flags**: GPL-3.0-or-later — strong copyleft: never copy code into a differently-licensed product; behavior re-implementation only. Patched librqbit fork inherits its license chain (`NEEDS_RESEARCH`: confirm librqbit's own license).

---

### C-04/C-05 — qBittorrent (qbittorrent/qBittorrent + qbittorrent.org)

**Overview**
- C++/Qt BitTorrent client on libtorrent-rasterbar; dual GPLv2/v3; PGP-signed releases. 14,062 commits; 520 contributors; 67 commits in last 30 days; latest release v5.3.1 (2026-11-24); v5.4.0 in development. `VERIFIED`
- ~137k LOC C++/H; 63 translation files; CMake ≥3.16; Qt ≥6.6; libtorrent ≥2.0.10 or 1.2.19. Feature toggles: GUI, WEBUI, PLUGINS (vendored Lua), TESTING, DBUS, SYSTEMD. `VERIFIED`
- Site: "Latest v5.3.1" matches repo; Windows 10+/macOS 13+/Linux/source tarball + "lt12" variant (libtorrent 1.2.x); SHA-256 + PGP sigs per build; default build now on libtorrent 2.1.x. `VERIFIED` (site) + `CORROBORATED` (repo)

**Feature inventory (candidates)** — all `VERIFIED` from source paths cited by the inspecting agent
- Core BT engine: DHT/PeX/LSD; tracker tiers + reannounce on IP change; per-tracker endpoint status; I2P support (+ I2P PeX); WebTorrent support (STUN setting); BT v1/v2/hybrid; magnet links (incl. `so`/`xl` params); SSL torrents; resume data in bencode or SQLite; content layout options; per-file priorities; excluded file patterns; super seeding; sequential download; first/last piece priority; force recheck; share limits (ratio/seed time) with modes+actions, per-category share limits (v5.4); queueing (max active up/down/total, ignore slow torrents); alternative-speed bandwidth scheduler by clock; disk I/O tuning (mmap/preallocate/POSIX, async I/O + hashing threads).
- Network & privacy: proxy HTTP/SOCKS5/SOCKS4 with auth; IP filtering (DAT/P2P) + IP range banning (v5.4); UPnP/NAT-PMP; interface + address binding; encryption; uTP rate limiting; anonymous mode; custom announce IP/port; GeoIP; dynamic DNS; SMTP notifications.
- Organization: categories with subcategories (+ per-category save paths, Auto-TMM rules); tags; tracker/status filters (incl. filter by infohash in v5.4); extra trackers (static list + auto-fetch from URL in v5.4); web seeds management; watched folders (with save-path & category).
- GUI (Qt6): transfer list w/ rich columns; properties widget (General/Trackers/Peers/Content + speed graphs + pieces bars); options dialog sections (Behavior, Downloads, Connection, Speed, Bittorrent, RSS, Search, WebUI, Interface, Advanced); themes/dark mode; custom progress-bar colors; torrent creator dialog; execution log; statistics dialog; status bar (free disk space, external IP in v5.4); auto-shutdown on completion; 63 languages.
- Search engine: Python plugin system (nova3), install/update/enable/disable, GUI+WebUI managed. NEW: vendored Lua plugins engine (`src/base/plugins`) with `qBittorrent` namespace API (Torrent class, events, helpers) + examples (`EventHandler`, `EmailNotifier`, `Invocable`, `RunExternalProgram`).
- RSS: feeds & folders; auto-downloader rules (regex, import/export, clone); Smart Episode Filter; GUI + WebAPI control.
- WebUI + WebAPI v2: built-in HTTP server; themes; optional HTTPS; Basic auth + session cookie; API keys (create/rotate/delete); IP subnet whitelist; custom headers/CSP; vanilla JS client; 133 API actions across 11 controllers (`torrents` 63, `app` 17, `transfer` 13, `rss` 17, `search` 11, `sync` 2, `log` 2, `auth` 2, `clientdata` 2, `torrentcreator` 4).

**Observed weaknesses / pain points** (from issue tracker, fetched live 2026-11-30; `VERIFIED` — recent-window sample, top-commented sort partially applied)
- Crash cluster around rename/batch-rename in Add-torrent dialog (#25425, #25421, milestone 5.3.2) and Add-torrent dialog crash (#25389).
- WebUI fragility: first-load sync race leaves list empty (#25428); column-header menu requests properties with `hash=undefined` → "client is not reachable" (#25406).
- Memory leak report (#25397, 11 comments).
- Upgrade friction: "Stuck on Loading Torrents" after upgrade (#25385); full recheck storm after lt12 upgrade ignoring max-active-checking (#25383).
- Privacy residue: deleted torrent resume data remains recoverable in SQLite DB (#25424).
- Ecosystem churn: libtorrent < 2.1 EOL support issue (#24689, 56 comments — biggest recent controversy); SourceForge update pointer stale (#25417).
- Theme bug: custom theme colors don't apply after Windows theme switch until restart (#25390).
- Meta: apex domain Cloudflare challenge blocks bots/simple clients (`VERIFIED` during this research).

**License / IP flags**: GPL-2.0+/GPL-3.0+ — **VERIFIED r2 (COPYING read at source 2026-11-30)**: source code licensed GPLv2+; binary distribution GPLv3+ (contains GPLv3+ assets, e.g. images); plus special OpenSSL-linking exception. Strong copyleft; never copy code; behavior re-implementation only.

---

### C-06 — Prism (FortoGraphy/prism-download-manager)

**Overview**
- Open-source IDM alternative for Windows/macOS/Linux; MIT (own code) + `THIRD_PARTY.md`; 2.6k stars / 147 forks; 23 open issues; 94 commits, single author (Jan Sechovec); daily pushes; 26 tags up to v1.2.11; homepage prismdl.site + live demo + YouTube film; on Chrome Web Store. `VERIFIED` (GitHub page fetch + clone)
- Stack: Rust engine (tokio, reqwest 0.13/rustls) → `prism-core` (rusqlite SQLite, axum IPC) → Tauri 2.12 shell → React 19 + TS + Vite UI (zustand, react-virtual, motion). 52.8k LOC Rust across 6 crates; edition 2024, `rust-version = 1.88`. `VERIFIED`

**Architecture** (`VERIFIED` from ARCHITECTURE.md + code)
- `prism-engine`: pure engine — probe via `GET Range: 0-` (doubles as first stream), dynamic segmented work-stealing (atomic `end` shrink, min split 512 KiB), positioned writes, `.prismpart` partial format.
- `prism-core`: manager/jobs/queues/scheduler/grabber/clipboard + Hugging Face downloader + antivirus hook.
- `prism-video`: yt-dlp/ffmpeg management, quality plans, mux.
- `prism-torrent`: librqbit. `prism-native-host`: native messaging → loopback HTTP with bearer token. `prism-testserver`: throttle/drops/no-range/auth test server (in-repo test infrastructure).
- Engine design highlights (documented): one `reqwest::Client` per worker (separate TCP conns); per-host connection-limit memory; `If-Range` resume with validator-mismatch detection; `snapshot → fsync → persist` crash-safe checkpointing; sparse NTFS / `fallocate` on Linux; hierarchical token-bucket limiters; mirrors; Digest/NTLM auth; HLS/DASH via ffmpeg remux.

**Feature inventory (candidates)**
- Core ops: 32-connection segmented downloads [standard pattern, refined implementation]; crash-safe resume + validator-aware revalidation [differentiated]; mirrors [differentiated]; Digest/NTLM auth [differentiated]; hierarchical token-bucket throttling [differentiated]; sparse preallocation [standard+].
- Unique: Hugging Face AI-model downloader (GGUF selection, SHA-256 verified, gated/mirror support) [differentiated, novel]; antivirus hook [differentiated]; in-repo adversarial test server [DX differentiator].
- Video: yt-dlp/ffmpeg managed; quality plans; MP4/MP3 grabs (README claim, corroborated by `prism-video` crates) `VERIFIED`.
- UX: liquid-glass interface, dark/light themes; 12 UI languages; mini window.
- Integrations: MV3 extension (Chrome Web Store) via native host → loopback HTTP bearer token.
- Quality: 341 tests across engine/core/video/torrent + vitest + extension e2e; 3-OS CI matrix; clippy `-D warnings`; Kani formal verification (weekly) proving segment-table & video-index decoders; `fuzz/` cargo-fuzz targets. `VERIFIED`

**Observed weaknesses / pain points**
- Bus factor 1 (single author). `INFERRED` from commit history
- Odd YAML artifact in `ci.yml` first `on.push.branches` value (`ain]`) — cosmetic but real. `VERIFIED`
- GitHub release API returned no payload from sandbox (rate-limit) — latest release confirmed via tags only. `VERIFIED` (limitation)

**License / IP flags**: MIT for own code (permissive) + explicit THIRD_PARTY.md — cleanest licensing posture of the three IDM-alternatives. librqbit dependency license chain still `NEEDS_RESEARCH`.

---

## 3. Draft Cross-Comparison & Best-of-Breed Signals

**Market pattern (2026):** the three modern IDM-alternatives (C-01, C-02, C-06) all converge on the same architecture: Rust engine + desktop GUI + MV3 browser extension via native-messaging host + local loopback API with an auth token + yt-dlp/ffmpeg bundling + librqbit for torrents. qBittorrent (C-04) is the only torrent-first product and is UI/platform-rich but HTTP-download-poor.

**Shared capabilities (consolidate into single best-of-breed cards in the final MD):**
multi-connection segmented engine; crash-safe resume; clipboard monitoring; grabber/video sniffing; browser extension interception with cookie/referrer pass-through; native-messaging host pattern; local API; tray; themes/dark mode; i18n; speed limits; torrent support via librqbit; checksum verification; signed/verified helper binaries (yt-dlp/ffmpeg).

**Unique capabilities by competitor (differentiation material):**
- C-01: Ed25519-signed self-update; DPAPI secret storage; HMAC+nonce-replay local API; Windows 7/8.1 32-bit legacy support; clip cutting; Arabic-first README.
- C-02: Debrid services; archive extraction; MCP server for AI assistants + `/agents.html`; Safari extension; Android port; custom DNS/NIC binding; browser-like TLS fingerprint (wreq+BoringSSL); ~90 language catalogs; OSS-Fuzz/Scorecard supply-chain program.
- C-04: RSS auto-download rules + Smart Episode Filter; categories/tags/watched folders; search plugins (Python→Lua migration in flight); WebUI + 133-action WebAPI v2; I2P/WebTorrent/anonymous mode; IP blocklists/banning; torrent creation; statistics/speed graphs; 63 languages; queueing policies + per-category share limits.
- C-06: Hugging Face model downloader; Kani formal verification + fuzzing; `If-Range` validator-aware resume; mirrors + Digest/NTLM; antivirus hook; in-repo adversarial test server; liquid-glass React UI.

**Where competitors fail (anti-patterns to avoid):**
1. License-metadata drift (C-01: Cargo MIT vs proprietary LICENSE) — legal hygiene must be single-sourced.
2. Docs drifting from code (C-01 privacy section claims plaintext; code encrypts) — README must be generated/checked against reality.
3. Over-broad extension permissions (`<all_urls>` in C-02) — least-privilege permission model is a trust differentiator.
4. Marketing benchmarks presented as fact ("5.4× faster", C-03) — keep performance claims reproducible and labeled.
5. WebUI first-load races & "client not reachable" states (C-04 #25428/#25406) — any WebUI must handle sync ordering + explicit recovery states.
6. Upgrade friction (recheck storms, stuck loading — C-04 #25383/#25385) — versioned, migrated, restart-safe state store.
7. Privacy residue in SQLite after deletes (C-04 #25424) — secure deletion of metadata.
8. Release-gating on in-tree signed artifacts (C-01 XPI friction) — automate signing outside the repo.
9. Legacy naming debt (C-01 `swiftget`) — rename early.
10. Bot-hostile distribution (C-05 Cloudflare challenge on apex; C-04 SourceForge stale pointer) — keep direct checksums/mirrors crawlable.

**Differentiation opportunities (synthesis for a new/existing product):**
- Combine the Rust IDM-alternative engine pattern (C-01/C-02/C-06 best practices: work-stealing segments, crash-safe checkpointing, validator-aware resume) with qBittorrent-grade organization/automation (categories, tags, RSS rules, watched folders, scheduler) — none of the three modern DMs has RSS automation or category/tag organization; qBittorrent has them but no HTTP-download focus.
- AI-era DX: MDM's MCP server + agents page and Prism's Hugging Face downloader show a new integration lane (AI assistants & model downloads) with almost no competition.
- Trust posture: least-privilege extension permissions + signed updates + public reproducible benchmarks + verified helper binaries + formal verification (Prism's Kani is unique) → security-as-marketing.
- Legacy reach: Windows 7 32-bit support (C-01) is a real niche nobody else serves.

## 4. Draft Consolidated Feature Register (DRAFT — final register + tiers/priorities decided in Master Handoff MD)

| ID | Feature (candidate) | Sources | Draft priority | Card note |
|----|---------------------|---------|----------------|-----------|
| F-001 | Multi-connection segmented HTTP engine w/ dynamic work-stealing (≤32 conns) | C-01, C-02, C-06 | P0 | Best-of-breed synthesis (probe, min-split, per-host limits) |
| F-002 | Crash-safe resume + validator-aware revalidation (If-Range) + checkpointing | C-01, C-02, C-06 | P0 | C-06 strongest documented |
| F-003 | HLS/m3u8 (+AES-128) & DASH merge; DRM refusal policy | C-01, C-06 | P1 | C-01 native merge is strongest |
| F-004 | yt-dlp/ffmpeg managed integration (site extraction, quality plans, mux, MP3) | C-01, C-02, C-06 | P1 | Signed/verified helper binaries |
| F-005 | Video grabber + extension video/HLS sniffing | C-01, C-02, C-06 | P1 | |
| F-006 | Torrent engine (librqbit-based) | C-01, C-02, C-06 | P2 (vs C-04 full BT stack P0 for torrent products) | License chain NEEDS_RESEARCH |
| F-007 | FTP/FTPS support | C-01, C-02 | P2 | |
| F-008 | Mirrors + multi-source download; Digest/NTLM auth | C-06 | P2 | |
| F-009 | Checksum verification (SHA-256 etc.) post-download | C-02, C-06, C-01(helpers) | P1 | |
| F-010 | Speed limiting: global/per-item + hierarchical token bucket + alt-speed clock scheduler | C-01, C-02, C-06, C-04 | P1 | |
| F-011 | Queue manager + concurrency policy + time scheduler | C-01, C-06, C-04 | P0 | |
| F-012 | Clipboard monitoring → auto-catch links | C-01, C-06 | P1 | |
| F-013 | Browser extension (Chrome/Edge/Firefox[/Safari]) with download interception + cookies/referrer pass-through + least-privilege design | C-01, C-02, C-06 | P0 | Anti-pattern: avoid `<all_urls>` by default |
| F-014 | Native-messaging host bridge (ext → loopback API, token/signature auth, anti-DNS-rebinding) | C-01, C-02, C-06 | P0 | C-01 security model strongest documented |
| F-015 | Local HTTP API (scriptable/3rd-party) | C-01, C-02, C-06 | P1 | |
| F-016 | MCP server for AI assistants + agent-facing docs page | C-02, C-03 | P2 (emerging lane) | Differentiator |
| F-017 | Debrid services integration | C-02 | P3 | |
| F-018 | Hugging Face / AI-model downloader (GGUF, SHA-256, gated) | C-06 | P2 | Differentiator |
| F-019 | Archive extraction post-download | C-02 | P3 | |
| F-020 | Antivirus scan hook | C-06 | P3 | |
| F-021 | RSS feeds + auto-download rules + Smart Episode Filter | C-04 | P1 (unique vs modern DMs) | |
| F-022 | Categories + subcategories, tags, per-category save paths | C-04 | P1 | |
| F-023 | Watched folders (auto-add) | C-04 | P2 | |
| F-024 | Search engine with plugin system (Python/Lua) | C-04 | P2 | |
| F-025 | WebUI + REST API (large surface) | C-04 | P2 | Anti-patterns #25428/#25406 to avoid |
| F-026 | Desktop GUI framework choice: Slint / egui / Tauri+React / Qt | C-01/C-02/C-06/C-04 | P0 (architecture decision) | Liquid-glass React (C-06) is the visual benchmark |
| F-027 | Themes (dark/light), custom colors, 8–63 language i18n incl. RTL | C-01, C-02, C-04, C-06 | P1 | |
| F-028 | System tray + background operation + mini window | C-01, C-02, C-04, C-06 | P1 | |
| F-029 | Statistics, speed graphs, execution log | C-04 | P2 | |
| F-030 | Proxy (HTTP/SOCKS4/5 + auth), custom DNS, NIC/interface binding | C-02, C-04, C-01(stored securely) | P2 | |
| F-031 | IP filtering/blocklists/banning, anonymous mode (BT) | C-04 | P3 | |
| F-032 | Secrets encryption at rest (DPAPI/keyring), no plaintext | C-01 | P0 | Anti-pattern: plaintext creds |
| F-033 | Signed self-update channel (Ed25519 + SHA-256) | C-01 | P1 | |
| F-034 | Verified bundled helpers (yt-dlp/ffmpeg SHA-256/pinned builds) | C-01, C-02, C-06 | P1 | |
| F-035 | Supply-chain & fuzzing CI (SHA-pinned actions, cargo-audit/deny, OSS-Fuzz, Kani) | C-01, C-02, C-06 | P1 | C-06 Kani unique |
| F-036 | Packaging matrix: installer/portable/DMG/AppImage/deb/rpm + Win7/8.1 32-bit legacy | C-02, C-03, C-06, C-01(legacy) | P2 | C-01 legacy niche unique |
| F-037 | Torrent creation tool, super seeding, sequential download, per-file priority | C-04 | P2 | BT-specific |
| F-038 | Share limits (ratio/seed-time), per-category share limits | C-04 | P3 | BT-specific |
| F-039 | CLI interface | C-02, C-04(qbittorrent-nox) | P2 | |
| F-040 | Remote control / companion connectivity | C-02 | P3 | |

(Draft register is for working purposes; final consolidated register with dedup, tiers, 9-dimension cards and decisions will be produced in the Master Handoff `.md`.)

## 5. Licensing & Security Summary (draft)

| Source | License | Flags |
|---|---|---|
| C-01 | Proprietary "Ezoo Tech" LICENSE + WRONG `license = "MIT"` metadata | Cannot reuse code; metadata bug to flag |
| C-02 | GPL-3.0-or-later | Strong copyleft; no code reuse into other licenses |
| C-04 | Dual GPL (2.0/3.0) — VERIFIED r2: source GPLv2+ / binary GPLv3+ (COPYING read at source) | Strong copyleft |
| C-06 | MIT (own code) + THIRD_PARTY.md | Permissive; still implement independently |
| Shared deps | librqbit (C-01/C-02/C-06) | **Apache-2.0** — `VERIFIED 2026-11-30` (LICENSE file read directly: "Copyright 2021 Igor Katson, Licensed under the Apache License Version 2.0"). Earlier AGPL suspicion resolved as WRONG. Usable even in proprietary products (with notice retention). Exception: C-02's FORK patches inherit GPL-3.0+ — never take the fork/patches |
| Shared deps | wreq (C-02) | **Apache-2.0** — `VERIFIED 2026-11-30` (GitHub API license field) | 
| Shared deps | libtorrent-rasterbar (C-04) | **BSD-3-Clause-style custom license (multi-license bundle: zlib-style, Boost, Apple APSL component in route.h, public-domain SHA impls)** — `VERIFIED 2026-11-30` (LICENSE file read). Permissive; check APSL component before embedding |
| Shared deps | yt-dlp (C-01, C-02, C-06) | **Unlicense (public domain)** — `VERIFIED 2026-11-30` (GitHub API license field). Free to bundle; platform-ToS risk is separate (see §7.4) |

Security posture ranking (from evidence): C-01 and C-06 strongest documented (signed updates, DPAPI/token auth, anti-rebinding, fuzzing/formal verification); C-02 strong CI/security program but broad extension permissions; C-04 mature but large C++ attack surface + WebUI edge cases in the field.

## 6. Open Questions

- Q1: Is ezoo-download (C-01) the user's own/target project? `INFERRED` from username/brand overlap ("AhmedEzo686"/"Ezoo") — NOT confirmed. Research continues in `STANDALONE` mode.
- Q2: RESOLVED 2026-11-30 — librqbit is Apache-2.0 (LICENSE read directly). Embedded into §5 and §7.
- Q3: qBittorrent pain-point mining used a recent-issues window; a deeper top-commented/all-time pass can be added to the final MD.
- Q4: MDM "5.4× faster than IDM" benchmark — `UNVERIFIED (marketing)`; methodology claimed reproducible, not independently re-run.
- Q5: Prism latest release details from the GitHub release API (rate-limited); confirmed via tags only.
- Q6: RESOLVED (r2, 2026-11-30) — qBittorrent COPYING verified at source: source GPLv2+, binary distribution GPLv3+ (GPLv3+ assets), OpenSSL-linking exception. Mirrored into Master Handoff §9.1.
- Q7: RESOLVED (r2, 2026-11-30) — GUI framework license tiers verified: Slint = GPLv3 / Royalty-free (desktop+mobile+web, free, proprietary OK, attribution optional) / Commercial (paid; embedded); Qt 6 = GPLv2/v3 + LGPLv3 + commercial (LGPLv2.1 dropped); egui = MIT OR Apache-2.0 (workspace Cargo.toml read); Tauri = MIT OR Apache-2.0 (LICENSE-MIT/LICENSE-APACHE-2.0 read). Mirrored into Master Handoff §9.7.
- Q8 (new): User decisions required before Stage 2 — see §7.6 (D1–D4).

---

## 7. Protected & Non-Copyable Features → Independent Re-Implementation Map (added 2026-11-30, second batch — user request)

**User request:** identify every feature that is license-protected or otherwise non-copyable in the references, and specify how we can build the SAME capability ourselves.

**Governing legal principle (clean-room — HANDOFF §9.4):** copyright protects *expression* — source code, comments, documentation wording, artwork, UI text, branding, signing keys — NOT ideas, functionality, algorithms-as-such, protocols, or the existence of a file format. Therefore **every capability documented in this research is legally re-buildable**; what must never cross over is the expression list above. This section maps each protected item to a concrete clean-room build path.

### 7.1 Verified dependency licenses (new evidence this batch)

| Dependency | Used by | License (SPDX) | Evidence | Impact on "can we build the same feature" |
|---|---|---|---|---|
| librqbit (rqbit) | C-01, C-02 (forked), C-06 | **Apache-2.0** | VERIFIED — LICENSE file read: "Copyright 2021 Igor Katson … Apache License 2.0" | Torrent engine can be embedded by ANY product type (proprietary included) with notice retention. Only C-02's fork patches are GPL — do not take the fork |
| wreq (browser-like TLS/HTTP2) | C-02 | **Apache-2.0** | VERIFIED — GitHub API license field | Usable directly, proprietary-OK |
| libtorrent-rasterbar | C-04 | **BSD-3-Clause-style custom (multi-license bundle incl. Apple APSL component)** | VERIFIED — LICENSE file read | Permissive; usable with notices; review APSL component (route.h) compatibility before embedding |
| yt-dlp | C-01, C-02, C-06 | **Unlicense (public domain)** | VERIFIED — GitHub API license field | Bundling permitted; §7.4 ToS/DRM zones still apply |
| BoringSSL | C-02 (via wreq) | **Apache-2.0 + BSD-3-Clause component notices** | VERIFIED 2026-11-30 (LICENSE file read: Apache-2.0 header + 3-clause BSD "Google Inc." component notices at tail) | No obstacle |

### 7.2 Protection map per reference — what is locked vs what is open

| Source | Protection regime | LOCKED (never take) | OPEN (re-buildable) |
|---|---|---|---|
| C-01 Ezoo | Proprietary, all rights reserved (LICENSE read) + trademarked name | ALL source code & comments; README/UI strings; icons & installer art; names "Ezoo Download"/"SwiftGet"; their Ed25519 signing keys; signed XPI | Every feature: segmented engine, HLS+AES-128 handling, DASH merge, DPAPI secrets, signed-update scheme, HMAC+nonce local API, Win7/8.1 32-bit technique, clip cutting — from behavior + public specs only |
| C-02 MDM | GPL-3.0-or-later + trademarked name | ALL code incl. their patched librqbit fork (fork = GPL); site/docs text; brand | Every feature; debrid via official public APIs; MCP via open protocol; TLS fingerprinting via public Apache-2.0 crates |
| C-04 qBittorrent | Dual GPL-2.0+/3.0+ + trademarked name | ALL C++ code; WebUI client JS; WebAPI documentation text; Smart Episode Filter implementation; Lua plugin namespace API; translations; brand | Categories/tags/watched-folders concepts; RSS auto-download rules concept; own episode-filter algorithm; own plugin contract; own REST API; own DB schema |
| C-06 Prism | MIT (own code) + THIRD_PARTY.md; visual identity possibly trade dress | (Legally reusable WITH copyright-notice retention — MIT's notice condition is mandatory even though "credit isn't important" to us; policy: implement independently anyway) Their liquid-glass visual identity; the name ".prismpart" | Every feature incl. Hugging Face client, If-Range resume, mirrors, Kani-verified design approach; own partial-file format with own name |
| IDM (benchmark target of C-02/C-03) | Closed-source commercial | Everything in the product | Its capabilities are industry-standard concepts (segmentation, browser integration) — buildable; its binaries/brand never touchable |

### 7.3 Feature-by-feature clean-room build path

| # | Feature (draft F-id) | Seen at | Why not copyable | Public legal basis to build from | Our independent build path |
|---|---|---|---|---|---|
| 1 | Multi-connection segmented engine (F-001) | C-01, C-02, C-06 | All three implementations copyrighted | HTTP Range requests (RFC 9110); segmentation concept public since early DMs | Own engine spec (probe `GET Range: 0-`, own split/steal thresholds — deliberately different constants), own per-host limiter; validate against our own adversarial test server (C-06 pattern) |
| 2 | Crash-safe resume + revalidation (F-002) | C-01, C-02, C-06 | Code + their docs wording | HTTP conditional requests (`If-Range`/ETag, RFC 9110); POSIX fsync semantics | Own checkpoint journal (append-only or SQLite WAL — own choice), own validator-mismatch policy, own partial-file format with own extension name |
| 3 | HLS (.m3u8) + AES-128 & DASH merge (F-003) | C-01 (native), C-06 (via ffmpeg) | Parsers copyrighted | HLS = public RFC 8216; DASH = public ISO/IEC 23009-1; AES-128 = NIST standard | Own playlist parser + segment scheduler + standard AES-128-CBC key handling; DRM refusal by design (§7.4) |
| 4 | yt-dlp/ffmpeg managed helpers (F-004) | C-01, C-02, C-06 | Wrapper glue copyrighted; helpers themselves are Unlicense/LGPL | yt-dlp = Unlicense VERIFIED; ffmpeg = LGPL-2.1+ (avoid GPL-only build flags for proprietary) | Subprocess helper + pinned version + published SHA-256SUMS verification + signature check; own update channel for helpers |
| 5 | Browser extension + video sniffing (F-005/F-013) | C-01, C-02, C-06 | Extension code copyrighted | Chrome MV3 + Firefox WebExtensions + native-messaging docs are public | Own MV3 extension, own least-privilege permission model (avoid the `<all_urls>` anti-pattern), own sniffer heuristics (content-type + URL patterns we define) |
| 6 | Torrent engine (F-006) | C-01, C-02 (fork), C-06; full stack at C-04 | C-02's fork patches GPL; libtorrent is permissive; librqbit Apache-2.0 | BitTorrent BEP protocol specs are public; librqbit Apache-2.0 VERIFIED | Decision matrix: (a) embed librqbit (Apache-2.0) — fastest, proprietary-safe; (b) libtorrent FFI — most mature; (c) own BEP implementation — not recommended. Recommend (a) baseline |
| 7 | Native-messaging host + secured local API (F-014/F-015) | C-01, C-02, C-06 | Code copyrighted | OS extension docs public; OWASP auth patterns public | Own host binary; own auth scheme (bearer token or HMAC+nonce — our own header names); own anti-DNS-rebinding Host check |
| 8 | MCP server for AI assistants (F-016) | C-02 | Their implementation GPL | MCP is an open protocol; official spec + SDKs MIT-licensed | Implement JSON-RPC per public MCP spec (or use official SDK); our own tool surface/naming; own agents docs page |
| 9 | Debrid services (F-017) | C-02 | Their client code GPL | AllDebrid/Real-Debrid/Premiumize/TorBox publish official APIs | Own thin clients per official API docs; user-supplied keys; their trademarks only as compatibility references |
| 10 | Hugging Face model downloader (F-018) | C-06 | MIT code (reusable w/ notice, but we build own) | HF Hub public API; GGUF format spec public | Own client: repo browse, GGUF selection, SHA-256 verification, gated-repo token handling |
| 11 | RSS auto-downloader + Smart Episode Filter (F-021) | C-04 | Their algorithm/code GPL | RSS/Atom formats public; SxxEyy matching is a standard pattern | Own rules engine + own episode-matching algorithm designed from documented behavior, not their code |
| 12 | Categories/tags/watched folders (F-022/F-023) | C-04 | Schema + code GPL | Generic organization concepts, no ownership | Own DB schema, own semantics and naming |
| 13 | Search plugin system (F-024) | C-04 | nova3 Python engine + Lua namespace API GPL (Lua language itself is MIT/free) | Plugin architectures are generic | Own plugin contract: own manifest format, own sandbox API verbs, own distribution format |
| 14 | WebUI + REST API (F-025) | C-04 | API docs text + client JS GPL | REST conventions public | Own clean API design; OPTIONAL "qBittorrent-compatible endpoint mode" = legal gray → NEEDS_USER_DECISION |
| 15 | DPAPI secret storage (F-032) | C-01 | Wrapper code proprietary | Windows DPAPI is a public OS API | Call DPAPI directly (windows-rs); own storage schema; extend with cross-platform keyring (libsecret/Keychain) |
| 16 | Ed25519-signed self-update (F-033) | C-01 | Code + their keys proprietary | ed25519-dalek/minisign = MIT/Apache public libs; signed-manifest pattern generic | Generate OUR OWN keypair; own manifest schema; own rotation policy |
| 17 | Formal verification + fuzzing (F-035) | C-06 (Kani harnesses), C-02 (OSS-Fuzz) | Their proof harnesses MIT | Kani (AWS) and cargo-fuzz are open-source tools | Adopt tooling; write OUR proof harnesses for OUR segmentation/state code |
| 18 | Windows 7/8.1 32-bit support (F-036) | C-01 | Their build scripts proprietary | Technique is publicly documented: official rustc book `platform-support/win7-windows-gnu.html` (Tier 3 target; core/alloc/std via `build-std`), Rust blog "Demoting i686 Windows targets to std-only" (2026-10-02), rust-lang/rust#129053 — `RESOLVED r2` (sources verified) | Rebuild own std/toolchain steps from these public docs; own installer scripts |
| 19 | GUI framework (F-026) | C-01 Slint, C-02 egui, C-06 Tauri+React, C-04 Qt | Their UI code protected (varied licenses) | egui MIT/Apache; Tauri MIT/Apache; Qt LGPLv3/commercial; Slint GPLv3/royalty-free/commercial — `RESOLVED r2` (all tiers verified; see Master Handoff §9.7) | License-aware choice at Phase 3; do not port their widget trees or visual layouts 1:1 |
| 20 | Branding & naming | ALL | Trademark protection (names, logos) | — | Own brand + trademark screening (note: "Prism" namespace is crowded) |
| 21 | Liquid-glass visual identity | C-06 | Trade-dress risk if cloned | Glassmorphism as a generic style is public | Own design system: own tokens, own layout language |
| 22 | Reproducible performance benchmark ("5.4× faster") | C-03 | Their claim text/benchmark code protected | Benchmark methodology ideas are free | Own loopback benchmark harness + published methodology (answers Q4 honestly with OUR data) |

### 7.4 Legal risk zones beyond copyright

1. **DRM circumvention:** never decrypt DRM-protected media (Widevine/PlayReady/FairPlay). Clear-key HLS AES-128 is standard and fine. Adopt C-01's documented DRM-refusal policy as our own — also a DMCA §1201-style safety line (jurisdiction-dependent).
2. **Platform ToS:** yt-dlp-based site extraction (YouTube etc.) conflicts with platform ToS. Mitigations used by all three competitors: helper runs locally, user-triggered, no DRM, pinned + checksum-verified builds. Add user-responsibility clause.
3. **Codec patents:** OpenH264 binaries downloaded from Cisco carry Cisco's MPEG-LA licensing; SELF-built OpenH264 does not — bundling self-built changes patent exposure. HEVC/AV1 muxing has its own patent landscape. Keep ffmpeg builds permissive-flagged; document codec policy.
4. **Extension store policy:** MV3 review + native-messaging permission scrutiny; least-privilege design materially improves approval odds (also our differentiator vs C-02).
5. **Trademark:** screen our name against "Prism" (crowded), "Ezoo", "Mister", "qBittorrent".
6. **Privacy:** zero telemetry by default (C-03's Statcounter pattern only with explicit opt-in).

### 7.5 Binding clean-room rules for Stage 2 (derived from HANDOFF §9.4 + this map)

1. Specs are written from observed behavior + public specs/docs; implementers never work from reference source text.
2. Never copy: code, comments, doc wording, UI strings, icons, logos, trade-dress visuals, default configs, example names, signing keys.
3. Own everything: product name, file extensions/formats, API verbs, header names, manifest schemas, key material, i18n strings.
4. Dependency inventory + THIRD-PARTY.md + SBOM from day one (C-06 pattern); record every crate's license + compatibility verdict (librqbit Apache-2.0 etc.).
5. Single source of truth for our license metadata (anti-pattern #1 observed at C-01).
6. Trademark scan before name commitment.
7. DRM refusal built into design.
8. GPL/AGPL deps only if our product license is compatible; Apache/MIT/BSD deps fine with notice retention.

### 7.6 Decisions needed from user (before Stage 2 Phase 3)

- **D1 — Our product license** (proprietary vs open-source): unlocks torrent-engine choice and GUI framework options (Q7/Q8).
- **D2 — qBittorrent-compatible API mode**: yes/no (needs legal review if yes) or fully own API design (recommended).
- **D3 — Brand name shortlist** (trademark screening).
- **D4 — Bundled helpers policy**: bundle yt-dlp/ffmpeg in the installer vs download-on-demand with signature verification.

**Bottom line:** there is NO feature in this research that we cannot legally build ourselves. The locked items are expression (code/brand/keys/art), never capability. The one true fork in the road is our own product license (D1), which selects among equally legal implementation routes.
