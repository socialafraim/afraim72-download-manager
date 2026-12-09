# Porting status · AFRAIM72 Download Manager (Rust)

State of the Rust port at commit `2415a477bb5600de2b2ac162bfae3e2d4d9c9c94` (v2.19.0, the version
`RUST/Cargo.toml:18` declares and every crate inherits).

**Suite numbers** come from the green CI run `48210703353` (job `147985877059`) on that exact
commit: `cargo test --workspace --all-targets --no-fail-fast` = **790 passed · 0 failed · 2
ignored**. The two ignored tests are the live FTP tests against `test.rebex.net` (no network fixture
in CI), not failures.

**Per-module numbers** are static counts of `#[test]` functions in each file at the same commit,
because the run reports suite totals only. They run higher than the run (861 `#[test]` in the
workspace against 790 executed) because tests behind `#[cfg(unix)]` and the two ignored ones do not
execute on Windows. Read the column as "tests written here", not "tests run here".

## Modules

`crates/afraim72-core/src/lib.rs` declares 75 modules. `lib.rs` is the crate root and `test_http` is a
test-only helper, so the table lists the other 74 in declaration order. State means: `ported` =
behaviour implemented and covered by tests in this tree; `partial` = implemented with a documented
gap, named by its DIFFERENCES entry; `no unit tests` = code present, no test in the file.

| # | Module | State | Tests |
|---|---|---|---|
| 1 | `app_events` | no unit tests | 0 |
| 2 | `app_log` | ported | 6 |
| 3 | `assemble` | ported | 2 |
| 4 | `bridge_signing` | ported | 16 |
| 5 | `browser_api` | ported | 59 |
| 6 | `browser_integration` | ported | 12 |
| 7 | `cli` | ported | 5 |
| 8 | `cookie_jar` | ported | 9 |
| 9 | `crash_reports` | ported | 1 |
| 10 | `credential_resolver` | ported | 12 |
| 11 | `digest` | ported | 4 |
| 12 | `disk_guard` | ported | 3 |
| 13 | `download_engine` | ported | 90 |
| 14 | `download_names` | ported | 11 |
| 15 | `durable` | ported | 3 |
| 16 | `ef2_import` | ported | 10 |
| 17 | `engine_post_steps` | ported | 2 |
| 18 | `engine_probe` | ported | 4 |
| 19 | `engine_pure` | ported | 7 |
| 20 | `engine_sync` | ported | 2 |
| 21 | `ftp_client` | ported | 10 |
| 22 | `headless` | no unit tests | 0 |
| 23 | `hls_job` | ported | 14 |
| 24 | `host_limits` | ported | 17 |
| 25 | `http_transport` | ported | 12 |
| 26 | `integrity` | ported | 3 |
| 27 | `language_packs` | ported | 1 |
| 28 | `launch_host` | ported | 14 |
| 29 | `mcp_server` | ported | 10 |
| 30 | `models` | ported | 12 |
| 31 | `native_launch_host` | ported | 5 |
| 32 | `paths` | ported | 8 |
| 33 | `playlist_job` | ported | 24 |
| 34 | `post_download_pipeline` | ported | 10 |
| 35 | `power_guard` | ported | 1 |
| 36 | `process_runner` | ported | 5 |
| 37 | `rss` | ported | 4 |
| 38 | `rss_rules` | ported | 16 |
| 39 | `safe_archive_extractor` | ported | 10 |
| 40 | `safe_zip_extractor` | ported | 12 |
| 41 | `scheduler` | ported | 3 |
| 42 | `secret_store` | ported | 17 |
| 43 | `seed_policy` | ported | 18 |
| 44 | `segment_planner` | ported | 11 |
| 45 | `segment_pump` | ported | 5 |
| 46 | `segment_request` | ported | 6 |
| 47 | `server_digest` | ported | 4 |
| 48 | `settings` | ported | 11 |
| 49 | `settings_backup` | ported | 5 |
| 50 | `sparse_file` | ported | 1 |
| 51 | `store` | ported | 12 |
| 52 | `strings` | ported | 1 |
| 53 | `structured_log` | ported | 3 |
| 54 | `theme_palette` | ported | 1 |
| 55 | `thumbnail` | ported | 1 |
| 56 | `tools_install` | ported | 2 |
| 57 | `torrent_blocklist` | ported | 13 |
| 58 | `torrent_dht` | partial (item 45) | 42 |
| 59 | `torrent_files` | ported | 12 |
| 60 | `torrent_limits` | ported | 13 |
| 61 | `torrent_manager` | ported | 27 |
| 62 | `torrent_meta` | ported | 19 |
| 63 | `torrent_mse` | partial (item 49) | 12 |
| 64 | `torrent_pex` | ported | 10 |
| 65 | `torrent_udp_tracker` | ported | 10 |
| 66 | `torrent_utp` | partial (item 51) | 9 |
| 67 | `torrent_webseed` | ported | 7 |
| 68 | `torrent_wire` | ported | 17 |
| 69 | `trash` | ported | 11 |
| 70 | `ui_fit` | ported | 3 |
| 71 | `update_check` | ported | 5 |
| 72 | `url_list` | ported | 46 |
| 73 | `watched` | ported | 11 |
| 74 | `yt_dlp` | ported | 10 |

## Genuinely not ported

Each line is a gap that still exists at this commit. Everything else in the port is implemented.

- **UPnP and NAT-PMP.** No port mapping anywhere in the tree: no forward, no lease, no teardown.
- **A uTP listener.** `torrent_utp` dials uTP and never accepts an inbound session, so the transport
  works in one direction only (`torrent_utp.rs`; DIFFERENCES 51).
- **A reachable MSE/PE switch.** The implementation is complete, the default is `Off`, and there is
  no settings key and no RPC, so a user cannot turn it on (DIFFERENCES 49).
- **A DHT serving node owned by the engine.** `torrent_dht::spawn_node` exists, but the magnet path
  drives its own client on demand (DIFFERENCES 45).
- **Automatic seeding.** `Seeding` is reached only through an explicit `TorrentManager::seed`, which
  binds a listener on `0.0.0.0:0` and serves verified pieces (`torrent_manager.rs:21-22, 1135`).
- **Registry import.** `launch_host` generates a `.reg` file for the `afraim72:` protocol handler and
  never calls the registry itself (`launch_host.rs:67-99`).
- **The FTP integrity second pass.** A failed hash is reported, not re-downloaded (DIFFERENCES 40).
- **Signing.** The installer is unsigned, so SmartScreen warns on first run.

## Test debt

- The C# suite is not in this repository, so "every C# test gets a Rust test with the same name"
  cannot be audited from this tree. What can be counted: 861 `#[test]` functions, 790 of them green
  on Windows, 2 ignored by design, and the rest mostly gated behind `#[cfg(unix)]` (96 such
  references in the core crate).
- Two integration tests carry the non-functional contract. `tests/repo_hygiene.rs` reads the real
  `.gitignore` at compile time and fails if a runtime artifact (`bridge-token.txt`, `settings.json`,
  `downloads.json`, `downloads.json.corrupt-*`, `keys/at-rest.key`, …) stops being ignored by name;
  it also checks the token file is owner-only and replaced atomically, that the generated token is
  256 bits of hex, and that the installer's extension copy matches its single source.
  `tests/web_theme_contrast.rs` fails if any text/surface pair in the kit drops below the WCAG
  threshold.
- No test in the tree exercises a live peer, a real NAT, or the installer itself.

## Gate status

The gate is CI, not a script in the tree: `tools/gate.sh`, `tools/parity.sh` and
`rust-toolchain.toml`, which earlier revisions of this file cited, do not exist here. Both workflows
run on `windows-latest` with the stable MSVC toolchain.

- `windows-build`: read the version from `Cargo.toml`, `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace --all-targets --no-fail-fast`,
  `cargo build --release -p afraim72-cli -p afraim72-webui -p afraim72-ui`, stage the installer input,
  compile the installer with Inno Setup, build the portable zip, write `SHA256SUMS`, upload the
  `afraim72-windows` artifact, publish on tags.
- `windows-desktop`: the same, with `cargo check --workspace --all-targets` and
  `cargo build --release --workspace`, producing the `afraim72-win64` artifact.

Status at `2415a47`: green on both workflows, 790 passed · 0 failed · 2 ignored.
