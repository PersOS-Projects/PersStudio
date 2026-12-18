[Setup]
AppId={{FB10792A-5A9A-46D1-9B5B-C34EECDF0B34}
AppName=PersStudio
AppVersion={#AppVersion}
AppPublisher=PersOS Projects
AppPublisherURL=https://github.com/PersOS-Projects/PersStudio
DefaultDirName={localappdata}\Programs\PersStudio
DisableWelcomePage=no
DisableDirPage=no
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ChangesAssociations=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
WizardStyle=modern
WizardImageFile=wizard-banner.png
LicenseFile=..\..\LICENSE
InfoAfterFile=taskbar.txt
SetupIconFile=..\..\assets\persstudio.ico
UninstallDisplayIcon={app}\persstudio.exe
OutputDir=..\..\dist
OutputBaseFilename=PersStudioInstaller
Compression=lzma2
SolidCompression=yes

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
Name: "taskbarhelp"; Description: "Show me how to pin PersStudio to the taskbar"; Flags: unchecked

[Files]
Source: "..\..\target\release\persstudio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\syntax-licenses.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\PersStudio"; Filename: "{app}\persstudio.exe"
Name: "{userdesktop}\PersStudio"; Filename: "{app}\persstudio.exe"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Classes\PersStudio.SourceFile"; ValueType: string; ValueData: "PersStudio"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\PersStudio.SourceFile\DefaultIcon"; ValueType: string; ValueData: "{app}\persstudio.exe,0"
Root: HKA; Subkey: "Software\Classes\PersStudio.SourceFile\shell\open\command"; ValueType: string; ValueData: """{app}\persstudio.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\persstudio.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "PersStudio"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\persstudio.exe\shell\open\command"; ValueType: string; ValueData: """{app}\persstudio.exe"" ""%1"""

#define FileTypes = FileOpen(AddBackslash(SourcePath) + "open-with-extensions.txt")
#if !FileTypes
  #error "Cannot load the Open with extensions"
#endif
#define FileExtension
#sub RegisterOpenWith
  #define FileExtension = Trim(FileRead(FileTypes))
  #if FileExtension != ""
Root: HKA; Subkey: "Software\Classes\.{#FileExtension}\OpenWithProgids"; ValueType: string; ValueName: "PersStudio.SourceFile"; ValueData: ""; Flags: uninsdeletevalue
  #endif
#endsub
#for {0; !FileEof(FileTypes); 0} RegisterOpenWith
#call FileClose(FileTypes)

[Run]
Filename: "{app}\persstudio.exe"; Description: "Launch PersStudio"; Flags: postinstall nowait skipifsilent

[Code]
var
  LicenseCheckBox: TNewCheckBox;

procedure UpdateLicenseAcceptance(Sender: TObject);
begin
  WizardForm.LicenseAcceptedRadio.Checked := LicenseCheckBox.Checked;
  WizardForm.NextButton.Enabled := LicenseCheckBox.Checked;
end;

procedure InitializeWizard;
begin
  LicenseCheckBox := TNewCheckBox.Create(WizardForm);
  LicenseCheckBox.Parent := WizardForm.LicenseAcceptedRadio.Parent;
  LicenseCheckBox.SetBounds(
    WizardForm.LicenseAcceptedRadio.Left, WizardForm.LicenseAcceptedRadio.Top,
    WizardForm.LicenseAcceptedRadio.Width, WizardForm.LicenseAcceptedRadio.Height);
  LicenseCheckBox.Caption := WizardForm.LicenseAcceptedRadio.Caption;
  LicenseCheckBox.TabOrder := WizardForm.LicenseAcceptedRadio.TabOrder;
  LicenseCheckBox.OnClick := @UpdateLicenseAcceptance;
  WizardForm.LicenseAcceptedRadio.Visible := False;
  WizardForm.LicenseNotAcceptedRadio.Visible := False;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpInfoAfter) and not WizardIsTaskSelected('taskbarhelp');
end;
