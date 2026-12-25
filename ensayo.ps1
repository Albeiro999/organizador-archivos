$ErrorActionPreference = 'Continue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
Add-Type 'using System; using System.Runtime.InteropServices; public class Win { [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); }'
$exe = (Resolve-Path target\debug\examples\papelera.exe).Path
$d = Join-Path $env:USERPROFILE 'ensayo'
New-Item -ItemType Directory $d | Out-Null
$shell = New-Object -ComObject Shell.Application

function Papelera($filtro) {
  $p = $shell.NameSpace(10)
  foreach ($i in $p.Items()) {
    $de = $p.GetDetailsOf($i, 1)
    if ($de -like "*$filtro*") { "    papelera: $de\$($i.Name) $($i.Size)" }
  }
}
function Probar($que, [string[]]$archivos, $tecla = '{ESC}') {
  "== $que"
  $sal = "$env:TEMP\sal.log"; $err = "$env:TEMP\err.log"
  $p = Start-Process $exe ($archivos | ForEach-Object { '"' + $_ + '"' }) -PassThru -RedirectStandardOutput $sal -RedirectStandardError $err -NoNewWindow
  $fin = (Get-Date).AddSeconds(20)
  while (!$p.WaitForExit(300) -and (Get-Date) -lt $fin) {
    $c = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ProcessIdProperty, $p.Id)
    $v = [Windows.Automation.AutomationElement]::RootElement.FindFirst('Children', $c)
    if ($v) {
      Start-Sleep -Milliseconds 900
      $todo = $v.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)
      "  VENTANA «$($v.Current.Name)»: " + (($todo | ForEach-Object { $_.Current.Name } | Where-Object { $_ }) -join ' | ').Replace("`n", ' ')
      [void][Win]::SetForegroundWindow([IntPtr]$v.Current.NativeWindowHandle); Start-Sleep -Milliseconds 300
      [Windows.Forms.SendKeys]::SendWait($tecla); Start-Sleep -Milliseconds 700
    }
  }
  if (!$p.HasExited) { '  NO TERMINÓ'; $p.Kill() }
  Get-Content $err, $sal -Encoding utf8 | ForEach-Object { "  $_" }
}
function Lleno($ruta, $mb) {
  $b = New-Object byte[] (1MB); (New-Object Random).NextBytes($b)
  $f = [IO.File]::Create($ruta); 1..$mb | ForEach-Object { $f.Write($b, 0, $b.Length) }; $f.Close()
}


$flujo = (Resolve-Path target\debug\examples\flujo.exe).Path
function Flujo($que, [string[]]$raices) { "-- $que"; & $flujo $que @raices 2>&1 | ForEach-Object { "  $_" } }
function Hay3($c) { "  hay: " + ((Get-ChildItem $c -Recurse | Where-Object { !$_.PSIsContainer } | ForEach-Object { $_.FullName.Substring($c.Length) + '=' + (Get-Content $_.FullName -Raw) }) -join ' ; ').Replace("`r`n", '') }
function Nuevo($nombre) {
  $env:ORGANIZADOR_HOME = "$env:TEMP\org-$nombre"
  $script:f = "$d\carpeta de $nombre"
  New-Item -ItemType Directory "$f\Casa" | Out-Null
  'igual' | Set-Content "$f\Casa\a.pdf"
}

'== la misma carpeta escrita de muchas maneras'
Nuevo 'maneras'
$corto = (New-Object -ComObject Scripting.FileSystemObject).GetFolder($f).ShortPath
New-Item -ItemType Junction "$d\junta" -Target $f | Out-Null
subst S: $f
$todas = @($f, $f.ToUpper(), $corto, "\\?\$f", "$d\junta", 'S:\', ('\\localhost\' + $f.Replace(':', '$')))
$todas | ForEach-Object { "  $_ $(Test-Path -LiteralPath $_)" }
'* con un solo archivo'
Flujo apartar $todas; Flujo ver; Hay3 $f
'* con dos'
Copy-Item "$f\Casa\a.pdf" "$f\a (1).pdf"
Flujo apartar $todas; Flujo ver; Flujo mandar; Hay3 $f
'* de a dos maneras, cada vez'
foreach ($otra in $todas[1..6]) {
  Copy-Item "$f\Casa\a.pdf" "$f\a (1).pdf"
  "* $otra"; Flujo apartar @($otra, $f); Flujo mandar; Hay3 $f
}
subst S: /D

foreach ($como in 'junta', 'enlace', 'duro', 'red') {
  Nuevo $como; Copy-Item "$f\Casa\a.pdf" "$f\a (1).pdf"
  Flujo apartar $f | Out-Null
  $ap = "$f\Copias para revisar"
  Remove-Item "$f\Casa\a.pdf"
  switch ($como) {
    'junta' { Rename-Item "$ap\a (1).pdf" 'a.pdf'; Rename-Item "$ap\a.pdf" 'a (1).pdf'; Remove-Item "$f\Casa"; New-Item -ItemType Junction "$f\Casa" -Target $ap | Out-Null; New-Item -ItemType HardLink "$ap\a.pdf" -Target "$ap\a (1).pdf" | Out-Null }
    'enlace' { New-Item -ItemType SymbolicLink "$f\Casa\a.pdf" -Target "$ap\a (1).pdf" | Out-Null }
    'duro' { New-Item -ItemType HardLink "$f\Casa\a.pdf" -Target "$ap\a (1).pdf" | Out-Null }
    'red' { New-Item -ItemType SymbolicLink "$f\Casa\a.pdf" -Target ('\\localhost\' + "$ap\a (1).pdf".Replace(':', '$')) | Out-Null }
  }
  "== la que quedaba ahora es la misma: $como"
  "  se lee por el otro nombre: $((Get-Content "$f\Casa\a.pdf" -Raw).Trim())"
  Flujo ver; Flujo mandar; "  sigue: $(Test-Path "$ap\a (1).pdf")"
}

'== la que queda está en otro disco, que se desconecta'
Nuevo 'disco'
$vhd = "C:\otro.vhdx"
"create vdisk file=$vhd maximum=500 type=expandable`r`nselect vdisk file=$vhd`r`nattach vdisk" | Set-Content "$env:TEMP\dp.txt" -Encoding ascii
diskpart /s "$env:TEMP\dp.txt" | Out-Null; Start-Sleep 3
$disco = Get-Disk | Where-Object Location -eq $vhd
$disco | Initialize-Disk -PartitionStyle GPT
$parte = $disco | New-Partition -UseMaximumSize -AssignDriveLetter
$parte | Format-Volume -FileSystem NTFS -Confirm:$false | Out-Null
$l = "$($parte.DriveLetter):"
New-Item -ItemType Directory "$l\Casa" | Out-Null; Move-Item "$f\Casa\a.pdf" "$l\Casa\a.pdf"; Copy-Item "$l\Casa\a.pdf" "$f\a (1).pdf"
Flujo apartar @($f, "$l\"); Flujo ver
"select vdisk file=$vhd`r`ndetach vdisk" | Set-Content "$env:TEMP\dp.txt" -Encoding ascii; diskpart /s "$env:TEMP\dp.txt" | Out-Null; Start-Sleep 2
"  conectado: $(Test-Path "$l\Casa\a.pdf")"; Flujo mandar; Hay3 $f
"select vdisk file=$vhd`r`nattach vdisk" | Set-Content "$env:TEMP\dp.txt" -Encoding ascii; diskpart /s "$env:TEMP\dp.txt" | Out-Null; Start-Sleep 3
"  conectado: $(Test-Path "$l\Casa\a.pdf")"; Flujo mandar; Hay3 $f

'== la que queda está abierta en otro programa'
Nuevo 'abierta'; Copy-Item "$f\Casa\a.pdf" "$f\a (1).pdf"; Flujo apartar $f | Out-Null
$x = [IO.File]::Open("$f\Casa\a.pdf", 'Open', 'ReadWrite', 'None'); Flujo mandar; $x.Close(); Hay3 $f
$x = [IO.File]::Open("$f\Casa\a.pdf", 'Open', 'ReadWrite', 'ReadWrite'); Flujo mandar; $x.Close(); Hay3 $f
Flujo mandar; Hay3 $f

'== ruta de más de 260, ida y vuelta'
$largo = "$d\" + ('m' * 200) + '\' + ('n' * 100) + '.txt'
[void][IO.Directory]::CreateDirectory("\\?\$d\" + ('m' * 200)); [IO.File]::WriteAllText("\\?\$largo", 'x')
Probar "larga: $($largo.Length)" @($largo)
$i = $shell.NameSpace(10).Items() | Where-Object { $_.Name -like 'nnn*' } | Select-Object -First 1
"  en la Papelera: $($i.Name.Length) letras"; if ($i) { $i.InvokeVerb('undelete'); Start-Sleep 3 }; "  volvió: $([IO.File]::Exists("\\?\$largo"))"
exit 0
