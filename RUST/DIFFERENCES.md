# DIFFERENCES.md

Anything that behaves differently or could not be ported, with reason.

1. `AppLog.Redact` (src/Afraim72.Core/AppLog.cs): the C# regex redacts only one token after a
   sensitive key, so `Authorization: Bearer SECRET` logs the secret. This is a security bug —
   per the migration rules it is NOT shipped as parity. Rust consumes a second token too.
   See KNOWN_BUGS.md #2.

2. `SafeArchiveExtractor.ExtractTar` (C#): the earlier slice used `tar` 0.2.14, whose streaming
   reader has no entry types, so links and device records were not classified (the C# test for a
   symlink could not pass). This is now **fixed**: the dependency is `tar` 0.4.46 and the reader
   checks `EntryType`, materializing only `Regular`/`Continuous` records and counting everything
   else (links, FIFOs, character/block devices and the crate's metadata records) as skipped, as
   the C# reader does. `ArchiveExtractionTests` is ported by name, including the raw symlink and
   traversal fixtures.

3. `BrowserIntegration` (src/Afraim72.Core/Integration.cs): split across two Rust modules.
   `browser_integration` carries the connector constants, validation, newest-manifest source
   discovery, atomic staging, `bridge.json` preservation and ZIP packaging. `launch_host`
   The connector constants, validation, newest-manifest source discovery, atomic staging,
   `bridge.json` preservation and ZIP packaging ARE ported. Registry integration remains in
   the C# build until the Rust UI/CLI front end owns it.

4. `CrashReports.Install` (src/Afraim72.Core/CrashReports.cs): C# hooks AppDomain.UnhandledException
   and TaskScheduler.UnobservedTaskException. Rust installs one `std::panic::set_hook` for
   uncaught panics; an unobserved detached task cannot be observed the same way. The report
   format, timestamped file name, silent write, listing and 20-file trim are ported identically.
   or an HLS playlist) are **skipped while queued**, not failed — C# would have started them and
   failed them somewhere deep inside; leaving them queued means a later pipeline picks them up instead
   of a red row that has to be restarted by hand.

34. `HeadlessRunner` (`headless.rs`): the direct-link path is faithful in order and wording (`[probe]
    direct link` → `[done] … · sha256 ok|skipped`, exit 0/2/4), but the job runs **synchronously**,
    so C#'s 700 ms polling `[get] p% · speed · eta` line and its Ctrl+C `[paused] … resumable`
    (exit 5) have no equivalent yet — a hook needs a shared item view, which the engine does not
    expose while a job holds it. Video pages and any `-q` other than `best` stop before any work
    with exit 6 and one honest stderr line, rather than pretending the direct URL is what the caller
    asked for; C#'s `[probe] resolving …`, `[video] …` and the `no matching format` exit 3 appear once
    `YtDlp` is ported. `file_name_for` takes the last raw path part; C#'s `Uri.LocalPath` also
    percent-decodes it (`%20` → space), a difference that disappears only when `download_names::unescape`
    is wired into this path.

35. `Scheduler` (`scheduler.rs`): C#'s `Loop` is a `Task` with a 10 s delay and a cancellation
    token; here `tick` and `sync_tick` are explicit calls, so the host that uses this port must own
    the timer. C#'s `Process.Start(UseShellExecute: true)` for "open this file when done" becomes
    `cmd /C start` on Windows (shell association preserved); `RunSystemCommand` keeps the same
    split-on-first-space and `CREATE_NO_WINDOW`. `ParseTime` covers the `HH:mm[:ss]` forms the UI
    writes plus a few date-time forms; C#'s full `TimeSpan`/`DateTime` grammar (e.g. `1.02:03:04`)
    is not reproduced. The in-memory session state uses vectors instead of `HashSet`/`Dictionary`
    with a lock: there is one ticking thread, so the state cannot race, and the ordering this gives
    is deterministic. The quota counters moved onto `DownloadEngine` as public fields so the tick
    can reset them without a second copy. `CheckSyncAsync` reads `Content-Length` from the response
    **header** rather than `Response::content_length()`: reqwest reports the HEAD body's length (0),
    which would have made every unchanged file look changed.

36. `McpServer` (`mcp_server.rs`): the wire is byte-compatible with the C# server — the tests are
    the six `McpServerTests` driven through `handle`/`run`. `JsonDocument`'s cloned `JsonElement`
    becomes an owned `serde_json::Value`, so an id keeps its original JSON type. One deliberate
    formatting detail: C# `Math.Round(x, 1)` is banker's rounding, so the port uses
    `round_ties_even()` instead of `round()` for `percent`. `Content` serialises the payload to a
    JSON **string** inside the text block, exactly as C# does. C#'s `Uri.TryCreate` becomes
    `url::Url::parse`; the accepted schemes and the magnet name fallback are unchanged.

37. `Program.cs` CLI half (`cli.rs`, `crates/afraim72-cli`): the option rules, usage text, data-dir
    precedence, dispatch and exit codes are the C# ones, and the native-host early return is kept
    in the binary. The WPF shell itself is not part of this Rust work (rule 13.5), so a plain URL
    launch cannot open a window here: `launch_shell` returns exit **4** with the same
    "was not found" stderr line instead of claiming success. `/unregister-browsers` removes the
    native-messaging host registration via the ported `launch_host` half, not C#'s full
    `BrowserIntegration.UninstallAll` (which also removes protocol/file keys). C#'s
    `AttachToParentConsole` P/Invoke has no Rust equivalent; the binary is a console exe, so help
    and errors always reach the caller's streams. `Usage` is a raw string so the original
    indentation survives — a backslash-continued normal string silently stripped it.

38. `YtDlp` (`yt_dlp.rs`): the metadata/URL/progress/checksum halves are ports of the C# functions
    with their tests (`FfmpegChecksumTests`, `YtDlpProxyTests` by name). `async`/`Task` becomes a
    blocking `Command` with two reader threads and a polling `try_wait` timeout; the timeout kills
    the process and drains both pipes, matching C#'s `Kill(entireProcessTree: true)`. The two tool
    installers keep the C# order (published SHA-256 before any file is unpacked or executed) but
    only their parsers are tested — no ~200 MB source fetch is made in the gate. `MergeStreams`
    uses `Command::output()` (which drains both pipes) and deletes the half-written mux on a
    non-zero exit; a cancellation hook is not wired because there is no async token in the core.
    `ProxyArgs` keeps the typed scheme with `format!("{}://{}", uri.scheme(), authority)`, since
    the url crate's `as_str()` split alone loses it.

39. `BrowserApi` (`browser_api.rs`): no HTTP-server crate was added — a blocking `TcpListener`
    with one thread per connection implements the small raw HTTP/1.1 subset this bridge needs, and
    the tests speak the same bytes over a real socket. `async`/`Task.Run` becomes scoped threads,
    and the static singleton becomes an injected `Arc<Mutex<DownloadEngine>>`. HMAC stays in one
    crate (`hmac` 0.12 + the existing `sha2`); the two signature families differ only in key bytes
    and time units, exactly as C#. The response's CORS echo uses the request's `Origin` after the
    allowlist check, restoring the header the first draft dropped. The popup queue, config and
    pause/resume endpoints are ported; the shell-owned video flows (`/video-download`,
    `/video-queue`, `/torrent-file`, `/adopt`, `/open-video`, task open/pause) are not in the Rust
    workspace and answer 404 rather than claiming a window opened. `/resolve` uses the ported
    yt-dlp probe and returns 503 with "yt-dlp not installed" on a machine without the tool.

40. FTP (`ftp_client.rs`): C#'s `FtpWebRequest` is replaced by a direct control conversation over
    `TcpStream`. Plain FTP is proven end to end on a loopback server; explicit FTPS (AUTH TLS, PBSZ,
    PROT P) is implemented with `native-tls`/SChannel but not integration-tested here because no TLS
    FTP fixture exists. The proxy rule refuses the item before any socket opens, exactly as C#
    measured. A server without SIZE gets one open-ended stream (C# reopens RETR to read the declared
    length, which the port does not). The FTP integrity loop runs one pass only — a failed hash is
    reported instead of re-downloading; that second pass remains C#-only.

41. Torrent metadata (`torrent_meta.rs`): bencode is parsed directly, and the infohash is SHA-1 of
    the **raw** `info` byte range (key order and numeric spelling preserved), as MonoTorrent does —
    re-serialising would change the hash. Magnet base32 hashes are decoded to the 20-byte hex form;
    `+` is decoded as a space in magnet fields. A magnet cannot be previewed until a swarm answers,
    so `preview_source` refuses it instead of inventing file rows. Payload paths follow
    MonoTorrent's layout (multi-file under `<root>/<name>/<path>`, single-file directly under
    `<root>`), which is what the save-size and delete code must use. The peer/swarm download is not
    ported — this is a full wire engine, not a crate swap, and is left as a separate piece of work.

42. Torrent wire (`torrent_wire.rs`): no crate was used — the BEP 3 handshake, length-prefixed
    messages, 16 KiB piece requests, per-piece SHA-1, ut_metadata chunks and compact tracker peers
    are implemented directly so a loopback seeder can prove them. One verified peer per job replaces
    MonoTorrent's multi-peer fan-out and choking strategy; DHT/PEX are absent, so a magnet cannot
    discover the peers that would serve its metadata. A magnet `.torrent` link with a tracker still
    needs the metadata first. File layout and the infohash still come from `torrent_meta.rs`.

43. Shell (`crates/afraim72-ui`): the C# WebView2 host is replaced by tao + wry, and the approved
    Web kit is read from `src/Afraim72.Wpf/Web` through an `a72://` custom protocol — no copy was
    edited, so layout, colours and Arabic overlay stay byte-identical. wry's IPC surface is
    `window.ipc.postMessage`, so a small initialisation script maps `window.chrome.webview` onto it;
    replies are dispatched as `message` events on `window`. Only the RPCs the dashboard and queue
    need are wired to the real engine; the rest answer `{"error": "… does not implement {method}"}`
    instead of an invented success. The window was built (`cargo build -p afraim72-ui`) but not
    opened in this headless run, so no screenshot claim is made.

44. Shell services: the C# single-instance mutex is a loopback port marker here, which is observable
    from the same machine and needs no named-kernel-object P/Invoke. The clipboard watcher polls
    once a second with `arboard` instead of a Win32 clipboard-event hook, so a link copied and
    replaced inside one second can be missed; the URL filter and the two settings that gate it are
    the C# ones. The notification-area icon is still absent.

45. DHT (`torrent_dht.rs`): the Kademlia routing table is implemented — 160 buckets of `k` nodes
    (8), indexed by the first bit an id differs from the local id, with in-place refresh of a
    known node, eviction of a node only after it has failed, a third failure dropping it,
    `closest()` by XOR distance, `buckets_needing_refresh()`, and a random target inside a bucket
    for the refresh walk. Every reply feeds the table and every iterative lookup seeds its
    closest-set from it. `DhtClient::refresh` walks the stale buckets; `DhtClient::serve_once`
    answers `ping`/`find_node`/`get_peers` (with a per-endpoint write token) and
    `announce_peer`, so the node can serve others. `PeerStore` holds what other nodes announce
    (bounded per info hash and in how many info hashes it tracks, expiring after the TTL), so a
    served `get_peers` answers with real peers in `values` and not only a token; the 6-byte
    compact form is IPv4 only, so an IPv6 peer is left out of an answer rather than written in a
    form this node does not speak. `torrent_dht::spawn_node` runs the whole thing on its own
    thread with a stop handle and a served-query count. The engine's magnet path still drives its
    own client on demand and does not start a serving node of its own, and one socket has one
    reader, so serving and looking up need two nodes.
    ut_metadata replies carry the raw `info` dictionary only, so `wrap_info` rebuilds a metainfo
    wrapper with the magnet's first `tr=` value; a magnet with no tracker still has no announce URL.
    The shell's `a72://` handler strips the authority before resolving a file; the first visual
    capture proved this by showing the error text when the host was treated as a folder.

46. The DHT bootstrap routers are overridable with `AFRAIM72_DHT_BOOTSTRAP` (comma-separated) so the
    gate can point the production code path at a loopback node; production uses the three public
    routers. Magnets with no tracker now continue with the DHT peers that served their metadata,
    instead of failing for lack of an announce URL. The UI parity test reads `src`/`href` from the
    shipped `index.html` and compares each referenced asset with the bytes the `a72://` handler
    resolves — it proves the handler serves the same kit, not just that the page opened.

47. Packaging for Rust is a plain staged folder + zip with SHA-256 sums, not an installer. It ships
    the two binaries only — the approved Web kit is still read from the source tree at runtime — so
    it is not a standalone replacement for the C# Setup. The tray icon is created and wired, but a
    taskbar capture after launch did not show it outside the overflow area, so only its
    construction and click handling are verified, not its visible position.

48. FTPS is now tested against a real TLS server. `FtpControl` carries an optional connector that
    only the test constructor can set (`connect_trusting`, compiled under `#[cfg(test)]`), so the
    production path still builds the default `native-tls` verifier. The fixture certificate is a
    checked-in self-signed cert for 127.0.0.1; the test trusts it as a root instead of disabling
    validation, and both the control and the data connection complete a real handshake. The engine
    job itself is not run over FTPS in the gate (it would need an injection point in
    `run_ftp_job`); the scheme rule that selects secure mode is asserted separately.

49. MSE/PE (`torrent_mse.rs`) is implemented as libtorrent implements it: DH over the 768-bit
    MODP group, the obfuscated infohash, `crypto_provide`/`crypto_select`, RC4 in both
    directions, random padding and the initial payload. The connection policy
    (`torrent_wire::PeerCrypto`: off / prefer / require) is threaded through the peer session,
    the magnet metadata loop and the multi-file download, but the default is **off** so every
    existing plaintext path and fixture keeps its behaviour; `prefer` costs one extra connection
    to a plaintext-only peer (the MSE attempt is spent before the fallback). It is not exposed
    over the RPC surface yet — only `AFRAIM72_TORRENT_ENCRYPTION` and
    `TorrentManager::set_crypto_policy`. Nothing here has been tried against a live encrypted
    peer: the proofs are loopback handshakes and a recorded stream that shows the plaintext never
    reaches the socket.

50. uTP (`torrent_utp.rs`) is the BEP 29 transport with LEDBAT: the 20-byte header, SYN/SYNACK,
    windowed DATA with `ST_STATE` acknowledgements, retransmission on a timeout, FIN and RESET,
    and a congestion window that LEDBAT moves by the measured queueing delay. It is a peer
    transport in the download path: the PEX entry's `added.f` bit 0x01 is carried from the delta
    into the per-job pool as `torrent_wire::PeerHint`, the session opens such a peer over uTP
    first (`PeerTransport::PreferUtp`) and falls back to TCP when the uTP attempt fails, and
    `AFRAIM72_TORRENT_UTP=off` forces every peer onto TCP. A peer that did not advertise the flag
    is never tried over uTP. A session is full duplex at the application level (data that arrives
    while `send` waits for acknowledgements is acknowledged and buffered for the reader, capped at
    `MAX_PENDING_BYTES`), which is what lets a seeder send its bitfield while the leecher sends
    `interested`. Still missing: no keep-alive, no selective acknowledgement, no path-MTU
    discovery, and a session has no timer thread — retransmission happens inside `send`/`recv`, so
    a peer that goes silent only fails when the application next waits on the stream. Loopback and
    in-process only: no live uTP peer has ever been contacted, and the end-to-end proof is a
    verified download from a UDP-only loopback seeder.

51. Transport selection is per peer, and the flag it uses is only as good as the source that
    carried it: trackers and the DHT report a bare address, so their peers arrive as
    `PeerHint::tcp` and are always opened over TCP, even when they would accept uTP. Only a PEX
    entry can raise a peer to uTP. There is no uTP listener either — the node opens uTP sessions
    and never accepts an inbound one — so the flag is honoured in one direction only.

## Process-wide gaps (not per module)


