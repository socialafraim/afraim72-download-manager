; ==========================================================================================================
; AFRAIM72-Setup.iss — the official installer for AFRAIM72 Download Manager (Inno Setup 6.x)
;
; Compiled in CI on windows-latest (see .github/workflows/windows-build.yml) and locally with:
;   iscc /DAppVersion=<version> AFRAIM72-Setup.iss
;
; Layout expected in bin\ (staged by CI from target\release + ..\web + ..\extension):
;   afraim72.exe         the desktop shell — shipped only when the real tao/wry body exists (gate G3)
;   afraim72-webui.exe   the browser-UI surface (always shipped)
;   afraim72-cli.exe     the console surface
;   web\                 the approved UI kit (index.html + bridge-real.js + assets)
;   extension\2.6.0\     the browser extension package (chrome\ + firefox\), shipped so the
;                        app's "copy extension" action finds it at <exe dir>\extension\2.6.0
;   README-first.txt     first-run note
;
; Per-user install: no UAC prompt, and {app} stays writable. The data folder is NOT the
; working directory: afraim72_core::paths resolves it to %LOCALAPPDATA%\Afraim72, or to
; {app}\.afraim72-data when a `portable` marker sits next to the exe, or to AFRAIM72_DATA_DIR
; when that variable is set.
; ==========================================================================================================

#ifndef AppVersion
  #define AppVersion "2.19.0"
#endif

#define AppName "AFRAIM72 Download Manager"
#define AppPublisher "Eng. Afraim Malak"
#define AppURL "https://github.com/socialafraim/afraim72-download-manager"

#if FileExists("bin\afraim72.exe")
  #define MainExe "afraim72.exe"
  #define HasDesktop
#else
  #define MainExe "afraim72-webui.exe"
#endif

[Setup]
AppId={{7A5F2C10-9B34-4E6A-8C1D-2F4E6B8A9C30}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
VersionInfoVersion={#AppVersion}
DefaultDirName={autopf}\AFRAIM72
DefaultGroupName={#AppName}
UninstallDisplayName={#AppName} {#AppVersion}
UninstallDisplayIcon={app}\afraim72-webui.exe
SetupIconFile=assets\afraim72.ico
LicenseFile=license\LICENSE
WizardStyle=modern
WizardResizable=yes
WizardImageFile=assets\sidebar.png
WizardSmallImageFile=assets\sidebar-small.png
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
PrivilegesRequired=lowest
ArchitecturesInstallIn64BitMode=x64compatible
ArchitecturesAllowed=x64compatible
MinVersion=10.0
OutputDir=Output
OutputBaseFilename=AFRAIM72-Setup-{#AppVersion}-win64

[Languages]
; Only languages the product offers in languages.json are declared here, and only those Inno
; ships a message file for. Inno's official set covers nine of the fourteen; Arabic, Chinese
; (Simplified), Hindi and Swedish have no official .isl, so their wizard text stays English until
; a .isl is added here, which is a visible gap rather than a silent one.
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
; translated; the wizard's layout direction is NOT claimed to be right-to-left, because 6.7.3's
; [LangOptions] exposes no such switch. The built wizard decides that, and the screenshot decides it.
Name: "arabic"; MessagesFile: "lang\ar.isl"

[CustomMessages]
; The installer's own strings, in one table instead of inline literals, so a translator edits one
; place and no wizard shows a sentence in the wrong language.
english.A72Autostart=Start AFRAIM72 automatically when Windows starts (current user)
german.A72Autostart=AFRAIM72 beim Start von Windows automatisch ausführen (aktueller Benutzer)
french.A72Autostart=Démarrer AFRAIM72 automatiquement au démarrage de Windows (utilisateur actuel)
spanish.A72Autostart=Iniciar AFRAIM72 automáticamente al arrancar Windows (usuario actual)
italian.A72Autostart=Avvia AFRAIM72 automaticamente all'avvio di Windows (utente corrente)
dutch.A72Autostart=AFRAIM72 automatisch starten bij het opstarten van Windows (huidige gebruiker)
polish.A72Autostart=Uruchamiaj AFRAIM72 automatycznie przy starcie Windows (bieżący użytkownik)
czech.A72Autostart=Spouštět AFRAIM72 automaticky při startu Windows (aktuální uživatel)
russian.A72Autostart=Запускать AFRAIM72 автоматически при запуске Windows (текущий пользователь)
turkish.A72Autostart=AFRAIM72'yi Windows başladığında otomatik çalıştır (geçerli kullanıcı)
arabic.A72Autostart=تشغيل AFRAIM72 تلقائيًا عند بدء Windows (المستخدم الحالي)
english.A72NativeHost=Register the browser native messaging host
english.A72NativeHostStatus=Registering the browser native messaging host
german.A72NativeHostStatus=Nativen Messaging-Host des Browsers registrieren
french.A72NativeHostStatus=Enregistrement de l'hôte de messagerie native du navigateur
spanish.A72NativeHostStatus=Registrando el host de mensajería nativa del navegador
italian.A72NativeHostStatus=Registrazione dell'host di messaggistica nativo del browser
dutch.A72NativeHostStatus=De native messaging-host van de browser registreren
polish.A72NativeHostStatus=Rejestrowanie natywnego hosta komunikatów przeglądarki
czech.A72NativeHostStatus=Registrace nativního hostitele zpráv prohlížeče
russian.A72NativeHostStatus=Регистрация собственного хоста обмена сообщениями браузера
turkish.A72NativeHostStatus=Tarayıcının yerel mesajlaşma ana bilgisayarı kaydediliyor
arabic.A72NativeHostStatus=جارٍ تسجيل مضيف المراسلة الأصلي للمتصفح
german.A72NativeHost=Nativen Messaging-Host des Browsers registrieren
french.A72NativeHost=Enregistrer l'hôte de messagerie native du navigateur
spanish.A72NativeHost=Registrar el host de mensajería nativa del navegador
italian.A72NativeHost=Registra l'host di messaggistica nativo del browser
dutch.A72NativeHost=De native messaging-host van de browser registreren
polish.A72NativeHost=Zarejestruj natywny host komunikatów przeglądarki
czech.A72NativeHost=Zaregistrovat nativního hostitele zpráv prohlížeče
russian.A72NativeHost=Зарегистрировать собственный хост обмена сообщениями браузера
turkish.A72NativeHost=Tarayıcının yerel mesajlaşma ana bilgisayarını kaydet
arabic.A72NativeHost=تسجيل مضيف المراسلة الأصلي للمتصفح

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "autostart"; Description: "{cm:A72Autostart}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "bin\afraim72-webui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "bin\afraim72-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
#ifdef HasDesktop
Source: "bin\afraim72.exe"; DestDir: "{app}"; Flags: ignoreversion
#endif
Source: "bin\web\*"; DestDir: "{app}\web"; Flags: ignoreversion recursesubdirs createallsubdirs
; The 2.6.0 extension package travels with the app: browser_integration.rs looks for it at
; <exe dir>\extension\2.6.0, and until v2.18.1 the installer shipped no extension files at
; all, so "copy extension" failed on every installed copy.
Source: "bin\extension\2.6.0\*"; DestDir: "{app}\extension\2.6.0"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "bin\README-first.txt"; DestDir: "{app}"; Flags: ignoreversion isreadme
Source: "license\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Registry]
; afraim72:// protocol handler (owner decision 2026-12-08: the installer must register it).
Root: HKCU; Subkey: "Software\Classes\afraim72"; ValueType: string; ValueName: ""; ValueData: "URL:AFRAIM72 Protocol"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\afraim72"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\afraim72\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MainExe},0"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\afraim72\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MainExe}"" ""%1"""; Flags: uninsdeletekey

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#MainExe}"; WorkingDir: "{app}"
Name: "{group}\AFRAIM72 (browser UI)"; Filename: "{app}\afraim72-webui.exe"; WorkingDir: "{app}"; Parameters: "--tray"
Name: "{group}\AFRAIM72 CLI"; Filename: "{app}\afraim72-cli.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#MainExe}"; WorkingDir: "{app}"; Tasks: desktopicon
Name: "{userstartup}\{#AppName}"; Filename: "{app}\{#MainExe}"; WorkingDir: "{app}"; Tasks: autostart

[Run]
; Native-messaging manifests for Chrome/Edge/Brave/Chromium/Firefox (afraim72.host) - the
; CLI owns that logic (R5 item 39), so the installer calls it instead of duplicating it.
Filename: "{app}\afraim72-cli.exe"; Parameters: "install-native-host"; Flags: runhidden; StatusMsg: "{cm:A72NativeHostStatus}"
Filename: "{app}\{#MainExe}"; WorkingDir: "{app}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; User data is never deleted: downloads, settings and logs live in
; %LOCALAPPDATA%\Afraim72 (afraim72_core::paths), or in AFRAIM72_DATA_DIR when set, or in
; {app}\.afraim72-data for a portable copy (a `portable` marker next to the exe).
; Removing them stays the user's decision.

[Code]
function IsWebView2RuntimeInstalled: Boolean;
begin
  Result :=
    RegKeyExists(HKEY_LOCAL_MACHINE, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}') or
    RegKeyExists(HKEY_LOCAL_MACHINE, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}') or
    RegKeyExists(HKEY_CURRENT_USER, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}');
end;

function InitializeSetup: Boolean;
begin
  Result := True;
#ifdef HasDesktop
  if not IsWebView2RuntimeInstalled then
    MsgBox(
      'The desktop shell needs the Microsoft WebView2 Runtime, which was not detected.' + #13#10 +
      'The browser UI and the CLI work without it.' + #13#10 + #13#10 +
      'Install it later from https://go.microsoft.com/fwlink/p/?LinkId=2124703',
      mbInformation, MB_OK);
#endif
end;
