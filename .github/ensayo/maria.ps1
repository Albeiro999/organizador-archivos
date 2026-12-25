. $PSScriptRoot/comun.ps1
$clave = ConvertTo-SecureString 'Prueba!2026-xyz' -AsPlainText -Force
New-LocalUser 'María José Ñandú' -Password $clave | Out-Null
Add-LocalGroupMember -SID 'S-1-5-32-545' -Member 'María José Ñandú' -ErrorAction SilentlyContinue
Copy-Item $PSScriptRoot/comun.ps1 $P
@"
[Console]::OutputEncoding = [Text.Encoding]::UTF8
. $P\comun.ps1; whoami; "admin: `$(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators'))"; `$env:USERPROFILE; `$env:TEMP; Usar 'maria'
"@ | Set-Content "$P\maria.ps1" -Encoding utf8BOM
$cred = [pscredential]::new('.\María José Ñandú', $clave)
$q = Start-Process pwsh -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$P\maria.ps1" -Credential $cred -LoadUserProfile -UseNewEnvironment -WorkingDirectory $P -RedirectStandardOutput "$P\maria.txt" -RedirectStandardError "$P\maria-err.txt" -PassThru
if (-not $q.WaitForExit(420000)) { 'maria no terminó'; Foto 'maria-trabada' }
Get-Content "$P\maria.txt"; Get-Content "$P\maria-err.txt"
exit 0
