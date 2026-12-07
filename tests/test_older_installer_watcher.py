r"""The Rust watcher around an older version's installer (scripts/bootstrap.ps1), as a review of the beta.2 line's installer
found it on 2026-12-08.

* Stop-WatcherBeforeOlder reads only the core's 1 ("none can run": its mutex was free) as not running. The core answers 2
  when it cannot tell (O2, an intended difference from v0.6.26), and a core that fails gives some other code: both are
  asked to stop and watched until the core answers 1, so the older installer never runs beside a Rust watcher the
  bootstrap could not see.
* After a pick that converted the state for an older version (state schema 3 or 4), the watcher that ran when the pick
  began runs again. The conversion had it stopped already, so Stop-WatcherBeforeOlder found none and the start after
  the older installer was skipped: recovery stayed off until the next sign-in.

Both run the bootstrap's own text against a stand-in core compiled into a scratch home: no real installation, no registry,
no running watcher. Each class fails when its fix is reverse-applied.
"""
from __future__ import annotations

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

import test_installer_v0623_audit as audit  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
BOOTSTRAP = ROOT / "scripts" / "bootstrap.ps1"
BOOTSTRAP_PS1 = BOOTSTRAP.read_text(encoding="utf-8")
CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)

# The stand-in core: every call is written to calls.txt beside it; `watcher-running` answers the first code left in
# answers.txt (and takes it off), or 1 when none is left; anything else answers 0.
STAND_IN = r"""
using System;
using System.IO;
class Core {
    static int Main(string[] args) {
        string folder = AppDomain.CurrentDomain.BaseDirectory;
        File.AppendAllText(Path.Combine(folder, "calls.txt"), string.Join(" ", args) + "\n");
        if (args.Length > 0 && args[0] == "watcher-running") {
            string file = Path.Combine(folder, "answers.txt");
            string[] lines = File.Exists(file) ? File.ReadAllLines(file) : new string[0];
            if (lines.Length == 0) return 1;
            string[] rest = new string[lines.Length - 1];
            Array.Copy(lines, 1, rest, 0, rest.Length);
            File.WriteAllLines(file, rest);
            return int.Parse(lines[0].Trim());
        }
        return 0;
    }
}
"""


@unittest.skipUnless(audit.WINDOWS and audit.POWERSHELL.is_file() and CSC.is_file(),
                     "the bootstrap is PowerShell on Windows; the stand-in core needs the .NET Framework compiler")
class StopBeforeOlderReadsOnlyOneAsStopped(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.built = Path(tempfile.mkdtemp(prefix="car-olderstop-"))
        source = cls.built / "core.cs"
        source.write_text(STAND_IN, encoding="utf-8")
        cls.core = cls.built / "codex-auto-resume.exe"
        subprocess.run([str(CSC), "/nologo", "/target:exe", "/out:" + str(cls.core), str(source)],
                       check=True, capture_output=True, timeout=300, creationflags=NO_WINDOW)

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.built, ignore_errors=True)

    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="car-olderstop-home-"))
        self.addCleanup(shutil.rmtree, self.root, True)
        self.home = self.root / "home"
        self.bin = self.home / "app" / "bin"
        self.bin.mkdir(parents=True)
        shutil.copy2(self.core, self.bin / "codex-auto-resume.exe")
        # A Python version's archive, unpacked: no Rust core in its payload.
        self.unpacked = self.root / "unpacked"
        (self.unpacked / "payload" / "app").mkdir(parents=True)

    def stop(self, answers):
        (self.bin / "answers.txt").write_text("".join("%d\n" % code for code in answers), encoding="ascii")
        body = ("$result = Stop-WatcherBeforeOlder -Home_ '%s' -Unpacked '%s'\n"
                "Write-Output (ConvertTo-Json @{ result = $result } -Compress)\n"
                % (str(self.home).replace("'", "''"), str(self.unpacked).replace("'", "''")))
        code, output = audit.run_ps(body, script=BOOTSTRAP, timeout=180)
        self.assertEqual(code, 0, output)
        calls = (self.bin / "calls.txt").read_text(encoding="utf-8").split()
        return audit.last_json(output)["result"], calls

    def test_one_is_not_running_and_nothing_is_asked_to_stop(self):
        result, calls = self.stop([1])
        self.assertEqual(result, "not-running")
        self.assertNotIn("stop", calls)

    def test_a_core_that_cannot_tell_is_asked_to_stop_and_watched_until_it_answers_one(self):
        # Before the fix the first 2 read as "not running": the older installer ran beside a watcher nobody stopped.
        result, calls = self.stop([2, 2, 1])
        self.assertEqual(result, "stopped")
        self.assertEqual(calls.count("stop"), 1)
        self.assertEqual(calls.count("watcher-running"), 3)

    def test_a_running_watcher_is_stopped_only_once_the_core_answers_one(self):
        # Before the fix a 2 while it stopped read as stopped, with the watcher perhaps still running.
        result, calls = self.stop([0, 2, 0, 1])
        self.assertEqual(result, "stopped")
        self.assertEqual(calls.count("watcher-running"), 4)


@unittest.skipUnless(audit.WINDOWS and audit.POWERSHELL.is_file(), "the bootstrap is PowerShell on Windows")
class StartAgainAfterAConversionForOlder(unittest.TestCase):
    """The region after the older installer, run on its own (as test_installer_v0623_audit's N2 runs the one before it)."""

    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="car-olderstart-"))
        self.addCleanup(shutil.rmtree, self.root, True)

    def run_region(self, older, converted, was_stopped, restored="$null"):
        start = BOOTSTRAP_PS1.index("    # The Rust watcher stopped for the older installer runs again")
        region = BOOTSTRAP_PS1[start:BOOTSTRAP_PS1.index("    exit $code", start) + len("    exit $code")]
        script = (
            "Set-StrictMode -Version 2.0\n$ErrorActionPreference = 'Stop'\n"
            "function Ok { param([string]$m) Write-Host ('ok: ' + $m) }\n"
            "function Warn { param([string]$m) Write-Host ('warn: ' + $m) }\n"
            "function Start-WatcherAfterOlder { param($Home_, [switch]$NoStartup) Write-Host 'STARTED-AGAIN'; return 'started' }\n"
            "$installHome = 'C:/scratch'; $NoStartup = $false; $code = 0\n"
            + ("" if older is None else "$older = '%s'\n" % older)
            + ("" if converted is None else "$converted = '%s'\n" % converted)
            + ("" if was_stopped is None else "$pickWatcherStopped = %s\n" % was_stopped)
            + "$restored = %s\n" % restored
            + region + "\n")
        path = self.root / "region.ps1"
        path.write_text(script, encoding="utf-8-sig")
        done = subprocess.run([str(audit.POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                               "-File", str(path)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                              encoding="utf-8", errors="replace", timeout=120, creationflags=NO_WINDOW)
        self.assertEqual(done.returncode, 0, done.stdout)
        return "STARTED-AGAIN" in done.stdout

    def test_a_watcher_stopped_for_the_older_installer_runs_again(self):
        self.assertTrue(self.run_region("stopped", "nothing", "$false"))

    def test_a_watcher_the_conversion_stopped_runs_again(self):
        # Before the fix: `$older` was 'not-running' and nothing started it.
        self.assertTrue(self.run_region("not-running", "converted 4", "$false"))

    def test_a_watcher_that_was_not_running_when_the_pick_began_stays_off(self):
        self.assertFalse(self.run_region("not-running", "converted 4", "$true"))
        self.assertFalse(self.run_region("not-running", "converted 4", "$null"))

    def test_nothing_runs_again_without_a_conversion_or_a_stop(self):
        self.assertFalse(self.run_region("not-running", "nothing", "$false"))

    def test_a_put_back_that_started_it_already_is_not_started_twice(self):
        self.assertFalse(self.run_region("not-running", "converted 4", "$false", restored="'restored'"))

    def test_a_route_without_a_pick_runs_as_before(self):
        # -ArchivePath with -Force: no `$converted` and no `$pickWatcherStopped` (StrictMode 2.0 must not trip on them).
        self.assertTrue(self.run_region("stopped", None, None))
        self.assertFalse(self.run_region("not-running", None, None))


if __name__ == "__main__":
    unittest.main()
