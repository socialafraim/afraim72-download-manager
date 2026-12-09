# 0-START-HERE-V2 — AFRAIM72 ALL-IN-ONE v2 (RUST EDITION)

> **This package supersedes AFRAIM72-ALL-IN-ONE (v1) as the hand-off kit.**
> Basis (owner, verbatim): «البرنامج هنبنيه من الصفر كامل بالغه rust» — the product is
> built **from scratch in Rust** (crates `afraim72-core` + `afraim72-ui`).
> **Primary target: Windows 10 & 11 (x64).** Win7/8.1 is the deferred LAST item only.
> Arabic reading order: ابدأ بـ `8-MASTER-BUILD-PLAN-RUST.md` — هو الملف الشامل.
> **Revision R11 (2026-12-09):** workspace **0.1.0** (خط Rust الأصلي: الواجهة تُعاد بناؤها بـ Rust، فالإصدار بدأ من جديد) · آخر سويت خضراء مقروءة **790/0/2** على Windows كانت عند `2415a47`، وهو workspace 2.19.0 (run 48210703353) — ولا رقم منها يخصّ هذه الشجرة. السطور التالية سجل كل جولة وقتها وتركت كما هي.
> **Revision R5 (2026-12-05):** workspace **2.16.0** · الحزمة **v2.14** · السويت **707/0/2** · الجديد: تورنت متعدد الملفات · أسرار مشفرة عند الراحة a72enc:v1 · بنود المصفوفة الـ18+43-46 · إكستنشن 2.6.0 · المقارنة الكاملة 115×8 (ABDM بالكود + IDM) — انظر `ROUND-CYCLES-R5.md` و`AFRAIM72-V2.14-ROUND-REPORT.md`.
> **Revision R6 (2026-12-05):** workspace **2.17.0** · الحزمة **v2.15** · السويت **712/0/2** · الجديد: التراي الحقيقي (`Shell_NotifyIconW` + قائمة إظهار/إخفاء/خروج خلف `cfg(windows)` في serve — منقولة من أرشيف 13-RUST-LIVE-EXPERIMENT؛ الـfallback الصادق بقي على غير ويندوز) · خلاصة الفجوات متداخلة-صفر (85/7/13/3/7=115) · جدول أدوار R5 (ROLES-COVERAGE-R5) · العد المقاس 190=111+81−2 · provenance AB-DM — انظر `ROUND-CYCLES-R6.md` و`AFRAIM72-V2.15-ROUND-REPORT.md`.
> **الأروطية (أمر المالك R6-6):** **14-EXTENSION-2.6.0 هي شجرة الشحن** (manifest 2.6.0 — `14-EXTENSION-2.6.0/` في جذر الحزمة ومطابقة `RUST/installer/extension/2.6.0/`)؛ **12-EXTENSION-MV3 أرشيف تاريخي لا يُشحن** (سجل قراءته في INSPECTION-LEDGER فقط).

## What this package is

One self-contained hand-off for any executing AI: the binding visual contract
(prototype + shots + tokens + animations + src), the binding functional contract
(STAGE 10 + §13 + delta sheet), the owner's recorded decisions, the phased execution
plan, the verified Rust baseline (527 core + 4 UI tests green, parity 7/7), and the
full gui&ui review — all in one place.

## Read order (first session)

1. `8-MASTER-BUILD-PLAN-RUST.md` — the everything-file (Arabic, + EN appendix contract).
2. `0-START-HERE-V2.md` (this file) — package map + precedence.
3. `7-V2-DELTA-SHEET.md` — the v1→v2 amendment sheet (authoritative on any conflict).
4. `AFRAIM72-AI-Build-Kit/00-READ-ME-FIRST.md` → `01-MASTER-PROMPT.md` →
   `02-DESIGN-TOKENS.md` → `03-ANIMATIONS.md`.
5. `2-AI-REBUILD-PROMPT.txt` (STAGE 10 is binding) → `6-EXTENSIONS-GUIDE.md` (§0 + §13 + §14).
6. `9-GUI-UI-REVIEW.md` — the owner-requested gui&ui review + suggestions.
7. `snapshots/new-surfaces-preview.html` — open in any browser: pre-build preview of
   the three NEW surfaces for owner approval (RSS / Statistics / Torrent tab).
8. `6-EXTENSIONS-GUIDE.md` §0 + §14 — the v2 least-privilege extension contract.
9. `Research/` — competitive research base (45 feature cards, licenses, clean-room map).

## Fixed precedence on ANY conflict (never violate)

```
1) STAGE 10 + 7-V2-DELTA-SHEET.md      (owner features & numbers)
2) prototype/AFRAIM72-UI.html          (markup authority)
3) AFRAIM72-AI-Build-Kit/src/          (JS/CSS behavior — re-synced to prototype in v2)
4) shots/*.png                         (visual comparison reference)
5) docs                                (explanations)
Animation timings: 03-ANIMATIONS.md EXCLUSIVELY (02 §3 was aligned to it in v2).
Constants: 64 connections · dlg-addurl 780px · 26 data-shot values · app 1500×942.
```

## Golden laws (unchanged, binding)

- **No new design.** Replicate the kit exactly; do not resolve ambiguity by inventing.
- **Truth law:** every on-screen number is computed; untested features are labeled as
  untested; unwired RPCs return explicit errors naming the missing precondition.
- **Clean-room:** behavior specs + public standards only. Never copy competitor code,
  comments, strings, icons, names, keys, default configs (research §7 maps what is
  protected vs re-buildable).
- **Gates before every commit** (Rust tree): `RUST/tools/gate.sh` + `RUST/tools/parity.sh`,
  with raw `test result:` + raw parity line in any report.

## What changed in v2 (summary — details in 7-V2-DELTA-SHEET.md)

1. **src/ re-synced to prototype** (v1 src was a stale split: 8 dead ids, missing
   #dlg-delete / #lookGrid / language submenu / real export-import / docs link —
   all grafted; Delete-key crash removed).
2. **64-connection pass** across src + docs + the one prototype JS line (32 remnants
   purged everywhere except 5-LIVE — the declared byte-identical v1 mirror).
3. **Real bug fixes:** Settings OK fired the scheduler toast (now `settings-apply`);
   dark-theme `--accInk/--acc2` not remapped (contrast fixed + restore); `toast()`
   now escapes item names; `openRemoveDialog` null-guarded; **prefers-reduced-motion**
   block added (was missing entirely).
4. **Timing authority:** 03-ANIMATIONS.md; 02 §3 corrected; V2 notes prepended to
   2/3-AI prompts (they carried stale timings and M0→M5).
5. **Rust re-platform of binding docs:** tech-stack rows → afraim72-core/afraim72-ui
   (tao + wry), MonoTorrent → **AFRAIM72 BT engine** (first-party), yt-dlp →
   **on-demand + SHA-256 (owner policy D4)**, DPAPI ProtectedData → SecretStore.
6. **New docs:** 0-START-HERE-V2 · 7-V2-DELTA-SHEET · 8-MASTER-BUILD-PLAN-RUST ·
   9-GUI-UI-REVIEW · Research/ (handoff + notes).
7. **Untouched (byte-identical, verified):** shots (27 png / 26 data-shot values),
   assets, Docs, 5-LIVE-PROTOTYPE — prototype carries the declared edits
   (eight lines total — the full list in 7-DELTA §C9); raw verification log:
   verification/VERIFY-LOG.txt.
   (6-EXTENSIONS-GUIDE was untouched in v2.0–v2.1 and is now amended in v2.2 — item 9.)
8. **v2.1 audit round (2026-11-30):** Telegram tool deferred entirely (owner decision
   D16 — «سيبك من telegram مش مهم دلوقتي») · coverage closures in the master plan
   (Phase 1 P1 inputs + new Phase 6 + least-privilege & peer-proxy scheduling +
   Narrator/NVDA gate) · doc fixes (real src line counts in 00/01, final 54/54
   verification citation, 4-AI note timings/M0→M6) — all declared in 7-V2-DELTA §E.
9. **v2.2 round two (2026-11-30):** comparison summary inserted (8-MASTER §1.5 — the
   three moats none of the four competitors has) · Rust buildability audit inserted
   (§9.5 — 63 items: 46 high / 14 medium / 3 spikes, zero .NET/C#, HLS=AES-CBC
   correction, 6 binding spikes) · **extension review applied**: 6-EXTENSIONS-GUIDE
   upgraded to Connector 2.5 (new §0 least-privilege permission model, §2 native
   host bridge afraim72-host HKCU, §13-9 store-only updates, Edge Tier-1 — the nine
   declared amendments in its §14, resolving delta C7) · **pre-build HTML
   mini-snapshots shipped**: `snapshots/new-surfaces-preview.html` (RSS 10th tab +
   #dlg-stats + Torrent 4th tab) for owner approval before building — all declared
   in 7-V2-DELTA §F.
10. **v2.3 final round (2026-11-30):** four read-only review agents — package integrity
    8/8 · requirements matrix R1–R20 closed at 20/20 (the scripted installer fallback
    was the sole gap) · v1→v2 comparison 8/9 with one documented accounting
    reconciliation · gui&ui 6/6 + snapshot PASS + extensions 6/6 — and four declared
    fixes in 7-DELTA §G (stats-dialog label → contract 1000×648 «عرض مصغّر» · Ctrl+A
    into the §5-أ-8 keyboard contract · install.ps1/uninstall.ps1 fallback in §13 +
    EN A9 · qBittorrent no-extension note in EXT §14.1). Version 2.3; raw log:
    verification/VERIFY-LOG.txt.
11. **v2.4 owner-decision round (2026-11-30):** the owner worded the three open
    decisions — **D1 = Apache-2.0** (canonical LICENSE file now shipped in the
    package) · **D17 zoom**: 175% is the binding Tier-1 contract, 200% deferred
    until Phase 1 proves the rem strategy · **D18 provision anchors**: Cloudflare
    speed (HEAD 200 verified 2026-11-30) + Hetzner testfiles anchor · winget +
    GitHub Releases first, Microsoft Store/MSIX later · Authenticode OV first.
    Plus the full detailed comparison shipped as `11-COMPARISON-DETAILED.md` and
    the final comprehensive review as 8-MASTER §12. Declared in 7-V2-DELTA §H.
12. **v2.5 round seven (2026-11-30, owner word «execute (5)»):** the three pillars
    executed: external re-verification of 27 competitor claims (25 SUPPORTED ·
    2 PARTIAL · zero contradictions — 11-COMPARISON §1) · new 8-MASTER §9.6
    torrent-construction dossier (how the BT engine is built, D6 librqbit fallback,
    D4 yt-dlp/FFmpeg on-demand + SHA-256) · §9.5-أ FTP/FTPS + alt-speed rows added ·
    six new gui&ui items (8-MASTER §10 + 9-GUI (و)). Declared in 7-V2-DELTA §I.
13. **v2.6 external-audit round (2026-11-30, owner audit file M1–M6):** all six
    blockers fixed — (M1) the 2-AI manifest rewritten to the real package
    (112 files / 123 entries, folder `AFRAIM72-ALL-IN-ONE-V2`, sizes column
    struck, STOP-and-ask on counts replaced by "the disk is the reference") ·
    (M2) **capture exceptions declared** (see the box below) · (M3)
    `MonoTorrent` removed from the Add-torrent subtitle in `src/p2_dialogs.html`
    + `prototype/` (now «AFRAIM72 BT engine»); the About chips row also shows the
    first-party name (01-MASTER §6 rule) — only the frozen captures keep the old
    strings · (M4) **Connector 2.5 unified** in every current-state claim
    (6-EXT §1/§6, kit docs, prompts, src, prototype) — historical change-log
    mentions kept · (M5) the 5-LIVE "byte-identical" claim corrected to the
    declared-edits wording everywhere · (M6) `verification/verify_v2kit.py`
    rewritten standalone (paths from the script location, `--root/--orig`
    optional, ORIG-dependent checks print `[SKIP]` instead of crashing).
    Declared in 7-V2-DELTA §J.

### Frozen-capture exceptions (M2/M3/M4 — the shots stay byte-identical; the v2 contract wins on these strings)

| Capture | Old string on it | Binding v2 value (source) |
|---|---|---|
| `05-progress.png` | «Connections 8 of 32» + «8 CONNECTIONS • 1.84 GB» + 8-piece bar | **64** — src `p2_dialogs.html:510` «8 of 64» |
| `08-set-connection.png` | «Max connections per download 1–32» + value 32 | **1–64** — src `p3_panels.html:134-135` slider 1–64 |
| `20-cli.png` | «8/32 connections» | **8/64** — src `p2_dialogs.html:725` |
| `22-ctxmenu.png` | «Connections 8 of 32» | **8 of 64** — same source |
| `03-torrent.png` | «BitTorrent engine · MonoTorrent · DHT» | **«BitTorrent engine · AFRAIM72 BT engine · DHT»** — src `p2_dialogs.html:105` |
| `12-set-browser.png` | «Connector 2.4.1 — Chrome + Firefox» (×3) | **«Connector 2.5 — Chrome + Edge + Firefox»** + an Edge card (STAGE 6 amendment) — src `p3_panels.html:211/214/219` |
| `25-browser-ctx.png` | «Connector 2.4.1» popup header | **Connector 2.5** — src `p3_panels.html:499` |
| `18-about.png` | chips «Bridge 2.4.1 / yt-dlp / FFmpeg / MonoTorrent» | chips show **AFRAIM72 BT engine** (01-MASTER §6); «Bridge 2.4.1» chip is the bridge version, kept as written in 01-MASTER §6 |
| `assets/animations/11-blink.png` | «8/32 connections» in the CLI line | **8/64** (same CLI source) |

Also documented: `15-set-security.png` says FFmpeg «Not installed — downloads on
demand (12.4 MB)» while `18-about.png` says «installed 7.1» — a v1-era capture
inconsistency; the binding behavior is D4 (on-demand + SHA-256, About rows carry
the installed-version convention). Do not pixel-compare these specific strings;
everything else in the captures stays the pixel authority.

## One single first step

Continue **Phase 0** (important do batch-6 item 7): finish the remaining RPCs honestly
(torrentDetails from torrent_meta / magnet `tr=`, torrentProbeCancel check), land the
real installer (Inno Setup via winget), close the porting ledger (21-suite table),
capture the tray visually (PrintWindow + PW_RENDERFULLCONTENT) — and adopt this v2
package as the kit reference inside `afraim72-ui`, re-verifying the a72://
byte-for-byte test after the swap. Then run Phase 1 screen-by-screen.

---

## بند جولة v2.10 (2026-12-04) — التنفيذ الفعلي الحي (دور المنفذ)
- شجرة Rust كاملة قابلة للبناء دخلت الحزمة تحت `RUST/` (core + cli + webui + ui-gated) — إعادة تأسيس من باتشات جلسات الشغل (889 باتشًا) + إكمال نظيف وفق هذا الكِت. الاختبار الحارس: `cargo test -p afraim72-core` = **281 passed / 0 failed**.
- التشغيل الحي الموثق: CLI (تنزيل mp4 مقاس بالبايت 969,201/969,201 + zip حقيقي 5,764,450B) · WebUI يخدم الكِت ويجيب /rpc · الجسر 7272 بالعقد (401/200/409 مقاسة) · FTP probe حي على test.rebex.net (379B مقيسة) · probeLinks قياسات فعلية.
- الإكستنشن Connector 2.5 دخلت كحزمة كاملة قابلة للتحميل (chrome MV3 + firefox MV2) بمتطلبات المالك الأربعة: حركة سلسة (transform/opacity فقط)، إطلاق البرنامج للتراي المخفي عند عدم التشغيل (native host ثم afraim72://show)، EXIT (إلى التراي + خروج كامل)، كشف جميع الفيديوهات وظهور الزر فوقها (shadow roots/iframes/SPA).
- واجهة WebUI مربوطة بالمحرك الحقيقي (`bridge-real.js`) — صفر أوامر وهمية: 99 real-engine + 187 kit-real + 79 صادق-مؤجل (الجدول: webui-test/BUTTON-AUDIT.md داخل الحزمة).
- المرجع الكامل للجولة: `AFRAIM72-V2.10-ROUND-REPORT.md` + `PROGRESS_LOG.md` + `AFRAIM72-Unified-Project-and-Instructions.md` (خريطة خطوة→ملف للوكيل المنفذ).
- الفجوات الصادقة (لا تُكتم): FTP download معلق بعد RETR · live torrent manager مفتوح (D6/بند 7) · السطح المكتبي prepared-not-verified خارج Windows · yt-dlp/FFmpeg الفعليان خارج البيئة (طبقة الالتفاف مختبرة) · open-ended يكتمل بما وصل عند قطع الخادم.

## بند جولة v2.10-R2 (2026-12-04) — الختام: إغلاق P0 الثلاثة والتحديث الكامل (R2-07/DOCS)
- **الإصدارات**: workspace **2.13.0** / سطر الحزمة **v2.11** (الحزمة تتبع تسلسل الجولات والـworkspace يتبع تسلسل ملف التنسيق) — السويت النهائي **306 passed / 0 failed / 3 ignored**.
- أُغلق **FTP P0** («يعلق بعد RETR» — سبب RC-2/RC-1): sha256 CLI = curl بايت-ببايت مرتين، واختبارات حمراء حاكمة + `live_rebex_*`.
- أُغلق **live torrent manager P0**: مدير حي + 7 RPCs + جلسة حية 2/2 قطع + recheck/remove، مع إصلاح BLOCKER/MAJOR بعد X-TOR وتأكيد X-TOR-2 «التراضي نعم».
- **المثبت**: AFRAIM72-Setup.iss + BUILD-ON-WINDOWS.md + حزمة محمولة + SHA256SUMS جاهزة — الترجمة النهائية بـiscc على Windows؛ كِت installer/bin/web سيُحدَّث في التغليف النهائي (انحراف موثق).
- **الواجهة**: المؤجل بصدق **79 → 35 (−55.7%)** بقرارات مسجلة ومؤكد مستقلًا (X-UI)؛ **THIRD-PARTY**: صفر ملفات مجهولة المصدر؛ **APPROVAL-RECORD-R2**: 18 ميزة جزئية مقررة (4 ربط · 13 تأجيل مسبب · 1 مقسوم).
- الفجوات المتبقية المسمّاة: Authenticode + المتاجر + tao/wry + yt-dlp/FFmpeg الثنائيات + 21 رخصة غير محسومة + MAJOR-3 FTP (pause/cancel) + X-UI hygiene.
- المرجع الكامل: `WORK/AFRAIM72-V2.10-ROUND-REPORT.md` («## R2») + `WORK/PROGRESS_LOG.md` (مقاطع R2 والختم) + `WORK/AFRAIM72-Unified-Project-and-Instructions.md` (خريطة المنفذ §6-ب).

## بند جولة v2.10-R3 (2026-12-05) — النقل P0 والجلسات الحية والختم الكامل (R3-DOCS/DOCS)
- **الإصدارات (أرقام الختم التوثيقية)**: workspace **2.14.0** / سطر الحزمة **v2.12** — وكيل التغليف يثبتهما ويضيف أرقام الحزمة النهائية إلى VERIFY-LOG فقط. السويت النهائي **343 passed / 0 failed / 3 ignored** على 2026-12-05 (كان 306/0/3 → **+37 اختبارًا red/green**).
- **النقل P0 من خط R7–R10**: **22 بندًا من مصفوفة الـ42 منقولًا فعليًا** بأدلة file (التفصيل الكامل: `WORK/RECONCILIATION-MATRIX.md` → «بعد نقل R3») — أبرزها: فئات متعددة المستويات + هجرة إعدادات v1→v2 · .a72list · tags + بحث متقدم · Digest auth RFC 2617/7616 · mirrors failover · sidecar checksum · token-file · ترويسات checksum ناعمة · stop-keep FTP (إغلاق MAJOR-3) · تغيير URL mid-flight · سياسات التكرار الأربع · .ef2 · on-complete بلا شل · /stats · حارس نوع المحتوى · صحة الأسماء 22/255 · sweep-empty-dirs · استعلام القائمة · حارس القرص statvfs · checkpoint عبر العمليات · بروكسي لكل عنصر · **wake حقيقي** (بند P1 من R10).
- **الجلسات الحية**: التورنت عبر الإنترنت — «محلي + محاولة إنترنت حية موثقة (2026-12-05): تعريف HTTPS حي، announce حي على تتبع عام، صفر قطع — أقران حقيقيون لم يتاحوا (سياسة التتبع + DHT بلا lookup متقارب)» (evidence-r3/torrent-live-session.txt) + إصلاح peer_id red/green (torrent_wire.rs:231) · الاستيقاظ — «إطلاق التطبيق وهو مغلق» متحقق حيًا كاملًا: spawned pid 32546 → native wake → pid 32581 → 401/409 → لقطة → مغلق (WAKE-LIVE-R3 + wake-01..08).
- **الرخص**: 21/21 محسومة بأدلة وبصمات مطابقة لـCargo.lock (THIRD-PARTY §4.3) · جدار التوزيع 410 Apache-2.0 / 5 MPL-2.0 / صفر copyleft قوي (LICENSE-WALL-R3.md).
- **الدورات**: الدورات الثلاث السابقة كانت لـR1 (بصدق)؛ دورة «كل-مع-كل» على مخرجات R2/R3 **نُفذت الآن** (WORK/ROUND-CYCLES-R3.md) — وعيوبها الشكلية الثلاثة أصلحها الختم: تكرار T-032/T-039 في TEST-MATRIX (أعيد الترقيم T-044/T-045) · «601 مدخلًا» → **600** في PROGRESS_LOG · أرقام BUILD-ON-WINDOWS.ps1 → 343/0/3.
- **الأسطول**: بنية العد المحسوبة **9 ثلاثيات × 3 أدوار = 27 مسارًا** (خارج العد: ORCH ومسارا WAVE-1 الميتان) + «استمراريات R3» — WORK/AGENT-ROSTER.md.
- المرجع الكامل: `WORK/AFRAIM72-V2.10-ROUND-REPORT.md` («## R3») + `WORK/PROGRESS_LOG.md` (مقطع R3) + `WORK/AFRAIM72-Unified-Project-and-Instructions.md` (خريطة §6-ج) + `WORK/7-V2-DELTA-SHEET.md` (§M).


---

## ختم R7 (2026-12-07 · workspace 2.18.0 · الحزمة v2.16)
جولة البناء الكاملة R7 نُفذت من v2.15.2 الطازجة (بصمة مطابقة، 605 مدخلًا): البنود التسعة R7-1..R7-9 كلها
أحمر-أخضر (TEST-MATRIX T-109..T-143 بأسماء الاختبارات الحرفية) · بوابة الأرجل الأربع (fmt/clippy/test/windows-check)
خضراء على المنصتين — لينكس 746/0/2 وويندوز-gnullvm تحت wine 685/0/2 (أول تشغيل كامل لاختبارات ويندوز في تاريخ
المشروع) · تشغيل حي عبر الجسر (add→Completed بايت-مطابق) كشف وأصلح عيب routing حقيقي · فحص متبادل بوكيلين
مستقلين أصلح 4 MAJOR حتى التراضي · التفصيل: AFRAIM72-V2.16-ROUND-REPORT.md · START-WAVES-R7.md ·
ROUND-CYCLES-R7.md · ROLES-COVERAGE-R7.md · مقطع R7 في PROGRESS_LOG.md · READING-LOG-R7.md (605/605 + إضافات مسماة).
