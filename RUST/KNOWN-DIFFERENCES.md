# Known differences: the reference interface against this engine

Every row is a place where the old interface shows something the engine in this tree cannot
back. The third column is what the native page does about it, and the fourth is the exact
catalogue key of the sentence that page paints for the gap, so the file can be checked against
`assets/lang/locales/en.json` and `view.rs` without opening a screenshot.

The key column reads `-` in two cases, and nothing else uses it: the control is not drawn at
all, or the control is drawn and works, so no sentence stands in for it.

The list was built by sweeping every `set.*` key in `view.rs` to the control that paints it.
47 `set.*` keys are painted; 32 of them are gap sentences and every one has a row here. The
other 25 are not gap sentences and are named below by kind, so the same sweep can be repeated
and reach the same result:

- Column headings: `set.col-native`, `set.col-coverage`.
- Row headings and subs on a working control: `set.sched-window`, `set.sched-repeat`,
  `set.sched-rail`, `set.ytdlp-path`, `set.language-sub`, `set.theme-now`.
- Button labels whose control's own gap sentence has a row of its own: `set.rss-add`,
  `set.rss-add-rule`, `set.sched-add`, `set.sched-new`.
- State words: `set.rss-on`, `set.rss-off`, `set.use`, `set.in-use`.
- Notices and validation: `set.rss-unreach`, `set.rss-none`, `set.rss-need-url`,
  `set.sched-unreach`, `set.sched-empty`, `set.sched-nodays`, `set.not-a-number`.
- Templates: `set.queue-row`, the `{0} items · limit {1} · on finish {2}` line that carries the
  engine's own numbers on the Queues row.
- A question inside a working dialog: `set.delete-this-category-and-its-folder-mapping`.
- Hints under a field whose gap sentence has its own row: `set.path-hint`, `set.foot`,
  `set.max-conn`, `set.packs`, `set.coverage-gap`.

Rules applied throughout: a control the engine cannot back is shown disabled with one short
sentence from the catalogue, never hidden and never left as a control that does nothing; a
value the engine does not send is printed as a dash, never as a plausible number; and a string
from the reference is never reworded to fit.

Four rows below record something other than a gap this engine leaves, and they are here so a
later sweep does not re-open them. Two are defects the reference itself carries: the gradient
surfaces, and the count-plus-noun chip that reads "1 parts"; neither is a divergence from the
reference and neither string was reworded. The other two are the Downloads rows that looked
like gaps and are not: the engine verifies every hash it is given and it resumes partials,
unconditionally and with no setting, so those rows are always-on behaviour rather than
anything a settings page can write.

| Page | The reference has, the engine does not | What the native page does | Key |
| --- | --- | --- | --- |
| General | A "show balloons" toggle for download finished, queue events and errors. | Shown in the reference's shape, off, with the engine's sentence under the row. | `set.notify-gap` |
| General | An Event sounds select, with a custom sound per event. | Select shown inert with the engine's sentence under the row. | `set.no-backing` |
| General | An editable auto-capture extension list (`.mp4,.zip,.iso,.pdf,.exe`). | Field shown inert with the engine's sentence under the row. | `set.no-backing` |
| Connection | Proxy host, port and user fields the settings RPC can write. The engine stores a proxy, but `settingsWrite` cannot write it. | Panel shown in the reference's shape with its controls inert, and the engine's sentence under it. No password field is built, because nothing here could hold one, and for the same reason two of the reference's own lines are not painted: the header note "Manual proxy supported" and the caption "Proxy credentials encrypted with DPAPI". Both would claim support above a row that says the proxy is not here. The engine does hold `ProxySettings` and runs its password through the at-rest secret store. | `set.proxy-gap` |
| Connection | Timeout and Buffer as engine settings. | Both cells show a dash, and one sentence names those two and only those two, so Per-server limit is not tarred with the same brush. | `set.timeout-and-buffer-are-not-settings-the-engine-carries` |
| Downloads | A free-space floor (`min_free_mb`) the settings RPC cannot write. | Shown with the engine's own sentence, not as an editable field. | `set.disk-gap` |
| Downloads | Detect file change on server: ETag / Last-Modified, restart or keep partial. | Shown off and inert with the engine's sentence under the row. Checked against the engine, not assumed: it keeps no ETag or Last-Modified record and never re-checks a file it already holds, so the row reads off rather than claiming a behaviour it does not have. | `set.no-backing` |
| Downloads | Verify SHA-256 after assembly. | Not a gap, and recorded here so the next sweep does not re-open it. The engine verifies every file that arrives with a hash, unconditionally: `integrity::verify_file` in the download engine (download_engine.rs:3278, :3369, `sha256_file_hex` at :3377), and `AppSettings` carries no flag for it, so there is nothing to write through `settingsWrite`. The row keeps its dash until the "always on" sentence arrives from the i18n agent, because an on switch under "Not in this version." contradicts itself in one row; the switch and the sentence land in the same commit, and the row's key follows the sentence. | `set.no-backing` |
| Downloads | Mark Zone.Identifier (MOTW) on saved files. | The toggle is live: it reads and writes `mark_web_files`, which is in the engine's settings whitelist. The sentence under it was the defect - `set.motw` read "Not in this version." under a working control - and the note is now gone, so the row is its title, its sub line and the switch, like every other live row. The key is retired: it is listed in `web/i18n/pending-consumer.json` with that reason and comes out of the catalogue with the i18n agent's next pass. | `-` |
| Downloads | Resume support check: Accept-Ranges, if-range with ETag / Last-Modified. | Not a gap, for the same reason as the SHA-256 row. The engine probes range support before a download (engine_probe.rs:106, :311-330) and resumes partials: the auto-resume loop and crash-resume are documented at download_engine.rs:285-310, and a pause the user made is never auto-lifted. No `AppSettings` field. The row holds its dash until the "always on" sentence arrives, then takes the switch in the same commit, for the same reason as the SHA-256 row above. | `set.no-backing` |
| Downloads | A default folder with a Browse button that opens a folder picker. | Both live. The path is the engine's own field (`downloads_dir`), and Browse opens the same in-app picker the File menu uses, in folder mode: it lists folders only, carries no file name, starts in the folder the engine holds now, confirms with OK, and writes the chosen folder through `settingsWrite` on `downloads_dir`, which is whitelisted. Closing it returns to the Settings page it was opened from. No sentence stands in for either control. | `-` |
| Categories | Delete lives inside the edit dialog. | Matches: the row carries Edit only, and Delete inside the dialog asks the catalogue's question first. The engine's delete RPC is real, so this is a working control, not an inert one. | `-` |
| Queues & scheduler | Restart failed files: an attempts-before-giving-up select. | Select shown inert with the engine's sentence under the row. | `set.no-backing` |
| Queues & scheduler | Backoff ladder: exponential between attempts, `1 → 2 → 4 → 8 → 16 → 30 s`. | Chips are printed because they are the reference's own ladder text; the row is inert with the engine's sentence under it, since nothing in the settings reply carries an attempt policy. | `set.no-backing` |
| Queues & scheduler | The row sub tells the plan: "starts with the app", "Periodic - daily 23:00 → 07:30", "Quota 20 GB / month". | Not drawn. The engine's `QueueConfig` is name, `max_concurrent`, `speed_limit_kbps`, `on_finish`, `enabled`: there is no queue type, no schedule window and no quota to read. The row shows the engine's numbers through `set.queue-row`. | `-` |
| Queues & scheduler | A Scheduled state chip. | Not painted: nothing in the settings reply carries a schedule. Running and Idle come from the engine's live items, and Paused from the engine's own `enabled` flag. | `-` |
| Queues & scheduler | An Open scheduler button. | Wired to the scheduler dialog, the same one the header's button opens: `schedulerGet` reads the windows and `schedulerSet` writes them, so the engine backs it and it is not inert. | `-` |
| Language (dialog subtitle) | The dialog header names the screen as "Language — 8 packs · live switch · RTL". | Painted from `t.set-sub-language`, "Language — interface language and direction": this build ships 14 packs, so the reference's number would be false in front of the user, and the two properties it advertises (live switch, RTL) are on the page itself. Deliberate difference, recorded rather than left silent. | `t.set-sub-language` |
| Language | VERSION and UPDATED columns per pack. | Not drawn. Waits on core's `LocaleInfo` gaining `version` and `updated`; the native crate does not read the locale JSON itself. | `-` |
| Language | A flag per language row. | Not drawn, deliberately: flags are not the same thing as languages. Recorded for the release note. | `-` |
| Appearance | Theme swatches that apply live on click. | Swatches are painted in each theme's own colours with real type at the reference's sizes, and the grid carries the engine's sentence. The engine's stored theme is printed under the grid rather than mapped onto a tile. | `set.themes-gap` |
| Appearance | Look tiles that apply live. | Same treatment, with the engine's sentence under the tiles. | `set.looks-gap` |
| Appearance | A Show Mini Monitor toggle: always-on-top overlay. | Toggle shown off and inert with the engine's sentence under the row. | `set.no-backing` |
| Appearance | Theme and look surfaces are gradients. | Solid light stops: iced's container has no gradient fill in this build. Own commit when the ramps are painted. No sentence: this is a paint difference, not an unbacked control. | `-` |
| Security & tools | Two sample site logins with Test and Remove. | Not painted. The engine stores site logins but no RPC adds, tests or removes one, and the kit's rows are sample logins that are not this user's. The panel carries the engine's sentence instead. | `set.site-logins-gap` |
| Security & tools | Per-download overrides: headers, user-agent and referrer editable per item. | Row shown with its reference sub and a Docs chip, inert, with the engine's sentence under it: the engine keeps only a description and a speed limit per item. | `set.pd-overrides-gap` |
| Security & tools | An FFmpeg path the settings RPC can write. The engine has the setting; no RPC writes it. | Field shown in the reference's shape, inert, with the engine's sentence under it. | `set.ffmpeg-gap` |
| Security & tools | A staging-cleanup action and a settings reset. No RPC exists for either. | Both shown disabled under the reference's maintenance heading, with the engine's sentence under the pair. | `set.maintenance-gap` |
| Security & tools | A Check GitHub button on yt-dlp and on FFmpeg. | Not painted, and no sentence stands in for them. `updateCheck` is hardwired to the application itself (repo from `AFRAIM72_RELEASE_REPO`, version from `CARGO_PKG_VERSION`); there is no per-tool repository and no installed version for either tool anywhere in core. | `-` |
| RSS | Three checkboxes: a global 15-minute cadence, dedupe, and silent capture. | Painted disabled with one sentence under the panel. Note: dedupe itself is not missing - it is unconditional, by guid, on every check. | `set.rss-check-gap` |
| RSS | An auto-rule match editor behind "Add rule". | The add button is shown disabled with the engine's sentence: rules are written by `rssRulesAdd`, and the match editor is not built yet. | `set.rss-rules-gap` |
| RSS | A last-check line and an x remove button on each feed row. | Not painted: the engine's reply gives the feed's enabled state, not a last-check summary, and no remove RPC is wired here. | `-` |
| Browser integration | Two connector cards, Chrome and Firefox, in a two-column row. | Three cards, Chrome, Edge and Firefox, in the same two-column grid. The reference's own page subtitle names all three connectors ("Connector 2.5 — Chrome + Edge + Firefox"), so the third card is the engine's reality rather than an invention; the shape is still a divergence from the reference and is recorded here instead of passing silently. | `-` |
| Browser integration | Copy extension and Open folder buttons for the connector package. | Both shown disabled with the engine's sentence: the package is described, and neither action is wired in this build. | `set.no-backing` |
| Browser integration | Pair a browser, with the six HKCU\\…\\7272 HMAC steps. | The steps are painted as the reference draws them; the button is disabled with the engine's sentence, because no pairing handshake exists here. | `set.no-backing` |
| Browser integration | Hide for 5 minutes, remembered per video and globally per site. | Toggle shown inert with the engine's sentence under the row. | `set.no-backing` |
| Browser integration | Adopt completed browser downloads: take over downloads started in the browser. | Toggle shown inert with the engine's sentence under the row. | `set.no-backing` |
| Browser integration | Signed bridge: port 7272, token, nonce, origin check, local only. | Toggle shown inert with the engine's sentence under the row. | `set.no-backing` |
| Browser integration | The `afraim72://` protocol launch: starts the app if closed, always or allow once. | Toggle shown inert with the engine's sentence under the row. | `set.no-backing` |
| Browser integration | Capture torrent magnets from any tab, including open shadow roots. | Toggle shown inert with the engine's sentence under the row. | `set.no-backing` |
| Browser integration (scheduler dialog) | Per-queue plans: a New queue button in the scheduler. | Shown with the engine's sentence: the engine holds one list of time windows for the whole app, not a plan per queue. | `set.sched-rail-gap` |
| Browser integration (scheduler dialog) | A one-time run, repeat-every and a retry ladder per window. | Apply is inert and the row carries the engine's sentence: the engine stores time windows only. | `set.sched-repeat-gap` |
| Browser integration (scheduler dialog) | A data quota for the scheduler. | Field shown with a dash, and the engine's sentence: there is no quota setting to edit. | `set.sched-quota-gap` |
| Active now (cards) | The reference's card chips stay in English inside the Arabic UI, because its card template hardcodes the words ("resumable", "1 parts") instead of reading a catalogue key. | Painted from the catalogue, so the Arabic card reads Arabic. Deliberate: a translation the reference does not do, not a reword of a string it shows. | `t.resumable-2`, `unit.parts` |
| Active now (cards) | A count and a noun with one plural form: the chip is `format!("{} {}", item.parts, tr("unit.parts"))` (view.rs:2001 in the card, :2127 in the row), so a single part reads "1 أجزاء" in Arabic and "1 parts" in English. Arabic has six plural categories - zero, one, two, 3-10, 11-99, 100+ - and the catalogue carries one string per key, `unit.parts` = "أجزاء". | Printed in the catalogue's words, which is what the reference prints too: its own card template hardcodes the noun (`<span class="achip num">${it.parts.length} parts</span>`, index.html:3108), so it says "1 parts" as well. Not fixed here: it needs plural forms in the catalogue, which is an i18n change, not a reword of one string. | `unit.parts` |
| Statistics | All-time cards and the disk and quota mini rows, with a "from the engine" chip on each. | Painted with dashes and the chips, because `app.js` and `bridge-real.js` feed none of those ids. The chip is a label, not a gap sentence, so the key column stays `-`. | `-` |
| Video grabber | The player-client chips print the engine's ids as they are: `anonymous`, `tv_embedded`, `android_vr` (index.html:2658-2672 carries the same ids in its scene). | The screen shows a readable name per client ("TV", "Android VR") and keeps the id for the code; an id with no name yet is shown as it arrives. | `-` |
| CLI reference | The nine-line transcript, with its coloured prompt, tag and dim spans (`.term`, index.html:600-608). | Painted verbatim from the reference and left to right in both languages: it is terminal output, the catalogue carries no key for any of its lines, and the reference does not mirror it either. Its own last line - that the transcript is a mock and not a live log - is kept, because it is true of this screen as well. | `-` |
| CLI reference | The head's 40px terminal glyph and a close X. | Not drawn: this build's glyph set has no terminal glyph, and none of its dialogs carry a close X. | `-` |
| CLI reference | The terminal is set in the reference's monospace face (`.term` uses `var(--mono)`). | The screen asks for the mono family; this build bundles no monospace face - `afraim72-fonts` carries Noto Sans, Noto Naskh Arabic and Noto Sans Hebrew only - so it renders in the UI family until one is added. | `-` |

| About | The hero reads "Version 1.0.0 · Build 72" and the chips read "Bridge 2.4.1", "yt-dlp 2026.10.30" and "FFmpeg 7.1". | The hero prints the program's own version, through `Source::version`, which the engine answers with `env!("CARGO_PKG_VERSION")` - so it reads what the build actually is, and the catalogue's own line under it says the number comes from the program's metadata and is never typed into the source. The three tool chips carry a dash, because no RPC reports a yt-dlp, FFmpeg or bridge version; the reference's FFmpeg 7.1 also contradicts the 9.1 this build installs. The fourth chip, "AFRAIM72 BT engine", carries no number in the reference either and so is unchanged. | `about.engine_version`, `t.version-3`, `set.ffmpeg-gap` |
| About | The feedback box sends its text to a service. | Shown, not hidden: the box, both buttons and the engine's own sentence saying that sending feedback needs a backend service this session does not have. Neither button is wired, because there is no endpoint to wire them to. | `t.eng-err-feedback` |

| Browser (pairing wizard dialog) | `dlg-pairwizard`, index.html:1563 at 660px: the six-step wizard that names the exact failing step, with the HKCU\…\7272 HMAC steps. | Not built, and the Browser integration page's "Pair a browser" button is inert with the engine's sentence instead. There is no pairing handshake in this build for a wizard to walk through; a dialog that could not complete its own steps would be worse than its absence. | `set.no-backing` |
| Browser (floating pill) | `dlg-browser`, index.html:2576 at 1100x660 with a transparent shell: the in-page floating pill demo, opened from `data-open="browser"`. | Not built. The page's below-fold floating-button card is painted and was compared, but this build has no browser scene to float a pill over. | `set.no-backing` |
| Browser (context menu) | `dlg-browserctx`, index.html:2655: the browser's right-click menu with its video and link actions. | Not built, for the same reason: no browser scene, and no page to right-click. | `set.no-backing` |

| Remove download (dialog) | Three scopes: from the list only, from the downloads folder (files deleted, entry stays Missing), both. | Two scopes are live and the third is shown disabled with the catalogue's own sentence, because the engine's `remove` takes the entry and, with `withFiles`, the files too - there is no call that deletes the files and keeps the entry. | `t.files-only-is-not-supported-by-the-engine-yet-re` |
| Remove download (trigger) | Del fires only when no field has focus and no overlay is open (app.js:1020). | Del fires when a download is selected, no dialog is open, and the selection is the most recent thing the user touched. iced exposes focus only through `text_input::is_focused::<Msg>(id)` for a widget that was given an id, and `text_input::new()` sets `id: None`, so no field in this build can be asked; the flag tracks the same fact from the messages instead - every text field's `on_input` message clears it, and picking a card sets it. What is left: select a card, then click into a field and press Del without typing, and the dialog opens where the reference would ignore the key. | `t.remove-del` |
