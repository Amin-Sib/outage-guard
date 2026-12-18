#define AppVer "1.0.0"
#define Guid "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

[Setup]
AppName=Outage Guard
AppVersion={#AppVer}
DefaultDirName={autopf}\Outage Guard
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
DisableProgramGroupPage=yes
AppMutex=OutageGuardSingleInstance
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\outage-guard.exe
OutputBaseFilename=OutageGuard-Setup-{#AppVer}
; Follows the Windows light/dark setting (needs Inno Setup 6.6+)
WizardStyle=modern dynamic windows11 hidebevels includetitlebar
WizardSmallImageFile=icon.png
DisableWelcomePage=yes
DisableDirPage=yes
DisableReadyPage=yes

[Types]
Name: "custom"; Description: "Custom"; Flags: iscustom

[Components]
Name: "app"; Description: "Outage Guard"; Types: custom; Flags: fixed
Name: "lang"; Description: "Languages"; Types: custom
Name: "lang\en"; Description: "English"; Types: custom
Name: "lang\fa"; Description: "Persian (Farsi)"; Types: custom
Name: "options"; Description: "Options"; Types: custom
Name: "options\startup"; Description: "Start with Windows"; Types: custom
Name: "options\hibernate"; Description: "Enable hibernation (asks for administrator permission)"; Types: custom

[Files]
Source: "Vazirmatn-OFL.txt"; DestDir: "{app}"
Source: "target\release\outage-guard.exe"; DestDir: "{app}"
Source: "README.md"; DestDir: "{app}"
Source: "MicrosoftEdgeWebview2Setup.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall

[Icons]
Name: "{autoprograms}\Outage Guard"; Filename: "{app}\outage-guard.exe"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "OutageGuard"; ValueData: """{app}\outage-guard.exe"""; Flags: uninsdeletevalue; Components: options\startup

Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "OutageGuard"; Flags: deletevalue; Components: not options\startup

[Run]
Filename: "{tmp}\MicrosoftEdgeWebview2Setup.exe"; Parameters: "/silent /install"; StatusMsg: "Installing WebView2..."; Check: NeedsWebView2
Filename: "{app}\outage-guard.exe"; Description: "Open Outage Guard"; Flags: nowait postinstall

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\OutageGuard"

[UninstallDelete]
Type: files; Name: "{app}\lang.txt"

[Code]
function NeedsWebView2: Boolean;
var V: String;
begin
  Result := not (RegQueryStringValue(HKLM32, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{#Guid}', 'pv', V)
    or RegQueryStringValue(HKCU, 'Software\Microsoft\EdgeUpdate\Clients\{#Guid}', 'pv', V));
end;

function Confirm(Text: String): Boolean;
begin
  Result := SuppressibleMsgBox(Text + #13#10#13#10 + 'Continue anyway?', mbConfirmation, MB_YESNO, IDYES) = IDYES;
end;

function NextButtonClick(Page: Integer): Boolean;
begin
  Result := True;
  if Page <> wpSelectComponents then exit;
  if not WizardIsComponentSelected('lang\en') and not WizardIsComponentSelected('lang\fa') then
  begin
    SuppressibleMsgBox('Choose at least one language.', mbError, MB_OK, IDOK);
    Result := False;
    exit;
  end;
  if not WizardIsComponentSelected('options\startup') then
    Result := Confirm('Without "Start with Windows", you get no warnings after a restart until you open Outage Guard yourself.');
  if Result and not WizardIsComponentSelected('options\hibernate') then
    Result := Confirm('If hibernation is not already enabled on this PC, hibernating will fail and the PC will stay on until the power cuts. In the app you can choose Alarm only, or Shut down (unsaved work may be lost).');
end;

procedure CurStepChanged(Step: TSetupStep);
var Code: Integer; Lang: String;
begin
  if Step = ssPostInstall then
  begin
    Lang := 'both';
    if not WizardIsComponentSelected('lang\fa') then Lang := 'en';
    if not WizardIsComponentSelected('lang\en') then Lang := 'fa';
    SaveStringToFile(ExpandConstant('{app}\lang.txt'), Lang, False);
  end;
  if (Step = ssPostInstall) and WizardIsComponentSelected('options\hibernate') then
    if not ShellExec('runas', ExpandConstant('{sys}\powercfg.exe'), '/hibernate on', '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
      SuppressibleMsgBox('Hibernation could not be enabled. The app cannot hibernate this PC unless it is already enabled.', mbError, MB_OK, IDOK);
end;
