# DIFFERENCES.md

Anything that behaves differently or could not be ported, with reason.

> **Numbering note (2026-12-09).** Entries run 1-4 and 34-55. Items **5-33 are absent and cannot be
> recovered**: every revision in the repository starts with the same jump. The initial commit
> `2f102dc`, which added the whole Rust tree, already goes from item 4 to item 34, and the v2.16 copy
> of this file has the same hole, so there is no earlier text in git history to restore. The
> numbering is left as it is rather than closed up, so references to "item 45" elsewhere in the kit
> keep pointing at the same entry. Read the count as **26 entries present**, not 55.
>
> **Corrections in this revision**, against commit `2415a477bb5600de2b2ac162bfae3e2d4d9c9c94`
> (v2.19.0): item 3 lost its second half to a paste accident and is restored; the fragment welded
> onto the end of item 4 is restored as item 52; items 42, 43, 44 and 47 had gone stale and are
> corrected. Items 45, 46 and 48 were already accurate and are unchanged, except for two stale
> `a72://` sentences inside 45 and 46, which are marked and replaced because that scheme does not
> exist in the tree: the kit is served from the `web` folder beside the executable (item 43).
>
> **Later revisions.** At `9337076` items 49, 50 and 51 were replaced by the audit's text and three
> entries were added: 53 (the DHT `announce_peer` token), 54 (the two wire-reading bounds) and 55
> (the torrent row's size and progress). At `d0684ec` item 43 was rewritten again to name the exact
> native-command set the shell answers and to point at the ten images in `docs/screenshots/`. So
> from `9337076` on the entries present are 1-4 and 34-55, 26 in all, and a later entry takes the
> next number rather than reopening a gap.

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
   discovery, the native-messaging host manifest, atomic staging, `bridge.json` preservation and ZIP
   packaging. `launch_host` carries the `afraim72:` launch-URI parsing, the Windows protocol handler
   as a generated `.reg` file and the Linux `.desktop` file. The registry side is a file, not an
   import: `windows_protocol_reg` writes the `HKCU\Software\Classes\afraim72` keys into text and
   `install_protocol_windows_regfile` saves it for the owner to run, refusing a binary path that
   contains a control character because a raw newline there could forge an `[HKEY_...]` line
   (`launch_host.rs:67-99`). Nothing in the Rust tree calls the registry itself.

4. `CrashReports.Install` (src/Afraim72.Core/CrashReports.cs): C# hooks AppDomain.UnhandledException
   and TaskScheduler.UnobservedTaskException. Rust installs one `std::panic::set_hook` for
   uncaught panics; an unobserved detached task cannot be observed the same way. The report
   format, timestamped file name, silent write, listing and 20-file trim are ported identically.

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
    are implemented directly so a loopback seeder can prove them. Peers now arrive from the HTTP and
    UDP trackers, the DHT and PEX into a bounded per-job pool (`PEX_POOL_CAP`), and a run works
    through that pool in rounds (`for peer in &peers`, `torrent_manager.rs:1510`) instead of against
    a single verified peer; piece selection and choking are not libtorrent's. A magnet reaches its
    peers through the DHT and ut_metadata, so a magnet with no tracker is no longer stuck (items 45
    and 46). File layout and the infohash still come from `torrent_meta.rs`.

43. Shell (`crates/afraim72-ui`): the C# WebView2 host is replaced by tao + wry, and the approved
    kit is `RUST/web` (index.html + bridge-real.js + assets), resolved at run time from the `web`
    folder next to the executable (`paths::web_dir`, overridable with `AFRAIM72_WEB_DIR`), which is
    the folder the installer fills from `bin\web\*`. The `a72://` custom protocol and the
    `src/Afraim72.Wpf/Web` copy it used to serve are gone. wry's IPC surface is
    `window.ipc.postMessage`: an injected script (`SHELL_JS`) exposes `window.__a72shell` to the
    page and the native replies are dispatched back as events, so the kit's own bridge keeps
    working unchanged. The shell answers exactly the commands it implements, the match arms in
    `desktop.rs` from `dialog.openFiles` to `autostart.set`, and every other name comes back
    `{"ok": false, "error": "unknown native command: …"}`, never an invented success. CI builds
    this crate on Windows (`windows-build`), and the kit itself was captured at commit `401eea5`:
    ten images in `docs/screenshots/`, each with its size and SHA-256 in
    `docs/screenshots/SCREENSHOTS-MANIFEST.md`. They are headless-Chrome renders of the kit, not
    screenshots of the wry window; the two RTL images prove the layout direction only, because no
    language carries translated strings in this build. Opening the window on a real Windows desktop
    is still the G3 gate.

44. Shell services: single instance is a real Win32 named mutex
    (`Local\AFRAIM72.Desktop.SingleInstance`) plus a named event
    (`Local\AFRAIM72.Desktop.Activate`) that carries "raise the window" from a second launch to the
    first (`crates/afraim72-ui/src/single_instance.rs`); the earlier loopback port marker is gone.
    The clipboard watcher polls every 700 ms with `arboard` instead of a Win32 clipboard-event hook,
    so a link copied and replaced inside one frame can be missed; the URL filter and the two
    settings that gate it are the C# ones. The notification-area icon exists
    (`crates/afraim72-ui/src/tray.rs`, `Shell_NotifyIconW`, with إظهار · إخفاء · خروج) and raises
    this app's own window through the tao event loop; item 47 says what is and is not verified about
    its visible position.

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
    (A trailing fragment here described the shell's `a72://` handler; that scheme does not exist at
    this commit, so it is dropped. See item 43.)

46. The DHT bootstrap routers are overridable with `AFRAIM72_DHT_BOOTSTRAP` (comma-separated) so the
    gate can point the production code path at a loopback node; production uses the three public
    routers. Magnets with no tracker now continue with the DHT peers that served their metadata,
    instead of failing for lack of an announce URL. (A trailing fragment here described an `a72://`
    asset parity test; the scheme is gone and no test in this tree compares page assets that way, so
    it is dropped for the same reason as in item 45. See item 43.)

47. Packaging: the Rust build ships an Inno Setup installer (`installer/AFRAIM72-Setup.iss`) and a
    portable zip, both produced by CI with `SHA256SUMS`. The installer stages `afraim72-webui.exe`,
    `afraim72-cli.exe`, the desktop `afraim72.exe` (only under `#define HasDesktop`), `web\*` (the
    approved kit) and `extension\2.6.0\*`, so the app is self-contained and does not read the kit
    from a source tree at run time. It is **unsigned**, so SmartScreen warns on first run. The tray
    icon is created and wired, but a taskbar capture after launch did not show it outside the
    overflow area, so only its construction and click handling are verified, not its visible
    position.

48. FTPS is now tested against a real TLS server. `FtpControl` carries an optional connector that
    only the test constructor can set (`connect_trusting`, compiled under `#[cfg(test)]`), so the
    production path still builds the default `native-tls` verifier. The fixture certificate is a
    checked-in self-signed cert for 127.0.0.1; the test trusts it as a root instead of disabling
    validation, and both the control and the data connection complete a real handshake. The engine
    job itself is not run over FTPS in the gate (it would need an injection point in
    `run_ftp_job`); the scheme rule that selects secure mode is asserted separately.

49. MSE/PE (`torrent_mse.rs`) now follows the specification byte for byte, which it did not
    before: the DH group was RFC 2409 group 1 instead of the MSE prime (the two agree for 84
    bytes and differ in the last 12, so every shared secret was wrong), the RC4-160 streams were
    used from byte 0 instead of after the 1024-byte discard, the keys were a truncated
    `SHA1("keyA" || S)` without the SKEY input, and neither side searched past the unknown
    padding for the peer's verification constant or `SHA1("req1" || S)`. All four are fixed:
    `DH_PRIME` is the specification's prime, `rc4_160` applies the discard, the keys are the full
    `SHA1("keyA"/"keyB" || S || SKEY)` with the infohash as SKEY, and the initiator scans up to
    616 bytes and the acceptor up to 628 bytes from the connection start for the VC and the req1
    hash (each candidate offset starts a fresh keyB stream). The specification's own fail-fast figure
    is 608 bytes for the packet, so 628 is that plus the 20-byte `SHA1("req1" || S)`, which is how
    the code names it in the error it raises. The proof is a transcript: the `TR_*` constants in the
    test module are bytes produced by a separate Python implementation written from the
    wiki.vuze.com specification text, not by this module. That implementation is not checked in, so
    how the bytes were made is a claim in a comment rather than something a reader can re-run; what a
    reader can do, and what the sign-off review did, is re-derive them from the specification's prime
    and formulas (public keys as `g^x mod P`, `S` from both sides, `keyA`/`keyB` as
    `SHA1("keyA"/"keyB" || S || SKEY)`, `req1` as `SHA1("req1" || S)`, the `keyA` keystream after
    the 1024-byte discard, and a payload that decrypts to `HELLO-FROM-B` at `keyB` offset 17), which
    reproduces every one of them. Our initiator,
    driven with the reference's private key and PadA, must reproduce its public key, its req1
    hash and obfuscated infohash, decrypt its `VC`/`crypto_select`/PadD answer from behind its
    PadB and read its payload; our acceptor, driven with the reference's bytes, must answer with
    exactly the reference peer's public key, PadB, VC, select and PadD bytes. Both directions are
    pinned, plus a long-PadA case and the 628-byte fail-fast limit. What is still unproven: no
    live encrypted peer has ever been contacted, the loopback proofs are our own accept on the
    other end, so they show self-consistency, and only the reference transcript shows
    compatibility. The connection policy (`torrent_wire::PeerCrypto`: off / prefer / require) is
    unchanged, defaults to **off**, and is still not exposed over the RPC surface (only
    `AFRAIM72_TORRENT_ENCRYPTION` and `TorrentManager::set_crypto_policy`).

    The initial payload (`len(IA)`) now has a 4096-byte cap of its own, `MAX_INITIAL_PAYLOAD`.
    That cap is **new, not restored**: before it the field was bounded only by its 16-bit wire
    width, so a peer could make the acceptor reserve up to 64 KiB per handshake, and no earlier
    build of this project ever had a smaller limit.

50. uTP (`torrent_utp.rs`) is the BEP 29 transport with LEDBAT: the 20-byte header, SYN/SYNACK,
    windowed DATA with `ST_STATE` acknowledgements, retransmission on a timeout, FIN and RESET,
    and a congestion window that LEDBAT moves by the measured queueing delay. The window field it
    advertises is now the receive buffer (`MAX_PENDING_BYTES` minus what is already buffered) and
    the sender stops at `min(cwnd, peer_wnd)`: before, the advertised `wnd_size` was the
    congestion window, a statement about the path, not about the receiver, and the sender
    ignored the peer's window entirely, so a peer with a slow reader was told to push as fast as
    LEDBAT allowed and then dropped what it could not hold. Both are pinned by tests: a peer that
    advertises one segment stalls the sender at one segment instead of two congestion windows,
    and an idle reader advertises its whole buffer rather than its cwnd. It is a peer transport in
    the download path: the PEX entry's `added.f` bit 0x01 is carried into the per-job pool as
    `torrent_wire::PeerHint`, the session opens such a peer over uTP first
    (`PeerTransport::PreferUtp`) and falls back to TCP when the attempt fails, and
    `AFRAIM72_TORRENT_UTP=off` forces TCP. A peer that did not advertise the flag is never tried
    over uTP. A session is full duplex at the application level (data that arrives while `send`
    waits for acknowledgements is acknowledged and buffered for the reader, capped at
    `MAX_PENDING_BYTES`). Still missing: no keep-alive, no selective acknowledgement, no path-MTU
    discovery, and a session has no timer thread, retransmission happens inside `send`/`recv`, so
    a peer that goes silent only fails when the application next waits on the stream. Loopback and
    in-process only: no live uTP peer has ever been contacted, and the end-to-end proof is a
    verified download from a UDP-only loopback seeder, which proves consistency with our own
    accept, not compatibility with another implementation.

51. Transport selection is per peer, and the flag it uses is only as good as the source that
    carried it: trackers and the DHT report a bare address, so their peers arrive as
    `PeerHint::tcp` and are always opened over TCP, even when they would accept uTP. Only a PEX
    entry can raise a peer to uTP. There is no uTP listener either, the node opens uTP sessions
    and never accepts an inbound one, so the flag is honoured in one direction only.
    One outgoing header still carries the default `wnd_size` of 0: `close()` builds its FIN with
    `UtpHeader::new`, which leaves the field at zero, and under the reading this round settled on
    (zero means stop) that FIN is a stop on the wire. It is harmless because the session is ending
    and nothing follows it, but it is the one header we send that does not advertise
    `receive_window()`, and it is written down here rather than left for a reader to find.

52. Queue dispatch leaves items that need a later pipeline (an HLS playlist, a video page)
    **queued and skipped, not failed** — C# would have started them and failed them somewhere deep
    inside; leaving them queued means a later pipeline picks them up instead of a red row that has
    to be restarted by hand.
    This entry was recovered from the paste accident described at the top of this file: the text had
    been welded onto the end of item 4. It is restored as written, minus the claim that three tests
    cover it: at `d0684ec` no test asserting this behaviour could be found (searches for the three
    described cases in `download_engine.rs` came up empty), so treat the behaviour as described and
    untested until someone points at the tests.

53. The DHT's `announce_peer` used to accept any token, so any host could fill the peer store
    from a spoofed source address. It now requires the four-byte token this node issued to that
    exact address (`token_for(local id, source address)`) and refuses with a named reason
    otherwise; a test proves a bogus token and a missing token are both refused and store nothing,
    and that the token from a real `get_peers` reply is accepted and served back. The token itself
    is still the BEP 5 `SHA1(local id || address)` prefix with no secret and no rotation: a token
    issued to an address stays valid for the life of the process, which is weaker than the
    spec's rotating secret (it does not stop a host that once talked to us, only one that never
    did).

54. Two wire-reading paths could be driven past their bounds by the peer. A one-byte message
    (a legal frame that carries only an id) indexed `body[1]` in the BEP 9 metadata fetch and
    panicked the thread; it is now skipped like any other non-extended message. The piece index
    in a `ut_metadata` answer is chosen by the peer, and the fetch used to `resize` its vector to
    that number; it is now checked against the metadata size the same peer declared (and a
    declared size above `MAX_METADATA_BYTES`, 8 MiB, is refused outright), so a peer cannot make
    the fetch allocate on its word. Both have regression tests that feed the offending frames
    through the real fetch loop.


55. The download-list row a torrent shows is an engine item created at add time with no size and
    no progress, and the HTTP engine never drives a torrent item, so the row used to sit at
    "queued" with an unknown size for the whole transfer. `TorrentManager::attach_engine` now
    gives the manager the store, and every state change and every verified piece copies the job's
    measured size, received bytes, state and error into that row, keyed by infohash
    (`DownloadEngine::sync_torrent_item`); `DownloadItem::received`/`percent` read the torrent's
    own counter so the row reports real progress without pretending to have segments. Tests cover
    a real loopback transfer reaching 100% in the row and an honest failure carrying its text.
    What is not mirrored: per-file rows and segments (the details screen reads those from
    `torrentList`/`torrentDetails`, not from this row), and the row is only as fresh as the last
    push, a job whose worker dies without a state change leaves the last numbers it pushed.

56. The two Windows workflows do not produce byte-identical installers from the same
    commit: `windows-build` produced a 6,695,426-byte setup exe and `windows-desktop`
    6,697,429 bytes for the same tree (run 48223694084 against 48223694139). The
    difference is inside the Inno Setup wrapper and its cause is not established here.
    Every hash this project quotes is therefore per workflow and per run, and the
    authoritative hashes for a download are the ones in that release's own
    `SHA256SUMS.txt`, never a hash copied from a CI run.

## Process-wide gaps (not per module)

- **No port mapping.** UPnP and NAT-PMP are absent from the tree: no forward, no lease, no teardown.
  A torrent that needs an inbound port stays unreachable from outside the LAN.
- **Encryption is implemented but unreachable.** MSE/PE defaults to `Off` and has no settings key and
  no RPC (item 49), so a user cannot turn it on from the app.
- **No uTP listener** (item 51): the node dials uTP and never accepts an inbound uTP session, so the
  transport works in one direction in practice.
- **No automatic seeding.** `Seeding` is reached only through an explicit `TorrentManager::seed`
  (`torrent_manager.rs:21-22, 1135`), which binds a listener on `0.0.0.0:0` and serves verified
  pieces. Nothing seeds on its own when a download completes.
- **The DHT serving node is not started by the engine.** `torrent_dht::spawn_node` exists, but the
  magnet path runs its own client on demand, so serving and looking up need two nodes (item 45).
- **The installer is unsigned**, so SmartScreen warns on first run.
- **Not verified, and therefore not claimed:** the tray icon's visible position in the notification
  area, the installer's own run on a clean machine, and any live-network behaviour (NAT, firewall,
  external trackers).
