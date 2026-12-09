# BUILD-ON-WINDOWS — دليل بناء المثبت الرسمي عبر أدوات Rust (AFRAIM72 2.19.0 / R10)

> **ما الذي تغيّر؟** سكربت `BUILD-ON-WINDOWS.ps1` (hardened v3) تحوّل في جولة R10 إلى
> أداة Rust حقيقية: bin ‏`a72-build-windows`‏ في `crates/afraim72-tools` (المنطق كله في
> `src/build_steps.rs` مع اختبارات تثبّت ترتيب الخطوات والأوامر المثبَّتة)، وملف `.ps1`
> نفسه حُذف من الشجرة. نفس ترتيب الخطوات، نفس ملف التقرير `WINDOWS-RUN-REPORT.txt`
> (`[HH:mm:ss] [LEVEL] message`)، نفس معاني البوابات G1..G7 — والصدق نفسه: لا خطوة
> صامتة، أول فشل يوقف التشغيل ويُسجَّل بالاسم.
>
> لماذا توجد هذه الصفحة أصلًا؟ بيئة التغليف لينكس بلا Inno Setup — تصريف
> `AFRAIM72-Setup-2.19.0-win64.exe` خطوة ويندوز. أداة Rust تجعل كل الخطوات
> القابلة للتشغيل على أي مضيف قابلة للتشغيل فعليًا هنا، وتصرّح بأماكن ما لا يُنفَّذ
> إلا على ويندوز.

---

## 0) المتطلبات (مرة واحدة، على جهاز المالك الويندوزي)

| البند | الأمر/التحقق |
|---|---|
| ويندوز 10/11 64-bit | الجهاز المستهدف — بناء MSVC فقط |
| Visual Studio Build Tools (C++ workload) | `winget install Microsoft.VisualStudio.2022.BuildTools` ثم فعّل "Desktop development with C++" |
| Rust stable MSVC (1.100.0) | `rustup default stable-x86_64-pc-windows-msvc` ثم `rustup show` |
| Inno Setup 6.7.3 | تنزيل من jrsoftware.org — `iscc` على PATH؛ غيابه = تخطٍ صادق لخطوة المُثبّت فقط |
| WebView2 runtime pv>=90 | تحذير فقط عند غيابه (cli/webui لا يحتاجانه) — انظر §5 |

## 1) التشغيل

كل شيء يُنفَّذ من جذر الشجرة (على جهاز المالك: `123456\RUST`):

```bat
cd /d "M:\Pro\PROJECT\AFRAIM72 DOWNLOADER\123456\RUST"
cargo run -p afraim72-tools --bin a72-build-windows            :: كل الخطوات بالترتيب، fail-fast
cargo run -p afraim72-tools --bin a72-build-windows -- --list  :: عرض القائمة المرقمة
cargo run -p afraim72-tools --bin a72-build-windows -- --only fmt-check
cargo run -p afraim72-tools --bin a72-build-windows -- --from 6        :: استكمال من خطوة (رقم أو اسم)
cargo run -p afraim72-tools --bin a72-build-windows -- --report D:\run\WINDOWS-RUN-REPORT.txt
```

أينما وُجد binary مُصرَّف مسبقًا يمكن استبدال `cargo run …` بتنفيذه مباشرة من جذر الشجرة.

## 2) الخطوات (نفس ترتيب ps1 v3 + خطوة cross-check الموثّقة)

| # | الاسم | ماذا تفعل | أين تعمل بصدق |
|---|---|---|---|
| 0 | `tool-gates` | rustc/cargo/iscc + فحص مفاتيح EdgeUpdate الثلاثة لـWebView2 | أي مضيف (غياب iscc = WARN صادق، وليس فشلًا) |
| 1 | `package-sha256` | تحقق sha256 لحزمة `AFRAIM72-ALL-IN-ONE-V2-v*.zip` القريبة من الجذر | أي مضيف — المتوقع من `A72_EXPECTED_PACKAGE_SHA256` أو `SKIP_SHA=1` |
| 2 | `build-release` | `cargo build --release --workspace` + فحص وجود الثنائيات | أي مضيف (على لينكس تُبنى ELF — راجع الخطوة 8) |
| 3 | `fmt-check` | `cargo fmt --all -- --check` — يُسجّل الـdiff ويُسمّي الملفات المخالفة، بلا إصلاح تلقائي | أي مضيف |
| 4 | `clippy` | `cargo clippy --workspace --all-targets -- -D warnings` — يُسجّل الـlint الفاشل بالاسم | أي مضيف |
| 5 | `test` | `cargo test --workspace --no-fail-fast` — يجمع أرقام `test result:` الحقيقية، بلا أرقام مزروعة | أي مضيف |
| 6 | `windows-cross-check` | `cargo check --workspace --all-targets --target x86_64-pc-windows-gnu` مع `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc` (llvm-mingw) — يُثبت أن سطح ويندوز يتصرف حتى على مضيف غير ويندوزي | أي مضيف؛ `A72_SKIP_CROSS=1` يتخطاه بسطر صريح |
| 7 | `iscc-installer` | `iscc AFRAIM72-Setup.iss` → `installer\Output\*.exe` | أي مضيف عليه iscc؛ غيابه = SKIP بسطر صريح (يبقى تصريف المُثبّت خطوة ويندوز) |
| 8 | `portable-zip` | بناء `installer\portable\AFRAIM72-portable-v2.19.0-win64.zip` (cli + webui + ui إن وُجد + كِت web + README + LICENSE) + فحص ذاتي للمحتويات | يتطلب ثنائيات win64 PE بأسماء `.exe` — على ويندوز من الخطوة 2، وعلى لينكس بعد بناء cross موثّق: `cargo build --release --target x86_64-pc-windows-gnullvm -p afraim72-cli -p afraim72-webui` |
| 9 | `sha256sums` | `SHA256SUMS.txt` لكل artifact + **تحقق ذاتي**: إعادة قراءة وإعادة حساب ومقارنة كل سطر | أي مضيف |

التقرير: `WINDOWS-RUN-REPORT.txt` في جذر الشجرة — يُكتب عند كل حدود الخطوة، وكل مخرَج
أمر أصلي يُسجَّل سطرًا سطرًا تحت `[OUT]`.

## 3) البوابات — نفس معاني v2-04/v3، mapped على الأداة

| البوابة | الشرط (لم يتغير المعنى) | كيف تقيس الآن |
|---|---|---|
| **G1** | بناء Release exit 0 | الخطوة 2 (`build-release`) |
| **G2** | `installer\bin` يحوي الثنائيات + كِت web بحجمي 271,845/55,078 | فحص يدوي `dir` كما كان (دخل المُثبّت، ليس خطوة آلية) |
| **G3** | سطح المكتب = الجسم الحقيقي وليس stub | يدوي كما كان (الجسم الحقيقي في شجرة المالك 2.18.x) |
| **G4** | iscc exit 0 — أول تنفيذ فعلي للسكربت | الخطوة 7 (`iscc-installer`) |
| **G5** | فحص حي: `/api/state` + `index.html` 271,845B + `bridge-token.txt` 64hex | يدوي كما كان — شغّل `installer\bin\afraim72-webui.exe` وافحص |
| **G6** | `sha256sum -c` لكل الأسطر | الخطوة 9 — الأداة نفسها تعيد الحساب وتقارن (self-verify مدمج) |
| **G7** | install-check على ويندوز حقيقي: ترقية فوق نسخة قائمة + إزالة نظيفة تحفظ بيانات المستخدم | يدوي كما كان — سجّل النتيجة في TEST-MATRIX قبل أي تسليم |

## 4) ما زال يدويًا على ويندوز (بصدق)

تصريف المُثبّت على جهاز المالك إذا لم يكن iscc في بيئة التشغيل:

```bat
cd /d installer
iscc AFRAIM72-Setup.iss
:: الناتج: installer\Output\AFRAIM72-Setup-2.19.0-win64.exe
```

ثم G5 (فحص حي قبل العبوة) وG7 (install-check) كما في الجدول أعلاه — هذان قياسان
حقيقيان على سطح ويندوز، والأداة لا تدّعي أنهما آليان.

## 5) فحص WebView2 الموازي لأداة Rust

`AFRAIM72-Setup.iss [Code]` أصبح له مرآة Rust مُختبَرة: bin ‏`a72-webview2-check`‏
(المكتبة `afraim72_tools::webview2`) — نفس مفاتيح EdgeUpdate الثلاثة بنفس الترتيب
(OR)، نفس رسالة التحذير ثنائية اللغة حرفيًا (إنجليزي + عربي + رابط Evergreen)، نفس
العقد: تحذير فقط ولا يمنع شيئًا (exit 0 دائمًا).

```bat
cargo run -p afraim72-tools --bin a72-webview2-check          :: يطبع التحذير إن غاب WebView2
cargo run -p afraim72-tools --bin a72-webview2-check -- --keys :: يعرض المفاتيح الثلاثة الموثّقة
```

على مضيف غير ويندوزي لا يوجد سجل ويندوز ليسأل — الفحص الحقيقي يعيد "غير مثبّت"
بصدق ويطبع التحذير (موثّق في المكتبة نفسها، لا ادعاء قياس سجل غير موجود).

## 6) ملاحظات صدق

1. **إصدار**: R9 وحّد التسمية على 2.19.0 في `[Setup]` وفي الثنائيات وفي اسم الناتج؛
   الحزمة المحمولة pinned ‏`2.19.0` (ps1 يومها ثبّت 2.15 — التاريخ في PORTING_STATUS.md).
2. **توقُع sha256 للحزمة**: انتقل من نص ثابت داخل السكربت إلى متغير البيئة
   `A72_EXPECTED_PACKAGE_SHA256` (أو `SKIP_SHA=1` بنفس قديم السكربت) — بلا placeholder
   يُخدع كأنه تحقق.
3. **خطوة cross-check (6)** ليست من ps1 الأصلي: إضافة موثّقة في منفذ Rust حتى تعمل
   الجولة الكاملة على مضيف لينكس — SKIP صادق عند غياب الـtoolchain بـ`A72_SKIP_CROSS=1`.
4. **الحزمة المحمولة تتطلب PE حقيقي**: الأداة ترفض تعبئة ELF لينكس بأسماء `.exe` —
   على مضيف لينكس اعمل البناء الموثّق أولاً (سطر الخطوة 8)، والرسالة الرفض تسمّيه.
5. **التقرير**: يُكتب على حدود الخطوات (السكربت كان يُلحق سطرًا سطرًا) — نفس المحتوى،
   نفس الصيغة، نفس المكان الافتراضي.
6. أداة loopback السرب متعدد الملفات (‏`a72-lt-loopback-multifile`‏ — منفذ
   `crates/tools/lt_loopback_multifile.py` المحذوف) ليست جزءًا من تدفق بناء ويندوز؛
   هي دليل سرب حقيقي على محرك BitTorrent الأصلي وتعمل من سطر الأوامر فقط.
