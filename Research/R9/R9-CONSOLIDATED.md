# R9-CONSOLIDATED — cross-review + code-verified decision list (Task R9-P4)

Reviewer/consolidator: pair P4 (cross-review + code verification). No product code written.
Basis: R9-P1 (qBittorrent, 30 candidates) · R9-P2 (MisterDM, 50) · R9-P3 (Ezoo/Ghost/Prism, 16) = 96 candidates,
each classified against the ACTUAL tree at `WORK/13-RUST-LIVE-EXPERIMENT/source/` (afraim72-core + afraim72-cli, gate 261 PASS, fmt/clippy clean, zero new deps, zero unsafe — PROGRESS-R8 §4.7).

Project laws enforced: (1) zero new crates; (2) HTTP-first — BT-only REJECT; (3) Linux-sandbox verifiable (tests + live local servers `tools/live_servers_r8.py` pattern); (4) bridge route naming follows existing style; (5) settings is SCHEMA v5 with one-way migration chain — new persistent fields ⇒ v6; (6) red/green tests, live runs reproducible.

---

## 1) Cross-review verdicts

### P1 (qBittorrent) — **SATISFIED**
- **13 spot claims re-verified against the archived raw sources in `_sources_r9p1/` — all confirmed:**
  1. Cookies get/set API with `expirationDate` → `webui-api-5.0.md:740-772` ✓
  2. `app/getFreeSpaceAtPathAction` → `webapi-changelog.md:129` ✓
  3. `web_ui_sessions_count_limit` → `webapi-changelog.md:68-69` ✓
  4. API key = `qbt_` + 28 random alphanumerics, 160-bit entropy → `wiki-apikey.md:12` ✓ (⚠ but `R9P1-candidates.json` R9P1-04 says "prefix+32 random chars" — the 32 is the TOTAL length incl. prefix; wording slip, fix before quoting).
  5. Sync `rid`/`full_update` semantics → `webui-api-5.0.md:964-1016` ✓
  6. `torrents/downloadFile` (2.16.0) → `webapi-changelog.md:109` ✓
  7. `rss/exportRules`/`importRules`/`cloneRule` → `webapi-changelog.md:45,115` ✓
  8. add-batch 202-when-pending / 409-when-nothing-added → `webapi-changelog.md:164-165` ✓
  9. Sec-Fetch-Site cross-site detection + X-Forwarded-For auth-bypass fix → `releases.atom:142,149` ✓
  10. `web_ui_max_auth_fail_count` / `web_ui_ban_duration` / 403-ban row → `webui-api-5.0.md:154,369-370` ✓
  11. proxy prefs keys (`proxy_type`/`proxy_ip`) → `webui-api-5.0.md:349-350,464` ✓
  12. `log/main?normal&info&warning&critical&last_known_id` → `webui-api-5.0.md:802` ✓
  13. RSS exponential backoff (5.3.0) → `releases.atom:141` ✓
- **Gap:** P1 did not re-check AFRAIM72 code before two of its "IMPLEMENT NOW" rows — caught here:
  `/rss/rules/clone|export|import` already exist (`bridge.rs:1376,1404,1417`) and `/queue` already has
  q/category/tag/state/min_size/max_size search (`bridge.rs:456-505`, `engine.rs:84-101`). Fixed in §2.
- Scope discipline good (BT rejected, egress blocklist rejected by P1 itself).

### P2 (MisterDM) — **SATISFIED with NEEDS-FIXES note**
- Behavior-level honesty is good: benchmark claims explicitly marked "not independently verified";
  hypothesis vs fact separated in deep specs; GPL adjacency handled clean-room.
- **NEEDS-FIXES (process):** raw fetched sources were NOT archived ("raw fetched files remain in /tmp
  scratch only", report tail) — unlike P1's `_sources_r9p1/`. Independent re-verification impossible.
  Next round: archive raws next to the report like P1.
- Open question 1 ("does resume send If-Range / record ETag+Last-Modified?") — **answered by this
  review: YES** (`httpdl.rs:139-147` Journal stores etag/last_modified; `httpdl.rs:2284-2286` sends
  If-Range; identity check + `ChangedOnServer` at `httpdl.rs:641-659`). MDM-006/F-resume refinements
  were designed against a gap that mostly doesn't exist.
- MDM-022 correctly credited the existing learned per-host limiter (unlike P3 — see below).
- Priorities broadly sensible for HTTP-first; tray/popups/sounds correctly GUI-tagged.

### P3 (Ezoo/Ghost/Prism) — **NEEDS-FIXES**
- Good work: "VibeSpeed" was independently re-checked (zero hits) and replaced by the verified
  "Automatic Speed Boost" — consistent with R8's own correction. Ezoo license constraint honored.
- **NEEDS-FIXES — three code-verification errors (candidates assumed missing what already exists):**
  1. **R9-P3-C4 (If-Range validators)** recommended with "Dependencies: journal schema addition" — the
     journal ALREADY stores etag+last_modified (`httpdl.rs:139-147`), If-Range IS sent on resume
     (`httpdl.rs:2284-2286`), and the file-changed flow exists (`ChangedOnServer`, `httpdl.rs:641-659`).
     ⇒ reclassify KEEP.
  2. **R9-P3-C5 (learned per-host limits)** says "AFRAIM72 has a *configured* per-host limiter" — R8-3
     already implemented LEARNING (403-after-success, resets, 429/503 soft halving):
     `HostLimiter.saw_success/record_forbidden/record_soft_limit/learned_cap` (`httpdl.rs:1396-1505`).
     ⇒ reclassify KEEP (only TTL-raise-on-success is a nuance left).
  3. **R9-P3-C16 (file-missing state)** — `State::Missing` exists (`engine.rs:44-46`) + `loss_report`
     (`engine.rs:1415`) + `GET /items/loss` (`bridge.rs:1566`). ⇒ reclassify KEEP.
- **Raw sources also not archived** (same process gap as P2).
- **Priority recalibration:** R9-P3-C1 (adaptive escalation) and R9-P3-C2 (range-response fallback) were marked
  P0. R9-P3-C2's corrupt-file PREVENTION already exists — current code refuses unverifiable 206 bytes by
  name (`httpdl.rs:2316-2328`); what's missing is graceful DEMOTION (resilience, not correctness)
  ⇒ P2. R9-P3-C1 is engine surgery on a queue that already redistributes dynamically ⇒ P2, behind the
  learned-cap interplay constraints C3's report itself lists (§6.5).

### Cross-report duplicates (merged in §2)
- Remote ZIP selective extraction: MDM-009 ≡ P3-C6. aria2 RPC: MDM-029 ≡ P3-C10. Proxy stack:
  R9P1-09 ≡ MDM-005 (+ P3 inventory). Learned caps: MDM-022 ≡ P3-C5. MCP: MDM-044 ≡ P3-C7.
  Stats persistence: R9P1-14 ≈ P3-C11. Self-update: R9P1-27 ≈ P3-C14. Power actions: R9P1-12 ≈
  MDM-012. Sequential/preview: R9P1-23 ≈ MDM-036. Naming hygiene: R9P1-19 ≈ MDM-007.
- Where duplicates disagree, the MERGED spec follows the more conservative one (e.g. proxy: manual
  HTTP first, PAC/SOCKS deferred — dep + complexity).

---

## 2) Code-verified classification — ALL 96 candidates

Legend: **ADD** missing · **IMPROVE** exists partially (what's missing is named) · **CHANGE** reframe ·
**KEEP** already equal/better (evidence cited) · **SKIP** out of scope/no value.
Evidence = file:line in `source/afraim72-core/src/` (functions named) or source URL.

| id | feature (short) | pair | class | evidence | final decision |
|---|---|---|---|---|---|
| R9P1-01 | Sync RID incremental state | P1 | ADD | no /sync route; only full `/queue` (bridge.rs:456) | **CHOSEN → R9-5** |
| R9P1-02 | List query model (sort/paging/ids) | P1 | IMPROVE | SearchQuery q/category/tag/state/min/max exists (engine.rs:84, bridge.rs:456); missing sort/limit/offset/ids + wire fields (size/error/dest absent from queue_json engine.rs:1033-1077) | **CHOSEN → R9-6** |
| R9P1-03 | Serve-mode security bundle | P1 | IMPROVE | Origin check (bridge.rs:380), HMAC gate + nonce replay + time window (bridge.rs:401-443) exist; NO failed-auth ban, NO rate limit, response headers only Content-Type/Length/Connection (bridge.rs handle_conn write path) | **CHOSEN → R9-8 (scoped)** |
| R9P1-04 | Bearer API keys | P1 | ADD | auth is HMAC-token only (bridge.rs:401); sha2 crate already present | LATER (R10; note key-len wording fix) |
| R9P1-05 | Per-domain cookie jar | P1 | ADD | zero "cookie" hits in httpdl.rs; no jar anywhere | **CHOSEN → R9-1** |
| R9P1-06 | Inspect-before-add | P1 | ADD | probe machinery exists (httpdl.rs:349 `probe`, 401 `probe_candidates`) but not exposed as a route | **CHOSEN → R9-9** |
| R9P1-07 | Free-disk awareness | P1 | IMPROVE | `disk_gate`+`free_space` pre-flight only (httpdl.rs:2446,2458, caller 629); missing periodic check/pause-on-full/auto-resume | **CHOSEN → R9-3** |
| R9P1-08 | Structured log pipeline | P1 | IMPROVE | events ring exists but capped 200, no seq/level/topic/download_id, NO wire route (engine.rs:230,421-437; bridge grep: only comment) | **CHOSEN → R9-4** |
| R9P1-09 | Proxy matrix | P1 | ADD | zero proxy/socks hits in httpdl.rs; ureq 2.12.1 `Proxy` supports http/https WITHOUT feature flags (registry proxy.rs:110-125; socks needs `socks-proxy` feature → new `socks` crate) | **CHOSEN → R9-7 (HTTP/HTTPS only; SOCKS=LATER needs dep)** |
| R9P1-10 | RSS rules export/import/clone + backoff | P1 | KEEP (rules part) | `bridge.rs:1376,1404,1417` clone/export/import already exist | KEEP; backoff + per-feed interval LATER (no feed store — `/rss/check` answers "Phase 3") |
| R9P1-11 | Email/SMTP notify | P1 | ADD | absent | LATER (dep-free SMTP client sizable; end-to-end not sandbox-verifiable) |
| R9P1-12 | Power actions on completion | P1 | ADD | absent | LATER (platform-gated; scheduler conflict design needed) |
| R9P1-13 | On-add command hook | P1 | ADD | `fire_on_complete` exists (engine.rs:829-900); on-add is a small clone | LATER |
| R9P1-14 | All-time stats + peak/avg | P1 | IMPROVE | `stats_json` session counters exist (engine.rs:781-827); no persistence/peak/avg | LATER (P3-C11 merge) |
| R9P1-15 | Serve completed files (Range) | P1 | ADD | bridge serves JSON only | LATER (strict sandbox + auth; R10) |
| R9P1-16 | Directory browsing + path history | P1 | ADD | absent | LATER |
| R9P1-17 | Client-data KV store | P1 | ADD | absent | LATER |
| R9P1-18 | Incomplete naming discipline | P1 | KEEP | staging `.a72part` + journal + `never_overwrite` (httpdl.rs:2395) + atomic rename on finalize (httpdl.rs:758,883) | KEEP |
| R9P1-19 | Filename validation hardening | P1 | IMPROVE | `file_name_from_url` maps illegal chars (httpdl.rs:2379-2394) but no reserved device names, no trailing-dot/space trim, no length cap | **CHOSEN → R9-10 (merged w/ MDM-007)** |
| R9P1-20 | Privacy profiles | P1 | ADD | no per-host UA/headers layer yet | LATER (lands naturally on R9-1 base) |
| R9P1-21 | Alternate frontend serving | P1 | ADD | absent | LATER (OPTIONAL) |
| R9P1-22 | Search plugins (out-of-proc) | P1 | ADD | absent | LATER (arbitrary-code surface; design study) |
| R9P1-23 | Sequential/streaming mode | P1 | ADD | absent | LATER (conflicts w/ work-stealing; preview UX undecided) |
| R9P1-24 | Speed graphs + refresh interval | P1 | SKIP | rendering is client-side; nothing server-side to own | SKIP (UI-only) |
| R9P1-25 | Copy/open affordances | P1 | IMPROVE | `dest`/path not exposed on wire today | Folded into R9-6 additive fields; rest is client-side SKIP |
| R9P1-26 | Portable mode `--profile` | P1 | IMPROVE | `--dl-dir` + settings path already parameterized (main.rs:573-576) | LATER (low value now) |
| R9P1-27 | Update checker | P1 | ADD | absent | LATER (opt-in default off) |
| R9P1-28 | Subcategories + per-category settings | P1 | KEEP/LATER | `CategoryCfg.parent` tree already exists (settings.rs:93; organize.rs:43 `validate_category_tree`) | KEEP (tree); per-category settings LATER |
| R9P1-29 | Egress IP blocklist | P1 | SKIP | no peers in HTTP model | REJECT (matches P1's own verdict) |
| R9P1-30 | BitTorrent-only mechanics | P1 | SKIP | out of scope by law | REJECT |
| MDM-001 | Content-type guard (no web pages as files) | P2 | ADD | no text/html handling anywhere in httpdl.rs | **CHOSEN → R9-2** |
| MDM-002 | Site rules engine (per-site UA/headers/...) | P2 | IMPROVE | no per-request headers/UA at all (httpdl `.set()` calls = Range/If-Range/Authorization only, httpdl.rs:358-2302) | **CHOSEN → R9-1 (base layer: per-download headers/cookies); full per-site table LATER** |
| MDM-003 | Browser-like identity fallback ladder | P2 | IMPROVE | needs headers layer first | LATER (after R9-1) |
| MDM-004 | Take over browser in-flight download | P2 | ADD | bridge /pair exists; capture-at-start = extension JS work | LATER (extension-heavy; ack-before-cancel law adopted in spec) |
| MDM-005 | Proxy stack (system/PAC/SOCKS4/5) | P2 | IMPROVE | see R9P1-09 | **CHOSEN → R9-7 (manual HTTP/HTTPS scope)**; PAC/system/SOCKS LATER |
| MDM-006 | Checksum discipline (hard user gate, soft server) | P2 | KEEP | hard gate `expected_sha256` (httpdl.rs:153,596-613) + soft `ChecksumNotice` (httpdl.rs:495, R8-1) exist | KEEP; nuance LATER: skip server checksum when Content-Encoding ≠ identity (gzip auto-decode false alarms), user-checksum clears warning |
| MDM-007 | Naming hygiene (reserved names etc.) | P2 | IMPROVE | see R9P1-19 | **CHOSEN → R9-10** |
| MDM-008 | Resume-capability indicator | P2 | IMPROVE | `ProbeInfo.resumable` exists (httpdl.rs:46) but not surfaced on wire | **Folded into R9-6/R9-9 additive fields** |
| MDM-009 | Remote ZIP preview | P2 | ADD | absent | LATER (needs inflate; no crate allowed → blocker "needs dep flate2-class"; STORED-only variant low value) |
| MDM-010 | Data cap N MB / H hours | P2 | IMPROVE | `QueueState.quota_gb` + `apply_quota` exist but are DEAD CODE — zero callers outside sched.rs tests (sched.rs:95-109, grep) | LATER (wire quota + rolling window + `waiting:data-cap` status) |
| MDM-011 | Queue concurrency + failure rotation | P2 | IMPROVE | thread spawned per add, no active cap (engine.rs:566); Queued state exists | LATER |
| MDM-012 | Scheduler power actions + wake | P2 | ADD | absent | LATER (= R9P1-12) |
| MDM-013 | Pop-up discipline (fullscreen defer) | P2 | SKIP | no GUI dialogs in headless product | SKIP (GUI-only) |
| MDM-014 | Tray panel | P2 | SKIP | no GUI | SKIP (GUI-only) |
| MDM-015 | Clipboard monitor | P2 | SKIP | `clipboard_exts` setting exists (settings.rs) but no monitor; clipboard needs OS dep | LATER (needs dep — clipboard crate) |
| MDM-016 | Link grabber v1 | P2 | ADD | absent | LATER (R10 candidate; .ef2/a72list inputs already exist) |
| MDM-017 | Capture-rule refinements | P2 | LATER | capture rules are extension-side JS | LATER |
| MDM-018 | Expired-link refresh (browser hand-back) | P2 | IMPROVE | URL change mid-flight exists (engine.rs:910 `request_url_change`, R8-4); browser-match flow missing | LATER (extension-heavy) |
| MDM-019 | Per-download overrides editable while stopped | P2 | IMPROVE | add-time overrides exist (mirrors/auth R8); edit-while-stopped absent | LATER (R9-1 adds headers/proxy overrides at add) |
| MDM-020 | Redownload safe replace | P2 | ADD | absent | LATER |
| MDM-021 | Slow-worker drop + re-plan | P2 | IMPROVE | dynamic chunk queue exists; per-chunk timing/replan absent | LATER (engine surgery; design note) |
| MDM-022 | Learned connection caps (auto exceptions) | P2 | KEEP | `HostLimiter` learning landed in R8-3 (httpdl.rs:1396-1505: `record_forbidden`/`record_soft_limit`/`learned_cap`/`seed_cap`) | KEEP (TTL-raise nuance optional) |
| MDM-023 | Archive integrity test | P2 | ADD | absent | LATER (depends on inflate) |
| MDM-024 | ZIP damaged-range repair | P2 | ADD | absent | LATER (depends on MDM-009) |
| MDM-025 | Per-connection live view | P2 | ADD | only per-item `conns` count on wire | LATER |
| MDM-026 | Idle-aware full-speed mode | P2 | SKIP | input-idle detection is desktop-only | SKIP |
| MDM-027 | Per-download speed limiter tab | P2 | KEEP | per-download cap exists: `speed_limit_kbps` stamped per download (httpdl.rs:165; engine.rs:537) | KEEP (live-edit UI LATER) |
| MDM-028 | DoH/DoT custom DNS | P2 | ADD | absent | LATER (needs resolver work; no silent-fallback law adopted) |
| MDM-029 | aria2 JSON-RPC compat | P2 | ADD | absent | LATER (= P3-C10; zero-dep feasible but scope) |
| MDM-030 | Automation API schema/idempotency | P2 | ADD | absent | LATER |
| MDM-031 | Theme system | P2 | SKIP | GUI | SKIP |
| MDM-032 | Keychain-backed secrets | P2 | KEEP | `SecretStore` AES-256-GCM key-file exists (secret.rs:27-75; SCHEMA 2) | KEEP (OS keychain would need dep; file fallback IS current law) |
| MDM-033 | Write pacing slow disks | P2 | ADD | absent | LATER |
| MDM-034 | Per-download active duration | P2 | IMPROVE | session stats exist; per-item active-seconds absent | LATER (ledger addition) |
| MDM-035 | LAN remote-control pairing page | P2 | ADD | absent | LATER |
| MDM-036 | Preview-while-downloading | P2 | ADD | absent | LATER (= R9P1-23) |
| MDM-037 | Extension popup recent downloads | P2 | SKIP | extension JS | LATER |
| MDM-038 | Image finder | P2 | SKIP | extension/page-scan | LATER |
| MDM-039 | Browser proxy hand-off | P2 | ADD | absent | LATER (depends on R9-7 + extension) |
| MDM-040 | Adapter binding kill switch | P2 | ADD | absent | LATER (platform XL) |
| MDM-041 | Site listing sources (page/FTP/HF/GH) | P2 | ADD | absent | LATER |
| MDM-042 | Extraction pipeline w/ guards | P2 | ADD | absent | LATER (guards spec adopted when extraction lands) |
| MDM-043 | Click'n'Load listener | P2 | SKIP | ecosystem-specific | REJECT (security pattern noted for future listeners) |
| MDM-044 | MCP server | P2 | ADD | absent | LATER (= P3-C7; after R9-5/R9-6 make the API stable) |
| MDM-045 | Headless/server mode | P2 | KEEP | `serve` IS headless (main.rs:564-604); env-driven categories = small LATER | KEEP |
| MDM-046 | Send-to-device | P2 | SKIP | XL niche | REJECT |
| MDM-047 | Debrid unlock pattern | P2 | SKIP | policy-sensitive niche (also R8 out-of-scope list) | REJECT |
| MDM-048 | Private-window download semantics | P2 | ADD | absent (extension-side) | LATER |
| MDM-049 | Per-download log events | P2 | IMPROVE | events have no download_id; no wire route | **Folded into R9-4 (download_id + /log)** |
| MDM-050 | Sounds + completion dialog | P2 | SKIP | GUI | SKIP |
| R9-P3-C1 | Adaptive connection escalation | P3 | IMPROVE | dynamic chunk queue redistributes; no speed-plateau escalation | LATER (P2 recalibrated; must respect learned caps + 429 stop; design note) |
| R9-P3-C2 | Range-response validation + demotion | P3 | IMPROVE | validation EXISTS — 206 without matching Content-Range refused by name (httpdl.rs:2316-2328; probe check 367) | LATER (missing only: consecutive-mismatch count → host flag "range-unreliable" + single-stream demotion; refuse-hard already prevents corruption) |
| R9-P3-C3 | Checkpoint ordering: fsync data before journal persist | P3 | IMPROVE | `save_journal` = write tmp + rename (httpdl.rs:2427-2434); ZERO fsync/sync_all in codebase (grep) | **CHOSEN → R9-11** |
| R9-P3-C4 | If-Range validators + file-changed flow | P3 | KEEP | Journal etag/last_modified (httpdl.rs:139-147) + If-Range sent (2284-2286) + identity_ok/ChangedOnServer (641-659) | KEEP (P3 wrongly assumed missing) |
| R9-P3-C5 | Learned per-host limits w/ TTL | P3 | KEEP | R8-3 landed learning (httpdl.rs:1396-1505) | KEEP (TTL-raise nuance optional) |
| R9-P3-C6 | Remote ZIP selective extraction | P3 | ADD | absent | LATER (= MDM-009; needs inflate dep) |
| R9-P3-C7 | MCP + scriptable CLI (no-delete invariant) | P3 | ADD | absent | LATER (opt-in; "agents never delete files" law adopted) |
| R9-P3-C8 | TLS-fingerprint emulation + presets | P3 | ADD | absent | REJECT for zero-dep law → LATER "needs dep (rquest-family client)" |
| R9-P3-C9 | Edit-in-place (live conns, cURL paste) | P3 | IMPROVE | URL change exists; live conn-count shrink/grow absent | LATER |
| R9-P3-C10 | aria2 RPC minimal surface | P3 | ADD | absent | LATER (= MDM-029) |
| R9-P3-C11 | Persistent daily statistics | P3 | IMPROVE | session stats only | LATER (= R9P1-14 merge) |
| R9-P3-C12 | Extension pairing repair/status | P3 | IMPROVE | /pair window exists; per-browser status/repair absent (needs browsers to verify) | LATER (port-fallback candidate-port idea noted) |
| R9-P3-C13 | Managed yt-dlp/FFmpeg self-update | P3 | IMPROVE | video.rs uses tools if present, no manager | LATER (video roadmap) |
| R9-P3-C14 | Updater policy (opt-in, never mandatory) | P3 | ADD | absent | LATER (= R9P1-27; Ezoo mandatory-silent pattern REJECTED as anti-pattern) |
| R9-P3-C15 | Extension right-click batch capture | P3 | SKIP | extension JS | LATER |
| R9-P3-C16 | File-missing state | P3 | KEEP | `State::Missing` (engine.rs:44-46) + `loss_report` (engine.rs:1415) + `GET /items/loss` (bridge.rs:1566) | KEEP (P3 wrongly assumed missing) |

Tally (final, machine-checked against R9-DECISIONS.json): **11 CHOSEN features (R9-1..R9-11) consuming 17 candidate rows** (two of them, MDM-002/MDM-005, also carry a deferred row for their residual scope) · deferred 82 = LATER 59 · KEEP 10 · SKIP 6 · KEEP/LATER 1 · REJECT 5 · FOLDED 1 · coverage = all 96 candidates (97 ids incl. the R9P1-10 rules/backoff split). Every row above carries exactly one classification; every id is dispositioned in R9-DECISIONS.json.

---

## 3) CHOSEN R9 IMPLEMENTATION SET (11 features, 3 pairs, zero new deps, sandbox-verifiable)

### Pair assignment + dependency order

Coordinator's file-ownership law (R8 §2 pattern):
- **Pair R9-A** owns `httpdl.rs` (+ engine_http tests): R9-2 → R9-1 → R9-10 → R9-11.
- **Pair R9-B** owns `engine.rs` query/log/sync surface + bridge READ routes: R9-4 → R9-6 → R9-5 → R9-9.
- **Pair R9-C** owns `settings.rs` + engine state machine additions + bridge gate/security: R9-8 → R9-3 → R9-7.

`DownloadOptions` is the shared hot struct — additive-field order is PINNED by cycles to prevent
collisions: cycle 1 R9-2 adds `allow_html`; cycle 2 R9-1 adds `headers`,`cookies`; cycle 3 R9-7 adds
`proxy_url`. Each field defaults to no-behavior-change. Cycles: **C1** = R9-2, R9-10, R9-4, R9-8;
**C2** = R9-1, R9-6, R9-5, R9-9, R9-3; **C3** = R9-7, R9-11 + cross-review + live run + gate.
Settings: ONLY R9-7 bumps SCHEMA_VERSION 5→6 (one-way migration v5→v6, pattern at settings.rs:239).

Dependency edges: R9-6 → R9-5 (sync delta uses the frozen field vocabulary); R9-2 → R9-1 (guard runs
after header application); R9-1 → R9-20-style per-site work (LATER); R9-4 → R9-3 (disk_full warnings
use leveled events); R9-5/R9-6 → future MCP/aria2 (LATER items unblocked by a stable API).

---

### R9-1 — Per-download headers + per-domain cookie jar (MDM-002 base + R9P1-05)
- **Owns:** httpdl.rs (apply headers/Cookie at request build), engine.rs (jar store + per-item header set), bridge.rs (routes), secret.rs (persistence hook).
- **Signatures (sketch):**
  - `DownloadOptions { pub headers: Vec<(String,String)>, pub cookies: Vec<CookieEntry>, .. }` (additive, Default = empty)
  - httpdl: `fn apply_extra_headers(req: RequestBuilder, opts: &DownloadOptions, host: &str, jar: Option<&CookieJar>) -> RequestBuilder` — jar entries matched by registrable-domain suffix + path prefix + not expired; `Cookie:` merge rule: jar first, explicit header wins.
  - engine: `pub struct CookieJar { entries: Vec<CookieEntry> }` with `match_for(url)`, `absorb(set_cookie: &str, url)`, `prune(now)`; persisted via SecretStore key `"cookie_jar"` (encrypted-at-rest — no settings change).
  - Set-Cookie from responses absorbed mid-flight unless entry marked frozen.
- **Settings impact:** NONE (SecretStore persistence; avoids v6 churn).
- **Bridge routes:** `POST /add` gains optional `headers: {name:value}` + `cookies:[{name,value,domain,path,expires}]`; `GET /cookies`, `POST /cookies/add`, `POST /cookies/remove` (HMAC-gated; values masked in any response/log).
- **Tests (8, red/green names):** `engine_http::custom_headers_reach_server`, `engine_http::cookie_jar_applied_on_request`, `engine_http::cookies_never_sent_cross_host`, `engine_http::set_cookie_refresh_updates_jar`, `engine::cookie_jar_expiry_prunes_entries`, `engine::cookie_jar_subdomain_match`, `bridge_gate::add_with_headers_and_cookies_wire`, `engine::no_cookie_values_in_events`.
- **Live-run:** local server that asserts/echoes `User-Agent`/`Cookie` (extend tools/live_servers_r9.py); add with jar → server sees cookie; second add absorbs Set-Cookie.
- **Acceptance:** subdomain matching; expiry pruning; no cross-host leakage; secrets never echoed (existing no-echo law, honesty_gate precedent); zero behavior change when both empty.
- **Risks:** credential-at-rest (mitigated: SecretStore AES-GCM); header injection via CRLF → validate header names/values (reject CR/LF by name).

### R9-2 — Content-type guard: never save a web page as the file (MDM-001)
- **Owns:** httpdl.rs (classify + abort), engine.rs (named failure surfacing), bridge.rs (`allow_html` flag).
- **Signatures:** `enum PayloadClass { File, WebPage }`; `fn classify_payload(content_type: Option<&str>, first_chunk: &[u8]) -> PayloadClass` (pure, unit-tested); `DownloadOptions.allow_html: bool` (default false = guard ON). Abort with `DlError::WebPageInsteadOfFile` BEFORE writing any bytes to the final staging path (first-chunk check; header check immediate).
- **Settings impact:** none (per-download override only).
- **Bridge:** `/add` optional `"allow_html": true` bypass; failure text carries "open the page in the browser and re-capture" advice; item error string names `web-page-instead-of-file`.
- **Tests (5):** `engine_http::html_200_refused_web_page_instead_of_file`, `engine_http::html_as_octet_stream_sniffed`, `engine_http::binary_missing_content_type_passes`, `engine_http::allow_html_override_saves_page`, `bridge_gate::web_page_failure_surfaces_named_error`.
- **Live-run:** raw server returns 200 `text/html` with attachment-looking filename → add → named failure, zero bytes on disk; retry with allow_html → file saved.
- **Acceptance:** (a) no bytes written on refusal (b) legit binary with missing content-type passes (c) sniffing only when content-type absent or octet-stream (d) user-supplied expected_sha256 skips the guard (checksum match ⇒ intended file).
- **Risks:** false positives on .txt/.xml downloads — guard limited to html/xhtml + confident markup sniff; per-download override documented.

### R9-3 — Free-disk periodic guard: pause-on-full + auto-resume (R9P1-07)
- **Owns:** httpdl.rs (mid-flight check + named error), engine.rs (status + resume watchdog), bridge.rs (/stats line).
- **Signatures:** httpdl: write loop checks `free_space(dest)` every N MB written (constant, e.g. 256 MB) or every 10 s; on `free ≤ low_watermark` → `DlError::DiskFull` (named, item FAILED→ paused-not-failed: engine marks state `Paused` with error `"disk-full"`). engine: a lightweight watchdog (checks on progress events / resume_all) retries `disk-full` items when `free_space` recovers above watermark + margin. `disk_gate` stays for add-time pre-flight (httpdl.rs:629 unchanged).
- **Settings impact:** none (constants; documented).
- **Bridge:** `/stats` gains honest `"disk_free_bytes"` (None → absent, never invented); item JSON error text `disk-full`.
- **Tests (5):** `engine_http::disk_full_named_error_mid_flight` (stubbed free-space provider), `engine::disk_full_item_pauses_not_fails`, `engine::disk_full_auto_resumes_when_space_recovers` (stub), `engine_http::unknown_free_space_warns_once_continues`, `bridge_gate::stats_reports_disk_free_line`.
- **Live-run:** injectable free-space provider (test seam) + live /stats disk line against real FS; honest warn-once on exotic mounts (None).
- **Acceptance:** pause within one check interval; auto-resume works; no spurious pause when free space unknown; never blocks add (pre-flight unchanged).
- **Risks:** fuse/quota lies → cap checks, warn once (P1's own mitigation); watchdog must not busy-loop (event-driven only).

### R9-4 — Structured log pipeline + `/log` route (R9P1-08 + MDM-049)
- **Owns:** engine.rs (Event upgrade), bridge.rs (route).
- **Signatures:** `Event { seq: u64, ts_unix: u64, level: Level (debug|info|warning|critical), topic: Topic (engine|auth|server|rss|scheduler|fs), download_id: Option<String>, text: String }` — additive to existing kind ("sys"/"dl"/"err" stays as legacy mapping, no wire break). Ring cap raised 200 → 2000 (constant). `engine.log leveled(kind→level/topic)` keeps old signature as wrapper. `pub fn log_since(&self, since_seq: u64, level_min: Option<Level>, limit: usize) -> Vec<&Event>`.
- **Settings impact:** none.
- **Bridge:** `GET /log?since=SEQ&level=warning&limit=200` → `{ok, events:[...]}`; monotonic seq; security-sensitive values already excluded by no-echo law (add explicit test).
- **Tests (7):** `engine::events_have_monotonic_seq`, `engine::log_since_returns_only_new`, `engine::log_level_filter`, `engine::log_topic_and_download_id`, `engine::events_ring_cap_bounded_2000`, `engine::no_secrets_in_events`, `bridge_gate::log_route_since_wire`.
- **Live-run:** drive a download live; `/log?since=` polling returns exactly the new entries; ban/auth events (R9-8) appear at warning level.
- **Acceptance:** since-polling never duplicates/skips; bounded memory; old consumers unaffected (legacy kinds preserved).
- **Risks:** verbosity → per-topic level knobs deferred; masking covered by law + test.

### R9-5 — `/sync?rid=` incremental state (R9P1-01)
- **Owns:** engine.rs (revision + diff), bridge.rs (route). **Depends on:** R9-6 (field vocabulary frozen first).
- **Signatures:** engine: `revision: AtomicU64` bumped on every mutation (spawn/pause/resume/remove/rename/category/tags/done/fail); per-item `dirty: AtomicBool` cleared on snapshot; `pub fn sync_snapshot(&self) -> (u64 /*rid*/, Value /*full*/)`, `pub fn sync_delta(&self, since_rid: u64) -> Value` → `{rid, full:false, items:{id:{changed fields}}, removed:[ids], server_state:{active_count, disk_free_bytes, speed_total}}`; stale/unknown rid → `full:true` (no history buffer in v1 — rid < current-1 forces full; simple + correct; bounded history is a LATER nuance).
- **Settings impact:** none.
- **Bridge:** `GET /sync?rid=N` (route style matches /queue; HMAC-gated).
- **Tests (7):** `engine::sync_full_snapshot_returns_rid`, `engine::sync_delta_only_changed_fields`, `engine::sync_removed_listed_on_delete`, `engine::sync_stale_rid_returns_full`, `engine::sync_two_clients_interleave_rids`, `engine::sync_unchanged_state_tiny_response`, `bridge_gate::sync_route_wire`.
- **Live-run:** two clients (bridge_client_live_r8.py pattern) poll at different rids; delta responses shrink to ~200 B when idle.
- **Acceptance:** no ghost rows/missed deletions (mutation ⇒ revision bump pinned by tests); full fallback on stale rid.
- **Risks:** races journal vs snapshot → snapshot under items lock (existing pattern); property-style sequence tests instead of fuzz this round.

### R9-6 — List query model upgrade (R9P1-02 + MDM-008 + R9P1-25)
- **Owns:** engine.rs (SearchQuery + queue_json_filtered), bridge.rs (/queue params).
- **Signatures:** `SearchQuery { .., sort: Option<SortKey>, dir: Option<Dir>, limit: Option<usize>, offset: Option<usize>, ids: Option<Vec<String>> }`; `SortKey = name|state|size|progress|speed|position` (closed vocabulary; unknown → named 400); ids take precedence over filters; stable insertion order preserved. Wire fields ADDED to item JSON: `bytes_done`, `bytes_total`, `error`, `dest`, `resumable` (from probe knowledge when present; absent otherwise), `url` — additive only (existing keys unchanged; pinned by bridge tests).
- **Settings impact:** none.
- **Bridge:** `/queue?sort=..&dir=asc|desc&limit=..&offset=..&ids=a|b|c` (pipe-multi-ID matches /a72list style).
- **Tests (6):** `engine::queue_sort_each_key`, `engine::queue_sort_dir_desc`, `engine::queue_limit_offset_stable_pagination`, `engine::queue_ids_precedence_over_filters`, `bridge_gate::queue_unknown_sort_400`, `bridge_gate::queue_new_fields_additive`.
- **Live-run:** live queries over a real queue; pagination stable while an add runs concurrently.
- **Acceptance:** every UI filter maps to one query without client-side filtering; negative offset unsupported → named 400 (documented; qBt's negative-offset sugar skipped).
- **Risks:** vocabulary drift → closed enum + doc table in BRIDGE-API.

### R9-7 — HTTP/HTTPS proxy support (R9P1-09 + MDM-005 scoped)
- **Owns:** settings.rs (v6), httpdl.rs (agent construction), engine.rs (stamp), bridge.rs (/settings/proxy). **CYCLE 3 only** (after R9-1 merges — DownloadOptions edit order pinned).
- **Signatures:** `DownloadOptions.proxy_url: Option<String>` (default None); httpdl: when Some, build the agent with `ureq::Proxy::new(url)` (verified available in ureq 2.12.1 WITHOUT extra features for http/https schemes — registry `ureq-2.12.1/src/proxy.rs:110-125`; socks* requires the `socks-proxy` feature → new `socks` crate → OUT by law 1). Settings: `proxy_url: Option<String>` default None; `validate_proxy_url` (scheme must be http/https, host non-empty) → named load error, pattern = validate_duplicate_policy. Engine stamps effective proxy onto every download (single source of truth, same as speed_limit stamping engine.rs:537).
- **Settings impact:** **SCHEMA v5→v6** — one-way migration adds `proxy_url: null` (settings.rs migrate_value chain; refuse-newer law kept). FLAGGED per law 5.
- **Bridge:** `POST /settings/proxy` (pattern of /settings/duplicate-policy bridge.rs:1811); `/add` optional `"proxy_url"` per-download override.
- **Tests (6):** `settings::migration_v5_to_v6_adds_proxy_url`, `settings::proxy_url_validation_named`, `engine_http::download_through_local_connect_proxy`, `engine_http::proxy_unreachable_fails_fast_named`, `bridge_gate::settings_proxy_route_wire`, `engine::proxy_none_default_unchanged`.
- **Live-run:** tools/live_servers_r9.py gains a minimal raw CONNECT proxy (accept CONNECT, tunnel TCP); download an http:// target through it; assert server saw the proxy's connection; kill proxy → named failure, resume after restart.
- **Acceptance:** zero behavior change with None; proxy visible at the proxy; failure classified (proxy-down vs origin-down surfaced in attempt trail); **SOCKS/PAC/system = LATER (needs dep)** documented.
- **Risks:** credentials in proxy URL → never logged (no-echo law); per-agent construction cost acceptable (download-lifetime agents).

### R9-8 — Serve-mode auth hardening: ban + rate limit + security headers (R9P1-03 scoped)
- **Owns:** bridge.rs (gate layer + response writer). Independent of all other features.
- **Signatures:** bridge: `AuthGuard { failures: Mutex<HashMap<Ip, (u32, u64)>>, bans: Mutex<HashMap<Ip, u64>> }` — after N failed HMAC/missing-auth within window W (constants, e.g. 5 / 300 s) → 403 `banned` until T (e.g. 600 s); in-memory only (restart clears — documented recovery, no lock-out foot-gun since loopback operators restart the process). Response writer gains `X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer` on EVERY response incl. errors. `/pair` stays exempt from ban (pairing window law bridge.rs:380). Session timeout/count/cookies deliberately N/A — the bridge is stateless HMAC (documented divergence from qBt's cookie-session model; qBt items that assume sessions are out of scope).
- **Settings impact:** none (constants).
- **Bridge:** no new route (optionally `GET /ping` remains unauthenticated but rate-limited by ban table? — NO: ping stays open, ban counts only auth failures on gated routes).
- **Tests (6):** `bridge_gate::ban_after_n_failed_signatures`, `bridge_gate::ban_expires_after_window` (injectable clock), `bridge_gate::security_headers_on_every_response`, `bridge_gate::pair_route_exempt_from_ban`, `bridge_gate::good_auth_unaffected_while_other_ip_banned`, `bridge_gate::ban_counts_only_auth_failures`.
- **Live-run:** scripted bad-token burst → 403 banned; valid token still works from "other" source (bind two local IPs); headers present on every response (curl -i).
- **Acceptance:** OWASP-style probes (missing auth, replay, bad time, garbage signature) counted; X-Forwarded-For never consulted (no such code — pinned by test asserting absence).
- **Risks:** locking out a legit client under shared NAT IP → window/threshold tuned + restart recovery documented.

### R9-9 — `POST /inspect` pre-download metadata (R9P1-06)
- **Owns:** bridge.rs (route; reuses existing probe — read-only on httpdl).
- **Signatures:** `POST /inspect {url, mirrors?}` → engine calls `probe`/`probe_candidates` (httpdl.rs:349/401) and returns `{ok, final_url, status, size, accept_ranges, resumable, content_type, etag_present, last_modified_present, suggested_name (file_name_from_url), mirrors_tried, free_space_bytes (downloads dir, honest null)}`. Named 400s for bad URL; named failure body when probe fails. Never writes files (no staging, no journal). No caching in v1 (stateless; cache = LATER).
- **Settings impact:** none.
- **Tests (5):** `bridge_gate::inspect_returns_probe_metadata`, `bridge_gate::inspect_includes_free_space_and_name`, `bridge_gate::inspect_bad_url_400_named`, `engine_http::inspect_never_writes_files`, `bridge_gate::inspect_includes_resumable`.
- **Live-run:** inspect against raw file server + against the html server (R9-2) — content_type makes the web-page case visible BEFORE add.
- **Acceptance:** inspect never starts a download; response carries everything the add dialog needs.
- **Risks:** servers rejecting probe → named failure with attempt trail (existing ladder), no silent fallback.

### R9-10 — Filename hygiene hardening (MDM-007 + R9P1-19)
- **Owns:** httpdl.rs (`file_name_from_url` hardening), engine.rs (`numbered_name` interplay unchanged).
- **Signatures:** `fn sanitize_file_name(name: &str) -> String`: existing illegal-char map (httpdl.rs:2386-2393) + Windows reserved device names (CON PRN AUX NUL COM1-9 LPT1-9, case-insensitive, also `CON.ext`) → prefixed `file_`; trailing dots/spaces trimmed; control chars stripped; length capped 255 (utf-8 boundary-safe truncation keeping extension); applied at `file_name_from_url` and at bridge-supplied `name` (`/add`, `/items/name` keeps display-name freedom — only FILE names are hardened).
- **Settings impact:** none.
- **Tests (6):** `httpdl::reserved_device_names_sanitized`, `httpdl::trailing_dot_space_trimmed`, `httpdl::control_chars_stripped`, `httpdl::name_length_capped_255_utf8_safe`, `engine::numbered_name_still_bumps`, `engine_http::final_name_uses_hardened_name`.
- **Live-run:** add a URL ending in `con` / long >255 name → on-disk file uses sanitized name; collision numbering unchanged.
- **Acceptance:** Linux behavior unchanged for normal names; Windows-hostile names become portable (prepared–not-verified for NTFS via pure-function tests, law 3).
- **Risks:** over-sanitizing legit names (e.g. "aux") — reserved list is exactly the Windows device set; documented.

### R9-11 — Checkpoint ordering invariant: fsync before journal persist (R9-P3-C3)
- **Owns:** httpdl.rs (journal save/load path only).
- **Signatures:** data write path: `File::sync_data()` (or sync_all on finalize) BEFORE `save_journal` appends/renames; `save_journal` gains tmp-file `sync_all()` before rename; load path: ignore/truncate journal segments whose end exceeds a validated data length (journal never claims bytes not on disk). Ordering documented in module header (matches Prism's invariant, clean-room).
- **Settings impact:** none.
- **Tests (4):** `engine_http::journal_save_follows_data_flush` (seam-verified ordering), `engine_http::journal_tail_beyond_data_ignored_on_load`, `engine_http::resume_after_simulated_crash_sha_correct` (existing pattern extended), `engine_http::fsync_cadence_does_not_break_pace` (perf sanity).
- **Live-run:** kill -9 the CLI mid-download (reproducible scenario in live script), restart, resume → SHA-256-correct file; journal never ahead.
- **Acceptance:** crash-injection: replayed state ≤ durable bytes; throughput impact bounded (fsync at ≥1 s cadence or N MB).
- **Risks:** fsync cost on slow disks → cadence batching; exotic FS without fsync semantics → best-effort documented.

### Estimated totals
Tests: R9-1:8 · R9-2:5 · R9-3:5 · R9-4:7 · R9-5:7 · R9-6:6 · R9-7:6 · R9-8:6 · R9-9:5 · R9-10:6 · R9-11:4 = **65 new tests** (gate target: 261 → ~326 PASS, fmt/clippy clean, zero deps, zero unsafe).
Live run: L51..L60 scenarios extending `tools/live_servers_r9.py` (html server, cookie-echo server, raw CONNECT proxy, crash-resume script).

---

## 4) Risks (round-level)

1. **DownloadOptions merge order** — three features add fields across cycles; the pinned order (R9-2 → R9-1 → R9-7) + additive-Default law is the mitigation; coordinator enforces at cycle gates.
2. **Settings v6** — only R9-7 migrates; keep the one-way refuse-newer law and value-first defaults (pattern already proven v1→v5).
3. **R9-5 diff correctness** — ghost rows/missed deletions are the classic failure; mutation⇒revision-bump is pinned by tests; full-fallback on stale rid keeps clients honest without a history buffer.
4. **Proxy subtleties** — CONNECT + TLS through proxy is the classic foot-gun; live scenario uses plain-http through CONNECT first; TLS-through-proxy on real networks = prepared–not-verified.
5. **Ban lockout** — in-memory bans + documented restart recovery; threshold/window constants conservative; /pair exempt.
6. **Cookie sensitivity** — values never logged/echoed (existing no-echo law + new test); encrypted at rest via SecretStore; ToS caution documented in user docs.
7. **Content-type false positives** — guard limited to html/xhtml + confident sniff; checksum-match bypass; override flag.
8. **ureq Proxy availability** — verified in the vendored 2.12.1 (http/https schemes ungated); a Cargo update drifting this must be caught by the compile gate (it is — socks paths don't compile without the feature, and we never reference them).
9. **Scope guard** — everything P2/P3-class (escalation C1, demotion C2, ZIP, aria2, MCP, per-site rules table, data-cap wiring) is explicitly LATER with design constraints recorded here, so R10 inherits decisions, not open questions.
