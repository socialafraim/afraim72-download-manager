# Competitor Profiles — AFRAIM72 Phase-2 research (T2-A4)

Internal research notes. Every fact below carries its source URL. Verification key:

- **VERIFIED** — the claim is directly visible in a page/file fetched in this session (see `fetch-log.md`, raw copies in `fetched/`).
- **UNVERIFIED** — cannot be confirmed from fetched material (product folklore, inference, or docs not fetched). Such claims are only recorded when clearly useful, and always flagged.

No competitor code was copied; internal mechanisms are described in our own words from the fetched descriptions.

---

## 1. qBittorrent

### Identity — VERIFIED
- Developer: the qBittorrent project ("developed by volunteers in their spare time"); site meta author: "qBittorrent Development Team". Sources: https://qbittorrent.org/ (Help section + `<meta name="author">`).
- Product: open-source BitTorrent client, "an open-source software alternative to µTorrent". Source: https://qbittorrent.org/.
- Latest version shown on site banner: **v5.3.1**. Source: https://qbittorrent.org/ (top-right banner "Latest: v5.3.1").
- Platform: Windows, Linux, macOS, FreeBSD, OS/2 ("all major platforms"). Source: https://qbittorrent.org/.
- Engine: **C++/Qt** using the **libtorrent-rasterbar** library by Arvid Norberg. Sources: https://qbittorrent.org/ ("based on the Qt toolkit and libtorrent-rasterbar library"); https://raw.githubusercontent.com/qbittorrent/qBittorrent/master/README.md ("a BitTorrent client programmed in C++ / Qt that uses libtorrent (sometimes called libtorrent-rasterbar)").
- License: **GPLv2-or-later for source, GPLv3-or-later for binaries** (binary distribution contains GPLv3+ assets such as images), plus an explicit OpenSSL linking exception. Source: https://raw.githubusercontent.com/qbittorrent/qBittorrent/master/COPYING — VERIFIED.
- Releases are PGP-signed (4096R key, fingerprint on README). Source: README.md, "PGP Public Key" section — VERIFIED.

### Feature inventory — VERIFIED (from the official site's feature list unless noted)
- **Download engine**: no standalone segmented HTTP downloader; engine scope is BitTorrent via libtorrent. Peer discovery: magnet links; DHT, PEX (peer exchange), LSD (local peer discovery); private torrents; encrypted connections. Source: https://qbittorrent.org/.
- **Management**: torrents queueing and prioritizing; torrent content selection and prioritizing; bandwidth scheduler; sequential downloading ("Download in order"); IP filtering compatible with eMule/PeerGuardian formats; UPnP/NAT-PMP port forwarding; IPv6; torrent creation tool. Source: https://qbittorrent.org/.
- **RSS**: "RSS feed support with advanced download filters (incl. regex)". Source: https://qbittorrent.org/.
- **Search**: built-in extensible search engine, simultaneous search across many torrent sites, category-specific search requests. Source: https://qbittorrent.org/.
- **Browser integration**: none documented on the fetched pages (no extension, no overlay). Absence claim is from the fetched feature list only — treat as "not documented" rather than proven-absent.
- **Remote/WebUI**: "Remote control through Web user interface, written with AJAX — nearly identical to the regular GUI". Source: https://qbittorrent.org/.
- **UX**: polished µTorrent-like UI; no ads; ~70 languages via Transifex. Source: https://qbittorrent.org/.

### Notable internals (own words, from fetched docs)
- All BitTorrent protocol work is delegated to the libtorrent-rasterbar library; the qBittorrent codebase layers the Qt desktop GUI and the AJAX WebUI on top of it. (Source: README + site; mechanism description, not code reading.)
- Peer country flags are resolved with the free "IP to Country Lite" database by DB-IP, licensed CC-BY-4.0. Source: README.md — VERIFIED.
- License handling in the repo: COPYING states source GPLv2+ vs binary GPLv3+ distinction and the OpenSSL exception; full license texts live in COPYING.GPLv2 / COPYING.GPLv3. Source: COPYING — VERIFIED.
- Deeper source internals (tracker tab implementation, WebUI API surface) were **not fetched** in this session — UNVERIFIED; the tracker/peer "advanced control" claim rests on the site feature list.

---

## 2. Mister Download Manager (MDM)

### Identity — VERIFIED
- Developer: **Ahmed Nefzaoui** (GitHub `anefzaoui`); copyright "© 2026 Ahmed Nefzaoui". Sources: https://raw.githubusercontent.com/anefzaoui/misterdownloadmanager/main/README.md (Licence section, "Support MDM" section).
- License: **GNU GPL v3 or any later version** (README §Licence and license badge). Source: README.md — VERIFIED. (LICENSE file itself not fetched — the README statement is the evidence.)
- Stack: **Rust** Cargo workspace (edition 2024); desktop UI is **egui** (via "storytold's forks" of egui and craft-libs); BitTorrent via **librqbit**; browser-like connections via **BoringSSL built from source** (optional; build flag `--no-default-features` excludes it). Sources: README "For developers" + "Licence and credits" — VERIFIED.
- Platforms: **Windows 10/11 (x64, ARM64, 32-bit)**, **Linux x86-64 + ARM64** (Ubuntu 24.04, Debian 12, Fedora tested; GNOME/KDE/Xfce/Cinnamon; X11 and Wayland), **macOS (Apple Silicon + Intel, experimental, untested by author)**, **Android preview** (build from source). Sources: README platform line + "On Linux" / "On a Mac?" / "On Android" sections — VERIFIED.
- Language: **87 interface languages**; full mirrored right-to-left window for Arabic, Hebrew, Persian, Urdu, Uyghur. Source: README "In your language" — VERIFIED.
- Positioning: IDM-like layout rebuilt in open source; explicit clean-room statement ("Not a reverse-engineering project" — no third-party code/assets, learned from public docs and black-box use). Source: README — VERIFIED. Site title: "Mister Download Manager — free download manager and IDM alternative" (https://misterdownloadmanager.com/, grep of fetched HTML) — VERIFIED.

### Feature inventory — VERIFIED (README unless noted)
- **Engine**: parallel fetching of file parts with continuous re-balancing "until the last byte"; resume after crash/restart/dropped connection without starting over; per-download speed limit and global limit ("limit one download or all of them, only while you're at the computer" — idle-aware limiting); optional binding of all downloads to one network adapter with kill switch + encrypted DNS; per-download server country display from a local IP table.
- **Site rules**: per-domain (`*.example.com`) rules for User-Agent, extra request headers, connection count, "connect the way a browser does" (browser-like TLS via BoringSSL), and a per-site proxy ("only the sites that need a proxy go through one"); a stopped download's Properties can change its headers/proxy/connections, and the app verifies the remote file is still the same before continuing.
- **Video/media**: on-page video download button (see Browser integration); playlists, subtitles, audio-only; image galleries via gallery-dl; playback preview of a file while it downloads (fetches from the start first).
- **Torrents**: full support — magnet links, .torrent files, seeding; sequential order; RSS feeds; sharing (ratio) limits; user's own trackers plus an optional public tracker list for more peers; torrent progress window shows files, peers, trackers, pieces in tabs.
- **Management**: categories by file type, each with its own folder (or one folder for all); queues + scheduler that can wake the computer and shut it down; drag-to-reorder "Files in the queue" tab; Link grabber that sorts links into packages and extracts archives (zip/7z/rar; zip/tar/gz/xz native, 7z/RAR via 7-Zip, in-place via HatchZip); FTP folder / web "Index of" listing preserving the folder tree; Hugging Face model/dataset and GitHub release listing with digest verification against the site-published digest; zip preview with selective download; Click'n'Load; unwrapping of `thunder://`, `flashget://`, `qqdl://`; debrid accounts (Real-Debrid, AllDebrid, Premiumize, TorBox, Mega-Debrid, experimental).
- **Browser integration**: extension on Firefox Add-ons and Chrome Web Store (also usable on Edge/Brave/Opera/Vivaldi/Helium via the Chrome store build); catches browser downloads and hands them back to the browser when MDM isn't running; toolbar button collects all images on a page at the largest listed size, filterable by size/type, into the Link grabber; right-click "Download all links"; **video button appears just above the video, never over the picture**, on many pages before playback starts, dark/light adaptive to the site; button is draggable and its position persists.
- **Remote/automation**: control from a phone on the LAN (paired HTTPS page) or run headless on a NAS (Docker, Unraid); "Send to" hands a download/file to another MDM on the network with discovery; IDM-compatible command-line switches + own CLI; local API for other programs; aria2-compatible RPC (JSON-RPC over HTTP/WebSocket, off by default with a secret) so aria2-oriented tools (AriaNg etc.) send jobs unchanged; MCP server for Claude/Cursor/VS Code.
- **UX**: dark mode following the OS; themes (Classic, Native, High contrast, Metro, Adwaita, Breeze, Luna, Aero, Aqua + custom themes in a text file); interface scaling up to 200%; column show/hide/move/resize/sort with per-column filters; tray; running-download progress on the Windows taskbar / macOS Dock / Linux dock icon; pop-ups deferred while a full-screen game/video/presentation or screen lock is active; keyboard + screen-reader (Narrator, NVDA) accessibility; 87 languages with full RTL (see above).
- **Distribution**: Inno Setup 6.3 installer (per-arch), portable zip, WinGet package `AhmedNefzaoui.MisterDownloadManager`, SourceForge mirror; free code signing via SignPath.io (SignPath Foundation certificate); not-yet-signed note for early versions; "Check for updates" per-architecture.

### Notable internals (own words, from fetched README)
- Workspace layout (crate → purpose): `mdm-engine` (segmentation, connections, resume, limits), `mdm-app` (egui desktop app + `--headless` for servers), `mdm-cli`, `mdm-mcp` (AI assistants), `mdm-nmhost` (browser native-messaging host; registers itself with `--register`), `mdm-ipc` (talking to a running app; shared capture rules; fixed extension ID `oogbclbbninliongijffeeggalppliok` for unpacked loads), `mdm-remote` (paired-phone HTTPS server, device discovery, file handover), `mdm-aria2` (aria2 JSON-RPC bridge), `mdm-crash` (freeze monitor, minidumps), `mdm-debrid` (official service APIs), `mdm-extract` (archive extraction), `mdm-geo` (IP→country from a local table), `mdm-tools` (yt-dlp, ffmpeg, gallery-dl), `mdm-torrent` (BitTorrent through librqbit), `mdm-labserver` (HTTP test server with fault injection for tests/benchmarks). Source: README "Layout and tools".
- The browser↔app path is a **native messaging host**: the extension talks to `misterdownloadmanager-nmhost.exe` registered in the browser; from-source installs load the extension unpacked with a fixed ID. The extension pipeline is covered by headless e2e tests in real Chrome/Brave/Edge/Firefox (`tools/extension/e2e.mjs`).
- Benchmark discipline: same-machine loopback races against IDM 6.42 with a fault-injecting lab server, 7 runs, Mann-Whitney significance; README claims first place in all seven scenarios and that on a 2-connection server MDM used 2 connections while IDM opened 480. Source: README "The benchmark in detail" — VERIFIED as *claims made by the project* (we did not reproduce them).
- i18n is CI-checked (`tools/i18n/extract.py` keeps interface strings in `i18n/en.tsv` in step with code); translations partly machine-made ("rows marked `#, machine`").
- Known gaps stated by the project: code signing incomplete, macOS untested, Linux screen readers (Orca) and Flatpak browsers unsupported. Source: README "Status and helping out".

---

## 3. Ezoo Download

### Identity — VERIFIED
- Developer: **Ahmed Ezzat / Ezoo Tech** (Arabic: أحمد عزت). Source: https://raw.githubusercontent.com/AhmedEzo686/ezoo-download/main/README.md.
- Product: Windows 10/11 (64-bit) desktop download manager **written from scratch in Rust**; UI framework **Slint** (project tree: `crates/engine/` engine, `crates/app/` app with `ui/` windows and `lang/` translations, `extension/` browser add-in, `BUILD.bat`). Sources: README (نبذة + هيكل المشروع) — VERIFIED.
- License: **proprietary freeware** — free to download and use on your own computers; without written permission: no copying/reuse/publishing of source (whole or part), no redistribution or selling, no renaming/re-branding, no publishing of modified versions. Open-source components keep their own licenses (THIRD-PARTY-NOTICES.txt). Source: LICENSE file (English + Arabic) — VERIFIED.
- UI languages: eight (Arabic, English, French, Spanish, German, Portuguese, Turkish, Russian). Source: README — VERIFIED.

### Feature inventory — VERIFIED (README)
- **Engine**: splits a file across **up to 32 simultaneous connections**; pause/resume at any time, **including after closing the program**; global speed limit and per-file speed limit.
- **Management**: queues; scheduled start ("تشغيل في موعد محدد"); automatic device shutdown when done; automatic classification of each file into the folder matching its type; multi-select (Ctrl, Shift, Ctrl+A, mouse drag); batch link list add with import/export.
- **Grabber**: collect files from a whole page in one action ("جمع الملفات من صفحة كاملة دفعة واحدة").
- **Video/audio**: save video and audio from pages and playlists with quality choice — implemented via **bundled yt-dlp + FFmpeg** kept in a `tools/` folder and **updated daily** from their GitHub releases.
- **Browser integration**: an extension hands files from the browser to the app, with in-app guided installation steps; the app listens on **127.0.0.1 (default port 9614)**, reachable only locally; it "rejects any request that does not come from the extension"; the extension sends **only the cookies and the page URL** for the requested file so login-gated links work.
- **Clipboard monitor**: watches the clipboard; shows an add prompt when a file link is copied; can be disabled in settings.
- **Updates**: mandatory self-update — at launch and every 6 hours the app reads `version.json` from the project's GitHub Releases; if newer, it fetches it from GitHub Releases only, verifies the **SHA-256** digest, installs silently, restarts itself; manual "Help → Check for updates".
- **Other behavior**: optional run-at-Windows-startup; settings and download list stored under `%APPDATA%\Ezoo\EzooDownload\data`; site logins and proxy are stored **plaintext, unencrypted**; the app collects/sends **no** usage data or statistics; the binary is **not code-signed** (SmartScreen warning expected).

### Notable internals (own words, from fetched README)
- Two-crate Rust structure (engine + Slint app) with a separate extension folder — the closest architectural sibling to AFRAIM72 among the seven (Rust engine, local-only bridge port, yt-dlp/FFmpeg bundling, cookies-forwarding extension, mandatory signed-update flow).
- The "extension authenticity" story is simple allow-listing: local loopback port + rejection of any request not originating from the extension (mechanism description, not code reading). No HMAC/token scheme is mentioned — UNVERIFIED whether any secret is used at all.
- DASH/HLS specifics are not named in the README; stream capability is implied only through bundled yt-dlp/FFmpeg — UNVERIFIED beyond that.

---

## 4. Ghost Downloader 3

### Identity — VERIFIED
- Developer: **XiaoYouChR** (contact on README; copyright © 2023-2026 XiaoYouChR). Sponsor-funded (proxy-service ads in README), community QQ/Discord groups.
- License: **"Distributed under the GPL v3.0 License"** (README §License). Source: README — VERIFIED. (LICENSE file not fetched.)
- Stack: **Python** desktop app — PySide6 (official Qt for Python) with the PyQt-Fluent-Widgets Fluent-design widget library, compiled with **Nuitka**; asyncio on **uvloop** (winloop on Windows). Source: README "References" — VERIFIED.
- Platforms: **Windows 10+ (x86_64/arm64)**, **macOS 13+ (x86_64/arm64)**, **Linux glibc 2.35+ (x86_64/arm64)**, **Android 9+ (arm64)**; Arch Linux AUR community packages. Warning: Qt 6.6+ needs AVX. Source: README platform table — VERIFIED.
- Docs site: https://gd.xychr.com/en/docs/ (linked; not fetched). Translations on Crowdin, merged at 60% desktop coverage. Source: README — VERIFIED.
- Code signing: free SignPath signing (Windows). Source: README sponsor table — VERIFIED.

### Feature inventory — VERIFIED (README)
- **Engine**: "smart chunking without file merging"; auto-detects bandwidth; **real-browser TLS fingerprints** ("invisible to anti-bot checks") via the Python HTTP client **wreq**; protocols listed: **HTTP, Magnet/BT, FTP, M3U8, MPEG-DASH, eD2k**; aria2-compatible RPC API for third-party tools; **change URL, headers, or proxy mid-download without losing progress**; **mirror acceleration** for GitHub and HuggingFace.
- **Torrent stack**: via **libtorrent** (listed in References as "the efficient feature complete C++ bittorrent implementation" powering BT); CLI can probe a .torrent and add it selecting only specific files (`ghd probe`, `ghd add … --select 0,3 -o ./downloads`).
- **Stream stack**: M3U8 support powered by **N_m3u8DL-RE**; DASH listed as a protocol; eD2k via the author's **Kelpie** engine; FFmpeg and yt-dlp in References; on **Android it records live M3U8 streams** and keeps downloading in the background.
- **Video**: YouTube and **Bilibili** with clip selection, any quality, subtitles, playlists and multi-part episodes.
- **Browser integration**: a resource-sniffing extension (References credit **cat-catch** as the extension used): "a download button follows the video", the extension popup "lists every medium on the page", and a normal browser download is silently taken over by the desktop app ("the desktop app takes over seamlessly"), with **authentication state carried over** (login-protected media downloadable).
- **Management/UX**: Feature Packs plugin ecosystem (public plugin API on the roadmap); `ghd` command-line tool (probe/add/tasks/task/pause/start/remove/wait); cross-platform native look via Fluent widgets; desktop notifications library (desktop-notifier in References).
- **Translations**: Crowdin-driven; source text Simplified Chinese; hand-reviewed English.

### Notable internals (own words, from fetched README)
- The downloader is a Python/Qt shell over a set of protocol engines: own HTTP chunker for plain downloads, libtorrent for BT, N_m3u8DL-RE for HLS/DASH, Kelpie for eD2k, yt-dlp/FFmpeg for video — i.e., a federation of tools behind one task model (mechanism description from the References section).
- The extension path is **cat-catch**-derived resource sniffing: media URLs are surfaced in a popup; picking one (or letting the browser start the download) hands the job to the desktop app. Cookie/auth continuity is stated ("authentication state carries over").
- wreq gives curl-like HTTP with emulated browser TLS fingerprints — the same trick MDM does with BoringSSL, implemented in Python.
- Deeper source internals (chunk scheduler, RPC endpoints) were not fetched — UNVERIFIED below the README level.

---

## 5. Prism Download Manager

### Identity — VERIFIED
- Developer: **FortoGraphy**; site https://prismdl.site/ with live demo. Source: https://raw.githubusercontent.com/FortoGraphy/prism-download-manager/main/README.md.
- License: **MIT** "for Prism's own code"; bundled/downloaded components keep their own licenses (THIRD_PARTY.md). Source: README §License + license badge — VERIFIED. Independent project, not affiliated with IDM/Tonec (README footer).
- Stack: **Rust engine (tokio, rustls) + React UI in a native Tauri 2 shell**; SQLite storage in the app-logic crate. Source: README "How it works" + crates list — VERIFIED.
- Platforms: **Windows 10/11** (NSIS setup, MSI, portable zip), **macOS 11+** (dmg, Intel + Apple Silicon), **Linux** (deb, rpm, AppImage). Source: README download table — VERIFIED. Installers are **not code-signed**; releases built by GitHub Actions with `SHA256SUMS.txt` published for verification. Source: README FAQ — VERIFIED.
- Extension: **MV3 (Chromium + Firefox)**, live on the **Chrome Web Store** (badge/links in README); works with Chrome, Edge, Brave, Opera, Vivaldi, Helium; guided pairing on first start (Settings → Browser integration with status and one-click repair). Flatpak browsers cannot integrate (sandbox limitation, FAQ). Sources: README — VERIFIED.
- UI languages: 13 incl. **Arabic** (system-language detection or manual pick). Source: README — VERIFIED.

### Feature inventory — VERIFIED (README)
- **Engine**: up to **32 parallel connections**; **dynamic segmentation** — a finished connection takes over half of the largest remaining part, so connections stay busy to the end; **server-aware**: detects when a server refuses extra connections, settles on the allowed number and **remembers it per host**; writes data **directly into the final file** (sparse on NTFS, pre-allocated on Linux) so there is no final assembly step; **crash-safe**: progress checkpointed only after data is flushed to disk; on resume validates size + ETag + Last-Modified with `If-Range`; survives "crashes, sleep and pulled cables"; resume checks the server file hasn't changed; benchmarks vs curl/aria2c with SHA-256-verified results (tables in README).
- **Protocols**: HTTP(S), FTP/FTPS, **HLS and DASH streams**, **BitTorrent and magnet links** (crates: prism-engine segmented HTTP/FTP + HLS/DASH + resume + speed limiter; prism-torrent for BT/magnet).
- **Video/music**: yt-dlp's site coverage (1,800+ sites linked): MP4 up to 8K/HDR or MP3-only, subtitles, chapters, SponsorBlock; `prism-video` crate manages yt-dlp/ffmpeg (installed and auto-updated for the user) and muxing; quality-choice dialog.
- **Management**: categories; **queues with schedules and speed limits**; "shut down when done"; **site grabber**; batch downloads; clipboard monitor; complete-dialog actions (open, show in folder, **verify**).
- **Hugging Face integration**: download models by name/link/search; picks the needed files (one GGUF version, weights in one format); **checks each file against its SHA-256**; gated models with access tokens (token sent only to Hugging Face); mirrors like hf-mirror.com; LM Studio folder layout.
- **Automation**: **MCP server + command line** for AI agents (Claude, Cursor, VS Code) — list/add/follow/wait; **off until enabled** (guide link).
- **UX**: liquid-glass design, dark & light themes, six accent colors, **mini window**; "fast with thousands of downloads"; live connection count + file map + speed graph in the details window (screenshot caption).

### Notable internals (own words, from fetched README)
- Workspace layout: `crates/prism-engine` (segmented HTTP/FTP, HLS/DASH, resume, speed limiter), `crates/prism-core` (manager, SQLite, queues, scheduler, grabber, **browser IPC**), `crates/prism-video` (yt-dlp/ffmpeg management, quality choices, muxing), `crates/prism-torrent` (BitTorrent/magnet), `crates/prism-native-host` (**native-messaging browser↔app bridge** + browser registration), `crates/prism-testserver` (configurable HTTP server for tests/benchmarks), `app/` (React + Tauri 2), `extension/` (MV3).
- Two browser-bridge designs coexist in the ecosystem: Prism uses a **native messaging host** (`prism-native-host`), while its "browser IPC" also lives in prism-core — i.e., extension→host→app with registration handled by the app (mechanism description from crate naming; deeper wire details UNVERIFIED — ARCHITECTURE.md not fetched).
- The direct-to-disk write path (sparse NTFS / pre-allocated Linux) plus If-Range revalidation is the most explicitly documented resume-integrity design among the seven.
- Per-host connection-limit memory ("remembers it per host") is a small but distinctive engine behavior — server politeness is learned, not just capped globally.

---

## Cross-cutting observations (analyst notes)

1. **Two of the seven are direct architectural siblings of AFRAIM72**: MDM and Prism (Rust engine + first-party segmented HTTP + extension via local bridge + yt-dlp bundling). Ezoo is a third sibling with a different UI stack (Slint) and a proprietary license.
2. **qBittorrent is the reference for torrent *management* UX** (tracker/peer control, categories, RSS filters, sequential), not for segmented HTTP; Ghost is the reference for *protocol breadth*; Prism for *resume integrity and stream formats*.
3. **Everyone ships installers**; AFRAIM72's zip-only distribution is the outlier, and three competitors already rely on SignPath-style free signing (MDM, Ghost) or SHA256SUMS publication (Prism) — cheap credibility moves.
4. **License spread**: MIT (Prism) < GPL-3.0-or-later (MDM) < GPL-2.0+/3.0+ dual per artifact (qBittorrent) < GPL-3.0 (Ghost) < proprietary freeware (Ezoo). Clean-room reimplementation of *behaviors* is safe from all of them; copying *code* is only legally available from MIT-licensed Prism code, and even then unnecessary for AFRAIM72's first-party engine.
