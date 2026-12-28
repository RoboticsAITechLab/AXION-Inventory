; AXION Inventory — Batch 03.1 Enterprise Sales UAT Installer
; Branch: feat/batch03-1-enterprise-sales @ 52c4049

#define MyAppName "AXION Inventory Batch03.1 UAT"
#define MyAppVersion "1.0.3.1-uat"
#define MyAppPublisher "KINETICLAB SOLUTIONS"
#define MyAppExeName "Axion.Desktop.exe"

[Setup]
AppId={{C2D3E4F5-A6B7-4890-9123-AXIONB031UAT}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\KINETICLAB\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=..\..\releases\batch03-1-uat
OutputBaseFilename=AXION-Inventory-Batch03-1-Setup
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
Source: "..\..\releases\batch03-1-uat\publish\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
