; AbleCraft's Windows installer (Inno Setup 6), made by tools/package-windows.sh when Inno Setup's
; ISCC is there (GitHub's Windows runners have it):
;   ISCC /DAppVersion=1.0.0 /DAppExe=path\to\ablecraft.exe /DOutDir=dist tools\ablecraft-setup.iss
; It finds an AbleCraft it installed before, asks before updating, downgrading or installing the
; same version again, installs where the last one went (remembered in HKCU\Software\AbleCraft),
; closes a running AbleCraft first, keeps the settings and library, takes the old copy away when
; the folder is changed (#1187), and its uninstaller asks for a running AbleCraft to be closed
; (#1188) and removes the settings only when asked (#342).

#ifndef AppVersion
  #error AppVersion is needed: ISCC /DAppVersion=x.y.z
#endif
#ifndef NumVersion
  #define NumVersion AppVersion
#endif
#ifndef AppExe
  #define AppExe "..\target\release\ablecraft.exe"
#endif
#ifndef AppCli
  #define AppCli "..\target\release\ablecraft-cli.exe"
#endif
#ifndef OutDir
  #define OutDir "..\dist"
#endif

[Setup]
; (one id for every version: a new one finds and replaces the old)
AppId={{6B2F8E4C-5A1D-4C3B-9E7F-2D8A41C0B7A1}
AppName=AbleCraft
AppVersion={#AppVersion}
AppVerName=AbleCraft {#AppVersion}
AppPublisher=AbleCraft
VersionInfoVersion={#NumVersion}
; (for this user by default, no administrator needed; the dialog offers all users)
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
; (an update keeps the mode of the install it updates - for all users, or for this user - so it
; finds that install's folder instead of making a second copy - #559)
UsePreviousPrivileges=yes
DefaultDirName={autopf}\AbleCraft
; (the folder page is always shown: the place the last install went is offered, and can be
; changed - #342)
UsePreviousAppDir=yes
DisableDirPage=no
DefaultGroupName=AbleCraft
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\ablecraft.exe
OutputDir={#OutDir}
OutputBaseFilename=AbleCraft-{#AppVersion}-windows-x64-setup
SetupIconFile=..\assets\icon\ablecraft.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; (a running AbleCraft is closed first, through the Restart Manager)
CloseApplications=yes
RestartApplications=no
ChangesAssociations=yes

[Tasks]
Name: "desktopicon"; Description: "A shortcut on the desktop"; GroupDescription: "Shortcuts:"; Flags: unchecked
Name: "assoc"; Description: "Open .ablecraft Sets with AbleCraft"; GroupDescription: "Files:"

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; DestName: "ablecraft.exe"; Flags: ignoreversion
; (the console program for the command-line modes: the shells wait for it - #839)
Source: "{#AppCli}"; DestDir: "{app}"; DestName: "ablecraft-cli.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\AbleCraft"; Filename: "{app}\ablecraft.exe"
Name: "{autodesktop}\AbleCraft"; Filename: "{app}\ablecraft.exe"; Check: WantsShortcut

[Registry]
; where it went and which version, for the next update and for AbleCraft itself
; (under the install's own mode - HKLM for all users, HKCU for this user - so two installs
; never share one key, and uninstalling one leaves the other's - #559)
Root: HKA; Subkey: "Software\AbleCraft"; ValueType: string; ValueName: "InstallDir"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\AbleCraft"; ValueType: string; ValueName: "Version"; ValueData: "{#AppVersion}"
; the .ablecraft file type (`OpensSets`: when its task is ticked, or it opens the copy that goes;
; unticked in an update of the same folder, `TakeUnticked` takes it away)
Root: HKA; Subkey: "Software\Classes\.ablecraft"; ValueType: string; ValueName: ""; ValueData: "AbleCraft.Set"; Flags: uninsdeletevalue; Check: OpensSets
Root: HKA; Subkey: "Software\Classes\AbleCraft.Set"; ValueType: string; ValueName: ""; ValueData: "AbleCraft Set"; Flags: uninsdeletekey; Check: OpensSets
Root: HKA; Subkey: "Software\Classes\AbleCraft.Set\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\ablecraft.exe,0"; Check: OpensSets
Root: HKA; Subkey: "Software\Classes\AbleCraft.Set\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\ablecraft.exe"" ""%1"""; Check: OpensSets

[Run]
Filename: "{app}\ablecraft.exe"; Description: "Start AbleCraft"; Flags: nowait postinstall skipifsilent

[Code]
const
  // (made by every running ablecraft.exe: `RUNNING_MUTEXES` in src/main.rs)
  RunningMutexes = 'AbleCraft-running,Global\AbleCraft-running';
  // (Inno Setup's own record of the install, by AppId: its uninstaller and the tasks ticked)
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{6B2F8E4C-5A1D-4C3B-9E7F-2D8A41C0B7A1}_is1';

var
  // where the install being updated is, and its uninstaller, as they were before this setup
  OldDir, OldUninstaller: String;
  // whether .ablecraft files, and the desktop shortcut, opened that install when this setup began,
  // and whether the shortcut's box was ticked in the setup that made the install
  SetsOpenOld, ShortcutOpensOld, ShortcutWasTicked: Boolean;

// The registry this setup's mode writes to: all users' (HKLM) or this user's (HKCU).
function ModeRoot(): Integer;
begin
  if IsAdminInstallMode() then Result := HKLM else Result := HKCU;
end;

// Looks up what opens the install in `OldDir` (before anything is changed): the .ablecraft file
// type in this setup's mode, and the desktop shortcut.
procedure FindWhatOpensOld();
var
  Old, Command, Link: String;
  Shell: Variant;
begin
  if OldDir = '' then
    Exit;
  Old := AddBackslash(OldDir) + 'ablecraft.exe';
  if RegQueryStringValue(ModeRoot(), 'Software\Classes\AbleCraft.Set\shell\open\command', '', Command) then
    SetsOpenOld := Pos(Lowercase(Old), Lowercase(Command)) > 0;
  Link := ExpandConstant('{autodesktop}\AbleCraft.lnk');
  if FileExists(Link) then
  try
    Shell := CreateOleObject('WScript.Shell');
    ShortcutOpensOld := CompareText(Shell.CreateShortcut(Link).TargetPath, Old) = 0;
  except
    // (a shortcut that can't be read is left as it is)
  end;
end;

// The installed version (from the last install in this setup's mode), or '' when there is none.
// Only the mode's own key: the all-users install's (HKLM) when installing for all users, this
// user's (HKCU) otherwise - where [Registry] writes it (HKA). Read both, a per-user setup spoke of
// updating the all-users copy and then installed a second one beside it (#931).
function InstalledVersion(): String;
begin
  if not RegQueryStringValue(ModeRoot(), 'Software\AbleCraft', 'Version', Result) then
    Result := '';
end;

// Whether two paths lead to one folder, also through a link: a file put in one shows in the
// other (one that can't be put there counts as the same: nothing is taken away then).
function SameFolder(A, B: String): Boolean;
var
  Mark: String;
begin
  Result := CompareText(RemoveBackslashUnlessRoot(A), RemoveBackslashUnlessRoot(B)) = 0;
  if not Result then
  begin
    Mark := 'ablecraft-here.tmp';
    if SaveStringToFile(AddBackslash(B) + Mark, 'x', False) then
    begin
      Result := FileExists(AddBackslash(A) + Mark);
      DeleteFile(AddBackslash(B) + Mark);
    end
    else
      Result := True;
  end;
end;

// Whether this setup installs into another folder than the last one did (asked once {app} is there).
function Moved(): Boolean;
begin
  Result := (OldDir <> '') and not SameFolder(OldDir, ExpandConstant('{app}'));
end;

// The file type, and the desktop shortcut, are written when their tasks are ticked, and also when
// they open the install this one replaces: unticked after a move to another folder, they went on
// naming a program that was taken away (#1308). Not in the same folder: there, unticking them did
// nothing (#1866).
function OpensSets(): Boolean;
begin
  Result := WizardIsTaskSelected('assoc') or (SetsOpenOld and Moved());
end;

function WantsShortcut(): Boolean;
begin
  Result := WizardIsTaskSelected('desktopicon') or (ShortcutOpensOld and Moved());
end;

// A task unticked in an update of the same folder: what it made before is taken away (#1866). Only
// where somebody saw the boxes: a silent update leaves both as they are. A shortcut no setup made
// stays: the person copied it there themselves (#1916).
procedure TakeUnticked();
var
  Kind: String;
begin
  if WizardSilent() then
    Exit;
  if SetsOpenOld and not OpensSets() then
  begin
    if RegQueryStringValue(ModeRoot(), 'Software\Classes\.ablecraft', '', Kind) and (Kind = 'AbleCraft.Set') then
      RegDeleteValue(ModeRoot(), 'Software\Classes\.ablecraft', '');
    RegDeleteKeyIncludingSubkeys(ModeRoot(), 'Software\Classes\AbleCraft.Set');
  end;
  if ShortcutOpensOld and ShortcutWasTicked and not WantsShortcut() then
    DeleteFile(ExpandConstant('{autodesktop}\AbleCraft.lnk'));
end;

// The copy in the folder installed to before is closed too when it runs (#1187), its command-line
// program as well: an assistant or a terminal may be using it (#1307).
procedure RegisterExtraCloseApplicationsResources();
begin
  if OldDir <> '' then
  begin
    RegisterExtraCloseApplicationsResource(False, AddBackslash(OldDir) + 'ablecraft.exe');
    RegisterExtraCloseApplicationsResource(False, AddBackslash(OldDir) + 'ablecraft-cli.exe');
  end;
end;

// Installed into another folder than last time: the old program and its uninstaller are taken
// away - left there, old shortcuts kept starting it and Windows' app list, which names the new
// folder now, could never remove it (#1187; install.sh does the same - #562). Only AbleCraft's
// own files, and the folder when nothing else is in it.
procedure CurStepChanged(CurStep: TSetupStep);
var
  Old, Left: String;
begin
  if (CurStep <> ssPostInstall) or (OldDir = '') then
    Exit;
  TakeUnticked();
  Old := AddBackslash(OldDir);
  if not FileExists(Old + 'ablecraft.exe') and not FileExists(Old + 'ablecraft-cli.exe') then
    Exit;
  if not Moved() then
    Exit;
  DeleteFile(Old + 'ablecraft.exe');
  DeleteFile(Old + 'ablecraft-cli.exe');
  if (OldUninstaller <> '') and (CompareText(ExtractFilePath(OldUninstaller), Old) = 0) then
  begin
    DeleteFile(OldUninstaller);
    DeleteFile(ChangeFileExt(OldUninstaller, '.dat'));
    DeleteFile(ChangeFileExt(OldUninstaller, '.msg'));
  end;
  RemoveDir(OldDir);
  // (each program that is still there is named: the command-line one stayed without a word - #1307)
  Left := '';
  if FileExists(Old + 'ablecraft.exe') then
    Left := #13#10 + Old + 'ablecraft.exe';
  if FileExists(Old + 'ablecraft-cli.exe') then
    Left := Left + #13#10 + Old + 'ablecraft-cli.exe';
  if (Left <> '') and not WizardSilent() then
    MsgBox('AbleCraft is in its new folder now. The old copy couldn''t be removed whole; delete this yourself:'
      + Left, mbInformation, MB_OK);
end;

// The first dot-separated part of s, taken off s.
function TakePart(var s: String): String;
var
  p: Integer;
begin
  p := Pos('.', s);
  if p > 0 then begin Result := Copy(s, 1, p - 1); s := Copy(s, p + 1, Length(s)); end
  else begin Result := s; s := ''; end;
end;

// Dot-separated parts compared in order: numbers as numbers, words as text (a number before
// a word, as semver orders pre-release parts).
function CompareParts(a, b: String): Integer;
var
  xa, xb: String;
  na, nb: Integer;
begin
  Result := 0;
  while (Result = 0) and ((a <> '') or (b <> '')) do
  begin
    xa := TakePart(a); xb := TakePart(b);
    na := StrToIntDef(xa, -1); nb := StrToIntDef(xb, -1);
    if xa = '' then na := 0;
    if xb = '' then nb := 0;
    if (na >= 0) and (nb >= 0) then
    begin
      if na < nb then Result := -1 else if na > nb then Result := 1;
    end
    else if na >= 0 then Result := -1
    else if nb >= 0 then Result := 1
    else Result := CompareStr(xa, xb);
  end;
end;

// -1, 0 or 1 in semver order: a build part (+...) doesn't count, and a pre-release
// (1.2.0-beta.1) comes before its release (#563).
function CompareVersions(a, b: String): Integer;
var
  p: Integer;
  pra, prb: String;
begin
  p := Pos('+', a); if p > 0 then a := Copy(a, 1, p - 1);
  p := Pos('+', b); if p > 0 then b := Copy(b, 1, p - 1);
  pra := ''; prb := '';
  p := Pos('-', a); if p > 0 then begin pra := Copy(a, p + 1, Length(a)); a := Copy(a, 1, p - 1); end;
  p := Pos('-', b); if p > 0 then begin prb := Copy(b, p + 1, Length(b)); b := Copy(b, 1, p - 1); end;
  Result := CompareParts(a, b);
  if Result <> 0 then
    Exit;
  if pra = prb then Result := 0
  else if pra = '' then Result := 1
  else if prb = '' then Result := -1
  else Result := CompareParts(pra, prb);
end;

// An AbleCraft installed before: asked whether to update it (or, for the same or a newer one,
// whether to install this one over it).
function InitializeSetup(): Boolean;
var
  have, msg, ticked: String;
  c: Integer;
begin
  Result := True;
  if not RegQueryStringValue(ModeRoot(), 'Software\AbleCraft', 'InstallDir', OldDir) then
    OldDir := '';
  FindWhatOpensOld();
  if RegQueryStringValue(ModeRoot(), UninstallKey, 'UninstallString', OldUninstaller) then
    OldUninstaller := RemoveQuotes(OldUninstaller)
  else
    OldUninstaller := '';
  // (read now: this setup writes its own over it before CurStepChanged)
  ShortcutWasTicked := RegQueryStringValue(ModeRoot(), UninstallKey, 'Inno Setup: Selected Tasks', ticked)
    and (Pos(',desktopicon,', ',' + Lowercase(ticked) + ',') > 0);
  have := InstalledVersion();
  if (have = '') or WizardSilent() then
    Exit;
  c := CompareVersions(have, '{#AppVersion}');
  if c < 0 then
    msg := 'Update AbleCraft ' + have + ' to {#AppVersion}?' + #13#10#13#10 + 'Your settings, library and Sets stay as they are.'
  else if c = 0 then
    msg := 'AbleCraft {#AppVersion} is installed already. Install it again?'
  else
    msg := 'A newer AbleCraft (' + have + ') is installed. Replace it with the older {#AppVersion}?';
  Result := MsgBox(msg, mbConfirmation, MB_YESNO) = IDYES;
end;

// The folders in AbleCraft's own folder that keep recordings, renders and sounds a Set saved
// elsewhere may still use: a take recorded (or a track frozen, bounced, sliced, consolidated or
// separated) before its Set had a file goes there, and a save doesn't copy it beside the Set.
// Removing the settings leaves them (#690), and what the person made themselves: their scripts,
// the one still being written (`script-draft.luau`, #1305) and their default Set (#1184).
function KeptAtUninstall(Name: String): Boolean;
begin
  Result := (CompareText(Name, 'Recorded') = 0) or (CompareText(Name, 'Frozen') = 0)
    or (CompareText(Name, 'Bounced') = 0) or (CompareText(Name, 'Sliced') = 0)
    or (CompareText(Name, 'Consolidated') = 0) or (CompareText(Name, 'Separated') = 0)
    or (CompareText(Name, 'SoundFonts') = 0) or (CompareText(Name, 'Showcase') = 0)
    or (CompareText(Name, 'Core Library') = 0) or (CompareText(Name, 'MCP') = 0)
    or (CompareText(Name, 'Scripts') = 0) or (CompareText(Name, 'script-draft.luau') = 0)
    or (CompareText(Name, 'Default.ablecraft') = 0);
end;

// Everything else in the folder goes (settings, logs, autosaves, the User Library, the plug-in
// list); the folder itself only when nothing is left in it.
procedure RemoveSettings(Dir: String);
var
  F: TFindRec;
  Names: TStringList;
  i: Integer;
begin
  Names := TStringList.Create;
  try
    if FindFirst(Dir + '\*', F) then
    try
      repeat
        if (F.Name <> '.') and (F.Name <> '..') and not KeptAtUninstall(F.Name) then
          Names.Add(F.Name);
      until not FindNext(F);
    finally
      FindClose(F);
    end;
    for i := 0 to Names.Count - 1 do
      if DirExists(Dir + '\' + Names[i]) then
        DelTree(Dir + '\' + Names[i], True, True, True)
      else
        DeleteFile(Dir + '\' + Names[i]);
  finally
    Names.Free;
  end;
  RemoveDir(Dir);
end;

// A running AbleCraft is closed by the person first: its program file couldn't be deleted, and it
// wrote its settings back when it closed after they were removed (#1188).
function InitializeUninstall(): Boolean;
begin
  Result := True;
  while Result and CheckForMutexes(RunningMutexes) do
    if UninstallSilent() then
      Result := False
    else
      Result := MsgBox('AbleCraft is running. Close it, and any assistant working with it, then click OK.',
        mbError, MB_OKCANCEL) = IDOK;
end;

// Uninstalling: the settings, library and autosaves stay unless the person asks to remove them.
// (Not offered in an all-users uninstall: run elevated, {userappdata} is the elevating
// administrator's folder, not that of the person who used AbleCraft, so their settings stayed
// and the admin's were deleted - #760. Each user's settings are left where they are then.)
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if (CurUninstallStep = usPostUninstall) and not UninstallSilent() and IsAdminInstallMode() then
    MsgBox('AbleCraft is removed. Each user''s settings, User Library and autosaves stay in their own '
      + '%APPDATA%\AbleCraft folder; delete that folder to remove them.', mbInformation, MB_OK)
  else if (CurUninstallStep = usPostUninstall) and not UninstallSilent() then
    if MsgBox('Also remove AbleCraft''s settings, User Library and autosaves?' + #13#10
      + '(Your Sets elsewhere are not touched, nor your scripts, your default Set and the recordings '
      + 'and renders in ' + ExpandConstant('{userappdata}\AbleCraft') + '.)', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      RemoveSettings(ExpandConstant('{userappdata}\AbleCraft'));
end;
