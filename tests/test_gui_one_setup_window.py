r"""One window for one installation (v0.6.28's live check, the maintainer 2026-12-21; src/gui/InstallerWindow.cs, Follow).

A release's setup program shows its steps in a window of its own, and the Dashboard's installer window stood beside it for as
long as the update took. Now it steps aside once that window is on the screen, and comes back where it has something to say.

* FolderTests - which line names the folder that window is known by, and that the bootstrap and the Dashboard write it so.
* WindowTests - the real window, shown modally over an owner as the Dashboard shows it, with a run that hands over to a
  stand-in for the setup program's window: on the screen until that one is, hidden while it is there, still one modal showing;
  gone with a run that ended well, back with one that did not, back where that window went and the run goes on, and never
  hidden for no window or for one of the same name from elsewhere.

Everything is shown on a desktop of this test's own, which nobody sees.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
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
DIGITS = "0123456789abcdef0123456789abcdef"
PROGRAM = "CodexAutoResumeSettings.exe"

# The setup program's window, as far as the Dashboard's looks at it: a Windows Forms window of a program of that name.
STAND_IN = r"""
using System;
using System.Windows.Forms;

static class StandIn
{
    [STAThread]
    static void Main(string[] arguments)
    {
        var form = new Form { Text = "stand-in" };
        var timer = new Timer { Interval = int.Parse(arguments[0]) };
        timer.Tick += delegate { form.Close(); };
        form.Shown += delegate { timer.Start(); };
        Application.Run(form);
    }
}
"""

HOST = r"""
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

static class Host
{
    const BindingFlags Any = BindingFlags.Static | BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public;
    delegate bool EachWindow(IntPtr window, IntPtr unused);

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Startup { public int Size; public string A, Desktop, Title; public int X, Y, W, H, CX, CY, Fill, Flags; public short Show, B; public IntPtr C, In, Out, Error; }
    [StructLayout(LayoutKind.Sequential)]
    struct Started { public IntPtr Process, Thread; public int Id, ThreadId; }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateDesktopW(string name, IntPtr device, IntPtr mode, int flags, uint access, IntPtr security);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool CreateProcessW(string program, StringBuilder line, IntPtr a, IntPtr b, bool inherit, int flags, IntPtr environment, string folder, ref Startup startup, out Started started);
    [DllImport("kernel32.dll")] static extern int WaitForSingleObject(IntPtr handle, int milliseconds);
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr process, out int code);
    [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr process, int code);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool EnumWindows(EachWindow each, IntPtr unused);
    [DllImport("user32.dll")] static extern int GetWindowThreadProcessId(IntPtr window, out int process);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr window, int which);

    static Assembly gui;
    static string mode, folder;
    static Form window;
    static volatile IntPtr handle;
    static volatile int standIn;
    static readonly Stopwatch clock = Stopwatch.StartNew();
    static readonly StringBuilder said = new StringBuilder();

    static Type T(string name) { return gui.GetType("CodexAutoResume." + name, true); }
    static ConstructorInfo Made(string name) { return T(name).GetConstructors(BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public)[0]; }
    static void Say(string key, object value) { lock (said) said.Append(key).Append('\t').Append(value).Append('\n'); }

    [STAThread]
    static int Main(string[] arguments)
    {
        if (arguments[0] != "inside") return OnItsOwnDesktop(arguments[0]);
        mode = arguments[1];
        try { Inside(); }
        catch (Exception error) { Say("error", error.ToString().Replace('\r', ' ').Replace('\n', ' ')); }
        File.WriteAllText(Environment.GetEnvironmentVariable("CAR_SAID"), said.ToString(), new UTF8Encoding(false));
        return 0;
    }

    static int OnItsOwnDesktop(string wanted)
    {
        string name = "CarOneWindow-" + Process.GetCurrentProcess().Id;
        if (CreateDesktopW(name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero) == IntPtr.Zero) return 91;
        var startup = new Startup { Desktop = "WinSta0\\" + name };
        startup.Size = Marshal.SizeOf(typeof(Startup));
        Started started;
        string own = Assembly.GetExecutingAssembly().Location;
        if (!CreateProcessW(own, new StringBuilder("\"" + own + "\" inside " + wanted), IntPtr.Zero, IntPtr.Zero, false, 0x08000000,
                            IntPtr.Zero, null, ref startup, out started)) return 92;
        if (WaitForSingleObject(started.Process, 90000) != 0) { TerminateProcess(started.Process, 93); return 93; }
        int code;
        GetExitCodeProcess(started.Process, out code);
        return code;
    }

    // The run the window hears: the bootstrap's line, the setup program's window for a while, and the run's own end.
    static int Run(object flow, Action<string> heard, Action<double> unpacked)
    {
        heard("  [ok] Verified");
        Thread.Sleep(600);
        heard("setup: start " + Path.Combine(folder, "payload\\app\\bin\\codex-auto-resume-setup.exe") + " -Handover update -Edition standard");
        if (mode != "none")
        {
            string program = mode == "stranger" ? Environment.GetEnvironmentVariable("CAR_STRANGER") : Path.Combine(folder, "payload\\CodexAutoResumeSettings.exe");
            using (var other = Process.Start(new ProcessStartInfo(program, mode == "gone" ? "1500" : "2500") { UseShellExecute = false }))
            {
                standIn = other.Id;
                other.WaitForExit();
                Say("gone", clock.ElapsedMilliseconds);
            }
        }
        Thread.Sleep(mode == "gone" ? 4000 : 1200);
        Say("ended", clock.ElapsedMilliseconds);
        return mode == "failed" ? 9 : (int)T("InstallerFlow").GetField("HandedOver", Any).GetValue(null);
    }

    static void Watch()
    {
        string last = null;
        int own = Process.GetCurrentProcess().Id;
        while (true)
        {
            IntPtr mine = handle;
            // From the moment it is first on the screen.
            if (mine != IntPtr.Zero && (last != null || IsWindowVisible(mine)))
            {
                bool theirs = false;
                bool shadow = false;
                EnumWindows(delegate(IntPtr each, IntPtr unused)
                {
                    int process;
                    if (!IsWindowVisible(each)) return true;
                    GetWindowThreadProcessId(each, out process);
                    if (process == standIn) theirs = true;
                    else if (process == own && GetWindow(each, 4) == mine) shadow = true;
                    return true;
                }, IntPtr.Zero);
                string now = (IsWindowVisible(mine) ? "shown" : "hidden") + " " + (theirs ? "theirs" : "-") + " " + (shadow ? "shadow" : "-");
                if (now != last) Say("state", clock.ElapsedMilliseconds + " " + now);
                last = now;
            }
            Thread.Sleep(20);
        }
    }

    static void Inside()
    {
        gui = Assembly.LoadFile(Environment.GetEnvironmentVariable("CAR_EXE"));
        folder = Environment.GetEnvironmentVariable("CAR_FOLDER");
        Say("corner", T("WindowShape").GetMethod("Wanted", Any).Invoke(null, null));
        object flow = Made("InstallerFlow").Invoke(new object[] { "update", folder, "standard", "standard", "9.9.9" });
        object words = Made("InstallerWords").Invoke(new object[] { null, "en" });
        ConstructorInfo made = Made("InstallerWindow");
        Delegate run = Delegate.CreateDelegate(made.GetParameters()[3].ParameterType, typeof(Host).GetMethod("Run", Any));
        window = (Form)made.Invoke(new object[] { flow, words, null, run, null, SystemFonts.MessageBoxFont });
        T("InstallerWindow").GetField("AloneFor", Any).SetValue(window, 1500);
        window.HandleCreated += delegate { handle = window.Handle; };
        window.HandleDestroyed += delegate { handle = IntPtr.Zero; };
        var owner = new Form { Text = "owner" };
        owner.Show();
        new Thread(Watch) { IsBackground = true }.Start();
        // The Finish page of a run that did not end well: said, then closed as a person closes it.
        var closer = new System.Windows.Forms.Timer { Interval = 100 };
        int seen = 0;
        closer.Tick += delegate
        {
            if ((string)T("InstallerWindow").GetField("page", Any).GetValue(window) != "finish" || ++seen < 6) return;
            closer.Stop();
            Say("finish", clock.ElapsedMilliseconds + " " + (IsWindowVisible(window.Handle) ? "shown" : "hidden"));
            window.Close();
        };
        closer.Start();
        PropertyInfo shut = T("InstallerWindow").GetProperty("Shut", Any), code = T("InstallerWindow").GetProperty("Code", Any);
        int showings = 0;
        do
        {
            showings++;
            window.ShowDialog(owner);
        }
        while (!(bool)shut.GetValue(window, null) && showings < 5);
        Say("showings", showings);
        Say("code", code.GetValue(window, null));
    }
}
"""


def _line(folder: str, words: str = "-Handover update -Edition standard") -> str:
    return "setup: start " + folder + r"\payload\app\bin\codex-auto-resume-setup.exe " + words


@unittest.skipUnless(handover.POWERSHELL.is_file() and handover.CSC.is_file(), "needs Windows PowerShell and the in-box C# compiler")
class OneWindow(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.work = Path(tempfile.mkdtemp(prefix="car-onewindow-")).resolve()
        cls.addClassCleanup(shutil.rmtree, cls.work, True)
        cls.window = cls.work / "window" / PROGRAM
        cls.window.parent.mkdir()
        subprocess.run([str(handover.CSC), "/nologo", "/target:winexe", "/platform:x64", "/out:" + str(cls.window),
                        "/reference:System.dll", "/reference:System.Drawing.dll", "/reference:System.Windows.Forms.dll",
                        *[str(path) for path in guiscan.sources()]], check=True, capture_output=True, timeout=300,
                       creationflags=NO_WINDOW)


class FolderTests(OneWindow):
    ASK = r"""
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
$any = [Reflection.BindingFlags]'Static,NonPublic,Public'
$assembly = [Reflection.Assembly]::LoadFile($env:CAR_EXE)
$asked = $assembly.GetType('CodexAutoResume.InstallerFlow', $true).GetMethod('HandedFolder', $any)
$lines = Get-Content -LiteralPath $env:CAR_LINES -Encoding UTF8 -Raw | ConvertFrom-Json
@{ prefix = $assembly.GetType('CodexAutoResume.SetupStart', $true).GetField('Line', $any).GetValue($null)
   folders = @($lines | ForEach-Object { [string]$asked.Invoke($null, [object[]]@([string]$_)) }) } | ConvertTo-Json -Compress
"""

    def test_only_the_bootstraps_own_line_names_the_folder(self):
        folder = r"C:\Users\Example User\AppData\Local\Temp\codex-auto-resume-%s\unpacked" % DIGITS
        cases = [(_line(folder), folder),
                 (_line(folder, "-Handover another -Edition advanced -SkipStartup"), folder),
                 (_line(folder.replace("C:", "d:")), folder.replace("C:", "d:")),
                 ("[ok] " + _line(folder), ""),
                 (_line(folder, "-Silent"), ""),
                 (_line(folder.replace(DIGITS, DIGITS[:-1])), ""),
                 (_line(folder.replace("unpacked", "other")), ""),
                 (_line(folder[2:]), ""),
                 ("setup: start ", ""), ("", "")]
        lines, probe = self.work / "lines.json", self.work / "ask.ps1"
        lines.write_text(json.dumps([line for line, _ in cases]), encoding="utf-8")
        probe.write_text(self.ASK, encoding="utf-8-sig")
        done = subprocess.run([str(handover.POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", str(probe)],
                              capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=120, creationflags=NO_WINDOW,
                              env=dict(os.environ, CAR_EXE=str(self.window), CAR_LINES=str(lines)))
        self.assertEqual(done.returncode, 0, done.stderr)
        answer = json.loads(done.stdout)
        self.assertEqual(answer["folders"], [folder for _, folder in cases])
        # The bootstrap writes the line the Dashboard starts the program by, and this window reads it.
        self.assertEqual(answer["prefix"], "setup: start ")
        script = (ROOT / "scripts" / "bootstrap.ps1").read_text(encoding="utf-8")
        self.assertIn("Write-Host ('setup: start ' + $Program + ' ' + ($Handed -join ' '))", script)


class WindowTests(OneWindow):
    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        # With the window program's own manifest: without one Windows tells a program it runs on Windows 8, and the window has no
        # corner and no shadow of its own.
        cls.host = cls.work / "host.exe"
        (cls.work / "host.cs").write_text(HOST, encoding="utf-8-sig")
        subprocess.run([str(handover.CSC), "/nologo", "/target:exe", "/platform:x64", "/out:" + str(cls.host),
                        "/win32manifest:" + str(ROOT / "src" / "gui" / "app.manifest"), "/reference:System.dll", "/reference:System.Core.dll",
                        "/reference:System.Drawing.dll", "/reference:System.Windows.Forms.dll", str(cls.work / "host.cs")],
                       check=True, capture_output=True, timeout=120, creationflags=NO_WINDOW)
        cls.unpacked = cls.work / ("codex-auto-resume-" + DIGITS) / "unpacked"
        (cls.unpacked / "payload").mkdir(parents=True)
        theirs = handover.compiled(STAND_IN, cls.unpacked / "payload" / PROGRAM, "winexe")
        cls.stranger = cls.work / "elsewhere" / PROGRAM
        cls.stranger.parent.mkdir()
        shutil.copy2(theirs, cls.stranger)

    def run_it(self, mode: str) -> dict:
        said = self.work / (mode + ".txt")
        done = subprocess.run([str(self.host), mode], capture_output=True, text=True, encoding="locale", errors="replace", timeout=150,
                              creationflags=NO_WINDOW, stdin=subprocess.DEVNULL,
                              env=dict(os.environ, CAR_EXE=str(self.window), CAR_SAID=str(said), CAR_FOLDER=str(self.unpacked),
                                       CAR_STRANGER=str(self.stranger)))
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        found: dict = {"states": []}
        for line in said.read_text(encoding="utf-8").splitlines():
            key, value = line.split("\t", 1)
            if key == "state":
                at, mine, theirs, shadow = value.split(" ")
                found["states"].append((int(at), mine, theirs, shadow))
            else:
                found[key] = value
        self.assertNotIn("error", found)
        # However it went, the window was shown modally once: nobody showed it again because its loop had ended.
        self.assertEqual(found["showings"], "1", found)
        self.assertEqual(found["states"][0][1], "shown", found)
        return found

    def hidden_from(self, found: dict) -> int:
        """When the window stepped aside: with the setup program's window on the screen, within a second and a half of it."""
        states = found["states"]
        theirs = next(at for at, _, there, _ in states if there == "theirs")
        hidden = next((at for at, mine, there, _ in states if mine == "hidden" and there == "theirs"), None)
        self.assertIsNotNone(hidden, found)
        self.assertLess(hidden - theirs, 1500, found)
        self.assertFalse([at for at, mine, there, _ in states if mine == "hidden" and at < theirs], found)
        return hidden

    def test_it_steps_aside_for_the_setup_programs_window_and_never_comes_back_after_a_run_that_ended_well(self):
        found = self.run_it("well")
        hidden = self.hidden_from(found)
        after = [state for state in found["states"] if state[0] > hidden]
        self.assertFalse([state for state in after if state[1] == "shown"], found)
        # Its shadow is a window of its own, where it has one (Windows 11): there before, and gone with it.
        self.assertEqual(any(state[3] == "shadow" for state in found["states"]), found["corner"] == "True", found)
        self.assertFalse([state for state in after if state[3] == "shadow" and state[0] > hidden + 100], found)
        self.assertEqual(found["code"], "-4", found)
        self.assertNotIn("finish", found)

    def test_it_comes_back_with_what_it_knows_of_a_run_that_did_not_finish(self):
        found = self.run_it("failed")
        self.hidden_from(found)
        self.assertEqual(found["finish"].split(" ")[1], "shown", found)
        back = next(at for at, mine, _, _ in reversed(found["states"]) if mine == "shown")
        self.assertGreaterEqual(back, int(found["ended"]) - 50, found)
        self.assertEqual(found["code"], "9", found)

    def test_it_comes_back_where_that_window_went_and_the_run_goes_on(self):
        found = self.run_it("gone")
        hidden = self.hidden_from(found)
        back = [at for at, mine, _, _ in found["states"] if mine == "shown" and at > hidden]
        self.assertTrue(back, found)
        self.assertGreater(back[0] - int(found["gone"]), 1000, found)
        self.assertLess(back[0], int(found["ended"]), found)

    def test_it_stays_where_no_window_or_only_a_strangers_stands_in_for_it(self):
        for mode in ("none", "stranger"):
            with self.subTest(mode):
                found = self.run_it(mode)
                self.assertFalse([at for at, mine, _, _ in found["states"] if mine == "hidden" and at < int(found["ended"])], found)


if __name__ == "__main__":
    unittest.main()
