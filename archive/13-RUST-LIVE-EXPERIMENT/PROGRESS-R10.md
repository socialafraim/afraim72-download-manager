# PROGRESS-R10 — سجل تقدم جولة v2.10-R10 (دور المنفذ الحي: wake/hidden-tray/EXIT/overlay + الواقعية الوظيفية)

> الجولة: v2.10-R10 · التاريخ: 2026-12-03/04 · الأساس: الشجرة المسلَّمة 2.25.0 (بوابة R9 النهائية 355 PASS / 0 FAIL — GATE-R9.log
> · صفر تبعيات جديدة · موقع FFI خارجي واحد مسجَّل: statvfs).
> العقد (كلمة المالك): **دور المنفذ الحي** — السطح يخرج من الجسر المعزول إلى التشغيل الفعلي: إيقاف مهذّ طرف-إلى-طرف (POST /app/exit)
> · وضع مخفي حقيقي (tray على Windows / headless+pidfile خلافه) · استيقاظ بلا نافذة (native-messaging + wake + protocol) · شارة overlay
> فوق كل فيديو · وواقعية وظيفية كاملة في popup/options والنموذج — أزواج وكلاء بمراجعة متبادلة (A1+A2 · B1+B2 · D1+D2 · E1+E2 · K1+K2)
> + تنفيذات المنسق، وزوج المراجعة F قيد الانتظار · 12 تشغيل وكلاء حتى الآن.
> القوانين الثابتة: قانون الحقيقة · clean-room (سلوك لا كود — لا نسخ كود أبدًا) · red-before-green للإصلاحات · صفر تبعيات جديدة · صفر
> unsafe بعد الموقعين المسجَّلين (tray_win.rs Win32 خلف cfg(windows) + setsid pre_exec في nativehost — §6) · fmt/clippy -D warnings
> نظيفان · لا تصادم ملفات بين الأزواج · النقر programmatic مرفوض (isTrusted فقط) · لا ok زائف أبدًا (فشل sidecar = 400 bad-srt).

## 1) الامتثال

- قراءة الماستر كاملًا (الأقسام 0–26) ونجمة القوانين قبل أي سطر — كل التعديل داخل WORK، MAIN لا يُلمس، سجل عربي يُحدَّث بعد كل مرحلة.
- clean-room مطلق: كل الجديد من مواصفات وظيفية مكتوبة؛ صفر أسماء منافسين في كود المنتج.
- **صفر تبعيات جديدة** — windows-sys 0.61 للتحقق standalone فقط (بوابة لينكس لا تترجم tray_win.rs أبدًا: cfg(windows)).
- **كشف unsafe (سجل الموافقات):** موقعان مسجَّلان كاستثناء بنمط statvfs (R9): (1) tray_win.rs السطح الوحيد Win32 — cfg(windows) لا
  يُترجم على بوابة لينكس، تحقق standalone مستقل؛ (2) nativehost setsid pre_exec على unix (سطران libc).
- الصدق السلكي: /app/exit مسوَّر HMAC · /ping العاري → 403 origin-denied · بلا ترويسات → 401 missing-auth-headers · فشل sidecar →
  400 bad-srt لا ok زائف · allowed_origins فارغة في install-native-host → تحذير صادق + إرشاد إعادة التشغيل.

## 2) الفحص المزدوج (A1+A2 · D1+D2 findings)

- بنية الموجات (كلها بمراجعة متبادلة حتى التراضي): A1+A2 (تدقيقان) · B1+B2 (امتداد wake/exit/overlay) · D1+D2 (تدقيق واقعية GUI) ·
  E1+E2 (إصلاح واقعية النموذج) · K1+K2 (إغلاق واقعية popup/options) + تنفيذات المنسق — 12 تشغيل وكلاء؛ زوج المراجعة F قيد الانتظار.
- **A1+A2 — التدقيقان الافتتاحيان:** فحص مزدوج للسطح المقترح (wake/hidden/exit/overlay) قبل التنفيذ؛ مخرجهما عقد الواجهة المفروض من
  المنسق — لا تصادم ملفات، كل زوج يملك ملفاته.
- **D1+D2 — تدقيق واقعية GUI (النتائج المسجلة، كلها أصلحت red/green):**
  - النموذج (تدقيق D1 → إصلاحا E1+E2): توستات تكذب (نسخ الحافظة · إعادة الضبط · restart-from-0 · attach log) · primaries لا تُغلق
    الحوارات (settings-apply/sched-apply/confirm) · مسارات الإضافة (video-start/video-later/torrent-add/torrentfiles-add/add-later)
    بلا صفوف حقيقية · linkFilter/linkFilter2/fiCat/limOn غير موصولة · btnMagCheck بلا تحقق إدخال · disclaimers محذوفة.
  - الامتداد (→ إغلاق K1+K2): notifyDone وcfg.auto مكذوبتان (أزيلتا) · notifyStart اسم بلا عمل · minSizeMB نص يوعد بفلتر غير موصول ·
    lastBatch تخزين ميت · sendCapture وa72-scan وnotify() بلا بوابة الإعدادات.

## 3) التنفيذ

### R10-1 — الخروج المهذّ والوضع المخفي (exit/hidden)
- BridgeState +exit_req +tray_hidden (AtomicBool) + request_exit/exit_requested/set_tray_hidden.
- **POST /app/exit** (HMAC-gated): pause_all أولًا — العمال يهبطون Paused بمجلاتهم — ثم مفتاح الخروج؛ حلقة main في الCLI تملك خروج
  العملية نفسه.
- **/ping** يحمل الآن "hidden":bool صادقًا.
- **serve --tray|--hidden:** Windows أيقونة tray حقيقية عبر Shell_NotifyIconW (قائمة «Open downloads folder»/«Exit AFRAIM72» ·
  assets/afraim72.ico مضمّنة · نافذة مخفية · TaskbarCreated يعيد الإضافة)؛ غير Windows: headless منفصل + serve.pid.

### R10-2 — wake وnative-host
- **جديد afraim72-core/src/nativehost.rs:** تأطير native-messaging (4-byte LE + JSON، سقف 1MiB) · probe_running (7272..=7290، 300ms
  لكل منفذ، 200/401/403 = حي) · wake() (already-running → لا شيء يُولَّد؛ خلافه spawn منفصل + مراقبة 15s) · handle_message
  (wake/status/unknown-cmd/missing-cmd) · spawn_detached_serve (unix: setsid pre_exec — الاستثناء المسجَّل؛ windows:
  DETACHED_PROCESS|CREATE_NEW_PROCESS_GROUP عبر std CommandExt) · default_app_dir ($AFRAIM72_HOME → ~/.afraim72 → cwd) · مساعدات
  تأطير + 4 اختبارات وحدة.
- أفعال CLI: **wake** · **--native-host** (حلقة stdio) · **install-native-host [--browser chrome|edge|firefox|all] [--ext-id id1,id2]**
  (لينكس: مجلدات NativeMessagingHosts المعروفة + لانشر sh قابل للتنفيذ؛ Windows: سجل HKCU عبر reg.exe — بلا unsafe؛ allowed_origins
  فارغة → تحذير صادق + إرشاد إعادة التشغيل) · **install-protocol** (Windows: HKCU\Software\Classes\afraim72 + shell\open\command →
  `<exe> wake "%1"`؛ لينكس: afraim72-wake.desktop + xdg-mime).

### R10-3 — overlay الفيديو
- **جديد a72_overlay.js/.css** (content_scripts <all_urls> document_idle): شارة فوق كل فيديو مرئي (≤8، مرتبة بالماحة،
  width≥200/height≥120) · مشي shadow roots المفتوحة · إعادة استخدام WeakMap + إزالة الأيتام · position:fixed (صفر layout shift) ·
  فجوة 6px فوق الحافة العلوية · دخول/hover ناعم 180ms · MutationObserver مهذّب 400ms · إعادة تموضع rAF عند scroll/resize · بوابات
  cfg.enabled + a72hide:host · النقر (isTrusted فقط) → a72-send بأفضل مصدر (currentSrc→src→source، blob كملجأ أخير) → صح خضراء /
  X حمراء 1.2s.
- **إثبات UI حي:** صف harness + Chrome حقيقي (agent-browser) → شارتان فوق الفيديوهين (قاع الشارة 122 مقابل قمة الفيديو 128 = فجوة 6px
  مقيسة) · .click() البرمجي مرفوض صنمًا (قانون isTrusted) · نقرة CDP حقيقية → a72-send {url,name,kind,sources} + حالة خطأ عند جسر
  مطفأ · فيديو blob أُرسل blob: (ملجأ أخير صادق) · لقطة 13-RUST-LIVE-EXPERIMENT/overlay-live-proof.png.

### R10-4 — واقعية popup/options (K1+K2) — Connector **2.6.0**
- popup: btnWake («Wake hidden» — ظاهر عند الإطفاء) + btnExitApp («Exit AFRAIM72» — ظاهر عند الاتصال) — موصولان بتوستات صادقة ·
  btnVidQ يرسل queue:true → «Added to the queue (paused) — position N» · srtFile ينقل المحتوى (FileReader؛ >2MiB → توست صادق
  والإرسال يكمل بلا srt) · توست capture-disabled.
- options: notifyStart حقيقي (rename) · notifyDone وcfg.auto أزيلتا (كانتا تكذبان) · نص minSizeMB صادق (فلتر الحجم المعروف موصول في
  sendAllPageLinks) · إذن "tabs" ليجعل cfg.sites url حقيقيًا · lastBatch storage أزيل.
- background: NATIVE_HOST = 'afraim72_wake' · launchApp() يبعث {"cmd":"wake"} → reply.ok → Bridge.connect(true)؛ fallback
  handOffTab('afraim72://wake', 4000) · Bridge.exitApp (POST /app/exit موقّع؛ state off؛ suppressedAfterExit يقفز دورة boot-reconnect
  واحدة) · حالتان a72-exit-app + a72-wake · sendCapture وa72-scan بوابتهما cfg.enabled · /add يمرر queue + srt{content} · notify()
  ببوابة cfg.notifyStart.

### R10-5 — واقعية النموذج (E1+E2)
- Build Kit (AFRAIM72-AI-Build-Kit/src): linkFilter/linkFilter2 فلاتر substring حقيقية · fiCat موصول · settings-apply/sched-apply/
  confirm primaries تُغلق الحوارات · مسارات video-start/video-later/torrent-add/torrentfiles-add/add-later تلحق صفوف items[] حقيقية
  (pushQueueItem) · التوستات الكاذبة صارت حقيقية (نسخ الحافظة · إعادة الضبط · restart-from-0 · attach log) أو صادقة بلاحقة
  "(prototype)".
- النموذج الحي (5-LIVE-PROTOTYPE-AFRAIM72-UI.html): linkFilter/linkFilter2/fiCat/limOn موصولة · btnMagCheck يتحقق من الإدخال الفارغ ·
  Settings OK = settings-apply (يغلق) · المسارات المضافة تلحق صفوفًا (addQueueItem) · disclaimers أعيدت · 44 توست ادعاء بلاحقة
  "(prototype)" · JS المستخرج يمر node --check PASS.

## 4) التشغيل الحي L62..L68 — **0 FAIL عبر 40 فحصًا** (tools/live_r10.py · الخام appended في LIVE-RUN-LOG.txt)

- **L62 wake من العدم:** `afraim72 wake` → بدأ مخفيًا على المنفذ 7272 · daemon ppid=1 (setsid) · pidfile + serve.log مكتوبان · /ping
  hidden:true · /ping العاري → 403 origin-denied · بلا توقيع+Origin → 401 missing-auth-headers (**شكل الرفض هو توقيع الجسر**).
- **L63** /add {queue:true} → 200 {paused:true} → الطابور يعرض state=paused.
- **L64** /add {srt:{name,content}} → ملف sidecar على القرص، 54 بايت بالضبط.
- **L65** /app/exit موقّع → {exiting:true} → العملية زالت ≤6s · pidfile أزيل · المنفذ تحرر.
- **L66** إطارات native-host stdio: status(nothing)→running:false · wake→started:true port 7272 · status→running:true · bogus
  cmd→unknown-cmd · EOF→exit 0.
- **L67** install-native-host (manifests chrome + firefox + لانشرات بمسارات حقيقية) · install-protocol (.desktop بwake %u +
  x-scheme-handler/afraim72).
- **L68** wake أثناء التشغيل → «already running port 7272» بنفس الpid (لا مثيل ثانٍ).
- **عيبان حيان أُصلحا red/green:** **D-L1** ثنائي release قديم جعل wake يقول «bridge did not answer» والdaemon حي — قانون البروك موثق
  (اقبل 200/401/403؛ شكل الرفض هو التوقيع)؛ الإصلاح: rebuild + تعليق القانون في nativehost.rs · **D-L2** /add srt sidecar فشل حين لم
  يكن جذر التنزيلات موجودًا بعد — write_sidecar_srt ينشئ الجذر الآن (الإضافة sidecar-only إضافة أولى صحيحة).

## 5) بوابة 367 (verification/GATE-R10.log — الخام)

- cargo fmt --all -- --check: **exit 0** · cargo clippy --release --all-targets -- -D warnings: **0 errors** (نهاية نظيفة).
- cargo test --release: **367 PASS / 0 FAIL / 0 ignored عبر 15 ثنائي اختبار** (أساس R9 355 + r10_gate 8 + وحدة nativehost 4).
- السطح Windows: tray_win.rs تحقق ترجمة standalone ضد windows-sys 0.61 لـ x86_64-pc-windows-msvc → **exit 0، صفر تحذيرات** (حارة
  standalone أمسكت وأصلحت أولًا 9 اختلافات API حقيقية: HICON انتقل إلى WindowsAndMessaging · استيرادات
  GetWindowLongPtrW/SetWindowLongPtrW/SetForegroundWindow · NOTIFYICONDATAW.cbSize لا uSize · WNDCLASSW cbClsExtra/cbWndExtra).

## 6) الأمان/الترخيص — بلا تغيير عن R9

- الترخيص والنموذج الأمني كما سلِّمته R9 (قرار المالك المسجل) — **صفر تبعيات جديدة** لا يغيّر أيًا منهما.
- الجديد موسوم بنفس القوانين: /app/exit خلف HMAC · أشكال الرفض مسمّاة صادقة (403 origin-denied / 401 missing-auth-headers) · sidecar
  فاشل = 400 bad-srt لا ok زائف · السطحان unsafe الوحيدان مسجَّلان في سجل الموافقات (tray_win.rs — السطح Win32 الوحيد خلف
  cfg(windows)، لا يُترجم على بوابة لينكس ومتحقق standalone · nativehost setsid pre_exec — سطران unix) — كلاهما بنمط استثناء statvfs
  المعتمد في R9.

## 7) التحديث الشامل (مسح R10)

- ملفات جديدة في الحزمة: source/afraim72-core/src/nativehost.rs · source/afraim72-cli/src/tray_win.rs ·
  source/afraim72-cli/assets/afraim72.ico · source/afraim72-core/tests/r10_gate.rs · source/tools/live_r10.py ·
  12-EXTENSION-MV3/chrome/a72_overlay.js + a72_overlay.css · verification/GATE-R10.log · PROGRESS-R10.md (هذا الملف).
- المسح: PROGRESS_LOG.md (قسم R10) · verification/VERIFY-LOG.txt (جولات R10) · BRIDGE-API.md (§/app/exit + /ping hidden + /add
  queue+srt + أفعال wake/native-host/install) · 6-EXTENSIONS-GUIDE.md · 12-EXTENSION-MV3/README-V2.md (§0 نموذج manifest R10: الخمسة
  الثابتة + tabs + content_scripts overlay؛ تدفق launchApp الجديد) · 7-EXTENSIONS-PACKAGE/README-V2-NOTE.md · 0-START-HERE-V2.md
  (بند 27) · 8-MASTER-BUILD-PLAN-RUST.md (صف سلسلة R10) · 0-FULL-BUILD-RUST-ZERO-TO-END.md · 10-UI-TRACEABILITY.md ·
  9-GUI-UI-REVIEW.md (مراسٍ R10) · 7-V2-DELTA-SHEET.md §X · AFRAIM72-Unified-Project-and-Instructions.md · 3-AI-EXECUTE-PROMPT.txt ·
  AI-EXECUTOR-PLAYBOOK.md (جديد — خريطة خطوة→ملف) · REQUIREMENTS_CHECKLIST.md (+صفوف R10) · verify_v2kit.py (7 فحوص stale محدثة +
  فحوص R10-A..).
- **الإصدار: 2.25.0 → 2.26.0 (R10)** · عدّ الحزمة: 235 (أساس R9) + 9 = **248 ملفًا** (مستبعد: artifacts بناء source/target — الأرقام
  النهائية يؤكدها المنسق عند التجميع).
