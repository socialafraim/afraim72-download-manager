# LIVE-R10-NOTES — قوانين التشغيل الحي المثبتة في R10 (L62..L68 · 40 فحصًا · 0 FAIL)

## 1) قانون بروك الحيوية (wake probe law)

- probe_running يمسح 7272..=7290 بـ300ms لكل منفذ؛ **200/401/403 = الجسر حي**.
- حتى الرفض دليل حياة: /ping العاري → 403 origin-denied · بلا ترويسات التوقيع+Origin →
  401 missing-auth-headers — **شكل الرفض هو توقيع الجسر** (signature)، لا خطأ شبكة.
- الدرس الحي (D-L1): ثنائي release قديم قال «bridge did not answer» والdaemon حي — لذا
  القانون موثق بتعليق داخل nativehost.rs، والبروك لا يقبل 2xx فقط.

## 2) ترتيب الخروج المهذّ (graceful-exit order)

- الترتيب الثابت: **مسار POST /app/exit (HMAC-gated) → pause_all أولًا** (العمال يهبطون
  Paused بمجلاتهم) **→ exit_req** (مفتاح AtomicBool) **→ حلقة main** (CLI تملك خروج العملية؛
  الجسر على خيطه الخاص) **→ bridge stop + قطع wake-connection → إزالة pidfile → exit 0**.
- مسار tray على Windows يلتقي بنفس الحلقة: exit_req وtray exit يُستطلعان معًا في main loop.
- الحي (L65): /app/exit موقّع → {exiting:true} → العملية زالت ≤6s · pidfile أزيل · المنفذ تحرر.

## 3) حقيقة سطح الوضع المخفي (hidden-mode surface truth)

- **Windows: tray حقيقي** — Shell_NotifyIconW بأيقونة مضمّنة (assets/afraim72.ico) وقائمة
  «Open downloads folder»/«Exit AFRAIM72» ونافذة مخفية وTaskbarCreated يعيد الإضافة.
- **غير Windows: headless منفصل + serve.pid** — spawn detached (setsid pre_exec على unix /
  DETACHED_PROCESS|CREATE_NEW_PROCESS_GROUP على windows) — لا نافذة إطلاقًا؛ البصمة
  pidfile + serve.log فقط.
- قانون التوثيق: هذا الوضع **لا يوصف أبدًا بأنه GUI** — /ping يصرّح "hidden":true، وهو
  سطح تشغيل صامت لا واجهة رسومية.
