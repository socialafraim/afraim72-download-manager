# MAPPING.md — module inventory (regenerated from the tree, R9)

> Regenerated 2026-12-09 (R9). The previous copy of this file was corrupted
> (duplicated tables, ported rows listed under "Not ported", references to a
> C# harness that does not exist here). The C# reference tree is NOT present
> in this sandbox, so this file claims NO differential parity — it lists what
> the Rust tree contains. The C# class names below are the ones the modules
> were written against in earlier recorded rounds (owner tree), kept only as
> historical labels.

## Engine / library (`crates/afraim72-core/src`, 69 `pub mod`)

| module | role |
|---|---|
| `app_events` | event bus (AppEvent publish/subscribe) |
| `app_log` | ring + disk log with secret redaction in `line()` |
| `assemble` | part-file assembly, fsync before rename (E-6c) |
| `autostart` | HKCU Run / .desktop autostart entries (D-14) |
| `bridge_signing` | browser-bridge token/nonce/stamp signing |
| `browser_api` | browser surface RPC (add/settings/list + sanitizers) |
| `browser_integration` | native-messaging manifests for the five browsers |
| `cli` | headless runner: args, duplicate policy, run_item_now |
| `cookie_jar` | cookie parsing/persistence for the engine |
| `crash_reports` | panic hook + crash report files |
| `credential_resolver` | URL vs item credential precedence |
| `digest` | digest auth challenge handling |
| `disk_guard` | free-space guard for the downloads root |
| `download_engine` | the engine: lifecycle, tick fold, zombie re-launch, uniqueness |
| `download_names` | name sanitising / useful name / MIME map |
| `ef2_import` | .ef2 import (C#-parity UTF-16-first bug kept, see KNOWN_BUGS #1) |
| `engine_post_steps` | post-completion steps (hash/web-mark/scan) |
| `engine_probe` | URL probe (206 Content-Range authority, E-6a) |
| `engine_pure` | pure helper rules + hand-written tests |
| `engine_sync` | store/live-state sync helpers |
| `ftp_client` | FTP wire client (SIZE/REST/RETR, explicit FTPS) |
| `hls_job` | HLS worker (m3u8 parse, AES-128 keys, segment fetch, .ts out) |
| `headless` | headless session shape |
| `host_limits` | per-host connection caps + learned 429/403 penalties |
| `http_transport` | shared HTTP client construction |
| `integrity` | checksum verification / bad-hash quarantine |
| `language_packs` | UI language tables (kept, zero production callers) |
| `launch_host` | protocol/launch host helpers |
| `mcp_server` | JSON-RPC over stdio (`--mcp`) |
| `models` | shared data models (DownloadItem, NewDownload, settings) |
| `native_launch_host` | `--native-host` native-messaging loop |
| `paths` | the one data-dir resolver + `\\?\` extended paths (D-1/D-10) |
| `playlist_job` | playlist (yt-dlp) job shape |
| `post_download_pipeline` | completion pipeline driver |
| `power_guard` | SetThreadExecutionState keep-awake |
| `process_runner` | child process runner (CREATE_NO_WINDOW on Windows) |
| `rss` | RSS/Atom feed parsing |
| `rss_rules` | feed watch rules |
| `safe_archive_extractor` | archive extraction with path confinement |
| `safe_zip_extractor` | ZIP extraction with entry-name normalization + escapes |
| `scheduler` | schedule-window lookup (quota counters live on the engine) |
| `secret_store` | DPAPI-backed secret storage (`a72dpapi:` never plaintext) |
| `seed_policy` | torrent seed policy rules |
| `segment_planner` | segment plan from probe + host caps |
| `segment_pump` | segment workers (pump) |
| `segment_request` | ranged request construction |
| `server_digest` | server-side digest helpers |
| `settings` | settings load/save/defaults |
| `sparse_file` | part-file preallocation via `ensure_size` (set_len; no sparse marking in this tree) |
| `store` | downloads.json persistence + .bak + corrupt quarantine (D-8) |
| `strings` | UI strings tables (kept, zero production callers) |
| `structured_log` | structured log lines |
| `test_http` | test-only HTTP fixtures |
| `theme_palette` | UI palette rules |
| `torrent_blocklist` | MonoTorrent ban-list port |
| `torrent_dht` | minimal BEP-5 DHT get_peers |
| `torrent_files` | torrent file selection/priority (BEP-15 scrape in engine) |
| `torrent_limits` | torrent limits port |
| `torrent_manager` | torrent job manager |
| `torrent_meta` | bencode/metainfo/infohash |
| `torrent_pex` | BEP-11 PEX wire format |
| `torrent_udp_tracker` | UDP tracker announce |
| `torrent_wire` | peer-wire protocol |
| `trash` | the engine's trash/undo journal (`<data>/trash.json`, atomic tmp+rename) |
| `ui_fit` | UI fit rules |
| `update_check` | update check + SHA256SUMS-gated install (D-11) |
| `url_list` | URL list import/export |
| `watched` | watched-folder rules |
| `yt_dlp` | yt-dlp driver (resolve/playlist RPCs) |

## Binaries

| crate | role |
|---|---|
| `afraim72-cli` | headless CLI; also `--mcp`, `--native-host`, `install-native-host`, `install-protocol`, `serve` hand-off |
| `afraim72-webui` | local interface server + browser bridge (session cookie, Host 421, no open CORS) |
| `afraim72-ui` | desktop-shell STUB — real tao/wry body in the owner's 2.18.x tree; not shipped in R9 |

## Deliberately out of scope here (honest)

- Differential C# parity harness: absent in this sandbox, not claimed anywhere.
- Full desktop shell: owner-tree work (2.18.x line), stub only here.
