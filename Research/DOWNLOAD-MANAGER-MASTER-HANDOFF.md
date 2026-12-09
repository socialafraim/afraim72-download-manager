# DOWNLOAD-MANAGER-MASTER-HANDOFF.md

> **Package:** Complete competitive research, pain-point analysis, best-of-breed comparison, and feature blueprints for a **Download Manager** product.
> **Mode:** `STANDALONE` — reference-grade, stack-agnostic blueprints (no target project files were provided; this file can be applied to an existing codebase or a greenfield build).
> **Revision:** r2 | **Research date:** 2026-11-30 | **Batches:** 2 (+ r2 license-tier verifications) | **Companion evidence file:** `research-notes.md` (cumulative reference digests, licensing verification, protected-feature clean-room map)

---

## 0. INSTRUCTIONS FOR THE NEXT AI — READ FIRST (SELF-CONTAINED BRIEF)

This document is a complete competitive research, pain-point analysis, comparison, and best-of-breed feature blueprint package. You may receive this file on its own (e.g., inside an IDE agent or new chat). Follow these rules strictly BEFORE writing any code or modifying any file:

1. **Detect Target Project Mode:**
   - **Mode A — EXISTING PROJECT:** Inspect the real codebase, docs, architecture, and tests first. The real code is the source of truth. Compare every researched competitor (`C-01…C-06`, 4 distinct products), pain point/anti-pattern, and Feature Blueprint (`F-001…F-045`) against what currently exists.
   - **Mode B — NEW (GREENFIELD) PROJECT:** Review the user's goals/constraints alongside this document's comparisons, anti-patterns, and blueprints to design an original, superior v1 architecture from scratch.

2. **Deliver a Comparison & Benefit Matrix FIRST (No Code Yet):**
   Before creating or editing any source file, present a concise **Comparison, Gap/Benefit Matrix, and Adaptation Plan** answering clearly *how this project will benefit*:
   - *If Existing Project:*
     * **Keep untouched:** what our project already does well or better (never replace working code just to imitate a competitor).
     * **Upgrade / Improve:** existing capabilities that can be elevated using best-of-breed ideas or by avoiding competitor anti-patterns here.
     * **Adopt / Add New:** missing high-value features worth integrating cleanly into our architecture.
     * **Skip / Defer:** features that conflict, duplicate, or offer low value right now.
   - *If New (Greenfield) Project:*
     * **Proposed Foundation:** recommended Tech Stack, folder layout, design system, and shared infrastructure (`PHASE 1: CORE` prerequisites) to scaffold first as the Baseline Commit.
     * **Best-of-Breed Synthesis:** exactly how to combine the strongest ideas across competitors while solving their documented Pain Points/Anti-Patterns to build a stronger, original product (never copying proprietary code, branding, or artwork).
     * **Phase Split:** what belongs in v1 MVP vs. deferred to `PHASE 2+`.

3. **Wait for Explicit Approval:**
   STOP after presenting the Comparison & Benefit Matrix and wait for the user to approve specific feature IDs (`F-xxx`)—and the Initial Scaffold if Greenfield—before writing any code.

4. **Execution Discipline:**
   - Implement approved features **strictly one at a time** in dependency order (prerequisites first).
   - Never modify an existing project's protected baseline (`main`); work on a dedicated branch or working area.
   - Respect all Security, Privacy, and Licensing flags in Section 9 and each Feature Card (never copy proprietary or incompatible-license code).
   - Verify every implemented feature against its **9-dimension Acceptance Criteria** and run tests/build checks with real evidence (never claim tests passed without running them).

---

## 1. Metadata & Project Context

| Field | Value |
|---|---|
| Project context | `STANDALONE` — no target project specified. Note: username/brand overlap suggests ezoo-download (C-01) may be the user's own project (`INFERRED`, unconfirmed — Open Question Q1). All blueprints are stack-agnostic and comparison-ready. |
| Package version | r2 (second release — see §15 revision log) |
| Research date | 2026-11-30 (all references inspected from source on this date) |
| Batches included | Batch 1 — six references / four products, inspected by 4 parallel research agents (git-clone source inspection + official sites + GitHub API + issue trackers). Batch 2 — protected/non-copyable feature analysis + four dependency-license verifications (LICENSE files read directly). |
| Evidence policy | Every claim labeled `VERIFIED` / `VERIFIED (visual)` / `CORROBORATED` / `INFERRED` / `UNVERIFIED (marketing)`. Research was performed at source-code level (gold standard), not from marketing pages. |
| Domain | Download manager: HTTP-first, browser-integrated, cross-platform-capable, with optional torrent / automation / AI-era capabilities. |
| Known gaps | qBittorrent pain-point mining used a recent-issues window (Q3); MDM "5.4× faster than IDM" benchmark `UNVERIFIED (marketing)` (Q4); Prism release API rate-limited — latest release confirmed via tags (Q5). Resolved in r2: qBittorrent COPYING dual-license text verified (Q6); GUI-framework license tiers verified (Q7, §9.7); Win7 toolchain public sources cited (F-037). |

---

## 2. Executive Summary

**Market shape.** The research covers two species. (1) Three modern Rust "IDM-alternative" download managers — Ezoo (C-01, proprietary, 463★), Mister Download Manager (C-02/C-03, GPL-3.0+, 19.5k★), Prism (C-06, MIT, 2.6k★) — which have independently converged on one validated architecture: Rust engine + desktop GUI + MV3 browser extension + native-messaging host + secured loopback API + managed yt-dlp/ffmpeg helpers + librqbit for torrents. (2) qBittorrent (C-04/C-05, dual GPL, 14k commits, 520 contributors) — the mature torrent-first product whose organization/automation layer (categories, tags, RSS auto-download rules, watched folders, WebUI + 133-action REST API) has **no equivalent in any of the modern DMs**.

**Strategic insights (highest-leverage opportunities):**

1. **Cross-species synthesis is the winning move.** Combine the HTTP-download engine excellence of C-01/C-02/C-06 (segmented work-stealing, crash-safe resume, validator-aware revalidation) with qBittorrent-grade organization and automation (categories, tags, RSS rules, watched folders). No product on the market offers both today.
2. **Trust as product identity.** Signed self-updates (C-01 pattern), least-privilege extension permissions (fixing C-02's `<all_urls>` anti-pattern), formal verification + fuzzing (C-06 pattern), reproducible benchmarks (replacing C-03's `UNVERIFIED (marketing)` claim) — a security posture each competitor only partially implements.
3. **The AI-era lane is nearly empty.** MCP server for AI assistants (C-02) + Hugging Face model downloader (C-06) + an agent-facing docs page — early, differentiated, low competition.
4. **Arabic/RTL is a real differentiator.** C-01 ships an Arabic-first README and 8 UI languages; RTL-quality desktop download managers remain rare. First-class Arabic/RTL is cheap to commit early and expensive to retrofit.
5. **Legacy niche.** Windows 7/8.1 32-bit support (C-01 technique, community-published method) is served by no other modern DM.

**Ten documented anti-patterns to avoid** (detailed in Section 5): license-metadata drift; documentation drifting from code; over-broad extension permissions; unverified performance marketing; WebUI first-load races; upgrade friction (recheck storms / stuck loading); privacy residue after deletes; release-gating on in-tree signed artifacts; legacy naming debt; bot-hostile distribution.

**Legal bottom line (Section 9):** every capability documented here is legally re-buildable clean-room. Locked items are *expression* (code, brand, keys, artwork) — never *capability*. Verified dependency licenses (librqbit **Apache-2.0**, wreq **Apache-2.0**, yt-dlp **Unlicense**, libtorrent **BSD-3-style**) remove the last engine-choice blockers. Four user decisions (**D1–D4**, Section 9.6) select among equally legal routes.

---

## 3. Reference Inventory

| ID | Reference | Type | Status | Evidence quality |
|----|-----------|------|--------|------------------|
| C-01 | https://github.com/AhmedEzo686/ezoo-download | Competitor repo — "Ezoo Download" (Windows, Rust+Slint) | Inspected — cloned `main` @ `351889d` (v1.0.13) | VERIFIED from source code |
| C-02 | https://github.com/anefzaoui/misterdownloadmanager | Competitor repo — "Mister Download Manager" (Rust+egui, GPL-3.0+) | Inspected — partial clone (blob:none), 2,776 files, 849 commits, v0.5.2 | VERIFIED from source code |
| C-03 | https://misterdownloadmanager.com/ | Official site of C-02 | Inspected — live fetch + repo build scripts (`tools/website/build.py`) | VERIFIED (site); marketing claims labeled separately |
| C-04 | https://github.com/qbittorrent/qbittorrent | Competitor repo — qBittorrent (C++/Qt + libtorrent) | Inspected — partial clone @ `9e9bb585c` (v5.3.1 released; v5.4.0 in development) | VERIFIED from source code |
| C-05 | https://www.qbittorrent.org/ | Official site of C-04 | Inspected — desktop-UA fetch (apex domain behind Cloudflare managed challenge) | VERIFIED (site); `CORROBORATED` vs repo tags |
| C-06 | https://github.com/FortoGraphy/prism-download-manager | Competitor repo — Prism (Rust + Tauri + React, MIT) | Inspected — cloned @ `698b47d` (v1.2.11), 948 tracked files | VERIFIED from source code |

**Consolidation notes:** C-02/C-03 are one product (repo + site; verified consistent: deployed version 0.5.2 matches `Cargo.toml`, 21 site languages match `i18n/site/*.json`). C-04/C-05 are one product (site "Latest v5.3.1" matches repo tag). C-06 was re-inspected after an initial agent inspected the wrong repo; the digests reflect the verified re-inspection.

---

## 4. Competitor Profiles & Comparative Overview

### C-01 — Ezoo Download (AhmedEzo686/ezoo-download)
- **What/audience:** Windows desktop download manager written from scratch in Rust; Arabic-first README; 8 UI languages; 463★/87 forks; v1.0.13 (Nov 2026); ~50 commits, single maintainer.
- **Architecture signature:** Cargo workspace (`swiftget-engine` engine crate, `swiftget` Slint GUI app, `ezoo-host` native-messaging helper) + MV3 extension + Inno Setup installer; embedded Python 3.13 + custom-pinned ffmpeg; Win7/8.1 32-bit legacy build (`i686-win7-windows-gnu`).
- **UX signature:** utilitarian Slint desktop UI, tray + clipboard monitor, signed local API on `127.0.0.1:9614`.
- **Strengths:** most thorough local-security model observed (Ed25519 signed updates, HMAC constant-time request signatures, DPAPI secrets, anti-DNS-rebinding, nonce-replay protection); HLS+AES-128 native parser with explicit DRM refusal; 127 engine tests + extension Node suites (ran and passed in our sandbox); documented Windows workarounds.
- **Weaknesses:** license metadata says MIT while `LICENSE` is proprietary (contradiction); README privacy section contradicts the code (claims plaintext, code DPAPI-encrypts); legacy `swiftget` naming debt; release gating depends on an in-tree signed XPI.

### C-02/C-03 — Mister Download Manager (anefzaoui/misterdownloadmanager + official site)
- **What/audience:** free clean-room IDM alternative in pure Rust; GPL-3.0+; v0.5.2; 849 commits; 19.5k★; Windows/Linux stable, macOS experimental, Android port; site in 21 languages; ~90 UI catalogs.
- **Architecture signature:** 303k-LOC workspace: `app` (166k, egui 0.37 on patched forks), `engine` (39k, wreq+BoringSSL browser-like TLS/HTTP2, custom DNS via hickory, NIC binding), `torrent` (patched librqbit fork), plus `debrid`, `extract`, `remote`, `mcp`, `nmhost`, `ipc`, `cli`, `crash`, `labserver`, `geo`.
- **UX signature:** egui desktop app, themes, tray; site is framework-free static HTML built from the repo with daily cron rebuilds; contributors wall (~800).
- **Strengths:** broadest capability surface of the modern DMs (debrid integration, archive extraction, remote control, MCP server for AI assistants, Safari extension, gallery-dl helper); strongest supply-chain CI (OSS-Fuzz, CodeQL, Scorecard, `unsafe_code = deny`); largest localization investment.
- **Weaknesses:** extension requests `<all_urls>` (max permission surface); single-maintainer bus factor; headline performance claim "5.4× faster than IDM" is `UNVERIFIED (marketing)`.

### C-04/C-05 — qBittorrent (qbittorrent/qBittorrent + qbittorrent.org)
- **What/audience:** the mature open-source BitTorrent client (C++/Qt + libtorrent-rasterbar); dual GPL-2.0+/3.0+; v5.3.1 (2026-11-24); 14,062 commits, 520 contributors; 63 languages; Windows/macOS/Linux.
- **Architecture signature:** `src/base` core (bittorrent, rss, search, plugins — new vendored Lua engine), `src/gui` (Qt6), `src/webui` (built-in HTTP server + WebAPI v2), feature toggles GUI/WEBUI/PLUGINS/TESTING/DBUS/SYSTEMD.
- **UX signature:** dense transfer-list desktop UX + properties widget; full WebUI parity; options dialog with 10 sections; statistics/speed graphs; PGP-signed releases.
- **Strengths:** deepest organization/automation layer in the market (categories+subcategories, tags, RSS auto-download rules with Smart Episode Filter, watched folders, search plugins, per-category share limits, alternative-speed clock scheduler, queueing policies) + machine-readable surface (133 WebAPI actions over 11 controllers).
- **Weaknesses:** no HTTP-download focus (no segmented HTTP engine, no video grabber); recent crash cluster around rename/batch-rename; WebUI first-load sync races; memory-leak reports; upgrade friction (recheck storms, stuck loading); privacy residue of deleted resume data in SQLite; bot-hostile apex domain (Cloudflare challenge).

### C-06 — Prism (FortoGraphy/prism-download-manager)
- **What/audience:** open-source IDM alternative; MIT (own code) + THIRD_PARTY.md; 2.6k★/147 forks; v1.2.11; single author; Windows/macOS/Linux; prismdl.site + live demo + Chrome Web Store extension.
- **Architecture signature:** `prism-engine` (probe `GET Range: 0-`, dynamic segmented work-stealing with atomic end-shrink, min split 512 KiB, per-worker clients), `prism-core` (SQLite, axum IPC, jobs/queues/scheduler/grabber/clipboard + Hugging Face downloader + antivirus hook), `prism-video` (yt-dlp/ffmpeg, quality plans, mux), `prism-torrent` (librqbit), `prism-native-host`, `prism-testserver` (adversarial in-repo test server). Tauri 2.12 shell + React 19 "liquid-glass" UI.
- **UX signature:** the visual benchmark of this research (liquid-glass, dark/light, 12 languages, mini window); modern React componentization.
- **Strengths:** best-documented engineering discipline: `snapshot → fsync → persist` crash-safe checkpointing, `If-Range` validator-mismatch resume, hierarchical token-bucket limiters, mirrors + Digest/NTLM auth, 341 tests, Kani formal verification (weekly), cargo-fuzz targets, 3-OS CI matrix with clippy `-D warnings`.
- **Weaknesses:** bus factor 1; minor CI YAML artifact; low issue count relative to stars (visibility rather than quality signal).

**Comparative overview in one line each:** Ezoo = deepest local-security model; MDM = widest capability surface + strongest supply-chain program; qBittorrent = deepest organization/automation + only machine-readable API; Prism = strongest documented engine correctness discipline + best visual benchmark.

---

## 5. Competitor Pain Points, Anti-Patterns & Differentiation Opportunities

### 5.1 Documented anti-patterns (each observed with evidence)

| # | Anti-pattern | Where observed (evidence) | How we outperform |
|---|---|---|---|
| AP-1 | License-metadata drift | C-01: `Cargo.toml` declares `license = "MIT"` while `LICENSE` is proprietary all-rights-reserved (VERIFIED) | Single-sourced license metadata; SBOM + THIRD-PARTY.md from day one |
| AP-2 | Documentation drifting from code | C-01 README says credentials are plaintext; code DPAPI-encrypts them (`config.rs` 222/393/437, VERIFIED) | Docs generated/checked against reality; release checklist includes docs-vs-code audit |
| AP-3 | Over-broad extension permissions | C-02 extension requests `<all_urls>` (VERIFIED) | Least-privilege model: optional per-site activation; request permissions on intent |
| AP-4 | Unverified performance marketing | C-03 "5.4× faster than IDM" `UNVERIFIED (marketing)` | Publish reproducible benchmark harness + methodology; label every claim |
| AP-5 | WebUI first-load races & unreachable states | C-04 #25428 (empty list if sync completes before filters load), #25406 (`hash=undefined` → "client not reachable") | Explicit sync-ordering design; visible recovery states; contract tests for first-load |
| AP-6 | Upgrade friction | C-04 #25385 (stuck loading after upgrade), #25383 (full recheck storm ignoring limits) | Versioned, migration-safe state store (F-010); staged background migration with concurrency caps |
| AP-7 | Privacy residue after deletes | C-04 #25424: deleted torrent resume data recoverable in SQLite | Secure-deletion pass for removed items (overwrite/vacuum policy) |
| AP-8 | Release gating on in-tree signed artifacts | C-01: CI throws if signed XPI missing from repo (stale v1.0.4 XPI vs v1.0.13 manifest, VERIFIED) | Signing happens in CI from secrets, artifacts never committed to source tree |
| AP-9 | Legacy naming debt | C-01 internal crates still `swiftget` while brand is "Ezoo Download" (VERIFIED) | Naming fixed before first public commit; rename script in scaffold |
| AP-10 | Bot-hostile distribution | C-05 apex behind Cloudflare challenge; C-04 SourceForge pointer stale (#25417) | Direct checksums, crawlable mirrors, canonical download URLs |

### 5.2 Differentiation opportunities (synthesis of best-of-breed + gap analysis)

1. **HTTP-engine × organization synthesis** — modern-DM engine + qBittorrent-grade categories/tags/RSS-rules/watched-folders. No competitor offers both.
2. **Trust posture as identity** — least-privilege extension, signed updates, verified helpers, fuzz/proof CI, reproducible benchmarks, zero telemetry by default.
3. **AI-era lane** — MCP server (per open MCP spec) + Hugging Face model downloader + `/agents.html`-style agent docs.
4. **Arabic/RTL first-class** — Arabic in v1 languages, RTL-correct layouts, Arabic docs.
5. **Legacy reach** — optional Win7/8.1 32-bit build path (C-01 technique; publicly documented in official rustc platform-support docs for `*-win7-windows-gnu` — verified r2, see F-037).

---

## 6. Consolidated Feature Register

Decisions use `STANDALONE` phase labels (`PHASE 1: CORE` = v1 MVP; `PHASE 2: ENHANCEMENT` = post-MVP; `OPTIONAL` / `RESEARCH FURTHER` / `REJECT`). Tier: `Full` = complete 9-dimension card in Section 14; `Compact` = summary card, expandable on demand via `expand: F-xxx`.

| ID | Feature | Sources | Decision / Phase | Priority | Complexity | Card Tier | Depends on | Evidence |
|----|---------|---------|------------------|----------|------------|-----------|------------|----------|
| F-001 | Multi-connection segmented HTTP engine (dynamic work-stealing) | C-01, C-02, C-06 | PHASE 1: CORE | P0 | High | Full | — | VERIFIED |
| F-002 | Crash-safe resume, integrity revalidation & partial-file store | C-01, C-02, C-06 | PHASE 1: CORE | P0 | High | Full | F-001, F-010 | VERIFIED |
| F-003 | Download queue, concurrency & time scheduling | C-01, C-06, C-04 | PHASE 1: CORE | P0 | Medium | Full | F-001 | VERIFIED |
| F-004 | Speed limiting & bandwidth management (+ alt-speed clock scheduler) | C-01, C-02, C-06, C-04 | PHASE 1: CORE | P1 | Medium | Full | F-001 | VERIFIED |
| F-005 | Desktop GUI application shell (+ design system, dark/light themes) | C-01, C-02, C-06, C-04 | PHASE 1: CORE | P0 | High | Full | F-001..F-004 | VERIFIED |
| F-006 | Secured local service API (loopback, token/HMAC auth, anti-rebinding) | C-01, C-02, C-06 | PHASE 1: CORE | P0 | Medium | Full | F-009, F-010 | VERIFIED |
| F-007 | Native-messaging host bridge (browser ↔ app) | C-01, C-02, C-06 | PHASE 1: CORE | P0 | Low | Full | F-006 | VERIFIED |
| F-008 | Browser extension (MV3): interception, cookie/referrer pass-through, least-privilege | C-01, C-02, C-06 | PHASE 1: CORE | P0 | Medium | Full | F-007 | VERIFIED |
| F-009 | Secrets & credential protection at rest (DPAPI/keyring) | C-01 | PHASE 1: CORE | P0 | Low | Full | — | VERIFIED |
| F-010 | Download state store (migration-safe, secure deletion) | C-01, C-04, C-06 | PHASE 1: CORE | P0 | Medium | Full | — | VERIFIED |
| F-011 | Internationalization & RTL (Arabic-first, 8+ languages) | C-01, C-02, C-04, C-06 | PHASE 1: CORE | P1 | Medium | Full | F-005 | VERIFIED |
| F-012 | Media discovery: page grabber + extension video sniffing | C-01, C-02, C-06 | PHASE 2: ENHANCEMENT | P1 | Medium | Full | F-008, F-013 | VERIFIED |
| F-013 | Managed external helpers: yt-dlp/ffmpeg lifecycle (pin, verify, update) | C-01, C-02, C-06 | PHASE 2: ENHANCEMENT | P1 | Medium | Full | F-006 | VERIFIED |
| F-014 | HLS (.m3u8 + AES-128) & DASH download + merge (DRM refused) | C-01, C-06 | PHASE 2: ENHANCEMENT | P1 | High | Full | F-001, F-013 | VERIFIED |
| F-015 | Post-download checksum verification (SHA-256 etc.) | C-02, C-06, C-01 | PHASE 2: ENHANCEMENT | P1 | Low | Full | F-001 | VERIFIED |
| F-016 | Clipboard monitoring & link capture | C-01, C-06 | PHASE 2: ENHANCEMENT | P1 | Low | Full | F-005 | VERIFIED |
| F-017 | Signed self-update channel (Ed25519 manifest + SHA-256) | C-01 | PHASE 2: ENHANCEMENT | P1 | Medium | Full | — | VERIFIED |
| F-018 | Organization: categories, tags, per-category save paths | C-04 | PHASE 2: ENHANCEMENT | P1 | Medium | Full | F-010, F-005 | VERIFIED |
| F-019 | Supply-chain hardening: SHA-pinned CI, audit, fuzz/proof targets | C-01, C-02, C-06 | PHASE 2: ENHANCEMENT | P1 | Medium | Full | — | VERIFIED |
| F-020 | Packaging matrix: installers + portable (per-OS) | C-02, C-03, C-06, C-01 | PHASE 2: ENHANCEMENT | P1 | Medium | Full | F-019 | VERIFIED |
| F-021 | System tray & background operation | C-01, C-02, C-04, C-06 | PHASE 2: ENHANCEMENT | P1 | Low | Full | F-005 | VERIFIED |
| F-022 | RSS feeds & auto-download rules (+ smart episode filter) | C-04 | PHASE 2: ENHANCEMENT | P2 | Medium | Compact | F-003, F-010, F-018 | VERIFIED |
| F-023 | Torrent engine integration (librqbit, Apache-2.0) | C-01, C-02, C-06 | PHASE 2: ENHANCEMENT | P2 | High | Compact | F-010, F-003 | VERIFIED |
| F-024 | Proxy (HTTP/SOCKS4/5+auth), custom DNS, interface binding | C-02, C-04 | PHASE 2: ENHANCEMENT | P2 | Medium | Compact | F-001 | VERIFIED |
| F-025 | WebUI + REST API (remote control) | C-04 | RESEARCH FURTHER | P2 | High | Compact | F-006 | VERIFIED |
| F-026 | MCP server for AI assistants + agent docs page | C-02 | RESEARCH FURTHER | P2 | Medium | Compact | F-006 | VERIFIED |
| F-027 | Hugging Face AI-model downloader (GGUF, SHA-256, gated repos) | C-06 | RESEARCH FURTHER | P2 | Medium | Compact | F-001, F-015 | VERIFIED |
| F-028 | Statistics, speed graphs & execution log | C-04 | PHASE 2: ENHANCEMENT | P2 | Low | Compact | F-001, F-005 | VERIFIED |
| F-029 | Mirrors & HTTP auth schemes (Digest/NTLM) | C-06 | PHASE 2: ENHANCEMENT | P2 | Medium | Compact | F-001, F-009 | VERIFIED |
| F-030 | FTP/FTPS support | C-01, C-02 | OPTIONAL | P2 | Medium | Compact | F-001, F-003 | VERIFIED |
| F-031 | Watched folders (auto-add downloads/torrents) | C-04 | PHASE 2: ENHANCEMENT | P2 | Low | Compact | F-003 | VERIFIED |
| F-032 | CLI interface | C-02, C-04 | OPTIONAL | P3 | Medium | Compact | F-006 | VERIFIED |
| F-033 | Debrid services integration | C-02 | OPTIONAL | P3 | Medium | Compact | F-001, F-009 | VERIFIED |
| F-034 | Archive extraction post-download | C-02 | OPTIONAL | P3 | Low | Compact | F-001 | VERIFIED |
| F-035 | Antivirus scan hook on completion | C-06 | OPTIONAL | P3 | Low | Compact | F-001 | VERIFIED |
| F-036 | Remote-control companion connectivity | C-02 | OPTIONAL | P3 | Medium | Compact | F-006 | VERIFIED |
| F-037 | Windows 7/8.1 32-bit legacy support | C-01 | OPTIONAL | P3 | High | Compact | F-020 | VERIFIED (technique + public rustc docs, r2) |
| F-038 | Reproducible performance benchmark harness | C-03 | OPTIONAL | P3 | Low | Compact | F-001 | VERIFIED (need exists) |
| F-039 | Search engine plugin system | C-04 | OPTIONAL | P3 | High | Compact | F-005 | VERIFIED |
| F-040 | Torrent power features (creation, super-seeding, sequential, per-file priority, share limits) | C-04 | OPTIONAL | P3 | High | Compact | F-023 | VERIFIED |
| F-041 | IP filtering, blocklists & anonymous mode (BT) | C-04 | OPTIONAL | P4 | Medium | Compact | F-023 | VERIFIED |
| F-042 | qBittorrent-compatible API endpoint mode | C-04 | REJECT | — | — | Compact | F-006 (would extend) | VERIFIED (rationale) |
| F-043 | DRM-protected stream decryption (Widevine/PlayReady/FairPlay) | — | REJECT | — | — | Compact | F-014 (would extend) | VERIFIED (policy) |
| F-044 | Over-broad extension permissions (`<all_urls>` by default) | C-02 | REJECT | — | — | Compact | F-008 (anti-pattern) | VERIFIED |
| F-045 | Default-on telemetry / analytics | C-03 | REJECT | — | — | Compact | — | VERIFIED (policy) |

**Register totals:** 45 features — 21 Full (F-001…F-021) + 24 Compact (F-022…F-045).

---

## 7. Comparison Tables & Best-of-Breed Conclusions

### 7.1 Capability matrix (✓ = verified present, ~ = partial/different mechanism, ✗ = absent, ? = unknown)

| Capability | C-01 Ezoo | C-02 MDM | C-04 qBittorrent | C-06 Prism |
|---|---|---|---|---|
| Segmented multi-connection HTTP engine | ✓ (32 conns, work-steal from largest segment) | ✓ (39k-LOC engine) | ✗ | ✓ (32 conns, probe+end-shrink stealing, min 512 KiB) |
| Crash-safe resume + integrity revalidation | ✓ | ✓ | ~ (BT resume data; SQLite/bencode) | ✓ strongest (If-Range mismatch detection, snapshot→fsync→persist) |
| HLS .m3u8 + AES-128 | ✓ native (DRM refused) | ? | ✗ | ✓ (via ffmpeg) |
| DASH video+audio merge | ✓ native | ? | ✗ | ✓ (ffmpeg remux) |
| yt-dlp integration | ✓ (link discovery only) | ✓ (+gallery-dl) | ✗ | ✓ (quality plans + mux) |
| MP3/audio extraction & clip cutting | ✓ (clipserve) | ? | ✗ | ✓ (MP3 grabs) |
| Torrent engine | ✓ librqbit | ✓ patched librqbit fork | ✓ libtorrent (deepest BT stack) | ✓ librqbit |
| FTP/FTPS | ✓ | ✓ | ✗ | ✗ |
| Browser extension | ✓ Chrome/Edge + Firefox | ✓ Chrome/Firefox/Safari | ✗ | ✓ Chrome (Web Store) |
| Native-messaging host | ✓ | ✓ | ✗ | ✓ |
| Local API | ✓ signed HTTP (HMAC+nonce) | ✓ localhost+token IPC | ✓ REST WebAPI v2 (133 actions) | ✓ loopback bearer token |
| WebUI (browser remote UI) | ✗ | ~ (remote-control crate) | ✓ full WebUI | ✗ |
| Categories / tags / save-path rules | ✗ | ~ (queues) | ✓ deepest (subcategories, Auto-TMM) | ~ (queues) |
| RSS auto-download rules + Smart Episode Filter | ✗ | ✗ | ✓ unique here | ✗ |
| Watched folders | ✗ | ✗ | ✓ | ✗ |
| Search plugin system | ✗ | ✗ | ✓ (Python nova3 → new Lua engine) | ✗ |
| Speed limits + clock scheduler | ✓ | ✓ | ✓ (alt-speed by schedule) | ✓ (hierarchical token bucket) |
| Clipboard monitoring | ✓ | ? | ✗ | ✓ |
| Proxy / custom DNS / NIC binding | ~ (proxy password DPAPI-stored) | ✓ (hickory DNS, NIC bind) | ✓ (SOCKS4/5/HTTP+auth) | ~ (Digest/NTLM auth instead) |
| Secrets encryption at rest | ✓ DPAPI | ~ | ~ | ~ (bearer token) |
| Signed self-update channel | ✓ Ed25519 manifest | ✓ SHA-pinned CI | ✓ PGP-signed releases | ✓ SHA-pinned CI |
| Formal verification / fuzzing | ~ (cargo-audit) | ✓ OSS-Fuzz/CodeQL/Scorecard | ~ (CI suite) | ✓ Kani weekly + cargo-fuzz |
| UI languages | 8 | ~90 | 63 | 12 |
| Arabic / RTL | ✓ (Arabic README) | ✓ (catalogs) | ✓ (translations) | ✓ (12 langs) |
| Platforms | Windows (+ Win7/8.1 32-bit) | Windows/Linux/macOS-exp./Android | Windows/macOS/Linux | Windows/macOS/Linux |
| MCP server for AI assistants | ✗ | ✓ | ✗ | ✗ |
| Debrid services | ✗ | ✓ | ✗ | ✗ |
| Hugging Face model downloads | ✗ | ✗ | ✗ | ✓ |
| Antivirus hook | ✗ | ✗ | ✗ | ✓ |
| License | Proprietary (metadata bug) | GPL-3.0+ | GPL dual | MIT |

### 7.2 Best-of-breed synthesis rationale

- **Download engine (F-001/F-002):** adopt C-06's documented design discipline (probe `Range: 0-` doubling as first stream; atomic end-shrink stealing with a minimum split; per-worker clients; per-host connection memory; `If-Range` validator mismatch detection; snapshot→fsync→persist checkpointing) as the *behavioral spec*, combine with C-01's work-stealing-from-largest-remaining-segment concept, and implement with our own constants, structures, and naming. Validate against our own adversarial test server (C-06 pattern).
- **Organization & automation (F-018/F-022/F-031):** take qBittorrent's *capability set* (categories with per-category save paths, tags, RSS rules with episode matching, watched folders) as the requirement spec and design our own data model, naming, and UI. This is the cross-species differentiator.
- **Security architecture (F-006/F-007/F-008/F-009/F-017):** C-01's local-security model (loopback-only bind, signed requests with constant-time HMAC verification, nonce-replay protection, anti-DNS-rebinding Host check, DPAPI secrets, Ed25519 signed updates) is the strongest observed — re-implement as our own scheme with our own header names, key material, and manifest schema. Add C-06's Kani/fuzz tooling (F-019).
- **UX (F-005/F-011):** C-06's liquid-glass React UI is the visual benchmark; C-04's information density is the functional benchmark; build our own design system (tokens, own layout language) with Arabic/RTL first-class (F-011).
- **Helper lifecycle (F-013):** all three modern DMs converge on subprocess helpers with pinned versions + published checksums/signature verification — adopt the pattern with our own implementation and update channel.
- **AI lane (F-026/F-027):** build on the open MCP protocol (spec + SDKs MIT) and the public HF Hub API — no competitor dependency.

---

## 8. Dependency Graph & Implementation Order

```
                     ┌────────────────────────────────────────────────────────┐
                     │                  PHASE 1: CORE (MVP)                   │
                     └────────────────────────────────────────────────────────┘
  F-010 state store ──► F-001 segmented engine ──► F-002 crash-safe resume
                                                └─► F-003 queue/scheduling ──► F-004 speed limits
                                                                 └─► F-005 GUI shell ──► F-011 i18n/RTL
  F-009 secrets ──► F-006 secured local API ──► F-007 native host ──► F-008 browser extension
                     ┌────────────────────────────────────────────────────────┐
                     │              PHASE 2: ENHANCEMENT                      │
                     └────────────────────────────────────────────────────────┘
  F-008 ──► F-012 media discovery ──► (uses) F-013 helper lifecycle ──► F-014 HLS/DASH
  F-001 ──► F-015 checksums      F-005 ──► F-016 clipboard      (independent) F-017 signed updates
  F-010+GUI ──► F-018 categories/tags        (cross-cutting) F-019 supply-chain ──► F-020 packaging
  F-005 ──► F-021 tray/background
  F-003+state ──► F-022 RSS rules   F-010+queue ──► F-023 torrent (librqbit) ──► F-040, F-041
  F-001 ──► F-024 proxy/DNS   F-006 ──► F-025 WebUI, F-026 MCP, F-032 CLI, F-036 remote
  F-001+secrets ──► F-029 mirrors/auth, F-033 debrid   F-001 ──► F-027 HF, F-030 FTP, F-034 extract, F-035 AV hook, F-038 bench
  F-005 ──► F-039 search plugins   F-003 ──► F-031 watched folders   F-019+packaging ──► F-037 Win7 legacy
```

**Shared reusable infrastructure to prepare once and reuse:** state store + migration framework (F-010); HTTP client layer with per-worker clients (F-001); auth/token module (F-006/F-009); design tokens + RTL-aware layout primitives (F-005/F-011); adversarial test server (throttle/drops/no-range/auth — C-06 pattern); checksum service (F-015, reused by F-013/F-027); helper-runner with signature verification (F-013, reused by F-014/F-027/F-033).

**Implementation order (strict sequence, one feature at a time per Stage 2 rules):**
`F-010 → F-001 → F-002 → F-003 → F-004 → F-005 → F-009 → F-006 → F-007 → F-008 → F-011` (Phase 1), then `F-013 → F-012 → F-014 → F-015 → F-016 → F-021 → F-018 → F-017 → F-019 → F-020` (Phase 2), then compact-tier features in dependency order as approved.

---

## 9. Security, Privacy, and Licensing Summary

### 9.1 Per-source license & IP flags

| Source | License (verified) | Locked (never take) | Implication for us |
|---|---|---|---|
| C-01 Ezoo | Proprietary "Ezoo Tech" all-rights-reserved `LICENSE` — but `Cargo.toml` wrongly declares MIT (AP-1) | ALL code, comments, UI strings, art, names "Ezoo Download"/"SwiftGet", their Ed25519 keys, signed XPI | Zero code reuse; clean-room behavior re-implementation only |
| C-02 MDM | GPL-3.0-or-later | ALL code incl. their patched librqbit fork (fork inherits GPL), docs/site text, brand | No code reuse into any differently-licensed product; capability re-implementation only |
| C-04 qBittorrent | **VERIFIED r2 —** COPYING states: source licensed GPLv2+ ("version 2 or (at your option) any later version"); **binary distribution GPLv3+** (contains GPLv3+ assets, e.g. images); plus a special OpenSSL-linking exception (COPYING.GPLv2 / COPYING.GPLv3) | ALL C++ code, WebUI client JS, WebAPI doc text, Smart Episode Filter implementation, Lua namespace API, translations, brand | Take capability sets as requirements, never code; design own API/plugin contract |
| C-06 Prism | MIT (own code) + THIRD_PARTY.md | Liquid-glass visual identity (trade-dress risk), ".prismpart" name | MIT code legally reusable WITH copyright-notice retention (notice is mandatory even though "credit isn't important" — policy: implement independently anyway) |
| IDM (benchmark target) | Closed-source commercial | Everything in the product | Its techniques are industry-standard concepts — buildable |

### 9.2 Verified dependency licenses (LICENSE files read directly, 2026-11-30)

| Dependency | Used by | SPDX | Impact |
|---|---|---|---|
| librqbit (rqbit) | C-01, C-02 (fork), C-06 | **Apache-2.0** | Embeddable by any product type with notice retention; only C-02's fork patches are GPL — never take the fork |
| wreq | C-02 | **Apache-2.0** | Browser-like TLS/HTTP2 usable directly, proprietary-OK |
| libtorrent-rasterbar | C-04 | **BSD-3-Clause-style custom (multi-license bundle incl. Apple APSL component in route.h)** | Permissive; review APSL component before embedding |
| yt-dlp | C-01, C-02, C-06 | **Unlicense (public domain)** | Free to bundle; §9.3 ToS/DRM zones still apply |
| BoringSSL | C-02 (via wreq) | **Apache-2.0 + BSD-3-Clause notices for inherited OpenSSL-era components** (VERIFIED r2 — LICENSE file read at source: Apache-2.0 header + 3-clause BSD "Google Inc." component notices at tail) | No obstacle |

### 9.3 Legal risk zones beyond copyright

1. **DRM circumvention:** never decrypt DRM-protected media (Widevine/PlayReady/FairPlay). Clear-key HLS AES-128 is standard and legal to process. Adopt DRM refusal as design policy (DMCA §1201-style laws vary by jurisdiction).
2. **Platform ToS:** yt-dlp-based site extraction conflicts with platform ToS. Mitigations (used by all three modern DMs): local user-triggered helper, no DRM, pinned + checksum-verified builds, user-responsibility clause.
3. **Codec patents:** OpenH264 binaries from Cisco carry Cisco's MPEG-LA licensing; self-built OpenH264 does NOT — bundling self-built changes patent exposure. HEVC/AV1 have separate patent landscapes. Keep ffmpeg builds permissive-flagged; document codec policy.
4. **Extension store policy:** MV3 review + native-messaging permission scrutiny; least-privilege materially improves approval odds (and is our differentiator vs C-02).
5. **Trademarks:** screen our product name against "Prism" (crowded namespace), "Ezoo", "Mister", "qBittorrent".
6. **Privacy:** zero telemetry by default (F-045 REJECT); C-03's Statcounter pattern only with explicit opt-in.

### 9.4 Binding clean-room rules for Stage 2

1. Specs are written from observed behavior + public specs/docs; implementers never work from reference source text.
2. Never copy: code, comments, doc wording, UI strings, icons, logos, trade-dress visuals, default configs, example names, signing keys.
3. Own everything: product name, file extensions/formats, API verbs, header names, manifest schemas, key material, i18n strings.
4. Dependency inventory + THIRD-PARTY.md + SBOM from day one; record every crate's license + compatibility verdict.
5. Single source of truth for our license metadata (anti-pattern AP-1).
6. Trademark scan before name commitment.
7. DRM refusal built into design.
8. GPL/AGPL deps only if our product license is compatible; Apache/MIT/BSD deps fine with notice retention.

### 9.5 Security posture conclusions (from evidence)

Strongest documented local-security model: **C-01** (Ed25519 updates, constant-time HMAC, nonce-replay protection, DPAPI, anti-DNS-rebinding, loopback-only). Strongest correctness tooling: **C-06** (341 tests, Kani weekly, cargo-fuzz, 3-OS CI, clippy `-D warnings`). Strongest supply-chain program: **C-02** (OSS-Fuzz, CodeQL, Scorecard, `unsafe_code = deny`). Weakest points observed in the field: C-04's WebUI races and upgrade friction; C-02's extension permission breadth. Our target: combine C-01's model + C-06's tooling + least-privilege extension, implemented with our own scheme.

### 9.6 Decisions required from the user (before Stage 2 Phase 3)

- **D1 — Our product license** (proprietary vs open-source): selects GUI framework options (license data now fully resolved — §9.7) and confirms torrent-engine route (librqbit Apache-2.0 is safe either way).
- **D2 — qBittorrent-compatible API mode**: yes/no (legal review if yes); recommendation: fully own API design (F-042 REJECT rationale).
- **D3 — Brand name shortlist** (trademark screening).
- **D4 — Bundled helpers policy**: bundle yt-dlp/ffmpeg in the installer vs download-on-demand with signature verification.

### 9.7 GUI framework license tiers (Q7 — RESOLVED 2026-11-30, verified this revision)

| Framework | License(s) | Verified how | Practical implications for us |
|---|---|---|---|
| **Slint** | Triple-licensed: **GNU GPLv3** / **Royalty-free license** (free, permits proprietary desktop + mobile + web apps) / **Commercial** (paid; required for embedded) | VERIFIED — `slint-ui/slint` LICENSE.md + slint.dev/pricing + terms-and-conditions | Even a proprietary product can use Slint free under the Royalty-free tier (desktop); embedded products require the paid tier or GPLv3. Attribution under the royalty-free tier: "Attribution to Slint is optional", "No obligation to provide source code upon distribution" (pricing page) |
| **Qt 6** | **GPLv2 / GPLv3 / LGPLv3 / Commercial** (LGPLv2.1 dropped from Qt 6) | VERIFIED — Qt licensing announcement (SD Times) + Qt forum/licensing pages | LGPLv3 path for proprietary builds requires dynamic linking, license notices, and letting users relink/patch the Qt parts; static linking requires commercial or object-file offer |
| **egui** | Dual **MIT OR Apache-2.0** | VERIFIED — workspace `Cargo.toml` `license = "MIT OR Apache-2.0"` + LICENSE-APACHE in repo | Zero friction for any product license (notice retention only) |
| **Tauri** | Dual **MIT OR Apache-2.0** | VERIFIED — `LICENSE-MIT` + `LICENSE-APACHE-2.0` in repo; official docs; Wikipedia infobox | Zero friction for any product license; note webview runtime is the OS's (platform differences are engineering, not licensing) |

**Resolution of Q7:** all four candidate GUI stacks are usable regardless of D1; the choice becomes a pure engineering/UX decision (F-005), not a licensing constraint — except that Slint-embedded and Qt-LGPL static-linking scenarios would need the paid/commercial route.

---

## 10. Architecture & Compatibility Matrix

Footprint classes (`STANDALONE` mode): `CORE_INFRASTRUCTURE` (other features build on it), `MODERATE_COUPLING` (integrates with core services), `SELF_CONTAINED` (isolated module/tooling), `NEEDS_RESEARCH` (design or sources unresolved).

| ID | Footprint | Integration considerations |
|---|---|---|
| F-001 | CORE_INFRASTRUCTURE | Engine crate; consumes HTTP-client layer; emits progress/retry events; hooks for F-004 limiter; segment table persisted via F-010 |
| F-002 | CORE_INFRASTRUCTURE | Wired into engine write path + finalize (atomic rename); validators stored beside segment table |
| F-003 | CORE_INFRASTRUCTURE | Scheduler sits above engine; event-driven; completion actions hook (notify/shutdown) |
| F-004 | CORE_INFRASTRUCTURE | Hierarchical token bucket in socket/write path; clock scheduler reads system time |
| F-005 | MODERATE_COUPLING | Binds to all core services via state store + event stream; framework decision gated by D1/Q7 |
| F-006 | CORE_INFRASTRUCTURE | Loopback HTTP/IPC server; auth module shared with F-009; versioned endpoints + event stream |
| F-007 | SELF_CONTAINED | Small host binary; per-browser manifest registration; forwards signed requests to F-006; can start app |
| F-008 | MODERATE_COUPLING | MV3 extension; talks only via F-007; per-site permission store; store-policy constraints |
| F-009 | SELF_CONTAINED | OS keyring (DPAPI/libsecret/Keychain); consumed by F-006/F-013/F-029/F-033 |
| F-010 | CORE_INFRASTRUCTURE | Versioned schema + migration framework; secure deletion; export/import; single-writer access |
| F-011 | MODERATE_COUPLING | Catalog layer across UI; RTL layout primitives in design system (F-005) |
| F-012 | MODERATE_COUPLING | Extension sniffer + page grabber + helper-based discovery; feeds F-003 queue |
| F-013 | MODERATE_COUPLING | Helper-runner: pinned download + checksum/signature verify + version pinning; reused by F-014/F-027/F-033 |
| F-014 | MODERATE_COUPLING | Playlist parser + segmented engine (F-001) + ffmpeg mux via F-013; DRM refusal gate |
| F-015 | SELF_CONTAINED | Checksum service; runs at completion; consumed by F-013/F-027 |
| F-016 | SELF_CONTAINED | OS clipboard events → URL capture → queue prompt |
| F-017 | SELF_CONTAINED | Updater module: signed manifest fetch/verify/diff-apply; own keypair |
| F-018 | MODERATE_COUPLING | Schema additions (categories/tags) + UI filters + per-category save-path rules |
| F-019 | SELF_CONTAINED | CI/tooling only: SHA-pinned actions, cargo-audit/deny, fuzz + proof targets |
| F-020 | SELF_CONTAINED | Packaging scripts per-OS; signing in CI from secrets (anti-AP-8) |
| F-021 | MODERATE_COUPLING | Tray + background lifecycle + notifications; OS power-management interplay |
| F-022 | MODERATE_COUPLING | RSS fetcher + rules engine driving F-003; episode-matching module |
| F-023 | CORE_INFRASTRUCTURE | librqbit (Apache-2.0) integration; shares state store/queue/limiter; license note: never take C-02's fork |
| F-024 | MODERATE_COUPLING | Connector config (proxy/DNS/bind) inside engine client layer |
| F-025 | CORE_INFRASTRUCTURE | Separate HTTP server sharing F-006 services; avoid C-04's first-load races (AP-5) |
| F-026 | MODERATE_COUPLING | MCP transport over F-006; tool surface naming ours; open protocol |
| F-027 | SELF_CONTAINED | HF Hub client + GGUF selection + checksum; gated-repo tokens via F-009 |
| F-028 | SELF_CONTAINED | Metrics events → UI (graphs/log); no telemetry leaving device |
| F-029 | MODERATE_COUPLING | Multi-source connector + Digest/NTLM auth via F-009 |
| F-030 | MODERATE_COUPLING | FTP client module feeding engine/queue |
| F-031 | SELF_CONTAINED | Folder watcher → queue auto-add (rules) |
| F-032 | SELF_CONTAINED | CLI over F-006 (scriptable parity) |
| F-033 | SELF_CONTAINED | Debrid provider clients per official APIs; keys via F-009 |
| F-034 | SELF_CONTAINED | Extraction subprocess (safe-path guards) |
| F-035 | SELF_CONTAINED | AV scan invocation on completion |
| F-036 | MODERATE_COUPLING | Pairing + transport protocol for companion apps |
| F-037 | SELF_CONTAINED | Public sources verified r2: official rustc book platform-support page for `*-win7-windows-gnu` (Tier 3; core/alloc/std via `build-std`) + Rust blog note on i686-target demotion; own build scripts |
| F-038 | SELF_CONTAINED | Benchmark harness + methodology publication |
| F-039 | NEEDS_RESEARCH | Plugin sandbox design (own contract; Lua/JS runtime choice) |
| F-040 | MODERATE_COUPLING | BT-specific features on F-023 |
| F-041 | MODERATE_COUPLING | BT network policy on F-023 |
| F-042 | — | REJECTED (see card) |
| F-043 | — | REJECTED (see card) |
| F-044 | — | REJECTED (see card) |
| F-045 | — | REJECTED (see card) |

---

## 11. Dependency-Aware Roadmap (no time estimates, per policy)

**Phase 1 — CORE (v1 MVP), strict order:** F-010 → F-001 → F-002 → F-003 → F-004 → F-005 → F-009 → F-006 → F-007 → F-008 → F-011.
*Outcome:* a Windows-first (or cross-platform per D1) download manager with segmented engine, crash-safe resume, queue + scheduling, speed limits, full GUI with Arabic/RTL, secured local API, and browser extension with download interception.

**Phase 2 — ENHANCEMENT, dependency-ordered:** F-013 (helpers) → F-012 (media discovery) → F-014 (HLS/DASH) → F-015 (checksums) → F-016 (clipboard) → F-021 (tray/background) → F-018 (categories/tags) → F-017 (signed updates) → F-019 (supply-chain CI) → F-020 (packaging).
*Outcome:* video/site download capability, organization layer, and the full trust posture (signed updates, verified helpers, hardened CI, installers + portable).

**Phase 2+ / Optional / Research (compact tier, as approved):** F-022 RSS rules, F-023 torrent engine, F-024 proxy/DNS, F-031 watched folders, F-028 statistics, F-029 mirrors/auth, F-030 FTP, F-025 WebUI+REST (research), F-026 MCP (research), F-027 HF downloader (research), F-032 CLI, F-033 debrid, F-034 extraction, F-035 AV hook, F-036 remote, F-037 Win7 legacy, F-038 benchmark harness, F-039 search plugins, F-040 BT power features, F-041 BT privacy.

**Rejected (do not build):** F-042 qBT-compatible API mode, F-043 DRM decryption, F-044 over-broad extension permissions, F-045 default-on telemetry.

---

## 12. Risks & Open Questions

**Open questions carried from research:**
- Q1: Is ezoo-download (C-01) the user's own/target project? `INFERRED` only — next AI must compare against the real target project.
- Q2: RESOLVED — librqbit is Apache-2.0 (LICENSE read 2026-11-30).
- Q3: qBittorrent pain-point mining used a recent-issues window; deeper all-time pass optional.
- Q4: MDM "5.4× faster than IDM" is `UNVERIFIED (marketing)`; methodology claimed reproducible but not independently re-run.
- Q5: Prism release metadata came from tags (release API rate-limited).
- Q6: RESOLVED r2 — qBittorrent COPYING verified at source: source code GPLv2+, binary distribution GPLv3+ (GPLv3+ assets), OpenSSL-linking special exception (§9.1).
- Q7: RESOLVED r2 — GUI framework tiers verified: Slint GPLv3 / royalty-free-desktop / commercial; Qt GPLv2+v3+LGPLv3+commercial; egui MIT OR Apache-2.0; Tauri MIT OR Apache-2.0 (§9.7). F-037 Win7 toolchain public sources also verified (rustc platform-support docs).
- Q8: User decisions D1–D4 (Section 9.6) gate several implementation routes.

**Risks:**
- R1: Scope size (45 features) — mitigated by strict phase discipline and feature-by-feature approval gates.
- R2: Extension store approval friction (MV3 + native messaging) — mitigated by least-privilege design (F-008) and store-policy review before submission.
- R3: Codec patent exposure if bundling self-built codecs — mitigated by D4 policy and codec documentation.
- R4: Platform ToS tension for yt-dlp extraction — mitigated by local helper + user-responsibility clause + DRM refusal (F-043 REJECT).
- R5: Competitor velocity (MDM pushes daily, qBittorrent releases monthly) — mitigated by the cross-species synthesis differentiator rather than feature-racing.
- R6: librqbit single-maintainer upstream — acceptable (Apache-2.0 allows vendoring/forking under our terms if ever needed).
- R7: Claims still `UNVERIFIED (marketing)` must never become architectural assumptions (C-03 benchmark; any future marketing pages).

---

## 13. Approval List (recommended features, one-line value each)

| ID | Value justification (approve to proceed in Phase order) |
|---|---|
| F-010 | Foundation: migration-safe state store prevents upgrade-friction and privacy-residue anti-patterns before any feature exists |
| F-001 | Core throughput: segmented multi-connection engine is the defining capability of the product category |
| F-002 | Reliability: crash-safe resume + validator-aware revalidation is the top trust feature users actually feel |
| F-003 | Control: queue/concurrency/scheduling turns downloads into managed workloads |
| F-004 | Control: precise speed limits + scheduled profiles complete the engine's usability |
| F-005 | Product: the GUI shell is the user's entire first impression; own design system from day one |
| F-009 | Security: encrypted secrets at rest; the anti-pattern (plaintext) is unforgivable |
| F-006 | Platform: secured local API enables extension, CLI, MCP, and integrations on one hardened surface |
| F-007 | Platform: native-messaging host is the validated bridge pattern of all three modern DMs |
| F-008 | Distribution: browser extension with least-privilege interception is the main acquisition channel |
| F-011 | Market: Arabic-first + RTL differentiator cheap now, expensive later |
| F-013 | Capability: verified yt-dlp/ffmpeg helper lifecycle unlocks video/site downloads safely |
| F-012 | Capability: media discovery (grabber + sniffing) is the most-used modern-DM feature after plain downloads |
| F-014 | Capability: HLS/DASH handling covers modern streaming formats (DRM refused) |
| F-015 | Trust: checksum verification catches corruption and mirrors tampering |
| F-016 | Convenience: clipboard capture removes friction from link handling |
| F-021 | Convenience: tray/background operation is table stakes for daily-driver DMs |
| F-018 | Differentiator: categories/tags/save-paths bring qBittorrent-grade organization that modern DMs lack |
| F-017 | Trust: signed self-update channel protects the product's own supply chain |
| F-019 | Trust: supply-chain hardening (pinned CI, audit, fuzz/proof targets) institutionalizes the security posture |
| F-020 | Delivery: installer/portable matrix is how the product reaches users |

Compact-tier recommendations (approve later as Phase 2+/Optional): F-022, F-023, F-024, F-031, F-028, F-029, F-030, F-025, F-026, F-027, F-032, F-033, F-034, F-035, F-036, F-037, F-038, F-039, F-040, F-041.

---

## 14. Complete Feature Blueprints

> Tier 1 — Full Detailed Feature Cards (all `P0`/`P1` features), each with the mandatory 9-dimension Acceptance Criteria (functional, UI/DX, error handling, performance, security/privacy, accessibility, compatibility, persistence, regression). Tier 2 — Compact Summary Cards follow in Section 14.2.

### 14.1 Full Feature Cards

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-001 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-001 — Multi-connection segmented HTTP engine (dynamic work-stealing)
- Sources: C-01 Ezoo (`crates/engine/http_download.rs`: up to 32 connections, steals work from the largest remaining segment), C-06 Prism (`prism-engine` + ARCHITECTURE.md: probe `GET Range: 0-` doubling as first stream, atomic end-shrink stealing, min split 512 KiB, per-worker clients, per-host connection memory), C-02 MDM (`engine` crate, 39k LOC multi-connection downloader)
- Category: Core download operations
- Availability: Free (all sources)
- Evidence level: VERIFIED (source code)
- Decision / Phase: PHASE 1: CORE
- Priority: P0 — Complexity: High
- Architectural impact: CORE_INFRASTRUCTURE
- Depends on: — (state store F-010 lands first in sequence) — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare against target project (existing or new)
- License / legal flag: capability public (HTTP Range semantics, RFC 9110); all three implementations copyrighted (C-01 proprietary, C-02 GPL-3.0+, C-06 MIT) → clean-room only: own constants, structures, and naming (research-notes.md §7.3 item 1)

**What and why (including competitor pain points solved):** Multi-connection segmentation is the defining throughput capability of the category — every modern IDM-alternative implements it, and its absence is why torrent-first clients (C-04) cannot serve HTTP-heavy users. Best-of-breed behavior is documented in C-06 (probe + end-shrink stealing + minimum split floor) and C-01 (steal-from-largest-segment); combining both as a behavioral spec while implementing our own design yields a validated engine without copying a line.
**Workflow:** URL submitted → probe request (`GET` with `Range: 0-`; capture `Accept-Ranges`, `Content-Length`, `ETag`/`Last-Modified`) → if ranges unsupported, transparent single-stream path → else split file into segments (minimum-split floor) → bounded worker pool, one HTTP client per worker → workers dynamically steal half of the largest remaining segment when idle → positioned writes → segment table updated transactionally → assembly + finalization (F-002).
**Technical behavior:** VERIFIED: C-01 caps connections at 32; C-06 uses a 512 KiB minimum split, per-worker clients, per-host connection-count memory, and probe-as-first-stream. INFERRED: per-host connection caps also avoid server-side abuse flags/bans.
**Interface / DX observed:** machine-readable per-download status (progress %, aggregate speed, per-connection activity, retries) — exposed uniformly to GUI, API, CLI (consistency lens for CLI/API ergonomics).
**Placement / entry point (standard IA):** engine crate module `segmented`; created only through the queue manager (F-003); never user-facing directly.
**Component hierarchy & interaction spec:** `Engine → DownloadJob → SegmentTable → WorkerPool → SegmentWorker(s) → WriteSink`; events: `progress`, `segment-done`, `retry`, `complete`, `failed(reason)`; UI shows per-connection activity affordance (C-01-style detail view).
**User journey:** paste URL → add (dialog, category optional) → download auto-starts → live progress with speed and connection detail → completes with integrity check → ready/open.
**Technical architecture & integration:** new dependency: HTTP client (reqwest/rustls or wreq — both permissive; final choice per D1 stack); integrations: F-010 (persist segment table), F-003 (queue), F-004 (limiter hooks in write path), F-015 (completion checksum); event bus for UI/API; config: max-connections default 32, min-split floor, per-host cap (our own values).
**Acceptance criteria:**
- F-001-AC-1 (functional): Given a 100 MB static file served with `Accept-Ranges`, When a download runs with max 8 connections, Then the assembled file is byte-identical (SHA-256 matches) and ≥2 concurrent connections were observed in status.
- F-001-AC-2 (UI/DX): Given any running download, Then UI/API/CLI receive live progress events (%, speed, ETA, per-connection state) without polling internals.
- F-001-AC-3 (error handling): Given a mid-download 416/403/timeout on one segment, Then that segment retries per policy; persistent failure degrades to fewer connections without losing completed bytes; the final error message is actionable.
- F-001-AC-4 (performance): Given max 32 connections on 1 Gbps loopback, Then engine memory stays O(open segments), no UI-thread blocking (async boundary), and throughput ≥ 2× the single-stream baseline.
- F-001-AC-5 (security/privacy): Given redirects and auth headers, Then Range requests carry credentials only to the same origin, and no credentials/URLs appear in INFO-level logs.
- F-001-AC-6 (accessibility): Given a screen reader, Then progress is announced via accessible state changes (text semantics), not color-only indicators.
- F-001-AC-7 (compatibility): Given servers without range support, HTTP/1.1-only servers, HTTP/2, and HTTPS endpoints, Then downloads succeed in supported modes and degrade gracefully (single stream) otherwise.
- F-001-AC-8 (persistence): Given `kill -9` mid-download, Then the segment table and partial data survive and resume completes with the identical final hash.
- F-001-AC-9 (regression): byte-identity property tests and all prior tests remain green after any engine change.
**Required tests:** integration tests against an adversarial test server (throttle / drops / no-range / 416 / auth — C-06 pattern, built by us); unit tests for segment math and stealing; property test for byte-identity; fuzz target for the segment table (F-019).
**Risks and open questions:** server quirks (multi-range responses, range in error codes); anti-bot fingerprinting → mitigations belong to F-024/F-029; stealing-constant tuning.
**Borrowed vs. independent:** concept borrowed from C-01/C-06 documented behavior; implementation 100% independent (own constants, data structures, naming); adversarial-test-server practice adapted as our own tool.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-002 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-002 — Crash-safe resume, integrity revalidation & partial-file store
- Sources: C-06 Prism (`snapshot → fsync → persist` checkpointing; `If-Range` validator-mismatch detection; sparse NTFS / `fallocate` Linux; `.prismpart` concept), C-01 Ezoo (resume/retries engine; documented flush-margin-after-power-cut rationale), C-02 MDM (network resume patches in its librqbit fork)
- Category: Core download operations / reliability
- Availability: Free
- Evidence level: VERIFIED (source code + architecture docs)
- Decision / Phase: PHASE 1: CORE
- Priority: P0 — Complexity: High
- Architectural impact: CORE_INFRASTRUCTURE
- Depends on: F-001, F-010 — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: HTTP conditional requests (`If-Range`/ETag) and fsync semantics are public; competitor code copyrighted → our own checkpoint format with our own partial-file extension name

**What and why (including competitor pain points solved):** Downloads must survive crashes, power cuts, and server-side changes. C-06's documented discipline (validator-aware revalidation, fsync checkpointing) is the category's strongest pattern; C-04's field bugs show what happens without it (recheck storms #25383, stuck loading #25385). We implement the capability with our own journal and naming.
**Workflow:** start → load persisted partial state (segment table + validators ETag/Last-Modified/size) → revalidate remote (`If-Range` probe) → mismatch → policy decision (auto-restart with user-visible note; never append-to-changed-file) → resume segments → periodic checkpoint (snapshot → fsync → persist) → finalize atomically (temp file → rename).
**Technical behavior:** VERIFIED: C-06 detects validator mismatch on resume; checkpoints are crash-safe via fsync; sparse preallocation differs per OS (NTFS sparse vs `fallocate`). INFERRED: validator metadata alone (not full-file hashing) keeps startup scans bounded.
**Interface / DX observed:** resume states are explicit and user-visible: `Resuming`, `Validating`, `Restarted (file changed)` — no silent behavior.
**Placement / entry point:** engine write path + finalize step; state lives in F-010.
**Component hierarchy & interaction spec:** `ResumeManager → ValidatorProbe → CheckpointJournal → PartialFileStore`; states: `intact / changed-remote / corrupted-local (restart)`; UI labels each state.
**User journey:** download interrupted by crash → app restarts → item shows "Resuming (98% validated)" → completes normally; if file changed remotely, item shows "Restarted — source file changed".
**Technical architecture & integration:** checkpoint journal schema in F-010 (versioned); atomic rename on finalize; OS-specific preallocation behind a trait; no secrets in sidecar files.
**Acceptance criteria:**
- F-002-AC-1 (functional): Given an interrupted download whose remote file is unchanged, When resume runs, Then the download completes with the identical final hash and zero re-downloaded completed bytes (byte-range accounting).
- F-002-AC-2 (UI/DX): Given resume or restart states, Then the UI shows explicit labeled states (`Resuming`/`Validating`/`Restarted — source changed`).
- F-002-AC-3 (error handling): Given a remote file changed since interruption (ETag/size/mtime differ), When resume is attempted, Then the app detects the mismatch and restarts cleanly per policy — never corrupts by appending.
- F-002-AC-4 (performance): Given 10k partial downloads, Then startup scan reads only validator metadata (bounded time), never hashes whole files at boot.
- F-002-AC-5 (security/privacy): Given partial files and sidecars on disk, Then they carry user-private permissions and contain no credentials.
- F-002-AC-6 (accessibility): Given screen reader use, Then state transitions are announced with text labels.
- F-002-AC-7 (compatibility): Given FAT32 vs NTFS vs ext4 (sparse/fallocate differences), Then behavior is correct on each (feature-detected preallocation).
- F-002-AC-8 (persistence): Given store schema v(n) at crash time, Then after upgrade to v(n+1) existing partials migrate or retire safely (F-010 framework).
- F-002-AC-9 (regression): crash-injection suite (kill during write/fsync windows) stays green across changes.
**Required tests:** fault-injection harness (power-cut margins), validator-mismatch test server, restart-persistence integration tests, byte-accounting unit tests.
**Risks and open questions:** filesystem edge cases (atomic-rename semantics per OS); checkpoint frequency vs IO overhead tuning.
**Borrowed vs. independent:** pattern borrowed (C-06 documented behavior); implementation independent — our own journal format, extension name, and policies.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-003 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-003 — Download queue, concurrency & time scheduling
- Sources: C-01 Ezoo (`manager.rs` 3.6k LOC: queue/scheduler/persistence/events), C-06 Prism (`prism-core` jobs/queues/scheduler), C-04 qBittorrent (queueing policies: max active downloads/seeds/total, ignore-slow-torrents; time-based alternative-speed scheduler concept)
- Category: Queue & organization
- Availability: Free
- Evidence level: VERIFIED (source code)
- Decision / Phase: PHASE 1: CORE
- Priority: P0 — Complexity: Medium
- Architectural impact: CORE_INFRASTRUCTURE
- Depends on: F-001 — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: generic scheduling concepts; competitor implementations copyrighted → own design

**What and why:** turns downloads into managed workloads — bounded concurrency, priorities, and time windows. Solves C-04's anti-patterns by persisting queue state transactionally (no "stuck loading" after upgrade) and by capping background work (no recheck storms).
**Workflow:** items enter queue (user add / clipboard / extension / RSS later) → scheduler admits up to max-concurrent by priority order → running items stream events → user reorders/pauses/resumes → time windows start/stop admission automatically → completion actions fire (notify / none / shutdown per policy).
**Technical behavior:** VERIFIED: C-04 exposes max-active limits and scheduler windows; C-01/C-06 maintain queue managers with persistence. INFERRED: priority reordering must apply live without restarts.
**Interface / DX observed:** drag-to-reorder lists (C-04 content widget supports drag in v5.4); status filters; queue ops available from GUI, API, CLI.
**Placement / entry point:** scheduler service above engine; primary surface = GUI queue view (F-005); API verbs for all operations.
**Component hierarchy:** `QueueService → AdmissionController → PriorityIndex → TimeWindowScheduler → CompletionHook`; states per item: `queued / running / paused / failed / done`.
**User journey:** user adds 20 links → queue runs 4 concurrently → user drags urgent item to top → it starts next → at 02:00 window, queue pauses; resumes at 08:00.
**Technical architecture & integration:** persistence via F-010 (transactional); limiter hooks F-004; events to F-005/F-006; completion hooks reused by F-022/F-031 later.
**Acceptance criteria:**
- F-003-AC-1 (functional): Given max-concurrent=3 and 10 queued items, Then exactly 3 run at once; finishing one starts the next by priority order.
- F-003-AC-2 (UI/DX): Given the queue view, Then reorder/pause/resume are possible by mouse AND keyboard, with instant visual feedback.
- F-003-AC-3 (error handling): Given a scheduled window boundary crossed while a download is active, Then the policy (pause-new-only vs pause-all) is explicit and applied consistently.
- F-003-AC-4 (performance): Given 10,000 queued items, Then admission decisions and reorders are O(log n); UI stays responsive (virtualized list).
- F-003-AC-5 (security/privacy): Given an unauthenticated API caller, Then queue mutations are rejected (F-006 auth gate).
- F-003-AC-6 (accessibility): Given screen reader use, Then queue positions and states are announced on change.
- F-003-AC-7 (compatibility): Given DST transitions and timezone changes, Then time windows trigger at correct local times (no double-fire/skip).
- F-003-AC-8 (persistence): Given app restart, Then queue order, priorities, and window configs survive exactly.
- F-003-AC-9 (regression): queue-invariant tests (concurrency cap, priority order) remain green.
**Required tests:** unit (admission/priority), integration (window scheduling incl. DST), persistence tests, UI keyboard-nav tests.
**Risks:** completion-action safety (shutdown requires user opt-in); timezone ambiguity.
**Borrowed vs. independent:** capability set borrowed (C-01/C-04/C-06 observed); design independent.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-004 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-004 — Speed limiting & bandwidth management
- Sources: C-06 Prism (hierarchical token-bucket limiters), C-04 qBittorrent (global/per-torrent limits + alternative-speed clock scheduler), C-01 Ezoo (rate limiting), C-02 MDM (rate limits incl. in torrent fork)
- Category: Core download operations
- Availability: Free
- Evidence level: VERIFIED (source code)
- Decision / Phase: PHASE 1: CORE
- Priority: P1 — Complexity: Medium
- Architectural impact: CORE_INFRASTRUCTURE
- Depends on: F-001 — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: token-bucket is a public, standard algorithm → own implementation

**What and why:** precise bandwidth control is a top reason users install download managers (share bandwidth with calls/games). Hierarchical token bucket (global → per-item) plus clock-scheduled profiles gives both precision and automation.
**Workflow:** limits configured (global KB/s, per-item KB/s, optional scheduled profile "Night 2 MB/s") → limiter chain gates each engine read/write → scheduler swaps profiles at window boundaries → live speed readout reflects effective limits.
**Technical behavior:** VERIFIED: C-06 implements hierarchical token buckets; C-04 schedules alternative limits by clock; per-item limits exist in C-01/C-02/C-04. INFERRED: limiter granularity must be sub-second to feel smooth at low caps.
**Interface / DX observed:** C-04 exposes alt-speed toggle + schedule in settings; speed caps editable per item (properties dialog).
**Placement / entry point:** limiter module inside engine path; settings surface in F-005; API verbs.
**Component hierarchy:** `LimiterRoot(global) → LimiterNode(per-item) → ClockProfileScheduler`; config persisted in F-010.
**User journey:** user sets global 5 MB/s and 1 MB/s for a big item → live speed never exceeds caps → at 23:00 the "Night" profile caps everything at 2 MB/s automatically.
**Technical architecture & integration:** hooks in F-001 read path; when F-023 (torrent) lands, the same limiter root governs it; profile schedule reuses F-003's window scheduler logic.
**Acceptance criteria:**
- F-004-AC-1 (functional): Given global cap 5 MB/s and per-item cap 1 MB/s, Then measured aggregate ≤ 5 MB/s ±5% and that item ≤ 1 MB/s ±5%.
- F-004-AC-2 (UI/DX): Given settings, Then caps and schedule are editable live with immediate effect (no restart), and current effective profile is visible.
- F-004-AC-3 (error handling): Given invalid cap values (0/negative/non-numeric), Then validation rejects with clear messages; system falls back to previous value.
- F-004-AC-4 (performance): Given limiter active at 64 KB/s, Then throughput variance stays within tolerance and CPU overhead is negligible (<1% on reference hardware).
- F-004-AC-5 (security/privacy): Given unauthenticated API caller, Then limit mutations are rejected.
- F-004-AC-6 (accessibility): Given screen reader use, Then cap fields expose labels and current values.
- F-004-AC-7 (compatibility): Given system clock changes/NTP jumps, Then scheduled profile switching remains correct (no permanent wrong profile).
- F-004-AC-8 (persistence): Given restart, Then caps + schedule survive.
- F-004-AC-9 (regression): throughput-tolerance tests remain green.
**Required tests:** unit (token bucket math), integration (measured caps on loopback), schedule-switch tests.
**Risks:** low-cap smoothness; interactions with OS sleep.
**Borrowed vs. independent:** algorithm (token bucket) public standard; hierarchy concept observed in C-06; implementation independent.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-005 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-005 — Desktop GUI application shell (design system, dark/light themes)
- Sources: C-01 (Slint UI, tray, dialogs), C-02 (egui themes), C-04 (Qt6 transfer list + properties + options dialog, themes/dark mode, custom colors), C-06 (Tauri 2.12 + React 19 liquid-glass UI, mini window, react-virtual lists)
- Category: UI/UX
- Availability: Free
- Evidence level: VERIFIED (source code) — visual layouts `VERIFIED (visual)` from repo screenshots/marketing where applicable; our UI is a reconstruction, not a clone
- Decision / Phase: PHASE 1: CORE
- Priority: P0 — Complexity: High
- Architectural impact: MODERATE_COUPLING
- Depends on: F-001..F-004 (consumes them) — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: competitor UI code protected (varied licenses); C-06 liquid-glass identity = trade-dress risk → our own design system; framework licensing fully resolved (§9.7: egui/Tauri MIT-Apache; Slint royalty-free desktop tier OK for proprietary; Qt LGPLv3 conditions if chosen)

**What and why:** the GUI is the product. C-06 sets the modern visual benchmark; C-04 sets the functional density benchmark (transfer list + properties widget + 10-section options). We build our own design system — own tokens, own layout language — with all interaction states designed (default/hover/focus/loading/success/error/empty), avoiding C-04's theme-switch bug (#25390).
**Workflow:** launch → main window (transfer list + detail pane + toolbar) → add via dialog/drag-drop/paste → manage items (pause/resume/reorder/delete/open) → settings (general/downloads/connection/speed/appearance) → close-to-tray (F-021) or exit.
**Technical behavior:** VERIFIED: C-04 uses virtualized-style transfer lists with rich columns and a properties widget; C-06 renders with React virtualization; C-01 keeps UI logic separate from engine (Slint files).
**Interface / UX observed (benchmark spec, not clone):** list-first IA; detail pane (progress, segments, logs); first-run empty state with quick-add; every destructive action confirmed; undo for delete (own improvement).
**Placement / entry point:** `app` crate/module; native window; OS integrations (F-021 tray).
**Component hierarchy:** `AppShell → TransferList (virtualized) → ItemRow → DetailPane → AddDialog → SettingsDialog → ThemeProvider (tokens, dark/light, RTL-ready)`.
**User journey:** first run → empty state explains 3 ways to add downloads → user adds URL → item appears with live progress → detail pane shows segments/speed → dark mode follows OS → Arabic UI flips to RTL correctly.
**Technical architecture & integration:** consumes event stream (F-001..F-004 via F-006 services); state via F-010; i18n via F-011; no business logic in UI layer (keeps CLI/API parity possible).
**Acceptance criteria:**
- F-005-AC-1 (functional): Given core services running, Then the user can add, pause, resume, reorder, delete, and open items — all operations reflect real state.
- F-005-AC-2 (UI/DX): Given all screens, Then every state is designed and visible (empty, loading, error, success) and destructive actions require confirmation with undo available for delete.
- F-005-AC-3 (error handling): Given a service failure, Then the UI shows an explicit recoverable state (retry affordance) — never a silent freeze.
- F-005-AC-4 (performance): Given 10k items, Then the list virtualizes: scroll stays 60fps-class and memory stays bounded.
- F-005-AC-5 (security/privacy): Given the UI, Then secrets are never displayed in plain text by default (masking with reveal action).
- F-005-AC-6 (accessibility): Given keyboard-only and screen-reader use, Then all primary flows are operable; focus order is logical; contrast passes WCAG AA in both themes.
- F-005-AC-7 (compatibility): Given 1080p/1440p/4K and 100–200% OS scaling, Then layout adapts without clipping; OS dark/light switch applies WITHOUT restart (anti-#25390).
- F-005-AC-8 (persistence): Given restart, Then window state (size/position/sort/filters/theme) persists.
- F-005-AC-9 (regression): UI smoke suite (add/pause/resume/delete flows) remains green.
**Required tests:** UI smoke + state tests, virtualization perf test, theme-switch test, RTL snapshot tests (with F-011), accessibility audit.
**Risks and open questions:** framework choice gated by D1 only (license tiers resolved — §9.7); Windows-specific quirks (F-021 interplay).
**Borrowed vs. independent:** benchmarks borrowed (C-06 visual, C-04 density); design and implementation fully independent (own tokens/identity; no trade-dress cloning).

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-006 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-006 — Secured local service API (loopback HTTP/IPC)
- Sources: C-01 Ezoo (loopback-only bind on 127.0.0.1:9614; HMAC-SHA256 constant-time verification via `ring`; `X-SwiftGet`-style custom header — ours will differ; extension-origin checks; DNS-rebinding Host check; nonce-replay protection), C-02 MDM (localhost + token IPC), C-06 Prism (axum loopback + bearer token)
- Category: Integrations & platform
- Availability: Free
- Evidence level: VERIFIED (source code)
- Decision / Phase: PHASE 1: CORE
- Priority: P0 — Complexity: Medium
- Architectural impact: CORE_INFRASTRUCTURE
- Depends on: F-009 (token material), F-010 — Conflicts with: F-042 (rejected compatibility mode)
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: security patterns are public knowledge (OWASP); C-01's code/keys/header names proprietary → our own scheme, own header names, own keys

**What and why:** one hardened local surface that the extension (F-007/F-008), CLI (F-032), MCP (F-026), and any integrations share. C-01's model is the strongest observed; we re-implement it as our own scheme (bearer token OR HMAC+nonce — our choice documented), with anti-DNS-rebinding and replay protection.
**Workflow:** app starts → binds loopback only → loads/generates token material (F-009) → authenticates each request (token or HMAC+nonce per configured scheme) → serves versioned endpoints (status, add, control, config, events) → streams progress events (SSE/WS) → rejects malformed/replayed/foreign-origin traffic with fail-closed behavior.
**Technical behavior:** VERIFIED: C-01 verifies HMAC signatures in constant time, checks nonce freshness, validates Host to block DNS rebinding, and restricts origins; C-02/C-06 use token-bearing loopback channels.
**Interface / DX observed (API ergonomics):** consistent JSON errors `{code, message, hint}`; versioned path prefix; machine-readable event stream; documented schema (our own doc text).
**Placement / entry point:** service crate; loopback port (our own default, user-configurable); socket activated on demand or at startup.
**Component hierarchy:** `ApiServer → AuthLayer (token/HMAC+nonce) → Router (versioned) → Handlers → EventBus (SSE/WS)`.
**User journey:** extension requests status via host → host forwards signed request → API verifies → returns progress — all local, invisible to the user unless a security notice fires.
**Technical architecture & integration:** auth material from F-009; state access via F-010; same service layer reused by F-025/F-026/F-032; config: bind address fixed to loopback (non-negotiable), port configurable.
**Acceptance criteria:**
- F-006-AC-1 (functional): Given a valid authenticated client, Then all endpoints (add/control/status/events/config) function per documented schema.
- F-006-AC-2 (UI/DX): Given any caller, Then errors return consistent JSON `{code, message, hint}` and a versioned path convention is followed.
- F-006-AC-3 (error handling): Given an unauthenticated request, Then the API responds 401/403 and never leaks state (fail closed); malformed JSON yields a structured error, not a crash.
- F-006-AC-4 (performance): Given 100 requests/s on loopback, Then P95 latency < 50 ms; event stream supports ≥ 50 concurrent local clients.
- F-006-AC-5 (security/privacy): Given a replayed nonce, a foreign-origin request, a DNS-rebinding Host header, or a non-loopback bind attempt, Then each is rejected; signatures verify in constant time; no secrets in responses or logs.
- F-006-AC-6 (accessibility): n/a for a headless service — API ergonomics instead: documented, consistent, versioned (covered by AC-2).
- F-006-AC-7 (compatibility): Given OS firewall prompts and IPv6 loopback (`[::1]`), Then behavior is correct and documented.
- F-006-AC-8 (persistence): Given restart, Then token material persists securely (F-009) and rotation is possible without re-pairing all clients (grace window).
- F-006-AC-9 (regression): security test suite (replay/rebind/origin/tamper) remains green.
**Required tests:** security tests (replay, rebinding, origin forgery, constant-time verification), integration tests for endpoint parity, load test for event stream.
**Risks and open questions:** token rotation UX; antivirus false positives on loopback servers (document mitigation).
**Borrowed vs. independent:** security model pattern observed (C-01); implementation, scheme naming, header names, and keys fully ours.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-007 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-007 — Native-messaging host bridge (browser ↔ app)
- Sources: C-01 Ezoo (`ezoo-host`: launched by browser via native messaging, avoids port conflicts, forwards signed requests, can start the app), C-02 MDM (`nmhost`), C-06 Prism (`prism-native-host`: native messaging → loopback HTTP with bearer token)
- Category: Integrations & platform
- Availability: Free
- Evidence level: VERIFIED (source code)
- Decision / Phase: PHASE 1: CORE
- Priority: P0 — Complexity: Low
- Architectural impact: SELF_CONTAINED
- Depends on: F-006 — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: Chrome/Firefox native-messaging specs are public documentation; competitor host code copyrighted → own implementation, own manifest IDs

**What and why:** the validated bridge between browser extension and desktop app in ALL three modern DMs. The host is launched by the browser (no permanent listening port beyond F-006's loopback), locates/starts the app, and forwards signed messages — avoiding both port conflicts and wide-open local sockets.
**Workflow:** browser sends native message → host validates envelope → app not running? start it and wait for readiness → forward signed request to F-006 → relay response back to extension → on app exit, host reports a clear "app not running" state.
**Technical behavior:** VERIFIED: all three ship a dedicated host binary registered per-browser; C-01 explicitly documents the avoid-port-conflicts rationale and app-start capability.
**Interface / DX observed:** host is invisible when healthy; error states must be explicit (app missing / not responding).
**Placement / entry point:** small host binary + per-OS registration (Windows registry key / JSON manifests per browser docs).
**Component hierarchy:** `HostBinary → EnvelopeValidator → AppLocator/Starter → Forwarder(→F-006)`.
**User journey:** user clicks a download in Chrome → extension sends capture → host forwards → app shows the download; if app was closed, it launches automatically and the download proceeds.
**Technical architecture & integration:** stdio native-messaging framing per public browser docs; request signing reuses F-006 auth; installer (F-020) registers manifests; uninstaller removes them.
**Acceptance criteria:**
- F-007-AC-1 (functional): Given extension installed, Then messages flow end-to-end (capture → app → ack) on Chrome and Firefox.
- F-007-AC-2 (UI/DX): Given app not running, Then host auto-starts it and extension state shows "connecting…" then success; failures show explicit reasons.
- F-007-AC-3 (error handling): Given malformed/oversized messages, Then host rejects safely (bounded buffers), logs minimally, never crashes the browser.
- F-007-AC-4 (performance): Given steady-state use, Then round-trip P95 < 100 ms for status messages; host memory footprint minimal.
- F-007-AC-5 (security/privacy): Given non-app callers attempting to invoke the host, Then messages fail validation (signing/origin checks); host never accepts unsigned commands.
- F-007-AC-6 (accessibility): n/a (headless) — states surfaced via extension UI (covered in F-008).
- F-007-AC-7 (compatibility): Given Chrome, Edge, and Firefox manifests per public docs, Then registration works on each (and survives browser restart).
- F-007-AC-8 (persistence): Given OS reboot, Then registration persists; uninstall removes manifests cleanly.
- F-007-AC-9 (regression): host protocol conformance tests remain green.
**Required tests:** protocol conformance suite, auto-start integration test, malformed-input fuzz (bounded), uninstall cleanliness test.
**Risks:** store/OS review friction for manifest registration; browser API changes over time.
**Borrowed vs. independent:** bridge pattern observed in all three; implementation + manifest IDs ours.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-008 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-008 — Browser extension (MV3): interception, cookie/referrer pass-through, least-privilege
- Sources: C-01 Ezoo (MV3 Chrome/Edge + Firefox add-on: intercepts downloads, sends cookies/referrer, video/HLS sniffing, context menus, native messaging; Node-testable `yt-core.js` — tests passed in our sandbox), C-02 MDM (Chrome/Firefox/Safari; broad `<all_urls>` — anti-pattern F-044), C-06 Prism (Chrome Web Store presence)
- Category: Integrations & platform
- Availability: Free
- Evidence level: VERIFIED (source code)
- Decision / Phase: PHASE 1: CORE
- Priority: P0 — Complexity: Medium
- Architectural impact: MODERATE_COUPLING
- Depends on: F-007 — Conflicts with: F-044 (rejected broad-permission model)
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: extension APIs are public browser documentation; competitor extension code copyrighted → own implementation; store policies constrain permissions (§9.3)

**What and why:** the main acquisition channel — catch downloads where they start. We improve on the competitors' shared pattern with a least-privilege permission model (anti-AP-3): per-site opt-in instead of `<all_urls>`, explicit cookie/referrer pass-through only after the user allows a site, and our own sniffing heuristics.
**Workflow:** user browses → download starts OR media detected → extension checks site permission: not allowed → ask once (site-scoped) → allowed → capture URL + cookies + referrer + headers → send via host (F-007) → app adds to queue → extension shows confirmation chip.
**Technical behavior:** VERIFIED: C-01 forwards cookies/referrer and sniffs video/HLS; C-01's YouTube itag logic exists as Node-testable module; C-02 requests `<all_urls>` (flagged). INFERRED: MV3 service-worker lifetime requires idempotent capture handling.
**Interface / DX observed:** context-menu item ("Download with <brand>"), popup with recent captures and site permissions, badge for active captures; popup states: empty/loading/error.
**Placement / entry point:** `extension/` (MV3 service worker + popup + content script where needed); store listings later (F-020).
**Component hierarchy:** `BackgroundWorker → CaptureInterceptor → MediaSniffer (our heuristics) → SitePermissionStore → HostBridge(F-007) → PopupUI`.
**User journey:** user installs → popup explains site permissions → first download on a site prompts "Allow <brand> on this site?" → allowed → from then on downloads flow to the app automatically; media (video/audio) appears as capturable items in popup.
**Technical architecture & integration:** MV3 service worker; storage for site permissions (synced optionally); i18n via own catalogs incl. Arabic; no remote code (store policy); tests runnable in Node (C-01 pattern — our own suites).
**Acceptance criteria:**
- F-008-AC-1 (functional): Given a permitted site, Then downloads are intercepted and appear in the app with correct URL/cookies/referrer context.
- F-008-AC-2 (UI/DX): Given popup, Then it shows captures + site permissions with clear states (empty/loading/error) and a one-click "manage site permissions".
- F-008-AC-3 (error handling): Given app not reachable, Then extension shows explicit "app not running — retry" state (never silently drops a capture); captures queue briefly and retry.
- F-008-AC-4 (performance): Given heavy page with many media requests, Then sniffing is throttled/de-duplicated; extension CPU stays negligible; no memory growth over 1h session.
- F-008-AC-5 (security/privacy): Given any site, Then cookies/referrer are forwarded ONLY to the loopback API via F-007 and only for allowed sites; extension never sends data to remote servers (no telemetry — F-045).
- F-008-AC-6 (accessibility): Given keyboard/screen-reader use, Then popup is fully operable with labeled controls.
- F-008-AC-7 (compatibility): Given Chrome, Edge, Firefox (MV3 differences), Then core flows work on each; Safari marked follow-up (C-02 precedent).
- F-008-AC-8 (persistence): Given browser restart, Then site permissions and preferences persist.
- F-008-AC-9 (regression): extension Node test suites (capture/permission logic) remain green.
**Required tests:** Node unit suites (capture, permissions, sniffer), integration via browser automation (Chrome+Firefox), store-policy pre-review checklist.
**Risks:** store review timelines; MV3 API evolution; site-specific sniffing gaps (mitigate: manual "add current media" action).
**Borrowed vs. independent:** interception/sniffing concept observed; permission model deliberately DIFFERENT (least-privilege, our improvement); heuristics and implementation ours.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-009 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-009 — Secrets & credential protection at rest
- Sources: C-01 Ezoo (`secret.rs`: DPAPI-encrypted site passwords and proxy password; used at `config.rs` 222/393/437; README contradicts code — AP-2), generic cross-platform keyring practice (libsecret/Keychain)
- Category: Security/privacy
- Availability: Free (OS APIs)
- Evidence level: VERIFIED (C-01 source)
- Decision / Phase: PHASE 1: CORE
- Priority: P0 — Complexity: Low
- Architectural impact: SELF_CONTAINED
- Depends on: — — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: DPAPI/libsecret/Keychain are public OS APIs; C-01 wrapper code proprietary → direct use of OS APIs with our own storage schema

**What and why:** credentials (site logins, proxy passwords, debrid/HF tokens later) must never sit in plaintext — the anti-pattern C-01's README falsely documents (its code actually does it right; its docs are wrong — AP-2). We do it right AND document it right.
**Workflow:** secret set → encrypted via OS facility (DPAPI on Windows / libsecret on Linux / Keychain on macOS) → stored in state store (F-010) → loaded only in-process on demand → never logged, never exported by default, never shown in UI unmasked.
**Technical behavior:** VERIFIED: DPAPI binds ciphertext to the Windows user account; libsecret/Keychain equivalents exist per-OS.
**Interface / DX observed:** masked fields with reveal action (F-005); clear error when keyring unavailable (Linux headless) with manual fallback guidance.
**Placement / entry point:** `secrets` module; consumed by F-006 (token material), F-013 (if helpers need tokens), F-029/F-033 later.
**Component hierarchy:** `SecretStore (trait) → WindowsDpapi | LinuxLibsecret | MacKeychain | Fallback(derived-key, documented)`; `SecretRef` handles in code, never raw values.
**User journey:** user saves site credentials → stored encrypted → survives restart → migrating machines does NOT carry decryptable secrets (per-OS binding) — documented.
**Technical architecture & integration:** trait-based store; F-010 schema stores SecretRef not plaintext; config parser rejects legacy plaintext fields and migrates them one-way into the store.
**Acceptance criteria:**
- F-009-AC-1 (functional): Given a secret saved, Then it round-trips correctly within the same user session/OS account.
- F-009-AC-2 (UI/DX): Given settings, Then secret fields are masked with an explicit reveal action.
- F-009-AC-3 (error handling): Given keyring unavailable (e.g., headless Linux), Then the app shows a clear explanation and safe fallback (prompt-per-use or derived-key with warning), never plaintext-at-rest silently.
- F-009-AC-4 (performance): Given frequent use, Then secret retrieval adds negligible latency (cached handles, not cached plaintexts).
- F-009-AC-5 (security/privacy): Given disk inspection, log capture, and crash dumps, Then no plaintext secrets appear anywhere; another OS user cannot decrypt (DPAPI binding).
- F-009-AC-6 (accessibility): masked inputs remain screen-reader operable with proper labels.
- F-009-AC-7 (compatibility): Given Windows/macOS/Linux, Then the correct backend activates per platform.
- F-009-AC-8 (persistence): Given restart, Then secrets decrypt correctly; store schema changes migrate via F-010.
- F-009-AC-9 (regression): secret-leak scan (logs/dumps/config) runs in CI and stays green.
**Required tests:** per-backend integration tests; leak-scan tests (log/dump/config grep in CI); cross-user isolation test (Windows).
**Risks:** Linux headless environments without keyring (fallback policy documented).
**Borrowed vs. independent:** practice observed (C-01); implementation via public OS APIs with our own schema.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-010 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-010 — Download state store (migration-safe, secure deletion)
- Sources: C-06 Prism (SQLite via rusqlite), C-04 qBittorrent (resume data in bencode files or SQLite; privacy-residue issue #25424: deleted resume data recoverable; upgrade friction #25383/#25385), C-01 Ezoo (`store.rs` persistence + flush-margin design note)
- Category: Shared infrastructure
- Availability: Free
- Evidence level: VERIFIED (source code + issue #25424)
- Decision / Phase: PHASE 1: CORE
- Priority: P0 — Complexity: Medium
- Architectural impact: CORE_INFRASTRUCTURE
- Depends on: — — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: SQLite is public-domain; schema designs are ours; #25424 is a documented anti-pattern to avoid (AP-7), not code to copy

**What and why:** the single source of truth for items, segments, queue state, settings, and (by reference) secrets. Versioned migrations prevent C-04's upgrade friction (AP-6); secure deletion prevents its privacy residue (AP-7); transactional writes prevent stuck states.
**Workflow:** all features read/write through the store API → schema migrations run in order with a backup → transactional updates for item/segment state → deleted items pass through secure-deletion policy → periodic vacuum bounds growth → export/import for backup.
**Technical behavior:** VERIFIED: C-04 stores resume data in SQLite (and offers bencode mode); C-06 uses SQLite; C-01 persists state with power-cut margins. INFERRED: single-writer access (or WAL) avoids corruption.
**Interface / DX observed (API ergonomics):** typed repository APIs per aggregate (items, segments, settings); no ad-hoc SQL outside the store module.
**Placement / entry point:** `store` module; everything else depends on it — lands FIRST in implementation order.
**Component hierarchy:** `StateStore → Migrator (versioned) → Repositories (Items/Segments/Settings) → SecureDeletionPolicy → ExportImport`.
**User journey:** invisible; felt via: app upgrades without "stuck loading", deleted items leave no recoverable metadata, backups work.
**Technical architecture & integration:** SQLite (or embedded KV per D1 stack) + WAL; migration framework with backups; secure deletion (overwrite or schema-level scrub + vacuum); file permissions user-private.
**Acceptance criteria:**
- F-010-AC-1 (functional): Given items/segments/settings, Then all are persisted and reloaded correctly across restarts.
- F-010-AC-2 (UI/DX): given export/import, Then a user can produce and restore a backup file with clear success/error feedback.
- F-010-AC-3 (error handling): Given a failed/interrupted migration, Then the store rolls back to the previous version (backup restored) with a clear report — never a half-migrated silent state.
- F-010-AC-4 (performance): Given 100k items, Then common queries stay < 10 ms and store size stays bounded (vacuum policy).
- F-010-AC-5 (security/privacy): Given deletion of an item, Then its sensitive metadata is unrecoverable per policy (scrubbed/vacuumed); store file is user-private.
- F-010-AC-6 (accessibility): n/a (headless) — API ergonomics: typed repositories, documented schema.
- F-010-AC-7 (compatibility): Given OS paths with unicode/spaces and FAT32/NTFS/ext4, Then store works everywhere.
- F-010-AC-8 (persistence): Given schema v(n)→v(n+1) upgrade, Then data migrates with backup; downgrade path documented.
- F-010-AC-9 (regression): store conformance suite (CRUD/migration/secure-delete) remains green.
**Required tests:** migration tests (incl. interruption), secure-deletion verification, concurrency (single-writer) tests, unicode/path matrix.
**Risks:** secure-deletion guarantees vary by filesystem/SSD — policy documented as best-effort with explicit limits.
**Borrowed vs. independent:** anti-patterns and requirements derived from C-04 field evidence; schema and framework fully ours.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-011 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-011 — Internationalization & RTL (Arabic-first, 8+ languages)
- Sources: C-01 Ezoo (8 UI languages, gettext .po + JSON catalogs, Arabic-first README), C-02 MDM (~90 catalogs, site in 21), C-04 qBittorrent (63 .ts languages), C-06 Prism (12 languages)
- Category: UI/UX
- Availability: Free
- Evidence level: VERIFIED (source code)
- Decision / Phase: PHASE 1: CORE
- Priority: P1 — Complexity: Medium
- Architectural impact: MODERATE_COUPLING
- Depends on: F-005 — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: competitor translation files are copyrighted (C-04 GPL/C-01 proprietary) → all strings written fresh; external catalogs (gettext/JSON formats are public standards)

**What and why:** Arabic/RTL quality is a real differentiator (§2 insight 4). Cheap now, expensive later. v1 ships Arabic + English with infrastructure for contributors to add languages without code changes.
**Workflow:** strings live in external catalogs → runtime loads locale (system-detected, user-overridable) → RTL locales mirror layout via logical properties → missing keys fall back to English (logged) → pseudo-localization test mode surfaces hardcoded strings.
**Technical behavior:** VERIFIED: all four competitors externalize catalogs; C-01 combines gettext (.po) and JSON.
**Interface / DX observed:** language switcher in settings; per-locale plural handling; catalogs separable from binary for contributors.
**Placement / entry point:** `i18n` module + design-system RTL primitives (F-005); catalogs in repo.
**Component hierarchy:** `I18nProvider → CatalogLoader → LocaleContext → RTLLayoutPrimitives → PluralFormatter`.
**User journey:** Arabic-speaking user installs → UI comes up in Arabic, fully mirrored → dates/numbers localized → switching to English flips back instantly.
**Technical architecture & integration:** logical CSS/layout properties everywhere (no left/right hardcoding); locale-aware sorting/formatting; catalog format public (gettext or JSON — our choice per stack).
**Acceptance criteria:**
- F-011-AC-1 (functional): Given locale=ar, Then all primary screens render in Arabic with mirrored RTL layout; locale=en renders LTR.
- F-011-AC-2 (UI/DX): Given settings, Then language switch applies instantly without restart; language list includes contributor-added languages.
- F-011-AC-3 (error handling): Given a missing key, Then English fallback shows and the gap is logged for maintainers (never a raw key or blank).
- F-011-AC-4 (performance): Given catalog load, Then switching locales is < 100 ms and adds no per-frame cost.
- F-011-AC-5 (security/privacy): catalogs contain no sensitive strings; no locale-based telemetry.
- F-011-AC-6 (accessibility): localized screen-reader labels for every locale shipped; pseudo-loc mode validates truncation/contrast.
- F-011-AC-7 (compatibility): Given mixed-direction content (Arabic UI + English URLs), Then bidirectional text renders correctly (URLs stay LTR).
- F-011-AC-8 (persistence): Given restart, Then locale choice persists.
- F-011-AC-9 (regression): RTL snapshot tests + pseudo-loc scan remain green.
**Required tests:** RTL snapshot suite, pseudo-localization scan (CI), plural/format unit tests.
**Risks:** translation quality at scale — start with 2 languages done right (ar/en), grow via contributors.
**Borrowed vs. independent:** approach observed; every string and catalog authored fresh.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-012 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-012 — Media discovery: page grabber + extension video sniffing
- Sources: C-01 Ezoo (grabber crate; extension video/HLS sniffing), C-02 MDM (gallery-dl helper + grabber), C-06 Prism (`prism-core` grabber + extension-side detection, quality plans in `prism-video`)
- Category: Media discovery
- Availability: Free
- Evidence level: VERIFIED (source code)
- Decision / Phase: PHASE 2: ENHANCEMENT
- Priority: P1 — Complexity: Medium
- Architectural impact: MODERATE_COUPLING
- Depends on: F-008, F-013 — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: detection heuristics are ours; site-specific extraction belongs to yt-dlp (Unlicense) via F-013; obey DRM refusal (F-043)

**What and why:** after plain downloads, "grab videos from pages" is the most-used modern-DM capability (all three implement it). Two mechanisms, one card: (a) extension sniffing of media requests; (b) page grabber that lists media for a pasted URL (with yt-dlp as discovery source via F-013, mirroring C-01's discovery-only integration).
**Workflow:** user opens popup/sniffer OR pastes a page URL → discovery lists media items (title, type, quality options where known) → user selects items/quality → items enqueue as downloads (direct media via F-001; site-extracted streams via F-013/F-014).
**Technical behavior:** VERIFIED: C-01's extension sniffs video/HLS traffic and delegates link discovery to yt-dlp while downloading via its own engine; C-06 builds quality plans per video. INFERRED: de-duplication of sniffed segments is required for clean lists.
**Interface / UX observed:** media list with checkboxes + quality selector; context-menu "grab media"; popup capture list (F-008).
**Placement / entry point:** extension popup/sniffer + app grabber dialog; results feed F-003.
**Component hierarchy:** `DiscoveryCoordinator → SnifferSource(F-008) → PageGrabberSource → YtDlpDiscovery(F-013) → MediaItem model → QueueEnqueuer`.
**User journey:** user pastes a video-page URL → grabber lists qualities (720p/1080p/audio-only) → user picks 1080p + audio → both enqueue → downloads complete and (optionally) mux (F-014/F-013).
**Technical architecture & integration:** discovery sources pluggable; media items carry metadata (title/quality/type); DRM-protected items are marked refused (policy, F-043); dedupe cache keyed by content identity.
**Acceptance criteria:**
- F-012-AC-1 (functional): Given a page URL with plain media files, Then grabber lists them with type/size and enqueues selected items correctly.
- F-012-AC-2 (UI/DX): Given discovery results, Then a checkbox list with quality options and a clear "add N items" affordance is shown (states: scanning/empty/error).
- F-012-AC-3 (error handling): Given a page that fails to load or blocks parsing, Then the grabber shows an actionable error and offers manual URL add.
- F-012-AC-4 (performance): Given a media-heavy page, Then discovery completes < 3 s typical and the UI streams results as found.
- F-012-AC-5 (security/privacy): Given discovery traffic, Then page fetching respects proxy settings and never sends data to third-party servers; DRM-protected items are refused with explanation (policy).
- F-012-AC-6 (accessibility): results list is fully keyboard/screen-reader operable.
- F-012-AC-7 (compatibility): given common sites without DRM, Then discovery works; behavior on blocked/DRM sites is an explicit refusal message (not a crash).
- F-012-AC-8 (persistence): discovery history optional (user setting, default off — privacy).
- F-012-AC-9 (regression): sniffer/dedupe unit suites remain green.
**Required tests:** sniffer unit suites (our heuristics), grabber integration tests vs local fixtures, dedupe tests, DRM-refusal policy tests.
**Risks:** site markup changes; YouTube-specific logic kept minimal and yt-dlp-driven (C-01 pattern) to avoid whack-a-mole.
**Borrowed vs. independent:** mechanism pattern observed (C-01 discovery-only + C-06 quality plans); heuristics and UI ours.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-013 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-013 — Managed external helpers: yt-dlp/ffmpeg lifecycle (pin, verify, update)
- Sources: C-01 Ezoo (embedded Python 3.13 + `yt-dlp.pyz`; ffmpeg built from pinned FFmpeg commit + LAME + OpenH264 with SHA verification; yt-dlp verified against published SHA2-256SUMS in CI), C-02 MDM (runtime-helper signature checks for yt-dlp/ffmpeg/gallery-dl), C-06 Prism (`prism-video` yt-dlp/ffmpeg management)
- Category: Managed helpers
- Availability: Free (yt-dlp Unlicense; ffmpeg LGPL-2.1+ — permissive flags only)
- Evidence level: VERIFIED (source code + CI)
- Decision / Phase: PHASE 2: ENHANCEMENT
- Priority: P1 — Complexity: Medium
- Architectural impact: MODERATE_COUPLING
- Depends on: F-006 — Conflicts with: none (D4 selects bundle vs on-demand)
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: yt-dlp = Unlicense (VERIFIED); ffmpeg = LGPL-2.1+ (avoid GPL-only build flags for proprietary per D1); OpenH264 patent note (§9.3); never bundle GPL-flagged builds into proprietary product

**What and why:** site extraction and stream muxing require external helpers; all three modern DMs converge on: pinned versions + published-checksum/signature verification + managed updates. Owning this lifecycle removes supply-chain risk (R4) and store-review friction.
**Workflow:** first need detected → helper downloaded from official source (or extracted from installer per D4) → SHA-256 against published sums + our signature check → version pinned per app release → update channel (F-017-style signed manifests for helpers) → subprocess invocations with clean argv/env, no shell interpolation.
**Technical behavior:** VERIFIED: C-01 pins an FFmpeg commit and builds LAME+OpenH264 into it; verifies yt-dlp against published SHA2-256SUMS; C-02 checks runtime-helper signatures; all invoke helpers as subprocesses.
**Interface / DX observed:** helper status visible in settings (version, source, verified date); manual "verify now" affordance.
**Placement / entry point:** `helpers` module; discovery use (F-012), mux use (F-014).
**Component hierarchy:** `HelperRegistry → Verifier(SHA-256 + signature) → Downloader/Unpacker → Runner(subprocess, timeouts) → VersionPin policy`.
**User journey:** user adds a video URL → helper missing → auto-fetch + verify with visible "verified" state → extraction works; later an update ships → helper updates silently with signature check.
**Technical architecture & integration:** storage under app data dir with user-private permissions; runner enforces timeouts + output limits; helpers never receive raw untrusted shell strings; update channel reuses F-017 signing infra.
**Acceptance criteria:**
- F-013-AC-1 (functional): Given helpers absent, Then they install (per D4 policy), verify, and video extraction + muxing work end-to-end.
- F-013-AC-2 (UI/DX): Given settings → helpers, Then version, source, and verification status are visible with a manual verify action.
- F-013-AC-3 (error handling): Given a checksum/signature mismatch, Then the helper is rejected and quarantined with a clear error — never executed.
- F-013-AC-4 (performance): Given helper startup cost, Then yt-dlp discovery stays within F-012 budgets; ffmpeg invocations stream progress rather than blocking.
- F-013-AC-5 (security/privacy): Given hostile input (URLs/filenames), Then subprocess argv is constructed safely (no shell), output bounded, helpers run with user privileges only; official sources only, checksum-verified.
- F-013-AC-6 (accessibility): helper status text localized (F-011).
- F-013-AC-7 (compatibility): given Windows/macOS/Linux, Then per-OS helper binaries resolve correctly.
- F-013-AC-8 (persistence): given restart, Then helper versions/paths persist; update resumes cleanly after interruption.
- F-013-AC-9 (regression): helper verification suite (good/bad/tampered fixtures) remains green.
**Required tests:** verification fixture tests, subprocess-safety tests, update-interruption tests, license-compliance checklist in CI (AP-1 guard).
**Risks:** upstream checksums format changes; codec patent policy (§9.3) — keep permissive flags; helper size on installers (D4).
**Borrowed vs. independent:** lifecycle pattern observed in all three; our registry, verification and update implementation are original.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-014 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-014 — HLS (.m3u8 + AES-128) & DASH download + merge (DRM refused)
- Sources: C-01 Ezoo (native HLS .m3u8 + AES-128 handling, refuses DRM; native DASH video+audio merge), C-06 Prism (HLS/DASH via ffmpeg remux + quality plans)
- Category: Core download operations (media)
- Availability: Free
- Evidence level: VERIFIED (source code)
- Decision / Phase: PHASE 2: ENHANCEMENT
- Priority: P1 — Complexity: High
- Architectural impact: MODERATE_COUPLING
- Depends on: F-001 (segmented engine), F-013 (ffmpeg) — Conflicts with: F-043 (DRM decryption — rejected, stays rejected)
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: HLS is public RFC 8216; DASH is public ISO/IEC 23009-1; AES-128 clear-key decryption is standard; DRM (Widevine/PlayReady/FairPlay) refusal is mandatory policy (§9.3)

**What and why:** modern video is delivered as HLS/DASH. C-01 proves a native, DRM-refusing implementation is viable; C-06 shows the ffmpeg-remux fallback. We implement native playlist handling on our engine, with ffmpeg for muxing — and an explicit DRM refusal gate (both legal safety and consistent UX).
**Workflow:** HLS URL → fetch + parse master/media playlists (RFC 8216) → select variant per user quality choice → download segments (F-001, parallel) → AES-128 clear-key segments decrypted with keys fetched from playlist-declared key URIs → assemble → ffmpeg remux to MP4 (via F-013) → verify. DASH: fetch MPD → select representations → download → merge video+audio tracks.
**Technical behavior:** VERIFIED: C-01 handles AES-128 HLS natively and refuses DRM explicitly; C-01 merges DASH video+audio; C-06 remuxes via ffmpeg. INFERRED: live/LL-HLS playlists are out of scope for v1 (VOD focus).
**Interface / UX observed:** quality selector in discovery (F-012); progress per track; explicit "DRM-protected — cannot download" message.
**Placement / entry point:** `hls`/`dash` modules in engine; invoked from F-012 media items or direct URL add with `.m3u8`/`.mpd` detection.
**Component hierarchy:** `PlaylistParser(HLS/DASH) → VariantSelector → SegmentDownloader(F-001) → KeyResolver(AES-128 clear-key) → Assembler → Muxer(F-013 ffmpeg)`.
**User journey:** user adds an HLS VOD URL → quality list appears → picks 1080p → segments download in parallel with progress → muxed MP4 lands with checksum.
**Technical architecture & integration:** segment downloads reuse F-001 workers and F-004 limiter; keys cached per-download only; failures map to per-segment retry (F-002 checkpointing adapted to segment lists).
**Acceptance criteria:**
- F-014-AC-1 (functional): Given a clear-key AES-128 HLS VOD, Then download + decrypt + mux produce a playable MP4 (playback-verified).
- F-014-AC-2 (UI/DX): Given multi-variant playlist, Then quality selection UI shows variants; progress reflects track-level completion.
- F-014-AC-3 (error handling): Given a DRM-protected stream (Widevine/PlayReady/FairPlay signals), Then the download is refused with a clear explanation before any segment fetch; corrupted/missing segments retry per policy.
- F-014-AC-4 (performance): Given a 1-hour VOD, Then segment pipeline sustains F-001 throughput class and memory stays bounded (streamed assembly).
- F-014-AC-5 (security/privacy): Given key URIs, Then keys are fetched only over the connection policy configured, cached per-download, never logged; refusal messages never expose protected-content internals.
- F-014-AC-6 (accessibility): quality/refusal messages localized and screen-reader labeled.
- F-014-AC-7 (compatibility): given HLS v3–v7 features in common VODs (EXT-X-KEY, BYTERANGE, disjoint playlists) and basic DASH MPDs, Then parsing succeeds; unsupported features fail with explicit messages.
- F-014-AC-8 (persistence): given interruption mid-playlist, Then segment state persists and resume completes (F-002 adapted).
- F-014-AC-9 (regression): playlist-parser fixture suite + DRM-refusal tests remain green.
**Required tests:** parser fixture suite (real-world playlist samples), decrypt integration, mux integration (playback check), refusal policy tests.
**Risks:** playlist feature sprawl (scope to VOD + common tags); key-server auth edge cases → per-site config later.
**Borrowed vs. independent:** capability + DRM-refusal stance observed (C-01); parser, scheduler, and pipeline ours; muxing delegated to ffmpeg (LGPL) via F-013.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-015 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-015 — Post-download checksum verification
- Sources: C-02 MDM (checksum verify in engine), C-06 Prism (SHA-256 verification in HF downloads; verified-helper pattern), C-01 Ezoo (SHA-256 checks for bundled helpers; SHA256SUMS.txt release artifacts)
- Category: Reliability/trust
- Availability: Free
- Evidence level: VERIFIED (source code)
- Decision / Phase: PHASE 2: ENHANCEMENT
- Priority: P1 — Complexity: Low
- Architectural impact: SELF_CONTAINED
- Depends on: F-001 — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: none (standard hashing)

**What and why:** verification turns "downloaded" into "verified downloaded" — catches corruption and mirror tampering; required infrastructure for F-013/F-027. Sources publish checksums; users paste them; app verifies automatically.
**Workflow:** expected hash provided (user paste, sidecar `.sha256`, or URL metadata) → on completion, streaming hash computed → match → status "verified"; mismatch → status "failed verification" with keep/quarantine choice.
**Technical behavior:** VERIFIED: all three sources verify SHA-256 in their own contexts. INFERRED: streaming (non-buffering) computation keeps memory flat for huge files.
**Interface / DX observed:** status badge on item; sidecar auto-detection; paste field in add dialog.
**Placement / entry point:** checksum service; wired into completion hook (F-003).
**Component hierarchy:** `ChecksumService → HashProvider(SHA-256 [+BLAKE3 future]) → SidecarDetector → VerificationReport`.
**User journey:** user adds URL + expected SHA-256 → download completes → green "verified" badge; without expected hash, hash is computed and shown for manual comparison.
**Technical architecture & integration:** streaming hash during final segment flush (avoid second pass where possible); results persisted in F-010.
**Acceptance criteria:**
- F-015-AC-1 (functional): Given an expected SHA-256 matching the file, Then status is "verified"; given a mismatching hash, Then status is "failed verification" with quarantine option.
- F-015-AC-2 (UI/DX): Given add dialog, Then an optional checksum field with format hints exists; item rows show verification badge.
- F-015-AC-3 (error handling): Given unreadable file region (disk error), Then verification reports an IO error distinctly from mismatch.
- F-015-AC-4 (performance): Given a 10 GB file, Then hashing adds < 5% wall-clock overhead on reference hardware (streamed, possibly overlapped with final writes).
- F-015-AC-5 (security/privacy): computed hashes logged only at DEBUG without URLs; no hash data leaves the device.
- F-015-AC-6 (accessibility): verification status conveyed by text + icon (not color alone).
- F-015-AC-7 (compatibility): given `.sha256`/`SHA256SUMS` sidecar formats, Then parsing works; multiple algorithms (SHA-1/MD5 where published) supported read-only.
- F-015-AC-8 (persistence): verification results persist with the item.
- F-015-AC-9 (regression): hash fixture corpus tests remain green.
**Required tests:** known-vector hash tests, sidecar parsing tests, streaming-performance test.
**Risks:** none material; algorithm additions later.
**Borrowed vs. independent:** standard practice; implementation ours.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-016 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-016 — Clipboard monitoring & link capture
- Sources: C-01 Ezoo (clipboard monitor in app crate), C-06 Prism (clipboard module in `prism-core`)
- Category: Automation
- Availability: Free
- Evidence level: VERIFIED (source code)
- Decision / Phase: PHASE 2: ENHANCEMENT
- Priority: P1 — Complexity: Low
- Architectural impact: SELF_CONTAINED
- Depends on: F-005 — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: none; privacy note: clipboard reading is sensitive — user-visible toggle + clear indicator required

**What and why:** removes copy-paste friction: copy a URL anywhere → the app offers to download it. Both modern DMs ship it; privacy-sensitive handling (explicit toggle, never silent history) is our differentiator vs sloppy implementations.
**Workflow:** monitor toggled on (default ON with indicator, user can disable) → clipboard change detected → URL patterns matched (http/https/m3u8/mpd/magnet later) → non-intrusive toast/quick-add prompt → user confirms (or auto-add per setting) → enqueue.
**Technical behavior:** VERIFIED: both C-01 and C-06 implement clipboard watchers. INFERRED: de-bounce and self-change detection (ignore app's own writes) are required for sanity.
**Interface / DX observed:** toast prompt with item preview + "add"/"ignore"; settings: enable/disable, auto-add mode, pattern scope.
**Placement / entry point:** monitor service in app layer; prompts via F-005 notifications.
**Component hierarchy:** `ClipboardWatcher → UrlExtractor → SelfWriteFilter → PromptPolicy → QueueEnqueuer`.
**User journey:** user copies a link in the browser → toast appears bottom-corner → click adds to queue (default category) → link never leaves the device.
**Technical architecture & integration:** OS clipboard APIs (public); poll/event per OS; integration with F-003; settings persisted.
**Acceptance criteria:**
- F-016-AC-1 (functional): Given monitor on and a URL copied, Then a prompt appears once and adds the item on confirm.
- F-016-AC-2 (UI/DX): Given prompt, Then it is non-modal, shows URL + target category, with add/ignore actions; a tray/menu indicator shows monitor state.
- F-016-AC-3 (error handling): Given huge/garbage clipboard content, Then matching is bounded (size cap) and no crash/spam prompts occur.
- F-016-AC-4 (performance): Given monitoring, Then polling/event cost is negligible; battery-friendly (no tight loops).
- F-016-AC-5 (security/privacy): Given clipboard content, Then nothing is stored or logged beyond the confirmed add; monitor state visible; disable is instant and respected.
- F-016-AC-6 (accessibility): toast is announced to screen readers; keyboard operable.
- F-016-AC-7 (compatibility): given Wayland/X11/Windows/macOS clipboard quirks, Then behavior is correct per platform (best-effort documented where OS limits events).
- F-016-AC-8 (persistence): monitor settings persist; ignored-URL memory (session-scoped) avoids re-prompting.
- F-016-AC-9 (regression): pattern-matcher suite remains green.
**Required tests:** pattern unit tests, self-write filter tests, platform clipboard integration smoke.
**Risks:** OS clipboard API differences (Wayland restrictions) — degrade gracefully.
**Borrowed vs. independent:** capability observed; privacy-hardened prompt policy is our improvement.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-017 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-017 — Signed self-update channel (Ed25519 manifest + SHA-256)
- Sources: C-01 Ezoo (Ed25519-signed `version.json`; public key baked into binary; SHA-256 check; CI publishes `SHA256SUMS.txt`), C-04 qBittorrent (PGP-signed releases as practice benchmark), C-06/C-02 (SHA-pinned release CI)
- Category: Trust/ops
- Availability: Free (ed25519-dalek/minisign are MIT/Apache)
- Evidence level: VERIFIED (C-01 source + CI)
- Decision / Phase: PHASE 2: ENHANCEMENT
- Priority: P1 — Complexity: Medium
- Architectural impact: SELF_CONTAINED
- Depends on: — — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: signing libraries public; C-01's keys/manifest schema proprietary → OUR OWN keypair, OUR OWN manifest schema; anti-AP-8: artifacts never committed to source tree

**What and why:** protects the product's own supply chain; users get updates that cannot be tampered with. Best observed pattern: signed manifest + baked-in public key + hash check; we add explicit "update available / verified / applied" states.
**Workflow:** periodic/manual update check (user-consented network call) → fetch signed manifest → verify signature with baked-in public key → compare versions → download package → verify SHA-256 → apply (restart flow) → changelog shown.
**Technical behavior:** VERIFIED: C-01 signs `version.json` with Ed25519 and bakes the public key into the binary; CI publishes per-release SHA256SUMS.
**Interface / DX observed:** settings → "check for updates"; states: up-to-date / available (changelog) / downloading / verified / ready-to-apply / failed.
**Placement / entry point:** updater module; settings UI; optional tray badge.
**Component hierarchy:** `UpdateChecker → ManifestVerifier(Ed25519) → PackageDownloader(F-001) → HashVerifier → Applier(restart)`.
**User journey:** user opens settings → "update available 1.1.0" with changelog → downloads, verified → one-click apply with restart.
**Technical architecture & integration:** manifest schema ours (version, urls, sha256, sig, min-version); update channel per-OS; integrates F-013 for helper updates; key rotation policy documented (dual-key grace).
**Acceptance criteria:**
- F-017-AC-1 (functional): Given a new signed release, Then the app detects, downloads, verifies, and applies it end-to-end.
- F-017-AC-2 (UI/DX): Given settings, Then update states are explicit with changelog and a manual check button; no forced restarts without consent.
- F-017-AC-3 (error handling): Given bad signature/failed hash/unreachable channel, Then update aborts safely with clear error; current version keeps running; retry with backoff.
- F-017-AC-4 (performance): check + download run in background without impacting active downloads (F-004 limits apply).
- F-017-AC-5 (security/privacy): signatures mandatory (unsigned manifests rejected); verification in constant time; update telemetry none (F-045); channel URLs pinned (HTTPS + optional pinning).
- F-017-AC-6 (accessibility): update states localized + announced.
- F-017-AC-7 (compatibility): per-OS apply flows (installer replace / app-dir swap); works behind proxies (F-024 later).
- F-017-AC-8 (persistence): pending-update state survives restart; resume of partial update package (F-002).
- F-017-AC-9 (regression): signature/good/bad fixture tests remain green.
**Required tests:** manifest verification fixtures, end-to-end update against a local test channel, key-rotation test.
**Risks:** key custody (documented operational runbook); rollback safety (keep previous version until new one boots once).
**Borrowed vs. independent:** pattern observed (C-01); schema, keys, and implementation ours.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-018 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-018 — Organization: categories, tags, per-category save paths
- Sources: C-04 qBittorrent (categories with subcategories, per-category save paths, Auto-TMM rules; tags; filter panels — VERIFIED in `src/base/bittorrent` + GUI), modern DMs: queues only (C-02/C-06 ~)
- Category: Organization
- Availability: Free
- Evidence level: VERIFIED (capability in C-04; absence in C-01/C-02/C-06)
- Decision / Phase: PHASE 2: ENHANCEMENT
- Priority: P1 — Complexity: Medium
- Architectural impact: MODERATE_COUPLING
- Depends on: F-010, F-005 — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: concepts generic; C-04 schema/code GPL → our own data model and naming

**What and why:** THE cross-species differentiator (§2 insight 1): qBittorrent-grade organization that no modern HTTP DM has. Categories auto-route save paths; tags enable cross-cutting filtering; both scale library-style download collections.
**Workflow:** user creates categories (with optional save path + default settings) → items assigned at add-time (auto by rule/default) or later → tags applied freely (many per item) → list filtered by category/tag/search → moving between categories can relocate save path (policy: ask).
**Technical behavior:** VERIFIED: C-04 supports subcategories, per-category save paths, auto-TMM (auto path management) with change policies. INFERRED: auto-routing rules must be predictable and visible at add-time.
**Interface / UX observed:** sidebar category tree + tag chips; filter bar; per-item category/tag editor; add-dialog defaults per category.
**Placement / entry point:** sidebar + item editor in F-005; API verbs (list/create/assign).
**Component hierarchy:** `CategoryTree (with subcategories) → TagStore → AutoRouteRules → ItemAssignment → FilterBar`.
**User journey:** user creates "Work" category saving to `D:\Work` → adds items → they land there automatically → tags "invoice"/"urgent" applied → filtered views saved as smart lists (our improvement).
**Technical architecture & integration:** schema in F-010 (categories, tags, assignments); save-path rules integrated with F-003 admission; migrations versioned.
**Acceptance criteria:**
- F-018-AC-1 (functional): Given categories/tags created, Then assignment, filtering, and per-category save-path routing all work; subcategories nest correctly.
- F-018-AC-2 (UI/DX): Given sidebar, Then drag/drop AND keyboard flows for assignment exist; add-dialog shows effective save path before confirm.
- F-018-AC-3 (error handling): Given category deletion with assigned items, Then policy asks (keep files, unassign, or move) — never silent data relocation.
- F-018-AC-4 (performance): Given 10k items + 100 tags, Then filtering is < 50 ms (indexed).
- F-018-AC-5 (security/privacy): save paths constrained to user-approved roots (path-traversal guard); category rules cannot write outside policy.
- F-018-AC-6 (accessibility): tree/chips keyboard-operable; focus visible.
- F-018-AC-7 (compatibility): paths with unicode/long names handled; network drives supported with degraded guarantees documented.
- F-018-AC-8 (persistence): category/tag/assignment changes persist transactionally; upgrade migrates.
- F-018-AC-9 (regression): routing-rule tests + filter tests remain green.
**Required tests:** routing unit tests, filter performance tests, deletion-policy tests, migration tests.
**Risks:** scope creep toward full library management — keep v1 lean (categories+tags+paths only).
**Borrowed vs. independent:** capability set observed (C-04); data model, naming, and UI ours.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-019 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-019 — Supply-chain hardening: SHA-pinned CI, audit, fuzz/proof targets
- Sources: C-01 Ezoo (SHA-pinned GitHub Actions; cargo-audit; yt-dlp verified against published SHA2-256SUMS; engine test suite), C-02 MDM (`unsafe_code = deny`; fat LTO; OSS-Fuzz; CodeQL; Scorecard; supply-chain CI), C-06 Prism (3-OS CI matrix; clippy `-D warnings`; Kani weekly formal verification; cargo-fuzz targets; actions pinned by SHA)
- Category: Engineering process
- Availability: Free (all tooling open source)
- Evidence level: VERIFIED (CI configs + code)
- Decision / Phase: PHASE 2: ENHANCEMENT
- Priority: P1 — Complexity: Medium
- Architectural impact: SELF_CONTAINED (tooling only)
- Depends on: — — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: all tooling permissive; our CI configs ours

**What and why:** institutionalizes the trust posture (§2 insight 2): every third-party action pinned, dependencies audited, memory-unsafe surface minimized, attack surface fuzzed, core invariants formally proven — the combination none of the competitors fully assembles (C-02 has supply-chain CI, C-06 has Kani; nobody has both plus least-privilege product defaults).
**Workflow:** CI runs on every push: build (3 OS), clippy `-D warnings`, cargo-audit/deny (advisories + license check), unit/integration suites, extension Node suites; nightly: fuzz targets (segment table, parsers) + Kani proofs (segment math invariants); release gate: signed artifacts + SHA256SUMS (anti-AP-8).
**Technical behavior:** VERIFIED: all cited mechanisms exist in the sources' CI.
**Interface / DX observed:** green-badge discipline; release checklist automation.
**Placement / entry point:** `.github/workflows/*` + `fuzz/` + `proofs/` (names ours); runs in CI only.
**Component hierarchy:** `BuildPipeline → LintGate → AuditGate(deny: advisories+licenses) → TestMatrix(3 OS) → NightlyFuzz+Proofs → ReleaseGate(sign+checksums)`.
**User journey:** invisible to end users; visible to contributors via CI status and to auditors via reproducible evidence.
**Technical architecture & integration:** pins every action by commit SHA; `unsafe_code = deny` (exempt only OS-FFI module with review note); SBOM generated per release (F-020 interplay).
**Acceptance criteria:**
- F-019-AC-1 (functional): Given a push, Then the full pipeline runs and blocks merges on any gate failure.
- F-019-AC-2 (UI/DX): CI annotations are actionable (exact failing gate + fix hint).
- F-019-AC-3 (error handling): advisory hit on a dependency → build fails with the advisory link and upgrade suggestion (fail closed, no silent waivers).
- F-019-AC-4 (performance): PR pipeline < 15 min class; nightly jobs isolated.
- F-019-AC-5 (security/privacy): all third-party actions SHA-pinned; secrets only via CI secret store; no artifact commits to source (anti-AP-8).
- F-019-AC-6 (accessibility): n/a (tooling) — docs are clear and runnable.
- F-019-AC-7 (compatibility): matrix covers Windows/macOS/Linux.
- F-019-AC-8 (persistence): fuzz/proof artifacts (crashes, counterexamples) persisted as run artifacts with reproduction steps.
- F-019-AC-9 (regression): the pipeline itself is tested on a schedule (self-check workflow).
**Required tests:** the gates ARE the tests; add a pipeline self-test.
**Risks:** Kani scope (runtime cost) — prove invariants, not the world; advisory noise → deny-list policy documented.
**Borrowed vs. independent:** toolset and gates adapted from observed practices; our pipeline and policy ours.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-020 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-020 — Packaging matrix: installers + portable (per-OS)
- Sources: C-02/C-03 MDM (installer/portable/DMG/AppImage/deb/rpm download matrix — VERIFIED on site + repo), C-06 Prism (packaging for win/mac/linux + portable build script), C-01 Ezoo (Inno Setup per-user installer; legacy Win7/8.1 32-bit build path)
- Category: Delivery
- Availability: Free
- Evidence level: VERIFIED (repos + site)
- Decision / Phase: PHASE 2: ENHANCEMENT
- Priority: P1 — Complexity: Medium
- Architectural impact: SELF_CONTAINED
- Depends on: F-019 (release gate) — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: per-user install policy (no admin required) observed in C-01; code-signing certificates are ours; anti-AP-10: canonical checksums published

**What and why:** users install from a store-like matrix: per-OS installers + portable builds, signed and checksum-published. Per-user default install (no UAC) lowers adoption friction (C-01 pattern).
**Workflow:** release CI builds artifacts per OS (installer + portable) → signs (certs from CI secrets — anti-AP-8) → generates SHA256SUMS → publishes to canonical download page with checksums visible (anti-AP-10) → update channel (F-017) consumes the same artifacts.
**Technical behavior:** VERIFIED: C-02/C-03 publish a full matrix; C-01 uses per-user Inno Setup and publishes SHA256SUMS.txt; C-06 ships portable scripts.
**Interface / DX observed:** download page with per-artifact checksums and signature info; "which file do I need?" helper table.
**Placement / entry point:** `packaging/` + release workflows; website later.
**Component hierarchy:** `ReleaseBuilder → Signer → ChecksumPublisher → DistributionPage data`.
**User journey:** user downloads the right installer → installs without admin → app runs; power users grab portable zip; both verify against published checksums.
**Technical architecture & integration:** artifact names versioned; F-013 helper bundling policy (D4) affects size; uninstaller removes F-007 manifests (cleanliness).
**Acceptance criteria:**
- F-020-AC-1 (functional): Given a release tag, Then all matrix artifacts build, sign, checksum, and publish successfully.
- F-020-AC-2 (UI/DX): Given the download page data, Then every artifact shows version, checksum, and signature status; a "which file" table exists.
- F-020-AC-3 (error handling): failed sign/checksum → release aborted (never published unsigned); explicit CI error.
- F-020-AC-4 (performance): release pipeline bounded; artifacts size-optimized (strip/LTO — C-02 pattern).
- F-020-AC-5 (security/privacy): secrets only in CI; per-user install default; uninstall clean (registry/manifests/files).
- F-020-AC-6 (accessibility): download page text accessible (contrast/labels).
- F-020-AC-7 (compatibility): Windows 10+/macOS 13+/major Linux (deb/rpm/AppImage) covered; Win7 legacy = F-037 separate.
- F-020-AC-8 (persistence): installs survive reboot; upgrades preserve user data (F-010).
- F-020-AC-9 (regression): install/uninstall smoke tests per OS in release CI.
**Required tests:** packaging smoke per OS, upgrade-preserves-data test, uninstall-clean test.
**Risks:** code-signing cert cost/logistics (D-adjacent decision); antivirus false positives on unsigned helpers (mitigate: signing + documented workarounds).
**Borrowed vs. independent:** matrix concept observed; our pipelines/scripts ours.

<!-- Project: STANDALONE | Context: STANDALONE | Feature: F-021 | Card revision: r1 | Tier: FULL | Research date: 2026-11-30 -->
### F-021 — System tray & background operation
- Sources: C-01 Ezoo (tray module + background operation), C-02 MDM (tray), C-04 qBittorrent (tray + auto-shutdown actions), C-06 Prism (tray + mini window)
- Category: UX/platform
- Availability: Free
- Evidence level: VERIFIED (source code)
- Decision / Phase: PHASE 2: ENHANCEMENT
- Priority: P1 — Complexity: Low
- Architectural impact: MODERATE_COUPLING
- Depends on: F-005 — Conflicts with: none
- Project status: UNKNOWN — Next AI must compare
- License / legal flag: OS tray APIs public; icon artwork ours

**What and why:** daily-driver DMs live in the tray: close-to-tray, quick actions, progress at a glance, completion notifications, and optional auto-shutdown (C-04). C-06 adds a mini window — adopt as an optional quick-glance surface.
**Workflow:** user closes window → app minimizes to tray (setting) → tray menu (show, pause-all, resume-all, speed profile toggle, exit) → tooltip/badge shows active count → completion notification → optional shutdown-on-completion (explicit opt-in).
**Technical behavior:** VERIFIED: tray + notifications present in all four; C-04 offers auto-shutdown on completion.
**Interface / DX observed:** tray menu with core actions; notification on completion/failure; badge/tooltip.
**Placement / entry point:** platform integration module; settings in F-005.
**Component hierarchy:** `TrayController → MenuModel → NotificationCenter → ShutdownHook(F-003 completion) → MiniWindow(optional)`.
**User journey:** user closes the window → downloads continue → tray tooltip shows "3 active, 42 MB/s" → on completion a notification appears; user reopens from tray.
**Technical architecture & integration:** OS tray/notification APIs; settings persisted; interplay with OS power management (avoid sleep while downloading — documented policy).
**Acceptance criteria:**
- F-021-AC-1 (functional): Given close-to-tray enabled, Then closing the window keeps downloads running; tray menu actions all work.
- F-021-AC-2 (UI/DX): tray icon states (idle/active/paused/error) visually distinct; menu localized (F-011).
- F-021-AC-3 (error handling): given tray unavailable (Wayland edge), Then app degrades to window-only mode with a documented note (no crash).
- F-021-AC-4 (performance): tray updates are event-driven (no polling loops); negligible idle CPU.
- F-021-AC-5 (security/privacy): notifications never include sensitive URL content by default (titles only, configurable).
- F-021-AC-6 (accessibility): tray actions have accessible alternatives in the main window; notifications respect OS accessibility.
- F-021-AC-7 (compatibility): Windows/macOS/Linux tray quirks handled; notification permission flows respected (macOS).
- F-021-AC-8 (persistence): tray/close-mode settings persist.
- F-021-AC-9 (regression): tray smoke tests remain green.
**Required tests:** per-OS tray/notification smoke; shutdown-hook policy tests.
**Risks:** Linux tray API fragmentation — graceful degradation documented.
**Borrowed vs. independent:** capability observed; icons/text ours; auto-shutdown requires explicit opt-in (our safety stance).

### 14.2 Compact Summary Cards (`P2 later` / `P3` / `P4` / `REJECT` — expandable on demand via `expand: F-xxx`)

<!-- Feature: F-022 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-022 — RSS feeds & auto-download rules (+ smart episode filter) [COMPACT]
- Sources: C-04 qBittorrent (`src/base/rss`: feeds/folders, auto-downloader rules with regex, import/export, Smart Episode Filter) | Evidence: VERIFIED | Priority: P2 | Decision: PHASE 2: ENHANCEMENT (differentiator) | Depends on: F-003, F-010, F-018
- Summary & Value: automated downloading from feeds with rule-based matching and episode-number awareness — the strongest automation capability in the market and completely absent from every modern HTTP DM. Build with our own rules engine and our own episode-matching algorithm (C-04's implementation is GPL — behavior spec only).
- License / Security Note: RSS/Atom formats public; feed fetching respects F-024 proxy settings; no feed-content telemetry.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-022`).

<!-- Feature: F-023 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-023 — Torrent engine integration (librqbit) [COMPACT]
- Sources: C-01, C-02, C-06 (all embed librqbit; C-02 maintains a patched fork) | Evidence: VERIFIED | Priority: P2 | Decision: PHASE 2: ENHANCEMENT | Depends on: F-010, F-003
- Summary & Value: adds BitTorrent to the product using librqbit — **verified Apache-2.0** (LICENSE read 2026-11-30), safe for any product license. Fastest legal route to a mature torrent stack; alternative: libtorrent (BSD-3-style) via FFI. Queue/limiter/state-store integration shared with the HTTP engine.
- License / Security Note: never take C-02's fork or patches (inherit GPL-3.0+); upstream librqbit is clean Apache-2.0.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-023`).

<!-- Feature: F-024 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-024 — Proxy (HTTP/SOCKS4/5 + auth), custom DNS, interface binding [COMPACT]
- Sources: C-02 MDM (hickory custom DNS, NIC binding), C-04 qBittorrent (SOCKS4/5/HTTP + auth, interface binding) | Evidence: VERIFIED | Priority: P2 | Decision: PHASE 2: ENHANCEMENT | Depends on: F-001
- Summary & Value: network-level control for restrictive/censored environments and multi-homed machines. Proxy passwords stored via F-009 only.
- License / Security Note: crates permissive (verify per dependency); no DNS leakage when proxy active.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-024`).

<!-- Feature: F-025 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-025 — WebUI + REST API (remote control) [COMPACT]
- Sources: C-04 qBittorrent (WebUI + WebAPI v2: 133 actions / 11 controllers) | Evidence: VERIFIED | Priority: P2 | Decision: RESEARCH FURTHER | Depends on: F-006
- Summary & Value: browser-based remote control over the local API surface. High value for home-server users; RESEARCH FURTHER because it needs its own security review (HTTPS option, auth hardening) and must avoid C-04's field anti-patterns (first-load races #25428/#25406 — design sync-ordering explicitly).
- License / Security Note: our own API design (F-042 rejected); WebUI assets ours; HTTPS optional with cert management.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-025`).

<!-- Feature: F-026 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-026 — MCP server for AI assistants + agent docs page [COMPACT]
- Sources: C-02 MDM (`mcp` crate; site `/agents.html`) | Evidence: VERIFIED | Priority: P2 | Decision: RESEARCH FURTHER (differentiator) | Depends on: F-006
- Summary & Value: exposes the product's capabilities to AI assistants over the open MCP protocol (spec + SDKs MIT) and publishes an agent-facing docs page — an early, near-empty competitive lane.
- License / Security Note: protocol open; tool surface + naming ours; local-only access via F-006 auth; no cloud relay.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-026`).

<!-- Feature: F-027 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-027 — Hugging Face AI-model downloader (GGUF, SHA-256, gated repos) [COMPACT]
- Sources: C-06 Prism (HF Hub client: GGUF selection, SHA-256 verified, gated/mirror support) | Evidence: VERIFIED | Priority: P2 | Decision: RESEARCH FURTHER (differentiator) | Depends on: F-001, F-015
- Summary & Value: first-class downloads for the AI era: browse model repos, pick GGUF quantization, verify SHA-256, handle gated-repo tokens — a novel lane (only Prism has it).
- License / Security Note: HF Hub API public; tokens via F-009; model licenses are the user's responsibility (display license metadata where the API provides it).
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-027`).

<!-- Feature: F-028 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-028 — Statistics, speed graphs & execution log [COMPACT]
- Sources: C-04 qBittorrent (statistics dialog, speed graphs, execution log; v5.4 adds latency metrics) | Evidence: VERIFIED | Priority: P2 | Decision: PHASE 2: ENHANCEMENT | Depends on: F-001, F-005
- Summary & Value: at-a-glance health: historical throughput graphs, per-item statistics, searchable execution log for support/diagnosis. All data stays local (F-045 policy).
- License / Security Note: log redaction rules (no credentials/URLs at INFO).
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-028`).

<!-- Feature: F-029 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-029 — Mirrors & HTTP auth schemes (Digest/NTLM) [COMPACT]
- Sources: C-06 Prism (mirrors, Digest/NTLM auth) | Evidence: VERIFIED | Priority: P2 | Decision: PHASE 2: ENHANCEMENT | Depends on: F-001, F-009
- Summary & Value: multi-source downloads (failover + bandwidth aggregation) and enterprise-grade auth schemes; credentials handled by F-009.
- License / Security Note: NTLM security caveats documented; auth only over policy-approved connections.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-029`).

<!-- Feature: F-030 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-030 — FTP/FTPS support [COMPACT]
- Sources: C-01 Ezoo (FTP crate module), C-02 MDM (FTP/FTPS) | Evidence: VERIFIED | Priority: P2 | Decision: OPTIONAL | Depends on: F-001, F-003
- Summary & Value: legacy-but-real protocol still used for archives/backups; slots into the same queue/engine with its own connector.
- License / Security Note: prefer FTPS; plain FTP documented as unencrypted.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-030`).

<!-- Feature: F-031 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-031 — Watched folders (auto-add) [COMPACT]
- Sources: C-04 qBittorrent (watched folders with save-path/category options) | Evidence: VERIFIED | Priority: P2 | Decision: PHASE 2: ENHANCEMENT | Depends on: F-003
- Summary & Value: drop a `.txt` link list / `.m3u8` / later `.torrent` into a watched folder and items auto-add with preset rules — pairs with F-022/F-018 automation.
- License / Security Note: folder access user-approved; no secrets in watch rules.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-031`).

<!-- Feature: F-032 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-032 — CLI interface [COMPACT]
- Sources: C-02 MDM (`cli` crate), C-04 qBittorrent (`qbittorrent-nox` headless) | Evidence: VERIFIED | Priority: P3 | Decision: OPTIONAL | Depends on: F-006
- Summary & Value: scriptable/SSH/server parity with GUI via the secured local API; headless mode possibility later.
- License / Security Note: same auth as F-006; no plaintext tokens in shell history patterns (token file or prompt).
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-032`).

<!-- Feature: F-033 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-033 — Debrid services integration [COMPACT]
- Sources: C-02 MDM (`debrid` crate) | Evidence: VERIFIED | Priority: P3 | Decision: OPTIONAL | Depends on: F-001, F-009
- Summary & Value: resolve premium cached links (AllDebrid/Real-Debrid/Premiumize/TorBox class) into direct downloads — a paid third-party lane (unique to MDM today).
- License / Security Note: official public APIs + their ToS; user-supplied keys via F-009; provider trademarks referenced for compatibility only.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-033`).

<!-- Feature: F-034 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-034 — Archive extraction post-download [COMPACT]
- Sources: C-02 MDM (`extract` crate) | Evidence: VERIFIED | Priority: P3 | Decision: OPTIONAL | Depends on: F-001
- Summary & Value: auto-extract zip/7z after verified download (F-015 gate) — completion-pipeline convenience.
- License / Security Note: extraction libs permissive (verify); path-traversal (zip-slip) guards mandatory.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-034`).

<!-- Feature: F-035 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-035 — Antivirus scan hook on completion [COMPACT]
- Sources: C-06 Prism (antivirus hook in `prism-core`) | Evidence: VERIFIED | Priority: P3 | Decision: OPTIONAL | Depends on: F-001
- Summary & Value: trigger an AV scan (OS Defender API / user-configured command) on completed downloads — trust posture for cautious users.
- License / Security Note: OS public APIs; never auto-delete on heuristic results (user decides).
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-035`).

<!-- Feature: F-036 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-036 — Remote-control companion connectivity [COMPACT]
- Sources: C-02 MDM (`remote` crate) | Evidence: VERIFIED | Priority: P3 | Decision: OPTIONAL | Depends on: F-006
- Summary & Value: companion connectivity (mobile/desktop remote) beyond the WebUI lane — pairing + transport protocol of our own.
- License / Security Note: e2e auth mandatory; never expose F-006 beyond loopback without explicit, consented, encrypted tunnel.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-036`).

<!-- Feature: F-037 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-037 — Windows 7/8.1 32-bit legacy support [COMPACT]
- Sources: C-01 Ezoo (`i686-win7-windows-gnu` custom-std build; Win7 thunks in app crate) + **public sources verified r2**: official rustc book `platform-support/win7-windows-gnu.html` (target supports core/alloc/std via `build-std`), Rust blog "Demoting i686 Windows targets to std-only" (2026-10-02), rust-lang/rust#129053 (win7-windows-msvc target discussion) | Evidence: VERIFIED (technique + public docs) | Priority: P3 | Decision: OPTIONAL | Depends on: F-020
- Summary & Value: a genuine niche no other modern DM serves (C-01 alone); technique is publicly documented in official Rust platform-support docs (Tier 3 target + `build-std`), own build scripts. High maintenance cost — keep strictly optional and last.
- License / Security Note: cite the official rustc platform-support page + Rust blog as sources; no Ezoo build scripts copied.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-037`).

<!-- Feature: F-038 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-038 — Reproducible performance benchmark harness [COMPACT]
- Sources: C-03 MDM site ("5.4× faster than IDM" — `UNVERIFIED (marketing)`, methodology claimed reproducible) | Evidence: VERIFIED (need exists); claim unverified | Priority: P3 | Decision: OPTIONAL | Depends on: F-001
- Summary & Value: answer marketing with evidence: an open loopback benchmark harness + published methodology for our own claims (anti-AP-4).
- License / Security Note: our harness ours; benchmark numbers labeled with hardware/methodology.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-038`).

<!-- Feature: F-039 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-039 — Search engine plugin system [COMPACT]
- Sources: C-04 qBittorrent (nova3 Python plugins → new vendored Lua engine + examples) | Evidence: VERIFIED | Priority: P3 | Decision: OPTIONAL | Depends on: F-005
- Summary & Value: in-app search across tracker/index sources via third-party plugins. Requires our own plugin contract (manifest, sandbox, API verbs) — significant design work; C-04's implementation is GPL and its Lua namespace API must not be copied.
- License / Security Note: plugin sandboxing (no direct FS/network without grants); third-party plugins are user-installed code — quarantine + reviews.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-039`).

<!-- Feature: F-040 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-040 — Torrent power features (creation, super-seeding, sequential, per-file priority, share limits) [COMPACT]
- Sources: C-04 qBittorrent (torrent creator, super seeding, sequential download, first/last piece priority, share limits incl. per-category) | Evidence: VERIFIED | Priority: P3 | Decision: OPTIONAL | Depends on: F-023
- Summary & Value: the power-user BT layer after F-023 lands; behavior-spec from C-04's documented capabilities, implemented on librqbit APIs.
- License / Security Note: none beyond F-023.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-040`).

<!-- Feature: F-041 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-041 — IP filtering, blocklists & anonymous mode (BT) [COMPACT]
- Sources: C-04 qBittorrent (IP filtering DAT/P2P, IP range banning v5.4, anonymous mode, I2P) | Evidence: VERIFIED | Priority: P4 | Decision: OPTIONAL | Depends on: F-023
- Summary & Value: BT privacy hardening (blocklists, anonymous mode); niche advanced user base.
- License / Security Note: blocklist formats public; lists are third-party data (user-provided URLs).
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-041`).

<!-- Feature: F-042 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-042 — qBittorrent-compatible API endpoint mode [REJECTED]
- Sources: C-04 (WebAPI v2) | Evidence: VERIFIED (rationale) | Priority: — | Decision: REJECT | Depends on: F-006 (would extend it)
- Summary & Value: rejected: mirroring another product's API surface wholesale is legally gray (their docs/design text is GPL) and locks our API to their evolution. Our own clean API (F-006) with documented schema is the recommended route; ecosystem-compatibility needs can be addressed later with adapters after legal review (D2).
- License / Security Note: GPL doc-text copying prohibited; trademark "qBittorrent" not usable in compat claims.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-042`).

<!-- Feature: F-043 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-043 — DRM-protected stream decryption (Widevine/PlayReady/FairPlay) [REJECTED]
- Sources: — (policy) | Evidence: VERIFIED (policy) | Priority: — | Decision: REJECT | Depends on: F-014 (would extend it)
- Summary & Value: rejected on legal grounds (DMCA §1201-style anti-circumvention laws; jurisdiction-dependent). C-01 explicitly refuses DRM — we adopt the same stance as a hard design gate in F-014/F-012. Clear-key AES-128 HLS remains supported (standard, non-DRM).
- License / Security Note: hard refusal; no exceptions without legal counsel.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-043`).

<!-- Feature: F-044 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-044 — Over-broad extension permissions (`<all_urls>` by default) [REJECTED]
- Sources: C-02 MDM (extension manifest requests `<all_urls>`) | Evidence: VERIFIED (anti-pattern AP-3) | Priority: — | Decision: REJECT | Depends on: F-008 (anti-pattern of)
- Summary & Value: rejected: maximal permission surface erodes user trust and raises store-review friction. F-008 implements per-site opt-in (least privilege) instead — the deliberate differentiation.
- License / Security Note: store-policy alignment; `activeTab` + optional host permissions pattern.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-044`).

<!-- Feature: F-045 | Card revision: r1 | Tier: COMPACT | Research date: 2026-11-30 -->
### F-045 — Default-on telemetry / analytics [REJECTED]
- Sources: C-03 MDM site (Statcounter; star-rating Worker) | Evidence: VERIFIED (site scripts); policy decision | Priority: — | Decision: REJECT | Depends on: —
- Summary & Value: rejected: zero telemetry by default is part of the trust posture (§2 insight 2). Crash reports (local-first, consent-gated upload) are the only acceptable diagnostic channel; site analytics (if any website exists later) must be opt-in.
- License / Security Note: privacy policy promise; GDPR-friendly defaults.
- Note: Expandable to a Full 9-dimension Feature Card on request (`expand: F-045`).

---

## 15. Revision Log & Completeness Checklist

**Revision log**
- r2 — 2026-11-30 — License-verification completion pass: (1) Q6 RESOLVED — qBittorrent COPYING read at source (source GPLv2+ / binaries GPLv3+ / OpenSSL exception) → §9.1; (2) Q7 RESOLVED — GUI framework tiers verified (Slint GPLv3/royalty-free/commercial, Qt GPLv2/v3/LGPLv3/commercial, egui MIT-OR-Apache-2.0, Tauri MIT-OR-Apache-2.0) → new §9.7; F-005 legal flag updated; (3) BoringSSL license VERIFIED at source (Apache-2.0 + BSD component notices) → §9.2; (4) F-037 public toolchain sources verified (rustc book win7-windows-gnu platform-support + Rust blog i686-demotion) → §10 footprint upgraded NEEDS_RESEARCH → SELF_CONTAINED + card updated; (5) §12 Q6/Q7 marked RESOLVED. Remaining open items: Q1 (target-project mode), Q3/Q4/Q5 (optional depth), D1–D4 (user decisions).
- r1 — 2026-11-30 — Initial comprehensive package. Batch 1: six references (four products) inspected from source by 4 parallel research agents (git clone + official sites + GitHub API + issue trackers). Batch 2: protected/non-copyable feature analysis (clean-room map) + four dependency-license verifications (LICENSE files read directly: librqbit Apache-2.0, wreq Apache-2.0, yt-dlp Unlicense, libtorrent BSD-3-style). Evidence policy (§0 rule 4 of this file) applied throughout; marketing claims labeled `UNVERIFIED (marketing)`; IDs are stable and never renumbered (retirements keep their ID with status).

**Completeness checklist**

- Total references: **6** (C-01…C-06, four distinct products)
- Total features in register: **45** (F-001…F-045)
- Full cards (Tier 1, 9-dimension ACs): **21** (F-001…F-021)
- Compact cards (Tier 2, expandable): **24** (F-022…F-045, of which 4 are REJECTs with rationale)
- **21 + 24 = 45 ✓**
- Every Full card contains all 9 acceptance-criteria dimensions (functional, UI/DX, error handling, performance, security/privacy, accessibility, compatibility, persistence, regression).
- Dependency order validated (Section 8); no card depends on an unapproved prerequisite that is not itself in the register.
- Security/privacy/licensing consolidated in Section 9; per-card legal flags present.
- Companion evidence file: `research-notes.md` (cumulative digests, licensing verification, protected-feature clean-room map §7).
- Open questions and unverified-marketing claims carried explicitly in Section 12 (never silently assumed).

— END OF MASTER HANDOFF MD —
