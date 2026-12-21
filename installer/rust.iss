[Setup]
AppId={{C41D2A77-8E0B-4B8D-A7F4-52D1E9A6C3B8}
AppName=iPodConvert RS
AppVersion=0.9.0
AppVerName=iPodConvert RS 0.9.0 beta
AppPublisher=ftrsm.github.io
VersionInfoVersion=0.9.0
VersionInfoProductName=iPodConvert
VersionInfoProductVersion=0.9.0
DefaultDirName={autopf}\iPodConvert RS
DefaultGroupName=iPodConvert RS
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\release
OutputBaseFilename=iPodConvert-RS-Setup
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\ipodconvert.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "Desktop shortcut / Ikon di Desktop"

[Files]
Source: "..\rust\target\release\ipodconvert.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\vendor\ffmpeg\*"; DestDir: "{app}\ffmpeg"; Flags: ignoreversion

Source: "..\build\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion

[InstallDelete]
; FFmpeg hasil pembaruan lama dibuang supaya bawaan installer yang dipakai
Type: filesandordirs; Name: "{localappdata}\iPodConvert\ffmpeg"

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\iPodConvert"

[Icons]
Name: "{group}\iPodConvert RS"; Filename: "{app}\ipodconvert.exe"
Name: "{autodesktop}\iPodConvert RS"; Filename: "{app}\ipodconvert.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\ipodconvert.exe"; Description: "Open / Buka iPodConvert RS"; Flags: nowait postinstall skipifsilent
