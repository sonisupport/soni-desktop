# Somebody works on this computer while a helper connects: this types a text without a pause and
# writes down every new window, every change of the window in front, and when the mouse pointer
# shows that a program starts. It ends when the file -Stop is there. The notes are in watch.txt.
# It uses the real keyboard and mouse: never run this on your own computer.
param([Parameter(Mandatory)][string]$Out, [Parameter(Mandatory)][string]$Stop)
if (-not $env:GITHUB_ACTIONS) { throw 'Only for a throwaway cloud computer.' }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows.Forms;
public class SoniWatch : Form
{
    delegate void Heard(IntPtr hook, uint what, IntPtr h, int part, int child, uint thread, uint time);
    delegate bool Each(IntPtr h, IntPtr p);
    [StructLayout(LayoutKind.Sequential)] struct Box { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] struct Mouse { public int Size, Flags; public IntPtr Shape; public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] struct Key { public ushort Vk, Scan; public uint Flags, Time; public IntPtr Extra; }
    [StructLayout(LayoutKind.Explicit, Size = 40)] struct Input { [FieldOffset(0)] public uint Type; [FieldOffset(8)] public Key Key; }
    [DllImport("user32")] static extern IntPtr SetWinEventHook(uint from, uint to, IntPtr module, Heard f, uint process, uint thread, uint flags);
    [DllImport("user32")] static extern bool EnumWindows(Each f, IntPtr p);
    [DllImport("user32")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint what);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int how);
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out Box r);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32")] static extern bool GetCursorInfo(ref Mouse m);
    [DllImport("user32")] static extern IntPtr LoadCursorW(IntPtr none, IntPtr which);
    [DllImport("user32")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32")] static extern void mouse_event(uint what, int x, int y, uint data, IntPtr extra);
    [DllImport("user32")] static extern uint SendInput(uint n, Input[] all, int size);
    [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int what, out int value, int size);
    [DllImport("kernel32")] static extern IntPtr OpenThread(uint access, bool inherit, uint thread);
    [DllImport("kernel32")] static extern uint GetProcessIdOfThread(IntPtr thread);
    [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);

    const string Letters = "somebody works here 0123456789 ";
    readonly string dir, stop;
    readonly TextBox box = new TextBox();
    readonly Timer timer = new Timer();
    readonly Stopwatch clock = Stopwatch.StartNew();
    readonly StringBuilder sent = new StringBuilder();
    readonly Dictionary<IntPtr, long> seen = new Dictionary<IntPtr, long>();
    readonly Dictionary<string, int> said = new Dictionary<string, int>();
    readonly Heard heard;
    readonly IntPtr starts, waits;
    IntPtr front; bool busy; long next, turn, other, before; int pictures, end;

    public SoniWatch(string dir, string stop)
    {
        this.dir = dir; this.stop = stop;
        Text = "Somebody at work"; StartPosition = FormStartPosition.Manual; Bounds = new Rectangle(40, 60, 460, 300);
        box.Multiline = true; box.Dock = DockStyle.Fill; box.MaxLength = 0; box.Font = new Font("Segoe UI", 11); Controls.Add(box);
        starts = LoadCursorW(IntPtr.Zero, (IntPtr)32650); waits = LoadCursorW(IntPtr.Zero, (IntPtr)32514);
        heard = Hear; SetWinEventHook(0x8002, 0x8002, IntPtr.Zero, heard, 0, 0, 0); SetWinEventHook(3, 3, IntPtr.Zero, heard, 0, 0, 0);
        timer.Interval = 15; timer.Tick += Tick; timer.Start();
    }
    // The console of this script is started hidden, and Windows then hides the first window of the
    // program too. The second call counts.
    protected override void OnShown(EventArgs e) { base.OnShown(e); ShowWindow(Handle, 1); Activate(); }
    // The log of a run is public, so it shows no number that could be an address or an ID.
    void Say(string text)
    {
        text = Regex.Replace(text, @"\d[\d. ]{6,}\d", "(number)");
        File.AppendAllText(Path.Combine(dir, "watch.txt"), DateTime.Now.ToString("HH:mm:ss.fff ") + text + "\r\n");
    }
    string Tell(IntPtr h, uint thread)
    {
        uint p = 0; string program = "?"; Box r;
        if (h != IntPtr.Zero) GetWindowThreadProcessId(h, out p);
        if (p == 0 && thread != 0) { IntPtr t = OpenThread(0x0800, false, thread); if (t != IntPtr.Zero) { p = GetProcessIdOfThread(t); CloseHandle(t); } }
        try { program = Process.GetProcessById((int)p).ProcessName; } catch (Exception) { }
        StringBuilder title = new StringBuilder(256), kind = new StringBuilder(256); GetWindowTextW(h, title, 256); GetClassNameW(h, kind, 256); GetWindowRect(h, out r);
        return program + " \"" + title + "\" (" + kind + ", " + (r.Right - r.Left) + "x" + (r.Bottom - r.Top) + ")";
    }
    bool OnScreen(IntPtr h)
    {
        Box r; int hidden = 0;
        if (!IsWindowVisible(h) || !GetWindowRect(h, out r) || r.Right - r.Left < 2 || r.Bottom - r.Top < 2) return false;
        return DwmGetWindowAttribute(h, 14, out hidden, 4) != 0 || hidden == 0;
    }
    void Picture()
    {
        if (++pictures > 12) return;
        Rectangle b = SystemInformation.VirtualScreen;
        using (Bitmap i = new Bitmap(b.Width, b.Height)) using (Graphics g = Graphics.FromImage(i)) { g.CopyFromScreen(b.Left, b.Top, 0, 0, b.Size); i.Save(Path.Combine(dir, "watch-" + pictures.ToString("00") + ".png")); }
    }
    // Windows tells of each window that is shown and each that comes to the front, however short.
    void Hear(IntPtr hook, uint what, IntPtr h, int part, int child, uint thread, uint time)
    {
        if (part != 0 || child != 0 || h == Handle || (GetAncestor(h, 2) != h && GetAncestor(h, 2) != IntPtr.Zero)) return;
        string text = (what == 3 ? "told front: " : "told shown: ") + Tell(h, thread); int n; said.TryGetValue(text, out n); said[text] = n + 1;
        if (n < 5) Say(text + (OnScreen(h) ? "" : ", not on the screen"));
    }
    void Press(char c)
    {
        Input[] all = new Input[2];
        for (int k = 0; k < 2; k++) { all[k].Type = 1; all[k].Key.Scan = c; all[k].Key.Flags = k == 0 ? 4u : 6u; }
        if (SendInput(2, all, Marshal.SizeOf(typeof(Input))) == 2) sent.Append(c);
    }
    void Tick(object o, EventArgs e)
    {
        long now = clock.ElapsedMilliseconds; turn++;
        // All windows of the start are known. Then a click brings this one to the front.
        if (turn == 60) { SetCursorPos(200, 250); mouse_event(2, 0, 0, 0, IntPtr.Zero); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
        if (turn == 70) { SetCursorPos(700, 500); Say("begin"); }
        IntPtr f = GetForegroundWindow();
        if (f != front) { front = f; if (f != Handle) { Say("front: " + Tell(f, 0)); if (turn > 70) Picture(); } else Say("front: this text again"); }
        if (f != Handle && turn > 70) other += now - before;
        before = now;
        List<IntPtr> all = new List<IntPtr>();
        Each add = delegate(IntPtr h, IntPtr p) { if (OnScreen(h)) all.Add(h); return true; };
        EnumWindows(add, IntPtr.Zero); GC.KeepAlive(add);
        foreach (IntPtr h in all) if (!seen.ContainsKey(h)) { seen[h] = now; if (turn > 1) { Say("window: " + Tell(h, 0)); if (turn > 70) Picture(); } }
        foreach (IntPtr h in new List<IntPtr>(seen.Keys)) if (!all.Contains(h)) { Say("window gone after " + (now - seen[h]) + " ms: " + Tell(h, 0)); seen.Remove(h); }
        Mouse m = new Mouse(); m.Size = Marshal.SizeOf(typeof(Mouse)); bool b = GetCursorInfo(ref m) && (m.Shape == starts || m.Shape == waits);
        if (b != busy) { busy = b; Say(b ? "pointer: a program starts" : "pointer: normal again"); }
        if (end == 0 && turn > 80 && f == Handle && now >= next) { next = now + 120; Press(Letters[sent.Length % Letters.Length]); }
        if (end == 0 && turn % 32 == 0 && File.Exists(stop)) end = 1;
        if (end > 0 && ++end == 30)
        {
            Say("text: " + (sent.Length > 0 && box.Text == sent.ToString() ? "complete" : "NOT complete") + ", " + sent.Length + " letters typed, " + box.TextLength + " arrived, another window was in front for " + other / 1000 + " s");
            Close();
        }
    }
}
'@
[Windows.Forms.Application]::Run((New-Object SoniWatch $Out, $Stop))
