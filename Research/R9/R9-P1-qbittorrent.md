# R9-P1 — qBittorrent Deep Feature Research (AFRAIM72 competitor study)

- Task: R9-P1 (research pair P1: investigator + verifier). RESEARCH ONLY — no product code written.
- Competitor: qBittorrent (C++/Qt BitTorrent client on libtorrent-rasterbar; also ships a no-GUI daemon and a rich local HTTP API).
- Scope note: BitTorrent mechanics (pieces, peers, trackers, DHT, seeding) are OUT of AFRAIM72 scope. This study extracts **management, UX, API, security, automation and HTTP-client-adjacent** ideas applicable to a pure HTTP(S) download manager.
- Latest verified release at research time: **v5.3.1** (homepage banner + releases.atom). WebAPI doc analyzed is the "qBittorrent 5.0" wiki version, supplemented by `WebAPI_Changelog.md` in the repo which documents API versions up to **2.17.0** (i.e., 5.2.x/5.3.x additions).

---

## 1. Sources actually opened

| # | Source | URL | HTTP result | What was learned |
|---|--------|-----|-------------|------------------|
| 1 | Official site (home) | https://www.qbittorrent.org/ | 200 (7 KB) | Project self-description ("open-source alternative to µTorrent", Qt + libtorrent, all major platforms); latest version banner v5.3.1; nav structure (News/Forum/Download/Screenshots/Wiki/Development/Bugs). |
| 2 | README (master) | https://raw.githubusercontent.com/qbittorrent/qBittorrent/master/README.md | 200 | Confirms libtorrent-rasterbar core; official channels; PGP signing of releases; DB-IP "IP to Country Lite" database used for peer country resolution, licensed CC-BY-4.0. |
| 3 | COPYING | https://raw.githubusercontent.com/qbittorrent/qBittorrent/master/COPYING | 200 | Full license record (see §2). |
| 4 | WebUI API wiki (qBittorrent 5.0) | https://raw.githubusercontent.com/wiki/qbittorrent/qBittorrent/WebUI-API-%28qBittorrent-5.0%29.md | 200 (186 KB, 3311 lines) | Complete endpoint catalog: auth, app, log, sync, transfer, torrents, RSS, search; the full `preferences` key list (≈145 settings); log entry model; sync incremental model; torrent list query params (filter/sort/limit/offset/hashes); add-torrent params; category/tag endpoints; RSS rule JSON schema; search plugin API; API versioning policy (major.minor.patch semantics). |
| 5 | WebAPI_Changelog.md (master) | https://raw.githubusercontent.com/qbittorrent/qBittorrent/master/WebAPI_Changelog.md | 200 | API 2.11→2.17 additions: cookies get/set API; `app/rotateAPIKey` / `app/deleteAPIKey`; Basic auth support; 401 + `WWW-Authenticate: Bearer` for bad keys; `app/getFreeSpaceAtPathAction`; `app/processInfo`; `transfer/pauseSession` / `transfer/resumeSession`; `web_ui_sessions_count_limit`; `clientdata/load` / `clientdata/store`; RSS rules import/export/clone; `torrents/downloadFile`; `torrents/fetchMetadata`/`parseMetadata`/`saveMetadata`; `torrents/add` returning success/pending/failure counts with 202/409; "Endpoint does not exist" 404 message; 204-no-content convention; setPreferences one-of validation. |
| 6 | Wiki Home | https://raw.githubusercontent.com/wiki/qbittorrent/qBittorrent/Home.md | 200 | Authoritative page index; confirmed names of: Explanation-of-Options, Anonymous-Mode, How-to-use-portable-mode, API-Key-Authentication (≥v5.2.0), Alternate-WebUI pages, reverse-proxy guides, search-plugins repo. |
| 7 | Anonymous Mode wiki | https://raw.githubusercontent.com/wiki/qbittorrent/qBittorrent/Anonymous-Mode.md | 200 | Exact anonymous-mode behavior per version: generic user-agent to trackers, no client fingerprint in peer-ID/extension handshake, local IPs not leaked in announce params; explicit warning that it is NOT strong anonymity; older behavior (disable DHT/LSD/UPnP) migrated to a separate "disable connections not supported by proxies" option. |
| 8 | Portable mode wiki | https://raw.githubusercontent.com/wiki/qbittorrent/qBittorrent/How-to-use-portable-mode.md | 200 | Portable mode mechanics: `--profile=<dir>`, `--relative-fastresume`, or a literal `profile/` folder next to the binary; `--configuration=<name>` for multi-config; caveats about absolute paths when migrating. |
| 9 | API Key Authentication wiki (≥v5.2.0) | https://raw.githubusercontent.com/wiki/qbittorrent/qBittorrent/API-Key-Authentication-%28%E2%89%A5v5.2.0%29.md | 200 | Single stateless API key: `qbt_` prefix + 28 alphanumerics (160-bit entropy); `Authorization: Bearer` header; rotation invalidates previous; keys cannot fetch static UI assets nor call auth endpoints. |
| 10 | Alternate WebUI usage wiki | https://raw.githubusercontent.com/wiki/qbittorrent/qBittorrent/Alternate-WebUI-usage.md | 200 | Alternative frontends served from a user-selected folder (preference toggle + path; config keys noted in doc). |
| 11 | List of known alternate WebUIs | https://raw.githubusercontent.com/wiki/qbittorrent/qBittorrent/List-of-known-alternate-WebUIs.md | 200 | Ecosystem proof: VueTorrent, Flood, qb-web, mobile/PWA frontends etc. — the API is stable enough to support a whole third-party frontend ecosystem. |
| 12 | List of unofficial WebAPI clients | https://raw.githubusercontent.com/wiki/qbittorrent/qBittorrent/List-of-unofficial-WebAPI-clients.md | 200 | Third-party client apps (mobile/CLI) built on the same API — evidence the API is a de-facto integration contract. |
| 13 | How to write a search plugin (search-plugins repo wiki) | https://raw.githubusercontent.com/wiki/qbittorrent/search-plugins/How-to-write-a-search-plugin.md | 200 | Out-of-process plugin architecture: Python engine class files run as child processes; results returned as pipe-delimited lines on stdout (link\|name\|size\|seeds\|leech\|engine_url\|desc_link\|pub_date; name percent-encoded since v5.3); helpers `retrieve_url`/`download_file`; stdlib-only rule; plugin metadata (VERSION/AUTHORS/license headers); install-from-URL. |
| 14 | Explanation of Options wiki (HTML→text) | https://github.com/qbittorrent/qBittorrent/wiki/Explanation-of-Options-in-qBittorrent | 200 (437 KB HTML, extracted text) | Options dialog deep-dive: email notification fields (From/To multi-recipient semantics, SMTP host:port, None/STARTTLS/SMTPS, auth, test-send button, errors in execution log); pre-allocation; incomplete files in temp dir + `.!qB` suffix; watched-folder mapping; copy .torrent backups; connection limits; proxy; IP filtering; alt rate limits + scheduling; queueing; share-ratio limiting; Web UI section; advanced (network interface binding, save-resume-data interval 3 min default, recheck-on-completion, transfer list refresh interval 1500 ms, resolve countries/hosts, notifications, favicon download, save-path history len 8, speed graphs, embedded tracker, disk cache, file pool, send-buffer watermarks, SSRF mitigation, privileged-port guard, IDN toggle). |
| 15 | Releases atom feed | https://github.com/qbittorrent/qBittorrent/releases.atom | 200 (10 entries) | Verified release notes v5.3.1 / v5.3.0 / v5.2.x: e.g. free-disk-space in status bar + add dialog; ban IP ranges; export/import RSS rules; session pause/resume + session shutdown timeout; sessions count limit; Sec-Fetch-Site cross-site detection; X-Forwarded-For auth-bypass fix; search-tab persistence; unified global speed limit window; download completed files via WebUI; subcategories unconditional; per-category share limits; duplicate-torrent action labeling; reboot-on-completion option. |
| 16 | Site sub-pages attempt | https://www.qbittorrent.org/news, /download, /changelog | 403 | Per-path Cloudflare/protection on sub-routes; homepage + wiki + atom feed used instead (sufficient). |

**Source-access problems (recorded):**
- GitHub REST API (`api.github.com`) returned **403 rate-limited** (unauthenticated) for: releases JSON, repo tree, repo metadata, qbittorrent-website contents. Worked around via raw.githubusercontent.com, the releases.atom feed, and wiki HTML pages.
- `ChangeLog` file **404** on master (release notes live in Releases/atom and site news, not a tracked ChangeLog file).
- Website sub-routes /news, /download, /changelog returned **403** (protection layer); homepage 200 was enough to verify site claims. qbittorrent-website repo raw-index guesses 404 (listing blocked by API rate limit; path unknown) — main site was reachable so the fallback repo was not needed.

---

## 2. License record

Source: **COPYING** at repo root (fetched, verified): https://raw.githubusercontent.com/qbittorrent/qBittorrent/master/COPYING

- **Source code: GNU GPL v2 or any later version (GPLv2+).**
- **Binary distributions: GNU GPL v3 or any later version (GPLv3+)**, because packaged assets (e.g., images) are GPLv3+.
- **Special exception (both cases):** OpenSSL linking exception — permission to link with OpenSSL and distribute the result, provided GPL is honored for all other code.
- Repo also contains COPYING.GPLv2 and COPYING.GPLv3 full texts. README additionally documents the bundled DB-IP "IP to Country Lite" database as **CC-BY-4.0** (attribution required).

**Obligations IF code were copied (it will NOT be — clean-room only):**
1. Derivative works must be licensed under GPLv2+ (source) — full source disclosure on distribution, copyright + license notices preserved.
2. Binary distributions would effectively fall under GPLv3+ due to bundled assets; OpenSSL exception must be carried or dropped consciously.
3. Any copied WebUI/website assets may carry their own license files (not fully verifiable in this round due to API rate limits) — would need per-file audit.
4. AFRAIM72 policy: behavior-level clean-room specifications only (this document); no qBittorrent source, identifiers, or distinctive structure may be consulted or reproduced by implementers.

---

## 3. Feature inventory

Categories: DE=Download Engine, DM=Download Management, BW=Browser/WebUI Integration, UI=UI/UX, ADV=Advanced/Automation. Priorities: P0 top / P4 lowest. Decision values: IMPLEMENT NOW / LATER / OPTIONAL / RESEARCH / REJECT / HAVE (already implemented in AFRAIM72).

| Feature | Cat | Source(s) | Pri | Cx | Decision | Why (one line) |
|---|---|---|---|---|---|---|
| Partial-state sync API (RID incremental updates: changed fields + removed lists + full_update on stale rid) | BW | WebUI API §Sync | P1 | Med | IMPLEMENT NOW | AFRAIM72 serve-mode/browser bridge needs cheap polling; delta-push beats full snapshots. |
| List query model (filter by state/category/tag, sort by any returned field, reverse, limit, offset, pipe-multi-ID, optional embedded sub-objects) | BW | WebUI API §torrents/info | P1 | Low | IMPLEMENT NOW | One endpoint shape powers all list UIs and third-party clients. |
| Batch-add response semantics (per-item success/pending/failure counts, added IDs; 202 when pending; 409 when nothing added) | BW | WebAPI Changelog 2.14.0 | P1 | Low | IMPLEMENT NOW | Makes AFRAIM72 batch/mirror adds programmatically checkable; tiny cost. |
| Auth hardening bundle: ban after N failed logins (403), 401+`WWW-Authenticate` for bad keys, session timeout, session count limit, subnet auth-bypass whitelist, loopback bypass, secure cookie, CSRF + Sec-Fetch-Site, clickjacking headers, host-header validation, custom response headers | BW | API doc §prefs; Changelog 2.15–2.17; releases 5.3.0 | P1 | Med | IMPLEMENT NOW | AFRAIM72 serve mode on 127.0.0.1:7272 will grow LAN/remote use; qBt's checklist is a proven hardening baseline. |
| API key auth (`prefix+28 chars`, Bearer, rotate/delete endpoints, cannot fetch UI assets) | BW | API-key wiki; Changelog 2.14.1/2.17.0 | P1 | Low | IMPLEMENT NOW | Stateless auth for AFRAIM72's browser extension & scripts; complements existing HMAC bridge. |
| Per-domain cookie jar exposed via API (name/domain/path/value/expiry; applied when fetching remote resources) | BW/DE | API doc §app cookies; Changelog 2.11.3 | P1 | Low | IMPLEMENT NOW | Directly serves authenticated HTTP downloads — a real gap for AFRAIM72. |
| Pre-download metadata inspection (server resolves URL/metadata before add: name, size, type; separate probe/cancel endpoints; import-before-add vs async) | DE/DM | Changelog 2.11.9/2.13.1; add-torrent doc | P1 | Low-Med | IMPLEMENT NOW | AFRAIM72 has mirror probing; surface it as an "inspect before add" step (HEAD/size/filename/Range + free space). |
| Free-disk-space awareness (status-bar display, shown in add dialog, `freeSpaceAt(path)` API, pre-allocation option) | DM/UI | Releases 5.2.0/5.3.0; Changelog 2.15.2; options wiki | P1 | Low | IMPLEMENT NOW | Cheap, prevents late-stage ENOSPC failures on big segmented downloads. |
| Proxy matrix: HTTP/SOCKS4/SOCKS5 (+auth), hostname lookup via proxy, per-scope proxying flags | DE | API prefs `proxy_*`; options wiki | P1 | Med | IMPLEMENT NOW | Standard expectation for a download manager; AFRAIM72 lacks it per prior context. |
| Structured log pipeline: leveled entries (normal/info/warning/critical), incremental fetch by last-id, plus optional rotating file log | ADV/UI | API §log; options wiki | P1 | Low-Med | IMPLEMENT NOW | AFRAIM72 has stats but no queryable leveled log API; debugging remote issues demands it. |
| RSS rule import/export (JSON) + clone-rule endpoint + exponential backoff on feed refresh | ADV | Changelog 2.16.2/2.15.4; releases 5.3.0 | P2 | Low | IMPLEMENT NOW | AFRAIM72 has RSS rules + .a72list; JSON export/import/clone is a small upgrade, backoff fixes feed hammering. |
| Email notification on completion (SMTP host:port, STARTTLS/SMTPS, auth, multi-recipient semantics, test-send, errors to log) | ADV | API prefs `mail_*`; options wiki | P2 | Med | LATER | Classic headless-server need; complements the existing on-complete command hook. |
| On-completion system actions: shutdown / suspend / hibernate / logout / reboot when queue empties | ADV | API prefs; releases 5.2.0 (reboot) | P2 | Med | LATER | Headless "download overnight then power down" pattern; platform-gated. |
| Prevent system sleep while downloads active (power management) | ADV | options wiki §Power Management | P2 | Low | LATER | Pairs with the above; OS-dependent implementation. |
| On-add external program hook + extra hook placeholders (path, name, comment, etc.) | ADV | API prefs `autorun_*`; release 5.2.0 | P2 | Low | LATER | One-line addition beside AFRAIM72's existing on-complete hook. |
| Statistics extension: session vs all-time, average speeds per item, peak speeds, wasted bytes, request-latency metric, cached stats snapshot for dialog | UI/BW | API §transfer/properties; releases 5.3.0; options wiki | P2 | Low-Med | LATER | AFRAIM72 has /stats; add avg/peak/latency for parity with qBt's statistics dialog. |
| Serve completed files via the local server (`downloadFile` analog) | BW | Changelog 2.16.0 | P2 | Low | LATER | Turns AFRAIM72 serve mode into a mini file server for finished artifacts. |
| Server-side directory browsing + save-path history + capped path autocompletion | BW/UI | Changelog 2.11.8; options wiki | P2 | Low-Med | LATER | Needed for good remote add-dialog UX once serve mode matures. |
| Client-data store API (persist UI preferences server-side: columns, filters, sort order) | BW | Changelog 2.13.1; release 5.2.0 | P2 | Low | LATER | Small endpoint; big QoL for multi-browser use of serve mode. |
| Incomplete-file naming discipline (temp dir for in-flight files, marker suffix until complete) | DE/DM | options wiki §Hard Disk | P2 | Low | HAVE/LATER | AFRAIM72 uses part-file handling + journal; verify marker-suffix and temp-dir parity, then only add what's missing. |
| Filename validation/collision policy (enhanced validation in v5.3, rename file/folder ops) | DM | releases 5.3.0; API §rename | P2 | Low | LATER | Tighten AFRAIM72 collision policy (reserved chars, reserved device names, case-insensitive FS). |
| Privacy/anonymous-style mode (generic UA, no identifying headers, no Referer, scope flags) | DE/ADV | Anonymous-mode wiki | P2 | Low | LATER | HTTP analog: per-host "privacy profile" that strips fingerprints. |
| Alternative-frontend serving (serve any compatible static UI from a folder) + ecosystem | BW | Alternate-WebUI wikis | P3 | Low-Med | OPTIONAL | Cheap to add once API stabilizes; unlocks theming/community frontends. |
| Search-provider plugin architecture (out-of-process engines, line/JSON protocol, install/uninstall/enable/update, per-provider categories, persisted search tabs) | ADV | search-plugin wiki; API §search; Changelog 2.16.1 | P3 | High | RESEARCH | AFRAIM72 has advanced search; plugin model is valuable but adds sandbox/security surface — design study first. |
| Sequential/streaming mode (in-order retrieval + first/last-segment priority for preview) | DE | API §torrents seq options | P3 | Med-High | RESEARCH | HTTP analog enables partial video preview; only worth it if preview UX is a goal. |
| Speed graphs in UI + transfer list refresh interval setting | UI | options wiki; API `refresh_interval` | P3 | Low | OPTIONAL | Nice for serve-mode dashboard; low cost. |
| Copy actions & open-destination affordances (copy URL/path/hash; "open destination" button) | UI | releases 5.3.0/5.2.0 | P3 | Low | OPTIONAL | Trivial QoL for CLI/bridge UX. |
| Portable mode (`--profile` dir, named configurations, relative state) | DM | portable-mode wiki | P3 | Low | OPTIONAL | AFRAIM72 single-instance/token-file layout can adopt a profile flag cheaply. |
| Update checker against GitHub releases | ADV | options wiki §Check for program updates | P3 | Low | OPTIONAL | Low risk; notify-only. |
| Subcategories + per-category settings + move-to-parent on category removal | DM | releases 5.2.0; Changelog 2.16.x | P3 | Med | OPTIONAL | AFRAIM72 has categories+save_roots; subcats/per-cat settings are an evolution, not urgent. |
| IP blocklist for egress (.dat/.p2p import, auto-update, ban ranges, ban alerts in log) | DE | API prefs `ip_filter_*`, `banned_IPs`; releases 5.3.0 | P4 | Med | REJECT | Egress IP blocking has no meaningful role for plain HTTP downloads; inbound serve-mode banning is already in the auth bundle. |
| BitTorrent-only: DHT/PeX/LSD, encryption, uTP, super seeding, tracker tier management, embedded tracker, torrent creator, magnet handling, piece priorities/availability, share-ratio seeding actions | DE | API doc; options wiki | — | — | REJECT | Protocol-specific; out of AFRAIM72 scope by mandate. |
| UPnP/NAT-PMP, random listen port, port-forwarding | DE | API prefs | — | — | REJECT | Inbound peer connections don't exist in HTTP-only model (serve port conflict handling is covered separately). |

---

## 4. Deep analysis — top candidates (clean-room)

Legend for each candidate: **What/Why → Workflow → Internal behavior (verified vs. hypothesis) → UI/UX → Clean-room spec for AFRAIM72 → Priority/complexity/dependencies/risks/acceptance/fit.**

### 4.1 Partial-state sync for serve mode (RID-style incremental updates)

- **Identity:** Sync/maindata pattern. Sources: WebUI API doc §Sync (lines 951–1005); Changelog 2.16.x adds server-state metrics. Category BW.
- **What/Why:** A client polls one endpoint with a response ID it remembers; the server returns *only what changed since that ID*: per-item changed fields, lists of removed IDs, and an explicit `full_update` flag when the client's ID is unknown/stale. Solves the "UI polling a 500-item list every second" cost problem; enables multi-client dashboards.
- **Workflow:** (1) client calls snapshot endpoint without ID → gets full state + ID; (2) thereafter client passes its last ID; (3) server diffs, returns deltas + new ID; (4) if ID unrecognized → full snapshot again.
- **Internal behavior (verified):** response shape = {rid, full_update, items{changed-fields-only}, items_removed[], plus removed lists for categories/tags; server_state object}. Hypothesis (engineering): server keeps ring buffer of recent revision IDs; diff computed per dirty item since that revision; removed-set stored per revision.
- **UI/UX (reconstruction):** invisible to user; powers live tables (~1–2 s tick) without flicker or bandwidth spikes.
- **Clean-room spec for AFRAIM72:** `GET /v1/state?rid=N` on 127.0.0.1:7272 returns `{rid, full, downloads:{id:{changed fields}}, removed:[ids], categories/tags deltas, server_state:{global speed, active count, disk free, alt-speed flag, session_paused}}`. Keep a bounded history (e.g., 512 revisions); any rid older → `full:true`. All list mutations bump a global revision. Per-item payload only includes fields dirty since `rid` (name, status, progress, bytes_done, bytes_total, speed, eta, error, mirror, priority). Removed downloads include tombstone reason (deleted vs moved). Accept: a poll with unchanged state returns ≈200-byte response; two clients can interleave rids independently.
- **Priority P1, complexity Medium.** Dependencies: existing serve mode, stats. Risks: revision buffer memory; races between journal writes and snapshotting — mitigate with generation counters. Acceptance: unit-test diff correctness; 1000-item list <5 ms diff; stale-rid fallback. **Fit: excellent** (HTTP-first, browser bridge is the primary UI).

### 4.2 List query model + batch-add response semantics

- **Identity:** `torrents/info` query params + 2.14.0 add-response contract. Sources: API doc §torrents/info, §add; Changelog 2.14.0. Category BW.
- **What/Why:** One list endpoint must answer every UI query: filter (state/category/tag/search), sort by any returned field, reverse, limit/offset (negative offset = from end), select by multi-ID (pipe-separated), optionally embed sub-objects. Batch creation must return per-item outcomes (`success_count`, `pending_count`, `failure_count`, added ids; `202` if anything pending; `409` if nothing happened).
- **Workflow:** UI builds query string; server returns compact rows. For "add 10 URLs": client submits; gets 202 with 3 pending (redirects being resolved) and 1 failure, etc.
- **Internal behavior (verified):** documented params & states; state vocabulary is a closed set (error/missing-files/queued/stalled/moving/…). Hypothesis: server-side indexes on status+category; sort executed on a working copy with cheap keys.
- **UI/UX (reconstruction):** left status filter pane; saved searches; column sort persists (see 4.12 client-data).
- **Clean-room spec for AFRAIM72:** `GET /v1/downloads?status=active|failed|queued|done|paused&category=X&tag=Y&q=substring&sort=field&dir=asc|desc&limit&offset&ids=a|b|c&include=summary` — closed status vocabulary documented; unknown sort field → 400; ids take precedence over filters. Batch add `POST /v1/downloads/batch` returns `{added:[{id,url}], pending:[…], failed:[{url,reason}]}` with 200/202/409 rules mirrored from the qBt contract (counts + ids). Accept: pagination stable across concurrent additions (use insertion-stable ordering); every UI filter maps to one query without client-side filtering.
- **Priority P1, complexity Low.** Dependencies: 4.1. Risks: filter vocabulary drift — freeze it in docs. Acceptance: golden tests for filter/sort/pagination; 409 path covered. **Fit: excellent.**

### 4.3 Serve-mode security hardening bundle

- **Identity:** WebUI security preference cluster. Sources: API prefs (lines 360–382, 373–375), API-key wiki, Changelog 2.14–2.17, releases 5.3.0 (Sec-Fetch-Site, X-Forwarded-For fix). Category BW.
- **What/Why:** A locally-bound control API eventually gets exposed (LAN, reverse proxy). qBt ships a proven baseline: ban IP after N failed logins for T seconds; session timeout; max concurrent sessions; auth bypass for loopback and whitelisted CIDR subnets; secure cookie flag; CSRF + clickjacking + host-header validation; custom response headers; cookie-qualified session names; Basic-auth interplay with cookies (unknown/expired basic-auth no longer silently creates sessions); keys return 401 + `WWW-Authenticate: Bearer`.
- **Workflow:** user enables "allow LAN" → sets subnet whitelist (192.168.1.0/24) → remote browser still logs in once; scripts use an API key; brute-forcer gets banned and logged.
- **Internal behavior (verified):** all items enumerated in prefs/Changelog (incl. `web_ui_max_auth_fail_count`, `web_ui_ban_duration`, `web_ui_session_timeout`, `web_ui_sessions_count_limit`, `bypass_local_auth`, `bypass_auth_subnet_whitelist`, `web_ui_csrf_protection_enabled`, `web_ui_clickjacking_protection_enabled`, `web_ui_secure_cookie_enabled`, `web_ui_host_header_validation_enabled`, `web_ui_custom_http_headers`, SameSite=Lax session cookie, Sec-Fetch-Site preferred for cross-site detection). Hypothesis: ban table in memory with periodic persistence; subnet match in CIDR longest-prefix order.
- **UI/UX (reconstruction):** a "Server/Security" settings page: listen address, port, LAN toggle, whitelist editor (chips), session timeout, ban policy, API-key panel with generate/rotate/delete + masked copy.
- **Clean-room spec for AFRAIM72:** keep existing HMAC bridge; add (a) bearer API keys: `a72_` + 32 alphanumerics, store only SHA-256, rotate deletes previous, unusable for static UI assets; (b) failed-auth ban: threshold/duration configurable, ban list queryable via API + logged (warning level); (c) session TTL + cap; (d) loopback bypass toggle + CIDR whitelist; (e) security headers by default (CSP for the UI, frame-deny), host-header validation against configured domains; (f) 401+`WWW-Authenticate: Bearer` on bad keys; (g) all auth events to the log (4.8). Accept: OWASP-style probe suite passes (X-Forwarded-For never trusted for auth decisions; cross-site form POST rejected).
- **Priority P1, complexity Medium.** Dependencies: serve mode; 4.8 log. Risks: lock-out foot-guns (ban own subnet) → recovery via CLI flag; header-config mistakes → validate inputs. Acceptance: automated auth matrix tests per credential type. **Fit: excellent.**

### 4.4 Per-domain cookie jar for downloads

- **Identity:** app-level cookies get/set endpoints ("cookies sent when downloading"). Sources: API doc §Get cookies/Set cookies (lines 716–780); Changelog 2.11.3. Category BW/DE.
- **What/Why:** Many HTTP file sources need session cookies (login walls, download tokens). qBittorrent maintains a cookie store (name/domain/path/value/expiry) applied to its own HTTP fetches, manageable over the API. For AFRAIM72 this is *the* bridge to authenticated HTTP downloads without implementing full login flows.
- **Workflow:** user logs into the site in their browser; extension or CLI passes captured cookies (domain-scoped) to AFRAIM72; downloads from that domain now carry them; expiry handled per entry.
- **Internal behavior (verified):** cookie objects have exactly name/domain/path/value/expirationDate; set endpoint validates a JSON array (400 otherwise). Hypothesis: store keyed by domain; requests match longest domain suffix + path prefix; secure cookies only sent over TLS; expired entries pruned.
- **UI/UX (reconstruction):** settings page "HTTP cookies" table (domain, name, value masked, expiry) + import from extension; per-download editor override.
- **Clean-room spec for AFRAIM72:** cookie jar with add/list/delete API + CLI commands; scope = registrable domain + path + expiry; never persisted in plaintext logs; per-download header override can supply `Cookie:` directly (jar is fallback); honor Set-Cookie from responses mid-flight (session refresh) unless marked frozen; mask values in `/stats` and logs; on 401/403 mark download "auth-expired" with retry-after-cookie-update policy. Accept: multi-cookie domains, subdomain matching, expiry pruning, no cookie leakage cross-host.
- **Priority P1, complexity Low.** Dependencies: engine headers pipeline; browser extension can export cookies. Risks: sensitive data at rest → encrypt-at-rest or keep session-only; legal/ToS caution documented. **Fit: excellent** (pure HTTP feature qBt built for its own fetches; AFRAIM72 needs it for the main use case).

### 4.5 Pre-download metadata inspection ("inspect before add")

- **Identity:** fetchMetadata/parseMetadata pattern (resolve-then-add with cancel). Sources: Changelog 2.11.9 (#21015), 2.13.1 (downloader param), 2.16.2 (cancel endpoint), add-torrent import-immediately vs async rules. Category DE/DM.
- **What/Why:** Before committing a download, the server resolves the URL and returns metadata (display name, size, type, per-mirror availability) so the user can confirm folder/category/limits. Cancel-able; distinct statuses for "resolving" vs "added".
- **Workflow:** paste URL → "Inspect" → server issues HEAD/probe → dialog shows filename, size, content-type, Range support, mirror candidates + free space at target → user confirms (or edits name/folder) → download starts.
- **Internal behavior (verified):** qBt distinguishes immediate vs async import and returns `pending_count`; cancel endpoint exists. Hypothesis for AFRAIM72: reuse mirror-probe machinery; HEAD-first with ranged-GET fallback for servers without HEAD.
- **UI/UX (reconstruction):** add-dialog shows spinner → metadata card (icon by type, size, "server supports resume: yes/no"), warning rows (no resume, size unknown, disk space low), free-disk display (matches qBt 5.3.0 "show free disk space in add window").
- **Clean-room spec for AFRAIM72:** `POST /v1/inspect {url}` → job id; `GET /v1/inspect/{id}` → {state: running|done|error, name, size|null, content_type, accept_ranges, mirrors:[{url, rtt, status}], suggested_filename}; `DELETE /v1/inspect/{id}` cancels. Timeouts (5–10 s) per mirror; results cache 10 min keyed by URL+auth. Edge: size unknown (chunked/no-Length) → UI shows "unknown"; filename from Content-Disposition then URL path then host-based fallback with sanitization. Accept: inspect never starts the download; cancellation frees sockets.
- **Priority P1, complexity Low-Med.** Dependencies: mirror probe (existing), 4.4 cookies. Risks: servers rejecting HEAD → GET fallback with 1-byte range then abort. Acceptance: fixture matrix (Content-Disposition, percent-encoding, redirect chains, 403-with-cookies). **Fit: excellent.**

### 4.6 Free-disk-space awareness

- **Identity:** status-bar free space, add-dialog free space, `getFreeSpaceAtPath` API, pre-allocation. Sources: releases 5.2.0/5.3.0, Changelog 2.15.2 (#23357), options wiki §Hard Disk. Category DM/UI.
- **What/Why:** ENOSPC mid-download corrupts/pauses work. qBt surfaces free space at the *chosen save path* (not just default), lets you check arbitrary paths via API, and offers pre-allocation to fail early.
- **Workflow:** add dialog shows "Free: 12.3 GiB" for chosen folder; if size > free → warning; during download, periodic check; below threshold → pause queue + "disk full" status + log warning.
- **Internal behavior (verified):** dedicated endpoint returning free space at a path; prefs show status-bar feature. Hypothesis: statvfs/statfs equivalents; throttle checks (e.g., every 10 s or per N MB written).
- **UI/UX (reconstruction):** status bar segment "↓ 3.2 MB/s ↑ 0 · 412 GiB free"; download row badge "paused — disk full".
- **Clean-room spec for AFRAIM72:** `GET /v1/disk/free?path=…` → bytes; add-inspect includes free-space line; engine checks at add time (size known) and periodically (every 10 s or 256 MB written, whichever first) for the *active* target volume; on low-watermark (< max(64 MB, 1% volume)) pause all writing downloads on that volume, set status `disk_full`, resume automatically when space frees; pre-reserve option `reserve_full_size` (best-effort) for the download total; Windows: use available-to-caller semantics. Accept: simulated full disk pauses within one poll interval; auto-resume works; no spurious pause on network mounts (treat unknown as unknown, warn once).
- **Priority P1, complexity Low.** Dependencies: none. Risks: weird mounts (fuse, quota) reporting lies → cap checks, never block add, only warn. **Fit: excellent.**

### 4.7 Proxy support matrix

- **Identity:** proxy prefs cluster. Sources: API prefs `proxy_*` + possible-values table (lines 349–356, 464–473); options wiki §Proxy. Category DE.
- **What/Why:** Full proxy support is table stakes for download managers (geo-restrictions, corporate networks, egress control). qBt supports HTTP/SOCKS4/SOCKS5, with-credential variants, hostname lookup *through* the proxy, and scoping (apply to which traffic classes).
- **Workflow:** user picks type, host, port, creds; flags "resolve DNS via proxy", "use for downloads", "use for other traffic"; per-download override possible.
- **Internal behavior (verified):** enumerated proxy types incl. auth; separate flags for scope and hostname lookup. Hypothesis: connection pool per proxy; CONNECT tunneling for HTTPS.
- **UI/UX (reconstruction):** settings page "Proxies": profile list (name, type, host:port, creds, test button), scope checkboxes, per-download proxy dropdown in add dialog.
- **Clean-room spec for AFRAIM72:** proxy profiles: type ∈ {http, socks5, socks5h (remote DNS)}, auth optional; scope flags {downloads, feeds, search, inspect}; per-host defaults + per-download override; "test proxy" action (fetch a well-known URL, report RTT/exit IP); engine routes sockets via CONNECT/socks with connect+read timeouts; failures classified separately (proxy-down vs origin-down) and surfaced in retry ladder; proxy creds stored encrypted-at-rest. Edge: proxy returns 407 → re-auth once; socks UDP unused (drop). Accept: traffic visible at proxy; exit IP differs; no DNS leak with socks5h.
- **Priority P1, complexity Medium.** Dependencies: engine socket layer; 4.8 logging. Risks: TLS-in-tunnel mistakes; credential storage → OS keyring where available. **Fit: excellent** (arguably a P0 for an HTTP manager).

### 4.8 Structured log pipeline

- **Identity:** log API (levels, incremental fetch) + file-log option. Sources: API §log (lines 781–950: entry {id, message, timestamp(s), type bitmask 1/2/4/8}; params normal/info/warning/critical/last_known_id), Changelog 2.16.x (ban alerts, latency metrics), options wiki (execution log usage for email tests). Category ADV/UI.
- **What/Why:** Remote/diagnosed operation needs a queryable log: fetch new entries since an ID, filtered by severity; plus rotating on-disk log for daemon mode. qBt logs lifecycle events ("started", "listening", "options saved", auth bans).
- **Workflow:** open Log tab (or CLI `serve` console) → filter severity → auto-append via last-id polling (pairs with 4.1).
- **Internal behavior (verified):** ids are monotonic per-session; severity is a bitmask; peer-level sublog exists. Hypothesis: ring buffer with capped size; file sink with rotation by size/age.
- **UI/UX (reconstruction):** Log tab: severity checkboxes, text filter, auto-scroll toggle, copy button; entries timestamped with type-colored icons.
- **Clean-room spec for AFRAIM72:** in-memory ring (e.g., 5000 entries) + optional file sink (path, rotation by size with N backups); entry {seq, ts, level ∈ {debug,info,warning,critical}, topic ∈ {engine,auth,server,rss,scheduler,fs}, message, download_id?}; `GET /v1/log?since=SEQ&level=warning&topic=engine&limit=200`; CLI commands `log tail`, `log level`; security-sensitive fields masked; download lifecycle transitions logged at info; auth bans at warning; verification failures at critical. Accept: no unbounded memory; since-polling never duplicates; file rotation testable.
- **Priority P1, complexity Low-Med.** Dependencies: none major. Risks: log verbosity at scale → per-topic level knobs. **Fit: excellent.**

### 4.9 Completion automation: email notify, on-add hook, power actions

- **Identity:** mail prefs; autorun-on-add; shutdown/suspend/reboot when done; prevent-sleep. Sources: API prefs `mail_*` (300–307), `autorun_*` (308–309), options wiki (email details incl. port defaults and test-send; Power Management), releases 5.2.0 (reboot-on-complete). Category ADV.
- **What/Why:** Headless boxes need "tell me / power down when finished". Email supports SMTP with None/STARTTLS/SMTPS on 25/587/465 defaults, auth, multiple recipients with to/cc semantics, a test-send button whose failures land in the log. On-add hook complements the existing on-complete hook. Power actions gated by platform.
- **Workflow:** enable email → fill fields → "send test" → check log/inbox; enable "shutdown when downloads complete" → after queue drains, countdown/cancel window, then action.
- **Internal behavior (verified):** pref keys enumerate the whole matrix (incl. encryption type replacing ssl flag in newer versions; sender field; auth). Hypothesis: SMTP client built on stdlib; power action via OS APIs with graceful-cancel window.
- **UI/UX (reconstruction):** settings sections "Notifications" (email form + test button) and "On completion" (dropdown: none/log-off/suspend/hibernate/shutdown/reboot + confirmation).
- **Clean-room spec for AFRAIM72:** email: config {host[:port], encryption ∈ {none, starttls, smtps}, auth optional, from, to-list with semicolon-separated groups, subject template with placeholders ($name, $size, $category, $host), body template}; send on per-download or queue-drained completion (user-selectable); failures → warning log, never crash; test-send action. on-add hook: command + placeholders ($url, $name, $category) run async with 5 s timeout logged. power actions: config + arm-disarm via CLI/API; only trigger when queue has zero active/queued items for T minutes; cancel via any new add. Accept: dry-run mode for both; platform gating documented (Linux first).
- **Priority P2, complexity Med (email) / Low (hook) / Med (power).** Dependencies: 4.8 log; scheduler (avoid conflict: if scheduler will re-enable queue soon, skip shutdown). Risks: credential storage; accidental shutdown → require explicit opt-in + grace window. **Fit: good** (server-oriented; optional UI in serve mode).

### 4.10 Statistics extension (avg/peak/latency, session vs all-time)

- **Identity:** transfer/properties model + statistics dialog + request-latency metric. Sources: API §transfer info (dl/up speed+data session, rate limits, connection status), §properties (dl_speed_avg, up_speed_avg, time_elapsed, total_wasted), releases 5.3.0 (request latency in statistics dialog; cached stats), Changelog 2.16.x. Category UI/BW.
- **What/Why:** The status bar shows instantaneous rates; a statistics dialog shows session/all-time totals, averages and peaks; per-item properties include lifetime average speed and elapsed active time; a latency metric characterizes API responsiveness. AFRAIM72's /stats can level up cheaply.
- **Workflow:** open Statistics → grid: session (downloaded/uploaded/avg/peak) vs all-time (persisted), waste, active-time; per-download detail shows avg speed + active time.
- **Internal behavior (verified):** avg fields exist per item; "all-time" persists across sessions in qBt (hypothesis: cumulative counters file). Latency metric measured around sync requests (hypothesis: EMA).
- **Clean-room spec for AFRAIM72:** extend /stats with `{session:{bytes_down, bytes_up, time_active, avg_down, peak_down, avg_up, peak_up}, all_time:{bytes_down, bytes_up, since, items_completed, bytes_verified, retries, bytes_wasted_retries}}` where all_time persists via existing settings storage; per-download add `avg_speed` (bytes_done / active_seconds, active = not paused) and `peak_speed` (max 5 s window); `wasted_bytes` = bytes discarded by retry/failover; serve-mode exposes `api_latency_ms_ema`. Peak computation: sliding window on rate samples (1 s granularity, 60 s window). Accept: peak plausible under burst test; all-time survives restart; overhead <0.5% CPU.
- **Priority P2, complexity Low-Med.** Dependencies: existing stats; settings store. Risks: counter drift on crash → periodic flush (60 s). **Fit: excellent.**

### 4.11 Serve-completed-files + directory browsing + client-data store

- **Identity:** `torrents/downloadFile`, `app/getDirectoryContent` (with metadata fields), `clientdata/load|store`, save-path history. Sources: Changelog 2.16.0 (#24135), 2.11.8 (#22813), 2.13.1 (#23088), options wiki (path history len). Category BW/UI.
- **What/Why:** Turn the local control server into a light "remote access" surface: browse target folders (with size/mtime metadata), download finished artifacts through the server, and persist UI preferences (columns, filters, sort) server-side so any browser/extension gets the same view. Path-history (capped, e.g., 8–25 entries) powers autocompletion.
- **Workflow:** from phone browser → browse downloads dir → tap file → served with correct MIME/Range → pause-resume capable. UI stores prefs via client-data.
- **Internal behavior (verified):** directory listing endpoint supports metadata flag; client-data is a generic KV store; download endpoint accepts file index or path. Hypothesis: path sandboxing to configured roots is enforced (never assume arbitrary FS access).
- **Clean-room spec for AFRAIM72:** (a) `GET /v1/files?root=downloads&path=…` → entries {name,type,size,mtime}; sandbox: only configured save_roots; traversal rejected; hidden/dotfiles excluded by default. (b) `GET /v1/files/download?path=…` → streamed response with Range support (byte serving), Content-Disposition with safe filename; optional token-signed URLs so extension/bridge can hand links to the browser. (c) `GET/POST /v1/clientdata/{key}` KV (namespaced `ui.*`, 256 KB cap per key) persisted with settings. (d) save-path history ring (max 10) recorded on successful add. Accept: Range requests (0-, N-, M-N) pass fixture tests; no traversal; client-data round-trips.
- **Priority P2, complexity Low-Med.** Dependencies: serve mode; auth bundle 4.3. Risks: serving arbitrary user files → strict sandbox + auth; bandwidth contention with downloads → serve from same pacer? No: cap via 4.3 config. **Fit: excellent** (this is qBt's remote-access pattern adapted to HTTP artifacts).

### 4.12 Search-provider plugin architecture (design study)

- **Identity:** search plugin system. Sources: search-plugins wiki (plugin contract, stdout line protocol, helper functions, stdlib-only, install-from-URL), API §search (start/stop/status/results/delete; plugins list with {name, fullName, url, supportedCategories, version, enabled}; install/uninstall/enable/update; results pagination; job statuses), Changelog 2.16.1 (persisted search tabs; job pattern/category/plugins surfaced). Category ADV.
- **What/Why:** Extensible metadata search across sites without touching the core: each provider is an out-of-process engine; core runs it, parses a line protocol, aggregates results. Install from URL/file, enable/disable, update-all. For AFRAIM72 this generalizes "advanced search" into pluggable *HTTP source discovery* (e.g., search an archive site, an FTP index, a media library API) while keeping the core sandboxed from fragile scraping code.
- **Workflow:** search tab → query+category+enabled-providers → jobs run per provider with statuses (running/stopped/completed/timeout) → results rows {name, size, source-url, provider, extra link} paginated → "download" creates an AFRAIM72 download from the result URL.
- **Internal behavior (verified):** contract is: engine = file exposing url/name/categories; results printed one-per-line pipe-delimited (name percent-encoded to survive `|`); debug to stderr only; core helper functions fetch URLs; the core spawns processes and parses stdout; plugin version check; update mechanism replaces files. Hypothesis: per-job temp output; per-provider timeouts; concurrency capped.
- **UI/UX (reconstruction):** Search page: toolbar (query, category dropdown, provider multi-select), results table with provider column, status footer per job, context menu → Download/Copy URL; plugin manager dialog: list with enable checkboxes, version, update-all button, install-from-URL field.
- **Clean-room spec for AFRAIM72:** provider = executable (or script) invoked as `provider search <category> <query>`; protocol: JSON Lines on stdout `{title, url, size?, mime?, source, extra?}` (strict: anything else on stdout ignored; diagnostics on stderr); manifest discovery: `provider manifest` → {id, name, version, categories[]}; core enforces: per-provider timeout 30 s, output cap, no network restrictions beyond policy, run with env flag enabling proxy scope; registry dir per profile; API endpoints mirroring qBt's lifecycle (start/status/results/delete; install/enable/update) but with JSON schema versioning (`protocol: 1`). Security gate: signature or explicit user confirmation on install; providers never receive cookies unless user binds a cookie scope. Accept: sample provider (e.g., site-index HTML scraper) passes tests; a malicious/garbage stdout cannot crash core.
- **Priority P3 → RESEARCH. Complexity High.** Dependencies: 4.4 cookies (optional), 4.8 log. Risks: sandboxing arbitrary code; Python dependency on user machines; plugin ecosystem maintenance. **Fit: good but deferred** — build the JSON-lines contract into a design note first; ship in-process "smart sources" until demand justifies plugins.

---

## 5. Common-problem solutions

| Problem | qBittorrent approach (evidence) | Clean-room sketch for AFRAIM72 | Verdict |
|---|---|---|---|
| Stalled/slow downloads | Queueing ignores "slow" items (rate+inactivity thresholds) so they don't block the queue; speed graphs + wiki checklist for diagnosis; reannounce to trackers | Stall watchdog: no bytes for N s on any connection → tear down and reopen; if still stalled after K tries → failover to next mirror (existing ladder); item status `stalled` distinct from `failed`; "slow items don't block queue" → concurrency slots skip stalled items | **ADOPT** (watchdog+status) |
| Resume integrity | Periodic resume-data snapshots (default 3 min) + on exit; recheck-on-completion option for unreliable disks | Journal watermark already persists progress; add optional post-completion verification pass (already have checksum verify) + "verify after crash" flag on resume | **HAVE** (add crash-verify nuance if missing) |
| Duplicate handling | Detects same-content duplicates, logs the info-hash on duplicate add, revised duplicate-action labels, .torrent backups | Existing duplicate-URL policies (ask/numbered/resume/allow); add: log URL + policy decision on duplicate add; optional content-hash dedupe of completed files (sidecar hash DB) as RESEARCH | **HAVE** + log nuance |
| Disk space checks | Free space in status bar + add dialog; freeSpaceAt(path) API; pre-allocation option | §4.6 spec (pre-flight, periodic, pause-on-full, auto-resume) | **ADOPT** |
| Filename conflicts | Rename file/folder ops; enhanced filename validation (5.3); incomplete suffix avoids partial-name clashes | Sanitize (reserved chars, trailing dots/spaces, device names, max length per FS); collision policy per download: rename `name (1).ext` / overwrite / fail; case-insensitive FS check on add; keep `.part` marker | **ADOPT/PARTIAL-HAVE** |
| Proxy support | HTTP/SOCKS4/SOCKS5+auth, hostname lookup via proxy, scoping flags | §4.7 spec (profiles, scopes, test button, encrypted storage, failure classification) | **ADOPT** |
| Connection limits per torrent/host | Global and per-torrent connection caps; upload slots | Per-host limiter already implemented (learned soft limits); ensure global cap + per-download override exist | **HAVE** |
| Bandwidth scheduling | Global + alternative limits; scheduler (day set, from/to hh:mm); per-item limits; overhead-limiting toggles | Alt-speed + scheduler already exist; add per-download limit override field + "apply overhead to throttle" nuance optional | **HAVE** + small add |
| Statistics | Session/all-time totals, averages, peaks, waste; cached snapshot for dialog; latency metric | §4.10 spec | **ADOPT (extend)** |
| IP filter / blocklist | .dat/.p2p/.p2b import, auto-update URL, ban ranges, banned-IP list, ban alerts logged | Egress blocking: reject (no peers in HTTP model). Inbound: keep serve-mode ban list (4.3) | **REJECT** (egress) / **HAVE** (inbound) |
| Anonymous/privacy mode | Generic UA, no fingerprint broadcast, scope-limited info, paired with proxy-only mode | Privacy profile per host: generic UA string option, strip Referer/Origin, optional header allowlist, disable logging of identifying data; test action shows "what we send" | **ADOPT** (as privacy profiles) |
| Port conflict (listen) | Random port option; UPnP mapping | Serve mode: on bind failure → clear error naming the conflicting process (best-effort), optional `--port-auto` increment within range, log warning | **ADOPT** (tiny) |
| Sequential downloading | seq toggle + first/last-piece priority for preview | HTTP analog: `order=sequential` fetch mode + `first_last` window priority to enable partial preview; only if preview UX pursued | **RESEARCH** |
| Super seeding / swarm ops | libtorrent features | No swarm in HTTP; nothing to adopt | **REJECT** |
| WebUI abuse | Ban after failed logins; session timeout/count; CSRF/Sec-Fetch-Site; host validation; X-Forwarded-For distrust | §4.3 bundle | **ADOPT** |
| Feed hammering / RSS load | Exponential backoff for RSS refresh (5.3.0); per-feed refresh intervals | Backoff (1→2→4… capped, reset on success) on feed fetch errors; per-feed interval override | **ADOPT** (small) |

---

## 6. Risks and open questions

**Risks**
1. **API-compat trap:** once third parties build on AFRAIM72's serve API (extensions), breaking changes get expensive. Adopt qBt's versioning discipline from day one: semver'd API version endpoint, additive-only within a minor, changelog file in-repo, "endpoint does not exist" sentinel, 204-vs-200 convention documented.
2. **Auth bundle scope creep:** shipping keys + bans + whitelists invites misconfiguration lock-outs. Provide sane defaults, a CLI recovery override, and a self-test command.
3. **Cookie jar = credential store:** must decide persistence (encrypted-at-rest vs session-only) before IMPLEMENT; document ToS/privacy note in user docs.
4. **Proxy implementation risk:** TLS-through-CONNECT and socks5h DNS handling are easy to get subtly wrong; plan fixture tests against local mock proxies.
5. **Sync-diff correctness:** revision-history bugs produce ghost rows or missed deletions in the UI; property-test diff engine (fuzz add/remove/update sequences).
6. **Search plugins = code execution:** keep as design study; require manifest + explicit user install; consider declaring providers "untrusted, no cookie access by default".
7. **qBt doc drift:** the 5.0 API wiki page embeds a 4.x-era preference list; newer keys come from WebAPI_Changelog.md. Cross-check both before citing a specific pref key in specs.

**Open questions**
1. Does AFRAIM72 want a full cookie jar (4.4) or only per-download `Cookie:` header overrides first (smaller, 80% of value)?
2. Power actions (§4.9): Linux-first only, or gated per-OS with capability detection?
3. Should serve-completed-files (§4.11b) be token-signed URLs (better for browser handoff) or cookie-session-only (simpler)?
4. Is partial-preview streaming (§4.12 sequential analog) a real user request worth the engine reordering constraints, or a nice demo?
5. Subcategories and per-category settings (§3): adopt qBt's later evolution now (schema room) or defer until category UX feedback arrives?

**Verifier notes (P1 second role):** every §1 source was fetched and read in this session; license text quoted from the COPYING file itself (not from memory); API claims cite section/line anchors of the fetched documents; release-feature claims cite the atom feed entries for v5.2.0–v5.3.1. Items marked "hypothesis" are engineering reconstructions, clearly separated from verified doc facts. No qBittorrent code was read or copied for the specs; all specs are behavior-level clean-room.
