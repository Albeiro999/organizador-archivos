$ErrorActionPreference = 'Continue'
. $PSScriptRoot/comun.ps1
New-Item -ItemType Directory -Force C:\diag\sal, C:\diag\Programa | Out-Null
Copy-Item bin\organizador.exe C:\diag\Programa\; Copy-Item bin\perder.exe C:\diag\Programa\
$env:RUST_BACKTRACE = 'full'
Preparar-Equipo; "medida $([W]::Medir(1920, 1080))"
foreach ($q in 'quieta', 'ordenando', 'quieta', 'ordenando') {
  $n++; Seccion "vez $n, $q"; $env:ORGANIZADOR_HOME = "C:\diag\home$n"
  $d = "C:\diag\cosas$n"; New-Item -ItemType Directory -Force $d | Out-Null; foreach ($k in 1..4000) { [IO.File]::WriteAllText("$d\cosa $k.pdf", "$k") }
  $v = Start-Process C:\diag\Programa\perder.exe -ArgumentList "`"$d`"" -PassThru -RedirectStandardError "C:\diag\sal\perder$n.txt"; $null = $v.Handle; $h = Esperar-Ventana; $t = Get-Date
  if ($q -eq 'ordenando') { Start-Sleep 5; $null = Encontrar $h '^Ordenar 4'; while (((Get-Date) - $t).TotalMilliseconds -lt 10800) { Start-Sleep -Milliseconds 20 }; Apretar $h '^Ordenar 4' }
  else { Start-Sleep 13; [W]::SetCursorPos(700, 500); [W]::SetCursorPos(720, 520) }
  Start-Sleep 8; "terminó $($v.HasExited) con $($v.ExitCode), ventanas $(@(Ventanas).Count), sueltos $(@([IO.Directory]::GetFiles($d)).Count), en total $(@(Get-ChildItem -Recurse -File $d).Count)"
  Captura "50-$n"; Get-Content "C:\diag\sal\perder$n.txt"
  if (!$v.HasExited) { Stop-Process -Id $v.Id -Force }; Start-Sleep 1
}
Get-WinEvent -FilterHashtable @{ LogName = 'Application'; StartTime = (Get-Date).AddMinutes(-15) } -ErrorAction SilentlyContinue | Where-Object { $_.Message -match 'perder' } | ForEach-Object Message
exit 0
