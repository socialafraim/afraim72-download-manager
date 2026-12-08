# AR-20 — تسجيل بروتوكول `afraim72://` على Windows (R4-TR11-E)

هذا المجلد يشرح **الأداة المبنية الآن** للبند المؤجَّل AR-20، وما يتبقى على المالك فعله
فعليًا على جهاز Windows (لأن كتابة `HKEY_CURRENT_USER` إجراء وقت-تثبيت على Windows،
خارج هذا المُدخل Linux/CI — إلغاء التأجيل بالاسم يعني: الأداة مبنية ومُختبرة الآن،
والتنفيذ يبقى بيد المالك).

## 1) ما الذي بُني وأين

| القطعة | الملف | الحالة |
|---|---|---|
| المولِّد `pub fn windows_protocol_reg(binary_path: &str) -> Result<String, String>` | `crates/afraim72-core/src/launch_host.rs:58-74` | ✅ مبني + مُختبر |
| الاختبارات الذهبية (مفتاح الجذر، قيمة URL Protocol، الاقتباس مع `%1`، الرفض عند مسار فارغ) | `crates/afraim72-core/src/launch_host.rs:105-141` | ✅ 3 اختبارات خضراء |

المولِّد **لا يلمس السجل إطلاقًا** — لا استدعاء نظام، لا `reg add`، لا شيء. هو يُنتج نص
ملف `.reg` حرفيًا (بترميز .reg الصحيح: `\` تصبح `\\` و `"` تصبح `\"` داخل القيم المقتبسة،
ونهايات أسطر CRLF، وسطر الترويسة `Windows Registry Editor Version 5.00`).

## 2) المحتوى الذي يولِّده (مثال بمسار `C:\Program Files\Afraim72\afraim72.exe`)

```reg
Windows Registry Editor Version 5.00

[HKEY_CURRENT_USER\Software\Classes\afraim72]
@="URL:afraim72 Protocol"
"URL Protocol"=""

[HKEY_CURRENT_USER\Software\Classes\afraim72\shell\open\command]
@="\"C:\\Program Files\\Afraim72\\afraim72.exe\" --native-host \"%1\""
```

- `URL Protocol` هو ما يعلم Windows أن `afraim72://` بروتوكول URL صالح.
- `shell\open\command` هو ما يُنفَّذ عند النقر على أي رابط `afraim72://...`:
  `<binary_path> --native-host <الرابط كما هو>`.
- `%1` يبقى حرفيًا — Windows يستبدله بالرابط المُنقر عليه، ثم يقرؤه المضيف الأصلي
  (`native_launch_host.rs`) عبر `parse()` الموجود في `launch_host.rs:10`.
- النطاق **HKCU** فقط: لا يحتاج صلاحيات مدير، وينطبق على المستخدم الحالي.

## 3) كيف يُشغِّل المالك التسجيل على Windows

1. أنشئ الملف (أي اسم بامتداد `.reg`، مثلًا `afraim72-protocol.reg`) بمحتوى القسم 2،
   مع مسار الملف التنفيذي الفعلي لديك داخل القيمة المقتبسة.
   (توليد آلي متاح أيضًا: أي كود Rust يستدعي
   `afraim72_core::launch_host::windows_protocol_reg("C:\\path\\to\\afraim72.exe")`
   ويكتب الناتج في ملف `.reg` — النص مُختبر حرفيًا في الاختبارات الذهبية.)
2. استورده بإحدى الطريقتين:
   - نقرة مزدوجة على الملف واعتماد تحذير regedit، أو
   - من سطر الأوامر: `regedit /s afraim72-protocol.reg` (الخيار `/s` بدون تأكيد).
3. تحقق: `reg query HKCU\Software\Classes\afraim72\shell\open\command /ve`
   يجب أن يُظهر `\"<مسارك>\" --native-host \"%1\"`.
4. اختبار من طرف إلى طرف (على نفس الجهاز):
   - من متصفح أو Run: `afraim72://show` → يجب أن تظهر نافذة البرنامج.
   - `afraim72://add?url=https%3A%2F%2Fx.test%2Fa%20b.zip` → يُضاف الرابط.
   (تحليل هذه الروابط مُختبر أصلًا في `launch_host.rs`: `add_parses_and_percent_decodes`،
   `magnet_requires_a_real_magnet_uri`، `non_a72_and_unknown_hosts_are_refused`.)

## 4) حذف التسجيل (uninstall)

```reg
[-HKEY_CURRENT_USER\Software\Classes\afraim72]
```

أو من سطر الأوامر: `reg delete HKCU\Software\Classes\afraim72 /f`

## 5) لماذا بقي هذا مؤجَّلًا بالاسم

بيئة البناء الحالية Linux ولا يوجد regedit/سجل Windows فيها؛ المولِّد واختباراته
الذهبية (11 اختبارًا أخضرًا في فلتر `launch_host` بينها 3 جديدة) هي الدليل الملموس
المتاح هنا، والاستيراد الفعلي خطوة يدوية للمالك على Windows — كما هو مثبت أعلاه.
