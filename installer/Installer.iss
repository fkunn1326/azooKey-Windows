#include "CodeDependencies.iss"

#define MyAppName "Azookey"
#define MyAppVersion "0.1.0-alpha.11"
#define MyAppPublisher "fkunn1326"
#define MyAppURL "https://github.com/fkunn1326/azooKey-Windows/"

[Setup]
AppId={{80B746D4-D74D-4345-8F81-47E06BCAB515}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={commonpf}\{#MyAppName}
; Earlier versions installed into the user-writable %APPDATA%; never reuse that location.
UsePreviousAppDir=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
OutputDir=../build
OutputBaseFilename=azookey-setup
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin
UsedUserAreasWarning=no
CloseApplications=yes
CloseApplicationsFilter=launcher.exe,azookey-server.exe,ui.exe,azookey_settings.exe

[Languages]
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"

[Files]
; Task scheduler XML — extracted to temp dir only, not installed
Source: "./Azookey Startup.xml"; Flags: dontcopy noencryption
; Installed before ui.exe, which it signs; uninstall uses it to remove the certificate
Source: "./local-signing.ps1"; DestDir: "{app}\tools"; Flags: ignoreversion
; ui.exe requests UIAccess, which Windows grants only to signed executables in Program Files
Source: "../build/release/ui.exe"; DestDir: "{app}"; Flags: ignoreversion; AfterInstall: SignCandidateUi
; Register 64-bit IME DLL (also handles DllUnregisterServer on uninstall)
Source: "../build/release/azookey_windows.dll"; DestDir: "{app}"; DestName: "azookey-{#MyAppVersion}.dll"; Flags: ignoreversion regserver uninsrestartdelete 64bit
; Register 32-bit IME DLL
Source: "../build/release/x86/azookey_windows.dll"; DestDir: "{app}"; DestName: "azookey32-{#MyAppVersion}.dll"; Flags: ignoreversion regserver uninsrestartdelete 32bit
; Keep identical VC runtimes loaded by applications using the previous IME.
Source: "../build/release/concrt140.dll"; DestDir: "{app}"; Flags: replacesameversion
Source: "../build/release/msvcp140*.dll"; DestDir: "{app}"; Flags: replacesameversion
Source: "../build/release/vccorlib140.dll"; DestDir: "{app}"; Flags: replacesameversion
Source: "../build/release/vcruntime140*.dll"; DestDir: "{app}"; Flags: replacesameversion
; All other build artifacts (exes, dictionaries, etc.) — excludes the files already handled above
Source: "../build/release/*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs; Excludes: "azookey_windows.dll,x86\azookey_windows.dll,\ui.exe,\concrt140.dll,\msvcp140*.dll,\vccorlib140.dll,\vcruntime140*.dll"

[Icons]
Name: "{userprograms}\Azookey\Azookey 設定"; Filename: "{app}\azookey_settings.exe"

[Run]
; Grant AppContainer (sandbox) read/execute on the IME DLLs — required for TSF to load the DLL
Filename: "icacls"; \
  Parameters: """{app}\azookey-{#MyAppVersion}.dll"" /grant ""*S-1-15-2-1:(RX)"""; \
  Flags: runhidden runascurrentuser
Filename: "icacls"; \
  Parameters: """{app}\azookey32-{#MyAppVersion}.dll"" /grant ""*S-1-15-2-1:(RX)"""; \
  Flags: runhidden runascurrentuser
; Start the engine for the signed-in user without the installer's elevation
Filename: "{app}\launcher.exe"; WorkingDir: "{app}"; Flags: runasoriginaluser nowait

[UninstallRun]
; Remove the startup scheduled task
Filename: "schtasks"; \
  Parameters: "/Delete /TN ""Azookey Startup"" /F"; \
  Flags: runhidden runascurrentuser; \
  RunOnceId: "DeleteAzookeyTask"

[Code]
function InitializeSetup: Boolean;
begin
  Dependency_AddVC2015To2022x64;
  Dependency_AddVC2015To2022x86;
  Dependency_AddWebView2;
  Result := True;
end;

function UninstallNeedRestart(): Boolean;
begin
  Result := False;
end;

procedure KillProcesses();
var
  Dummy: Integer;
begin
  ShellExec('', 'taskkill', '/F /IM launcher.exe',       '', SW_HIDE, ewWaitUntilTerminated, Dummy);
  ShellExec('', 'taskkill', '/F /IM azookey-server.exe', '', SW_HIDE, ewWaitUntilTerminated, Dummy);
  ShellExec('', 'taskkill', '/F /IM ui.exe',             '', SW_HIDE, ewWaitUntilTerminated, Dummy);
  ShellExec('', 'taskkill', '/F /IM azookey_settings.exe', '', SW_HIDE, ewWaitUntilTerminated, Dummy);
end;

function PowerShellPath(): String;
begin
  Result := ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe');
end;

function LocalSigningParameters(Extra: String): String;
begin
  Result := '-NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' +
    ExpandConstant('{app}\tools\local-signing.ps1') + '" -InstallDir "' + ExpandConstant('{app}') + '"' + Extra;
end;

// Raising here aborts and rolls back the installation: without UIAccess ui.exe cannot start.
procedure SignCandidateUi();
var
  ResultCode: Integer;
begin
  if not Exec(PowerShellPath(), LocalSigningParameters(''), '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    RaiseException('候補ウィンドウの署名処理を起動できませんでした。');
  if ResultCode <> 0 then
    RaiseException('候補ウィンドウ(ui.exe)への署名に失敗しました。終了コード: ' + IntToStr(ResultCode));
end;

procedure UnregisterLegacyDlls(Directory, Pattern, RegSvr: String);
var
  FindRec: TFindRec;
  ResultCode: Integer;
begin
  if FindFirst(Directory + '\' + Pattern, FindRec) then
  try
    repeat
      // azookey-server.dll is the Swift engine, not a COM server.
      if CompareText(FindRec.Name, 'azookey-server.dll') <> 0 then
        Exec(RegSvr, '/u /s "' + Directory + '\' + FindRec.Name + '"', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    until not FindNext(FindRec);
  finally
    FindClose(FindRec);
  end;
end;

procedure DeleteLegacyResourceDirectories(Directory: String);
var
  FindRec: TFindRec;
begin
  if FindFirst(Directory + '\*.resources', FindRec) then
  try
    repeat
      if FindRec.Attributes and FILE_ATTRIBUTE_DIRECTORY <> 0 then
        DelTree(Directory + '\' + FindRec.Name, True, True, True);
    until not FindNext(FindRec);
  finally
    FindClose(FindRec);
  end;
end;

// Remove the program files of a version installed into %APPDATA%, keeping settings,
// dictionaries and learning data, which still live there.
procedure MigrateLegacyInstall();
var
  Legacy: String;
begin
  Legacy := ExpandConstant('{userappdata}\{#MyAppName}');
  if not FileExists(Legacy + '\launcher.exe') then
    Exit;
  UnregisterLegacyDlls(Legacy, 'azookey-*.dll', ExpandConstant('{sys}\regsvr32.exe'));
  UnregisterLegacyDlls(Legacy, 'azookey32-*.dll', ExpandConstant('{syswow64}\regsvr32.exe'));
  DelTree(Legacy + '\*.exe', False, True, False);
  DelTree(Legacy + '\*.dll', False, True, False);
  DelTree(Legacy + '\unins*.dat', False, True, False);
  DeleteFile(Legacy + '\zenz.gguf');
  DeleteFile(Legacy + '\manifest.json');
  DeleteFile(Legacy + '\launch.vbs');
  DelTree(Legacy + '\x86', True, True, True);
  DelTree(Legacy + '\llama_cpu', True, True, True);
  DelTree(Legacy + '\llama_cuda', True, True, True);
  DelTree(Legacy + '\llama_vulkan', True, True, True);
  DelTree(Legacy + '\Dictionary', True, True, True);
  DelTree(Legacy + '\EmojiDictionary', True, True, True);
  DelTree(Legacy + '\licenses', True, True, True);
  DeleteLegacyResourceDirectories(Legacy);
end;

procedure UpdateTaskXml();
var
  TaskXmlPath: string;
  TaskXmlContentAnsi: AnsiString;
  TaskXmlContent: String;
  Dummy: Integer;
begin
  ExtractTemporaryFile('Azookey Startup.xml');
  TaskXmlPath := ExpandConstant('{tmp}\Azookey Startup.xml');

  LoadStringFromFile(TaskXmlPath, TaskXmlContentAnsi);
  TaskXmlContent := String(TaskXmlContentAnsi);
  StringChange(TaskXmlContent, 'PATH_TO_LAUNCHER', ExpandConstant('{app}\launcher.exe'));
  StringChange(TaskXmlContent, 'PATH_TO_APP', ExpandConstant('{app}'));
  TaskXmlContentAnsi := AnsiString(TaskXmlContent);
  SaveStringToFile(TaskXmlPath, TaskXmlContentAnsi, False);

  ShellExec('', 'schtasks', '/Create /F /TN "Azookey Startup" /XML "' + TaskXmlPath + '"', '', SW_HIDE, ewWaitUntilTerminated, Dummy);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
  begin
    KillProcesses();
    MigrateLegacyInstall();
  end;
  if CurStep = ssPostInstall then
    UpdateTaskXml();
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpFinished then
  begin
    WizardForm.RunList.Visible := False;
    WizardForm.FinishedLabel.Caption := 'Azookeyのインストールが完了しました。' + #13#10 + #13#10 +
      '更新前のIMEが起動中のアプリやタスクバーに残ることがあります。作業を保存してWindowsからサインアウトし、再度サインインしてください。';
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    KillProcesses();
    Exec(PowerShellPath(), LocalSigningParameters(' -Remove'), '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  end;
end;
