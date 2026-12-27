# Reads windows, presses buttons and types from the outside, for the tests on a cloud computer.
# A press on a button is a message to it, so the mouse is not needed. Send-Text, Send-Together
# and Push-Point use the real keyboard and mouse: never call them on your own computer.
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
public static class SoniWindows
{
    public class Item { public IntPtr Handle; public uint Process; public string Title, Kind; }
    [StructLayout(LayoutKind.Sequential)] public struct Box { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] struct Key { public ushort Vk, Scan; public uint Flags, Time; public IntPtr Extra; }
    [StructLayout(LayoutKind.Explicit, Size = 40)] struct Input { [FieldOffset(0)] public uint Type; [FieldOffset(8)] public Key Key; }
    delegate bool Each(IntPtr h, IntPtr p);
    [DllImport("user32")] static extern bool EnumWindows(Each f, IntPtr p);
    [DllImport("user32")] static extern bool EnumChildWindows(IntPtr parent, Each f, IntPtr p);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] public static extern bool IsWindowEnabled(IntPtr h);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
    [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr a, IntPtr b);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr a, string b, uint flags, uint ms, out IntPtr r);
    [DllImport("user32", EntryPoint = "SendMessageTimeoutW", CharSet = CharSet.Unicode)] static extern IntPtr ReadText(IntPtr h, uint m, IntPtr a, StringBuilder b, uint flags, uint ms, out IntPtr r);
    [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out Box r);
    [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int how);
    [DllImport("user32")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32")] static extern void mouse_event(uint what, int x, int y, uint data, IntPtr extra);
    [DllImport("user32", SetLastError = true)] static extern uint SendInput(uint n, Input[] all, int size);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern short VkKeyScanW(char c);
    [DllImport("user32")] static extern uint MapVirtualKeyW(uint code, uint kind);
    [DllImport("kernel32")] static extern uint SetErrorMode(uint mode);
    [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr LoadLibraryExW(string file, IntPtr none, uint flags);
    [DllImport("kernel32")] static extern bool FreeLibrary(IntPtr h);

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
    public static string Read(IntPtr h) { IntPtr r; StringBuilder s = new StringBuilder(4096); ReadText(h, 0x000D, (IntPtr)4096, s, 2, 5000, out r); return s.ToString(); }

    /// Lets Windows open a library without running it. Gives the Windows error number, 0 = fine.
    public static int Open(string file)
    {
        uint before = SetErrorMode(1);
        IntPtr h = LoadLibraryExW(file, IntPtr.Zero, 1);
        int code = h == IntPtr.Zero ? Marshal.GetLastWin32Error() : 0;
        if (h != IntPtr.Zero) FreeLibrary(h);
        SetErrorMode(before);
        return code;
    }

    public static void Click(int x, int y)
    {
        SetCursorPos(x, y); Thread.Sleep(60); mouse_event(2, 0, 0, 0, IntPtr.Zero); Thread.Sleep(40); mouse_event(4, 0, 0, 0, IntPtr.Zero);
    }

    static void Press(int vk, bool up)
    {
        Input i = new Input(); i.Type = 1; i.Key.Vk = (ushort)vk; i.Key.Scan = (ushort)MapVirtualKeyW((uint)vk, 0); i.Key.Flags = up ? 2u : 0u;
        if (SendInput(1, new[] { i }, Marshal.SizeOf(typeof(Input))) != 1) throw new Win32Exception(Marshal.GetLastWin32Error());
    }
    /// Types a text with real key presses, with a pause in milliseconds after each letter.
    public static void Type(string text, int pause)
    {
        foreach (char c in text)
        {
            int k = VkKeyScanW(c == '\n' ? '\r' : c); bool shift = (k & 0x100) != 0;
            if (shift) Press(0x10, false);
            Press(k & 0xFF, false); Press(k & 0xFF, true);
            if (shift) Press(0x10, true);
            if (pause > 0) Thread.Sleep(pause);
        }
    }
    /// Like a person who types fast: the next key goes down before the last one is up. Small letters only.
    public static void Roll(string text, int pause)
    {
        int last = -1;
        foreach (char c in text)
        {
            int k = VkKeyScanW(c == '\n' ? '\r' : c) & 0xFF;
            if (k == last) { Press(last, true); last = -1; }
            Press(k, false); Thread.Sleep(pause);
            if (last >= 0) Press(last, true);
            last = k; Thread.Sleep(pause);
        }
        if (last >= 0) Press(last, true);
    }
    /// Two keys at the same time, for example Ctrl and D.
    public static void Together(int first, int second) { Press(first, false); Press(second, false); Thread.Sleep(30); Press(second, true); Press(first, true); }
}
'@

# All visible windows with a title, as objects with Title, Program, Kind and Handle.
function Get-Window([string]$Title = '') {
  foreach ($w in [SoniWindows]::All([IntPtr]::Zero)) {
    if ($w.Title -match $Title) { [pscustomobject]@{ Title = $w.Title; Program = (Get-Process -Id $w.Process -ErrorAction SilentlyContinue).ProcessName; Process = $w.Process; Kind = $w.Kind; Handle = $w.Handle } }
  }
}
# Waits for a window with this title and gives it.
function Wait-Window([string]$Title, [int]$Seconds = 30) {
  for ($n = 0; $n -lt $Seconds * 2; $n++) { $w = Get-Window $Title | Select-Object -First 1; if ($w) { return $w }; Start-Sleep -Milliseconds 500 }
}
# The words in a message box.
function Get-Words($Window) { ([SoniWindows]::All($Window.Handle) | Where-Object Kind -eq 'Static' | ForEach-Object { [SoniWindows]::Read($_.Handle) } | Where-Object { $_ }) -join ' ' -replace '\s+', ' ' }
# Waits until the button with this text can be pressed and gives it.
function Wait-Button($Window, [string]$Text, [int]$Seconds = 0) {
  for ($n = 0; $n -le $Seconds * 2; $n++) {
    if ($n) { Start-Sleep -Milliseconds 500 }
    $b = [SoniWindows]::All($Window.Handle) | Where-Object { $_.Title -eq $Text -and $_.Kind -match 'BUTTON' -and [SoniWindows]::IsWindowEnabled($_.Handle) } | Select-Object -First 1
    if ($b) { return $b }
  }
}
# Presses the button with this text. Gives false when it cannot be pressed.
function Push-Button($Window, [string]$Text, [int]$Seconds = 0) {
  $b = Wait-Button $Window $Text $Seconds
  if (-not $b) { return $false }
  [SoniWindows]::PostMessageW($b.Handle, 0x00F5, [IntPtr]::Zero, [IntPtr]::Zero)
}
# Writes a text into the only text field of a window.
function Set-Field($Window, [string]$Text) {
  $f = [SoniWindows]::All($Window.Handle) | Where-Object Kind -match 'EDIT' | Select-Object -First 1
  [bool]($f -and [SoniWindows]::Write($f.Handle, $Text))
}
# Brings a window to the front with a click. The place is a part of its width and height.
function Push-Point($Window, [double]$Across = 0.5, [double]$Down = 0.5) {
  $r = New-Object SoniWindows+Box; [void][SoniWindows]::ShowWindow($Window.Handle, 5); [void][SoniWindows]::SetForegroundWindow($Window.Handle); Start-Sleep -Milliseconds 300
  [void][SoniWindows]::GetWindowRect($Window.Handle, [ref]$r)
  [SoniWindows]::Click([int]($r.Left + ($r.Right - $r.Left) * $Across), [int]($r.Top + ($r.Bottom - $r.Top) * $Down)); Start-Sleep -Milliseconds 300
}
function Send-Text([string]$Text, [int]$Pause = 40) { [SoniWindows]::Type($Text, $Pause) }
function Send-Together([int]$First, [int]$Second) { [SoniWindows]::Together($First, $Second); Start-Sleep -Milliseconds 300 }
