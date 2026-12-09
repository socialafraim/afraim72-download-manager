
- `serde` 1 / `serde_json` 1 — JSON (settings/downloads). Widely used, MIT/Apache-2.0.
- `chrono` 0.4 — DateTime with timezone (C# DateTime/DateTimeOffset). Widely used, MIT/Apache-2.0.
- `url` 2 — URL parsing (C# Uri.TryCreate semantics). Widely used, MIT/Apache-2.0.
- `regex` 1 — Numbered-range pattern (C# `Regex`); no lookaround/backreferences needed. Widely used, MIT/Apache-2.0.
- `uuid` 1 — Guid replacement (v4 + serde). Widely used, MIT/Apache-2.0.
- `zip` 2 — ZIP reading (C# System.IO.Compression.ZipFile). Widely used, MIT/Apache-2.0.
- `tar` 0.2 / `flate2` 1 — TAR and GZip (C# System.Formats.Tar + GZipStream). Widely used, MIT/Apache-2.0.

- `regex` 1 — Numbered-range pattern (C# `Regex`); no lookaround/backreferences needed. Widely used, MIT/Apache-2.0.
- `uuid` 1 — Guid replacement (v4 + serde). Widely used, MIT/Apache-2.0.
- `zip` 2 — ZIP reading (C# System.IO.Compression.ZipFile). Widely used, MIT/Apache-2.0.
- `tar` 0.2 / `flate2` 1 — TAR and GZip (C# System.Formats.Tar + GZipStream). Widely used, MIT/Apache-2.0.
- `quick-xml` 0.31 — RSS/Atom XML (C# XDocument). Widely used, MIT/Apache-2.0.
- `windows-sys` 0.59 — FSCTL_SET_SPARSE DeviceIoControl (C# P/Invoke). MIT/Apache-2.0.

## Unsafe

- R9 truth correction: `sparse_file.rs` in THIS tree has NO unsafe and NO
  `mark_sparse`/DeviceIoControl — the sparse-marking P/Invoke of the owner tree
  was replaced by `ensure_size` (plain `set_len` preallocation, the R8 fix).
  The tree's justified `unsafe` calls are `power_guard::apply`
  (`SetThreadExecutionState`) and `secret_store::{dpapi_protect, dpapi_unprotect}`
  (DPAPI). `windows-sys` in Cargo.lock is **0.61.2** (not 0.59).
- `power_guard::apply` contains one justified `unsafe` call to `SetThreadExecutionState`, mirroring
  the C# DllImport: a plain bitmask, no pointers, harmless on failure. Reason recorded inline.
- `secret_store::{dpapi_protect, dpapi_unprotect}` use two justified `unsafe` Windows API calls
  (`CryptProtectData`/`CryptUnprotectData`) with valid blobs, null entropy/reserved, and
  `LocalFree` of DPAPI-allocated output. Mirrors the C# `ProtectedData` calls.

Versions are cargo-resolved; exact resolved versions recorded in Cargo.lock.

## Translation decisions

Versions are cargo-resolved; exact resolved versions recorded in Cargo.lock.

## Translation decisions
  segment map (`item.HlsSegments`), init URL and key are returned so the caller can store them
  exactly where C# writes them. `retry_base_ms` exists so a test can turn the 1 s ladder into 0;
  production keeps `min(20 s, 1000 ms × attempt)`.
- Gate discipline (no gate.sh file exists in this tree — the decision, not a script):
  each of fmt/clippy/test runs separately and its real exit code is recorded; reading
  `$?` after a `| grep` pipe reports grep's status and can hide a failure.
- `HeadlessRunner`: `RunAsync`'s polling loop is replaced by one synchronous `run_item_now` call,
  because `run_item_now` already publishes/cleans exactly like the polled job and the engine has no
  shared `DownloadItem` handle to read progress from while it runs. The visible difference (no
  `[get]` line, no Ctrl+C pause) is recorded in `DIFFERENCES.md` rather than papered over with a
  fake progress line. Exit codes match the C# contract for every path this port reaches; video
  sources and `-q` return a distinct 6 with an explicit "not part of this port" message instead of
  silently treating them as a direct file link. `data_dir` is injected so tests never touch the
  real `%APPDATA%\Afraim72`, and `out`/`err` are `Write` trait objects so stdout/stderr are asserted
  without a console.
- `Scheduler`: an owned background task would need `Arc<Mutex<DownloadEngine>>` just to read an
  item, because `run_item_now` holds `&mut self` for a whole job. The port therefore exposes the
  same decisions as `tick`/`sync_tick` free methods on a borrowed scheduler, and the (future) host
  owns the 10 s timer. `FinishCommand` stays a pure `FinishAction -> Option<&'static str>` mapping —
  the five C# tests port by name without ever running `shutdown`. `CheckSyncAsync` became a free
  function over `&mut DownloadEngine` (`engine_sync`) instead of an engine method, so it can be
  tested with a fresh isolated profile and does not need the engine's private fields.
- `McpServer`: `run` takes `&mut dyn BufRead`/`&mut dyn Write` instead of C#'s `TextReader`/
  `TextWriter`, which lets the tests drive a `Cursor` and a `Vec` without a process. `handle`
  returns `Option<String>` (`None` = notification) so the loop cannot accidentally write a reply
  for one. Tool failures are split into `Protocol` (a JSON-RPC `-32602` error) and `Tool` (an
  `isError` result) to preserve C#'s two different answers for a malformed frame and a bad link.
- CLI: the logic lives in `core::cli` and the binary is a ~30 line wrapper over OS streams, so the
  gate's `cargo test` covers every exit code without spawning a process; a real `cargo run` was
  still used to confirm the printed usage bytes and the 0/2 exit codes. The version reported by
  `--mcp` comes from `env!("CARGO_PKG_VERSION")`, the Rust equivalent of C#'s assembly version.
- `YtDlp`: no new crate for the process half — `std::process::Command` with piped stdout/stderr and
  two reader threads avoids pulling an async runtime just to drain a pipe. The timeout is a polling
  `try_wait` loop, which is faithful to C#'s `WaitForExitAsync(token)` kill-and-reap order. Cookie
  jars are written with `std::fs::write` (UTF-8, no BOM), the same bytes C#'s `UTF8Encoding(false)`
  produced. `run_captured` takes an explicit `data_dir` instead of reading C#'s static
  `Program.DataDir`, so tests never touch the real tools folder.
- `BrowserApi`: no web framework was added. `std::net::TcpListener` in non-blocking mode with a
  2 ms poll and one thread per connection is enough for the bridge's ~15 routes, and the tests use
  the same raw HTTP bytes a connector sends. One crate was added: `hmac` 0.12 (MIT/Apache-2.0,
  maintained), paired with the `sha2` already present; it implements RFC 4231 HMAC-SHA256, which
  C# uses for both signature families. The nonce ledger is shared across families so an old and a
  new connector cannot replay each other's nonce. The engine is injected as
  `Arc<Mutex<DownloadEngine>>` instead of a static `Program.Engine`, and the listener can be
  dropped to stop it — both so the security tests can start many bridges in one process.
- FTP: no `ftp` crate was added. A ~200-line `TcpStream` client implements exactly the commands
  `FtpWebRequest` used, so the wire can be driven by a loopback fixture and recorded REST offsets.
  The one new direct dependency is `native-tls` 0.2 (MIT/Apache-2.0, already in the lockfile via
  reqwest) for explicit FTPS; it keeps the Windows trust store, like C#'s `SslStream`. `FtpData` and
  `NetStream` are enums implementing `Read`/`Write` so the same pump serves plain and TLS sockets.
- Torrent metadata: no crate was added for bencode — a small recursive parser is enough for the four
  shapes a `.torrent` uses, and keeping the raw byte range is required for a correct infohash. The
  swappable part (peer wire protocol, tracker announces, choking, piece selection) is a full engine,
  not a dependency choice; it remains a separate piece of work rather than a pretend port.
- Shell (OWNER-TREE DECISION, not active in this sandbox tree): `tao` + `wry` +
  `arboard` were authorised by the owner for the desktop shell of the 2.18.x
  lineage. They are NOT in this tree's Cargo.lock — `crates/afraim72-ui` here is
  the honest stub (see its source); the decision is kept for the owner-tree
  build only.
- DHT: no crate was added — KRPC is a handful of bencoded UDP messages over the parser already in
  `torrent_meta`, and a small bootstrap-and-closest table is enough to turn a magnet into peers.
  A long-lived DHT node that answers other peers is deliberately out of scope.
- Tray and packaging (OWNER-TREE DECISION, not active in this sandbox tree): `tray-icon`
  belongs to the 2.18.x desktop shell; there is no `tools/package.ps1` here. R9 packaging
  is `installer/` (Setup.iss + portable tree + SHA256SUMS), built cross with gnullvm;
  the tray/tao decisions apply to the owner-tree shell only. The owner-tree script
  stages binaries under
  `cache/release/rust`, zips them and writes SHA-256 sums from the actual files.

## R10 decisions (language conversion)

- **R10-a — JS/HTML/CSS assets are generated from Rust; the logic is parity-ported; the WASM edition is deferred.**
  The 9 WebUI files and all extension files are embedded in and emitted byte-identically
  from `crates/afraim72-web-assets` / `crates/afraim72-ext-assets` (single source of truth,
  byte-identity pinned by tests inside the crates), and their decision logic is additionally
  ported to Rust with parity tests. A WASM edition of the extension logic is possible but
  deliberately deferred — an OWNER DECISION — because (a) the zero-behavior-change mandate
  forbids re-tooling a working shipped extension mid-round, and (b) the firefox package is
  Manifest V2 (measured: `manifest_version: 2`, 1,244 B), where a content-script wasm module
  risks colliding with site content-security policies on a component that currently works
  (chrome is MV3, 1,554 B). The deferral is recorded here, not hidden; revisit only as a
  deliberate later round.
- **R10-b — Python/PowerShell converted to Rust bins and deleted.**
  `tools/gen_strings.py` → `a72-gen-strings`, `crates/tools/lt_loopback_multifile.py` →
  `a72-lt-loopback-multifile`, `installer/BUILD-ON-WINDOWS.ps1` → `a72-build-windows`
  (all four bins in the new `crates/afraim72-tools`). Zero behavior change is the contract:
  the bins reproduce the former tools' observable behavior, and the old sources are deleted
  this round (deletion landed in commit `316df4e`) so no second copy of the logic survives
  anywhere in the tree.
- **R10-c — The `.iss` stays Inno config; its only code section is mirrored and tested in Rust.**
  `installer/AFRAIM72-Setup.iss` is the input format Inno Setup physically requires, so it is
  classified CONFIG, not code. Its only authored logic — the `[Code]` WebView2 runtime check
  (three EdgeUpdate registry keys, warning-only, install continues) — is ported to Rust as
  `a72-webview2-check` in `crates/afraim72-tools` and covered by tests there, so the decision
  exists in one reviewed language while the installer keeps consuming the format it needs.
- **R10-d — Web assets remain served from disk by afraim72-webui; regeneration path documented.**
  The webui keeps its `resolve_web_dir` contract (`AFRAIM72_WEB_DIR` env var wins, then
  `<exe dir>\web`) and serves the files from disk — it does not read them from the crate at
  runtime. The regeneration path is: edit the crate-side copy in
  `crates/afraim72-web-assets/files/web/`, re-emit through the crate (byte-identity tests
  must stay green), and the emitted files replace `installer/bin/web/` (and the portable
  payload copy). The crate is the source of truth; the shipped directories are outputs, and
  hand-editing an output would break the pinning tests.

## Correction record

- **R10-e — The two PATH-independent absence tests are hardening, not a bug fix.**
  `tools_install::tests::detect_reports_absence_with_a_named_reason` and
  `browser_api::tests::yt_dlp_status_measures_the_environment_honestly` were rewritten in
  `a94c04ae` so they no longer depend on the host's PATH. The rewrite was made on a report of
  three red base tests that did not come from this repository's CI: every failed linux-ci and
  windows-desktop run on record was read, and neither test fails in any of them (the only test
  failure on r10 at `15721924` was
  `repo_hygiene::the_installer_entry_point_is_not_a_stub_binary`, fixed in `0a546a42`; the one
  rerun, `48298741917`, failed its first attempt on the network-dependent webseed fixture
  `torrent_manager::live_fixtures::a_web_seeded_torrent_completes_with_no_peers_and_no_tracker`).
  The rewrite stands on its own ground, because a test that reads the host's PATH fails for
  reasons unrelated to the code. This entry exists so nobody later reads those two commits as
  the fix for a defect that never existed.

## Torrent engine port (r10 + BEP work)

- **uTP is done when libtorrent says it is uTP, not when our own stream says so.**
  The counterpart proof for BEP 29 is `libtorrent_answers_us_over_utp_and_the_stream_says_so`:
  our engine dials a libtorrent 2.1.3 seeder with `PeerTransport::PreferUtp`, and the test
  reads two things from libtorrent's own log — `successfully listening on [uTP] …` and
  `incoming connection from 127.0.0.1:PORT (uTP)` — plus libtorrent's acknowledgement of our
  BitTorrent handshake over that socket. Our `is_utp()` flag is not evidence; a stream that
  says uTP while the peer answers over TCP is exactly the bug this test exists to catch.
  Status: green since the BEP 29 handshake was corrected (the SYN names the id the SYNACK
  arrives on and data uses the id above it; a `ST_STATE` consumes no sequence number, so the
  SYNACK's own seq is never acknowledged). A red run of this test blocks the port from being
  called complete — it is not ignored and not skipped.

- **R10-f — Every source a torrent names is tried before the job fails.**
  A dead or junk peer address from the DHT used to fail a torrent that also carried a web
  seed, because the BEP 19 fill ran only when `peer_strs.is_empty()`, and any address at all
  made that list non-empty. The fill now runs when no usable peer address is left — after
  `dht_peers` drops what cannot be a peer (`usable_dht_peer`: port 0, unspecified, multicast,
  broadcast, our own serving endpoint) — and once more after the peer path has failed
  (`web_seed_fallback` in `download_phase`). The rule this records: a job fails only after
  every source it was given has been tried. Implemented by `0009` (the fallback and the DHT
  filter) and documented with the BEP 29 handshake rules in `0014`, on the torrent agent's
  port series that landed on r10.

- **The python binding's encryption enum is not the C++ header's.** In libtorrent 2.1.3's
  python binding `pe_forced` is 0 and `pe_disabled` is 2 — the reverse of the header's
  order — so a literal `2` in a harness meant "never encrypt" while its log said "forced".
  Every setting and every log line carrying one of these numbers is read through the
  binding's own enum, never from the header.
- **MSE is proven by behaviour, bytes and refusal — not by `peer_info.flags`.** In this
  binding libtorrent 2.1.3 reports `peer_info.flags` as 131242 for an encrypted peer in both
  directions, which carries neither `rc4_encrypted` (0x80000) nor `plaintext_encrypted`
  (0x100000); the field is not the per-peer statement the C++ header suggests. The proof used
  instead: libtorrent's first 96 bytes on the wire are an MSE handshake when it is forced
  (`6d f8 …`, not the `13` of a plaintext handshake), the transfer completes byte-exact, and
  the two refusal runs fail with libtorrent's own record saying it was forced / plaintext-only.
  Anyone looking for the flag again should know it was checked and set aside for a reason.
- **A seeder is a public door: it carries limits, and a refusal says why.** Every accepted
  connection on the seeding listener used to become a thread that lived for the length of that
  peer's session, so a loop of connects grew the thread count without bound and could stop the
  program; the same loop also slept 150 ms after every accept, so the listener took about six
  connections a second and queued the rest. Admission is now decided at accept time against
  two limits: a total that is always in force (default 200, the same number libtorrent's
  `connections_limit` starts from) and a per-address limit (default 16). The excess is closed
  immediately, with the reason recorded in the job state (`seed_refused`, `seed_last_refusal`)
  and on stderr, so a refused peer is never silent. The per-address limit is deliberately not
  1: two peers behind one NAT, or a client opening a second connection while the first
  finishes, are ordinary traffic, and libtorrent's `allow_multiple_connections_per_ip = false`
  refuses exactly those. Both numbers are overridable with `AFRAIM72_SEED_MAX_CONNECTIONS` and
  `AFRAIM72_SEED_MAX_CONNECTIONS_PER_ADDRESS`, and zero is never honoured, because a limit of
  zero is a closed door dressed as a setting. The proof is
  `a_seeding_listener_refuses_connections_past_its_limits_and_says_why`: 24 connections in a
  loop against 3 slots leaves exactly 3 connected and 21 closed with the reason, the thread
  count read from `/proc/self/task` stays at 3 instead of following the connection count, and
  the threads leave when their peers do.
- **A setting is what the session ended up with, not what we asked for.** The LSD harness built
  its settings dict with a second `"enable_lsd"` key further down the same literal, so the value
  read from the environment was silently overridden and the run proved nothing while its
  environment said local discovery was on. Python dict literals keep the last duplicate, and
  nothing warns. The rule that catches it, and that already caught the encryption enum: after
  the session is built, read every setting back (`get_settings()`) and print it next to the
  value that was intended. A run whose read-back disagrees with its input is a harness bug, not
  a product finding, and it has to be fixed before anything is concluded from it.
- **One torrent document, written once and handed to both sides.** The LSD seeder script rebuilt
  the torrent from the payload with `create_torrent` and re-bencoded it; the result carried a
  different infohash than the one libtorrent reported for the same data, so the seeder announced
  one torrent and our engine looked for another, and the run looked like a discovery failure.
  Any two-sided test shares the exact bytes of the document: a rebuild, a re-encode, or a
  "same fields" reconstruction is a different torrent.
- **Every setting, policy and enum is read back from what the other side actually sees.** Not
  from what we wrote, not from the header, not from the label we gave it. Three different traps
  in one round proved it: libtorrent's python binding has `pe_forced` where the C++ header has
  `pe_disabled`, a duplicate key in a settings dict silently overrode the value read from the
  environment, and a `prefer` policy in libtorrent's own log meant it was free to fall back to
  plaintext. In all three the code read correctly and the run meant something else. So the rule
  is mechanical: apply the value, read it back from the other side (`get_settings()`, the peer's
  log, the bytes on the wire), print both, and treat any disagreement as a harness bug that has
  to be fixed before the run is allowed to prove anything.
- **Seeding limits stop our seed; in libtorrent they are a queue priority.** Measured on
  libtorrent 2.1.3 with the settings read back from the session (`share_ratio_limit=50`,
  `seed_time_limit=5`, i.e. 0.50 and 5s): a seed whose payload was already on disk kept
  seeding until it had uploaded 262144 bytes at ratio 1.00 against the 0.50 limit, and in
  the time case was still seeding after 60 seconds against the 5 second limit. So on that
  side the two settings are not stop commands. Interpretation, from reading the source and
  not from a measurement: `torrent.cpp` v2.1.3, `seed_priority()` around line 10184, sets
  only the `seed_ratio_not_met` bit of a seed's queue priority, and that bit needs
  `fin_time*100/download_time < seed_time_ratio_limit`, which a payload that was never
  downloaded can never satisfy; the torrent is stopped only when the auto-managed queue
  takes its slot. Ours stops the seed at the limit and records why in `seed_stop_reason`.
  That difference is deliberate: the stop is what the app shows a person, so someone
  comparing our behaviour with libtorrent on the same settings will see a real difference,
  and the state explains it rather than leaving it to be guessed.
- **The IPv6 discovery group is joined; its delivery is unproven on this machine.** The
  socket is created, `IPV6_V6ONLY` is set so it shares port 6771 with the IPv4 one, and
  `ff15::efc0:988f` is joined on the default interface and on loopback. What could not be
  shown here is a datagram actually crossing that group: `ip link set dev lo multicast on`
  answered `RTNETLINK answers: Operation not permitted` (exit 2), `/sys/class/net/lo/flags`
  stayed `0x9` (up and loopback, no MULTICAST bit), and the only IPv6 address on this
  machine is `::1` on `lo`, so a send to `[ff15::efc0:988f]:6771` returns `Network is
  unreachable`. That is an environment limit, not a code path: the IPv4 group still
  delivers, and the failure is logged rather than swallowed. Proving IPv6 discovery needs a
  host whose interfaces carry IPv6 multicast.
- **BEP 14's announcement carries no address field, and neither do we.** The message is
  `Host` (the group it was sent to), `Port`, `Infohash` and an optional `cookie` - there is
  no `ip` header to fill in, on either group, so a v4 address cannot leak into a v6
  announcement. The `ip`/`ipv6` parameters people remember belong to the HTTP tracker
  announce, which is a different protocol; our tracker announce sends neither, and that is
  where an IPv6 address would have to be added if a tracker is to learn it.
