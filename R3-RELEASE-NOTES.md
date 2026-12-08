# R3-RELEASE-NOTES — جولة v2.10-R3 (الختام) — الحزمة النهائية AFRAIM72-ALL-IN-ONE-V2-v2.12.zip

> **الإصداران (كلاهما معلن بصدق):** سطر الحزمة **v2.12** (تتبع تسلسل الجولات — اسم هذا الـzip) / **workspace 2.14.0** (تتبع تسلسل ملف التنسيق في Cargo.toml). الرخصة Apache-2.0 (قرار المالك D1). الاختبارات المماسة عند الختم: **343 passed / 0 failed / 3 ignored** (2026-12-05 — كانت 306 قبل الجولة، +37 اختبارًا جديدًا red/green).

## 1) تسوية الخطين (البند الأكبر في R3)
- **حزمة البدء المعلنة حرفيًا:** `AFRAIM72-ALL-IN-ONE-V2.rar → AFRAIM72-ALL-IN-ONE-V23.rar` (123 مدخلًا، sha256 `d0936ebe27c77a28908950c1ff9e31cf9bebd5595cd228fcd32e4224a95dd3d9`) — حزمة مواصفات **بلا أي كود Rust**؛ شجرة `RUST/` بناء مستقل من مواصفاتها وسجلات الجلسات — وليست مشتقة من الخط الموازي.
- الخط الموازي R7–R10 (مجلد `13-RUST-LIVE-EXPERIMENT/` داخل الحزمة): عينة المصدر على القرص 49 ملفًا (Cargo.toml 0.1.0) وسجلاته (بوابة 66→198→261→355) — أرقام الحزمة النهائية المعلنة من المالك (v2.26.0 · 367 اختبارًا · 248 ملفًا · 114 crate · sha256 `0ff666d0…`) **ليست قابلة لإعادة الهاش هنا** لأن الـzip النهائي لهذا الخط غير موجود في الساندبوكس — موثق بصدق كأرقام مالك لا كقياس.
- **RECONCILIATION-MATRIX.md:** كل الـ42 ميزة من R7–R10 → الحالة → الدليل file:line → نقل فعلي **22 بندًا** في R3 (كلها red/green حيث ينطبق) + 13 جزئية + 7 غائبة، والمؤجل المسمى بأسمائه وبديله في كل ملف.

## 2) المنقول فعليًا في R3 (P0 ثم wake من P1)
التصنيفات متعددة المستويات + save_roots + هجرات الإعدادات v1→v2 · .a72list ربط كامل · tags + set_category + بحث متقدم · Digest auth (RFC 2617/7616 + متجه RFC) + Basic · mirrors failover · sidecar checksum تلقائي · token-file · ترويسات checksum ناعمة · stop-keep FTP · تغيير URL mid-flight · سياسات التكرار الأربع · .ef2 استيراد/تصدير · on-complete hook بلا شل مع {path} · /stats · حارس نوع المحتوى · صحة الأسماء (22 محجوزًا + 255 بايت UTF-8) · حارس القرص statvfs · checkpoint (الاستئناف عبر العمليات يحمل البايتات — red/green بايت-ببايت) · بروكسي لكل عنصر · استعلام القائمة · sweep-empty-dirs · **wake حقيقي** (probe 7272..=7290 + spawn detached + native-messaging {"type":"wake"} + `afraim72-cli wake`) · **إغلاق X-FTP MAJOR-3** (pause/cancel مرتبطان بالعامل عبر علم إلغاء في ftp_client::download — stop-keep) · **إصلاح حي: peer_id كان 64-hex فرفضه تتبع أوبونتو — أصبح الـ20 بايت الخام مرمزة بايت-ببايت**.

## 3) الجلسات الحية (2026-12-05)
- **الاستيقاظ وهو مغلق — متحقق كاملًا:** مغلق مؤكد (صفر مستمعين) → `afraim72-cli wake` → `{"action":"spawned","pid":32546}` + تأكيد 7272 → مسار الإكستنشن الحقيقي native-messaging `{"type":"wake"}` → `{"action":"spawned","pid":32581}` + مستمعان → جسر 401/409-replay → لقطة UI → مغلق مجددًا. الأدلة: `WORK/evidence-r3/wake-*.txt` + `wake-08-ui-open-after-native-wake.png`.
- **التورنت عبر الإنترنت — أمانة كاملة:** تعريف أوبونتو الرسمي (HTTPS) وتحقق infohash بثلاث حسابات مستقلة · torrent.ubuntu.com رفض حتى بcurl مثالي («not authorized» — سياسة التتبع) · open.tracker.cl ردّ bencode حقيقي (أقرانه صدى ذاتي) · bt4g = 521 · DHT: UDP متاح (KRPC ردّ من router.bittorrent.com) ومشي 19 عقدة → صفر peers (لا converging lookup — فجوة موثقة) · **صفر قطع من أقران حقيقيين** — الخلية النهائية: «محلي + محاولة إنترنت حية موثقة؛ الأقران الحقيقيون لم يتاحوا».
- **الدورات (§22.8):** الدورات الثلاث السابقة كانت لـR1؛ دورة «كل-مع-كل» على مخرجات R2/R3 نُفذت الآن — `WORK/ROUND-CYCLES-R3.md` (عيبان شكليان أُصلحا: تكرار T-032/T-039 و«601» → 600).

## 4) الرخص والمصدرية
- **21/21** كرات غير محسومة سابقًا حُسمت بأدلة (حزم .crate منزلة تطابق sha256 حقل checksum في Cargo.lock 21/21) — THIRD-PARTY.md §4.3.
- **جدار التوزيع:** 410 متوافقة Apache-2.0 مباشرة · 5 مشروطة MPL-2.0 (التزامها الوحيد: تضمين الإشعارات الخمسة في الثنائي) · **صفر copyleft قوي** — LICENSE-WALL-R3.md.
- صفر ملفات مجهولة المصدر (جرد الـ81 الثنائي مُغلق من R2 ويبقى صالحًا).

## 5) بناء ويندوز
- `RUST/installer/BUILD-ON-WINDOWS.ps1` — سكربت واحد: تحقق sha256 → fmt/clippy/cargo test (**343/0/3**) → build release → iscc AFRAIM72-Setup.iss → SHA256SUMS مع تحقق ذاتي. المتطلبات الدقيقة: Rust ≥ 1.100.1 · VS Build Tools 2022 (C++) · Inno Setup 6.7.3 · WebView2 pv ≥ 90. **ويندوز نفسه غير مُتحقق** — الخلية الصادقة في المقارنة.

## 6) المؤجل المعلن (الجولة القادمة — ببدائل مسماة في كل ملف)
مخزن قواعد RSS · trash/undo · مجلدات مراقبة · تعلم 403 · سجلات مهيكلة + GET /log · جرة كوكيز · /sync · /inspect · POST /app/exit بمحرك فعلي · install-native-host · install-protocol · serve --tray/--hidden · إكستنشن 2.6.0 · HostLimiter المتعلم الكامل · loss_report · تخطي عناصر بلاي-ليست المنزّلة · استرداد poison للـ49 موقع lock().unwrap() في torrent_manager (السبب الجذري للpanic مُغلق بالحارس والاختبار المسمى `a_bencode_valid_torrent_without_file_entries_is_refused_not_panic`).
