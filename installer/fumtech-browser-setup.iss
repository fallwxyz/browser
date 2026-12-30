; Inno Setup script for FUMTECH Browser
; Compile with: iscc fumtech-browser-setup.iss

#define MyAppName "FUMTECH Browser"
#define MyAppVersion "0.2.0"
#define MyAppPublisher "FUMTECH"
#define MyAppURL "https://fumtech.id"
#define MyAppExeName "fumtech-browser.exe"

[Setup]
AppID={{1A2B3C4D-5E6F-7890-ABCD-EF1234567890}}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={commonpf}\FUMTECH Browser
DefaultGroupName=FUMTECH Browser
AllowNoIcons=yes
LicenseFile=
OutputDir=output
OutputBaseFilename=FUMTECH-Browser-Setup
SetupIconFile=..\assets\icon.ico
Compression=lzma
SolidCompression=yes
PrivilegesRequired=admin

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\fumtech-browser.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "MicrosoftEdgeWebview2Setup.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{tmp}\MicrosoftEdgeWebview2Setup.exe"; Parameters: "/silent /norestart"; Check: Not WebView2Installed; StatusMsg: "Memasang WebView2 Runtime..."; Flags: runhidden
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[Code]
function WebView2Installed: Boolean;
var
  Key64, Key32: String;
begin
  Key64 := 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  Key32 := 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  Result := RegKeyExists(HKEY_LOCAL_MACHINE, Key64) or RegKeyExists(HKEY_LOCAL_MACHINE, Key32);
end;
