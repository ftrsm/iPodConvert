[Setup]
AppId={{C41D2A77-8E0B-4B8D-A7F4-52D1E9A6C3B8}
AppName=iPodConvert
AppVersion=0.10.1
AppVerName=iPodConvert 0.10.1 beta
AppPublisher=ftrsm.github.io
VersionInfoVersion=0.10.1
VersionInfoProductName=iPodConvert
VersionInfoProductVersion=0.10.1
DefaultDirName={autopf}\iPodConvert
DefaultGroupName=iPodConvert
UsePreviousAppDir=no
UsePreviousGroup=no
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\release
OutputBaseFilename=iPodConvert-Setup-0.10.1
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
; ikon dengan nama lama "RS" dibuang saat memperbarui
Type: files; Name: "{autodesktop}\iPodConvert RS.lnk"
Type: filesandordirs; Name: "{autoprograms}\iPodConvert RS"
Type: filesandordirs; Name: "{autopf}\iPodConvert RS"
; FFmpeg hasil pembaruan lama dibuang supaya bawaan installer yang dipakai
Type: filesandordirs; Name: "{localappdata}\iPodConvert\ffmpeg"

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\iPodConvert"

[Icons]
Name: "{group}\iPodConvert"; Filename: "{app}\ipodconvert.exe"
Name: "{autodesktop}\iPodConvert"; Filename: "{app}\ipodconvert.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\ipodconvert.exe"; Description: "Open / Buka iPodConvert"; Flags: nowait postinstall skipifsilent
