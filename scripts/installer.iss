#ifndef PublishDir
  #define PublishDir "..\portable"
#endif

[Setup]
AppId={{C3DD3636-2126-49B6-AE3E-3B2508DD723A}
AppName=CacheCare
AppVersion={#GetStringFileInfo(PublishDir + "\CacheCare.exe", "ProductVersion")}
AppPublisher=Sann Lynn Htun
AppPublisherURL=https://github.com/phonewinttun-dev/cache-cleaner
DefaultDirName={localappdata}\Programs\CacheCare
PrivilegesRequired=lowest
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0.19045
OutputDir=..\portable
OutputBaseFilename=CacheCare-Setup-x64
SetupIconFile=..\CodexCacheCare\Assets\CacheCare.ico
UninstallDisplayIcon={app}\CacheCare.exe
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
DisableProgramGroupPage=yes

[InstallDelete]
; Clean up obsolete v1.3.0 .NET / Windows App SDK runtime files on in-place upgrade
Type: files; Name: "{app}\*.dll"
Type: files; Name: "{app}\*.pri"
Type: files; Name: "{app}\*.winmd"
Type: files; Name: "{app}\*.mui"
Type: files; Name: "{app}\*.deps.json"
Type: files; Name: "{app}\*.runtimeconfig.json"
Type: files; Name: "{app}\*.xbf"
Type: files; Name: "{app}\*.pdb"
Type: filesandordirs; Name: "{app}\en-us"
Type: filesandordirs; Name: "{app}\runtimes"
Type: filesandordirs; Name: "{app}\Assets"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#PublishDir}\CacheCare.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\CacheCare"; Filename: "{app}\CacheCare.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\CacheCare"; Filename: "{app}\CacheCare.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\CacheCare.exe"; Description: "Launch CacheCare"; Flags: nowait postinstall skipifsilent
