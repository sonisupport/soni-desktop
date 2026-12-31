// Soni Desktop Troubleshooter: can a signal wake this computer. Added by Soni Interiors, December 2026.
// GNU Affero General Public License, version 3. See the file LICENCE.
using System;
using System.Collections.Generic;
using System.Net.NetworkInformation;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using Microsoft.Win32;

namespace SoniTroubleshooter
{
    /// The app tells the console the same things (soni_wake.rs), so the two must agree.
    public static class Waking
    {
        const uint Present = 0x20000000, Armed = 0x08000000, CanBeArmed = 0x04000000;
        const string Cards = @"SYSTEM\CurrentControlSet\Control\Class\{4d36e972-e325-11ce-bfc1-08002be10318}";
        /// What the drivers of network cards call the signal: always, and after "Shut down".
        static readonly string[] Switches = { "*WakeOnMagicPacket", "S5WakeOnLan", "EnablePME" };

        [DllImport("powrprof")] [return: MarshalAs(UnmanagedType.U1)] static extern bool DevicePowerOpen(uint how);
        [DllImport("powrprof")] [return: MarshalAs(UnmanagedType.U1)] static extern bool DevicePowerClose();
        [DllImport("powrprof")] [return: MarshalAs(UnmanagedType.U1)] static extern bool DevicePowerEnumDevices(uint index, uint filter, uint flags, byte[] name, ref uint size);
        [DllImport("powrprof", CharSet = CharSet.Unicode)] static extern uint DevicePowerSetDeviceState(string name, uint what, IntPtr zero);
        [DllImport("powrprof")] [return: MarshalAs(UnmanagedType.U1)] static extern bool GetPwrCapabilities(byte[] all);

        /// Names of the devices that may wake the computer now, or that could.
        public static List<string> Devices(bool armed)
        {
            List<string> all = new List<string>();
            if (!DevicePowerOpen(0)) return null;
            for (uint i = 0; i < 500; i++)
            {
                byte[] name = new byte[1024]; uint size = 1024;
                if (!DevicePowerEnumDevices(i, Present | (armed ? Armed : CanBeArmed), 0, name, ref size)) break;
                all.Add(Encoding.Unicode.GetString(name).Split('\0')[0]);
            }
            DevicePowerClose();
            return all;
        }

        /// Two parts of Windows may end the name of the same card with another counter, "#2" or "(002)".
        public static string Plain(string name) { return Regex.Replace(name.Trim().ToLowerInvariant(), @" +(#[0-9]+|\([0-9]+\))$", ""); }

        static string Read(string key, string name)
        {
            using (RegistryKey hive = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64))
            using (RegistryKey k = hive.OpenSubKey(key)) return k == null ? "" : k.GetValue(name) as string ?? "";
        }

        public static bool Virtual
        {
            get
            {
                const string bios = @"HARDWARE\DESCRIPTION\System\BIOS";
                return Regex.IsMatch(Read(bios, "SystemManufacturer") + " " + Read(bios, "SystemProductName"), "virtual|vmware|qemu|kvm|xen|parallels|bochs", RegexOptions.IgnoreCase);
            }
        }

        /// Sleep, the sleep of newer computers, or hibernation.
        public static bool CanSleep { get { byte[] a = new byte[256]; return !GetPwrCapabilities(a) || a[5] != 0 || a[20] != 0 || a[6] != 0 && a[8] != 0; } }

        /// "Shut down" then only puts the computer into a deep sleep in which no card listens.
        public static bool FastStart
        {
            get
            {
                using (RegistryKey hive = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64))
                using (RegistryKey k = hive.OpenSubKey(@"SYSTEM\CurrentControlSet\Control\Session Manager\Power")) { object v = k == null ? null : k.GetValue("HiberbootEnabled"); return v is int && (int)v == 1; }
            }
        }

        static bool HasAddress(NetworkInterface n)
        {
            foreach (UnicastIPAddressInformation a in n.GetIPProperties().UnicastAddresses) if (a.Address.AddressFamily == AddressFamily.InterNetwork) return true;
            return false;
        }

        static bool HasWayOut(NetworkInterface n)
        {
            foreach (GatewayIPAddressInformation g in n.GetIPProperties().GatewayAddresses) if (g.Address.AddressFamily == AddressFamily.InterNetwork && !g.Address.ToString().StartsWith("0.")) return true;
            return false;
        }

        /// The card that goes to the internet, or else the first one with a cable.
        public static NetworkInterface Card()
        {
            NetworkInterface best = null; int score = -1;
            NetworkInterface[] all = NetworkInterface.GetAllNetworkInterfaces();
            foreach (NetworkInterface n in all)
            {
                if (n.OperationalStatus != OperationalStatus.Up || n.NetworkInterfaceType == NetworkInterfaceType.Loopback || n.GetPhysicalAddress().GetAddressBytes().Length != 6 || !HasAddress(n)) continue;
                // On a computer that runs virtual ones, the address sits on a virtual switch. The real card behind it has the same number.
                NetworkInterface real = n;
                foreach (NetworkInterface o in all) if (o.Id != n.Id && !HasAddress(o) && o.GetPhysicalAddress().Equals(n.GetPhysicalAddress())) { real = o; break; }
                int s = (HasWayOut(n) ? 2 : 0) + (real.NetworkInterfaceType == NetworkInterfaceType.Wireless80211 ? 0 : 1);
                if (s > score) { best = real; score = s; }
            }
            return best;
        }

        /// The place where Windows keeps the settings of this card's driver.
        static RegistryKey Driver(NetworkInterface card, bool write)
        {
            using (RegistryKey hive = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64))
            using (RegistryKey all = hive.OpenSubKey(Cards))
            {
                if (all != null) foreach (string name in all.GetSubKeyNames())
                {
                    if (!Regex.IsMatch(name, "^[0-9]{4}$")) continue;
                    using (RegistryKey one = all.OpenSubKey(name)) if (one == null || !string.Equals(one.GetValue("NetCfgInstanceId") as string, card.Id, StringComparison.OrdinalIgnoreCase)) continue;
                    return all.OpenSubKey(name, write);
                }
            }
            return null;
        }

        /// Whether the driver has the signal switched off.
        public static bool Deaf(NetworkInterface card)
        {
            using (RegistryKey k = Driver(card, false)) { string v = k == null ? null : k.GetValue(Switches[0]) as string; return v != null && v.Trim() == "0"; }
        }

        /// The driver reads its settings only when it starts. This mark is not kept on the disk: it is gone after the next restart, just like the reason for it.
        const string Mark = @"SOFTWARE\SoniDesktopTroubleshooter\WakeAfterRestart";
        static bool Marked { get { using (RegistryKey hive = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64)) using (RegistryKey k = hive.OpenSubKey(Mark)) return k != null; } }

        static string Like(List<string> names, NetworkInterface card) { return names == null ? null : names.Find(delegate(string s) { return Plain(s) == Plain(card.Description); }); }

        public static void Look(Finding f)
        {
            if (Virtual) { f.Set(State.Info, "No. This is a virtual computer. It is started on the computer that it runs on."); return; }
            NetworkInterface card = Card();
            if (card == null) return;
            if (card.NetworkInterfaceType == NetworkInterfaceType.Wireless80211) f.Set(State.Info, "No. It has no network cable, and the signal needs one.");
            else if (!CanSleep) f.Set(State.Info, "No. It has no sleep mode that a signal could end.");
            else if (Like(Devices(true), card) == null)
            {
                if (Like(Devices(false), card) == null) f.Set(State.Info, "No. Its network card cannot wake a computer.");
                else f.Set(State.Info, "Not yet. Windows does not let the network card wake this computer.", "wake", "Switch on");
            }
            else if (Deaf(card)) f.Set(State.Info, "Not yet. The network card does not listen for the signal.", "wake", "Switch on");
            else if (Marked) f.Set(State.Warn, "Almost ready. Restart this computer once, then it hears the signal.");
            else f.Set(State.Good, "Windows is ready. The switch in the start-up settings (BIOS) cannot be seen from here." + (FastStart ? " Let this computer sleep: after \"Shut down\" it may not hear the signal." : ""));
        }

        /// With administrator rights. The network card is not restarted, because somebody may be helping over it.
        public static void SwitchOn(Action<string> say)
        {
            NetworkInterface card = Card();
            if (Virtual || card == null) { say("There is no network card here that could wake this computer."); return; }
            say("Letting the network card wake this computer...");
            string name = Like(Devices(false), card); bool later = false;
            uint r = 1; if (name != null && DevicePowerOpen(0)) { r = DevicePowerSetDeviceState(name, 1, IntPtr.Zero); DevicePowerClose(); }
            using (RegistryKey k = Driver(card, true))
                if (k != null) foreach (string s in Switches)
                {
                    string v = k.GetValue(s) as string;
                    if (v != null && v.Trim() == "0") { k.SetValue(s, "1", RegistryValueKind.String); later = true; }
                }
            if (later)
                using (RegistryKey hive = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64))
                using (hive.CreateSubKey(Mark, RegistryKeyPermissionCheck.Default, RegistryOptions.Volatile)) { }
            if (r != 0) say("Windows does not let this network card wake the computer.");
            else say(later ? "Done. Restart this computer once, then it hears the signal." : "Done. A signal can wake this computer from sleep.");
        }
    }
}
