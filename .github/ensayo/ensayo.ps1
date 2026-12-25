. $PSScriptRoot/comun.ps1
$ErrorActionPreference = 'Continue'
[Environment]::OSVersion.VersionString
'== Datos'
Expand-Archive "$P\b\ensayo-uno\Organizador-portable.zip" "$P\portable"
Get-ChildItem -Recurse "$P\portable" | Format-Table Name, Length
foreach ($f in $Uno, "$P\portable\organizador.exe", "$P\portable\ordenar.exe") { (Get-Item $f).VersionInfo | Format-List *; (Get-AuthenticodeSignature $f).Status }
Copy-Item "$P\portable\LICENCIAS-DE-TERCEROS.txt" "$P\licencias.txt"
'== Antivirus'
Get-Service WinDefend -ErrorAction SilentlyContinue | Format-List Name, Status, StartType
$mp = Get-ChildItem "$env:ProgramData\Microsoft\Windows Defender\Platform\*\MpCmdRun.exe", "$env:ProgramFiles\Windows Defender\MpCmdRun.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
"$mp"
if ($mp) {
  Get-MpComputerStatus -ErrorAction SilentlyContinue | Format-List AMServiceEnabled, AntivirusEnabled, RealTimeProtectionEnabled, AntivirusSignatureVersion, AntivirusSignatureLastUpdated, AMProductVersion
  & $mp -SignatureUpdate; "firmas $LASTEXITCODE"
  Get-MpComputerStatus -ErrorAction SilentlyContinue | Format-List AntivirusSignatureVersion, AntivirusSignatureLastUpdated
  # Uno que tiene que detectar, para saber que de verdad mira.
  $e = 'X5O!P%@AP[4\PZX54(P^)7CC)7}' + '$EICAR-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*'
  [IO.File]::WriteAllText("$P\prueba-av.com", $e)
  foreach ($f in "$P\prueba-av.com", $Uno, "$P\b\ensayo-uno\Organizador-portable.zip", "$P\portable\organizador.exe", "$P\portable\ordenar.exe") {
    "-- $f"; & $mp -Scan -ScanType 3 -File $f -DisableRemediation; "código $LASTEXITCODE"
  }
  Remove-Item "$P\prueba-av.com" -ErrorAction SilentlyContinue
}
'== Escritorio en OneDrive'
Add-Type -Namespace X -Name K -MemberDefinition '[DllImport("shell32.dll", CharSet=CharSet.Unicode)] public static extern int SHSetKnownFolderPath(ref Guid id, uint f, IntPtr t, string p);'
$esc = [guid]'B4BFCC3A-DB2C-424C-B029-7FE99A87C641'; $doc = [guid]'FDD39AD0-238F-46AF-ADB4-6C85480369C7'
$one = "$env:USERPROFILE\OneDrive - María Ñu"; New-Item -ItemType Directory "$one\Escritorio", "$one\Documentos" | Out-Null
[X.K]::SHSetKnownFolderPath([ref]$esc, 0, [IntPtr]::Zero, "$one\Escritorio"); [X.K]::SHSetKnownFolderPath([ref]$doc, 0, [IntPtr]::Zero, "$one\Documentos")
[Environment]::GetFolderPath('Desktop')
Usar 'yo'
Foto 'yo-final'
'== Otra persona, sin permisos de administrador'
$clave = ConvertTo-SecureString 'Prueba!2026-xyz' -AsPlainText -Force
New-LocalUser 'María José Ñandú' -Password $clave | Out-Null
Add-LocalGroupMember -SID 'S-1-5-32-545' -Member 'María José Ñandú' -ErrorAction SilentlyContinue
Copy-Item $PSScriptRoot/comun.ps1 $P
". $P\comun.ps1; whoami; whoami /groups | Select-String 'Administra|Mandatory'; Usar 'maria'" | Set-Content "$P\maria.ps1" -Encoding utf8BOM
$cred = [pscredential]::new('.\María José Ñandú', $clave)
$p = Start-Process pwsh -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$P\maria.ps1" -Credential $cred -LoadUserProfile -WorkingDirectory $P -RedirectStandardOutput "$P\maria.txt" -RedirectStandardError "$P\maria-err.txt" -PassThru
if (-not $p.WaitForExit(420000)) { 'maria no terminó'; Foto 'maria-trabada' }
Get-Content "$P\maria.txt"; Get-Content "$P\maria-err.txt"
exit 0
