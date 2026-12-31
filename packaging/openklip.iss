; Installer Windows. Dipasang untuk akun ini saja, jadi tidak butuh izin admin.
[Setup]
AppId={{6E0B7C52-9A53-4F0E-8C1B-0E5B1B7C2D41}
AppName=OpenKlip
AppVersion={#Versi}
AppPublisher=OpenKlip
AppPublisherURL=https://github.com/Araryarch67/OpenKlip
DefaultDirName={autopf}\OpenKlip
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=..
OutputBaseFilename=OpenKlip-Setup
SetupIconFile=openklip.ico
UninstallDisplayIcon={app}\openklip.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; Menutup jendela hanya menyembunyikan OpenKlip ke tray, jadi pembaruan perlu menghentikannya.
CloseApplications=force
RestartApplications=no

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"

[Files]
Source: "..\OpenKlip\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\OpenKlip"; Filename: "{app}\openklip.exe"
Name: "{autodesktop}\OpenKlip"; Filename: "{app}\openklip.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\openklip.exe"; Description: "{cm:LaunchProgram,OpenKlip}"; Flags: nowait postinstall skipifsilent
; Dipanggil OpenKlip saat memperbarui dirinya: versi barunya langsung dibuka.
Filename: "{app}\openklip.exe"; Parameters: "--baru"; Flags: nowait; Check: Buka and not Diam
Filename: "{app}\openklip.exe"; Parameters: "--baru --tersembunyi"; Flags: nowait; Check: Buka and Diam

[Code]
function Buka: Boolean;
begin
  Result := ExpandConstant('{param:buka|0}') = '1';
end;

function Diam: Boolean;
begin
  Result := ExpandConstant('{param:diam|0}') = '1';
end;
