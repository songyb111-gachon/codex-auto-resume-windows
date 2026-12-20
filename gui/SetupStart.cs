// Codex Auto Resume - the setup program of the release an update goes to, started by this window (v0.6.28-beta.2).
//
// The bootstrap (scripts/bootstrap.ps1) downloads a release, checks it and unpacks it, and until now started its setup
// program itself: PowerShell starting a program nobody signed out of a temporary folder, which some security programs
// take for an attack (issue #80). Started by this window, the bootstrap is now told that the window can start that
// program (Variable), and then asks it to on a line of its own:
//
//     setup: start <the program> -Handover <update|another> -Edition <edition> [-SkipStartup] ...
//
// The answer goes back on the bootstrap's input: `started <process id>` and, once the program has ended, `ended <code>`;
// `refused` where Windows would not start it, which this window has then said; or `no`, and the bootstrap starts the
// program as it always did. Everything else stays the bootstrap's: the download, the checks, the wait for the program,
// the folder's removal and the last line. An older bootstrap does not know the variable and never prints the line; an
// older window never sets it and is never asked.
//
// The line is words, and words do not start a program here. The variable's value is a folder's name this window has just
// made up for this one run, and only a program inside THAT folder is started (Program): the bootstrap unpacks nowhere
// else when it was told one. No link may be on the way, the switches are the handover's own and nothing more than this
// window asked for, and it happens once. What runs is then what the bootstrap has just verified there.
//
// C# 5 only: the window is compiled by the in-box csc.

using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Text.RegularExpressions;
using System.Threading.Tasks;

namespace CodexAutoResume
{
    internal sealed class SetupStart
    {
        /// Tells the bootstrap that this window starts the setup program, and in which folder it must unpack the release:
        /// 32 hexadecimal digits, the end of `codex-auto-resume-<them>` in the temporary folder.
        internal const string Variable = "CODEX_AUTO_RESUME_DASHBOARD_STARTS_SETUP";
        internal const string Line = "setup: start ";

        // The handover's words as the bootstrap writes them (BRIDGE.md section 3): nothing else is passed on.
        private static readonly Regex Switches = new Regex(
            "\\A-Handover (update|another) -Edition (standard|advanced)( -SkipStartup)?( -AllowEditionChange)?( -DeleteSavedAccounts)?\\z",
            RegexOptions.CultureInvariant);
        // A segment of the program's path, as the bootstrap reads the archive's word (Read-SetupHandover).
        private static readonly Regex Segment = new Regex("\\A[A-Za-z0-9_-]([A-Za-z0-9._-]*[A-Za-z0-9_-])?\\z",
                                                          RegexOptions.CultureInvariant);

        private readonly string token = Guid.NewGuid().ToString("N");
        private readonly string root, flag, page;
        private readonly object gate = new object();
        private bool asked;

        /// For the installation at `root`, a bootstrap run with `flag`, and the page this window stands on (or null).
        internal SetupStart(string root, string flag, string page)
        {
            this.root = root;
            this.flag = flag ?? "";
            this.page = page;
        }

        internal string Token { get { return token; } }

        /// The program a line asks this window to start, spelled by this window, and its switches - or null where it starts
        /// none. `said` is the line after Line; `temp` the temporary folder; `token` this run's folder; `flag` what the
        /// bootstrap was run with. Reads the folders on the way and nothing else.
        internal static string Program(string said, string temp, string token, string flag, out string switches)
        {
            switches = null;
            int at = (said ?? "").IndexOf(" -Handover ", StringComparison.Ordinal);
            if (at <= 0) return null;
            string words = said.Substring(at + 1);
            if (!Switches.IsMatch(words)) return null;
            // The mode of the run this window started, and only a change or a deletion it asked for.
            bool pick = flag.StartsWith("-Pick ", StringComparison.Ordinal);
            if (words.StartsWith("-Handover another ", StringComparison.Ordinal) != pick) return null;
            if (words.Contains(" -AllowEditionChange") && !(pick && Asked(flag, "-Force"))) return null;
            if (words.Contains(" -DeleteSavedAccounts") && !Asked(flag, "-DeleteSavedAccounts")) return null;
            try
            {
                string given = said.Substring(0, at);
                string folder = Path.Combine(Path.GetFullPath(temp), "codex-auto-resume-" + token, "unpacked");
                string inside = HandOver.SameFile(folder) + "\\";
                string path = HandOver.SameFile(given);
                if (!Path.IsPathRooted(given) || !path.StartsWith(inside, StringComparison.OrdinalIgnoreCase)) return null;
                string rest = path.Substring(inside.Length);
                if (!rest.EndsWith(".exe", StringComparison.OrdinalIgnoreCase)) return null;
                // From the run's own folder down to the program: each there, and none a link.
                if (Linked(Path.GetDirectoryName(folder)) || Linked(folder)) return null;
                string walked = folder;
                foreach (string part in rest.Split('\\'))
                {
                    if (!Segment.IsMatch(part)) return null;
                    walked = Path.Combine(walked, part);
                    if (Linked(walked)) return null;
                }
                if (!File.Exists(walked)) return null;
                switches = words;
                return walked;
            }
            catch (ArgumentException) { return null; }
            catch (IOException) { return null; }
            catch (NotSupportedException) { return null; }
            catch (UnauthorizedAccessException) { return null; }
        }

        /// Whether the bootstrap was run with this switch, a word of its own.
        private static bool Asked(string flag, string word)
        {
            return Array.IndexOf(flag.Split(' '), word) >= 0;
        }

        private static bool Linked(string path)
        {
            return (File.GetAttributes(path) & FileAttributes.ReparsePoint) != 0;
        }

        /// The line `said` (after Line) answered: the program started - as `answer` is told, `started` now and `ended` when
        /// it has - or the reason it was not. `agreed` is false where this window's question before the installation was not
        /// answered with yes. `heard` is told what a person reads where the program did not start. Once for one run.
        internal void Do(string said, bool agreed, Action<string> answer, Action<string> heard)
        {
            string switches = null;
            string program;
            lock (gate)
            {
                program = asked || !agreed ? null : Program(said, Path.GetTempPath(), token, flag, out switches);
                asked = true;
            }
            if (program == null)
            {
                answer("no");
                return;
            }
            Process run;
            try
            {
                using (Held(program)) run = Start(program, switches);
            }
            catch (Win32Exception error)
            {
                foreach (string line in InstallerFlow.RefusalLines(InstallerFlow.StartRefusal(program, error.NativeErrorCode),
                                                                  InstallerFlow.NothingMoved(root)))
                    heard(line);
                answer("refused");
                return;
            }
            answer("started " + run.Id.ToString(CultureInfo.InvariantCulture));
            // Waited for to the end on a thread of its own, however long this window waits for the bootstrap.
            Task.Factory.StartNew(delegate
            {
                using (run)
                {
                    run.WaitForExit();
                    answer("ended " + run.ExitCode.ToString(CultureInfo.InvariantCulture));
                }
            }, TaskCreationOptions.LongRunning);
        }

        /// This window stops waiting for the bootstrap (its clock ran out): where it has not answered yet, it never will, and
        /// says so now - `no`, the bootstrap starts the program itself, as it does for every other caller. A line that comes
        /// later is answered `no` as well. `answer` writes to the bootstrap's input, which the caller then closes.
        internal void Stop(Action<string> answer)
        {
            lock (gate)
            {
                if (asked) return;
                asked = true;
            }
            answer("no");
        }

        /// The program open for reading, so nobody writes over it between the look above and its start; null where it cannot
        /// be - another program has it open some way that does not allow that - and it is started all the same.
        private static FileStream Held(string program)
        {
            try { return File.Open(program, FileMode.Open, FileAccess.Read, FileShare.Read); }
            catch (IOException) { return null; }
            catch (UnauthorizedAccessException) { return null; }
        }

        private Process Start(string program, string switches)
        {
            var info = new ProcessStartInfo(program, switches);
            info.WorkingDirectory = Path.GetDirectoryName(program);
            info.UseShellExecute = false;
            info.CreateNoWindow = true;
            // What the bootstrap hands it (Start-Process, scripts/bootstrap.ps1): the installation, never elevated, the window
            // the installer leaves open, and the page the new one opens on - and neither word that was the bootstrap's own.
            info.EnvironmentVariables["CODEX_AUTO_RESUME_PLUGIN_HOME"] = root;
            info.EnvironmentVariables["__COMPAT_LAYER"] = "RunAsInvoker";
            info.EnvironmentVariables["CODEX_AUTO_RESUME_UPDATING_DASHBOARD"] = OwnId();
            if (page != null) info.EnvironmentVariables["CODEX_AUTO_RESUME_UPDATING_PAGE"] = page;
            else info.EnvironmentVariables.Remove("CODEX_AUTO_RESUME_UPDATING_PAGE");
            info.EnvironmentVariables.Remove(InstallerProgress.Variable);
            info.EnvironmentVariables.Remove(Variable);
            return Process.Start(info);
        }

        // This window's own id, as Windows was asked for it once (OwnProcess).
        private static string OwnId()
        {
            return OwnProcess.Id.ToString(CultureInfo.InvariantCulture);
        }
    }
}
