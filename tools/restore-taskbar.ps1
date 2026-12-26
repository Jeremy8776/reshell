# Gives the Windows taskbar back. Used by restore-taskbar.cmd. Needs nothing of Reshell.
# Switches off "Automatically hide the taskbar", the same as in Windows Settings.
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Bar {
  [StructLayout(LayoutKind.Sequential)]
  public struct Data { public int Size; public IntPtr Window; public int News; public int Edge;
    public int Left, Top, Right, Bottom; public IntPtr Value; }
  [DllImport("shell32.dll")] public static extern IntPtr SHAppBarMessage(int message, ref Data data);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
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
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
foreach ($try in 1..20) {
  if ([Bar]::Show()) { Write-Host 'The Windows taskbar is back.'; exit 0 }
  Start-Sleep -Milliseconds 500
}
exit 1
