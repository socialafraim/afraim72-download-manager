# INSPECTION-LEDGER — الجرد الكامل لحزمة v2.14 الفعلية (864 مدخلًا) — ختم R5 بحالة قراءة لكل صف

- **التاريخ:** 2026-12-05 · **الجولة:** R5 (أمر المالك 6/15-ز: إعادة بناء من **الحزمة النهائية لهذه الجولة** لا من v2.12 + حالة قراءة لكل صف بعدادات حقيقية)
- **المصدر:** `AFRAIM72-ALL-IN-ONE-V2-v2.14.zip` — قراءة فعالة بـpython zipfile؛ **كل ملف فُتح فعليًا هذا اليوم**: النصوص قُرئت كاملة (utf-8/utf-16)، الصور فُكّت (أبعاد PNG/JPEG/ICO)، الـPDF فُتح (ترويسة + عدّ علامات الصفحات)، الثنائيات/الأرشيفات حُدد نوعها وبصمتها — **Not-opened = صفر**.
- **المجموع:** **864 مدخلًا = 748 ملفًا + 116 مجلدًا** (v2.13 كان 783 = 679+104؛ v2.12 كان 770 = 668+102).
- **صدق ذاتي-المرجعية (معلن):** صفوف هذا الجرد قيست على لقطة الحزمة النهائية **قبل إدراج هذا الملف نفسه** — الفرق الوحيد بين لقطة القياس والحزمة المسلَّمة هو هذا الملف (صفه أدناه يحفظ بصمة نسخة الجرد السابقة لحظة القياس)؛ كل صف آخر مطابق للحزمة المسلَّمة بايت-ببايت.
- **سطر فجوة العد (أمر المالك 15-ز) — 13-RUST-LIVE-EXPERIMENT «49 ملفًا» مقابل «62 مدخلًا»:**
  المجلد يحوي **62 ملفًا + 10 مجلدات = 72 مدخلًا** في v2.12 وفي v2.14 بالضبط (نفس المجموعة). «49» لم يكن عدّ ملفات المجلد أصلًا بل **عدّ ملفات الشجرة الفرعية source/ وحدها**: 62 − 13 ملفًا علويًا (GATE-R8/R9/ROUND32 + PROGRESS-R7..R10 + LIVE-RUN-LOG + LIVE-R10-NOTES + PORTING-MAP + README-V2 + overlay-harness/proof) = **49 ملف source/** — الفجوة = الملفات العلوية الـ13، والمجلدات لا تفسّرها.
- **تصحيح جوهري لتصريح R4 (يُرفع للمالك):** تصريح R4 «nativehost.rs وtray_win.rs غير موجودة في شجرتي» كان **أضيق من الصواب** — الملفان **موجودان منذ v2.12** داخل الأرشيف: `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/nativehost.rs` و`…/afraim72-cli/src/tray_win.rs` (خط الموازي R7–R10 محفوظ كاملًا في الحزمة). الصحيح: **الشجرة الحية (crates/afraim72-*) لا تحويهما — موجودتان في الأرشيف فقط** — و`GATE-R10.log` غير موجود فعلًا (آخر بوابة أرشيفية GATE-R9.log؛ ويوجد LIVE-R10-NOTES.md وPROGRESS-R10.md). قرارك يبقى: رفع حزمة R10 النهائية للدمج في الشجرة الحية، أو أوفّع دمج أرشيف 13-RUST مباشرة بأمر منك.

## أ) حالة القراءة لكل الملفات (عدادات حقيقية — كل ملف فُتح)

| الحالة | العدد | المعنى |
|---|---|---|
| Read-in-full | 521 | نص قُرئ كاملًا بايت-ببايت (utf-8/utf-16) مع عدّ أسطره |
| Viewed | 191 | صورة فُكّت فعليًا (أبعاد PNG/JPEG/ICO مقاسة) — ثلاث منها شُوهدت بصريًا في جلسة اللقطات R5 (shot-r5-*.png) |
| Opened | 4 | PDF فُتح (ترويسة + علامات صفحات معدودة) |
| Identified-only | 32 | ثنائي/أرشيف: النوع والحجم والبصمة محددان، لا فك محتوى |
| **Not-opened** | **0** | لا شيء — كل ملف فُتح |

## ب) العدادات حسب نوع الملف × حالة القراءة (أعداد حقيقية)

| النوع | العدد | النسبة من الملفات | Read-in-full | Viewed | Opened | Identified-only |
|---|---|---|---|---|---|---|
| Images/icons | 211 | 28.2% | 6 | 191 | 0 | 14 |
| Rust code | 170 | 22.7% | 170 | 0 | 0 | 0 |
| Docs (md/txt) | 161 | 21.5% | 161 | 0 | 0 | 0 |
| Web UI (html/js/css) | 111 | 14.8% | 111 | 0 | 0 | 0 |
| Scripts/installer | 26 | 3.5% | 26 | 0 | 0 | 0 |
| Other | 24 | 3.2% | 13 | 0 | 4 | 7 |
| JSON/config-data | 18 | 2.4% | 18 | 0 | 0 | 0 |
| Build config | 16 | 2.1% | 16 | 0 | 0 | 0 |
| Binaries/archives | 11 | 1.5% | 0 | 0 | 0 | 11 |
| **المجموع (ملفات)** | **748** | 100.0% | 521 | 191 | 4 | 32 |
## ج) التوزيع حسب منطقة الشجرة (ملفات فقط)

| المنطقة | الملفات |
|---|---|
| AFRAIM72-ALL-IN-ONE-V2/RUST | 91 |
| AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit | 85 |
| RUST/crates | 80 |
| RUST/installer | 56 |
| 13-RUST-LIVE-EXPERIMENT/source | 49 |
| AFRAIM72-AI-Build-Kit/assets | 45 |
| AFRAIM72-AI-Build-Kit/shots | 38 |
| AFRAIM72-ALL-IN-ONE-V2 | 30 |
| evidence-r3 | 30 |
| AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE | 26 |
| AFRAIM72-ALL-IN-ONE-V2/research-internal | 15 |
| 12-EXTENSION-MV3/chrome | 14 |
| 14-EXTENSION-2.6.0/chrome | 13 |
| 14-EXTENSION-2.6.0/firefox | 13 |
| 7-EXTENSIONS-PACKAGE/chrome | 11 |
| 7-EXTENSIONS-PACKAGE/firefox | 11 |
| 13-RUST-LIVE-EXPERIMENT | 10 |
| Research/R9 | 10 |
| AFRAIM72-ALL-IN-ONE-V2/webui-test | 10 |
| RUST | 8 |
| AFRAIM72-AI-Build-Kit/src | 7 |
| evidence | 6 |
| AFRAIM72-ALL-IN-ONE-V2/evidence | 6 |
| 7-EXTENSIONS-PACKAGE | 6 |
| AFRAIM72-AI-Build-Kit | 5 |
| Docs | 4 |
| AFRAIM72-ALL-IN-ONE-V2/Docs | 4 |
| AFRAIM72-ALL-IN-ONE-V2/installer-artifacts | 3 |
| RUST/.afraim72-data | 2 |
| Research | 2 |
| AFRAIM72-ALL-IN-ONE-V2/Research | 2 |
| AFRAIM72-ALL-IN-ONE-V2/verification | 2 |
| verification | 2 |
| snapshots | 2 |
| 0-FULL-BUILD-RUST-ZERO-TO-END.md | 1 |
| PROGRESS_LOG.md | 1 |
| R5-DELETIONS.md | 1 |
| AFRAIM72-Unified-Project-and-Instructions.md | 1 |
| 5-LIVE-PROTOTYPE-AFRAIM72-UI.html | 1 |
| AFRAIM72-V2.10-ROUND-REPORT.md | 1 |
| 12-EXTENSION-MV3 | 1 |
| AFRAIM72-AI-Build-Kit/prototype | 1 |
| _extract_anim-catalog.txt | 1 |
| SUGGESTIONS-FOR-OWNER.md | 1 |
| AFRAIM72-COMPARISON-DETAILED.md | 1 |
| REQUIREMENTS_CHECKLIST.md | 1 |
| VERIFY-LOG.txt | 1 |
| 3-AI-EXECUTE-PROMPT.txt | 1 |
| 0-START-HERE-V2.md | 1 |
| 1-START-HERE.md | 1 |
| RECONCILIATION-MATRIX.md | 1 |
| 9-GUI-UI-REVIEW.md | 1 |
| ROUND-CYCLES-R4.md | 1 |
| AFRAIM72-ALL-IN-ONE-V2-RUST.md | 1 |
| 7-V2-DELTA-SHEET.md | 1 |
| RUST/tools | 1 |
| 4-AI-KICKOFF-MESSAGE.txt | 1 |
| 6-EXTENSIONS-GUIDE.md | 1 |
| AGENT-ROSTER.md | 1 |
| TEST-MATRIX.md | 1 |
| 2-AI-REBUILD-PROMPT.txt | 1 |
| 8-MASTER-BUILD-PLAN-RUST.md | 1 |
| APPROVAL-RECORD-R2.md | 1 |
| 14-EXTENSION-2.6.0 | 1 |
| important do.txt | 1 |
| BUILD-ON-WINDOWS.ps1 | 1 |
| _extract_docs.py | 1 |
| _extract_AFRAIM72-Animations-Catalog.docx.txt | 1 |
| COMPARISON-FOR-OWNER.md | 1 |
| _extract_visual-guide.txt | 1 |
| WAKE-LIVE-R3.md | 1 |
| INSPECTION-LEDGER.md | 1 |
| AFRAIM72-ALL-IN-ONE-V2/snapshots | 1 |
| LICENSE | 1 |
| ROUND-CYCLES-R3.md | 1 |
| 11-COMPARISON-DETAILED.md | 1 |
| THIRD-PARTY.md | 1 |
| ROUND-CYCLES-R5.md | 1 |
| AFRAIM72-V2.14-ROUND-REPORT.md | 1 |
| LICENSE-WALL-R3.md | 1 |
| MAIN-WORK-DEFINITION.md | 1 |
| AI-EXECUTOR-PLAYBOOK.md | 1 |
| 10-UI-TRACEABILITY.md | 1 |
| R3-RELEASE-NOTES.md | 1 |


## د) 13-RUST-LIVE-EXPERIMENT بالتفصيل (الجواب الكامل لفجوة 49-vs-62)

- **62 ملفًا + 10 مجلدات = 72 مدخلًا** — منها **49 ملفًا** تحت `source/` (شجرة خط الموازي R7–R10 كاملة: crates + tests/بوابات + tools) و**13 ملفًا علويًا** (سجلات البوابات والتقدم وأدلة overlay).
- **nativehost.rs** → `source/afraim72-core/src/nativehost.rs` · **tray_win.rs** → `source/afraim72-cli/src/tray_win.rs` (موجودتان في الأرشيف — التصحيح أعلاه).
- **لا GATE-R10.log** — البوابات الأرشيفية: GATE-R8.log · GATE-R9.log · GATE-ROUND32.log (+LIVE-R10-NOTES/PROGRESS-R10 نصية).

## هـ) الجرد الكامل — كل ملف = صف واحد (الحجم · أول 12 محرفًا من SHA-256 · النوع · حالة القراءة · القياس)

| الملف | الحجم | sha256(12) | النوع | حالة القراءة | القياس |
|---|---|---|---|---|---|
| `0-FULL-BUILD-RUST-ZERO-TO-END.md` | 43021 | `5b8fc8ae02ae` | Docs (md/txt) | Read-in-full | 314 |
| `PROGRESS_LOG.md` | 83008 | `c61eab8498a8` | Docs (md/txt) | Read-in-full | 315 |
| `R5-DELETIONS.md` | 4141 | `0193f7ac3d22` | Docs (md/txt) | Read-in-full | 16 |
| `AFRAIM72-Unified-Project-and-Instructions.md` | 19758 | `7024672a67d1` | Docs (md/txt) | Read-in-full | 110 |
| `5-LIVE-PROTOTYPE-AFRAIM72-UI.html` | 276688 | `f101729f30a0` | Web UI (html/js/css) | Read-in-full | 3818 |
| `AFRAIM72-V2.10-ROUND-REPORT.md` | 19722 | `39b71ad9722c` | Docs (md/txt) | Read-in-full | 65 |
| `12-EXTENSION-MV3/chrome/options.js` | 11212 | `e0fcc307856d` | Web UI (html/js/css) | Read-in-full | 233 |
| `12-EXTENSION-MV3/chrome/options.css` | 7154 | `bec4d4b154b3` | Web UI (html/js/css) | Read-in-full | 104 |
| `12-EXTENSION-MV3/chrome/popup.js` | 29181 | `13a02039f939` | Web UI (html/js/css) | Read-in-full | 567 |
| `12-EXTENSION-MV3/chrome/popup.css` | 16529 | `5265e3685d71` | Web UI (html/js/css) | Read-in-full | 209 |
| `12-EXTENSION-MV3/chrome/popup.html` | 11316 | `ae740f2a6f0c` | Web UI (html/js/css) | Read-in-full | 177 |
| `12-EXTENSION-MV3/chrome/a72_overlay.js` | 12318 | `c4c6c51ebb5f` | Web UI (html/js/css) | Read-in-full | 292 |
| `12-EXTENSION-MV3/chrome/options.html` | 6822 | `f5002906f2b0` | Web UI (html/js/css) | Read-in-full | 124 |
| `12-EXTENSION-MV3/chrome/a72_overlay.css` | 3592 | `cd67c576c5ec` | Web UI (html/js/css) | Read-in-full | 142 |
| `12-EXTENSION-MV3/chrome/icons/icon48.png` | 2932 | `aea0adace1f4` | Images/icons | Viewed | 48x48 |
| `12-EXTENSION-MV3/chrome/icons/icon128.png` | 3942 | `c12edd435f70` | Images/icons | Viewed | 128x128 |
| `12-EXTENSION-MV3/chrome/icons/icon32.png` | 1715 | `6a4b22e68269` | Images/icons | Viewed | 32x32 |
| `12-EXTENSION-MV3/chrome/icons/icon16.png` | 805 | `d148a6ecf6d5` | Images/icons | Viewed | 16x16 |
| `12-EXTENSION-MV3/chrome/manifest.json` | 1322 | `9b5105ba84d1` | JSON/config-data | Read-in-full | 57 |
| `12-EXTENSION-MV3/chrome/background.js` | 38556 | `78f40f9eb688` | Web UI (html/js/css) | Read-in-full | 841 |
| `12-EXTENSION-MV3/README-V2.md` | 16987 | `24eedefe0051` | Docs (md/txt) | Read-in-full | 94 |
| `AFRAIM72-AI-Build-Kit/assets/afraim72-logo.svg` | 1225 | `0045e72696e1` | Images/icons | Read-in-full | 27 |
| `AFRAIM72-AI-Build-Kit/assets/animations/11-blink.gif` | 57980 | `a913157bcbb1` | Images/icons | Viewed | 4128x16654 |
| `AFRAIM72-AI-Build-Kit/assets/animations/10-toast-in.png` | 8618 | `8e805f4b8d9b` | Images/icons | Viewed | 284x92 |
| `AFRAIM72-AI-Build-Kit/assets/animations/21-minimon-graph.gif` | 21336 | `7870f934657a` | Images/icons | Identified-only | - |
| `AFRAIM72-AI-Build-Kit/assets/animations/05-fade-up.gif` | 87351 | `f3ae2890fd79` | Images/icons | Viewed | 39757x7297 |
| `AFRAIM72-AI-Build-Kit/assets/animations/02-arrow-bob.png` | 2714 | `c752ff88b118` | Images/icons | Viewed | 52x54 |
| `AFRAIM72-AI-Build-Kit/assets/animations/16-step-pulse.gif` | 21792 | `a9c274dd4419` | Images/icons | Viewed | 33043x8137 |
| `AFRAIM72-AI-Build-Kit/assets/animations/18-eq-live.gif` | 52530 | `96def39d71af` | Images/icons | Viewed | 31103x5446 |
| `AFRAIM72-AI-Build-Kit/assets/animations/15-pill-pulse.gif` | 8316 | `0274c5951634` | Images/icons | Identified-only | - |
| `AFRAIM72-AI-Build-Kit/assets/animations/13-twinkle.gif` | 1803415 | `dc6ac003f1ed` | Images/icons | Viewed | 36402x18467 |
| `AFRAIM72-AI-Build-Kit/assets/animations/03-dot-pulse.png` | 5351 | `56b2013bb0ab` | Images/icons | Viewed | 274x58 |
| `AFRAIM72-AI-Build-Kit/assets/animations/12-tile-float.png` | 19840 | `ce0197c2b2bd` | Images/icons | Viewed | 184x186 |
| `AFRAIM72-AI-Build-Kit/assets/animations/01-win-in.png` | 661834 | `cee7dcfd87e3` | Images/icons | Viewed | 2796x1884 |
| `AFRAIM72-AI-Build-Kit/assets/animations/19-ring-live.png` | 12117 | `14bf3aba1eaf` | Images/icons | Viewed | 276x278 |
| `AFRAIM72-AI-Build-Kit/assets/animations/06-seg-slide.gif` | 28509 | `73fefbeb696b` | Images/icons | Identified-only | - |
| `AFRAIM72-AI-Build-Kit/assets/animations/08-spin.png` | 16364 | `466320db2477` | Images/icons | Viewed | 1116x84 |
| `AFRAIM72-AI-Build-Kit/assets/animations/07-dlg-pop.gif` | 792450 | `d6b92a939e17` | Images/icons | Viewed | 39619x11132 |
| `AFRAIM72-AI-Build-Kit/assets/animations/04-bar-in.gif` | 90110 | `c979e7750f43` | Images/icons | Viewed | 49299x37853 |
| `AFRAIM72-AI-Build-Kit/assets/animations/12-tile-float.gif` | 184049 | `bbcf64a93373` | Images/icons | Viewed | 49153x0 |
| `AFRAIM72-AI-Build-Kit/assets/animations/08-spin.gif` | 26714 | `aa41a855c57f` | Images/icons | Identified-only | - |
| `AFRAIM72-AI-Build-Kit/assets/animations/17-hl-pulse.png` | 37386 | `94d1bae53125` | Images/icons | Viewed | 586x560 |
| `AFRAIM72-AI-Build-Kit/assets/animations/11-blink.png` | 119870 | `daa8ba53bd15` | Images/icons | Viewed | 1596x470 |
| `AFRAIM72-AI-Build-Kit/assets/animations/21-minimon-graph.png` | 5422 | `4a75b2068e75` | Images/icons | Viewed | 516x90 |
| `AFRAIM72-AI-Build-Kit/assets/animations/20-pdline-live.png` | 18926 | `0760ef1345bb` | Images/icons | Viewed | 1204x34 |
| `AFRAIM72-AI-Build-Kit/assets/animations/05-fade-up.png` | 115456 | `d4d601b9058c` | Images/icons | Viewed | 1700x542 |
| `AFRAIM72-AI-Build-Kit/assets/animations/14-card-float.gif` | 275033 | `db1bd514bff2` | Images/icons | Viewed | 61437x732 |
| `AFRAIM72-AI-Build-Kit/assets/animations/09-ctx-in.png` | 36189 | `b326e5b703da` | Images/icons | Viewed | 506x820 |
| `AFRAIM72-AI-Build-Kit/assets/animations/17-hl-pulse.gif` | 87580 | `daf364c8251f` | Images/icons | Viewed | 57357x3571 |
| `AFRAIM72-AI-Build-Kit/assets/animations/03-dot-pulse.gif` | 42925 | `b65fdd8ae4b2` | Images/icons | Identified-only | - |
| `AFRAIM72-AI-Build-Kit/assets/animations/02-arrow-bob.gif` | 16634 | `11af9b111705` | Images/icons | Identified-only | - |
| `AFRAIM72-AI-Build-Kit/assets/animations/04-bar-in.png` | 40615 | `e002856ebcf5` | Images/icons | Viewed | 944x102 |
| `AFRAIM72-AI-Build-Kit/assets/animations/20-pdline-live.gif` | 68172 | `c17d5611c711` | Images/icons | Identified-only | - |
| `AFRAIM72-AI-Build-Kit/assets/animations/10-toast-in.gif` | 19966 | `7283cd9434a6` | Images/icons | Viewed | 24070x51152 |
| `AFRAIM72-AI-Build-Kit/assets/animations/15-pill-pulse.png` | 4247 | `1e8d6337cb86` | Images/icons | Viewed | 100x72 |
| `AFRAIM72-AI-Build-Kit/assets/animations/13-twinkle.png` | 351921 | `1e36ca16c3d0` | Images/icons | Viewed | 1340x1084 |
| `AFRAIM72-AI-Build-Kit/assets/animations/18-eq-live.png` | 48306 | `530eb71fdcd1` | Images/icons | Viewed | 1060x132 |
| `AFRAIM72-AI-Build-Kit/assets/animations/01-win-in.gif` | 1282464 | `4f2b85d3451e` | Images/icons | Viewed | 6139x64744 |
| `AFRAIM72-AI-Build-Kit/assets/animations/06-seg-slide.png` | 3205 | `5b43184fdfd6` | Images/icons | Viewed | 1152x34 |
| `AFRAIM72-AI-Build-Kit/assets/animations/07-dlg-pop.png` | 231967 | `372fdcadd4d7` | Images/icons | Viewed | 1560x1476 |
| `AFRAIM72-AI-Build-Kit/assets/animations/16-step-pulse.png` | 5639 | `99f034dc5437` | Images/icons | Viewed | 278x56 |
| `AFRAIM72-AI-Build-Kit/assets/animations/09-ctx-in.gif` | 24753 | `1eed92d55d1b` | Images/icons | Viewed | 47139x36218 |
| `AFRAIM72-AI-Build-Kit/assets/animations/19-ring-live.gif` | 9927 | `c09e23c23df2` | Images/icons | Viewed | 61183x42500 |
| `AFRAIM72-AI-Build-Kit/assets/animations/14-card-float.png` | 29494 | `fd7b6f7654e7` | Images/icons | Viewed | 684x290 |
| `AFRAIM72-AI-Build-Kit/assets/afraim72-logo-lockup-white.svg` | 1217 | `80581935504d` | Images/icons | Read-in-full | 24 |
| `AFRAIM72-AI-Build-Kit/assets/afraim72-logo-lockup.svg` | 1178 | `a17f47c27fb4` | Images/icons | Read-in-full | 24 |
| `AFRAIM72-AI-Build-Kit/03-ANIMATIONS.md` | 28098 | `8c3342c47b66` | Docs (md/txt) | Read-in-full | 430 |
| `AFRAIM72-AI-Build-Kit/shots/33-pairwizard.png` | 355506 | `eb2cd1d2bba4` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/26-torrent-add-states.png` | 338655 | `6902be7f16da` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/28-stats.png` | 331659 | `3de5647022ea` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/04-video.png` | 436254 | `280515459da1` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/18-about.png` | 346601 | `828f8d0ed0eb` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/09-set-downloads.png` | 304547 | `6ecb125568c2` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/13-set-language.png` | 299278 | `efda75eeb38c` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/37-extension-pairing.png` | 47516 | `a0d30cebaf5c` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/08-set-connection.png` | 291862 | `8ca3cd9dafe0` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/07-set-general.png` | 292590 | `d9ea1d7a1396` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/31-extension-states.png` | 145581 | `81eac78595cb` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/27-set-rss.png` | 304830 | `15d2f0efe5b8` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/26-torrent-add.png` | 326219 | `596fc896607d` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/02-addurl.png` | 337997 | `859af886a5f7` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/20-cli.png` | 345987 | `1a861fb2ec55` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/17-changed.png` | 328478 | `5b90b98e1374` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/32-extension-wizard-options.png` | 129497 | `a1845619ddf3` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/01-dashboard.png` | 295172 | `62d5e9b03cb2` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/36-extension-options.png` | 107306 | `b1954684da96` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/19-minimon.png` | 309811 | `ee3dc33d7312` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/16-nospace.png` | 330746 | `63b05e358b81` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/24-videoinfo.png` | 329099 | `cd71f01ebc20` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/11-set-queues.png` | 296238 | `5a1d4731090b` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/06-scheduler.png` | 310921 | `6cf0fd14bb1b` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/35-extension-popup-connected.png` | 64945 | `766edd09801c` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/03-torrent.png` | 341227 | `2c4c14d761bb` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/12-set-browser.png` | 309743 | `d36da572a875` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/25-browser-ctx.png` | 412519 | `3a736d70a52a` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/22-ctxmenu.png` | 324038 | `84fb28cc7cf1` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/14-set-appearance.png` | 317387 | `87f94fc9e9a9` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/34-extension-popup-real.png` | 74028 | `11843683e505` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/23-empty.png` | 151614 | `0f87073812ee` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/21-browser-scene.png` | 418509 | `85f55ace6d7f` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/29-torrentdetails.png` | 338612 | `4e6f312e28b2` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/30-extension-popup.png` | 140262 | `8c66d6e5eb3c` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/15-set-security.png` | 294284 | `421f43233f1e` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/10-set-categories.png` | 293916 | `2faa568b9d50` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/shots/05-progress.png` | 323126 | `6f2795ecca1f` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-AI-Build-Kit/02-DESIGN-TOKENS.md` | 7748 | `1e4abc46a93d` | Docs (md/txt) | Read-in-full | 109 |
| `AFRAIM72-AI-Build-Kit/00-READ-ME-FIRST.md` | 9066 | `798edf881a91` | Docs (md/txt) | Read-in-full | 80 |
| `AFRAIM72-AI-Build-Kit/01-MASTER-PROMPT.md` | 26949 | `0dbc37f0b4b6` | Docs (md/txt) | Read-in-full | 184 |
| `AFRAIM72-AI-Build-Kit/00-READ-ME-FIRST-AR.md` | 12747 | `405aece67915` | Docs (md/txt) | Read-in-full | 99 |
| `AFRAIM72-AI-Build-Kit/src/p2_dialogs.html` | 69454 | `ef4fb481e2d4` | Web UI (html/js/css) | Read-in-full | 881 |
| `AFRAIM72-AI-Build-Kit/src/styles-ui.css` | 34271 | `4a3dd8c37207` | Web UI (html/js/css) | Read-in-full | 450 |
| `AFRAIM72-AI-Build-Kit/src/styles-core.css` | 21665 | `ef290280a607` | Web UI (html/js/css) | Read-in-full | 308 |
| `AFRAIM72-AI-Build-Kit/src/p3_panels.html` | 63704 | `6c797a2ceba4` | Web UI (html/js/css) | Read-in-full | 633 |
| `AFRAIM72-AI-Build-Kit/src/styles-screens.css` | 31369 | `c0d5cc2b6fa4` | Web UI (html/js/css) | Read-in-full | 391 |
| `AFRAIM72-AI-Build-Kit/src/app.js` | 82120 | `3c8c405fdfb0` | Web UI (html/js/css) | Read-in-full | 1426 |
| `AFRAIM72-AI-Build-Kit/src/p1_shell.html` | 22143 | `25027c6a34ad` | Web UI (html/js/css) | Read-in-full | 291 |
| `AFRAIM72-AI-Build-Kit/prototype/AFRAIM72-UI.html` | 315758 | `becfd21578dc` | Web UI (html/js/css) | Read-in-full | 4236 |
| `Docs/AFRAIM72-Animations-Catalog.docx` | 10993580 | `8be1828c20ef` | Other | Identified-only | - |
| `Docs/AFRAIM72-Animations-Catalog.pdf` | 4314782 | `519e6904746b` | Other | Opened | 31 pages-markers |
| `Docs/README.md` | 3168 | `2e84c377f5be` | Docs (md/txt) | Read-in-full | 36 |
| `Docs/AFRAIM72-Visual-Guide.pdf` | 5387740 | `187fbdeda845` | Other | Opened | 33 pages-markers |
| `evidence/libtorrent-multifile-loopback.log` | 696 | `c5799fd2e02c` | Other | Identified-only | - |
| `evidence/shot-r5-playlist-probe-honest-error.png` | 193064 | `2da914cda0e9` | Images/icons | Viewed | 1280x577 |
| `evidence/shot-r5-main-window.png` | 238361 | `5bb6611e50d1` | Images/icons | Viewed | 1280x577 |
| `evidence/egress-control-experiment.log` | 1434 | `80428000890e` | Other | Identified-only | - |
| `evidence/TR-B-evidence.md` | 19697 | `8aa9a5c7ff60` | Docs (md/txt) | Read-in-full | 165 |
| `evidence/shot-r5-playlist-dialog-open.png` | 192907 | `ae270b7d7a80` | Images/icons | Viewed | 1280x577 |
| `_extract_anim-catalog.txt` | 28585 | `483dda06dbad` | Docs (md/txt) | Read-in-full | 952 |
| `SUGGESTIONS-FOR-OWNER.md` | 14058 | `0c3f0d95ee56` | Docs (md/txt) | Read-in-full | 47 |
| `AFRAIM72-COMPARISON-DETAILED.md` | 101527 | `fd361b27791b` | Docs (md/txt) | Read-in-full | 617 |
| `REQUIREMENTS_CHECKLIST.md` | 16221 | `d305e1b5bbc6` | Docs (md/txt) | Read-in-full | 86 |
| `VERIFY-LOG.txt` | 649552 | `d0129008eaaa` | Docs (md/txt) | Read-in-full | 9433 |
| `13-RUST-LIVE-EXPERIMENT/README-V2.md` | 20966 | `51257d85a0ab` | Docs (md/txt) | Read-in-full | 193 |
| `13-RUST-LIVE-EXPERIMENT/overlay-live-proof.png` | 34653 | `1f55f6e6acda` | Images/icons | Viewed | 1280x577 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli/assets/afraim72.ico` | 5760 | `592443d3848a` | Images/icons | Viewed | 16x16 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli/src/tray_win.rs` | 9517 | `53096cb999fd` | Rust code | Read-in-full | 264 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli/src/main.rs` | 53331 | `7ca451381456` | Rust code | Read-in-full | 1358 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli/Cargo.toml` | 960 | `559d17f057e8` | Build config | Read-in-full | 32 |
| `13-RUST-LIVE-EXPERIMENT/source/THIRD_PARTY_NOTICES` | 5879 | `a92d761d81df` | Other | Read-in-full | 139 |
| `13-RUST-LIVE-EXPERIMENT/source/Cargo.lock` | 26994 | `0d627ff99a8e` | Build config | Read-in-full | 1065 |
| `13-RUST-LIVE-EXPERIMENT/source/Cargo.toml` | 242 | `953eb1c4d086` | Build config | Read-in-full | 15 |
| `13-RUST-LIVE-EXPERIMENT/source/tools/bridge_client_live_r7.py` | 8325 | `41057843cb61` | Scripts/installer | Read-in-full | 145 |
| `13-RUST-LIVE-EXPERIMENT/source/tools/live_servers_r8.py` | 5344 | `4497b5a4fd9f` | Scripts/installer | Read-in-full | 145 |
| `13-RUST-LIVE-EXPERIMENT/source/tools/bridge_client_live_r9.py` | 26948 | `9f674faf89a8` | Scripts/installer | Read-in-full | 544 |
| `13-RUST-LIVE-EXPERIMENT/source/tools/live_r10.py` | 13260 | `37e1a4ca278e` | Scripts/installer | Read-in-full | 353 |
| `13-RUST-LIVE-EXPERIMENT/source/tools/bridge_client_live_r8.py` | 9627 | `6a59121fe497` | Scripts/installer | Read-in-full | 183 |
| `13-RUST-LIVE-EXPERIMENT/source/tools/gate.sh` | 1245 | `02b9640baff1` | Scripts/installer | Read-in-full | 41 |
| `13-RUST-LIVE-EXPERIMENT/source/tools/live_servers_r9.py` | 16323 | `07552912c9fe` | Scripts/installer | Read-in-full | 429 |
| `13-RUST-LIVE-EXPERIMENT/source/tools/bridge_client_live.py` | 4701 | `3cc2ad8bf92f` | Scripts/installer | Read-in-full | 105 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/engine_gate2.rs` | 42661 | `c81bcc9c0177` | Rust code | Read-in-full | 1209 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/misc_gate.rs` | 4750 | `3411a1f6c4f3` | Rust code | Read-in-full | 133 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/r8_engine_gate.rs` | 20614 | `8d298985b62c` | Rust code | Read-in-full | 593 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/auto_gate.rs` | 41319 | `cb29feadb409` | Rust code | Read-in-full | 1189 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/bridge_gate.rs` | 87469 | `2aa98e57c1d5` | Rust code | Read-in-full | 2344 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/honesty_gate.rs` | 20884 | `e250b5cca84d` | Rust code | Read-in-full | 573 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/r10_gate.rs` | 10338 | `0a132f38b4d7` | Rust code | Read-in-full | 275 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/r9_gate.rs` | 73428 | `4cb987992e2b` | Rust code | Read-in-full | 2167 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/commit_gate.rs` | 9982 | `12c5c2c17695` | Rust code | Read-in-full | 329 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/org_gate.rs` | 36258 | `a1587808405b` | Rust code | Read-in-full | 1116 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/engine_http.rs` | 81308 | `09b07c039424` | Rust code | Read-in-full | 1996 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/rssrules_gate.rs` | 23760 | `3520608cc6f1` | Rust code | Read-in-full | 666 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/common/mod.rs` | 10843 | `176613d26d74` | Rust code | Read-in-full | 302 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/watched.rs` | 11034 | `bb27bf24ce9c` | Rust code | Read-in-full | 269 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/nativehost.rs` | 10877 | `bfcb4ea2d741` | Rust code | Read-in-full | 279 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/hls.rs` | 9183 | `9b6c34d4c2e7` | Rust code | Read-in-full | 256 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/sched.rs` | 8659 | `8d4c3cb957f7` | Rust code | Read-in-full | 226 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/ef2.rs` | 9239 | `21d7f7d9b445` | Rust code | Read-in-full | 236 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/md5.rs` | 9291 | `78e6c2aefabe` | Rust code | Read-in-full | 276 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/settings.rs` | 31250 | `994d3d0808e9` | Rust code | Read-in-full | 709 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/batch.rs` | 9968 | `743644256f5a` | Rust code | Read-in-full | 297 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/bencode.rs` | 16229 | `017192659321` | Rust code | Read-in-full | 483 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/rss.rs` | 6712 | `28733cbe4dd7` | Rust code | Read-in-full | 198 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/engine.rs` | 143530 | `953fd56ccb66` | Rust code | Read-in-full | 3295 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/loc.rs` | 2934 | `9420e5055ecb` | Rust code | Read-in-full | 86 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/httpdl.rs` | 195747 | `239749a75fa3` | Rust code | Read-in-full | 4587 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/rssrules.rs` | 15313 | `0736782f3862` | Rust code | Read-in-full | 383 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/lib.rs` | 1915 | `3437da7f117f` | Rust code | Read-in-full | 50 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/organize.rs` | 20394 | `2c54500599f1` | Rust code | Read-in-full | 536 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/bridge.rs` | 129418 | `a4f4441e5e64` | Rust code | Read-in-full | 2953 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/listio.rs` | 6287 | `1173a9885553` | Rust code | Read-in-full | 166 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/secret.rs` | 9532 | `4fdf48d7d3e8` | Rust code | Read-in-full | 276 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/video.rs` | 16541 | `edc4a0c03e8d` | Rust code | Read-in-full | 453 |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/Cargo.toml` | 747 | `c8f7220a0316` | Build config | Read-in-full | 28 |
| `13-RUST-LIVE-EXPERIMENT/PROGRESS-R10.md` | 15167 | `e4ce206b8b01` | Docs (md/txt) | Read-in-full | 133 |
| `13-RUST-LIVE-EXPERIMENT/LIVE-RUN-LOG.txt` | 72038 | `42af0605da6b` | Docs (md/txt) | Read-in-full | 1025 |
| `13-RUST-LIVE-EXPERIMENT/PROGRESS-R7.md` | 18230 | `23090252724d` | Docs (md/txt) | Read-in-full | 170 |
| `13-RUST-LIVE-EXPERIMENT/LIVE-R10-NOTES.md` | 2204 | `a076c6e7fdac` | Docs (md/txt) | Read-in-full | 28 |
| `13-RUST-LIVE-EXPERIMENT/PORTING-MAP.md` | 27284 | `97c114e2cd93` | Docs (md/txt) | Read-in-full | 170 |
| `13-RUST-LIVE-EXPERIMENT/overlay-live-harness.html` | 1395 | `c9eca80236d1` | Web UI (html/js/css) | Read-in-full | 43 |
| `13-RUST-LIVE-EXPERIMENT/PROGRESS-R8.md` | 24066 | `1fc23d1cb98c` | Docs (md/txt) | Read-in-full | 204 |
| `13-RUST-LIVE-EXPERIMENT/PROGRESS-R9.md` | 26197 | `c19d29ba5f00` | Docs (md/txt) | Read-in-full | 225 |
| `3-AI-EXECUTE-PROMPT.txt` | 8894 | `a7a3dd1d1c18` | Docs (md/txt) | Read-in-full | 110 |
| `0-START-HERE-V2.md` | 18553 | `2570bf7d1039` | Docs (md/txt) | Read-in-full | 187 |
| `1-START-HERE.md` | 11198 | `da8ff1ac62de` | Docs (md/txt) | Read-in-full | 85 |
| `RECONCILIATION-MATRIX.md` | 66777 | `aec87dd69781` | Docs (md/txt) | Read-in-full | 241 |
| `9-GUI-UI-REVIEW.md` | 27695 | `f3e7ca66ffda` | Docs (md/txt) | Read-in-full | 241 |
| `ROUND-CYCLES-R4.md` | 10127 | `8e5fa8be8eb1` | Docs (md/txt) | Read-in-full | 50 |
| `AFRAIM72-ALL-IN-ONE-V2-RUST.md` | 168845 | `1d536b807d15` | Docs (md/txt) | Read-in-full | 1282 |
| `7-V2-DELTA-SHEET.md` | 50374 | `9775bde41cff` | Docs (md/txt) | Read-in-full | 494 |
| `RUST/MAPPING.md` | 3296 | `16cc99d005fb` | Docs (md/txt) | Read-in-full | 39 |
| `RUST/PORTING_STATUS.md` | 15161 | `332c87d860ab` | Docs (md/txt) | Read-in-full | 227 |
| `RUST/.afraim72-data/settings.json` | 2873 | `33abb3ff44c5` | JSON/config-data | Read-in-full | 150 |
| `RUST/.afraim72-data/downloads.json` | 909 | `40424939f0cd` | JSON/config-data | Read-in-full | 40 |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/afraim72-cli.exe` | 4724032 | `f0d7b8b3a865` | Binaries/archives | Identified-only | - |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/README-FIRST.txt` | 2440 | `8db682495447` | Docs (md/txt) | Read-in-full | 37 |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/afraim72-webui.exe` | 5528560 | `bff03efdd4bc` | Binaries/archives | Identified-only | - |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/web/bridge-real.js` | 101063 | `44a7b9513766` | Web UI (html/js/css) | Read-in-full | 1742 |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/web/index.html` | 272443 | `ed47442d3b30` | Web UI (html/js/css) | Read-in-full | 3746 |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/LICENSE` | 11358 | `c6596eb7be85` | Other | Read-in-full | 203 |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/afraim72-cli.exe` | 3877080 | `88494f1ae0ce` | Binaries/archives | Identified-only | - |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/README-FIRST.txt` | 4429 | `419b3e07e5a7` | Docs (md/txt) | Read-in-full | 64 |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/afraim72-webui.exe` | 4372624 | `d7608d6043cf` | Binaries/archives | Identified-only | - |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/web/bridge-real.js` | 101063 | `44a7b9513766` | Web UI (html/js/css) | Read-in-full | 1742 |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/web/index.html` | 272443 | `ed47442d3b30` | Web UI (html/js/css) | Read-in-full | 3746 |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/LICENSE` | 11358 | `c6596eb7be85` | Other | Read-in-full | 203 |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64.zip` | 3909756 | `1c9cd89da55c` | Binaries/archives | Identified-only | - |
| `RUST/installer/portable/SHA256SUMS` | 844 | `a60b3af24dc7` | Other | Read-in-full | 9 |
| `RUST/installer/assets/sidebar.png` | 9467 | `80e587dc1d42` | Images/icons | Viewed | 246x500 |
| `RUST/installer/assets/afraim72.ico` | 18759 | `08f0d962c209` | Images/icons | Viewed | 16x16 |
| `RUST/installer/assets/sidebar-small.png` | 739 | `bf2c97be2bac` | Images/icons | Viewed | 55x58 |
| `RUST/installer/bin/afraim72.exe` | 410520 | `6b7ac387ad4b` | Binaries/archives | Identified-only | - |
| `RUST/installer/bin/afraim72-cli` | 4724032 | `f0d7b8b3a865` | Other | Identified-only | - |
| `RUST/installer/bin/afraim72-webui` | 5528560 | `bff03efdd4bc` | Other | Identified-only | - |
| `RUST/installer/bin/README-first.txt` | 2440 | `8db682495447` | Docs (md/txt) | Read-in-full | 37 |
| `RUST/installer/bin/afraim72-ui` | 410520 | `6b7ac387ad4b` | Other | Identified-only | - |
| `RUST/installer/bin/web/bridge-real.js` | 108634 | `c9b9620948dd` | Web UI (html/js/css) | Read-in-full | 1875 |
| `RUST/installer/bin/web/index.html` | 275551 | `4cc19221d60a` | Web UI (html/js/css) | Read-in-full | 3788 |
| `RUST/installer/protocol/README-AR-20.md` | 4543 | `4803a41c8faa` | Docs (md/txt) | Read-in-full | 70 |
| `RUST/installer/extension/2.6.0/chrome/content.css` | 1200 | `a1e71e4214c2` | Web UI (html/js/css) | Read-in-full | 33 |
| `RUST/installer/extension/2.6.0/chrome/content.js` | 31003 | `ff0fdf6ced4e` | Web UI (html/js/css) | Read-in-full | 719 |
| `RUST/installer/extension/2.6.0/chrome/popup.js` | 24991 | `fbde97136771` | Web UI (html/js/css) | Read-in-full | 524 |
| `RUST/installer/extension/2.6.0/chrome/popup.css` | 13603 | `a4203ccd5832` | Web UI (html/js/css) | Read-in-full | 256 |
| `RUST/installer/extension/2.6.0/chrome/popup.html` | 6044 | `214efa55bbd8` | Web UI (html/js/css) | Read-in-full | 100 |
| `RUST/installer/extension/2.6.0/chrome/a72_overlay.js` | 12100 | `7b6bd2919c19` | Web UI (html/js/css) | Read-in-full | 286 |
| `RUST/installer/extension/2.6.0/chrome/a72_overlay.css` | 1041 | `d458376c11ce` | Web UI (html/js/css) | Read-in-full | 37 |
| `RUST/installer/extension/2.6.0/chrome/icons/icon48.png` | 790 | `8d292191b493` | Images/icons | Viewed | 48x48 |
| `RUST/installer/extension/2.6.0/chrome/icons/icon128.png` | 1567 | `3efc97e9d40c` | Images/icons | Viewed | 128x128 |
| `RUST/installer/extension/2.6.0/chrome/icons/icon32.png` | 675 | `40c38a73eb44` | Images/icons | Viewed | 32x32 |
| `RUST/installer/extension/2.6.0/chrome/icons/icon16.png` | 398 | `b55c05437499` | Images/icons | Viewed | 16x16 |
| `RUST/installer/extension/2.6.0/chrome/manifest.json` | 1554 | `7897c0fb4f5d` | JSON/config-data | Read-in-full | 47 |
| `RUST/installer/extension/2.6.0/chrome/background.js` | 25078 | `3a913f617bae` | Web UI (html/js/css) | Read-in-full | 537 |
| `RUST/installer/extension/2.6.0/README.md` | 2095 | `f2b7f0dd3632` | Docs (md/txt) | Read-in-full | 6 |
| `RUST/installer/extension/2.6.0/firefox/content.css` | 1200 | `a1e71e4214c2` | Web UI (html/js/css) | Read-in-full | 33 |
| `RUST/installer/extension/2.6.0/firefox/content.js` | 31003 | `ff0fdf6ced4e` | Web UI (html/js/css) | Read-in-full | 719 |
| `RUST/installer/extension/2.6.0/firefox/popup.js` | 24991 | `fbde97136771` | Web UI (html/js/css) | Read-in-full | 524 |
| `RUST/installer/extension/2.6.0/firefox/popup.css` | 13603 | `a4203ccd5832` | Web UI (html/js/css) | Read-in-full | 256 |
| `RUST/installer/extension/2.6.0/firefox/popup.html` | 6044 | `214efa55bbd8` | Web UI (html/js/css) | Read-in-full | 100 |
| `RUST/installer/extension/2.6.0/firefox/a72_overlay.js` | 12100 | `7b6bd2919c19` | Web UI (html/js/css) | Read-in-full | 286 |
| `RUST/installer/extension/2.6.0/firefox/a72_overlay.css` | 1041 | `d458376c11ce` | Web UI (html/js/css) | Read-in-full | 37 |
| `RUST/installer/extension/2.6.0/firefox/icons/icon48.png` | 790 | `8d292191b493` | Images/icons | Viewed | 48x48 |
| `RUST/installer/extension/2.6.0/firefox/icons/icon128.png` | 1567 | `3efc97e9d40c` | Images/icons | Viewed | 128x128 |
| `RUST/installer/extension/2.6.0/firefox/icons/icon32.png` | 675 | `40c38a73eb44` | Images/icons | Viewed | 32x32 |
| `RUST/installer/extension/2.6.0/firefox/icons/icon16.png` | 398 | `b55c05437499` | Images/icons | Viewed | 16x16 |
| `RUST/installer/extension/2.6.0/firefox/manifest.json` | 1244 | `efcbfe9b23f5` | JSON/config-data | Read-in-full | 49 |
| `RUST/installer/extension/2.6.0/firefox/background.js` | 25078 | `3a913f617bae` | Web UI (html/js/css) | Read-in-full | 537 |
| `RUST/installer/BUILD-ON-WINDOWS.ps1` | 24534 | `e9b72c7e89ea` | Scripts/installer | Read-in-full | 348 |
| `RUST/installer/BUILD-ON-WINDOWS.md` | 8286 | `ec40157089b7` | Docs (md/txt) | Read-in-full | 126 |
| `RUST/installer/license/LICENSE` | 11358 | `c6596eb7be85` | Other | Read-in-full | 203 |
| `RUST/installer/AFRAIM72-Setup.iss` | 10751 | `58540198aeb2` | Scripts/installer | Read-in-full | 143 |
| `RUST/DIFFERENCES.md` | 13488 | `4c0c85f866a7` | Docs (md/txt) | Read-in-full | 170 |
| `RUST/KNOWN_BUGS.md` | 843 | `4be92c83fa67` | Docs (md/txt) | Read-in-full | 14 |
| `RUST/Cargo.lock` | 104071 | `97c21e7114c0` | Build config | Read-in-full | 4233 |
| `RUST/README.md` | 782 | `f2131131f6c3` | Docs (md/txt) | Read-in-full | 9 |
| `RUST/Cargo.toml` | 837 | `71788b9f57fe` | Build config | Read-in-full | 43 |
| `RUST/tools/gen_strings.py` | 625 | `a57047fdb874` | Scripts/installer | Read-in-full | 14 |
| `RUST/crates/afraim72-cli/src/main.rs` | 19929 | `59a7a2c103be` | Rust code | Read-in-full | 424 |
| `RUST/crates/afraim72-cli/Cargo.toml` | 263 | `fcb3090e9bb5` | Build config | Read-in-full | 15 |
| `RUST/crates/afraim72-webui/src/main.rs` | 38434 | `4a4fbb365341` | Rust code | Read-in-full | 839 |
| `RUST/crates/afraim72-webui/Cargo.toml` | 300 | `9fb877321d06` | Build config | Read-in-full | 16 |
| `RUST/crates/afraim72-ui/src/main.rs` | 1493 | `cd1265690c30` | Rust code | Read-in-full | 37 |
| `RUST/crates/afraim72-ui/Cargo.toml` | 508 | `38b904ea1368` | Build config | Read-in-full | 24 |
| `RUST/crates/tools/lt_loopback_multifile.py` | 9569 | `1ad1ce84e9ab` | Scripts/installer | Read-in-full | 216 |
| `RUST/crates/afraim72-core/examples/ih_probe.rs` | 2642 | `87bbc14a58e2` | Rust code | Read-in-full | 48 |
| `RUST/crates/afraim72-core/examples/live_r4.rs` | 6739 | `04598c5fbaa6` | Rust code | Read-in-full | 153 |
| `RUST/crates/afraim72-core/examples/hs_probe.rs` | 1195 | `f9d113547d56` | Rust code | Read-in-full | 30 |
| `RUST/crates/afraim72-core/examples/leech_r4.rs` | 1819 | `566b06d9d86e` | Rust code | Read-in-full | 40 |
| `RUST/crates/afraim72-core/src/assemble.rs` | 2771 | `3cfce7e4c5fb` | Rust code | Read-in-full | 76 |
| `RUST/crates/afraim72-core/src/watched.rs` | 61272 | `f79e0f9c3785` | Rust code | Read-in-full | 1309 |
| `RUST/crates/afraim72-core/src/host_limits.rs` | 32444 | `eae49f9f53d5` | Rust code | Read-in-full | 719 |
| `RUST/crates/afraim72-core/src/launch_host.rs` | 20594 | `826e54c69b12` | Rust code | Read-in-full | 432 |
| `RUST/crates/afraim72-core/src/native_launch_host.rs` | 12736 | `a003be14b2c2` | Rust code | Read-in-full | 296 |
| `RUST/crates/afraim72-core/src/torrent_pex.rs` | 31047 | `c847308612c0` | Rust code | Read-in-full | 665 |
| `RUST/crates/afraim72-core/src/integrity.rs` | 4072 | `f37e2477f720` | Rust code | Read-in-full | 123 |
| `RUST/crates/afraim72-core/src/torrent_manager.rs` | 129237 | `e42f4cfce929` | Rust code | Read-in-full | 2809 |
| `RUST/crates/afraim72-core/src/store.rs` | 31060 | `8c7c74012b1c` | Rust code | Read-in-full | 716 |
| `RUST/crates/afraim72-core/src/mcp_server.rs` | 20501 | `52fed10b5e93` | Rust code | Read-in-full | 510 |
| `RUST/crates/afraim72-core/src/process_runner.rs` | 10619 | `4c1a104b3195` | Rust code | Read-in-full | 260 |
| `RUST/crates/afraim72-core/src/yt_dlp.rs` | 20615 | `761485a64aa4` | Rust code | Read-in-full | 483 |
| `RUST/crates/afraim72-core/src/credential_resolver.rs` | 24958 | `1038d3767416` | Rust code | Read-in-full | 530 |
| `RUST/crates/afraim72-core/src/test_http.rs` | 6562 | `82b6a245213e` | Rust code | Read-in-full | 146 |
| `RUST/crates/afraim72-core/src/engine_post_steps.rs` | 3298 | `accca6af61b3` | Rust code | Read-in-full | 93 |
| `RUST/crates/afraim72-core/src/digest.rs` | 8381 | `35b6ea83ae96` | Rust code | Read-in-full | 237 |
| `RUST/crates/afraim72-core/src/engine_probe.rs` | 11681 | `dea26cca86ab` | Rust code | Read-in-full | 302 |
| `RUST/crates/afraim72-core/src/power_guard.rs` | 1507 | `32b29f1f9a7b` | Rust code | Read-in-full | 57 |
| `RUST/crates/afraim72-core/src/settings.rs` | 28658 | `fca8e1b961f6` | Rust code | Read-in-full | 690 |
| `RUST/crates/afraim72-core/src/cli.rs` | 17739 | `05b70294e557` | Rust code | Read-in-full | 423 |
| `RUST/crates/afraim72-core/src/crash_reports.rs` | 1867 | `2cfd713e2567` | Rust code | Read-in-full | 63 |
| `RUST/crates/afraim72-core/src/torrent_limits.rs` | 14204 | `a5c7921e811c` | Rust code | Read-in-full | 361 |
| `RUST/crates/afraim72-core/src/seed_policy.rs` | 18725 | `75fddc0e6fe7` | Rust code | Read-in-full | 443 |
| `RUST/crates/afraim72-core/src/secret_store.rs` | 48533 | `96b80be4a7a4` | Rust code | Read-in-full | 986 |
| `RUST/crates/afraim72-core/src/strings.rs` | 2648 | `69ebcf67e1a9` | Rust code | Read-in-full | 73 |
| `RUST/crates/afraim72-core/src/rss.rs` | 11982 | `66767c02017f` | Rust code | Read-in-full | 314 |
| `RUST/crates/afraim72-core/src/ftp_client.rs` | 43969 | `21312deb7fb2` | Rust code | Read-in-full | 1046 |
| `RUST/crates/afraim72-core/src/browser_api.rs` | 223208 | `c9526d6a9c94` | Rust code | Read-in-full | 4555 |
| `RUST/crates/afraim72-core/src/trash.rs` | 26965 | `96189ac404b1` | Rust code | Read-in-full | 579 |
| `RUST/crates/afraim72-core/src/download_engine.rs` | 289698 | `e586e97f61c4` | Rust code | Read-in-full | 6061 |
| `RUST/crates/afraim72-core/src/models.rs` | 18423 | `b72ddf239fbb` | Rust code | Read-in-full | 555 |
| `RUST/crates/afraim72-core/src/torrent_dht.rs` | 83071 | `df6078269807` | Rust code | Read-in-full | 1884 |
| `RUST/crates/afraim72-core/src/disk_guard.rs` | 4272 | `58c6823c26a9` | Rust code | Read-in-full | 127 |
| `RUST/crates/afraim72-core/src/torrent_files.rs` | 44025 | `d6cafbd4ee63` | Rust code | Read-in-full | 876 |
| `RUST/crates/afraim72-core/src/post_download_pipeline.rs` | 20015 | `c36cc990a77b` | Rust code | Read-in-full | 462 |
| `RUST/crates/afraim72-core/src/structured_log.rs` | 10657 | `61e4214fd9fc` | Rust code | Read-in-full | 273 |
| `RUST/crates/afraim72-core/src/torrent_wire.rs` | 39464 | `26575a1bd765` | Rust code | Read-in-full | 889 |
| `RUST/crates/afraim72-core/src/safe_archive_extractor.rs` | 18218 | `4d436e393130` | Rust code | Read-in-full | 441 |
| `RUST/crates/afraim72-core/src/sparse_file.rs` | 1127 | `9e696bfdcd7e` | Rust code | Read-in-full | 31 |
| `RUST/crates/afraim72-core/src/download_names.rs` | 19521 | `036ccb869055` | Rust code | Read-in-full | 427 |
| `RUST/crates/afraim72-core/src/server_digest.rs` | 5337 | `f6b480918a22` | Rust code | Read-in-full | 154 |
| `RUST/crates/afraim72-core/src/torrent_udp_tracker.rs` | 29024 | `1850c401d55f` | Rust code | Read-in-full | 684 |
| `RUST/crates/afraim72-core/src/update_check.rs` | 2841 | `f59772845ebe` | Rust code | Read-in-full | 83 |
| `RUST/crates/afraim72-core/src/bridge_signing.rs` | 15621 | `74630cc83476` | Rust code | Read-in-full | 388 |
| `RUST/crates/afraim72-core/src/engine_sync.rs` | 3491 | `4c139a5e7b90` | Rust code | Read-in-full | 109 |
| `RUST/crates/afraim72-core/src/playlist_job.rs` | 68669 | `f6486e400c54` | Rust code | Read-in-full | 1317 |
| `RUST/crates/afraim72-core/src/cookie_jar.rs` | 29243 | `d4baff426aff` | Rust code | Read-in-full | 672 |
| `RUST/crates/afraim72-core/src/segment_request.rs` | 12735 | `b3de1e74f2f5` | Rust code | Read-in-full | 325 |
| `RUST/crates/afraim72-core/src/rss_rules.rs` | 63767 | `3e17cf711a5e` | Rust code | Read-in-full | 1273 |
| `RUST/crates/afraim72-core/src/language_packs.rs` | 513 | `5ab0e0e7f7ac` | Rust code | Read-in-full | 22 |
| `RUST/crates/afraim72-core/src/lib.rs` | 1600 | `a62e31772314` | Rust code | Read-in-full | 73 |
| `RUST/crates/afraim72-core/src/scheduler.rs` | 5544 | `d39fa7de6a09` | Rust code | Read-in-full | 143 |
| `RUST/crates/afraim72-core/src/ui_fit.rs` | 1482 | `b7295b586790` | Rust code | Read-in-full | 57 |
| `RUST/crates/afraim72-core/src/browser_integration.rs` | 37644 | `4dd8c1e16119` | Rust code | Read-in-full | 752 |
| `RUST/crates/afraim72-core/src/url_list.rs` | 56375 | `b5558146dfb0` | Rust code | Read-in-full | 1293 |
| `RUST/crates/afraim72-core/src/headless.rs` | 392 | `fcebb3e04e16` | Rust code | Read-in-full | 9 |
| `RUST/crates/afraim72-core/src/http_transport.rs` | 13164 | `f5cbbae777f2` | Rust code | Read-in-full | 363 |
| `RUST/crates/afraim72-core/src/hls_job.rs` | 36542 | `8367f450b926` | Rust code | Read-in-full | 776 |
| `RUST/crates/afraim72-core/src/app_log.rs` | 1706 | `431bc1449d06` | Rust code | Read-in-full | 50 |
| `RUST/crates/afraim72-core/src/safe_zip_extractor.rs` | 28342 | `7bcad6a31d50` | Rust code | Read-in-full | 679 |
| `RUST/crates/afraim72-core/src/torrent_blocklist.rs` | 18259 | `e68276ea0d20` | Rust code | Read-in-full | 444 |
| `RUST/crates/afraim72-core/src/segment_pump.rs` | 10800 | `6d42f8a0aa44` | Rust code | Read-in-full | 280 |
| `RUST/crates/afraim72-core/src/theme_palette.rs` | 1089 | `138ce8f3d64d` | Rust code | Read-in-full | 37 |
| `RUST/crates/afraim72-core/src/app_events.rs` | 3401 | `3710ae23669f` | Rust code | Read-in-full | 73 |
| `RUST/crates/afraim72-core/src/engine_pure.rs` | 5867 | `a4004574625b` | Rust code | Read-in-full | 158 |
| `RUST/crates/afraim72-core/src/torrent_meta.rs` | 39365 | `97830443261e` | Rust code | Read-in-full | 932 |
| `RUST/crates/afraim72-core/src/ef2_import.rs` | 16975 | `c2b98f9ad25c` | Rust code | Read-in-full | 441 |
| `RUST/crates/afraim72-core/src/segment_planner.rs` | 7912 | `b19c538530d5` | Rust code | Read-in-full | 212 |
| `RUST/crates/afraim72-core/Cargo.toml` | 1064 | `73f06c080285` | Build config | Read-in-full | 36 |
| `RUST/DECISIONS.md` | 8335 | `6d439fe544eb` | Docs (md/txt) | Read-in-full | 99 |
| `4-AI-KICKOFF-MESSAGE.txt` | 6814 | `99cb1b152797` | Docs (md/txt) | Read-in-full | 82 |
| `6-EXTENSIONS-GUIDE.md` | 64930 | `f1a6e0e9b3d1` | Docs (md/txt) | Read-in-full | 843 |
| `AGENT-ROSTER.md` | 7604 | `70963b2ebf7c` | Docs (md/txt) | Read-in-full | 49 |
| `TEST-MATRIX.md` | 55626 | `fc1ef094ccb0` | Docs (md/txt) | Read-in-full | 159 |
| `2-AI-REBUILD-PROMPT.txt` | 63904 | `f3da38d2dc20` | Docs (md/txt) | Read-in-full | 988 |
| `8-MASTER-BUILD-PLAN-RUST.md` | 168845 | `1d536b807d15` | Docs (md/txt) | Read-in-full | 1282 |
| `APPROVAL-RECORD-R2.md` | 50012 | `47bdf2212567` | Docs (md/txt) | Read-in-full | 244 |
| `14-EXTENSION-2.6.0/chrome/content.css` | 1200 | `a1e71e4214c2` | Web UI (html/js/css) | Read-in-full | 33 |
| `14-EXTENSION-2.6.0/chrome/content.js` | 31003 | `ff0fdf6ced4e` | Web UI (html/js/css) | Read-in-full | 719 |
| `14-EXTENSION-2.6.0/chrome/popup.js` | 24991 | `fbde97136771` | Web UI (html/js/css) | Read-in-full | 524 |
| `14-EXTENSION-2.6.0/chrome/popup.css` | 13603 | `a4203ccd5832` | Web UI (html/js/css) | Read-in-full | 256 |
| `14-EXTENSION-2.6.0/chrome/popup.html` | 6044 | `214efa55bbd8` | Web UI (html/js/css) | Read-in-full | 100 |
| `14-EXTENSION-2.6.0/chrome/a72_overlay.js` | 12100 | `7b6bd2919c19` | Web UI (html/js/css) | Read-in-full | 286 |
| `14-EXTENSION-2.6.0/chrome/a72_overlay.css` | 1041 | `d458376c11ce` | Web UI (html/js/css) | Read-in-full | 37 |
| `14-EXTENSION-2.6.0/chrome/icons/icon48.png` | 790 | `8d292191b493` | Images/icons | Viewed | 48x48 |
| `14-EXTENSION-2.6.0/chrome/icons/icon128.png` | 1567 | `3efc97e9d40c` | Images/icons | Viewed | 128x128 |
| `14-EXTENSION-2.6.0/chrome/icons/icon32.png` | 675 | `40c38a73eb44` | Images/icons | Viewed | 32x32 |
| `14-EXTENSION-2.6.0/chrome/icons/icon16.png` | 398 | `b55c05437499` | Images/icons | Viewed | 16x16 |
| `14-EXTENSION-2.6.0/chrome/manifest.json` | 1554 | `7897c0fb4f5d` | JSON/config-data | Read-in-full | 47 |
| `14-EXTENSION-2.6.0/chrome/background.js` | 25078 | `3a913f617bae` | Web UI (html/js/css) | Read-in-full | 537 |
| `14-EXTENSION-2.6.0/README.md` | 2095 | `f2b7f0dd3632` | Docs (md/txt) | Read-in-full | 6 |
| `14-EXTENSION-2.6.0/firefox/content.css` | 1200 | `a1e71e4214c2` | Web UI (html/js/css) | Read-in-full | 33 |
| `14-EXTENSION-2.6.0/firefox/content.js` | 31003 | `ff0fdf6ced4e` | Web UI (html/js/css) | Read-in-full | 719 |
| `14-EXTENSION-2.6.0/firefox/popup.js` | 24991 | `fbde97136771` | Web UI (html/js/css) | Read-in-full | 524 |
| `14-EXTENSION-2.6.0/firefox/popup.css` | 13603 | `a4203ccd5832` | Web UI (html/js/css) | Read-in-full | 256 |
| `14-EXTENSION-2.6.0/firefox/popup.html` | 6044 | `214efa55bbd8` | Web UI (html/js/css) | Read-in-full | 100 |
| `14-EXTENSION-2.6.0/firefox/a72_overlay.js` | 12100 | `7b6bd2919c19` | Web UI (html/js/css) | Read-in-full | 286 |
| `14-EXTENSION-2.6.0/firefox/a72_overlay.css` | 1041 | `d458376c11ce` | Web UI (html/js/css) | Read-in-full | 37 |
| `14-EXTENSION-2.6.0/firefox/icons/icon48.png` | 790 | `8d292191b493` | Images/icons | Viewed | 48x48 |
| `14-EXTENSION-2.6.0/firefox/icons/icon128.png` | 1567 | `3efc97e9d40c` | Images/icons | Viewed | 128x128 |
| `14-EXTENSION-2.6.0/firefox/icons/icon32.png` | 675 | `40c38a73eb44` | Images/icons | Viewed | 32x32 |
| `14-EXTENSION-2.6.0/firefox/icons/icon16.png` | 398 | `b55c05437499` | Images/icons | Viewed | 16x16 |
| `14-EXTENSION-2.6.0/firefox/manifest.json` | 1244 | `efcbfe9b23f5` | JSON/config-data | Read-in-full | 49 |
| `14-EXTENSION-2.6.0/firefox/background.js` | 25078 | `3a913f617bae` | Web UI (html/js/css) | Read-in-full | 537 |
| `important do.txt` | 161443 | `4a195c454d88` | Docs (md/txt) | Read-in-full | 1393 |
| `BUILD-ON-WINDOWS.ps1` | 24534 | `e9b72c7e89ea` | Scripts/installer | Read-in-full | 348 |
| `_extract_docs.py` | 2603 | `934e3d21823b` | Scripts/installer | Read-in-full | 73 |
| `Research/R9/R9-P1-candidates.json` | 18651 | `d5f62abc7ec8` | JSON/config-data | Read-in-full | 421 |
| `Research/R9/R9-P2-candidates.json` | 29201 | `ab87d47ea551` | JSON/config-data | Read-in-full | 553 |
| `Research/R9/R9-P5-REVIEW.md` | 19791 | `0bb030084a40` | Docs (md/txt) | Read-in-full | 102 |
| `Research/R9/R9-P1-qbittorrent.md` | 51698 | `1cc69f2d961c` | Docs (md/txt) | Read-in-full | 263 |
| `Research/R9/R9-P3-ezoo-ghost-prism.md` | 47411 | `54b14dcaa817` | Docs (md/txt) | Read-in-full | 293 |
| `Research/R9/R9-DECISIONS.json` | 31602 | `b8aa34348ae8` | JSON/config-data | Read-in-full | 890 |
| `Research/R9/R9-P3-candidates.json` | 11447 | `ca183f41f73f` | JSON/config-data | Read-in-full | 223 |
| `Research/R9/build_r9_decisions.py` | 25943 | `a91c32a01d36` | Scripts/installer | Read-in-full | 340 |
| `Research/R9/R9-P2-misterdm.md` | 63904 | `a99a145d50e8` | Docs (md/txt) | Read-in-full | 246 |
| `Research/R9/R9-CONSOLIDATED.md` | 41559 | `9d097d74f9da` | Docs (md/txt) | Read-in-full | 335 |
| `Research/DOWNLOAD-MANAGER-MASTER-HANDOFF.md` | 158339 | `674db1ca4abf` | Docs (md/txt) | Read-in-full | 1402 |
| `Research/research-notes.md` | 43623 | `81904e365056` | Docs (md/txt) | Read-in-full | 351 |
| `_extract_AFRAIM72-Animations-Catalog.docx.txt` | 26924 | `fedda50d30a7` | Docs (md/txt) | Read-in-full | 564 |
| `COMPARISON-FOR-OWNER.md` | 38880 | `cb5cfd0de3e7` | Docs (md/txt) | Read-in-full | 199 |
| `_extract_visual-guide.txt` | 29405 | `3a2512f7aba6` | Docs (md/txt) | Read-in-full | 564 |
| `WAKE-LIVE-R3.md` | 14681 | `9d9965beda81` | Docs (md/txt) | Read-in-full | 94 |
| `INSPECTION-LEDGER.md` | 98426 | `5bf1178dd0ef` | Docs (md/txt) | Read-in-full | 956 |
| `AFRAIM72-ALL-IN-ONE-V2/PROGRESS_LOG.md` | 65860 | `3ba56b1df232` | Docs (md/txt) | Read-in-full | 279 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-Unified-Project-and-Instructions.md` | 15434 | `77306583fd88` | Docs (md/txt) | Read-in-full | 100 |
| `AFRAIM72-ALL-IN-ONE-V2/5-LIVE-PROTOTYPE-AFRAIM72-UI.html` | 271555 | `3b5b04974e87` | Web UI (html/js/css) | Read-in-full | 3737 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-V2.10-ROUND-REPORT.md` | 11701 | `5361df0c0de5` | Docs (md/txt) | Read-in-full | 51 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/afraim72-logo.svg` | 1225 | `0045e72696e1` | Images/icons | Read-in-full | 27 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/11-blink.gif` | 57980 | `a913157bcbb1` | Images/icons | Viewed | 4128x16654 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/10-toast-in.png` | 8618 | `8e805f4b8d9b` | Images/icons | Viewed | 284x92 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/21-minimon-graph.gif` | 21336 | `7870f934657a` | Images/icons | Identified-only | - |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/05-fade-up.gif` | 87351 | `f3ae2890fd79` | Images/icons | Viewed | 39757x7297 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/02-arrow-bob.png` | 2714 | `c752ff88b118` | Images/icons | Viewed | 52x54 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/16-step-pulse.gif` | 21792 | `a9c274dd4419` | Images/icons | Viewed | 33043x8137 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/18-eq-live.gif` | 52530 | `96def39d71af` | Images/icons | Viewed | 31103x5446 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/15-pill-pulse.gif` | 8316 | `0274c5951634` | Images/icons | Identified-only | - |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/13-twinkle.gif` | 1803415 | `dc6ac003f1ed` | Images/icons | Viewed | 36402x18467 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/03-dot-pulse.png` | 5351 | `56b2013bb0ab` | Images/icons | Viewed | 274x58 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/12-tile-float.png` | 19840 | `ce0197c2b2bd` | Images/icons | Viewed | 184x186 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/01-win-in.png` | 661834 | `cee7dcfd87e3` | Images/icons | Viewed | 2796x1884 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/19-ring-live.png` | 12117 | `14bf3aba1eaf` | Images/icons | Viewed | 276x278 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/06-seg-slide.gif` | 28509 | `73fefbeb696b` | Images/icons | Identified-only | - |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/08-spin.png` | 16364 | `466320db2477` | Images/icons | Viewed | 1116x84 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/07-dlg-pop.gif` | 792450 | `d6b92a939e17` | Images/icons | Viewed | 39619x11132 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/04-bar-in.gif` | 90110 | `c979e7750f43` | Images/icons | Viewed | 49299x37853 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/12-tile-float.gif` | 184049 | `bbcf64a93373` | Images/icons | Viewed | 49153x0 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/08-spin.gif` | 4238 | `797d9cb2a31c` | Images/icons | Identified-only | - |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/17-hl-pulse.png` | 37386 | `94d1bae53125` | Images/icons | Viewed | 586x560 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/11-blink.png` | 119870 | `daa8ba53bd15` | Images/icons | Viewed | 1596x470 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/21-minimon-graph.png` | 5422 | `4a75b2068e75` | Images/icons | Viewed | 516x90 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/20-pdline-live.png` | 18926 | `0760ef1345bb` | Images/icons | Viewed | 1204x34 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/05-fade-up.png` | 115456 | `d4d601b9058c` | Images/icons | Viewed | 1700x542 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/14-card-float.gif` | 275033 | `db1bd514bff2` | Images/icons | Viewed | 61437x732 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/09-ctx-in.png` | 36189 | `b326e5b703da` | Images/icons | Viewed | 506x820 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/17-hl-pulse.gif` | 87580 | `daf364c8251f` | Images/icons | Viewed | 57357x3571 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/03-dot-pulse.gif` | 42925 | `b65fdd8ae4b2` | Images/icons | Identified-only | - |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/02-arrow-bob.gif` | 1918 | `6fbe422e56f6` | Images/icons | Identified-only | - |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/04-bar-in.png` | 40615 | `e002856ebcf5` | Images/icons | Viewed | 944x102 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/20-pdline-live.gif` | 7375 | `e417b57aaa71` | Images/icons | Identified-only | - |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/10-toast-in.gif` | 19966 | `7283cd9434a6` | Images/icons | Viewed | 24070x51152 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/15-pill-pulse.png` | 4247 | `1e8d6337cb86` | Images/icons | Viewed | 100x72 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/13-twinkle.png` | 351921 | `1e36ca16c3d0` | Images/icons | Viewed | 1340x1084 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/18-eq-live.png` | 48306 | `530eb71fdcd1` | Images/icons | Viewed | 1060x132 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/01-win-in.gif` | 1282464 | `4f2b85d3451e` | Images/icons | Viewed | 6139x64744 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/06-seg-slide.png` | 3205 | `5b43184fdfd6` | Images/icons | Viewed | 1152x34 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/07-dlg-pop.png` | 231967 | `372fdcadd4d7` | Images/icons | Viewed | 1560x1476 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/16-step-pulse.png` | 5639 | `99f034dc5437` | Images/icons | Viewed | 278x56 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/09-ctx-in.gif` | 24753 | `1eed92d55d1b` | Images/icons | Viewed | 47139x36218 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/19-ring-live.gif` | 9927 | `c09e23c23df2` | Images/icons | Viewed | 61183x42500 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/animations/14-card-float.png` | 29494 | `fd7b6f7654e7` | Images/icons | Viewed | 684x290 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/afraim72-logo-lockup-white.svg` | 1217 | `80581935504d` | Images/icons | Read-in-full | 24 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/assets/afraim72-logo-lockup.svg` | 1178 | `a17f47c27fb4` | Images/icons | Read-in-full | 24 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/03-ANIMATIONS.md` | 26723 | `e35d493936fb` | Docs (md/txt) | Read-in-full | 425 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/26-torrent-add-states.png` | 590849 | `642c4949289c` | Images/icons | Viewed | 2268x1400 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/04-video.png` | 436254 | `280515459da1` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/18-about.png` | 346601 | `828f8d0ed0eb` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/09-set-downloads.png` | 304547 | `6ecb125568c2` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/13-set-language.png` | 299278 | `efda75eeb38c` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/08-set-connection.png` | 291862 | `8ca3cd9dafe0` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/07-set-general.png` | 292590 | `d9ea1d7a1396` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/26-torrent-add.png` | 569363 | `0e76f6f464a7` | Images/icons | Viewed | 2268x1400 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/02-addurl.png` | 337997 | `859af886a5f7` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/20-cli.png` | 345987 | `1a861fb2ec55` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/17-changed.png` | 328478 | `5b90b98e1374` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/01-dashboard.png` | 295172 | `62d5e9b03cb2` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/19-minimon.png` | 309811 | `ee3dc33d7312` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/16-nospace.png` | 330746 | `63b05e358b81` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/24-videoinfo.png` | 329099 | `cd71f01ebc20` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/11-set-queues.png` | 296238 | `5a1d4731090b` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/06-scheduler.png` | 310921 | `6cf0fd14bb1b` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/03-torrent.png` | 341227 | `2c4c14d761bb` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/12-set-browser.png` | 309743 | `d36da572a875` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/25-browser-ctx.png` | 412519 | `3a736d70a52a` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/22-ctxmenu.png` | 324038 | `84fb28cc7cf1` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/14-set-appearance.png` | 317387 | `87f94fc9e9a9` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/23-empty.png` | 296765 | `b08863f841fe` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/21-browser-scene.png` | 418509 | `85f55ace6d7f` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/15-set-security.png` | 294284 | `421f43233f1e` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/10-set-categories.png` | 293916 | `2faa568b9d50` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/shots/05-progress.png` | 323126 | `6f2795ecca1f` | Images/icons | Viewed | 1680x1000 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/02-DESIGN-TOKENS.md` | 7020 | `65351fcbe482` | Docs (md/txt) | Read-in-full | 109 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/00-READ-ME-FIRST.md` | 6921 | `8fffd37879d4` | Docs (md/txt) | Read-in-full | 77 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/01-MASTER-PROMPT.md` | 22701 | `b435be47e304` | Docs (md/txt) | Read-in-full | 153 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/src/p2_dialogs.html` | 53815 | `06109794e4e3` | Web UI (html/js/css) | Read-in-full | 731 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/src/styles-ui.css` | 29167 | `5aa311b4ddcb` | Web UI (html/js/css) | Read-in-full | 366 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/src/styles-core.css` | 20765 | `7867b4d98098` | Web UI (html/js/css) | Read-in-full | 295 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/src/p3_panels.html` | 57387 | `add77a83fb99` | Web UI (html/js/css) | Read-in-full | 584 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/src/styles-screens.css` | 28140 | `d49e01e8fa5b` | Web UI (html/js/css) | Read-in-full | 343 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/src/app.js` | 61177 | `1e948229358f` | Web UI (html/js/css) | Read-in-full | 1125 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/src/p1_shell.html` | 21382 | `b76bdb408231` | Web UI (html/js/css) | Read-in-full | 284 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/src/app-bridge.js` | 55078 | `056386467212` | Web UI (html/js/css) | Read-in-full | 1019 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-AI-Build-Kit/prototype/AFRAIM72-UI.html` | 271854 | `ea66260212da` | Web UI (html/js/css) | Read-in-full | 3739 |
| `AFRAIM72-ALL-IN-ONE-V2/Docs/AFRAIM72-Animations-Catalog.docx` | 10993580 | `8be1828c20ef` | Other | Identified-only | - |
| `AFRAIM72-ALL-IN-ONE-V2/Docs/AFRAIM72-Animations-Catalog.pdf` | 4314782 | `519e6904746b` | Other | Opened | 31 pages-markers |
| `AFRAIM72-ALL-IN-ONE-V2/Docs/README.md` | 3764 | `f671c37ee067` | Docs (md/txt) | Read-in-full | 23 |
| `AFRAIM72-ALL-IN-ONE-V2/Docs/AFRAIM72-Visual-Guide.pdf` | 5387740 | `187fbdeda845` | Other | Opened | 33 pages-markers |
| `AFRAIM72-ALL-IN-ONE-V2/evidence/screenshots/webui-wired-dashboard-rtl.png` | 235088 | `56238eda6d8a` | Images/icons | Viewed | 1280x800 |
| `AFRAIM72-ALL-IN-ONE-V2/evidence/screenshots/webui-dark-dashboard-after-complete.png` | 296769 | `48dd48402f41` | Images/icons | Viewed | 1280x800 |
| `AFRAIM72-ALL-IN-ONE-V2/evidence/screenshots/webui-dark-dashboard-during-download.png` | 296536 | `1492e64dfdfe` | Images/icons | Viewed | 1280x800 |
| `AFRAIM72-ALL-IN-ONE-V2/evidence/screenshots/webui-wired-dashboard-dark.png` | 265813 | `586e46f143e7` | Images/icons | Viewed | 1280x800 |
| `AFRAIM72-ALL-IN-ONE-V2/evidence/screenshots/webui-wired-dashboard-light.png` | 265595 | `9b01c9055910` | Images/icons | Viewed | 1280x800 |
| `AFRAIM72-ALL-IN-ONE-V2/evidence/screenshots/webui-dashboard-dark.png` | 296885 | `5e8eda509671` | Images/icons | Viewed | 1280x800 |
| `AFRAIM72-ALL-IN-ONE-V2/installer-artifacts/cache-qa/gen_assets.py` | 3444 | `2df887577352` | Scripts/installer | Read-in-full | 90 |
| `AFRAIM72-ALL-IN-ONE-V2/installer-artifacts/AFRAIM72-portable-v2.11-win64.zip` | 3080841 | `1bb2ee199ece` | Binaries/archives | Identified-only | - |
| `AFRAIM72-ALL-IN-ONE-V2/installer-artifacts/SHA256SUMS` | 2821 | `cd1524fd9e9d` | Other | Read-in-full | 25 |
| `AFRAIM72-ALL-IN-ONE-V2/_extract_anim-catalog.txt` | 28585 | `483dda06dbad` | Docs (md/txt) | Read-in-full | 952 |
| `AFRAIM72-ALL-IN-ONE-V2/SUGGESTIONS-FOR-OWNER.md` | 5062 | `23ffb0032a3c` | Docs (md/txt) | Read-in-full | 25 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-COMPARISON-DETAILED.md` | 57488 | `c6c522e78ef9` | Docs (md/txt) | Read-in-full | 291 |
| `AFRAIM72-ALL-IN-ONE-V2/REQUIREMENTS_CHECKLIST.md` | 10937 | `a49d9b88aece` | Docs (md/txt) | Read-in-full | 70 |
| `AFRAIM72-ALL-IN-ONE-V2/3-AI-EXECUTE-PROMPT.txt` | 6274 | `b3ff956d07c9` | Docs (md/txt) | Read-in-full | 81 |
| `AFRAIM72-ALL-IN-ONE-V2/0-START-HERE-V2.md` | 14960 | `872606cc3ad7` | Docs (md/txt) | Read-in-full | 177 |
| `AFRAIM72-ALL-IN-ONE-V2/1-START-HERE.md` | 6153 | `a4e6e419a899` | Docs (md/txt) | Read-in-full | 79 |
| `AFRAIM72-ALL-IN-ONE-V2/9-GUI-UI-REVIEW.md` | 19799 | `56906a4ce392` | Docs (md/txt) | Read-in-full | 190 |
| `AFRAIM72-ALL-IN-ONE-V2/AFRAIM72-ALL-IN-ONE-V2-RUST.md` | 118731 | `a88bda9092b0` | Docs (md/txt) | Read-in-full | 1057 |
| `AFRAIM72-ALL-IN-ONE-V2/7-V2-DELTA-SHEET.md` | 43922 | `a0bcb27d82a6` | Docs (md/txt) | Read-in-full | 471 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/MAPPING.md` | 3296 | `16cc99d005fb` | Docs (md/txt) | Read-in-full | 39 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/PORTING_STATUS.md` | 15161 | `332c87d860ab` | Docs (md/txt) | Read-in-full | 227 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/.afraim72-data/settings.json` | 2873 | `33abb3ff44c5` | JSON/config-data | Read-in-full | 150 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/.afraim72-data/downloads.json` | 909 | `40424939f0cd` | JSON/config-data | Read-in-full | 40 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/portable/AFRAIM72-portable-v2.11-win64/afraim72-cli.exe` | 3877080 | `88494f1ae0ce` | Binaries/archives | Identified-only | - |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/portable/AFRAIM72-portable-v2.11-win64/README-FIRST.txt` | 4429 | `419b3e07e5a7` | Docs (md/txt) | Read-in-full | 64 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/portable/AFRAIM72-portable-v2.11-win64/afraim72-webui.exe` | 4372624 | `d7608d6043cf` | Binaries/archives | Identified-only | - |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/portable/AFRAIM72-portable-v2.11-win64/web/bridge-real.js` | 101063 | `44a7b9513766` | Web UI (html/js/css) | Read-in-full | 1742 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/portable/AFRAIM72-portable-v2.11-win64/web/index.html` | 272443 | `ed47442d3b30` | Web UI (html/js/css) | Read-in-full | 3746 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/portable/AFRAIM72-portable-v2.11-win64/LICENSE` | 11358 | `c6596eb7be85` | Other | Read-in-full | 203 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/assets/sidebar.png` | 9467 | `80e587dc1d42` | Images/icons | Viewed | 246x500 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/assets/afraim72.ico` | 18759 | `08f0d962c209` | Images/icons | Viewed | 16x16 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/assets/sidebar-small.png` | 739 | `bf2c97be2bac` | Images/icons | Viewed | 55x58 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/bin/README-first.txt` | 2440 | `8db682495447` | Docs (md/txt) | Read-in-full | 37 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/bin/web/bridge-real.js` | 101063 | `44a7b9513766` | Web UI (html/js/css) | Read-in-full | 1742 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/bin/web/index.html` | 272443 | `ed47442d3b30` | Web UI (html/js/css) | Read-in-full | 3746 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/BUILD-ON-WINDOWS.ps1` | 7234 | `024d7b4de4df` | Scripts/installer | Read-in-full | 119 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/BUILD-ON-WINDOWS.md` | 8286 | `ec40157089b7` | Docs (md/txt) | Read-in-full | 126 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/license/LICENSE` | 11358 | `c6596eb7be85` | Other | Read-in-full | 203 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/installer/AFRAIM72-Setup.iss` | 10751 | `58540198aeb2` | Scripts/installer | Read-in-full | 143 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/DIFFERENCES.md` | 13488 | `4c0c85f866a7` | Docs (md/txt) | Read-in-full | 170 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/KNOWN_BUGS.md` | 843 | `4be92c83fa67` | Docs (md/txt) | Read-in-full | 14 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/Cargo.lock` | 104062 | `38c9202d03ef` | Build config | Read-in-full | 4232 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/README.md` | 782 | `f2131131f6c3` | Docs (md/txt) | Read-in-full | 9 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/Cargo.toml` | 826 | `d795c26e62ab` | Build config | Read-in-full | 43 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/tools/gen_strings.py` | 625 | `a57047fdb874` | Scripts/installer | Read-in-full | 14 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-cli/src/main.rs` | 1989 | `3f12c5f30c63` | Rust code | Read-in-full | 43 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-cli/Cargo.toml` | 263 | `fcb3090e9bb5` | Build config | Read-in-full | 15 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-webui/src/main.rs` | 13811 | `1fb8cfa6ed42` | Rust code | Read-in-full | 312 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-webui/Cargo.toml` | 300 | `9fb877321d06` | Build config | Read-in-full | 16 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-ui/src/main.rs` | 1493 | `cd1265690c30` | Rust code | Read-in-full | 37 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-ui/Cargo.toml` | 508 | `38b904ea1368` | Build config | Read-in-full | 24 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/assemble.rs` | 2771 | `3cfce7e4c5fb` | Rust code | Read-in-full | 76 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/host_limits.rs` | 9951 | `1ab267da92c7` | Rust code | Read-in-full | 264 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/launch_host.rs` | 2676 | `72ca77caec0e` | Rust code | Read-in-full | 76 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/native_launch_host.rs` | 5457 | `c0ef1a42d1e3` | Rust code | Read-in-full | 137 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/integrity.rs` | 2349 | `c5dc137a034c` | Rust code | Read-in-full | 84 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/torrent_manager.rs` | 71525 | `7d53a58189ef` | Rust code | Read-in-full | 1692 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/store.rs` | 4629 | `d046e6d5f0ed` | Rust code | Read-in-full | 148 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/mcp_server.rs` | 20501 | `52fed10b5e93` | Rust code | Read-in-full | 510 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/process_runner.rs` | 2841 | `31e6304e9d08` | Rust code | Read-in-full | 89 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/yt_dlp.rs` | 7733 | `ad19d50e498c` | Rust code | Read-in-full | 213 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/credential_resolver.rs` | 4873 | `6f325cef2d9c` | Rust code | Read-in-full | 128 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/test_http.rs` | 5525 | `8b6d8c7e3e6a` | Rust code | Read-in-full | 132 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/engine_post_steps.rs` | 3298 | `accca6af61b3` | Rust code | Read-in-full | 93 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/engine_probe.rs` | 5281 | `fc35651452ad` | Rust code | Read-in-full | 159 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/power_guard.rs` | 1507 | `32b29f1f9a7b` | Rust code | Read-in-full | 57 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/settings.rs` | 12261 | `3bacc4cd6c6d` | Rust code | Read-in-full | 331 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/cli.rs` | 6682 | `9b5f59e36a6f` | Rust code | Read-in-full | 184 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/crash_reports.rs` | 1867 | `2cfd713e2567` | Rust code | Read-in-full | 63 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/torrent_limits.rs` | 14204 | `a5c7921e811c` | Rust code | Read-in-full | 361 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/seed_policy.rs` | 18725 | `75fddc0e6fe7` | Rust code | Read-in-full | 443 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/secret_store.rs` | 4867 | `d66b987d0b53` | Rust code | Read-in-full | 144 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/strings.rs` | 2648 | `69ebcf67e1a9` | Rust code | Read-in-full | 73 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/rss.rs` | 11982 | `66767c02017f` | Rust code | Read-in-full | 314 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/ftp_client.rs` | 37727 | `bbb2ce9c0b31` | Rust code | Read-in-full | 915 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/browser_api.rs` | 80633 | `f7b67bd4de07` | Rust code | Read-in-full | 1684 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/download_engine.rs` | 54056 | `63b2ca70f6f4` | Rust code | Read-in-full | 1249 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/models.rs` | 12389 | `3439df625f43` | Rust code | Read-in-full | 420 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/torrent_dht.rs` | 43032 | `7ad648481042` | Rust code | Read-in-full | 1042 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/post_download_pipeline.rs` | 5832 | `8287d7ce9edc` | Rust code | Read-in-full | 151 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/torrent_wire.rs` | 20881 | `61efb27e56c8` | Rust code | Read-in-full | 527 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/safe_archive_extractor.rs` | 18218 | `4d436e393130` | Rust code | Read-in-full | 441 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/sparse_file.rs` | 1127 | `9e696bfdcd7e` | Rust code | Read-in-full | 31 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/download_names.rs` | 4426 | `a1a9209c264d` | Rust code | Read-in-full | 139 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/server_digest.rs` | 5337 | `f6b480918a22` | Rust code | Read-in-full | 154 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/update_check.rs` | 2841 | `f59772845ebe` | Rust code | Read-in-full | 83 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/engine_sync.rs` | 3491 | `4c139a5e7b90` | Rust code | Read-in-full | 109 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/playlist_job.rs` | 6171 | `7515401274e6` | Rust code | Read-in-full | 166 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/segment_request.rs` | 12735 | `b3de1e74f2f5` | Rust code | Read-in-full | 325 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/language_packs.rs` | 513 | `5ab0e0e7f7ac` | Rust code | Read-in-full | 22 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/lib.rs` | 1372 | `58926d45d4f9` | Rust code | Read-in-full | 62 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/scheduler.rs` | 5544 | `d39fa7de6a09` | Rust code | Read-in-full | 143 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/ui_fit.rs` | 1482 | `b7295b586790` | Rust code | Read-in-full | 57 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/browser_integration.rs` | 3159 | `e8264ac77591` | Rust code | Read-in-full | 81 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/url_list.rs` | 19004 | `e193c1c3f221` | Rust code | Read-in-full | 522 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/headless.rs` | 392 | `fcebb3e04e16` | Rust code | Read-in-full | 9 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/http_transport.rs` | 13164 | `f5cbbae777f2` | Rust code | Read-in-full | 363 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/hls_job.rs` | 8739 | `9741b7ca61ef` | Rust code | Read-in-full | 222 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/app_log.rs` | 1706 | `431bc1449d06` | Rust code | Read-in-full | 50 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/safe_zip_extractor.rs` | 28342 | `7bcad6a31d50` | Rust code | Read-in-full | 679 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/torrent_blocklist.rs` | 18259 | `e68276ea0d20` | Rust code | Read-in-full | 444 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/segment_pump.rs` | 9304 | `ff5359c29c19` | Rust code | Read-in-full | 251 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/theme_palette.rs` | 1089 | `138ce8f3d64d` | Rust code | Read-in-full | 37 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/app_events.rs` | 1699 | `09811071f174` | Rust code | Read-in-full | 47 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/engine_pure.rs` | 3558 | `8d0456cc0826` | Rust code | Read-in-full | 104 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/torrent_meta.rs` | 16753 | `9955bdc839d9` | Rust code | Read-in-full | 485 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/ef2_import.rs` | 16971 | `b5cef50cb859` | Rust code | Read-in-full | 441 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/src/segment_planner.rs` | 4346 | `1a0ad7d64fb2` | Rust code | Read-in-full | 123 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/crates/afraim72-core/Cargo.toml` | 714 | `28d566693e6d` | Build config | Read-in-full | 31 |
| `AFRAIM72-ALL-IN-ONE-V2/RUST/DECISIONS.md` | 8335 | `6d439fe544eb` | Docs (md/txt) | Read-in-full | 99 |
| `AFRAIM72-ALL-IN-ONE-V2/4-AI-KICKOFF-MESSAGE.txt` | 6581 | `7fc7d5dbcd00` | Docs (md/txt) | Read-in-full | 82 |
| `AFRAIM72-ALL-IN-ONE-V2/6-EXTENSIONS-GUIDE.md` | 43109 | `daaa4e74ad9f` | Docs (md/txt) | Read-in-full | 646 |
| `AFRAIM72-ALL-IN-ONE-V2/AGENT-ROSTER.md` | 17938 | `9f5c65a2db56` | Docs (md/txt) | Read-in-full | 49 |
| `AFRAIM72-ALL-IN-ONE-V2/TEST-MATRIX.md` | 22821 | `4edc092aa839` | Docs (md/txt) | Read-in-full | 49 |
| `AFRAIM72-ALL-IN-ONE-V2/2-AI-REBUILD-PROMPT.txt` | 58060 | `1e637cd526b7` | Docs (md/txt) | Read-in-full | 967 |
| `AFRAIM72-ALL-IN-ONE-V2/8-MASTER-BUILD-PLAN-RUST.md` | 118731 | `a88bda9092b0` | Docs (md/txt) | Read-in-full | 1057 |
| `AFRAIM72-ALL-IN-ONE-V2/APPROVAL-RECORD-R2.md` | 34447 | `d90ea203cb98` | Docs (md/txt) | Read-in-full | 164 |
| `AFRAIM72-ALL-IN-ONE-V2/webui-test/p2_dialogs.html` | 53815 | `06109794e4e3` | Web UI (html/js/css) | Read-in-full | 731 |
| `AFRAIM72-ALL-IN-ONE-V2/webui-test/styles-ui.css` | 29167 | `5aa311b4ddcb` | Web UI (html/js/css) | Read-in-full | 366 |
| `AFRAIM72-ALL-IN-ONE-V2/webui-test/bridge-real.js` | 101063 | `44a7b9513766` | Web UI (html/js/css) | Read-in-full | 1742 |
| `AFRAIM72-ALL-IN-ONE-V2/webui-test/styles-core.css` | 20765 | `7867b4d98098` | Web UI (html/js/css) | Read-in-full | 295 |
| `AFRAIM72-ALL-IN-ONE-V2/webui-test/p3_panels.html` | 57387 | `add77a83fb99` | Web UI (html/js/css) | Read-in-full | 584 |
| `AFRAIM72-ALL-IN-ONE-V2/webui-test/styles-screens.css` | 28140 | `d49e01e8fa5b` | Web UI (html/js/css) | Read-in-full | 343 |
| `AFRAIM72-ALL-IN-ONE-V2/webui-test/index.html` | 272443 | `ed47442d3b30` | Web UI (html/js/css) | Read-in-full | 3746 |
| `AFRAIM72-ALL-IN-ONE-V2/webui-test/app.js` | 61177 | `1e948229358f` | Web UI (html/js/css) | Read-in-full | 1125 |
| `AFRAIM72-ALL-IN-ONE-V2/webui-test/p1_shell.html` | 21382 | `b76bdb408231` | Web UI (html/js/css) | Read-in-full | 284 |
| `AFRAIM72-ALL-IN-ONE-V2/webui-test/BUTTON-AUDIT.md` | 42978 | `c1e98b3d9572` | Docs (md/txt) | Read-in-full | 434 |
| `AFRAIM72-ALL-IN-ONE-V2/important do.txt` | 90124 | `8fc28dd0e00c` | Docs (md/txt) | Read-in-full | 849 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/license-survey.md` | 5683 | `e9b60abb40bc` | Docs (md/txt) | Read-in-full | 35 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/fetched/qbittorrent-readme.md` | 2261 | `7f2daf5b9278` | Docs (md/txt) | Read-in-full | 60 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/fetched/qbittorrent-COPYING` | 1056 | `e675cd856f98` | Other | Read-in-full | 18 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/fetched/prism-readme.md` | 12369 | `5c1053b0c20c` | Docs (md/txt) | Read-in-full | 221 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/fetched/ghost-readme.md` | 20223 | `7b3fed6cecbb` | Docs (md/txt) | Read-in-full | 346 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/fetched/mdm-readme.md` | 51417 | `8efded062771` | Docs (md/txt) | Read-in-full | 613 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/fetched/ezoo-LICENSE` | 2250 | `3bbdc38dcc3e` | Other | Read-in-full | 47 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/fetched/libtorrent-COPYING` | 1524 | `f4b492afbde7` | Other | Read-in-full | 29 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/fetched/ezoo-readme.md` | 7365 | `86bc76876365` | Docs (md/txt) | Read-in-full | 120 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/fetched/mdm-site.html` | 109232 | `76677b95c263` | Web UI (html/js/css) | Read-in-full | 775 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/fetched/qbittorrent-org.html` | 7050 | `96c1d86c038c` | Web UI (html/js/css) | Read-in-full | 122 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/competitor-profiles.md` | 25378 | `6a1a01ae1504` | Docs (md/txt) | Read-in-full | 155 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/fetch-log.md` | 2665 | `079af3ec85d1` | Docs (md/txt) | Read-in-full | 27 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/COMPARISON-UPDATE.md` | 17536 | `d1a6d0597a55` | Docs (md/txt) | Read-in-full | 145 |
| `AFRAIM72-ALL-IN-ONE-V2/research-internal/clean-room-specs.md` | 26545 | `f57b2d8e00dd` | Docs (md/txt) | Read-in-full | 434 |
| `AFRAIM72-ALL-IN-ONE-V2/_extract_docs.py` | 1865 | `9ff9eb0d1c50` | Scripts/installer | Read-in-full | 63 |
| `AFRAIM72-ALL-IN-ONE-V2/Research/DOWNLOAD-MANAGER-MASTER-HANDOFF.md` | 158339 | `674db1ca4abf` | Docs (md/txt) | Read-in-full | 1402 |
| `AFRAIM72-ALL-IN-ONE-V2/Research/research-notes.md` | 43491 | `3fc9a0809b0e` | Docs (md/txt) | Read-in-full | 351 |
| `AFRAIM72-ALL-IN-ONE-V2/_extract_AFRAIM72-Animations-Catalog.docx.txt` | 26924 | `fedda50d30a7` | Docs (md/txt) | Read-in-full | 564 |
| `AFRAIM72-ALL-IN-ONE-V2/COMPARISON-FOR-OWNER.md` | 7216 | `602aee08a65b` | Docs (md/txt) | Read-in-full | 41 |
| `AFRAIM72-ALL-IN-ONE-V2/_extract_visual-guide.txt` | 29405 | `3a2512f7aba6` | Docs (md/txt) | Read-in-full | 564 |
| `AFRAIM72-ALL-IN-ONE-V2/INSPECTION-LEDGER.md` | 57070 | `cec974520eb3` | Docs (md/txt) | Read-in-full | 417 |
| `AFRAIM72-ALL-IN-ONE-V2/LICENSE` | 11358 | `cfc7749b96f6` | Other | Read-in-full | 203 |
| `AFRAIM72-ALL-IN-ONE-V2/11-COMPARISON-DETAILED.md` | 56534 | `e7b85616a5e1` | Docs (md/txt) | Read-in-full | 283 |
| `AFRAIM72-ALL-IN-ONE-V2/verification/VERIFY-LOG.txt` | 67878 | `5c0dbc2c4180` | Docs (md/txt) | Read-in-full | 1068 |
| `AFRAIM72-ALL-IN-ONE-V2/verification/verify_v2kit.py` | 41519 | `72c6a4af320f` | Scripts/installer | Read-in-full | 477 |
| `AFRAIM72-ALL-IN-ONE-V2/snapshots/new-surfaces-preview.html` | 18377 | `968256cccdee` | Web UI (html/js/css) | Read-in-full | 225 |
| `AFRAIM72-ALL-IN-ONE-V2/THIRD-PARTY.md` | 101981 | `b0464d9fd214` | Docs (md/txt) | Read-in-full | 627 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/chrome/content.css` | 1200 | `a1e71e4214c2` | Web UI (html/js/css) | Read-in-full | 33 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/chrome/content.js` | 30685 | `3e1c74c49069` | Web UI (html/js/css) | Read-in-full | 714 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/chrome/popup.js` | 21998 | `402e604b52e8` | Web UI (html/js/css) | Read-in-full | 486 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/chrome/popup.css` | 13603 | `a4203ccd5832` | Web UI (html/js/css) | Read-in-full | 256 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/chrome/popup.html` | 5779 | `2a761ce0fb23` | Web UI (html/js/css) | Read-in-full | 99 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/chrome/icons/icon48.png` | 790 | `8d292191b493` | Images/icons | Viewed | 48x48 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/chrome/icons/icon128.png` | 1567 | `3efc97e9d40c` | Images/icons | Viewed | 128x128 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/chrome/icons/icon32.png` | 675 | `40c38a73eb44` | Images/icons | Viewed | 32x32 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/chrome/icons/icon16.png` | 398 | `b55c05437499` | Images/icons | Viewed | 16x16 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/chrome/manifest.json` | 901 | `d24150d8bd05` | JSON/config-data | Read-in-full | 38 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/chrome/background.js` | 22766 | `755e263c1ca3` | Web UI (html/js/css) | Read-in-full | 489 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/README.md` | 8323 | `ee5a801a2ee9` | Docs (md/txt) | Read-in-full | 117 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/README-AR.md` | 10898 | `fe0e0bf4459e` | Docs (md/txt) | Read-in-full | 112 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/tools/gen_icons.py` | 3840 | `454019466d3f` | Scripts/installer | Read-in-full | 106 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/BRIDGE-API.md` | 5838 | `72745a75145d` | Docs (md/txt) | Read-in-full | 91 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/firefox/content.css` | 1200 | `a1e71e4214c2` | Web UI (html/js/css) | Read-in-full | 33 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/firefox/content.js` | 30685 | `3e1c74c49069` | Web UI (html/js/css) | Read-in-full | 714 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/firefox/popup.js` | 21998 | `402e604b52e8` | Web UI (html/js/css) | Read-in-full | 486 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/firefox/popup.css` | 13603 | `a4203ccd5832` | Web UI (html/js/css) | Read-in-full | 256 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/firefox/popup.html` | 5779 | `2a761ce0fb23` | Web UI (html/js/css) | Read-in-full | 99 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/firefox/icons/icon48.png` | 790 | `8d292191b493` | Images/icons | Viewed | 48x48 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/firefox/icons/icon128.png` | 1567 | `3efc97e9d40c` | Images/icons | Viewed | 128x128 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/firefox/icons/icon32.png` | 675 | `40c38a73eb44` | Images/icons | Viewed | 32x32 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/firefox/icons/icon16.png` | 398 | `b55c05437499` | Images/icons | Viewed | 16x16 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/firefox/manifest.json` | 996 | `20cce03098f8` | JSON/config-data | Read-in-full | 41 |
| `AFRAIM72-ALL-IN-ONE-V2/7-EXTENSIONS-PACKAGE/firefox/background.js` | 22766 | `755e263c1ca3` | Web UI (html/js/css) | Read-in-full | 489 |
| `LICENSE` | 11348 | `6e19276e8532` | Other | Read-in-full | 203 |
| `evidence-r3/04-webui-stdout.txt` | 160 | `dcff9466358e` | Docs (md/txt) | Read-in-full | 3 |
| `evidence-r3/take_screenshot.py` | 947 | `38b624e7a143` | Scripts/installer | Read-in-full | 24 |
| `evidence-r3/03-nativehost-raw.txt` | 1555 | `8e855227a64c` | Docs (md/txt) | Read-in-full | 32 |
| `evidence-r3/10-webui-with-item.png` | 249080 | `ce00c7f0b16b` | Images/icons | Viewed | 1440x900 |
| `evidence-r3/wake-02-invocation.txt` | 68 | `1f7a168cca7a` | Docs (md/txt) | Read-in-full | 2 |
| `evidence-r3/wake-07-shot.txt` | 74 | `307f7ba67079` | Docs (md/txt) | Read-in-full | 3 |
| `evidence-r3/nh_client.py` | 2638 | `652d20a94273` | Scripts/installer | Read-in-full | 70 |
| `evidence-r3/12-api-state.json` | 800 | `7acc2ecb8e6b` | JSON/config-data | Read-in-full | 1 |
| `evidence-r3/07-webui-8095.png` | 231130 | `707d2c42b146` | Images/icons | Viewed | 1440x900 |
| `evidence-r3/00-env.txt` | 130 | `f3dad023b1be` | Docs (md/txt) | Read-in-full | 5 |
| `evidence-r3/wake-01-closed.txt` | 174 | `70ed04963510` | Docs (md/txt) | Read-in-full | 8 |
| `evidence-r3/torrent-live-session.txt` | 23792 | `7689db275c8f` | Docs (md/txt) | Read-in-full | 113 |
| `evidence-r3/14-final-closed.txt` | 2591 | `b1c3ce3a2f81` | Docs (md/txt) | Read-in-full | 18 |
| `evidence-r3/01-closed-proof.txt` | 1172 | `279ccd1a144e` | Docs (md/txt) | Read-in-full | 34 |
| `evidence-r3/02b-cli-wake-explicit-env.txt` | 314 | `d36497475fe7` | Docs (md/txt) | Read-in-full | 7 |
| `evidence-r3/07-screenshot-log.txt` | 1410 | `4eb834a73f61` | Docs (md/txt) | Read-in-full | 94 |
| `evidence-r3/02-cli-wake-raw.txt` | 1301 | `7e898f1c65e8` | Docs (md/txt) | Read-in-full | 42 |
| `evidence-r3/wake-04-listeners.txt` | 118 | `4260363d9090` | Docs (md/txt) | Read-in-full | 3 |
| `evidence-r3/09-probe-raw.txt` | 208 | `bbed75c09b4b` | Docs (md/txt) | Read-in-full | 2 |
| `evidence-r3/08-add-live.txt` | 290 | `0bd06e157bde` | Docs (md/txt) | Read-in-full | 7 |
| `evidence-r3/09-proxy-note.txt` | 433 | `e332f4faf414` | Docs (md/txt) | Read-in-full | 6 |
| `evidence-r3/wake-03-wake-raw.txt` | 109 | `2dc0ced8fa20` | Docs (md/txt) | Read-in-full | 8 |
| `evidence-r3/07-webui-text.txt` | 1582 | `109c51ef1359` | Docs (md/txt) | Read-in-full | 116 |
| `evidence-r3/wake-08-ui-open-after-native-wake.png` | 5704 | `aa39c601a5fd` | Images/icons | Viewed | 1280x800 |
| `evidence-r3/bridge_probe.py` | 2134 | `d154f05b3d7b` | Scripts/installer | Read-in-full | 52 |
| `evidence-r3/11-served-index.html` | 272443 | `ed47442d3b30` | Web UI (html/js/css) | Read-in-full | 3746 |
| `evidence-r3/13-served-bridge-real.js` | 101063 | `44a7b9513766` | Web UI (html/js/css) | Read-in-full | 1742 |
| `evidence-r3/wake-05-bridge.txt` | 319 | `68f6f0bf5fc5` | Docs (md/txt) | Read-in-full | 11 |
| `evidence-r3/wake-06-native.txt` | 181 | `4a2be1c9f997` | Docs (md/txt) | Read-in-full | 5 |
| `evidence-r3/06-open-probes.txt` | 1883 | `c77c98444bcb` | Docs (md/txt) | Read-in-full | 41 |
| `ROUND-CYCLES-R3.md` | 23158 | `e98cee838f99` | Docs (md/txt) | Read-in-full | 84 |
| `11-COMPARISON-DETAILED.md` | 101527 | `fd361b27791b` | Docs (md/txt) | Read-in-full | 617 |
| `verification/VERIFY-LOG.txt` | 648140 | `d554d398b05f` | Docs (md/txt) | Read-in-full | 9423 |
| `verification/verify_v2kit.py` | 126215 | `112f0d254a60` | Scripts/installer | Read-in-full | 1521 |
| `snapshots/extension-ui-preview.html` | 37025 | `425237ca1a84` | Web UI (html/js/css) | Read-in-full | 439 |
| `snapshots/new-surfaces-preview.html` | 18377 | `968256cccdee` | Web UI (html/js/css) | Read-in-full | 225 |
| `THIRD-PARTY.md` | 110225 | `8de6fb85dda8` | Docs (md/txt) | Read-in-full | 700 |
| `ROUND-CYCLES-R5.md` | 11103 | `2aab91676562` | Docs (md/txt) | Read-in-full | 36 |
| `7-EXTENSIONS-PACKAGE/chrome/content.css` | 10251 | `c9a0eaf7813f` | Web UI (html/js/css) | Read-in-full | 492 |
| `7-EXTENSIONS-PACKAGE/chrome/content.js` | 22280 | `a24432b9b4ae` | Web UI (html/js/css) | Read-in-full | 520 |
| `7-EXTENSIONS-PACKAGE/chrome/popup.js` | 17669 | `14630596a31e` | Web UI (html/js/css) | Read-in-full | 389 |
| `7-EXTENSIONS-PACKAGE/chrome/popup.css` | 11724 | `e0980c01b06d` | Web UI (html/js/css) | Read-in-full | 162 |
| `7-EXTENSIONS-PACKAGE/chrome/popup.html` | 6489 | `8b947c5660a0` | Web UI (html/js/css) | Read-in-full | 130 |
| `7-EXTENSIONS-PACKAGE/chrome/icons/icon48.png` | 2932 | `aea0adace1f4` | Images/icons | Viewed | 48x48 |
| `7-EXTENSIONS-PACKAGE/chrome/icons/icon128.png` | 3942 | `c12edd435f70` | Images/icons | Viewed | 128x128 |
| `7-EXTENSIONS-PACKAGE/chrome/icons/icon32.png` | 1715 | `6a4b22e68269` | Images/icons | Viewed | 32x32 |
| `7-EXTENSIONS-PACKAGE/chrome/icons/icon16.png` | 805 | `d148a6ecf6d5` | Images/icons | Viewed | 16x16 |
| `7-EXTENSIONS-PACKAGE/chrome/manifest.json` | 1095 | `29e1f5f66d34` | JSON/config-data | Read-in-full | 47 |
| `7-EXTENSIONS-PACKAGE/chrome/background.js` | 16220 | `3325dbd3f87d` | Web UI (html/js/css) | Read-in-full | 405 |
| `7-EXTENSIONS-PACKAGE/AFRAIM72-Connector-firefox-2.4.1.zip` | 37167 | `6c5eeb8a8837` | Binaries/archives | Identified-only | - |
| `7-EXTENSIONS-PACKAGE/AFRAIM72-Connector-chrome-2.4.1.zip` | 37137 | `dc556c5f42ed` | Binaries/archives | Identified-only | - |
| `7-EXTENSIONS-PACKAGE/README.md` | 6352 | `9c2fbd70bc0a` | Docs (md/txt) | Read-in-full | 92 |
| `7-EXTENSIONS-PACKAGE/README-AR.md` | 5099 | `df65dc9603cf` | Docs (md/txt) | Read-in-full | 58 |
| `7-EXTENSIONS-PACKAGE/README-V2-NOTE.md` | 3712 | `ebaf6d0f260f` | Docs (md/txt) | Read-in-full | 36 |
| `7-EXTENSIONS-PACKAGE/BRIDGE-API.md` | 18706 | `6a291a7fff79` | Docs (md/txt) | Read-in-full | 228 |
| `7-EXTENSIONS-PACKAGE/firefox/content.css` | 10251 | `c9a0eaf7813f` | Web UI (html/js/css) | Read-in-full | 492 |
| `7-EXTENSIONS-PACKAGE/firefox/content.js` | 22280 | `a24432b9b4ae` | Web UI (html/js/css) | Read-in-full | 520 |
| `7-EXTENSIONS-PACKAGE/firefox/popup.js` | 17669 | `14630596a31e` | Web UI (html/js/css) | Read-in-full | 389 |
| `7-EXTENSIONS-PACKAGE/firefox/popup.css` | 11724 | `e0980c01b06d` | Web UI (html/js/css) | Read-in-full | 162 |
| `7-EXTENSIONS-PACKAGE/firefox/popup.html` | 6489 | `8b947c5660a0` | Web UI (html/js/css) | Read-in-full | 130 |
| `7-EXTENSIONS-PACKAGE/firefox/icons/icon48.png` | 2932 | `aea0adace1f4` | Images/icons | Viewed | 48x48 |
| `7-EXTENSIONS-PACKAGE/firefox/icons/icon128.png` | 3942 | `c12edd435f70` | Images/icons | Viewed | 128x128 |
| `7-EXTENSIONS-PACKAGE/firefox/icons/icon32.png` | 1715 | `6a4b22e68269` | Images/icons | Viewed | 32x32 |
| `7-EXTENSIONS-PACKAGE/firefox/icons/icon16.png` | 805 | `d148a6ecf6d5` | Images/icons | Viewed | 16x16 |
| `7-EXTENSIONS-PACKAGE/firefox/manifest.json` | 1198 | `cfbdad157be1` | JSON/config-data | Read-in-full | 52 |
| `7-EXTENSIONS-PACKAGE/firefox/background.js` | 16220 | `3325dbd3f87d` | Web UI (html/js/css) | Read-in-full | 405 |
| `AFRAIM72-V2.14-ROUND-REPORT.md` | 8163 | `9184d2cfe0d5` | Docs (md/txt) | Read-in-full | 37 |
| `LICENSE-WALL-R3.md` | 10706 | `4f645403c976` | Docs (md/txt) | Read-in-full | 105 |
| `MAIN-WORK-DEFINITION.md` | 4058 | `d46de991151a` | Docs (md/txt) | Read-in-full | 34 |
| `AI-EXECUTOR-PLAYBOOK.md` | 8240 | `42e6ef68148a` | Docs (md/txt) | Read-in-full | 97 |
| `10-UI-TRACEABILITY.md` | 20555 | `f4a94cbe94f4` | Docs (md/txt) | Read-in-full | 164 |
| `R3-RELEASE-NOTES.md` | 6655 | `20eed528487f` | Docs (md/txt) | Read-in-full | 28 |

> إجمالي المدخلات: 864 — الملفات 748 أعلاه + 116 مجلدًا (المجلدات تُحتسب في المجموع ولا تحمل حالة قراءة).
