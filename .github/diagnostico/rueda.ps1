$ErrorActionPreference = 'Continue'
. $PSScriptRoot/comun.ps1
New-Item -ItemType Directory -Force C:\diag\sal, C:\diag\Programa | Out-Null
Copy-Item bin\organizador.exe C:\diag\Programa\; $exe = 'C:\diag\Programa\organizador.exe'
$env:ORGANIZADOR_HOME = 'C:\diag\home'; Preparar-Equipo; "medida $([W]::Medir(1920, 1080))"
Seccion 'miles de miniaturas y la rueda'
Add-Type -AssemblyName System.Drawing
$d = 'C:\diag\fotos'; New-Item -ItemType Directory -Force $d | Out-Null
$b = New-Object System.Drawing.Bitmap 1600, 1200; $g = [System.Drawing.Graphics]::FromImage($b); foreach ($k in 1..400) { $g.FillEllipse((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(($k * 7) % 255, ($k * 31) % 255, ($k * 53) % 255))), ($k * 37) % 1500, ($k * 91) % 1100, 160, 160) }
$b.Save("$d\foto 0001.jpg", [System.Drawing.Imaging.ImageFormat]::Jpeg); foreach ($k in 2..3000) { Copy-Item "$d\foto 0001.jpg" ("$d\foto {0:0000}.jpg" -f $k) }
$v = Start-Process $exe -ArgumentList "`"$d`"" -PassThru; $h = Esperar-Ventana; Start-Sleep 4
$q = (Encontrar $h '^Buscar un archivo').Current.BoundingRectangle; "lista en $q"; Mover ([int]($q.X + 200)) ([int]($q.Y + 200)); Captura '60-antes'; Memoria $v.Id
$pico = 0; foreach ($r in 1..6) { foreach ($k in 1..60) { [W]::mouse_event(0x800, 0, 0, [uint32]4294967176, 0); Start-Sleep -Milliseconds 20 }; Start-Sleep 1; $p = (Get-Process -Id $v.Id); if ($p.PrivateMemorySize64 -gt $pico) { $pico = $p.PrivateMemorySize64 }; "  vuelta $r`: privada $([int]($p.PrivateMemorySize64 / 1MB)) MB, cpu $([int]$p.TotalProcessorTime.TotalMilliseconds) ms, primera «$((Hijos $h | Where-Object { $_.Current.Name -match '^foto \d+.jpg$' } | Select-Object -First 1).Current.Name)»" }
Start-Sleep 2; Captura '61-despues'; Memoria $v.Id; Cpu $v.Id 5; Cerrar $h $v
exit 0
