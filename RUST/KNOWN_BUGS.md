# KNOWN_BUGS.md

Bugs found in the original (C#) code, reproduced as-is in Rust.

1. `Ef2Import.Parse` (src/Afraim72.Core/Ef2Import.cs): the file is always first read with
   `Encoding.Unicode` (UTF-16 LE). A UTF-8 `.ef2` **without** a BOM decodes to mojibake without
   throwing, so the `catch` fallback to UTF-8 is never reached and no entries are imported.
   Reproduced in Rust: `ef2_import::tests::utf8_without_bom_yields_no_entries_like_csharp`.
   Suspected bug, kept for parity. Owner decision needed before fixing.

2. `AppLog.Redact` (src/Afraim72.Core/AppLog.cs): a sensitive `key: value` pair with a
   two-token value (e.g. `Authorization: Bearer <token>`) only redacts the first token, so a
   credential is written to the log. Security bug — deliberately NOT kept as parity; Rust
   redacts both tokens. See DIFFERENCES.md #1.
   **R8 UPDATE (2026-12-09):** the claim is now TRUE IN CODE, not just in this file —
   `app_log::redact()` runs inside `line()` before the ring and before disk, with a test
   that reads the log file back from disk. Until R8 the shipped `app_log.rs` had NO
   redaction at all (audit D-6); this entry previously stated a property the tree did not
   have.
## R8 round additions (2026-12-09) — audit items closed, recorded for the record

These were open in the R7/R8 audit (the FULL-REPORT items marked "not recorded");
each is closed in this stamp with tests:

- D-2 (interface server auth): the WebUI port now requires a per-run session
  cookie on /rpc and /api/state, gates the Host header with 421, drops the open
  CORS header, and confines serve_file by canonicalization (3 loopback tests).
- D-8 (corrupt downloads.json): quarantined as `downloads.json.corrupt.<ts>`,
  restored from `downloads.json.bak` when present, logged by name (2 tests).
- D-9 (openFile injection half): `cmd /C start` is gone — ShellExecuteW with a
  UTF-16 representability gate; non-UTF-8 paths are refused, never emptied (2 tests).
- D-10 (long paths): `\?\` prefixing via `paths::to_extended` + a longPathAware
  + UTF-8 manifest embedded in the Windows binaries (verified inside a built exe).
- D-11 (dead update path): `updateCheck` RPC live; asset by name; SHA256SUMS
  verification gates any install (5 tests).
- D-13 (fsync) / D-15 (resume scenarios): segments fsynced before checkpoints;
  resume offsets clamped to real file length; crash-restart and mid-stream-cut
  tests prove byte-exact recovery.
- D-14 (dead-code intent): `start_with_windows` wired to a real HKCU Run entry;
  BEP-15 scrape implemented. R9 truth correction: `strings.rs`/`language_packs.rs`
  were NOT deleted — they remain `pub mod` with tests and ZERO production
  callers (claimed "retired" in an older stamp; the files are still here,
  measured).
- Owner defects #1/#4/#5/#6/#7: no console window for the GUI binaries and the
  worker spawns; poison-proof stats locks; the shipped UI de-seeded (kit rows
  only behind ?shot=1 — bridge-real.js shot mode); invented toasts replaced by honest ones; the icon embedded
  in the binaries by build.rs.

## R8-G live-run additions (2026-12-09) — found by RUNNING the program, fixed same round

Each was observed live (local HTTP fixtures, byte/hash-measured), then closed
red-before-green:

1. Probe sized a HEAD-rejecting server by the 1-byte segment Content-Length
   instead of the Content-Range total — a 32 MB file "completed" as 1 byte.
   Fixed: on a 206 answer the Content-Range total is authoritative
   (`engine_probe.rs`, test included).
2. `DuplicatePolicy::Resume` returned the existing item without arming a worker:
   a crash-leftover item polled 0 B/s forever in the headless CLI. Fixed:
   auto_start duplicate-resume now re-runs `start()` exactly like the RPC resume
   (`download_engine.rs`, test included).
3. R7-2 was never wired in this tree: an `.m3u8` URL was saved as a 127-byte
   text file and reported "completed". Fixed: `hls_job::is_hls_url` + `start_hls`
   (worker-driven shape), output renamed `.m3u8`→`.ts`, master picks its first
   variant by name, and every segment/key/init HTTP error is now a NAMED failure
   instead of silently appending the error page into the media
   (`hls_job.rs` + `download_engine.rs`, 3 tests included).



## R9 multi-agent round (2026-12-09) — four review agents, two fix agents, all red-before-green

The sealed R8-FIXED package was reviewed by four independent agents (code,
docs-truth, live-QA, package audit), then two fix agents closed the findings on
disjoint file scopes. Every item below has a test named after it in the tree.

Closed in `download_engine.rs` / `hls_job.rs` / `engine_probe.rs` / `assemble.rs` / `app_log.rs`:

1. (E-1) A segmented download whose pump workers ALL fail now reaches Failed via
   the tick fold (the failure lands in the `failed_items` registry, the cancel
   flag is freed); it used to poll Downloading 0 B/s forever. Test:
   `a_segmented_download_whose_workers_all_fail_is_marked_failed_by_tick`.
2. (E-2) HLS resume no longer doubles the extension (`video.m3u8`→`video.ts`
   stays `video.ts`; the second start does not build `video.ts.ts`). Test:
   `hls_resume_keeps_the_same_ts_output_name`.
3. (E-3) Worker-driven (FTP/HLS) items left by a dead process are re-launched by
   tick() like segmented zombies (rate-limited 10 s/item; scheduler-owned
   zombies untouched). Test:
   `a_worker_driven_zombie_item_is_relaunched_by_tick`.
4. (E-4) FTP and HLS output writes now pass the same `refuse_symlink_components`
   confinement as the segmented writer — a planted symlink at the target is
   refused, never truncated/streamed through. Tests:
   `an_ftp_output_target_symlink_is_refused_like_the_segmented_path`,
   `an_hls_output_target_symlink_is_refused_like_the_segmented_path`.
5. (E-5) Cross-URL (folder, file_name) collisions at `add()` are uniquified
   ("name (1).ext") so two different URLs can never race on the same `.a72s*`
   parts (live-reproduced HIGH: false exit-3 failure + 22 MB stranded parts +
   a silent-corruption window). Same-URL adds keep the DuplicatePolicy
   behavior untouched. Tests:
   `two_different_urls_sharing_a_target_name_get_uniquified_and_both_complete`,
   `the_same_url_still_honors_the_duplicate_policy_on_add`.
6. (E-6a) A 206 WITHOUT a parsable Content-Range now reports total-unknown
   instead of trusting the segment Content-Length (the R8-G bug shape for that
   server variant). Test:
   `a_206_without_content_range_reports_no_total_not_the_segment_length`.
7. (E-6b) `redact()` covers the credential tail after an embedded `@`. Test:
   `a_credential_tail_after_an_embedded_at_sign_is_redacted`.
8. (E-6c) `assemble()` fsyncs the assembled file BEFORE the rename (a power cut
   can no longer leave a zero/partial final file with the parts deleted) —
   verified in code (assemble.rs:30-33); there is no behavioral test because
   fsync is not observable in-process; the claim is the code, not a test.
9. (E-6d) The zero-byte completion write refuses a planted symlink like every
   other write. Test:
   `the_zero_byte_completion_write_refuses_a_planted_symlink`.
10. (E-6e) `stamp()` clamps a pre-epoch clock instead of panicking. Test:
    `stamp_clamps_a_pre_epoch_clock_instead_of_panicking`.
11. (E-6f / MAJ-7 partial) The AUTOMATIC seams (tick zombie re-launch) probe
    with a 3 s budget instead of 15 s under the engine Mutex. Test:
    `the_automatic_zombie_relaunch_uses_a_short_probe_budget`.
    The FULL MAJ-7 fix (probes fully out of the lock on explicit user start)
    is recorded as an honest open item in PORTING_STATUS.md.
12. (minor) A duplicate torrent resume with `auto_start` returns the existing
    id instead of erroring the whole `add()`. Test:
    `a_duplicate_torrent_resume_with_auto_start_returns_the_existing_id`.

Closed in `afraim72-webui` + `browser_api.rs`:

13. (F-1) `/api/state` and the RPC `list`/`state` serve SANITIZED items — no
    plaintext `password_storage`/`cookies`/credentials on the wire; the store
    keeps the real values so downloads still work. Test:
    `api_state_and_rpc_list_state_serve_sanitized_items_and_the_store_keeps_the_secrets`.
14. (F-2) `sanitized_settings` masks the REAL secrets (`site_logins` passwords,
    `proxy.password`) instead of the no-op `saved_sites`. Tests:
    `sanitized_settings_masks_site_login_passwords_and_proxy_password`,
    `rpc_settings_reply_masks_site_login_and_proxy_passwords`.
15. (F-3) Bridge `/ping` answers honest keys (`proto`/`version`, hidden-state
    truth) and `/pair` is implemented per BRIDGE-API.md (token served to
    extension origins, refused to web pages). Tests:
    `ping_is_signed_and_answers_the_documented_envelope` (the round-2 agent's
    first name drifted; the landed test is this one),
    `pair_serves_the_token_to_extension_origins_and_refuses_web_pages`.

Round-3 cross-review closures (three SATISFIED cross-reviewers, then their
punch list applied the same day):

16. (X-NEW-2) `start_hls` uniquifies its derived `.ts` target against OTHER-url
    items (`video(1).ts` convention) — add() ran E-5 against the .m3u8 name but
    the START renames, which could collide with a direct `.ts` item. Test:
    `an_hls_output_colliding_with_a_different_items_target_is_uniquified`.
17. (X-NEW-3) The all-pump-failure fold (E-1) also clears the item's STALE
    live counters (`received`, `finished_segments`) so a re-plan-from-zero
    resume cannot fold old bytes into the fresh plan. Test:
    `the_all_pump_failure_fold_clears_the_stale_live_counters`.
Notes (recorded, non-blocking, from the cross-review): /pair without an Origin
header is the documented auto-pair shape (post F-1/F-2 the token unlocks no
plaintext); static assets carry no-store; the E-1 fold deliberately beats a
just-landed pause (documented); the fold leaves `in_flight` unset (cosmetic).

Gate at the R9 stamp (raw lines, CURRENT source incl. 16/17): cli
`ok. 2 passed; 0 failed` · core `ok. 765 passed; 0 failed; 2 ignored` ·
webui `ok. 17 passed; 0 failed` — **784/0/2**. fmt EXIT=0, clippy
`-D warnings` EXIT=0, Windows release cross-build (x86_64-pc-windows-gnullvm,
llvm-mingw) EXIT=0 with real PE32+ binaries: afraim72-cli.exe 5,346,816 B
sha256 `92a16534119bb48c3c33a2655076878b580c4a6cdb8decbd448263a234cb5cb7`,
afraim72-webui.exe 9,183,232 B sha256
`cba03c6c3f4868ae7904b7de5fe0fa21e06652b18032401a607bc3b662d1ee4f`
(both contain longPathAware + UTF-8 manifest + the 2.19.0 stamp).

Still open (honest): MAJ-7 full out-of-lock probes; R7-1 linkFilter; R7-6
ListQuery sort/pagination; R7-8 settings backup/export; R7-9 thumbnails;
KNOWN_BUGS #1 (Ef2Import UTF-16-first) kept for parity, owner decision.

## R8-H package-closure additions (2026-12-09) — live-user fixes that were missing from the sealed package

The R8-F package contained the R8-G (HLS) round but NOT the four fixes found
during the real install/use session (22:00-23:35, git `1d5ecd4` in the live
tree). Each is now ported into this tree and the package is refreshed:

1. `afraim72-cli -o <dir> <url>` downloaded 100% of the segments and then the
   D1 assembly backstop refused the final write (path-escape): exit 3 with
   stranded `.a72s*` files. Fixed: an explicit `-o` is adopted as the run's
   downloads root in memory only (the stored default is never rewritten).
   Test: `cli_download_with_out_dir_outside_the_data_root_completes_and_lands_there`.
2. A hard-kill left a Downloading item with an incomplete plan and no live
   worker; nothing ever re-launched it (the CLI polled 0 B/s for 120s live).
   Fixed: tick() re-launches such zombies through `start()`, rate-limited one
   attempt per item per 10s, and never touches scheduler-owned zombies.
   Test: `a_downloading_item_left_by_a_dead_process_is_relaunched_by_tick_and_completes`.
3. The store persisted only at state transitions, so a hard kill left every
   segment at `received:0` and the checkpoint carry had nothing to carry.
   Fixed: the fold persists the counted rows on a 3s cadence while bytes flow.
   Test: `progress_is_checkpointed_to_the_store_while_downloading`.
4. With a real `$HOME/Downloads` present, `cargo test` engines downloaded their
   fixtures into the user's own folder (measured live). Fixed: test builds
   isolate the default downloads root under `<data>/Downloads`
   (`ensure_defaults(&data_dir, cfg!(test))`); production keeps the C#-parity
   default untouched.

## R10 recorded observation (2026-12-09) — from the cross-review, kept honest

The shipped WebUI JS calls `rpc("settings")` (5 call sites) but the server dispatch has no
`"settings"` read arm (only `settingsWrite`), so the engine answers -32601 and the UI reports
it honestly. This is PRE-EXISTING shipped behavior, byte-pinned by the R10 identity tests —
changing either side would break the zero-behavior-change mandate of this round. Owner
decision needed: add a server `settings` read arm, or drop the call in a future
JS-changing release. (Found by R1 while cross-checking the 34-method RPC table against
browser_api.rs dispatch.)
