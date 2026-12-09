; AbleCraft's Windows installer (Inno Setup 6), made by tools/package-windows.sh when Inno Setup's
; ISCC is there (GitHub's Windows runners have it):
;   ISCC /DAppVersion=0.3.0 /DAppExe=path\to\ablecraft.exe /DOutDir=dist tools\ablecraft-setup.iss
; It finds an AbleCraft it installed before, asks before updating, downgrading or installing the
; same version again, installs where the last one went (remembered in HKCU\Software\AbleCraft),
; closes a running AbleCraft first, keeps the settings and library, and its uninstaller removes
; the settings only when asked (#342).

#ifndef AppVersion
  #error AppVersion is needed: ISCC /DAppVersion=x.y.z
#endif
#ifndef AppExe
  #define AppExe "..\target\release\ablecraft.exe"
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
VersionInfoVersion={#AppVersion}
; (for this user by default, no administrator needed; the dialog offers all users)
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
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

[Icons]
Name: "{autoprograms}\AbleCraft"; Filename: "{app}\ablecraft.exe"
Name: "{autodesktop}\AbleCraft"; Filename: "{app}\ablecraft.exe"; Tasks: desktopicon

[Registry]
; where it went and which version, for the next update and for AbleCraft itself
Root: HKCU; Subkey: "Software\AbleCraft"; ValueType: string; ValueName: "InstallDir"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\AbleCraft"; ValueType: string; ValueName: "Version"; ValueData: "{#AppVersion}"
; the .ablecraft file type
Root: HKA; Subkey: "Software\Classes\.ablecraft"; ValueType: string; ValueName: ""; ValueData: "AbleCraft.Set"; Flags: uninsdeletevalue; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\AbleCraft.Set"; ValueType: string; ValueName: ""; ValueData: "AbleCraft Set"; Flags: uninsdeletekey; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\AbleCraft.Set\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\ablecraft.exe,0"; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\AbleCraft.Set\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\ablecraft.exe"" ""%1"""; Tasks: assoc

[Run]
Filename: "{app}\ablecraft.exe"; Description: "Start AbleCraft"; Flags: nowait postinstall skipifsilent

[Code]
// The installed version (from the last install), or '' when there is none.
function InstalledVersion(): String;
begin
  if not RegQueryStringValue(HKCU, 'Software\AbleCraft', 'Version', Result) then
    Result := '';
end;

// -1, 0 or 1 as version a is older than, the same as or newer than b (x.y.z, numbers only;
// a pre-release part after '-' is left out).
function CompareVersions(a, b: String): Integer;
var
  pa, pb, na, nb: Integer;
begin
  Result := 0;
  pa := Pos('-', a); if pa > 0 then a := Copy(a, 1, pa - 1);
  pb := Pos('-', b); if pb > 0 then b := Copy(b, 1, pb - 1);
  while (Result = 0) and ((a <> '') or (b <> '')) do
  begin
    pa := Pos('.', a); pb := Pos('.', b);
    if pa > 0 then begin na := StrToIntDef(Copy(a, 1, pa - 1), 0); a := Copy(a, pa + 1, Length(a)); end
    else begin na := StrToIntDef(a, 0); a := ''; end;
    if pb > 0 then begin nb := StrToIntDef(Copy(b, 1, pb - 1), 0); b := Copy(b, pb + 1, Length(b)); end
    else begin nb := StrToIntDef(b, 0); b := ''; end;
    if na < nb then Result := -1 else if na > nb then Result := 1;
  end;
end;

// An AbleCraft installed before: asked whether to update it (or, for the same or a newer one,
// whether to install this one over it).
function InitializeSetup(): Boolean;
var
  have, msg: String;
  c: Integer;
begin
  Result := True;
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

// Uninstalling: the settings, library and autosaves stay unless the person asks to remove them.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if (CurUninstallStep = usPostUninstall) and not UninstallSilent() then
    if MsgBox('Also remove AbleCraft''s settings, User Library and autosaves?' + #13#10 + '(Your Sets elsewhere are not touched.)', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(ExpandConstant('{userappdata}\AbleCraft'), True, True, True);
end;
