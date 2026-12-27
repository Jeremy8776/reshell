# Gives the Windows taskbar back. Used by restore-taskbar.cmd. Needs nothing of Reshell.
# Switches off "Automatically hide the taskbar", the same as in Windows Settings, and gives the flashing of
# programs that ask for attention back as it was.
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Bar {
  [StructLayout(LayoutKind.Sequential)]
  public struct Data { public int Size; public IntPtr Window; public int News; public int Edge;
    public int Left, Top, Right, Bottom; public IntPtr Value; }
  [DllImport("shell32.dll")] public static extern IntPtr SHAppBarMessage(int message, ref Data data);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr window, int message,
    IntPtr w, string l, int how, int wait, out IntPtr answer);
  // The taskbar reads its settings again.
  public static void Tell() { IntPtr a; SendMessageTimeoutW(new IntPtr(0xffff), 0x1a, IntPtr.Zero, "TraySettings", 2, 200, out a); }
  static Data New() { Data d = new Data(); d.Size = Marshal.SizeOf(typeof(Data)); return d; }
  static long State() { Data d = New(); return SHAppBarMessage(4, ref d).ToInt64(); }
  public static bool Show() {
    Data d = New();
    d.Window = FindWindowW("Shell_TrayWnd", null);
    if (d.Window == IntPtr.Zero) return false;
    if ((State() & 1) == 0) return true;
    d.Value = new IntPtr(State() & ~1L);
    SHAppBarMessage(10, ref d);
    return (State() & 1) == 0;
  }
}
'@
# "Show flashing on taskbar apps", which Reshell switches off while it hides the taskbar. Its note says what it was.
function Restore-Flashing([string]$Note, [string]$Key) {
  if (-not (Test-Path -LiteralPath $Note)) { return }
  $line = Get-Content -LiteralPath $Note | Where-Object { $_ -match '^TaskbarFlashing before: (none|\d+)\s*$' }
  if (-not $line) { return }
  $before = ($line -replace '^.*: ', '').Trim()
  $now = (Get-ItemProperty -LiteralPath $Key -Name TaskbarFlashing -ErrorAction SilentlyContinue).TaskbarFlashing
  if ($before -eq '0' -or $null -eq $now -or $now -ne 0) { return }
  if ($before -eq 'none') { Remove-ItemProperty -LiteralPath $Key -Name TaskbarFlashing }
  else { Set-ItemProperty -LiteralPath $Key -Name TaskbarFlashing -Value ([int]$before) -Type DWord }
  [Bar]::Tell()
}
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
foreach ($try in 1..20) {
  if ([Bar]::Show()) {
    $folder = if ($env:RESHELL_HOME) { $env:RESHELL_HOME } else { Join-Path $env:LOCALAPPDATA 'Reshell' }
    Restore-Flashing (Join-Path $folder 'taskbar-is-hidden.txt') 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'
    Write-Host 'The Windows taskbar is back.'
    exit 0
  }
  Start-Sleep -Milliseconds 500
}
exit 1
