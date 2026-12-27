# Reads the titles of all windows and presses buttons from the outside, for the tests on a cloud
# computer. A press is a message to the button, so the mouse and the keyboard are not used.
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class SoniWindows
{
    public class Item { public IntPtr Handle; public uint Process; public string Title, Kind; }
    delegate bool Each(IntPtr h, IntPtr p);
    [DllImport("user32")] static extern bool EnumWindows(Each f, IntPtr p);
    [DllImport("user32")] static extern bool EnumChildWindows(IntPtr parent, Each f, IntPtr p);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
    [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr a, IntPtr b);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr a, string b, uint flags, uint ms, out IntPtr r);

    /// The visible windows with a title, or the visible parts of one window.
    public static List<Item> All(IntPtr parent)
    {
        List<Item> all = new List<Item>();
        Each add = delegate(IntPtr h, IntPtr p)
        {
            StringBuilder title = new StringBuilder(512), kind = new StringBuilder(256);
            GetWindowTextW(h, title, 512); GetClassNameW(h, kind, 256);
            if (IsWindowVisible(h) && (title.Length > 0 || parent != IntPtr.Zero)) { Item i = new Item(); GetWindowThreadProcessId(h, out i.Process); i.Handle = h; i.Title = title.ToString(); i.Kind = kind.ToString(); all.Add(i); }
            return true;
        };
        if (parent == IntPtr.Zero) EnumWindows(add, IntPtr.Zero); else EnumChildWindows(parent, add, IntPtr.Zero);
        GC.KeepAlive(add);
        return all;
    }
    public static bool Write(IntPtr h, string text) { IntPtr r; return SendMessageTimeoutW(h, 0x000C, IntPtr.Zero, text, 2, 5000, out r) != IntPtr.Zero; }
}
'@

# All visible windows with a title, as objects with Title, Program and Handle.
function Get-Window([string]$Title = '') {
  foreach ($w in [SoniWindows]::All([IntPtr]::Zero)) {
    if ($w.Title -match $Title) { [pscustomobject]@{ Title = $w.Title; Program = (Get-Process -Id $w.Process -ErrorAction SilentlyContinue).ProcessName; Process = $w.Process; Handle = $w.Handle } }
  }
}
# Waits for a window with this title and gives it.
function Wait-Window([string]$Title, [int]$Seconds = 30) {
  for ($n = 0; $n -lt $Seconds * 2; $n++) { $w = Get-Window $Title | Select-Object -First 1; if ($w) { return $w }; Start-Sleep -Milliseconds 500 }
}
# Presses the button with this text. Gives false when it is not there.
function Push-Button($Window, [string]$Text) {
  $b = [SoniWindows]::All($Window.Handle) | Where-Object { $_.Title -eq $Text -and $_.Kind -match 'BUTTON' } | Select-Object -First 1
  if (-not $b) { return $false }
  [SoniWindows]::PostMessageW($b.Handle, 0x00F5, [IntPtr]::Zero, [IntPtr]::Zero)
}
# Writes a text into the only text field of a window.
function Set-Field($Window, [string]$Text) {
  $f = [SoniWindows]::All($Window.Handle) | Where-Object Kind -match 'EDIT' | Select-Object -First 1
  [bool]($f -and [SoniWindows]::Write($f.Handle, $Text))
}
