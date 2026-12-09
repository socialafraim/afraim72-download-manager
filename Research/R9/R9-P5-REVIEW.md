# R9-P5-REVIEW — cross-review pair P5 (Task R9-P5-REVIEW)

Reviewer: pair P5 (read-only on product code; defects documented, not fixed).
Scope: contract `research-internal/R9-CONSOLIDATED.md` §3 + amendments in `WORK/PROGRESS_LOG.md` §3-ب
(CookieJar types live in httpdl · numbered_name test moved to r9_gate · sync delta = changed ITEMS not fields);
implementation in `WORK/13-RUST-LIVE-EXPERIMENT/source/` (afraim72-core src + tests + afraim72-cli).

## Independent verification (my own runs, PATH=/home/z/.cargo/bin, CARGO_TARGET_DIR=/tmp/my-project/r9-target)

- `cargo test` (whole workspace): **350 PASS / 0 FAIL** — 340 core (unit 106 · auto 18 · bridge_gate 58 ·
  commit 3 · engine_gate2 21 · engine_http 39 · honesty 11 · misc 6 · org 13 · r8_engine_gate 11 ·
  r9_gate 34 · rssrules 20) + 10 cli. Coordinator claim confirmed.
- `cargo fmt --check` exit 0 · `cargo clippy --all-targets -- -D warnings` clean.
- One flake OBSERVED once (my first scoped run): `bridge_gate::port_hop_is_announced_never_silent_d19`
  failed under parallel execution (both binds landed 7272 — a sibling released the port between the
  occupier attempt and `bridge::bind`). Passes in isolation and in the full-workspace run. Pre-existing
  R8-era test; recorded as D9, not an R9 regression.

---

## 1) Verdict table per feature

| Feature | Verdict | Key evidence |
|---|---|---|
| R9-1 headers+cookies | **SATISFIED** | Types in httpdl per amendment: `CookieEntry`/`CookieJar` httpdl.rs:350-436; `match_for` scope law (suffix dot-boundary httpdl.rs:499-506, path prefix 448, expiry 449); cross-domain absorb guard httpdl.rs:534-540 (whole entry refused, unit-tested 4155-4180); apply at EVERY request build of both write paths httpdl.rs:1011-1049 + 3325-3328 + 2954-2966; explicit `Cookie` header override httpdl.rs:1018-1025; absorb mid-flight both paths httpdl.rs:1056-1062/2977/3366; SecretStore persistence engine.rs:2788-2858, key `cookie_jar`, masked list `***` engine.rs:2863-2882; arities preserved: add/add_checked delegate (engine.rs:866-910), extras additive `add_checked_with` 924-941; bridge routes /cookies·/cookies/add·/cookies/remove bridge.rs:1131-1167; wire tests engine_http.rs:1356-1540 + bridge_gate.rs:1806-1931 incl. no-echo |
| R9-2 content guard | **SATISFIED** | `classify_payload` pure httpdl.rs:3687-3703 (html/xhtml decisive; sniff only absent/octet-stream/bare token; look-alike tags rejected 3654-3677); header verdict BEFORE staging httpdl.rs:1341-1356; chunk-0 sniff before write 3421-3435; single-stream first-read sniff 3023-3044; refusal aborts all workers, no requeue 2735-2751; zero-bytes cleanup named 1537-1545; bypasses allow_html + expected_sha256 1346-1349; named error text carries the advice 145-152; tests engine_http.rs:1172-1300 incl. expected_checksum_bypasses_guard |
| R9-3 disk guard | **NEEDS-FIXES(minor)** | Seam httpdl.rs:1073-1153 (256 MiB/10 s cadence 885-890; first write consulted 1118-1119; None warns ONCE 1130-1139; abort BEFORE the pending write 1108-1112); DiskFull→Paused never Failed engine.rs:1225-1240/1436-1450; watchdog hysteresis engine.rs:400-404, tick 2550-2636; /stats disk_free engine.rs:1569-1572; tests r9_gate.rs:1125-1198, engine_http.rs:1541-1662. **D1**: no idle trigger (see defects) **D2**: /stats null vs contract "absent" |
| R9-4 log pipeline | **SATISFIED** | Event +seq/level/topic/download_id engine.rs:225-240; seq assigned UNDER the events lock engine.rs:805-821 (order == seq order, test r9_gate.rs:56-91); ring 2000 190/818-821 (bounded test 221-244); legacy `log()` wrapper keeps kind mapping engine.rs:783-789; log_since cursor/level/limit engine.rs:831-858; bridge GET /log with named 400s bad-since/bad-level/bad-limit bridge.rs:1039-1095 + wire test 1509+; no-echo test r9_gate.rs:331-362. Note D10 (bridge emits no Auth-topic events yet) |
| R9-5 /sync | **SATISFIED** | Amendment honored: delta = changed ITEMS as full item JSON, recorded engine.rs:2650-2657; revision AtomicU64 bumped on every mutation, never on progress (2638-2637 list of call sites incl. add/pause/resume/remove/rename/category/tags/done/fail/url-change/adopt/import/restore); removed ring cap 500 engine.rs:538-540/2507-2515; stale/future/0 rid → full 2673-2699; server_state honest (disk_free omitted when None 2714-2715, speed = summed real bps); route GET /sync?rid= bridge.rs:1097-1111; tests r9_gate.rs:990-1123 incl. two-client interleave + bridge sync_route_wire 1734-1774 |
| R9-6 query model | **SATISFIED** | Closed SortKey/Dir enums engine.rs:152-177; ids precedence given-order engine.rs:1948-1958; stable ties (sort_by + Position = insertion index 2951-2982); Size defaults Desc 1968-1976; limit/offset/limit=0/offset-past-end 1987-1993; additive item fields engine.rs:2017-2039 (dest null honest, error/resumable conditional on real data); named 400s bad-sort/bad-dir/bad-limit/bad-offset bridge.rs:734-805; legacy envelope pinned {ok,items} test bridge_gate.rs:1704-1732; unknown-ids-match-nothing bridge 1678-1702 |
| R9-7 proxy | **SATISFIED** | SCHEMA v6 = 27; migration v5→v6 injects null settings.rs:405-416; refuse-newer kept 266-271 + v7-refused test r9_gate.rs:1496-1507; ONE validation law across 3 gates (settings.rs:43-77 = engine add-time 1032-1036 = httpdl validate_proxy_url 946-985); per-download proxy built once, rides probe+mirrors+chunks+single-stream+digest-retry+sidecar httpdl.rs:1244-1249/1762-1770/2645/2940-2948/1931-1935/2453; engine stamps effective proxy on every spawn/resume engine.rs:1081-1083/1349-1355; BadProxy pre-everything 1234-1236; socks named-rejected; proxy-unreachable classification 995-1001; no-echo: mask_proxy_url bridge.rs:2577-2592, reasons never quote URL, /settings/proxy masked GET/POST bridge.rs:2327-2374; tests r9_gate.rs:1430-1715 + engine_http.rs:1779-1918 + bridge_gate.rs:2084-2341 |
| R9-8 auth hardening | **SATISFIED** | AuthGuard 5/300/600 bridge.rs:203-209; in-memory only (documented recovery 215-218); /pair exempt (handled before ban gate 513-546), /ping open + never counted 590-607; success resets 662-666; injectable clock + peer-key test seams 256-270 (public for integration tests — named 265-268); SECURITY_HEADERS single writer bridge.rs:420-422 + 490-493 (every response incl. 401/403/404/ping, test 1311-1336); X-Forwarded-For never consulted, pinned bridge_gate.rs:1461-1500; tests bridge_gate.rs:1240-1500 |
| R9-9 /inspect | **SATISFIED (minor D3)** | Read-only probe reuse engine.rs:2745-2778 (probe_candidates, 0 mirrors → mirrors_tried 0 honest); NEVER writes (empty-dir test r9_gate.rs:1368-1399); never bumps revision (test pins 1396-1398); resumable knowledge flows to queue read only for matching URL 2751-2759 + test 975-985; suggested_name = download path naming rule 2769-2771; honest gap documented: inspect NOT proxied (engine.rs:2735-2744) — download path is, signature limitation named, not guessed around. D3: 200 body lacks contract's `ok` key; `size` → `size_bytes` |
| R9-10 name hygiene | **SATISFIED** | sanitize_file_name httpdl.rs:3785-3812: 22 reserved names (3773-3776, stem-before-first-ext 3793-3798), trailing dot/space repeated trim 3792, control chars C0+DEL 3787-3790, 255-BYTE cap utf8-safe with extension kept 3817-3843, fallback `download`; wired into file_name_from_url 3483 (display names untouched per law — /items/name display freedom preserved); numbered_name unchanged engine.rs:375-391 + moved test in r9_gate.rs:367-425 (amendment honored); unit tests httpdl.rs:3929-4069 |
| R9-11 checkpoint ordering | **SATISFIED (minor D6)** | save_journal = tmp→sync_all→rename httpdl.rs:3551-3562 (atomic publish; test 4394-4450); segmented checkpoint syncs staged file BEFORE persist 2811-2826; TERMINAL checkpoints sync unconditionally 2879-2897; single-stream cadence syncs 3086-3093; load path clamps journal tails beyond disk + names "journal-tail-beyond-data" 3519-3543, e2e test engine_http.rs:1920-1959 byte-exact; cadence 1s/8MiB constants + pure decision tested 4456-4487 |

**Regressions — NONE found.** Legacy /queue envelope {ok,items} + item keys unchanged (queue_item_json 2002-2023 keeps id/name/percent/kbps/state/category/tags/seg; additive only, pinned); legacy Event kind strings "sys"/"dl"/"err" preserved on every push (log wrapper 783-789; log_event callers); add()/add_checked() arities byte-identical (866-910); journal v2 format + v1-refusal intact (1402-1411); settings refuse-newer law intact at the new ceiling; HMAC v1 path-only signing intact (bridge.rs:645 v1 = method\npath\ntime\nnonce, no query); /pair exemption law intact; no-echo law verified for token/cookie values/proxy userinfo (tests honesty_gate.rs:477+, r9_gate.rs:331-362/1306-1363, bridge_gate.rs:2287+ proxy_no_echo_wire).

---

## 2) Clean-room independence — SATISFIED for R9-added code

Grep across `source/` for qbittorrent/qBt/misterdm/ezoo/ghost/prism/vibespeed/aria2:
- **R9-added code, comments, tests: ZERO hits.** No competitor API names mirrored (no getFreeSpaceAtPathAction / downloadFile / full_update / sync-maindata vocabulary; `rid` is the contract's own pinned wire name per R9-CONSOLIDATED §3 R9-5).
- Pre-existing (R8-era or earlier) references OUTSIDE R9 scope, flagged for the owner's §12.4 audit, not R9 defects: httpdl.rs:1875 "R8-3 Prism learning", 2249, 2318 "Prism-style"; batch.rs:2 "MDM/Ghost/Prism style"; organize.rs:349/420-437 + several test files use "Ghost" as a category/rule NAME fixture.
- Distinctive structures are independently named (AuthGuard, classify_payload, sync_snapshot/sync_delta, sanitize_file_name, DiskWatch, SyncCadence) — none mirror competitor APIs.

## 3) Safety — SATISFIED with two reconciliation items

- **Header injection**: validate_custom_headers httpdl.rs:914-926 refuses CR/LF in name+value, empty name, and engine-managed Content-Length/Range/Host, BEFORE probe/staging (1230). Nit D12.
- **Cookie cross-domain absorb guard**: Domain attr must suffix-match the request host else the WHOLE entry is refused httpdl.rs:534-540 (unit-tested 4174-4180); dot-boundary anti look-alike match 494-506; cookie path/domain never touch the filesystem (string scope only) — no traversal surface.
- **Free-space None handling**: httpdl seam None → warn-once + continue (1130-1139, never fails); engine provider None → null/omitted stats + watchdog no-op 2551-2553; pre-flight disk_gate None → proceed (3574-3582). Never an invented number on any path.
- **Proxy no-echo**: reasons carry structure only (946-985); ureq "Malformed proxy" fixed string named 1240-1243; /settings/proxy masks userinfo (2577-2592); add-time refusal tested without URL echo (r9_gate.rs:1682-1715); wire test proxy_no_echo_wire.
- **statvfs FFI**: engine.rs:466-485 — `#[repr(C)]` mirror, **fully-initialized** struct literal (zeroed before call, engine.rs:426-439 — no mem::zeroed), `rc != 0 → None` (447-449), `checked_mul` (450). The mirror is LARGER than glibc/musl's struct (spare declared c_ulong[6] vs C's unsigned int[6]) — glibc writes only its own smaller struct, so the tail stays zero and all fields before f_namemax align on LP64 → reads are correct; no OOB write (caller buffer bigger, not smaller). **D5**: the crate's single `unsafe extern "C" { pub safe fn … }` (482-484) makes `grep unsafe` non-zero — the standing "zero unsafe" gate claim needs the amendment recorded. **D7**: doc claims the mirror matches "every Linux target std builds for" — true on LP64 (sandbox), questionable on ILP32 with std's _FILE_OFFSET_BITS=64 (fsblkcnt becomes 64-bit → field mismatch). Minimal fix: cfg the FFI provider to `target_pointer_width = "64"` and let ILP32 keep the honest None path.
- **No `unsafe` anywhere else** in src/ or cli/ (grep).

## 4) Test quality — SATISFIED

Red/green credibility is real: tests assert server-observed facts (echo/capture servers record the headers the downloader REALLY sent — bridge_gate.rs:1879-1894, engine_http.rs:1355-1503), byte-exact SHA after resume/clamp (engine_http.rs:1943-1958), state-machine outcomes with wait loops, and negative paths (named 400/401/403/409 shapes). Loopback hygiene: all servers bind 127.0.0.1:0; dead ports are bind-and-drop; bridge tests release 7272..7290 via StopGuard. Determinism seams: injectable AuthGuard clock + peer key (bridge_gate.rs:1274-1309), injectable disk provider (r9_gate.rs:1130-1148). No tautologies found; names are honest except D8 (one stale name). The one observed flake (D9) is pre-existing and environmental.

## 5) Concurrency — SATISFIED (C3-B fix verified; no sibling deadlocks found)

- **C3-B fix verified**: spawn_resume_worker computes `let proxy = item_proxy.lock()…or_else(settings_snapshot.lock()…)` as its OWN statement BEFORE the DownloadOptions literal (engine.rs:1344-1355) — the literal's speed-cap field then locks settings_snapshot (1357) whose guard lives to the end of the literal; had the proxy read stayed inside the literal it would re-lock while held → self-deadlock. The fix is correct and honestly commented.
- **Sibling scan**: spawn_download keeps its settings reads in separate statements (1075, 1081-1083) — no overlap. The literal at 1356-1377 locks item_headers/item_cookies/disk_provider/url_update_channel under the settings_snapshot guard, but none of those re-lock settings_snapshot. Lock ORDER everywhere is items → {item_revs, item_resumable, item_headers, item_cookies, flags}; no reverse nesting found (remove/set_name/set_category/watchdog drop items before the parallel maps; import_a72list and sync_delta nest items→item_revs consistently). DiskWatch holds its own Mutex only; the provider call under the lock takes no engine locks. AtomicU64 revision: fetch_add + stamp pattern consistent; bump_revision never read-modify-writes across locks.
- Mutex scopes are small; the two worker terminal handlers drop the items guard before fire_on_complete/jar_flush (1271-1277, 1480-1485).

## 6) Documentation truth — NEEDS-FIXES(minor) (D1, D6, D7, D8, D11)

Everything else checked matches behavior, including several unusually honest notes (inspect-not-proxied engine.rs:2735-2744; "safe fn" SAFETY justification engine.rs:440-445; parallel-maps rationale 541-546; stop-keep scope 1464-1471).

---

## 7) Defect list (all MINOR; none block consensus)

| # | Where | What / why | Suggested minimal fix |
|---|---|---|---|
| D1 | engine.rs:2547-2549 + only call sites 1180/1393 | Doc claims disk-full items "auto-resume when space recovers", but the watchdog tick has NO idle trigger: it runs only inside download progress closures. When EVERY item is paused (disk-full), no progress events fire → nothing ever ticks → no auto-resume until the operator resumes or adds a new download. Contract acceptance "auto-resume works" holds only in mixed queues; tests pass via explicit tick. | Add a low-frequency tick (e.g., 30 s parked thread in serve, or call disk_watchdog_tick in the worker terminal handler after a DiskFull pause + on resume_all); or reword the doc to state the trigger honestly |
| D2 | engine.rs:1572 vs 2714-2715; contract R9-3 | /stats emits `"disk_free_bytes": null` (key present) when unmeasurable; contract says "None → absent"; /sync's server_state correctly omits. Two surfaces disagree; tests pin the null. | Omit the key on /stats when None (mirroring /sync), or record the null amendment in the approval log |
| D3 | engine.rs:2930-2943, bridge.rs:1126-1128 | POST /inspect 200 body lacks the contract sketch's `ok:true`; `size` renamed `size_bytes` (tests pin size_bytes). | Wrap `{ok:true, …}` or record the amendment; keep size_bytes (clearer) with an amendment note |
| D4 | engine.rs:1844-1847 vs 579 | Engine::remove cleans item_revs/resumable/headers/cookies but NOT item_proxy — the comment "per-item parallel state dies with the item (no leaks…)" is false for proxy overrides. Unreachable stale data (ids never repeat) but a leak + truth violation. | Add `self.item_proxy.lock().unwrap().remove(id);` to the left_list arm |
| D5 | engine.rs:482-484; gate claims | `unsafe extern "C" { pub safe fn statvfs }` — the crate's one FFI site; correct and documented, but `grep unsafe` is no longer zero vs the standing "zero unsafe" claim (PROGRESS_LOG §7 C1, consolidated preamble). | Record the sanctioned single-FFI-site amendment in the gate log / PROGRESS_LOG so claim and code agree |
| D6 | httpdl.rs:1183-1186 vs 2822-2826 | SyncCadence comment says "every persist is preceded by a sync", but the checkpoint loop syncs only when `fsync_cadence.due(wm)`. True today by arithmetic (saves ≥2 s apart vs 1 s cadence; first claiming save has last_sync=None → due; terminal paths sync unconditionally 2883/2897) — but enforced by timing, not structure. | Make the persist-point sync unconditional (drop the due() gate at the two persist sites — the invariant outranks throughput per the comment), or reword to the arithmetic argument |
| D7 | engine.rs:461-464 | "matches the C unsigned long on every Linux target std builds for" — LP64 yes; ILP32 with _FILE_OFFSET_BITS=64 makes glibc fsblkcnt 64-bit → mirror would MISREAD (an invented number — violates the honesty law on that target). Sandbox is x86_64 so unexercised. | `#[cfg(all(target_os="linux", target_pointer_width="64"))]` on the FFI provider; ILP32 arm returns None (honest gap) |
| D8 | r8_engine_gate.rs:88 | Test name `settings_v4_file_opens_at_v5_with_defaults` says v5; body asserts v6 (line 101, with the R9 comment). Stale name. | Rename to `…_at_current_schema_with_defaults` |
| D9 | bridge_gate.rs:341-367 (pre-existing R8) | port_hop test races siblings for 7272 under parallel runs (observed once; passes standalone and in the full run). | Retry-loop until the occupier actually binds 7272, or serialize bridge port tests behind a shared static Mutex |
| D10 | bridge.rs:608-613; contract R9-4 live-run line | "ban/auth events appear at warning level" is satisfied as a SHAPE (r9_gate log_level_filter), but the bridge never emits an Auth-topic event on real auth failures — auth activity is invisible in /log. | In the `auth_fail` closure (counts-gated): `state.engine.log_event("err", Level::Warning, Topic::Auth, None, msg)` — msg is the named code only (no token echo); or record the deferral |
| D11 | main.rs:716 | serve startup banner's endpoint list omits the R9 routes (/log /sync /inspect /cookies /settings/proxy). Stale doc string. | Extend the list |
| D12 | httpdl.rs:914-926 (nit) | Header gate refuses CR/LF/empty/managed names; other non-token name bytes (NUL, space) are not explicitly refused (ureq errors at send). | Optional: restrict names to token chars |
| D13 | (note, no action) | Topic::Server/Scheduler/Rss have no producers yet (vocabulary frozen per contract; rss/scheduler still log via the legacy Topic::Engine wrapper). | Future rounds |

## 8) Consensus statement

The R9 implementation satisfies the consolidated contract and all three recorded amendments, with zero
regressions to legacy surfaces and zero clean-room violations in R9-added code. The gate claim
(350 PASS · fmt clean · clippy clean) reproduced exactly in my independent runs. All 13 findings are
MINOR (documentation-truth precision, two wire-wording mismatches with the contract sketches, one
incomplete watchdog trigger, one tiny map-cleanup leak, one claim-reconciliation for the sanctioned
FFI site, one stale test name, one pre-existing flake, one optional integration seam). None alters
wire behavior pinned by tests, none is a safety hole, none requires rework of the feature contracts.
**P5 verdict: CONSENSUS REACHED on the R9 implementation, conditioned on the coordinator picking up
D1-D11 (all small, mechanical fixes) and recording D5/D7/D2/D3 amendments in the approval log.**
