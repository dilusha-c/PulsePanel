[Setup]
AppId={{A5B43143-7DE0-4975-89CA-540ED6319A52}
AppName=PulsePanel
AppVersion=0.1.0
AppPublisher=PulsePanel
DefaultDirName={autopf}\PulsePanel
DefaultGroupName=PulsePanel
OutputDir=..\dist
OutputBaseFilename=PulsePanel-Setup
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\pulse-panel.exe
CloseApplications=yes
RestartApplications=no

[Tasks]
Name: "startup"; Description: "Start PulsePanel in the tray when I sign in"; Flags: checkedonce
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "payload\*"; DestDir: "{app}"; Excludes: "*.pdb"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "startup.ps1"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\src\gpu-device.ps1"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\PulsePanel"; Filename: "{app}\pulse-panel.exe"
Name: "{autodesktop}\PulsePanel"; Filename: "{app}\pulse-panel.exe"; Tasks: desktopicon
Name: "{group}\Uninstall PulsePanel"; Filename: "{uninstallexe}"

[Run]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\startup.ps1"""; Flags: runhidden waituntilterminated; Tasks: startup
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\startup.ps1"" -Remove"; Flags: runhidden waituntilterminated; Check: NoStartup
Filename: "{app}\pulse-panel.exe"; Description: "Launch PulsePanel"; Flags: postinstall nowait skipifsilent

[UninstallRun]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\startup.ps1"" -Stop"; Flags: runhidden waituntilterminated; RunOnceId: "StopPulsePanel"
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\startup.ps1"" -Remove"; Flags: runhidden waituntilterminated; RunOnceId: "RemovePulsePanelStartup"

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var Code: Integer;
begin
  Result := '';
  if FileExists(ExpandConstant('{app}\startup.ps1')) then
    if not Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'), '-NoProfile -ExecutionPolicy Bypass -File "' + ExpandConstant('{app}\startup.ps1') + '" -Stop', '', SW_HIDE, ewWaitUntilTerminated, Code) then
      Result := 'Close PulsePanel before updating.';
end;
function NoStartup: Boolean;
begin
  Result := not WizardIsTaskSelected('startup');
end;
