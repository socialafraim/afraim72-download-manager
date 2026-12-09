- ThemePalette (1 test)
- UiFit (2 tests)
- SeedPolicy (3 tests)
- TorrentLimits (4 tests)

## Phases

- Phase 0 (analysis): complete — `MIGRATION_INVENTORY.md`, `MIGRATION_PLAN.md`.
- Phase 1 (safety net): **done for the ported pure helpers** — `tools/csharp-harness` recorded
  `tests/fixtures/engine_pure.json` from the real C# code (8 sections, pinned `RecordedAtUtc:
  "fixed"`), `engine_pure.rs` has 7 differential tests that read it, and `tools/parity.sh`
  verifies the pin and runs them (last run: **PASS**, 7/7). Re-recording still needs a C# work
  copy; the remaining modules have hand-written tests (see "Test debt").
- Phase 2 (module by module): in progress — 58 modules ported (the `pub mod` list in `lib.rs`); the bullet list below is per ported slice.

## Gate (run after every module, before committing)

    bash RUST/tools/gate.sh

Runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and
prints each one's real exit code. Last run: **PASS, 405 core + 4 UI tests** (28 consecutive full runs clean). `parity.sh` re-run after the DHT/wire work: **PASS 7/7**.

## Modules ported

- SegmentPlanner (2 tests)
- Store (3 tests)
- Settings + SchedulerConfig + RSS payload structs (5 tests)
- ProcessRunner (3 tests)
- SafeZipExtractor (2 tests)
- SafeArchiveExtractor ZIP/TAR/GZ (2 tests, 1 documented tar difference)
- PostDownloadPipeline (2 tests)
- RSS/Atom parser + rules (5 tests)
- SparseFile (2 tests, one justified unsafe)
- AppEvents + Fmt (3 tests)
- LanguagePacks (2 tests)
- PowerGuard (2 tests, second justified unsafe)
- SecretStore DPAPI + migration (3 tests, two more justified unsafe calls)
- CredentialResolver (4 tests)
- Loc / string tables (4 tests; 1830 EN + 1831 AR generated verbatim from C#)
- BrowserIntegration staging/validation/ZIP (3 tests; registry part in DIFFERENCES.md)
- CrashReports (2 tests; panic hook difference in DIFFERENCES.md)
- PlaylistJob + download-name helpers (6 tests)
Total: 85 Rust tests passing.

## Modules remaining (not started)

Models/DownloadItem (large), Settings, Store, DownloadEngine, SegmentPlanner integration, HlsJob,
AppLog, UI/WPF/WebView2, CLI.

## Resume point

Commit `8f8e4b91` on branch `rust-port`. Next recommended module: Settings + Store (needs the full
DownloadItem model first), or SparseFile / SafeZipExtractor (self-contained).

## git

AppLog, UI/WPF/WebView2, CLI.

## Resume point

Latest commit on branch `rust-port`. Next recommended module: SparseFile / SafeZipExtractor, then
DownloadEngine (largest), TorrentJob, YtDlp, bridge, UI.

## git

git installed and on PATH via `C:\Program Files\Git\cmd\git.exe`. Tag `python-final`, branch `rust-port`.
  playlist, video page) is **skipped and left queued**, never failed, so nothing is marked broken for
  a missing pipeline. 3 tests: two queued items both complete with every slot back, an older FTP item
  stays queued while the HTTP one behind it runs (and a second drain does not loop on it), and one row
  started on its own.
- `HeadlessRunner` (`headless.rs`) — the console-only downloader: `parse_args` (the C# flag loop and
  the http/https/ftp/ftps scheme guard + absolute output folder), `file_name_for` (last path part →
  the app's sanitiser → `download`), `looks_like_video_site` (the C# host list), `default_out_dir` /
  `default_data_dir`, and `run` (probe line, add with `autoStart:false`, one synchronous job, the
  `[done] … · sha256 ok|skipped` line) with the same 0/2/3/4/6 exit codes for the paths this port
  reaches. 7 tests: flags, refusals, name, host list, a real direct-link download, a real 404 and the
  unported video-source answer.
- Periodic sync (`engine_sync`) — `CheckSyncAsync` on a real HEAD: the request carries the item's
  auth/cookies/referer/headers, the size comes from the **header** (`Response::content_length()` is
  the empty HEAD body, which would have reported 0), ETag-first validator comparison, and a changed
  server copy queues a fresh item inheriting `SyncEnabled`/`SyncIntervalHours`. 5 tests on a loopback
  server (matching HEAD, changed size, changed ETag, a 404 and a non-completed refusal).
- `Scheduler` — queue windows (daily + selected days, stop-at crossing midnight), a manual override
  that survives ticks outside the window, the session quota window, per-queue data caps, the failed
  item retry budget, `QueueTop` ordering, finish actions with the D4 "nothing else is moving" guard,
  periodic re-run, `CheckSyncAsync` dispatch and the exact `FinishCommand` strings. 11 tests, five
  of them `SchedulerFinishActionTests` ported by name.
- `McpServer` — JSON-RPC 2.0 over stdio: the exact protocol-version/instructions frame, five tool
  schemas, `isError` tool results (never a transport error for a bad link), the null-id/missing-id
  distinction, notifications with no reply, and add/list/pause/resume/remove on the real engine.
  7 tests, all of `McpServerTests` ported by name and speaking one JSON line at a time.
- `Program.cs` CLI half (`cli.rs` + `crates/afraim72-cli`) — the exact usage text, help spellings,
  `UnknownOption` (including value-taking options), `WaitsForShell`, the data-dir precedence
  (override → `/portable`/flag → `%APPDATA%`), `/unregister-browsers`, `--headless`, `--mcp` and the
  shell hand-off with its 4/5 exit codes. 7 tests plus a run of the real binary (`--help` and an
  unknown option) that printed the same bytes and exited 0/2.
- `YtDlp` — nightly channels/URLs, the two published-checksum parsers, proxy args (all three
  `YtDlpProxyTests`), format selector, `-J` metadata parsing (DRM/HLS/ratings/subtitles), readable
  source errors, cookie jars, progress/stream parsing, YouTube URL rules, playlist rows and the
  process runner with drained pipes + a timeout kill. 16 tests here (8 of them
  `FfmpegChecksumTests` + `YtDlpProxyTests` by name); the live tool install and the ffmpeg mux are
  code-reviewed but not executed (no ffmpeg binary here).
- `BrowserApi` (`browser_api.rs`) — the loopback bridge on 127.0.0.1:7272..7291: raw HTTP/1.1 with
  a 16 KB header cap, loopback-host and extension-origin gates, `/pair` unsigned, both HMAC
  families (original ms scheme with hex-decoded key and connector 2.4.1's `X-A72-*` seconds scheme
  with UTF-8 key) sharing one single-use nonce ledger, preflight CORS, the popup `/queue` mirror,
  `/config`, pause/resume-all, `/add` URL rules, `/resolve` through the ported yt-dlp, and the
  400/403/404/413/431 caps. 17 tests on a real loopback listener covering the 15 `BridgeAuthTests`
  SEC-1..SEC-8 scenarios (same behaviours, different test names — not counted as name ports);
  the shell-owned video flows remain unported.
- FTP (`ftp_client.rs` + `DownloadEngine::run_ftp_job`) — the wire client speaks USER/PASS, TYPE I,
  PASV, SIZE, REST and RETR over plain TCP, with explicit FTPS (AUTH TLS/PBSZ/PROT P) through
  `native-tls`. The proxy refusal, credential order, name sanitising and the 1/2/4/8/16/30 s retry
  ladder are the C# rules. 7 tests: 5 on a real loopback FTP server (one whole job publishes the
  file and proves REST was used), and 2 on a real **TLS** fixture — a checked-in self-signed
  certificate for 127.0.0.1 served by a loopback explicit-FTPS server, with the client adding it as
  a root so chain and hostname validation still run while the control and data streams both
  upgrade. No "accept invalid certificates" switch exists in the shipped client.
- Torrent metadata (`torrent_meta.rs`) — bencode parser, `.torrent` preview (name, size, pieces,
  file rows, trackers, infohash = SHA-1 of the raw info bytes), magnet hash/base32/tracker parsing,
  `IsTorrentSource`/`IsTorrentFileUrl`, `ToPriority`, `LimitBps`, payload-path rules and a local/http
  preview loader. 7 tests, including single/multi-file fixtures and selected-file paths. The
  peer/swarm engine is still not ported.
- Torrent wire (`torrent_wire.rs` + `DownloadEngine::run_torrent_job`) — BEP 3 handshake and
  16 KiB piece requests with per-piece SHA-1, BEP 9/10 ut_metadata for magnets, HTTP tracker
  announces (compact and non-compact), payload writing in MonoTorrent's layout, and queue dispatch.
  4 tests on a real loopback seeder + tracker, including one whole job that publishes the file and
  one that refuses bad bytes. A magnet still needs DHT/peer discovery before it can be previewed.
- Tray — a notification-area icon with tooltip `AFRAIM72 Download Manager` is created with
  `tray-icon` 0.20; clicking/double-clicking restores and focuses the window, and the kit's
  `window` messages plus `MinimizeToTray` turn the close action into a hide instead of an exit.
  A taskbar capture after launch did not show it in the visible tray area (Windows may place it in
  the overflow), so the icon's visible presence is **not** claimed as verified.
- Shell services — single-instance is a loopback port marker (7271), so a second copy exits instead
  of opening a second engine; the clipboard watcher (arboard) polls once a second and adds new
  http(s)/magnet/.torrent links using the engine's own `MonitorClipboard` and
  `ClipboardAutoStart` settings. Both are gated by the settings the page already paints.
- Shell (`crates/afraim72-ui`) — a tao window + wry WebView hosting the approved Web kit at
  `src/Afraim72.Wpf/Web` verbatim through an `a72://` custom protocol, with a `chrome.webview`
  shim and an RPC dispatcher over the real engine (`state`/`items`, settings, pause/resume, add,
  torrent preview/add, remove scope, version, ping). 2 unit tests; the binary builds. Roughly forty
  kit RPCs remain unimplemented and answer with an explicit error, not a fake value.
- DHT (`torrent_dht.rs`) — BEP 5 `get_peers` over UDP KRPC with bencoded queries, compact peer
  and node decoding, bootstrap resolution and bounded rounds. Magnets now reach peers through DHT,
  then `torrent_wire::fetch_metadata` retrieves the raw info dictionary (verified against the
  magnet hash) and `wrap_info` rebuilds a previewable metainfo. 3 tests: a loopback DHT node and a
  loopback ut_metadata peer. The UI was also opened for real and captured: the approved kit renders
  (screenshot `cache/qa/ui-visual/window3.png`); the first capture exposed and fixed a wrong `a72://`
  path that included the host as a folder.
- DHT end-to-end: one test walks a loopback DHT node → `find_peers` → `fetch_metadata` → piece
  download → published file in a single `run_item_now` call. A UI test compares every asset
  referenced by `index.html` with the kit file served through `a72://`, byte for byte.
- Packaging measured in that round (`tools/package.ps1`): release build 2m31s; `afraim72.exe`
  6,339,584 B, `AFRAIM72-Rust-2.6.0.zip` 4,972,583 B; `SHA256SUMS.txt` verified file by file
  (`sums_match=True`). This is a staged zip, not an installer. The old `afraim72-ui.exe` figure is
  dropped: the desktop shell has shipped as `afraim72.exe` since 2.18.1, and the build fails when
  that binary is missing.
Total: 409 Rust tests passing (405 core + 4 UI).

## Modules remaining (not started, smallest first)

| C# source | lines | needs |
## Modules remaining (not started, smallest first)

| C# source | lines | needs |
|---|---|---|
| TorrentJob.cs — seeding and multi-peer selection | 839 | DHT, metadata, single-peer jobs and their end-to-end chain are ported; seeding and fan-out remain |
| DownloadEngine.cs | 3026 | **hub**: pure half + list/segment map + HTTP and FTP jobs ported; the torrent job and shell-owned flows remain |
| WPF host — shell dialogs, tray icon, update install UI, torrent manager RPCs | 3345 | a native shell with most kit RPCs, clipboard watcher and single-instance exists; these remain |

## Test debt (rule 13.0: every C# test gets a Rust test with the same name)

assembler, integrity loop, post-steps and the queue driver. `HeadlessRunner` follows the
engine, `Scheduler` (with the `CheckSyncAsync` half it calls), `McpServer` and the `Program.cs`
CLI half, `YtDlp` and `BrowserApi` (loopback listener with both HMAC families) are ported; the
`afraim72-cli` binary builds and runs, and FTP has a real wire client with an end-to-end job.
NEXT: tray icon/minimise-to-tray and Rust packaging; FTPS against a real TLS fixture; further
C# test migration by name. The approved kit is reused verbatim.

## Environment

- Rust root: `RUST/` in the main tree (`M:\Pro\PROJECT\AFRAIM72 DOWNLOADER\nN\RUST`).

## Test debt (rule 13.0: every C# test gets a Rust test with the same name)

The C# suite has **415 test methods** (389 `[Fact]` + 26 `[Theory]`, 500 cases as run by
`dotnet test`). Ported by name so far: **57** (`TorrentBlocklistTests` 6 + `LaunchHostCopyTests` 4 +
`ServerDigestTests` 6 + `HlsIntegrationTests` 5 + `SchedulerFinishActionTests` 5 +
`McpServerTests` 6 + `FfmpegChecksumTests` 5 + `YtDlpProxyTests` 3 +
`SegmentPlannerTests` 5 + `CliArgumentsTests` 6 + `ProxyAddressTests` 6).

The 31 modules ported before this count was taken have hand-written tests, not ports of the
C# tests. Still to port, by C# file: HostLimitTests 10, SegmentPlannerTests 5, UrlListTests 13,
RssTests 10, PlaylistTests 10, TorrentLimitsTests 9, SeedPolicyTests 9, SecretStoreTests 9,
LocalizationOverlayTests 4, LocalizationCoverageTests 3, ExtensionManifestTests 4, FfmpegChecksumTests 5, plus every test of a module not yet ported.

## Other tracking debt

- Not every ported function carries a "Ported from …" doc comment yet (rule 7). The module-level
  doc comments and `MAPPING.md` name the source for every module; per-function comments remain
  uneven, especially in the modules ported before this count was taken.
- `MAPPING.md` now has the per-class table (rule 7); `rust-toolchain.toml` pins 1.100.0 msvc
  with rustfmt/clippy (rule 9). Both were verified on this tree.

## Resume point

Latest commit on branch `rust-port`. Baseline tag: `python-final` (commit `1d598b9b`).
RssTests 10, PlaylistTests 10, TorrentLimitsTests 9, SeedPolicyTests 9, SecretStoreTests 9,
SafeZipExtractorTests 9, UpdateCheckTests 8, CredentialResolverTests 16, SeedResetTests 7,
ProcessRunnerTests 7, PostDownloadPipelineTests 7, ArchiveExtractionTests 7,
SeedOptionsStoreTests 6, ProxyAddressTests 6, DpiFitTests 6, StoreTests 4, SettingsTests 5,
LocalizationOverlayTests 4, LocalizationCoverageTests 3, ExtensionManifestTests 4, plus every test of a module not yet ported.

## Other tracking debt

- Not every ported function carries a "Ported from …" doc comment yet (rule 7). The module-level
`McpServerTests` 6 + `FfmpegChecksumTests` 5 + `YtDlpProxyTests` 3 +
`SegmentPlannerTests` 5 + `CliArgumentsTests` 6 + `ProxyAddressTests` 6).

The 31 modules ported before this count was taken have hand-written tests, not ports of the
C# tests. Still to port, by C# file: HostLimitTests 10, UrlListTests 13,
RssTests 10, PlaylistTests 10, TorrentLimitsTests 9, SeedPolicyTests 9, SecretStoreTests 9,
SafeZipExtractorTests 9, UpdateCheckTests 8, CredentialResolverTests 16, SeedResetTests 7,
ProcessRunnerTests 7, PostDownloadPipelineTests 7, ArchiveExtractionTests 7,
SeedOptionsStoreTests 6, DpiFitTests 6, StoreTests 4, SettingsTests 5,
LocalizationOverlayTests 4, LocalizationCoverageTests 3, ExtensionManifestTests 4, plus every test of a module not yet ported.

## Other tracking debt
