# Known differences: the reference interface against this engine

Every row is a place where the old interface shows something the engine in this tree cannot
back. The third column is what the native page does about it, and the fourth is the exact
catalogue key of the sentence that page paints for the gap, so the file can be checked against
`assets/lang/locales/en.json` and `view.rs` without opening a screenshot.

The key column reads `-` in two cases, and nothing else uses it: the control is not drawn at
all, or the control is drawn and works, so no sentence stands in for it.

Rules applied throughout: a control the engine cannot back is shown disabled with one short
sentence from the catalogue, never hidden and never left as a control that does nothing; a
value the engine does not send is printed as a dash, never as a plausible number; and a string
from the reference is never reworded to fit.

| Page | The reference has, the engine does not | What the native page does | Key |
| --- | --- | --- | --- |
| General | A "show balloons" toggle for download finished, queue events and errors. | Shown in the reference's shape, off, with the engine's sentence under the row. | `set.notify-gap` |
| Connection | Proxy host, port and user fields the settings RPC can write. The engine stores a proxy, but `settingsWrite` cannot write it. | Panel shown in the reference's shape with its controls inert, and the engine's sentence under it. No password field is built, because nothing here could hold one. | `set.proxy-gap` |
| Connection | Timeout and Buffer as engine settings. | Both cells show a dash, and one sentence names those two and only those two, so Per-server limit is not tarred with the same brush. | `set.timeout-and-buffer-are-not-settings-the-engine-carries` |
| Downloads | A free-space floor (`min_free_mb`) the settings RPC cannot write. | Shown with the engine's own sentence, not as an editable field. | `set.disk-gap` |
| Downloads | An FFmpeg path the settings RPC can write. The engine has the setting; no RPC writes it. | Field shown in the reference's shape, inert, with the engine's sentence under it. | `set.ffmpeg-gap` |
| Downloads | A staging-cleanup action and a settings reset. No RPC exists for either. | Both shown disabled under the reference's maintenance heading, with the engine's sentence under the pair. | `set.maintenance-gap` |
| Language | VERSION and UPDATED columns per pack. | Not drawn. Waits on core's `LocaleInfo` gaining `version` and `updated`; the native crate does not read the locale JSON itself. | `-` |
| Language | A flag per language row. | Not drawn, deliberately: flags are not the same thing as languages. Recorded for the release note. | `-` |
| Appearance | Theme swatches that apply live on click. | Swatches are painted in each theme's own colours with real type at the reference's sizes, and the grid carries the engine's sentence. The engine's stored theme is printed under the grid rather than mapped onto a tile. | `set.themes-gap` |
| Appearance | Look tiles that apply live. | Same treatment, with the engine's sentence under the tiles. | `set.looks-gap` |
| Appearance | A working Mini Monitor toggle and three selects. | Shown in the reference's shape, off, with the engine's sentence under the row. | `set.no-backing` |
| Appearance | Theme and look surfaces are gradients. | Solid light stops: iced's container has no gradient fill in this build. Own commit when the ramps are painted. No sentence: this is a paint difference, not an unbacked control. | `-` |
| Categories | Delete lives inside the edit dialog. | Matches: the row carries Edit only, and Delete inside the dialog asks the catalogue's question first. The engine's delete RPC is real, so this is a working control, not an inert one. | `-` |
| Queues & scheduler | The row sub tells the plan: "starts with the app", "Periodic - daily 23:00 to 07:30", "Quota 20 GB / month". | Not drawn. The engine's `QueueConfig` is name, `max_concurrent`, `speed_limit_kbps`, `on_finish`, `enabled`: there is no queue type, no schedule window and no quota to read. The row shows the engine's numbers through `set.queue-row`. | `-` |
| Queues & scheduler | A Scheduled state chip. | Not painted: nothing in the settings reply carries a schedule. Running and Idle come from the engine's live items, and Paused from the engine's own `enabled` flag. | `-` |
| Queues & scheduler | An Open scheduler button. | Wired to the scheduler dialog, the same one the header's button opens: `schedulerGet` reads the windows and `schedulerSet` writes them, so the engine backs it and it is not inert. | `-` |
| Security & tools | Two sample site logins with Test and Remove. | Not painted. The engine stores site logins but no RPC adds, tests or removes one, and the kit's rows are sample logins that are not this user's. The panel carries the engine's sentence instead. | `set.site-logins-gap` |
| Security & tools | Per-download overrides: headers, user-agent and referrer editable per item. | Row shown with its reference sub and a Docs chip, inert, with the engine's sentence under it: the engine keeps only a description and a speed limit per item. | `set.pd-overrides-gap` |
| Security & tools | A Check GitHub button on yt-dlp and on FFmpeg. | Not painted, and no sentence stands in for them. `updateCheck` is hardwired to the application itself (repo from `AFRAIM72_RELEASE_REPO`, version from `CARGO_PKG_VERSION`); there is no per-tool repository and no installed version for either tool anywhere in core. | `-` |
| RSS | Three checkboxes: a global 15-minute cadence, dedupe, and silent capture. | Painted disabled with one sentence under the panel. Note: dedupe itself is not missing - it is unconditional, by guid, on every check. | `set.rss-check-gap` |
| RSS | An auto-rule match editor behind "Add rule". | The add button is shown disabled with the engine's sentence: rules are written by `rssRulesAdd`, and the match editor is not built yet. | `set.rss-rules-gap` |
| RSS | A last-check line and an x remove button on each feed row. | Not painted: the engine's reply gives the feed's enabled state, not a last-check summary, and no remove RPC is wired here. | `-` |
| Statistics | All-time cards and the disk and quota mini rows, with a "from the engine" chip on each. | Painted with dashes and the chips, because `app.js` and `bridge-real.js` feed none of those ids. The chip is a label, not a gap sentence, so the key column stays `-`. | `-` |
