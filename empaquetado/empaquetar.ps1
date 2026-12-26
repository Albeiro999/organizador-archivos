<#
.SYNOPSIS
  Arma en Windows todo lo que se publica: el instalador, la versión portable y las sumas.

.DESCRIPTION
  Compila los dos programas, revisa que anden en un Windows recién instalado, junta las licencias
  y deja en -Salida: Organizador-Setup.exe, Organizador-portable.zip y SHA256SUMS.txt.
  Necesita Rust, las herramientas de C++ de Visual Studio, Inno Setup 6.7 o más nuevo y
  cargo-about.

.EXAMPLE
  empaquetado\empaquetar.ps1 -Salida dist
#>
param(
  [Parameter(Mandatory)][string]$Salida,
  # Además, un instalador igual pero que dice ser la versión 1.9.0, para probar la actualización.
  [string]$Anterior
)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

function Correr([string]$Programa, [string[]]$Argumentos) {
  & $Programa @Argumentos | Out-Host
  if ($LASTEXITCODE) { throw "$Programa terminó con el código $LASTEXITCODE" }
}

# Siempre en una carpeta nueva: nunca se mezcla con lo de otra vez.
if (Test-Path $Salida) { throw "Ya existe $Salida. Borrala o elegí otra." }
$Salida = (New-Item -ItemType Directory $Salida).FullName
$Origen = Join-Path ([IO.Path]::GetTempPath()) "organizador-$([guid]::NewGuid())"
New-Item -ItemType Directory $Origen | Out-Null

$datos = cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'No se pudo leer la versión.' }
$version = ($datos.packages | Where-Object name -EQ 'organizador-gui').version
"Versión $version"

# ----- Los programas -----

Correr cargo @('build', '--release', '--locked', '-p', 'organizador-gui', '-p', 'ordenar')
$compilado = Join-Path $datos.target_directory 'release'

# Con esto adentro no hace falta que la persona instale nada más. Si falta, no abre.
$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * `
  -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' | Select-Object -Last 1
if (-not $vs) { throw 'No se encontró dumpbin.exe.' }
foreach ($exe in 'organizador.exe', 'ordenar.exe') {
  $ruta = Join-Path $compilado $exe
  $dependencias = & $vs /nologo /dependents $ruta
  if ($LASTEXITCODE -or -not ($dependencias -match 'KERNEL32')) { throw "No se pudo revisar $exe." }
  $sobran = $dependencias -match 'VCRUNTIME|MSVCP|UCRTBASE|api-ms-win-crt'
  if ($sobran) { throw "$exe depende del runtime de C: $($sobran.Trim() -join ', ')" }
  $v = (Get-Item $ruta).VersionInfo
  if ($v.ProductVersion -ne $version -or -not $v.CompanyName -or -not $v.LegalCopyright) {
    throw "$exe no tiene bien los datos de versión: $v"
  }
  Copy-Item $ruta $Origen
}

# ----- Las licencias -----

Copy-Item LICENSE (Join-Path $Origen 'LICENCIA.txt')
$licencias = Join-Path $Origen 'LICENCIAS-DE-TERCEROS.txt'
Correr cargo @('about', 'generate', '--workspace', '--locked', '--fail', '-o', $licencias,
  'empaquetado/licencias.hbs')
# Las letras no son bibliotecas: van aparte, cada una con su licencia al lado.
foreach ($letra in Get-ChildItem crates/organizador-gui/assets -Recurse -Include *.ttf, *.otf) {
  $licencia = Join-Path $letra.DirectoryName "$($letra.BaseName)-OFL.txt"
  if (-not (Test-Path $licencia)) { throw "La letra $($letra.Name) no tiene su licencia al lado." }
  $texto = "`n$('=' * 80)`nLetra $($letra.BaseName)`n$('-' * 80)`n`n" + (Get-Content -Raw -Encoding utf8 $licencia)
  [IO.File]::AppendAllText($licencias, $texto)
}

# ----- El instalador -----

$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6", "$env:ProgramFiles\Inno Setup 6",
  "$env:LOCALAPPDATA\Programs\Inno Setup 6" |
  ForEach-Object { Join-Path $_ 'ISCC.exe' } | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'No está Inno Setup 6.' }
Correr $iscc @('/Qp', "/DVersion=$version", "/DOrigen=$Origen", "/O$Salida", 'empaquetado\organizador.iss')
if ($Anterior) {
  $Anterior = (New-Item -ItemType Directory -Force $Anterior).FullName
  # Con un poco de más al final los programas andan igual, y se nota si la actualización los cambió.
  $viejo = "$Origen-viejo"
  Copy-Item -Recurse $Origen $viejo
  foreach ($exe in Get-ChildItem $viejo -Filter *.exe) { [IO.File]::AppendAllText($exe.FullName, 'versión anterior') }
  Correr $iscc @('/Q', '/DVersion=1.9.0', "/DOrigen=$viejo", "/O$Anterior", 'empaquetado\organizador.iss')
  Remove-Item -Recurse -LiteralPath $viejo
}

# ----- La versión portable y las sumas -----

Copy-Item empaquetado/LEEME.txt $Origen
Compress-Archive (Join-Path $Origen '*') (Join-Path $Salida 'Organizador-portable.zip')
$sumas = Get-ChildItem $Salida -File | Sort-Object Name | ForEach-Object {
  "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower())  $($_.Name)`n"
}
[IO.File]::WriteAllText((Join-Path $Salida 'SHA256SUMS.txt'), -join $sumas)
Remove-Item -Recurse -LiteralPath $Origen
Get-ChildItem $Salida | Format-Table Name, Length | Out-Host
