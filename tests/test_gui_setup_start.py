r"""The Dashboard starts the setup program of the release its update goes to, and only that (v0.6.28-beta.2, seat nostart;
plans/v0628-nops, stage 1b; src/gui/SetupStart.cs).

* ProgramTests - which line starts a program: one in the folder this window named for this run, with no link on the way and
  no switch it did not ask for; everything else starts nothing.
* RunTests - the window's own StartBootstrap (src/gui/DashboardMaintenance.cs) around the whole scripts/bootstrap.ps1, with
  tests/test_setup_handover.py's scratch plugin, stubbed network and stand-in setup program: who starts it, what it is
  handed, what is said where Windows will not start it, that a run whose lines nobody reads asks for nothing, and that a
  window that stops waiting (its clock) leaves the start to the bootstrap at once.

The window is compiled and never shown: a console host of this test calls its static members through reflection.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

import guiscan  # noqa: E402
import test_setup_handover as handover  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
TABLE = json.loads((ROOT / "tests" / "data" / "start_refusals.json").read_text(encoding="utf-8"))
VARIABLE = "CODEX_AUTO_RESUME_DASHBOARD_STARTS_SETUP"
FOLDER_DIGITS = "0123456789abcdef0123456789abcdef"

HOST = r"""
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Text;

static class Host
{
    const BindingFlags Any = BindingFlags.Static | BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public;

    static int Main(string[] arguments)
    {
        var said = new StringBuilder();
        Action<string, string> say = (key, value) => { lock (said) said.Append(key).Append('\t').Append(value).Append('\n'); };
        Assembly window = Assembly.LoadFile(Environment.GetEnvironmentVariable("CAR_EXE"));
        Type start = window.GetType("CodexAutoResume.SetupStart", true), form = window.GetType("CodexAutoResume.SettingsForm", true);
        if (arguments[0] == "program")
        {
            foreach (string line in File.ReadAllLines(Environment.GetEnvironmentVariable("CAR_LINES")))
            {
                string[] each = line.Split('\t');
                var given = new object[] { each[1], each[2], each[3], each[4], null };
                object found = start.GetMethod("Program", Any).Invoke(null, given);
                say(each[0], (found ?? "-") + "|" + (given[4] ?? "-"));
            }
        }
        else if (arguments[0] == "twice")
        {
            object one = Activator.CreateInstance(start, Any, null, new object[] { "C:\\home", "-Update -AskFirst", null }, null);
            string program = Path.Combine(Path.GetTempPath(), "codex-auto-resume-" + start.GetProperty("Token", Any).GetValue(one, null),
                                          "unpacked", "setup.exe");
            Directory.CreateDirectory(Path.GetDirectoryName(program));
            File.Copy(Environment.GetEnvironmentVariable("CAR_PROGRAM"), program);
            Action<string> answer = delegate(string line) { say("answer", line); }, heard = delegate(string line) { say("heard", line); };
            foreach (string each in arguments[1].Split(','))
                start.GetMethod("Do", Any).Invoke(one, new object[] { program + " -Handover update -Edition standard", each == "yes", answer, heard });
            System.Threading.Thread.Sleep(int.Parse(arguments[2]));
        }
        else
        {
            say("host", Process.GetCurrentProcess().Id.ToString());
            string agreed = arguments[1];
            // "hurried": the lines are heard, no question is asked, and the window's clock runs out at once.
            bool hurried = agreed == "hurried";
            if (hurried)
                form.GetField("Heard", Any).SetValue(null, new Action<string>(delegate(string line) { say("heard", line); }));
            else if (agreed != "silent")
            {
                form.GetField("Heard", Any).SetValue(null, new Action<string>(delegate(string line) { say("heard", line); }));
                form.GetField("Asked", Any).SetValue(null, new Func<string, bool>(delegate(string notes) { return agreed == "yes"; }));
            }
            form.GetField("UpdatingPage", Any).SetValue(null, "--page=pending");
            var given = new object[] { Environment.GetEnvironmentVariable("CAR_HOME"), Environment.GetEnvironmentVariable("CAR_WRAPPER"),
                                       hurried ? "-Update" : "-Update -AskFirst", hurried ? 1 : 240000, null, null, 0 };
            say("ran", (string)form.GetMethod("StartBootstrap", Any).Invoke(null, given));
            say("code", given[6].ToString());
            foreach (string line in ((string)(given[4] ?? "")).Split('\n')) say("printed", line);
            say("errors", ((string)(given[5] ?? "")).Replace('\n', ' ').Replace('\r', ' '));
            if (hurried)
            {
                // This window still stands (nothing collected, nothing exited): what the bootstrap did meanwhile.
                string handed = Environment.GetEnvironmentVariable("CAR_HANDED");
                var waited = Stopwatch.StartNew();
                while (waited.ElapsedMilliseconds < 120000
                       && !(File.Exists(handed) && Directory.GetDirectories(Path.GetTempPath(), "codex-auto-resume-*").Length == 0))
                    System.Threading.Thread.Sleep(100);
                say("meanwhile", File.Exists(handed) ? "handed over" : "nothing");
                GC.KeepAlive(form);
            }
        }
        File.WriteAllText(Environment.GetEnvironmentVariable("CAR_SAID"), said.ToString(), new UTF8Encoding(false));
        return 0;
    }
}
"""

# The stand-in of test_setup_handover, with the words the window hands it or must not, and who started it.
TELLS = handover.STAND_IN.replace("static class Program\n{\n", r"""static class Program
{
    struct Basic { internal IntPtr Code, Peb, Mask, Priority, Id, Parent; }
    [System.Runtime.InteropServices.DllImport("ntdll.dll")]
    static extern int NtQueryInformationProcess(IntPtr process, int which, ref Basic found, int size, out int used);

""").replace('            text.Append("lock=")', r"""            var basic = new Basic();
            int used;
            NtQueryInformationProcess(System.Diagnostics.Process.GetCurrentProcess().Handle, 0, ref basic,
                                      System.Runtime.InteropServices.Marshal.SizeOf(basic), out used);
            text.Append("parent=").Append(basic.Parent.ToInt64()).Append('\n');
            text.Append("here=").Append(Environment.CurrentDirectory == folder).Append('\n');
            foreach (string name in new[] { "CODEX_AUTO_RESUME_UPDATING_DASHBOARD", "CODEX_AUTO_RESUME_UPDATING_PAGE",
                                            "CODEX_AUTO_RESUME_PROGRESS_LINES", "CODEX_AUTO_RESUME_DASHBOARD_STARTS_SETUP" })
                text.Append(name).Append('=').Append(Environment.GetEnvironmentVariable(name) ?? "-").Append('\n');
            text.Append("lock=")""")

BUILT = {}


def built() -> dict:
    """The window, this test's host and the stand-in, compiled once for the module."""
    if not BUILT:
        folder = tempfile.TemporaryDirectory(prefix="car-setup-start-")
        unittest.addModuleCleanup(folder.cleanup)
        work = Path(folder.name)
        window = work / "CodexAutoResumeSettings.exe"
        subprocess.run([str(handover.CSC), "/nologo", "/target:winexe", "/platform:x64", "/out:" + str(window),
                        "/reference:System.dll", "/reference:System.Drawing.dll", "/reference:System.Windows.Forms.dll",
                        *[str(path) for path in guiscan.sources()]], check=True, capture_output=True, timeout=300,
                       creationflags=NO_WINDOW)
        BUILT.update(window=window, host=handover.compiled(HOST, work / "host.exe", "exe"),
                     tells=handover.compiled(TELLS, work / "tells.exe", "winexe"))
    return BUILT


class Hosted(unittest.TestCase):
    def ask(self, *words: str, **environment) -> list:
        """The host run with `words`: what it said, as (key, value) in order."""
        with tempfile.TemporaryDirectory() as folder:
            said = Path(folder) / "said.txt"
            kept = {name: value for name, value in os.environ.items() if not name.upper().startswith("CODEX_AUTO_RESUME_")}
            done = subprocess.run([str(built()["host"]), *words], capture_output=True, text=True, encoding="locale",
                                  errors="replace", timeout=300,
                                  creationflags=NO_WINDOW, stdin=subprocess.DEVNULL,
                                  env=dict(kept, CAR_EXE=str(built()["window"]), CAR_SAID=str(said), **environment))
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            return [tuple(line.split("\t", 1)) for line in said.read_text(encoding="utf-8").splitlines()]


@unittest.skipUnless(handover.POWERSHELL.is_file() and handover.CSC.is_file(), "needs Windows PowerShell and the in-box C# compiler")
class ProgramTests(Hosted):
    UPDATE, PICK = "-Update -AskFirst", "-Pick 9.9.8 -Edition Standard -Force -DeleteSavedAccounts"
    WORDS = " -Handover update -Edition standard"

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.temp = Path(folder.name).resolve() / "temp"
        self.unpacked = self.temp / ("codex-auto-resume-" + FOLDER_DIGITS) / "unpacked"
        self.program = self.unpacked / "payload" / "app" / "bin" / "setup.exe"
        self.program.parent.mkdir(parents=True)
        self.program.write_bytes(b"MZ")

    def answers(self, lines: dict) -> dict:
        path = self.temp.parent / "lines.txt"
        path.write_text("".join("%s\t%s\t%s\t%s\t%s\n" % (name, said, self.temp, FOLDER_DIGITS, flag)
                                for name, (said, flag) in lines.items()), encoding="utf-8")
        return dict(self.ask("program", CAR_LINES=str(path)))

    def test_the_program_of_this_run_is_started_with_the_switches_it_asked_for(self):
        pick = " -Handover another -Edition standard -SkipStartup -AllowEditionChange -DeleteSavedAccounts"
        said = self.answers({"update": (str(self.program) + self.WORDS, self.UPDATE),
                             "case": (str(self.program).upper() + self.WORDS, self.UPDATE),
                             "pick": (str(self.program) + pick, self.PICK)})
        self.assertEqual(said["update"], str(self.program) + "|" + self.WORDS.strip())
        self.assertEqual(said["case"].lower(), (str(self.program) + "|" + self.WORDS.strip()).lower())
        self.assertEqual(said["pick"], str(self.program) + "|" + pick.strip())

    def test_every_other_program_is_refused(self):
        outside = self.temp / "setup.exe"
        other = self.temp / ("codex-auto-resume-" + FOLDER_DIGITS[::-1]) / "unpacked" / "setup.exe"
        beside = self.unpacked.parent / "setup.exe"
        text = self.unpacked / "setup.cmd"
        for path in (outside, other, beside, text):
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"MZ")
        paths = {"outside": outside, "another run's folder": other, "beside what was unpacked": beside, "no program": text,
                 "not there": self.unpacked / "gone.exe", "a system program": Path(os.environ["SystemRoot"]) / "System32" / "where.exe",
                 "climbing out": str(self.unpacked) + "\\..\\setup.exe", "a stream": str(self.program) + ":hidden.exe",
                 "a name alone": "setup.exe", "nothing": ""}
        said = self.answers({name: (str(path) + self.WORDS, self.UPDATE) for name, path in paths.items()})
        self.assertEqual(said, dict.fromkeys(paths, "-|-"))

    def test_a_link_on_the_way_is_refused_wherever_it_is(self):
        elsewhere = self.temp / "elsewhere"
        (elsewhere / "app" / "bin").mkdir(parents=True)
        (elsewhere / "app" / "bin" / "setup.exe").write_bytes(b"MZ")
        linked = self.unpacked / "linked"
        subprocess.run(["cmd", "/c", "mklink", "/J", str(linked), str(elsewhere)], check=True, capture_output=True,
                       creationflags=NO_WINDOW)
        self.addCleanup(lambda: linked.exists() and os.rmdir(linked))
        path = linked / "app" / "bin" / "setup.exe"
        self.assertTrue(path.is_file())
        self.assertEqual(self.answers({"linked": (str(path) + self.WORDS, self.UPDATE)}), {"linked": "-|-"})
        # The run's own folder itself, its name a link to one that holds a program.
        work = self.unpacked.parent
        moved = self.temp / "moved"
        os.rmdir(linked)
        work.rename(moved)
        subprocess.run(["cmd", "/c", "mklink", "/J", str(work), str(moved)], check=True, capture_output=True,
                       creationflags=NO_WINDOW)
        self.addCleanup(lambda: os.path.isjunction(work) and os.rmdir(work))
        self.assertTrue(self.program.is_file())
        self.assertEqual(self.answers({"work": (str(self.program) + self.WORDS, self.UPDATE)}), {"work": "-|-"})

    def test_no_switch_is_passed_on_that_this_window_did_not_ask_for(self):
        words = {"none": ("", self.UPDATE), "another program's": (self.WORDS + " -Purge", self.UPDATE),
                 "a second command": (self.WORDS + " & calc", self.UPDATE),
                 "a pick in an update": (" -Handover another -Edition standard", self.UPDATE),
                 "an update in a pick": (self.WORDS, self.PICK),
                 "an edition change nobody asked for": (" -Handover another -Edition advanced -AllowEditionChange",
                                                        "-Pick 9.9.8 -Edition Standard"),
                 "in an update": (self.WORDS + " -AllowEditionChange", self.UPDATE),
                 "accounts nobody gave up": (" -Handover another -Edition standard -AllowEditionChange -DeleteSavedAccounts",
                                             "-Pick 9.9.8 -Edition Standard -Force")}
        said = self.answers({name: (str(self.program) + word, flag) for name, (word, flag) in words.items()})
        self.assertEqual(said, dict.fromkeys(words, "-|-"))


@unittest.skipUnless(handover.POWERSHELL.is_file() and handover.CSC.is_file(), "needs Windows PowerShell and the in-box C# compiler")
class RunTests(handover.HandoverRunTests, Hosted):
    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        cls.gui = built()["tells"].read_bytes()

    def update(self, agreed: str, program: bytes | None = None, code: int = 0, **more) -> dict:
        """An update to 9.9.9 run by the window's StartBootstrap: {"heard": [...], "printed": [...], "ran", "code", "host"}."""
        self.installation("0.6.0")
        served = self.archive(program=program)
        total = self.root / "served.sha256"
        total.write_text(handover.hashlib.sha256(served.read_bytes()).hexdigest() + "  served.zip\n", encoding="utf-8")
        wrapper = self.root / "wrapper.ps1"
        wrapper.write_text(handover.RUN, encoding="utf-8-sig")
        said = self.ask("run", agreed, CODEX_AUTO_RESUME_OUTSIDE="1", TEMP=str(self.temp), TMP=str(self.temp),
                        CAR_HOME=str(self.home), CAR_WRAPPER=str(wrapper), CAR_SCRIPT=str(self.plugin / "scripts" / "bootstrap.ps1"),
                        CAR_ARGUMENTS=json.dumps({"Update": True} if agreed in ("silent", "hurried") else {"Update": True, "AskFirst": True}),
                        CAR_REQUESTS=str(self.requests), CAR_INSTALLED=str(self.installed), CAR_HANDED=str(self.handed),
                        CAR_LATEST=handover.TAG + "v9.9.9", CAR_ZIP=str(served), CAR_SUM=str(total), CAR_SETUP_CODE=str(code), **more)
        found = {"heard": [], "printed": []}
        for key, value in said:
            if key in ("heard", "printed"):
                found[key].append(value)
            else:
                found[key] = value
        return found

    def test_the_window_starts_the_setup_program_and_the_bootstrap_says_the_end(self):
        said = self.update("yes", code=3)
        self.assertEqual((said["ran"], said["code"], said["errors"]), ("done", "17", ""), said["printed"][-8:])
        got = self.handed_over()
        self.assertEqual(got["parent"], said["host"], "the window started it, not PowerShell")
        self.assertEqual(got["arguments"], ["-Handover", "update", "-Edition", "standard"])
        self.assertEqual((got["home"], got["here"], got["compat"], got["lock"]), (str(self.home), "True", "RunAsInvoker", "free"))
        self.assertEqual((got["CODEX_AUTO_RESUME_UPDATING_DASHBOARD"], got["CODEX_AUTO_RESUME_UPDATING_PAGE"]), (said["host"], "pending"))
        self.assertEqual((got["CODEX_AUTO_RESUME_PROGRESS_LINES"], got[VARIABLE]), ("-", "-"))
        self.assertIn("update: handover 0.6.0 9.9.9 3", said["printed"])
        self.assertLeftNothing()

    def test_a_no_to_the_update_starts_nothing(self):
        said = self.update("later")
        self.assertIn("update: later 0.6.0 9.9.9", said["printed"])
        self.assertFalse(self.handed.exists())
        self.assertLeftNothing()

    def test_a_run_nobody_listens_to_is_the_bootstraps_own(self):
        """And a word left in this window's own environment is not passed on as if it were this run's."""
        said = self.update("silent", **{VARIABLE: FOLDER_DIGITS})
        self.assertEqual((said["ran"], said["code"]), ("done", "17"), said["printed"][-8:])
        self.assertEqual([line for line in said["printed"] if line.startswith("setup: ")], [])
        self.assertNotEqual(self.handed_over()["parent"], said["host"])

    def test_a_window_that_stops_waiting_leaves_the_start_to_the_bootstrap_at_once(self):
        """Its clock runs out (1 ms here, 20 minutes in the Dashboard), and the window says StillRunning, "carries on in the
        background". It answers the start it will never make `no` and ends the bootstrap's input: the bootstrap starts the
        setup program itself, as before v0.6.28, while this window still stands - not once it is collected."""
        said = self.update("hurried")
        self.assertEqual(said["ran"], "running", said["printed"][-8:])
        self.assertEqual(said["meanwhile"], "handed over", "the bootstrap waited on a window that had stopped waiting")
        got = self.handed_over()
        self.assertNotEqual(got["parent"], said["host"], "the bootstrap started it, not the window")
        self.assertEqual((got["compat"], got["arguments"]), ("RunAsInvoker", ["-Handover", "update", "-Edition", "standard"]))
        self.assertLeftNothing()

    def test_a_program_windows_will_not_start_is_said_in_the_installers_words(self):
        # Headers the bootstrap takes for a Windows program's, and nothing after them.
        said = self.update("yes", program=built()["tells"].read_bytes()[:1024])
        why = ["  [x]  " + TABLE["not_started"]["193"].replace("codex-auto-resume.exe", "setup.exe"), TABLE["nothing_changed"]] + TABLE["more"]
        self.assertEqual((said["ran"], said["code"]), ("done", "1"), said["printed"][-8:])
        for lines in (said["heard"], said["printed"]):
            self.assertEqual(lines[lines.index(why[0]):][:4], why)
            self.assertEqual(sum("[x]" in line for line in lines), 1, "said once")
        self.assertFalse(self.handed.exists())
        self.assertLeftNothing()

    def test_one_line_is_answered_and_only_after_a_yes(self):
        for answers, wanted in (("yes,yes", ["started", "no", "ended 0"]), ("no,yes", ["no", "no"])):
            with self.subTest(answers):
                for old in self.temp.glob("codex-auto-resume-*"):
                    handover.shutil.rmtree(old)
                self.handed.unlink(missing_ok=True)
                said = self.ask("twice", answers, "4000" if "started" in wanted else "500", TEMP=str(self.temp), TMP=str(self.temp),
                                CAR_PROGRAM=str(built()["tells"]), CAR_HANDED=str(self.handed), CAR_SETUP_CODE="0")
                got = [value.split(" ")[0] if value.startswith("started ") else value for _, value in said]
                self.assertEqual(sorted(got), sorted(wanted))
                self.assertEqual(self.handed.exists(), "started" in wanted)


for _name in [name for name in dir(handover.HandoverRunTests) if name.startswith("test_")]:
    setattr(RunTests, _name, None)


if __name__ == "__main__":
    unittest.main()
