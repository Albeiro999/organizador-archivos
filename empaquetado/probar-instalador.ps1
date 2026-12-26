<#
.SYNOPSIS
  Prueba el instalador como lo usaría una persona, y deja una captura de cada paso.

.DESCRIPTION
  Instala, abre el programa, ordena y deshace, actualiza con todo abierto, se niega a pisar un
  programa ocupado y desinstala. Al final no tiene que quedar nada salvo el historial.

  Instala y desinstala de verdad, y cambia el tema de Windows un rato: es para una PC de pruebas.
  Si ya está instalado, o si hay historial, no hace nada. Necesita PowerShell 7 y una pantalla.

.EXAMPLE
  empaquetado\probar-instalador.ps1 -Instalador dist\Organizador-Setup.exe -Capturas capturas
#>
param(
  [Parameter(Mandatory)][string]$Instalador,
  # Uno de una versión más vieja, para probar la actualización.
  [string]$Anterior,
  [Parameter(Mandatory)][string]$Capturas
)
$ErrorActionPreference = 'Stop'
$Instalador = (Resolve-Path $Instalador).Path
if ($Anterior) { $Anterior = (Resolve-Path $Anterior).Path }
$Capturas = (New-Item -ItemType Directory -Force $Capturas).FullName

$Nombre = 'Organizador de archivos'
$Id = 'OrganizadorDeArchivos'
$Programa = "$env:LOCALAPPDATA\Programs\$Nombre"
$Exe = "$Programa\organizador.exe"
$Datos = "$env:USERPROFILE\.organizador"
$Inicio = Join-Path ([Environment]::GetFolderPath('Programs')) "$Nombre.lnk"
$Escritorio = Join-Path ([Environment]::GetFolderPath('Desktop')) "$Nombre.lnk"
$Desinstalar = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{6E0C3B2A-5D1F-4C57-9A55-0B8F2D7C41E9}_is1'
$Menus = "HKCU:\Software\Classes\Directory\shell\$Id", "HKCU:\Software\Classes\Directory\Background\shell\$Id"
$Avisos = "HKCU:\Software\Classes\AppUserModelId\$Id.App"
$Run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$Tema = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'

if ((Test-Path $Desinstalar) -or (Test-Path $Datos)) {
  throw "Acá ya se usa $Nombre. Esta prueba lo desinstala y borra el historial: correla en otra PC."
}

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class Ventanas {
    public struct Marco { public int X, Y, X2, Y2; }
    delegate bool Visita(IntPtr v, IntPtr dato);
    [DllImport("user32.dll")] static extern bool EnumWindows(Visita f, IntPtr dato);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr v, Visita f, IntPtr dato);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr v, StringBuilder t, int n);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr v, StringBuilder t, int n);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr v);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr v);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr v, uint m, IntPtr a, IntPtr b);
    [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr v, uint m, IntPtr a, IntPtr b);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr v, int que, out Marco m, int n);

    static List<IntPtr> Juntar(IntPtr madre) {
        var r = new List<IntPtr>();
        Visita f = (v, d) => { if (IsWindowVisible(v)) r.Add(v); return true; };
        if (madre == IntPtr.Zero) EnumWindows(f, IntPtr.Zero); else EnumChildWindows(madre, f, IntPtr.Zero);
        return r;
    }
    public static string Texto(IntPtr v) { var t = new StringBuilder(2000); GetWindowTextW(v, t, 2000); return t.ToString().Replace("&", ""); }
    public static string Clase(IntPtr v) { var t = new StringBuilder(200); GetClassNameW(v, t, 200); return t.ToString(); }
    // Lo que hay a la vista, para entender por qué se trabó.
    public static string[] Todas() {
        return Juntar(IntPtr.Zero).FindAll(v => Texto(v) != "")
            .ConvertAll(v => Clase(v) + ": " + Texto(v) + " | " + string.Join(" | ", Juntar(v).ConvertAll(Texto))).ToArray();
    }
    // Las ventanas a la vista con ese título, de la clase pedida (o de cualquiera).
    public static IntPtr[] Con(string titulo, string clase) {
        return Juntar(IntPtr.Zero).FindAll(v => Texto(v) == titulo && (string.IsNullOrEmpty(clase) || Clase(v) == clase)).ToArray();
    }
    public static bool SeVe(IntPtr v) { return IsWindowVisible(v); }
    public static IntPtr[] Hijas(IntPtr v) { return Juntar(v).ToArray(); }
    public static IntPtr Boton(IntPtr v, string texto) {
        return Juntar(v).Find(b => Texto(b) == texto && IsWindowEnabled(b));
    }
    public static void Tocar(IntPtr boton) { PostMessageW(boton, 0x00F5, IntPtr.Zero, IntPtr.Zero); }
    // Un clic en un punto, para las listas de casillas.
    public static void Clic(IntPtr v, int x, int y) {
        var p = (IntPtr)((y << 16) | x);
        PostMessageW(v, 0x0201, (IntPtr)1, p);
        PostMessageW(v, 0x0202, IntPtr.Zero, p);
    }
    // Si es el botón que se toca con Enter.
    public static bool PorDefecto(IntPtr boton) { return ((long)SendMessageW(boton, 0x0087, IntPtr.Zero, IntPtr.Zero) & 0x10) != 0; }
    public static Marco Donde(IntPtr v) { Marco m; DwmGetWindowAttribute(v, 9, out m, 16); return m; }
}
'@

$Fallas = [System.Collections.Generic.List[string]]::new()
function Comprobar([string]$Que, $Bien) {
  if ($Bien) { "  bien: $Que" } else { "  MAL:  $Que"; $Fallas.Add($Que) }
}

function Esperar([string]$Que, [scriptblock]$Hasta, [int]$Segundos = 30) {
  $limite = (Get-Date).AddSeconds($Segundos)
  while ($true) {
    $r = & $Hasta
    if ($r) { return $r }
    if ((Get-Date) -gt $limite) {
      Capturar 'se-trabo'
      [Ventanas]::Todas() | Out-Host
      throw "Se esperó $Segundos segundos y no apareció: $Que"
    }
    Start-Sleep -Milliseconds 100
  }
}

# Sin ventana, toda la pantalla.
function Capturar([string]$Archivo, [IntPtr]$Ventana = [IntPtr]::Zero) {
  if ($Ventana -ne [IntPtr]::Zero) {
    $m = [Ventanas]::Donde($Ventana)
    $zona = [System.Drawing.Rectangle]::FromLTRB($m.X, $m.Y, $m.X2, $m.Y2)
  } else {
    $zona = [System.Windows.Forms.SystemInformation]::VirtualScreen
  }
  if ($zona.Width -le 0) { return }
  $foto = [System.Drawing.Bitmap]::new($zona.Width, $zona.Height)
  $lapiz = [System.Drawing.Graphics]::FromImage($foto)
  $lapiz.CopyFromScreen($zona.Location, [System.Drawing.Point]::Empty, $zona.Size)
  $foto.Save("$Capturas\$Archivo.png")
  $lapiz.Dispose(); $foto.Dispose()
}

function Procesos { @(Get-Process organizador -ErrorAction SilentlyContinue) }

# Un programa que recién terminó puede figurar un instante más.
function Quedan([int]$Cuantos) {
  foreach ($i in 1..50) {
    if ((Procesos).Count -eq $Cuantos) { return $true }
    Start-Sleep -Milliseconds 100
  }
  $false
}

function GuardarErrores {
  if (Test-Path "$Datos\errores.log") { Copy-Item "$Datos\errores.log" $Capturas; Get-Content "$Datos\errores.log" }
}

function Cuidando {
  $m = $null
  $hay = [Threading.Mutex]::TryOpenExisting("$Id.SegundoPlano", [ref]$m)
  if ($m) { $m.Dispose() }
  $hay
}

function VentanaAbierta {
  $m = $null
  $hay = [Threading.Mutex]::TryOpenExisting("$Id.Ventana", [ref]$m)
  if ($m) { $m.Dispose() }
  $hay -and @([Ventanas]::Con($Nombre, $null)).Count
}

function Abrir {
  Start-Process $Exe
  Esperar 'la ventana del programa' { VentanaAbierta } | Out-Null
  Start-Sleep 3
  @([Ventanas]::Con($Nombre, $null))[0]
}

# Con `-Wait`, Start-Process espera también a los programas que abrió ese programa.
function Correr([string]$Cual, [string[]]$Argumentos) {
  $p = Start-Process $Cual -ArgumentList $Argumentos -PassThru
  $null = $p.Handle # sin esto se pierde el código de salida
  if (-not $p.WaitForExit(120000)) { Capturar 'se-trabo'; throw "No terminó: $Cual $Argumentos" }
  $p.ExitCode
}

function EnSilencio([string]$Cual, [string[]]$Mas = @()) {
  Correr $Cual (@('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$Capturas\instalar.log`"") + $Mas)
}

# Recorre el instalador a mano, con una captura por pantalla. `$Casillas`: cuáles desmarcar.
function Recorrer([string]$Cual, [string]$Foto, [string]$Boton, [int[]]$Casillas = @(), [switch]$NoAbrir) {
  $p = Start-Process $Cual -PassThru
  $v = Esperar 'el instalador' { [Ventanas]::Con("Instalar $Nombre", 'TWizardForm') | Select-Object -First 1 }
  $b = Esperar "el botón $Boton" { $h = [Ventanas]::Boton($v, $Boton); if ($h -ne [IntPtr]::Zero) { $h } }
  Start-Sleep 1
  $lista = [Ventanas]::Hijas($v) | Where-Object { [Ventanas]::Clase($_) -eq 'TNewCheckListBox' } | Select-Object -First 1
  Capturar "$Foto-1-inicio" $v
  foreach ($c in $Casillas) { [Ventanas]::Clic($lista, 12, 11 + 24 * $c); Start-Sleep -Milliseconds 300 }
  if ($Casillas) { Capturar "$Foto-1-elegido" $v }
  [Ventanas]::Tocar($b)
  # El cierre y la copia pasan rápido: se saca una captura de cada pantalla distinta.
  $script:vistas = @()
  $listo = Esperar 'el final de la instalación' {
    $h = [Ventanas]::Boton($v, 'Listo')
    if ($h -ne [IntPtr]::Zero) { return $h }
    $que = [Ventanas]::Hijas($v) | ForEach-Object { [Ventanas]::Texto($_) } |
      Where-Object { $_ -in 'Cerrando Organizador', 'Instalando', 'Preparando la instalación' } | Select-Object -First 1
    if ($que -and $que -notin $script:vistas) {
      $script:vistas += $que
      Capturar "$Foto-2-$($que.Split(' ')[0].ToLower())" $v
    }
  } 90
  Start-Sleep 1
  Capturar "$Foto-3-final" $v
  if ($NoAbrir) {
    $lista = [Ventanas]::Hijas($v) | Where-Object { [Ventanas]::Clase($_) -eq 'TNewCheckListBox' } | Select-Object -First 1
    [Ventanas]::Clic($lista, 12, 11)
    Start-Sleep -Milliseconds 300
    Capturar "$Foto-4-sin-abrir" $v
  }
  [Ventanas]::Tocar($listo)
  if (-not $p.WaitForExit(30000)) { throw 'El instalador no se cerró.' }
  Comprobar "el instalador ($Foto) termina bien" ($p.ExitCode -eq 0)
}

# Espera un cartel del desinstalador que tenga ese botón, le saca una captura y devuelve el botón.
# Según el tema lo dibuja Inno Setup, en español, o Windows, en su idioma.
function Cartel([string]$Que, [string]$Foto, [string[]]$Boton) {
  $b = Esperar $Que {
    foreach ($v in [Ventanas]::Con("Desinstalar $Nombre", $null) + [Ventanas]::Con('Desinstalar', $null)) {
      foreach ($t in $Boton) {
        $h = [Ventanas]::Boton($v, $t)
        if ($h -ne [IntPtr]::Zero) { $script:Donde = $v; return $h }
      }
    }
  }
  Start-Sleep 1
  Capturar $Foto $script:Donde
  $b
}

# Toca un botón del cartel y espera a que se cierre: el siguiente puede tener botones iguales.
function Contestar([IntPtr]$Boton) {
  $cartel = $script:Donde
  [Ventanas]::Tocar($Boton)
  Esperar 'que se cierre el cartel' { -not [Ventanas]::SeVe($cartel) } | Out-Null
}

# Desinstala a mano.
function Quitar([string]$Foto, [switch]$BorrarHistorial) {
  Start-Process "$Programa\unins000.exe"
  Contestar (Cartel 'la pregunta de desinstalar' "$Foto-1-pregunta" 'Sí', 'Yes')
  $no = Cartel 'la pregunta del historial' "$Foto-2-historial" 'No'
  Comprobar 'el historial no se borra si se contesta sin leer' ([Ventanas]::PorDefecto($no))
  if ($BorrarHistorial) { $no = Cartel 'la pregunta del historial' "$Foto-2-historial" 'Sí', 'Yes' }
  Contestar $no
  Contestar (Cartel 'el aviso del final' "$Foto-3-final" 'Aceptar', 'OK')
  Esperar 'que termine el desinstalador' { -not (Get-Process | Where-Object ProcessName -Match '^(_unins|unins000|_iu)') } | Out-Null
}

function QuitarEnSilencio {
  $r = Correr "$Programa\unins000.exe" '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
  # Se copia a otro lado para poder borrarse: quizás todavía le falta un instante.
  foreach ($i in 1..50) { if (-not (Test-Path $Programa)) { break }; Start-Sleep -Milliseconds 100 }
  $r
}

function ComprobarInstalado([string]$Version) {
  foreach ($a in 'organizador.exe', 'ordenar.exe', 'LICENCIA.txt', 'LICENCIAS-DE-TERCEROS.txt') {
    Comprobar "está $a" (Test-Path "$Programa\$a")
  }
  Comprobar 'figura entre los programas instalados' ((Get-ItemProperty $Desinstalar).DisplayVersion -eq $Version)
  $menu = Get-Item -LiteralPath $Inicio
  $carpeta = (New-Object -ComObject Shell.Application).Namespace($menu.DirectoryName)
  $enlace = $carpeta.ParseName($menu.Name)
  Comprobar 'está en el menú Inicio' ($enlace.GetLink.Path -eq $Exe)
  Comprobar 'el acceso directo es del mismo programa que los avisos' ($enlace.ExtendedProperty('System.AppUserModel.ID') -eq "$Id.App")
}

function ComprobarMenu {
  foreach ($m in $Menus) {
    Comprobar "clic derecho: $($m.Split('\')[4..5] -join '\')" (
      (Get-Item $m).GetValue('') -eq 'Ordenar con Organizador' -and
      (Get-Item $m).GetValue('Icon') -eq "`"$Exe`",0" -and
      (Get-Item "$m\command").GetValue('') -eq "`"$Exe`" `"%V\.`"")
  }
}

function ComprobarQuitado {
  Comprobar 'no queda la carpeta del programa' (-not (Test-Path $Programa))
  Comprobar 'no quedan accesos directos' (-not (Test-Path $Inicio) -and -not (Test-Path $Escritorio))
  Comprobar 'no queda el clic derecho' (-not ($Menus | Where-Object { Test-Path $_ }))
  Comprobar 'no queda entre los programas instalados' (-not (Test-Path $Desinstalar))
  Comprobar 'no arranca con Windows' ($Id -notin (Get-Item $Run).GetValueNames())
  Comprobar 'no queda el permiso para mostrar avisos' (-not (Test-Path $Avisos))
  Comprobar 'Windows no se acuerda del ícono del reloj' (-not (Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -ErrorAction SilentlyContinue |
    Where-Object { $_.GetValue('ExecutablePath') -eq $Exe }))
  Comprobar 'no queda abierto' (Quedan 0)
}

function Oscuro([bool]$Si) {
  Set-ItemProperty $Tema AppsUseLightTheme ([int](-not $Si)) -Type DWord
  Set-ItemProperty $Tema SystemUsesLightTheme ([int](-not $Si)) -Type DWord
}

$version = [regex]::Match((Get-Item $Instalador).VersionInfo.ProductVersion, '[\d.]+').Value.TrimEnd('.')
$Descargas = Join-Path ([IO.Path]::GetTempPath()) "Descargas de María Ñu $(Get-Random)"
New-Item -ItemType Directory $Descargas, $Datos | Out-Null
foreach ($a in 'foto.jpg', 'informe año.pdf', 'canción.mp3', 'planilla.xlsx', 'notas.txt', 'fotos.zip') { Set-Content "$Descargas\$a" 'x' }
$temaDeAntes = Get-ItemProperty $Tema
(New-Object -ComObject Shell.Application).MinimizeAll()

try {
  "`n== Instalar la primera vez ($version), con el tema claro"
  Oscuro $false
  $primero = if ($Anterior) { $Anterior } else { $Instalador }
  $deQue = if ($Anterior) { '1.9.0' } else { $version }
  Recorrer $primero 'claro-nuevo' 'Instalar'
  ComprobarInstalado $deQue
  ComprobarMenu
  Comprobar 'está en el Escritorio' (Test-Path $Escritorio)
  Esperar 'la ventana, abierta desde el instalador' { VentanaAbierta } | Out-Null
  Start-Sleep 5
  Capturar 'programa-desde-el-instalador'
  Comprobar 'el programa sigue abierto' ((Procesos).Count -eq 1)
  $r = Start-Process $Exe '--version' -RedirectStandardOutput "$Capturas\version.txt" -Wait -PassThru
  Comprobar 'dice su versión' ($r.ExitCode -eq 0 -and (Get-Content "$Capturas\version.txt") -match [regex]::Escape($version))

  "`n== Ordenar desde el clic derecho, con el programa ya abierto"
  $orden = (Get-Item "$($Menus[0])\command").GetValue('').Replace('%V', $Descargas)
  $null = $orden -match '^"(.+?)" (.+)$'
  $r = Start-Process $Matches[1] $Matches[2] -PassThru
  $null = $r.Handle
  Comprobar 'le pasa la carpeta a la ventana que ya estaba' ($r.WaitForExit(10000) -and $r.ExitCode -eq 0)
  Comprobar 'no abre otra ventana' (Quedan 1)
  Start-Sleep 3
  Capturar 'programa-clic-derecho'

  "`n== Ordenar y deshacer"
  & "$Programa\ordenar.exe" $Descargas --aplicar
  Comprobar 'ordena' ($LASTEXITCODE -eq 0 -and (Test-Path "$Descargas\PDF\informe año.pdf") -and -not (Test-Path "$Descargas\foto.jpg"))
  & "$Programa\ordenar.exe" deshacer
  Comprobar 'deshace' ($LASTEXITCODE -eq 0 -and (Get-ChildItem $Descargas).Count -eq 6 -and -not (Get-ChildItem $Descargas -Directory))
  $historial = @(Get-ChildItem "$Datos\historial" -File).Count
  Comprobar 'queda en el historial' ($historial -gt 0)

  "`n== Actualizar con la ventana abierta y las carpetas a su cuidado, con el tema oscuro"
  Oscuro $true
  @{ carpetas = @(@{ ruta = $Descargas; activa = $true; cuidado = 'avisar' }) } | ConvertTo-Json -Depth 4 | Set-Content "$Datos\automatico.json"
  Start-Process $Exe '--segundo-plano'
  Esperar 'el proceso de segundo plano' { Cuidando } | Out-Null
  Start-Sleep 3
  Comprobar 'sigue cuidando' (Cuidando)
  $antes = (Get-Item $Exe).Length, (Get-Item "$Programa\ordenar.exe").Length
  # Desmarca el acceso directo del Escritorio.
  Recorrer $Instalador 'oscuro-encima' $(if ($Anterior) { 'Actualizar' } else { 'Instalar' }) -Casillas 0 -NoAbrir
  ComprobarInstalado $version
  if ($Anterior) {
    Comprobar 'cambió los programas' ((Get-Item $Exe).Length -ne $antes[0] -and (Get-Item "$Programa\ordenar.exe").Length -ne $antes[1])
  }
  ComprobarMenu
  Comprobar 'el acceso directo que se desmarcó ya no está' (-not (Test-Path $Escritorio))
  Comprobar 'cerró la ventana y no la abrió porque se le dijo que no' (-not (VentanaAbierta))
  Esperar 'que siga cuidando las carpetas' { Cuidando } | Out-Null
  Comprobar 'el historial sigue' (@(Get-ChildItem "$Datos\historial" -File).Count -eq $historial)
  Capturar 'programa-oscuro' (Abrir)

  "`n== Reinstalar en silencio, con todo abierto"
  Comprobar 'instala' ((EnSilencio $Instalador) -eq 0)
  Comprobar 'recuerda que no hay acceso en el Escritorio' (-not (Test-Path $Escritorio) -and (Test-Path $Menus[0]))
  Esperar 'que siga cuidando las carpetas' { Cuidando } | Out-Null
  Comprobar 'cambia las opciones que se le dicen' ((EnSilencio $Instalador '/TASKS="escritorio"') -eq 0 -and
    (Test-Path $Escritorio) -and -not (Test-Path $Menus[0]) -and -not (Test-Path $Menus[1]))

  "`n== No pisar ni quitar un programa que no se cierra"
  Comprobar 'se cierra cuando se le pide' ((Correr $Exe '--cerrar') -eq 0 -and (Quedan 0))
  $ocupado = [Threading.Mutex]::new($false, "$Id.Ventana")
  $antes = (Get-Item $Exe).CreationTimeUtc, (Get-Item $Exe).LastWriteTimeUtc
  Comprobar 'no instala encima' ((EnSilencio $Instalador) -ne 0)
  Comprobar 'no desinstala' ((QuitarEnSilencio) -ne 0)
  Comprobar 'no tocó nada' ((Test-Path "$Programa\unins000.exe") -and (Test-Path $Desinstalar) -and
    -not (Compare-Object $antes ((Get-Item $Exe).CreationTimeUtc, (Get-Item $Exe).LastWriteTimeUtc)))
  $ocupado.Dispose()

  "`n== Desinstalar en silencio, con todo abierto"
  # En una cuenta nueva todavía no existe.
  if (-not (Test-Path $Run)) { New-Item $Run | Out-Null }
  Set-ItemProperty $Run $Id "`"$Exe`" --segundo-plano"
  Set-ItemProperty $Run "$Id.Otro" 'no se toca'
  Abrir | Out-Null
  Start-Process $Exe '--segundo-plano'
  Esperar 'el proceso de segundo plano' { Cuidando } | Out-Null
  Comprobar 'el programa se anotó para mostrar avisos' (Test-Path $Avisos)
  Comprobar 'desinstala' ((QuitarEnSilencio) -eq 0)
  ComprobarQuitado
  Comprobar 'lo de otros programas sigue' ("$Id.Otro" -in (Get-Item $Run).GetValueNames())
  Remove-ItemProperty $Run "$Id.Otro"
  Comprobar 'el historial sigue' (@(Get-ChildItem "$Datos\historial" -File).Count -eq $historial)

  "`n== Volver a instalar y desinstalar a mano"
  Comprobar 'instala' ((EnSilencio $Instalador) -eq 0)
  ComprobarInstalado $version
  ComprobarMenu
  $PortableExe = New-TemporaryFile
  Copy-Item $Exe $PortableExe
  Quitar 'oscuro-quitar'
  ComprobarQuitado
  Comprobar 'el historial sigue' (@(Get-ChildItem "$Datos\historial" -File).Count -eq $historial)
  Oscuro $false

  "`n== Instalar con la versión portable abierta y cuidando las carpetas"
  $Portable = Join-Path ([IO.Path]::GetTempPath()) "Portable de María Ñu $(Get-Random)"
  New-Item -ItemType Directory $Portable | Out-Null
  Copy-Item $PortableExe "$Portable\organizador.exe"
  Set-ItemProperty $Run $Id "`"$Portable\organizador.exe`" --segundo-plano"
  Start-Process "$Portable\organizador.exe"
  Start-Process "$Portable\organizador.exe" '--segundo-plano'
  Esperar 'la portable, con ventana y en segundo plano' { (VentanaAbierta) -and (Cuidando) } | Out-Null
  Start-Sleep 2
  Comprobar 'instala' ((EnSilencio $Instalador) -eq 0)
  Esperar 'que siga cuidando las carpetas' { Cuidando } | Out-Null
  Comprobar 'lo que queda andando es lo instalado' ((Quedan 1) -and (Procesos).Path -eq $Exe)
  Comprobar 'con Windows arranca lo instalado' ((Get-Item $Run).GetValue($Id) -eq "`"$Exe`" --segundo-plano")
  ComprobarMenu
  Remove-Item -Recurse -LiteralPath $Portable
  GuardarErrores
  Quitar 'claro-quitar' -BorrarHistorial
  ComprobarQuitado
  Comprobar 'el historial se borra si se pide' (-not (Test-Path $Datos))
  Comprobar 'los archivos de la persona siguen en su lugar' ((Get-ChildItem $Descargas -File).Count -eq 6)
} finally {
  Capturar 'al-terminar'
  GuardarErrores
  Set-ItemProperty $Tema AppsUseLightTheme $temaDeAntes.AppsUseLightTheme
  Set-ItemProperty $Tema SystemUsesLightTheme $temaDeAntes.SystemUsesLightTheme
}

if ($Fallas.Count) { throw "Fallaron $($Fallas.Count): $($Fallas -join '; ')" }
"`nTodo bien."
