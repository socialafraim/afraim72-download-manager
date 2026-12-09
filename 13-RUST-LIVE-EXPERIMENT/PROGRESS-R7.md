# PROGRESS-R7 — سجل تقدم جولة v2.10-R7 (تنفيذ حصاد المشاريع المشابهة على قلب Rust)

> الجولة: v2.10-R7 · التاريخ: 2026-12-03 · الأساس: الشجرة المسلَّمة 2.22.0 (بوابة 66/66 مؤكدة)
> العقد: استخراج مميزات المشاريع المشابهة (research-notes + HANDOFF + 11-COMPARISON) →
> المميزات الغائبة عندنا + التعديلات/الإضافات + المراجع → تطبيق مباشر بلا انتظار →
> حل المشاكل المشتركة بطريقة من حلّوها → وكلاء في أزواج، دورة (سجّل/بلّغ/طبّق) ×4 →
> اختبار كل مرحلة قبل التالية → تحديث شامل → تجميع في AFRAIM72-ALL-IN-ONE-V2-v2.10.zip.
> القوانين: قانون الحقيقة (لا «شغال» بلا قياس) · clean-room · red-before-green للإصلاحات ·
> الأحكام البايتية لا بالعرض (درس RTL ×4) · الافتراضي صفر صلاحيات إضافية.

## 0) خط الأساس (مقيس قبل أي تعديل)

- البوابة على الشجرة كما سُلّمت: **PASS — fmt 0 · clippy -D warnings 0 · 66/66**
  (26 lib + 20 bridge + 14 engine_http + 6 misc) — log: cache/qa/gate-20261202T175351Z.log.
- الأداة: rustc/cargo 1.100.1 (ثُبّتت في هذه الجلسة — الساندبوكس أعيد تدويره).
- crates.io متاح (HTTP 200) — لا حاجة لتبعيات جديدة في هذه الجولة (MD5 يُكتب داخليًا وفق RFC 1321 — clean-room).

## 1) الحصاد المستخرج من المشاريع المشابهة (Research-Only → القرار)

### 1-أ) مميزات موجودة عندهم وغير الموجودة عندنا — المعتمدة القابلة للتنفيذ الآن (D14 + H + O):
| # | الميزة | المصدر المنافس | القرار الملزم | موضع التنفيذ |
|---|---|---|---|---|
| F1 | الطبقة التنظيمية: فئات متعددة المستويات + save-path لكل فئة + Auto-TMM | qBittorrent (سلوك لا كود — GPL) | D14-1/2/3 + H-6 | organize.rs + settings v3 |
| F2 | tags متعددة لكل عنصر | qBittorrent | D14-1 | engine.rs |
| F3 | بحث متقدم في القائمة (نص/فئة/وسم/نطاق حجم/حالة) | qBT/MDM-class | O-8 | engine.rs + /queue |
| F4 | RSS auto-rules بمخزن + استيراد/تصدير/استنساخ قواعد | qBittorrent | H-8 | rss rules store |
| F5 | Watched folders | qBittorrent | D14 | watcher.rs |
| F6 | تراجع Undo بعد الحذف (نافذة 5ث) | HANDOFF:631 | H-1 | engine.rs trash |
| F7 | mirrors failover للتنزيل الواحد | aria2/IDM-class | D14-5 | httpdl.rs |
| F8 | HTTP Digest auth (MD5/SHA-256, RFC 2617/7616) | aria2/IDM-class | D14-5 | httpdl.rs + md5.rs |
| F9 | حدود مضيف متعلمة (429/503 → backoff لكل مضيف) | Prism/محركات المنافسين | R-1/R-2 §7-4.1 | httpdl.rs |
| F10 | اكتشاف checksum جانبي تلقائي (.sha256/SHA256SUMS) | IDM/HANDOFF:981 | H-4 | httpdl.rs + CLI |
| F11 | توكن CLI من ملف (لا توكن في تاريخ الشِل) | HANDOFF:1286 | H-19 | CLI serve |
| F12 | مزامنة قائمة التنزيلات (.a72list تصدير/استيراد) | O-3 | listio.rs + /a72list |
| F13 | تفاصيل الفقد الجزئي (عدد/أسماء النواقص) | O-10 | engine.rs + journal |
| F14 | تخطي عناصر بلاي-ليست المنزّلة | O-6 | video.rs manifest |
| F15 | حذف المجلدات الفارغة بعد Remove files (بفحص) | O-9 | engine.rs |
| F16 | ربط alt-speed windows + quota بالمحرك فعليًا | qBT (F-004) + D14 | sched.rs + engine |

### 1-ب) المشاكل المشتركة وكيف حلّوها (نطبّق الحل المناسب):
- فشل المضيف المؤقت يُسقط التنزيل → حدود لكل مضيف + backoff متعلم (المرجع: سلوك
  محركات aria2/qBT الموصوف في research-notes — مواصفة سلوك لا كود).
- التحقق من السلامة بلا تدخل مستخدم → sidecar تلقائي بجوار الرابط (H-4).
- توكن سطر الأوامر يتسرب لتاريخ الشِل → ملف توكن (H-19).
- فساد الاستئناف/العد المزدوج → محلولان عندنا R6 (redo-list + pos متصل) — لا شيء يُعاد.

### 1-ج) المراجع المفيدة:
RFC 1321 (MD5 test vectors) · RFC 2617/7616 (Digest auth) · HANDOFF سطور
H-1/H-4/H-8/H-19 · research-notes F-matrix · 11-COMPARISON §6/§7 (ledger).

### 1-د) خارج النطاق (لا يُنفَّذ ذاتيًا — موثق في السجلات):
الرباعي F-033/F-039/F-040/F-041 · Telegram D16 · F-042..F-045 مرفوضة · NTLM
(sspi ويندوز — مسمّى spike) · H-22..H-25 مؤجلة بقرار مالك.

## 2) خطة الدورات ×4 (كل دورة: زوجان متوازيان → بوابة → مراجعة متبادلة → ترضٍ → تسجيل)

- **الدورة 1 (A+B) — الطبقة التنظيمية:** A: settings v3 (CategoryCfg/parent/save_path/auto_tmm
  + save_roots + هجرة v2→v3) + organize.rs (تحقق شجرة الفئات/الأسماء + حارس path-traversal) +
  listio.rs (.a72list تصدير/استيراد) · B: engine.rs (tags + set_category بسياسة ask-move + بحث
  متقدم) + bridge (/categories ×3 + /items/category + /items/tags + /queue?query + /a72list) + اختبارات.
- **الدورة 2 (C+D) — الأتمتة:** C: مخزن RSS rules + استيراد/تصدير/استنساخ (H-8) + مطابق
  قواعد-على-خلاصة · D: watched folders + trash/undo (H-1) + ربط alt-speed/quota بالمحرك.
- **الدورة 3 (E+F) — المحرك:** E: mirrors failover + Digest auth + md5 داخلي + حدود مضيف
  متعلمة + sidecar checksum (H-4) · F: partial-loss report (O-10) + playlist skip (O-6) +
  delete-empty-folders (O-9) + token-file (H-19).
- **الدورة 4 (G+H) — التشغيل الحي والإقفال:** G: تشغيل حي شامل للسيناريوهات الجديدة على
  الجسر الحقيقي (L34..) + README-V2/PORTING-MAP · H: التحديث الشامل لكل ملفات الحزمة
  (7-DELTA §U · 0-START بند 24 · 8-MASTER السلسلة + الجولات · important do 2.23.0 ·
  سكربت التحقق + العدادات) + إعادة التجميع + دورتا فحص (32 داخلي + 33 خارجي).

## 3) سجل التنفيذ (يُحدث بعد كل خطوة)

- [x] 0. قراءة الملفات الخمسة + فك الحزمة + قياس البوابة 66/66 (الأساس — gate-20261202T175351Z.log).
- [x] 1. الحصاد والأولويات (هذا الملف §1/§2).
- [x] 2. **الدورة 1 (A+B) — الطبقة التنظيمية — مكتملة بالتراضي:**
  - A: settings **v3** (CategoryCfg/parent/save_path/auto_tmm + save_roots + هجرة v1→v2→v3
    أحادية الاتجاه بقيمة أولًا) + `organize.rs` (تحقق شجرة الفئات/الأسماء + حارس
    path-traversal fail-closed بcanonicalize + تطبيع الوسوم) + `listio.rs` (.a72list
    تصدير/استيراد — schema+version+ids فريدة — 11 حقلًا معلنة).
  - B: engine.rs (tags + set_category بسياسة ask-move — لا تحريك ملفات صامت أبدًا +
    move_item_file برفض overwrite ورفض الهروب من الجذور + بحث متقدم AND + a72list
    merge/replace تحويلي) + bridge.rs (`/categories` ×3 + `/items/category` + `/items/tags`
    + `/queue?query` + `/a72list` GET/POST — كلها داخل بوابة HMAC نفسها) + serve() يحمّل
    Store ويمرّره.
  - **المراجعة المتبادلة:** X (ملفات A) = SATISFIED ب11 ملاحظة MINOR/LOW · Y (ملفات B) =
    NEEDS-FIXES ب1 MAJOR (نصف-تعديل في /categories/remove force كان يسمّم الشجرة —
    أُثبت حيًا) + 2 MINOR + 3 LOW — **نُفّذ كل حرف** ثم:
  - **البوابة النهائية للدورة: PASS — 96 اختبارًا** (43 lib + 20 bridge + 14 engine_http
    + 6 misc + 13 org_gate) · fmt 0 · clippy -D warnings 0.
  - دروس الدورة: التحقق-على-النسخة قبل أي تعديل حي (درس الtransactional discipline) ·
    الوكيلان يعملان بالتوازي دون تصادم بملفات منفصلة وعقد واجهة مفروض من المنسق.
- [x] 3. **الدورة 2 (C+D) — الأتمتة — مكتملة بالتراضي:**
  - C: `rssrules.rs` — مخزن قواعد RSS (schema "a72rss-rules" v1 · save ذرّي بtemp فريد
    pid+counter · SEEN_CAP 500 بحدود مقاسة بالضبط · matching يونيكود to_lowercase ·
    dedupe روابط داخل الخلاصة · clone بنسخة منظفة + seen فارغ · تصدير/استيراد · 20 اختبارًا).
  - D: settings **v4** (watched_folders + alt_speed_windows + watch_interval_secs + هجرة) ·
    sched::civil_from_unix (Hinnant — 7 حقب تحققت مقابل GNU date + سالب/تجاوز) · httpdl
    Pacer (sleep-only · stop-aware · slack = chunk واحد · 77.40s قياسًا على 1MB@100kbps
    مقابل 77.4 نظريًا) · engine trash (H-1 — retention 5ث · purge حقيقي مسجل · restore
    صادق Missing عند files_removed) · effective_limit_kbps (اليدوي يسبق النافذة) ·
    watched.rs (.a72list/.txt → استيراد ثم إعادة تسمية .imported بترقيم لا-كتابة-فوق) ·
    bridge (`/rss/rules` ×7 · `/trash` ×2 · `/watched` ×4 · `/speed` ×3) بcommit_settings
    (clone→persist→نسخة الجسر→لقططة المحرك) · serve: خيطا scanner/purge + --utc-offset-min
    + get --limit-kbps · ladder_sleep أصبح stop-aware (≤1s زمن إيقاف بدل ≤7s).
  - **المراجعة المتبادلة:** M (ملفات C) = NEEDS-FIXES ب1 MAJOR (temp مشترك في save
    المتزامن — أُثبت بالتداخل) + 4 MINOR + 4 LOW · N (ملفات D) = SATISFIED ب2 MINOR + 7 LOW
    — **نُفّذ كل حرف** (8 خيوط×25 حفظًا متزامنًا اختبارًا · يونيكود matching · إعادة تسمية
    مرقمة · saturating_mul · /categories/* هاجرت لcommit_settings · season/episode
    غير الصالح 400 مسمّى بدل الإسكات).
  - **البوابة النهائية للدورة: PASS — 147 اختبارًا** (53 lib + 18 auto + 20 bridge +
    3 commit + 14 engine_http + 6 misc + 13 org + 20 rssrules) · fmt 0 · clippy 0.
- [x] 4. **الدورة 3 (E+F) — المحرك والنزاهة — مكتملة بالتراضي:**
  - E: `md5.rs` داخلي (RFC 1321 — 7 ناقلات رسمية + تزايدي=لمرة-واحدة + **16/16 بصمة
    مطابقة لـmd5sum على مدخلات عشوائية 1MB وحدود padding**) · Digest auth (RFC 7616/2069 —
    MD5+SHA-256+القديم no-qop، إعادة محاولة واحدة، أسماء أخطاء مسمّاة) · mirrors failover
    عند الprobe (الشبكي/5xx/408/429 فقط — 404 جواب حقيقي) بDownloadReport {final_url,
    attempts, sidecar} · HostLimiter (429/503 → backoff لكل مضيف + سقف اتصالات متعلَّم
    نصف-لكل-خنق بأرضية 1) · sidecar تلقائي (H-4): U.sha256 ثم SHA256SUMS بقاعدة
    الفراغين، تشوه = معلومة مسمّاة واستمرار، هاش المستخدم يسبق دائمًا.
  - F: loss_report (O-10) بأرقام من الjournal نفسه (+اختبار بتنزيل جزئي حقيقي
    ومقاطعة وعدّ يدوي للjournal على القرص) · sweep_empty_dirs (O-9) تصاعدية بلا جذر ·
    plan_playlist (O-6) نقي مع exists-مرة-واحدة-لكل-عنصر · read_token_file (H-19) ب64-hex
    مفروضة ومصفوفة أخطاء كاملة · bridge: /items/loss + /maintenance/sweep-empty-dirs
    (confirm مطلوبة) + /add بمفاتيح mirrors/credentials بلا أي صدى للسر · queue_json
    provenance via/attempts فقط عند chain>1.
  - انقطاع بنية تحتية أثناء الدورة: الوكلاء أنهوا الكود لكن انقطع تبليغهم — المنسق أكمل
    بنفسه: إصلاح clippy واحد + **deadlock حقيقي في اختبار sweep** (حارس Mutex حي عبر
    النداء الثاني — درس مدون) + إصلاحا توقيع v2 لGET-with-query في اختبارَي loss.
  - **المراجعة المتبادلة:** P (ملفات E) = SATISFIED (تحقق MD5 مقابل md5sum مستقلًا 16/16
    + محقق Digest يعيد الحساب فعلًا) ب4 MINOR + 2 LOW · Q (ملفات F) = SATISFIED بعد
    **مسح كل مواضع MutexGuard** في engine/bridge/tests (لا deadlock متبقٍ) ب4 LOW —
    **نُفّذ كل شيء**: اختبار legacy no-qop (اكتشف فحص nc المبكر الذي كان يمنع الفرع —
    أُعيد الترتيب) · اختبار sidecar المشوه · اختبار «المرايا لا تُسأل عند صحة
    الأساسي» · SHA256SUMS بقاعدة الفراغين لأسماء الملفات ذات المسافات · إعادة صياغة
    وثيقة bytes · المدد المفقودة الدقيقة من الjournal · حالتا token-file (65/0-byte) ·
    اختبار سلكي لfailover عبر /add حقيقي · SCOPE note لتعلّم الخنق (probe فقط).
  - **البوابة النهائية للدورة: PASS — 197 اختبارًا** (10 cli + 62 lib + 18 auto + 20
    bridge + 3 commit + 20 engine_gate2 + 14 engine_http + 11 honesty + 6 misc + 13 org
    + 20 rssrules) · fmt 0 · clippy -D warnings 0 · صفر تبعيات جديدة · صفر unsafe.
- [x] 5. **الدورة 4 (G+H) — التشغيل الحي والإقفال:**
  - **G (المنسق مباشرة — التشغيل الحي L34..L41، الخام في LIVE-RUN-LOG):**
    L34 sidecar تلقائي (.sha256 ثم SHA256SUMS — أرقام متحققة بلا علم يدوي + دليل حي
    لتخطيط ubuntu الفرعي المُفوَّت بصدق) · L35 failover حي (ميت→thinkbroadband
    10MB·SHA ✓) · L36 Digest حي (سيرفر يعيد الحساب: RESPONSE_OK=True + رفض مسمّى
    لكلمة خاطئة) · L37 throttle حي (46.8s مقابل أرضية 46.4s @200kbps·SHA ✓) ·
    **L38 استئناف 100MB عبر ثلاث عمليات اكتمل بالقيمة المنشورة حرفيًا cc844cac…**
    (واتمرك 45MB → 96.1% → 429 حقيقي مسمّى → استئناف → 100.0%) · L39 جلسة الجسر
    الموسعة (فئات/وسوم/بحث/a72list/trash-restore/speed-windows/watched-drop/rss-rules
    حية كلها) · L40 فقد جزئي حي (have 51,314,688 · missing 53,542,912 · 33 مدى ·
    48.9%) + رفض مسمّى لعنصر منجز + sweep حي (removed:4·الجذر باقٍ) · L41
    token-file/مثيل-واحد/رفضات exit-2/قفزة 7272→7273 معلنة.
    **5 عيوب حية مُمسكة ومُصلحة** (كلها بإصلاح+اختبار): لصيقة failover غير المكتسبة ·
    pre-probe الCLI يموت قبل المرايا (→ probe_candidates) · حلقة هدر ضد range-lying
    (→ حارس Content-Range + اختبار lie_range) · save_roots الحرفي القديم (→ تسوية
    serve) · غياب /items/remove (→ أُضيف بالنطاقات الثلاثة + حلقة trash سلكية).
  - **البوابة النهائية للجولة: PASS — 198 اختبارًا** (fmt 0 · clippy -D warnings 0 ·
    صفر تبعيات جديدة · صفر unsafe) — GATE-ROUND32.log (بديل ROUND28 بنمط الجولات).
  - **H (التحديث الشامل):** PORTING-MAP §6-§8 · README-V2 ترويسة وجدول · LIVE-RUN-LOG
    L34..L41 · PROGRESS-R7 (هذا الملف) — ثم وكيل الوثائق (7-DELTA §U · 0-START بند 24 ·
    8-MASTER السلسلة والجولات و§11-ب · important do 2.23.0 · Docs README · 2-AI ·
    0-FULL · 1-START) + سكربت التحقق (208 ملفًا / 235 مدخلًا) + إعادة التجميع +
    ROUND 32/33 — ثم مراجعة متبادلة نهائية حتى التراضي.
- [x] 6. التحديث الشامل + التجميع + دورتا التحقق + التسليم: مكتملة — مزامنة المرايا بايت-ببايت (U11) · سلسلة سكربت التحقق U1..U13 خضراء: **337/340 PASS · 3 skipped (--orig) · 0 failed · exit 0** — ROUND 32 داخلي وROUND 33 خارجي من فك ضغط نظيف بمجاميع متطابقة (الخام في VERIFY-LOG + ملاحظة POST-33: إعادة تشغيل من الزيب النهائي exit 0 بنفس الإجماليات) · الجولة 32 = GATE-ROUND32.log ‏198/198 PASS · إصلاح التقرير الشارد (AFRAIM72-V2.10-ROUND-REPORT.md بقي نسخة download فقط وفق اصطلاح الجولات) · بصمة التجمعة النهائية مُسجَّلة خارج الحزمة (تقرير الجولة في download + رسالة التسليم) وفق قانون عدم الإحالة الذاتية — تم التسليم.

## 4) ملاحظات المشاكل والحلول أثناء التنفيذ (تُملاء الوكلاء والمنسق)

- الوكيل B انتظر وصول وحدات A بالاستقصاء (عقد الواجهة مفروض مسبقًا) — لا تصادم ملفات.
- نبضة بوابة عابرة أثناء التعديل المتوازي (unused mut مؤقت من B) — حُسمت ذاتيًا خلال 2 دقيقة.
- خطأ منسق: عدّت حقول A72Record «12» في الإحالة والصحيح 11 — صُحح بسطر مصالحة فوق الstruct.
