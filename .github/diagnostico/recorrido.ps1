$ErrorActionPreference = 'Continue'
. $PSScriptRoot/comun.ps1
$env:ORGANIZADOR_HOME = 'C:\diag\home'
$dir = 'C:\diag\Programa'; $exe = "$dir\organizador.exe"
New-Item -ItemType Directory -Force C:\diag\sal, $dir, C:\diag\home | Out-Null
Copy-Item bin\organizador.exe $exe
$probar = (Resolve-Path bin\probar.exe).Path
$sh = New-Object -ComObject Shell.Application

Seccion 'equipo'
"$((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version) $env:PROCESSOR_ARCHITECTURE"
Get-CimInstance Win32_VideoController | ForEach-Object { "  $($_.Name) $($_.DriverVersion)" }
"modos: $([W]::Modos())"; "escalas: $([W]::Escalas())"
Preparar-Equipo
"cambiar a 1920x1080: $([W]::Medir(1920, 1080)) -> $([W]::Medida() -join 'x')"; Start-Sleep 3

function Carpeta-De-Ejemplo($d) {
  New-Item -ItemType Directory -Force $d | Out-Null
  $i = 0
  foreach ($c in 'SteelBlue', 'Tomato', 'SeaGreen', 'Goldenrod', 'MediumPurple', 'Teal') {
    $b = New-Object System.Drawing.Bitmap 1600, 1200; $g = [System.Drawing.Graphics]::FromImage($b); $g.Clear([System.Drawing.Color]::FromName($c))
    $g.FillEllipse([System.Drawing.Brushes]::White, 300, 200, 700, 700); $b.Save("$d\foto de $c.jpg", [System.Drawing.Imaging.ImageFormat]::Jpeg); $g.Dispose(); $b.Dispose()
  }
  foreach ($n in 'Informe final.pdf', 'Presupuesto año 2026.xlsx', 'carta & respuesta.docx', 'cancion.mp3', 'video del cumple.mp4', 'instalador.msi', 'apuntes.txt', 'copia.zip', 'dibujo.svg', 'libro.epub', 'presentación.pptx', 'datos.csv') { Set-Content "$d\$n" $n }
}
$d1 = 'C:\diag\Mis cosas, ñ & 100%'; Carpeta-De-Ejemplo $d1

Seccion 'arranque'
$script:veces = 0
function Medir-Arranque($que) {
  $script:veces++; $e = "C:\diag\sal\arranque-$($script:veces).txt"
  $t = Get-Date; $v = Start-Process $exe -PassThru -RedirectStandardError $e; $h = Esperar-Ventana; $a = ((Get-Date) - $t).TotalMilliseconds
  Start-Sleep 3; "$que`: visible a los $([math]::Round($a)) ms; $(Get-Content $e | Select-Object -First 1)"; "  $(Memoria $v.Id)"; return
}
Medir-Arranque 'primera vez'; $h = @(Ventanas)[0]; $v = Get-Process organizador
Get-Content C:\diag\sal\arranque-1.txt; Captura '01-recien-abierta'; "adelante: $([W]::GetForegroundWindow() -eq $h)"
Hijos $h | ForEach-Object { "    [$($_.Current.ControlType.ProgrammaticName)] «$($_.Current.Name)»" } 
$t = Get-Date; [W]::PostMessage($h, 0x10, 0, 0) | Out-Null
while (Ventanas) { Start-Sleep -Milliseconds 5 }; $a = ((Get-Date) - $t).TotalMilliseconds; $v.WaitForExit(20000) | Out-Null
"cerrar: la ventana se fue a los $([math]::Round($a)) ms y el proceso a los $([math]::Round(((Get-Date) - $t).TotalMilliseconds)) ms"
foreach ($k in 2, 3) { Medir-Arranque "vez $k"; Cerrar (@(Ventanas)[0]) (Get-Process organizador) }

Seccion 'cerrar y volver a abrir enseguida'
foreach ($demora in 0, 30, 60, 100, 150, 250, 400) {
  $v = Start-Process $exe -PassThru; $h = Esperar-Ventana; Start-Sleep 2
  [W]::PostMessage($h, 0x10, 0, 0) | Out-Null; Start-Sleep -Milliseconds $demora
  $n = Start-Process $exe -PassThru; Start-Sleep 4
  "a los $demora ms: la primera terminó $($v.HasExited), la segunda terminó $($n.HasExited), ventanas $(@(Ventanas).Count)$(if (-not (Ventanas)) { '  <-- LA PERSONA NO VE NADA' })"
  Get-Process organizador -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
}

Seccion 'el ícono en la barra de tareas'
foreach ($k in 1..10) { $v = Start-Process $exe -PassThru; $h = Esperar-Ventana; Start-Sleep 2; Captura "22-barra-$k"; Cerrar $h $v; Start-Sleep -Milliseconds 700 }

Seccion 'ocho a la vez'
foreach ($k in 1..8) { New-Item -ItemType Directory -Force "C:\diag\varias\Carpeta $k" | Out-Null; Set-Content "C:\diag\varias\Carpeta $k\a.txt" 'x' }
foreach ($k in 1..8) { Start-Process $exe -ArgumentList "`"C:\diag\varias\Carpeta $k`"" }
Start-Sleep 8; "ventanas $(@(Ventanas).Count), procesos $(@(Get-Process organizador).Count)"
$h = @(Ventanas)[0]; "se ven: $((Hijos $h | Where-Object { $_.Current.Name -match '^Carpeta \d' } | ForEach-Object { $_.Current.Name } | Sort-Object -Unique) -join ', ')"
Captura '02-ocho'; Cerrar $h (Get-Process organizador | Select-Object -First 1)
Remove-Item C:\diag\home\ajustes.json -ErrorAction SilentlyContinue

Seccion 'recorrido con la automatización de interfaz'
function Foto-De-La-Carpeta($d) { Get-ChildItem -Recurse -File $d | ForEach-Object { "$($_.FullName.Substring($d.Length))|$($_.Length)|$((Get-FileHash $_.FullName).Hash.Substring(0, 12))|$($_.LastWriteTimeUtc.Ticks)" } | Sort-Object }
$antes = Foto-De-La-Carpeta $d1
$v = Start-Process $exe -ArgumentList "`"$d1`"" -PassThru -RedirectStandardError C:\diag\sal\recorrido-err.txt; $h = Esperar-Ventana; Start-Sleep 5
Captura '03-carpeta-cargada'; Memoria $v.Id
Hijos $h | ForEach-Object { $c = $_.Current; $p = ($_.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName -replace 'PatternIdentifiers.Pattern' }) -join ','; "    [$($c.ControlType.ProgrammaticName -replace 'ControlType.')] «$($c.Name)» $p $(if (-not $c.IsEnabled) { 'apagado' }) $([int]$c.BoundingRectangle.X),$([int]$c.BoundingRectangle.Y) $([int]$c.BoundingRectangle.Width)x$([int]$c.BoundingRectangle.Height)" }
Apretar $h '^Ordenar \d+ archivos'; foreach ($k in 1..6) { Start-Sleep -Milliseconds 60; Captura "04-ordenando-$k" }
$b = Encontrar $h '^Deshacer$' 20; "terminó: $([bool]$b)"; Start-Sleep 1; Captura '05-resultado'
(Foto-De-La-Carpeta $d1) | ForEach-Object { "    $_" }
"sueltos que quedan: $(@(Get-ChildItem -File $d1).Count)"
Hijos $h | Where-Object { $_.Current.Name } | ForEach-Object { "    [$($_.Current.ControlType.ProgrammaticName -replace 'ControlType.')] «$($_.Current.Name)»" }
Apretar $h '^Deshacer$'; Start-Sleep 3; Captura '06-deshecho'
$despues = Foto-De-La-Carpeta $d1; $dif = Compare-Object $antes $despues; "volvió todo igual: $(-not $dif)"; $dif | Out-String
"carpetas que quedaron: $((Get-ChildItem -Directory $d1 | ForEach-Object Name) -join ', ')"

Seccion 'teclado: se ve dónde está el foco'
[W]::ShowWindow($h, 9) | Out-Null; foreach ($k in 1..12) { Teclas '{TAB}'; $f = $AE::FocusedElement; "  [$($f.Current.ControlType.ProgrammaticName)] «$($f.Current.Name)»" }; Captura '07-foco'

Seccion 'las demás pantallas'
foreach ($p in 'Historial', 'Automático', 'Copias', 'Ajustes') { Apretar $h "^$p" 5; Start-Sleep 2; Captura "08-$p" }
$modo = Encontrar $h 'clic derecho' 3; "opción del clic derecho en Ajustes: «$($modo.Current.Name)»"
Cerrar $h $v

Seccion 'oscuro'
function Tema-De-Windows($claro) {
  foreach ($n in 'AppsUseLightTheme', 'SystemUsesLightTheme') { Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize $n $claro -Type DWord }
  Add-Type -Namespace N -Name M -MemberDefinition '[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r);' -ErrorAction SilentlyContinue
  $r = [IntPtr]::Zero; [N.M]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 3000, [ref]$r) | Out-Null
}
$v = Start-Process $exe -ArgumentList "`"$d1`"" -PassThru; $h = Esperar-Ventana; Start-Sleep 3
Tema-De-Windows 0; Start-Sleep 3; Captura '09-oscuro-un-aviso'; Tema-De-Windows 0; Start-Sleep 3; Captura '09-oscuro-dos-avisos'; Cerrar $h $v
$v = Start-Process $exe -ArgumentList "`"$d1`"" -PassThru; $h = Esperar-Ventana; Start-Sleep 4; Captura '10-oscuro-de-entrada'
Tema-De-Windows 1; Start-Sleep 1; Tema-De-Windows 1; Start-Sleep 3; Captura '11-claro-de-nuevo'; Cerrar $h $v

Seccion 'escalas'
foreach ($e in 125, 150, 175, 200, 100) {
  "escala $e`: $([W]::Escalar($e))"; Start-Sleep 4
  Remove-Item C:\diag\home\ajustes.json -ErrorAction SilentlyContinue
  $v = Start-Process $exe -ArgumentList "`"$d1`"" -PassThru; $h = Esperar-Ventana; Start-Sleep 5
  $r = New-Object 'W+RECT'; [W]::GetWindowRect($h, [ref]$r) | Out-Null; "  ppp de la ventana $([W]::GetDpiForWindow($h)), marco $($r.L),$($r.T) a $($r.R),$($r.B)"
  Captura "12-escala-$e"; Cerrar $h $v
}
foreach ($m in @(1366, 768, 150), @(1280, 720, 150), @(1280, 720, 200), @(1024, 768, 200)) {
  "pantalla $($m[0])x$($m[1]): $([W]::Medir($m[0], $m[1])) escala: $([W]::Escalar($m[2]))"; Start-Sleep 4
  Remove-Item C:\diag\home\ajustes.json -ErrorAction SilentlyContinue
  $v = Start-Process $exe -ArgumentList "`"$d1`"" -PassThru; $h = Esperar-Ventana; Start-Sleep 5
  $r = New-Object 'W+RECT'; [W]::GetWindowRect($h, [ref]$r) | Out-Null; "  zona: $(& $probar zona)"; "  marco $($r.L),$($r.T) a $($r.R),$($r.B)"
  Captura "13-pantalla-$($m -join '-')"; Cerrar $h $v
}
"vuelta: $([W]::Medir(1920, 1080)) $([W]::Escalar(100))"; Start-Sleep 4

Seccion 'cambia la escala con la ventana abierta'
$v = Start-Process $exe -ArgumentList "`"$d1`"" -PassThru; $h = Esperar-Ventana; Start-Sleep 3
"$([W]::Escalar(150))"; Start-Sleep 4; Captura '14-cambio-a-150'; "$([W]::Escalar(100))"; Start-Sleep 3; Captura '14-cambio-a-100'; "sigue viva: $(-not $v.HasExited)"; Cerrar $h $v

Seccion 'menú del clic derecho, de verdad'
& $probar poner $exe
$carp = 'C:\diag\menu'; New-Item -ItemType Directory -Force "$carp\Año 2024, fotos & 50%", "$carp\Otra más" | Out-Null; Set-Content "$carp\Año 2024, fotos & 50%\x.pdf" 'x'; Set-Content "$carp\Otra más\y.pdf" 'x'
Start-Process explorer.exe $carp; Start-Sleep 5
$x = $sh.Windows() | Select-Object -First 1; $eh = [IntPtr][long]$x.HWND; [W]::ShowWindow($eh, 9) | Out-Null
$it = $AE::FromHandle($eh).FindFirst('Descendants', (New-Object System.Windows.Automation.PropertyCondition ($AE::NameProperty), 'Año 2024, fotos & 50%'))
$q = $it.Current.BoundingRectangle; "carpeta en $q"; Clic ([int]($q.X + 40)) ([int]($q.Y + $q.Height / 2)) -Derecho; Start-Sleep 3; Captura '15-menu-1'
function Del-Menu($patron) {
  foreach ($w in [W]::De(0) | Where-Object { [W]::IsWindowVisible($_) -and [W]::Clase($_) -match '32768|Popup|DropShadow|Xaml|Island|CoreWindow' }) { try { $e = Hijos $w | Where-Object { $_.Current.Name -match $patron } | Select-Object -First 1; if ($e) { return $e } } catch {} }
  Hijos $eh | Where-Object { $_.Current.Name -match $patron -and $_.Current.ControlType.ProgrammaticName -match 'MenuItem|Button' } | Select-Object -First 1
}
$m = Del-Menu 'more options|más opciones'; if ($m) { $q = $m.Current.BoundingRectangle; Clic ([int]($q.X + 30)) ([int]($q.Y + $q.Height / 2)); Start-Sleep 3; Captura '15-menu-2' }
$m = Buscar 'Ordenar con Organizador' 5; "opción: $([bool]$m)"; if ($m) { $q = $m.Current.BoundingRectangle; Clic ([int]($q.X + 30)) ([int]($q.Y + $q.Height / 2)) } else { 'por teclado'; foreach ($k in 1..10) { Teclas '{DOWN}' }; Captura '15-menu-3'; Teclas '{ESC}'; Teclas '{ESC}'; Teclas '+{F10}'; Teclas 'o' ; Teclas 'o'; Captura '15-menu-4'; Teclas '{ENTER}' }
$h = Esperar-Ventana 15; Start-Sleep 4; Captura '16-abierta-desde-el-menu'; "adelante: $([W]::GetForegroundWindow() -eq $h)"; if ($h) { "se ve: $((Hijos $h | Where-Object { $_.Current.Name -match 'Año 2024' } | ForEach-Object { $_.Current.Name } | Select-Object -Unique) -join ' / ')" }
$sh.Windows() | ForEach-Object { $_.Quit() }; & $probar sacar $exe
if (Ventanas) { Cerrar (@(Ventanas)[0]) (Get-Process organizador | Select-Object -First 1) }

Seccion 'registro bloqueado por políticas'
foreach ($k in 'Software\Classes\Directory\shell', 'Software\Microsoft\Windows\CurrentVersion\Run') {
  $c = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($k); $a = $c.GetAccessControl()
  $a.AddAccessRule((New-Object System.Security.AccessControl.RegistryAccessRule ([Security.Principal.WindowsIdentity]::GetCurrent().User), 'SetValue,CreateSubKey', 'Deny')); $c.SetAccessControl($a)
}
& $probar poner $exe
foreach ($k in 'Software\Classes\Directory\shell', 'Software\Microsoft\Windows\CurrentVersion\Run') {
  $c = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($k, 'ReadWriteSubTree', 'ChangePermissions'); $a = $c.GetAccessControl(); $a.Access | Where-Object { $_.AccessControlType -eq 'Deny' } | ForEach-Object { $a.RemoveAccessRule($_) | Out-Null }; $c.SetAccessControl($a)
}
& $probar poner $exe; & $probar sacar $exe

Seccion 'zip sin fechas, por fecha'
python .github/diagnostico/preparar.py zip C:\diag\zips
$z = 'C:\diag\del zip'; New-Item -ItemType Directory -Force $z, 'C:\diag\del zip 2' | Out-Null
foreach ($n in 'sin fechas', 'con fechas', 'fecha cero') { try { Expand-Archive "C:\diag\zips\$n.zip" $z -Force } catch { "  Expand-Archive con $n`: $_" }; $sh.NameSpace('C:\diag\del zip 2').CopyHere($sh.NameSpace("C:\diag\zips\$n.zip").Items(), 0x14) }
Start-Sleep 5
foreach ($d in $z, 'C:\diag\del zip 2') {
  "  $d"; Get-ChildItem $d | ForEach-Object { "    $($_.Name): modificado $($_.LastWriteTime.ToString('yyyy-MM-dd HH:mm')) creado $($_.CreationTime.ToString('yyyy-MM-dd HH:mm')) cambiado $(& $probar cambio $_.FullName)" }
  $v = Start-Process $exe -ArgumentList "`"$d`"" -PassThru; $h = Esperar-Ventana; Start-Sleep 3
  Apretar $h '^Cómo ordenar'; Start-Sleep 1; Apretar $h '^Por fecha'; Start-Sleep 3; Captura "17-zip-$((Split-Path $d -Leaf))"; Apretar $h '^Ordenar \d+ archivos'; Encontrar $h '^Deshacer$' 15 | Out-Null; Start-Sleep 1
  Get-ChildItem -Recurse -File $d | ForEach-Object { "    -> $($_.FullName.Substring($d.Length))" }; Cerrar $h $v
}

Seccion 'miniaturas que explotan'
python .github/diagnostico/preparar.py bombas C:\diag\bombas
Get-ChildItem C:\diag\bombas | Select-Object -First 9 | ForEach-Object { "  $($_.Name) $($_.Length)" }
Remove-Item C:\diag\home\ajustes.json -ErrorAction SilentlyContinue
$v = Start-Process $exe -ArgumentList '"C:\diag\bombas"' -PassThru -RedirectStandardError C:\diag\sal\bombas-err.txt; $h = Esperar-Ventana
$pico = 0; foreach ($k in 1..60) { Start-Sleep -Milliseconds 500; $v.Refresh(); if (-not $v.HasExited) { $pico = [math]::Max($pico, $v.PeakPagedMemorySize64) } }
"viva: $(-not $v.HasExited), memoria pedida como mucho: $([math]::Round($pico/1MB)) MB; $(Memoria $v.Id)"; Captura '18-bombas'
$r = New-Object 'W+RECT'; [W]::GetWindowRect($h, [ref]$r) | Out-Null; [W]::SetCursorPos([int](($r.L + $r.R) / 2), [int](($r.T + $r.B) / 2)) | Out-Null
$t = Get-Date; foreach ($k in 1..300) { [W]::mouse_event(0x800, 0, 0, [uint32]4294967176, 0); Start-Sleep -Milliseconds 20 }; "300 vueltas de rueda en $(((Get-Date) - $t).TotalSeconds) s"; Start-Sleep 3
"viva: $(-not $v.HasExited); $(Memoria $v.Id)"; Captura '19-bombas-abajo'; Cpu $v.Id 5; Cerrar $h $v

Seccion 'OpenGL, y sin nada con qué dibujar'
$env:ORGANIZADOR_GRAFICOS = 'gl'; $v = Start-Process $exe -PassThru -RedirectStandardError C:\diag\sal\gl.txt; Start-Sleep 8; Captura '20-gl'; Get-Content C:\diag\sal\gl.txt | Select-Object -First 12; "terminó: $($v.HasExited)"; $v | Stop-Process -Force -ErrorAction SilentlyContinue
Remove-Item Env:ORGANIZADOR_GRAFICOS

Seccion 'segundo plano sin ventana'
Set-Content C:\diag\home\automatico.json (@{ carpetas = @(@{ ruta = $d1; activa = $true; cuidado = 'ordenar'; espera = 'una-semana' }) } | ConvertTo-Json -Depth 5)
$f = Start-Process $exe -ArgumentList '--segundo-plano' -PassThru; Start-Sleep 6; Memoria $f.Id; Cpu $f.Id 20
Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -ErrorAction SilentlyContinue | ForEach-Object { $x = Get-ItemProperty $_.PSPath; if ($x.ExecutablePath -match 'organizador') { Set-ItemProperty $_.PSPath IsPromoted 1 -Type DWord } }; Start-Sleep 2
$i = Icono $f.Id; "icono: $i"
if ($i) { $r = $i.Split(',') | ForEach-Object { [int]$_ }; $x = [int](($r[0] + $r[2]) / 2); $y = [int](($r[1] + $r[3]) / 2); Mover $x $y; Captura '21-antes-del-clic'
  foreach ($k in 1..4) { $t = Get-Date; Clic $x $y; $h = Esperar-Ventana 5; "  clic $k`: $([bool]$h)"; if ($h) { break } }; "clic en el ícono sin ventana: apareció a los $([math]::Round(((Get-Date) - $t).TotalMilliseconds)) ms"; Start-Sleep 2; "adelante: $([W]::GetForegroundWindow() -eq $h)"; Captura '21-desde-el-icono' }
$c = Start-Process $exe -ArgumentList '--cerrar' -PassThru -Wait; "cerrar: $($c.ExitCode)"

Seccion 'errores'
if (Test-Path C:\diag\home\errores.log) { Get-Content C:\diag\home\errores.log } else { 'sin errores anotados' }
Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1002; StartTime = (Get-Date).AddMinutes(-25) } -ErrorAction SilentlyContinue | ForEach-Object Message
exit 0
