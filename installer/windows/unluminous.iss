; The Windows installer for Unluminous.
;
; Built by `installer\windows\build.ps1`, which passes the version and the folder holding the built
; binary in as /D defines, so nothing here has to be edited when the version in Cargo.toml changes.
; `tasks/unluminous-installer-tdd.md` records why this is Inno Setup and not WiX, NSIS or a program of our
; own, and why the defaults below are the defaults.
;
; The short version of the defaults: a plain double click installs into %LOCALAPPDATA%\Programs\Unluminous
; with no elevation prompt at all, and the dialog offers all users for anybody who wants Program
; Files. It ends by running `unluminous-cli setup`, which connects the coding agents on the machine
; to Unluminous (`task-2278`). Unluminous offers itself for text and Markdown files without taking the default association for
; any of them. Uninstalling removes everything it wrote and leaves %APPDATA%\Unluminous — the settings,
; the pane sizes, the recent projects and any installed plugins — alone.

#define AppName        "Unluminous"
#define AppPublisher   "Jason McAffee"
; The address in Add or Remove Programs, which is a link a person actually follows. It was the
; private repository until task-1993, which answers 404 to everybody who is not its owner.
#define AppUrl         "https://unluminous.com"
#define ExeName        "unluminous.exe"
; The command line, installed beside the editor. `unluminous-cli` looks for `unluminous` next to itself, so
; being in the same folder is what makes `unluminous-cli launch` work with nothing configured, and the
; PATH task below puts both of them on the path together.
#define CliName        "unluminous-cli.exe"
#define ProgId         "Unluminous.Document"
; `task-3331`. The Tasks board's scheduled task and firewall rule, by the names `services::board_service` gives
; them (`TASK_NAME` and `RULE_NAME`). Change both places together.
#define BoardTask      "\Unluminous\Tasks board"
#define BoardRule      "Unluminous Tasks board (phones)"

; Both of these are passed in by build.ps1. The fallbacks are here so that the script can be compiled
; by hand, from this folder, after a `cargo build --release`.
#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef BinaryDir
  #define BinaryDir "..\..\target\release"
#endif
; `task-2306`. The speech model and ONNX Runtime the microphone in the Agent-Chat prompt uses, which ship
; with Unluminous so nothing is downloaded for speech to text. build.ps1 fills this folder with
; `cargo run -p unluminous-voice --example voice -- package` and passes it in.
#ifndef VoiceDir
  #define VoiceDir "..\..\target\voice-package\windows"
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

[Setup]
; The key every upgrade hangs off. It must never change: the same GUID is what makes the next version
; replace this one rather than sit beside it in Add or Remove Programs.
;
; It changed exactly once, in task-1800, when the product was renamed. Keeping the GUID the old name
; shipped under would have made Inno treat this as an upgrade of that product and install into the
; folder its install recorded, under the old name -- the one folder name the rename existed to be rid
; of. That product was uninstalled by its own uninstaller instead, which is what takes its Add or
; Remove Programs row, its PATH entry, its App Paths key, its three context-menu verbs and its ten
; OpenWithProgids values with it.
AppId={{64635361-18F5-4632-B119-16D487214CA1}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppUrl}
AppSupportURL={#AppUrl}
AppUpdatesURL={#AppUrl}
VersionInfoVersion={#AppVersion}
VersionInfoProductName={#AppName}

DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableDirPage=no
AllowNoIcons=yes
LicenseFile=license.txt

; Per user by default, and no elevation prompt for it. `dialog` puts the choice on the first page, so
; anybody who wants it in Program Files for everybody can have that instead, and `commandline` lets
; build.ps1 -AllUsers ask for the same thing without a person clicking.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=commandline dialog

; Unluminous is built for x64 and needs Windows 10 or later.
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0

; The uninstaller is signed too, when build.ps1 was given a certificate.
;
; Inno builds `unins000.exe` while it compiles, so it is the one file in the install that this script
; cannot sign afterwards -- it does not exist until the setup runs. `SignTool` names a command Inno
; runs on it, `build.ps1` passes that command in as `/Sunluminous=...`, and `SignedUninstaller` is
; what asks for it to be used. Without the define nothing here changes, which is what an unsigned
; build has always done. `task-1804` §6.
#ifdef SignCommand
SignTool=unluminous
SignedUninstaller=yes
#endif

; Upgrading while Unluminous is open asks to close it through the Restart Manager, rather than failing on
; a locked file half way through.
CloseApplications=yes
RestartApplications=no
SetupMutex={#AppName}Setup

OutputDir={#OutputDir}
OutputBaseFilename=UnluminousSetup-{#AppVersion}-x64
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\icon\unluminous.ico
UninstallDisplayIcon={app}\{#ExeName}
UninstallDisplayName={#AppName}

; Both of these tell Explorer to reread what setup changed rather than wait for the next sign in.
ChangesEnvironment=yes
ChangesAssociations=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "addtopath"; Description: "Add Unluminous to the PATH, so that ""unluminous"" opens a folder and ""unluminous-cli"" drives it from a terminal"; GroupDescription: "Other:"
Name: "contextfile"; Description: "Add ""Open with Unluminous"" to the right click menu of a file"; GroupDescription: "Other:"
Name: "contextfolder"; Description: "Add ""Open with Unluminous"" to the right click menu of a folder"; GroupDescription: "Other:"
Name: "associate"; Description: "Offer Unluminous in ""Open with"" for every file"; GroupDescription: "Other:"
; `task-2278`. Runs `unluminous-cli setup`, which connects every coding agent it finds (Claude Code, Codex,
; OpenCode, Pi) to Unluminous's MCP server and leaves alone an entry that already points at another
; Unluminous. On by default, so a silent install with no /TASKS does it too. An upgrade from a version
; without this task selects it, because Inno selects a task it has no record of by its default.
Name: "connectagents"; Description: "Connect the coding agents on this machine (Claude Code, Codex, OpenCode, Pi) to Unluminous"; GroupDescription: "Other:"
; `task-2290`. Runs `unluminous.exe --setup-voice`, which checks microphone access for speech to text: when a
; Windows privacy switch refuses it, a message box says which one and offers to open its page. The speech
; model itself is installed in [Files] since `task-2306`, so nothing is downloaded. On by default. It never
; fails the install. The name stays `voice`, because `OfferedTasks` and `setup` read it.
Name: "voice"; Description: "Set up speech to text: check microphone access"; GroupDescription: "Other:"

[Files]
Source: "{#BinaryDir}\{#ExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BinaryDir}\{#CliName}"; DestDir: "{app}"; Flags: ignoreversion
; `task-2306`. `unluminous_voice::install::packaged_beside` looks for exactly these two places.
Source: "{#VoiceDir}\models\moonshine-base\*"; DestDir: "{app}\voice\models\moonshine-base"; Flags: ignoreversion
Source: "{#VoiceDir}\runtime\onnxruntime.dll"; DestDir: "{app}\voice\runtime"; Flags: ignoreversion
; `task-2514`. Microsoft's own pseudoconsole, which passes the kitty and sixel picture sequences that the one built
; into Windows removes. `termoil-pty` loads conpty.dll from the folder unluminous.exe is in.
Source: "{#ConptyDir}\conpty.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ConptyDir}\OpenConsole.exe"; DestDir: "{app}"; Flags: ignoreversion
; `task-3331`. The Tasks board, which the "Phone and tablet" steps of Set Up Unluminous register as a scheduled
; task running `unluminous.exe --board-service`, which starts these two from this folder. build.ps1 passes
; BoardDir when it built them from agent-tasks-service; without it the installer has no board.
#ifdef BoardDir
Source: "{#BoardDir}\tasks-api.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BoardDir}\pty-daemon.exe"; DestDir: "{app}"; Flags: ignoreversion
#endif

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#ExeName}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#ExeName}"; Tasks: desktopicon

[Registry]
; ---------------------------------------------------------------------------------------------
; Where Windows looks the program up by name, which is what makes Win+R "unluminous" work whether or not
; the PATH task was taken.
; ---------------------------------------------------------------------------------------------
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#ExeName}"; ValueType: string; ValueName: ""; ValueData: "{app}\{#ExeName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#ExeName}"; ValueType: string; ValueName: "Path"; ValueData: "{app}"

; ---------------------------------------------------------------------------------------------
; `task-2301`. The tasks this installer offered. Inno records the tasks that were ticked; this records the
; tasks that were offered, so the window's Set Up Unluminous dialog can tell a task somebody unticked (which
; it does not offer again) from a task added after their first install (which it does offer). Keep it in step
; with [Tasks].
; ---------------------------------------------------------------------------------------------
Root: HKA; Subkey: "Software\{#AppName}"; ValueType: string; ValueName: "OfferedTasks"; ValueData: "desktopicon,addtopath,contextfile,contextfolder,associate,connectagents,voice"; Flags: uninsdeletekey

; ---------------------------------------------------------------------------------------------
; "Open with Unluminous" on a file, on a folder, and on the empty space inside a folder. %1 is what was
; clicked; %V is the folder being looked at when the click was on its background.
; ---------------------------------------------------------------------------------------------
Root: HKA; Subkey: "Software\Classes\*\shell\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "Open with {#AppName}"; Flags: uninsdeletekey; Tasks: contextfile
Root: HKA; Subkey: "Software\Classes\*\shell\{#AppName}"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#ExeName}"",0"; Tasks: contextfile
Root: HKA; Subkey: "Software\Classes\*\shell\{#AppName}\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#ExeName}"" ""%1"""; Tasks: contextfile

Root: HKA; Subkey: "Software\Classes\Directory\shell\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "Open with {#AppName}"; Flags: uninsdeletekey; Tasks: contextfolder
Root: HKA; Subkey: "Software\Classes\Directory\shell\{#AppName}"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#ExeName}"",0"; Tasks: contextfolder
Root: HKA; Subkey: "Software\Classes\Directory\shell\{#AppName}\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#ExeName}"" ""%1"""; Tasks: contextfolder
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "Open with {#AppName}"; Flags: uninsdeletekey; Tasks: contextfolder
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\{#AppName}"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#ExeName}"",0"; Tasks: contextfolder
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\{#AppName}\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#ExeName}"" ""%V"""; Tasks: contextfolder

; ---------------------------------------------------------------------------------------------
; The file kinds. Unluminous registers itself as an application that *can* open these and appears in Open
; with; it does not take the default association for any of them. A text editor that silently becomes
; the owner of .json is a text editor people uninstall.
; ---------------------------------------------------------------------------------------------
Root: HKA; Subkey: "Software\Classes\{#ProgId}"; ValueType: string; ValueName: ""; ValueData: "{#AppName} Document"; Flags: uninsdeletekey; Tasks: associate
Root: HKA; Subkey: "Software\Classes\{#ProgId}\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\{#ExeName}"",0"; Tasks: associate
Root: HKA; Subkey: "Software\Classes\{#ProgId}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#ExeName}"" ""%1"""; Tasks: associate

Root: HKA; Subkey: "Software\Classes\Applications\{#ExeName}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#AppName}"; Flags: uninsdeletekey; Tasks: associate
Root: HKA; Subkey: "Software\Classes\Applications\{#ExeName}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#ExeName}"" ""%1"""; Tasks: associate


; `task-2270`: every file, so Unluminous is in the Open with list of nearly any file. A file Unluminous cannot
; show opens a tab saying so. The SupportedTypes list that stood here limited "Choose another app" to the ten
; extensions below, so it is gone; an upgrade's uninstall entry for it is the key's own uninsdeletekey.
Root: HKA; Subkey: "Software\Classes\*\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.md\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.markdown\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.txt\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.rs\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.js\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.ts\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.json\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.toml\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.yml\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.yaml\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associate

[Run]
; `task-2278`. Hidden, waited for, and run as the person who started setup rather than elevated, because
; the files it edits are that person's. `--no-path` because the `addtopath` task above decides the PATH.
; `--installer` writes what it did to %APPDATA%\Unluminous\setup.log, since a hidden program's output
; goes nowhere. It never fails the install: a step that did not work is in the log, and setup's exit
; code is not checked.
Filename: "{app}\{#CliName}"; Parameters: "setup --installer --no-path --no-voice"; StatusMsg: "Connecting the coding agents on this machine to Unluminous..."; Flags: runhidden waituntilterminated runasoriginaluser; Tasks: connectagents
; `task-2290`. Waited for, as the person who started setup, because the microphone switches are theirs.
Filename: "{app}\{#ExeName}"; Parameters: "--setup-voice"; StatusMsg: "Checking the microphone..."; Flags: waituntilterminated runasoriginaluser; Tasks: voice
Filename: "{app}\{#ExeName}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; `task-2290`. The voice folder in this person's local application data: `listening.pid`, `setup.log`, and a
; speech model an Unluminous from before `task-2306` downloaded there. Only that folder: settings are in the
; roaming folder and are left.
Type: filesandordirs; Name: "{localappdata}\Unluminous\voice"
; `task-2295`. Copies of `unluminous-cli` that setup moved aside because an agent's server was running them.
Type: files; Name: "{app}\{#CliName}.*.old"
; `task-3331`. And of the Tasks board's two programs.
Type: files; Name: "{app}\tasks-api.exe.*.old"
Type: files; Name: "{app}\pty-daemon.exe.*.old"

[UninstallRun]
; Take Unluminous out of every agent `setup` connected, so no agent is left starting a program that is
; not there. Only an entry that starts this install's `unluminous-cli` is taken out. It runs before the
; files go, because it is that program that does it.
Filename: "{app}\{#CliName}"; Parameters: "setup --remove --no-path"; Flags: runhidden waituntilterminated; RunOnceId: "RemoveAgentEntries"
; `task-3331`. Stop the Tasks board's scheduled task, which ends `tasks-api.exe` and `pty-daemon.exe` with it,
; and take the task out, so nothing starts a program that is not there at the next sign in. The board's data in
; %LOCALAPPDATA%\Unluminous\board, its accounts and tickets, is left, as the settings are.
Filename: "{sys}\schtasks.exe"; Parameters: "/End /TN ""{#BoardTask}"""; Flags: runhidden waituntilterminated; RunOnceId: "EndBoardTask"
Filename: "{sys}\schtasks.exe"; Parameters: "/Delete /TN ""{#BoardTask}"" /F"; Flags: runhidden waituntilterminated; RunOnceId: "DeleteBoardTask"
; The firewall rule needs an administrator to take out, which only an install for all users has.
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""{#BoardRule}"""; Flags: runhidden waituntilterminated; RunOnceId: "DeleteBoardRule"; Check: IsAdminInstallMode

[Code]
{ The PATH entry.

  It is done here rather than in [Registry] for two reasons. The environment lives under a different
  key for a per user install than for a per machine one, so one [Registry] line cannot serve both.
  And taking an entry back out of a semicolon separated list on uninstall is not something a registry
  line can express at all: it has to be read, split and written back without our part.

  Reading and writing it back is only safe because RegQueryStringValue hands back what is stored
  rather than what it expands to. A PATH commonly holds %USERPROFILE% or a version variable, and a
  read that expanded them would freeze today's values into somebody's environment for good. }

const
  UserEnvironmentKey = 'Environment';
  MachineEnvironmentKey = 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment';

{ Which hive and key the PATH being changed lives in, which depends on whether this is a per machine
  install or a per user one. }
function EnvironmentRoot(): Integer;
begin
  if IsAdminInstallMode() then
    Result := HKEY_LOCAL_MACHINE
  else
    Result := HKEY_CURRENT_USER;
end;

function EnvironmentKey(): String;
begin
  if IsAdminInstallMode() then
    Result := MachineEnvironmentKey
  else
    Result := UserEnvironmentKey;
end;

{ Whether Path already has Entry in it, compared without regard to case or to a trailing slash. The
  semicolons on both sides are what stop "C:\Unluminous" matching inside "C:\Unluminous Extras". }
function PathHasEntry(const Path, Entry: String): Boolean;
begin
  Result := Pos(';' + Uppercase(Entry) + ';', ';' + Uppercase(Path) + ';') > 0;
end;

// Put the install folder on the PATH, once.
procedure AddApplicationToPath();
var
  Existing: String;
  Entry: String;
begin
  Entry := ExpandConstant('{app}');
  if not RegQueryStringValue(EnvironmentRoot(), EnvironmentKey(), 'Path', Existing) then
    Existing := '';
  if PathHasEntry(Existing, Entry) then
    exit;
  if (Existing <> '') and (Existing[Length(Existing)] <> ';') then
    Existing := Existing + ';';
  RegWriteExpandStringValue(EnvironmentRoot(), EnvironmentKey(), 'Path', Existing + Entry);
end;

{ Take the install folder back off the PATH.
  Every other entry is put back exactly as it was, in the order it was in, including an empty one.
  An empty entry is somebody's PATH having a doubled semicolon in it, which is theirs and not ours to
  tidy up: an uninstaller that quietly rewrites the rest of the PATH while removing its own entry is
  an uninstaller that broke something a fortnight later for a reason nobody can find. }
procedure RemoveApplicationFromPath();
var
  Existing: String;
  Rebuilt: String;
  Part: String;
  Entry: String;
  Cut: Integer;
  First: Boolean;
begin
  Entry := Uppercase(ExpandConstant('{app}'));
  if not RegQueryStringValue(EnvironmentRoot(), EnvironmentKey(), 'Path', Existing) then
    exit;

  Rebuilt := '';
  First := True;
  { A semicolon on the end so that the last entry is read by the same step as the others. The empty
    string it leaves behind is what ends the loop, and is not itself an entry. }
  Existing := Existing + ';';
  repeat
    Cut := Pos(';', Existing);
    Part := Copy(Existing, 1, Cut - 1);
    Existing := Copy(Existing, Cut + 1, Length(Existing));
    if Uppercase(Part) <> Entry then
    begin
      if not First then
        Rebuilt := Rebuilt + ';';
      Rebuilt := Rebuilt + Part;
      First := False;
    end;
  until Existing = '';

  RegWriteExpandStringValue(EnvironmentRoot(), EnvironmentKey(), 'Path', Rebuilt);
end;

{ The command line program, moved out of the way when something is running it.

  `task-2295`. Every coding agent connected to Unluminous runs `unluminous-cli mcp serve`, and the code
  index runs `unluminous-cli search serve`, from the install folder. Those are programs with no window,
  so the Restart Manager cannot close them, and a silent setup answers its "unable to close all
  applications" box with Abort: exit code 5, measured with one `mcp serve` running. That stopped a
  release and would stop an update for anybody with an agent connected.

  Windows lets a running program's file be renamed, though not replaced or deleted. So a copy that will
  not delete is renamed to `unluminous-cli.exe.<time>.old`, the new one is written in its place, and the
  servers keep running the old copy until their agent restarts them. A renamed copy that is no longer
  running is deleted the next time setup runs. }
procedure DeleteOldCommandLines(const Folder: String);
var
  Found: TFindRec;
begin
  // Every program moved aside: the command line, and since `task-3331` the Tasks board's two programs.
  if FindFirst(Folder + '\*.exe.*.old', Found) then
  try
    repeat
      DeleteFile(Folder + '\' + Found.Name);
    until not FindNext(Found);
  finally
    FindClose(Found);
  end;
end;

procedure MoveAsideIfRunning(const Path: String);
var
  Aside: String;
begin
  if FileExists(Path) and not DeleteFile(Path) then
  begin
    Aside := Path + '.' + GetDateTimeString('yyyymmddhhnnss', #0, #0) + '.old';
    if RenameFile(Path, Aside) then
      Log('Moved the running ' + Path + ' to ' + Aside)
    else
      Log('Could not move ' + Path + ' out of the way; the Restart Manager will be asked to close it');
  end;
end;

{ The Tasks board's scheduled task, stopped for the length of an upgrade.

  `task-3331`. The task runs `unluminous.exe --board-service`, which has no window, so the Restart Manager
  cannot close it and the new `unluminous.exe` could not be written over it. Ending the task ends the launcher,
  and its job object ends `tasks-api.exe` and `pty-daemon.exe` with it. A computer with no such task answers
  an error that does not matter. The task is started again once the new files are in, so the board runs the new
  version without waiting for the next sign in. }
var
  BoardTaskWasEnded: Boolean;

procedure EndTheBoardTask();
var
  Code: Integer;
begin
  BoardTaskWasEnded := Exec(ExpandConstant('{sys}\schtasks.exe'), '/End /TN "{#BoardTask}"', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
  if BoardTaskWasEnded then
  begin
    Log('Ended the Tasks board scheduled task for the upgrade');
    // The launcher's job object ends the board's programs as the launcher ends; give them a moment to go.
    Sleep(1500);
  end;
end;

procedure StartTheBoardTaskAgain();
var
  Code: Integer;
begin
  if BoardTaskWasEnded then
    Exec(ExpandConstant('{sys}\schtasks.exe'), '/Run /TN "{#BoardTask}"', '', SW_HIDE, ewNoWait, Code);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Folder: String;
begin
  Result := '';
  Folder := ExpandConstant('{app}');
  DeleteOldCommandLines(Folder);
  MoveAsideIfRunning(Folder + '\{#CliName}');
  EndTheBoardTask();
  // Anything still holding the board's programs, such as one started by hand, keeps running its old copy.
  MoveAsideIfRunning(Folder + '\tasks-api.exe');
  MoveAsideIfRunning(Folder + '\pty-daemon.exe');
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
    AddApplicationToPath();
  if CurStep = ssPostInstall then
    StartTheBoardTaskAgain();
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  // Before the files go, because the install folder still has to resolve. The settings, the pane
  // sizes, the recent projects and any installed plugins live in %APPDATA%\Unluminous and are
  // deliberately left alone: uninstalling to install a newer version must not throw them away.
  if CurUninstallStep = usUninstall then
    RemoveApplicationFromPath();
end;
