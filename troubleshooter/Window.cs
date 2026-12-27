// Soni Desktop Troubleshooter: the window. Added by Soni Interiors, December 2026.
// GNU Affero General Public License, version 3. See the file LICENCE.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.IO;
using System.Net;
using System.Reflection;
using System.Text;
using System.Threading;
using System.Windows.Forms;

[assembly: AssemblyTitle("Soni Desktop Troubleshooter")]
[assembly: AssemblyProduct("Soni Desktop")]
[assembly: AssemblyCompany("Soni Interiors")]
[assembly: AssemblyCopyright("Soni Interiors, 2026. GNU AGPL v3.")]
[assembly: AssemblyVersion("1.0.0.0")]

namespace SoniTroubleshooter
{
    static class Program
    {
        [STAThread]
        static int Main(string[] args)
        {
            try { ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12 | (SecurityProtocolType)12288; }
            catch (NotSupportedException) { ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12; }
            if (args.Length == 3 && args[0] == "--work") return Repair.Work(args[1], args[2]);
            if (args.Length == 2 && args[0] == "--report")
            {
                // For a helper: writes the report to a file, without a window.
                Checker c = new Checker(); c.Run();
                File.WriteAllText(args[1], c.Report(), new UTF8Encoding(false));
                return 0;
            }
            Tidy();
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new MainWindow(args.Length == 2 && args[0] == "--install" ? args[1] : null));
            return 0;
        }

        /// Takes away what an update left behind yesterday or earlier: the installer and the copy of this program.
        static void Tidy()
        {
            foreach (string what in new[] { "SoniDesktop-update-*", "SoniDesktop-helper-*" })
                try
                {
                    foreach (string folder in Directory.GetDirectories(Path.GetTempPath(), what))
                        if (Directory.GetCreationTimeUtc(folder) < DateTime.UtcNow.AddDays(-1)) Directory.Delete(folder, true);
                }
                catch (IOException) { }
                catch (UnauthorizedAccessException) { }
        }
    }

    static class Look
    {
        public static readonly Color Red = Color.FromArgb(0xA8, 0x0C, 0x0C), Green = Color.FromArgb(0x1A, 0x7F, 0x37), Amber = Color.FromArgb(0xB2, 0x6A, 0x00),
            Grey = Color.FromArgb(0x5F, 0x63, 0x68), Ink = Color.FromArgb(0x20, 0x21, 0x24), Line = Color.FromArgb(0xE3, 0xE5, 0xE8), Back = Color.FromArgb(0xF6, 0xF7, 0xF8);
        public static float Scale = 1;
        public static int S(int v) { return (int)Math.Round(v * Scale); }
        public static Font Text(float size, bool bold) { return new Font("Segoe UI", size, bold ? FontStyle.Bold : FontStyle.Regular); }
        public static Color Of(State s) { return s == State.Good ? Green : s == State.Bad ? Red : s == State.Warn ? Amber : Grey; }

        /// A filled circle with a sign in it.
        public static void Sign(Graphics g, State state, Rectangle r)
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            float u = r.Width / 20f, x = r.X, y = r.Y;
            using (SolidBrush b = new SolidBrush(state == State.Busy ? Line : Of(state))) g.FillEllipse(b, r);
            using (Pen p = new Pen(Color.White, 2 * u))
            {
                p.StartCap = p.EndCap = LineCap.Round; p.LineJoin = LineJoin.Round;
                if (state == State.Good)
                    g.DrawLines(p, new[] { new PointF(x + 5.6f * u, y + 10.4f * u), new PointF(x + 8.8f * u, y + 13.6f * u), new PointF(x + 14.6f * u, y + 7f * u) });
                else if (state == State.Bad)
                {
                    g.DrawLine(p, x + 6.8f * u, y + 6.8f * u, x + 13.2f * u, y + 13.2f * u);
                    g.DrawLine(p, x + 13.2f * u, y + 6.8f * u, x + 6.8f * u, y + 13.2f * u);
                }
                else if (state == State.Warn)
                {
                    g.DrawLine(p, x + 10 * u, y + 5.4f * u, x + 10 * u, y + 10.8f * u);
                    g.DrawLine(p, x + 10 * u, y + 14.4f * u, x + 10 * u, y + 14.5f * u);
                }
                else if (state == State.Info)
                {
                    g.DrawLine(p, x + 10 * u, y + 9.4f * u, x + 10 * u, y + 14.4f * u);
                    g.DrawLine(p, x + 10 * u, y + 5.7f * u, x + 10 * u, y + 5.8f * u);
                }
            }
        }

        public static GraphicsPath Round(Rectangle r, int d)
        {
            GraphicsPath p = new GraphicsPath();
            p.AddArc(r.X, r.Y, d, d, 180, 90); p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
            p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90); p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
            p.CloseFigure();
            return p;
        }
    }

    /// A flat button with round corners.
    class SoftButton : Button
    {
        readonly bool main;
        bool over;
        public SoftButton(string text, bool isMain)
        {
            Text = text; main = isMain; FlatStyle = FlatStyle.Flat; Font = Look.Text(9.5f, false); Cursor = Cursors.Hand; AccessibleName = text;
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true);
            Fit();
        }
        public void Fit() { Size = new Size(TextRenderer.MeasureText(Text, Font).Width + Look.S(26), Look.S(34)); }
        protected override void OnMouseEnter(EventArgs e) { over = true; Invalidate(); base.OnMouseEnter(e); }
        protected override void OnMouseLeave(EventArgs e) { over = false; Invalidate(); base.OnMouseLeave(e); }
        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.Clear(Parent.BackColor); g.SmoothingMode = SmoothingMode.AntiAlias;
            Color back = over && Enabled ? Look.Back : Color.White;
            if (main) back = !Enabled ? Color.FromArgb(0xD9, 0xB3, 0xB3) : over ? Color.FromArgb(0x8C, 0x08, 0x08) : Look.Red;
            Rectangle r = new Rectangle(0, 0, Width - 1, Height - 1);
            using (GraphicsPath p = Look.Round(r, Look.S(12)))
            using (SolidBrush b = new SolidBrush(back))
            using (Pen line = new Pen(Focused ? Look.Ink : main ? back : Look.Line)) { g.FillPath(b, p); g.DrawPath(line, p); }
            TextRenderer.DrawText(g, Text, Font, r, main ? Color.White : Enabled ? Look.Ink : Look.Grey, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);
        }
    }

    /// One line of the list.
    class Row : Panel
    {
        const TextFormatFlags Wrap = TextFormatFlags.WordBreak | TextFormatFlags.NoPrefix;
        readonly Finding item;
        readonly SoftButton button;
        readonly Font bold = Look.Text(10, true), plain = Look.Text(9.5f, false);
        public Row(Finding finding, Action<string> press)
        {
            item = finding; BackColor = Color.White; DoubleBuffered = true; ResizeRedraw = true;
            button = new SoftButton("Fix", false); button.Visible = false;
            button.Click += delegate { press(item.Fix); };
            Controls.Add(button);
        }
        int Room { get { return Width - Look.S(48) - (item.FixText != null ? button.Width + Look.S(28) : Look.S(16)); } }
        public void Fill(bool busy)
        {
            string fix = item.FixText, detail = item.Detail;
            button.Visible = fix != null; button.Enabled = !busy;
            if (fix != null && button.Text != fix) { button.Text = button.AccessibleName = fix; button.Fit(); }
            AccessibleName = item.Title + ": " + detail; AccessibleRole = AccessibleRole.StaticText;
            int need = Look.S(22) + bold.Height + TextRenderer.MeasureText(detail, plain, new Size(Math.Max(50, Room), 0), Wrap).Height;
            if (Height != need) Height = need;
            button.Location = new Point(Width - button.Width - Look.S(14), (Height - button.Height) / 2);
            Invalidate();
        }
        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            int x = Look.S(48);
            Look.Sign(g, item.State, new Rectangle(Look.S(15), Look.S(12), Look.S(20), Look.S(20)));
            TextRenderer.DrawText(g, item.Title, bold, new Point(x, Look.S(10)), Look.Ink, TextFormatFlags.NoPrefix);
            TextRenderer.DrawText(g, item.Detail, plain, new Rectangle(x, Look.S(10) + bold.Height, Math.Max(50, Room), Height), Look.Grey, Wrap);
            using (Pen p = new Pen(Look.Line)) g.DrawLine(p, x, Height - 1, Width, Height - 1);
        }
    }

    class Banner : Panel
    {
        State state = State.Busy;
        string head = "Checking...", detail = "";
        readonly Font big = Look.Text(15, true), small = Look.Text(10, false);
        public Banner() { DoubleBuffered = true; ResizeRedraw = true; BackColor = Look.Back; }
        public void Say(State s, string title, string text) { state = s; head = title; detail = text; AccessibleName = title + " " + text; Invalidate(); }
        protected override void OnPaint(PaintEventArgs e)
        {
            Look.Sign(e.Graphics, state, new Rectangle(Look.S(24), (Height - Look.S(40)) / 2, Look.S(40), Look.S(40)));
            int x = Look.S(80), top = (Height - big.Height - small.Height) / 2;
            TextRenderer.DrawText(e.Graphics, head, big, new Point(x, top), state == State.Busy ? Look.Ink : Look.Of(state), TextFormatFlags.NoPrefix);
            TextRenderer.DrawText(e.Graphics, detail, small, new Rectangle(x, top + big.Height, Width - x - Look.S(16), small.Height + 4), Look.Grey, TextFormatFlags.NoPrefix | TextFormatFlags.EndEllipsis);
        }
    }

    class Header : Panel
    {
        readonly Font big = Look.Text(14, true), small = Look.Text(9.5f, false);
        public Header() { DoubleBuffered = true; ResizeRedraw = true; BackColor = Look.Red; AccessibleName = "Soni Desktop Troubleshooter"; }
        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            float u = Look.Scale * 0.62f;
            int x = Look.S(24), y = (Height - (int)(40 * u)) / 2;
            using (Pen p = new Pen(Color.White, 4 * u))
            {
                g.DrawRectangle(p, x, y, 42 * u, 28 * u);
                g.DrawLine(p, x + 21 * u, y + 28 * u, x + 21 * u, y + 37 * u);
                g.DrawLine(p, x + 10 * u, y + 37 * u, x + 32 * u, y + 37 * u);
            }
            int left = Look.S(66), top = (Height - big.Height - small.Height) / 2;
            TextRenderer.DrawText(g, "Soni Desktop Troubleshooter", big, new Point(left, top), Color.White, Look.Red);
            TextRenderer.DrawText(g, "Finds and repairs problems on this computer: " + Environment.MachineName, small, new Point(left + 1, top + big.Height), Color.FromArgb(0xF6, 0xDC, 0xDC), Look.Red, TextFormatFlags.NoPrefix);
        }
    }

    public class MainWindow : Form
    {
        readonly Checker checker = new Checker();
        readonly Banner banner = new Banner();
        readonly Panel list = new Panel();
        readonly List<Control> lines = new List<Control>();
        readonly SoftButton fix, again, restart, update, copy;
        bool busy;
        string installer;

        public MainWindow(string installerFile)
        {
            installer = installerFile;
            AutoScaleMode = AutoScaleMode.None; Text = "Soni Desktop Troubleshooter"; BackColor = Color.White; Font = Look.Text(9.5f, false);
            StartPosition = FormStartPosition.CenterScreen; MinimumSize = new Size(Look.S(660), Look.S(480));
            Rectangle room = Screen.PrimaryScreen.WorkingArea;
            Size = new Size(Math.Min(Look.S(800), room.Width), Math.Min(Look.S(840), room.Height));
            try { Icon = Icon.ExtractAssociatedIcon(Assembly.GetExecutingAssembly().Location); } catch (Exception e) { Trace.WriteLine(e); }

            Header head = new Header(); head.Dock = DockStyle.Top; head.Height = Look.S(68);
            banner.Dock = DockStyle.Top; banner.Height = Look.S(84);
            FlowLayoutPanel bar = new FlowLayoutPanel();
            bar.Dock = DockStyle.Bottom; bar.AutoSize = true; bar.AutoSizeMode = AutoSizeMode.GrowAndShrink; bar.BackColor = Look.Back;
            bar.Padding = new Padding(Look.S(12), Look.S(10), Look.S(12), Look.S(10));
            fix = Button(bar, "Fix problems", true, FixAll);
            // What was read before may have changed since.
            again = Button(bar, "Check again", false, delegate { checker.Options = null; Check(); });
            restart = Button(bar, "Restart the app", false, delegate { Do("restart"); });
            update = Button(bar, "Update or reinstall", false, delegate { Do("install"); });
            copy = Button(bar, "Copy report", false, Copy);
            list.Dock = DockStyle.Fill; list.AutoScroll = true; list.BackColor = Color.White;
            string group = null;
            foreach (Finding f in checker.List)
            {
                if (f.Group != group)
                {
                    group = f.Group;
                    Label l = new Label();
                    l.Text = group; l.Font = Look.Text(9.5f, true); l.ForeColor = Look.Red; l.Height = Look.S(36);
                    l.TextAlign = ContentAlignment.BottomLeft; l.Padding = new Padding(Look.S(12), 0, 0, Look.S(4));
                    lines.Add(l);
                }
                lines.Add(new Row(f, Do));
            }
            list.Controls.AddRange(lines.ToArray());
            list.Resize += delegate { Arrange(); };
            Controls.Add(list); Controls.Add(banner); Controls.Add(head); Controls.Add(bar);
            checker.Changed += delegate { Later(Arrange); };
            Shown += delegate { if (installer == null) Check(); else InstallFile(installer); };
        }

        static SoftButton Button(Control bar, string text, bool main, Action press)
        {
            SoftButton b = new SoftButton(text, main);
            b.Margin = new Padding(Look.S(4)); b.Click += delegate { press(); }; bar.Controls.Add(b);
            return b;
        }

        void Later(Action a)
        {
            if (!IsHandleCreated || IsDisposed) return;
            try { BeginInvoke(a); } catch (InvalidOperationException) { }
        }

        bool arranging;
        void Arrange()
        {
            if (arranging || list.ClientSize.Width < 50) return;
            arranging = true;
            list.SuspendLayout();
            int y = list.AutoScrollPosition.Y, w = list.ClientSize.Width;
            foreach (Control c in lines)
            {
                c.Width = w;
                Row r = c as Row; if (r != null) r.Fill(busy);
                c.Location = new Point(0, y); y += c.Height;
            }
            list.ResumeLayout();
            arranging = false;
            // The scroll bar came or went.
            if (list.ClientSize.Width != w) Later(Arrange);
        }

        void Lock(bool on)
        {
            busy = on;
            foreach (SoftButton b in new[] { fix, again, restart, update, copy }) b.Enabled = !on;
            Arrange();
        }

        /// Runs work beside the window and keeps the window alive.
        void Beside(Action work, Action after)
        {
            Lock(true);
            Thread t = new Thread(delegate()
            {
                string problem = null;
                try { work(); } catch (Exception e) { problem = e.Message; }
                Later(delegate
                {
                    Lock(false);
                    if (problem != null) banner.Say(State.Bad, "This did not work", problem); else after();
                });
            });
            t.SetApartmentState(ApartmentState.STA); t.IsBackground = true; t.Start();
        }

        void Check()
        {
            banner.Say(State.Busy, "Checking...", "This takes a few seconds.");
            Beside(checker.Run, Sum);
        }

        void Sum()
        {
            int bad = 0, warn = 0;
            foreach (Finding f in checker.List) { if (f.State == State.Bad) bad++; if (f.State == State.Warn) warn++; }
            bool can = Repairs().Count > 0;
            if (bad == 0 && warn == 0) banner.Say(State.Good, "Everything works", "Checked at " + DateTime.Now.ToString("h:mm tt", CultureInfo.InvariantCulture) + ".");
            else if (bad == 0) banner.Say(State.Warn, warn == 1 ? "It works, with 1 tip" : "It works, with " + warn + " tips", "See the lines with an orange sign.");
            else banner.Say(State.Bad, bad == 1 ? "1 problem found" : bad + " problems found", can ? "Press Fix problems. Windows asks for permission once." : "Press Copy report and send it to your administrator.");
            fix.Enabled = can;
        }

        /// What Fix problems does: all safe repairs. Settings that a person may have chosen stay.
        /// A newer build is only a tip: it needs a code, and the repairs do not.
        List<string> Repairs()
        {
            List<string> all = new List<string>(), own = new List<string>(new[] { "allow", "awake", "read", "network" });
            foreach (Finding f in checker.List)
                if ((f.State == State.Bad || f.State == State.Warn && f.Fix != "install") && f.Fix != null && !own.Contains(f.Fix) && !all.Contains(f.Fix)) all.Add(f.Fix);
            return all;
        }

        void FixAll()
        {
            List<string> all = Repairs();
            // A new installation repairs the service, the firewall and the keys too.
            if (all.Contains("install")) { Do("install"); return; }
            if (all.Contains("restart")) all.Remove("service");
            if (all.Count > 0) Do(string.Join(",", all.ToArray()));
        }

        void Do(string what)
        {
            if (busy || what == null) return;
            if (what == "network") { Open("ms-settings:network"); return; }
            if (what == "install") { AskCode(); return; }
            if (what == "awake")
            {
                Beside(delegate { int code; App.Run(Path.Combine(Environment.SystemDirectory, "powercfg.exe"), "/change standby-timeout-ac 0", 10000, out code); }, Check);
                return;
            }
            banner.Say(State.Busy, "Working...", "Windows asks for permission. Press Yes.");
            Dictionary<string, string> options = new Dictionary<string, string>();
            bool done = false;
            Beside(delegate
            {
                done = Repair.Start(what, delegate(string s) { Later(delegate { banner.Say(State.Busy, "Working...", s); }); }, options);
                // The app needs a moment to sign on again.
                if (done && what != "read") Thread.Sleep(what.Contains("restart") || what.Contains("service") ? 6000 : 1200);
            }, delegate
            {
                if (options.Count > 0) checker.Options = options;
                if (!done) { Sum(); banner.Say(State.Warn, "Nothing was changed", "Windows did not get the permission. Try again and press Yes."); }
                else if (what == "read") { checker.Allowed(); Arrange(); Sum(); }
                else Check();
            });
        }

        void AskCode()
        {
            using (CodeWindow w = new CodeWindow())
            {
                if (w.ShowDialog(this) != DialogResult.OK) return;
                string chosen = w.ChosenFile, folder = Path.Combine(Path.GetTempPath(), "SoniDesktop-update-" + Guid.NewGuid().ToString("N")), file = Path.Combine(folder, "Soni-Desktop-Windows-install.exe");
                Updater source = w.Source;
                Beside(delegate
                {
                    Directory.CreateDirectory(folder);
                    // A copy, because the installer may not see a shared folder or a stick that is pulled out.
                    if (chosen != null) File.Copy(chosen, file);
                    else source.Get(file, delegate(int p) { Later(delegate { banner.Say(State.Busy, "Getting the newest version...", p + "%"); }); });
                }, delegate { InstallFile(file); });
            }
        }

        void InstallFile(string file)
        {
            string me = Assembly.GetExecutingAssembly().Location;
            // The installer replaces this program too, so go on from a copy.
            if (me.StartsWith(App.Folder + "\\", StringComparison.OrdinalIgnoreCase))
            {
                try
                {
                    string folder = Path.Combine(Path.GetTempPath(), "SoniDesktop-helper-" + Guid.NewGuid().ToString("N"));
                    Directory.CreateDirectory(folder);
                    string second = Path.Combine(folder, Path.GetFileName(me));
                    File.Copy(me, second);
                    ProcessStartInfo how = new ProcessStartInfo(second, "--install \"" + file + "\"");
                    how.UseShellExecute = false; how.WorkingDirectory = folder;
                    Process.Start(how);
                    Close();
                }
                catch (Exception e) { banner.Say(State.Bad, "This did not work", e.Message); }
                return;
            }
            string problem = null;
            installer = null;
            banner.Say(State.Busy, "Installing Soni Desktop...", "Checking the file first.");
            Beside(delegate
            {
                problem = Updater.Install(file, checker.Latest ?? Updater.Ask(), delegate(string s) { Later(delegate { banner.Say(State.Busy, "Installing Soni Desktop...", s); }); });
            }, delegate
            {
                if (problem == null) { Check(); return; }
                banner.Say(State.Bad, "It was not installed", problem);
                MessageBox.Show(this, problem, Text, MessageBoxButtons.OK, MessageBoxIcon.Warning);
                Check();
            });
        }

        void Copy()
        {
            try { Clipboard.SetText(checker.Report()); banner.Say(State.Good, "The report is copied", "Paste it into an email or a chat. There is no password in it."); }
            catch (System.Runtime.InteropServices.ExternalException) { banner.Say(State.Warn, "The report was not copied", "Another program uses the clipboard. Try again."); }
        }

        static void Open(string what)
        {
            ProcessStartInfo how = new ProcessStartInfo(what); how.UseShellExecute = true;
            try { Process.Start(how); } catch (System.ComponentModel.Win32Exception e) { Trace.WriteLine(e); }
        }
    }

    /// Asks for the code of the authenticator app.
    class CodeWindow : Form
    {
        public readonly Updater Source = new Updater();
        public string ChosenFile;
        readonly TextBox box = new TextBox();
        readonly Label say = new Label();
        readonly SoftButton get = new SoftButton("Get the newest version", true), choose = new SoftButton("I have the installer file", false);

        public CodeWindow()
        {
            AutoScaleMode = AutoScaleMode.None; Text = "Update or reinstall"; FormBorderStyle = FormBorderStyle.FixedDialog; MaximizeBox = MinimizeBox = ShowInTaskbar = false;
            StartPosition = FormStartPosition.CenterParent; BackColor = Color.White; Font = Look.Text(10, false); ClientSize = new Size(Look.S(440), Look.S(264));
            Label head = new Label(), why = new Label();
            head.Text = "Enter the 6-digit code"; head.Font = Look.Text(14, true); head.SetBounds(Look.S(24), Look.S(20), Look.S(392), Look.S(32));
            why.Text = "A Soni Desktop administrator has it in the authenticator app, under \u201CSoni Desktop installers\u201D.";
            why.ForeColor = Look.Grey; why.SetBounds(Look.S(24), Look.S(54), Look.S(392), Look.S(44));
            box.Font = new Font("Consolas", 20); box.MaxLength = 7; box.TextAlign = HorizontalAlignment.Center;
            box.SetBounds(Look.S(24), Look.S(104), Look.S(392), Look.S(44)); box.AccessibleName = "6-digit code";
            say.ForeColor = Look.Red; say.SetBounds(Look.S(24), Look.S(152), Look.S(392), Look.S(44));
            get.Location = new Point(Look.S(24), Look.S(206)); choose.Location = new Point(get.Right + Look.S(10), Look.S(206));
            get.Click += delegate { Try(); }; choose.Click += delegate { Choose(); };
            AcceptButton = get;
            Controls.AddRange(new Control[] { box, get, choose, head, why, say });
        }

        void Try()
        {
            string code = System.Text.RegularExpressions.Regex.Replace(box.Text, "[^0-9]", "");
            if (code.Length != 6) { say.ForeColor = Look.Red; say.Text = "The code has 6 digits."; return; }
            say.ForeColor = Look.Grey; say.Text = "Asking the server..."; get.Enabled = choose.Enabled = false;
            Thread t = new Thread(delegate()
            {
                string problem;
                try { problem = Source.Unlock(code); } catch (Exception e) { problem = e.Message; }
                if (IsHandleCreated) BeginInvoke((Action)delegate
                {
                    if (problem == null) { DialogResult = DialogResult.OK; return; }
                    say.ForeColor = Look.Red; say.Text = problem; get.Enabled = choose.Enabled = true; box.SelectAll(); box.Focus();
                });
            });
            t.IsBackground = true; t.Start();
        }

        void Choose()
        {
            using (OpenFileDialog d = new OpenFileDialog())
            {
                d.Title = "Choose the Soni Desktop installer"; d.Filter = "Soni Desktop installer|*.exe";
                if (d.ShowDialog(this) == DialogResult.OK) { ChosenFile = d.FileName; DialogResult = DialogResult.OK; }
            }
        }
    }
}
