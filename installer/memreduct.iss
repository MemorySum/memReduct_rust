; Inno Setup script for Mem Reduct (Rust rewrite).
;
; Build the release binaries first, then run from the repository root:
;   ISCC.exe /DMyAppVersion=1.2.3 installer\memreduct.iss
;
; The binaries land in ..\dist and are taken from ..\target\release.

#ifndef MyAppVersion
#define MyAppVersion "0.0.0"
#endif

#define MyAppName "Mem Reduct"
#define MyAppExeName "memreduct.exe"
#define MyAppPublisher "Mem Reduct (Rust rewrite)"
#define MyAppURL "https://github.com/henrypp/memreduct"

[Setup]
AppId={{7C4B1B0E-6A0E-4F2C-9B7E-2D1F5A9C3E64}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Cleaning memory needs administrator rights, so the installer runs elevated
; and the program keeps its own requireAdministrator manifest.
PrivilegesRequired=admin
; A running instance holds this mutex: without it the installer cannot
; replace memreduct.exe and fails with a sharing violation.
AppMutex=MemReductRustSingleInstance
OutputDir=..\dist
OutputBaseFilename=memreduct-{#MyAppVersion}-win64-setup
; The installer, the uninstall entry and the shortcuts all show the icon
; that is compiled into memreduct.exe.
SetupIconFile=..\assets\memreduct.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/fast
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName={#MyAppName}

; No [Languages] section on purpose: the compiler then falls back to its
; built-in English messages. Referencing compiler:Languages\English.isl fails
; on installations that do not ship the language files (seen with the
; Inno Setup 6.7.1 build on the GitHub runner).

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\memreduct.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\memreduct-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"; IconFilename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
; memreduct.exe asks for administrator rights, and CreateProcess refuses to
; start it (code 740) when the installer hands the launch to the original
; user. shellexec lets Windows apply the requested execution level instead.
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: shellexec postinstall skipifsilent
