; DeskPilot — Inno Setup script (stage 6).
; Build (Inno Setup 6 must be installed separately):
;   "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" tools\scripts\DeskPilot.iss
; The script expects the output of:
;   dotnet publish src\DeskPilot.App\DeskPilot.App.csproj -c Release -r win-x64 ^
;       --self-contained true /p:PublishSingleFile=true /p:EnableCompressionInSingleFile=true

#define MyAppName "DeskPilot"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "NLP-Core-Team"
#define MyAppURL "https://github.com/nlp-core-team/deskpilot"
#define MyAppExeName "DeskPilot.exe"
#define PublishDir "..\..\src\DeskPilot.App\bin\Release\net8.0-windows\win-x64\publish"

[Setup]
; A fixed GUID so upgrades replace the previous installation.
AppId={{8F2C4B10-9D3E-4A77-9C1B-5E6D2A0F7B44}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
; No admin rights are required: everything goes into the user profile.
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\{#MyAppName}
DisableProgramGroupPage=yes
OutputDir=..\..\artifacts
OutputBaseFilename=DeskPilot-{#MyAppVersion}-win-x64-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#MyAppExeName}
; The application never needs elevation and never touches the system.
AlwaysRestart=no

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Создать ярлык на рабочем столе"; GroupDescription: "Дополнительно:"
Name: "portableflag"; Description: "Portable-режим: данные в папке data рядом с программой"; GroupDescription: "Режим хранения данных:"

[Files]
; The published folder holds the single-file executable plus the native WPF/SQLite DLLs.
Source: "{#PublishDir}\DeskPilot.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PublishDir}\*.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
; portable.flag is created by the task below, not shipped inside the files section.

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Запустить {#MyAppName}"; Flags: nowait postinstall skipifsilent

[Code]
// Creates or removes portable.flag depending on the selected task.
procedure CurStepChanged(CurStep: TSetupStep);
var
  FlagPath: string;
begin
  if CurStep = ssPostInstall then
  begin
    FlagPath := ExpandConstant('{app}\portable.flag');
    if WizardIsTaskSelected('portableflag') then
    begin
      if not FileExists(FlagPath) then
        SaveStringToFile(FlagPath, '', False);
    end
    else if FileExists(FlagPath) then
      DeleteFile(FlagPath);
  end;
end;
