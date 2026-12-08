# AFRAIM72 desktop UI — file set

Branch to commit on: **feat/desktop-ui**
Target repo: https://github.com/socialafraim/afraim72-download-manager

Everything below is a complete file. Copy each one to the path in its heading,
overwriting what is there. Nothing else in the tree needs to change for the
desktop shell to build.

---

## 1. Where each file goes

| File in this set | Destination in the repo |
| --- | --- |
| `RUST/crates/afraim72-ui/Cargo.toml` | `RUST/crates/afraim72-ui/Cargo.toml` (replace) |
| `RUST/crates/afraim72-ui/src/main.rs` | `RUST/crates/afraim72-ui/src/main.rs` (replace) |
| `RUST/crates/afraim72-ui/src/desktop.rs` | new |
| `RUST/crates/afraim72-ui/src/tray.rs` | new |
| `RUST/crates/afraim72-ui/src/single_instance.rs` | new |
| `RUST/crates/afraim72-ui/src/autostart.rs` | new |
| `RUST/crates/afraim72-ui/src/clipboard.rs` | new |
| `RUST/crates/afraim72-ui/src/config.rs` | new |
| `RUST/crates/afraim72-ui/src/dialogs.rs` | new |
| `RUST/crates/afraim72-ui/src/shell.js` | new (injected into the WebView) |
| `RUST/crates/afraim72-webui/src/lib.rs` | new (the old `main.rs` body, now a library) |
| `RUST/crates/afraim72-webui/src/main.rs` | `RUST/crates/afraim72-webui/src/main.rs` (replace, 12 lines) |
| `RUST/Cargo.lock` | `RUST/Cargo.lock` (replace — new entries: tao 0.38, wry 0.58.2, rfd 0.18 and their trees) |
| `RUST/installer/bin/web/index.html` | `RUST/installer/bin/web/index.html` (replace) |
| `RUST/installer/bin/web/bridge-real.js` | `RUST/installer/bin/web/bridge-real.js` (replace) |
| `RUST/installer/bin/web/desktop.js` | new |
| `RUST/installer/bin/web/wiring.js` | new (the four screens, see §7) |
| `.github/workflows/windows-desktop.yml` | `.github/workflows/windows-desktop.yml` (new) |

If `RUST/installer/bin/web/` does not exist in the repo, create it. That is the
folder `AFRAIM72-Setup.iss` ships as `{app}\web` and `BUILD-ON-WINDOWS.ps1`
already requires (`index.html`, `bridge-real.js`).

---

## 2. What the desktop shell is

`afraim72-ui` is now a real Windows program:

* a frameless **tao** window (1500×942, the kit's `.win` contract) hosting a
  **wry**/WebView2 view of the approved UI kit,
* the serve surface started **in-process** — `afraim72_webui::serve()` — so the
  page talks to the same `POST /rpc` dispatcher the browser surface uses. No
  download, settings or torrent logic exists in this crate,
* the tray with the owner's three commands (إظهار · إخفاء · خروج) driving the
  app's own window, plus completion balloons,
* a single-instance guard (named mutex + named event: a second launch raises the
  first window and exits),
* autostart via one `HKCU\...\Run` value (`afraim72.exe --autostart`),
* a clipboard watcher that offers download links,
* native file/folder/save dialogs over IPC (`rfd`), because WebView2's own file
  input would hand the page a fake path,
* the same shutdown path as the bridge's `appExit`: publish
  `AppEvent::ExitRequested` → pause active items, save, remove `serve.pid`,
  exit 0. One shutdown implementation, not two.

## 3. What changed in `afraim72-webui`

`src/main.rs` was split into `src/lib.rs` (everything) + a 12-line
`src/main.rs` that calls `afraim72_webui::run()`. The serve body was moved into
`pub fn serve(Options) -> Result<ServeHandle, String>` with the accept loop on
its own thread, and `Options::from_env_and_args()` keeps the exact argv/env
contract (`--hidden`, `--tray`, `--port`, `AFRAIM72_DATA_DIR`,
`AFRAIM72_WEB_DIR`, `AFRAIM72_BRIDGE*`). The existing unit tests moved with the
code and now read `include_str!("lib.rs")`.

`AppEvent`/`AppEvents` are re-exported so the shell publishes and subscribes
without depending on `afraim72-core` directly.

Behaviour of the standalone `afraim72-webui.exe` is unchanged.

## 4. What changed in the web kit

`index.html` is the approved kit, byte-for-byte, plus exactly three additive
edits, each marked by an attribute:

1. the three window buttons carry `data-a72-win="min|max|close"` (they used to
   show the "This is a UI prototype" toast; a shipped app's buttons must act),
2. `<header class="titlebar">` carries `data-a72-drag` so the frameless window
   drags by its own title bar,
3. two script tags before `</body>`: `bridge-real.js` (the kit's own real-engine
   adapter, `src/app-bridge.js` unchanged) and the new `desktop.js`.

`desktop.js` adds the keyboard shortcuts (F1, F2, Ctrl+R/S/O/E/C/V/A,
Alt+Enter, Delete), the clipboard offer, and the native-dialog entry points
(`a72PickTorrentFile`, `a72PickDownloadsFolder`, `a72BackupSettings`,
`a72RestoreSettings`). In a plain browser it degrades to a clear toast, so the
same assets run under `afraim72-webui`.

## 5. Installer note (needs a decision)

* `AFRAIM72-Setup.iss` sources `bin\afraim72.exe`; cargo builds
  `afraim72-ui.exe`. The CI workflow does the rename explicitly. If you would
  rather rename the binary, change `[[bin]] name` in
  `crates/afraim72-ui/Cargo.toml` **and** the three `afraim72-ui.exe` references
  in `BUILD-ON-WINDOWS.ps1`.
* Gate **G2** pins the old web pair at 271,845 + 55,078 bytes. The new
  `index.html` is 315,854 bytes (the kit, which is a different and larger
  document than the old shipped copy) and `bridge-real.js` stays 55,078. The
  pinned numbers must be re-measured, not silently kept.

## 6. The four screens that had no engine behind them

`wiring.js` loads last and wires them to methods `dispatch_rpc` already answers.
It stays out of the way in shot mode (`?shot=1`) so the reference screenshots
keep their staged data, exactly like `bridge-real.js` does.

**Statistics** (`#dlg-stats`) — `statsGet` returns `{bootAt, itemsByState,
sessionReceivedBytes, speedBps, inFlightBytes}`. Wired: session bytes, speed,
active/queued, run time, and a per-state bar chart built from `itemsByState`.
The kit repaints its own staged model every 800 ms, so the real values are
re-asserted on a 900 ms keeper that stops when the dialog closes.
Not wired, and said out loud in the UI: **session up / share ratio** (the engine
has no upload counter) and **Reset session** (there is no `statsReset` method —
the button explains that instead of pretending).

**Torrent details** (`#dlg-torrentdetails`) — `torrentList` picks the job (the
selected row if it matches, else the first), then `torrentDetails{id}`. The
renderer walks the payload it actually receives (files / trackers / peers), and
the kit's staged rows are hidden so fake and real rows never sit together. File
priorities are displayed from the payload; editing them back through
`torrentSetFilesPriority` is **not** wired yet (the control is the kit's).

**RSS, the tenth settings page** (`[data-setpage="rss"]`) — `rssList` renders
the real feed rows (name, url, enabled dot, last check, new count), `rssAdd`
backs “+ Add feed”, `rssRemove` backs each ×, `rssRefresh` backs “Check now”, and
`rssRulesList` / `rssRulesRemove` back the rules list. Every row is an RPC
response; nothing is a placeholder.

**Pair wizard** (`#dlg-pairwizard`) — there is **no** pairing method anywhere in
the engine (no `pair*` arm in `dispatch_rpc`), so the wizard does not fake a
code or a QR. It states that plainly and gives the one real action available:
`bridgeRegenerate`, which rewrites the bridge token the browser extension
actually uses, and shows the token file path it returns.

## 7. What is verified and what is not

Verified in the build sandbox (Linux, Rust 1.9x, `x86_64-pc-windows-msvc`
target):

* `tray.rs`, `autostart.rs`, `single_instance.rs`, `clipboard.rs`, `config.rs`
  type-check against the real `windows-sys 0.61` API (one fix landed for
  `CreateMutexW`/`CreateEventW` needing the `Win32_Security` feature, and one
  for `HANDLE` not being `Send`).
* `index.html` renders in headless Chrome at 1680×1000 and reproduces the kit's
  reference screenshots (dashboard 5.9 mean pixel delta, RSS settings page 1.8 —
  the residual is live numbers, not layout).
* The four wired screens were rendered in headless Chrome against a stub engine
  answering with the real `dispatch_rpc` response shapes: Statistics fills from
  `statsGet`, the RSS page lists three feeds and two rules, Torrent details shows
  the file/tracker/peer tables, and the Pair wizard shows the honest note plus
  the regenerate button. All four JS files pass `node --check`.

**Not verified, needs a Windows run:**

* `desktop.rs` and `dialogs.rs` could not be compiled in the sandbox: the
  `windows` 0.62 crate that wry pulls in needs more than the 1.8 GB of RAM
  available there (rustc was OOM-killed). Expect ordinary type/API fixes on the
  first `cargo check` on windows-latest; the tao 0.38 / wry 0.58 / rfd 0.18
  signatures used here were read from the crate sources, not guessed.
* The window itself: frameless resize/drag, tray menu, balloons, clipboard
  offer, autostart toggle, and whether WebView2 renders the kit exactly as the
  shots do at 1500×942.
