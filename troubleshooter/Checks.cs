// Soni Desktop Troubleshooter: the checks. Added by Soni Interiors, December 2026.
// GNU Affero General Public License, version 3. See the file LICENCE.
// Written for the C# compiler that is part of every Windows (C# 5).
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Diagnostics.Eventing.Reader;
using System.IO;
using System.Net;
using System.Net.NetworkInformation;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Security.Cryptography.X509Certificates;
using System.Security.Principal;
using System.ServiceProcess;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using Microsoft.Win32;

namespace SoniTroubleshooter
{
    public enum State { Busy, Good, Info, Warn, Bad }

    /// One line in the list. Fix is the repair that belongs to it, or null.
    public class Finding
    {
        public string Group, Title, Detail, Fix, FixText;
        public State State;
        public Finding(string group, string title) { Group = group; Title = title; Detail = "Checking..."; State = State.Busy; }
        public void Set(State state, string detail) { State = state; Detail = detail; Fix = null; FixText = null; }
        public void Set(State state, string detail, string fix, string text) { State = state; Detail = detail; Fix = fix; FixText = text; }
    }

    /// What the server says about the newest build.
    public class Newest
    {
        public string Version, Date, InstallerHash, LibraryHash;
    }

    public static class App
    {
        public const string Name = "Soni Desktop";
        public const string Downloads = "https://downloads.sonidesktop.com";
        public const string ServiceName = "SoniDesktop";
        public const string FirewallRule = "SoniDesktop Service";
        const string UninstallKey = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\SoniDesktop";

        public static string Folder
        {
            get
            {
                using (RegistryKey hive = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64))
                using (RegistryKey key = hive.OpenSubKey(UninstallKey))
                {
                    string at = key == null ? null : key.GetValue("InstallLocation") as string;
                    if (!string.IsNullOrEmpty(at)) return at.Trim('"').TrimEnd('\\');
                }
                string files = Environment.GetEnvironmentVariable("ProgramW6432") ?? Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
                return Path.Combine(files, "SoniDesktop");
            }
        }
        public static string Program { get { return Path.Combine(Folder, "SoniDesktop.exe"); } }
        public static string Library { get { return Path.Combine(Folder, "libsonidesktop.dll"); } }
        public static bool Installed { get { return File.Exists(Program); } }

        /// Starts a program without a window and gives what it prints. Null when it fails.
        public static string Run(string file, string arguments, int milliseconds, out int code)
        {
            code = -1;
            try
            {
                ProcessStartInfo how = new ProcessStartInfo(file, arguments);
                how.UseShellExecute = false; how.CreateNoWindow = true;
                how.RedirectStandardOutput = true; how.RedirectStandardError = true; how.RedirectStandardInput = true;
                StringBuilder text = new StringBuilder();
                using (Process p = new Process())
                {
                    p.StartInfo = how;
                    DataReceivedEventHandler add = delegate(object s, DataReceivedEventArgs e) { if (e.Data != null) lock (text) text.AppendLine(e.Data); };
                    p.OutputDataReceived += add; p.ErrorDataReceived += add;
                    p.Start(); p.StandardInput.Close(); p.BeginOutputReadLine(); p.BeginErrorReadLine();
                    if (!p.WaitForExit(milliseconds)) { try { p.Kill(); } catch { } return null; }
                    p.WaitForExit(1000);
                    code = p.ExitCode;
                }
                lock (text) return text.ToString().Trim();
            }
            catch { return null; }
        }

        public static string Id()
        {
            int code;
            string text = Installed ? Run(Program, "--get-id", 10000, out code) : null;
            Match m = Regex.Match(text ?? "", @"^\s*(\d{6,})\s*$", RegexOptions.Multiline);
            return m.Success ? m.Groups[1].Value : null;
        }

        public static string Hash(string file)
        {
            using (SHA256 sha = SHA256.Create())
            using (FileStream s = new FileStream(file, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                return BitConverter.ToString(sha.ComputeHash(s)).Replace("-", "").ToLowerInvariant();
        }

        public static HttpWebRequest Ask(string url)
        {
            HttpWebRequest q = (HttpWebRequest)WebRequest.Create(url);
            q.UserAgent = "SoniDesktopTroubleshooter"; q.Timeout = 10000; q.ReadWriteTimeout = 30000; q.AllowAutoRedirect = false;
            q.CachePolicy = new System.Net.Cache.RequestCachePolicy(System.Net.Cache.RequestCacheLevel.NoCacheNoStore);
            return q;
        }

        public static string Read(WebResponse answer)
        {
            using (StreamReader r = new StreamReader(answer.GetResponseStream(), Encoding.UTF8))
            {
                char[] part = new char[20000];
                int n = r.ReadBlock(part, 0, part.Length);
                return new string(part, 0, n);
            }
        }

        /// One text value out of a small flat JSON answer.
        public static string Value(string json, string name)
        {
            Match m = Regex.Match(json ?? "", "\"" + Regex.Escape(name) + "\"\\s*:\\s*\"((?:[^\"\\\\]|\\\\.)*)\"");
            return m.Success ? Regex.Unescape(m.Groups[1].Value.Replace("\\/", "/")) : null;
        }

        public static Newest GetNewest()
        {
            using (WebResponse a = Ask(Downloads + "/newest.json").GetResponse())
            {
                string json = Read(a);
                Newest n = new Newest();
                n.Version = Value(json, "version"); n.Date = Value(json, "date");
                n.InstallerHash = Value(json, "windows_installer_sha256"); n.LibraryHash = Value(json, "windows_library_sha256");
                if (!Regex.IsMatch(n.InstallerHash ?? "", "^[0-9a-f]{64}$")) throw new InvalidDataException("The server does not say which build is the newest.");
                if (!Regex.IsMatch(n.LibraryHash ?? "", "^[0-9a-f]{64}$")) n.LibraryHash = null;
                return n;
            }
        }

        /// Compares the file itself. Without its hash the version number has to do.
        public static bool Has(Newest n)
        {
            if (!Installed || !File.Exists(Library)) return false;
            if (n.LibraryHash != null) return Hash(Library) == n.LibraryHash;
            FileVersionInfo v = FileVersionInfo.GetVersionInfo(Program);
            return v.FileMajorPart + "." + v.FileMinorPart + "." + v.FileBuildPart == n.Version;
        }

        /// The first computers try a version before everyone gets it: they are ahead of the newest one.
        public static string Ahead(Newest n)
        {
            if (!Installed) return null;
            FileVersionInfo v = FileVersionInfo.GetVersionInfo(Program);
            Version here = new Version(v.FileMajorPart, v.FileMinorPart, v.FileBuildPart), there;
            return System.Version.TryParse(n.Version ?? "", out there) && here > there ? here.ToString() : null;
        }
    }

    public class Checker
    {
        const string Connection = "Connection", Computer = "The app on this computer", Rights = "Permissions";
        public readonly List<Finding> List = new List<Finding>();
        readonly Finding internet, server, relay, signIn, online, clock;
        readonly Finding files, blocked, newest, service, sleep, wake;
        readonly Finding smart, firewall, keys, rights, shell;
        public string ComputerId;
        public Newest Latest;
        /// Settings of the app, readable only with administrator rights.
        public Dictionary<string, string> Options;
        public event Action Changed;

        public static readonly string[,] Permissions = {
            { "enable-keyboard", "mouse and keyboard" }, { "enable-clipboard", "copy and paste" },
            { "enable-file-transfer", "files" }, { "enable-audio", "sound" },
            { "enable-terminal", "PowerShell" }, { "enable-remote-restart", "restart" } };

        public Checker()
        {
            internet = Add(Connection, "Internet"); server = Add(Connection, "Soni server"); relay = Add(Connection, "Relay for difficult networks");
            signIn = Add(Connection, "Sign-in service"); online = Add(Connection, "This computer is online"); clock = Add(Connection, "Clock");
            files = Add(Computer, "App files"); blocked = Add(Computer, "Blocked by Windows"); newest = Add(Computer, "Newest version");
            service = Add(Computer, "Background service"); sleep = Add(Computer, "Sleep"); wake = Add(Computer, "Ready to wake");
            smart = Add(Rights, "Smart App Control"); firewall = Add(Rights, "Windows Firewall"); keys = Add(Rights, "Ctrl + Alt + Del");
            rights = Add(Rights, "What a helper may do"); shell = Add(Rights, "PowerShell");
        }

        Finding Add(string group, string title) { Finding f = new Finding(group, title); List.Add(f); return f; }
        void Tell() { Action a = Changed; if (a != null) a(); }

        public void Run()
        {
            foreach (Finding f in List) f.Set(State.Busy, "Checking...");
            Tell();
            List<Thread> all = new List<Thread>();
            foreach (Action check in new Action[] { Network, AppFiles, SmartControl, Blocks, Service, Firewall, Keys, Shell, Sleep, delegate { Waking.Look(wake); }, Allowed })
            {
                Action one = check;
                Thread t = new Thread(delegate() { try { one(); } catch (Exception e) { Trace.WriteLine(e); } Tell(); });
                t.IsBackground = true; t.Start(); all.Add(t);
            }
            foreach (Thread t in all) t.Join(45000);
            foreach (Finding f in List) if (f.State == State.Busy) f.Set(State.Info, "This could not be checked here.");
            Tell();
        }

        // ------------------------------------------------------------ connection

        static string Reach(string address, out long ms)
        {
            ms = 0;
            string[] part = address.Split(':');
            Stopwatch w = Stopwatch.StartNew();
            using (TcpClient c = new TcpClient())
            {
                try
                {
                    IAsyncResult r = c.BeginConnect(part[0], int.Parse(part[1]), null, null);
                    if (!r.AsyncWaitHandle.WaitOne(6000)) return "no answer";
                    c.EndConnect(r);
                    ms = w.ElapsedMilliseconds;
                    return null;
                }
                catch (SocketException e) { return e.SocketErrorCode == SocketError.ConnectionRefused ? "refused" : e.SocketErrorCode == SocketError.HostNotFound ? "the address is unknown" : "no answer"; }
            }
        }

        void Network()
        {
            bool works = false, page = false;
            string how = "";
            foreach (NetworkInterface n in NetworkInterface.GetAllNetworkInterfaces())
                if (n.OperationalStatus == OperationalStatus.Up && n.GetIPProperties().GatewayAddresses.Count > 0 && how == "")
                    how = n.NetworkInterfaceType == NetworkInterfaceType.Wireless80211 ? "Wi-Fi" : n.NetworkInterfaceType == NetworkInterfaceType.Ethernet ? "cable" : n.Name;
            try
            {
                using (WebResponse a = App.Ask("http://www.msftconnecttest.com/connecttest.txt").GetResponse()) { works = App.Read(a).Contains("Microsoft Connect Test"); page = !works; }
            }
            catch (WebException e) { page = e.Response != null; }
            long ms, ms2;
            string first = Reach(Settings.IdServer, out ms), second = Reach(Settings.RelayServer, out ms2);
            if (works || first == null) internet.Set(State.Good, "Works" + (how == "" ? "" : " over " + how));
            else if (page) internet.Set(State.Bad, "This network asks for a sign-in page first. Open a web browser and sign in to the network.", "network", "Open network");
            else internet.Set(State.Bad, "No Internet. Check the cable or the Wi-Fi.", "network", "Open network");
            bool net = works || first == null;
            string why = net
                ? "The Internet works, but the server does not answer ({0}). It only accepts computers in the United States, and a strict office network or VPN can block it."
                : "Not reachable without Internet.";
            if (first == null) server.Set(State.Good, "Answers in " + ms + " ms"); else server.Set(State.Bad, string.Format(why, first));
            if (second == null) relay.Set(State.Good, "Answers in " + ms2 + " ms"); else relay.Set(first == null ? State.Warn : State.Bad, string.Format(why, second));
            Tell();

            Action[] rest = { SignIn, Online, Version };
            List<Thread> all = new List<Thread>();
            foreach (Action r in rest) { Action one = r; Thread t = new Thread(delegate() { try { one(); } catch (Exception e) { Trace.WriteLine(e); } Tell(); }); t.IsBackground = true; t.Start(); all.Add(t); }
            foreach (Thread t in all) t.Join(30000);
        }

        void SignIn()
        {
            string date = null;
            try
            {
                using (HttpWebResponse a = (HttpWebResponse)App.Ask(Settings.ApiServer + "/api/login-options").GetResponse())
                {
                    date = a.Headers["Date"];
                    signIn.Set(State.Good, "Works");
                }
            }
            catch (WebException e)
            {
                HttpWebResponse a = e.Response as HttpWebResponse;
                if (a != null) { date = a.Headers["Date"]; signIn.Set(State.Warn, "The server answers, but not as expected (code " + (int)a.StatusCode + "). Tell your administrator."); }
                else if (e.Status == WebExceptionStatus.TrustFailure || e.Status == WebExceptionStatus.SecureChannelFailure)
                    signIn.Set(State.Bad, "The secure connection fails. Check the clock of this computer, and whether a security program looks into secure connections.");
                else signIn.Set(State.Bad, "No answer from the sign-in service.");
            }
            DateTime right;
            if (date != null && DateTime.TryParse(date, System.Globalization.CultureInfo.InvariantCulture, System.Globalization.DateTimeStyles.AdjustToUniversal, out right))
            {
                double off = (DateTime.UtcNow - right).TotalSeconds;
                if (Math.Abs(off) < 90) clock.Set(State.Good, "Correct");
                else clock.Set(State.Bad, "The clock is " + Span(Math.Abs(off)) + (off > 0 ? " fast" : " slow") + ". Codes and secure connections can fail.", "clock", "Set the clock");
            }
            else clock.Set(State.Info, "Could not be compared with the server.");
        }

        static string Span(double seconds)
        {
            if (seconds < 120) return (int)seconds + " seconds";
            if (seconds < 7200) return Math.Round(seconds / 60) + " minutes";
            return seconds < 172800 ? Math.Round(seconds / 3600) + " hours" : Math.Round(seconds / 86400) + " days";
        }

        /// Asks the server whether it sees this computer. It does not sign anything on.
        void Online()
        {
            if (!App.Installed) { online.Set(State.Info, "Soni Desktop is not installed here."); return; }
            ComputerId = App.Id();
            if (ComputerId == null)
            {
                // Without its files the app cannot answer. Then the files are what needs repair.
                for (int i = 0; i < 150 && files.State == State.Busy; i++) Thread.Sleep(100);
                if (files.State == State.Bad) online.Set(State.Bad, "The app cannot start on this computer, so nobody can connect to it. Look at App files below.");
                else online.Set(State.Bad, "The app does not give its ID. Repair or reinstall it.", "install", "Reinstall");
                return;
            }
            bool? seen = null;
            for (int i = 0; i < 2 && seen != true; i++) { if (i > 0) Thread.Sleep(6000); try { seen = Seen(ComputerId); } catch (Exception e) { Trace.WriteLine(e); } }
            if (seen == true) online.Set(State.Good, "The server sees this computer. ID " + ComputerId);
            else if (seen == null) online.Set(State.Bad, "The server could not be asked. ID " + ComputerId);
            else online.Set(State.Bad, "The server does not see this computer, so nobody can connect to it. ID " + ComputerId, "restart", "Restart the app");
        }

        static bool? Seen(string id)
        {
            string[] part = Settings.IdServer.Split(':');
            using (TcpClient c = new TcpClient())
            {
                if (!c.ConnectAsync(part[0], int.Parse(part[1]) - 1).Wait(6000)) return null;
                NetworkStream s = c.GetStream(); s.ReadTimeout = 6000; s.WriteTimeout = 6000;
                // RendezvousMessage { online_request (23): { id (1), peers (2) } }
                byte[] name = Encoding.ASCII.GetBytes(id);
                List<byte> inner = new List<byte>();
                inner.Add(0x0A); inner.Add((byte)name.Length); inner.AddRange(name);
                inner.Add(0x12); inner.Add((byte)name.Length); inner.AddRange(name);
                List<byte> all = new List<byte>(new byte[] { 0xBA, 0x01, (byte)inner.Count }); all.AddRange(inner);
                all.Insert(0, (byte)(all.Count << 2));
                s.Write(all.ToArray(), 0, all.Count);
                for (int i = 0; i < 3; i++)
                {
                    byte[] a = Frame(s);
                    // online_response (24): { states (1) }, one bit for each computer
                    if (a.Length >= 6 && a[0] == 0xC2 && a[1] == 0x01 && a[3] == 0x0A && a[4] >= 1) return (a[5] & 0x80) != 0;
                    // An empty list of states also means: not seen.
                    if (a.Length >= 3 && a[0] == 0xC2 && a[1] == 0x01) return false;
                }
                return null;
            }
        }

        static byte[] Frame(Stream s)
        {
            int first = s.ReadByte(); if (first < 0) throw new EndOfStreamException();
            int more = first & 3; long size = first;
            for (int i = 1; i <= more; i++) size |= (long)s.ReadByte() << (8 * i);
            size >>= 2; if (size < 0 || size > 65536) throw new InvalidDataException();
            byte[] all = new byte[size]; int at = 0;
            while (at < all.Length) { int n = s.Read(all, at, all.Length - at); if (n <= 0) throw new EndOfStreamException(); at += n; }
            return all;
        }

        void Version()
        {
            try { Latest = App.GetNewest(); }
            catch (Exception e) { Trace.WriteLine(e); newest.Set(State.Info, "The newest version could not be looked up."); return; }
            if (!App.Installed) { newest.Set(State.Bad, "Soni Desktop is not installed here.", "install", "Install"); return; }
            string name = Latest.Version + (Latest.Date == null ? "" : ", " + Latest.Date);
            string ahead = App.Ahead(Latest);
            if (ahead != null) newest.Set(State.Good, "This computer already has " + ahead + ", the version that comes next.");
            else if (App.Has(Latest)) newest.Set(State.Good, "Up to date (" + name + ")");
            else newest.Set(State.Warn, "A newer build is ready (" + name + ").", "install", "Update");
        }

        // ------------------------------------------------------------ the app

        [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern IntPtr LoadLibraryExW(string file, IntPtr zero, uint flags);
        [DllImport("kernel32")] static extern bool FreeLibrary(IntPtr h);
        [DllImport("kernel32")] static extern uint SetErrorMode(uint mode);

        void AppFiles()
        {
            if (!App.Installed) { files.Set(State.Bad, "Soni Desktop is not installed on this computer.", "install", "Install"); return; }
            SetErrorMode(1);
            string[] need = { "libsonidesktop.dll", "flutter_windows.dll", @"data\app.so", @"data\icudtl.dat", "texture_rgba_renderer_plugin.dll", "WindowInjection.dll" };
            foreach (string n in need)
                if (!File.Exists(Path.Combine(App.Folder, n))) { files.Set(State.Bad, "A file is missing: " + n + ". A security program may have removed it.", "install", "Reinstall"); return; }
            int count = 0;
            foreach (string f in Directory.GetFiles(App.Folder, "*.dll"))
            {
                // Lets Windows open the library without running it.
                IntPtr h = LoadLibraryExW(f, IntPtr.Zero, 1);
                int code = Marshal.GetLastWin32Error();
                if (h == IntPtr.Zero)
                {
                    bool rule = code == 1260 || (code >= 4550 && code < 4570);
                    files.Set(State.Bad, "Windows refuses " + Path.GetFileName(f) + " (error " + code + "). " + (rule ? "A security rule blocks it. Tell your administrator." : "Reinstalling usually repairs this."), rule ? null : "install", rule ? null : "Reinstall");
                    return;
                }
                FreeLibrary(h); count++;
            }
            files.Set(State.Good, "Complete, and Windows opens all " + (count + 1) + " program files");
        }

        void Blocks()
        {
            List<string> names = new List<string>(); DateTime last = DateTime.MinValue;
            try
            {
                // 3077: a security rule of Windows refused a file. Last 14 days.
                EventLogQuery q = new EventLogQuery("Microsoft-Windows-CodeIntegrity/Operational", PathType.LogName, "*[System[(EventID=3077) and TimeCreated[timediff(@SystemTime) <= 1209600000]]]");
                q.ReverseDirection = true;
                using (EventLogReader r = new EventLogReader(q))
                    for (int i = 0; i < 400; i++)
                    {
                        EventRecord e = r.ReadEvent(); if (e == null) break;
                        using (e)
                            foreach (EventProperty p in e.Properties)
                            {
                                string s = p.Value as string;
                                if (s == null || s.IndexOf("sonidesktop", StringComparison.OrdinalIgnoreCase) < 0 && s.IndexOf("Soni-Desktop", StringComparison.OrdinalIgnoreCase) < 0) continue;
                                string n = Path.GetFileName(s); if (!names.Contains(n)) names.Add(n);
                                if (e.TimeCreated.HasValue && e.TimeCreated.Value > last) last = e.TimeCreated.Value;
                                break;
                            }
                    }
            }
            catch (EventLogException) { blocked.Set(State.Info, "The Windows log could not be read."); return; }
            catch (UnauthorizedAccessException) { blocked.Set(State.Info, "The Windows log could not be read with this account."); return; }
            if (names.Count == 0) { blocked.Set(State.Good, "Nothing blocked in the last 14 days"); return; }
            string list = string.Join(", ", names.GetRange(0, Math.Min(3, names.Count)).ToArray()) + (names.Count > 3 ? " and " + (names.Count - 3) + " more" : "");
            // The log keeps old entries. They are no problem any more when Windows opens all files now.
            for (int i = 0; i < 150 && files.State == State.Busy; i++) Thread.Sleep(100);
            bool over = files.State == State.Good;
            blocked.Set(over ? State.Info : State.Bad, "Windows refused " + list + ", last on " + last.ToString("MMMM d, h:mm tt", System.Globalization.CultureInfo.InvariantCulture) + ". " + (over ? "It opens all files of the app now." : "Tell your administrator."));
        }

        void Service()
        {
            if (!App.Installed) { service.Set(State.Info, "Comes with the app."); return; }
            try
            {
                using (ServiceController s = new ServiceController(App.ServiceName))
                {
                    if (s.Status != ServiceControllerStatus.Running) service.Set(State.Bad, "It is stopped. Nobody can connect while the Soni Desktop window is closed.", "service", "Start");
                    else if (s.StartType != ServiceStartMode.Automatic) service.Set(State.Warn, "It runs, but does not start with Windows.", "service", "Repair");
                    else service.Set(State.Good, "Runs, and starts with Windows");
                }
            }
            catch (InvalidOperationException) { service.Set(State.Bad, "It was switched off or removed. Nobody can connect while the Soni Desktop window is closed.", "service", "Switch on"); }
        }

        [DllImport("powrprof")] static extern uint PowerGetActiveScheme(IntPtr key, out IntPtr scheme);
        [DllImport("powrprof")] static extern uint PowerReadACValueIndex(IntPtr key, IntPtr scheme, ref Guid group, ref Guid item, out uint value);
        [DllImport("kernel32")] static extern IntPtr LocalFree(IntPtr p);

        void Sleep()
        {
            IntPtr scheme; uint seconds;
            Guid group = new Guid("238c9fa8-0aad-41ed-83f4-97be242c8f20"), item = new Guid("29f6c1db-86da-48c5-9fdb-f2b67b1f44da");
            if (PowerGetActiveScheme(IntPtr.Zero, out scheme) != 0) return;
            uint r = PowerReadACValueIndex(IntPtr.Zero, scheme, ref group, ref item, out seconds);
            LocalFree(scheme);
            if (r != 0) return;
            if (seconds == 0) sleep.Set(State.Good, "Stays awake when plugged in");
            else sleep.Set(State.Warn, "It goes to sleep after " + Math.Max(1, seconds / 60) + " minutes, also when plugged in. Nobody can connect while it sleeps.", "awake", "Keep awake");
        }

        // ------------------------------------------------------------ permissions

        static bool Signed(string file) { try { using (X509Certificate.CreateFromSignedFile(file)) return true; } catch (CryptographicException) { return false; } }

        void SmartControl()
        {
            object v = null;
            using (RegistryKey hive = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64))
            using (RegistryKey key = hive.OpenSubKey(@"SYSTEM\CurrentControlSet\Control\CI\Policy")) if (key != null) v = key.GetValue("VerifiedAndReputablePolicyState");
            int state = v is int ? (int)v : 0;
            bool signed = Signed(App.Installed ? App.Library : System.Reflection.Assembly.GetExecutingAssembly().Location);
            if (state == 0) smart.Set(State.Good, "Not switched on, so it does not block the app");
            else if (signed) smart.Set(State.Good, "Switched on, and the app has a signature");
            else if (state == 2) smart.Set(State.Warn, "Windows is still deciding whether to switch it on. When it does, it blocks this app, because the app has no paid signature yet. Tell your administrator.");
            else smart.Set(State.Bad, "It is switched on and blocks parts of this app, because the app has no paid signature yet. Tell your administrator.");
        }

        void Firewall()
        {
            if (!App.Installed) { firewall.Set(State.Info, "Is set up when the app is installed."); return; }
            bool[] open = new bool[3]; bool block = false;
            dynamic policy = Activator.CreateInstance(Type.GetTypeFromProgID("HNetCfg.FwPolicy2"));
            foreach (dynamic rule in policy.Rules)
            {
                string path = rule.ApplicationName as string;
                if (path == null || !string.Equals(Environment.ExpandEnvironmentVariables(path), App.Program, StringComparison.OrdinalIgnoreCase)) continue;
                if (!(bool)rule.Enabled) continue;
                int way = (int)rule.Direction;
                if ((int)rule.Action == 0) block = true; else if (way == 1 || way == 2) open[way] = true;
            }
            if (block) firewall.Set(State.Bad, "A firewall rule blocks the app.", "firewall", "Allow");
            else if (open[1] && open[2]) firewall.Set(State.Good, "Lets the app through");
            else firewall.Set(State.Warn, "The rule for the app is missing. It still works, but often slower.", "firewall", "Allow");
        }

        void Keys()
        {
            using (RegistryKey hive = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64))
            using (RegistryKey key = hive.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Policies\System"))
            {
                object v = key == null ? null : key.GetValue("SoftwareSASGeneration");
                if (v is int && ((int)v == 1 || (int)v == 3)) keys.Set(State.Good, "A helper can send it");
                else if (!App.Installed) keys.Set(State.Info, "Is set up when the app is installed.");
                else keys.Set(State.Warn, "A helper cannot send it, so the lock screen can be a problem.", "keys", "Allow");
            }
        }

        public void Allowed()
        {
            if (!App.Installed) { rights.Set(State.Info, "Is set up when the app is installed."); return; }
            if (Repair.IsAdministrator) Options = Repair.ReadOptions();
            if (Options == null) { rights.Set(State.Info, "Windows shows this only to an administrator.", "read", "Show"); return; }
            List<string> on = new List<string>(), off = new List<string>();
            for (int i = 0; i < Permissions.GetLength(0); i++)
            {
                string v; bool no = Options.TryGetValue(Permissions[i, 0], out v) && v == "N";
                (no ? off : on).Add(Permissions[i, 1]);
            }
            string mode; Options.TryGetValue("access-mode", out mode);
            string stop; Options.TryGetValue("stop-service", out stop);
            if (stop == "Y") rights.Set(State.Bad, "Connections to this computer are switched off in the app.", "service", "Switch on");
            else if (mode == "view") rights.Set(State.Warn, "A helper may only look at the screen.", "allow", "Allow all");
            else if (mode == "full" || off.Count == 0) rights.Set(State.Good, "Everything is allowed: " + string.Join(", ", on.ToArray()));
            else rights.Set(State.Warn, "Switched off: " + string.Join(", ", off.ToArray()) + ".", "allow", "Allow all");
        }

        void Shell()
        {
            int code;
            string file = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), @"WindowsPowerShell\v1.0\powershell.exe");
            string text = App.Run(file, "-NoLogo -NoProfile -NonInteractive -Command \"$PSVersionTable.PSVersion.ToString(); $ExecutionContext.SessionState.LanguageMode\"", 20000, out code);
            string[] line = (text ?? "").Split(new[] { '\r', '\n' }, StringSplitOptions.RemoveEmptyEntries);
            if (code != 0 || line.Length < 2) { shell.Set(State.Bad, "PowerShell does not start on this computer. Tell your administrator."); return; }
            bool admin = AdminAccount();
            if (line[1].Trim() != "FullLanguage") shell.Set(State.Warn, "Works, but Windows limits it (" + line[1].Trim() + ").");
            else shell.Set(State.Good, "Works (version " + line[0].Trim() + "). " + (admin ? "The signed-in person is an administrator." : "The signed-in person is not an administrator, so administrator commands need another account."));
        }

        /// Also true for an administrator who has not confirmed the Windows question yet.
        static bool AdminAccount()
        {
            using (WindowsIdentity me = WindowsIdentity.GetCurrent())
            {
                SecurityIdentifier admins = new SecurityIdentifier(WellKnownSidType.BuiltinAdministratorsSid, null);
                foreach (System.Security.Claims.Claim c in me.Claims) if (c.Value == admins.Value) return true;
                return new WindowsPrincipal(me).IsInRole(admins);
            }
        }

        // ------------------------------------------------------------ report

        /// Windows 11 still calls itself Windows 10 in this place.
        static string WindowsName(RegistryKey key)
        {
            string name = key.GetValue("ProductName") as string ?? "Windows"; int build;
            return int.TryParse(key.GetValue("CurrentBuild") as string, out build) && build >= 22000 ? name.Replace("Windows 10", "Windows 11") : name;
        }
        public string Report()
        {
            StringBuilder r = new StringBuilder();
            r.AppendLine("Soni Desktop report, " + DateTime.Now.ToString("MMMM d, yyyy h:mm tt", System.Globalization.CultureInfo.InvariantCulture));
            using (RegistryKey key = Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\Windows NT\CurrentVersion"))
                r.AppendLine("Computer: " + Environment.MachineName + ", " + (key == null ? "Windows" : WindowsName(key) + " " + key.GetValue("DisplayVersion") + " (" + key.GetValue("CurrentBuild") + ")") + ", ID " + (ComputerId ?? "unknown"));
            string group = null;
            foreach (Finding f in List)
            {
                if (f.Group != group) { group = f.Group; r.AppendLine(); r.AppendLine(group); }
                string mark = f.State == State.Good ? "OK     " : f.State == State.Bad ? "PROBLEM" : f.State == State.Warn ? "CHECK  " : "INFO   ";
                r.AppendLine("  " + mark + "  " + f.Title + ": " + f.Detail);
            }
            return r.ToString();
        }
    }
}
