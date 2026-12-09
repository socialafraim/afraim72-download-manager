; ==========================================================================================================
; AFRAIM72-Setup.iss — سكربت المثبت الرسمي لـ AFRAIM72 Download Manager (Inno Setup 6.7.3)
; الوكيل: R2-04 (جولة v2.10-R2 — Packaging/Installer) | التاريخ: 2026-12-04
; ملاحظة صدق صريحة: هذا السكربت مكتوب ومُدقَّق نصيًا في بيئة لينكس بلا iscc (مفيش مُصرِّف Inno
; في البيئة) — أول تنفيذ فعلي للسكربت لازم يكون على Windows وفق installer\BUILD-ON-WINDOWS.md
; (البوابات G1..G7 هناك). كل التوجيهات المستخدمة هنا من المجموعة المستقرة المعروفة في Inno 6.x.
;
; تسمية الإصدار: R9 — كل ثنائيات bin\ الآن 0.1.0 win64 حقيقية (PE) مطابقة لـ Cargo.toml
; workspace، والتحقق تم داخل الثنائيات نفسها (سلسلة 0.1.0 + manifest longPathAware/UTF-8).
;
; وضع سطح المكتب تغيّر: نقطة الدخول الرئيسية للمُثبّت الآن afraim72.exe (crate afraim72-ui)
; — الشل يستضيف نافذة iced من afraim72-native-ui ويُقلع المحرك في نفس العملية، وهذا ما
; يفتحه المستخدم من قائمة ابدأ وسطح المكتب وبعد التثبيت ومن Startup.
; ويبقى afraim72-webui.exe مُثبَّتًا للسطح المتصفح وحده: هو من يفتح السطح المحلي على
; 127.0.0.1 (TcpListener في webui/src/main.rs) الذي تتصل به الإكستنشن، والشل iced لا
; يفتح أي منفذ. حذفه كان سيقطع الإكستنشن عن التطبيق.
; ومضيف الإكستنشن الأصلي (--native-host) يعيش في afraim72-cli فعليًا، وكل تسجيلات
; البروتوكول هنا تشير إليه هو.
; ==========================================================================================================

; ---------- رقم الإصدار: مصدر واحد ----------
; الرقم يأتي من `[workspace.package] version` في RUST/Cargo.toml عبر /DAppVersion من الـCI.
; القيمة أدناه احتياطية لبناء محلي بلا define، ويفشل installer/check-version.ps1 إذا اختلفت عنها،
; فلا يوجد رقمان في منتج واحد (كانت الثنائيات 2.19.0 والمُثبِّت 0.1.0 في الإصدار نفسه).
#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

[Setup]
; ---------- الهوية والإصدار ----------
; AppId ثابت نصيًا (وليس GUID مولّد) حتى تظل الترقية/إزالة التثبيت مرتبطة بنفس السجل.
AppId={{7A5F2C10-9B34-4E6A-8C1D-2F4E6B8A9C30}
AppName=AFRAIM72 Download Manager
AppVersion={#AppVersion}
AppVerName=AFRAIM72 Download Manager {#AppVersion}
AppPublisher=Eng. Afraim Malak
AppPublisherURL=https://github.com/afraim72/afraim72
; ---------- المسار الافتراضي: {autopf}\AFRAIM72 كما طلب المالك ----------
DefaultDirName={autopf}\AFRAIM72
DefaultGroupName=AFRAIM72 Download Manager
UninstallDisplayName=AFRAIM72 Download Manager {#AppVersion}
; أيقونة صفحة "إزالة التثبيت" في إعدادات Windows — تُقرأ من الثنائي الرئيسي.
UninstallDisplayIcon={app}\afraim72.exe
SetupIconFile=assets\afraim72.ico
LicenseFile=license\LICENSE
; ---------- شكل المُعالج (الطلب الصريح من المالك: sidebar look) ----------
; WizardStyle=modern يعرض WizardImageFile كـ«سايدبار» حديث على يسار المُعالج.
; sidebar.png مُولَّدة فعليًا (246x500 RGBA بألوان الكِت المعتمد 6FC6FF→1466D8).
; لاحقًا (اختياري، وفق توثيق Inno 6.3+): يمكن تزويد نسخ لكل مقياس DPI بجوارها
; (sidebar-125.png/sidebar-150.png/...) — يُفعَّل وقتها ولا يُنفَّذ من تلقاء نفسه.
WizardStyle=modern
WizardResizable=yes
WizardImageFile=assets\sidebar.png
WizardSmallImageFile=assets\sidebar-small.png
; ---------- الضغط: lzma2 كما طلب المالك ----------
Compression=lzma2/max
SolidCompression=yes
; ---------- إغلاق التطبيق العامل قبل الترقية (قاعدة التطبيق أحادي النسخة) ----------
; CloseApplications يحاول الإغلاق الرشيق للملفات التي سيكتبها المثبت، ويكمل بالإجبار
; بعد موافقة المستخدم — وهذا يغطي قاعدة taskkill قبل أي تشغيل آلي في AGENTS.md.
CloseApplications=yes
; ---------- معمارية 64-bit فقط ----------
ArchitecturesInstallIn64BitMode=x64compatible
ArchitecturesAllowed=x64compatible
; ---------- ناتج البناء ----------
; iscc ينشئ مجلد Output تحت installer\ تلقائيًا — الناتج: Output\AFRAIM72-Setup-0.1.0-win64.exe
OutputDir=Output
OutputBaseFilename=AFRAIM72-Setup-{#AppVersion}-win64

[Languages]
; Only the languages the product offers in languages.json are declared here, and only those
; Inno ships a message file for. Inno's official set covers nine of the fourteen; Arabic,
; Chinese (Simplified), Hindi and Swedish have no official .isl, so their wizard text would
; stay English until a .isl is added here — a visible gap rather than a silent one. Arabic
; ships its own translated file (lang\ar.isl); the rest use Inno's own.
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "czech"; MessagesFile: "compiler:Languages\Czech.isl"
Name: "dutch"; MessagesFile: "compiler:Languages\Dutch.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "polish"; MessagesFile: "compiler:Languages\Polish.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"
; Arabic ships its own message file because Inno has no official .isl for it. The text is
; translated; the wizard's layout direction is NOT claimed to be right-to-left, because
; 6.7.3's [LangOptions] exposes no such switch. The built wizard decides that, and the
; screenshot decides it.
Name: "arabic"; MessagesFile: "lang\ar.isl"

[Tasks]
; أيقونة سطح المكتب — مفعّلة افتراضيًا (المالك أعتمد عرف C# فيها).
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
; التشغيل التلقائي عند إقلاع Windows — اختياري (غير مفعّل افتراضيًا) بقرارنا المحافظ:
; يُنشأ اختصار في مجلد Startup للمستخدم الحالي ({userstartup}) يُزال تلقائيًا مع إزالة التثبيت.
Name: "autostart"; Description: "تشغيل AFRAIM72 تلقائيًا عند بدء Windows (للمستخدم الحالي)"; Flags: unchecked

[Files]
; ---------- الثنائيات من بناء Release على Windows (البوابة G1 في الـrunbook) ----------
; الثنائيات هنا win64 حقيقية 0.1.0، وafraim72.exe هو سطح المكتب المشحون (انظر الترويسة).
Source: "bin\afraim72-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "bin\afraim72.exe"; DestDir: "{app}"; Flags: ignoreversion
; webui يبقى للسطح المتصفح وحده — هو خادم 127.0.0.1 الذي تتصل به الإكستنشن.
Source: "bin\afraim72-webui.exe"; DestDir: "{app}"; Flags: ignoreversion
; ---------- كِت الواجهة المعتمد (الزوج المُتحقَّق منه بالقياس: 271,845B + 55,078B) ----------
; afraim72-webui يخدم أي ملف داخل مجلد web (افتراضي "web" نسبة لمجلد التشغيل CWD) —
; وindex.html معتمد ذاتيًا بالكامل (CSS/SVG مضمّنة) ويحمل <script src="bridge-real.js"> فقط،
; لذا web\ بهذا الزوج هو الكِت التشغيلي الحقيقي كما تحقق BUTTON-AUDIT.md ومطابقة RPC.
Source: "bin\web\*"; DestDir: "{app}\web"; Flags: ignoreversion recursesubdirs createallsubdirs
; ---------- الملفات المرافقة ----------
Source: "bin\README-first.txt"; DestDir: "{app}"; Flags: ignoreversion isreadme
Source: "license\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
; ---------- R8 (audit D-5/D-2-of-v2.18 note): the extension SHIPS with the program —
; without these files the copy-extension button was dead in every installed build.
Source: "extension\2.6.0\chrome\*"; DestDir: "{app}\extension\2.6.0\chrome"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "extension\2.6.0\firefox\*"; DestDir: "{app}\extension\2.6.0\firefox"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "extension\2.6.0\README.md"; DestDir: "{app}\extension\2.6.0"; Flags: ignoreversion

[Registry]
; ---------- R8 (audit D-5): the protocol + native host registered at install time —
; the user no longer imports a .reg file by hand or runs install-native-host alone.
; HKCU = per-user registration (no elevation; the per-user install under
; %LOCALAPPDATA%\Programs is the same trust domain).
Root: "HKCU"; Subkey: "Software\Classes\afraim72"; ValueType: string; ValueData: "URL:afraim72 Protocol"; Flags: uninsdeletekey
Root: "HKCU"; Subkey: "Software\Classes\afraim72"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""; Flags: uninsdeletekey
; R9: --native-host يعيش فعليًا في afraim72-cli (main.rs) — التسجيل يشير إليه هو،
; لا إلى سطح المكتب (كان يشير إلى stub لا يعرف --native-host أصلاً).
Root: "HKCU"; Subkey: "Software\Classes\afraim72\shell\open\command"; ValueType: string; ValueData: """{app}\afraim72-cli.exe"" --native-host ""%1"""; Flags: uninsdeletekey

[Icons]
; مجموعة البرامج في قائمة ابدأ + أيقونة سطح المكتب (task) + التشغيل التلقائي (task).
; WorkingDir={app} ضروري: afraim72.exe يقرأ بياناته من .afraim72-data نسبة لمجلد التشغيل،
; وafraim72-webui يقرأ مجلد web\ من CWD.
Name: "{group}\AFRAIM72 Download Manager"; Filename: "{app}\afraim72.exe"; WorkingDir: "{app}"
Name: "{group}\AFRAIM72 WebUI (واجهة المتصفح)"; Filename: "{app}\afraim72-webui.exe"; WorkingDir: "{app}"
Name: "{group}\AFRAIM72 CLI"; Filename: "{app}\afraim72-cli.exe"; WorkingDir: "{app}"
Name: "{commondesktop}\AFRAIM72 Download Manager"; Filename: "{app}\afraim72.exe"; WorkingDir: "{app}"; Tasks: desktopicon
Name: "{userstartup}\AFRAIM72 Download Manager"; Filename: "{app}\afraim72.exe"; WorkingDir: "{app}"; Tasks: autostart

[Run]
; الإطلاق بعد التثبيت (postinstall) — يشغّل السطح المشحون afraim72.exe (نافذة iced).
Filename: "{app}\afraim72-cli.exe"; Parameters: "install-native-host"; WorkingDir: "{app}"; Description: "register the browser native messaging host (afraim72.host)"; Flags: runhidden
Filename: "{app}\afraim72.exe"; WorkingDir: "{app}"; Description: "{cm:LaunchProgram,AFRAIM72 Download Manager}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; لا نحذف بيانات المستخدم إطلاقًا: التنزيلات/الإعدادات تعيش في {app}\.afraim72-data
; (أو AFRAIM72_DATA_DIR) وتبقى بعد إزالة التثبيت — القرار نفسه في عرف C# للمالك.
; لو قرر المالك عكس ذلك يُضاف سطر صريح هنا — لا حذف ضمني أبدًا.

[Code]
// ---------- فحص WebView2: بقي للتنبيه فقط، ولم يبقَ له مستهلك ----------
// كان afraim72-ui القديم (tao+wry) يحتاج WebView2. الشل الحالي يستضيف نافذة iced ولا
// يستعمل WebView2 إطلاقًا، ولا afraim72-webui ولا afraim72-cli. الفحص أدناه يقرأ مفاتيح
// EdgeUpdate المعروفة لمنتج WebView2 (الـGUID ثابت ومعلن من مايكروسوفت) وينبّه فقط:
//   HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}
//   HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}
//   HKCU\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}
// صدق الفحص: غياب WebView2 لا يمنع التثبيت ولا يوقفه، ولا سطح واحد من الأسطح الثلاثة
// يحتاجه. نعرض تحذيرًا معلوماتيًا فقط، ونقول ذلك صريحًا في نصه. هذا الفحص مكتوب نصيًا
// هنا ويُختبر فعليًا لأول مرة مع أول تنفيذ iscc على Windows (البوابة G4).
function IsWebView2RuntimeInstalled: Boolean;
begin
  Result :=
    RegKeyExists(HKEY_LOCAL_MACHINE, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}') or
    RegKeyExists(HKEY_LOCAL_MACHINE, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}') or
    RegKeyExists(HKEY_CURRENT_USER, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}');
end;

function InitializeSetup: Boolean;
var
  Msg: String;
begin
  Result := True;
  if not IsWebView2RuntimeInstalled then
  begin
    Msg :=
      'WebView2 Runtime was not detected on this machine.' + #13#10 + #13#10 +
      'Nothing this installer puts on your machine needs it:' + #13#10 +
      'afraim72.exe opens a native iced window, afraim72-webui.exe serves a local page,' + #13#10 +
      'and afraim72-cli.exe is headless. Setup continues normally.' + #13#10 + #13#10 +
      'فحص WebView2: لم يُكتشف رانتايم على الجهاز. لا شيء يُثبَّت هنا يحتاجه:' + #13#10 +
      'afraim72.exe يفتح نافذة iced أصلية، وafraim72-webui.exe يخدم صفحة محلية،' + #13#10 +
      'وafraim72-cli.exe بلا واجهة. التثبيت سيكمل عادي.';
    MsgBox(Msg, mbInformation, MB_OK);
  end;
end;
