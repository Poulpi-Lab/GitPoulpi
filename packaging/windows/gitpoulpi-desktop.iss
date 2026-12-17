; GitPoulpi Desktop installer for Windows (Inno Setup 6).
;
; Built by .github/workflows/release.yml from the desktop release zip,
; extracted into SourceDir:
;
;   ISCC.exe /DAppVersion=0.2.0 /DSourceDir=C:\path\to\gitpoulpi-desktop-0.2.0-x86_64-pc-windows-msvc /DOutputDir=C:\out gitpoulpi-desktop.iss
;
; It writes gitpoulpi-desktop-<version>-x86_64-pc-windows-msvc-setup.exe.
;
; Same design as gitpoulpi.iss (the terminal product's installer): the
; installer copies the files and writes the .gitpoulpi-dist marker (with
; product=desktop and the install channel) when the install step starts.
; Every other choice is made by the installed programs, the same code as
; Settings > Launcher: the window's shortcuts by `gitpoulpi-desktop.exe
; --shortcut`, the PATH by `gitpoulpi.exe path add`, the clean-up by
; `gitpoulpi.exe uninstall --keep-files`. Its own AppId, folder and
; uninstall entry: it installs beside the terminal product, never over it.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "dist-files"
#endif
#ifndef OutputDir
  #define OutputDir "Output"
#endif

[Setup]
AppId={{5E2B7C41-9D3A-4F68-B1E5-2A7C90D4F613}
AppName=GitPoulpi Desktop
AppVersion={#AppVersion}
AppPublisher=GitPoulpi
AppPublisherURL=https://github.com/Poulpi-Lab/GitPoulpi
DefaultDirName={autopf}\GitPoulpi Desktop
DefaultGroupName=GitPoulpi Desktop
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=commandline dialog
UsePreviousPrivileges=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesEnvironment=yes
CloseApplications=yes
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName=GitPoulpi Desktop
UninstallDisplayIcon={app}\gitpoulpi-desktop.ico
OutputDir={#OutputDir}
OutputBaseFilename=gitpoulpi-desktop-{#AppVersion}-x86_64-pc-windows-msvc-setup

[Messages]
PrivilegesRequiredOverrideText1=Install GitPoulpi Desktop for all users (in Program Files, updates ask for administrator approval) or only for you.
PrivilegesRequiredOverrideText2=Install GitPoulpi Desktop only for you (no administrator rights, updates in place) or for all users.
PrivilegesRequiredOverrideAllUsers=For all users, in Program Files (updates ask for administrator approval)
PrivilegesRequiredOverrideAllUsersRecommended=For all users, in Program Files (recommended; updates ask for administrator approval)
PrivilegesRequiredOverrideCurrentUser=Only for me (no administrator rights; updates in place)
PrivilegesRequiredOverrideCurrentUserRecommended=Only for me (recommended; no administrator rights; updates in place)

[Tasks]
Name: "startmenu"; Description: "Create a &Start menu shortcut"
Name: "desktopicon"; Description: "Create a &Desktop shortcut"; Flags: unchecked
Name: "addtopath"; Description: "Add the gitpoulpi command line to the &PATH (for new terminals)"; Flags: unchecked

[Files]
Source: "{#SourceDir}\gitpoulpi-desktop.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\gitpoulpi-desktop.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\gitpoulpi.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\gitpoulpi-tui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\gitpoulpi-mcp.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\gitpoulpi-launch.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\gitpoulpi-updater.exe"; DestDir: "{app}"; Flags: ignoreversion
; The marker is not copied: WriteMarker writes it (with the final channel) when
; the install step starts, before any [Run] command can name an installation.
Source: "{#SourceDir}\INSTALL.txt"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#SourceDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\THIRD-PARTY-LICENSES-DESKTOP.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\THIRD-PARTY-NOTICES-DESKTOP.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Run]
Filename: "{app}\gitpoulpi-desktop.exe"; Parameters: "--shortcut install startmenu"; Tasks: startmenu; Flags: runhidden waituntilterminated; StatusMsg: "Creating the Start menu shortcut..."
Filename: "{app}\gitpoulpi-desktop.exe"; Parameters: "--shortcut install desktop"; Tasks: desktopicon; Flags: runhidden waituntilterminated; StatusMsg: "Creating the Desktop shortcut..."
Filename: "{app}\gitpoulpi.exe"; Parameters: "path add"; Tasks: addtopath; Flags: runhidden waituntilterminated; StatusMsg: "Adding gitpoulpi to the PATH..."
Filename: "{app}\gitpoulpi-desktop.exe"; Parameters: "--launcher"; Description: "Start GitPoulpi Desktop"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; The window's shortcuts first (only the desktop program knows their names),
; then the PATH entries and the rest the same way Settings does. The files are
; left to the uninstaller, which also deletes the updater's leftovers below.
Filename: "{app}\gitpoulpi-desktop.exe"; Parameters: "--shortcut remove startmenu"; RunOnceId: "GitPoulpiDesktopStartMenu"; Flags: runhidden waituntilterminated skipifdoesntexist
Filename: "{app}\gitpoulpi-desktop.exe"; Parameters: "--shortcut remove desktop"; RunOnceId: "GitPoulpiDesktopDesktop"; Flags: runhidden waituntilterminated skipifdoesntexist
Filename: "{app}\gitpoulpi.exe"; Parameters: "uninstall --keep-files"; RunOnceId: "GitPoulpiDesktopUninstall"; Flags: runhidden waituntilterminated skipifdoesntexist

[UninstallDelete]
Type: files; Name: "{app}\*.old"
Type: files; Name: "{app}\*.new"
Type: files; Name: "{app}\*.swap"
Type: files; Name: "{app}\.gitpoulpi-dist"
Type: files; Name: "{app}\.gitpoulpi-dist.old"
Type: files; Name: "{app}\.gitpoulpi-dist.new"
Type: dirifempty; Name: "{app}\bin"
Type: dirifempty; Name: "{app}"

[Code]
{ The channel this install records in the marker: /CHANNEL= when it is a plain
  lower-case name (Chocolatey and winget pass theirs), else by the privileges
  the user chose. }
function GetChannel: String;
var
  I: Integer;
begin
  Result := Trim(ExpandConstant('{param:CHANNEL|}'));
  for I := 1 to Length(Result) do
    if not (((Result[I] >= 'a') and (Result[I] <= 'z')) or (Result[I] = '-')) then
    begin
      Result := '';
      Break;
    end;
  if Result = '' then
  begin
    if IsAdminInstallMode then
      Result := 'inno-machine'
    else
      Result := 'inno-user';
  end;
end;

{ The marker names the product (the updater downloads the desktop archive for
  it), the real channel and the feed an internalised Chocolatey package was
  built for. Written before the files are copied and before any [Run]
  command. }
procedure WriteMarker;
var
  Text, Feed: String;
begin
  Text := 'version={#AppVersion}' + #10 + 'target=x86_64-pc-windows-msvc' + #10 +
    'channel=' + GetChannel + #10;
  Feed := Trim(ExpandConstant('{param:FEED|}'));
  if (Feed <> '') and (Pos(#10, Feed) = 0) and (Pos(#13, Feed) = 0) then
    Text := Text + 'feed=' + Feed + #10;
  Text := Text + 'product=desktop' + #10;
  ForceDirectories(ExpandConstant('{app}'));
  if not SaveStringToFile(ExpandConstant('{app}\.gitpoulpi-dist'), Text, False) then
    Log('Could not write the install marker');
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
    WriteMarker;
end;
