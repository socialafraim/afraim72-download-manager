# AI-EXECUTOR-PLAYBOOK — خريطة الخطوة→الملف لمنفذ الـ AI (AFRAIM72-ALL-IN-ONE-V2-v2.10.zip)

# AI Executor Playbook — which file feeds which step

> ملف المالك الجديد (جولة v2.10-R10 · الإصدار 2.26.0): خريطة «كل خطوة تنفيذ → الملف الذي يُقرأ فيها».
> المنفذ يبدأ دائمًا بملفات المالك الخمسة (important do.txt · AFRAIM72-V2.10-ROUND-REPORT.md خارج الحزمة ·
> AFRAIM72-COMPARISON-DETAILED.md · 11-COMPARISON-DETAILED.md · Research/R9/R9-DECISIONS.json) ثم يتبع هذا
> الجدول حرفيًا: عند كل خطوة افتح الملف المذكور واقرأ القسم المذكور فقط ما لم تُطلب قراءة كاملة.

---

## §0 جدول الخطوة → الملف → القسم

| الخطوة | الملف الذي يُقرأ | القسم/المفتاح | ماذا يُنتج |
|---|---|---|---|
| 1. فهم المطلوب | important do.txt | الرأس + §12 | خطة الجولة |
| 2. حالة المشاكل والإنجازات | AFRAIM72-V2.10-ROUND-REPORT.md (خارج الحزمة) + PROGRESS_LOG.md | آخر جولتين | قائمة المتبقي |
| 3. فجوات المنافسين | AFRAIM72-COMPARISON-DETAILED.md + 11-COMPARISON-DETAILED.md | جداول الفجوات | مرشحات المميزات |
| 4. قرارات المميزات المعتمدة | Research/R9/R9-DECISIONS.json + Research/ | العمود القرار | ما نُفّذ وما هو مؤجل |
| 5. بناء Rust | 8-MASTER-BUILD-PLAN-RUST.md + 0-FULL-BUILD-RUST-ZERO-TO-END.md | خارطة الوحدات | cargo build/test |
| 6. واجهة الجسر | 7-EXTENSIONS-PACKAGE/BRIDGE-API.md | §R10 + §4 | routes جديدة |
| 7. بناء الإكستنشن | 12-EXTENSION-MV3/README-V2.md | §0 نموذج المانيفست + قواعد MV3 | chrome/* |
| 8. الإكستنشن المرجعي القديم | 7-EXTENSIONS-PACKAGE/README-V2-NOTE.md | قراءة فقط، لا يُبنى منه | لا يُنتج بناءً — مرجع قراءة فقط |
| 9. الواجهة الواقعية | 9-GUI-UI-REVIEW.md + 10-UI-TRACEABILITY.md | فجوات الواقعية | إصلاحات |
| 10. النموذج الحي | 5-LIVE-PROTOTYPE-AFRAIM72-UI.html + AFRAIM72-AI-Build-Kit/src/* | سلوك العناصر | تحديثات النموذج |
| 11. التصميم | AFRAIM72-AI-Build-Kit/01-MASTER-PROMPT.md + 02-DESIGN-TOKENS.md + 03-ANIMATIONS.md | الأنماط | التزام البصريات والحركة |
| 12. التشغيل الحي | 13-RUST-LIVE-EXPERIMENT/PROGRESS-R10.md + LIVE-R10-NOTES.md + source/tools/live_r10.py | أوامر التشغيل والاختبار | تشغيل حي موثق بالأرقام |
| 13. التحقق | verification/verify_v2kit.py + verification/GATE-R10.log + verification/VERIFY-LOG.txt | بوابة التسليم | 0 FAIL قبل التسليم |
| 14. التسليم | 0-START-HERE-V2.md + REQUIREMENTS_CHECKLIST.md | قائمة الإقفال | حزمة مقفولة بالأدلة |

---

## §1 قوانين المنفذ الثابتة

1. **قانون الحقيقة**: أي رقم أو سلوك في المنتج أو التوثيق مقيس فعليًا — لا ادعاء «يعمل» بلا قياس،
   ولا ok زائف أبدًا (فشل sidecar = 400 bad-srt لا نجاح مُختلق). الميزة غير المختبرة توصف كذلك.
2. **backup-first**: نسخة احتياطية قبل أي قرار حرج أو overwrite — لا إزالة صامتة لوظيفة قائمة؛
   كل تعديل مسجل في PROGRESS_LOG.
3. **لا انتظار**: صفر أسئلة للمالك وصفر انتظار رد — الصمت أمر بالإكمال، والقرار الذاتي يُسجل
   في Approval Record ثم يُنفذ.
4. **كل 2 وكلاء فريق + فحص متبادل**: كل جزء لزوج واحد (لا تصادم ملفات بين زوجين)، ومراجعة متبادلة
   حتى التراضي — بنمط موجات R10: A1+A2 · B1+B2 · D1+D2 · E1+E2 · K1+K2.
5. **اختبار كل مرحلة**: لا انتقال لمرحلة قبل أن تعمل السابقة فعلًا — بوابة fmt/clippy/test خضراء
   بعد كل دورة، وتشغيل حي بلاسم L لكل ميزة، وتسجيل الخام في اللوج.

---

## §2 سكربت التشغيل الحي بأرقامه

البناء أولًا: `cd 13-RUST-LIVE-EXPERIMENT/source && cargo build --release` → الثنائي
`target/release/afraim72`. أفعال التشغيل الحي (كما في تقرير الجولة R10 — سطر بسطر):

```bash
afraim72 serve --tray|--hidden     # Windows: أيقونة tray حقيقية Shell_NotifyIconW · غير Windows: headless منفصل + serve.pid
afraim72 wake                      # استيقاظ بلا نافذة — بالفعل يعمل → «already running» بنفس pid
afraim72 --native-host             # حلقة stdio native-messaging (إطارات 4-byte LE + JSON)
afraim72 install-native-host [--browser chrome|edge|firefox|all] [--ext-id id1,id2]
afraim72 install-protocol          # x-scheme-handler/afraim72 → <exe> wake "%1"
```

السكربت: `python3 tools/live_r10.py` (داخل source) — السلسلة الموثقة L62..L68 = **0 FAIL عبر 40 فحصًا**،
واللوج الخام appended في `13-RUST-LIVE-EXPERIMENT/LIVE-RUN-LOG.txt`:

- **L62** wake من العدم → بدأ مخفيًا على منفذ 7272 · daemon ppid=1 (setsid) · pidfile + serve.log ·
  /ping hidden:true · /ping العاري → 403 origin-denied · بلا توقيع+Origin → 401 missing-auth-headers.
- **L63** /add {queue:true} → 200 {paused:true} → الطابور state=paused.
- **L64** /add {srt:{name,content}} → ملف sidecar على القرص 54 بايت بالضبط.
- **L65** /app/exit موقّع → {exiting:true} → العملية زالت ≤6s · pidfile أزيل · المنفذ تحرر.
- **L66** إطارات native-host: status→running:false · wake→started:true port 7272 · status→running:true ·
  bogus→unknown-cmd · EOF→exit 0.
- **L67** install-native-host (manifests chrome+firefox + لانشرات بمسارات حقيقية) · install-protocol
  (.desktop بwake %u + x-scheme-handler/afraim72).
- **L68** wake أثناء التشغيل → «already running port 7272» بنفس pid (لا مثيل ثانٍ).

بوابة الإقفال: `tools/gate.sh` → **367 PASS / 0 FAIL** (fmt 0 · clippy -D warnings 0) ·
`python3 verification/verify_v2kit.py` من جذر الحزمة → 0 FAIL.

---

## §3 عوائد شائعة (أمثلة عملية من جولة R10)

**العائد 1 — «wake يقول bridge did not answer والdaemon حي» (D-L1):**
- العَرَض: أمر wake يفشل رغم أن الجسر يرد على 7272.
- السبب الجذري: ثنائي release قديم على القرص يفحص بالقانون القديم (200 فقط).
- القانون: بروك الجسر يقبل **200/401/403** — شكل الرفض (403 origin-denied / 401 missing-auth-headers)
  هو توقيع الجسر نفسه؛ سيرفر عشوائي لا ينتج هذا الشكل أبدًا.
- الإصلاح (red/green): rebuild للثنائي + تعليق القانون في nativehost.rs — أُثبت في L62 ثم L68.

**العائد 2 — «/add srt sidecar يفشل» (D-L2):**
- العَرَض: إضافة SRT sidecar فقط ترجع خطأ رغم صحة المحتوى.
- السبب الجذري: جذر التنزيلات لم يُنشأ بعد — الإضافة sidecar-only إضافة أولى صحيحة.
- القانون: write_sidecar_srt ينشئ الجذر أولًا؛ الكتابة قبل الرد؛ أي فشل = 400 bad-srt لا ok زائف.
- الإصلاح (red/green): إنشاء الجذر في write_sidecar_srt — أُثبت في L64 (54 بايت بالضبط على القرص).

قاعدة العائد العامة: أي فشل حي يتحول إلى اختبار أحمر داخل البوابة ثم إصلاح أخضر ثم سطر توثيق —
ولا يُقفل التسليم قبل 0 FAIL.
