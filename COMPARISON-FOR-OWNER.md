# COMPARISON-FOR-OWNER — المقارنة الكاملة (جولة v2.10-R6 · workspace 2.17.0 · 2026-12-05)

> **عربي للمالك — مطابقة للقائمة المرجعية المرفقة صفًا صفًا (115 صفًا × 8 أعمدة) وفق §29.1.** نسخة R6 = نسخة R5 صفًا صفًا مع تغييرين موضعيين بأمرك (R6-1 خلية التراي، R6-2 خلاصة الفجوات متداخلة-صفر) + سطرا الرأس الجديدان (R6-5 provenance، R6-6 الأروطية).
> **provenance كود AB-DM (أمر R6-5 — سطر واحد):** عمود AB Download Manager مبني على أرشيف الوسم **v1.11.4** المنزّل **حرفيًا من GitHub** (`codeload.github.com/amir1376/ab-download-manager/tar.gz/refs/tags/v1.11.4` — HTTP 200، 3.5MB، 1768 ملفًا قُرئت فعليًا؛ `CHANGELOG.md:17 = "## 1.11.4"` يؤكد النسخة) · **sha256:** `d3295449aea970f9851b8b48cf2d32f05418cb697dbc3fb438f907e91bd3256b` · **مساره في بيئتي:** `/home/z/my-project/afraim/WORK/r5-orders/_fetch_cache/abdm-v1.11.4.tar.gz` · والجرد الكامل مرفق لك: `r5-orders/ab-dm-idm-columns.md` (نسخة المالك: `download/R6/r5-orders/ab-dm-idm-columns.md`).
> **الأروطية (أمر R6-6 — سطر واحد):** **14-EXTENSION-2.6.0 هي شجرة الشحن** (manifest 2.6.0 — على القرص `14-EXTENSION-2.6.0/{chrome,firefox}` في جذر الحزمة ومطابقة `RUST/installer/extension/2.6.0/`)؛ **12-EXTENSION-MV3 أرشيف تاريخي لا يُشحن** (سجل قراءته في INSPECTION-LEDGER فقط).
> **الأعمدة:** AFRAIM72 (الحالة المقاس اليوم بدليل) · qBittorrent · MisterDM · Ezoo · Ghost-Downloader-3 · Prism (من corpus البحث الداخلي research-internal/COMPARISON-UPDATE.md — 60 صفًا، كل خلية بمعرف صفها A1..E13) · **AB Download Manager 1.11.4** (من الكود المصدري الفعلي — أرشيف الوسم v1.11.4، 1768 ملفًا قُرئت فعليًا؛ كل خلية بملف:سطر) · **IDM** (من التوثيق الرسمي فقط: features.html / news.html / download.html / privacy.html).
> **قواعد الصدق:** «؟» = غير موثق لدى الخصم في المصادر المجلبة — لا غياب مؤكد. خلايا AB-DM بـ«لا» مسندة ببحث grep في الشجرة المصدرية (صفر نتائج مسجل في ab-dm-idm-columns.md). خلايا IDM المغلقة المصدر تبقى «؟» على أرض الواقع.
> **المصدر التفصيلي للخلايا:** research-internal/COMPARISON-UPDATE.md (المعرفات) · r5-orders/ab-dm-idm-columns.md (ABDM/IDM 25 صفًا) · r5-orders/qbt-ftp-verdict.md (تصحيح qBT-FTP) · اختبارات السويت **712/0/2** (بوابة R6 — أساس R5: 707/0/2) المسماة أدناه.

---

## أ) المحرك — Section 4-A (الصفوف 1–24)

| # | الميزة | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost-3 | Prism | AB-DM 1.11.4 (كود) | IDM (وثائق) |
|---|---|---|---|---|---|---|---|---|---|
| 1 | HTTP متعدد الاتصالات (حتى 64) | **نعم — حتى 64 مقاسة حيًا** (R1 e2e: 6,291,456B/1.59s بـ8 أجزاء sha مطابق؛ segment tests) | ✖ (A1) | ✅ (A1) | ✅ حتى 32 (A1) | ✅ (A1) | ✅ حتى 32 (A1) | نعم — 8 خيوط افتراضي `HttpDownloadJob.kt:45` + `DownloadSettings.kt:17` | نعم — Dynamic Segmentation (features) |
| 2 | استكمال Range + سقوط 200 بتقطيع | **نعم مُثبتة** (R1 windowed/open-ended tests) | ✖ (A1) | ✅ (A1) | ✅ (A1) | ✅ (A1) | ✅ (A1) | نعم — `createRangeHeader OkHttp…Client.kt:26-28` + `resumeSupport HttpResponseInfo.kt:48-55` | نعم — Resume (features) |
| 3 | FTP/FTPS (SIZE/REST/RETR + stop-keep) | **نعم** — loopback داخل ftp_client.rs + جلسة rebex حية بايت-ببايت sha256=curl مرتين (R2) + stop-keep (R3: الإيقاف → Paused والبايتات محفوظة) | **لا — عميل BitTorrent حصرًا؛ صيانه رفض دعم FTP حسمًا (قضية #12160؛ FTP يظهر فقط web-seed BEP-19 عبر libtorrent)** [qbt-ftp-verdict §2-3] | ◐ (A12 — عرض شجرة FTP عبر grabber بلا محرك) | ✖ (A12) | ✅ (A12) | ✅ (A12) | **لا** — المحرك يسجل منزّلي HTTP وHLS فقط `HttpDownloader.kt:26-28`؛ صفر ملفات FTP | نعم — HTTP/FTP/HTTPS/MMS (features) |
| 4 | HLS (AES-128 وفق RFC 8216) | **نعم طبقة كاملة** — loopback e2e (master→media→AES→مقاطع مفكوكة بايت-بماطق) + قواعد IV صحيحة + رفض SAMPLE-AES + تدوير مفاتيح (T-052) — الحي بثنائيتي yt-dlp/FFmpeg: مؤجل AR-22 بالاسم | ✖ (A13) | ؟ (A13) | ◐ (A13) | ✅ N_m3u8DL-RE (A13) | ✅ (A13) | نعم — محرك HLS كامل `HLSDownloadItem.kt:13` + `HLSDownloader.kt` | نعم — فيديو من مشغلات الويب (features) |
| 5 | DASH | مؤجل بقرار المالك (S-11) | ✖ (A14) | ؟ (A14) | ◐ (A14) | ✅ (A14) | ✅ (A14) | ؟ — لا DASH في الشجرة (بحث صفر) | ؟ |
| 6 | تحقق SHA-256 مربوط بالإكمال | **نعم** (R1 integrity + رفض باسم السبب) | ◐ تجزئة تورنت (A16) | ✅ (A16) | ◐ (A16) | ؟ (A16) | ✅ (A16) | نعم — MD5/SHA-1/256/512 `HashUtil.kt:11-14` + مُتحقق UI `BaseFileChecksumComponent.kt:86-100` | ؟ |
| 7 | sidecar checksum تلقائي (.sha256/SHA256SUMS) | **نعم (R3)** — التبني عند الإضافة `download_engine.rs:293` | ✖ | ✖ | ✖ | ✖ | ✖ | لا — حقل checksum يدوي فقط `IDownloadItem.kt:19` | ؟ |
| 8 | ترويسات checksum ناعمة (Content-MD5/x-goog/Digest) | **نعم (R3)** `engine_probe.rs:124/:142` | ✖ | ◐ | ✖ | ✖ | ✖ | لا | ؟ |
| 9 | ترويسات لكل تنزيل (referer/cookies/Basic) | **نعم (R1)** قائمة ترويسات لكل عنصر | ✖ | ◐ (C9-ذات صلة) | ◐ | ◐ (A10) | ؟ | نعم — `headers: Map<String,String>? HttpDownloadItem.kt:16`؛ الكوكيز كترويسة Cookie داخل الخريطة (جزئي) | تلقائي عبر الامتداد (privacy)؛ حقل يدوي: ؟ |
| 10 | جرة كوكيز بدوام | **نعم (R5)** — `cookie_jar.rs`: RFC 6265 domain/path match + إزالة المنتهية + سقف الإخلاد + persistence عبر SecretStore (9 اختبارات: `jar_persists_through_secret_store_round_trip` …) | ✖ | ◐ (C9) | ✅ (C9) | ✅ (C9) | ؟ | جزئي — ترويسة Cookie يدوية بلا جرة دوام | ؟ (الامتداد يجمعها تلقائيًا — privacy) |
| 11 | بروكسي عالمي + لكل عنصر | **نعم** — عالمي (R1) + لكل عنصر itemProxySet (R3) | ؟ | ✅ (A9) | ◐ (A9) | ✅ (A9) | ؟ | عام فقط — Direct/System/Manual/PAC `ProxyMode.kt:29-40` + استثناءات `Proxy.kt:10-18`؛ **لكل عنصر: لا** | نعم — ISA/FTP proxies + login (features/news) |
| 12 | Basic + Digest (RFC 2617/7616) | **نعم (R3)** — digest.rs بمتجهات RFC + wiring 401 | ✖ | ؟ | ؟ | ؟ | ؟ | Basic فقط — `Credentials.basic :57-61` + كشف 401 `:40-46`؛ **Digest: لا** (صفر كود Digest) | نعم — Digest/NTLM/Kerberos (news.html)؛ حقل يدوي: ؟ |
| 13 | حلال اعتماد (userinfo/netrc/SiteLogins) | **نعم (R4/T-048)** — عند seam الـ401 فعليًا `download_engine.rs:530` | ✖ | ؟ | ؟ | ؟ | ؟ | حقول مستخدم/كلمة مرور Basic فقط | ؟ |
| 14 | mirrors failover للتنزيل الواحد | **نعم (R3)** — probe يجرب الأساسي ثم المرايا بالترتيب | ✖ (A15) | ؟ (A15) | ✖ (A15) | ✅ (A15) | ◐ (A15) | لا — رابط واحد `HttpDownloadItem.kt:15` + صفر mirror/failover | ؟ |
| 15 | حد سرعة لكل عنصر + نوافذ المجدول + إيقاف 0-kbps حقيقي | **نعم** — R1 حد لكل عنصر + R4/T-043 نوافذ داخل tick (min-of-caps) + إيقاف نافذة-0 على السلك (صفر طلبات عمال) + FTP خارج البوابة موثق بالصدق | ✅ bandwidth scheduler (A8) | ✅ (A7/A8) | ◐ (A8) | ؟ (A8) | ✅ (A8) | نعم لكل عنصر — `speedLimit→jobThrottler HttpDownloadJob.kt:299`؛ نوافذ زمنية للسرعة: **لا** (SpeedLimitMode Disabled/Enabled/WhenBusy) | نعم — Speed Limiter + حد لكل تنزيل (news) |
| 16 | HostLimiter متعلم (429/503/403/backoff) | **نعم (R5)** — `host_limits.rs`: status_from_pump_error (429/503/403 فقط) + backoff مزدوج حتى سقف ساعة + احترام Retry-After + pump cap `pump_cap_for` (17 اختبارًا) | ✖ | ؟ | ؟ | ؟ | ؟ | ؟ — لا host-limiter في الكود | ؟ |
| 17 | تغيير URL أثناء التنزيل | **نعم (R3)** — `set_item_url :1173` + `set_url_mid_flight_redirects_the_next_start_to_the_new_url` | ✖ (A17) | ✅ (A17) | ✖ (A17) | ✅ (A17) | ✖ (A17) | لا — الرابط ثابت للعنصر | ؟ |
| 18 | استئناف عبر العمليات (checkpoint keep_plan) | **نعم (R3)** — red/green بايت-ببايت | ✖ (A3) | ✅ (A3) | ✅ (A3) | ✅ (A3) | ✅ (A3) | نعم — حفظ حالة المقاطع بقاعدة البيانات `:752 partListDb.setParts` | نعم |
| 19 | حارس القرص (statvfs → Paused لا Failed) | **نعم (R3)** — disk_guard.rs + min_free_mb | ؟ | ؟ | ؟ | ؟ | ؟ | ؟ | ؟ |
| 20 | حارس نوع المحتوى (رفض صفحة ويب بصفر بايت) | **نعم (R3)** — start يرفض text/html/xhtml | ✖ | ؟ | ؟ | ؟ | ؟ | ؟ | ؟ |
| 21 | سياسات التكرار الأربع (ask/resume/numbered/allow) | **نعم (R3)** `DuplicatePolicy :259` | ؟ | ؟ | ؟ | ؟ | ؟ | ؟ — سلوك الاستبدال افتراضي بلا سياسات معلنة | ؟ |
| 22 | إعادة محاولة تلقائية + backoff | **نعم (R5)** — host_limits observe/backoff لكل مضيف + FTP ×8 حلقات متدرجة | ؟ | ✅ | ؟ | ؟ | ؟ | ؟ — إعادة محاولة داخلية بلا سياسة معلنة | نعم (resume/retry عام) |
| 23 | التعامل مع redirects (تتبع + final_url) | **نعم ضمنيًا** — `Policy::limited(8)` في `http_transport.rs:56` و`engine_probe.rs:55`؛ final_url مسجل بالحالة | ✖ | ؟ | ؟ | ؟ | ؟ | نعم — OkHttp يتبع redirects افتراضيًا | نعم |
| 24 | open-ended يكتمل بما وصل لو قُطع الخادم | **نعم (R1)** بصدق (لا حجم مُختلق) | ✖ | ؟ | ؟ | ؟ | ؟ | نعم — مقاطع بدون Content-Length تعمل | ؟ |

## ب) الإدارة — Section 4-B (الصفوف 25–46)

| # | الميزة | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost-3 | Prism | AB-DM 1.11.4 (كود) | IDM (وثائق) |
|---|---|---|---|---|---|---|---|---|---|
| 25 | إضافة/طوابير/حالات كاملة | **نعم (R1)** — Probing/Downloading/Paused/Completed/Missing/Failed | ✅ (B1) | ✅ (B1) | ✅ (B1) | ؟ (B1) | ✅ (B1) | نعم — طوابير + ترتيب `DownloadQueue.kt:316-390` | نعم |
| 26 | add-batch مرقّم (*/{n}/{a} + step + سقف) | **نعم (R5)** — expand_batch: `*` حرفيًا بلا escape + `{n}` بpad + step + سقف 500 + الرد يصدح step/from/to/pad (`add_batch_rpc_expands_placeholders_with_step_and_cap_500`) | ✖ | ✅ (B8/B11) | ✅ (B8) | ؟ | ✅ (B8) | جزئي — Batch import + استخراج روابط نص `StringUrlExtractor.kt:6-16`؛ placeholders مرقمة: لا | ؟ |
| 27 | تصنيفات هرمية + save_roots + هجرة إعدادات | **نعم (R3)** — متعددة المستويات + SETTINGS_SCHEMA_VERSION=2 + migrate | ? (B4) | ✅ (B4) | ◐ (B4) | ؟ (B4) | ✅ (B4) | نعم — `CategoryManager.kt` + إسناد تلقائي بالامتداد؛ هرمية متداخلة: ؟ | نعم (categories) |
| 28 | tags متعددة + set_category + بحث محركي | **نعم (R3)** — tags :243 + set_item_tags :1197 + itemSetCategory + listSearch | ? (B5) | ؟ (B5) | ؟ (B5) | ؟ (B5) | ؟ (B5) | لا — صفر tags في الشجرة | ؟ |
| 29 | استعلام قائمة sort/dir/limit/offset/ids | **جزئية بصدق** — فلاتر نعم: text/category/tag/state/min_size/max_size (`ListQuery download_engine.rs:94-108`)؛ **sort/dir/limit/offset/ids: غائبة** (grep صفر) — مؤجلة بالاسم للجولة القادمة | ؟ | ؟ | ؟ | ؟ | ؟ | نعم — قوائم مفروزة بالواجهة (Ktor /queues `Endpoints.kt:49-90`) | ؟ |
| 30 | rename + move (بعد التنزيل) + rename أثناء التنزيل | **نعم** — moveRename (R2) + **pending_name أثناء التنزيل (R5)**: يُطبق فقط بعد assembly مُتحقق، التصادم يشغل numbered policy (3 اختبارات) | ✖ | ✅ (A17-ذات صلة) | ؟ | ✅ | ✖ | نعم — تحرير الاسم/المجلد من واجهة التعديل | نعم |
| 31 | أولوية الطابور (queueMove) | **نعم (R2)** | ✅ (B1) | ✅ | ✅ | ؟ | ✅ | نعم — move/moveUp/moveDown/swapOrders | طوابير مجدولة: نعم |
| 32 | فتح الملف/المجلد | **نعم (R1)** — openFile/openFolder | ? | ✅ | ✅ | ✅ | ✅ | نعم — أفعال فتح من القايمة | نعم |
| 33 | سجل التنزيلات (history) + مسح المكتمل | **غائبة بصدق في هذه الشجرة** — grep صفر لhistory/clearCompleted في browser_api/store؛ المكتملون يبقون في القائمة — مقترح مسمى | ? | ؟ | ؟ | ؟ | ؟ | لا — لا surface سجل مستقل | ؟ |
| 34 | مجدول نوافذ زمنية (alt-speed) | **نعم (R2/R4)** — schedulerGet/Set + speed_limit_now مستهلكة في tick | ◐ (B2) | ✅ (B2) | ◐ (B2) | ؟ | ✅ (B2) | نعم مجدول طوابير — `ScheduleTimes.kt:18-24` + auto start/stop jobs؛ نوافذ سرعة زمنية: لا | نعم (Scheduler) |
| 35 | RSS + مخزن قواعد كامل | **نعم** — R2 (parser/dedupe/RPCs) + R4 (rssRules CRUD/clone/export/import + ruleMatches — T-042) | ✅ الأقوى (B9/B10) | ◐ (B9/B10) | ✖ (B9) | ؟ | ✖ (B9) | لا — صفر rss/feed في الشجرة | ؟ |
| 36 | مراقبة الحافظة | **نعم (R1)** | ✖ (B7) | ✖ (B7) | ✅ (B7) | ؟ (B7) | ✅ (B7) | جزئي يدوي — Import From Clipboard `main.kt:56`؛ لا مراقبة تلقائية | ؟ |
| 37 | مجلدات مراقبة | **نعم (R5)** — `watched.rs`: ماسح دوري (interval من الإعدادات، إيقاف ب250ms slices) + استيراد a72list + rename إلى imported + seen-set مُقلم (11 اختبارًا + scanner حي في webui) — **نقطة تفوق: لا منافس HTTP يوفرها** | ? (B6) | ؟ (B6) | ؟ (B6) | ؟ (B6) | ؟ (B6) | لا — صفر watched/folder-monitor | ؟ |
| 38 | استيراد قوائم (TXT/JSON/UTF-16/نطاقات/.a72list/.ef2) | **نعم (R3/R4)** — دورة كاملة export/import idempotent | ✖ (B8) | ✅ (B8) | ✅ (B8) | ؟ | ✅ (B8) | جزئي — استيراد روابط من نص/حافظة؛ تصدير قوائم: لا | ؟ |
| 39 | trash/undo بعد الحذف | **نعم (R5)** — `trash.rs`: journal مع snapshot كامل بلا أسرار (`trash_json_never_contains_the_item_secrets`) + نافذة undo 5ث + سقف 50 + .corrupt محفوظ (11 اختبارًا + RPCs) | ✖ | ؟ | ؟ | ؟ | ؟ | لا | ؟ |
| 40 | loss_report (تفاصيل الفقد الجزئي) | **نعم (R5)** — `a_loss_report_names_the_exact_missing_byte_windows_and_honest_zeros` + lossReport RPC | ✖ | ؟ | ؟ | ؟ | ؟ | ؟ | ؟ |
| 41 | sweep-empty-dirs | **نعم (R3)** | ؟ | ؟ | ؟ | ؟ | ؟ | ؟ | ؟ |
| 42 | /sync تزايدي (revision + دلتا + removed) | **نعم (R5)** — full snapshot ثم دلتا عبر event bus + حلقة removed بسقف 500 مع truncated صادق (4 اختبارات) | ✖ | ؟ | ؟ | ؟ | ؟ | لا — REST محلي للامتداد فقط | ؟ |
| 43 | /inspect (قراءة-فقط مكتمل الحقول) | **نعم (R5)** — `inspect_item_returns_every_field_of_matrix_row_33_with_honest_nulls` | ✖ | ؟ | ؟ | ؟ | ؟ | لا — نقاط /add /queues /ping /start-headless فقط | ؟ |
| 44 | سجلات مهيكلة (seq/level/topic) + GET /log | **نعم (R5)** — `structured_log.rs`: seq رتيب + ring 2000 + فلاتر topic/level بأخطاء مسماة + **تنقية من التوكنات/كلمات السر/userinfo** (`structured_log_never_records_tokens_passwords_or_url_userinfo`) + GET /log داخل AuthGuard | ✖ | ؟ | ؟ | ؟ | ؟ | جزئي — crash.log محلي `DefinedPaths.kt:13-14` بلا استعلام | ؟ |
| 45 | on-complete hook (spawn بلا شل + placeholders) | **نعم (R3)** + **e2e حقيقي (R5)** — تنزيل فعلي → pipeline → استخراج zip/tar حقيقيين على القرص بايت-بماطق (3 اختبارات e2e_on_complete_*) | ? | ؟ | ؟ | ؟ | ؟ | ؟ — لا on-complete hooks | ؟ |
| 46 | استخراج zip/tar آمن | **نعم** — safe_zip 12 + safe_archive 10 (R4) + e2e عبر السلسلة (R5) | ? | ؟ | ؟ | ؟ | ؟ | ؟ — لا استخراج أرشيف | ؟ |

## ج) المتصفح — Section 4-C (الصفوف 47–59)

| # | الميزة | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost-3 | Prism | AB-DM 1.11.4 (كود) | IDM (وثائق) |
|---|---|---|---|---|---|---|---|---|---|
| 47 | إكستنشن Chrome MV3 + Firefox MV2 | **نعم — 2.6.0 هبطت (R5/Bند 42)**: manifest 2.6.0 للمتصفحين + a72_overlay + wake/exit + 76 فحصًا ساكنًا PASS + 4 اختبارات core (الأيقونات byte-exact) | ✖ (C1/C2) | ✅ (C1/C2) | ✅ | ✅ cat-catch | ✅ | نعم — مضيف Native مسجل للكروم والفايرفوكس `NativeMessagingManifestApplier.kt:54-73`؛ الامتضافة نفسها في مستودع منفصل | نعم — IDM integration module لكل المتصفحات (features) |
| 48 | اعتراض التنزيلات (linkFilter) | **غائبة في هذه الشجرة بصدق** — grep صفر لchrome.downloads في 2.6.0 (كانت من الخط الموازي 2.6) — مقترح مسمى | ✖ (C4) | ✅ (C4) | ✅ (C4) | ✅ (C4) | ✅ (C4) | نعم — الامتضافة تستلم عبر Ktor `/add` | نعم (تتولى التنزيلات) |
| 49 | كشف فيديو + زر overlay فوقه | **نعم (R5)** — a72_overlay.js/css في 2.6.0: shadow-DOM مغلق + isTrusted guard ×3 (فحص XR-E الساكن 76/76) | ✖ (C6) | ✅ (C6) | ؟ (C6) | ✅ (C6) | ✅ (C6) | لا — لا overlay فيديو في الشجرة | نعم |
| 50 | إطلاق التطبيق وهو مغلق (wake) | **نعم على مستوى المضيف (Linux، حي R3 بpids 32546/32581)** — من متصفح حقيقي وعلى ويندوز: **غير مُتحقق (T-026)** — سأختبره من متصفحي | ✖ | ✅ | ؟ | ؟ | ؟ | نعم — أفعال wake عبر المضيف + `/ping` probe | نعم |
| 51 | install-native-host (manifests + registry) | **نعم (R5)** — manifests + launcher قابل للتنفيذ على Linux + تقرير JSON (3 اختبارات)؛ registry HKCU على ويندوز: عبر BUILD-ON-WINDOWS (معلق عندك) | ✖ | ؟ | ؟ | ؟ | ؟ | نعم — تسجيل فعلي حتى في registry ويندوز `:54-73` | نعم |
| 52 | install-protocol afraim72:// | **نعم (R5)** — .desktop + xdg-mime + مولد regfile نقي يرفض محارف التحكم (launch_host.rs) + CLI arm | ✖ | ؟ | ؟ | ؟ | ؟ | ؟ — لا protocol handler في الشجرة | نعم (afraim72:// لا؛ بروتوكولات متصفح) |
| 53 | إشعارات المتصفح | **غائبة بصدق** — صفر chrome.notifications في 2.6.0 (grep) | ✖ | ؟ | ؟ | ؟ | ؟ | ؟ | ؟ |
| 54 | إعدادات/قواعد لكل موقع | **جزئية** — site_logins + fiCat في الإعدادات؛ قواعد UA/توصيلات لكل نطاق: مؤجلة (A10) | ✖ | ✅ (A10) | ✖ | ◐ | ✖ | لا (بصير عمومي) | ؟ |
| 55 | أمان الجسر (توكن + 401/409 + HMAC + تنقية) | **نعم** — R1 توكن + 401/409 + R4 HMAC-SHA256 اختياري (16 اختبار + RFC-4231) + تنقية كل الردود + **R5: أسرار مشفرة عند الراحة a72enc:v1 (AES-256-CBC + HMAC encrypt-then-MAC، مفتاح 0600 مربوط بالجهاز)** | — | ؟ | ؟ | ؟ | ؟ | Token (API Key) فقط — `IntegrationSettings.kt:4-8` + `ApiKeyUtil.kt:9-15`؛ **صفر HMAC** | ؟ (بروتوكول مغلق) |
| 56 | /app/exit مهذّب | **نعم (R5)** — pause_all → حفظ → إزالة pidfile → خروج 0 (اختباران + حي) | ? | ؟ | ؟ | ؟ | ؟ | ؟ — لا نقط end-app | ؟ |
| 57 | /ping حقل hidden | **نعم (R5)** — يعلن hidden بصدق بلا version/pid (`ping_route_announces_hidden_honestly_and_bridge_info_carries_it`) | — | ؟ | ؟ | ؟ | ؟ | /ping موجود `Endpoints.kt:49-90` — حقل hidden: ؟ | — |
| 58 | /add queue:true (هبط paused) | **نعم (R5)** — type-discrimination + Paused/persist/journal (`add_queue_true_lands_the_item_paused_with_a_journal_line`) | — | ؟ | ؟ | ؟ | ؟ | ؟ — /add يبدأ فورًا افتراضيًا | — |
| 59 | /add srt (سبتايتل sidecar قبل الجواب) | **نعم (R5)** — تنزيل sidecar للقرص قبل الرد + رفض non-http وpath-traversal + cap mid-body (4 اختبارات) | — | ؟ | ؟ | ؟ | ؟ | لا | — |

## د) فيديو وصوت — Section 4-D (الصفوف 60–69)

| # | الميزة | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost-3 | Prism | AB-DM 1.11.4 (كود) | IDM (وثائق) |
|---|---|---|---|---|---|---|---|---|---|
| 60 | استخراج روابط الفيديو (videoProbe) | **نعم (R2)** — probe حقيقي من yt-dlp؛ غياب الثنائي = خطأ صادق مسمى | ✖ | ؟ | ◐ | ✅ | ✅ | لا — صفر yt-dlp/استخراج مواقع (بحث صفر)؛ HLS محرك عام فقط | نعم |
| 61 | تنزيل فيديو (videoDownload) | **نعم (R2)** — `{url, format?}` يطلق التنزيل الفعلي؛ الصدق عند غياب الثنائي موثق | ✖ | ؟ | ◐ | ✅ | ✅ | لا | نعم |
| 62 | اختيار الجودة/الدقة | **نعم** — probe يعيد formats[] بارتفاع/حجم (`VideoFormat height/filesize — yt_dlp.rs:25-70`)؛ الاختيار عبر format في videoDownload | ✖ | ؟ | ◐ | ✅ | ✅ | لا — HLS بجودة واحدة للبث | نعم (جودات الفيديو) |
| 63 | صوت فقط (audio-only) | **غائبة كواجهة بصدق** — الثنائيات مؤجلة AR-14؛ fixtures تدعم السحب لكن لا تاب صوتي | ✖ | ؟ | ◐ | ✅ | ✅ | لا | نعم (MP3s) |
| 64 | ترجمات/srt | **جزئية (R5)** — srt sidecar يدوي عبر /add srt (4 اختبارات)؛ ترجمات yt-dlp من الصفحة: مؤجلة AR-14 | ✖ | ؟ | ؟ | ؟ | ؟ | لا | ؟ |
| 65 | بلاي-ليست (probe/download + فهارس صادقة) | **نعم (R4/T-044 + R5 UI)** — dlg-playlist حية (لقطات: shot-r5-playlist-*.png) + خطأ صادق «yt-dlp is not installed» ظهر حيًا | ✖ | ؟ | ؟ | ؟ | ؟ | لا — صفر playlist في الشجرة | نعم (قوائم تشغيل) |
| 66 | تخطي عناصر البلاي-ليست المنزّلة | **نعم (R5)** — `playlist_skips_already_downloaded_items_and_reports_them` | ✖ | ؟ | ؟ | ؟ | ؟ | لا | ؟ |
| 67 | FFmpeg تحويل/استخراج صوت | مؤجل AR-14 بالاسم — fixtures جاهزة (سحب stderr ~820KB مُثبت) | ✖ | ✅ مدمج | ◐ | ✅ | ✅ | لا | نعم (تحويل) |
| 68 | thumbnails + بيانات وصفية | **غائبة بصدق** (لا thumbnail في probe UI) — مقترح | ✖ | ؟ | ؟ | ؟ | ؟ | لا | ؟ |
| 69 | HLS حي بثنائيات فعلية | مؤجل AR-22 بالاسم (الطبقة كاملة + e2e loopback) | ✖ | ؟ | ◐ | ✅ | ✅ | نعم (محرك HLS مدمج) | نعم |

## هـ) الواجهة — Section 4-E (الصفوف 70–80)

| # | الميزة | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost-3 | Prism | AB-DM 1.11.4 (كود) | IDM (وثائق) |
|---|---|---|---|---|---|---|---|---|---|
| 70 | ثيمات داكن/فاتح + looks | **نعم (كِت معتمد — 14 ثيم/10 looks)** | ? (E4) | ✅ 9 + مخصصة (E4) | ؟ | ◐ (E4) | ✅ (E4) | نعم — dark/light + ألوان نظام | ؟ |
| 71 | RTL + عزل LTR | **نعم — مُثبتة باللقطات** (عزل اتجاهي حقيقي) | ? (E5) | ✅ 5 لغات معكوسة (E5) | ◐ (E5) | ؟ (E5) | ◐ (E5) | عربي متوفر ضمن 28 لغة (ar_SA) — العزل الاتجاهي: غير موثق | نعم multilingual (عربية ضمنها) |
| 72 | WebUI حية | **نعم (D9 حية — R2/R3/R5)** | ✅ (E7) | ✅ (E7) | ✖ (E7) | ؟ (E7) | ✖ (E7) | لا — REST محلي للامتداد فقط | ؟ |
| 73 | تراي مكتبي | **نعم على ويندوز — التراي الحقيقي هبط (R6-1)**: `tray_win.rs` خلف `cfg(windows)` في serve — أيقونة `Shell_NotifyIconW` من أيقونة الشحن `installer/assets/afraim72.ico` + قائمة حقيقية **إظهار/إخفاء/خروج** (إظهار = فتح واجهة UI المحلية بنقرة المستخدم فقط · إخفاء = إخفاء كونسول serve · خروج = نشر ExitRequested نفس مسار /app/exit المهذب) + 5 اختبارات نقية خضراء على لينكس (712/0/2) + 6 اختبارات قائمة/أفعال مُقفلة-تجميعًا على ويندوز كما سلفًا؛ على غير ويندوز fallback صادق **بلا تغيير** (--tray = hidden + serve.pid، لا أيقونة مُختلقة) — التحقق البصري للأيقونة على جهازك (BUILD-ON-WINDOWS.ps1) | ? (E1) | ✅ (E1) | ؟ | ؟ | ؟ | ؟ — لا tray في شجرة الكود | ؟ |
| 74 | كل عنصر بوظيفة فعلية | **نعم — تدقيق R5: 229 real / 94 مؤجل-صادق / 0 ميت من 323 عنصرًا ساكنًا** (button-audit R5-TR-D-E2؛ أساس R2 كان 156/35 على نمط أضيق — غير قابل للمقارنة 1:1 والنمط هو وحدة المقارنة) | نعم | ؟ | ؟ | ؟ | ؟ | نعم (تطبيق حقيقي) | نعم |
| 75 | قوائم سياق | **نعم (كِت)** — قايمة سياق داخل الواجهة (contextmenu ×1 موثق في index.html) | ؟ | ؟ | ؟ | ؟ | ؟ | نعم (قايم يمين قياسي للتطبيقات) | نعم |
| 76 | اختصارات لوحة المفاتيح | **غائبة بصدق** — صفر keyboard-shortcut wiring في الكِت (grep) — مقترح | ؟ | ✅ (E12) | ؟ | ؟ | ؟ | نعم (قياسية) | نعم |
| 77 | إتاحة accessibility | **غائبة بصدق** — صفر aria-label (grep) — أُجلت E12 سلفًا بقرار | ؟ | ✅ (E12) | ؟ | ؟ | ؟ | ؟ | ؟ |
| 78 | حالات فارغة/تحميل/خطأ | **نعم (كِت)** — شاشات Empty + offline bars + أخطاء حية (اللقطة: خطأ yt-dlp الصادق داخل dlg-playlist) | نعم | ؟ | ؟ | ؟ | ؟ | نعم | نعم |
| 79 | اللغات المتعددة (8 لغات) | **جزئية بصدق (S-08)** — strings_data موجودة؛ packs المولدة غائبة عن الشجرة | ✅ ~70 (E6) | ✅ 87 (E6) | ◐ 8 (E6) | ◐ (E6) | ◐ 13 (E6) | نعم — 28 لغة `resources/locales/*.properties` (بينها ar_SA) | نعم (features:304-308) |
| 80 | إشعارات سطح المكتب | **غائبة بصدق في هذه الشجرة** (لا Notification surface) — مقترح مسمى | ؟ | ؟ | ؟ | ؟ | ؟ | ؟ — لا إشعارات سطح مكتب | ؟ |

## و) متقدم — Section 4-F (الصفوف 81–93)

| # | الميزة | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost-3 | Prism | AB-DM 1.11.4 (كود) | IDM (وثائق) |
|---|---|---|---|---|---|---|---|---|---|
| 81 | إحصاءات /stats | **نعم (R3)** — session_stats + statsGet بعدادات صادقة | ؟ | ؟ | ؟ | ؟ | ؟ | لا | ؟ |
| 82 | الوضع المحمول | **artifacts جاهزة** — البناء النهائي على ويندوز معلق عندك | ✖ | ✅ (E13-ذات صلة) | ✖ | ؟ | ✅ | نعم — `PortableUtil.kt:6-52` (مجلد بجانب التثبيت أو .portable بمسار مخصص) | لا — مثبت فقط (download.html) |
| 83 | مثبت Windows (Inno) + SHA256SUMS | **artifacts + AFRAIM72.iss + سكربت v3 جاهزة** — iscc/Authenticode على ويندوز معلق (سأشغله وأرسل WINDOWS-RUN-REPORT.txt) | ✅ | ✅ SignPath (E13) | ✅ (E13) | ✅ (E13) | ✅ NSIS/MSI/deb/rpm (E13) | نعم (مثبت سطح مكتب) | نعم |
| 84 | توقيع Authenticode OV | معلق على تزويد المالك | ✖ | ✅ | ؟ | ؟ | ؟ (SHA256SUMS) | ؟ (توقيع releases) | نعم (موقّع رقميًا) |
| 85 | نسخ احتياطي/استعادة إعدادات | **غائبة بصدق** (grep صفر backup/export_settings) — مقترح مسمى | ؟ | ؟ | ؟ | ؟ | ؟ | ؟ — لا backup/restore في الشجرة | ؟ |
| 86 | تحديث تلقائي + توقيع Ed25519 | **جزئية** — updater JS حقيقي؛ النواة غير مستدعاة؛ Ed25519 مخطط D14 (AR-23 مقسوم) | ؟ | ✅ | ✅ | ✅ | ✅ | نعم — فحص GitHub Releases API `GithubUpdateChecker.kt:17-46` | نعم |
| 87 | صفر-telemetry (F-045) | **ثابت — نقطة تفوع معلنة** | ؟ | ؟ | ؟ | ؟ | ؟ | لا تيليمتري معروف — الشبكة خارج التنزيل = فحص تحديث فقط (صف 25 من ABDM/IDM) | ادعاء الشركة «NO SPYWARE» (privacy) — مغلق المصدر: غير قابل للتحقق ⇒ ؟ |
| 88 | MCP server (JSON-RPC stdio) | **نعم (R1)** — --mcp حقيقي | ✖ | ✅ (E11) | ✖ | ؟ | ✅ (E11) | لا — صفر MCP | ؟ |
| 89 | إدارة عن بعد (WebUI من متصفح آخر) | **نعم** — WebUI كامل | ✅ (E7) | ✅ (E7) | ✖ | ؟ | ✖ | لا | ؟ |
| 90 | crash reports | **نعم** — crash_reports.rs + `report_writes_and_prunes` | ؟ | ؟ | ؟ | ؟ | ؟ | نعم — crash.log + معالج استثناءات عام `GlobalAppExceptionHandler.kt:128-160` + صفحة أعطال أندرويد | ؟ |
| 91 | power guard (حارس الطاقة) | **نعم** — SetThreadExecutionState أثناء التجميع + `guard_calls_never_panic_and_report_honestly` | ؟ | ؟ | ؟ | ؟ | ؟ | ؟ | ؟ |
| 92 | token-file للCLI + أمر serve | **نعم (R3/R5)** — AFRAIM72_BRIDGE_TOKEN_FILE + serve بpidfile/hidden/tray صادق (6+2 اختبارات) | ؟ | ✅ --headless (E8) | ✖ | ؟ | ✖ | جزئي — endpoint /start-headless-download موجود؛ serve دائم كخدمة: ؟ | ؟ |
| 93 | النشر في المتاجر (CWS/AMO) | **معلق — بانتظار حسابات المالك (S-06)** | ✖ (C3) | ✅ (C3) | ؟ (C3) | ؟ | ◐ (C3) | الامتضافة في مستودع منفصل — المتجر: ؟ | نعم |

## ز) تورنت — (الصفوف 94–103)

| # | الميزة | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost-3 | Prism | AB-DM 1.11.4 (كود) | IDM (وثائق) |
|---|---|---|---|---|---|---|---|---|---|
| 94 | محرك أول-طرف (bencode/wire/DHT) | **نعم (D6)** — محرك أصلي بلا برنامج مساعد | ✅ libtorrent | ✅ librqbit | ✖ (D1) | ✅ libtorrent | ✅ | **لا** — صفر torrent/bittorrent/magnet (بحث صفر) | **لا** — لا ذكر تورنت (features/news) |
| 95 | مدير حي + 7 RPCs | **نعم (R2)** — state/أقران/تتبع/recheck/remove | ✅ | ؟ (D8) | ✖ | ؟ | ؟ | لا | لا |
| 96 | DHT متقارب (BEP-5 تكراري) | **نعم (R4) + حيًا**: converged=true peers=288 nodes=21 rounds=7 K=8/α=3 | ✅ (D2) | ؟ (D2) | ✖ (D2) | ؟ (D2) | ؟ (D2) | لا | لا |
| 97 | PeX (BEP-11) | **وحدة كاملة — الدمج الإنتاجي موثق بصدق غير مدموج** (لا مستدعٍ إنتاجي بعد — الخلية تبقى بهذا الصدق حتى يهبط الاستدعاء) | ✅ (D2) | ؟ | ✖ | ؟ | ؟ | لا | لا |
| 98 | UDP tracker (BEP-15) | **نعم (R4) حيًا + مدمج في المدير**: seeders=309/200 قرينًا + status=announced | ✅ | ؟ | ✖ | ؟ | ؟ | لا | لا |
| 99 | توافق عميل حقيقي | **مثبت** — سرب loopback ضد libtorrent 2.1.3 حقيقي: 4/4 قطع SHA-256 مطابق | ✅ | ؟ | ✖ | ؟ | ؟ | لا | لا |
| 100 | قطعة من قرين إنترنت حقيقي | **أقران لم يتاحوا بعد** — 8 محاولات طازجة: 7 timeout + 1 reset بعد المصافحة (أقران ميتون/NAT — الشائع في مدخلات قديمة)؛ **الضابط المقاس (R5-D11): TCP الصادر للمنافذ غير القياسية مفتوح 6/6 (455/448/203/8/206/732ms) — لا جدار بيئي**؛ يُقاس النهائي على جهازك المفتوح (examples/live_r4.rs جاهزة) | ✅ | — | ✖ | — | — | لا | لا |
| 101 | **تنزيل متعدد الملفات** | **نعم (R5)** — فجوة Sintel أُغلقت: `torrent_files.rs` (safe_join يرفض traversal/symlink/ازدواج/تصادم، flush يكتب layout كامل، read_piece يمتد عبر ملفين — قطعة 1 تمتد alpha+beta بايت-بماطق) + set_files_priority + skip محترم + سرب loopback بـlibtorrent متعدد الملفات (ملفان SHA-256 MATCH + skip/unskip) + recheck بعد الحذف يسمي الملف الناقص وينقاه بالاستعادة | ✅ (D3) | ✅ (D3) | ✖ (D3) | ✅ (D3) | ؟ (D3) | لا (لا تورنت أصلًا) | لا |
| 102 | sequential/أولوية تشغيل/بروكسي أقران | تصميم جاهز (D13) — غير منفذ | ✅ (D7) | ✅ (D7) | ✖ | ؟ | ؟ | لا | ؟ |
| 103 | magnet metadata عبر الإنترنت | **جزئية** — loopback نعم؛ حيًا فشل مسبب موثق (سياسة تتبع + أقران) | ✅ | ؟ | ✖ | ؟ | ؟ | لا | لا |

## ح) منصات وتوزيع — (الصفوف 104–109)

| # | الميزة | AFRAIM72 | qBittorrent | MDM | Ezoo | Ghost-3 | Prism | AB-DM 1.11.4 (كود) | IDM (وثائق) |
|---|---|---|---|---|---|---|---|---|---|
| 104 | Windows 10/11 | **غير مُتحقق بصدق** — BUILD-ON-WINDOWS.ps1 v3 (fmt/clippy/portable/SHA256SUMS ذاتي-التحقق) جاهز؛ سأشغله وأرسل التقرير — تبقى الخلية هكذا حتىئذ | ✅ | ✅ | ✅ | ✅ | ✅ | نعم (تطبيق سطح مكتب) | نعم |
| 105 | Linux (CLI/WebUI) | **متحقق** — 707/0/2 + جلسات حية (FTP rebex/DHT/UDP-tracker/wake/serve) | ✅ | ✅ | ✖ | ؟ | ✅ | نعم (Kotlin Multiplatform) | لا |
| 106 | Linux AppImage/deb/rpm | prepared-not-verified | ؟ | ؟ | ✖ | ؟ | ؟ | نعم (DEB/RPM حزم رسمية) | لا |
| 107 | macOS dmg | prepared-not-verified | ✅ | ✅ | ✖ | ✖ | ✅ | ؟ — لا dmg معلن في المستودع | لا |
| 108 | Android apk | not started | ✅ | ✖ | ✖ | ✖ | ✖ | نعم — تطبيق أندرويد في نفس المستودع (`android/…/CrashReportActivity.kt` إلخ) | ؟ |
| 109 | الحزم: setup.exe/portable zip | artifacts جاهزة (zip portables بSHA256SUMS 19 مدخلًا OK) | ✅ | ✅ | ✅ | ✅ | ✅ | نعم | نعم |

## ط) ميزاتنا الفريدة — تُعرض كتفوق بالقياس (الصفوف 110–115)

| # | الميزة | AFRAIM72 (الدليل) | ملاحظة المنافسين |
|---|---|---|---|
| 110 | MCP server | **نعم (--mcp حقيقي R1)** | qBT ✖ · MDM ✅ (E11) · Ezoo ✖ · Ghost ؟ · Prism ✅ · ABDM لا · IDM ؟ |
| 111 | صفر-telemetry | **F-045 ثابت — بند مرفوض مخالفته (S-14)** | لا منافس يعلنها بوصفها قانونًا؛ ABDM «لا تيليمتري معروف» (فحص تحديث فقط) |
| 112 | جرد مصدري كامل | **THIRD-PARTY 415 crate + 21/21 كرات محسومة بصمات sha256 + جدار توزيع 410 Apache-2.0 / 5 MPL-2.0 / صفر copyleft قوي** | لا منافس ينشر مثله |
| 113 | صدق الواجهة | **تدقيق R5: 229 real / 94 مؤجل-صادق / 0 ميت** — لا أمر وهمي | — |
| 114 | عزل RTL/LTR | **لقطات معتمدة** | MDM الوحيد الموثق بعكس كامل (E5) |
| 115 | الطبقة التنظيمية الثلاثية فوق محرك أولي | **فئات هرمية + save_roots + RSS قواعد كاملة + watched folders + trash/undo — كلها فوق محرك HTTP/FTP/HLS/تورنت أولي** | لا منافس HTTP يجمعها |

---

## خلاصة الفجوات المحسوبة من هذه المصفوفة (115 صفًا — **أعيد بناؤها في R6 بأمرك: تقسيم متداخلة-صفر**)

> **لماذا أُعيد البناء؟** جدول R5 (86/14/9/6) كان قوائمه لا تطابق رؤوسها ولا تقسم الصفوف: **تكرار** (5·48·53·63·80·85 في IMPROVE وADD معًا · 64 في KEEP وIMPROVE معًا · 50·83 في KEEP وبانتظارك معًا · 100 في IMPROVE وبانتظارك معًا) و**إسقاط** (67·69·87 و106·107·108 بلا أي دلو) و**عدم مطابقة الرؤوس** (KEEP سردها 88 صفًا لعنوان 86 · IMPROVE سردها 15 لعنوان 14 · ADD سردها 11 لعنوان 9). قاعدة R6: كل صف في **دلو واحد بالضبط** وفق حالته الحرفية في الخلية أعلاه، ورأس كل عمود = عدد سطره المسمّى، والمجموع = 115 مقاسًا.

| الفئة | العدد | الصفوف (لا تكرار مع أي دلو آخر — تعداد مقاس) |
|---|---|---|
| **منفذ كامل (KEEP)** | **85** | 1,2,3,4*,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24 (23) · 25,26,27,28,30,31,32,34,35,36,37,38,39,40,41,42,43,44,45,46 (20) · 47,49,51,52,55,56,57,58,59 (9) · 60,61,62,65,66 (5) · 70,71,72,73*,74,75,78 (7) · 81,87,88,89,90,91,92 (7) · 94,95,96,98,99,101 (6) · 105,109 (2) · 110,111,112,113,114,115 (6) — (* = حد مسمى داخل الخلية: 4 = الحي بثنائيتين AR-22 مؤجلين، 73 = التحقق البصري للأيقونة على جهازك) |
| **جزئية/prepared (IMPROVE)** | **7** | 29 (استعلام sort/dir/limit/offset/ids غائبة — فلاتر نعم) · 54 (قواعد لكل موقع جزئية) · 64 (srt sidecar نعم — ترجمات yt-dlp داخل AR-14) · 79 (لغات جزئية S-08) · 86 (updater جزئي — Ed25519 D14) · 97 (PeX وحدة كاملة — الدمج الإنتاجي غير مدموج بصدق) · 103 (magnet loopback نعم — حيًا فشل مسبب موثق) |
| **غائبة/مؤجلة بالاسم أو بقرار (ADD)** | **13** | 5 (DASH — قرارك S-11) · 33 (history — S-20) · 48 (linkFilter — S-21) · 53 (إشعارات المتصفح) · 63 (صوت فقط — AR-14) · 67 (FFmpeg تحويل — AR-14) · 68 (thumbnails — S-23) · 69 (HLS حي — AR-22) · 76 (اختصارات) · 77 (إتاحة) · 80 (إشعارات سطح المكتب) · 85 (نسخ احتياطي — S-22) · 102 (sequential — تصميم D13 جاهز) — والأدوات/fixtures للـAR-14/20/22 جاهزة |
| **prepared/not-started (الدلو الرابع — أمر R6)** | **3** | 106 (Linux AppImage/deb/rpm — prepared-not-verified) · 107 (macOS dmg — prepared-not-verified) · 108 (Android apk — not started) |
| **غير قابل للتحقق هنا (بانتظارك)** | **7** | 50 (متصفحك الحقيقي — المضيف Linux متحقق حيًا) · 82 (بناء portable النهائي على ويندوز) · 83 (iscc/Authenticode على ويندوز) · 84 (شهادة Authenticode منك) · 93 (حسابات المتاجر) · 100 (جهاز مفتوح للأقران) · 104 (تشغيل BUILD-ON-WINDOWS) |

**التحقق الحسابي:** 85 + 7 + 13 + 3 + 7 = **115** — كل الصفوف، صفر تداخل، صفر صف بلا حالة، ورأس كل عمود مطابق لسطره المسمّى.

> **التحويلات عن جدول R5 (حرفية لا صمت):** 97 نُقل من KEEP* إلى IMPROVE (خليته «وحدة كاملة، الدمج غير مدموج» = جزئية وفق القاعدة) · 50 نُقل من KEEP* إلى بانتظارك (تحقق المتصفح معلق عندك، المضيف متحقق) · 82 نُقل من IMPROVE إلى بانتظارك (حاجزه بيئة ويندوز عندك) · 64 بقي IMPROVE فقط (كان في دلوين) · 87 أُضيف إلى KEEP · 67·69 أضيفا إلى ADD (كانا بلا دلو) · 106·107·108 دخلوا الدلو الرابع الجديد بأمرك.

---

## تصحيحات الخلايا المشبوهة (بند 7 من توجيهاتك — كلها هبطت هنا)

1. **qBittorrent-FTP = «لا»** (كان «نعم» بلا مصدر) — الحكم بالمصادر: qbittorrent.org/features (صفر FTP) + README + **القضية #12160**: «qBittorrent is not a general-purpose download manager… will never support… FTP…» — FTP يظهر فقط web-seed BEP-19 عبر libtorrent. [r5-orders/qbt-ftp-verdict.md]
2. **خلية الإكستنشن** = «2.5 بلا overlay» صارت تاريخًا: **2.6.0 هبطت في R5** (manifest 2.6.0 للمتصفحين + overlay + 76 فحصًا).
3. **خلية التراي** = «stub prepared في هذه الشجرة» — صُححت (ui crate stub معلن؛ لا Shell_NotifyIconW مُختلق).
4. **«156 real/35»** تُقيل إلى **229/94/0 من 323** (تدقيق R5 بنمط أوسع — النمط وحدة المقارنة لا العدد المطلق).
5. **بند PeX** يبقى «وحدة كاملة، الدمج الإنتاجي غير مدموج (بصدق)» — لم يرقَّ دون استدعٍ إنتاجي.
6. **جدار الخروج (R4)** أُصحح بتجربة الضبط: 6/6 اتصالات TCP صادرة لمنافذ غير قياسية مفتوحة (portquiz 8080/9999/31234 + 1.1.1.1:853 + libera 6667 + rebex 22) — فشل أقران BT كان أقرانًا ميتين لا جدارًا. [evidence/egress-control-experiment.log]

## تصحيحات R6 (أمر المالك المباشر)

1. **التراي (73):** من «stub صادق» إلى **تراي حقيقي** — منقولة من أرشيف `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli/src/tray_win.rs` (Shell_NotifyIconW + قائمة إظهار/إخفاء/خروج) خلف `cfg(windows)` في serve، والـfallback الصادق بقي كما هو على غير ويندوز.
2. **nativehost.rs الأرشيفي (سطر الفروق — أمر R6-1):** **لا دمج** — الحي `native_launch_host.rs` أحدث (2026-12-05T02:42Z مقابل أرشيف 2026-12-04T20:09Z) ويغطي عقد المضيف نفسه (إطار stdio 4-byte LE · probe_running · spawn_detached_serve · wake) زائد ما لا يملكه الأرشيف (نشر `AppEvent::ShowRequested` + حلقة `host_main` فوق المحرك الحقيقي) — والفروق التجريبية الأرشيفية (`encode_frame`/`Detach` trait/`poll_for_bridge`) تُركت في الأرشيف كما هي.
3. **GATE-R10.log:** غير موجود — بحث شامل 2026-12-05 (glob/grep على كامل بيئة العمل: **صفر ملفات**؛ مجلد `13-RUST-LIVE-EXPERIMENT/verification/` غير موجود أصلًا؛ ذكره الوحيد نثرٌ في PROGRESS-R10.md §5) — **الغياب مسجل نهائيًا والبند مغلق، ولا ملف بوابة مُختلق**. [evidence/gate-r10-absence.md]

## ما نتفوق فيه اليوم (بقياس)

الطبقة التنظيمية الثلاثية فوق محرك HTTP/FTP/HLS/تورنت أولي · watched folders + trash/undo + loss_report + /sync + /inspect + سجلات مهيكلة منقّاة (لا منافس HTTP يجمعها) · صرامة الجسر (401/409 + HMAC اختياري مقاس + أسرار مشفرة عند الراحة) · جرد مصدري كامل · عزل RTL/LTR · سموم mutex مُستردة باختبار تسميم فعلي · صدق الواجهة 229/94/0.


---

## ختم R7 — تحول صفوف المقارنة (2026-12-07، أدلة T-109..T-143 في TEST-MATRIX.md)
| الصف | البند | الحالة قبل | الحالة بعد R7 | الدليل |
|---|---|---|---|---|
| 29 | استعلام القائمة sort/dir/limit/offset/ids | غائبة (grep صفر) | **منفذ** | T-120/T-121/T-122 |
| 33 | سجل التنزيلات history + مسح المكتمل | لا سطح مستقل | **منفذ** | T-123/T-124/T-125 |
| 48 | اعتراض تنزيلات المتصفح linkFilter | غائبة (grep صفر لchrome.downloads) | **منفذ** (وحدة نقية + wiring + 6 اختبارات node) | تقرير الجولة §2 + اختبارات node الخام |
| 68 | thumbnails + بيانات وصفية | لا thumbnail في probe UI | **منفذ** (ffmpeg-on-demand + metadata مقاسة + سقفان) | T-137..T-140 |
| 85 | نسخ احتياطي/استعادة إعدادات | grep صفر backup/export_settings | **منفذ** (deny_unknown_fields + بصمة سلامة + مسار settingsWrite) | T-126..T-131 |

ملاحظة الترقيم: هذه الإحالات هي لصفوف جدول المقارنة الأصلي — الجدول نفسه لم يُعد تحريره سطريًا حفاظًا على ختمه؛ هذا القسم هو الصيغة المجمعة المعتمدة.
