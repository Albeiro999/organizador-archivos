$P = 'C:\Users\Public'
$Uno = "$P\b\ensayo-uno\Organizador-Setup.exe"; $Dos = "$P\b\ensayo-dos\Organizador-Setup.exe"
$Prog = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs\Organizador de archivos'
$Exe = "$Prog\organizador.exe"
$Id = 'OrganizadorDeArchivos'
function Ver { "$(Get-Date -Format HH:mm:ss) $args" }
function Mut([string]$n) { $m = $null; $h = [Threading.Mutex]::TryOpenExisting("$Id.$n", [ref]$m); if ($m) { $m.Dispose() }; $h }
function Correr([string]$c, [string[]]$a) {
  $p = Start-Process $c -ArgumentList $a -PassThru; $null = $p.Handle
  if (-not $p.WaitForExit(90000)) { $p.Kill(); return 'NO TERMINÓ' }
  $p.ExitCode
}
function Instalar([string]$c, [string]$log, [string[]]$mas = @()) { Correr $c (@('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=$P\$log.log") + $mas) }
function Estado([string]$t) {
  Ver "--- $t"
  "ventana=$(Mut 'Ventana') segundo=$(Mut 'SegundoPlano')"
  Get-Process organizador -ErrorAction SilentlyContinue | ForEach-Object { "  proceso $($_.Path) $($_.FileVersion)" }
  if (Test-Path $Exe) { "  versión: $((Get-Item $Exe).VersionInfo.ProductVersion)" }
  foreach ($k in 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run', "HKCU:\Software\Classes\Directory\shell\$Id\command", "HKCU:\Software\Classes\Directory\Background\shell\$Id\command") {
    if (Test-Path $k) { $i = Get-Item $k; foreach ($n in $i.GetValueNames()) { if ("$($i.GetValue($n))" -match 'organizador') { "  $($k.Substring(6)) [$n] = $($i.GetValue($n))" } } }
  }
  foreach ($d in 'Desktop', 'Programs') { Get-ChildItem ([Environment]::GetFolderPath($d)) -Filter 'Organizador*' | ForEach-Object { "  $($_.FullName) -> $((New-Object -ComObject WScript.Shell).CreateShortcut($_.FullName).TargetPath)" } }
}
function Foto([string]$n) {
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $z = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $f = [System.Drawing.Bitmap]::new($z.Width, $z.Height); $g = [System.Drawing.Graphics]::FromImage($f)
  $g.CopyFromScreen($z.Location, [System.Drawing.Point]::Empty, $z.Size); $f.Save("$P\$n.png")
}
function Usar([string]$quien) {
  $datos = "$env:USERPROFILE\.organizador"; $c = Join-Path $env:USERPROFILE 'Descargas Ñ'
  New-Item -ItemType Directory -Force $c, $datos | Out-Null
  foreach ($a in 'foto.jpg', 'año.pdf', 'nota.txt') { Set-Content "$c\$a" 'x' }
  Estado "$quien antes"
  Ver "instalar uno -> $(Instalar $Uno "$quien-uno")"
  & "$Prog\ordenar.exe" $c --aplicar; "ordenar $LASTEXITCODE"
  @{ carpetas = @(@{ ruta = $c; activa = $true; cuidado = 'avisar' }) } | ConvertTo-Json -Depth 4 | Set-Content "$datos\automatico.json"
  Start-Process $Exe; Start-Sleep 8
  Estado "$quien con la ventana abierta (tiene que haber puesto en marcha el automático)"
  $h = @(Get-ChildItem "$datos\historial" -File).Count
  $aj = Get-Content -Raw "$datos\automatico.json"
  Ver "instalar dos, con todo abierto -> $(Instalar $Dos "$quien-dos")"
  Start-Sleep 3
  Estado "$quien actualizado"
  "historial igual: $(@(Get-ChildItem "$datos\historial" -File).Count -eq $h); automático igual: $((Get-Content -Raw "$datos\automatico.json") -eq $aj)"
  Start-Process $Exe; Start-Sleep 5
  Estado "$quien abierto de nuevo"
  Ver "instalar dos encima -> $(Instalar $Dos "$quien-tres")"; Start-Sleep 2; Estado "$quien reinstalado"
  # La terminal esperando una respuesta, con el .exe en uso.
  $i = [Diagnostics.ProcessStartInfo]::new("$Prog\ordenar.exe"); $i.RedirectStandardInput = $true; $i.UseShellExecute = $false
  $t = [Diagnostics.Process]::Start($i); Start-Sleep 2
  "terminal andando: $(-not $t.HasExited)"
  Ver "instalar uno (más viejo) con la terminal en uso -> $(Instalar $Uno "$quien-terminal")"
  "terminal andando: $(-not $t.HasExited)"; if (-not $t.HasExited) { $t.Kill() }
  Start-Sleep 2; Estado "$quien atrasado"
  Ver "desinstalar -> $(Correr "$Prog\unins000.exe" '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')"; Start-Sleep 3
  Estado "$quien desinstalado"
  "queda la carpeta: $(Test-Path $Prog)"
  Get-ChildItem -Recurse -Name $datos
  "== registro que nombra al programa"
  reg query HKCU /f Organizador /s | Where-Object { $_ }
}
