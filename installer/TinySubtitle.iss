#define AppName "TinySubtitle Native"
#define AppVersion "3.2.1"
[Setup]
AppId={{F1CD230D-DF79-45D7-A149-79BC691B6641}
AppName={#AppName}
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\TinySubtitleNative
DefaultGroupName={#AppName}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\TinySubtitle.exe
SetupIconFile=app.ico
OutputDir=..\dist
OutputBaseFilename=TinySubtitle-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
[Files]
Source: "..\target\release\tinysubtitle.exe"; DestDir: "{app}"; DestName: "TinySubtitle.exe"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\LICENSE-TinyASR.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\LICENSE-TinyTranslate.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\LICENSE-SherpaONNX.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\LICENSE-ONNXRuntime.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\ThirdPartyNotices-ONNXRuntime.txt"; DestDir: "{app}"; Flags: ignoreversion
[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: checkedonce
[Icons]
Name: "{group}\TinySubtitle"; Filename: "{app}\TinySubtitle.exe"
Name: "{autodesktop}\TinySubtitle Native"; Filename: "{app}\TinySubtitle.exe"; Tasks: desktopicon
[Run]
Filename: "{app}\TinySubtitle.exe"; Description: "Launch TinySubtitle"; Flags: nowait postinstall skipifsilent
