# Parity ledger (items the engine or the reference cannot back)

Each row is a gap found while porting a screen. Nothing here is faked in the shipped UI.

| Screen | Gap | State |
| --- | --- | --- |
| Video grabber | The core has no detection of a video on a page open in the built-in browser. Only a URL the user gives is probed (`YtDlp::probe`, yt_dlp.rs:125, RPC `videoProbe`). | The "Sent to AFRAIM72" toast, extension badge, bottom Download bar and Page links list are not built. Empty states tell the user what to do. |
| Video grabber / Video info | `videoDownload` (browser_api.rs ~2408) starts a worker thread and reports only a message event. It returns no queue item and no id. | Start download calls it and closes the dialog; the new row cannot be shown until the engine returns an item. |
| Video info | Description field is a one-line input; the reference is a 3-line textarea. Analyze button has no icon. | Open deviation. |
| Video info | Browse and Download later are shown disabled with a reason line: the core has no folder-picker or scheduling command. | Parity item (user decision 11:38). |
| Video info | Analyze runs `videoProbe` on the UI thread (core caps it at 20 s). | To move to a background task with the source.rs work. |
| Not enough space / File changed | No engine event feeds these dialogs; values come from `App.alert`, which only the harness (AFRAIM72_SCENE=1) fills. Sentences have no inline bold. The ETag block lacks the reference's mono panel and the footer divider. | Open deviation. |
| Progress | Item has no URL (only host), no per-connection progress, no ETA and no resume-capability text. The dialog shows host, a dash for ETA and rate when the engine gives none, and Yes/No from `resumable`. Connection map and speed graph are replaced by one sentence. | Open deviation. |
| Progress | Speed limit and When done tabs show disabled boxes with a reason line: no per-download limit or completion policy in the core contract. Minimize and the "Hide details" button are not built. | Parity item. |
