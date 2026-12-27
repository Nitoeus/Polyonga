; Built by scripts\package.ps1, which passes the version and the folder with the files.
#ifndef AppVersion
  #error Use scripts\package.ps1
#endif

[Setup]
AppId={{7E5C1B94-2D6A-4F83-9A17-C40B8E63D25F}
AppName=Polyonga
AppVersion={#AppVersion}
AppPublisher=Nitoeus
AppPublisherURL=https://github.com/Nitoeus/Polyonga
DefaultDirName={autopf}\Polyonga
; For the current user only, so no administrator rights are needed.
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
OutputDir=releases
OutputBaseFilename=Polyonga-{#AppVersion}-Setup
SetupIconFile=assets\logo\polyonga.ico
UninstallDisplayIcon={app}\polyonga.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
MinVersion=10.0.17763
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesAssociations=yes
; PrepareToInstall moves a running program out of the way instead.
CloseApplications=no

[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
turkish.StillRuns=Polyonga değiştirilemedi. Bütün pencerelerini kapatıp yeniden dene.
english.StillRuns=Polyonga could not be replaced. Close all of its windows and try again.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\Polyonga"; Filename: "{app}\polyonga.exe"
Name: "{autodesktop}\Polyonga"; Filename: "{app}\polyonga.exe"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Classes\.polyonga"; ValueType: string; ValueName: ""; ValueData: "Polyonga.Project"; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKA; Subkey: "Software\Classes\Polyonga.Project"; ValueType: string; ValueName: ""; ValueData: "Polyonga"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Polyonga.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\polyonga.exe,0"
Root: HKA; Subkey: "Software\Classes\Polyonga.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\polyonga.exe"" ""%1"""

[Run]
Filename: "{app}\polyonga.exe"; Description: "{cm:LaunchProgram,Polyonga}"; Flags: nowait postinstall skipifsilent
; An update from inside the program runs silently and opens it again.
Filename: "{app}\polyonga.exe"; Flags: nowait skipifnotsilent

[UninstallDelete]
Type: files; Name: "{app}\polyonga.*.old"

[Code]
var
  Moved: String;

{ Claude Code keeps the program running without a window. Windows does not replace a
  running program but lets it get another name, and the next start deletes that file. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Current, Old: String;
  I: Integer;
begin
  Result := '';
  Current := ExpandConstant('{app}\polyonga.exe');
  if not FileExists(Current) then
    exit;
  for I := 1 to 9 do
  begin
    Old := ExpandConstant('{app}\polyonga.') + IntToStr(I) + '.old';
    if (not FileExists(Old) or DeleteFile(Old)) and RenameFile(Current, Old) then
    begin
      Moved := Old;
      exit;
    end;
  end;
  Result := CustomMessage('StillRuns');
end;

{ Brings the program back when the installation did not finish. }
procedure DeinitializeSetup();
begin
  if (Moved <> '') and not FileExists(ExpandConstant('{app}\polyonga.exe')) then
    RenameFile(Moved, ExpandConstant('{app}\polyonga.exe'));
end;