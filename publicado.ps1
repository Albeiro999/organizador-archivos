$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
New-Item -ItemType Directory capturas, bajado | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Foto([string]$n) {
  $z = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $f = [System.Drawing.Bitmap]::new($z.Width, $z.Height); $l = [System.Drawing.Graphics]::FromImage($f)
  $l.CopyFromScreen($z.Location, [System.Drawing.Point]::Empty, $z.Size); $f.Save("$PWD\capturas\$n.png"); $l.Dispose(); $f.Dispose()
}
(New-Object -ComObject Shell.Application).MinimizeAll()
$Exe = "$env:LOCALAPPDATA\Programs\Organizador de archivos\organizador.exe"
$Datos = "$env:USERPROFILE\.organizador"
function Instalar($Cual) {
  $p = Start-Process $Cual '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -PassThru; $null = $p.Handle
  if (-not $p.WaitForExit(120000)) { throw 'No terminó' }; $p.ExitCode
}
function Abrir([string]$Foto) {
  New-Item -ItemType Directory -Force $Datos | Out-Null
  '{"avisar_versiones":true,"ultima_consulta":1000}' | Set-Content "$Datos\ajustes.json"
  $antes = (Get-Item "$Datos\ajustes.json").LastWriteTime
  Start-Process $Exe; Start-Sleep 15; Foto $Foto
  $c = Start-Process $Exe '--cerrar' -PassThru; $null = $c.Handle; $c.WaitForExit(20000) | Out-Null
  "ajustes después: $(Get-Content "$Datos\ajustes.json" -Raw)"
  if (Test-Path "$Datos\errores.log") { "errores: $(Get-Content "$Datos\errores.log" -Raw)" }
}
$base = 'https://github.com/Albeiro999/organizador-archivos/releases/latest/download'
foreach ($a in 'Organizador-Setup.exe', 'Organizador-portable.zip', 'SHA256SUMS.txt') { Invoke-WebRequest "$base/$a" -OutFile "bajado\$a" }
foreach ($l in Get-Content bajado\SHA256SUMS.txt) {
  $suma, $a = $l -split '\s+\*?', 2
  "$a $((Get-Item "bajado\$a").Length) $(if ((Get-FileHash "bajado\$a").Hash -eq $suma) { 'bien' } else { 'MAL' })"
}
"== La 1.9.0 de prueba tiene que avisar que salió otra"
"instala: $(Instalar (Resolve-Path anterior\Organizador-Setup.exe).Path)"
"versión instalada: $((Get-Item $Exe).VersionInfo.ProductVersion)"
Abrir 'aviso-1.9.0'
"== Actualizar con lo que se bajó del enlace público"
"instala: $(Instalar (Resolve-Path bajado\Organizador-Setup.exe).Path)"
"versión instalada: $((Get-Item $Exe).VersionInfo.ProductVersion)"
Abrir 'publicada-2.0.0'
$firma = Get-AuthenticodeSignature bajado\Organizador-Setup.exe; "firma: $($firma.Status)"
"== Windows Defender"
$mp = "$env:ProgramFiles\Windows Defender\MpCmdRun.exe"
if (Test-Path $mp) {
  & $mp -SignatureUpdate | Select-Object -Last 2
  try { $e = Get-MpComputerStatus; "firmas de virus: $($e.AntivirusSignatureVersion) del $($e.AntivirusSignatureLastUpdated)" } catch { "estado: $_" }
  foreach ($q in (Resolve-Path bajado).Path, (Split-Path $Exe)) {
    & $mp -Scan -ScanType 3 -File $q -DisableRemediation | Select-Object -Last 3
    "revisado $q -> $LASTEXITCODE (0 es que no encontró nada)"
  }
} else { 'no está' }
exit 0
