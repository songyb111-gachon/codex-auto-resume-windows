r"""The bootstrap asks the Dashboard that started it to start a release's setup program (v0.6.28-beta.2, seat nostart;
plans/v0628-nops, stage 1b; issue #80: PowerShell starting an unsigned program out of TEMP is what security programs stop).

The whole script runs as tests/test_setup_handover.py runs it - a scratch plugin, home and TEMP, a stubbed network, a
windowless stand-in setup program - with this test in the Dashboard's place: it reads the lines as they come, and answers
on the input. Held here, the bootstrap's half (the window's is tests/test_gui_setup_start.py):

* only a Dashboard that says it can, in the one way it says it, is asked; everyone else gets the start there always was;
* asked, the last lines and the exit code are the ones of a start of its own, and the folder goes once the program has ended;
* whatever the window answers, or does not, the folder is never deleted under a program that still runs out of it, and the
  setup program is never started a second time.
"""
from __future__ import annotations

import os
from pathlib import Path
import subprocess
import sys
import time
import unittest

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

import test_setup_handover as handover  # noqa: E402

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
VARIABLE = "CODEX_AUTO_RESUME_DASHBOARD_STARTS_SETUP"
FOLDER_DIGITS = "0123456789abcdef0123456789abcdef"
ASKED = "setup: start "
UNSET = object()

# The stand-in of test_setup_handover, which stays as long as CAR_LINGER says and then notes whether its folder is there.
LINGERS = handover.STAND_IN.replace("            int code;\n", r"""            int linger;
            if (int.TryParse(Environment.GetEnvironmentVariable("CAR_LINGER"), out linger))
            {
                File.Move(Environment.GetEnvironmentVariable("CAR_HANDED"), Environment.GetEnvironmentVariable("CAR_HANDED") + ".on");
                System.Threading.Thread.Sleep(linger);
                text.Append("later=").Append(File.Exists(Path.Combine(folder, "beside.txt"))).Append('\n');
                File.WriteAllText(Environment.GetEnvironmentVariable("CAR_HANDED"), text.ToString());
            }
            int code;
""")


@unittest.skipUnless(handover.POWERSHELL.is_file() and handover.CSC.is_file(), "needs Windows PowerShell and the in-box C# compiler")
class DashboardStartTests(handover.HandoverRunTests):
    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        import tempfile
        with tempfile.TemporaryDirectory() as folder:
            cls.gui = handover.compiled(LINGERS, Path(folder) / "lingers.exe", "winexe").read_bytes()

    def environment(self, token=FOLDER_DIGITS, dashboard=True, **more) -> dict:
        kept = {name: value for name, value in os.environ.items() if not name.upper().startswith("CODEX_AUTO_RESUME_")}
        kept.update(CODEX_AUTO_RESUME_PLUGIN_HOME=str(self.home), CODEX_AUTO_RESUME_OUTSIDE="1", TEMP=str(self.temp),
                    TMP=str(self.temp), CAR_SCRIPT=str(self.plugin / "scripts" / "bootstrap.ps1"),
                    CAR_ARGUMENTS='{"ArchivePath": %s}' % __import__("json").dumps(str(self.archive())),
                    CAR_REQUESTS=str(self.requests), CAR_INSTALLED=str(self.installed), CAR_HANDED=str(self.handed),
                    CAR_LATEST="", CAR_ZIP="", CAR_SUM="", **more)
        if token is not UNSET:
            kept[VARIABLE] = token
        if dashboard:
            kept["CODEX_AUTO_RESUME_UPDATING_DASHBOARD"] = str(os.getpid())
        return kept

    def dashboard(self, answer, **more):
        """The bootstrap run with this test as its Dashboard: `answer(line, process)` once it asks. Its code and lines."""
        process = subprocess.Popen([str(handover.POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                                    "-Command", handover.RUN], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                   stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace",
                                   env=self.environment(**more), creationflags=NO_WINDOW)
        self.addCleanup(process.stdout.close)
        self.addCleanup(lambda: process.stdin.closed or process.stdin.close())
        self.addCleanup(lambda: process.poll() is None and process.kill())
        lines = []
        for line in process.stdout:
            lines.append(line.rstrip("\n"))
            if line.startswith(ASKED):
                answer(line.rstrip("\n")[len(ASKED):], process)
        return process.wait(timeout=120), lines

    def start(self, said: str, **more) -> subprocess.Popen:
        """What the window does with the line: the program started with the switches after it, in its own folder."""
        at = said.index(" -Handover ")
        program = said[:at]
        run = subprocess.Popen([program] + said[at + 1:].split(" "), cwd=str(Path(program).parent), creationflags=NO_WINDOW,
                               env=dict(self.environment(token=UNSET), CAR_HANDED=str(self.handed), **more),
                               stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.addCleanup(lambda: run.poll() is None and run.kill())
        return run

    @staticmethod
    def tell(process, *lines) -> None:
        for line in lines:
            process.stdin.write(line + "\n")
        process.stdin.flush()

    def last(self, lines) -> str:
        return "\n".join(lines[-6:])

    # --------------------------------------------------------------------------------------------- who is asked
    def test_only_a_dashboard_that_says_it_can_is_asked(self):
        """An older Dashboard names itself and no folder; the skill and a person name neither; a word that is no folder's is
        none. Each gets the start there always was."""
        def never(said, process):
            self.fail("asked: " + said)
        for case, more in (("an older Dashboard", dict(token=UNSET)), ("a person", dict(token=UNSET, dashboard=False)),
                           ("no window beside the word", dict(dashboard=False)), ("no digits", dict(token="1")),
                           ("another folder", dict(token="..\\" + FOLDER_DIGITS[3:])), ("upper case", dict(token=FOLDER_DIGITS.upper()))):
            with self.subTest(case):
                self.handed.unlink(missing_ok=True)
                code, lines = self.dashboard(never, **more)
                self.assertEqual(code, 17, self.last(lines))
                self.assertEqual(self.handed_over()["compat"], "RunAsInvoker", "started by the bootstrap, as it was")
                self.assertLeftNothing()

    def test_a_run_with_no_input_to_answer_on_is_not_asked(self):
        done = subprocess.run([str(handover.POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                               "-Command", "$null = [Console]::IsInputRedirected; " + handover.RUN],
                              input="", capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=300,
                              env=self.environment(token=UNSET), creationflags=NO_WINDOW)
        self.assertEqual(done.returncode, 17, done.stdout[-2000:])
        self.assertNotIn(ASKED, done.stdout)

    def test_a_folder_that_is_there_already_is_nobodys(self):
        planted = self.temp / ("codex-auto-resume-" + FOLDER_DIGITS)
        planted.mkdir()
        (planted / "kept.txt").write_text("x", encoding="utf-8")
        code, lines = self.dashboard(lambda said, process: self.fail("asked: " + said))
        self.assertEqual(code, 17, self.last(lines))
        self.assertTrue(self.handed.is_file(), "started by the bootstrap out of a folder of its own")
        self.assertEqual([path.name for path in planted.iterdir()], ["kept.txt"])

    # ------------------------------------------------------------------------------------------- asked and answered
    def test_the_dashboard_starts_it_and_the_run_says_what_it_always_said(self):
        asked = []

        def answer(said, process):
            asked.append(said)
            run = self.start(said, CAR_SETUP_CODE="3")
            self.tell(process, "started %d" % run.pid)
            self.tell(process, "ended %d" % run.wait(timeout=60))

        code, lines = self.dashboard(answer)
        program = self.temp / ("codex-auto-resume-" + FOLDER_DIGITS) / "unpacked" / handover.SETUP.replace("/", "\\")
        # The bootstrap names the program by TEMP's long form; a runner's TEMP is its 8.3 form (RUNNER~1): both resolved.
        words = " -Handover install -Edition standard"
        self.assertEqual(len(asked), 1, asked)
        self.assertTrue(asked[0].endswith(words), asked)
        self.assertEqual(os.path.normcase(os.path.realpath(asked[0][:-len(words)])),
                         os.path.normcase(os.path.realpath(program)))
        self.assertEqual(code, 17, self.last(lines))
        self.assertEqual([line for line in lines if line.startswith("  Handed over")],
                         ["  Handed over to the setup program of v9.9.9, which did not finish: it ended with code 3."])
        self.assertIn("  Handing over to the setup program of v9.9.9. Its own window installs it.", lines)
        self.assertEqual(self.handed_over()["lock"], "free", "the bootstrap holds no install lock while it waits")
        self.assertLeftNothing()

    def test_a_dashboard_that_will_not_leaves_it_to_the_bootstrap(self):
        code, lines = self.dashboard(lambda said, process: self.tell(process, "no"))
        self.assertEqual(code, 17, self.last(lines))
        self.assertIn("  [ok] Handed over to the setup program of v9.9.9, which ended with code 0.", lines)
        self.assertEqual(self.handed_over()["compat"], "RunAsInvoker")
        self.assertLeftNothing()

    def test_a_start_windows_refused_ends_the_run_with_nothing_installed(self):
        code, lines = self.dashboard(lambda said, process: self.tell(process, "refused"))
        self.assertEqual(code, 1, self.last(lines))
        self.assertFalse(self.handed.exists(), "and the bootstrap does not try it again")
        self.assertTrue(lines[-1].startswith(ASKED), "the window has said why")
        self.assertLeftNothing()

    # ------------------------------------------------------------------------------------- a window that is gone or wrong
    def wait_until_it_runs(self, run) -> None:
        on = Path(str(self.handed) + ".on")
        while not on.is_file():
            self.assertIsNone(run.poll(), "the stand-in ended early")
            time.sleep(0.05)

    def lingering(self, answer_of):
        """The program started for 3 seconds, `answer_of(run)` told, and the window gone at once."""
        runs = []

        def answer(said, process):
            run = self.start(said, CAR_LINGER="3000", CAR_SETUP_CODE="5")
            runs.append(run)
            self.wait_until_it_runs(run)
            self.tell(process, *answer_of(run))
            process.stdin.close()

        code, lines = self.dashboard(answer)
        self.assertEqual(len(runs), 1)
        self.assertIsNotNone(runs[0].poll(), "the bootstrap ended while the setup program still ran")
        self.assertEqual(self.handed_over()["later"], "True", "its folder was there to its end")
        self.assertEqual(code, 17, self.last(lines))
        self.assertIn("which did not finish: it ended with code 5.", self.last(lines))
        self.assertLeftNothing()

    def test_a_window_that_closes_after_the_start_is_not_waited_for_and_the_program_is(self):
        self.lingering(lambda run: ["started %d" % run.pid])

    def test_a_window_that_closes_before_it_says_so_is_found_out(self):
        self.lingering(lambda run: [])

    def test_another_process_s_number_is_not_the_setup_program(self):
        self.lingering(lambda run: ["started %d" % os.getpid()])

    def test_a_window_that_is_gone_before_it_answered_leaves_the_start_to_the_bootstrap(self):
        """Its input ends with no answer: the window closed, or stopped waiting (its clock), and refused nothing. The run
        starts the program itself, as the shell road always did, and the person sees that program's own window."""
        for ended in ("", "a word that is no answer"):
            with self.subTest(said=ended or "nothing"):
                self.handed.unlink(missing_ok=True)

                def answer(said, process, ended=ended):
                    if ended:
                        self.tell(process, ended)
                    process.stdin.close()

                code, lines = self.dashboard(answer)
                self.assertEqual(code, 17, self.last(lines))
                self.assertIn("  [ok] Handed over to the setup program of v9.9.9, which ended with code 0.", lines)
                self.assertEqual(self.handed_over()["compat"], "RunAsInvoker", "started the way the bootstrap starts it")
                self.assertNotIn("  Nothing was installed.", lines)
                self.assertLeftNothing()


for _name in [name for name in dir(handover.HandoverRunTests) if name.startswith("test_")]:
    setattr(DashboardStartTests, _name, None)


if __name__ == "__main__":
    unittest.main()
