# Samples the Windows desktop for visible console windows, new top-level windows, foreground-window changes and
# git-family process starts, and writes JSON lines to -Out until the file given by -StopFile exists.
param([Parameter(Mandatory)][string]$Out, [Parameter(Mandatory)][string]$StopFile)
Add-Type -TypeDefinition @"
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  public static List<string> Visible() {
    var r = new List<string>();
    EnumWindows((h, l) => { if (IsWindowVisible(h)) { r.Add(Describe(h)); } return true; }, IntPtr.Zero);
    return r;
  }
  public static string Describe(IntPtr h) {
    var c = new StringBuilder(256); GetClassName(h, c, 256); var t = new StringBuilder(256); GetWindowText(h, t, 256);
    uint pid; GetWindowThreadProcessId(h, out pid);
    return h.ToInt64() + "\t" + c + "\t" + pid + "\t" + t;
  }
}
"@
function Log($kind, $o) { $o['kind'] = $kind; $o['t'] = [DateTime]::UtcNow.ToString('o'); ($o | ConvertTo-Json -Compress) | Add-Content -Path $Out -Encoding utf8 }
function ProcName($procId) { try { (Get-Process -Id $procId -ErrorAction Stop).ProcessName } catch { '?' } }
Set-Content -Path $Out -Value '' -Encoding utf8
$traceOk = $true
try {
  Register-CimIndicationEvent -Query "SELECT * FROM Win32_ProcessStartTrace" -SourceIdentifier 'ps' -ErrorAction Stop | Out-Null
} catch { $traceOk = $false; Log 'info' @{ msg = "process start trace unavailable: $($_.Exception.Message)" } }
Log 'info' @{ msg = 'monitor started'; trace = $traceOk }
$seen = @{}
foreach ($d in [W]::Visible()) { $seen[$d.Split("`t")[0]] = 1 }
$lastFg = ''
while (-not (Test-Path $StopFile)) {
  foreach ($d in [W]::Visible()) {
    $p = $d.Split("`t"); if (-not $seen.ContainsKey($p[0])) { $seen[$p[0]] = 1; Log 'window' @{ hwnd = $p[0]; class = $p[1]; pid = [int]$p[2]; proc = (ProcName ([int]$p[2])); title = $p[3] } }
  }
  $fg = [W]::GetForegroundWindow(); if ($fg -ne [IntPtr]::Zero) {
    $d = [W]::Describe($fg); if ($d -ne $lastFg) { $lastFg = $d; $p = $d.Split("`t"); Log 'foreground' @{ hwnd = $p[0]; class = $p[1]; pid = [int]$p[2]; proc = (ProcName ([int]$p[2])); title = $p[3] } }
  }
  if ($traceOk) { foreach ($e in @(Get-Event -SourceIdentifier 'ps' -ErrorAction SilentlyContinue)) { $n = $e.SourceEventArgs.NewEvent; Log 'process' @{ name = $n.ProcessName; pid = [int]$n.ProcessID; ppid = [int]$n.ParentProcessID }; Remove-Event -EventIdentifier $e.EventIdentifier } }
  Start-Sleep -Milliseconds 20
}
Log 'info' @{ msg = 'monitor stopped' }
