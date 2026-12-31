; The installer, for Inno Setup 6.7. `tools/make-installer.py` runs it with these three:
;   /DVersion=0.3.0  /DFiles=the folder "Reshell" out of the ZIP file  /DOutput=where the installer goes
; What it does for the person is in `docs/INSTALL.md`, and why it is made this way in `docs/DECISIONS.md`.
;
; Invariants:
; - It installs for one person and never asks for administrator rights. Reshell saves changes to skins in its own folder.
; - It goes only into a folder that is new, empty or already Reshell's. There is no line here that deletes a folder or a pattern of
;   files: the uninstaller takes away what the installer put there, and a folder only when it made it and it is empty.
; - Everything that needs to know Reshell is done by reshell.exe itself: "--before-update" and "--remove", see
;   `crates/reshell/src/setup`. When one of them says no, nothing is replaced or removed.
; - It puts nothing into the registry but its own entry in "Installed apps". The start with Windows is a switch in Reshell.
; - No line of the code begins with "[" or "#": Inno Setup would take it for a new section or an order. `tools/test_release.py` looks.

#ifndef Version
  #error Use tools/make-installer.py
#endif
#ifndef Files
  #error Use tools/make-installer.py
#endif
#ifndef Output
  #error Use tools/make-installer.py
#endif

[Setup]
; Never change it: by this Windows knows that a newer version is the same program. winget names it as well.
AppId={{F50FFF71-8360-4A62-8C58-92D7ECCC8DF2}
AppName=Reshell
AppVersion={#Version}
AppVerName=Reshell {#Version}
AppPublisher=Jeremy8776
AppPublisherURL=https://github.com/Jeremy8776/reshell
AppSupportURL=https://github.com/Jeremy8776/reshell/issues
AppUpdatesURL=https://github.com/Jeremy8776/reshell/releases
UninstallDisplayName=Reshell
UninstallDisplayIcon={app}\reshell.exe
VersionInfoVersion={#Version}
VersionInfoProductName=Reshell
VersionInfoDescription=Installs Reshell
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Windows 11
MinVersion=10.0.22000
DefaultDirName={localappdata}\Programs\Reshell
; The code below says more about a folder than "it is there already".
DirExistsWarning=no
DisableProgramGroupPage=yes
AllowNetworkDrive=no
AllowUNCPath=no
; Two at the same time would get in each other's way.
SetupMutex=ReshellSetup
; Reshell ends by itself when the code below asks. Windows would only close its windows.
CloseApplications=no
AllowCancelDuringInstall=no
TimeStampsInUTC=yes
WizardStyle=modern dynamic
SetupIconFile=..\crates\reshell\icon\reshell.ico
Compression=lzma2/max
SolidCompression=yes
OutputDir={#Output}
OutputBaseFilename=reshell-{#Version}-setup

[Messages]
ConfirmUninstall=Remove %1 from this computer?%n%nIf it is running, it ends first and gives the Windows taskbar back.
UninstalledMost=%1 is removed.%n%nWhat is still in its folder is yours, such as skins that you have made or installed.

[Files]
; These two first: the code needs them before anything is installed.
Source: "{#Files}\reshell.exe"; DestDir: "{app}"; Flags: ignoreversion overwritereadonly
Source: "{#Files}\shipped.txt"; DestDir: "{app}"; Flags: ignoreversion overwritereadonly
Source: "{#Files}\*"; DestDir: "{app}"; Excludes: "\reshell.exe,\shipped.txt"; Flags: ignoreversion overwritereadonly recursesubdirs

[Icons]
Name: "{autoprograms}\Reshell"; Filename: "{app}\reshell.exe"; Comment: "A desktop that you can shape in any way"

[Run]
Filename: "{app}\reshell.exe"; Description: "Start Reshell"; Flags: postinstall nowait skipifsilent
; An update without windows, for example by winget: whoever had it running has it running again.
Filename: "{app}\reshell.exe"; Parameters: "--sign-in"; Flags: nowait skipifnotsilent; Check: WasRunning

[Code]
const
  // The window of a running Reshell, see crates/reshell/src/window.rs. Only one with the usual settings folder has this name.
  ITS_WINDOW = 'Reshell.Control';

var
  Ended, Installed, Everything: Boolean;
  // What the person had changed, and where it is now.
  Kept: String;

function WasRunning: Boolean;
begin
  Result := Ended;
end;

// Let a reshell.exe do something. Said is what it had to say, or what was wrong.
function Ask(const Exe, Params: String; var Said: String): Boolean;
var
  Code: Integer;
  Output: TExecOutput;
begin
  Said := '';
  try
    Result := ExecAndCaptureOutput(Exe, Params, '', SW_SHOWNORMAL, ewWaitUntilTerminated, Code, Output);
    if not Result then
      Said := SysErrorMessage(Code)
    else begin
      Result := Code = 0;
      if Result then
        Said := Trim(StringJoin(#13#10, Output.StdOut))
      else
        Said := Trim(StringJoin(#13#10, Output.StdErr));
    end;
  except
    Result := False;
    Said := GetExceptionMessage;
  end;
  if not Result and (Said = '') then
    Said := 'Reshell could not do its part.';
  Log(Params + ': ' + Said);
end;

// Whether A is B, or somewhere in it.
function IsIn(const A, B: String): Boolean;
begin
  Result := PathStartsWith(AddBackslash(A), AddBackslash(B), True);
end;

// Whether there is nothing in it but skins and themes, which stay behind when Reshell goes and the person keeps them.
function OnlySkins(const Dir: String): Boolean;
var
  Found: TFindRec;
begin
  Result := True;
  if FindFirst(AddBackslash(Dir) + '*', Found) then
    try
      repeat
        if (Found.Name <> '.') and (Found.Name <> '..') and (CompareText(Found.Name, 'skins') <> 0) and
           (CompareText(Found.Name, 'themes') <> 0) then
          Result := False;
      until not Result or not FindNext(Found);
    finally
      FindClose(Found);
    end;
end;

// Try it out, in the folder or in the nearest one above it that is there. It leaves nothing behind.
function MayWrite(const Dir: String): Boolean;
var
  Above, Name: String;
begin
  if DirExists(Dir) then begin
    Name := GenerateUniqueName(Dir, '.tmp');
    Result := SaveStringToFile(Name, 'x', False);
    if Result then
      DeleteFile(Name);
  end else begin
    Above := Dir;
    while (Above <> ExtractFileDir(Above)) and not DirExists(Above) do
      Above := ExtractFileDir(Above);
    Name := GenerateUniqueName(Above, '.tmp');
    Result := CreateDir(Name);
    if Result then
      RemoveDir(Name);
  end;
end;

// Whether somebody has put the ZIP file there. The installer goes on from that, and their own skins stay in place.
function ItIsHere(const Dir: String): Boolean;
begin
  Result := FileExists(AddBackslash(Dir) + 'reshell.exe') and FileExists(AddBackslash(Dir) + 'skins\starter\skin.toml');
end;

// Why Reshell cannot go into this folder. Nothing when it can.
function WhyNot(Dir: String): String;
var
  Own, Before: String;
begin
  Result := '';
  Dir := RemoveBackslashUnlessRoot(ExpandFileName(Dir));
  Own := GetEnv('RESHELL_HOME');
  if Own = '' then
    Own := ExpandConstant('{localappdata}\Reshell');
  Own := RemoveBackslashUnlessRoot(ExpandFileName(Own));
  Before := RemoveBackslashUnlessRoot(WizardForm.PrevAppDir);
  if IsIn(Dir, Own) or IsIn(Own, Dir) then
    Result := 'Reshell keeps your settings in ' + Own + '. The program needs another folder.'
  else if IsIn(Dir, ExpandConstant('{win}')) or IsIn(Dir, ExpandConstant('{commonpf64}')) or
          IsIn(Dir, ExpandConstant('{commonpf32}')) then
    Result := 'Reshell saves changes to skins in its own folder, and that is not possible in ' + Dir +
              '. Choose one in your user folder.'
  else if FileExists(Dir) then
    Result := Dir + ' is a file and not a folder.'
  else if (Before <> '') and not PathSame(Before, Dir) and FileExists(AddBackslash(Before) + 'reshell.exe') then
    Result := 'Reshell is already installed in ' + Before + '. Choose that folder, or remove it in the settings of Windows first.'
  else if DirExists(Dir) and not PathSame(Before, Dir) and not OnlySkins(Dir) and not ItIsHere(Dir) then
    Result := 'There is something else in ' + Dir + '. Choose a new folder, or an empty one, so that nothing gets mixed up.'
  else if not MayWrite(Dir) then
    Result := 'You may not write to ' + Dir + '. Choose a folder in your user folder.';
end;

function NextButtonClick(Page: Integer): Boolean;
var
  Problem: String;
begin
  Result := True;
  // Without windows PrepareToInstall says it, and that ends the installer with a number of its own.
  if (Page = wpSelectDir) and not WizardSilent then begin
    Problem := WhyNot(WizardDirValue);
    Result := Problem = '';
    if not Result then
      MsgBox(Problem, mbError, MB_OK);
  end;
end;

// The last thing before files are replaced. A text stops it, and is shown.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Dir: String;
begin
  Dir := RemoveBackslashUnlessRoot(ExpandConstant('{app}'));
  Result := WhyNot(Dir);
  if Result <> '' then
    Exit;
  Ended := Ended or (FindWindowByClassName(ITS_WINDOW) <> 0);
  // The new one does it, from a folder of its own: the old one may not know how.
  ExtractTemporaryFile('reshell.exe');
  ExtractTemporaryFile('shipped.txt');
  if Ask(ExpandConstant('{tmp}\reshell.exe'), '--before-update "' + Dir + '"', Kept) then
    Exit;
  Result := Kept;
  Kept := '';
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step = ssPostInstall then begin
    Installed := True;
    if (Kept <> '') and not WizardSilent then
      MsgBox(Kept, mbInformation, MB_OK);
  end;
end;

// It ended for an update that did not happen, so the old one goes on.
procedure DeinitializeSetup;
var
  Code: Integer;
  Exe: String;
begin
  if not Ended or Installed or (FindWindowByClassName(ITS_WINDOW) <> 0) then
    Exit;
  Exe := ExpandConstant('{app}\reshell.exe');
  if FileExists(Exe) then
    Exec(Exe, '--sign-in', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

function Given(const What: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), What) = 0 then
      Result := True;
end;

// Without windows they stay, unless "/EVERYTHING" is said.
procedure AskWhatGoes;
begin
  Everything := Given('/EVERYTHING');
  if UninstallSilent then
    Exit;
  case TaskDialogMsgBox('Keep your own skins and settings?',
    'They are the skins that you have made, changed or installed, and what you have set in Reshell. Kept, they are there again when ' +
    'you install Reshell again.', mbConfirmation, MB_YESNOCANCEL, [
    '&Keep them'#13#10'Only the program and its own skins go.',
    '&Move them to the Recycle Bin'#13#10'You can get them back from there until you empty it.'], 0) of
    IDYES: Everything := False;
    IDNO: Everything := True;
  else
    Abort;
  end;
end;

// Reshell gives back all that it has changed in Windows. Its files go only after that.
procedure LetItLeave;
var
  Exe, Params, Said: String;
begin
  Exe := ExpandConstant('{app}\reshell.exe');
  Params := '--remove';
  if Everything then
    Params := Params + ' --everything';
  while FileExists(Exe) and not Ask(Exe, Params, Said) do begin
    if UninstallSilent then
      Abort;
    case TaskDialogMsgBox('Reshell could not take everything back', Said, mbError, MB_ABORTRETRYIGNORE, [
      '&Try again', '&Remove it all the same', '&Stop'], 0) of
      IDRETRY: Log('Once more.');
      IDIGNORE: Exit;
    else
      Abort;
    end;
  end;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  // The first is right after the person has said yes, the second right before the files go. Abort works in both.
  if Step = usAppMutexCheck then
    AskWhatGoes
  else if Step = usUninstall then
    LetItLeave;
end;
