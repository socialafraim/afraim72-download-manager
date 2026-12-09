# BUTTON-AUDIT.md — every visible control, wired or honestly deferred (T6-A16)

Owner rule (verbatim): «كل حاجه في GUI & UI يكون ليها وظيفه فعليه بمعني لما اضغط علي حاجه يظهر ليا الحاجه مش يجيب ليا امر وهمي»
→ **No control may fire a fake command.** This audit maps every interactive control found in
`webui-test/index.html` (the merged kit build) + `app.js` to its wiring in `bridge-real.js`.

Wiring classes:
- **R — REAL-ENGINE**: performs a real call on the engine (`POST /rpc`) or paints values **measured/returned by the engine** (`GET /rpc state`, `probe`, `probeLinks`, `settings`). Zero invented numbers.
- **E — REAL-EXTERNAL**: a real action outside the engine (GitHub Releases API reads, real clipboard writes, real links). Never faked, never pre-baked.
- **K — KIT-REAL**: real kit-local UI state/action (theme, language+RTL, tabs, filters, layout, clipboard sensing, window minimize, drag…). These genuinely do what they claim (no engine involved, no false engine claims).
- **D — HONEST-DEFERRED**: no engine RPC / no desktop capability exists in this session → the kit's own dialog shows a warning banner or an error toast stating exactly what is missing (torrent engine / yt-dlp / settings write / native OS dialog / backend). **The success toast was removed and the dialog stays open — nothing is pretended.**

Engine contract verified against `RUST/crates/afraim72-webui/src/main.rs` and `afraim72-core/src/models.rs`:
methods `list, state, add, probe, probeLinks, pause, resume, retry, remove, openFile, openFolder, settings`;
item fields `id(uuid), url, file_name, folder, category, state(Queued|Probing|Downloading|Assembling|Paused|Completed|Failed|Missing), total_size(-1=unknown), seg[{index,start,end,received,done}], in_flight, error, created_at, is_torrent, …`.
Bridge method names match the dispatch **exactly** (checked statically — see "Verification" below).

---

## 1. Titlebar

| # | Control (instances) | n | Wiring | Detail |
|---|---|---|---|---|
| 1 | Hamburger `#btnMenu` | 1 | K | opens the app menu |
| 2 | Top tab “Downloads” (`data-act=show-dash`) | 1 | K | real screen switch |
| 3 | Top tabs Queues / Video / Browser / Settings (`data-open`) | 4 | K | real navigation; Settings additionally paints REAL engine settings (R read) |
| 4 | Engine chip `#bridgeChip` | 1 | R | text = real RPC status (`state` answered, engine version, latency); click re-checks via `rpc("state")`. Replaced the kit's fake “Bridge verified” claim (which showed success even when its ping failed) |
| 5 | Search box `#search` + expand `#btnSearch` | 2 | K | real substring filter over the REAL engine item list |
| 6 | Window minimize `#btnWinMin` | 1 | K | real frame-minimize + background pill (engine download keeps running; pill values R-painted) |
| 7 | Window maximize button | 1 | D | honest: a browser page cannot maximize a desktop window — honest note instead of the old “prototype 🙂” toast |
| 8 | Window close button | 1 | D | same reason |

## 2. App menu (`#appMenu`)

| # | Control | n | Wiring | Detail |
|---|---|---|---|---|
| 9 | Add URL… / Add torrent… / Grab video… / Scheduler | 4 | K | real navigation (their submit paths are wired separately below) |
| 10 | Export list (.a72list) | 1 | R | exports the **real** engine items with their **real** URLs (override of kit's fake-URL export); honest error when list is empty |
| 11 | Export (.ef2) | 1 | R | same, real Referer derived from the real URL |
| 12 | Import list… | 1 | R | every parsed link is really sent: `rpc("add",{url,autoStart:false})` per link; real success/failure counts |
| 13 | Resume all | 1 | R | `rpc("resume")` for every non-complete/non-downloading item; per-item errors surfaced |
| 14 | Pause all | 1 | R | `rpc("pause")` for every downloading item |
| 15 | Clear completed | 1 | R | `rpc("remove",{withFiles:false})` per completed item |
| 16 | Retry failed | 1 | R | `rpc("retry")` per failed item |
| 17 | Layout · Cards | 1 | K | real compact-layout state |
| 18 | Mini Monitor | 1 | K | real overlay (values R-painted) |
| 19 | Themes… / Looks… | 2 | K | real live theme/look state (kit-local, persisted) |
| 20 | Language ▸ (8 languages + All packs…) | 10 | K | real live language switch incl. RTL (owner-approved kit-local UI state) |
| 21 | Check for updates ×3 (app / yt-dlp / FFmpeg) | 3 | E | real GitHub Releases API reads; failure is reported, never faked |
| 22 | Online documentation link | 1 | E | real external link |
| 23 | Headless CLI reference | 1 | K | reference screen |
| 24 | About AFRAIM72 | 1 | K | dialog shows a REAL engine line (R) added by the bridge |

## 3. Dashboard

| # | Control | n | Wiring | Detail |
|---|---|---|---|---|
| 25 | Live speed / EQ bars / speed graph | 3 | R | fed from `speedBps` of the real engine state (kit's fake simulation is permanently off) |
| 26 | Hero counts: active / queued / today | 3 | R | real counts; “today” = Σ received of items created today; kit's fake “+3” removed |
| 27 | “See all N” | 1 | K | real filter switch; N is the real active count |
| 28 | Filter chips Queued/Paused/Failed/Complete/All | 5 | K | real filtering over real items; chip counts are real (were static lies) |
| 29 | Bottom bar Pause all / Resume all | 2 | R | same engine calls as menu items |
| 30 | Active cards (render + ring/segments/speed/ETA) | 1 | R | rendered from real items; `received = Σ seg[].received` |
| 31 | Card pause button (per card) | 1 | R | `rpc("pause",{id})` |
| 32 | Queue rows (render + status chips) | 1 | R | real statuses; failed rows show the **engine's own error string**; paused chip is NaN-safe (“Paused — size unknown”) |
| 33 | Row action buttons Pause / Resume-Start / Retry-Redownload / Open | 4 | R | `pause` / `resume` / `retry` / `openFile` with the real item id; engine errors shown |
| 34 | Row click selection | 1 | K | real selection; binds the progress dialog to that real item |

## 4. Row context menu (right-click)

| # | Control | n | Wiring | Detail |
|---|---|---|---|---|
| 35 | Open | 1 | R | `rpc("openFile")` (engine shell-open; headless errors surfaced honestly) |
| 36 | Open folder | 1 | R | `rpc("openFolder")` |
| 37 | Move / Rename | 1 | D | engine has no RPC — honest banner “no engine RPC for this yet — the result will not be faked” |
| 38 | Redownload | 1 | R | `rpc("retry")` |
| 39 | Resume | 1 | R | `rpc("resume")` |
| 40 | Stop | 1 | R | `rpc("pause")` |
| 41 | Refresh download address | 1 | R | real `rpc("probe")` of the item's URL; toast shows measured HTTP status/length/latency |
| 42 | Remove (Del) | 1 | R | opens the kit remove dialog; confirm → `rpc("remove",{withFiles})` |
| 43 | Move to queue ×4 | 4 | D | engine `add()` has no queue-write RPC — honest |
| 44 | DeQueue | 1 | D | same |
| 45 | Properties | 1 | K | opens the progress dialog, painted with the selected real item (R) |

## 5. Add URL dialog

| # | Control | n | Wiring | Detail |
|---|---|---|---|---|
| 46 | URL field | 1 | R | every input/paste runs a REAL `rpc("probe")` (kit's 1400 ms fake result removed) |
| 47 | Probe box | 1 | R | paints measured `HTTP status / final URL / content-type / length / latency / Accept-Ranges`; failures shown, nothing invented |
| 48 | Category select `#fiCat` | 1 | R | sent as `add.category` |
| 49 | “+” add category | 1 | D | settings-write RPC doesn't exist — honest |
| 50 | Queue select | 1 | D | engine `add()` has no queue param — honest toast on change |
| 51 | Save-As field | 1 | R | split into real `add.fileName` + `add.folder` |
| 52 | Browse “…” | 1 | D | native file dialog needs the desktop app — honest |
| 53 | “Remember path” checkbox | 1 | K | real checkbox state |
| 54 | Description field | 1 | D | `add()` has no description param — honest toast |
| 55 | Connections slider `#connSlider` | 1 | R | sent as `add.segments` |
| 56 | Speed-limit radios | 2 | D | per-download limit write not in `add()` — honest toast |
| 57 | Login user/password | 2 | D | `add()` has no auth params — honest toast |
| 58 | Cookies textarea | 1 | R | sent as `add.cookies` when non-empty |
| 59 | Referer input | 1 | R | sent as `add.referer` (the seeded demo value is ignored) |
| 60 | File tile aside (size/type/chips) | 1 | R | painted from the real probe result |
| 61 | Disk-space note | 1 | R | rewritten honestly: verification happens inside the engine (old static “412 GB free” invented value removed) |
| 62 | Download later | 1 | R | `rpc("add",{autoStart:false})`; real engine id toasted; refusal keeps the dialog open |
| 63 | Start download | 1 | R | `rpc("add",{autoStart:true})`; same honest failure path |
| 64 | Cancel | 1 | K | closes dialog |

## 6. Torrent + content picker

| # | Control | n | Wiring | Detail |
|---|---|---|---|---|
| 65 | Magnet/path textarea | 1 | D | banner: «هذه الوظيفة تحتاج محرك التورنت — غير متاحة في هذه الجلسة» / EN twin |
| 66 | Check now (`#btnMagCheck`) | 1 | D | kit's fake “metadata found · 14 files · 5.8 GB” removed → banner |
| 67 | Metadata card + files panel | 2 | D | display-only demo data, banner marks it unavailable |
| 68 | DHT · 347 nodes button | 1 | D | torrent engine |
| 69 | Choose files… | 1 | K | opens the picker dialog |
| 70 | Add | 1 | D | banner, dialog stays open — no fake “Torrent added” toast |
| 71 | Cancel | 1 | K | closes |
| 72 | Picker tree expand ×2 | 2 | K | real collapse/expand |
| 73 | Picker checkboxes (5 files + 2 folders tri-state) | 7 | K | real selection math (GiB sums computed from selection) |
| 74 | Picker priority selects | 7 | K | real skip/normal state |
| 75 | All / None | 2 | K | real bulk select |
| 76 | Picker filter input | 1 | K | real filtering |
| 77 | Staging checkbox | 1 | K | real toggle |
| 78 | Picker OK | 1 | D | banner (torrent engine) — fake “Torrent added…” toast removed |

## 7. Progress dialog + minimized pill + mini monitor

| # | Control | n | Wiring | Detail |
|---|---|---|---|---|
| 79 | Ring / % / received / rate / ETA / connections / line bar | 7 | R | painted from the selected real item each 800 ms poll |
| 80 | Status line | 1 | R | kit wording + raw engine state appended when different |
| 81 | Engine error banner | 1 | R | shows the engine's own `error` string |
| 82 | Start-position bar + per-connection rows + count | 3 | R | painted from real `seg[]` spans/received |
| 83 | Detail tabs ×3 | 3 | K | real tab switch |
| 84 | Hide/Show details | 1 | K | real |
| 85 | Pause | 1 | R | `rpc("pause")` on selected |
| 86 | Cancel | 1 | K | closes |
| 87 | Minimize → pill | 1 | K | real; pill values R-painted |
| 88 | Mini monitor drag / hide | 2 | K | real |
| 89 | Mini monitor speed/graph/segments | 3 | R | real values |
| 90 | Background pill restore + readouts | 4 | K+R | restore K; ring/%/speed/state R |

## 8. Scheduler dialog

| # | Control | n | Wiring | Detail |
|---|---|---|---|---|
| 91 | New queue / Delete queue | 2 | D | queue-write RPC doesn't exist — honest banner |
| 92 | Tabs Schedule/Files/Quota | 3 | K | real tabs |
| 93 | Every-h / retries sliders, start/end time fields | 4 | D | UI feedback is real; **persisting needs engine write** — honest banner (no fake “Schedule applied — next start 23:00” toast anymore) |
| 94 | Day chips ×7 | 7 | K | real selection state |
| 95 | Start now / Stop / Apply | 3 | D | scheduler engine not in this session — honest banner; Apply additionally re-reads `settings` (closest real RPC) |

## 9. Settings (9 pages)

| # | Control | n | Wiring | Detail |
|---|---|---|---|---|
| 96 | General/Downloads/AV toggles ×9 | 9 | K | flip is real UI state; a permanent honest banner states settings are read-only in this session; `clipboard_monitor` is painted from the REAL engine settings |
| 97 | Sliders maxConn / lim / partKB | 3 | K | real feedback; values painted from engine `settings` where numeric |
| 98 | Drop zone (links/.torrent) | 1 | D | needs engine file-drop support — honest |
| 99 | Default-folder Browse | 1 | D | native dialog — honest; the folder field itself is painted from real `settings.downloads_dir` |
| 100 | Category Edit ×6 / + Add category | 7 | D | settings write unavailable — honest |
| 101 | Open scheduler… | 1 | K | real navigation |
| 102 | Chrome Reconnect / Firefox Connect | 2 | R | REAL `rpc("settings")` measurement replaces the fake “HMAC verified” pantomime; status shows real ms + “(read-only)” |
| 103 | Install extension ×2 | 2 | D | native install — honest |
| 104 | Bridge token Regenerate | 1 | D | write RPC doesn't exist — honest |
| 105 | Hide-✕ / Adopt-completed / afraim72:// / capture-.torrent toggles | 4 | K | real UI state |
| 106 | Language table rows ×8 | 8 | K | real live switch + RTL |
| 107 | Community-pack drop + pack rows a72_*.zip ×9 | 10 | D | pack install needs the desktop app — honest («اللغات الثمانية المدمجة تعمل الآن بشكل حي») |
| 108 | Mini-monitor toggle `#tglMini` | 1 | K | real |
| 109 | Speed-limit toggle `#tglSpeed` | 1 | D | the real limit lives in the engine and has no write RPC → toggle reverts + honest toast (kit's fake “really capped at 25 MB/s” toast removed) |
| 110 | Theme chips ×14 / Look chips ×10 / pill options ×2 | 26 | K | real live appearance state |
| 111 | Site-login Test / Remove ×2+2 | 4 | D | login-write RPC doesn't exist — honest |
| 112 | yt-dlp / FFmpeg “Check GitHub” | 2 | E | real GitHub reads; row text painted from real `settings.ytdlp_path/ffmpeg_path` |
| 113 | Wipe staging / Reset settings | 2 | D | destructive writes unavailable — honest |
| 114 | Open CLI reference | 1 | K | real navigation |
| 115 | Footer OK | 1 | D | honest “settings read-only” banner + settings re-read (was a fake “Settings saved” path) |
| 116 | Footer Cancel | 1 | K | closes |
| 117 | “Engine settings — live read (read-only)” block | 1 | R | added by the bridge: real `settings` JSON |

## 10. About / updates

| # | Control | n | Wiring | Detail |
|---|---|---|---|---|
| 118 | Send feedback | 1 | D | no backend exists — honest banner (fake “Feedback sent 💙” removed) |
| 119 | Update-check rows ×3 | 3 | E | real GitHub Releases API |
| 120 | Engine line | 1 | R | real “Engine RPC: live · vX · Y ms” / offline reason |
| 121 | Repo/docs links | 1 | E | real links |

## 11. Video grabber / video info

| # | Control | n | Wiring | Detail |
|---|---|---|---|---|
| 122 | Video URL field + Download (stream card) | 2 | D | yt-dlp not present in this session — honest banner «هذه الوظيفة تحتاج أداة yt-dlp — غير متاحة في هذه الجلسة» / EN twin (fake “Video download started — 1080p · 128 MB” removed) |
| 123 | Stream tabs / quality tiles / format cards | 9 | K | real selection state (quality meta text updates for real) |
| 124 | Download video (both dialogs) / Download later | 3 | D | yt-dlp — honest banner |
| 125 | Analyze (`#btnAnalyze`) | 1 | D | fake “Video found · 5 formats · age-gate passed” removed → banner |
| 126 | Quality/Subtitles/Audio info toasts | 3 | D | invented values removed — honest |
| 127 | Extension popup “Add to queue” | 1 | R | really `rpc("add",{url:<first popup link>,autoStart:false})` |

## 12. Browser scene + extension popup (page-links surfaces)

| # | Control | n | Wiring | Detail |
|---|---|---|---|---|
| 128 | Demo page download target + replay | 2 | K | shows/hides the native-menu mock (reference scene) |
| 129 | “Download with AFRAIM72” (`#cctxA72`) | 1 | D | honest banner: the bridge needs the native app and the demo page carries no real URL — fake “sent · 24.6 MB” removed |
| 130 | Copy-link buttons ×7 ×2 surfaces | 14 | E | real clipboard writes of the listed URLs |
| 131 | Link sizes (.num per linkrow) ×14 | 14 | R | replaced by engine `probeLinks` measurements (HTTP status · length · latency); URLs with no answer show “— unmeasured”, never the old invented sizes |
| 132 | Floating pill `#fpill` | 1 | R | opens Add URL prefilled with the popup's real link + runs the real probe |
| 133 | Open in new tab/window/incognito + Chrome “Save link as…” | 4 | D | browser policy/native menus — honest |
| 134 | Extension tabs ×3×2 | 6 | K | real tabs |
| 135 | “Open AFRAIM72 main window” | 1 | K | real navigation to the dashboard |

## 13. Empty state, dev toolbar, keyboard

| # | Control | n | Wiring | Detail |
|---|---|---|---|---|
| 136 | Empty-state Add URL / Add Torrent | 2 | K | real navigation (torrent submit is D as above) |
| 137 | `#btn-sim` (Sim ●) | 1 | R | permanently turns the kit's fake simulation off — honest toast; simulation never runs again outside `?shot=1` |
| 138 | `#btn-nav` + shot-nav ×26 | 27 | K | real dev navigation between the 26 reference screens |
| 139 | Ctrl+M / Ctrl+F / Ctrl+V / Esc | 4 | K | real shortcuts (focus/nav/close) |
| 140 | Delete key on a selected row | 1 | R | opens the real remove dialog → `rpc("remove")` |

---

## Counts (interactive instances: buttons, chips, rows, fields)

| Class | Instances |
|---|---|
| **REAL-ENGINE wired (R)** — rpc call or engine-measured paint | **76** |
| **REAL-EXTERNAL (E)** — real network/browser actions (GitHub, clipboard, links) | **23** |
| **KIT-REAL (K)** — real kit-local UI state/actions | **187** |
| **HONEST-DEFERRED (D)** — banner/toast with the exact missing capability | **79** |
| **Total controls audited** | **365** |

- Real-wired total (R+E) = **99** actions hit something real (engine or real external service).
- No control is left unwired; no success toast or value is invented anywhere.
- All **79** deferred controls show the honest banner/toast with the reason (torrent engine / yt-dlp /
  settings-write / scheduler-write / native OS dialog / backend service / browser-bridge).

## Honest message catalog (in bridge-real.js)

| Key | AR | EN |
|---|---|---|
| torrent | هذه الوظيفة تحتاج محرك التورنت — غير متاحة في هذه الجلسة | This feature needs the torrent engine — not available in this session. |
| ytdlp | هذه الوظيفة تحتاج أداة yt-dlp — غير متاحة في هذه الجلسة | This feature needs yt-dlp — not available in this session. |
| scheduler | تعديل المجدول يحتاج دعم كتابة في المحرك — غير متاح في هذه الجلسة | Scheduler editing needs engine write support — not available in this session. |
| settings | الإعدادات تُقرأ من المحرك (قراءة فقط) — الحفظ عبر RPC غير متاح في هذه الجلسة | Settings are read live from the engine (read-only) — saving via RPC is not available in this session. |
| feedback | إرسال الملاحظات يحتاج خدمة خلفية — غير متاحة في هذه الجلسة | Sending feedback needs a backend service — not available in this session. |
| native | هذه الوظيفة تحتاج تطبيق سطح المكتب (حوارات النظام الأصلية) — غير متاحة في هذه الجلسة | This needs the desktop app (native OS dialogs) — not available in this session. |
| packs | تثبيت حزم اللغات يحتاج تطبيق سطح المكتب — اللغات الثمانية المدمجة تعمل الآن بشكل حي | Language-pack install needs the desktop app — the 8 built-in languages already switch live. |
| engine-write | المحرك لا يوفر RPC لهذه الوظيفة بعد — لن تُزيَّف النتيجة | The engine has no RPC for this yet — the result will not be faked. |
| bridge | جسر المتصفح يحتاج التطبيق الأصلي — هذه الجلسة تعمل عبر RPC فقط؛ صفحة العرض لا تحمل رابطًا حقيقيًا | The browser bridge needs the native app — this session works via engine RPC only; the demo page carries no real link. |
| offline | المحرك غير متصل — الأزرار ستبلغ بالخطأ بدل تزييف النجاح | Engine offline — buttons will report errors instead of pretending success. |

## Verification performed (static — orchestrator owns the server)

1. `node --check bridge-real.js` → OK.
2. Script order in `webui-test/index.html`: kit inline `<script>` (line 2618) → `<script src="bridge-real.js">` (line 3736) before `</body>` — bridge loads after the kit so its overrides/capture handlers win.
3. RPC method names used by the bridge, extracted and compared to the server dispatch in `afraim72-webui/src/main.rs`: `add, list, openFile, openFolder, pause, probe, probeLinks, remove, resume, retry, settings, state` — **all match exactly; no unknown method is ever sent**.
4. Item shape: adapter consumes the exact serialized `DownloadItem` (snake_case fields, PascalCase state strings, `total_size = -1` = unknown, `received = Σ seg[].received`), with tolerant fallbacks.
5. `?shot=1` reference-screenshot mode keeps the bridge passive so the 26 staged captures stay pixel-faithful (documented exception; live UI is fully real).
6. Kit build: `src/` files contain **no** `<script>` tags (`p1_shell.html` checked) — scripts are only assembled/inlined into the single-file build, therefore the bridge tag was appended to `prototype/AFRAIM72-UI.html` (pointing at `../src/app-bridge.js`) and the bridge copied to `src/app-bridge.js` for the next build.

---

# R2 (2026-12-04) — إعادة الجرد بعد الربط (R2-06)

**الأصل الحاكم (حرفيًا):** «كل حاجه في GUI & UI يكون ليها وظيفه فعليه بمعني لما اضغط علي حاجه يظهر ليا الحاجه مش يجيب ليا امر وهمي»
→ هذا الملحق **إعادة جرد كاملة** بعد ربط الواجهة بمسارات RPC الجديدة في المحرك (R2-03/R2-01b: `moveRename, queueMove, itemMeta, settingsWrite,
schedulerGet, schedulerSet, rssAdd, rssList, rssRemove, rssRefresh, videoProbe, videoDownload, bridgeRegenerate, feedbackSend` + عائلة
`torrentAdd/torrentList/torrentDetails/torrentPause/torrentResume/torrentRecheck/torrentRemove` + حقول `add` الاختيارية
`description, queue, user, password, limitBps, segments`). **كل صفوف الجرد الأصلية (1..140) باقية كما هي دون تعديل** — ما يلي ملحق دلتا + جدول
ملخص جديد بأسلوب TEST-MATRIX. صفر أوامر وهمية: أي تحكم لم يُربط يُظهر سببه الصادق، ولا يُختلق نجاح أبدًا.

## ما تغيّر في الكود (الدليل)

- `bridge-real.js`: قسم «R2-06 wiring» جديد — كل معالِج يستدعي RPC حقيقي عبر نفس `rpc()` envelope (`{id, method, params}` على `POST /rpc`).
- `index.html`: معرّفات للحقول غير المعرّفة سابقًا (`#fiQueue #fiDesc #fiUser #fiPass #slValue #slUnlimited #slGlobal`) + معرّفات سياقية
  (`#ctxMoveRename #ctxQueueSub #ctxDequeue #btnQueueNew #btnQueueDelete #btnAddCatSettings #btnBridgeRegen #btnWipeStaging #btnResetSettings
  #btnDht #btnQualityMenu #setDownloadsDir #dropZoneGeneral #schedNote #scMeta #a72TorFile`) + خصائص `data-sitetest/data-siteremove/cat-edit/data-vtab/data-vadd`
  + استبدال النصوص المختلقة (شعار «tracker + seeder simulator»، «Schedule armed — next start today 23:00»، «25 MB/s cap»، قوائم
  Audio/Subtitles/Clip المختلقة، «Queued 1080p · 128 MB») بنصوص صادقة أو حقول تُعاد تعبئتها من المحرك.
- الشعارات الصادقة القديمة التي كانت تصف RPCs مفقودة **أُزيلت واستُبدل بالاستدعاء الحقيقي**: لافتة «الإعدادات قراءة فقط» أصبحت بيان القائمة
  البيضاء الحقيقي لـ settingsWrite؛ رسالة «المحرك لا يوفر RPC للمجدول» أصبحت schedulerSet فعليًا مع ملاحظة صادقة واحدة (نوافذ الوقت فقط)؛
  رسالة «يحتاج محرك التورنت» أصبحت torrentAdd/torrentDetails حقيقية (الرسالة الصادقة تبقى فقط عند غياب مصدر تورنت حقيقي في مشهد العرض)؛
  رسالة «يحتاج yt-dlp» أصبحت videoProbe/videoDownload حقيقية وتعرض **خطأ المحرك الحرفي** («yt-dlp is not installed in this environment»).

## قائمة الدلتا لكل قسم (D→R باسم الـRPC — تُحتسب "نسخ/instances" لا "صفوف")

### §1 Titlebar
- لا تغيير — نافذة التكبير/الإغلاق تبقيان D (سبب حقيقي: صفحة متصفح لا تستطيع تكبير/إغلاق نافذة سطح المكتب).

### §4 قائمة السياق (3 تحويلات — 6 نسخ)
| # | التحكم | n | من → إلى | RPC |
|---|---|---|---|---|
| 37 | Move / Rename | 1 | D→R | `moveRename{id,folder?,name?}` (حوارات prompt للمجلد/الاسم؛ الرد يرسم folder/name الحقيقيين) |
| 43 | Move to queue ×4 | 4 | D→R | `queueMove{id,queue}` — عناصر القائمة الفرعية تُعاد بناؤها من `settings.queues` الحقيقية |
| 44 | DeQueue | 1 | D→R | `queueMove{id,queue:"Main"}` (Main ثابت بنيويًا في المحرك) |

### §5 حوار إضافة رابط (6 تحويلات — 7 نسخ)
| # | التحكم | n | من → إلى | RPC |
|---|---|---|---|---|
| 49 | «+» إضافة فئة (`#btnAddCat`) | 1 | D→R | `settingsWrite{categories}` (اسم جديد → إلحاق `{name,folder,extensions,site_pattern}` وإعادة تعبئة `#fiCat`) |
| 50 | اختيار الطابور (`#fiQueue`) | 1 | D→R | `add{queue}` — الخيارات تُعاد تعبئتها من `settings.queues` الحقيقية |
| 54 | حقل الوصف (`#fiDesc`) | 1 | D→R | `add{description}` |
| 56 | راديو حد السرعة ×2 | 2 | D→R | `add{limitBps}` (الميغابايت/ث × 1 MiB؛ القيمة المزروعة "8.0 MB/s" أُزيلت وعُوّضت بقيمة المحرك الحقيقية) |
| 57 | حقل الدخول user/password ×2 | 2 | D→R | `add{user}` + `add{password}` (كلمة السر المزروعة بنقاط «••••••••» لا تُرسل أبدًا) |

### §6 التورنت + منتقي المحتوى (6 تحويلات — 7 نسخ)
| # | التحكم | n | من → إلى | RPC |
|---|---|---|---|---|
| 65 | حقل المغناطيس (`#magnetInput`) | 1 | D→R | يغذّي `torrentAdd{uri}` |
| 66 | Check now (`#btnMagCheck`) | 1 | D→R | `torrentAdd{uri}` ثم `torrentDetails{id}` — بيانات فعلية |
| 67 | بطاقة الميتاداتا + لوحة الملفات | 2 | D→R | رسم حقول `TorrentJobState` الحقيقية (name/total_size/pieces_*/state/peers_known/infohash/folder/downloaded_bytes/trackers) — قائمة الملفات المختلقة الخمس **أُزيلت** (المحرك لا يعرض قائمة ملفات: قيل صادقًا داخل اللوحة) |
| 68 | زر DHT (كان «347 nodes» مختلقًا) | 1 | D→R | `torrentDetails` → `peers_known` الحقيقي (النص أصبح «DHT · peers (real count)») |
| 70 | Add | 1 | D→R | `torrentAdd{uri}` + refresh |
| 78 | Picker OK | 1 | D→R | `torrentAdd{base64}` لملف ‎.torrent **حقيقي مُحمّل فعلًا** (سحب وإفلات على الحوار أو عبر منطقة الإسقاط/`#a72TorFile`) — بلا بايتات حقيقية: لافتة صادقة ولا استدعاء ولا اختراع |

### §7 حوار التقدم (تحكمات جديدة القيد — 4 نسخ R)
- تبويب «Speed limit»: `#limOn` + راديو Global/Per-item ×2 + `#limSlider` → **R** عبر `itemMeta{id,limitBps}` (0 = بلا حد للعنصر؛ لم تكن
  مقيّدة في الجرد الأصل — تُضاف الآن 4 نسخ جديدة).

### §8 المجدول (7 تحويلات — 7 نسخ؛ 2 تبقيان D)
| # | التحكم | n | من → إلى | RPC |
|---|---|---|---|---|
| 91 | New queue / Delete queue | 2 | D→R | `settingsWrite{queues}` (حذف «Main» يرفضه المحرك بنيويًا ويُقال بالاسم) |
| 93 | حقلي Start at / Stop at | 2 | D→R | `schedulerSet{config:{windows:[{start_hm,end_hm,days,speed_limit_kbps}]}}` |
| 93 | سلى «كل ساعة» و«إعادة المحاولة» | 2 | **D يبقى** | سبب صادق محدّث: المحرك يخزّن نوافذ الوقت فقط — هذان الحقلان لا يُحفظان، لا يُختلق حفظ |
| 95 | Start now / Stop / Apply | 3 | D→R | Start now = `schedulerSet` + `settingsWrite{scheduler_enabled:true}`؛ Stop = `settingsWrite{scheduler_enabled:false}`؛ Apply = `schedulerSet` — «Start now» يفعّل النافذة الآن **بصدق** ولا تُختلق أي «توقعات بدء قادم» |
- شارة الذيل `#schedNote` تُرسم من `schedulerGet` الحقيقي (enabled · عدد النوافذ · نطاقها · أيامها · سرعتها) + نص صريح «لا توقعات بدء مُختلقة».

### §9 الإعدادات (12 تحويلًا — 15 نسخة؛ 13 تبقى D)
| # | التحكم | n | من → إلى | RPC |
|---|---|---|---|---|
| 98 | منطقة الإسقاط (`#dropZoneGeneral`) | 1 | D→R | ملفات ‎.torrent → `torrentAdd{base64}`؛ روابط/مغناطيس → `add{url}` / `torrentAdd{uri}` (نقر = منتقي ملف حقيقي `#a72TorFile`) |
| 99 | حقل المجلد الافتراضي | (الحقل) | R جديد | `settingsWrite{downloads_dir}` عند التغيير — **زر Browse يبقى D** (حوار نظام أصلي مستحيل في المتصفح) |
| 100 | Category Edit ×6 + Add category | 7 | D→R | `settingsWrite{categories}` (تعديل مجلد/امتدادات بإدخال حقيقي على نسخة المحرك) |
| 104 | Bridge token Regenerate | 1 | D→R | `bridgeRegenerate` + ملاحظة صادقة إلزامية: «الجسر يواصل بالتوكن القديم حتى إعادة التشغيل» (الرد لا يصدح التوكن) |
| 109 | `#tglSpeed` | 1 | D→R | `settingsWrite{speed_limit_enabled,speed_limit_bps}` — الشارة تُرسم من `speed_limit_kbps` الفعلي («25 MB/s cap» المختلق أُزيل) |
| 111 | Site-login Test ×2 / Remove ×2 | 4 | D→R | Test = `settingsWrite{saved_sites}` + `probe{"https://host/"}` بقياس HTTP/زمن حقيقي (لا ادعاء «Login verified»)؛ Remove = `settingsWrite{saved_sites}` بلا المضيف |
| 115 | Footer OK (`data-act="settings-ok"`) | 1 | D→R | `settingsWrite{patch}` بالحقول المتغيرة أو patch فارغ → الرد = الإعدادات الفعّالة الكاملة |
| — | شارة جودة القائمة (`#btnQualityMenu`) | 1 | جديد R | قائمة الصيغ **الحقيقية** بعد videoProbe (كان toast مختلقًا «4K/1080p/…») |
| 113 | Wipe staging | 1 | **D يبقى** | لا يوجد RPC لمسح التجميد — لافتة صادقة |
| 113 | Reset settings | 1 | **D يبقى** | فُحص `browser_api::settings_rpc`: لا يوجد RPC إعادة ضبط → لافتة صادقة + `settingsWrite{}` فارغ كإعادة قراءة حقيقية فقط (لا يُدّعى تصفير) |

### §10 حول (1 تحويل — 1 نسخة)
| # | التحكم | n | من → إلى | RPC |
|---|---|---|---|---|
| 118 | Send feedback | 1 | D→R | `feedbackSend{text}` — سطر حقيقي بطابع زمني في `<data>/feedback.log`؛ الرد `{saved:true,path}` يُعرض؛ النص الفارغ يرفضه المحرك باسمه |

### §11 فيديو (6 تحويلات — 7 نسخ؛ 2 تبقيان D)
| # | التحكم | n | من → إلى | RPC |
|---|---|---|---|---|
| 122 | حقل رابط الفيديو (`#pageUrl`) | 1 | D→R | `videoProbe{url}` |
| 122 | Download (بطاقة البث) | 1 | D→R | `videoDownload{url,format?}` |
| 124 | Download video ×2 (النوافذ المنبثقة) + Download later | 3 | D→R | `videoDownload` — للـ«later» قيل صادقًا: المحرك لا يوفر تأجيلًا والتحميل الحقيقي بدأ الآن |
| (124*) | Start download في dlg-videoinfo | 1 | جديد R | كانت غير مقصودة في جرد R1 — تُحسب الآن (نفس `videoDownload`) |
| 125 | Analyze (`#btnAnalyze`) | 1 | D→R | `videoProbe` — عند الغياب يُعرض **خطأ المحرك الحرفي** «yt-dlp is not installed in this environment» |
| 126 | تبويب Audio | 1 | D→R | يرسم حقول videoProbe الحقيقية فقط (الصيغ الصوتية vcodec=none) |
| 126 | تبويبا Subtitles / Clip | 2 | **D يبقيان** | أسباب حقيقية: مخطط videoProbe لا يبلّغ عن مسارات ترجمة؛ videoDownload بلا معامل قصّ — لا قوائم مختلقة |
- شبكة الجودة وبطاقات الصيغ تُعاد بناؤها من حقول `VideoInfo` الحقيقية بعد probe ناجح (id/ext/height/filesize/tbr).

### §12 مشهد المتصفح (1 تحويل — 1 نسخة؛ 4 تبقى D)
| # | التحكم | n | من → إلى | RPC |
|---|---|---|---|---|
| 129 | «Download with AFRAIM72» (`#cctxA72`) | 1 | D→R | `add{url:<رابط شريط الحالة الحقيقي للصفحة>,autoStart:false}` — بطاقة «Sent» تُرسم بالرد الحقيقي (id) بلا حجم مختلق؛ بلا رابط حقيقي: لافتة صادقة |
| 133 | Open in tab/window/incognito + Save link as | 4 | **D يبقى** | سياسة المتصفح/قوائم أصلية — لا محاكاة |

### §13 الحالة الفارغة وشريط المطور
- لا تغيير.

## قائمة المؤجَّل بصدق بعد R2 — 26 نسخة على أساس صفوف R1 (+9 نسخ وجدتها إعادة العد بالـgrep ولم تُفصِلها صفوف R1 → الإجمالي الصارم 35) — كلها بأسباب حقيقية

| القسم | النسخ | السبب الحقيقي |
|---|---|---|
| §1 نافذة: تكبير + إغلاق | 2 | صفحة متصفح لا تملك إطار النافذة الأصلي |
| §5 Browse لحفظ-باسم | 1 | حوار ملفات نظام أصلي — مستحيل في المتصفح |
| §8 سلى «كل ساعة» + «إعادة المحاولة» | 2 | المحرك يخزّن نوافذ الوقت فقط (schedulerSet) — الحقلان لا يُحفظان |
| §9 Default-folder Browse | 1 | حوار مجلد نظام أصلي |
| §9 Install extension ×2 | 2 | تثبيت إكستنشن يحتاج تطبيق سطح المكتب/متجر الإضافات |
| §9 Wipe staging | 1 | لا RPC لمسح التجميد في المحرك |
| §9 Reset settings | 1 | لا RPC إعادة ضبط في المحرك (فُحص settings_rpc) — banner صادق + إعادة قراءة حقيقية |
| §9 حزم المجتمع ×10 | 10 | تثبيت حزم اللغات يحتاج تطبيق سطح المكتب (الثماني المدمجة تعمل حيًا) |
| §11 Subtitles + Clip toasts | 2 | مخطط videoProbe بلا ترجمات؛ videoDownload بلا قصّ |
| §12 سياسة المتصفح ×4 | 4 | قوائم Chrome الأصلية غير قابلة للاستدعاء من صفحة |
| **مجموع صفوف R1** | **26** | |

### +9 نسخ صادقة كانت موجودة في الكِت ولم تُفصِلها صفوف R1 (تُحسب الآن بالـgrep — سلوكها لم يتغير: لافتة صادقة بسبب حقيقي)

| الموضع | النسخة | السبب الحقيقي |
|---|---|---|
| §6 منتقي المحتوى — Browse (سطر 1461) | 1 | حوار مجلد نظام أصلي |
| §6 منتقي المحتوى — Tag picker (سطر 1485) | 1 | المحرك لا يعرض API وسوم للتورنت — تصنيف الرسالة الصادقة صُحّح إلى سبب التورنت |
| §6 «Save as .torrent file…» (سطر 1615) | 1 | لا بايتات ‎.torrent حقيقية خلف مشهد العرض — لا شيء يُكتب |
| §11 videoinfo — Browse (سطر 1753) | 1 | حوار مجلد نظام أصلي |
| حوار «لا مساحة كافية»: Choose folder / Disk cleanup / Restart / Keep partial (أسطر 1879–1902) | 4 | حوارات نظام أصلي + قرارات المحرك عند إعادة المحاولة لا تُحاكى من الواجهة |
| §12 قائمة Chrome — DevTools (سطر 2525) | 1 | أدوات المطور للمتصفح الأصلي غير قابلة للاستدعاء من صفحة |
| **المجموع الصارم بعد R2** | **35** | **(26 + 9) ≤ 39 المطلوب ✓** |

## ملخص العدّ بعد R2 (نسخ/instances — مُعاد عدّها بالـgrep حيث كان هناك شك)

| الفئة | بعد R2 | الأصل (R1) | التغير |
|---|---|---|---|
| **R — REAL-ENGINE** | **133** | 76 | +51 تحويلًا D→R +6 تحكمات جديدة القيد (تبويب حد العنصر ×4، Start download في videoinfo، شارة الجودة) |
| **E — REAL-EXTERNAL** | **23** | 23 | — |
| **K — KIT-REAL** | **187** | 187 | — |
| **D — HONEST-DEFERRED** | **35 صارمًا (26 على أساس صفوف R1 + 9 مُفصلة أول مرة)** | 79 | **79 → 35 = −55.7% (المطلوب ≥50% ✓)**؛ وعلى أساس صفوف R1: 77 → 26 = −66.2% |
| **إجمالي المحكوم** | **378** | 365 | +6 تحكمات جديدة القيد +9 نسخ مُفصلة أول مرة |

**المطابقة الصادقة للأساس:** ملخص R1 قال 79 مؤجَّلًا، بينما مجموع صفوف R1 نفسها = 77 (انحراف داخلي بنسختين في ملف R1 موثّق هنا).
إعادة العد بالـgrep قبل R2 أكدت **77** نسخة D في الكِت وفق صفوف R1، وكشف **9 نسخ صادقة أخرى** موجودة فعلًا لكنها غير مفصلة في صفوف R1
(مسرودة أعلاه بمواضعها). بعد R2: **35** نسخة صارمة (كلها مذكورة بالاسم أعلاه ومتحقق منها بـgrep) — 26 منها على أساس صفوف R1 نفسها.
- **بالنسبة لعنوان R1: 79 → 35 (انخفاض 55.7% — المطلوب ≥50% ✓). وبالنسبة لإعادة العد الصارم: 77 → 35، وعلى أساس صفوف R1: 77 → 26 (−66.2%).**
- **إجمالي ما يلمس شيئًا حقيقيًا الآن M = R + E = 133 + 23 = 156** (كان 99 في R1).

## فحص صادق — ما الذي بقي مستحيلًا ولماذا (صفر أوامر وهمية)
1. الحوارات الأصلية (Browse/تكبير/إغلاق/تثبيت إكستنشن/حزم) — المتصفح لا يملكها؛ لا محاكاة.
2. Reset/Wipe — فُحص `crates/afraim72-core/src/browser_api.rs::settings_rpc`: الأسطح الموجودة هي
   `moveRename|queueMove|itemMeta|settingsWrite|schedulerGet|schedulerSet|rssAdd|rssList|rssRemove|rssRefresh|videoProbe|videoDownload|bridgeRegenerate|feedbackSend`
   — لا reset ولا wipe-staging؛ لذلك بقيا D مع إعادة قراءة حقيقية للاول.
3. Subtitles/Clip — مخطط `VideoInfo {title, duration_secs, extractor, webpage_url, formats[]}` لا يحمل ترجمات، و`videoDownload{url,format?}` بلا قصّ؛ يُقال ذلك بالنص بدل اختراع قوائم.
4. قوائم ملفات التورنت — `TorrentJobState` لا يعرض قائمة ملفات (pieces/peers فقط)؛ اللوحة تقول ذلك صادقًا بدل قائمة الملفات المختلقة القديمة.
5. «Start now» لا يُصدر أي «next start» متوقعًا — يعرض الإعدادات الفعّالة الحقيقية فقط.

## التحقق المُنفَّذ (R2-06)

1. `node --check bridge-real.js` → OK.
2. grep ثابت: كل اسم طريقة من الـ21 (`moveRename…torrentRemove`) موجود في `bridge-real.js` المُخدوم (س: 2..43 تكرار لكل اسم) وفي `index.html` حيث يلزم (`schedulerGet` في تلميح `#schedNote`، `torrentAdd` في نصّي `#dropZoneGeneral`/المعالجات).
3. جلسة حية: `cargo build -p afraim72-webui` ثم التشغيل بـ`AFRAIM72_DATA_DIR=/tmp/r2-ui-live AFRAIM72_WEB_DIR=<webui-test> :8093` — الكِت المُخدوم هو الملفات المعدّلة نفسها (272,068B index.html + 100,996B bridge-real.js) وتحقق grep على المُخدوم.
4. RPC الحي من الكِت المُخدوم (curl): settingsWrite(language=ar / downloads_dir / speed_limit_enabled+bps / saved_sites / queues+«R2 test» / {} فارغ / خطأ مفتاح مجهول باسمه) · rssAdd+rssList+rssRefresh (خطأ شبكة صادق حرفي: «rss fetch failed: …») · torrentAdd(magnet)→torrentDetails (FetchingMetadata · peers_known 0 — صادق) · torrentRemove · add(loopback حقيقي 100,996B بdescription/queue) → moveRename (الملف تُغير اسمه فعليًا على القرص) → itemMeta{limitBps} → queueMove (طابور مجهول يُرفض بالاسم: «unknown queue "Video queue" — configured queues: Main») · schedulerGet/schedulerSet (نافذة 23:00–07:30 محفوظة) · feedbackSend (سطر فعلي في feedback.log) · bridgeRegenerate (توكن 64hex دُوّر، لا صدى، وملاحظة old-token) · videoProbe/videoDownload («yt-dlp is not installed in this environment» حرفيًا).
5. متصفح بلا واجهة على الكِت المُخدوم: صفر أخطاء صفحة؛ شارة المحرك «Engine RPC · live»؛ صفّان حقيقيان؛ `#fiCat/#fiQueue` معاد تعبئتهما من إعدادات المحرك الحقيقية (Video…Images / Main+«R2 test» — الطابور المنشأ عبر settingsWrite ظهر في الواجهة فعليًا)؛ `#limBadge` من القيمة الحقيقية (cap 2 MB/s بعد settingsWrite)؛ نقر `#tglSpeed` ×2 أجرى settingsWrite فعليًا وردّ بالإعدادات الكاملة؛ Check now رسم حقول TorrentJobState الحقيقية (FetchingMetadata)؛ schedulerGet رسم «Real engine config … 23:00–07:30 [0..6] 512 kbps · no next-start prediction is invented»؛ Analyze عرض خطأ yt-dlp الحرفي؛ Send feedback كتب feedback.log فعليًا؛ Footer OK أجرى settingsWrite{} فارغًا وقال ذلك صادقًا. لقطة: /tmp/r2-ui-live/r2-06-dashboard.png.
