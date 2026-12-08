# THIRD-PARTY — أصل كل ملف ثنائي ورخصه

- **الجولة:** AFRAIM72 v2.10-R2 — **الوكيل:** R2-02 (Binary Origin Auditor) — **التاريخ:** 2026-12-04
- **النطاق:** الصفوف الـ 81 ذات الحالة `BINARY-IDENTIFIED-ONLY` في `/home/z/my-project/afraim/WORK/INSPECTION-LEDGER.md` = **80 ملفًا ثنائيًا** (56 png + 21 gif + 2 pdf + 1 docx) + **مجموعة `target/`** (صف واحد مجمّع).
- **المصادر:** دفتر الفحص المذكور أعلاه · `/home/z/my-project/afraim/WORK/AFRAIM72-ALL-IN-ONE-V2/` · `/home/z/my-project/afraim/RUST/` · `/home/z/my-project/scripts/` · `~/.cargo/registry` · `/home/z/my-project/download/`.

> **القاعدة الذهبية لهذه الوثيقة: «صفر ملفات مجهولة المصدر»** — كل ثنائي في النطاق إمّا مُنتَج بأدوات هذا المشروع نفسها (الصنف 1)، أو artifacts بناء من cargo لهذا المشروع (الصنف 2)، أو اعتماديات crates.io موثّقة الرخصة (الصنف 3). لم يبقَ أي ملف ثنائي بلا أصل مُسجّل.

---

## 1) المنهجية — Methodology

| الفئة | أداة التحقق | ما نُفّذ فعليًا في هذه الجولة |
|---|---|---|
| لقطات PNG (27) وأيقونات PNG (8) ومعاينات PNG (21) | `file` على رأس PNG | قياس الأبعاد وعمق اللون لكل ملف على حدة + `sha256sum` للجميع — **دون عرض أي صورة** (وفق منهج الفحص) |
| حركات GIF (21) | `file` على رأس GIF | التأكد من `GIF89a` والأبعاد لكل ملف + `sha256sum` للجميع |
| PDF (2) و DOCX (1) | `file` + `pypdf` (بيانات Producer/صفحات) + استخراج النص | مطابقة عدد الصفحات والمنتج مع سلسلة التوليد، والنص مغطّى بالفعل عبر `_extract_*.txt` التي يولّدها `_extract_docs.py` |
| مجموعة `target/` | `ls`/`du`/`find` + `cargo --version` | جرد الحجم وعدد الملفات وربطها بـ Cargo.lock وCargo.lock → رخص crates.io |
| رخص الاعتماديات (415) | قراءة حقل `license` من `Cargo.toml` محليًا أولًا | 171 كرينة موجودة محليًا في `~/.cargo/registry/src/index.crates.io-*/` (دليل أولي) · 223 رخصة قياسية معروفة من صفحات crates.io لعائلات معروفة · **تحديث جولة R3-LIC (2026-12-04):** الـ 21 «غير المحسومة» سابقًا **حُسمت كلها بفحص حزم المنشور `.crate` من static.crates.io + API crates.io** (بدل تخمينها) — انظر §4.3 و§4.4؛ صفر «غير محسوم» الآن |

**أمانة التحقق من النسخ (قرأتها فعليًا):**

1. نسخة العمل `WORK/AFRAIM72-ALL-IN-ONE-V2/` **لم تعد تحتوي** مجلدات `shots/` و`assets/animations/` و`Docs/` الثنائية (تحتوي اليوم على `prototype/` و`src/` فقط داخل الكِت) — لذلك تحقّقت من **نسخ متطابقة الحجم مع دفتر الفحص** في `/home/z/my-project/download/AFRAIM72-AI-Build-Kit/` (كل اللقطات الـ 27 وكل الحركات الـ 42 متطابقة الأحجام بايت قياسًا على عمود Bytes في الدفتر)، وأطابقة **md5** المسجلين في الدفتر للقطتين `26-torrent-add.png` (`5a0646ab…`) و`26-torrent-add-states.png` (`59ea3161…`) — **متطابقان**.
2. ثنائيات `Docs/` الثلاثة متطابقة الأحجام مع الدفتر في `/home/z/my-project/scripts/_build/allinone/AFRAIM72-ALL-IN-ONE/Docs/` وفي داخل `AFRAIM72-ALL-IN-ONE-V2-v2.10.zip` (المسار `Docs/`)، وأصلها النسخ الإنجليزية في `download/` (انظر §2.4).
3. ملف `AFRAIM72-ALL-IN-ONE-V2-v2.10.zip` يحمل **جيلًا أحدث** من اللقطات (39 لقطة تضم `27-set-rss` … `37-extension-pairing`) وبعض الحركات بأحجام مختلفة (مثل `02-arrow-bob.gif` 16,634 مقابل 1,918) — هذا الجيل الأحدث **خارج نطاق** صفوف الدفتر الثمانين، ويُشار إليه هنا للعلم فقط.

---

## 2) الصنف الأول — أصول المشروع الأولى (first-party — مولّدة بأدوات هذا المشروع)

كل ما يلي مُنتَج محليًا على هذه الآلة بأدوات المشروع: النموذج الحي يبنيه `scripts/build_afraim72.py` من مصدر `afraim72/src/`، والالتقاط يتم عبر Playwright/Chromium من جلسات المشروع، والرخص/الأيقونات تُرسم بكود المشروع نفسه. لا يوجد في هذا الصنف أي ملف نزّلناه أو نسخناه من مصدر خارجي.

### 2.1 لقطات الكِت — 27 PNG (صفوف الدفتر 39–65)

- **المصدر:** جلسات الالتقاط `scripts/shoot_afraim72.py` (كل شاشة من النموذج الحي)، `scripts/shot.py` (التقاط مفرد)، و`scripts/shot_about.py` (إعادة التقاط `18-about.png` مباشرة إلى مجلد لقطات الكِت) — كلها Playwright Chromium على `AFRAIM72-UI.html` بدقة 1680×1000 (واللقطة 26 بمقياس أعلى 2268×1400).
- **الغرض الجماعي:** اللقطات المعتمدة الـ 27 التي يقارن بها المنفّذ تنفيذه 1:1 مع النموذج الحي (مرجع الفحص البصري في الكِت).
- **الموقع المُتحقَّق منه اليوم:** `/home/z/my-project/download/AFRAIM72-AI-Build-Kit/shots/` (متطابقة الأحجام مع الدفتر).

| # | المسار (كما في الدفتر) | النوع | الغرض | الدليل/الأصالة (sha256-16) |
|---|---|---|---|---|
| 39 | AFRAIM72-AI-Build-Kit/shots/01-dashboard.png | PNG 1680×1000 RGB | لوحة القيادة الرئيسية — لقطة معتمدة للنموذج الحي | `62d5e9b03cb21e04…` · حجم مطابق للدفتر |
| 40 | AFRAIM72-AI-Build-Kit/shots/02-addurl.png | PNG 1680×1000 RGB | نافذة إضافة رابط | `859af886a5f76159…` · حجم مطابق للدفتر |
| 41 | AFRAIM72-AI-Build-Kit/shots/03-torrent.png | PNG 1680×1000 RGB | شاشة التورنت | `2c4c14d761bb3431…` · حجم مطابق للدفتر |
| 42 | AFRAIM72-AI-Build-Kit/shots/04-video.png | PNG 1680×1000 RGB | شاشة الفيديو | `280515459da16a71…` · حجم مطابق للدفتر |
| 43 | AFRAIM72-AI-Build-Kit/shots/05-progress.png | PNG 1680×1000 RGB | نافذة التقدم أثناء تنزيل الشرائح | `6f2795ecca1f42e8…` · حجم مطابق للدفتر |
| 44 | AFRAIM72-AI-Build-Kit/shots/06-scheduler.png | PNG 1680×1000 RGB | شاشة الجدولة | `6cf0fd14bb1b1a66…` · حجم مطابق للدفتر |
| 45 | AFRAIM72-AI-Build-Kit/shots/07-set-general.png | PNG 1680×1000 RGB | الإعدادات — عامة | `d9ea1d7a13967a56…` · حجم مطابق للدفتر |
| 46 | AFRAIM72-AI-Build-Kit/shots/08-set-connection.png | PNG 1680×1000 RGB | الإعدادات — الاتصال | `8ca3cd9dafe01b26…` · حجم مطابق للدفتر |
| 47 | AFRAIM72-AI-Build-Kit/shots/09-set-downloads.png | PNG 1680×1000 RGB | الإعدادات — التنزيلات | `6ecb125568c233ab…` · حجم مطابق للدفتر |
| 48 | AFRAIM72-AI-Build-Kit/shots/10-set-categories.png | PNG 1680×1000 RGB | الإعدادات — الفئات | `2faa568b9d50ab60…` · حجم مطابق للدفتر |
| 49 | AFRAIM72-AI-Build-Kit/shots/11-set-queues.png | PNG 1680×1000 RGB | الإعدادات — الطوابير | `5a1d4731090b082d…` · حجم مطابق للدفتر |
| 50 | AFRAIM72-AI-Build-Kit/shots/12-set-browser.png | PNG 1680×1000 RGB | الإعدادات — المتصفح | `d36da572a875c979…` · حجم مطابق للدفتر |
| 51 | AFRAIM72-AI-Build-Kit/shots/13-set-language.png | PNG 1680×1000 RGB | الإعدادات — اللغة | `efda75eeb38ccc2a…` · حجم مطابق للدفتر |
| 52 | AFRAIM72-AI-Build-Kit/shots/14-set-appearance.png | PNG 1680×1000 RGB | الإعدادات — المظهر | `87f94fc9e9a95964…` · حجم مطابق للدفتر |
| 53 | AFRAIM72-AI-Build-Kit/shots/15-set-security.png | PNG 1680×1000 RGB | الإعدادات — الأمان | `421f43233f1e6219…` · حجم مطابق للدفتر |
| 54 | AFRAIM72-AI-Build-Kit/shots/16-nospace.png | PNG 1680×1000 RGB | تحذير عدم كفاية مساحة القرص | `63b05e358b81394c…` · حجم مطابق للدفتر |
| 55 | AFRAIM72-AI-Build-Kit/shots/17-changed.png | PNG 1680×1000 RGB | نافذة ملخص التغييرات | `5b90b98e1374b68f…` · حجم مطابق للدفتر |
| 56 | AFRAIM72-AI-Build-Kit/shots/18-about.png | PNG 1680×1000 RGB | حوار «حول البرنامج» (أُعيد التقاطه بالروابط الحقيقية عبر shot_about.py) | `828f8d0ed0ebdf29…` · حجم مطابق للدفتر |
| 57 | AFRAIM72-AI-Build-Kit/shots/19-minimon.png | PNG 1680×1000 RGB | النافذة المصغّرة (mini monitor) | `ee3dc33d731230e3…` · حجم مطابق للدفتر |
| 58 | AFRAIM72-AI-Build-Kit/shots/20-cli.png | PNG 1680×1000 RGB | حوار سطر الأوامر (CLI) | `1a861fb2ec55d5cc…` · حجم مطابق للدفتر |
| 59 | AFRAIM72-AI-Build-Kit/shots/21-browser-scene.png | PNG 1680×1000 RGB | مشهد التصفح المدمج | `85f55ace6d7f9e11…` · حجم مطابق للدفتر |
| 60 | AFRAIM72-AI-Build-Kit/shots/22-ctxmenu.png | PNG 1680×1000 RGB | قائمة السياق الرئيسية | `84fb28cc7cf110bb…` · حجم مطابق للدفتر |
| 61 | AFRAIM72-AI-Build-Kit/shots/23-empty.png | PNG 1680×1000 RGB | القائمة الفارغة (حالة لا مهام) | `b08863f841fed3a8…` · حجم مطابق للدفتر |
| 62 | AFRAIM72-AI-Build-Kit/shots/24-videoinfo.png | PNG 1680×1000 RGB | نافذة معلومات الفيديو | `cd71f01ebc20f992…` · حجم مطابق للدفتر |
| 63 | AFRAIM72-AI-Build-Kit/shots/25-browser-ctx.png | PNG 1680×1000 RGB | قائمة سياق المتصفح | `3a736d70a52a91d4…` · حجم مطابق للدفتر |
| 64 | AFRAIM72-AI-Build-Kit/shots/26-torrent-add.png | PNG 2268×1400 RGB | إضافة تورنت من رابط magnet — لقطة 2268×1400 | `0e76f6f464a75008…` · حجم مطابق للدفتر |
| 65 | AFRAIM72-AI-Build-Kit/shots/26-torrent-add-states.png | PNG 2268×1400 RGB | إضافة تورنت من رابط magnet — لقطة الحالات، 2268×1400 | `642c4949289c16d9…` · حجم مطابق للدفتر |

### 2.2 حركات الكِت — 21 GIF + 21 معاينة PNG (صفوف الدفتر 69–110)

- **المصدر:** `scripts/anim_catalog.py` — يلتقط كل حركة من النموذج الحي بحركة بطيئة (slow-motion حسب جدول `SLOW`)، يبني إطارات GIF عبر Playwright + PIL ويحفظ GIF حيًا + معاينة PNG ثابتة بمقياس 2× إلى `download/AFRAIM72-Animations/` ثم تُنسخ إلى كِت `assets/animations/`. جدول العناصر (المحدد + الشاشة) موثّق داخل السكربت نفسه (`CAPS`).
- **الغرض الجماعي:** مكتبة الـ 21 حركة المعتمدة (مرجع الحركة 1:1 للمنفّذ)، وشرحها الموثّق في `03-ANIMATIONS.md` (يولّده `scripts/gen_anim_md.js` من بيانات `anim_docgen.js`) ودليل الدفتر (2–10، صفوف نصية غير ثنائية).
- **الموقع المُتحقَّق منه اليوم:** `/home/z/my-project/download/AFRAIM72-AI-Build-Kit/assets/animations/`.

| # | المسار | النوع | الغرض (العنصر المتحرك) | الدليل (sha256-16) |
|---|---|---|---|---|
| 69 | AFRAIM72-AI-Build-Kit/assets/animations/01-win-in.gif | GIF89a | دخول النافذة الرئيسية (`#app`) | `4f2b85d3451e7304…` |
| 70 | AFRAIM72-AI-Build-Kit/assets/animations/02-arrow-bob.gif | GIF89a | طفو سهم اللوجو (`.brand .mark`) | `6fbe422e56f6c437…` |
| 71 | AFRAIM72-AI-Build-Kit/assets/animations/03-dot-pulse.gif | GIF89a | نبض نقطة حالة الجسر (`.bridge`) | `b65fdd8ae4b23d01…` |
| 72 | AFRAIM72-AI-Build-Kit/assets/animations/04-bar-in.gif | GIF89a | دخول الشريط السفلي (`.bottombar`) | `c979e7750f43d0e9…` |
| 73 | AFRAIM72-AI-Build-Kit/assets/animations/05-fade-up.gif | GIF89a | ظهور صفوف قائمة التنزيلات (`#queueRows`) | `f3ae2890fd79b0a1…` |
| 74 | AFRAIM72-AI-Build-Kit/assets/animations/06-seg-slide.gif | GIF89a | انزلاق شريط شرائح التنزيل (`#pdStartBar`) | `73fefbeb696b9862…` |
| 75 | AFRAIM72-AI-Build-Kit/assets/animations/07-dlg-pop.gif | GIF89a | ظهور نافذة إضافة رابط (`#dlg-addurl`) | `d6b92a939e17f926…` |
| 76 | AFRAIM72-AI-Build-Kit/assets/animations/08-spin.gif | GIF89a | دوران مؤشر التحري (`#probe`) | `797d9cb2a31c2df8…` |
| 77 | AFRAIM72-AI-Build-Kit/assets/animations/09-ctx-in.gif | GIF89a | دخول قائمة السياق (`#ctxmenu`) | `1eed92d55d1bf2c5…` |
| 78 | AFRAIM72-AI-Build-Kit/assets/animations/10-toast-in.gif | GIF89a | ظهور إشعار الإرسال (`#dlg-video .sent-toast`) | `7283cd9434a6e0ee…` |
| 79 | AFRAIM72-AI-Build-Kit/assets/animations/11-blink.gif | GIF89a | وميض مؤشر الطرفية في حوار CLI (`#dlg-cli .term`) | `a913157bcbb12987…` |
| 80 | AFRAIM72-AI-Build-Kit/assets/animations/12-tile-float.gif | GIF89a | طفو بطاقة الملف داخل نافذة الإضافة (`.filetile`) | `bbcf64a933731e07…` |
| 81 | AFRAIM72-AI-Build-Kit/assets/animations/13-twinkle.gif | GIF89a | تألق مشغل الفيديو (`#dlg-video .player`) | `dc6ac003f1ed5791…` |
| 82 | AFRAIM72-AI-Build-Kit/assets/animations/14-card-float.gif | GIF89a | طفو بطاقة البث (`#dlg-video .streamcard`) | `db1bd514bff2aba4…` |
| 83 | AFRAIM72-AI-Build-Kit/assets/animations/15-pill-pulse.gif | GIF89a | نبض حبة التصفح العائمة (`#fpill`) | `0274c5951634f3cc…` |
| 84 | AFRAIM72-AI-Build-Kit/assets/animations/16-step-pulse.gif | GIF89a | نبض الخطوة الحالية في معلومات الفيديو (`.lstep.cur`) | `a9c274dd4419af84…` |
| 85 | AFRAIM72-AI-Build-Kit/assets/animations/17-hl-pulse.gif | GIF89a | توهج عنصر قائمة سياق المتصفح (`#cctx`) | `daf364c8251f58ff…` |
| 86 | AFRAIM72-AI-Build-Kit/assets/animations/18-eq-live.gif | GIF89a | المعادل الصوتي الحي (`#eq`) | `96def39d71af402f…` |
| 87 | AFRAIM72-AI-Build-Kit/assets/animations/19-ring-live.gif | GIF89a | الحلقة الدائرية الكبيرة في نافذة التقدم (`#dlg-progress .bigring`) | `c09e23c23df2c15e…` |
| 88 | AFRAIM72-AI-Build-Kit/assets/animations/20-pdline-live.gif | GIF89a | خط التقدم الحي في نافذة التقدم (`#dlg-progress .pdline`) | `e417b57aaa71b273…` |
| 89 | AFRAIM72-AI-Build-Kit/assets/animations/21-minimon-graph.gif | GIF89a | رسم بياني النافذة المصغّرة (`#miniGraph`) | `7870f934657a8d65…` |
| 90 | AFRAIM72-AI-Build-Kit/assets/animations/01-win-in.png | PNG (معاينة 2× ثابتة) | دخول النافذة الرئيسية (`#app`) | `cee7dcfd87e3a573…` |
| 91 | AFRAIM72-AI-Build-Kit/assets/animations/02-arrow-bob.png | PNG (معاينة 2× ثابتة) | طفو سهم اللوجو (`.brand .mark`) | `c752ff88b118bd70…` |
| 92 | AFRAIM72-AI-Build-Kit/assets/animations/03-dot-pulse.png | PNG (معاينة 2× ثابتة) | نبض نقطة حالة الجسر (`.bridge`) | `56b2013bb0abd379…` |
| 93 | AFRAIM72-AI-Build-Kit/assets/animations/04-bar-in.png | PNG (معاينة 2× ثابتة) | دخول الشريط السفلي (`.bottombar`) | `e002856ebcf56b88…` |
| 94 | AFRAIM72-AI-Build-Kit/assets/animations/05-fade-up.png | PNG (معاينة 2× ثابتة) | ظهور صفوف قائمة التنزيلات (`#queueRows`) | `d4d601b9058cd563…` |
| 95 | AFRAIM72-AI-Build-Kit/assets/animations/06-seg-slide.png | PNG (معاينة 2× ثابتة) | انزلاق شريط شرائح التنزيل (`#pdStartBar`) | `5b43184fdfd6ec60…` |
| 96 | AFRAIM72-AI-Build-Kit/assets/animations/07-dlg-pop.png | PNG (معاينة 2× ثابتة) | ظهور نافذة إضافة رابط (`#dlg-addurl`) | `372fdcadd4d74951…` |
| 97 | AFRAIM72-AI-Build-Kit/assets/animations/08-spin.png | PNG (معاينة 2× ثابتة) | دوران مؤشر التحري (`#probe`) | `466320db24779f50…` |
| 98 | AFRAIM72-AI-Build-Kit/assets/animations/09-ctx-in.png | PNG (معاينة 2× ثابتة) | دخول قائمة السياق (`#ctxmenu`) | `b326e5b703da42e2…` |
| 99 | AFRAIM72-AI-Build-Kit/assets/animations/10-toast-in.png | PNG (معاينة 2× ثابتة) | ظهور إشعار الإرسال (`#dlg-video .sent-toast`) | `8e805f4b8d9b32d5…` |
| 100 | AFRAIM72-AI-Build-Kit/assets/animations/11-blink.png | PNG (معاينة 2× ثابتة) | وميض مؤشر الطرفية في حوار CLI (`#dlg-cli .term`) | `daa8ba53bd150990…` |
| 101 | AFRAIM72-AI-Build-Kit/assets/animations/12-tile-float.png | PNG (معاينة 2× ثابتة) | طفو بطاقة الملف داخل نافذة الإضافة (`.filetile`) | `ce0197c2b2bd5d99…` |
| 102 | AFRAIM72-AI-Build-Kit/assets/animations/13-twinkle.png | PNG (معاينة 2× ثابتة) | تألق مشغل الفيديو (`#dlg-video .player`) | `1e36ca16c3d00912…` |
| 103 | AFRAIM72-AI-Build-Kit/assets/animations/14-card-float.png | PNG (معاينة 2× ثابتة) | طفو بطاقة البث (`#dlg-video .streamcard`) | `fd7b6f7654e74e09…` |
| 104 | AFRAIM72-AI-Build-Kit/assets/animations/15-pill-pulse.png | PNG (معاينة 2× ثابتة) | نبض حبة التصفح العائمة (`#fpill`) | `1e8d6337cb862660…` |
| 105 | AFRAIM72-AI-Build-Kit/assets/animations/16-step-pulse.png | PNG (معاينة 2× ثابتة) | نبض الخطوة الحالية في معلومات الفيديو (`.lstep.cur`) | `99f034dc5437bfdc…` |
| 106 | AFRAIM72-AI-Build-Kit/assets/animations/17-hl-pulse.png | PNG (معاينة 2× ثابتة) | توهج عنصر قائمة سياق المتصفح (`#cctx`) | `94d1bae53125db30…` |
| 107 | AFRAIM72-AI-Build-Kit/assets/animations/18-eq-live.png | PNG (معاينة 2× ثابتة) | المعادل الصوتي الحي (`#eq`) | `530eb71fdcd12db2…` |
| 108 | AFRAIM72-AI-Build-Kit/assets/animations/19-ring-live.png | PNG (معاينة 2× ثابتة) | الحلقة الدائرية الكبيرة في نافذة التقدم (`#dlg-progress .bigring`) | `14bf3aba1eaf6282…` |
| 109 | AFRAIM72-AI-Build-Kit/assets/animations/20-pdline-live.png | PNG (معاينة 2× ثابتة) | خط التقدم الحي في نافذة التقدم (`#dlg-progress .pdline`) | `0760ef1345bb983a…` |
| 110 | AFRAIM72-AI-Build-Kit/assets/animations/21-minimon-graph.png | PNG (معاينة 2× ثابتة) | رسم بياني النافذة المصغّرة (`#miniGraph`) | `4a75b2068e75f01a…` |

### 2.3 أيقونات الامتداد — 8 PNG (صفوف الدفتر 121–124 و132–135)

- **المصدر:** `7-EXTENSIONS-PACKAGE/tools/gen_icons.py` (داخل حزمة العمل) — كاتب PNG بلغة Python قياسية فقط (`zlib` + `struct` بلا مكتبات خارجية): يرسم المارك عند 256×256 بتعبير 2× ثم يصغّر بالتوسط إلى 128/48/32/16 ويكتب المجموعتين `chrome/icons/` و`firefox/icons/`.
- **الدليل:** مجموعتا chrome وfirefox **متطابقتان بايت-ببايت** (sha256 واحد لكل مقاس في المجموعتين — تحققت الآن).

| # | المسار | النوع | الدليل (sha256-16) |
|---|---|---|---|
| 121 | 7-EXTENSIONS-PACKAGE/chrome/icons/icon16.png | PNG s/×s/ RGBA | `b55c05437499dc78…` (متطابقة عبر المجموعتين) |
| 122 | 7-EXTENSIONS-PACKAGE/chrome/icons/icon32.png | PNG s/×s/ RGBA | `40c38a73eb444b18…` (متطابقة عبر المجموعتين) |
| 123 | 7-EXTENSIONS-PACKAGE/chrome/icons/icon48.png | PNG s/×s/ RGBA | `8d292191b493c819…` (متطابقة عبر المجموعتين) |
| 124 | 7-EXTENSIONS-PACKAGE/chrome/icons/icon128.png | PNG s/×s/ RGBA | `3efc97e9d40c2035…` (متطابقة عبر المجموعتين) |
| 132 | 7-EXTENSIONS-PACKAGE/firefox/icons/icon16.png | PNG s/×s/ RGBA | `b55c05437499dc78…` (متطابقة عبر المجموعتين) |
| 133 | 7-EXTENSIONS-PACKAGE/firefox/icons/icon32.png | PNG s/×s/ RGBA | `40c38a73eb444b18…` (متطابقة عبر المجموعتين) |
| 134 | 7-EXTENSIONS-PACKAGE/firefox/icons/icon48.png | PNG s/×s/ RGBA | `8d292191b493c819…` (متطابقة عبر المجموعتين) |
| 135 | 7-EXTENSIONS-PACKAGE/firefox/icons/icon128.png | PNG s/×s/ RGBA | `3efc97e9d40c2035…` (متطابقة عبر المجموعتين) |

### 2.4 وثائق Docs — 2 PDF + 1 DOCX (صفوف الدفتر 137–139)

- **سلسلة التوليد الموثّقة من `/home/z/my-project/scripts/`:**
  - `AFRAIM72-Visual-Guide.pdf` ← `build_visual_guide_en.py` (يبني HTML الطباعة بصور مضمّنة) ← `rebuild_guide_en.py` (طباعة PDF عبر Chromium/Playwright ثم ختم أرقام الصفحات وبيانات التعريف عبر `pypdf` + `reportlab`) — و`stamp_guide.py` يختم أرقام الصفحات في النسخ المماثلة.
  - `AFRAIM72-Animations-Catalog.docx` ← `anim_docgen_en.js` (مكتبة `docx` في Node — نفس بيانات `anim_data_en.json`).
  - `AFRAIM72-Animations-Catalog.pdf` ← تحويل الـ DOCX أعلاه عبر **LibreOffice 25.2.3.2** (مثبت في بيانات تعريف الـ PDF: `Producer: LibreOffice 25.2.3.2 (X86_64)`) — **بلا سكربت مستقل** في `scripts/`، وهذا ما أثبته بيانات التعريف لا خمَّن.
  - `scripts/build_allinone.sh` (الأسطر 28–30) ينسخ النسخ الإنجليزية من `download/` إلى `Docs/` بالأسماء العامة: `AFRAIM72-Visual-Guide-EN.pdf → Docs/AFRAIM72-Visual-Guide.pdf`، `AFRAIM72-Animations-Catalog-EN.pdf → Docs/AFRAIM72-Animations-Catalog.pdf`، `AFRAIM72-Animations-Catalog-EN.docx → Docs/AFRAIM72-Animations-Catalog.docx` — والأحجام الناتجة (5,387,740 / 4,314,782 / 10,993,580) **مطابقة للدفتر**.
- **التحقق النصي:** `_extract_docs.py` (استخراج نص من PDF/DOCX بمكتبة Python قياسية فقط) أنتج ملفات `_extract_visual-guide.txt` و`_extract_anim-catalog.txt` و`_extract_AFRAIM72-Animations-Catalog.docx.txt` داخل جذر حزمة v2.10 — وهي تغطية النص المعتمدة في الدفتر (الفجوة 7).

| # | المسار | النوع | الغرض | المصدر | الدليل/الأصالة |
|---|---|---|---|---|---|
| 137 | Docs/AFRAIM72-Animations-Catalog.pdf | PDF 1.7 — 30 صفحة | الكتالوج البشري للـ 21 حركة + معرض الشاشات (المرجع الآلي هو 03-ANIMATIONS.md) | `anim_docgen_en.js → LibreOffice 25.2.3.2` (عبر `build_allinone.sh` من `download/AFRAIM72-Animations-Catalog.pdf`) | `519e6904746b308c…` · حجم مطابق للدفتر · Producer/الصفحات مطابقة |
| 138 | Docs/AFRAIM72-Visual-Guide.pdf | PDF 1.4 — 32 صفحة | الدليل الموحد للحركة والشاشات (المرجع البشري) | `build_visual_guide_en.py → rebuild_guide_en.py (Chromium + pypdf/reportlab)` (عبر `build_allinone.sh` من `download/AFRAIM72-Visual-Guide.pdf`) | `187fbdeda845b277…` · حجم مطابق للدفتر · Producer/الصفحات مطابقة |
| 139 | Docs/AFRAIM72-Animations-Catalog.docx | DOCX (Word 2007+) | الكتالوج القابل للتحرير | `anim_docgen_en.js (مكتبة docx في Node)` (عبر `build_allinone.sh` من `download/AFRAIM72-Animations-Catalog.docx`) | `8be1828c20ef7718…` · حجم مطابق للدفتر · Producer/الصفحات مطابقة |

### 2.5 ملاحظة خارج نطاق الـ 81 صفًا (أمانة سجل)

يوجد اليوم 6 ثنائيات PNG إضافية في `WORK/AFRAIM72-ALL-IN-ONE-V2/evidence/screenshots/` (وأخواتها في `/home/z/my-project/afraim/evidence/screenshots/` — **متطابقة بايت-ببايت** بالتحقق sha256): لقطات لوحة WebUI بأبعاد 1280×800 RGBA، من جلسات اختبار الجسر (webui-test). هذه **لا تحمل صفًا في دفتر الفحص** (خرجت عن عدّة الدفتر 139) وهي ليست من الصفوف الثمانين المطلوب توثيقها، لكن لأجل قاعدة «صفر مجهول» أُثبت هنا: أصلها التقاط Playwright لجلسات اختبار الـ WebUI في هذه الجولة، وهي من فئة أصول المشروع الأولى. يُوصى بإضافتها صفوفًا للدفتر في جولة فحص قادمة.

---

## 3) الصنف الثاني — artifacts البناء (`target/`)

| الصف | المسار | ما هو | الأصل | هل يُشحن داخل الحزمة؟ |
|---|---|---|---|---|
| 9 (دفتر B.1) | `/home/z/my-project/afraim/RUST/target/` | مخزن بناء cargo: `10` مداخل داخل `debug/` — ثنائيات debug للمساحة (`afraim72-cli` ~72.8MB و`afraim72-webui` ~73.7MB) + `build/` (سكربتات بناء الاعتماديات) + `incremental/` (ذاكرة التجميع التزايدي) — 2,390 ملفًا / ~1.1GB | builds محلية بـ **cargo 1.100.1 / rustc 1.100.1** لهذه المساحة (workspace v2.12.0) + الاعتماديات مجمّعة من مصدرها في crates.io | **لا يُشحن**: فحصت فهرس `AFRAIM72-ALL-IN-ONE-V2-v2.10.zip` (536 مدخلًا) برمجيًا — **صفر مدخلات تحتوي `target/`**. الوثائق نفسها تعفيه (CACHEDIR) |

ملاحظة أمانة: الدفتر سجّل وجود `CACHEDIR.TAG` وقت الفحص؛ القائمة اليوم تُظهر `.rustc_info.json` + `debug/` فقط — إعادة بناء شغّلت في 2026-12-04 (13:43–14:02) أعادت توليد المحتوى و`CACHEDIR.TAG` غير ظاهر في القائمة الآن (مُسجَّل كما هو، بلا تعديل). محتوى `target/` كله بنية داخلية لـ cargo وليس ملفات منتج.

---

## 4) الصنف الثالث — الرخص المجمعة (اعتماديات `RUST/Cargo.lock`)

- `Cargo.lock` يحتوي **419 مدخل package** = **4 كراتين من المشروع نفسه** (`afraim72-cli` / `afraim72-core` / `afraim72-ui` / `afraim72-webui` — جميعها v2.12.0، ورخصة المساحة `Apache-2.0`، والملك للملف هندسة المشروع) + **415 اعتمادية خارجية** — كلها موثّقة أدناه (25 اعتمادية مباشرة + 390 متفرعة).
- **مصادر الرخص بثلاث طبقات صريحة:**
  - **الطبقة A (171 كرينة)** — قراءة حقل `license` مباشرة من `Cargo.toml` المحلي في `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/<name>-<ver>/` — **دليل أولي ملموس** (هذه الكراتين نُزّلت وبُنيت محليًا).
  - **الطبقة B (223 كرينة)** — رخصها قياسية معروفة من صفحات crates.io لعائلات كراتين معروفة (windows-rs، gtk-rs، wasm-bindgen، objc2، tauri/rust-windowing، toml-rs، servo…). هذه الكراتين **غير موجودة محليًا** لأنها تخص منصات لم تُبنَ على هذه الآلة (windows/macos/android أو اختيارية) — لم تُحمّل أصلًا، لذلك لا وجود لملف ثنائي لها هنا.
  - **الطبقة C (21 كرينة)** — «**غير محسم — يُسجَّل**»: لم أجد لها دليلًا محليًا، ولست واثقًا بما يكفي من رخصتها فرفضت التخمين. مسار الحسم لاحقًا: `cargo vendor` ثم قراءة `Cargo.toml`، أو قراءة صفحة crates.io.
- الأعمدة: **الدور** (مباشرة = واردة في `Cargo.toml` أحد الكراتين الأربع / متفرعة = اعتمادية لاعتمادية) · **الغرض** سطر واحد لكل كرينة (للمباشرة: من أعرّفها في مصادر المشروع؛ وللمتفرعة: عبر من تُجلب).

### 4.1 الطبقة A — رخصة من `Cargo.toml` المحلي (دليل أولي) — 171 كرينة

| الكرينة | الإصدار | الرخصة (SPDX كما وردت) | الدور | الغرض في AFRAIM72 | الرابط |
|---|---|---|---|---|---|
| `adler2` | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: miniz_oxide 0.8.9، miniz_oxide 0.9.1 | https://crates.io/crates/adler2 |
| `aes` | 0.8.4 | MIT OR Apache-2.0 | مباشرة | فك تشفير HLS AES-128 (بصيغة AES-CBC) | https://crates.io/crates/aes |
| `aho-corasick` | 1.1.5 | Unlicense OR MIT | متفرعة | اعتمادية متفرعة عبر: regex 1.13.2، regex-automata 0.4.19 | https://crates.io/crates/aho-corasick |
| `atomic-waker` | 1.1.2 | Apache-2.0 OR MIT | متفرعة | اعتمادية متفرعة عبر: hyper 1.13.0 | https://crates.io/crates/atomic-waker |
| `autocfg` | 1.5.1 | Apache-2.0 OR MIT | متفرعة | اعتمادية متفرعة عبر: memoffset 0.9.1، num-traits 0.2.19 | https://crates.io/crates/autocfg |
| `base64` | 0.22.1 | MIT OR Apache-2.0 | مباشرة | ترميز/فك base64 (magnet وبيانات مضمّنة) | https://crates.io/crates/base64 |
| `base64` | 0.23.1 | MIT OR Apache-2.0 | مباشرة | ترميز/فك base64 (magnet وبيانات مضمّنة) | https://crates.io/crates/base64 |
| `bitflags` | 2.13.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cairo-rs 0.18.5، core-graphics 0.25.0، core-graphics-types 0.2.0، dispatch2 0.3.1 | https://crates.io/crates/bitflags |
| `block-buffer` | 0.10.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: digest 0.10.7 | https://crates.io/crates/block-buffer |
| `block-padding` | 0.3.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: inout 0.1.4 | https://crates.io/crates/block-padding |
| `bumpalo` | 3.20.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: wasm-bindgen-macro-support 0.2.130، zopfli 0.8.4 | https://crates.io/crates/bumpalo |
| `byteorder` | 1.5.1 | Unlicense OR MIT | متفرعة | اعتمادية متفرعة عبر: lzma-rs 0.3.0 | https://crates.io/crates/byteorder |
| `bytes` | 1.12.2 | MIT | متفرعة | اعتمادية متفرعة عبر: combine 4.6.9، http 1.6.0، http-body 1.1.0، http-body-util 0.1.5 | https://crates.io/crates/bytes |
| `bzip2` | 0.5.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: zip 2.6.1 | https://crates.io/crates/bzip2 |
| `bzip2-sys` | 0.1.13+1.0.8 | MIT/Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: bzip2 0.5.2 | https://crates.io/crates/bzip2-sys |
| `cbc` | 0.1.2 | MIT OR Apache-2.0 | مباشرة | وضع CBC للتشفير المستخدم في HLS | https://crates.io/crates/cbc |
| `cc` | 1.12.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: bzip2-sys 0.1.13+1.0.8، iana-time-zone-haiku 0.1.2، lzma-sys 0.1.20، objc2-exception-helper 0.1.1 | https://crates.io/crates/cc |
| `cfg-if` | 1.0.5 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: aes 0.8.4، crc32fast 1.5.6، filetime 0.2.30، getrandom 0.2.17 | https://crates.io/crates/cfg-if |
| `chrono` | 0.4.45 | MIT OR Apache-2.0 | مباشرة | الطوابع الزمنية والمواعيد ونوافذ الجدولة | https://crates.io/crates/chrono |
| `cipher` | 0.4.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: aes 0.8.4، cbc 0.1.2 | https://crates.io/crates/cipher |
| `constant_time_eq` | 0.3.1 | CC0-1.0 OR MIT-0 OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: zip 2.6.1 | https://crates.io/crates/constant_time_eq |
| `cpufeatures` | 0.2.17 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: aes 0.8.4، sha1 0.10.7، sha2 0.10.9 | https://crates.io/crates/cpufeatures |
| `crc` | 3.4.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: lzma-rs 0.3.0 | https://crates.io/crates/crc |
| `crc-catalog` | 2.5.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: crc 3.4.0 | https://crates.io/crates/crc-catalog |
| `crc32fast` | 1.5.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: flate2 1.1.11، png 0.17.16، png 0.18.1، zip 2.6.1 | https://crates.io/crates/crc32fast |
| `crypto-common` | 0.1.7 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cipher 0.4.4، digest 0.10.7 | https://crates.io/crates/crypto-common |
| `deflate64` | 0.1.12 | MIT | متفرعة | اعتمادية متفرعة عبر: zip 2.6.1 | https://crates.io/crates/deflate64 |
| `deranged` | 0.5.9 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: time 0.3.55 | https://crates.io/crates/deranged |
| `digest` | 0.10.7 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: hmac 0.12.1، md-5 0.10.6، pbkdf2 0.12.2، sha1 0.10.7 | https://crates.io/crates/digest |
| `displaydoc` | 0.2.7 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: icu_collections 2.4.0، icu_locale_core 2.4.0، icu_properties 2.4.0، icu_provider 2.4.0 | https://crates.io/crates/displaydoc |
| `equivalent` | 1.0.3 | Apache-2.0 OR MIT | متفرعة | اعتمادية متفرعة عبر: indexmap 2.14.2 | https://crates.io/crates/equivalent |
| `errno` | 0.3.15 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: rustix 1.1.6 | https://crates.io/crates/errno |
| `filetime` | 0.2.30 | MIT/Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tar 0.4.46 | https://crates.io/crates/filetime |
| `find-msvc-tools` | 0.1.16 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cc 1.12.0 | https://crates.io/crates/find-msvc-tools |
| `flate2` | 1.1.11 | MIT OR Apache-2.0 | مباشرة | ضغط/فك gzip وdeflate للأرشيفات والتنزيلات | https://crates.io/crates/flate2 |
| `foreign-types` | 0.3.2 | MIT/Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: openssl 0.10.82 | https://crates.io/crates/foreign-types |
| `foreign-types-shared` | 0.1.1 | MIT/Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: foreign-types 0.3.2 | https://crates.io/crates/foreign-types-shared |
| `form_urlencoded` | 1.2.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: serde_urlencoded 0.7.1، url 2.5.9 | https://crates.io/crates/form_urlencoded |
| `futures-channel` | 0.3.34 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gio 0.18.4، glib 0.18.5، gtk 0.18.2، hyper-util 0.1.21 | https://crates.io/crates/futures-channel |
| `futures-core` | 0.3.34 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: futures-channel 0.3.34، futures-executor 0.3.34، futures-util 0.3.34، gio 0.18.4 | https://crates.io/crates/futures-core |
| `futures-io` | 0.3.34 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: futures-util 0.3.34، gio 0.18.4 | https://crates.io/crates/futures-io |
| `futures-sink` | 0.3.34 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: futures-channel 0.3.34، futures-util 0.3.34 | https://crates.io/crates/futures-sink |
| `futures-task` | 0.3.34 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: futures-executor 0.3.34، futures-util 0.3.34، glib 0.18.5 | https://crates.io/crates/futures-task |
| `futures-util` | 0.3.34 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: futures-executor 0.3.34، gio 0.18.4، glib 0.18.5، hyper-util 0.1.21 | https://crates.io/crates/futures-util |
| `generic-array` | 0.14.7 | MIT | متفرعة | اعتمادية متفرعة عبر: block-buffer 0.10.4، block-padding 0.3.3، crypto-common 0.1.7، inout 0.1.4 | https://crates.io/crates/generic-array |
| `getrandom` | 0.2.17 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: rand_core 0.6.4 | https://crates.io/crates/getrandom |
| `getrandom` | 0.3.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: zip 2.6.1 | https://crates.io/crates/getrandom |
| `getrandom` | 0.4.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: jobserver 0.1.35، tempfile 3.27.0، uuid 1.29.3 | https://crates.io/crates/getrandom |
| `hashbrown` | 0.17.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: indexmap 2.14.2 | https://crates.io/crates/hashbrown |
| `hex` | 0.4.3 | MIT OR Apache-2.0 | مباشرة | تمثيل سداسي للتجزئات وmagnet | https://crates.io/crates/hex |
| `hmac` | 0.12.1 | MIT OR Apache-2.0 | مباشرة | أدوات HMAC — مُعلنة في workspace وغير مستخدمة في src حاليًا (مثل ما سجّله تقرير الفحص) | https://crates.io/crates/hmac |
| `http` | 1.6.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: http-body 1.1.0، http-body-util 0.1.5، hyper 1.13.0، hyper-util 0.1.21 | https://crates.io/crates/http |
| `http-body` | 1.1.0 | MIT | متفرعة | اعتمادية متفرعة عبر: http-body-util 0.1.5، hyper 1.13.0، hyper-util 0.1.21، reqwest 0.12.28 | https://crates.io/crates/http-body |
| `http-body-util` | 0.1.5 | MIT | متفرعة | اعتمادية متفرعة عبر: hyper-tls 0.6.0، reqwest 0.12.28 | https://crates.io/crates/http-body-util |
| `httparse` | 1.10.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: hyper 1.13.0، hyper-util 0.1.21 | https://crates.io/crates/httparse |
| `hyper` | 1.13.0 | MIT | متفرعة | اعتمادية متفرعة عبر: hyper-tls 0.6.0، hyper-util 0.1.21، reqwest 0.12.28 | https://crates.io/crates/hyper |
| `hyper-tls` | 0.6.0 | MIT/Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: reqwest 0.12.28 | https://crates.io/crates/hyper-tls |
| `hyper-util` | 0.1.21 | MIT | متفرعة | اعتمادية متفرعة عبر: hyper-tls 0.6.0، reqwest 0.12.28 | https://crates.io/crates/hyper-util |
| `iana-time-zone` | 0.1.65 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: chrono 0.4.45 | https://crates.io/crates/iana-time-zone |
| `icu_collections` | 2.4.0 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_normalizer 2.4.0، icu_properties 2.4.0 | https://crates.io/crates/icu_collections |
| `icu_locale_core` | 2.4.0 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_properties 2.4.0، icu_provider 2.4.0 | https://crates.io/crates/icu_locale_core |
| `icu_normalizer` | 2.4.0 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: idna_adapter 1.2.2 | https://crates.io/crates/icu_normalizer |
| `icu_normalizer_data` | 2.4.0 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_normalizer 2.4.0 | https://crates.io/crates/icu_normalizer_data |
| `icu_properties` | 2.4.0 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_normalizer 2.4.0، idna_adapter 1.2.2 | https://crates.io/crates/icu_properties |
| `icu_properties_data` | 2.4.0 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_properties 2.4.0 | https://crates.io/crates/icu_properties_data |
| `icu_provider` | 2.4.0 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_normalizer 2.4.0، icu_properties 2.4.0 | https://crates.io/crates/icu_provider |
| `idna` | 1.1.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: url 2.5.9 | https://crates.io/crates/idna |
| `idna_adapter` | 1.2.2 | Apache-2.0 OR MIT | متفرعة | اعتمادية متفرعة عبر: idna 1.1.0 | https://crates.io/crates/idna_adapter |
| `indexmap` | 2.14.2 | Apache-2.0 OR MIT | متفرعة | اعتمادية متفرعة عبر: toml_edit 0.19.15، toml_edit 0.20.2، toml_edit 0.25.21+spec-1.1.0، zip 2.6.1 | https://crates.io/crates/indexmap |
| `inout` | 0.1.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cipher 0.4.4 | https://crates.io/crates/inout |
| `ipnet` | 2.12.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: hyper-util 0.1.21 | https://crates.io/crates/ipnet |
| `itoa` | 1.0.19 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cssparser 0.36.0، http 1.6.0، hyper 1.13.0، serde_json 1.0.154 | https://crates.io/crates/itoa |
| `jobserver` | 0.1.35 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cc 1.12.0 | https://crates.io/crates/jobserver |
| `libc` | 0.2.191 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: android_system_properties 0.1.7، atk 0.18.2، atk-sys 0.18.2، cairo-rs 0.18.5 | https://crates.io/crates/libc |
| `linux-raw-sys` | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | متفرعة | اعتمادية متفرعة عبر: rustix 1.1.6 | https://crates.io/crates/linux-raw-sys |
| `litemap` | 0.8.3 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_locale_core 2.4.0 | https://crates.io/crates/litemap |
| `log` | 0.4.35 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: arboard 3.7.0، html5ever 0.38.0، iana-time-zone 0.1.65، jni 0.21.1 | https://crates.io/crates/log |
| `lzma-rs` | 0.3.0 | MIT | متفرعة | اعتمادية متفرعة عبر: zip 2.6.1 | https://crates.io/crates/lzma-rs |
| `lzma-sys` | 0.1.20 | MIT/Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: xz2 0.1.7 | https://crates.io/crates/lzma-sys |
| `md-5` | 0.10.6 | MIT OR Apache-2.0 | مباشرة | تجزئة MD5 لتحقق السلامة | https://crates.io/crates/md-5 |
| `memchr` | 2.8.3 | Unlicense OR MIT | متفرعة | اعتمادية متفرعة عبر: aho-corasick 1.1.5، combine 4.6.9، futures-util 0.3.34، glib 0.18.5 | https://crates.io/crates/memchr |
| `miniz_oxide` | 0.9.1 | MIT OR Zlib OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: flate2 1.1.11 | https://crates.io/crates/miniz_oxide |
| `mio` | 1.2.5 | MIT | متفرعة | اعتمادية متفرعة عبر: tokio 1.54.1 | https://crates.io/crates/mio |
| `native-tls` | 0.2.18 | MIT OR Apache-2.0 | مباشرة | TLS الأصلي للاتصالات HTTPS عبر reqwest | https://crates.io/crates/native-tls |
| `num-conv` | 0.2.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: time 0.3.55، time-macros 0.2.32 | https://crates.io/crates/num-conv |
| `num-traits` | 0.2.19 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: chrono 0.4.45، image 0.25.10، moxcms 0.8.1 | https://crates.io/crates/num-traits |
| `once_cell` | 1.21.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cairo-rs 0.18.5، dlopen2 0.8.2، gdk-pixbuf 0.18.5، gio 0.18.4 | https://crates.io/crates/once_cell |
| `openssl` | 0.10.82 | Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: native-tls 0.2.18 | https://crates.io/crates/openssl |
| `openssl-macros` | 0.1.1 | MIT/Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: openssl 0.10.82 | https://crates.io/crates/openssl-macros |
| `openssl-probe` | 0.2.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: native-tls 0.2.18 | https://crates.io/crates/openssl-probe |
| `openssl-sys` | 0.9.118 | MIT | متفرعة | اعتمادية متفرعة عبر: native-tls 0.2.18، openssl 0.10.82 | https://crates.io/crates/openssl-sys |
| `pbkdf2` | 0.12.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: zip 2.6.1 | https://crates.io/crates/pbkdf2 |
| `percent-encoding` | 2.3.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: arboard 3.7.0، form_urlencoded 1.2.3، hyper-util 0.1.21، reqwest 0.12.28 | https://crates.io/crates/percent-encoding |
| `pin-project-lite` | 0.2.19 | Apache-2.0 OR MIT | متفرعة | اعتمادية متفرعة عبر: futures-util 0.3.34، gio 0.18.4، http-body-util 0.1.5، hyper 1.13.0 | https://crates.io/crates/pin-project-lite |
| `pkg-config` | 0.3.34 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: bzip2-sys 0.1.13+1.0.8، gdk-sys 0.18.2، gdkwayland-sys 0.18.2، gtk 0.18.2 | https://crates.io/crates/pkg-config |
| `potential_utf` | 0.1.6 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_collections 2.4.0 | https://crates.io/crates/potential_utf |
| `powerfmt` | 0.2.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: time 0.3.55 | https://crates.io/crates/powerfmt |
| `ppv-lite86` | 0.2.21 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: rand_chacha 0.3.1 | https://crates.io/crates/ppv-lite86 |
| `proc-macro2` | 1.0.107 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: derive_arbitrary 1.5.0، derive_more-impl 2.1.1، displaydoc 0.2.7، dlopen2_derive 0.4.3 | https://crates.io/crates/proc-macro2 |
| `quick-xml` | 0.31.0 | MIT | مباشرة | تحليل XML لخلاصات RSS/Atom | https://crates.io/crates/quick-xml |
| `quote` | 1.0.47 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cssparser-macros 0.6.1، derive_arbitrary 1.5.0، derive_more-impl 2.1.1، displaydoc 0.2.7 | https://crates.io/crates/quote |
| `rand` | 0.8.8 | MIT OR Apache-2.0 | مباشرة | توليد عشوائي (التوكن وألعاب DHT) | https://crates.io/crates/rand |
| `rand_chacha` | 0.3.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: rand 0.8.8 | https://crates.io/crates/rand_chacha |
| `rand_core` | 0.6.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: rand 0.8.8، rand_chacha 0.3.1 | https://crates.io/crates/rand_core |
| `regex` | 1.13.2 | MIT OR Apache-2.0 | مباشرة | التعبيرات النمطية: توسيع نطاقات قوائم URL وفلاتر RSS | https://crates.io/crates/regex |
| `regex-automata` | 0.4.19 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: regex 1.13.2 | https://crates.io/crates/regex-automata |
| `regex-syntax` | 0.8.12 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: regex 1.13.2، regex-automata 0.4.19 | https://crates.io/crates/regex-syntax |
| `reqwest` | 0.12.28 | MIT OR Apache-2.0 | مباشرة | عميل HTTP للتنزيل: blocking + native-tls + socks — نواة محرك التنزيل | https://crates.io/crates/reqwest |
| `rustix` | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | متفرعة | اعتمادية متفرعة عبر: gethostname 1.1.0، tempfile 3.27.0، x11rb 0.13.2، xattr 1.7.0 | https://crates.io/crates/rustix |
| `rustls-pki-types` | 1.16.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: reqwest 0.12.28 | https://crates.io/crates/rustls-pki-types |
| `ryu` | 1.0.23 | Apache-2.0 OR BSL-1.0 | متفرعة | اعتمادية متفرعة عبر: serde_urlencoded 0.7.1 | https://crates.io/crates/ryu |
| `serde` | 1.0.229 | MIT OR Apache-2.0 | مباشرة | تسلسل/عكس التسلسل لأنماط البيانات (AppSettings ونماذج المهام والمخزن) | https://crates.io/crates/serde |
| `serde_core` | 1.0.229 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: bitflags 2.13.2، serde 1.0.229، serde_json 1.0.154، time 0.3.55 | https://crates.io/crates/serde_core |
| `serde_derive` | 1.0.229 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: serde 1.0.229، serde_core 1.0.229 | https://crates.io/crates/serde_derive |
| `serde_json` | 1.0.154 | MIT OR Apache-2.0 | مباشرة | قراءة/كتابة JSON: sync.json وRPC للـ WebUI والجسر وMCP وتصدير قوائم URL | https://crates.io/crates/serde_json |
| `serde_urlencoded` | 0.7.1 | MIT/Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: reqwest 0.12.28 | https://crates.io/crates/serde_urlencoded |
| `sha1` | 0.10.7 | MIT OR Apache-2.0 | مباشرة | تجزئة SHA-1 لتحقق السلامة | https://crates.io/crates/sha1 |
| `sha2` | 0.10.9 | MIT OR Apache-2.0 | مباشرة | تجزئات SHA-256: تحقق الملفات وتوكن الجسر والمقارنة الزمنية الثابتة | https://crates.io/crates/sha2 |
| `shlex` | 2.0.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cc 1.12.0 | https://crates.io/crates/shlex |
| `simd-adler32` | 0.3.10 | MIT | متفرعة | اعتمادية متفرعة عبر: fdeflate 0.3.7، miniz_oxide 0.8.9، miniz_oxide 0.9.1، zopfli 0.8.4 | https://crates.io/crates/simd-adler32 |
| `slab` | 0.4.12 | MIT | متفرعة | اعتمادية متفرعة عبر: futures-util 0.3.34 | https://crates.io/crates/slab |
| `smallvec` | 1.16.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cfg-expr 0.15.8، cssparser 0.36.0، gio 0.18.4، glib 0.18.5 | https://crates.io/crates/smallvec |
| `socket2` | 0.6.5 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: hyper-util 0.1.21، tokio 1.54.1 | https://crates.io/crates/socket2 |
| `stable_deref_trait` | 1.2.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: servo_arc 0.4.3، yoke 0.8.4 | https://crates.io/crates/stable_deref_trait |
| `subtle` | 2.6.1 | BSD-3-Clause | متفرعة | اعتمادية متفرعة عبر: digest 0.10.7 | https://crates.io/crates/subtle |
| `syn` | 2.0.119 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cssparser-macros 0.6.1، derive_more-impl 2.1.1، dlopen2_derive 0.4.3، glib-macros 0.18.5 | https://crates.io/crates/syn |
| `syn` | 3.0.10 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: derive_arbitrary 1.5.0، displaydoc 0.2.7، foreign-types-macros 0.2.4، futures-macro 0.3.34 | https://crates.io/crates/syn |
| `sync_wrapper` | 1.0.2 | Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: reqwest 0.12.28، tower 0.5.3 | https://crates.io/crates/sync_wrapper |
| `synstructure` | 0.14.0 | MIT | متفرعة | اعتمادية متفرعة عبر: yoke-derive 0.8.4، zerofrom-derive 0.1.8 | https://crates.io/crates/synstructure |
| `tar` | 0.4.46 | MIT OR Apache-2.0 | مباشرة | قراءة/فك tar/tar.gz داخل safe_archive_extractor | https://crates.io/crates/tar |
| `time` | 0.3.55 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cookie 0.18.3، zip 2.6.1 | https://crates.io/crates/time |
| `time-core` | 0.1.9 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: time 0.3.55، time-macros 0.2.32 | https://crates.io/crates/time-core |
| `tinystr` | 0.8.5 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_locale_core 2.4.0 | https://crates.io/crates/tinystr |
| `tokio` | 1.54.1 | MIT | متفرعة | اعتمادية متفرعة عبر: hyper 1.13.0، hyper-tls 0.6.0، hyper-util 0.1.21، reqwest 0.12.28 | https://crates.io/crates/tokio |
| `tokio-native-tls` | 0.3.1 | MIT | متفرعة | اعتمادية متفرعة عبر: hyper-tls 0.6.0، reqwest 0.12.28 | https://crates.io/crates/tokio-native-tls |
| `tower` | 0.5.3 | MIT | متفرعة | اعتمادية متفرعة عبر: reqwest 0.12.28، tower-http 0.6.11 | https://crates.io/crates/tower |
| `tower-http` | 0.6.11 | MIT | متفرعة | اعتمادية متفرعة عبر: reqwest 0.12.28 | https://crates.io/crates/tower-http |
| `tower-layer` | 0.3.3 | MIT | متفرعة | اعتمادية متفرعة عبر: tower 0.5.3، tower-http 0.6.11 | https://crates.io/crates/tower-layer |
| `tower-service` | 0.3.3 | MIT | متفرعة | اعتمادية متفرعة عبر: hyper-tls 0.6.0، hyper-util 0.1.21، reqwest 0.12.28، tower 0.5.3 | https://crates.io/crates/tower-service |
| `tracing` | 0.1.44 | MIT | متفرعة | اعتمادية متفرعة عبر: hyper-util 0.1.21 | https://crates.io/crates/tracing |
| `tracing-core` | 0.1.36 | MIT | متفرعة | اعتمادية متفرعة عبر: tracing 0.1.44 | https://crates.io/crates/tracing-core |
| `try-lock` | 0.2.5 | MIT | متفرعة | اعتمادية متفرعة عبر: want 0.3.2 | https://crates.io/crates/try-lock |
| `typenum` | 1.20.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: crypto-common 0.1.7، generic-array 0.14.7 | https://crates.io/crates/typenum |
| `unicode-ident` | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: proc-macro2 1.0.107، syn 1.0.109، syn 2.0.119، syn 3.0.10 | https://crates.io/crates/unicode-ident |
| `url` | 2.5.9 | MIT OR Apache-2.0 | مباشرة | تحليل الروابط وتطبيعها قبل الاعتماد | https://crates.io/crates/url |
| `utf8_iter` | 1.1.0 | Apache-2.0 OR MIT | متفرعة | اعتمادية متفرعة عبر: icu_collections 2.4.0، idna 1.1.0 | https://crates.io/crates/utf8_iter |
| `utf_types` | 1.0.0 | Apache-2.0 OR MIT | متفرعة | اعتمادية متفرعة عبر: utf8_iter 1.1.0 | https://crates.io/crates/utf_types |
| `uuid` | 1.29.3 | Apache-2.0 OR MIT | مباشرة | مُعرّفات فريدة للمهام (v4) | https://crates.io/crates/uuid |
| `vcpkg` | 0.2.15 | MIT/Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: openssl-sys 0.9.118 | https://crates.io/crates/vcpkg |
| `version_check` | 0.9.5 | MIT/Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cookie 0.18.3، generic-array 0.14.7، proc-macro-error 1.0.4، proc-macro-error-attr 1.0.4 | https://crates.io/crates/version_check |
| `want` | 0.3.2 | MIT | متفرعة | اعتمادية متفرعة عبر: hyper 1.13.0 | https://crates.io/crates/want |
| `writeable` | 0.6.4 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_locale_core 2.4.0، icu_provider 2.4.0 | https://crates.io/crates/writeable |
| `xattr` | 1.7.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tar 0.4.46 | https://crates.io/crates/xattr |
| `xz2` | 0.1.7 | MIT/Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: zip 2.6.1 | https://crates.io/crates/xz2 |
| `yoke` | 0.8.4 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_collections 2.4.0، icu_provider 2.4.0، zerotrie 0.2.5، zerovec 0.11.9 | https://crates.io/crates/yoke |
| `yoke-derive` | 0.8.4 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: yoke 0.8.4 | https://crates.io/crates/yoke-derive |
| `zerocopy` | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT | متفرعة | اعتمادية متفرعة عبر: half 2.7.1، ppv-lite86 0.2.21 | https://crates.io/crates/zerocopy |
| `zerofrom` | 0.1.8 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_collections 2.4.0، icu_provider 2.4.0، yoke 0.8.4، zerotrie 0.2.5 | https://crates.io/crates/zerofrom |
| `zerofrom-derive` | 0.1.8 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: zerofrom 0.1.8 | https://crates.io/crates/zerofrom-derive |
| `zeroize` | 1.9.2 | Apache-2.0 OR MIT | متفرعة | اعتمادية متفرعة عبر: rustls-pki-types 1.16.0، zip 2.6.1 | https://crates.io/crates/zeroize |
| `zeroize_derive` | 1.5.0 | Apache-2.0 OR MIT | متفرعة | اعتمادية متفرعة عبر: zeroize 1.9.2 | https://crates.io/crates/zeroize_derive |
| `zerotrie` | 0.2.5 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_properties 2.4.0، icu_provider 2.4.0 | https://crates.io/crates/zerotrie |
| `zerovec` | 0.11.9 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: icu_collections 2.4.0، icu_locale_core 2.4.0، icu_normalizer 2.4.0، icu_properties 2.4.0 | https://crates.io/crates/zerovec |
| `zerovec-derive` | 0.11.7 | Unicode-3.0 | متفرعة | اعتمادية متفرعة عبر: zerovec 0.11.9 | https://crates.io/crates/zerovec-derive |
| `zip` | 2.6.1 | MIT | مباشرة | قراءة/فك أرشيفات zip داخل المستخرِج الآمن safe_zip_extractor | https://crates.io/crates/zip |
| `zlib-rs` | 0.6.9 | Zlib | متفرعة | اعتمادية متفرعة عبر: flate2 1.1.11 | https://crates.io/crates/zlib-rs |
| `zmij` | 1.0.23 | MIT | متفرعة | اعتمادية متفرعة عبر: serde_json 1.0.154 | https://crates.io/crates/zmij |
| `zopfli` | 0.8.4 | Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: zip 2.6.1 | https://crates.io/crates/zopfli |
| `zstd` | 0.13.6 | BSD-3-Clause | متفرعة | اعتمادية متفرعة عبر: zip 2.6.1 | https://crates.io/crates/zstd |
| `zstd-safe` | 7.4.2 | BSD-3-Clause | متفرعة | اعتمادية متفرعة عبر: zstd 0.13.6 | https://crates.io/crates/zstd-safe |
| `zstd-sys` | 2.2.0+zstd.1.6.0 | BSD-3-Clause AND BSD-2-Clause | متفرعة | اعتمادية متفرعة عبر: zstd-safe 7.4.2 | https://crates.io/crates/zstd-sys |

### 4.2 الطبقة B — رخصة قياسية من crates.io (عائلات معروفة؛ غير مُحمّلة محليًا) — 223 كرينة

| الكرينة | الإصدار | الرخصة | الدور | الغرض في AFRAIM72 | الرابط |
|---|---|---|---|---|---|
| `arbitrary` | 1.5.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: zip 2.6.1 | https://crates.io/crates/arbitrary |
| `arboard` | 3.7.0 | MIT OR Apache-2.0 | مباشرة | الوصول إلى الحافظة لـ afraim72-ui (Windows) | https://crates.io/crates/arboard |
| `atk` | 0.18.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gtk 0.18.2 | https://crates.io/crates/atk |
| `atk-sys` | 0.18.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: atk 0.18.2، gtk-sys 0.18.2 | https://crates.io/crates/atk-sys |
| `bit-set` | 0.8.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: dom_query 0.27.0 | https://crates.io/crates/bit-set |
| `bit-vec` | 0.8.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: bit-set 0.8.0 | https://crates.io/crates/bit-vec |
| `bitflags` | 1.3.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: javascriptcore-rs 1.1.2، png 0.17.16، webkit2gtk 2.0.2، webkit2gtk-sys 2.0.2 | https://crates.io/crates/bitflags |
| `block2` | 0.6.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: dispatch2 0.3.1، objc2-foundation 0.3.2، objc2-web-kit 0.3.2، tao 0.34.8 | https://crates.io/crates/block2 |
| `bytemuck` | 1.25.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: image 0.25.10 | https://crates.io/crates/bytemuck |
| `byteorder-lite` | 0.1.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: image 0.25.10 | https://crates.io/crates/byteorder-lite |
| `cairo-rs` | 0.18.5 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gdk 0.18.2، gtk 0.18.2، webkit2gtk 2.0.2 | https://crates.io/crates/cairo-rs |
| `cairo-sys-rs` | 0.18.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cairo-rs 0.18.5، gdk-sys 0.18.2، gtk-sys 0.18.2، webkit2gtk-sys 2.0.2 | https://crates.io/crates/cairo-sys-rs |
| `cesu8` | 1.1.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: jni 0.21.1 | https://crates.io/crates/cesu8 |
| `cfg-expr` | 0.15.8 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: system-deps 6.2.2 | https://crates.io/crates/cfg-expr |
| `combine` | 4.6.9 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: jni 0.21.1 | https://crates.io/crates/combine |
| `cookie` | 0.18.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: wry 0.54.4 | https://crates.io/crates/cookie |
| `core-foundation` | 0.10.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: core-graphics 0.25.0، core-graphics-types 0.2.0، security-framework 3.7.0، tao 0.34.8 | https://crates.io/crates/core-foundation |
| `core-foundation-sys` | 0.8.7 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: core-foundation 0.10.1، iana-time-zone 0.1.65، security-framework 3.7.0، security-framework-sys 2.17.0 | https://crates.io/crates/core-foundation-sys |
| `core-graphics` | 0.25.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tao 0.34.8 | https://crates.io/crates/core-graphics |
| `core-graphics-types` | 0.2.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: core-graphics 0.25.0 | https://crates.io/crates/core-graphics-types |
| `crossbeam-channel` | 0.5.17 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: muda 0.16.1، tao 0.34.8، tray-icon 0.20.1، wry 0.54.4 | https://crates.io/crates/crossbeam-channel |
| `crossbeam-utils` | 0.8.23 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: crossbeam-channel 0.5.17، zip 2.6.1 | https://crates.io/crates/crossbeam-utils |
| `crunchy` | 0.2.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: half 2.7.1 | https://crates.io/crates/crunchy |
| `cssparser` | 0.36.0 | MPL-2.0 | متفرعة | اعتمادية متفرعة عبر: dom_query 0.27.0، selectors 0.36.1 | https://crates.io/crates/cssparser |
| `cssparser-macros` | 0.6.1 | MPL-2.0 | متفرعة | اعتمادية متفرعة عبر: cssparser 0.36.0 | https://crates.io/crates/cssparser-macros |
| `derive_arbitrary` | 1.5.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: arbitrary 1.5.0 | https://crates.io/crates/derive_arbitrary |
| `derive_more` | 2.1.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: selectors 0.36.1 | https://crates.io/crates/derive_more |
| `derive_more-impl` | 2.1.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: derive_more 2.1.1 | https://crates.io/crates/derive_more-impl |
| `dirs` | 6.0.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tray-icon 0.20.1، wry 0.54.4 | https://crates.io/crates/dirs |
| `dirs-sys` | 0.5.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: dirs 6.0.0 | https://crates.io/crates/dirs-sys |
| `dispatch2` | 0.3.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: objc2-core-foundation 0.3.2، objc2-core-graphics 0.3.2، tao 0.34.8 | https://crates.io/crates/dispatch2 |
| `dlopen2` | 0.8.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tao 0.34.8 | https://crates.io/crates/dlopen2 |
| `dlopen2_derive` | 0.4.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: dlopen2 0.8.2 | https://crates.io/crates/dlopen2_derive |
| `dpi` | 0.1.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: muda 0.16.1، tao 0.34.8، wry 0.54.4 | https://crates.io/crates/dpi |
| `dtoa` | 1.0.11 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: dtoa-short 0.3.5 | https://crates.io/crates/dtoa |
| `dunce` | 1.0.5 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: wry 0.54.4 | https://crates.io/crates/dunce |
| `fastrand` | 2.5.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: phf_generator 0.13.1، tempfile 3.27.0 | https://crates.io/crates/fastrand |
| `fdeflate` | 0.3.7 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: png 0.17.16، png 0.18.1 | https://crates.io/crates/fdeflate |
| `field-offset` | 0.3.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gtk 0.18.2 | https://crates.io/crates/field-offset |
| `foreign-types` | 0.5.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: core-graphics 0.25.0 | https://crates.io/crates/foreign-types |
| `foreign-types-macros` | 0.2.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: foreign-types 0.5.0 | https://crates.io/crates/foreign-types-macros |
| `foreign-types-shared` | 0.3.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: foreign-types 0.5.0 | https://crates.io/crates/foreign-types-shared |
| `futures-executor` | 0.3.34 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: glib 0.18.5 | https://crates.io/crates/futures-executor |
| `futures-macro` | 0.3.34 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: futures-util 0.3.34 | https://crates.io/crates/futures-macro |
| `gdk` | 0.18.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gdkx11 0.18.2، gtk 0.18.2، webkit2gtk 2.0.2 | https://crates.io/crates/gdk |
| `gdk-pixbuf` | 0.18.5 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gdk 0.18.2، gtk 0.18.2 | https://crates.io/crates/gdk-pixbuf |
| `gdk-pixbuf-sys` | 0.18.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gdk-pixbuf 0.18.5، gdk-sys 0.18.2، gtk-sys 0.18.2 | https://crates.io/crates/gdk-pixbuf-sys |
| `gdk-sys` | 0.18.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gdk 0.18.2، gdkwayland-sys 0.18.2، gdkx11-sys 0.18.2، gtk-sys 0.18.2 | https://crates.io/crates/gdk-sys |
| `gdkwayland-sys` | 0.18.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tao 0.34.8 | https://crates.io/crates/gdkwayland-sys |
| `gdkx11` | 0.18.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: wry 0.54.4 | https://crates.io/crates/gdkx11 |
| `gdkx11-sys` | 0.18.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gdkx11 0.18.2، tao 0.34.8 | https://crates.io/crates/gdkx11-sys |
| `gio` | 0.18.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gdk 0.18.2، gdk-pixbuf 0.18.5، gdkx11 0.18.2، gtk 0.18.2 | https://crates.io/crates/gio |
| `gio-sys` | 0.18.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gdk-pixbuf-sys 0.18.0، gdk-sys 0.18.2، gio 0.18.4، glib 0.18.5 | https://crates.io/crates/gio-sys |
| `glib` | 0.18.5 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: atk 0.18.2، cairo-rs 0.18.5، gdk 0.18.2، gdk-pixbuf 0.18.5 | https://crates.io/crates/glib |
| `glib-macros` | 0.18.5 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: glib 0.18.5 | https://crates.io/crates/glib-macros |
| `glib-sys` | 0.18.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: atk-sys 0.18.2، cairo-sys-rs 0.18.2، gdk-pixbuf-sys 0.18.0، gdk-sys 0.18.2 | https://crates.io/crates/glib-sys |
| `gobject-sys` | 0.18.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: atk-sys 0.18.2، gdk-pixbuf-sys 0.18.0، gdk-sys 0.18.2، gdkwayland-sys 0.18.2 | https://crates.io/crates/gobject-sys |
| `gtk` | 0.18.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: libappindicator 0.9.0، muda 0.16.1، tao 0.34.8، webkit2gtk 2.0.2 | https://crates.io/crates/gtk |
| `gtk-sys` | 0.18.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gtk 0.18.2، libappindicator 0.9.0، libappindicator-sys 0.9.0، webkit2gtk 2.0.2 | https://crates.io/crates/gtk-sys |
| `gtk3-macros` | 0.18.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gtk 0.18.2 | https://crates.io/crates/gtk3-macros |
| `half` | 2.7.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tiff 0.11.3 | https://crates.io/crates/half |
| `heck` | 0.4.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: glib-macros 0.18.5 | https://crates.io/crates/heck |
| `heck` | 0.5.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: system-deps 6.2.2 | https://crates.io/crates/heck |
| `html5ever` | 0.38.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: dom_query 0.27.0 | https://crates.io/crates/html5ever |
| `iana-time-zone-haiku` | 0.1.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: iana-time-zone 0.1.65 | https://crates.io/crates/iana-time-zone-haiku |
| `image` | 0.25.10 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: arboard 3.7.0 | https://crates.io/crates/image |
| `javascriptcore-rs` | 1.1.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: webkit2gtk 2.0.2، wry 0.54.4 | https://crates.io/crates/javascriptcore-rs |
| `javascriptcore-rs-sys` | 1.1.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: javascriptcore-rs 1.1.2، webkit2gtk-sys 2.0.2 | https://crates.io/crates/javascriptcore-rs-sys |
| `jni` | 0.21.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tao 0.34.8، wry 0.54.4 | https://crates.io/crates/jni |
| `jni-sys` | 0.3.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: jni 0.21.1، ndk 0.9.0، ndk-sys 0.6.0+11769913 | https://crates.io/crates/jni-sys |
| `jni-sys` | 0.4.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: jni-sys 0.3.1 | https://crates.io/crates/jni-sys |
| `js-sys` | 0.3.107 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: chrono 0.4.45، getrandom 0.3.4، iana-time-zone 0.1.65، reqwest 0.12.28 | https://crates.io/crates/js-sys |
| `keyboard-types` | 0.7.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: muda 0.16.1 | https://crates.io/crates/keyboard-types |
| `libloading` | 0.7.4 | ISC | متفرعة | اعتمادية متفرعة عبر: libappindicator-sys 0.9.0 | https://crates.io/crates/libloading |
| `lock_api` | 0.4.14 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: parking_lot 0.12.5 | https://crates.io/crates/lock_api |
| `markup5ever` | 0.38.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: html5ever 0.38.0 | https://crates.io/crates/markup5ever |
| `memoffset` | 0.9.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: field-offset 0.3.6 | https://crates.io/crates/memoffset |
| `miniz_oxide` | 0.8.9 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: png 0.17.16، png 0.18.1 | https://crates.io/crates/miniz_oxide |
| `muda` | 0.16.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tray-icon 0.20.1 | https://crates.io/crates/muda |
| `ndk` | 0.9.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tao 0.34.8، wry 0.54.4 | https://crates.io/crates/ndk |
| `ndk-context` | 0.1.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tao 0.34.8 | https://crates.io/crates/ndk-context |
| `ndk-sys` | 0.6.0+11769913 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: ndk 0.9.0، tao 0.34.8 | https://crates.io/crates/ndk-sys |
| `new_debug_unreachable` | 1.0.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: selectors 0.36.1، string_cache 0.9.0، tendril 0.5.1 | https://crates.io/crates/new_debug_unreachable |
| `num_enum` | 0.7.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: ndk 0.9.0 | https://crates.io/crates/num_enum |
| `num_enum_derive` | 0.7.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: num_enum 0.7.6 | https://crates.io/crates/num_enum_derive |
| `objc2` | 0.6.5 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: arboard 3.7.0، block2 0.6.2، dispatch2 0.3.1، muda 0.16.1 | https://crates.io/crates/objc2 |
| `objc2-app-kit` | 0.3.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: arboard 3.7.0، muda 0.16.1، objc2-web-kit 0.3.2، tao 0.34.8 | https://crates.io/crates/objc2-app-kit |
| `objc2-core-foundation` | 0.3.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: arboard 3.7.0، muda 0.16.1، objc2-app-kit 0.3.2، objc2-core-graphics 0.3.2 | https://crates.io/crates/objc2-core-foundation |
| `objc2-core-graphics` | 0.3.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: arboard 3.7.0، objc2-app-kit 0.3.2، tray-icon 0.20.1 | https://crates.io/crates/objc2-core-graphics |
| `objc2-encode` | 4.1.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: objc2 0.6.5 | https://crates.io/crates/objc2-encode |
| `objc2-exception-helper` | 0.1.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: objc2 0.6.5 | https://crates.io/crates/objc2-exception-helper |
| `objc2-foundation` | 0.3.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: arboard 3.7.0، muda 0.16.1، objc2-app-kit 0.3.2، objc2-ui-kit 0.3.2 | https://crates.io/crates/objc2-foundation |
| `objc2-io-surface` | 0.3.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: objc2-core-graphics 0.3.2 | https://crates.io/crates/objc2-io-surface |
| `objc2-ui-kit` | 0.3.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: wry 0.54.4 | https://crates.io/crates/objc2-ui-kit |
| `objc2-web-kit` | 0.3.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: wry 0.54.4 | https://crates.io/crates/objc2-web-kit |
| `option-ext` | 0.2.0 | MPL-2.0 | متفرعة | اعتمادية متفرعة عبر: dirs-sys 0.5.0 | https://crates.io/crates/option-ext |
| `pango` | 0.18.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gdk 0.18.2، gtk 0.18.2 | https://crates.io/crates/pango |
| `pango-sys` | 0.18.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gdk-sys 0.18.2، gtk-sys 0.18.2، pango 0.18.3 | https://crates.io/crates/pango-sys |
| `parking_lot` | 0.12.5 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: arboard 3.7.0، string_cache 0.9.0، tao 0.34.8 | https://crates.io/crates/parking_lot |
| `parking_lot_core` | 0.9.12 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: parking_lot 0.12.5 | https://crates.io/crates/parking_lot_core |
| `phf` | 0.13.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cssparser 0.36.0، selectors 0.36.1، web_atoms 0.2.6 | https://crates.io/crates/phf |
| `phf_codegen` | 0.13.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: selectors 0.36.1، web_atoms 0.2.6 | https://crates.io/crates/phf_codegen |
| `phf_generator` | 0.13.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: phf_codegen 0.13.1، phf_macros 0.13.1، string_cache_codegen 0.6.1 | https://crates.io/crates/phf_generator |
| `phf_macros` | 0.13.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: phf 0.13.1 | https://crates.io/crates/phf_macros |
| `phf_shared` | 0.13.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: phf 0.13.1، phf_codegen 0.13.1، phf_generator 0.13.1، phf_macros 0.13.1 | https://crates.io/crates/phf_shared |
| `png` | 0.17.16 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: muda 0.16.1، tray-icon 0.20.1 | https://crates.io/crates/png |
| `png` | 0.18.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: image 0.25.10 | https://crates.io/crates/png |
| `precomputed-hash` | 0.1.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: dom_query 0.27.0، selectors 0.36.1، string_cache 0.9.0 | https://crates.io/crates/precomputed-hash |
| `proc-macro-crate` | 1.3.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gtk3-macros 0.18.2 | https://crates.io/crates/proc-macro-crate |
| `proc-macro-crate` | 2.0.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: glib-macros 0.18.5 | https://crates.io/crates/proc-macro-crate |
| `proc-macro-crate` | 3.5.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: num_enum_derive 0.7.6 | https://crates.io/crates/proc-macro-crate |
| `proc-macro-error` | 1.0.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: glib-macros 0.18.5، gtk3-macros 0.18.2 | https://crates.io/crates/proc-macro-error |
| `proc-macro-error-attr` | 1.0.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: proc-macro-error 1.0.4 | https://crates.io/crates/proc-macro-error-attr |
| `quick-error` | 2.0.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tiff 0.11.3 | https://crates.io/crates/quick-error |
| `r-efi` | 5.3.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: getrandom 0.3.4 | https://crates.io/crates/r-efi |
| `r-efi` | 6.0.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: getrandom 0.4.3 | https://crates.io/crates/r-efi |
| `raw-window-handle` | 0.6.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: ndk 0.9.0، tao 0.34.8، wry 0.54.4 | https://crates.io/crates/raw-window-handle |
| `redox_syscall` | 0.5.18 | MIT | متفرعة | اعتمادية متفرعة عبر: parking_lot_core 0.9.12 | https://crates.io/crates/redox_syscall |
| `redox_users` | 0.5.3 | MIT | متفرعة | اعتمادية متفرعة عبر: dirs-sys 0.5.0 | https://crates.io/crates/redox_users |
| `rustc-hash` | 2.1.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: selectors 0.36.1 | https://crates.io/crates/rustc-hash |
| `rustc_version` | 0.4.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: derive_more-impl 2.1.1، field-offset 0.3.6 | https://crates.io/crates/rustc_version |
| `rustversion` | 1.0.23 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: num_enum 0.7.6، wasm-bindgen 0.2.130 | https://crates.io/crates/rustversion |
| `same-file` | 1.0.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: walkdir 2.5.1 | https://crates.io/crates/same-file |
| `schannel` | 0.1.30 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: native-tls 0.2.18 | https://crates.io/crates/schannel |
| `scopeguard` | 1.2.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: lock_api 0.4.14 | https://crates.io/crates/scopeguard |
| `security-framework` | 3.7.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: native-tls 0.2.18 | https://crates.io/crates/security-framework |
| `security-framework-sys` | 2.17.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: native-tls 0.2.18، security-framework 3.7.0 | https://crates.io/crates/security-framework-sys |
| `selectors` | 0.36.1 | MPL-2.0 | متفرعة | اعتمادية متفرعة عبر: dom_query 0.27.0 | https://crates.io/crates/selectors |
| `semver` | 1.0.28 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: rustc_version 0.4.1 | https://crates.io/crates/semver |
| `serde_spanned` | 0.6.9 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: toml 0.8.2، toml_edit 0.20.2 | https://crates.io/crates/serde_spanned |
| `servo_arc` | 0.4.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: selectors 0.36.1 | https://crates.io/crates/servo_arc |
| `siphasher` | 1.0.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: phf_shared 0.13.1 | https://crates.io/crates/siphasher |
| `soup3` | 0.5.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: webkit2gtk 2.0.2، wry 0.54.4 | https://crates.io/crates/soup3 |
| `soup3-sys` | 0.5.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: soup3 0.5.0، webkit2gtk-sys 2.0.2 | https://crates.io/crates/soup3-sys |
| `string_cache` | 0.9.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: web_atoms 0.2.6 | https://crates.io/crates/string_cache |
| `string_cache_codegen` | 0.6.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: web_atoms 0.2.6 | https://crates.io/crates/string_cache_codegen |
| `syn` | 1.0.109 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: proc-macro-error 1.0.4 | https://crates.io/crates/syn |
| `system-deps` | 6.2.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: atk-sys 0.18.2، cairo-sys-rs 0.18.2، gdk-pixbuf-sys 0.18.0، gdk-sys 0.18.2 | https://crates.io/crates/system-deps |
| `tao` | 0.34.8 | MIT OR Apache-2.0 | مباشرة | النافذة وحلقة الأحداث لواجهة afraim72-ui (Windows) | https://crates.io/crates/tao |
| `tao-macros` | 0.1.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tao 0.34.8، wry 0.54.4 | https://crates.io/crates/tao-macros |
| `target-lexicon` | 0.12.16 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cfg-expr 0.15.8 | https://crates.io/crates/target-lexicon |
| `tempfile` | 3.27.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: native-tls 0.2.18 | https://crates.io/crates/tempfile |
| `tendril` | 0.5.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: dom_query 0.27.0، markup5ever 0.38.0 | https://crates.io/crates/tendril |
| `thiserror` | 1.0.69 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: cairo-rs 0.18.5، gio 0.18.4، glib 0.18.5، jni 0.21.1 | https://crates.io/crates/thiserror |
| `thiserror` | 2.0.21 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: muda 0.16.1، redox_users 0.5.3، tray-icon 0.20.1، webview2-com-sys 0.38.2 | https://crates.io/crates/thiserror |
| `thiserror-impl` | 1.0.69 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: thiserror 1.0.69 | https://crates.io/crates/thiserror-impl |
| `thiserror-impl` | 2.0.21 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: thiserror 2.0.21 | https://crates.io/crates/thiserror-impl |
| `tiff` | 0.11.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: image 0.25.10 | https://crates.io/crates/tiff |
| `time-macros` | 0.2.32 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: time 0.3.55 | https://crates.io/crates/time-macros |
| `toml` | 0.8.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: system-deps 6.2.2 | https://crates.io/crates/toml |
| `toml_datetime` | 0.6.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: proc-macro-crate 2.0.2، toml 0.8.2، toml_edit 0.19.15، toml_edit 0.20.2 | https://crates.io/crates/toml_datetime |
| `toml_datetime` | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: toml_edit 0.25.21+spec-1.1.0 | https://crates.io/crates/toml_datetime |
| `toml_edit` | 0.19.15 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: proc-macro-crate 1.3.1 | https://crates.io/crates/toml_edit |
| `toml_edit` | 0.20.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: proc-macro-crate 2.0.2، toml 0.8.2 | https://crates.io/crates/toml_edit |
| `toml_edit` | 0.25.21+spec-1.1.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: proc-macro-crate 3.5.0 | https://crates.io/crates/toml_edit |
| `toml_parser` | 1.1.7+spec-1.1.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: toml_edit 0.25.21+spec-1.1.0 | https://crates.io/crates/toml_parser |
| `tray-icon` | 0.20.1 | MIT OR Apache-2.0 | مباشرة | أيقونة صينية النظام لـ afraim72-ui (Windows) | https://crates.io/crates/tray-icon |
| `unicode-segmentation` | 1.13.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: keyboard-types 0.7.0، tao 0.34.8 | https://crates.io/crates/unicode-segmentation |
| `version-compare` | 0.2.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: system-deps 6.2.2 | https://crates.io/crates/version-compare |
| `walkdir` | 2.5.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: jni 0.21.1 | https://crates.io/crates/walkdir |
| `wasi` | 0.11.1+wasi-snapshot-preview1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: getrandom 0.2.17، mio 1.2.5 | https://crates.io/crates/wasi |
| `wasm-bindgen` | 0.2.130 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: chrono 0.4.45، getrandom 0.3.4، iana-time-zone 0.1.65، js-sys 0.3.107 | https://crates.io/crates/wasm-bindgen |
| `wasm-bindgen-futures` | 0.4.80 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: reqwest 0.12.28 | https://crates.io/crates/wasm-bindgen-futures |
| `wasm-bindgen-macro` | 0.2.130 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: wasm-bindgen 0.2.130 | https://crates.io/crates/wasm-bindgen-macro |
| `wasm-bindgen-macro-support` | 0.2.130 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: wasm-bindgen-macro 0.2.130 | https://crates.io/crates/wasm-bindgen-macro-support |
| `wasm-bindgen-shared` | 0.2.130 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: wasm-bindgen 0.2.130، wasm-bindgen-macro-support 0.2.130 | https://crates.io/crates/wasm-bindgen-shared |
| `web-sys` | 0.3.107 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: reqwest 0.12.28 | https://crates.io/crates/web-sys |
| `webkit2gtk` | 2.0.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: wry 0.54.4 | https://crates.io/crates/webkit2gtk |
| `webkit2gtk-sys` | 2.0.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: webkit2gtk 2.0.2، wry 0.54.4 | https://crates.io/crates/webkit2gtk-sys |
| `webview2-com` | 0.38.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: wry 0.54.4 | https://crates.io/crates/webview2-com |
| `webview2-com-macros` | 0.8.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: webview2-com 0.38.2 | https://crates.io/crates/webview2-com-macros |
| `webview2-com-sys` | 0.38.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: webview2-com 0.38.2 | https://crates.io/crates/webview2-com-sys |
| `weezl` | 0.1.12 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tiff 0.11.3 | https://crates.io/crates/weezl |
| `winapi` | 0.3.9 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: dlopen2 0.8.2، gio-sys 0.18.1، libloading 0.7.4 | https://crates.io/crates/winapi |
| `winapi-i686-pc-windows-gnu` | 0.4.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: winapi 0.3.9 | https://crates.io/crates/winapi-i686-pc-windows-gnu |
| `winapi-util` | 0.1.11 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: same-file 1.0.6، walkdir 2.5.1 | https://crates.io/crates/winapi-util |
| `winapi-x86_64-pc-windows-gnu` | 0.4.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: winapi 0.3.9 | https://crates.io/crates/winapi-x86_64-pc-windows-gnu |
| `windows` | 0.61.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tao 0.34.8، webview2-com 0.38.2، webview2-com-sys 0.38.2، wry 0.54.4 | https://crates.io/crates/windows |
| `windows-collections` | 0.2.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows 0.61.3 | https://crates.io/crates/windows-collections |
| `windows-core` | 0.61.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tao 0.34.8، webview2-com 0.38.2، webview2-com-sys 0.38.2، windows 0.61.3 | https://crates.io/crates/windows-core |
| `windows-core` | 0.62.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: iana-time-zone 0.1.65 | https://crates.io/crates/windows-core |
| `windows-future` | 0.2.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows 0.61.3 | https://crates.io/crates/windows-future |
| `windows-implement` | 0.60.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: webview2-com 0.38.2، windows-core 0.61.2، windows-core 0.62.2 | https://crates.io/crates/windows-implement |
| `windows-interface` | 0.59.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: webview2-com 0.38.2، windows-core 0.61.2، windows-core 0.62.2 | https://crates.io/crates/windows-interface |
| `windows-link` | 0.1.3 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows 0.61.3، windows-core 0.61.2، windows-future 0.2.1، windows-numerics 0.2.0 | https://crates.io/crates/windows-link |
| `windows-link` | 0.101.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-sys 0.101.0 | https://crates.io/crates/windows-link |
| `windows-link` | 0.2.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: chrono 0.4.45، gethostname 1.1.0، parking_lot_core 0.9.12، windows-core 0.62.2 | https://crates.io/crates/windows-link |
| `windows-numerics` | 0.2.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows 0.61.3 | https://crates.io/crates/windows-numerics |
| `windows-result` | 0.3.4 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-core 0.61.2 | https://crates.io/crates/windows-result |
| `windows-result` | 0.4.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-core 0.62.2 | https://crates.io/crates/windows-result |
| `windows-strings` | 0.4.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-core 0.61.2 | https://crates.io/crates/windows-strings |
| `windows-strings` | 0.5.1 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-core 0.62.2 | https://crates.io/crates/windows-strings |
| `windows-sys` | 0.101.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: dirs-sys 0.5.0 | https://crates.io/crates/windows-sys |
| `windows-sys` | 0.45.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: jni 0.21.1 | https://crates.io/crates/windows-sys |
| `windows-sys` | 0.59.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: muda 0.16.1، tray-icon 0.20.1 | https://crates.io/crates/windows-sys |
| `windows-sys` | 0.61.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: arboard 3.7.0، errno 0.3.15، mio 1.2.5، rustix 1.1.6 | https://crates.io/crates/windows-sys |
| `windows-targets` | 0.42.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-sys 0.45.0 | https://crates.io/crates/windows-targets |
| `windows-targets` | 0.52.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-sys 0.59.0 | https://crates.io/crates/windows-targets |
| `windows-threading` | 0.1.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-future 0.2.1 | https://crates.io/crates/windows-threading |
| `windows-version` | 0.1.7 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tao 0.34.8، wry 0.54.4 | https://crates.io/crates/windows-version |
| `windows_aarch64_gnullvm` | 0.42.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.42.2 | https://crates.io/crates/windows_aarch64_gnullvm |
| `windows_aarch64_gnullvm` | 0.52.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.52.6 | https://crates.io/crates/windows_aarch64_gnullvm |
| `windows_aarch64_msvc` | 0.42.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.42.2 | https://crates.io/crates/windows_aarch64_msvc |
| `windows_aarch64_msvc` | 0.52.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.52.6 | https://crates.io/crates/windows_aarch64_msvc |
| `windows_i686_gnu` | 0.42.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.42.2 | https://crates.io/crates/windows_i686_gnu |
| `windows_i686_gnu` | 0.52.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.52.6 | https://crates.io/crates/windows_i686_gnu |
| `windows_i686_gnullvm` | 0.52.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.52.6 | https://crates.io/crates/windows_i686_gnullvm |
| `windows_i686_msvc` | 0.42.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.42.2 | https://crates.io/crates/windows_i686_msvc |
| `windows_i686_msvc` | 0.52.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.52.6 | https://crates.io/crates/windows_i686_msvc |
| `windows_x86_64_gnu` | 0.42.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.42.2 | https://crates.io/crates/windows_x86_64_gnu |
| `windows_x86_64_gnu` | 0.52.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.52.6 | https://crates.io/crates/windows_x86_64_gnu |
| `windows_x86_64_gnullvm` | 0.42.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.42.2 | https://crates.io/crates/windows_x86_64_gnullvm |
| `windows_x86_64_gnullvm` | 0.52.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.52.6 | https://crates.io/crates/windows_x86_64_gnullvm |
| `windows_x86_64_msvc` | 0.42.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.42.2 | https://crates.io/crates/windows_x86_64_msvc |
| `windows_x86_64_msvc` | 0.52.6 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: windows-targets 0.52.6 | https://crates.io/crates/windows_x86_64_msvc |
| `winnow` | 0.5.40 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: toml_edit 0.19.15، toml_edit 0.20.2 | https://crates.io/crates/winnow |
| `winnow` | 1.0.5 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: toml_edit 0.25.21+spec-1.1.0، toml_parser 1.1.7+spec-1.1.0 | https://crates.io/crates/winnow |
| `wry` | 0.54.4 | MIT OR Apache-2.0 | مباشرة | WebView لواجهة afraim72-ui (Windows) | https://crates.io/crates/wry |
| `x11` | 2.21.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: gdkx11 0.18.2، gdkx11-sys 0.18.2، libxdo-sys 0.11.0 | https://crates.io/crates/x11 |
| `x11-dl` | 2.21.0 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: tao 0.34.8، wry 0.54.4 | https://crates.io/crates/x11-dl |
| `x11rb` | 0.13.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: arboard 3.7.0 | https://crates.io/crates/x11rb |
| `x11rb-protocol` | 0.13.2 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: x11rb 0.13.2 | https://crates.io/crates/x11rb-protocol |
| `zerocopy-derive` | 0.8.66 | MIT OR Apache-2.0 | متفرعة | اعتمادية متفرعة عبر: zerocopy 0.8.66 | https://crates.io/crates/zerocopy-derive |

### 4.3 الطبقة C — حُسِمت في جولة R3-LIC (2026-12-04) — 21 كرينة (صفر غير محسوم)

**منهج الحسم (يسري على الصفوف الـ 21):** لم تُحمَّل هذه الكراتين إلى السجل المحلي (`~/.cargo/registry` خاوٍ منها)، فنُزِّلت **حزم المنشور نفسها** `.crate` من `static.crates.io` وفُحصت ثلاثية الأدلة: (1) حقل `license` في `Cargo.toml` داخل الحزمة المنشورة، (2) ملفات الرخصة الفعلية داخل الحزمة (`LICENSE*/`)، (3) استجابة `crates.io/api/v1/crates/<name>/<ver>` (الحقل `license`). وتحقق أيضًا أن sha256 لكل حزمة منزّلة **يطابق حرفيًا** حقل `checksum` في `Cargo.lock` الخاص بالمشروع — أي أن ما فُحص هو بالضبط ما يبني به المشروع (**21/21 متطابقة**، المرفق أ أدناه). الأدلة الثلاثة متطابقة في الصفوف الـ 21 كلها.

| الكرينة | الإصدار | الرخصة المحسومة (SPDX) | الدليل (R3-LIC) | الثقة |
|---|---|---|---|---|
| `android_system_properties` | 0.1.7 | MIT OR Apache-2.0 | manifest (`license="MIT OR Apache-2.0"`) + `LICENSE-APACHE` + `LICENSE-MIT` + API | عالية |
| `clipboard-win` | 5.4.3 | BSL-1.0 | manifest (`license="BSL-1.0"`) + API؛ **لا ملف LICENSE داخل الحزمة** (مسجَّل كأمانة؛ البيان من المنشِر نفسه) | عالية |
| `dom_query` | 0.27.0 | MIT | manifest + `LICENSE` («MIT License, © 2023 Mykola Humanov») + API | عالية |
| `dtoa-short` | 0.3.5 | MPL-2.0 | manifest + `LICENSE` («Mozilla Public License Version 2.0») + API | عالية |
| `error-code` | 3.4.0 | BSL-1.0 | manifest + `LICENSE` («Boost Software License – Version 1.0») + API | عالية |
| `fax` | 0.2.7 | MIT | manifest + `LICENSE` (نص MIT، «© 2021 The pdf-rs contributers») + API | عالية |
| `foldhash` | 0.2.0 | Zlib | manifest + `LICENSE` (نص zlib، «© 2024 Orson Peters») + API | عالية |
| `gethostname` | 1.1.0 | Apache-2.0 | manifest + `LICENSE` (نص Apache-2.0 كامل) + API | عالية |
| `jni-sys-macros` | 0.4.1 | MIT OR Apache-2.0 | manifest (`license="MIT OR Apache-2.0"`، من jni-rs/jni-sys) + API؛ **لا ملف LICENSE داخل الحزمة** (مسجَّل كأمانة) | عالية |
| `libappindicator` | 0.9.0 | Apache-2.0 OR MIT | manifest + `LICENSE-APACHE` + `LICENSE-MIT` + API | عالية |
| `libappindicator-sys` | 0.9.0 | Apache-2.0 OR MIT | manifest + API؛ **لا ملف LICENSE داخل الحزمة** (مسجَّل كأمانة) | عالية |
| `libredox` | 0.1.25 | MIT | manifest + `LICENSE` («MIT License, © 2023 4lDO2») + API | عالية |
| `libxdo` | 0.6.0 | MIT | manifest + `LICENSE` («The MIT License (MIT)») + API | عالية |
| `libxdo-sys` | 0.11.0 | MIT | manifest + `LICENSE` («The MIT License (MIT)») + API | عالية |
| `moxcms` | 0.8.1 | BSD-3-Clause OR Apache-2.0 | manifest + `LICENSE.md` (BSD-3-Clause، © Radzivon Bartoshyk) + `LICENSE-APACHE.md` + API | عالية |
| `pxfm` | 0.1.30 | BSD-3-Clause OR Apache-2.0 | manifest + `LICENSE.md` (BSD-3-Clause، © Radzivon Bartoshyk) + `LICENSE-APACHE.md` + API | عالية |
| `wasip2` | 1.0.4+wasi-0.2.12 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | manifest + `LICENSE-APACHE` + `LICENSE-Apache-2.0_WITH_LLVM-exception` + `LICENSE-MIT` + API | عالية |
| `web_atoms` | 0.2.6 | MIT OR Apache-2.0 | manifest + `LICENSE-APACHE` + `LICENSE-MIT` + API | عالية |
| `wit-bindgen` | 0.57.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | manifest + `LICENSE-APACHE` + `LICENSE-Apache-2.0_WITH_LLVM-exception` + `LICENSE-MIT` + API | عالية |
| `zune-core` | 0.5.4 | MIT OR Apache-2.0 OR Zlib | manifest + `LICENSE-APACHE` + `LICENSE-MIT` + `LICENSE-ZLIB` + API | عالية |
| `zune-jpeg` | 0.5.15 | MIT OR Apache-2.0 OR Zlib | manifest + `LICENSE-APACHE` + `LICENSE-MIT` + `LICENSE-ZLIB` + API | عالية |

**ملاحظات أمانة:** ثلاث حزم بلا ملف رخصة نصي داخل الحزمة (`clipboard-win`، `jni-sys-macros`، `libappindicator-sys`) حُسمت بحقل `license` من manifest المنشور + تطابق استجابة crates.io API — دليل منشِر أصيل وغير تخميني، وغياب النص مُسجَّل صراحةً. صفر كرينة بقيت «غير محسوم — لا دليل».

**المرفق أ — بصمات sha256 للحزم المفحوصة (تطابق حقل `checksum` في `Cargo.lock` للمشروع 21/21):**

| الحزمة | sha256 |
|---|---|
| android_system_properties-0.1.7.crate | 204ddd8b860c1ff4b89d3cef1d23180caa4d0c34d34c9c2b009bc441ffb94d0f |
| clipboard-win-5.4.3.crate | 052af7878466feccda12ba7a6a67d019d712f296809559b47c12c8cc196d3a9a |
| dom_query-0.27.0.crate | 521e380c0c8afb8d9a1e83a1822ee03556fc3e3e7dbc1fd30be14e37f9cb3f89 |
| dtoa-short-0.3.5.crate | cd1511a7b6a56299bd043a9c167a6d2bfb37bf84a6dfceaba651168adfb43c87 |
| error-code-3.4.0.crate | 0b5343afd4a8365a643ac588dab4cf234a190c7f6c88c9f6dd6ffe00837661b7 |
| fax-0.2.7.crate | caf1079563223d5d59d83c85886a56e586cfd5c1a26292e971a0fa266531ac5a |
| foldhash-0.2.0.crate | 77ce24cb58228fbb8aa041425bb1050850ac19177686ea6e0f41a70416f56fdb |
| gethostname-1.1.0.crate | 1bd49230192a3797a9a4d6abe9b3eed6f7fa4c8a8a4947977c6f80025f92cbd8 |
| jni-sys-macros-0.4.1.crate | 38c0b942f458fe50cdac086d2f946512305e5631e720728f2a61aabcd47a6264 |
| libappindicator-0.9.0.crate | 03589b9607c868cc7ae54c0b2a22c8dc03dd41692d48f2d7df73615c6a95dc0a |
| libappindicator-sys-0.9.0.crate | 6e9ec52138abedcc58dc17a7c6c0c00a2bdb4f3427c7f63fa97fd0d859155caf |
| libredox-0.1.25.crate | 61ff90caf6077a803a240f62fdbe88645a890bbca49ef8174c3cb0404362171d |
| libxdo-0.6.0.crate | 00333b8756a3d28e78def82067a377de7fa61b24909000aeaa2b446a948d14db |
| libxdo-sys-0.11.0.crate | db23b9e7e2b7831bbd8aac0bbeeeb7b68cbebc162b227e7052e8e55829a09212 |
| moxcms-0.8.1.crate | bb85c154ba489f01b25c0d36ae69a87e4a1c73a72631fc6c0eb6dde34a73e44b |
| pxfm-0.1.30.crate | d55d956fa96f5ec02be2e13af0e20391a5aa83d6a074e3ad368959d0fab299ea |
| wasip2-1.0.4+wasi-0.2.12.crate | b67efb37e106e55ce722a510d6b5f9c17f083e5fc79afc2badeb12cc313d9487 |
| web_atoms-0.2.6.crate | ba8b815c1b593dc0baf78dd0f4fc8fdb2de53198fb1163738093e9a311c33fb3 |
| wit-bindgen-0.57.1.crate | 1ebf944e87a7c253233ad6766e082e3cd714b5d03812acc24c318f549614536e |
| zune-core-0.5.4.crate | c1a65ee146f41cb456b005bc898af3ab1495ded4ee61ac3637103f40ccacac18 |
| zune-jpeg-0.5.15.crate | 27bc9d5b815bc103f142aa054f561d9187d191692ec7c2d1e2b4737f8dbd7296 |

### 4.4 جدار التوزيع حسب الرخصة (R3)

تصنيف الـ 415 كرينة (طبقات A + B + C بعد حسم R3-LIC) إلى جدار توزيع وفق الحكم على منتج نهائي برخصة **Apache-2.0** (منتج AFRAIM72):

| الفئة | العدد | التفصيل |
|---|---|---|
| (أ) متوافقة مع Apache-2.0 مباشرة | **410** | كل العائلات المسامحة في الجدول أدناه |
| (ب) مشروطة — copyleft ضعيف file-level (MPL-2.0) | **5** | القائمة أدناه؛ قابلة للربط دون إلزام المشروع كله |
| (ج) copyleft قوي (GPL/AGPL/LGPL بلا استثناء) | **0** | **لا يوجد أي مدخل في الجرد** |

**تفصيل الفئة (أ) — 410 حسب العائلة (SPDX الموحّد):**

| العائلة | العدد | أمثلة |
|---|---|---|
| MIT OR Apache-2.0 | 329 | tokio 1.54.1، serde 1.0.229، wry 0.54.4 (+ المُحسَمة في R3: android_system_properties، web_atoms، jni-sys-macros؛ ويشمل العدد 11 بصيغة `MIT/Apache-2.0` و11 بصيغة `Apache-2.0 OR MIT`) |
| MIT فقط | 33 | openssl-sys 0.9.118، redox_users 0.5.3، zip 2.6.1 (+ R3: dom_query، fax، libredox، libxdo، libxdo-sys) |
| Unicode-3.0 | 18 | عائلة ICU4X كاملة: icu_* (8) + zerovec/zerofrom/yoke/zerotrie/litemap/tinystr/writeable/potential_utf ومشتقاتها — رخصة مسامحة متوافقة مع Apache-2.0 |
| Apache-2.0 فقط | 4 | openssl 0.10.82، zopfli 0.8.4، sync_wrapper 1.0.2، gethostname 1.1.0 (R3) |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | 4 | rustix 1.1.6، linux-raw-sys 0.12.1، wasip2 1.0.4+wasi-0.2.12 (R3)، wit-bindgen 0.57.1 (R3) — خيار Apache-2.0 الصافي متاح دون الحاجة إلى الاستثناء |
| Unlicense OR MIT | 3 | aho-corasick 1.1.5، byteorder 1.5.1، memchr 2.8.3 |
| MIT OR Apache-2.0 OR Zlib | 3 | miniz_oxide 0.9.1، zune-core 0.5.4 (R3)، zune-jpeg 0.5.15 (R3) |
| BSD-3-Clause فقط | 3 | zstd 0.13.6، zstd-safe 7.4.2، subtle 2.6.1 |
| BSD-3-Clause OR Apache-2.0 | 2 | moxcms 0.8.1 (R3)، pxfm 0.1.30 (R3) |
| Zlib فقط | 2 | zlib-rs 0.6.9، foldhash 0.2.0 (R3) |
| BSL-1.0 (Boost) فقط | 2 | clipboard-win 5.4.3 (R3)، error-code 3.4.0 (R3) |
| مفردات مسامحة (7 كراتين) | 7 | adler2 (0BSD OR MIT OR Apache-2.0)، constant_time_eq (CC0-1.0 OR MIT-0 OR Apache-2.0)، ryu (Apache-2.0 OR BSL-1.0)، unicode-ident ((MIT OR Apache-2.0) AND Unicode-3.0)، zerocopy (BSD-2-Clause OR Apache-2.0 OR MIT)، zstd-sys (BSD-3-Clause AND BSD-2-Clause)، libloading (ISC) |

**الفئة (ب) — مشروطة (5 كراتين، كلها MPL-2.0، جميعها من طبقة B إلا dtoa-short المُحسَمة في R3):**

| الكرينة | الإصدار | كيفية الامتثال عند التوزيع الثنائي |
|---|---|---|
| `cssparser` | 0.36.0 | ربط كما هي دون تعديل مصدرها = لا التزام يتفعّل؛ يكفي الاحتفاظ بنص MPL-2.0 في إشعارات التوزيع |
| `cssparser-macros` | 0.6.1 | كما فوق |
| `selectors` | 0.36.1 | كما فوق |
| `option-ext` | 0.2.0 | كما فوق |
| `dtoa-short` | 0.3.5 (R3-LIC) | كما فوق |

> **حكم MPL-2.0:** copyleft ضعيف محصور بنطاق الملف — إن عُدّل ملف من مصادرها وجب إتاحة ذلك الملف معدّلًا فقط؛ لا يلوث بقية المشروع ولا يغيّر رخصة AFRAIM72 (Apache-2.0). الاستخدام كاعتمادية سليمة عبر Cargo يفي بالالتزام مع تضمين إشعارات MPL-2.0 الخمسة في حزمة التوزيع (ممارسة THIRD-PARTY القائمة).

**الفئة (ج) — copyleft قوي:** صفر. لا GPL ولا AGPL ولا LGPL ولا رخصة غير متوافقة واحدة ضمن الـ 415؛ **لا بدائل مطلوبة** ولا كرينة تستوجب الإزالة.

**خلاصة التوافق:** 415/415 محسومة بدليل (A: 171 من السجل المحلي · B: 223 من crates.io · C: 21 بحزمة المنشور + API في R3-LIC). جدار التوزيع أخضر أمام منتج Apache-2.0: **410 مباشرة + 5 مشروطة (MPL-2.0 file-level غير مانعة) + 0 copyleft قوي**. الالتزام التوزيعي الوحيد الإضافي: تضمين إشعارات MPL-2.0 للكراتين الخمس في وثيقة التوزيع. (ملخص مستقل: `WORK/LICENSE-WALL-R3.md`)

---

## 5) الملخص والأعداد النهائية

| البند | العدد |
|---|---|
| صفوف `BINARY-IDENTIFIED-ONLY` في الدفتر | **81** |
| ملفات ثنائية موثّقة في §2 (الصنف الأول) | **80** = 27 لقطة + 21 GIF + 21 معاينة PNG + 8 أيقونات + 2 PDF + 1 DOCX |
| من نوع png / gif / pdf / docx | **56 / 21 / 2 / 1** (مطابق للقسم F من الدفتر) |
| مجموعة artifacts البناء في §3 | **1** (`target/`) — ولا تُشحن داخل حزمة v2.10 (0/536 مدخل) |
| مدخلات `Cargo.lock` | **419** = 4 كراتين المشروع + **415 اعتمادية خارجية** |
| رخص محسومة بدليل أولي محلي (A) | **171** |
| رخص محسومة بمعرفة قياسية من crates.io (B) | **223** |
| رخص غير محسومة | ~~**21**~~ → **0** (حُسمت كلها في جولة R3-LIC — انظر §4.3) |
| رخص محسومة بحزم المنشور `.crate` + API crates.io (R3-LIC، كانت الطبقة C) | **21** |
| جدار التوزيع (R3): أ متوافقة مباشرة / ب مشروطة MPL-2.0 / ج copyleft قوي | **410 / 5 / 0** — انظر §4.4 |
| ملفات ثنائية مجهولة المصدر متبقية | **0** |

**الحكم النهائي:** صفوف الدفتر الـ 81 أُقفلت جميعها: الصنفان 1 و2 (80 ثنائيًا + المجموعة) كلها من إنتاج أدوات هذا المشروع وcargo على هذه الآلة، والصنف 3 (415 اعتمادية) موثّق الرخصة في جداول §4 — **وأُكمل في جولة R3-LIC (2026-12-04): الـ 21 غير المحسومة سابقًا حُسمت كلها بفحص حزم المنشور من static.crates.io (تطابق sha256 مع Cargo.lock 21/21) + API crates.io، فصار الجرد 415/415 محسومًا بدليل، وجدار التوزيع: 410 متوافقة مباشرة + 5 مشروطة (MPL-2.0) + 0 copyleft قوي** (انظر §4.4 و`WORK/LICENSE-WALL-R3.md`).

— أُعدّت بواسطة R2-02 (Binary Origin Auditor) · قراءة وفحص فقط؛ لم يُعدّل أي ملف منتج · الملفان الوحيدان المكتوبان: `THIRD-PARTY.md` هذا وإلحاق ملحق في `INSPECTION-LEDGER.md`.
