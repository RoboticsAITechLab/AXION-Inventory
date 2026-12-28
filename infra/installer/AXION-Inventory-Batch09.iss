; AXION Inventory — v1.0.9.0 Complete Release Installer (Batches 01-09 + Digital Signature + HSN/SAC, DB v16)
; Branch: feat/batch09-post-merge-gap-closure @ 67b8c6e

#define MyAppName "AXION Inventory"
#define MyAppVersion "1.0.9.0"
#define MyAppPublisher "KINETICLAB SOLUTIONS"
#define MyAppExeName "Axion.Desktop.exe"

[Setup]
AppId={{E4F5A6B7-C8D9-4012-9345-AXIONB09REL}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\KINETICLAB\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=..\..\releases\batch09-release
OutputBaseFilename=AXION-Inventory-v1.0.9.0-Setup
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
UninstallDisplayName={#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\releases\batch09-release\publish\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
