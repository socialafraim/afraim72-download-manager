# حكم qBittorrent-FTP — خلية «نعم» بلا مصدر وتُصحَّح إلى «لا» (طلب المالك الرابع)

**الوكيل:** SI-4 · **الجولة:** v2.10-R5 · **التاريخ:** 2026-12-05
**الموضوع:** في جدول المالك `WORK/COMPARISON-FOR-OWNER.md` السطر 12، خلية qBittorrent في صف «المحرك | FTP/FTPS» تقول **«نعم»**. الطلب: مصدر URL موثق أو تصحيح الخلية.

---

## 1) جرد المصدر الداخلي — لا يوجد أي مصدر يدعم «نعم»، والمصدر الداخلي يقول العكس

بحث شامل (`ftp` بلا حساس لحالة الأحرف) في `WORK/research-internal/` كاملًا (COMPARISON-UPDATE.md، competitor-profiles.md، fetched/، license-survey.md، clean-room-specs.md، fetch-log.md):

| الموضع | ماذا يقول فعليًا |
|---|---|
| `research-internal/COMPARISON-UPDATE.md:40` (الصف A12 «FTP / FTPS») | خلية qBittorrent = **✖** — أي أن البحث الداخلي نفسه يسجّل qBittorrent «لا» وليس «نعم» |
| `research-internal/competitor-profiles.md:24` | «**Download engine**: no standalone segmented HTTP downloader; **engine scope is BitTorrent via libtorrent**…» — ولا ترد كلمة FTP مرة واحدة في ملف qBittorrent كله (الأسطر 12–33) |
| `research-internal/fetched/qbittorrent-org.html` | **صفر** تكرار لكلمة `ftp` في نسخة الموقع الرسمي المجلوبة (جلبها مسجّل في `fetch-log.md:9`) |
| `research-internal/fetched/qbittorrent-readme.md` | **صفر** تكرار لكلمة `ftp` في README الرسمي المجلوب (`fetch-log.md:10`) |

**النتيجة:** خلية «نعم» في جدول المالك **بلا أي مصدر** في corpus البحث؛ الأرجح أنها خطأ انزلاق عمود أو حشو عند إعادة كتابة الخلايا في R2 (تنبيه ترويسة COMPARISON-FOR-OWNER.md:3 عن «الخلايا المتغيرة أُعيدت كتابتها»). بل إن المصدر الداخلي الرسمي (COMPARISON-UPDATE.md:40) يتعارض معها صراحة.

## 2) التحقق الحي من المصادر الرسمية (جلب مباشر اليوم، 2026-12-05)

1. **الموقع الرسمي `https://qbittorrent.org/`** — جُلب الآن (HTTP 200): التعريف «open-source software alternative to µTorrent» مبني على «Qt toolkit and libtorrent-rasterbar library»، وقائمة «qBittorrent Features» الرسمية الكاملة (واجهة، بحث، RSS بمرشحات، امتدادات BT: magnet/DHT/PEX/LSD/خاصة/مشفرة، WebUI، تحكم بالـtrackers/peers، إنشاء تورنت…) **لا تذكر FTP إطلاقًا** (صفر تطابق). README الرسمي يعيّن المنتج حرفيًا: «qBittorrent - A BitTorrent client in Qt».
   - URL: https://qbittorrent.org/ · وREADME: https://raw.githubusercontent.com/qbittorrent/qBittorrent/master/README.md
2. **مستودع GitHub الرسمي — طلب ميزة FTP رُفض حسمًا: `https://github.com/qbittorrent/qBittorrent/issues/12160`** («…adding other protocols (RSYNC, FTP, GIT) to web sources»). رد عضو الصيانة FranciscoPombal (2020-03-13) حرفيًا:
   > «**qBittorrent is not a general-purpose download manager, it is a BitTorrent client. Thus, it will never support downloading files with other protocols such as HTTP, FTP, rsync, etc** either natively or through any sort of plugin architecture. The extent to which qBittorrent uses/supports HTTP/FTP (via libtorrent) is limited to the strictly necessary for compliance with http://www.bittorrent.org/beps/bep_0019.html . **This does not mean qBittorrent supports HTTP/FTP downloads in general. It means qBittorrent can request data from HTTP/FTP sources as if they were a seed.**»
   ثم أُغلق التذكرة بوسم **Invalid / Not an issue**. (تذكرة ثانوية: #7344 «Auto FTP Backup» مغلقة أيضًا.)
3. **الفروق الدقيقة الوحيدة حيث يظهر «FTP» عند qBittorrent:** كـ**مصدر بذور ويب (web seed، BEP-19) داخل ملف تورنت** عبر libtorrent — أي لا يمكن لصق رابط `ftp://` في qBittorrent كتنزيل مستقل؛ FTP لا يكون إلا أحد مرايا بذور تورنت قائم. هذا ليس «دعم FTP» بمعنى جدول المقارنة (تنزيل من رابط FTP عام كما تفعل AFRAIM72/MDM/Ghost/Prism).

## 3) الحكم

**خلية «نعم» لا مسوّغ لها أي مصدر موثق — داخليًا أو خارجيًا — والمصادر الرسمية تنفيها صراحة. تُصحَّح الخلية إلى «لا».**

## 4) النص العربي المصحح (جاهز للنسخ)

خلية qBittorrent المصحّحة (صف «المحرك | FTP/FTPS» في COMPARISON-FOR-OWNER.md):

> **لا (عميل BitTorrent حصرًا — لا ينزّل روابط FTP عامة؛ لا يذكر FTP في قائمة ميزاته الرسمية، وصيانته رفض دعمه حسمًا في القضية #12160 — FTP يظهر فقط كمصدر بذور ويب BEP-19 داخل تورنت عبر libtorrent)**

وللاكتمال، الصف 12 كاملًا بعد تصحيح خلية qBittorrent فقط (بقية الخلايا كما هي — خارج نطاق هذا الطلب):

| الفئة | الميزة | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost-Downloader-3 | Prism |
|---|---|---|---|---|---|---|---|
| المحرك | FTP/FTPS | **نعم (FTP حقيقي بأدلة loopback وإنترنت: أجهزة اختبار loopback داخل ftp_client.rs — SIZE/REST/RETR — + جلسة rebex حية بايت-ببايت، sha256 مطابق لـcurl مرتين؛ stop-keep في R3: الإيقاف → Paused مع الاحتفاظ بالبايتات)** | **لا (عميل BitTorrent حصرًا — لا تنزيل FTP عام؛ FTP يظهر فقط كمصدر بذور ويب web-seed وفق BEP-19 عبر libtorrent)** | لا | ؟ | لا | لا |

## 5) ملاحظة جانبية سُجلت أثناء التدقيق (خارج نطاق الطلب، للمالك)

صف FTP في جدول المالك يختلف أيضًا عن المصدر الداخلي في خلايا أخرى: `COMPARISON-UPDATE.md:40` يسجّل MDM = ◐ (عرض شجرة FTP عبر الـgrabber دون محرك تنزيل FTP موثق) وGhost = ✅ وPrism = ✅، بينما جدول المالك يضعها «لا» الثلاثة. يوصى بإعادة مواءمة الصف كله من COMPARISON-UPDATE.md في جولة لاحقة — لم يُعدَّل هنا التزامًا بنطاق الطلب الرابع.

## 6) المصادر (URLs موثوقة)

1. https://qbittorrent.org/ — الموقع الرسمي؛ قائمة الميزات الرسمية بلا أي ذكر لـFTP (جُلب HTTP 200 بتاريخ 2026-12-05، ومطابق للنسخة المحفوظة سابقًا في `research-internal/fetched/qbittorrent-org.html`).
2. https://github.com/qbittorrent/qBittorrent/issues/12160 — تصريح الصيانة الحاسم («will never support … FTP …»؛ أُغلق Invalid) — هذا هو الدليل القاطع.
3. (تكميلي) https://www.bittorrent.org/beps/bep_0019.html — مواصفة بذور الويب BEP-19 التي يقتصر عليها أي استخدام لـHTTP/FTP داخل libtorrent؛ وhttps://raw.githubusercontent.com/qbittorrent/qBittorrent/master/README.md — «A BitTorrent client in Qt».
