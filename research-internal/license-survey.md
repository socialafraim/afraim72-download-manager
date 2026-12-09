# License Survey — 7 competitor references (T2-A4)

Verification basis: license statements read in fetched repo files (`fetched/`) in this session.
Where a dependency's license was NOT fetched this session it is marked **(not verified here)** —
the reference is recorded so a later agent can confirm. SPDX identifiers given where the evidence
supports them.

## Per-competitor status

| # | Competitor | License (own code) | Evidence | Key obligations for us |
|---|------------|--------------------|----------|------------------------|
| 1 | qBittorrent | **GPL-2.0-or-later** (source) / **GPL-3.0-or-later** (binary distribution, because bundled images are GPLv3+) + OpenSSL linking exception | VERIFIED — `COPYING` fetched from the repo | Strong copyleft: any derivative of their code must be GPL. Clean-room behavior study is fine; never copy code/assets. |
| 2 | Mister Download Manager | **GPL-3.0-or-later** | VERIFIED (statement) — README §"Licence and credits" (LICENSE file not fetched) | Same copyleft rule. Their README itself models clean-room discipline ("no one else's code or assets") — a good template for AFRAIM72's own clean-room docs. |
| 3 | Ezoo Download | **Proprietary freeware** (custom license, no SPDX) | VERIFIED — `LICENSE` fetched (English + Arabic text) | Free personal use; explicitly forbids copying/reusing source, redistribution, selling, rebranding, and publishing modified versions without written permission. Do not read their code for AFRAIM72 work; behavior-level study from public docs only. |
| 4 | Ghost Downloader 3 | **GPL-3.0** | VERIFIED (statement) — README §License | Strong copyleft on their code. Note: their repo mixes GPL app code with permissively licensed engines (libtorrent BSD etc.) — per-file checks would be needed before ever reusing anything. |
| 5 | Prism Download Manager | **MIT** (own code) | VERIFIED (statement) — README §License + MIT badge (THIRD_PARTY.md not fetched) | Permissive: reuse allowed with copyright-notice retention + warranty disclaimer. Even so, AFRAIM72 prefers clean-room specs over copying. |
| 6 | qBittorrent's engine dep: libtorrent-rasterbar | **BSD-3-Clause** (© 2003-2020 Arvid Norberg / Rasterbar Software) | VERIFIED — `COPYING` fetched from arvidn/libtorrent | Permissive; retain notice + disclaimer. **Correction to the task brief's assumption**: libtorrent is *not* GPL-2.0-or-later — the fetched COPYING is a 3-clause BSD text. (Older 1.0.x line was GPL-era; current line is BSD.) |
| 7 | AFRAIM72 (for contrast) | first-party Rust engine, no external torrent crates | project context (given) | No encumbrance from competitor licenses as long as clean-room rules hold. |

## Notable dependencies they ship (as documented in fetched READMEs)

- **qBittorrent**: libtorrent-rasterbar (BSD-3-Clause — VERIFIED above); Qt toolkit (site cites Qt as the base toolkit; Qt open-source licensing is LGPL-3/GPL-3 territory — **not verified here**); DB-IP "IP to Country Lite" peer-country database — **CC-BY-4.0** (VERIFIED, README).
- **MDM** (README §"Licence and credits", all VERIFIED as statements): librqbit (Apache-2.0), egui via storytold forks + craft-libs (MIT OR Apache-2.0), zip crate (MIT), yt-dlp (Unlicense, run as separate program), 7-Zip (used for 7z/RAR), HatchZip (MIT OR Apache-2.0), flag-icons (MIT), rough.js (MIT), Vega-Lite (BSD-3), Patrick Hand font (SIL OFL), BoringSSL built from source for the browser-like connection (license **not verified here**). Icons per ATTRIBUTION.md (not fetched).
- **Ezoo**: bundles **yt-dlp + FFmpeg** in `tools/` (their own licenses; THIRD-PARTY-NOTICES.txt referenced but **not fetched**). yt-dlp is Unlicense, FFmpeg is LGPL-2.1+ with optional GPL components — **not verified here**.
- **Ghost Downloader 3** (README References, all VERIFIED as *mentions*): libtorrent (BSD-3 — verified above), N_m3u8DL-RE (HLS/DASH engine, license **not verified here**), Kelpie (author's eD2k engine, license **not verified here**), cat-catch (browser resource-sniffing extension, license **not verified here**), PySide6 (LGPL — **not verified here**), PyQt-Fluent-Widgets (**not verified here**), Nuitka, QuickJS-NG, uvloop/winloop, loguru, aioftp, wreq, yt-dlp, FFmpeg, desktop-notifier (all **not verified here**). GPL-3 app code + BSD engine = a mixed work.
- **Prism**: MIT app code; runtime bundles yt-dlp + ffmpeg (auto-managed); THIRD_PARTY.md referenced but **not fetched**. Tauri 2 (MIT/Apache-2.0), React, SQLite, rustls, tokio — **not verified here**.

## Bottom-line compliance guidance for AFRAIM72

1. Nothing in AFRAIM72 may be derived from qBittorrent / MDM / Ghost source (copyleft) or from Ezoo source (proprietary) — behavior-level, clean-room specs only. This research package already follows that rule (no code transcription anywhere).
2. External *tools* invoked as separate processes (yt-dlp = Unlicense, FFmpeg = LGPL/GPL) carry no source-contamination risk when used out-of-process and licensed notice files are shipped — the same pattern Ezoo, MDM, Ghost and Prism all use.
3. If AFRAIM72 ever wants a permissive-code reference for non-engine plumbing, only Prism (MIT) qualifies among these seven — and per Phase-2 rules we still prefer spec-writing over copying.
4. BSD/MIT dependencies (libtorrent-style, librqbit-style) would be license-safe if AFRAIM72 ever relaxes its "no external torrent crates" decision — that is a policy question, not a legal blocker.
5. Publishing note: three of seven competitors publish signed or checksummed releases (SignPath ×2, SHA256SUMS). No license obligation applies, but this is now a distribution baseline, not a differentiator.
