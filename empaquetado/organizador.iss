; Instalador de Windows. Necesita Inno Setup 6.7.
;
;   ISCC.exe /DVersion=2.0.0 /DOrigen=C:\ruta\con\los\programas /OC:\ruta\de\salida organizador.iss
;
; En `Origen` tienen que estar organizador.exe, ordenar.exe, LICENCIA.txt y
; LICENCIAS-DE-TERCEROS.txt. Los argumentos del instalador ya hecho son los de siempre de Inno
; Setup (/VERYSILENT, /TASKS="escritorio,menucontextual"...).

#if Ver < EncodeVer(6, 7, 0)
  #error Hace falta Inno Setup 6.7 o más nuevo
#endif
#ifndef Version
  #error Falta la versión: /DVersion=2.0.0
#endif
#ifndef Origen
  #error Falta la carpeta con los programas: /DOrigen=C:\ruta
#endif

#define Nombre "Organizador de archivos"
#define Id "OrganizadorDeArchivos"
#define IdApp Id + ".App"
; La misma que figura en Programas instalados. No se cambia nunca: con otra, cada versión
; quedaría instalada al lado de la anterior.
#define Guid "{6E0C3B2A-5D1F-4C57-9A55-0B8F2D7C41E9}"
#define Url "https://github.com/Albeiro999/organizador-archivos"
#define MenuCarpeta "Software\Classes\Directory\shell\" + Id
#define MenuFondo "Software\Classes\Directory\Background\shell\" + Id
#define ClaveRun "Software\Microsoft\Windows\CurrentVersion\Run"

[Setup]
AppId={{#Guid}
AppName={#Nombre}
AppVersion={#Version}
AppPublisher=Albeiro999
AppPublisherURL={#Url}
AppSupportURL={#Url}/issues
AppUpdatesURL={#Url}/releases/latest
AppCopyright=© 2026 Albeiro999. Licencia MIT.
VersionInfoVersion={#Version}
VersionInfoDescription=Instalador de {#Nombre}
VersionInfoOriginalFileName=Organizador-Setup.exe
OutputBaseFilename=Organizador-Setup

; Solo para quien lo instala, sin pedir permisos de administrador.
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#Nombre}
MinVersion=10.0.17763
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; El usuario común no puede activarla, y dejaría un aviso en el registro de cada instalación.
RedirectionGuard=no

; Una sola pantalla con las opciones, el avance y el final.
DisableWelcomePage=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
UsePreviousTasks=no
WizardStyle=modern dynamic
WizardImageFile=imagenes\inicio-claro-*.png
WizardImageFileDynamicDark=imagenes\inicio-oscuro-*.png
WizardSmallImageFile=imagenes\chica-*.png
WizardSmallImageFileDynamicDark=imagenes\chica-*.png
SetupIconFile=..\crates\organizador-gui\assets\icono.ico

SetupMutex={#Id}.Instalador
CloseApplications=yes
RestartApplications=no
ChangesAssociations=yes
UninstallDisplayName={#Nombre}
UninstallDisplayIcon={app}\organizador.exe
Compression=lzma2/max
SolidCompression=yes

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl,textos.isl"

[Tasks]
Name: "escritorio"; Description: "{cm:Escritorio}"
Name: "menucontextual"; Description: "{cm:MenuContextual}"

[Files]
Source: "{#Origen}\organizador.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Origen}\ordenar.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Origen}\LICENCIA.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Origen}\LICENCIAS-DE-TERCEROS.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "imagenes\final-*.png"; Flags: dontcopy

[InstallDelete]
Type: files; Name: "{autodesktop}\{#Nombre}.lnk"; Tasks: not escritorio

[Icons]
Name: "{autoprograms}\{#Nombre}"; Filename: "{app}\organizador.exe"; Comment: "{cm:Comentario}"; AppUserModelID: "{#IdApp}"
Name: "{autodesktop}\{#Nombre}"; Filename: "{app}\organizador.exe"; Comment: "{cm:Comentario}"; AppUserModelID: "{#IdApp}"; Tasks: escritorio

[Registry]
; Las claves de arriba pueden no existir hasta que se agrega algo adentro: si al desinstalar
; quedan vacías, también se van.
Root: HKCU; Subkey: "Software\Classes\Directory"; Flags: dontcreatekey uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\Classes\Directory\shell"; Flags: dontcreatekey uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\Classes\Directory\Background"; Flags: dontcreatekey uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell"; Flags: dontcreatekey uninsdeletekeyifempty
; Clic derecho sobre una carpeta, y sobre el fondo de una carpeta abierta. Es lo mismo que escribe
; el programa cuando la persona lo activa desde los ajustes. La carpeta va terminada en `\.` porque
; en la raíz de un disco (`E:\`) la última barra se come la comilla.
Root: HKCU; Subkey: "{#MenuCarpeta}"; Flags: deletekey dontcreatekey uninsdeletekey
Root: HKCU; Subkey: "{#MenuCarpeta}"; ValueType: string; ValueData: "{cm:OrdenarCon}"; Tasks: menucontextual
Root: HKCU; Subkey: "{#MenuCarpeta}"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\organizador.exe"",0"; Tasks: menucontextual
Root: HKCU; Subkey: "{#MenuCarpeta}\command"; ValueType: string; ValueData: """{app}\organizador.exe"" ""%V\."""; Tasks: menucontextual
Root: HKCU; Subkey: "{#MenuFondo}"; Flags: deletekey dontcreatekey uninsdeletekey
Root: HKCU; Subkey: "{#MenuFondo}"; ValueType: string; ValueData: "{cm:OrdenarCon}"; Tasks: menucontextual
Root: HKCU; Subkey: "{#MenuFondo}"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\organizador.exe"",0"; Tasks: menucontextual
Root: HKCU; Subkey: "{#MenuFondo}\command"; ValueType: string; ValueData: """{app}\organizador.exe"" ""%V\."""; Tasks: menucontextual
; Esto lo pone el programa cuando la persona activa algo o recibe un aviso: acá solo se limpia.
; Salvo que ya arrancara con Windows la versión portable: desde ahora arranca la instalada.
Root: HKCU; Subkey: "{#ClaveRun}"; ValueType: none; ValueName: "{#Id}"; Flags: dontcreatekey uninsdeletevalue
Root: HKCU; Subkey: "{#ClaveRun}"; ValueType: string; ValueName: "{#Id}"; ValueData: """{app}\organizador.exe"" --segundo-plano"; Check: ArrancaConWindows
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"; ValueType: none; ValueName: "{#Id}"; Flags: dontcreatekey uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\RunNotification"; ValueType: none; ValueName: "{#Id}"; Flags: dontcreatekey uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\{#IdApp}"; Flags: dontcreatekey uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\{#IdApp}"; Flags: dontcreatekey uninsdeletekey

[Run]
Filename: "{app}\organizador.exe"; Description: "{cm:Abrir}"; Flags: nowait postinstall skipifsilent

[Code]
const
  Desinstalador = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#Guid}_is1';
  MutexVentana = '{#Id}.Ventana';
  MutexSegundoPlano = '{#Id}.SegundoPlano';
  IconosDelReloj = 'Control Panel\NotifyIconSettings';

var
  { La versión que ya estaba instalada, o nada. }
  Anterior: String;
  Boton: String;
  Opciones: TNewCheckListBox;
  { Si al empezar había carpetas a su cuidado, para que al terminar las siga cuidando. }
  Cuidaba: Boolean;

{ ----- Cerrar el programa ----- }

function EstaAbierto: Boolean;
begin
  Result := CheckForMutexes(MutexVentana + ',' + MutexSegundoPlano);
end;

{ Le pide al programa instalado que termine y espera a que lo haga. El programa se da 15
  segundos (puede estar moviendo archivos); acá se espera un poco más, por si no contesta. }
function Cerrar(const Programa: String; const Avance: TOutputMarqueeProgressWizardPage): Boolean;
var
  Codigo, I: Integer;
begin
  if EstaAbierto and Exec(Programa, '--cerrar', '', SW_SHOWNORMAL, ewNoWait, Codigo) then
    for I := 1 to 170 do begin
      if not EstaAbierto then begin
        { El que hizo el pedido también tiene que terminar. }
        Sleep(300);
        Break;
      end;
      if Avance <> nil then
        Avance.Animate;
      Sleep(100);
    end;
  Result := not EstaAbierto;
end;

{ Insiste hasta que esté cerrado o la persona se arrepienta. }
function CerrarOAvisar(const Programa: String; const Avance: TOutputMarqueeProgressWizardPage): Boolean;
begin
  repeat
    Result := Cerrar(Programa, Avance);
  until Result or
    (SuppressibleMsgBox(CustomMessage('SigueAbierto'), mbError, MB_RETRYCANCEL, IDCANCEL) <> IDRETRY);
end;

{ ----- Instalar ----- }

function InstaladoEn(const Valor: String): String;
begin
  if not RegQueryStringValue(HKCU, Desinstalador, Valor, Result) then
    Result := '';
end;

function ProgramaInstalado: String;
begin
  Result := AddBackslash(InstaladoEn('InstallLocation')) + 'organizador.exe';
end;

function ArrancaConWindows: Boolean;
begin
  Result := RegValueExists(HKCU, '{#ClaveRun}', '{#Id}');
end;

{ Si las tareas vienen en la línea de comandos, no hay nada que elegir. }
function TareasElegidasAfuera: Boolean;
begin
  Result := (ExpandConstant('{param:TASKS|-}') <> '-') or (ExpandConstant('{param:MERGETASKS|-}') <> '-');
end;

procedure Debajo(Control, De: TControl; Separacion: Integer);
begin
  Control.Top := De.Top + De.Height + ScaleY(Separacion);
end;

procedure InitializeWizard;
var
  Tipo, Menu: String;
  Tenia, Esta: Int64;
begin
  Anterior := InstaladoEn('DisplayVersion');
  Boton := SetupMessage(msgButtonInstall);
  StrToVersion(Anterior, Tenia);
  StrToVersion('{#Version}', Esta);
  if Anterior = '' then
    Tipo := 'Nuevo'
  else if ComparePackedVersion(Tenia, Esta) < 0 then begin
    Tipo := 'Actualizar';
    Boton := CustomMessage('ActualizarBoton');
  end else if ComparePackedVersion(Tenia, Esta) = 0 then
    Tipo := 'Repetir'
  else
    Tipo := 'Atrasar';

  WizardForm.WelcomeLabel1.Caption := CustomMessage(Tipo + 'Titulo');
  WizardForm.WelcomeLabel1.AdjustHeight;
  Debajo(WizardForm.WelcomeLabel2, WizardForm.WelcomeLabel1, 12);
  WizardForm.WelcomeLabel2.Caption := FmtMessage(CustomMessage(Tipo + 'Texto'), [Anterior, '{#Version}']);
  WizardForm.WelcomeLabel2.AdjustHeight;

  { El archivo que se está copiando no le dice nada a nadie. }
  WizardForm.FilenameLabel.Visible := False;

  Menu := CustomMessage('MenuContextual');
  if GetWindowsVersion >= $0A0055F0 then
    Menu := Menu + ' ' + CustomMessage('MasOpciones');

  Opciones := TNewCheckListBox.Create(WizardForm);
  Opciones.Parent := WizardForm.WelcomePage;
  Opciones.Left := WizardForm.WelcomeLabel2.Left;
  Opciones.Width := WizardForm.WelcomeLabel2.Width;
  Debajo(Opciones, WizardForm.WelcomeLabel2, 16);
  Opciones.Height := WizardForm.WelcomePage.ClientHeight - Opciones.Top;
  Opciones.BorderStyle := bsNone;
  Opciones.Color := WizardForm.WelcomePage.Color;
  Opciones.MinItemHeight := ScaleY(22);
  Opciones.ShowLines := False;
  Opciones.WantTabs := True;
  Opciones.Visible := not TareasElegidasAfuera;
  { Al actualizar, cada opción arranca como está hoy: lo que la persona sacó no vuelve solo. }
  Opciones.AddCheckBox(CustomMessage('Escritorio'), '', 0,
    (Anterior = '') or FileExists(ExpandConstant('{autodesktop}\{#Nombre}.lnk')), True, False, True, nil);
  Opciones.AddCheckBox(Menu, '', 0,
    (Anterior = '') or RegKeyExists(HKCU, '{#MenuCarpeta}'), True, False, True, nil);
end;

{ La página de tareas de Inno Setup no se muestra, pero es la que decide qué se instala. }
function ShouldSkipPage(Pagina: Integer): Boolean;
begin
  Result := Pagina = wpSelectTasks;
  if Result and not TareasElegidasAfuera then begin
    if Opciones.Checked[0] then
      WizardSelectTasks('escritorio')
    else
      WizardSelectTasks('!escritorio');
    if Opciones.Checked[1] then
      WizardSelectTasks('menucontextual')
    else
      WizardSelectTasks('!menucontextual');
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Avance: TOutputMarqueeProgressWizardPage;
begin
  Result := '';
  { Si no está el instalado, lo que está abierto es la portable: no molesta para copiar. }
  if not EstaAbierto or not FileExists(ProgramaInstalado) then
    Exit;
  Cuidaba := Cuidaba or CheckForMutexes(MutexSegundoPlano);
  Avance := nil;
  if not WizardSilent then begin
    Avance := CreateOutputMarqueeProgressPage(CustomMessage('CerrandoTitulo'), CustomMessage('CerrandoTexto'));
    Avance.Show;
  end;
  try
    if not CerrarOAvisar(ProgramaInstalado, Avance) then
      Result := CustomMessage('NoSeCerro');
  finally
    if Avance <> nil then
      Avance.Hide;
  end;
end;

{ La portable puede seguir abierta. Hay una sola ventana y un solo proceso que cuida las
  carpetas, así que con ella andando la instalada nunca se abriría. }
procedure CurStepChanged(Paso: TSetupStep);
begin
  if (Paso = ssPostInstall) and EstaAbierto then begin
    Cuidaba := Cuidaba or CheckForMutexes(MutexSegundoPlano);
    Cerrar(ExpandConstant('{app}\organizador.exe'), nil);
  end;
end;

{ La imagen del final es la misma del principio, con todo en su fila. }
procedure PonerImagenFinal;
var
  Imagen: TBitmapImage;
  Anchos: array of Integer;
  Archivo: String;
  I: Integer;
begin
  Imagen := WizardForm.WizardBitmapImage2;
  Anchos := [202, 269, 336, 403, 430, 498, 534];
  I := 0;
  while (I < High(Anchos)) and (Anchos[I] < Imagen.Width) do
    I := I + 1;
  if IsDarkInstallMode then
    Archivo := Format('final-oscuro-%d.png', [Anchos[I]])
  else
    Archivo := Format('final-claro-%d.png', [Anchos[I]]);
  ExtractTemporaryFile(Archivo);
  Imagen.PngImage.LoadFromFile(ExpandConstant('{tmp}\') + Archivo);
end;

procedure CurPageChanged(Pagina: Integer);
begin
  if Pagina = wpWelcome then
    WizardForm.NextButton.Caption := Boton
  else if Pagina = wpFinished then begin
    PonerImagenFinal;
    if Boton = CustomMessage('ActualizarBoton') then
      WizardForm.FinishedHeadingLabel.Caption := CustomMessage('ActualizarFinal');
    { Si ya lo usaba, puede tener carpetas que se ordenan solas: no se le dice que nada se
      mueve sin que lo pida. }
    if Anterior <> '' then
      WizardForm.FinishedLabel.Caption := SetupMessage(msgFinishedLabel);
  end;
end;

{ En la primera pantalla todavía no pasó nada: se sale sin preguntar. }
procedure CancelButtonClick(Pagina: Integer; var Cancel, Confirm: Boolean);
begin
  Confirm := Pagina <> wpWelcome;
end;

{ Se llama siempre, también si se canceló a mitad de camino. }
procedure DeinitializeSetup;
var
  Codigo: Integer;
begin
  if Cuidaba and not CheckForMutexes(MutexSegundoPlano) then
    Exec(ProgramaInstalado, '--segundo-plano', '', SW_SHOWNORMAL, ewNoWait, Codigo);
end;

{ ----- Desinstalar ----- }

{ Windows 11 anota cada ícono que apareció al lado del reloj, y no se olvida solo. }
procedure OlvidarIcono;
var
  Claves: TArrayOfString;
  Programa: String;
  I: Integer;
begin
  if not RegGetSubkeyNames(HKCU, IconosDelReloj, Claves) then
    Exit;
  for I := 0 to GetArrayLength(Claves) - 1 do
    if RegQueryStringValue(HKCU, IconosDelReloj + '\' + Claves[I], 'ExecutablePath', Programa) and
      SameText(Programa, ExpandConstant('{app}\organizador.exe')) then
      RegDeleteKeyIncludingSubkeys(HKCU, IconosDelReloj + '\' + Claves[I]);
end;

procedure CurUninstallStepChanged(Paso: TUninstallStep);
var
  Datos: String;
begin
  if Paso = usAppMutexCheck then begin
    if not CerrarOAvisar(ExpandConstant('{app}\organizador.exe'), nil) then
      Abort;
  end else if Paso = usPostUninstall then begin
    OlvidarIcono;
    Datos := ExpandConstant('{%USERPROFILE}\.organizador');
    { En silencio no se pregunta y se conserva. }
    if DirExists(Datos) and not UninstallSilent and
      (MsgBox(CustomMessage('BorrarHistorial'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES) then
      DelTree(Datos, True, True, True);
  end;
end;
