; AXION Inventory — Batch 07 Complete UAT Installer (Batches 01-07 + Gap Closures, DB v15)
; Branch: feat/batch07-gap-closure-e2e @ 9964531

#define MyAppName "AXION Inventory Batch07 UAT"
#define MyAppVersion "1.0.7.0-uat"
#define MyAppPublisher "KINETICLAB SOLUTIONS"
#define MyAppExeName "Axion.Desktop.exe"

[Setup]
AppId={{D3E4F5A6-B7C8-4901-8234-AXIONB07UAT}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\KINETICLAB\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=..\..\releases\batch07-uat
OutputBaseFilename=AXION-Inventory-Batch07-Setup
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
Source: "..\..\releases\batch07-uat\publish\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
