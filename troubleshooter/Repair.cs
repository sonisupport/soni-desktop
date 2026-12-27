// Soni Desktop Troubleshooter: the repairs. Added by Soni Interiors, December 2026.
// GNU Affero General Public License, version 3. See the file LICENCE.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Net;
using System.Security.Principal;
using System.ServiceProcess;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using Microsoft.Win32;

namespace SoniTroubleshooter
{
    /// The window runs without administrator rights. For a repair it starts this
    /// program once more with those rights; the two talk over a pipe.
    public static class Repair
    {
        public static bool IsAdministrator { get { using (WindowsIdentity me = WindowsIdentity.GetCurrent()) return new WindowsPrincipal(me).IsInRole(WindowsBuiltInRole.Administrator); } }

        /// Runs in the window's program. Gives false when the person said no.
        public static bool Start(string actions, Action<string> say, Dictionary<string, string> options)
        {
            string name = "SoniDesktopTroubleshooter-" + Guid.NewGuid().ToString("N");
            using (NamedPipeServerStream pipe = new NamedPipeServerStream(name, PipeDirection.In, 1, PipeTransmissionMode.Byte, PipeOptions.Asynchronous))
            {
                ProcessStartInfo how = new ProcessStartInfo(System.Reflection.Assembly.GetExecutingAssembly().Location, "--work " + name + " " + actions);
                how.UseShellExecute = true; how.Verb = "runas"; how.WindowStyle = ProcessWindowStyle.Hidden;
                Process p;
                try { p = Process.Start(how); } catch (System.ComponentModel.Win32Exception e) { if (e.NativeErrorCode != 1223) say("This did not work: " + e.Message); return false; }
                IAsyncResult wait = pipe.BeginWaitForConnection(null, null);
                if (!wait.AsyncWaitHandle.WaitOne(20000)) return false;
                pipe.EndWaitForConnection(wait);
                using (StreamReader r = new StreamReader(pipe, Encoding.UTF8))
                {
                    string line;
                    while ((line = r.ReadLine()) != null)
                    {
                        string[] part = line.Split(new[] { '|' }, 3);
                        if (part[0] == "OPT" && part.Length == 3 && options != null) options[part[1]] = part[2];
                        else if (part[0] == "MSG" && part.Length >= 2) say(line.Substring(4));
                    }
                }
            }
            return true;
        }

        /// Runs in the program with administrator rights.
        public static int Work(string pipe, string actions)
        {
            if (!Regex.IsMatch(pipe, "^SoniDesktopTroubleshooter-[0-9a-f]{32}$") || !IsAdministrator) return 2;
            using (NamedPipeClientStream p = new NamedPipeClientStream(".", pipe, PipeDirection.Out))
            {
                p.Connect(10000);
                using (StreamWriter w = new StreamWriter(p, new UTF8Encoding(false)))
                {
                    w.AutoFlush = true;
                    Action<string> say = delegate(string s) { w.WriteLine("MSG|" + s.Replace('\r', ' ').Replace('\n', ' ')); };
                    foreach (string a in actions.Split(','))
                    {
                        try
                        {
                            if (a == "service") SwitchOn(say);
                            else if (a == "firewall") OpenFirewall(say);
                            else if (a == "clock") SetClock(say);
                            else if (a == "keys") AllowKeys(say);
                            else if (a == "restart") Restart(say);
                            else if (a == "allow") { Allow(say); ReadOptions(w); }
                            else if (a == "read") ReadOptions(w);
                        }
                        catch (Exception e) { say("This did not work: " + e.Message); }
                    }
                }
            }
            return 0;
        }

        static string Run(string file, string arguments, int seconds)
        {
            int code; return App.Run(file, arguments, seconds * 1000, out code) ?? "";
        }
        static string Tool(string name) { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), name); }

        static bool HasService() { foreach (ServiceController s in ServiceController.GetServices()) using (s) if (s.ServiceName == App.ServiceName) return true; return false; }

        static void SwitchOn(Action<string> say)
        {
            if (!App.Installed) return;
            say("Switching on the background service...");
            // The app does this itself when the service is gone. It also takes back "stop".
            if (!HasService()) Run(App.Program, "--install-service", 60);
            for (int i = 0; i < 20 && !HasService(); i++) Thread.Sleep(500);
            if (!HasService()) { say("The service could not be made. Use Update or reinstall."); return; }
            Run(Tool("sc.exe"), "config " + App.ServiceName + " start= auto", 15);
            using (ServiceController s = new ServiceController(App.ServiceName))
            {
                if (s.Status == ServiceControllerStatus.Stopped) s.Start();
                try { s.WaitForStatus(ServiceControllerStatus.Running, TimeSpan.FromSeconds(20)); say("The background service runs."); }
                catch (System.ServiceProcess.TimeoutException) { say("The background service does not start."); return; }
            }
            Run(App.Program, "--option stop-service \"\"", 20);
        }

        static void OpenFirewall(Action<string> say)
        {
            if (!App.Installed) return;
            say("Opening the firewall for the app...");
            // Take away blocking rules for this one program only.
            dynamic policy = Activator.CreateInstance(Type.GetTypeFromProgID("HNetCfg.FwPolicy2"));
            List<string> bad = new List<string>();
            foreach (dynamic rule in policy.Rules)
            {
                string path = rule.ApplicationName as string;
                if (path != null && (int)rule.Action == 0 && string.Equals(Environment.ExpandEnvironmentVariables(path), App.Program, StringComparison.OrdinalIgnoreCase)) bad.Add((string)rule.Name);
            }
            string netsh = Tool("netsh.exe"), program = " program=\"" + App.Program + "\"";
            foreach (string n in bad) Run(netsh, "advfirewall firewall delete rule name=\"" + n.Replace("\"", "") + "\"" + program, 20);
            Run(netsh, "advfirewall firewall delete rule name=\"" + App.FirewallRule + "\"" + program, 20);
            foreach (string way in new[] { "in", "out" })
                Run(netsh, "advfirewall firewall add rule name=\"" + App.FirewallRule + "\" dir=" + way + " action=allow" + program + " enable=yes", 20);
            say("The firewall lets the app through.");
        }

        static void SetClock(Action<string> say)
        {
            say("Setting the clock...");
            string w32tm = Tool("w32tm.exe");
            Run(Tool("net.exe"), "start w32time", 20);
            int code; App.Run(w32tm, "/resync /force", 40000, out code);
            say(code == 0 ? "The clock is set." : "Windows could not set the clock. Open Settings, Time and language, and press Sync now.");
        }

        static void AllowKeys(Action<string> say)
        {
            using (RegistryKey hive = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64))
            using (RegistryKey key = hive.CreateSubKey(@"Software\Microsoft\Windows\CurrentVersion\Policies\System")) key.SetValue("SoftwareSASGeneration", 1, RegistryValueKind.DWord);
            say("Ctrl + Alt + Del is allowed.");
        }

        static void Restart(Action<string> say)
        {
            if (!App.Installed) return;
            say("Restarting Soni Desktop...");
            if (HasService())
                using (ServiceController s = new ServiceController(App.ServiceName))
                    if (s.Status == ServiceControllerStatus.Running) { s.Stop(); try { s.WaitForStatus(ServiceControllerStatus.Stopped, TimeSpan.FromSeconds(20)); } catch (System.ServiceProcess.TimeoutException) { } }
            foreach (Process p in Process.GetProcessesByName("SoniDesktop"))
                using (p) try { if (string.Equals(p.MainModule.FileName, App.Program, StringComparison.OrdinalIgnoreCase)) { p.Kill(); p.WaitForExit(5000); } } catch (Exception e) { Trace.WriteLine(e); }
            SwitchOn(say);
        }

        static void Allow(Action<string> say)
        {
            say("Allowing everything a helper needs...");
            Run(App.Program, "--option access-mode custom", 20);
            for (int i = 0; i < Checker.Permissions.GetLength(0); i++) Run(App.Program, "--option " + Checker.Permissions[i, 0] + " Y", 20);
            say("Everything is allowed.");
            Thread.Sleep(1500);
        }

        /// Only the settings that the list shows. Never a password.
        static void ReadOptions(StreamWriter w)
        {
            string file = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), @"ServiceProfiles\LocalService\AppData\Roaming\SoniDesktop\config\SoniDesktop2.toml");
            List<string> names = new List<string>(new[] { "access-mode", "stop-service" });
            for (int i = 0; i < Checker.Permissions.GetLength(0); i++) names.Add(Checker.Permissions[i, 0]);
            string text = File.Exists(file) ? File.ReadAllText(file) : "";
            foreach (string n in names)
            {
                Match m = Regex.Match(text, "^" + Regex.Escape(n) + @"\s*=\s*['""]([A-Za-z-]*)['""]", RegexOptions.Multiline);
                w.WriteLine("OPT|" + n + "|" + (m.Success ? m.Groups[1].Value : ""));
            }
        }
    }

    /// Gets the newest installer with a code, or takes a file from a USB stick.
    public class Updater
    {
        public readonly CookieContainer Cookies = new CookieContainer();

        /// Gives null when the code is right, else a sentence for the person.
        public string Unlock(string code)
        {
            HttpWebRequest q = App.Ask(App.Downloads + "/unlock");
            q.CookieContainer = Cookies; q.Method = "POST"; q.Accept = "application/json"; q.ContentType = "application/x-www-form-urlencoded";
            byte[] body = Encoding.ASCII.GetBytes("code=" + Regex.Replace(code, "[^0-9]", "")); q.ContentLength = body.Length;
            try
            {
                using (Stream s = q.GetRequestStream()) s.Write(body, 0, body.Length);
                using (HttpWebResponse a = (HttpWebResponse)q.GetResponse()) return a.StatusCode == HttpStatusCode.OK && App.Value(App.Read(a), "open") == "yes" ? null : "The server did not accept this. Try again.";
            }
            catch (WebException e)
            {
                if (e.Response == null) return "The server does not answer. Check the Internet connection.";
                using (e.Response) return App.Value(App.Read(e.Response), "message") ?? "The server did not accept this code.";
            }
        }

        public void Get(string file, Action<int> progress)
        {
            HttpWebRequest q = App.Ask(App.Downloads + "/get/windows"); q.CookieContainer = Cookies;
            using (HttpWebResponse a = (HttpWebResponse)q.GetResponse())
            using (Stream s = a.GetResponseStream())
            using (FileStream f = new FileStream(file, FileMode.CreateNew))
            {
                if (a.StatusCode != HttpStatusCode.OK) throw new InvalidDataException("The server did not send the installer.");
                byte[] part = new byte[81920]; long got = 0; int n, last = -1;
                while ((n = s.Read(part, 0, part.Length)) > 0)
                {
                    f.Write(part, 0, n); got += n;
                    int now = a.ContentLength > 0 ? (int)(got * 100 / a.ContentLength) : 0;
                    if (now != last) { last = now; progress(now); }
                    if (got > 500000000) throw new InvalidDataException("The file is too large.");
                }
            }
        }

        /// Installs and waits until the new files are there. Gives null when all is well.
        public static string Install(string installer, Newest want, Action<string> say)
        {
            if (App.Hash(installer) != want.InstallerHash) return "This file is not the newest Soni Desktop installer, so it was not started. Get it again from the downloads page.";
            say("Windows asks for permission now. Press Yes.");
            ProcessStartInfo how = new ProcessStartInfo(installer, "--silent-install"); how.UseShellExecute = true; how.Verb = "runas";
            int code;
            try { using (Process p = Process.Start(how)) { say("Installing. This takes about a minute..."); if (!p.WaitForExit(120000)) return "The installer did not finish."; code = p.ExitCode; } }
            catch (System.ComponentModel.Win32Exception e)
            {
                if (e.NativeErrorCode == 1223) return "The installation was cancelled.";
                return "Windows does not start the installer: " + e.Message;
            }
            if (code != 0) return "Windows or a security program blocked a part of the app, so nothing was installed. Open the installer by hand to see which part.";
            for (int i = 0; i < 90; i++)
            {
                try
                {
                    if (File.Exists(App.Library) && App.Hash(App.Library) == want.LibraryHash)
                        using (ServiceController s = new ServiceController(App.ServiceName)) if (s.Status == ServiceControllerStatus.Running) { Thread.Sleep(3000); return null; }
                }
                catch (IOException) { }
                catch (UnauthorizedAccessException) { }
                catch (InvalidOperationException) { }
                Thread.Sleep(1000);
            }
            return "The new version did not arrive. Restart the computer and try once more.";
        }
    }
}
