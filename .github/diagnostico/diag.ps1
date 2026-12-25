$ErrorActionPreference = 'Continue'
. $PSScriptRoot/comun.ps1
$env:ORGANIZADOR_HOME = 'C:\diag\home'
$dir = 'C:\diag\Mi programa, ñ & cia'; $exe = "$dir\organizador.exe"
$d1 = 'C:\diag\Descargas'; $d2 = 'C:\diag\Año 2024, fotos & videos 100%'
New-Item -ItemType Directory -Force C:\diag\sal, $dir, $d1, $d2 | Out-Null
Copy-Item bin\organizador.exe $exe
$probar = (Resolve-Path bin\probar.exe).Path
foreach ($n in 'foto.jpg', 'informe.pdf', 'cancion.mp3') { Set-Content "$d1\$n" 'x'; Set-Content "$d2\$n" 'x' }

Seccion 'equipo'
"$((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version) $env:PROCESSOR_ARCHITECTURE sesion $((Get-Process -Id $PID).SessionId)"
& $probar zona
Get-Service WpnService, WpnUserService* | Format-Table Name, Status | Out-String
Preparar-Equipo

Seccion 'pruebas'
Push-Location prueba
$p = Start-Process ..\bin\pruebas.exe -ArgumentList '--include-ignored' -PassThru -NoNewWindow -RedirectStandardOutput C:\diag\sal\pruebas.txt -RedirectStandardError C:\diag\sal\pruebas.err.txt
if (-not $p.WaitForExit(240000)) { 'SE COLGARON'; $p.Kill() }
Pop-Location
Get-Content C:\diag\sal\pruebas.txt | Where-Object { $_ -notmatch '\.\.\. ok$' }
Get-Content C:\diag\sal\pruebas.err.txt | Select-Object -First 40

Seccion 'carpeta al lado de un programa con el mismo nombre'
$q = 'C:\diag\mismo'; New-Item -ItemType Directory -Force "$q\Fotos" | Out-Null
Set-Content "$q\Fotos.bat" "@echo si > `"$q\marca.txt`""
Start-Process "$q\Fotos"; Start-Sleep 3; "sin la barra se abrió el programa: $(Test-Path $q\marca.txt)"
Remove-Item "$q\marca.txt" -ErrorAction SilentlyContinue
& $probar abrir "$q\Fotos"; Start-Sleep 3; "con nuestro abrir se abrió el programa: $(Test-Path $q\marca.txt)"
'mostrar en carpeta:'; & $probar mostrar "$d2\informe.pdf"; & $probar mostrar "\\?\$d2\foto.jpg"; & $probar mostrar $d2
Start-Sleep 9
$sh = New-Object -ComObject Shell.Application
$sh.Windows() | ForEach-Object { "  $($_.LocationURL) elegidos: $(($_.Document.SelectedItems() | ForEach-Object Name) -join '; ')" }
Captura '01-carpetas'
$sh.Windows() | ForEach-Object { $_.Quit() }; Start-Sleep 2
function Elegidos($que) { Start-Sleep 6; "  $que"; $sh.Windows() | ForEach-Object { "    $($_.LocationURL) elegidos: $(($_.Document.SelectedItems() | ForEach-Object Name) -join '; ')" }; $sh.Windows() | ForEach-Object { $_.Quit() }; Start-Sleep 2 }
Start-Process explorer.exe -ArgumentList "/select,`"$d2`""; Elegidos 'explorer /select, carpeta'
& $probar mostrar $d2; Elegidos 'mostrar carpeta'
& $probar mostrar-lento $d2; Elegidos 'mostrar-lento carpeta'
& $probar mostrar "$d2\informe.pdf"; Elegidos 'mostrar archivo'
& $probar mostrar-lento "$d2\informe.pdf"; Elegidos 'mostrar-lento archivo'
New-Item -ItemType Directory -Force C:\diag\largas | Out-Null
& $probar largas C:\diag\largas; Start-Sleep 5; "el .bat largo corrió: $(Test-Path C:\diag\larga.txt)"
$sh.Windows() | ForEach-Object { "  $($_.LocationURL.Substring([math]::Max(0, $_.LocationURL.Length - 60))) elegidos: $(($_.Document.SelectedItems() | ForEach-Object Name) -join '; ')" }
Get-Process notepad -ErrorAction SilentlyContinue | ForEach-Object { "  bloc de notas: $($_.MainWindowTitle)" }
Captura '01b-largas'; Stop-Process -Name notepad -Force -ErrorAction SilentlyContinue
$sh.Windows() | ForEach-Object { $_.Quit() }
$sh.MinimizeAll(); Start-Sleep 1

Seccion 'red'
& $probar leer example.com /
& $probar leer api.github.com /repos/rust-lang/rust/releases/latest

Seccion 'una ventana'
$t = Get-Date
$v = Start-Process $exe -ArgumentList "`"$d1`"" -PassThru -RedirectStandardError C:\diag\sal\ventana.txt
while (-not (Ventanas) -and ((Get-Date) - $t).TotalSeconds -lt 40) { Start-Sleep -Milliseconds 100 }
"apareció en $(((Get-Date) - $t).TotalSeconds) s"; Start-Sleep 5
Get-Content C:\diag\sal\ventana.txt | Select-Object -First 5
$h = @(Ventanas)[0]; "adelante: $([W]::GetForegroundWindow() -eq $h)"
Leer-Ventana $h
Cpu $v.Id 10
Captura '02-ventana'
Start-Sleep 1; Captura '03-barra-pintada'
$n = Start-Process notepad -PassThru -WindowStyle Maximized; Start-Sleep 4; 'tapada:'; Cpu $v.Id 10
[W]::ShowWindow($h, 6) | Out-Null; Start-Sleep 2; 'minimizada:'; Cpu $v.Id 10; [W]::ShowWindow($h, 9) | Out-Null
Stop-Process -Name notepad -Force -ErrorAction SilentlyContinue; Start-Sleep 1

Seccion 'otra ventana con otra carpeta'
$n = Start-Process notepad -PassThru; Start-Sleep 3
"adelante antes: $([W]::GetForegroundWindow() -eq $h)"
$t = Get-Date; $o = Start-Process $exe -ArgumentList "`"$d2`"" -PassThru; $o.WaitForExit(15000) | Out-Null
"la segunda salió con $($o.ExitCode) en $([math]::Round(((Get-Date) - $t).TotalMilliseconds)) ms"; Start-Sleep 2
"ventanas: $(@(Ventanas).Count)"; Procesos
"adelante después: $([W]::GetForegroundWindow() -eq $h)"
Leer-Ventana $h
Captura '04-dos-carpetas'
[W]::ShowWindow($h, 6) | Out-Null; Start-Sleep 2; "minimizada: $([W]::IsIconic($h))"
Start-Process $exe -Wait; Start-Sleep 2
"después de abrir de nuevo, minimizada: $([W]::IsIconic($h)) adelante: $([W]::GetForegroundWindow() -eq $h)"
Stop-Process -Id $n.Id -ErrorAction SilentlyContinue; Stop-Process -Name notepad -Force -ErrorAction SilentlyContinue

Seccion 'clic derecho y arranque'
& $probar poner $exe
reg query 'HKCU\Software\Classes\Directory\shell\OrganizadorDeArchivos' /s
reg query 'HKCU\Software\Classes\Directory\Background\shell\OrganizadorDeArchivos' /s
reg query 'HKCU\Software\Microsoft\Windows\CurrentVersion\Run'
$d3 = 'C:\diag\Otra, ñandú & cía 50%'; New-Item -ItemType Directory -Force $d3 | Out-Null
foreach ($r in $d3, 'C:\') {
  $item = $sh.NameSpace((Split-Path $r -Parent).Length ? (Split-Path $r -Parent) : 17)
  $item = $item.Items() | Where-Object { $_.Path -eq $r } | Select-Object -First 1
  $verbo = $item.Verbs() | Where-Object { $_.Name -match 'Organizador' } | Select-Object -First 1
  "  $($item.Path): «$($verbo.Name)»"; if ($verbo) { $verbo.DoIt(); Start-Sleep 4 }
}
Leer-Ventana $h; Procesos
'fondo de C:\ (así llega de «%V\.»):'; Start-Process $exe -ArgumentList '"C:\\."' -Wait; Start-Sleep 4; Leer-Ventana $h | Select-Object -Last 2

if ([Environment]::OSVersion.Version.Build -ge 22000) { 'saco el modo no molestar'; Stop-Process -Name wsl -Force -ErrorAction SilentlyContinue; Tecla-Win 0x4E; Start-Sleep 3; Captura '04b-centro'; Clic 911 33; Start-Sleep 1; Captura '04c-centro'; Tecla-Win 0x4E; Start-Sleep 2 }

Seccion 'segundo plano, como lo arranca Windows'
Set-Content C:\diag\home\automatico.json (@{ carpetas = @(@{ ruta = $d2; activa = $true; cuidado = 'ordenar'; espera = 'al-momento'; desde = [DateTimeOffset]::Now.ToUnixTimeSeconds() }) } | ConvertTo-Json -Depth 5)
$orden = (Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run).OrganizadorDeArchivos
"orden: $orden"
(New-Object -ComObject WScript.Shell).Run($orden) | Out-Null
Start-Sleep 5; Procesos; $f = Fondo
Start-Sleep 24; & $probar enviar C:\diag\home '{"que":"revisar"}'; Start-Sleep 5; Get-ChildItem -Recurse $d2 | ForEach-Object FullName
Captura '05-aviso'
if ([W]::FindWindow('Windows.UI.Core.CoreWindow', 'New notification') -eq [IntPtr]::Zero) { 'el aviso no se muestra solo: abro el centro de avisos'; Tecla-Win 0x4E; Start-Sleep 4; Captura '05b-centro' }
"icono: $(Icono $f)"
reg query 'HKCU\Software\Classes\AppUserModelId\OrganizadorDeArchivos.App'
[W]::De(0) | Where-Object { [W]::IsWindowVisible($_) } | ForEach-Object { "  $([W]::Clase($_)) | $([W]::Texto($_))" }
$b = Buscar 'Deshacer' 12
if ($b) {
  "botón en $($b.Current.BoundingRectangle) clase $($b.Current.ClassName)"
  $r = $b.Current.BoundingRectangle; Clic ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2))
  Start-Sleep 4; 'después de Deshacer:'; Get-ChildItem -Recurse $d2 | ForEach-Object FullName; Captura '06-aviso-siguiente'
  Set-Content "$d2\nueva.png" 'x'; & $probar enviar C:\diag\home '{"que":"revisar"}'; Start-Sleep 24; & $probar enviar C:\diag\home '{"que":"revisar"}'
  $b = Buscar 'Abrir carpeta' 15
  if ($b) { $r = $b.Current.BoundingRectangle; Captura '06b-segundo-aviso'; Clic ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2)); Start-Sleep 4; $sh.Windows() | ForEach-Object { "  abierta: $($_.LocationURL)" }; Captura '07-aviso-abre'; $sh.Windows() | ForEach-Object { $_.Quit() } } else { 'NO LLEGÓ EL SEGUNDO AVISO' }
} else { 'NO SE VE EL BOTÓN DEL AVISO' }
if (Test-Path C:\diag\home\errores.log) { Get-Content C:\diag\home\errores.log }

Seccion 'icono'
Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -ErrorAction SilentlyContinue | ForEach-Object { $x = Get-ItemProperty $_.PSPath; if ($x.ExecutablePath -match 'organizador') { Set-ItemProperty $_.PSPath IsPromoted 1 -Type DWord; "  promovido $($x.ExecutablePath) «$($x.InitialTooltip)»" } }
Start-Sleep 2
$i = Icono $f; "icono: $i"
if ($i) {
  $r = $i.Split(',') | ForEach-Object { [int]$_ }; $cx = [int](($r[0] + $r[2]) / 2); $cy = [int](($r[1] + $r[3]) / 2)
  Mover $cx $cy; Captura '08-icono-texto'
  Clic $cx $cy -Derecho; Start-Sleep 2; Captura '09-menu'
  $m = Buscar 'Ver lo que se guardó' 3; "menú abierto: $([bool]$m)"
  $q = Buscar 'Pausar hasta mañana' 3; "pausar: $([bool]$q)"
  # Con el menú abierto: un mensaje no lo rompe, y responde igual.
  & $probar enviar C:\diag\home '{"que":"revisar"}'; Start-Sleep 1
  if ($m) { $r2 = $m.Current.BoundingRectangle; [W]::ShowWindow($h, 6) | Out-Null; Start-Sleep 1; $m = Buscar 'Ver lo que se guardó' 2; "sigue abierto: $([bool]$m)"; if (-not $m) { Clic $cx $cy -Derecho; Start-Sleep 1 }; Clic ([int]($r2.X + 20)) ([int]($r2.Y + $r2.Height / 2)); Start-Sleep 3; "al elegir se abrió la ventana: $(-not [W]::IsIconic($h)) adelante: $([W]::GetForegroundWindow() -eq $h)" }
  Teclas '{ESC}'; [W]::ShowWindow($h, 6) | Out-Null; Start-Sleep 1; Clic $cx $cy -Derecho; Start-Sleep 1; Teclas '{DOWN}'; Teclas '{DOWN}'; Teclas '{ENTER}'; Start-Sleep 3
  "elegir «ver lo que se guardó», ventana minimizada: $([W]::IsIconic($h)) adelante: $([W]::GetForegroundWindow() -eq $h)"
  [W]::ShowWindow($h, 6) | Out-Null; Start-Sleep 1; Clic $cx $cy; Start-Sleep 3
  "clic en el ícono, ventana minimizada: $([W]::IsIconic($h)) adelante: $([W]::GetForegroundWindow() -eq $h)"
  [W]::SetCursorPos(300, 300) | Out-Null
}

Seccion 'reposo'
Start-Sleep 5; Cpu $f 45
'sin la carpeta del buzón:'; Remove-Item -Recurse -Force C:\diag\home\buzon; Test-Path C:\diag\home\buzon; Cpu $f 10

Seccion 'se reinicia el Explorador'
Stop-Process -Name explorer -Force; Start-Sleep 1; "icono: $(Icono $f)"; Start-Sleep 7
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe; Start-Sleep 6 }
"icono después: $(Icono $f)"; Captura '10-explorador-nuevo'

Seccion 'el símbolo & en el texto del ícono'
Stop-Process -Name nada -ErrorAction SilentlyContinue
$p2 = Start-Process $probar -ArgumentList 'residente C:\diag\home2' -PassThru -RedirectStandardOutput C:\diag\sal\residente.txt -WindowStyle Hidden
Start-Sleep 4
Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -ErrorAction SilentlyContinue | ForEach-Object { $x = Get-ItemProperty $_.PSPath; if ($x.ExecutablePath -match 'probar') { Set-ItemProperty $_.PSPath IsPromoted 1 -Type DWord } }
Start-Sleep 2; $i = Icono $p2.Id; "icono: $i"
$b = Buscar 'Botón dos' 5; "botón dos: $([bool]$b)"; if ($b) { $q = $b.Current.BoundingRectangle; Clic ([int]($q.X + 20)) ([int]($q.Y + 10)); Start-Sleep 1 }
if ($i) { $r = $i.Split(',') | ForEach-Object { [int]$_ }; Mover ([int](($r[0] + $r[2]) / 2)) ([int](($r[1] + $r[3]) / 2)); Captura '10b-textos'; Clic ([int](($r[0] + $r[2]) / 2)) ([int](($r[1] + $r[3]) / 2)) -Derecho; Start-Sleep 1; Captura '10c-menu'; Teclas '{DOWN}'; Teclas '{ENTER}' }
$p2.WaitForExit(40000) | Out-Null; Get-Content C:\diag\sal\residente.txt

Seccion 'salir desde el menú, y matar de golpe'
$i = Icono $f; $r = $i.Split(',') | ForEach-Object { [int]$_ }; Clic ([int](($r[0] + $r[2]) / 2)) ([int](($r[1] + $r[3]) / 2)) -Derecho; Start-Sleep 1; Teclas '{UP}'; Teclas '{ENTER}'; Start-Sleep 2
"queda: $(Fondo)"; Start-Process $exe -ArgumentList '--segundo-plano'; Start-Sleep 3; $f = Fondo; "otra vez: $f"
Stop-Process -Id $f -Force; Start-Sleep 1; Start-Process $exe -ArgumentList '--segundo-plano'; Start-Sleep 3; $f = Fondo; "después de matarlo: $f, icono $(Icono $f)"
$x = Start-Process $exe -ArgumentList '--segundo-plano' -PassThru -Wait; "uno de más sale con $($x.ExitCode)"

Seccion 'cerrar'
[W]::ShowWindow($h, 6) | Out-Null; Start-Sleep 1; Procesos
$t = Get-Date; $c = Start-Process $exe -ArgumentList '--cerrar' -PassThru; $c.WaitForExit(20000) | Out-Null
$t2 = Get-Date; $libre = $false; while (-not $libre -and ((Get-Date) - $t2).TotalSeconds -lt 10) { try { $s = [IO.File]::Open($exe, 'Open', 'ReadWrite', 'None'); $s.Close(); $libre = $true } catch { Start-Sleep -Milliseconds 10 } }
"el .exe quedó libre: $libre, $([math]::Round(((Get-Date) - $t2).TotalMilliseconds)) ms después"
"cerrar salió con $($c.ExitCode) en $([math]::Round(((Get-Date) - $t).TotalMilliseconds)) ms; quedan:"; Procesos
Start-Sleep 2; Captura '11-cerrado'
$c = Start-Process $exe -ArgumentList '--cerrar' -PassThru -Wait; "sin nada abierto: $($c.ExitCode)"
$x = Start-Process $exe -ArgumentList '--version' -PassThru -Wait -RedirectStandardOutput C:\diag\sal\version.txt; "version: $($x.ExitCode) $(Get-Content C:\diag\sal\version.txt)"

Seccion 'sacar'
& $probar sacar $exe
reg query 'HKCU\Software\Classes\Directory\shell\OrganizadorDeArchivos' 2>&1 | Out-String
if (Test-Path C:\diag\home\errores.log) { 'errores.log:'; Get-Content C:\diag\home\errores.log } else { 'sin errores anotados' }
Get-ChildItem -Recurse C:\diag\home | ForEach-Object FullName
Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1002; StartTime = (Get-Date).AddMinutes(-15) } -ErrorAction SilentlyContinue | ForEach-Object Message
exit 0
