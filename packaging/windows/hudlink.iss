; HUDLink Windows installer (Inno Setup 6).
; Built by .github/workflows/release.yml:
;   iscc /DAppVersion=0.1.0 /DSrcDir=<staged files> /DOutDir=<dir> packaging\windows\hudlink.iss
; SrcDir holds hudlink.exe, hudctl.exe, PresentMon.exe, PawnIO_setup.exe, pawnio\*.bin,
; README.txt, LICENSE.txt and THIRD-PARTY.txt.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SrcDir
  #error Pass /DSrcDir=<folder with the staged release files>
#endif
#ifndef OutDir
  #define OutDir "."
#endif

[Setup]
; Never change AppId: it is how upgrades find the existing install.
AppId={{6B38C8CF-087B-4731-9F52-783CDBDECC97}
AppName=HUDLink
AppVersion={#AppVersion}
AppVerName=HUDLink {#AppVersion}
AppPublisher=HUDLink
AppPublisherURL=https://github.com/cliffkoome/hudlink
AppSupportURL=https://github.com/cliffkoome/hudlink/issues
AppUpdatesURL=https://github.com/cliffkoome/hudlink/releases
DefaultDirName={autopf}\HUDLink
DefaultGroupName=HUDLink
DisableProgramGroupPage=yes
; Admin: installs to Program Files, installs the PawnIO driver, registers the elevated logon task.
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
SetupIconFile=..\icons\hudlink.ico
UninstallDisplayIcon={app}\hudlink.exe
UninstallDisplayName=HUDLink
LicenseFile={#SrcDir}\LICENSE.txt
OutputDir={#OutDir}
OutputBaseFilename=hudlink-{#AppVersion}-windows-x86_64-setup
Compression=lzma2/max
SolidCompression=yes
; Close a running HUDLink (and its PresentMon child) before replacing files on upgrade.
CloseApplications=force
RestartApplications=no
VersionInfoVersion={#AppVersion}
VersionInfoProductName=HUDLink

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "Start HUDLink when I sign in (no UAC prompt)"; GroupDescription: "Startup:"

[Files]
Source: "{#SrcDir}\hudlink.exe";       DestDir: "{app}"; Flags: ignoreversion
Source: "{#SrcDir}\hudctl.exe";        DestDir: "{app}"; Flags: ignoreversion
Source: "{#SrcDir}\PresentMon.exe";    DestDir: "{app}"; Flags: ignoreversion
Source: "{#SrcDir}\pawnio\*.bin";      DestDir: "{app}\pawnio"; Flags: ignoreversion
Source: "{#SrcDir}\PawnIO_setup.exe";  DestDir: "{app}"; Flags: ignoreversion
Source: "{#SrcDir}\README.txt";        DestDir: "{app}"; Flags: ignoreversion isreadme
Source: "{#SrcDir}\LICENSE.txt";       DestDir: "{app}"; Flags: ignoreversion
Source: "{#SrcDir}\THIRD-PARTY.txt";   DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\HUDLink"; Filename: "{app}\hudlink.exe"
Name: "{autoprograms}\HUDLink README"; Filename: "{app}\README.txt"
Name: "{autodesktop}\HUDLink";  Filename: "{app}\hudlink.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\hudlink.exe"; Description: "{cm:LaunchProgram,HUDLink}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\schtasks.exe"; Parameters: "/Delete /F /TN ""HUDLink"""; Flags: runhidden; RunOnceId: "DelTask"
; Stop HUDLink and the PresentMon it started (only processes running from this install folder).
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -NonInteractive -Command ""Get-Process hudlink,PresentMon -ErrorAction SilentlyContinue | Where-Object {{ $_.Path -like '{app}\*' } | Stop-Process -Force"""; Flags: runhidden; RunOnceId: "StopApp"

; PawnIO is shared with FanControl / LibreHardwareMonitor, so the uninstaller leaves it in place
; (remove it from Settings > Apps if nothing else uses it). The user's settings in
; %APPDATA%\hudlink are kept too, as uninstallers conventionally do.

[Code]
var
  PawnIONeedsRestart: Boolean;

function RunHidden(const Exe, Params: String): Integer;
begin
  if not Exec(Exe, Params, '', SW_HIDE, ewWaitUntilTerminated, Result) then
    Result := -1;
end;

function Quoted(const S: String): String;
begin
  Result := '''' + S + '''';
end;

{ Elevated logon task for the installing user. A Startup-folder shortcut would show a UAC prompt
  at every sign-in. Registered through PowerShell because schtasks.exe can't turn off the
  defaults that suit a long-running app badly: a 72 h time limit and "don't start on battery". }
procedure RegisterStartupTask;
var
  Script, User: String;
begin
  User := GetEnv('USERDOMAIN') + '\' + GetUserNameString;
  Script := ExpandConstant('{tmp}\hudlink-task.ps1');
  SaveStringToFile(Script,
    '$a = New-ScheduledTaskAction -Execute ' + Quoted(ExpandConstant('{app}\hudlink.exe')) + #13#10 +
    '$t = New-ScheduledTaskTrigger -AtLogOn -User ' + Quoted(User) + #13#10 +
    '$p = New-ScheduledTaskPrincipal -UserId ' + Quoted(User) + ' -LogonType Interactive -RunLevel Highest' + #13#10 +
    '$s = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit 0' + #13#10 +
    'Register-ScheduledTask -TaskName HUDLink -Action $a -Trigger $t -Principal $p -Settings $s -Force' + #13#10,
    False);
  if RunHidden(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
               '-NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' + Script + '"') <> 0 then
    Log('Registering the HUDLink startup task failed');
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if CurStep = ssPostInstall then
  begin
    WizardForm.StatusLabel.Caption := 'Installing the PawnIO sensor driver...';
    { 0 = installed, 3010 = installed but needs a reboot. Runs again on upgrade so the driver stays current. }
    Code := RunHidden(ExpandConstant('{app}\PawnIO_setup.exe'), '-install -silent');
    if Code = 3010 then
      PawnIONeedsRestart := True
    else if Code <> 0 then
      Log(Format('PawnIO installer exited with %d; CPU temp/power will be unavailable', [Code]));

    WizardForm.StatusLabel.Caption := 'Configuring startup...';
    if WizardIsTaskSelected('autostart') then
      RegisterStartupTask
    else
      RunHidden(ExpandConstant('{sys}\schtasks.exe'), '/Delete /F /TN "HUDLink"');
  end;
end;

function NeedRestart(): Boolean;
begin
  Result := PawnIONeedsRestart;
end;
