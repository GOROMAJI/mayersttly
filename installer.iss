#ifndef AppVersion
  #define AppVersion "0.22.1"
#endif
#ifndef ProductVersion
  #define ProductVersion "0.22.1"
#endif

[Setup]
AppId={{8BDA9DA3-6457-4F86-9BF2-6FF39A596D63}
AppName=MayerSttly
AppVersion={#AppVersion}
AppVerName=MayerSttly {#AppVersion}
VersionInfoVersion={#ProductVersion}.0
AppPublisher=MayerSttly
DefaultDirName={localappdata}\Programs\MayerSttly
DefaultGroupName=MayerSttly
DisableProgramGroupPage=auto
DisableReadyMemo=no
OutputDir=dist
OutputBaseFilename=MayerSttly-{#AppVersion}-setup
SetupIconFile=assets\mayersttly.ico
UninstallDisplayIcon={app}\runtime\velocity_cef.exe
Compression=lzma2/ultra64
SolidCompression=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
WizardStyle=modern
InfoBeforeFile=NOTICE-RU.txt
MinVersion=10.0
SetupLogging=yes
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create desktop shortcut"; GroupDescription: "Additional icons:"; Flags: unchecked

[Files]
Source: "dist\staging\*"; DestDir: "{app}\runtime"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{group}\MayerSttly"; Filename: "{app}\runtime\velocity_cef.exe"; Parameters: "--velocity-profile=""{localappdata}\MayerSttly\User Data"""; WorkingDir: "{app}\runtime"
Name: "{group}\Uninstall MayerSttly"; Filename: "{uninstallexe}"
Name: "{autodesktop}\MayerSttly"; Filename: "{app}\runtime\velocity_cef.exe"; Parameters: "--velocity-profile=""{localappdata}\MayerSttly\User Data"""; WorkingDir: "{app}\runtime"; Tasks: desktopicon

[Run]
Filename: "{app}\runtime\velocity_cef.exe"; Parameters: "--velocity-profile=""{localappdata}\MayerSttly\User Data"""; WorkingDir: "{app}\runtime"; Description: "Launch MayerSttly"; Flags: nowait postinstall skipifsilent

; No UninstallDelete. Only installed files are managed.
[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if FileExists(ExpandConstant('{app}\profile-path.txt')) then
    Result := 'Legacy installation detected. Back up the profile and uninstall the legacy program without deleting user data first.';
  if DirExists(ExpandConstant('{app}\runtime\user-data')) or
     DirExists(ExpandConstant('{app}\runtime\Default')) then
    Result := 'The runtime contains user data. Select a clean installation directory.';
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
  Params: String;
begin
  if CurStep = ssPostInstall then
  begin
    Params := '"' + ExpandConstant('{app}\runtime') +
      '" /grant *S-1-15-2-1:(OI)(CI)(RX) *S-1-15-2-2:(OI)(CI)(RX) /T /Q /L';
    if not Exec(ExpandConstant('{sys}\icacls.exe'), Params, '', SW_HIDE, ewWaitUntilTerminated, Code) then
      RaiseException('Could not start icacls for the CEF runtime.');
    if Code <> 0 then
      RaiseException('CEF runtime permissions failed. Check the installation log before launching.');
  end;
end;
