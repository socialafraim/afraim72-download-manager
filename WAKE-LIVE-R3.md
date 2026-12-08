# R3-WAKE — جلسة الاستيقاظ الحي (وثّقت بالأدلة الخام)

> **المهمة:** التحقق حيًا من السيناريو «البرنامج مغلق → نقرة/إشارة من الإكستنشن → البرنامج يفتح».
> **التاريخ:** 2026-12-04 · **البيئة:** لينكس بلا واجهة رسومية (headless sandbox)
> **الثنائيات:** `RUST/target/release/afraim72-cli` و `afraim72-webui` (بناء release بتاريخ 2026-12-04 19:01/19:02 UTC، الإصدار المبلَّغ `2.13.0`)
> **قانون الجلسة:** الصدق إلزامي — أي خطوة فشلت تُسجَّل فاشلة مع السبب. لا تعديل على أي كود. كل الخام محفوظ في `WORK/evidence-r3/`.

---

## 0) اكتشاف معماري قبل القياس (قراءة الكود أولًا كما طلبت الخطة)

الخطة افترضت وجود `crates/afraim72-core/src/nativehost.rs` و`wake` و`serve` داخل `afraim72-cli`. **الكود الفعلي يخالف هذا الافتراض**، وقياس حي أعاد تأكيده:

| الافتراض في الخطة | الواقع في الشجرة (`afraim/RUST/crates/`) | الدليل |
|---|---|---|
| `nativehost.rs` | الملف موجود باسم `native_launch_host.rs` (Ported from NativeLaunchHost.cs) | `Glob` لا يجد `nativehost.rs` |
| `afraim72-cli wake` = probe على `7272..=7290` ثم spawn serve (setsid) | **لا يوجد أي `wake` في الشجرة ولا `probe_running` ولا `spawn_detached` ولا `setsid`** — `wake` تُعامَل كـ URL وتُرفض بقاعدة المخططات | `02-cli-wake-raw.txt` (الرفض الحرفي) |
| `afraim72-cli serve` | لا يوجد `serve` — الخادم ثنائي مستقل اسمه `afraim72-webui` | `main.rs` الخاص بـ cli: يدعم `--mcp` و`--native-host` وتنزيل URL فقط |
| رسالة الإكستنشن `{"cmd":"wake"}` | رسالة الإكستنشن **الحقيقية** هي `{"type":"show"}` عبر `connectNative` (`7-EXTENSIONS-PACKAGE/chrome/background.js:199`)، والإطار 4-byte LE تضيفه طبقة native-messaging في المتصفح | `BRIDGE-API.md §2` + `background.js` |
| استجابة الـ host لـ `show` = `unknown type show` (مذكورة في BRIDGE-API.md) | **الوثيقة متأخرة عن الكود المبني**: الـ host يعالج `show` ويرد `{"ok":true,"action":"show-published"}` ويبثّ `AppEvent::ShowRequested` | القياس الحي `03-nativehost-raw.txt` |

**ماذا يفعل الـ host فعليًا** (`native_launch_host.rs::host_main`): حلقة تقرأ إطارات 4-byte LE + JSON، وتدعم الأنواع: `exit` / `state` (من محرك حقيقي) / `add` (إضافة حقيقية) / `show` (تبثّ `ShowRequested` على ناقل أحداث داخلي وتؤكد التسليم). **الـ host نفسه لا يشغّل أي عملية ولا يفتح أي منفذ** — فتح النافذة/الخادم مسؤولية «حلقة مالك التطبيق» (الغلاف桌面 على ويندوز `afraim72-ui`، وهو في هذا البيئة stub صادق يخرج برمز 3 على غير ويندوز).

**النتيجة المعمارية المسبقة:** حلقة «إشارة → تشغيل» **مفقودة في هذا البناء على لينكس**؛ لا أحد يستمع لـ `ShowRequested` هنا. القياس الحي أدناه يؤكد ذلك ولا يخالفه.

---

## 1) جدول خطوات الجلسة (الأمر الحرفي · الخام · النتيجة)

| # | الخطوة | الأمر الحرفي | الخام (مختصر — الملف الكامل في evidence-r3) | النتيجة |
|---|---|---|---|---|
| 1 | بيئة معزولة | `AFRAIM72_DATA_DIR=/tmp/a72-wake-data` · `AFRAIM72_WEBUI_PORT=8095` · `AFRAIM72_WEB_DIR=/home/z/my-project/afraim/webui-test` (يحتوي `index.html` 272KB و`bridge-real.js` — مجلد web حقيقي) | `00-env.txt` | ✅ تم. ملاحظة صادقة: `export` بين استدعاءات الأداة لم يُحفَظ في أول محاولة فأُنشئ `.afraim72-data` شارد في مجلد الأدلة؛ حُذف، وأُعيدت خطوة 3 بمتغيرات صريحة (`02b`) |
| 2 | «مغلق: صفر مستمعين» | `ss -ltn` + `pgrep -af afraim72` + curl على `7272..7290` و`8095` | كل المنافذ: `curl_rc=7` (اتصال مرفوض)، لا عمليات | ✅ **مغلق مؤكد: صفر مستمعين** على نطاق 7272..7290 و8095 (`01-closed-proof.txt`) |
| 3 | `wake` وهو مغلق | `afraim72-cli wake` (ثم `serve` للاكتمال، وإعادة بمتغيرات صريحة) | stdout/stderr: `error: unsupported scheme. The engine accepts WEB and FTP links only.` — **exit code 2** | ❌ **فشل كما هو متوقع من الكود**: لا أمر `wake` ولا `serve`؛ تُعامَل كـ URL وتُرفض. وبعدها `ss`/`pgrep`: **لا مستمع جديد ولا عملية** — الادعاء «spawn detached serve» غير موجود في هذا البناء (`02`, `02b`) |
| 4 | نقرة الإكستنشن: إطار 4-byte LE حقيقي | `python3 nh_client.py` يشغّل `afraim72-cli --native-host` ويرسل: `{"cmd":"wake"}` → `{"type":"show"}` → `{"type":"state"}` → `{"type":"exit"}` | الردود الحرفية: `{"error":"unknown type "}` · `{"action":"show-published","ok":true}` · `{"items":[],"speedBps":0}` · exit 0 | ✅ الإطار والبروتوكول يعملان بالبايت (`03`). تفاصيل صادقة: (أ) `wake` ليس نوعًا في البروتوكول — والرد يظهر `unknown type ` **باسم نوع فارغ** لأن المفتاح الصحيح `type` لا `cmd` (خلل تجميلي سُجّل). (ب) **البرنامج بقي مغلقًا**: بعد `show-published` لا مستمع ولا عملية — البث داخلي بلا مستهلك في عملية CLI |
| 5 | فتح البرنامج (الوجه الحي الممكن) | `setsid env AFRAIM72_DATA_DIR=… AFRAIM72_WEBUI_PORT=8095 AFRAIM72_WEB_DIR=… afraim72-webui` | stdout: `bridge listening on 127.0.0.1:7272 (token written to data dir)` + `AFRAIM72 WebUI serving on http://127.0.0.1:8095 (web dir: …/webui-test)`؛ `ss`: مستمعان 7272 و8095 | ✅ «مفتوح» — تشغيل **يدوي** لأن لا أحد يشغّله عند الإشارة في هذا البناء (`04`, `05`) |
| 6 | probe الإكستنشن الحقيقي على الجسر | `python3 bridge_probe.py` → POST `127.0.0.1:7272/rpc` بترويسات `X-A72-Token` (من `bridge-token.txt`، 64 hex) + `X-A72-Nonce` + `X-A72-Stamp` | `bridgeInfo`: HTTP 200 في 5.1ms → `{"id":1,"result":{"token-ok":true}}` · `list` → `[]` · توكن خاطئ → **HTTP 401** `{"error":"bad token"}` | ✅ الجسر حي والمصادقة صادقة (`06`) |
| 7 | الواجهة الحية (أدلة بصرية) | `python3 take_screenshot.py` (playwright chromium headless) | لقطة `07-webui-8095.png` (231KB) — العنوان `AFRAIM72 Download Manager — UI Prototype`، النص المرئي يتضمن `Engine RPC · live` | ✅ التقطت لقطة فعلية للواجهة المُخدَمة (`07`) |
| 8 | إثبات «حي» بالكامل: إضافة تنزيل عبر قناة الإكستنشن | RPC `add` عبر 7272 بـ `{"url":"http://127.0.0.1:8095/api/state","fileName":"wake-proof.json"}` ثم `list` | العنصر أُنشئ وظهر في `/api/state` وفي الواجهة (لقطة `10-webui-with-item.png`) لكن انتهى **`Failed`**: `probe fallback failed: error sending request for url` | ⚠️ ناجح كمثبت «الجسر→المحرك→الواجهة»؛ فاشل كتنزيل: **بروب المحرك (reqwest) لا يصل إلى loopback من داخل العملية** رغم أن curl من عملية أخرى يصل (200). السبب الجذري لم يُشخَّص (خارج نطاق الجلسة، ولا تعديل كود مسموح). كما لُوحظ: رد RPC `add`/`probe` يتأخر ~15 ثانية لأن البروب يُنفَّذ بينما الطلب ينتظر قفل المحرك (`08`, `09-probe-raw.txt`) |
| 9 | مطابقة الملف المُخدَم بالمصدر | `sha256sum 11-served-index.html webui-test/index.html` | **متطابقان** `ed47442d…` — الخادم يخدم كت web الحقيقي حرفيًا | ✅ (`11`, `13`) |
| 10 | العودة إلى «مغلق» | `kill` العملية ثم `ss`/`pgrep` + إعادة `nh_client.py` | لا عمليات، لا مستمعين؛ والـ host وهو مغلق ما زال يرد `show-published` ويقرأ `state` من مخزن القرص نفسه (العنصر الفاشل موجود) | ✅ الدورة اكتملت: مغلق → مفتوح → مغلق (`14`) |

---

## 2) ما اشتغل وما لم يشتغل (بصدق)

### اشتغل
1. **بروتوكول native-messaging كاملًا**: إطار 4-byte LE + JSON بين سكربت python و`afraim72-cli --native-host` — نفس ما يرسله المتصفح للإكستنشن.
2. **رسالة الإكستنشن الحقيقية `{"type":"show"}`**: وصلت وعولجت والرد الحرفي `{"action":"show-published","ok":true}` — «طلب الإطلاق مُسَلَّم» بالصياغة الصادقة (طلب، لا نافذة).
3. **`state`/`add` من الـ host والجسر** يجيبان من محرك حقيقي يقرأ/يكتب نفس مجلد البيانات (`/tmp/a72-wake-data`).
4. **الجسر 7272**: `bridgeInfo` → `token-ok:true` (المصادقة بترويسات الإكستنشن الثلاث)، توكن خاطئ → 401 صادق.
5. **WebUI حي حرفيًا**: يخدم كت web المعتمد (تطابق SHA-256)، لقطات playwright فعلية، و`/api/state` يعرض `version 2.13.0`.
6. **حلقة القياس الكاملة**: مغلق (صفر مستمعين) → إشارة مُسلَّمة → فتح (يدوي) → probe الإكستنشن ينجح → مغلق مجددًا.

### لم يشتغل
1. **`afraim72-cli wake`**: غير موجود — رفض `unsupported scheme` برمز 2. كذلك `serve`. (سُجِّل فاشل مع السبب: الأمر ليس في هذا البناء أصلًا).
2. **الإشارة تشغّل البرنامج تلقائيًا**: لا يوجد `spawn_detached_serve` ولا مستهلك لـ `ShowRequested` على لينكس — بعد `show-published` بقي البرنامج مغلقًا (لا مستمع، لا عملية). الحلقة المالك موجودة نظريًا في غلاف سطح المكتب `afraim72-ui` وهو **stub صادق على غير ويندوز** (exit 3).
3. **رسالة `{"cmd":"wake"}`**: ليست رسالة الإكستنشن؛ ردّ الـ host `{"error":"unknown type "}` — وبخلل تجميلي: اسم النوع يُطبع فارغًا لأن المفتاح `cmd` لا يُقرأ.
4. **بروب المحرك على loopback**: `error sending request for url` بعد ~15 ثانية، رغم نجاح curl من عملية أخرى — سبب غير مُشخَّص (سلوك reqwest داخل العملية في هذا الـ sandbox)؛ تُرك بلا إصلاح احترامًا لقانون «لا تعديل كود».
5. **وثيقة BRIDGE-API.md متأخرة**: ملاحظتها «الـ host يرد unknown type show» تخالف الثنائي المبني فعليًا (يرد `show-published`). الكود أحدث من الوثيقة — سُجِّل كتعارض وثيقة/ثنائي.

---

## 3) الخلاصة النهائية

**هل تحقق «مغلق → إشارة → مفتوح»؟**

- **الإشارة تحققت**: من «مغلق مؤكد (صفر مستمعين)» وصلت إشارة الإكستنشن الحقيقية `{"type":"show"}` عبر البروتوكول الحقيقي (4-byte LE + JSON) وردّ الثنائي رد الاستلام الصادق `show-published`، ثم أجاب `state` من محرك حقيقي.
- **الفتح لم يتحقق تلقائيًا**: في هذا البناء لا يوجد أي كود يحوّل الإشارة إلى تشغيل (لا `wake`، لا `probe 7272..7290`، لا `spawn serve`). الفتح تم **يدويًا** بتشغيل `afraim72-webui`، وبعدها كل حلقة الإكستنشن اشتغلت كاملة (probe → add → عرض في الواجهة).

> **الحكم الصادق:** السيناريو متحقق **جزئيًا** = «مغلق → إشارة (مُسلَّمة ومؤكدة) → فتح يدوي»، بينما «إشارة → فتح تلقائي» **غير موجود في الكود الحالي على لينكس**. سلك التشغيل التلقائي المُوثَّق (غلاف ويندوز + التراي + `afraim72://show`) خارج هذه البيئة ولم يُختبر هنا.

---

## 4) سجل الأدلة (`/home/z/my-project/afraim/WORK/evidence-r3/`)

| الملف | المحتوى |
|---|---|
| `00-env.txt` | متغيرات البيئة المعزولة |
| `01-closed-proof.txt` | صفر مستمعين (ss + pgrep + curl 7272..7290/8095) |
| `02-cli-wake-raw.txt` / `02b-cli-wake-explicit-env.txt` | رفض `wake`/`serve` الحرفي + exit 2 + لا spawn |
| `03-nativehost-raw.txt` | محادثة native-messaging كاملة بالبايت والردود |
| `04-webui-stdout.txt` | سطرا بدء الجسر والـ WebUI الحرفيان |
| `05-webui-up.txt` | المستمعان 7272/8095 بعد الفتح |
| `06-open-probes.txt` | `/api/state` 200 + HTML حقيقي + bridgeInfo/list/401 |
| `07-webui-8095.png` / `07-webui-text.txt` / `07-screenshot-log.txt` | لقطة الواجهة + نصها المرئي |
| `08-add-live.txt` / `09-probe-raw.txt` / `09-proxy-note.txt` | إضافة حقيقية عبر الجسر + فشل بروب loopback الخام |
| `10-webui-with-item.png` | لقطة الواجهة وهي تعرض عنصر `wake-proof.json` بحالته الحقيقية `Failed` |
| `11-served-index.html` / `12-api-state.json` / `13-served-bridge-real.js` | الملفات المُخدَمة خام (تطابق الهاش مع المصدر) |
| `14-final-closed.txt` | العودة إلى «مغلق» + إعادة إشارة show وهو مغلق |
| `nh_client.py` / `bridge_probe.py` / `take_screenshot.py` | أدوات القياس نفسها (قابلة لإعادة التشغيل) |

*أُعدّ هذا التقرير آليًا كجزء من جلسة التحقق الحي R3-WAKE؛ لا تعديل على شجرة الكود، ولا نجاح مزيف في أي سطر أعلاه.*
