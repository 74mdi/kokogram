; Inno Setup script. Built in CI: iscc /DAppVersion=0.4.0 /DSourceExe=path\to\koko-client.exe koko.iss
#ifndef AppVersion
  #define AppVersion "0.4.0"
#endif
#ifndef OutputName
  #define OutputName "koko-setup-windows-x64"
#endif
#ifndef SourceExe
  #define SourceExe "..\..\target\release\koko-client.exe"
#endif

[Setup]
AppId={{6B1F5E0A-7C1E-4C55-9A53-3D0B6B2A9C41}
AppName=koko
AppVersion={#AppVersion}
AppPublisher=7amdi
AppPublisherURL=https://7amdi.is-a.dev
AppSupportURL=https://7amdi.is-a.dev
VersionInfoCompany=7amdi
DefaultDirName={autopf}\koko
DefaultGroupName=koko
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\koko.ico
UninstallDisplayName=koko
SetupIconFile=..\icons\koko.ico
WizardImageFile=wizard.bmp
WizardSmallImageFile=wizard-small.bmp
WizardStyle=modern
LicenseFile=..\..\LICENSE
OutputDir=out
OutputBaseFilename={#OutputName}
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog

[Tasks]
Name: desktopicon; Description: "Create a &desktop shortcut"; GroupDescription: "Shortcuts:"
Name: startup; Description: "Start koko when I sign in (stays in the tray)"; GroupDescription: "Shortcuts:"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "koko.exe"; Flags: ignoreversion
Source: "..\icons\koko.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\koko"; Filename: "{app}\koko.exe"; IconFilename: "{app}\koko.ico"
Name: "{autodesktop}\koko"; Filename: "{app}\koko.exe"; IconFilename: "{app}\koko.ico"; Tasks: desktopicon
Name: "{userstartup}\koko"; Filename: "{app}\koko.exe"; Tasks: startup

[Run]
Filename: "{app}\koko.exe"; Description: "Launch koko"; Flags: nowait postinstall skipifsilent
