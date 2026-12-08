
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

- `sparse_file::mark_sparse` contains one justified `unsafe` call to `DeviceIoControl`, mirroring
  the C# P/Invoke exactly: valid file handle, fixed control code, null buffers, no ownership
  transfer. Failure falls back to "preallocated". Reason recorded inline.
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
- Gate script `RUST/tools/gate.sh`: prints each of fmt/clippy/test's real exit code. Reading `$?` after a `| grep` pipe reports grep's status, which can hide a failure.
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
- Shell: `tao` 0.34 + `wry` 0.54 were added after the owner explicitly authorised UI work and
  pointed at the approved kit. They keep the existing HTML/CSS/JS byte-for-byte, which rule 2 of the
  main repo requires; a native Rust UI would have been a redesign. The new crates are pulled in with
  wry's default `protocol` feature so `with_custom_protocol` can serve the kit from the source tree.
  `arboard` 3 (MIT/Apache-2.0) was added for clipboard text; a loopback port replaces the named
  mutex for single-instance so the shell has no extra unsafe Windows calls.
- DHT: no crate was added — KRPC is a handful of bencoded UDP messages over the parser already in
  `torrent_meta`, and a small bootstrap-and-closest table is enough to turn a magnet into peers.
  A long-lived DHT node that answers other peers is deliberately out of scope.
- Tray and packaging: `tray-icon` 0.20 (MIT/Apache-2.0) was added for the notification-area icon;
  its event handler feeds the tao event loop through a user-event proxy, so the kit's window buttons
  and the icon use one path. `tools/package.ps1` builds both release binaries, stages them under
  `cache/release/rust`, zips them and writes SHA-256 sums from the actual files.