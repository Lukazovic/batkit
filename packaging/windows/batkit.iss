; Inno Setup script for the Windows installer.
; Built by .github/workflows/release.yml:  iscc /DAppVersion=1.0.0 packaging\windows\batkit.iss

#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif

[Setup]
AppId={{8F6C2E1B-4C1D-4E7A-9B2F-6A1D3C5E7F90}
AppName=batkit
AppVersion={#AppVersion}
AppPublisher=Lucas Vieira
AppPublisherURL=https://github.com/Lukazovic/batkit
AppSupportURL=https://github.com/Lukazovic/batkit/issues
DefaultDirName={autopf}\batkit
DisableProgramGroupPage=yes
; Installs for the current user without admin rights (can be changed in the dialog)
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\..\dist
OutputBaseFilename=batkit-{#AppVersion}-windows-setup
SetupIconFile=..\..\assets\icon.ico
UninstallDisplayIcon={app}\batkit.exe
LicenseFile=..\..\LICENSE
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\target\release\batkit.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\batkit"; Filename: "{app}\batkit.exe"
Name: "{autodesktop}\batkit"; Filename: "{app}\batkit.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\batkit.exe"; Description: "{cm:LaunchProgram,batkit}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Stop the background recorder and remove the login entry before deleting files
Filename: "{app}\batkit.exe"; Parameters: "--stop"; Flags: runhidden waituntilterminated; RunOnceId: "StopAgent"
Filename: "{app}\batkit.exe"; Parameters: "--autostart off"; Flags: runhidden waituntilterminated; RunOnceId: "RemoveAutostart"
