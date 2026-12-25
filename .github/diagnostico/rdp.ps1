# Escritorio remoto a esta misma máquina, con otra persona y al 200 %.
$ErrorActionPreference = 'Continue'
. $PSScriptRoot/comun.ps1
New-Item -ItemType Directory -Force C:\diag\sal, C:\diag\Programa | Out-Null
Copy-Item bin\organizador.exe C:\diag\Programa\; Copy-Item bin\perder.exe C:\diag\Programa\
$exe = 'C:\diag\Programa\organizador.exe'; $env:ORGANIZADOR_HOME = 'C:\diag\home'
Preparar-Equipo; "medida $([W]::Medir(1920, 1080))"

Seccion 'se pierde la placa de video'
$d = 'C:\diag\cosas'; New-Item -ItemType Directory -Force $d | Out-Null; foreach ($k in 1..12) { Set-Content "$d\cosa $k.pdf" "$k" }
foreach ($sin in $true, $false) {
  if ($sin) { $env:DIAG_SIN_ARREGLO = '1' } else { Remove-Item Env:DIAG_SIN_ARREGLO }
  $v = Start-Process C:\diag\Programa\perder.exe -ArgumentList "`"$d`"" -PassThru -RedirectStandardError "C:\diag\sal\perder-$sin.txt"; $h = Esperar-Ventana; Start-Sleep 5
  Start-Sleep 9; foreach ($p in 200, 400, 600, 800) { [W]::SetCursorPos($p, $p) | Out-Null; Start-Sleep -Milliseconds 700 }
  "sin el arreglo: $sin. Terminó: $($v.HasExited), ventanas $(@(Ventanas).Count)"; Get-Content "C:\diag\sal\perder-$sin.txt" | Select-Object -First 12
  Apretar (@(Ventanas)[0]) '^Historial' 4; Start-Sleep 3; Captura "30-placa-sin-arreglo-$sin"; if (-not $v.HasExited) { Cpu $v.Id 5 }
  Get-Process perder -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
}
if (Test-Path C:\diag\home\errores.log) { Get-Content C:\diag\home\errores.log }

Seccion 'escritorio remoto'
$clave = 'Prueba-' + [guid]::NewGuid().ToString('N').Substring(0, 12) + '!A'
net user persona $clave /add | Out-Null; net localgroup 'Remote Desktop Users' persona /add | Out-Null; net localgroup Administrators persona /add | Out-Null
Set-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Terminal Server' fDenyTSConnections 0
Set-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp' UserAuthentication 0
Enable-NetFirewallRule -DisplayGroup 'Remote Desktop' -ErrorAction SilentlyContinue
Start-Service TermService -ErrorAction SilentlyContinue; Get-Service TermService | Out-String
New-Item -Force 'HKCU:\Software\Microsoft\Terminal Server Client' | Out-Null; Set-ItemProperty 'HKCU:\Software\Microsoft\Terminal Server Client' AuthenticationLevelOverride 0 -Type DWord
New-Item -Force 'HKLM:\SOFTWARE\Policies\Microsoft\Windows NT\Terminal Services\Client' | Out-Null; Set-ItemProperty 'HKLM:\SOFTWARE\Policies\Microsoft\Windows NT\Terminal Services\Client' RedirectionWarningDialogVersion 1 -Type DWord
cmdkey /generic:TERMSRV/127.0.0.2 /user:persona /pass:$clave | Out-Null
Set-Content C:\diag\arranque.cmd "@echo off`r`nset ORGANIZADOR_HOME=C:\diag\home-remoto`r`nstart `"`" `"$exe`" `"$d`" 2> C:\diag\sal\remoto-err.txt"
New-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run' Diag -Value 'cmd /c C:\diag\arranque.cmd' -Force | Out-Null
Set-Content C:\diag\r.rdp "full address:s:127.0.0.2`r`nusername:s:persona`r`nscreen mode id:i:1`r`ndesktopwidth:i:1600`r`ndesktopheight:i:900`r`ndesktopscalefactor:i:200`r`nauthentication level:i:0`r`nprompt for credentials:i:0`r`nredirectclipboard:i:0`r`nredirectprinters:i:0`r`nsmart sizing:i:0`r`nwinposstr:s:0,1,0,0,1700,1000"
Start-Process mstsc -ArgumentList 'C:\diag\r.rdp'
foreach ($k in 1..9) { Start-Sleep 10; Captura "40-remoto-$k"; $p = Get-CimInstance Win32_Process -Filter "Name='organizador.exe'"; "  $k`: $(@($p).Count) organizador en sesión $($p.SessionId)"; if ($k -eq 3) { [W]::De(0) | Where-Object { [W]::IsWindowVisible($_) } | ForEach-Object { "    $([W]::Clase($_)) | $([W]::Texto($_))" } }; if ($p -and $k -gt 5) { break } }
query user
Get-Content C:\diag\sal\remoto-err.txt -ErrorAction SilentlyContinue
if ($p) {
  Seccion 'la misma sesión, desconectada y vuelta a conectar'
  $id = @($p)[0].ProcessId; Get-Process mstsc | Stop-Process -Force; Start-Sleep 5; Cpu $id 8; "sigue: $([bool](Get-Process -Id $id -ErrorAction SilentlyContinue))"
  Start-Process mstsc -ArgumentList 'C:\diag\r.rdp'; Start-Sleep 20; Captura '41-reconectada'; "sigue: $([bool](Get-Process -Id $id -ErrorAction SilentlyContinue))"; Cpu $id 8
  Seccion 'dos personas a la vez'
  $v = Start-Process $exe -PassThru; $h = Esperar-Ventana; Start-Sleep 3; "abrió también en esta sesión: $([bool]$h)"; Captura '42-dos-personas'
  $c = Start-Process $exe -ArgumentList '--cerrar' -PassThru -Wait; "--cerrar salió con $($c.ExitCode)"; Get-Process organizador -ErrorAction SilentlyContinue | ForEach-Object { "  queda $($_.Id) en la sesión $($_.SessionId)" }
}
foreach ($e in 'C:\diag\home', 'C:\diag\home-remoto') { if (Test-Path "$e\errores.log") { "$e`:"; Get-Content "$e\errores.log" } }
Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1002; StartTime = (Get-Date).AddMinutes(-15) } -ErrorAction SilentlyContinue | ForEach-Object Message
exit 0
