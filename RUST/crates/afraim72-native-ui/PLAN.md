# PLAN — the native interface, from this crate to the shipped binary

Status of the code is in README.md. This file is the plan the switchover is judged against:
one binary, the same installer, the same tray, the same registry keys, and a proof for every
behaviour that exists today.

## 1. Switchover: how `afraim72-native-ui` becomes `afraim72-ui`

Not done now. Stated here so it is unambiguous.

- **The crate that survives is `afraim72-ui`.** Its name is what the workspace, the installer
  script, the shortcuts and the update check refer to. `afraim72-native-ui` is a build-side
  name and disappears at switchover: its `src/` moves into `crates/afraim72-ui/src/` and its
  manifest merges into `crates/afraim72-ui/Cargo.toml` (iced, afraim72-core, serde_json,
  uuid; `winresource` stays as the build-dependency).
- **The binary name stays `afraim72.exe`.** The installer's `{app}\afraim72.exe`, the portable
  zip, the `afraim72://` handler and the autostart Run value all keep pointing at it. No
  second executable ships.
- **What happens to the seven modules on main:** they move into the surviving crate and are
  rewritten against iced where they touched tao/wry (`desktop.rs` disappears entirely; the
  rest keep their Win32 bodies). They are not ported as-is, because none of them exists on
  r10 to port from.
- **What the installer expects and keeps:** the same Inno script, the same `{app}` layout, the
  same registry keys for autostart and the URL handler, the same icon resource. The only
  packaging change is that no WebView2 runtime check is needed any more, and the web assets
  stop being shipped.
- **What the user sees change:** the window is drawn by the app instead of a browser engine.
  Same screens, same words, same 14 languages, same tray menu. What disappears: the page's
  "reload" behaviour, the browser's text selection/zoom, and the WebView2 dependency.
- **What gets deleted at switchover:** `afraim72-webui` (the HTTP server and the page's
  transport), `afraim72-web-assets` (the retired page), `RUST/web` if it ever returns, and
  the WebView2 runtime requirement from the installer. `afraim72-ext-assets` stays: the
  extension stays JavaScript by the owner's decision.

## 2. One dispatcher, two transports (approved)

`dispatch_rpc` lives today only inside `crates/afraim72-webui/src/main.rs` (r10: line 816),
so nothing outside that binary can call it. It moves into a shared home taking
`(engine, torrents, events)`, and `afraim72-webui` keeps its HTTP server as a thin transport
over it. The native UI then calls the same function. One behaviour, two ways in, and the
switchover deletes a transport instead of a behaviour.

### Methods that already delegate to core (no work, callable today)

`torrent*` → `browser_api::torrent_rpc`; `settingsWrite`, `settings*`, `scheduler*`, `rss*`,
`video*`, `ytDlp*`, `moveRename`, `queueMove`, `itemMeta`, `thumbnailGet` →
`settings_rpc`; the r3 surface (`statsGet`, `listSearch`, `itemSetTags`, `itemSetCategory`,
`itemSetUrl`, `itemProxySet`, `a72list*`, `ef2*`) → `r3_rpc`; `rssRules*`; `trash*`.

### Methods written inline in that binary — the dispatcher checklist

Line numbers measured on r10's `crates/afraim72-webui/src/main.rs`; a blank means the arm is
grouped with neighbours and its range is taken when the function moves.

| method | r10 line | the new UI needs it? |
|---|---|---|
| `list` | 838 | yes — the dashboard |
| `state` | 841 | yes — speed and version |
| `add` | 848 | yes — the add-URL dialog |
| `probe` | 906 | yes — add-URL probe |
| `probeLinks` | 914 | yes — multi-link add |
| `pause` / `resume` / `retry` / `remove` | grouped | yes — row actions |
| `openFile` / `openFolder` | grouped | yes — row actions |
| `settings` | 956 | yes — the settings screen |
| `historyGet`, `clearCompleted` | grouped | yes — history |
| `statsGet`, `statsReset` | grouped | yes — statistics screen |
| `appExit` | 1001 | yes — tray Exit |
| `hideToTray` | 1005 | yes — tray Hide |
| `updateDownload` | grouped | yes — the update dialog |
| `inspectItem` | grouped | yes — item details |
| `addBatch` | grouped | yes — batch add |
| `learnedHostLimits` | grouped | page-only today, decide with the owner |
| `lossReport` | grouped | yes — the honesty panel |
| `trashPurge` | grouped | yes — trash |
| `playlistDownload` | 1016 | yes — video/playlist |
| `ef2Import`, `rssRulesImport` | 995 | yes — imports |
| `thumbnailGet` | grouped | yes — row thumbnails |
| `extensionInfo`, `copyExtension`, `openExtensionFolder` | 991 | yes — browser integration page |

## 3. The seven shell modules: behaviour, and the proof each one closes on

No module closes on "it compiles".

| module (main 792ed04) | behaviour that exists today | proof after the rebuild |
|---|---|---|
| `tray.rs` (lines 163, 181) | icon + menu إظهار/إخفاء/خروج; balloon on completion | screenshot of the tray menu on Windows, plus a run where a download finishes and the balloon appears; Hide leaves the process running and Show raises the window |
| `single_instance.rs` (43, 63, 75) | second launch signals the first and exits | launch twice, second exits 0, first window raises (screenshot of the focused window) |
| `autostart.rs` (31, 75, 80) | HKCU Run value read/write | `reg query` before and after the Settings switch, and the app starting after a sign-out/sign-in |
| `clipboard.rs` (45, 61) | a copied download link offers to add it, without stealing focus | screenshot of the offer as a non-modal strip; a run where the link is copied while a text field has focus and typing continues |
| `dialogs.rs` (15, 68, 83, 89) | native file/folder pickers with filters | screenshot of the picker with the filter list, and the chosen path landing in the field |
| `config.rs` (26, 42) | window size/position persisted in the data dir | resize, quit, relaunch, window returns at the same size; the JSON diff shown |
| `desktop.rs` (77, 132, 160-176) | the tao/wry window and the in-process serve | replaced by `iced::application`; proof is that the app starts with no listening port (`ss -ltn` empty) and the same screen renders |

## 4. Text layer rules that are now fixed

- Every visible string comes from a key. English is the fallback, the key is the last resort.
- The catalog lives at `<data dir>/lang/`: `<code>.json` per locale plus `languages.json`.
- The language menu renders from `languages.json`, filtered to complete or 100-percent
  entries. Never a typed count, never a hardcoded row.
- Markup in the catalog is parsed into style runs; unknown tags are dropped and their words
  kept. No HTML reaches a widget.
- Placeholders are numbered arguments; a translation may reorder them and may not change the
  set. `Template::index_multiset()` is the gate.
- Arabic and Hebrew fonts ship with the app (Noto Naskh Arabic, Noto Sans Hebrew, both OFL),
  so rendering does not depend on the machine.
- Every text widget uses `Shaping::Advanced`. iced's default renders Arabic as isolated forms.

## 5. Order of work

1. Compile green with its tests (builder CI, libssl-dev), then screenshots of the dashboard
   and the torrent panel in Arabic RTL and English.
2. Remaining page screens: add-URL, torrent add/files, progress, scheduler, statistics,
   settings pages, about/update, CLI reference, mini monitor, context menu.
3. The shared dispatcher, then the shell modules with the proofs in section 3.
4. Switchover per section 1.
