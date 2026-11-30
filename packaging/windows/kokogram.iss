; Inno Setup script. Built in CI: iscc /DAppVersion=0.4.0 /DSourceExe=path\to\kokogram-client.exe kokogram.iss
#ifndef AppVersion
  #define AppVersion "0.4.0"
#endif
#ifndef OutputName
  #define OutputName "kokogram-setup-windows-x64"
#endif
#ifndef SourceExe
  #define SourceExe "..\..\target\release\kokogram-client.exe"
#endif

[Setup]
AppId={{6B1F5E0A-7C1E-4C55-9A53-3D0B6B2A9C41}
AppName=kokogram
AppVersion={#AppVersion}
AppPublisher=7amdi
AppPublisherURL=https://7amdi.is-a.dev
AppSupportURL=https://7amdi.is-a.dev
VersionInfoCompany=7amdi
DefaultDirName={autopf}\kokogram
DefaultGroupName=kokogram
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\kokogram.ico
UninstallDisplayName=kokogram
SetupIconFile=..\icons\kokogram.ico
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
Name: startup; Description: "Start kokogram when I sign in (stays in the tray)"; GroupDescription: "Shortcuts:"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "kokogram.exe"; Flags: ignoreversion
Source: "..\icons\kokogram.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\kokogram"; Filename: "{app}\kokogram.exe"; IconFilename: "{app}\kokogram.ico"
Name: "{autodesktop}\kokogram"; Filename: "{app}\kokogram.exe"; IconFilename: "{app}\kokogram.ico"; Tasks: desktopicon
Name: "{userstartup}\kokogram"; Filename: "{app}\kokogram.exe"; Tasks: startup

[Run]
Filename: "{app}\kokogram.exe"; Description: "Launch kokogram"; Flags: nowait postinstall skipifsilent
