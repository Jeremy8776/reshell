# Gives the Windows taskbar back, and the icons on the desktop if Reshell has hidden them. Used by restore-taskbar.cmd.
# Needs nothing of Reshell.
# Switches off "Automatically hide the taskbar", the same as in Windows Settings, and gives the flashing of
# programs that ask for attention back as it was. For the icons it does the same as "Show desktop icons" in the menu of the
# desktop, View.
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
// The view of the desktop, through the documented interfaces. Only the entries of each one that are needed are named.
public static class Icons {
  [ComImport, Guid("85CB6900-4D95-11CF-960C-0080C7F4EE85"), InterfaceType(ComInterfaceType.InterfaceIsDual)]
  interface IShellWindows { void a(); void b(); void c(); void d(); void e(); void f(); void g(); void h();
    [return: MarshalAs(UnmanagedType.IDispatch)] object FindWindowSW([In] ref object place, [In] ref object root, int kind,
      out int window, int options); }
  [ComImport, Guid("6d5140c1-7436-11ce-8034-00aa006009fa"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IServiceProvider { [PreserveSig] int QueryService(ref Guid service, ref Guid kind, out IntPtr found); }
  delegate int QueryActiveShellView(IntPtr self, out IntPtr view);
  delegate int SetCurrentFolderFlags(IntPtr self, uint which, uint flags);
  static T Entry<T>(IntPtr p, int number) { return (T)(object)Marshal.GetDelegateForFunctionPointer(
    Marshal.ReadIntPtr(Marshal.ReadIntPtr(p), number * IntPtr.Size), typeof(T)); }
  public static void Show() {
    IShellWindows all = (IShellWindows)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("9BA05972-F6A8-11CF-A442-00A0C90A8F39")));
    object place = 0, root = null; int window; IntPtr browser, view, folder;
    IServiceProvider desktop = (IServiceProvider)all.FindWindowSW(ref place, ref root, 8, out window, 1);
    Guid top = new Guid("4C96BE40-915C-11CF-99D3-00AA004AE837"), shellBrowser = new Guid("000214E2-0000-0000-C000-000000000046");
    Marshal.ThrowExceptionForHR(desktop.QueryService(ref top, ref shellBrowser, out browser));
    Marshal.ThrowExceptionForHR(Entry<QueryActiveShellView>(browser, 15)(browser, out view));
    Guid folderView2 = new Guid("1af3a467-214f-4298-908e-06b03e0b39f9");
    Marshal.ThrowExceptionForHR(Marshal.QueryInterface(view, ref folderView2, out folder));
    // FWF_NOICONS off.
    Marshal.ThrowExceptionForHR(Entry<SetCurrentFolderFlags>(folder, 24)(folder, 0x1000, 0));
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
# Only when Reshell's note says that it has hidden them. The note goes once they are back.
function Restore-Icons([string]$Note) {
  if (-not (Test-Path -LiteralPath $Note)) { return }
  try {
    [Icons]::Show()
    Remove-Item -LiteralPath $Note
    Write-Host 'The icons on the desktop are back.'
  } catch {
    Write-Host 'The icons on the desktop are still hidden. Right-click the desktop, View, Show desktop icons.'
  }
}
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
foreach ($try in 1..20) {
  if ([Bar]::Show()) {
    $folder = if ($env:RESHELL_HOME) { $env:RESHELL_HOME } else { Join-Path $env:LOCALAPPDATA 'Reshell' }
    Restore-Flashing (Join-Path $folder 'taskbar-is-hidden.txt') 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'
    Write-Host 'The Windows taskbar is back.'
    Restore-Icons (Join-Path $folder 'desktop-icons-are-hidden.txt')
    exit 0
  }
  Start-Sleep -Milliseconds 500
}
exit 1
