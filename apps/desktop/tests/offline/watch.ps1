# Watches the connections of Quintray's programs until its input ends. It asks Windows for its table
# fifty times a second, because an attempt can be over quickly. No administrator rights are needed.
# Each connection to another computer is written to the file once.
param([Parameter(Mandatory)][string]$Seen)
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Runtime.InteropServices;
using System.Threading;

public static class Watch {
    [DllImport("iphlpapi.dll")] static extern uint GetExtendedTcpTable(IntPtr table, ref int size, bool sort, int family, int what, uint zero);
    [DllImport("iphlpapi.dll")] static extern uint GetExtendedUdpTable(IntPtr table, ref int size, bool sort, int family, int what, uint zero);
    [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr CreateToolhelp32Snapshot(uint what, uint id);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool Process32FirstW(IntPtr shot, ref Entry entry);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool Process32NextW(IntPtr shot, ref Entry entry);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Entry {
        public uint size, usage, id; public IntPtr heap; public uint module, threads, parent; public int priority; public uint flags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string name;
    }
    const int V4 = 2, V6 = 23, AllTcp = 5, AllUdp = 1;

    static readonly HashSet<string> Engines = new HashSet<string> { "ffmpeg.exe", "ffprobe.exe", "magick.exe", "qpdf.exe", "tesseract.exe" };
    // Windows starts these for Quintray, so nobody can see from whom an order came. They are named, and
    // `setup.ts` decides (ADR 17).
    static readonly HashSet<string> Office = new HashSet<string> { "winword.exe", "excel.exe", "powerpnt.exe" };

    // A process and those that started it, if it is one of ours: an engine, or something that
    // Quintray has started. For all others it is null.
    static string ChainOf(uint id) {
        var all = new Dictionary<uint, Entry>();
        var shot = CreateToolhelp32Snapshot(2, 0);
        var entry = new Entry { size = (uint)Marshal.SizeOf(typeof(Entry)) };
        for (var more = Process32FirstW(shot, ref entry); more; more = Process32NextW(shot, ref entry)) all[entry.id] = entry;
        CloseHandle(shot);
        var chain = new List<string>();
        for (Entry it; chain.Count < 9 && all.TryGetValue(id, out it); id = it.parent) {
            var name = it.name.ToLowerInvariant();
            chain.Add(name);
            if (name.StartsWith("quintray") || (chain.Count == 1 && (Engines.Contains(name) || Office.Contains(name)))) return string.Join(" of ", chain);
        }
        return null;
    }

    // The one connection that ADR 11 accepts. The process has to have Microsoft's sign-in library, and
    // Windows has to remember the address under the right name.
    public static Func<string, bool> IsRemembered;
    static bool IsSignIn(uint id, string address) {
        try {
            foreach (ProcessModule part in Process.GetProcessById((int)id).Modules)
                if (part.ModuleName.ToLowerInvariant() == "oneauth.dll") return IsRemembered(address);
        } catch (Exception) { }
        return false;
    }

    static byte[] Read(bool tcp, int family) {
        var size = 0;
        if (tcp) GetExtendedTcpTable(IntPtr.Zero, ref size, false, family, AllTcp, 0);
        else GetExtendedUdpTable(IntPtr.Zero, ref size, false, family, AllUdp, 0);
        size += 8192;
        var memory = Marshal.AllocHGlobal(size);
        try {
            var failed = tcp ? GetExtendedTcpTable(memory, ref size, false, family, AllTcp, 0) : GetExtendedUdpTable(memory, ref size, false, family, AllUdp, 0);
            if (failed != 0) return new byte[4];
            var bytes = new byte[size];
            Marshal.Copy(memory, bytes, 0, size);
            return bytes;
        } finally { Marshal.FreeHGlobal(memory); }
    }

    static IEnumerable<KeyValuePair<uint, string>> Connections() {
        foreach (var family in new[] { V4, V6 }) {
            var length = family == V4 ? 4 : 16;
            var table = Read(true, family);
            var row = family == V4 ? 24 : 56;
            for (var i = 0; i < BitConverter.ToInt32(table, 0); i++) {
                var at = 4 + i * row;
                var address = new byte[length];
                Array.Copy(table, at + (family == V4 ? 12 : 24), address, 0, length);
                var port = at + (family == V4 ? 16 : 44);
                var remote = new IPAddress(address);
                if (IPAddress.IsLoopback(remote) || remote.Equals(IPAddress.Any) || remote.Equals(IPAddress.IPv6Any)) continue;
                yield return new KeyValuePair<uint, string>(BitConverter.ToUInt32(table, at + (family == V4 ? 20 : 52)), "TCP " + remote + " port " + (table[port] << 8 | table[port + 1]));
            }
            // Windows does not say where UDP goes. A socket on more than this PC is reason enough.
            table = Read(false, family);
            row = family == V4 ? 12 : 28;
            for (var i = 0; i < BitConverter.ToInt32(table, 0); i++) {
                var at = 4 + i * row;
                var address = new byte[length];
                Array.Copy(table, at, address, 0, length);
                if (IPAddress.IsLoopback(new IPAddress(address))) continue;
                yield return new KeyValuePair<uint, string>(BitConverter.ToUInt32(table, at + (family == V4 ? 8 : 24)), "UDP socket on " + new IPAddress(address));
            }
        }
    }

    public static void Run(string file, ref bool stop) {
        // Whose connection it is does not change while it is there. After that Windows may give the
        // same process number to another program, so every new connection is looked up again.
        var before = new Dictionary<string, string>();
        var known = new HashSet<string>();
        while (!stop) {
            var now = new Dictionary<string, string>();
            foreach (var one in Connections()) {
                string name;
                var which = one.Key + " " + one.Value;
                if (now.ContainsKey(which)) continue;
                if (!before.TryGetValue(which, out name)) name = ChainOf(one.Key);
                now[which] = name;
                if (name == null || !known.Add(name + " " + one.Value)) continue;
                var words = one.Value.Split(' ');
                var signIn = words[0] == "TCP" && name.StartsWith("msedgewebview2.exe of ") && IsSignIn(one.Key, words[1]);
                File.AppendAllText(file, name + " " + one.Value + (signIn ? " for sign-in at substrate.office.com" : "") + "\r\n");
            }
            before = now;
            Thread.Sleep(20);
        }
    }

    static bool ended;
    public static void UntilInputEnds(string file) {
        new Thread(() => { Console.In.ReadToEnd(); ended = true; }) { IsBackground = true }.Start();
        Console.WriteLine("watching");
        Run(file, ref ended);
    }
}
'@
[IO.File]::WriteAllText($Seen, '')
[Watch]::IsRemembered = {
    param($address)
    @(Get-DnsClientCache -Entry 'substrate.office.com' -ErrorAction SilentlyContinue).Data -contains $address
}
# The first question is slow, so it is asked before the watch begins.
[void][Watch]::IsRemembered.Invoke('')
[Watch]::UntilInputEnds($Seen)
