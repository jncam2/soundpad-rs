; Inno Setup Script (Opcional si deseas compilar con Inno Setup 6)
[Setup]
AppName=SoundPad RS
AppVersion=0.0.4
DefaultDirName={autopf}\SoundPad RS
DefaultGroupName=SoundPad RS
OutputDir=..\dist
OutputBaseFilename=SoundPadRS-v0.0.4-InnoSetup
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64compatible

[Files]
Source: "..\target\release\soundpad-rs.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\SoundPad RS"; Filename: "{app}\soundpad-rs.exe"
Name: "{autodesktop}\SoundPad RS"; Filename: "{app}\soundpad-rs.exe"

[Run]
Filename: "{app}\soundpad-rs.exe"; Description: "Abrir SoundPad RS"; Flags: nowait postinstall skipifsilent
