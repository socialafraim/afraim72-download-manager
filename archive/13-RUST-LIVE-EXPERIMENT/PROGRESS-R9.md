# PROGRESS-R9 — سجل تقدم جولة v2.10-R9 (الحصاد الثاني من سبعة روابط منافسين → تنفيذ مباشر)

> الجولة: v2.10-R9 · التاريخ: 2026-12-03 · الأساس: الشجرة المسلَّمة 2.24.0 (بوابة 261/261 —
> GATE-R8.log · الحزمة 215 ملفًا / 242 مدخلًا — sha256 b39dd85830845c24e95e8e7fefbf52cd6ba4ed516d5a5a3b4596372d41268356
> مثبت على فك ضغط نظيف).
> العقد (كلمة المالك): **الحصاد الثاني** من الروابط السبعة نفسها تحت الماستر
> AFRAIM72-Competitor-Research-Feature-Integration-Autonomous.md — أزواج بحث تفتح المصادر
> وتنتج مرشحين → زوج مراجعة يتحقق من كل مرشح ضد الكود الفعلي قبل الاعتماد → تنفيذ بأزواج
> في دورات مع مراجعة متبادلة حتى التراضي → إصلاح عيوب المراجعة من المنسق → تشغيل حي شامل →
> تدقيق أصالة → تحديث شامل وإقفال في حزمة أعلى بالإصدار.
> القوانين الثابتة: قانون الحقيقة · clean-room (سلوك لا كود — تراخيص المنافسين: GPL-2/3, GPL-3,
> MIT, Proprietary — لا نسخ كود أبدًا) · red-before-green للإصلاحات · صفر تبعيات جديدة ·
> صفر unsafe **بعد التعديل المسجَّل: موقع FFI خارجي واحد مسند (statvfs — §2)** ·
> fmt/clippy -D warnings نظيفان · لا تصادم ملفات بين الأزواج (عقد واجهة مفروض من المنسق).

## 0) خط الأساس (مقيس قبل أي تعديل)

- الوصول للملفات: شجرة العمل كاملة ومتاحة — فك ضغط نظيف للحزمة المسلَّمة 2.24.0:
  **215 ملفًا / 242 مدخلًا** مطابقًا لتقرير R8، وsha256
  `b39dd85830845c24e95e8e7fefbf52cd6ba4ed516d5a5a3b4596372d41268356` مثبت على فك الضغط النظيف.
- البوابة على الأساس: **PASS — 261/261** · fmt 0 · clippy -D warnings 0 (BASELINE-R9.log).
- درس الساندبوكس قبل أي بناء: عجز قرص الجذر فجّر SIGBUS في الlinker — الحل بأقل تغيير:
  `CARGO_TARGET_DIR=/tmp/my-project/r9-target` على PolarFS + تنظيف أشجار بناء قديمة قابلة
  لإعادة التوليد (التفصيل المقيس في PROGRESS_LOG §8) — البوابة كاملة PASS بعده.
- شجرة الكود: afraim72-core + afraim72-cli كما سلِّمتها R8 (settings v5 · بوابة 261).

## 1) الحصاد الثاني (بحث فعلي 2026-12-03 — يُحال إلى research-internal، لا تكرار له هنا)

### 1-أ) ثلاثة أزواج بحث — كل زوج فتح مصادره فعلًا:
- **R9-P1 (qBittorrent)** → R9-P1-qbittorrent.md + R9-P1-candidates.json.
- **R9-P2 (Mister Download Manager)** → R9-P2-misterdm.md + R9-P2-candidates.json.
- **R9-P3 (Ezoo + Ghost-Downloader-3 + Prism)** → R9-P3-ezoo-ghost-prism.md +
  R9-P3-candidates.json.
- الناتج الإجمالي: **96 مرشحًا** (الأدلة كاملة في research-internal/R9-P1/P2/P3 — الماستر
  نفسه هو AFRAIM72-Competitor-Research-Feature-Integration-Autonomous.md كما في R8).

### 1-ب) زوج المراجعة P4 — تحقق كود لكل مرشح ضد الشجرة الفعلية (ليس ضد قائمة سابقة):
تحقق P4 من الـ96 مرشحًا واحدًا واحدًا مقابل الكود الموجود → **11 ميزة APPROVED** (Approval
Record الرسمي في PROGRESS_LOG.md §3-ب، مع ثلاثة بنود امتثال R9-0a/b/c) نفّذتها أزواج
A/B/C في ثلاث دورات. **الجدول المعتمد (سطر لكل ميزة):**

| # | الميزة المعتمدة (كما تحقق منها P4) | القرار | التنفيذ / الاختبارات |
|---|---|---|---|
| R9-2 | حارس نوع المحتوى: لا حفظ صفحة ويب أبدًا — PayloadClass/classify_payload · allow_html override · DlError::WebPageInsteadOfFile · **صفر بايت على القرص عند الرفض** · bypass تحقق الchecksum | **IMPLEMENT NOW** | httpdl+engine+bridge · 5 اختبارات (C1) |
| R9-10 | صحة اسم الملف: sanitize_file_name — 22 اسم جهاز Windows محجوز شامل صيغة stem · محارف تحكم · نقاط/مسافات ختامية · سقف 255 بايت آمن UTF-8 يحفظ الامتداد · موصولة في file_name_from_url | **IMPLEMENT NOW** | httpdl · 6 اختبارات (C1) |
| R9-4 | خط سجلات مهيكل: Event بseq/ts/level(Level)/topic(Topic)/download_id إضافية على kinds الإرثية · حلقة 2000 · log_since(since, level_min, limit) → LogEntry · GET /log?since=&level=&limit= بأخطاء 400 مسمّاة bad-since/bad-level/bad-limit · فشل المصادقة يبعث Warning/Auth | **IMPLEMENT NOW** | engine + bridge (المنسق) · 7 اختبارات (C1) |
| R9-8 | تحصين المصادقة: AuthGuard — 5 فشل/300s → حظر 600s (بالذاكرة) · /ping + /pair معفيتان · النجاح يصفّر العداد · seam مفتاح النداء للاختبار · 403 {"error":"banned","retry_after_secs":N} · SECURITY_HEADERS (X-Frame-Options/X-Content-Type-Options/Referrer-Policy) على **كل** جواب | **IMPLEMENT NOW** | bridge · 6 اختبارات (C1) |
| R9-1 | ترويسات لكل تنزيل + جرة كوكيز لكل نطاق: CookieEntry/CookieJar في httpdl (suffix-domain + path match · RFC Expires/Max-Age · مدخلات مجمّدة · حارس امتصاص عبر-النطاقات) · DownloadOptions.headers/cookies/cookie_jar · دوام SecretStore بمفتاح "cookie_jar" · cookies_list/add/remove في الengine بقيم مقنعة · ترويسة Cookie صريحة تعلو على الجرة · قانون لا-صدى | **IMPLEMENT NOW** | httpdl+engine+bridge · 8 اختبارات (C2) |
| R9-6 | ترقية استعلام القائمة: SearchQuery بsort(SortKey name\|state\|size\|progress\|speed\|position)/dir(asc\|desc)/limit/offset/ids · queue_json_filtered · حقول سلكية إضافية bytes_done/bytes_total/error/dest/resumable/url · /queue بأخطاء 400 مسمّاة bad-sort/bad-dir/bad-limit/bad-offset · الظرف الإرثي كما هو | **IMPLEMENT NOW** | engine+bridge · 6 اختبارات (C2) |
| R9-5 | /sync?rid= حالة تزايدية: revision AtomicU64 يُ bump عند كل تعديل · item.rev · حلقة removed بسقف 500 · sync_snapshot/sync_delta {rid, full, items, removed, server_state{active_count, speed_total_bps, disk_free_bytes?}} · rid باهت/0 → full:true | **IMPLEMENT NOW** | engine+bridge · 7 اختبارات (C2) |
| R9-9 | POST /inspect: بيانات ما-قبل-التنزيل بprobe reuse — قراءة-فقط: لا كتابة ولا staging ولا bump للrevision · {ok, final_url, status, size_bytes, accept_ranges, resumable, content_type, etag_present, last_modified_present, suggested_name, mirrors_tried, free_space_bytes} · inspect نفسه غير مرور بالبروكسي (فجوة موثقة — probe مسار التنزيل مرور بالبروكسي) | **IMPLEMENT NOW** | engine+bridge · 5 اختبارات (C2) |
| R9-3 | حارس القرص الحر: free_space_bytes عبر shim extern-C statvfs خلف #[cfg(all(linux, pointer64))] — **موقع FFI الخارجي الوحيد المسند في الcrate** · provider seam · httpdl فحوص mid-flight 256MB/10s → DlError::DiskFull · الengine يحوله Paused "disk-full" لا Failed أبدًا · tick خمول على serve كل 30s (مراجعة D1) + ticks النشاط تستأنف تلقائيًا بهامش 16MB · /stats disk_free_bytes **غائب** عند التعذر (قانون مراجعة D2) | **IMPLEMENT NOW** | httpdl+engine+bridge · 5 اختبارات (C2) |
| R9-11 | ثابت ترتيب checkpoint: كل journal persist مسبوق بsync_data (مراجعة D6 جعلته غير مشروط) · save_journal tmp→sync_all→rename ذريًا · مسار التحميل يقص آثار journal بعد نهاية القرص بنوتة "journal-tail-beyond-data" · ثوابت الإيقاع 8MiB/1s تحصر syncs الإضافية mid-loop فقط | **IMPLEMENT NOW** | httpdl · 4 اختبارات (C3) |
| R9-7 | بروكسي HTTP/HTTPS: settings SCHEMA v5→v6 proxy_url + هجرة أحادية الاتجاه + validate (http/https · مضيف غير فارغ · socks مرفوض بالاسم) · ureq::Proxy متحقق منه متاحًا بلا gating في الشجرة الموردة 2.12.1 (proxy.rs:110 — CONNECT لhttps فقط؛ أصول http تسير absolute-form) · set_proxy_url/get + قانون commit + override لكل add يلازم العنصر عبر الاستئنافات · POST/GET /settings/proxy + /add proxy_url · إخفاء userinfo (user:***@host) · تصنيف proxy-unreachable · probe عبر نفس البروكسي · inspect غير مرور — موثق | **IMPLEMENT NOW** | settings+engine+bridge+httpdl · 6 اختبارات (C3) |

### 1-ج) الأصالة والحد الصادق:
- تدقيق أصالة **PASS** (research-internal/R9-AUDIT.log): صفر تداخل 8-gram/أسطر-طويلة مقابل
  كل مصادر qBittorrent المجلبوة · صفر رؤوس أجنبية (copyright/author/borrowed markers) ·
  specs نظيفة موجودة لكل ميزة معتمدة.
- **الحد الصادق المسجل:** خامات P1 وحدها مؤرشفة محليًا (research-internal/_sources_r9p1/) —
  خامات بقية الأزواج لم تُؤرشف محليًا (فُتحت حيًا في الجلسة) — موثق كما هو.

### 1-د) المؤجل بقرار مسجل:
- **82 مرشحًا مؤجلًا** بالأسباب المسماة — التفصيل الكامل في research-internal/R9-DECISIONS.json
  والموجز المسمى في PORTING-MAP §12 (SOCKS/PAC تبعية · TLS-fingerprint تبعية ثقيلة ·
  aria2-RPC/MCP سطح كبير · ZIP preview يحتاج inflate · data-cap سلك ميت موثق في sched.rs
  apply_quota · جدول قواعد لكل موقع · أسطح GUI/notify محدودة الساندبوكس · تغليف المنصات
  معدة-غير-متحقق).

## 2) عقد الواجهة المفروض من المنسق (لا تصادم ملفات — كل زوج يملك ملفاته)

- **الزوج A يملك httpdl.rs فقط:** PayloadClass/classify_payload + حارس الرفض بصفر بايت
  (R9-2) · sanitize_file_name وموصولتها في file_name_from_url (R9-10) · DownloadOptions.
  headers/cookies/cookie_jar + CookieEntry/CookieJar (suffix-domain + path match + RFC
  Expires/Max-Age + مجمّد + حارس الامتصاص) + تطبيق الترويسات قبل الprobe (R9-1) ·
  DlError::DiskFull وprovider seam لمزود القرص الحر (R9-3) · sync_data غير مشروط قبل كل
  journal persist + save_journal tmp→sync_all→rename + قص الذيل "journal-tail-beyond-data"
  (R9-11) · DownloadOptions.disk_name (قانون L51 — §5) · validate_custom_headers يرفض
  CR/LF/فارغ/أسماء مديرة قبل الprobe.
- **الزوج B يملك engine.rs + settings.rs فقط:** Event +seq/ts/level/topic/download_id +
  حلقة 2000 + log_since + legacy log() wrapper (R9-4) · مخزن الكوكيز الدائم عبر SecretStore
  ("cookie_jar") + cookies_list/add/remove بقيم مقنعة (R9-1) · SearchQuery
  sort/dir/limit/offset/ids + queue_json_filtered (R9-6) · revision AtomicU64 + item.rev +
  حلقة removed 500 + sync_snapshot/sync_delta (R9-5) · inspect hooks (probe reuse قراءة-فقط)
  (R9-9) · disk watchdog (256MB/10s → Paused "disk-full" + hysteresis + tick خمول) + فحص
  disk_free للإحصاءات — المفتاح غائب عند التعذر (R9-3) · set_proxy_url/get بقانون commit +
  item_proxy يلازم العنصر عبر الاستئنافات + استيراد add_checked_with_proxy (R9-7) ·
  settings SCHEMA 5→6 proxy_url + هجرة أحادية + validate (R9-7) · disk_name في add/resume
  (قانون L51).
- **الزوج C يملك bridge.rs + أطقم الاختبارات السلكية (بعد اكتمال A/B):** GET /log بأخطاء
  400 مسمّاة (R9-4) · AuthGuard 5/300→600 + /ping + /pair معفيتان + SECURITY_HEADERS على كل
  جواب (R9-8) · /cookies×3 بأجسام مسمّاة الرفض وقيم مقنعة (R9-1) · /add المفاتيح الجديدة
  allow_html/headers/cookies/proxy_url (R9-1/R9-2/R9-7) · /queue باراميترات الاستعلام
  والأخطاء المسمّاة (R9-6) · GET /sync?rid= (R9-5) · POST /inspect (R9-9) ·
  /stats disk_free (R9-3) · POST/GET /settings/proxy بالقناع (R9-7).
- **التعديلان المسجلان من المنسق (فرضا على العقد بعد المراجعة المتبادلة):**
  1. **تعديل R9-5:** الدلتا تُرسل **عناصر متغيرة كاملة (changed ITEMS) لا حقولًا** — أبسط
     للعميل وصادق مع item.rev؛ المسجل في العقد وسجل الموافقات.
  2. **تعديل FFI:** ادعاء «صفر unsafe» يُدار إلى «صفر unsafe **عدا موقع FFI خارجي واحد
     مسند**» — extern "C" statvfs خلف #[cfg(all(linux, pointer64))] في engine.rs، الموقع
     الوحيد في الcrate كلها؛ المسجل في لوج البوابة النهائي وسجل PROGRESS_LOG (من مراجعة D5/D7).

## 3) خطة الدورات (نمط R7/R8 — ثلاث دورات + مراجعة متبادلة حتى التراضي)

- **الدورة 1:** A (R9-2 + R9-10) ∥ B (R9-4) ∥ C (R9-8) بالتوازي → بوابة cargo
  fmt/clippy/test → مراجعة متبادلة بين الأزواج الثلاثة → إصلاح كل ملاحظة.
- **الدورة 2:** A (R9-1 أنواع/تطبيق في httpdl + R9-3 provider seam) ∥ B (R9-1 مخزن دائم +
  R9-6 استعلام + R9-5 sync + R9-9 inspect hooks + R9-3 watchdog) → ثم C (كل مسارات الجسر:
  /cookies×3 · /add extras · /queue params · /sync · /inspect · /stats disk_free) → بوابة →
  مراجعة متبادلة.
- **الدورة 3:** A (R9-11 checkpoint ordering) ∥ B (R9-7 settings v6 + engine stamp) → C
  (POST/GET /settings/proxy + /add proxy_url) → بوابة → **مراجعة P5** (الزوج الخامس يراجع
  الكل) حتى **CONSENSUS**.
- **الإغلاق:** إصلاحات المنسق لعيوب المراجعة (D1..D13) red/green → التشغيل الحي L51..L61
  بأدوات حي R9 (سيرفرات خام + عميل موقّع + relay proxy حقيقي) → التحديث الشامل + الإقفال
  والإصدار 2.25.0.

## 4) سجل التنفيذ (يُحدث بعد كل خطوة)

- [x] 0. خط الأساس: فك ضغط نظيف (215 ملفًا / 242 مدخلًا · sha256 مثبت) + بوابة الأساس
  **261/261** (BASELINE-R9.log) + ضبط CARGO_TARGET_DIR بعد درس SIGBUS (§0) — قبل أي تعديل.
- [x] 1. الحصاد الثاني بثلاثة أزواج بحث → **96 مرشحًا** → P4 تحقق كود لكل مرشح →
  **11 ميزة APPROVED** (§1-ب — Approval Record في PROGRESS_LOG.md §3-ب) + تدقيق أصالة
  PASS (§1-ج) + 82 مؤجلًا بقرار مسجل (R9-DECISIONS.json).
- [x] 2. عقد الواجهة (§2) — مثبت قبل إطلاق الوكلاء، مع التعديلين المسجلين بعدها.
- [x] 3. **الدورة 1 — مكتملة:** R9-2 حارس نوع المحتوى (5 اختبارات: الرفض بصفر بايت ·
  allow_html override · markup sniff · bypass الchecksum) · R9-10 sanitize_file_name
  (6 اختبارات: 22 اسمًا محجوزًا شامل stem · محارف تحكم · نقاط/مسافات ختامية · سقف 255
  UTF-8-safe يحفظ الامتداد) · R9-4 خط السجلات (7 اختبارات: seq تحت القفل · ring 2000
  مقيد · log_since cursor/level/limit · لا صدى) · R9-8 AuthGuard (6 اختبارات: 5/300 →
  403 banned · معفيات /ping + /pair · تصفير عند النجاح · الترويسات على كل جواب) ·
  **درس التوقيع المسجل:** v1 يغطي المسار فقط بلا query — الاختبارات السلكية توقعّ المسار
  العاري وتطلب المسار الكامل، وnonce استعمال واحد (قانون replay).
  **البوابة الفعلية C1: PASS — 287 اختبارًا (+26)** · fmt 0 · clippy -D warnings 0 ·
  صفر تبعيات جديدة (GATE-R9-C1.log).
- [x] 4. **الدورة 2 — مكتملة:** R9-1 ترويسات + جرة كوكيز (8 اختبارات: suffix-domain/path
  match · RFC Expires/Max-Age · مجمّد · حارس الامتصاص · دوام SecretStore · لا صدى) ·
  R9-6 استعلام القائمة (6) · R9-5 /sync (7: rid عند كل تعديل · دلتا عناصر كاملة · حلقة
  removed 500 · full-fallback) · R9-9 /inspect (5: قراءة-فقط · لا bump · mirrors_tried
  صادق) · R9-3 حارس القرص (5: provider seam · DiskFull→Paused لا Failed · hysteresis) ·
  C: كل مسارات الجسر المقابلة. **البوابة الفعلية C2: PASS — 331 اختبارًا (+44)** ·
  fmt 0 · clippy 0 (GATE-R9-C3.log يليها).
- [x] 5. **الدورة 3 — مكتملة:** R9-11 checkpoint ordering (4 اختبارات: sync قبل persist ·
  tmp→sync_all→rename ذريًا · قص الذيل "journal-tail-beyond-data" e2e byte-exact) ·
  R9-7 بروكسي (6 اختبارات: validate مسمّى يرفض socks · settings v5→v6 هجرة · override
  يلازم العنصر · القناع) · settings **SCHEMA 5→6**. **البوابة الفعلية C3: PASS —
  350 اختبارًا (+19)** (GATE-R9-C3.log).
- [x] 6. **المراجعة المتبادلة P5 — CONSENSUS:** تقرير المراجعة الكامل
  (research-internal/R9-P5-REVIEW.md) أسقط **13 عيبًا (D1..D13)** أصلحها المنسق كلها
  (التفصيل §5) — لوج أحمر قبل الأخضر محفوظ: GATE-R9-FIXES.log (FAIL — failureان قبل
  الإصلاحين) ثم الأخضر في اللوج النهائي.
- [x] 7. **التشغيل الحي L51..L61 — كلها PASS** (الخام appended في LIVE-RUN-LOG.txt —
  ثنائي release حقيقي + سيرفرات خام + عميل موقّع HMAC v2 + relay proxy حقيقي CONNECT/
  absolute-form): L51 رفض صفحة الويب بصفر بايت ثم allow_html override → page2.bin **على
  القرص (43 بايت)** · L52 file_CON + اقتطاع ≤255 بايت · L54 **403 banned
  retry_after_secs:600** بعد 5 أخطاء + الترويسات الأمنية في كل جواب + XFF مُثبَت على النداء
  الحقيقي · L55 سيرفر الالتقاط رأى X-Probe+Cookie · Set-Cookie امتُصت **مقنعة** · عزل
  بين المضيفين · /queue بلا صدى · L56 sort/dir/limit/offset/ids + الظرف الإرثي سليم ·
  L57 الدلتا = العنصر المتوقف بالضبط + rid مستقبلي → full:true · L58 /inspect قراءة-فقط
  (لستة مجلد التنزيلات []) + content_type الـhtml ظاهر قبل أي add · L59
  **disk_free_bytes=31931962604711936 مطابق بايت-ببايت مع df على نفس الملف system** ·
  L60 تنزيل عبر البروكسي اكتمل sha ce7a38660568bb0803c0f1a26193923a14fc62c04a81353af62e40f553c849e7
  + سجل الترحيل absolute-form (probe HEAD + sidecar probes + GET الرئيسي) + بروكسي ميت
  مسمّى proxy-unreachable + null يمسح + control بلا بروكسي · **L61 SIGKILL عند 45%
  (30,408,704 / 67,108,864) → الjournal تبنَّى → 64MiB مكتمل sha
  281e519df3077b557c6b03f5da83c4e8d397219259615dd7c3308f89cae8f2a6 MATCH**.
- [x] 8. **التحديث الشامل + الإقفال:** البوابة النهائية للجولة **355 PASS / 0 FAIL ·
  fmt 0 · clippy -D warnings 0 · صفر تبعيات جديدة · موقع FFI خارجي واحد مسند (statvfs)**
  (GATE-R9.log — منسوخ من الخام النهائي للمنسق) · LIVE-RUN-LOG (الخام R9 appended) ·
  PROGRESS-R9 (هذا الملف) · PORTING-MAP §11-§12 · README-V2 ترويسة وجدول R9 ·
  BRIDGE-API (7-EXTENSIONS-PACKAGE) مسارات R9 وقوانينها · ملفات جديدة في الحزمة:
  source/THIRD_PARTY_NOTICES (**114 crate — 0 بلا رخصة مقروءة من manifests**) ·
  source/tests/r9_gate.rs (**38 اختبارًا**) · source/tools/live_servers_r9.py +
  source/tools/bridge_client_live_r9.py (بنية الحي) · PROGRESS-R9.md + GATE-R9.log ·
  وعلى جذر الحزمة (المنسق): PROGRESS_LOG.md + REQUIREMENTS_CHECKLIST.md +
  AFRAIM72-Unified-Project-and-Instructions.md + Research/R9 (أدلة البحث الداخلية) ·
  **الإصدار: 2.24.0 → 2.25.0 (R9)** · settings SCHEMA 5→6 (الوحيدة في الجولة) ·
  سكربت التحقق verify_v2kit.py: العدد المتوقع **235 ملفًا** + فحوص W-series لـR9 ·
  مسح أسماء المنافسين من كود المنتج (ef2.rs/httpdl.rs/batch.rs/tools — كلمة "ghost" في
  اختبارات organize.rs كلمة إنجليزية عامة لا إشارة).

## 5) ملاحظات المشاكل والحلول (تُملاء أثناء التنفيذ)

- **عيوب المراجعة الـ13 (P5) — أصلحها المنسق كلها:**
  - D1: watchdog القرص بلا مشغّل خمول — وعد «الاستئناف التلقائي» بلا مسار فعلي حين يعلَق
    الطابور كله (لا أحداث تقدم فلا tick) → **tick خمول على serve كل 30s** + ticks النشاط
    تستأنف بهامش 16MB.
  - D2: /stats بعث `"disk_free_bytes": null` عند التعذر والعقد يقول «غائبًا» (و/sync يحذفه
    فعلًا) → **قانون: المفتاح غائب عند التعذر** — السطحان متطابقان.
  - D3: جسم /inspect 200 افتقر ok:true وكان size مسمّاة size_bytes في الاختبارات → ok
    مضافة وsize_bytes معتمدة (أوضح) بتعديل مسجل.
  - D4: Engine::remove لم ينظف item_proxy (تعليق «لا تسريبات» غير صادق للبروكسي) → إزالة
    في ذراع left_list.
  - D5: موقع `unsafe extern "C"` الوحيد (statvfs) يكسر ادعاء «صفر unsafe» القائم →
    **التعديل المسند** المسجل في لوج البوابة (موقع FFI واحد — §2).
  - D6: مزامنة checkpoint كانت محكومة بالتوقيت (بوابة due()) لا بالبنية → **sync_data غير
    مشروط قبل كل journal persist** — الثابت يعلو على الإنتاجية.
  - D7: ادعاء statvfs «كل أهداف لينكس» خطأ على ILP32 (fsblkcnt 64-bit هناك) →
    `#[cfg(all(target_os="linux", target_pointer_width="64"))]` على المزود ومسار None
    صادق لغيره.
  - D8: اسم اختبار قديم settings_v4_file_opens_at_v5 والمتن يفحص v6 → أعيدت التسمية.
  - D9: سباق اختبار port_hop القديم (R8) تحت التشغيل المتوازي — **مسجل كبيئة لا انحدار
    R9** (يمر منفردًا وفي الجولة الكاملة).
  - D10: الجسر لم يبعث أحداث Auth-topic عند فشل مصادقة حقيقي (الشكل فقط كان مغطى) →
    فشل المصادقة يبعث **Warning/Auth** برسالة كود مسمّاة بلا صدى للتوكن.
  - D11: بانر serve omit مسارات R9 (/log /sync /inspect /cookies /settings/proxy) →
    امتدت القائمة.
  - D12: بوابة الترويسات ترفض CR/LF/فارغ/أسماء مديرة — bytes غير token متروكة لureq
    (nit مسجل بلا تغيير سلوك).
  - D13: Topic::Server/Scheduler/Rss بلا منتجين بعد — المفردات مجمّدة بالعقد (مؤجل مسمّى).
- **اكتشاف حي L51 — إصلاح red/green (قانون disk_name):** /add name كان display-only —
  الملف كان يُسمّى من URL فخسر الاستئناف الخيط. القانون الجديد:
  **DownloadOptions.disk_name — الاسم الصريح هو اسم القرص فعليًا (sanitized)** ·
  الاستئناف يعيد ختم الاسم · loss-report مفتاحه اسم العنصر مع fallback مشتق من URL ·
  اختبار honesty_gate للjournal يثبت القانون الجديد (journal مفاتيحه الاسم المقرر للعنصر
  لا المشتق من URL) — أحمر قبل الأخضر.
- **إصلاح flake التوقيت:** اختبار host_limiter 429 في engine_gate2 صار **حتميًا** بنوافذ
  محقونة عبر واجهة الlimiter نفسها (سباق الحائط تحت التشغيل المتوازي موثق داخل الاختبار) —
  ملُقِط أحمر في GATE-R9-FIXES.log ثم أخضر.
- درس الساندبوكس: SIGBUS في الlinker على قرص ممتلئ → CARGO_TARGET_DIR على PolarFS أولًا في
  أي جولة جديدة (§0 — التفصيل PROGRESS_LOG §8).
- درس التوقيع: توقيع v1 يغطي المسار فقط بلا query — الاختبارات السلكية توقعّ المسار العاري
  وتطلب المسار الكامل، وnonce استعمال واحد (قانون replay) — ترويسة جديدة لكل طلب.
- (يُستكمل أثناء التنفيذ)
