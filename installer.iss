#ifndef AppVersion
#define AppVersion "0.1.0"
#endif

[Setup]
AppId=Zanadu777.AppLauncher
AppName=App Launcher
AppVersion={#AppVersion}
AppPublisher=zanadu777
DefaultDirName={localappdata}\Programs\App Launcher
DefaultGroupName=App Launcher
UninstallDisplayIcon={app}\App Launcher.exe
PrivilegesRequired=lowest
ArchitecturesAllowed=x64
OutputDir=dist
OutputBaseFilename=AppLauncher-Setup-{#AppVersion}-x64
SetupIconFile=assets\launcher.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
DisableProgramGroupPage=yes

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "target\release\app-launcher.exe"; DestDir: "{app}"; DestName: "App Launcher.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\App Launcher"; Filename: "{app}\App Launcher.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\App Launcher"; Filename: "{app}\App Launcher.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\App Launcher.exe"; Description: "Launch App Launcher"; Flags: nowait postinstall skipifsilent
