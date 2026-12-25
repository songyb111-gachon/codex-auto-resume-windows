// The watcher host's entry (v0.6.27, P6-DESIGN 1.4, 1.6, 1.8; seat S6.2b): CodexAutoResume.exe, one process that
// loads the core's DLL and draws the surfaces. It decides nothing about recovery, reads no state and starts no process:
// everything the watcher does is the core's, reached through the six exports (HostCore.cs).
//
// Main does only this:
//   1. the render and probe modes first (S6.3's SurfaceRender: a picture job or a probe answers, and no DLL is loaded);
//   2. SetDefaultDllDirectories(SYSTEM32), then LoadLibraryExW(<own folder>\the core's DLL) by its full path, before any
//      DllImport resolves - the imports bind to that module, so no copy in the current directory or on PATH is ever
//      loaded. A load that fails leaves the launcher's trace (errors.log and launcher.log) and ends with 1;
//   3. car_start({"argv", "home", "image"}): a reply whose "abi" is not 1, or that is not "ok", ends with 1 and one
//      launcher.log line;
//   4. the pump watches the file it was started from (HostImage, HostPump.cs): once nothing is there or another file
//      is, the core is asked to stop, as on its stop event (AUDIT-v0628 :136);
//   5. the STA message loop (GetMessageW/TranslateMessage/DispatchMessageW, as the reference's icon thread runs it)
//      until the core's "ended", then the process ends with its exit_code. The pump (HostPump.cs) pulls the events on
//      an MTA thread and posts one WM_APP message per event to a message-only window of this thread; the events are
//      handed to the surfaces here, on the thread that owns every window.
//
// The host uses no WinForms message loop. Its manifest declares no DPI awareness (src/gui/host.manifest):
// the surfaces switch their own calls to Per-Monitor-v2 inside a scope, as pythonw.exe's did.

using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

// The core's imports are looked for beside this program and in the system folder only, never the current directory or
// PATH (Main has already loaded <own folder>\the core's DLL by its full path before the first one resolves).
[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.AssemblyDirectory | DllImportSearchPath.System32)]

namespace CodexAutoResume
{
    internal static class HostMain
    {
        /// runtime/loop.py EXIT_ERROR: the host could not run the core.
        internal const int ExitError = 1;

        private const uint LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR = 0x00000100;
        private const uint LOAD_LIBRARY_SEARCH_SYSTEM32 = 0x00000800;
        private const int LaunchLogLines = 200;
        /// How long the host's end waits for the surfaces' log lines still queued (HostLog.Flush): long enough for the
        /// core to take each one, or for launcher.log to note it once the core has ended; a Post that hangs ends no later.
        internal const int LogDrainMilliseconds = 5000;

        [DllImport("kernel32.dll", SetLastError = true, ExactSpelling = true)]
        private static extern bool SetDefaultDllDirectories(uint directoryFlags);

        [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode, ExactSpelling = true)]
        private static extern IntPtr LoadLibraryExW(string fileName, IntPtr file, uint flags);

        // The window is kept for the process's life, and so is its procedure's delegate (as Python keeps `_proc`).
        private static HostWindow window;
        private static int exitCode = ExitError;

        [STAThread]
        private static int Main(string[] args)
        {
            int? rendered = SurfaceRender.Run();
            if (rendered.HasValue) return rendered.Value;
            int? probed = SurfaceRender.Probe(args);
            if (probed.HasValue) return probed.Value;
            string image = ImagePath();
            string folder = Path.GetDirectoryName(image);
            string home = HomeOf(args, image);
            string loadError = Load(folder);
            if (loadError != null)
            {
                string reason = HostCore.Dll + " could not be loaded from " + folder + " (" + loadError + "); not starting";
                // The launcher's trace of a failed start (P6-DESIGN 1.6): its `_complain` file, and its launcher.log line.
                Complain(home, reason);
                Note(home, "watcher launcher: " + reason);
                return ExitError;
            }
            string reply;
            try
            {
                reply = HostCore.Start(StartRequest(args, image));
            }
            catch (Exception exc)
            {
                Note(home, "watcher host: car_start failed (" + exc.GetType().Name + "); not starting");
                return ExitError;
            }
            string refusal = Refusal(reply);
            if (refusal != null)
            {
                Note(home, "watcher host: " + refusal + "; not starting");
                return ExitError;
            }
            window = new HostWindow();
            var pump = new HostPump(window.Handle, image);
            pump.MovedAside = () => Note(home, "watcher host: " + image +
                                               " was moved aside or replaced; stopping as on the stop event");
            window.Pump = pump;
            var log = new HostLog(home, new HostActionsPost());
            window.Surfaces = MakeSurfaces(log);
            window.Ended = code => exitCode = code;
            HostNumbers.Start(new HostActionsPost());
#if SOAK_PROBE
            HostSoakProbe.Start();
#endif
            pump.Start();
            HostWindow.Loop();
            // The lines the surfaces said last (as the watcher ended) are still on their worker, a background thread the
            // process's end would cut off: they are handed on before it ends (seat auditbugs).
            log.Flush(LogDrainMilliseconds);
            return exitCode;
        }

        /// The surfaces as Main makes them: their log line (the reference's `log=self.logger.info`, runtime/app.py:644)
        /// goes to the watcher's log through the core's `log` action, in the order the surfaces said them.
        internal static HostSurfaces MakeSurfaces(string home)
        {
            return MakeSurfaces(new HostLog(home, new HostActionsPost()));
        }

        /// The surfaces with `log` their log line, for the caller to flush at its end (Main does).
        internal static HostSurfaces MakeSurfaces(HostLog log)
        {
            var surfaces = new HostSurfaces();
            surfaces.Log = log.Write;
            return surfaces;
        }

        /// This program's own full path.
        internal static string ImagePath()
        {
            return Path.GetFullPath(System.Reflection.Assembly.GetEntryAssembly().Location);
        }

        /// The installation the host runs for: `--home <home>` where given, else the folder above app\bin.
        internal static string HomeOf(string[] args, string image)
        {
            for (int i = 0; i + 1 < args.Length; i++)
            {
                if (args[i] == "--home") return args[i + 1];
            }
            string bin = Path.GetDirectoryName(image);
            string app = bin == null ? null : Path.GetDirectoryName(bin);
            string home = app == null ? null : Path.GetDirectoryName(app);
            return home ?? bin ?? ".";
        }

        /// Loads <folder>\the core's DLL by its full path, the system folder the only other place searched; null when
        /// it loaded, else why not. The default directories are set first, so nothing later searches the current
        /// directory or PATH either.
        internal static string Load(string folder)
        {
            if (!SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32))
            {
                return "SetDefaultDllDirectories error " + Marshal.GetLastWin32Error();
            }
            string path = Path.Combine(folder ?? ".", HostCore.Dll);
            if (!File.Exists(path)) return "no such file";
            IntPtr module = LoadLibraryExW(path, IntPtr.Zero, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
            if (module == IntPtr.Zero) return "LoadLibraryExW error " + Marshal.GetLastWin32Error();
            return null;
        }

        /// `{"argv": [...], "home": null, "image": <own path>}`.
        internal static string StartRequest(string[] args, string image)
        {
            var argv = new List<object>();
            foreach (string arg in args) argv.Add(arg);
            var request = new Dictionary<string, object>();
            request["argv"] = argv;
            request["home"] = null;
            request["image"] = image;
            return Json.Write(request);
        }

        /// Why a car_start reply cannot be run with (an abi other than 1, or not ok), or null.
        internal static string Refusal(string reply)
        {
            var answer = reply == null ? null : Json.Parse(reply) as Dictionary<string, object>;
            if (answer == null) return "car_start gave no reply";
            object abi;
            // The window's reader gives every JSON number as a double (src/gui/SurfaceJson.cs).
            if (!answer.TryGetValue("abi", out abi) || !(abi is double) || (double)abi != HostCore.Abi)
            {
                return HostCore.Dll + " speaks another contract (abi " + (abi == null ? "none" : Convert.ToString(abi)) +
                       ", the host speaks " + HostCore.Abi + ")";
            }
            object ok;
            if (!answer.TryGetValue("ok", out ok) || !(ok is bool) || !(bool)ok)
            {
                object error;
                answer.TryGetValue("error", out error);
                return "car_start refused (" + (error == null ? "no reason" : Convert.ToString(error)) + ")";
            }
            return null;
        }

        private static string Stamp()
        {
            return DateTime.Now.ToString("[yyyy-MM-dd HH:mm:ss] ", System.Globalization.CultureInfo.InvariantCulture);
        }

        /// The launcher's `_complain` (scripts/watcher_launcher.py:181-189): one line in errors.log, written as Python's text
        /// stream in append mode writes it - UTF-8, "\n" as CRLF - and nothing else: the caller notes in launcher.log where
        /// the launcher notes. A reason UTF-8 cannot encode (a lone surrogate) leaves the file opened and nothing written,
        /// as the reference's UnicodeEncodeError does.
        internal static void Complain(string home, string reason)
        {
            try
            {
                string logs = Path.Combine(home, "logs");
                Directory.CreateDirectory(logs);
                using (var stream = new FileStream(Path.Combine(logs, "errors.log"), FileMode.Append, FileAccess.Write,
                                                   FileShare.ReadWrite))
                {
                    byte[] line = Strict.GetBytes(Crlf(Stamp() + "watcher launcher: " + reason + "\n"));
                    stream.Write(line, 0, line.Length);
                }
            }
            catch (Exception)
            {
            }
        }

        /// The launcher's `_note` (scripts/watcher_launcher.py:197-220): launcher.log read as `read_text(errors="replace")`
        /// reads it (UTF-8, a byte order mark kept, every CRLF and lone CR a line feed), split as `str.splitlines` splits,
        /// its last 200 lines kept, this one added, and the whole written back as `write_text` writes it (each "\n" CRLF).
        /// A text UTF-8 cannot encode leaves the file empty, as the reference's write_text truncates it and then raises.
        internal static void Note(string home, string text)
        {
            try
            {
                string logs = Path.Combine(home, "logs");
                Directory.CreateDirectory(logs);
                string path = Path.Combine(logs, "launcher.log");
                var lines = new List<string>();
                if (File.Exists(path))
                {
                    string read = PythonText(File.ReadAllBytes(path)).Replace("\r\n", "\n").Replace('\r', '\n');
                    lines = SplitLines(read);
                    if (lines.Count > LaunchLogLines) lines.RemoveRange(0, lines.Count - LaunchLogLines);
                }
                lines.Add(Stamp() + text);
                byte[] body;
                try
                {
                    body = Strict.GetBytes(Crlf(string.Join("\n", lines) + "\n"));
                }
                catch (EncoderFallbackException)
                {
                    body = new byte[0];
                }
                File.WriteAllBytes(path, body);
            }
            catch (Exception)
            {
            }
        }

        /// UTF-8 that refuses what it cannot encode, as Python's "utf-8" codec does.
        private static readonly UTF8Encoding Strict = new UTF8Encoding(false, true);

        /// `bytes.decode("utf-8", errors="replace")`: each maximal invalid subpart one U+FFFD, as CPython replaces (an
        /// encoded surrogate, an overlong form, a code point past U+10FFFF and a cut sequence included). .NET's own
        /// decoder replaces some of them differently.
        internal static string PythonText(byte[] bytes)
        {
            var text = new StringBuilder(bytes.Length);
            int i = 0;
            while (i < bytes.Length)
            {
                int lead = bytes[i];
                if (lead < 0x80)
                {
                    text.Append((char)lead);
                    i++;
                    continue;
                }
                int need, low = 0x80, high = 0xBF, point;
                if (lead >= 0xC2 && lead <= 0xDF) { need = 1; point = lead & 0x1F; }
                else if (lead >= 0xE0 && lead <= 0xEF)
                {
                    need = 2;
                    point = lead & 0x0F;
                    if (lead == 0xE0) low = 0xA0;
                    if (lead == 0xED) high = 0x9F;
                }
                else if (lead >= 0xF0 && lead <= 0xF4)
                {
                    need = 3;
                    point = lead & 0x07;
                    if (lead == 0xF0) low = 0x90;
                    if (lead == 0xF4) high = 0x8F;
                }
                else
                {
                    text.Append('\uFFFD');
                    i++;
                    continue;
                }
                int at = i + 1;
                bool whole = true;
                for (int k = 0; k < need; k++, at++)
                {
                    int lo = k == 0 ? low : 0x80, hi = k == 0 ? high : 0xBF;
                    if (at >= bytes.Length || bytes[at] < lo || bytes[at] > hi)
                    {
                        whole = false;
                        break;
                    }
                    point = (point << 6) | (bytes[at] & 0x3F);
                }
                if (!whole)
                {
                    text.Append('\uFFFD');
                    i = at;
                    continue;
                }
                text.Append(char.ConvertFromUtf32(point));
                i = at;
            }
            return text.ToString();
        }

        /// Python's text stream on Windows: every "\n" written as "\r\n".
        private static string Crlf(string text)
        {
            return text.Replace("\n", "\r\n");
        }

        /// `str.splitlines()`: a line ends at "\n", "\r", "\v", "\f", U+001C-U+001E, U+0085, U+2028 or U+2029 (a "\r\n"
        /// pair ends one line), and a break at the very end starts no empty line.
        internal static List<string> SplitLines(string text)
        {
            var lines = new List<string>();
            int start = 0, i = 0;
            while (i < text.Length)
            {
                char c = text[i];
                bool lineBreak = c == '\n' || c == '\r' || c == '\v' || c == '\f' || c == '\u001c' || c == '\u001d' ||
                                 c == '\u001e' || c == '\u0085' || c == '\u2028' || c == '\u2029';
                if (!lineBreak)
                {
                    i++;
                    continue;
                }
                lines.Add(text.Substring(start, i - start));
                i += c == '\r' && i + 1 < text.Length && text[i + 1] == '\n' ? 2 : 1;
                start = i;
            }
            if (start < text.Length) lines.Add(text.Substring(start));
            return lines;
        }
    }

    /// The surfaces' log lines, posted in order on one worker at a time (an action never runs on the UI thread): each one
    /// is the core's `log` action, which writes it into the watcher's log (Watcher::info). A line the core does not take
    /// (not started, no home, or the call failed) is noted in launcher.log as HostMain.Note notes, so it is never lost -
    /// also at the host's end, which waits for the lines still queued (Flush) before the process ends.
    internal sealed class HostLog
    {
        private readonly string home;
        private readonly IHostActions actions;
        private readonly Queue<string> waiting = new Queue<string>();
        private bool draining;

        internal HostLog(string home, IHostActions actions)
        {
            this.home = home;
            this.actions = actions;
        }

        internal void Write(string line)
        {
            // A line the reference's log handler cannot encode (a lone surrogate) is a record it drops: written nowhere.
            if (Unwritable(line)) return;
            lock (waiting)
            {
                waiting.Enqueue(line ?? "");
                if (draining) return;
                draining = true;
            }
            System.Threading.ThreadPool.QueueUserWorkItem(unused => Drain());
        }

        private void Drain()
        {
            while (true)
            {
                string line;
                lock (waiting)
                {
                    if (waiting.Count == 0)
                    {
                        draining = false;
                        System.Threading.Monitor.PulseAll(waiting);
                        return;
                    }
                    line = waiting.Dequeue();
                }
                if (!Taken(line)) HostMain.Note(home, "watcher host: " + line);
            }
        }

        /// Waits, at most `milliseconds`, until every line written before this call has been handed on (taken by the core,
        /// or noted in launcher.log): true when none is left. The worker is a background thread, so the host's end calls
        /// this before its process ends (HostMain.Main).
        internal bool Flush(int milliseconds)
        {
            DateTime until = DateTime.UtcNow.AddMilliseconds(milliseconds);
            lock (waiting)
            {
                while (draining || waiting.Count > 0)
                {
                    int left = (int)(until - DateTime.UtcNow).TotalMilliseconds;
                    if (left <= 0 || !System.Threading.Monitor.Wait(waiting, left)) return !draining && waiting.Count == 0;
                }
                return true;
            }
        }

        /// Whether UTF-8 cannot encode `line` (an unpaired surrogate).
        internal static bool Unwritable(string line)
        {
            if (line == null) return false;
            for (int i = 0; i < line.Length; i++)
            {
                if (char.IsHighSurrogate(line[i]) && i + 1 < line.Length && char.IsLowSurrogate(line[i + 1])) i++;
                else if (char.IsSurrogate(line[i])) return true;
            }
            return false;
        }

        private bool Taken(string line)
        {
            try
            {
                var fields = new Dictionary<string, object>();
                fields["line"] = line;
                var answer = Json.Parse(actions.Post(HostActions.Log, fields)) as Dictionary<string, object>;
                object ok;
                return answer != null && answer.TryGetValue("ok", out ok) && ok is bool && (bool)ok;
            }
            catch (Exception)
            {
                return false;
            }
        }
    }

    /// The host's part of the watcher's number line (car-watcher's module numbers writes it every ten minutes): once a minute,
    /// on a pool thread, the managed heap as the runtime counts it now (nothing is collected for it), how many full
    /// collections there were and how often the popup opened. Three numbers and nothing else; a post that fails is
    /// dropped, and the line then leaves them out.
    internal static class HostNumbers
    {
        internal const int EveryMilliseconds = 60000;
        private static System.Threading.Timer timer;

        internal static void Start(IHostActions actions)
        {
            timer = new System.Threading.Timer(unused => Post(actions), null, EveryMilliseconds, EveryMilliseconds);
        }

        internal static void Post(IHostActions actions)
        {
            try
            {
                var fields = new Dictionary<string, object>();
                fields["managed"] = (double)GC.GetTotalMemory(false);
                fields["collections"] = (double)GC.CollectionCount(GC.MaxGeneration);
                fields["popups"] = (double)PopupWindow.Openings;
                actions.Post(HostActions.Numbers, fields);
            }
            catch (Exception)
            {
            }
        }
    }

#if SOAK_PROBE
    /// The soak's managed-memory probe (seat soakmem), compiled only with /define:SOAK_PROBE, which tests/rustdiff/soak.py
    /// passes for `--probe` and scripts/build/make_gui.ps1 never does (tests/test_rustdiff_soak.py reads a host built without it for
    /// the probe's variable). With CAR_SOAK_PROBE naming a file, every 30 s one line is appended to it: the managed heap
    /// as GC.GetTotalMemory(false) counts it, the same after GC.Collect(), WaitForPendingFinalizers() and Collect() again
    /// (GetTotalMemory(true)), and each generation's collection count before the forced ones; and (seat memfix2) every
    /// byte the runtime has handed out so far (AppDomain.MonitoringTotalAllocatedMemorySize). With CAR_SOAK_HOST_LEAVE set
    /// the collections are not forced, so the runtime's own pace shows. Numbers only.
    internal static class HostSoakProbe
    {
        private static System.Threading.Timer timer;
        private static readonly System.Diagnostics.Stopwatch Since = System.Diagnostics.Stopwatch.StartNew();

        internal static void Start()
        {
            string path = Environment.GetEnvironmentVariable("CAR_SOAK_PROBE");
            if (string.IsNullOrEmpty(path)) return;
            AppDomain.MonitoringIsEnabled = true;
            timer = new System.Threading.Timer(unused => Write(path), null, 30000, 30000);
        }

        private static void Write(string path)
        {
            try
            {
                long before = GC.GetTotalMemory(false);
                int gen0 = GC.CollectionCount(0), gen1 = GC.CollectionCount(1), gen2 = GC.CollectionCount(2);
                // CAR_SOAK_HOST_LEAVE (seat memfix2): the host's own collections only, as a shipped host has them; the
                // line's managed_after is then -1.
                long after = -1;
                if (string.IsNullOrEmpty(Environment.GetEnvironmentVariable("CAR_SOAK_HOST_LEAVE")))
                {
                    GC.Collect();
                    GC.WaitForPendingFinalizers();
                    GC.Collect();
                    after = GC.GetTotalMemory(true);
                }
                string line = string.Format(System.Globalization.CultureInfo.InvariantCulture,
                    "{{\"host\": {{\"t\": {0:F1}, \"managed_before\": {1}, \"managed_after\": {2}, \"gen0\": {3}, " +
                    "\"gen1\": {4}, \"gen2\": {5}, \"allocated\": {6}}}}}\n", Since.Elapsed.TotalSeconds, before, after,
                    gen0, gen1, gen2, AppDomain.CurrentDomain.MonitoringTotalAllocatedMemorySize);
                byte[] bytes = Encoding.ASCII.GetBytes(line);
                for (int attempt = 0; attempt < 50; attempt++)
                {
                    try
                    {
                        using (var stream = new FileStream(path, FileMode.Append, FileAccess.Write,
                                                           FileShare.ReadWrite | FileShare.Delete))
                        {
                            stream.Write(bytes, 0, bytes.Length);
                        }
                        return;
                    }
                    catch (IOException)
                    {
                        System.Threading.Thread.Sleep(20);
                    }
                }
            }
            catch (Exception)
            {
            }
        }
    }
#endif
}
