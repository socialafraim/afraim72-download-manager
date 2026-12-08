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
  #define AppVersion "2.18.1"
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
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "autostart"; Description: "تشغيل AFRAIM72 تلقائيًا عند بدء Windows (للمستخدم الحالي)"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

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
Filename: "{app}\afraim72-cli.exe"; Parameters: "install-native-host"; Flags: runhidden; StatusMsg: "تسجيل جسر المتصفح..."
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
