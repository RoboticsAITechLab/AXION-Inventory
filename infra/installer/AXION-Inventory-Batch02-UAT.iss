; AXION Inventory — Batch 02 UAT (Debug, Self-Contained) Installer Script
; Branch: feat/batch02-warehouse-operations @ 8ddb0e1
; NOTE: Distinct AppId, install folder, and shortcut names so it NEVER overwrites production!

#define MyAppName "AXION Inventory Batch02 UAT"
#define MyAppVersion "1.0.2-uat"
#define MyAppPublisher "KINETICLAB SOLUTIONS"
#define MyAppExeName "Axion.Desktop.exe"

[Setup]
AppId={{9E7C8D51-5B03-4F3B-AC1D-AXIONB02UAT1}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\KINETICLAB\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=..\..\releases\batch02-uat
OutputBaseFilename=AXION-Inventory-Batch02-Setup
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
Source: "..\..\releases\batch02-uat\publish\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
