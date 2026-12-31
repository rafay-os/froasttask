[Setup]
AppName=FrostTask
AppVersion=0.1.0
DefaultDirName={localappdata}\Programs\FrostTask
DisableProgramGroupPage=yes
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=output
OutputBaseFilename=FrostTask-setup
Compression=lzma2
SolidCompression=yes
UninstallDisplayIcon={app}\frosttask.exe

[Files]
Source: "target\release\frosttask.exe"; DestDir: "{app}"; Flags: ignoreversion

[Tasks]
Name: startup; Description: "Start FrostTask when Windows starts"

[Icons]
Name: "{userprograms}\FrostTask"; Filename: "{app}\frosttask.exe"
Name: "{userstartup}\FrostTask"; Filename: "{app}\frosttask.exe"; Parameters: "--hidden"; Tasks: startup

[Run]
Filename: "{app}\frosttask.exe"; Description: "Run FrostTask now"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/f /im frosttask.exe"; Flags: runhidden; RunOnceId: "StopFrostTask"

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/f /im frosttask.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;
