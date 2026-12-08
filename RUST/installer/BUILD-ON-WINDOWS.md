# BUILD-ON-WINDOWS — دليل بناء المثبت الرسمي (AFRAIM72 v2.10-R2 / R2-04)

> **لماذا هذا الملف موجود؟** بيئة التغليف R2-04 لينكس بلا Wine وبلا ويندوز، وInno Setup
> نفسه مُصرِّف ويندوزي — فلا يمكن إنتاج `AFRAIM72-Setup-2.11.0-win64.exe` هناك. ما أنتج
> فعليًا في بيئة التغليف: هذا السكربت الكامل `AFRAIM72-Setup.iss` + أصول المُعالج المولدة
> (sidebar/small/ico) + ترخيص LICENSE + كِت web الحقيقي + الحزمة المحمولة المرجعية
> `AFRAIM72-portable-v2.11-win64.zip` + SHA256SUMS حقيقية. هذه الصفحة هي الخطوة
> المتبقية الوحيدة: التنفيذ على ويندوز حقيقي — أوامر دقيقة وبوابات مرور/فشل.

المتطلب الإلزامي: Inno Setup **6.7.3** (نسخة المالك المحددة) — المسار الافتراضي
`C:\Program Files (x86)\Inno Setup 6\ISCC.exe`.

---

## 0) المتطلبات (مرة واحدة)

| البند | الأمر/التحقق |
|---|---|
| ويندوز 10/11 64-bit | الجهاز المستهدف — بناء MSVC فقط |
| Visual Studio Build Tools (C++ workload) | `winget install Microsoft.VisualStudio.2022.BuildTools` ثم من مثبّت VS فعّل "Desktop development with C++" |
| Rust stable MSVC | `rustup default stable-x86_64-pc-windows-msvc` ثم `rustup show` يجب أن يظهر `stable-x86_64-pc-windows-msvc` |
| Inno Setup 6.7.3 | تنزيل من jrsoftware.org وتثبيت — تحقق: `ISCC.exe` موجود في المسار أعلاه |
| Git Bash (لأمر sha256sum) | يأتي مع Git for Windows — مطلوب للبوابة G6 |

## 1) شجرة العمل (قرار المالك 1.3: لا مجلدات كنونية جديدة)

كل الأوامر تُنفَّذ داخل شجرة Rust المعتمدة (على جهاز المالك: `123456\RUST`):

```bat
cd /d "M:\Pro\PROJECT\AFRAIM72 DOWNLOADER\123456\RUST"
```

## 2) بناء Release للأقراط الثلاثة

```bat
rustup default stable-x86_64-pc-windows-msvc
cargo build --release -p afraim72-cli -p afraim72-webui -p afraim72-ui
```

- الناتج المتوقع: `target\release\afraim72-cli.exe` + `target\release\afraim72-webui.exe`
  + `target\release\afraim72.exe` — على ويندوز تُبنى الثلاثة من نفس المصادر التي
  بنيت في بيئة التغليف (القياس هناك: cli 3,877,080B · webui 4,372,624B · ui 410,520B —
  أرقام لينكس للمرجع فقط؛ أرقام ويندوز ستختلف وهذا طبيعي، سجّلها في SHA256SUMS).
  منذ v2.18.1 الكرِيت يعلن اسم حزمة واحد `afraim72.exe` (كان يعلن `afraim72-ui`
  ثانيًا من نفس `src/main.rs`، فيُبنى البرنامج مرتين باسمين).
- **حالة سطح المكتب (v2.18.0+):** جسم tao+wry الحقيقي مبني ومُختبر على ويندوز عبر
  `.github/workflows/windows-desktop.yml`، ويحتاج WebView2 Runtime (موجود افتراضيًا في
  Windows 11). على لينكس يُبنى الـstub الصادق (exit code 3).

## 3) تجهيز مجلد `installer\bin` (دخل السكربت)

```bat
copy /Y target\release\afraim72.exe      installer\bin\afraim72.exe
copy /Y target\release\afraim72-cli.exe  installer\bin\afraim72-cli.exe
copy /Y target\release\afraim72-webui.exe installer\bin\afraim72-webui.exe
dir installer\bin\web   :: لازم يعرض index.html + bridge-real.js + desktop.js + wiring.js (الأحجام في صف G2 أدناه)
dir installer\license   :: LICENSE (Apache-2.0) موجود فعليًا
dir installer\assets    :: sidebar.png + sidebar-small.png + afraim72.ico موجودة فعليًا (مولدة بألوان الكِت)
```

## 4) التحقق الحي قبل العبوة (بوابة G5)

```bat
cd /d installer\bin
set AFRAIM72_DATA_DIR=%TEMP%\a72-installer-smoke
afraim72-webui.exe
:: في نافذة أخرى / متصفح:
::   http://127.0.0.1:8080/api/state  → يجب أن يرد JSON فيه "version":"2.12.0"
::   http://127.0.0.1:8080/index.html → يجب أن يرجع 271,845 بايت (الكِت المعتمد بايت-ببايت)
::   مجلد البيانات يجب أن يحوي bridge-token.txt (64 hex) + Downloads + logs + settings.json
```

(القياس المكافئ نجح في بيئة التغليف — صف T-032 في TEST-MATRIX.md. أعد نفس القياس على ويندوز.)

## 5) تصريف المثبت (الخطوة التي لا تُنفَّذ إلا على ويندوز)

```bat
cd /d installer
"C:\Program Files (x86)\Inno Setup 6\ISCC.exe" AFRAIM72-Setup.iss
:: أو لو iscc على PATH:
iscc AFRAIM72-Setup.iss
```

- الناتج: `installer\Output\AFRAIM72-Setup-2.11.0-win64.exe`
- لا حاجة لأي تعديل في السكربت: كل التوجيهات مستقرة في Inno 6.x (WizardStyle=modern +
  WizardResizable هي شكل السايدبار الحديث الذي طلبه المالك، وWizardImageFile=sidebar.png
  مولدة فعليًا 246x500 RGBA).

## 6) بصمات SHA256 (بوابة G6 — في Git Bash)

```bash
cd "/m/Pro/PROJECT/AFRAIM72 DOWNLOADER/123456/RUST/installer/Output"
sha256sum AFRAIM72-Setup-2.11.0-win64.exe > SHA256SUMS
```

وبديل PowerShell (بدون Git Bash):

```powershell
Get-FileHash .\AFRAIM72-Setup-2.11.0-win64.exe -Algorithm SHA256 | Format-List
```

## 7) البوابات (مرور/فشل صريح)

| البوابة | الشرط | كيف تقيس | فشل؟ |
|---|---|---|---|
| **G1** | بناء الأقراط الثلاثة Release exit 0 | سطر `Finished` الأخير | أوقف ولا تكمّل |
| **G2** | `installer\bin` يحوي الثنائيات الثلاثة + `web\` كاملًا: `index.html` 315,888 · `bridge-real.js` 55,078 · `desktop.js` 9,132 · `wiring.js` 23,761 | `dir` + أحجام الملفات | انسخ من `target\release` أولًا |
| **G3** | سطح المكتب = الجسم الحقيقي (وليس stub) | تشغيل afraim72.exe يفتح نافذة فعلًا (الstub يخرج code 3 برسالة) | استعد جسم tao+wry من شجرة المالك قبل أي نشر عام |
| **G4** | iscc exit 0 — أول تنفيذ فعلي للسكربت | خطوة 5 | سجل نص الخطأ كاملًا في `cache\qa\` وارجع للوكيل R2-04 |
| **G5** | فحص حي: /api/state + index.html 271,845B + bridge-token.txt 64hex | خطوة 4 | أوقف — لا تُعبّئ ثنائيًا غير متحقق |
| **G6** | `sha256sum -c SHA256SUMS` يرجع OK لكل الأسطر | خطوة 6 | أعد التوليد |
| **G7** | install-check على جهاز ويندوز حقيقي: تثبيت فوق نسخة قائمة + إزالة تثبيت لا تترك مفاتيح Uninstall ولا مجلد {app} ولا تلغي بيانات المستخدم (.afraim72-data تبقى) | إعدادات ويندوز ← التطبيقات | سجل النتيجة في TEST-MATRIX قبل أي تسليم |

## 8) ملاحظات صدق مسجلة (من R2-04)

1. **إصدار**: المالك حدد AppVersion 2.11.0 لمهمة R2 — الثنائيات تبلّغ 2.12.0 من
   workspace Cargo.toml. التسوية قرار مالك (خيار واحد سطر واحد في `[Setup]`).
2. **WebView2**: فحص `[Code]` في السكربت يقرأ مفاتيح EdgeUpdate المعروفة ويحذّر
   فقط (لا يمنع التثبيت) — لأن cli/webui لا تحتاج WebView2 إطلاقًا. الفحص مكتوب
   نصيًا ويُختبر فعليًا أول مرة مع أول iscc (G4).
3. **فحص Inno في بيئة التغليف** (2026-12-04): `which iscc innoconsole iscc-bin` →
   لا شيء؛ `apt list --installed | grep -i inno` → لا شيء — لا مُصرِّف Inno في
   بيئة لينكس هذه، وال compile يبقى خطوة ويندوز.
4. **الحزمة المحمولة المرجعية**: `WORK/installer-artifacts/AFRAIM72-portable-v2.11-win64.zip`
   بثنائيات ELF لينكس بأسماء .exe — مرجع بنية فقط (تفصيل داخل README-FIRST.txt)،
   ونسخة ويندوز تُبنى بالخطوات 2→4 ثم تُعبّأ بنفس الشجرة.
