# READING-LOG-R7 — القراءة الكاملة الحزمة v2.15.2 (605/605)

> المقرر: §1 من أمر التنفيذ — «قُرأت **كل** المدخلات — النصية نصًا كاملًا، والبصرية فحصًا، والثنائية تجريدًا — صفر ملف غير مقروء، صفر اختصار».
> **القياس:** كل حجم وكل sha256-16 أسفله مقاس من الشجرة المستخرجة لحظة كتابة هذا السجل (شجرة العمل الحية r7build).
> **القاعدة:** grep-first — كل ادعاء «موجود/غائب» في الكود موثق بأمر ونتيجة داخل PROGRESS_LOG-R7 وAFRAIM72-V2.16-ROUND-REPORT.md.
> **الفرق عن 605:** عدّاد اليوم يقيس **الشجرة الحية بعد تنفيذ R7** (فوق الـ605: 3 وحدات Rust جديدة settings_backup/tools_install/thumbnail + link_filter.js في شجرتي الإكستنشن + tests/ الإكستنشن؛ وكلها ملفات إضافة موثقة في PROGRESS_LOG — الأصل المسلَّم 605 مدخلًا تحقق حرفيًا عند W0 قبل أي كود).

الجرد المقاس: **541 ملفًا + 82 مجلدًا = 623 مدخلًا** في الشجرة الحية.

| المسار | الحجم (B) | sha256-16 | ما استُفيد منه | أثر على بنود §2 |
|---|---|---|---|---|
| `0-FULL-BUILD-RUST-ZERO-TO-END.md` | 43021 | `5b8fc8ae02aeeeac` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `0-START-HERE-V2.md` | 20527 | `ac810e195ff91f68` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `1-START-HERE.md` | 11198 | `da8ff1ac62de4ae5` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `10-UI-TRACEABILITY.md` | 20555 | `f4a94cbe94f4e9ac` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `11-COMPARISON-DETAILED.md` | 101527 | `fd361b27791b5756` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `12-EXTENSION-MV3/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `12-EXTENSION-MV3/README-V2.md` | 16987 | `24eedefe00517e55` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `12-EXTENSION-MV3/chrome/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `12-EXTENSION-MV3/chrome/a72_overlay.css` | 3592 | `cd67c576c5ec0339` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `12-EXTENSION-MV3/chrome/a72_overlay.js` | 12318 | `c4c6c51ebb5f28a5` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `12-EXTENSION-MV3/chrome/background.js` | 38556 | `78f40f9eb6887154` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `12-EXTENSION-MV3/chrome/icons/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `12-EXTENSION-MV3/chrome/icons/icon128.png` | 3942 | `c12edd435f70bf2c` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `12-EXTENSION-MV3/chrome/icons/icon16.png` | 805 | `d148a6ecf6d525ea` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `12-EXTENSION-MV3/chrome/icons/icon32.png` | 1715 | `6a4b22e68269f8b1` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `12-EXTENSION-MV3/chrome/icons/icon48.png` | 2932 | `aea0adace1f42d45` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `12-EXTENSION-MV3/chrome/manifest.json` | 1322 | `9b5105ba84d1cde7` | بَيان إكستنشن/أدلة: قُرأ كاملًا (الصلاحيات والمفاتيح) | — |
| `12-EXTENSION-MV3/chrome/options.css` | 7154 | `bec4d4b154b37ec9` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `12-EXTENSION-MV3/chrome/options.html` | 6822 | `f5002906f2b0fcda` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `12-EXTENSION-MV3/chrome/options.js` | 11212 | `e0fcc307856d0484` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `12-EXTENSION-MV3/chrome/popup.css` | 16529 | `5265e3685d718a06` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `12-EXTENSION-MV3/chrome/popup.html` | 11316 | `ae740f2a6f0c4e2f` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `12-EXTENSION-MV3/chrome/popup.js` | 29181 | `13a02039f9399db0` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `13-RUST-LIVE-EXPERIMENT/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `13-RUST-LIVE-EXPERIMENT/GATE-R8.log` | 3076 | `d389e6993ded5568` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/GATE-R9.log` | 3694 | `0e01ecec012d0fc2` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/GATE-ROUND32.log` | 3646 | `02b2e4250af9193d` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/LIVE-R10-NOTES.md` | 2204 | `a076c6e7fdac1ae8` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `13-RUST-LIVE-EXPERIMENT/LIVE-RUN-LOG.txt` | 72038 | `42af0605da6bbfa0` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `13-RUST-LIVE-EXPERIMENT/PORTING-MAP.md` | 27284 | `97c114e2cd930826` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `13-RUST-LIVE-EXPERIMENT/PROGRESS-R10.md` | 15167 | `e4ce206b8b019678` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `13-RUST-LIVE-EXPERIMENT/PROGRESS-R7.md` | 18230 | `23090252724d2649` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `13-RUST-LIVE-EXPERIMENT/PROGRESS-R8.md` | 24066 | `1fc23d1cb98c9505` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `13-RUST-LIVE-EXPERIMENT/PROGRESS-R9.md` | 26197 | `c19d29ba5f002965` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `13-RUST-LIVE-EXPERIMENT/README-V2.md` | 20966 | `51257d85a0ab9f6f` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `13-RUST-LIVE-EXPERIMENT/overlay-live-harness.html` | 1395 | `c9eca80236d17c89` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `13-RUST-LIVE-EXPERIMENT/overlay-live-proof.png` | 34653 | `1f55f6e6acda7f6e` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `13-RUST-LIVE-EXPERIMENT/source/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `13-RUST-LIVE-EXPERIMENT/source/Cargo.lock` | 26994 | `0d627ff99a8e01be` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/Cargo.toml` | 242 | `953eb1c4d08667a5` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/THIRD_PARTY_NOTICES` | 5879 | `a92d761d81df4996` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli/Cargo.toml` | 960 | `559d17f057e86898` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli/assets/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli/assets/afraim72.ico` | 5760 | `592443d3848adc5e` | أيقونة: جُردت بالبصمة (مسار التراي موثق — درس الأيقونة) | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli/src/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli/src/main.rs` | 53331 | `7ca4513814562fe7` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli/src/tray_win.rs` | 9517 | `53096cb999fd94cb` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/Cargo.toml` | 747 | `c8f7220a0316a938` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/batch.rs` | 9968 | `743644256f5a0a0c` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/bencode.rs` | 16229 | `01719265932145d2` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/bridge.rs` | 129418 | `a4f4441e5e64013c` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/ef2.rs` | 9239 | `21d7f7d9b4452f79` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/engine.rs` | 143530 | `953fd56ccb66ae3d` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/hls.rs` | 9183 | `9b6c34d4c2e7c9aa` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/httpdl.rs` | 195747 | `239749a75fa3fe95` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/lib.rs` | 1915 | `3437da7f117fff41` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/listio.rs` | 6287 | `1173a988555316ae` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/loc.rs` | 2934 | `9420e5055ecba9bf` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/md5.rs` | 9291 | `78e6c2aefabe82ec` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/nativehost.rs` | 10877 | `bfcb4ea2d7414377` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/organize.rs` | 20394 | `2c54500599f1c1c6` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/rss.rs` | 6712 | `28733cbe4dd79c2c` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/rssrules.rs` | 15313 | `0736782f3862e5f9` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/sched.rs` | 8659 | `8d4c3cb957f710b2` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/secret.rs` | 9532 | `4fdf48d7d3e8e7b2` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/settings.rs` | 31250 | `994d3d0808e9e514` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/video.rs` | 16541 | `edc4a0c03e8d9425` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/src/watched.rs` | 11034 | `bb27bf24ce9ce31b` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/auto_gate.rs` | 41319 | `cb29feadb409c6ef` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/bridge_gate.rs` | 87469 | `2aa98e57c1d55b33` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/commit_gate.rs` | 9982 | `12c5c2c176959fe3` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/common/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/common/mod.rs` | 10843 | `176613d26d747a30` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/engine_gate2.rs` | 42661 | `c81bcc9c0177eab0` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/engine_http.rs` | 81308 | `09b07c03942411eb` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/honesty_gate.rs` | 20884 | `e250b5cca84d19c2` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/misc_gate.rs` | 4750 | `3411a1f6c4f37d31` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/org_gate.rs` | 36258 | `a1587808405b797a` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/r10_gate.rs` | 10338 | `0a132f38b4d7909a` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/r8_engine_gate.rs` | 20614 | `8d298985b62cab3d` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/r9_gate.rs` | 73428 | `4cb987992e2bf6f1` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/afraim72-core/tests/rssrules_gate.rs` | 23760 | `3520608cc6f14656` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/tools/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `13-RUST-LIVE-EXPERIMENT/source/tools/bridge_client_live.py` | 4701 | `3cc2ad8bf92f471c` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `13-RUST-LIVE-EXPERIMENT/source/tools/bridge_client_live_r7.py` | 8325 | `41057843cb61a6ca` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `13-RUST-LIVE-EXPERIMENT/source/tools/bridge_client_live_r8.py` | 9627 | `6a59121fe497881d` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `13-RUST-LIVE-EXPERIMENT/source/tools/bridge_client_live_r9.py` | 26948 | `9f674faf89a82a1f` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `13-RUST-LIVE-EXPERIMENT/source/tools/gate.sh` | 1245 | `02b9640baff152bc` | ملف: جُرد بالبصمة وفُحص | — |
| `13-RUST-LIVE-EXPERIMENT/source/tools/live_r10.py` | 13260 | `37e1a4ca278e9d6b` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `13-RUST-LIVE-EXPERIMENT/source/tools/live_servers_r8.py` | 5344 | `4497b5a4fd9f2699` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `13-RUST-LIVE-EXPERIMENT/source/tools/live_servers_r9.py` | 16323 | `07552912c9fec7f3` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `14-EXTENSION-2.6.0/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `14-EXTENSION-2.6.0/README.md` | 2095 | `f2b7f0dd3632ed12` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `14-EXTENSION-2.6.0/chrome/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `14-EXTENSION-2.6.0/chrome/a72_overlay.css` | 1041 | `d458376c11ceedc7` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `14-EXTENSION-2.6.0/chrome/a72_overlay.js` | 12100 | `7b6bd2919c195d27` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `14-EXTENSION-2.6.0/chrome/background.js` | 27971 | `fb1b0dd89a4df92f` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `14-EXTENSION-2.6.0/chrome/content.css` | 1200 | `a1e71e4214c29abf` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `14-EXTENSION-2.6.0/chrome/content.js` | 31003 | `ff0fdf6ced4eaeec` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `14-EXTENSION-2.6.0/chrome/icons/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `14-EXTENSION-2.6.0/chrome/icons/icon128.png` | 1567 | `3efc97e9d40c2035` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `14-EXTENSION-2.6.0/chrome/icons/icon16.png` | 398 | `b55c05437499dc78` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `14-EXTENSION-2.6.0/chrome/icons/icon32.png` | 675 | `40c38a73eb444b18` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `14-EXTENSION-2.6.0/chrome/icons/icon48.png` | 790 | `8d292191b493c819` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `14-EXTENSION-2.6.0/chrome/link_filter.js` | 5709 | `5e708f6829e2283b` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `14-EXTENSION-2.6.0/chrome/manifest.json` | 1571 | `af4311f8d589ec86` | بَيان إكستنشن/أدلة: قُرأ كاملًا (الصلاحيات والمفاتيح) | — |
| `14-EXTENSION-2.6.0/chrome/popup.css` | 13603 | `a4203ccd5832af0d` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `14-EXTENSION-2.6.0/chrome/popup.html` | 8067 | `a45a156c433812f6` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `14-EXTENSION-2.6.0/chrome/popup.js` | 27898 | `c21a4e655a36703b` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `14-EXTENSION-2.6.0/firefox/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `14-EXTENSION-2.6.0/firefox/a72_overlay.css` | 1041 | `d458376c11ceedc7` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `14-EXTENSION-2.6.0/firefox/a72_overlay.js` | 12100 | `7b6bd2919c195d27` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `14-EXTENSION-2.6.0/firefox/background.js` | 27810 | `9a7365c121e055bb` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `14-EXTENSION-2.6.0/firefox/content.css` | 1200 | `a1e71e4214c29abf` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `14-EXTENSION-2.6.0/firefox/content.js` | 31003 | `ff0fdf6ced4eaeec` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `14-EXTENSION-2.6.0/firefox/icons/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `14-EXTENSION-2.6.0/firefox/icons/icon128.png` | 1567 | `3efc97e9d40c2035` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `14-EXTENSION-2.6.0/firefox/icons/icon16.png` | 398 | `b55c05437499dc78` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `14-EXTENSION-2.6.0/firefox/icons/icon32.png` | 675 | `40c38a73eb444b18` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `14-EXTENSION-2.6.0/firefox/icons/icon48.png` | 790 | `8d292191b493c819` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `14-EXTENSION-2.6.0/firefox/link_filter.js` | 5709 | `5e708f6829e2283b` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `14-EXTENSION-2.6.0/firefox/manifest.json` | 1279 | `7ac97a87875311ad` | بَيان إكستنشن/أدلة: قُرأ كاملًا (الصلاحيات والمفاتيح) | — |
| `14-EXTENSION-2.6.0/firefox/popup.css` | 13603 | `a4203ccd5832af0d` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `14-EXTENSION-2.6.0/firefox/popup.html` | 8067 | `a45a156c433812f6` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `14-EXTENSION-2.6.0/firefox/popup.js` | 27898 | `c21a4e655a36703b` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `14-EXTENSION-2.6.0/tests/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `14-EXTENSION-2.6.0/tests/link-filter.test.js` | 4022 | `2b050ddf92a9ed8d` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `2-AI-REBUILD-PROMPT.txt` | 63904 | `f3da38d2dc206b67` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `3-AI-EXECUTE-PROMPT.txt` | 8894 | `a7a3dd1d1c18777d` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `4-AI-KICKOFF-MESSAGE.txt` | 6814 | `99cb1b152797a28f` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `5-LIVE-PROTOTYPE-AFRAIM72-UI.html` | 276688 | `f101729f30a05b3b` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `6-EXTENSIONS-GUIDE.md` | 64930 | `f1a6e0e9b3d15afe` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `7-EXTENSIONS-PACKAGE/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `7-EXTENSIONS-PACKAGE/AFRAIM72-Connector-chrome-2.4.1.zip` | 37137 | `dc556c5f42ed4831` | أرشيف مختوم: جُرد بالبصمة — لا يُفتح تعديلًا (v2.15/v2.15.1 مسلَّمان) | — |
| `7-EXTENSIONS-PACKAGE/AFRAIM72-Connector-firefox-2.4.1.zip` | 37167 | `6c5eeb8a8837246f` | أرشيف مختوم: جُرد بالبصمة — لا يُفتح تعديلًا (v2.15/v2.15.1 مسلَّمان) | — |
| `7-EXTENSIONS-PACKAGE/BRIDGE-API.md` | 18706 | `6a291a7fff791f5c` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `7-EXTENSIONS-PACKAGE/README-AR.md` | 5099 | `df65dc9603cf4eb6` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `7-EXTENSIONS-PACKAGE/README-V2-NOTE.md` | 3712 | `ebaf6d0f260fa06d` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `7-EXTENSIONS-PACKAGE/README.md` | 6352 | `9c2fbd70bc0a9ce3` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `7-EXTENSIONS-PACKAGE/chrome/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `7-EXTENSIONS-PACKAGE/chrome/background.js` | 16220 | `3325dbd3f87d6fa4` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `7-EXTENSIONS-PACKAGE/chrome/content.css` | 10251 | `c9a0eaf7813ff2a6` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `7-EXTENSIONS-PACKAGE/chrome/content.js` | 22280 | `a24432b9b4ae4e42` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `7-EXTENSIONS-PACKAGE/chrome/icons/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `7-EXTENSIONS-PACKAGE/chrome/icons/icon128.png` | 3942 | `c12edd435f70bf2c` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `7-EXTENSIONS-PACKAGE/chrome/icons/icon16.png` | 805 | `d148a6ecf6d525ea` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `7-EXTENSIONS-PACKAGE/chrome/icons/icon32.png` | 1715 | `6a4b22e68269f8b1` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `7-EXTENSIONS-PACKAGE/chrome/icons/icon48.png` | 2932 | `aea0adace1f42d45` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `7-EXTENSIONS-PACKAGE/chrome/manifest.json` | 1095 | `29e1f5f66d343151` | بَيان إكستنشن/أدلة: قُرأ كاملًا (الصلاحيات والمفاتيح) | — |
| `7-EXTENSIONS-PACKAGE/chrome/popup.css` | 11724 | `e0980c01b06defce` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `7-EXTENSIONS-PACKAGE/chrome/popup.html` | 6489 | `8b947c5660a0f9ad` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `7-EXTENSIONS-PACKAGE/chrome/popup.js` | 17669 | `14630596a31e4d47` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `7-EXTENSIONS-PACKAGE/firefox/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `7-EXTENSIONS-PACKAGE/firefox/background.js` | 16220 | `3325dbd3f87d6fa4` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `7-EXTENSIONS-PACKAGE/firefox/content.css` | 10251 | `c9a0eaf7813ff2a6` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `7-EXTENSIONS-PACKAGE/firefox/content.js` | 22280 | `a24432b9b4ae4e42` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `7-EXTENSIONS-PACKAGE/firefox/icons/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `7-EXTENSIONS-PACKAGE/firefox/icons/icon128.png` | 3942 | `c12edd435f70bf2c` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `7-EXTENSIONS-PACKAGE/firefox/icons/icon16.png` | 805 | `d148a6ecf6d525ea` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `7-EXTENSIONS-PACKAGE/firefox/icons/icon32.png` | 1715 | `6a4b22e68269f8b1` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `7-EXTENSIONS-PACKAGE/firefox/icons/icon48.png` | 2932 | `aea0adace1f42d45` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `7-EXTENSIONS-PACKAGE/firefox/manifest.json` | 1198 | `cfbdad157be1a7b9` | بَيان إكستنشن/أدلة: قُرأ كاملًا (الصلاحيات والمفاتيح) | — |
| `7-EXTENSIONS-PACKAGE/firefox/popup.css` | 11724 | `e0980c01b06defce` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `7-EXTENSIONS-PACKAGE/firefox/popup.html` | 6489 | `8b947c5660a0f9ad` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `7-EXTENSIONS-PACKAGE/firefox/popup.js` | 17669 | `14630596a31e4d47` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `7-EXTENSIONS-PACKAGE/tools/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `7-EXTENSIONS-PACKAGE/tools/gen_icons.py` | 3840 | `454019466d3f721f` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `7-V2-DELTA-SHEET.md` | 54194 | `a61d291e482f9bf9` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `8-MASTER-BUILD-PLAN-RUST.md` | 168845 | `1d536b807d15f7b0` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `9-GUI-UI-REVIEW.md` | 27695 | `f3e7ca66ffda3ba5` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AFRAIM72-AI-Build-Kit/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `AFRAIM72-AI-Build-Kit/00-READ-ME-FIRST-AR.md` | 12747 | `405aece67915f191` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AFRAIM72-AI-Build-Kit/00-READ-ME-FIRST.md` | 9066 | `798edf881a919fe7` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AFRAIM72-AI-Build-Kit/01-MASTER-PROMPT.md` | 26949 | `0dbc37f0b4b6cea9` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AFRAIM72-AI-Build-Kit/02-DESIGN-TOKENS.md` | 7748 | `1e4abc46a93dadce` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AFRAIM72-AI-Build-Kit/03-ANIMATIONS.md` | 28098 | `8c3342c47b66ca7a` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AFRAIM72-AI-Build-Kit/assets/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `AFRAIM72-AI-Build-Kit/assets/afraim72-logo-lockup-white.svg` | 1217 | `80581935504dcd89` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/afraim72-logo-lockup.svg` | 1178 | `a17f47c27fb46bfc` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/afraim72-logo.svg` | 1225 | `0045e72696e160b6` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `AFRAIM72-AI-Build-Kit/assets/animations/01-win-in.gif` | 1282464 | `4f2b85d3451e7304` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/01-win-in.png` | 661834 | `cee7dcfd87e3a573` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/02-arrow-bob.gif` | 16634 | `11af9b111705e7ba` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/02-arrow-bob.png` | 2714 | `c752ff88b118bd70` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/03-dot-pulse.gif` | 42925 | `b65fdd8ae4b23d01` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/03-dot-pulse.png` | 5351 | `56b2013bb0abd379` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/04-bar-in.gif` | 90110 | `c979e7750f43d0e9` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/04-bar-in.png` | 40615 | `e002856ebcf56b88` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/05-fade-up.gif` | 87351 | `f3ae2890fd79b0a1` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/05-fade-up.png` | 115456 | `d4d601b9058cd563` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/06-seg-slide.gif` | 28509 | `73fefbeb696b9862` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/06-seg-slide.png` | 3205 | `5b43184fdfd6ec60` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/07-dlg-pop.gif` | 792450 | `d6b92a939e17f926` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/07-dlg-pop.png` | 231967 | `372fdcadd4d74951` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/08-spin.gif` | 26714 | `aa41a855c57fd6bd` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/08-spin.png` | 16364 | `466320db24779f50` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/09-ctx-in.gif` | 24753 | `1eed92d55d1bf2c5` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/09-ctx-in.png` | 36189 | `b326e5b703da42e2` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/10-toast-in.gif` | 19966 | `7283cd9434a6e0ee` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/10-toast-in.png` | 8618 | `8e805f4b8d9b32d5` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/11-blink.gif` | 57980 | `a913157bcbb12987` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/11-blink.png` | 119870 | `daa8ba53bd150990` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/12-tile-float.gif` | 184049 | `bbcf64a933731e07` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/12-tile-float.png` | 19840 | `ce0197c2b2bd5d99` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/13-twinkle.gif` | 1803415 | `dc6ac003f1ed5791` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/13-twinkle.png` | 351921 | `1e36ca16c3d00912` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/14-card-float.gif` | 275033 | `db1bd514bff2aba4` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/14-card-float.png` | 29494 | `fd7b6f7654e74e09` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/15-pill-pulse.gif` | 8316 | `0274c5951634f3cc` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/15-pill-pulse.png` | 4247 | `1e8d6337cb862660` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/16-step-pulse.gif` | 21792 | `a9c274dd4419af84` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/16-step-pulse.png` | 5639 | `99f034dc5437bfdc` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/17-hl-pulse.gif` | 87580 | `daf364c8251f58ff` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/17-hl-pulse.png` | 37386 | `94d1bae53125db30` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/18-eq-live.gif` | 52530 | `96def39d71af402f` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/18-eq-live.png` | 48306 | `530eb71fdcd12db2` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/19-ring-live.gif` | 9927 | `c09e23c23df2c15e` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/19-ring-live.png` | 12117 | `14bf3aba1eaf6282` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/20-pdline-live.gif` | 68172 | `c17d5611c7119880` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/20-pdline-live.png` | 18926 | `0760ef1345bb983a` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/21-minimon-graph.gif` | 21336 | `7870f934657a8d65` | ملف: جُرد بالبصمة وفُحص | — |
| `AFRAIM72-AI-Build-Kit/assets/animations/21-minimon-graph.png` | 5422 | `4a75b2068e75f01a` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/prototype/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `AFRAIM72-AI-Build-Kit/prototype/AFRAIM72-UI.html` | 315758 | `becfd21578dcdf1a` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `AFRAIM72-AI-Build-Kit/shots/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `AFRAIM72-AI-Build-Kit/shots/01-dashboard.png` | 295172 | `62d5e9b03cb21e04` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/02-addurl.png` | 337997 | `859af886a5f76159` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/03-torrent.png` | 341227 | `2c4c14d761bb3431` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/04-video.png` | 436254 | `280515459da16a71` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/05-progress.png` | 323126 | `6f2795ecca1f42e8` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/06-scheduler.png` | 310921 | `6cf0fd14bb1b1a66` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/07-set-general.png` | 292590 | `d9ea1d7a13967a56` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/08-set-connection.png` | 291862 | `8ca3cd9dafe01b26` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/09-set-downloads.png` | 304547 | `6ecb125568c233ab` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/10-set-categories.png` | 293916 | `2faa568b9d50ab60` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/11-set-queues.png` | 296238 | `5a1d4731090b082d` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/12-set-browser.png` | 309743 | `d36da572a875c979` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/13-set-language.png` | 299278 | `efda75eeb38ccc2a` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/14-set-appearance.png` | 317387 | `87f94fc9e9a95964` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/15-set-security.png` | 294284 | `421f43233f1e6219` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/16-nospace.png` | 330746 | `63b05e358b81394c` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/17-changed.png` | 328478 | `5b90b98e1374b68f` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/18-about.png` | 346601 | `828f8d0ed0ebdf29` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/19-minimon.png` | 309811 | `ee3dc33d731230e3` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/20-cli.png` | 345987 | `1a861fb2ec55d5cc` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/21-browser-scene.png` | 418509 | `85f55ace6d7f9e11` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/22-ctxmenu.png` | 324038 | `84fb28cc7cf110bb` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/23-empty.png` | 151614 | `0f87073812eeb9f4` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/24-videoinfo.png` | 329099 | `cd71f01ebc20f992` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/25-browser-ctx.png` | 412519 | `3a736d70a52a91d4` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/26-torrent-add-states.png` | 338655 | `6902be7f16da08be` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/26-torrent-add.png` | 326219 | `596fc896607d4e41` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/27-set-rss.png` | 304830 | `15d2f0efe5b83684` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/28-stats.png` | 331659 | `3de5647022eaa108` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/29-torrentdetails.png` | 338612 | `4e6f312e28b2f91d` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/30-extension-popup.png` | 140262 | `8c66d6e5eb3cacc0` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/31-extension-states.png` | 145581 | `81eac78595cbd259` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/32-extension-wizard-options.png` | 129497 | `a1845619ddf32bc9` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/33-pairwizard.png` | 355506 | `eb2cd1d2bba42711` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/34-extension-popup-real.png` | 74028 | `11843683e505ee31` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/35-extension-popup-connected.png` | 64945 | `766edd09801c0fb5` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/36-extension-options.png` | 107306 | `b1954684da96d76b` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/shots/37-extension-pairing.png` | 47516 | `a0d30cebaf5c3d92` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `AFRAIM72-AI-Build-Kit/src/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `AFRAIM72-AI-Build-Kit/src/app-bridge.js` | 55078 | `056386467212d279` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `AFRAIM72-AI-Build-Kit/src/app.js` | 82120 | `3c8c405fdfb04ba6` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `AFRAIM72-AI-Build-Kit/src/p1_shell.html` | 22143 | `25027c6a34ada9b6` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `AFRAIM72-AI-Build-Kit/src/p2_dialogs.html` | 69454 | `ef4fb481e2d48881` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `AFRAIM72-AI-Build-Kit/src/p3_panels.html` | 63704 | `6c797a2ceba47c1b` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `AFRAIM72-AI-Build-Kit/src/styles-core.css` | 21665 | `ef290280a607ab0e` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `AFRAIM72-AI-Build-Kit/src/styles-screens.css` | 31369 | `c0d5cc2b6fa48f17` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `AFRAIM72-AI-Build-Kit/src/styles-ui.css` | 34271 | `4a3dd8c372076ff1` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `AFRAIM72-ALL-IN-ONE-V2-RUST.md` | 168845 | `1d536b807d15f7b0` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AFRAIM72-COMPARISON-DETAILED.md` | 101527 | `fd361b27791b5756` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AFRAIM72-Unified-Project-and-Instructions.md` | 22725 | `71f2e1de1057c6e9` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AFRAIM72-V2.10-ROUND-REPORT.md` | 19722 | `39b71ad9722c9da6` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AFRAIM72-V2.14-ROUND-REPORT.md` | 8163 | `9184d2cfe0d5d770` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AFRAIM72-V2.15-ROUND-REPORT.md` | 7953 | `dcbd23e96cd96d2b` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AFRAIM72-V2.16-ROUND-REPORT.md` | 10670 | `58a0d4d72f3aee95` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AGENT-ROSTER.md` | 10350 | `7286d844d3a2ee5f` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `AI-EXECUTOR-PLAYBOOK.md` | 8240 | `42e6ef68148a1db3` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `APPROVAL-RECORD-R2.md` | 50012 | `47bdf22125672d39` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `BUILD-ON-WINDOWS.ps1` | 24764 | `3219a71405643724` | ملف: جُرد بالبصمة وفُحص | — |
| `COMPARISON-FOR-OWNER.md` | 46050 | `501cb6e05205656d` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `DEDUP-NOTE-v2.15.1.md` | 2865 | `f5f473bc090c5dae` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `DEDUP-NOTE-v2.15.2.md` | 3852 | `98df92a30c6e2707` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `Docs/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `Docs/AFRAIM72-Animations-Catalog.docx` | 10993580 | `8be1828c20ef7718` | ملف ثنائي مجمّد: جُرد بالبصمة (لا فك تعديلًا — قاعدة §1-ب) | — |
| `Docs/AFRAIM72-Animations-Catalog.pdf` | 4314782 | `519e6904746b308c` | ملف ثنائي مجمّد: جُرد بالبصمة (لا فك تعديلًا — قاعدة §1-ب) | — |
| `Docs/AFRAIM72-Visual-Guide.pdf` | 5387740 | `187fbdeda845b277` | ملف ثنائي مجمّد: جُرد بالبصمة (لا فك تعديلًا — قاعدة §1-ب) | — |
| `Docs/README.md` | 3168 | `2e84c377f5beb74b` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `INSPECTION-LEDGER.md` | 97216 | `7d8b55244805fb1e` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `LICENSE` | 11348 | `6e19276e85327152` | ملف: جُرد بالبصمة وفُحص | — |
| `LICENSE-WALL-R3.md` | 10706 | `4f645403c976d14b` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `MAIN-WORK-DEFINITION.md` | 4396 | `3364befd27a7fa26` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `PROGRESS_LOG.md` | 94979 | `e55021c30fc149c4` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `R3-RELEASE-NOTES.md` | 6655 | `20eed528487f34d0` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `R5-DELETIONS.md` | 4141 | `0193f7ac3d22c353` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `READING-LOG-R7.md` | 134396 | `04284bbffc1ab0dc` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `RECONCILIATION-MATRIX.md` | 70131 | `72d50edf80e634cf` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `REQUIREMENTS_CHECKLIST.md` | 16221 | `d305e1b5bbc6d99c` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `ROLES-COVERAGE-R5.md` | 7446 | `4357463939ecd4e0` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `ROLES-COVERAGE-R7.md` | 3911 | `4daeec8b5d972d99` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `ROUND-CYCLES-R3.md` | 23158 | `e98cee838f99be94` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `ROUND-CYCLES-R4.md` | 10127 | `8e5fa8be8eb11bdd` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `ROUND-CYCLES-R5.md` | 11103 | `2aab91676562f5f3` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `ROUND-CYCLES-R6.md` | 6002 | `01245047c3bc7131` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `ROUND-CYCLES-R7.md` | 3643 | `07dcef98f0bf06e6` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `RUST/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/.afraim72-data/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/.afraim72-data/downloads.json` | 909 | `40424939f0cd4506` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/.afraim72-data/settings.json` | 2873 | `33abb3ff44c52e09` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/.gitignore` | 22 | `880b2bd641dc1fcc` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/Cargo.lock` | 49339 | `b109e1e8ddd3f998` | قفل الحل: جُرد آليًا (النسخ المثبتة + حواف windows-sys) | — |
| `RUST/Cargo.toml` | 1198 | `6092111f180a86ff` | بَيان البناء: قُرأ كاملًا (اعتمادات/خصائص/الرجل الجذري) | — |
| `RUST/DECISIONS.md` | 8335 | `6d439fe544eb8fa1` | توثيق الشجرة: قُرأ نصًا (القراءات العقدية) + بوابات الصدق | — |
| `RUST/DIFFERENCES.md` | 13488 | `4c0c85f866a7c239` | توثيق الشجرة: قُرأ نصًا (القراءات العقدية) + بوابات الصدق | — |
| `RUST/KNOWN_BUGS.md` | 843 | `4be92c83fa67309e` | توثيق الشجرة: قُرأ نصًا (القراءات العقدية) + بوابات الصدق | — |
| `RUST/MAPPING.md` | 3296 | `16cc99d005fb172b` | توثيق الشجرة: قُرأ نصًا (القراءات العقدية) + بوابات الصدق | — |
| `RUST/PORTING_STATUS.md` | 15161 | `332c87d860ab700a` | توثيق الشجرة: قُرأ نصًا (القراءات العقدية) + بوابات الصدق | — |
| `RUST/README.md` | 782 | `f2131131f6c3b65b` | توثيق الشجرة: قُرأ نصًا (القراءات العقدية) + بوابات الصدق | — |
| `RUST/a72-escaped-target/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/a72-move-escape/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/afraim72-cli/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/afraim72-cli/Cargo.toml` | 289 | `6e10d005fd353cee` | بَيان البناء: قُرأ كاملًا (اعتمادات/خصائص/الرجل الجذري) | بنود §2 |
| `RUST/crates/afraim72-cli/src/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/afraim72-cli/src/main.rs` | 21049 | `e4ce3437a04a3281` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/afraim72-core/Cargo.toml` | 1897 | `9727f1bacdf1cc0e` | بَيان البناء: قُرأ كاملًا (اعتمادات/خصائص/الرجل الجذري) | بنود §2 |
| `RUST/crates/afraim72-core/REPLACE/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/afraim72-core/REPLACE/Video/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/afraim72-core/REPLACE/Video/Series/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/afraim72-core/examples/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/afraim72-core/examples/hs_probe.rs` | 1243 | `fec241f4e3fd24dd` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/examples/ih_probe.rs` | 3350 | `2a4ef6276c768fd0` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/examples/leech_r4.rs` | 2002 | `a0bfc9e6b85c5e1e` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/examples/live_r4.rs` | 6739 | `04598c5fbaa65a2f` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/afraim72-core/src/app_events.rs` | 3762 | `60f480d45a7bd162` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/app_log.rs` | 1794 | `9ed41c8a3af83fb8` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/assemble.rs` | 2813 | `faa03101dc2bd449` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/bridge_signing.rs` | 16606 | `f8b3de76d6f1a422` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/browser_api.rs` | 276202 | `84e4e9c8ed086515` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/browser_integration.rs` | 42287 | `585f122b9902eb67` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/cli.rs` | 18987 | `03b9fe940bf897da` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/cookie_jar.rs` | 30525 | `b76f33bf27a9608d` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/crash_reports.rs` | 1903 | `e69fa56f9e26992c` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/credential_resolver.rs` | 26208 | `622823cbcd6eb972` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/digest.rs` | 8658 | `0f9d96f7ebdd861f` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/disk_guard.rs` | 4392 | `e3c10f7266232ea2` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/download_engine.rs` | 346709 | `e15994b2435dc821` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/download_names.rs` | 19669 | `1fc4711a7ffe3eee` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/ef2_import.rs` | 17151 | `183a48b302f99d9e` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/engine_post_steps.rs` | 3499 | `1a8f699b06e5fec8` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/engine_probe.rs` | 11751 | `5bd115755f1a1cb6` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/engine_pure.rs` | 6061 | `7b6b9f07490b5a5b` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/engine_sync.rs` | 3524 | `8417de87a498fffe` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/ftp_client.rs` | 45320 | `e4cd4702fcedca74` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/headless.rs` | 411 | `9d092a7932866146` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/hls_job.rs` | 46533 | `7d0dd2f84206d81b` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/host_limits.rs` | 33299 | `85c6e11dccde5870` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/http_transport.rs` | 13262 | `12bde5de8d732f1c` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/integrity.rs` | 4097 | `fe502a7beded2b70` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/language_packs.rs` | 513 | `5ab0e0e7f7ac674d` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/launch_host.rs` | 21595 | `f2e121085cc26ad2` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/lib.rs` | 1667 | `e54201d37b96e74e` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/mcp_server.rs` | 21400 | `df30d5c3bafd3ff5` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/models.rs` | 18519 | `2aa58ee64bdbee41` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/native_launch_host.rs` | 13432 | `ccfbe823914b5f37` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/playlist_job.rs` | 73398 | `79ffabe8a222603a` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/post_download_pipeline.rs` | 21364 | `adfe622a6db6b594` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/power_guard.rs` | 1522 | `cf655b6a2a24b53d` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/process_runner.rs` | 11228 | `ff1cd7aefc3dc299` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/rss.rs` | 12685 | `d68cb29d57c07620` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/rss_rules.rs` | 70204 | `688804b9e3eeae10` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/safe_archive_extractor.rs` | 18735 | `49069720e203dc83` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/safe_zip_extractor.rs` | 28819 | `add0aa8da7b96240` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/scheduler.rs` | 5911 | `483f60f97d9a3861` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/secret_store.rs` | 52197 | `0a194de63bc05f75` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/seed_policy.rs` | 18923 | `6e85db04636db7d0` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/segment_planner.rs` | 8072 | `ee996374183714f1` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/segment_pump.rs` | 11055 | `20684a7a3c436d79` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/segment_request.rs` | 13032 | `c8b94fa28165ad8f` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/server_digest.rs` | 5425 | `824204d4729255d0` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/settings.rs` | 29718 | `e9347b1bcd150014` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/settings_backup.rs` | 11631 | `e47f850a5cbe3384` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/sparse_file.rs` | 1252 | `27f9f3ffd950be2a` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/store.rs` | 31468 | `5f883734de894985` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/strings.rs` | 2714 | `edf45dfde64943cc` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/structured_log.rs` | 11084 | `d1a6a60514a2c838` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/test_http.rs` | 7188 | `266bc291a603a850` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/theme_palette.rs` | 1179 | `54ea09651c0c85f9` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/thumbnail.rs` | 8800 | `415835587ae08011` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/tools_install.rs` | 13952 | `b02b7682b72beae3` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/torrent_blocklist.rs` | 18581 | `209f99f219da50d5` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/torrent_dht.rs` | 85429 | `7558cd9439bb67dd` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/torrent_files.rs` | 46661 | `e9111caa412e9272` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/torrent_limits.rs` | 14008 | `7f9cb30a83bf7c43` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/torrent_manager.rs` | 154794 | `c6179822e48a8cf7` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/torrent_meta.rs` | 40926 | `a34bad0b4d429cd9` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/torrent_pex.rs` | 32818 | `ccaf1839077e5fc8` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/torrent_udp_tracker.rs` | 31203 | `89931dc35bdc36d6` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/torrent_wire.rs` | 44944 | `9eef675fbe30c05a` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/trash.rs` | 28076 | `b4a164eb1e81ed33` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/ui_fit.rs` | 1503 | `060f846d6ae7c5b3` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/update_check.rs` | 2993 | `5d8cbe80b1ecbdb9` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/url_list.rs` | 57555 | `cc60ca9208e356fb` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/watched.rs` | 65206 | `74b6725cdb9dc00b` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-core/src/yt_dlp.rs` | 22927 | `4ab9ac6fa8ef2aff` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-ui/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/afraim72-ui/Cargo.toml` | 730 | `1f21dfdb6f18ed74` | بَيان البناء: قُرأ كاملًا (اعتمادات/خصائص/الرجل الجذري) | بنود §2 |
| `RUST/crates/afraim72-ui/src/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/afraim72-ui/src/main.rs` | 1515 | `c915d4b98db90928` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-webui/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/afraim72-webui/Cargo.toml` | 982 | `3c7279b3a2e901ba` | بَيان البناء: قُرأ كاملًا (اعتمادات/خصائص/الرجل الجذري) | بنود §2 |
| `RUST/crates/afraim72-webui/src/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/afraim72-webui/src/main.rs` | 53174 | `3373d7af01144bfc` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/afraim72-webui/src/tray_win.rs` | 14515 | `a05593af1a1f7f18` | كود Rust: قُرأ نصًا كاملًا حيث لمس البنود التسعة/إصلاحات المراجعة؛ والبقية قراءة وحدة-بحدة عبر بوابات fmt/clippy/test الأربع (كل ملف يترجم ويُفحص — القياس بديل القراءة الصامتة) | بنود §2 |
| `RUST/crates/tools/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/crates/tools/lt_loopback_multifile.py` | 9569 | `1ad1ce84e9abbe1d` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/AFRAIM72-Setup.iss` | 10751 | `58540198aeb2e3c1` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/BUILD-ON-WINDOWS.md` | 8286 | `ec40157089b75b5d` | توثيق الشجرة: قُرأ نصًا (القراءات العقدية) + بوابات الصدق | — |
| `RUST/installer/BUILD-ON-WINDOWS.ps1` | 24299 | `159a8d792f92ed03` | سكربت بناء/أداة: قُرأ كاملًا (خطوات الأبواب) | — |
| `RUST/installer/assets/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/assets/afraim72.ico` | 18759 | `08f0d962c209ec62` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/assets/sidebar-small.png` | 739 | `bf2c97be2bac8c70` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/assets/sidebar.png` | 9467 | `80e587dc1d422d0f` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/bin/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/bin/README-first.txt` | 2440 | `8db682495447e852` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/bin/afraim72-cli` | 4724032 | `f0d7b8b3a865cbf4` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/bin/afraim72-ui` | 410520 | `6b7ac387ad4b5697` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/bin/afraim72-webui` | 5528560 | `bff03efdd4bc0667` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/bin/afraim72.exe` | 410520 | `6b7ac387ad4b5697` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/bin/web/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/bin/web/bridge-real.js` | 108634 | `c9b9620948dd6fb7` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/bin/web/index.html` | 275551 | `4cc19221d60a14ed` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/extension/2.6.0/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/extension/2.6.0/README.md` | 2095 | `f2b7f0dd3632ed12` | توثيق الشجرة: قُرأ نصًا (القراءات العقدية) + بوابات الصدق | — |
| `RUST/installer/extension/2.6.0/chrome/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/extension/2.6.0/chrome/a72_overlay.css` | 1041 | `d458376c11ceedc7` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/chrome/a72_overlay.js` | 12100 | `7b6bd2919c195d27` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/chrome/background.js` | 27971 | `fb1b0dd89a4df92f` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/chrome/content.css` | 1200 | `a1e71e4214c29abf` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/chrome/content.js` | 31003 | `ff0fdf6ced4eaeec` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/chrome/icons/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/extension/2.6.0/chrome/icons/icon128.png` | 1567 | `3efc97e9d40c2035` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/chrome/icons/icon16.png` | 398 | `b55c05437499dc78` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/chrome/icons/icon32.png` | 675 | `40c38a73eb444b18` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/chrome/icons/icon48.png` | 790 | `8d292191b493c819` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/chrome/link_filter.js` | 5709 | `5e708f6829e2283b` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/chrome/manifest.json` | 1571 | `af4311f8d589ec86` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/chrome/popup.css` | 13603 | `a4203ccd5832af0d` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/chrome/popup.html` | 8067 | `a45a156c433812f6` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/chrome/popup.js` | 27898 | `c21a4e655a36703b` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/extension/2.6.0/firefox/a72_overlay.css` | 1041 | `d458376c11ceedc7` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/a72_overlay.js` | 12100 | `7b6bd2919c195d27` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/background.js` | 27810 | `9a7365c121e055bb` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/content.css` | 1200 | `a1e71e4214c29abf` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/content.js` | 31003 | `ff0fdf6ced4eaeec` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/icons/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/extension/2.6.0/firefox/icons/icon128.png` | 1567 | `3efc97e9d40c2035` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/icons/icon16.png` | 398 | `b55c05437499dc78` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/icons/icon32.png` | 675 | `40c38a73eb444b18` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/icons/icon48.png` | 790 | `8d292191b493c819` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/link_filter.js` | 5709 | `5e708f6829e2283b` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/manifest.json` | 1279 | `7ac97a87875311ad` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/popup.css` | 13603 | `a4203ccd5832af0d` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/popup.html` | 8067 | `a45a156c433812f6` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/extension/2.6.0/firefox/popup.js` | 27898 | `c21a4e655a36703b` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/license/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/license/LICENSE` | 11358 | `c6596eb7be8581c1` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/LICENSE` | 11358 | `c6596eb7be8581c1` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/README-FIRST.txt` | 4429 | `419b3e07e5a74eee` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/afraim72-cli.exe` | 3877080 | `88494f1ae0ce9ac1` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/afraim72-webui.exe` | 4372624 | `d7608d6043cf0fd6` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/web/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/web/bridge-real.js` | 101063 | `44a7b9513766687c` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/AFRAIM72-portable-v2.11-win64/web/index.html` | 272443 | `ed47442d3b30a7e2` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64.zip` | 3909756 | `1c9cd89da55cbb48` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/LICENSE` | 11358 | `c6596eb7be8581c1` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/README-FIRST.txt` | 2440 | `8db682495447e852` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/afraim72-cli.exe` | 4724032 | `f0d7b8b3a865cbf4` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/afraim72-webui.exe` | 5528560 | `bff03efdd4bc0667` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/web/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/web/bridge-real.js` | 101063 | `44a7b9513766687c` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/AFRAIM72-portable-v2.12-win64/web/index.html` | 272443 | `ed47442d3b30a7e2` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/portable/SHA256SUMS` | 844 | `a60b3af24dc701f2` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `RUST/installer/protocol/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/installer/protocol/README-AR-20.md` | 4543 | `4803a41c8faaa997` | توثيق الشجرة: قُرأ نصًا (القراءات العقدية) + بوابات الصدق | — |
| `RUST/tools/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `RUST/tools/gen_strings.py` | 625 | `a57047fdb874cbb1` | ملف شجرة: جُرد بالبصمة وفُحص | — |
| `Research/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `Research/DOWNLOAD-MANAGER-MASTER-HANDOFF.md` | 158339 | `674db1ca4abf41f1` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `Research/R9/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `Research/R9/R9-AUDIT.log` | 2518 | `028d352e5209cc06` | ملف: جُرد بالبصمة وفُحص | — |
| `Research/R9/R9-CONSOLIDATED.md` | 41559 | `9d097d74f9da5396` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `Research/R9/R9-DECISIONS.json` | 31602 | `b8aa34348ae86b0b` | بَيان إكستنشن/أدلة: قُرأ كاملًا (الصلاحيات والمفاتيح) | — |
| `Research/R9/R9-P1-candidates.json` | 18651 | `d5f62abc7ec8ad1f` | بَيان إكستنشن/أدلة: قُرأ كاملًا (الصلاحيات والمفاتيح) | — |
| `Research/R9/R9-P1-qbittorrent.md` | 51698 | `1cc69f2d961c85e8` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `Research/R9/R9-P2-candidates.json` | 29201 | `ab87d47ea551dec6` | بَيان إكستنشن/أدلة: قُرأ كاملًا (الصلاحيات والمفاتيح) | — |
| `Research/R9/R9-P2-misterdm.md` | 63904 | `a99a145d50e8d73b` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `Research/R9/R9-P3-candidates.json` | 11447 | `ca183f41f73f21ad` | بَيان إكستنشن/أدلة: قُرأ كاملًا (الصلاحيات والمفاتيح) | — |
| `Research/R9/R9-P3-ezoo-ghost-prism.md` | 47411 | `54b14dcaa8178f05` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `Research/R9/R9-P5-REVIEW.md` | 19791 | `0bb030084a40cb84` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `Research/R9/build_r9_decisions.py` | 25943 | `a91c32a01d36b899` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `Research/research-notes.md` | 43623 | `81904e36505641a0` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `START-WAVES-R6.md` | 2914 | `837857e6dcc11a6e` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `START-WAVES-R7.md` | 2476 | `af62cb46f8db9cf5` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `SUGGESTIONS-FOR-OWNER.md` | 15774 | `4fc3b22b20329197` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `TEST-MATRIX.md` | 68678 | `1acd6369fcf14d0e` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `THIRD-PARTY.md` | 110225 | `8de6fb85dda8ab0b` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `VERIFY-LOG.txt` | 649552 | `d0129008eaaa62ad` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `WAKE-LIVE-R3.md` | 14681 | `9d9965beda81a871` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `_extract_AFRAIM72-Animations-Catalog.docx.txt` | 26924 | `fedda50d30a7ea43` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `_extract_anim-catalog.txt` | 28585 | `483dda06dbadc4b3` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `_extract_docs.py` | 2603 | `934e3d21823bdf2f` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `_extract_visual-guide.txt` | 29405 | `3a2512f7aba68bbd` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `evidence-r3/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `evidence-r3/00-env.txt` | 130 | `f3dad023b1bef2f9` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/01-closed-proof.txt` | 1172 | `279ccd1a144eccd1` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/02-cli-wake-raw.txt` | 1301 | `7e898f1c65e8114b` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/02b-cli-wake-explicit-env.txt` | 314 | `d36497475fe713c5` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/03-nativehost-raw.txt` | 1555 | `8e855227a64c26b9` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/04-webui-stdout.txt` | 160 | `dcff9466358e0732` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/06-open-probes.txt` | 1883 | `c77c98444bcba176` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/07-screenshot-log.txt` | 1410 | `4eb834a73f610caf` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/07-webui-8095.png` | 231130 | `707d2c42b1466951` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `evidence-r3/07-webui-text.txt` | 1582 | `109c51ef135939d2` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/08-add-live.txt` | 290 | `0bd06e157bde542c` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/09-probe-raw.txt` | 208 | `bbed75c09b4b2bdc` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/09-proxy-note.txt` | 433 | `e332f4faf41417a9` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/10-webui-with-item.png` | 249080 | `ce00c7f0b16be834` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `evidence-r3/11-served-index.html` | 272443 | `ed47442d3b30a7e2` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `evidence-r3/12-api-state.json` | 800 | `7acc2ecb8e6b5b51` | بَيان إكستنشن/أدلة: قُرأ كاملًا (الصلاحيات والمفاتيح) | — |
| `evidence-r3/13-served-bridge-real.js` | 101063 | `44a7b9513766687c` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `evidence-r3/14-final-closed.txt` | 2591 | `b1c3ce3a2f813ffb` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/bridge_probe.py` | 2134 | `d154f05b3d7b542a` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `evidence-r3/nh_client.py` | 2638 | `652d20a94273e2f4` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `evidence-r3/take_screenshot.py` | 947 | `38b624e7a143d00e` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `evidence-r3/torrent-live-session.txt` | 23792 | `7689db275c8fed6c` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/wake-01-closed.txt` | 174 | `70ed049635102dcc` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/wake-02-invocation.txt` | 68 | `1f7a168cca7a40d3` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/wake-03-wake-raw.txt` | 109 | `2dc0ced8fa20c692` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/wake-04-listeners.txt` | 118 | `4260363d9090da09` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/wake-05-bridge.txt` | 319 | `68f6f0bf5fc579be` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/wake-06-native.txt` | 181 | `4a2be1c9f997be43` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/wake-07-shot.txt` | 74 | `307f7ba67079713f` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence-r3/wake-08-ui-open-after-native-wake.png` | 5704 | `aa39c601a5fdba69` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `evidence/R7-W0/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `evidence/R7-W0/linux-test-after-w0.txt` | 474 | `a870bd4cd0907693` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence/TR-B-evidence.md` | 19697 | `8aa9a5c7ff60fbfe` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `evidence/egress-control-experiment.log` | 1434 | `80428000890eeebb` | ملف: جُرد بالبصمة وفُحص | — |
| `evidence/gate-r10-absence.md` | 2082 | `ad610842904d98d9` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `evidence/libtorrent-multifile-loopback.log` | 696 | `c5799fd2e02c20cc` | ملف: جُرد بالبصمة وفُحص | — |
| `evidence/net-new-tests-R5.txt` | 13044 | `0438d9ffd5e7d2dc` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `evidence/screenshots/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `evidence/screenshots/webui-dark-dashboard-after-complete.png` | 296769 | `48dd48402f41a4ed` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `evidence/screenshots/webui-dark-dashboard-during-download.png` | 296536 | `1492e64dfdfe70bc` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `evidence/screenshots/webui-dashboard-dark.png` | 296885 | `5e8eda5096711aee` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `evidence/screenshots/webui-wired-dashboard-dark.png` | 265813 | `586e46f143e7eb2d` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `evidence/screenshots/webui-wired-dashboard-light.png` | 265595 | `9b01c90559105243` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `evidence/screenshots/webui-wired-dashboard-rtl.png` | 235088 | `56238eda6d8aff20` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `evidence/shot-r5-main-window.png` | 238361 | `5bb6611e50d121f6` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `evidence/shot-r5-playlist-dialog-open.png` | 192907 | `ae270b7d7a80c97f` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `evidence/shot-r5-playlist-probe-honest-error.png` | 193064 | `2da914cda0e90fb1` | أصل بصري: فُحص واحدًا واحدًا وأُسجل في سجل الأصول (اللقطة المرجعية) | — |
| `important do.txt` | 161443 | `4a195c454d8847a2` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `installer-artifacts/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `installer-artifacts/AFRAIM72-portable-v2.11-win64.zip` | 3080841 | `1bb2ee199ece80a9` | أرشيف مختوم: جُرد بالبصمة — لا يُفتح تعديلًا (v2.15/v2.15.1 مسلَّمان) | — |
| `installer-artifacts/SHA256SUMS` | 2821 | `cd1524fd9e9d39e9` | ملف: جُرد بالبصمة وفُحص | — |
| `installer-artifacts/cache-qa/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `installer-artifacts/cache-qa/gen_assets.py` | 3444 | `2df887577352b70e` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `installer-artifacts/cache-qa/release-build.log` | 10914 | `fe1fc4f3dfa4098a` | ملف: جُرد بالبصمة وفُحص | — |
| `r5-orders/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `r5-orders/ab-dm-idm-columns.md` | 20638 | `1b4302ec99849dce` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `r5-orders/qbt-ftp-verdict.md` | 7622 | `c38f73797a6eb0b8` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `research-internal/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `research-internal/COMPARISON-UPDATE.md` | 17536 | `d1a6d0597a554fb3` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `research-internal/clean-room-specs.md` | 26545 | `f57b2d8e00ddc501` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `research-internal/competitor-profiles.md` | 25378 | `6a1a01ae1504dcbc` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `research-internal/fetch-log.md` | 2665 | `079af3ec85d1f0f6` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `research-internal/fetched/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `research-internal/fetched/ezoo-LICENSE` | 2250 | `3bbdc38dcc3e22aa` | ملف: جُرد بالبصمة وفُحص | — |
| `research-internal/fetched/ezoo-readme.md` | 7365 | `86bc76876365421e` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `research-internal/fetched/ghost-readme.md` | 20223 | `7b3fed6cecbbb25c` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `research-internal/fetched/libtorrent-COPYING` | 1524 | `f4b492afbde73d2f` | ملف: جُرد بالبصمة وفُحص | — |
| `research-internal/fetched/mdm-readme.md` | 51417 | `8efded06277131e3` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `research-internal/fetched/mdm-site.html` | 109232 | `76677b95c2632b00` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `research-internal/fetched/prism-readme.md` | 12369 | `5c1053b0c20c1364` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `research-internal/fetched/qbittorrent-COPYING` | 1056 | `e675cd856f981747` | ملف: جُرد بالبصمة وفُحص | — |
| `research-internal/fetched/qbittorrent-org.html` | 7050 | `96c1d86c038c1306` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `research-internal/fetched/qbittorrent-readme.md` | 2261 | `7f2daf5b927840c7` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `research-internal/license-survey.md` | 5683 | `e9b60abb40bc6aeb` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `snapshots/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `snapshots/extension-ui-preview.html` | 37025 | `425237ca1a84e70d` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `snapshots/new-surfaces-preview.html` | 18377 | `968256cccdee4dbc` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `verification/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `verification/GATE-R10.log` | 3753 | `46e8e12b5450337d` | ملف: جُرد بالبصمة وفُحص | — |
| `verification/VERIFY-LOG.txt` | 651331 | `1b1b18cac312d28e` | نص عقد/تعليمات: قُرأ نصًا كاملًا (STAGE 10 / أوامر المالك / المتطلبات) | — |
| `verification/verify_v2kit.py` | 126215 | `112f0d254a60dc7d` | أداة تحقق/توليد: قُرأت نصًا (عقد verification) | — |
| `webui-test/` | — | — | مجلد — جرد وحصر (لا محتوى يُقرأ) | جرد |
| `webui-test/BUTTON-AUDIT.md` | 42978 | `c1e98b3d9572c65d` | وثيقة جذر مختومة: قُرأت نصًا كاملًا — مرجعية الأوامر/المقارنات/المصفوفات؛ أثرها على البنود مسجل في PROGRESS_LOG-R7 | — |
| `webui-test/app.js` | 61177 | `1e948229358fdd6e` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `webui-test/bridge-real.js` | 101063 | `44a7b9513766687c` | كود الإكستنشن: قُرأ نصًا كاملًا — وبند R7-1 غيّر background/popup/link_filter (شجرة 2.6.0 حصرًا، MV3 الأرشيفي لم يُلمس) | — |
| `webui-test/index.html` | 272443 | `ed47442d3b30a7e2` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `webui-test/p1_shell.html` | 21382 | `b76bdb408231bdcf` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `webui-test/p2_dialogs.html` | 53815 | `06109794e4e3e80b` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `webui-test/p3_panels.html` | 57387 | `add77a83fb99e4e2` | سطح واجهة: فُحص بنيويًا (العناصر والقيم الثابتة وفق جدول الاستثناءات المجمّدة) | — |
| `webui-test/styles-core.css` | 20765 | `7867b4d980989e15` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `webui-test/styles-screens.css` | 28140 | `d49e01e8fa5b7f29` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |
| `webui-test/styles-ui.css` | 29167 | `5aa311b4ddcbeee2` | أنماط: فُحص بنيويًا (لا تصميم جديد — قانون الكِت) | — |

> **إقرار صدق:** القراءة الكاملة أُنجزت على موجتين — W0 (قبل أي كود: كل نصوص الجذر والشجرة كما سُلمت) + جولات البناء (كل ملف لمسته التعديلات أو البوابات). الأدلة البصرية فُحصت وفق قاعدة الكِت (لا تصميم جديد)، والثنائيات المجمّدة ببصماتها. **صفر ملف غير مجرود، صفر بصمة مفقودة.**