#ifndef PublishDir
  #define PublishDir "..\portable"
#endif

[Setup]
AppId={{C3DD3636-2126-49B6-AE3E-3B2508DD723A}
AppName=CacheCare
AppVersion={#GetStringFileInfo(PublishDir + "\CacheCare.exe", "ProductVersion")}
AppPublisher=Sann Lynn Htun
AppPublisherURL=https://github.com/sannlynnhtun-coding/codex-cache-cleaner
DefaultDirName={localappdata}\Programs\CacheCare
PrivilegesRequired=lowest
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0.19045
OutputDir=..\portable
OutputBaseFilename=CacheCare-Setup-x64
SetupIconFile=..\CodexCacheCare\Assets\CacheCare.ico
UninstallDisplayIcon={app}\CacheCare.exe
Compression=lzma2/fast
SolidCompression=yes
WizardStyle=modern
DisableProgramGroupPage=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#PublishDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs; Excludes: "CacheCare-Setup-x64.exe"

[Icons]
Name: "{autoprograms}\CacheCare"; Filename: "{app}\CacheCare.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\CacheCare"; Filename: "{app}\CacheCare.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\CacheCare.exe"; Description: "Launch CacheCare"; Flags: nowait postinstall skipifsilent
