$ErrorActionPreference = 'Continue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct NII { public uint cb; public IntPtr hWnd; public uint uID; public Guid g; }
  delegate bool P(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(P p, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(uint f, out uint p, out uint m);
  [DllImport("user32.dll")] static extern int QueryDisplayConfig(uint f, ref uint p, byte[] ps, ref uint m, byte[] ms, IntPtr t);
  [DllImport("user32.dll")] static extern int DisplayConfigGetDeviceInfo(byte[] b);
  [DllImport("user32.dll")] static extern int DisplayConfigSetDeviceInfo(byte[] b);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern bool EnumDisplaySettings(string d, int n, byte[] m);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int ChangeDisplaySettings(byte[] m, uint f);
  static byte[] Cab(int tipo, int largo) { uint p, m; GetDisplayConfigBufferSizes(2, out p, out m); var ps = new byte[72 * p]; var ms = new byte[64 * m];
    QueryDisplayConfig(2, ref p, ps, ref m, ms, IntPtr.Zero); var b = new byte[largo];
    BitConverter.GetBytes(tipo).CopyTo(b, 0); BitConverter.GetBytes(largo).CopyTo(b, 4); Array.Copy(ps, 0, b, 8, 12); return b; }
  static int[] E = { 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500 };
  public static string Escalas() { var b = Cab(-3, 32); int r = DisplayConfigGetDeviceInfo(b); int mi = BitConverter.ToInt32(b, 20), cu = BitConverter.ToInt32(b, 24), ma = BitConverter.ToInt32(b, 28);
    return "r=" + r + " min=" + mi + " actual=" + cu + " max=" + ma + (r == 0 ? " o sea " + E[cu - mi] + " % (hasta " + E[Math.Min(E.Length - 1, ma - mi)] + " %)" : ""); }
  public static string Escalar(int por) { var b = Cab(-3, 32); if (DisplayConfigGetDeviceInfo(b) != 0) return "no se puede"; int mi = BitConverter.ToInt32(b, 20);
    var s = Cab(-4, 24); BitConverter.GetBytes(Array.IndexOf(E, por) + mi).CopyTo(s, 20); return DisplayConfigSetDeviceInfo(s) + " " + Escalas(); }
  // DEVMODEW: 220 bytes; dmSize en 68, dmFields en 72, ancho en 172, alto en 176.
  public static string Modos() { var v = new SortedSet<string>(); for (int i = 0; ; i++) { var m = new byte[220]; m[68] = 220; if (!EnumDisplaySettings(null, i, m)) break; v.Add(BitConverter.ToInt32(m, 172) + "x" + BitConverter.ToInt32(m, 176)); } return string.Join(" ", v); }
  public static int[] Medida() { var m = new byte[220]; m[68] = 220; EnumDisplaySettings(null, -1, m); return new[] { BitConverter.ToInt32(m, 172), BitConverter.ToInt32(m, 176) }; }
  public static int Medir(int w, int h) { var m = new byte[220]; m[68] = 220; EnumDisplaySettings(null, -1, m); BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettings(m, 0); }
  [DllImport("shell32.dll")] static extern int Shell_NotifyIconGetRect(ref NII n, out RECT r);
  public static string Icono(IntPtr h) {
    for (uint i = 1; i < 12; i++) { var n = new NII { hWnd = h, uID = i }; n.cb = (uint)Marshal.SizeOf(n); RECT r;
      if (Shell_NotifyIconGetRect(ref n, out r) == 0) return r.L + "," + r.T + "," + r.R + "," + r.B; }
    return ""; }
  public static List<IntPtr> De(int pid) { var v = new List<IntPtr>(); EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (pid == 0 || p == pid) v.Add(h); return true; }, IntPtr.Zero); return v; }
  public static string Clase(IntPtr h) { var s = new StringBuilder(200); GetClassName(h, s, 200); return s.ToString(); }
  public static string Texto(IntPtr h) { var s = new StringBuilder(200); GetWindowText(h, s, 200); return s.ToString(); }
}
'@
[W]::SetThreadDpiAwarenessContext([IntPtr]-4) | Out-Null
function Seccion($t) { "`n===== $t ($(Get-Date -Format HH:mm:ss))" }
function Captura($n) {
  [W]::SetThreadDpiAwarenessContext([IntPtr]-4) | Out-Null
  $b = [W]::Medida()
  $i = New-Object System.Drawing.Bitmap $b[0], $b[1]
  [System.Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size)
  $i.Save("C:\diag\sal\$n.png")
}
function Clic($x, $y, [switch]$Derecho) {
  [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 400
  if ($Derecho) { [W]::mouse_event(8, 0, 0, 0, 0); [W]::mouse_event(16, 0, 0, 0, 0) } else { [W]::mouse_event(2, 0, 0, 0, 0); [W]::mouse_event(4, 0, 0, 0, 0) }
}
function Mover($x, $y) { [W]::SetCursorPos($x - 6, $y - 3) | Out-Null; foreach ($k in 1..6) { [W]::mouse_event(1, 1, 1, 0, 0); Start-Sleep -Milliseconds 60 }; [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 1500 }
function Tecla-Win($k) { [W]::keybd_event(0x5B, 0, 0, 0); [W]::keybd_event($k, 0, 0, 0); [W]::keybd_event($k, 0, 2, 0); [W]::keybd_event(0x5B, 0, 2, 0) }
function Teclas($t) { [System.Windows.Forms.SendKeys]::SendWait($t); Start-Sleep -Milliseconds 700 }
function Procesos { Get-CimInstance Win32_Process -Filter "Name='organizador.exe'" | ForEach-Object { "  pid $($_.ProcessId): $($_.CommandLine)" } }
function Fondo { (Get-CimInstance Win32_Process -Filter "Name='organizador.exe'" | Where-Object { $_.CommandLine -match 'segundo-plano' } | Select-Object -First 1).ProcessId }
function Ventanas { [W]::De(0) | Where-Object { [W]::Texto($_) -eq 'Organizador de archivos' -and [W]::IsWindowVisible($_) } }
function Icono($p) { foreach ($h in [W]::De($p)) { if ([W]::Clase($h) -eq 'tray_icon_app') { return [W]::Icono($h) } } }
function Buscar($nombre, $segundos = 10) {
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $nombre
  $fin = (Get-Date).AddSeconds($segundos)
  do {
    foreach ($w in @([W]::FindWindow('Windows.UI.Core.CoreWindow', 'New notification'), [W]::FindWindow('Windows.UI.Core.CoreWindow', 'Notification Center'), [W]::FindWindow('Windows.UI.Core.CoreWindow', 'Action center'), [W]::FindWindow('#32768', [NullString]::Value)) + @([W]::De(0) | Where-Object { [W]::IsWindowVisible($_) -and [W]::Clase($_) -match 'CoreWindow|32768|ControlCenter|XamlExplorer' })) {
      if ($w -eq [IntPtr]::Zero) { continue }
      try { $e = [System.Windows.Automation.AutomationElement]::FromHandle($w).FindFirst('Descendants', $c) } catch { $e = $null }
      if ($e) { return $e }
    }
    Start-Sleep -Milliseconds 300
  } while ((Get-Date) -lt $fin)
}
function Leer-Ventana($h) {
  $e = [System.Windows.Automation.AutomationElement]::FromHandle($h)
  $e.FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { "    [$($_.Current.ControlType.ProgrammaticName)] $($_.Current.Name)" } | Where-Object { $_ -notmatch '\] $' }
}
function Cpu($p, $s) {
  $a = Get-Process -Id $p; $c = $a.TotalProcessorTime.TotalMilliseconds
  $h = { (Get-CimInstance Win32_PerfRawData_PerfProc_Thread -Filter "IDProcess=$p" | Measure-Object ContextSwitchesPersec -Sum).Sum }
  $x = & $h; Start-Sleep $s; $a.Refresh(); $y = & $h
  "  en $s s: cpu $([math]::Round($a.TotalProcessorTime.TotalMilliseconds - $c, 1)) ms, despertares $($y - $x), memoria $([math]::Round($a.WorkingSet64/1MB,1)) MB (privada $([math]::Round($a.PrivateMemorySize64/1MB,1)) MB), hilos $($a.Threads.Count), manijas $($a.HandleCount)"
}


$AE = [System.Windows.Automation.AutomationElement]
function Hijos($h) { $AE::FromHandle($h).FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition) }
# Lo que haría un lector de pantalla: buscar por nombre y apretar, sin mouse ni teclado.
function Encontrar($h, $patron, $segundos = 15) {
  $fin = (Get-Date).AddSeconds($segundos)
  do { $e = Hijos $h | Where-Object { $_.Current.Name -match $patron -and $_.Current.IsEnabled } | Select-Object -First 1; if ($e) { return $e }; Start-Sleep -Milliseconds 200 } while ((Get-Date) -lt $fin)
}
function Apretar($h, $patron, $segundos = 15) {
  $e = Encontrar $h $patron $segundos
  if (-not $e) { "  NO ESTÁ «$patron»"; return }
  $n = $e.Current.Name; $t = $e.Current.ControlType.ProgrammaticName
  foreach ($p in [System.Windows.Automation.InvokePattern]::Pattern, [System.Windows.Automation.SelectionItemPattern]::Pattern, [System.Windows.Automation.TogglePattern]::Pattern) {
    $x = $null; if ($e.TryGetCurrentPattern($p, [ref]$x)) { if ($x.Invoke) { $x.Invoke() } elseif ($x.Select) { $x.Select() } else { $x.Toggle() }; "  apretado «$n» ($t, $($p.ProgrammaticName))"; return }
  }
  $x = $null; if ($e.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$x)) { $x.Expand(); "  abierto «$n»"; return }
  "  «$n» ($t) NO SE PUEDE APRETAR"
}
function Esperar-Ventana($s = 40) { $t = Get-Date; while (-not (Ventanas) -and ((Get-Date) - $t).TotalSeconds -lt $s) { Start-Sleep -Milliseconds 20 }; @(Ventanas)[0] }
function Memoria($p) { $a = Get-Process -Id $p; "memoria $([math]::Round($a.WorkingSet64/1MB,1)) MB, privada $([math]::Round($a.PrivateMemorySize64/1MB,1)) MB, pico $([math]::Round($a.PeakWorkingSet64/1MB,1)) MB" }
function Cerrar($h, $p) { [W]::PostMessage($h, 0x10, 0, 0) | Out-Null; if (-not $p.WaitForExit(15000)) { 'NO SE CIERRA'; $p.Kill() } }
function Preparar-Equipo {
  Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer EnableAutoTray 0 -Type DWord
  New-Item -Force HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE | Out-Null
  Set-ItemProperty HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE DisablePrivacyExperience 1 -Type DWord
  Get-Process WWAHost, CloudExperienceHost*, UserOOBE*, SystemSettings, FirstLogonAnim*, msoobe, ServerManager, mmc -ErrorAction SilentlyContinue | ForEach-Object { "  cierro $($_.Name)"; $_ | Stop-Process -Force }
  Stop-Process -Name explorer -Force; Start-Sleep 5; if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe; Start-Sleep 4 }
  Get-Process wsl, StartMenuExperienceHost -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1; (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
}
