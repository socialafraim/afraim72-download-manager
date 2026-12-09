# AFRAIM72 Download Manager

مدير تحميل لسطح المكتب مكتوب بلغة **Rust**، نسخة مطوّرة من مشروع C# الأصلي (AFRAIM72)، مع مُثبّت Windows جاهز.

Desktop download manager written in **Rust** — the migration of the original AFRAIM72 C# application, shipped with a Windows installer.

---

## الحالة (Status)

| السطح | الحالة |
|---|---|
| `afraim72-core` | 75 وحدة في `lib.rs` (منها `test_http` مساعدة اختبار فقط)، وعدد الاختبارات يُقرأ من سجل تشغيل CI الأخير للرأس الحالي — لا رقم مجمّد في هذا السطر |
| `afraim72-cli` | يعمل (سطر أوامر + `--headless` + `--mcp`) |
| `afraim72-webui` | يعمل — واجهة محلية على `127.0.0.1:8080` + أيقونة tray على Windows |
| `afraim72-ui` | سطح مكتب Windows حقيقي (نافذة tao، WebView2 عبر wry، tray، نسخة واحدة، autostart، clipboard، dialogs) يستضيف خادم الواجهة في نفس العملية، ويُبنى ويُشحن كـ `afraim72.exe` — الثنائي الرئيسي في المثبّت. لا اختبارات خاصة به؛ ولقطات كِت الواجهة موجودة عند `401eea5` في `docs/screenshots/` (عشر صور مع أحجامها وSHA-256 في `SCREENSHOTS-MANIFEST.md`)، وهي رندر headless لمتصفح لا نافذة wry، ولقطتا RTL تُثبتان الاتجاه فقط (لا نص عربي)؛ وفتح النافذة والتحقق البصري على جهاز Windows حقيقي ما زالت البوابة G3 تنتظره |

البوابات الكاملة (G1..G7) في [`RUST/installer/BUILD-ON-WINDOWS.md`](RUST/installer/BUILD-ON-WINDOWS.md).
حالة النقل التفصيلية في [`RUST/PORTING_STATUS.md`](RUST/PORTING_STATUS.md).

## التحميل والتثبيت (Download)

من صفحة الإصدارات: `https://github.com/socialafraim/afraim72-download-manager/releases`

- **`AFRAIM72-Setup-<version>-win64.exe`** — المثبّت (تثبيت للمستخدم الحالي، بدون UAC).
- **`AFRAIM72-portable-<version>-win64.zip`** — نسخة محمولة، فك الضغط وشغّل مباشرة.
- **`SHA256SUMS.txt`** — بصمة كل ملف؛ تحقق منها قبل التشغيل.

التثبيت يتم في `%LOCALAPPDATA%\Programs\AFRAIM72`، وبيانات المستخدم (التنزيلات والإعدادات) في
`.afraim72-data` بجوار البرنامج ولا تُحذف عند إزالة التثبيت.

## البناء من المصدر (Build)

```bat
cd RUST
rustup default stable-x86_64-pc-windows-msvc
cargo test --workspace
cargo build --release -p afraim72-cli -p afraim72-webui -p afraim72-ui
```

بناء المُثبّت يحتاج [Inno Setup 6](https://jrsoftware.org/isdl.php):

```bat
iscc /DAppVersion=<version> RUST\installer\AFRAIM72-Setup.iss
```

البناء الكامل (اختبارات + الثنائيات + المُثبّت + البصمات) يعمل تلقائيًا على GitHub Actions
(`.github/workflows/windows-build.yml`) على `windows-latest`، والإصدار يُنشر عند وسم `v*`.

## بنية المستودع (Layout)

```
RUST/                 شجرة Rust: crates/ + installer/ + web/ + tools/
  crates/afraim72-core     المحرك (75 وحدة)
  crates/afraim72-cli      سطر الأوامر
  crates/afraim72-webui    واجهة المتصفح المحلية + tray
  crates/afraim72-ui       سطح المكتب (tao/wry)
  web/                     كِت الواجهة المعتمد (index.html + bridge-real.js)
  installer/               سكربت Inno Setup + دليل البناء + البوابات
14-EXTENSION-2.6.0/    إضافة المتصفح (Chrome/Edge MV3 + Firefox) — المصدر الوحيد للإكستنشن
archive/               ما سبق: كِت الواجهة الأقدم (سلف RUST/web)، تجربة Rust الحيّة الأولى،
                       نسختا الإكستنشن الأقدم، والنموذج الحيّ الأول — التفاصيل في archive/INDEX.md
0-*.md .. 11-*.md      خطة البناء الرئيسية، المقارنة، تتبّع الواجهة، سجلات الجولات
```

## الترخيص (License)

Apache-2.0 — انظر [`LICENSE`](LICENSE). قائمة المكتبات الخارجية في [`THIRD-PARTY.md`](THIRD-PARTY.md).
