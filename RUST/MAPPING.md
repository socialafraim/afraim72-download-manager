| `BrowserIntegration.cs` — staging, validation, ZIP | `browser_integration.rs` | slice: registry/install in `launch_host.rs` |
| `Program.cs` — options, dispatch, data dir, shell hand-off | `cli.rs` + `crates/afraim72-cli` | CLI half only (WPF host is rule 13.5) |
| `CrashReports.cs` | `crash_reports.rs` | full (panic-hook difference documented) |
| `CredentialResolver.cs` | `credential_resolver.rs` | full |
| `DownloadEngine.cs` — list, lifecycle, segment map, HTTP and FTP jobs | `download_engine.rs` | slice: torrent job and shell-owned flows absent |
| `DownloadEngine.cs` — `SanitizeName`, `UsefulName`, MIME map, `EnsureExtension`, `DisplayNameFromUrl`, `Unescape` | `download_names.rs` | full |
| `Ef2Import.cs` | `ef2_import.rs` | full (one suspected C# bug in `KNOWN_BUGS.md`) |
| `UpdateCheck.cs` | `update_check.rs` | full |
| `UrlList.cs` | `url_list.rs` | full |
| `YtDlp.cs` | `yt_dlp.rs` | slice: tool installers code-reviewed, not executed |

| `DownloadEngine.cs` — FTP wire (SIZE/REST/RETR, explicit FTPS) | `ftp_client.rs` + `download_engine.rs::run_ftp_job` | plain FTP end-to-end; FTPS code-reviewed, no TLS server here |

## Not ported

| C# source | Reason / gate |
|---|---|
| `TorrentJob.cs` | needs a Rust BitTorrent crate; no MonoTorrent equivalent. Owner-level choice (name, version, license) required before adding one — recorded in `MIGRATION_PLAN.md` §9 and `PORTING_STATUS.md`. |
| `DownloadEngine.cs` — FTP wire (SIZE/REST/RETR, explicit FTPS) | needs an FTP client decision; the pure rules (scheme classification, proxy refusal, credential order, name sanitising) are not yet separated. |
| `Store.cs` | `store.rs` | full |
| `Strings.cs` — EN + AR tables | `strings.rs`, `strings_data.rs` | full (1830/1831 entries) |
| `ThemePalette.cs` | `theme_palette.rs` | full |
| MonoTorrent 2.0.7 `BanListParser`/`BanList`/`RangeCollection` | `torrent_blocklist.rs` | verbatim port |
| `TorrentJob.cs` — bencode/metainfo, magnet, preview, payload paths, priority/limit rules | `torrent_meta.rs` | full for the metadata half |
| `TorrentJob.cs` — peer wire, pieces, trackers, magnet metadata | `torrent_wire.rs` + `download_engine.rs::run_torrent_job` | slice: multi-peer fan-out remains |
| Mainline DHT (BEP 5) for magnet peer discovery | `torrent_dht.rs` | minimal get_peers with bootstrap nodes |
| `TorrentLimits.cs` | `torrent_limits.rs` | full |
| `UiFit.cs` | `ui_fit.rs` | full |
| `UpdateCheck.cs` | `update_check.rs` | full |
| `UrlList.cs` | `url_list.rs` | full |
| C# source | Reason / gate |
|---|---|
| `TorrentJob.cs` | needs a Rust BitTorrent crate; no MonoTorrent equivalent. Owner-level choice (name, version, license) required before adding one — recorded in `MIGRATION_PLAN.md` §9 and `PORTING_STATUS.md`. |
| `DownloadEngine.cs` — FTP wire (SIZE/REST/RETR, explicit FTPS) | needs an FTP client decision; the pure rules (scheme classification, proxy refusal, credential order, name sanitising) are not yet separated. |
| `Afraim72.Wpf` — remaining kit RPCs, ShellDialogs, TrayHost, ClipboardWatcher, SingleInstance | a native tao/wry shell exists (`crates/afraim72-ui`) and serves `Web/*` verbatim; these services remain. |

## Golden fixtures

`tools/csharp-harness` records the C# answers for the pure helpers into