# PROGRESS-R8 — سجل تقدم جولة v2.10-R8 (حصاد حي من سبعة روابط منافسين → تنفيذ مباشر)

> الجولة: v2.10-R8 · التاريخ: 2026-12-03 · الأساس: الشجرة المسلَّمة 2.23.0 (بوابة 198/198 — GATE-ROUND32.log).
> العقد (كلمة المالك): قراءة AFRAIM72-Competitor-Research-Feature-Integration-Autonomous.md بالتفصيل +
> بحث الروابط السبعة (qBittorrent site+repo · Mister Download Manager site+repo · ezoo-download ·
> Ghost-Downloader-3 · prism-download-manager) → استخراج المميزات الغائبة والتعديلات والمراجع →
> تطبيق مباشر بلا انتظار → حلول المشاكل المشتركة بطريقة من حلّوها → وكلاء أزواج، دورة
> (سجّل/بلّغ/طبّق) حتى 4 → اختبار كل مرحلة قبل التالية → تحديث شامل → تجميع في
> AFRAIM72-ALL-IN-ONE-V2-v2.10.zip.
> القوانين الثابتة: قانون الحقيقة · clean-room (سلوك لا كود — تراخيص المنافسين: GPL-2/3, GPL-3,
> MIT, Proprietary — لا نسخ كود أبدًا) · red-before-green للإصلاحات · صفر تبعيات جديدة · صفر unsafe
> · fmt/clippy -D warnings نظيفان · لا تصادم ملفات بين الأزواج (عقد واجهة مفروض من المنسق).

## 0) خط الأساس (مقيس قبل أي تعديل)

- الوصول للملفات: upload/ وdownload/ متاحان — الملفات الخمسة قُرئت (important do.txt 140KB ·
  AFRAIM72-V2.10-ROUND-REPORT.md · AFRAIM72-COMPARISON-DETAILED.md · AFRAIM72-ALL-IN-ONE-V2-RUST.md ·
  AFRAIM72-Competitor-Research-Feature-Integration-Autonomous.md — الأخير محتواه كامل في رسالة
  المالك ولم يُعَد قراءته من القرص). فك ضغط نظيف للحزمة: **208 ملفًا** مطابقًا لتقرير R7.
- الأداة: rustc/cargo/rustfmt/clippy **1.100.1** (ثُبّتت في هذه الجلسة — الساندبوكس أعيد تدويره).
- شجرة الكود: afraim72-core (15 وحدة src + 10 ملفات اختبار gate) + afraim72-cli.
- فحص الكود قبل القرارات (Section 14 من الماستر): قُرئ httpdl.rs كاملًا تقريبًا (2102 سطرًا) +
  engine.rs (الهياكل وadd/resume) + listio.rs كاملًا + settings.rs (v4) + خريطة مسارات bridge.rs.

## 1) الحصاد الحي من الروابط السبعة (بحث فعلي 2026-12-03 — ثلاثة أزواج بحث R-A/R-B/R-C)

### 1-أ) مصادر فُتحت فعلًا (لا افتراضات):
- **qBittorrent** (GPLv2+/GPLv3+ bin): موقع محجوب بCloudflare — قُرئ من مستودع موقعهم الرسمي
  (qBittorrent-website src/*.md) + releases.atom (v5.3.1 2026-11-24) + wiki (WebUI API 5.0 184KB ·
  Explanation of Options · FAQ hotkeys/colors) + search-plugins README. 17 مصدرًا موثقًا.
- **Mister Download Manager** (GPL-3.0+, Rust+egui, v0.5.2 2026-11-25, ~21k stars): الموقع + README +
  docs/ كاملة (ARCHITECTURE · connections-and-speed · download-list · queues-and-scheduler ·
  adding-downloads · options · command-line) + releases/commits atom. 26 مصدرًا.
- **Ezoo Download** (Proprietary source-available, Rust+Slint, v1.0.14 2026-12-02): README + LICENSE +
  THIRD-PARTY-NOTICES + شجرة الشيفرة (clone metadata-only: ef2.rs · hls.rs · grab.rs · preview.rs ·
  nativehost.rs · extension/) + releases/commits atom. 25 مصدرًا.
- **Ghost Downloader 3** (GPL-3.0, Python/PySide6, v4.6.3 2026-12-01, 23,475 نجمة): README EN/ZH +
  v3.5.1 README + موقع التوثيق gd.xychr.com (features/network/benchmark) + atoms. تصحيح منهجية:
  مصطلح «VibeSpeed» **غير موجود** في أي مصدر — مصطلح غير موثوق لا يُستشهد به (تم فحص 4 إصدارات
  قديمة والبحث في grep.app — نتيجة سالبة موثقة).
- **Prism Download Manager** (MIT, Rust+Tauri+React, v1.2.17 2026-12-02, 7 أسابيع عمرًا): README +
  ARCHITECTURE.md (خوارزمية work-stealing موثقة §4.2) + docs/benchmarks.md + design-system.md +
  browser-extension.md + atoms. 14 مصدرًا.

### 1-ب) مميزات عندهم وغير موجودة عندنا — المقيسة ضد الكود الفعلي (ليس ضد قائمة سابقة):
المفحوص ضد الكود أظهر أن بعض المرشحات **موجودة أصلًا** من جولات سابقة (If-Range/ETag validation —
ChangedOnServer · retry ladder · mirrors failover عند probe · HostLimiter 429/503 · sidecar
checksums · MD5/SHA-256 داخلي · Pacer throttle · chunk-queue ديناميكي = شكل من work-stealing).
**الفجوات الحقيقية المؤكدة بالكود (وتنفيذها المعتمد):**

| # | الميزة | المصدر المنافس (سلوك clean-room) | القرار | موضع التنفيذ |
|---|---|---|---|---|
| R8-1 | تحققات checksum من هيدرات السيرفر (Content-MD5 · x-goog-hash · Digest/Repr-Digest) → تحذير ناعم لا فشل | MDM docs/download-list (soft "Checksum warning"، الملف يبقى) | **IMPLEMENT NOW** | httpdl.rs (التقاط من probe + فحص بعد التجميع + DownloadReport.checksum_warning) |
| R8-2 | Stop-and-keep للتيارات غير المحدودة (بلا Length/Range) — إنهاء المتلقي كملف مكتمل | MDM connections-and-speed ("Stop and keep" ينهي Partial كComplete) | **IMPLEMENT NOW** (مسار single-stream فقط — للsegmented رفض مسمى لأن staging preallocated بحجم كامل مع فجوات = فساد) | httpdl.rs (DownloadOptions.on_stop: OnStop) + bridge /add باراميتر |
| R8-3 | تعلّم حدود المضيف من 403-بعد-نجاح-سابق + connection-reset قبل أي byte | Prism ARCHITECTURE §4.2 (403-after-probe + resets تخفض target count) | **IMPLEMENT NOW** (soft: نصف السقف بلا backoff زمني — 403 قد يكون جواب رابط لا مضيف) | httpdl.rs HostLimiter (saw_success + record_forbidden + record_soft_limit) |
| R8-4 | تغيير URL أثناء التشغيل (change_url / Refresh download address) — الكود نفسه يوثقها "documented future feature" | Prism change_url + Ghost Edit-Task-URL (بعد تحقق حجم/محتوى) | **IMPLEMENT NOW** (قناة url_update تُقرأ قبل كل chunk في segmented_run + تحديث journal url؛ للsingle-stream قبل البدء؛ الbridge يتحقق بprobe: نفس الحجم أو بلا حجم) | httpdl.rs + engine.rs (url_updates map) + bridge.rs (/items/url) |
| R8-5 | سياسة duplicate-URL عند الإضافة (ask/numbered/resume/allow) | MDM adding-downloads (ask · numbered · overwrite-on-complete · resume-if-complete-else) | **IMPLEMENT NOW** (ask=409 duplicate مسمى يترك القرار للcaller · numbered=اسم مرقّم · resume=done بنفس URL يعيد existing_id بدون تنزيل ثاني · allow=سلوك قديم) — overwrite-on-complete staging مؤجل (معقد، مرجع ROADMAP) | engine.rs (add_checked + AddRefusal) + settings v5 (duplicate_policy) + bridge /add |
| R8-6 | تنزيلات دفعية مرقّمة (قالب + from-to + step + zero-pad + حروف) بمعاينة عدد وحد أمان | MDM asterisk-URL + Ghost [1-100]/[a-f]/step + Prism batch | **IMPLEMENT NOW** (سقف 500 ناتج — رفض مسمى فوقه) | batch.rs (جديدة) + bridge /add-batch |
| R8-7 | استيراد/تصدير قوائم .ef2 (توافق IDM-class: blocks بreferer/cookie/UA/filename) | MDM import/export .ef2 + Ezoo ef2.rs (سلوك الصيغة العلني) | **IMPLEMENT NOW** (تصدير bare-URL blocks + استيراد مع إفصاح صريح: رؤوس referer/cookie/UA لا تحملها add عندنا بعد — لا صمت) | ef2.rs (جديدة) + bridge /a72list?format=ef2 · /a72list/import-ef2 |
| R8-8 | إعادة تسمية العنصر (rename display-name) + المسار للعرض | qBT WebAPI rename + copy path | **IMPLEMENT NOW** (اسم العرض فقط — لا تحريك ملفات صامت) | engine.rs set_name + bridge /items/name |
| R8-9 | أمر post-completion (run external command عند اكتمال عنصر) بplaceholders | qBT Options (Run external program) + MDM on-done + Ghost plan + Ezoo | **IMPLEMENT NOW** (افتراضي OFF — spawn مباشر بلا شِل، تجزئة بسيطة باقتباس مزدوج، placeholders {path}{name}{url}{sha256}{category}، النتيجة تُسجل events فقط) | settings v5 (on_complete_command) + engine.rs fire_on_complete |
| R8-10 | إحصاءات (stats session/all-time + توزيع الحالات) | qBT Statistics dialog + speed graphs | **IMPLEMENT NOW** (counters صادقة: session started_unix/completed/failed/bytes + توزيع مشتق من items — لا أرقام مخترعة) | engine.rs + bridge /stats |

### 1-ج) المشاكل المشتركة وكيف حلّوها (طبّقنا ما يناسبنا):
- **slow-tail segment** → Prism work-stealing؛ عندنا chunk-queue ديناميكي بالفعل (لا worker مرتبط
  بsegment — القسمة بالCHUNK من أي segment بclaim متقدم) — **موجود، لا تغيير** (موثق لتفادي الشائع).
- **resume فوق ملف تغيّر على السيرفر** → MDM/Prism ETag/Last-Modified/If-Range + حالة file-changed —
  **موجود عندنا** (ChangedOnServer + journal v2) — تحقق كود لا افتراض.
- **تجاوز حدود المضيف** → Prism يتعلم من 403-after-probe وresets أيضًا → نطبّق (R8-3).
- **روابط موقعة تنتهي mid-flight** → Prism change_url بعد تحقق الحجم → نطبّق (R8-4).
- **حذف فوق تعارض أسماء** → MDM duplicate policy صريح عند الإضافة → نطبّق (R8-5).

### 1-د) المراجع المفيدة (سلوكية، تُنفَّذ لاحقًا — موثقة في ROADMAP):
API keys + incremental sync rid (qBT WebAPI) · aria2-RPC addUri/getVersion محدود (Ghost/MDM) ·
HLS/m3u8 (Ezoo hls.rs سلوكًا — فرعنا hls.rs موجود جزئيًا) · native messaging host (الثلاثة) ·
hand-back-to-browser عند توقف التطبيق (MDM) · per-site rules + proxy (MDM/Prism) · TLS fingerprint
(Ghost — تبعية ثقيلة) · ZIP remote preview (MDM) · site grabber (MDM/Prism) · إشعارات مؤجلة
fullscreen (MDM) · server geo/RTT (MDM) · onboard update channel موقّع (Ezoo/Prism SHA256SUMS).
**خارج النطاق ذاتيًا (مرفوض بقرار):** تورنت/eD2k (نطاقنا HTTP-first) · debrid accounts · GeoIP
flags · Android الآن · نسخ هوية MDM/IDM التصميمية.

## 2) عقد الواجهة المفروض من المنسق (لا تصادم ملفات — كل زوج يملك ملفاته)

- **الزوج I-1 يملك httpdl.rs فقط:** DownloadOptions += `pub on_stop: OnStop` (enum: ResumeDefault |
  FinalizePartial، default ResumeDefault) + `pub url_update: Option<Arc<Mutex<Option<String>>>>`؛
  DownloadReport += `pub checksum_warning: Option<ChecksumNotice>` (struct pub: source/expected/actual
  strings)؛ ProbeInfo += `pub content_md5_b64/content_goog_md5_b64/content_digest: Option<String>`؛
  HostLimiter += saw_success داخل HostDiscipline + `record_forbidden(host)` (نصف سقف فقط لو
  saw_success) + `record_soft_limit(host)` (نصف سقف دائمًا)؛ segmented_run يقرأ url_update قبل كل
  chunk ويحدّث current_url في الjournal؛ stop-keep: فقط في مسار single-stream (known_size==0 &&
  !accept_ranges) → rename staged عبر never_overwrite + report بدون SHA مع attempt note صريح؛
  header-checksum: MD5 (crate::md5) على الbytes المجمّعة، mismatch → checksum_warning (استمرار).
- **الزوج I-2 يملك engine.rs + settings.rs فقط:** settings SCHEMA_VERSION 4→5 (حقلان جدد:
  duplicate_policy: String default "allow" (توافق سلوك قديم) · on_complete_command: Option<String>
  default None) + migration v4→v5 بقيمة أولًا؛ engine += `add_checked(...) -> Result<String,
  AddRefusal>` (AddRefusal::Duplicate { existing_id, policy } مع Serialize) وadd() القديم wrapper
  Allow (توافق الاختبارات)؛ += set_name(id,name)->Result (non-empty، ≤200 char)؛ += stats atomics
  (st_completed/st_failed/st_bytes + started_unix) تُحدَّث في كل Done/Failed؛ += fire_on_complete
  (spawn مباشر بلا شِل + placeholders + log النتيجة)؛ += url_updates: Mutex<HashMap<String,
  Arc<Mutex<Option<String>>>>> + request_url_change(id,new_url)->Result (نشط: عبر القناة؛ غير نشط:
  تحديث url مباشر) + url_update_channel(id) للاستخدام الداخلي عند بدء التنزيل.
- **الزوج I-3 يملك batch.rs + ef2.rs + lib.rs (سطرا mod فقط):** batch::expand(spec: BatchSpec) ->
  Result<Vec<String>, String> (struct pub BatchSpec { template, placeholder: Placeholder enum
  Asterisk|NumBraces|AlphaBraces, from: u64, to: u64, step: u64 default 1, pad_width: usize default 0
  }، سقف 500، خطأ مسمى)؛ ef2::export_ef2(urls: &[String]) -> String + ef2::import_ef2(text) ->
  Result<Vec<Ef2Entry>, String> (Ef2Entry pub {url, referer, cookie, user_agent, filename} — referer/
  cookie/UA اختيارية؛ block غير مغلق → خطأ مسمى؛ سطر خارج block: URL نقي).
- **الزوج I-4 يملك bridge.rs + tests/bridge_gate.rs (بعد اكتمال I-1..I-3 ومرور البوابة):** /items/url
  · /items/name · /stats · /add-batch · /a72list?format=ef2 · /a72list/import-ef2 · /add يقرأ
  duplicate_policy من settings + باراميتر policy اختياري → 409 {code:"duplicate", existing_id,
  policy} عند Ask · queue_json يعرض checksum_warning عند وجوده · استيراد ef2 عبر add_checked مع
  إفصاح صريح عند وجود referer/cookie/UA ("imported URL-only").

## 3) خطة الدورات (نمط R7 — حتى 4 دورات مع مراجعة متبادلة)

- **الدورة 1 (I-1 + I-2 + I-3 بالتوازي)** → بوابة cargo fmt/clippy/test → مراجعة متبادلة بين
  الأزواج الثلاثة → إصلاح كل ملاحظة.
- **الدورة 2 (I-4)**: bridge endpoints وفق العقد + اختبارات bridge_gate → بوابة → مراجعة متبادلة
  (I-4 يراجع httpdl/engine، المنسق يراجع bridge).
- **الدورة 3 — التشغيل الحي**: بناء CLI + سيرفر اختبار + سيناريوهات حية L42.. (duplicate 409 ·
  numbered · resume-policy · rename · stats · add-batch حي · ef2 export/import حي · stop-keep على
  تيار بلا طول · header-checksum عبر سيرفر يبعث Content-MD5 · url-change حي على ميرور) — أي عيب
  يُمسك يُصلح فورًا red/green.
- **الدورة 4 — التحديث الشامل + الإقفال**: PORTING-MAP · README-V2 · LIVE-RUN-LOG · PROGRESS-R8
  · 7-V2-DELTA §V · 0-START · 8-MASTER · important do 2.24.0 · BRIDGE-API (7-EXTENSIONS-PACKAGE) ·
  سكربت التحقق (عدد الملفات) · إعادة التجميع · ROUND 34/35 من فك ضغط نظيف · التقرير النهائي.

## 4) سجل التنفيذ (يُحدث بعد كل خطوة)

- [x] 0. قراءة الملفات + فك الحزمة (208 ملفًا) + تثبيت Rust 1.100.1 + فحص الكود (§0) — قبل أي تعديل.
- [x] 1. الحصاد الحي من الروابط السبعة بثلاثة أزواج بحث (R-A/R-B/R-C) — كل مصدر فُتح فعلًا (§1-أ) —
  والتحقق من كل ترشيح ضد الكود الفعلي قبل اعتماده (§1-ب) — **Approval Record** = عمود القرار.
- [x] 2. عقد الواجهة (§2) — مثبت قبل إطلاق الوكلاء.
- [x] 3. **الدورة 1 — التنفيذ I-1/I-2/I-3 — مكتملة (انقطاع تبليغ اثنين أكمله المنسق بالفحص):**
  - I-3 (batch.rs 296 سطرًا + ef2.rs 235 سطرًا + lib.rs سطران): 20 اختبارًا — expand (asterisk/
    {n}/{a} · pad · step · سقف 500 eager · guards checked_add وpad≤32) وef2 (blocks + مفاتيح
    غير حساسة الحالة + رفض برقم سطر + roundtrip). التسليم وصل كاملًا.
  - I-1 (httpdl.rs 2102→2518 سطرًا): OnStop {ResumeDefault, FinalizePartial} · DownloadOptions.
    on_stop/url_update · ChecksumNotice + DownloadReport.checksum_warning · ProbeInfo ثلاثة حقول
    هيدرات (Content-MD5/x-goog-hash/Digest/Repr-Digest) · b64_decode داخلي · HostLimiter
    saw_success + record_forbidden (نصف سقف فقط بعد نجاح سابق) + record_soft_limit (reset قبل
    byte) · stop-keep للمسار single-stream فقط (حارس صريح: segmented يُتجاهل بنوتة) ·
    url_update يقرأ قبل كل chunk + current_url في الjournal. +6 اختبارات engine_http (14→20).
  - I-2 (engine.rs 1147→1663 + settings.rs v4→v5): duplicate_policy ("ask|numbered|resume|allow"
    default allow + validate مسمى + migration بقيمة أولًا) · on_complete_command (None default) ·
    add_checked + AddRefusal{Duplicate{existing_id, policy}} (Serialize) + add() القديم = Allow ·
    numbered_name · set_name (رفض فارغ/201+) · stats_json (session counters حقيقية عند كل
    Done/Failed + توزيع مشتق) · fire_on_complete (spawn بلا شِل + placeholders {path}{name}{url}
    {sha256}{category} + log النتيجة) · url_updates mailboxes + request_url_change + ربط
    DownloadOptions.url_update في add/resume. + اختبارات r8_engine_gate.rs (589 سطرًا، 11 اختبارًا)
    + settings v5 tests. انقطعت رسالة التبليغ — **الكود وصل كاملًا والمنسق أثبته بالبوابة**.
  - **البوابة الفعلية للدورة 1: PASS — 242 اختبارًا** (10 cli + 89 lib + 18 auto + 20 bridge +
    3 commit + 21 engine_gate2 + 20 engine_http + 11 honesty + 6 misc + 13 org + **11 r8_engine_gate**
    + 20 rssrules) · fmt 0 · clippy -D warnings 0 · صفر تبعيات جديدة · صفر unsafe.
- [x] 4. **الدورة 2 — bridge I-4 + مراجعة متبادلة — مكتملة بالتراضي:**
  - I-4 (bridge.rs + bridge_gate): /add بنظام السياسات (409 refusal بجسم Serialize الحرفي،
    الحارس القديم Active-twin 409 already-in-queue بقي قانونًا سلكيًا) · /add-batch · /stats ·
    /items/url · /items/name · /a72list?format=ef2 · /a72list/import-ef2 (headers_dropped
    + إفصاح صريح) · بنية stop_switch لتخفيف حجز المنافذ في الاختبارات (19 منفذًا مقابل 35
    راكنًا). +35 اختبارًا → 257. ملاحظات المراجعة المتبادلة الخمس مسجلة ومعالجة أدناه.
  - **المنسق (إغلاق ملاحظات I-4):** (1) توحيد derive_url_name عبر نشر httpdl::file_name_from_url
    (قانون التسمية واحد لا ثلاث نسخ) · (2) مسارَي /settings/duplicate-policy و
    /settings/on-complete بنمط /speed (الحقول الجديدة كانت غير قابلة للتغيير وقت التشغيل)
    + اختباران سلكيان · (3) **توصيل stop_keep من /add إلى DownloadOptions.on_stop** (كانت
    R8-2 غير موصولة من الجسر — unwired capability) + اختبار سلكي stop-keep كامل عبر الجسر
    بتيار بلا طول → Done بملف حقيقي. **البوابة: 260 ثم 261.**
- [x] 5. **الدورة 3 — التشغيل الحي — مكتملة (الخام في LIVE-RUN-LOG: 32 مدخلًا، exit 0):**
  - البنية: ثنائي حقيقي serve على 7272 + 4 سيرفرات خام محلية (نمط engine_http) + عميل
    موقّع v2 بنش MV3 (tools/bridge_client_live_r8.py + tools/live_servers_r8.py داخل الحزمة).
  - **L42..L50 كلها حية وناجحة** (التفصيل في LIVE-RUN-LOG): duplicate ask/resume/numbered ·
    runtime policy settings · **hook أنطلق فعليًا** بمسار {path} بديلًا · add-batch + السقف ·
    ef2 تصدير/استيراد + إفصاح headers_dropped + خطأ برقم سطر · **تغيير URL mid-flight حي**
    (slow→fast اكتمل 6.9s) · /stats عدادات متسقة · **stop-keep حي: live.bin نهائي على
    القرص 348,160 بايت** · header checksum ناعم (اكتمل لا فشل). البنود الحية: L42 duplicate
    policies · L43 runtime settings · L44 hook fire · L45 add-batch · L46 ef2 · L47 url-change ·
    L48 /stats · **L49 stop-keep** · L50 checksum ناعم.
  - **عيبان حقيقيان مسكوهما حيًا وأُصلحا red/green:**
    - D1: صمت التيار يعلّق pause حتى 300s (read محجوب) → timeout_read(1s) + فحص stop عند
      كل timeout + **progress tick على الثواني الصامتة** (0 B/s صادق بدل تجميد) — red:
      engine_http::single_stream_pause_reaches_worker_while_server_is_silent (فشل قبل،
      green بعد) — 21/21.
    - D2: sidecar بلا EOF يعلّق البدء حتى 10s → timeout_read(1s) وكل ما وصل ضمن الميزانية
      هو ما يُفحص.
    - **قانون ureq المدون**: Request-level .timeout() **يستبدل** socket read timeout عند كل
      قراءة (DeadlineStream) — نقاط النداء المصلحة تعتمد agent timeout_read + حارس حلقة.
- [x] 6. **الدورة 4 — التحديث الشامل + الإقفال — مكتملة:**
  - LIVE-RUN-LOG (الخام R8) · PROGRESS-R8 (هذا الملف) · PORTING-MAP §9 · README-V2 ترويسة
    وجدول R8 · BRIDGE-API (7-EXTENSIONS-PACKAGE) المسارات الجديدة + stop_keep + السياسات ·
    7-V2-DELTA §V · 0-START-HERE-V2 بند 25 · 8-MASTER سلسلة R8 · 0-FULL-BUILD خطا batch/ef2 ·
    important do 2.24.0 · verify_v2kit.py (214 ملفًا / 241 مدخلًا + فحوص R8) · تقرير الجولة
    (download) · إعادة التجميع + ROUND 34 (داخلي) وROUND 35 (خارجي من فك ضغط نظيف).
  - **البوابة النهائية للجولة: 261 PASS / 0 FAIL · fmt 0 · clippy -D warnings 0 · صفر
    تبعيات جديدة · صفر unsafe** (fmt/clippy/test مباشرة قبل التجميع — الخام GATE-R8.log).
- [x] 7. ROUND 34 داخلي + ROUND 35 خارجي من فك ضغط نظيف: **متطابقتان — 349/352 PASS · 3 skipped (--orig) · 0 FAIL**
  + fmt 0 · clippy 0 · cargo test **261 PASS** من كليهما (الخام appended في verification/VERIFY-LOG.txt داخل
  الحزمة + [POST-35]). الحزمة النهائية: **215 ملفًا / 242 مدخلًا** (36.3MB) — sha256 مسجل خارج الحزمة في
  download/AFRAIM72-V2.10-ROUND-REPORT.md (قانون عدم الإحالة الذاتية). درس مسجل: بناء cargo داخل مجلد الفك
  يُنشئ target/ الذي يتسرب للتجميع إن لم يُستثنَ — التجميع النهائي استثناه صراحةً (-x source/target/*).

## 5) ملاحظات المشاكل والحلول (تُملاء أثناء التنفيذ)

- rustup-init الأول رفض `--component rustfmt clippy` (صيغة غير صحيحة) — حُل بـ--profile default.
- (سيُستكمل أثناء الدورات)
