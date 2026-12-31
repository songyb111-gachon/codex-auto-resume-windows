"""The launcher's held word and the start failures' texts against the reference.

* HeldWordDiff: `_why_held`'s `word.replace("_", "").isalpha()` - Python's letters (categories L*), not Rust's
  Alphabetic property - through diffs_watcher_launcher's own world: a plug that names no supervisor and answers
  `supervise_held` with the word; equal launcher.log, errors.log and unsupervised.txt (the word named, or nothing).
* McpStartDiff: the tag's gui/McpLauncher.cs (with RuntimeChoice.cs, compiled here) and car-bin's
  codex-auto-resume-mcp.exe on the same scratch installation whose program Windows refuses: a text file named .exe
  (Process.Start's own sentence for 193 and 216), and the same file with execute denied to this account (Windows'
  message for 5). Equal exit code and standard error. The reference runs with its UI culture invariant, so .NET's own
  sentence is its neutral (English) text whatever language packs this PC has (Windows' messages are the thread's
  language on both sides).
* The reference Python's own text for the same refused file (`"%s" % exc` of subprocess.Popen's OSError, the launcher's
  "could not start ...: %s"), held to the code and shape car-watcher's unit test `a_refused_start_says_what_pythons_oserror_says`
  asks of Rust.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import unittest

from rustdiff import core, diffs, diffs_watcher_launcher as base, intended, reference

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "build"))
from older_layout import revision_path
CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
RECORD: list = []

# Regression cases, then the edges: each letter category, the marks and numbers Rust calls Alphabetic, underscores
# alone, the empty word, other scripts, a space, a digit.
WORDS = ["ा", "Ⅷ", "aͅb", "x_ा", "not_armed", "", "_", "__", "a_", "_a", "ǅ", "ʰ", "中文", "한글", "𝒳", "İstanbul",
         "ⅰ", "ⓐ", "ͅ", "ab\u0301", "a b", "a1", "١", "state_busy", "check_failed", "ß", "ﬁ", "\u00aa", "a\u200db",
         "ǆ_ǅ", "ᾈ", "x" * 300]


class HeldWordDiff(diffs.Base):
    lay_out = base.LauncherDiff.lay_out
    files = base.LauncherDiff.files

    def test_the_held_word_is_a_word_as_python_reads_letters(self):
        scenarios = [{"name": "held %r" % word, "script": {"answers": ["defer", "defer"], "held": word}}
                     for word in WORDS]
        work = self.profile("held").resolve()
        source = work / "watcher_launcher.py"
        shown = subprocess.run(["git", "show", "%s:scripts/watcher_launcher.py" % reference.TAG], capture_output=True,
                               cwd=str(ROOT), creationflags=NO_WINDOW)
        self.assertEqual(shown.returncode, 0, shown.stderr)
        source.write_bytes(shown.stdout)
        py = [self.lay_out(work / ("py-%d" % n), each) for n, each in enumerate(scenarios)]
        rs = [self.lay_out(work / ("rs-%d" % n), each) for n, each in enumerate(scenarios)]
        listing = work / "scenarios.json"
        listing.write_text(json.dumps(py), encoding="utf-8")
        made = reference.run(base.LAUNCHER, str(source), str(listing), profile=self.profile("reference"))
        self.assertEqual(made.returncode, 0, made.stderr[-4000:].decode("utf-8", "replace"))
        expected = json.loads(made.stdout.decode("utf-8"))
        named = 0
        with core.Harness(reference.scratch_environment(self.profile("rust"))) as harness:
            for scenario, laid_py, laid_rs, want in zip(scenarios, py, rs, expected):
                _id, line = harness.call("watcher.launcher", here=laid_rs["here"], argv=laid_rs["argv"],
                                         env=laid_rs["env"], script=laid_rs["script"])
                reply = json.loads(line.decode("utf-8"))
                self.assertTrue(reply["reply"].get("ok"), line[:600])
                got = reply["reply"]["value"]
                with self.subTest(scenario["name"]):
                    self.assertEqual(want["code"], got["code"])
                    self.assertEqual(diffs.encode(want["calls"]), diffs.encode(got["calls"]))
                    py_files = {k: v.replace(str(Path(laid_py["home"]).parent), "<CASE>") if v else v
                                for k, v in self.files(laid_py).items()}
                    rs_files = {k: v.replace(str(Path(laid_rs["home"]).parent), "<CASE>") if v else v
                                for k, v in self.files(laid_rs).items()}
                    # creating the guarded logs folder also lets the first status write succeed.
                    word = scenario["script"]["held"]
                    if word.replace("_", "").isalpha():
                        status = "unsupervised.txt"
                        actual = rs_files.pop(status)
                        if actual is not None:
                            self.assertEqual(actual, "4242 %s\r\n" % word)
                        intended.held(self, scenario["name"], py_files.pop(status), actual)
                    self.assertEqual(py_files, rs_files)
                    named += bool(scenario["script"]["held"]) and "(%s)" % scenario["script"]["held"] in (
                        py_files["launcher.log"] or "")
        # The ASCII words, the letters of other scripts and the long word are named; the marks and numbers are not.
        self.assertGreaterEqual(named, 12)
        RECORD.append("stdfix N2: %d held words, %d named by both as Python's isalpha reads them"
                      % (len(WORDS), named))


# The tag's MCP launcher, its UI culture made invariant first (so Process.Start's own sentence is its neutral text).
WRAPPER = r"""
namespace CodexAutoResume
{
    internal static class StdfixMcpReference
    {
        private static int Main(string[] argv)
        {
            System.Threading.Thread.CurrentThread.CurrentUICulture = System.Globalization.CultureInfo.InvariantCulture;
            return McpLauncher.Main(argv);
        }
    }
}
"""

POPEN = r"""
import subprocess, sys
try:
    subprocess.Popen([sys.argv[1], "run"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                     close_fds=True, creationflags=0x8 | 0x200)
except OSError as exc:
    sys.stdout.write("%d %s" % (exc.winerror, exc))
"""


@unittest.skipUnless(CSC.is_file(), "needs the in-box C# compiler")
class McpStartDiff(diffs.Base):
    def reference_launcher(self, folder: Path) -> Path:
        for name in ("McpLauncher.cs", "RuntimeChoice.cs"):
            shown = subprocess.run(["git", "show", "%s:%s" % (reference.TAG, revision_path(ROOT, reference.TAG, "gui/" + name))], capture_output=True,
                                   cwd=str(ROOT), creationflags=NO_WINDOW)
            self.assertEqual(shown.returncode, 0, shown.stderr)
            (folder / name).write_bytes(shown.stdout)
        (folder / "Wrapper.cs").write_text(WRAPPER, encoding="utf-8")
        exe = folder / "reference-mcp.exe"
        done = subprocess.run([str(CSC), "-nologo", "-target:exe", "-platform:x64", "-main:CodexAutoResume.StdfixMcpReference",
                               "-out:" + str(exe), str(folder / "McpLauncher.cs"), str(folder / "RuntimeChoice.cs"),
                               str(folder / "Wrapper.cs")],
                              capture_output=True, encoding="locale", errors="replace", creationflags=NO_WINDOW)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        return exe

    def installation(self, home: Path, deny: bool) -> list:
        """app\\src, and the program each side starts (the core, and the reference's runtime\\python.exe) a text file."""
        (home / "app" / "src").mkdir(parents=True)
        programs = [home / "app" / "bin" / "codex-auto-resume.exe", home / "runtime" / "python.exe"]
        for program in programs:
            program.parent.mkdir(parents=True, exist_ok=True)
            program.write_bytes(b"not a program\n")
            if deny:
                subprocess.run(["icacls", str(program), "/deny", "*S-1-3-4:(X)", "/deny", "%s:(X)" % os.environ["USERNAME"]],
                               capture_output=True, check=True, creationflags=NO_WINDOW)
                self.addCleanup(subprocess.run, ["icacls", str(program), "/reset"], capture_output=True,
                                creationflags=NO_WINDOW)
        return programs

    def started(self, exe: Path, home: Path, profile: Path) -> tuple:
        environment = reference.scratch_environment(profile)
        environment["CODEX_AUTO_RESUME_PLUGIN_HOME"] = str(home)
        environment.pop("CODEX_AUTO_RESUME_HOME", None)
        done = subprocess.run([str(exe)], capture_output=True, env=environment, cwd=str(profile), stdin=subprocess.DEVNULL,
                              creationflags=NO_WINDOW, timeout=120)
        return done.returncode, done.stdout, done.stderr

    def test_a_refused_start_says_what_the_launcher_said(self):
        rust = core.target_dir() / "release" / "codex-auto-resume-mcp.exe"
        self.assertTrue(rust.is_file(), "not built: %s (run.py --build)" % rust)
        built = self.profile("built")
        exe = self.reference_launcher(built)
        for case, deny in (("a text file named .exe", False), ("execute denied", True)):
            with self.subTest(case):
                home = self.profile(case.replace(" ", "-")) / "home"
                self.installation(home, deny)
                want = self.started(exe, home, self.profile(case.replace(" ", "-") + "-py"))
                got = self.started(rust, home, self.profile(case.replace(" ", "-") + "-rs"))
                self.assertEqual(want[0], 1, want)
                self.assertTrue(want[2].startswith(b"Could not start the Codex Auto Resume MCP server: "), want)
                self.assertEqual(want, got)
        RECORD.append("stdfix N3: the MCP launcher's refused start printed as McpLauncher.cs's error.Message (2 cases)")

    def test_pythons_oserror_for_the_same_refused_file(self):
        fake = self.profile("fake") / "fake.exe"
        fake.write_bytes(b"not a program\n")
        made = reference.run(POPEN, str(fake), profile=self.profile("popen"))
        self.assertEqual(made.returncode, 0, made.stderr[-2000:])
        code, text = made.stdout.decode("utf-8").split(" ", 1)
        # car-watcher's unit test asks Rust for exactly this code and shape for the same bytes.
        self.assertEqual(code, "216")
        self.assertTrue(text.startswith("[WinError 216] "), text)
        self.assertFalse(text.endswith("."), text)


# A launcher Codex ended while the core it started still runs. The tag's Process.Start handed the core every inheritable
# handle of the launcher, Codex's pipe among them, so Codex read the end of the launcher's output only when the core ended
# too; car-bin's relay does the same again since beta.6,
# so the two
# answers are EQUAL.
CORE_SECONDS = 8
SLEEPER = r"""
internal static class CarRelaySleeper
{
    private static void Main() { System.Threading.Thread.Sleep(%d); }
}
""" % (CORE_SECONDS * 1000)


@unittest.skipUnless(CSC.is_file(), "needs the in-box C# compiler")
class McpRelayEndDiff(unittest.TestCase):
    """Two launchers and one installation only: no harness is built for it (its scratch is its own)."""

    def setUp(self):
        import tempfile
        self.scratch = Path(tempfile.mkdtemp(prefix="relay-end-"))
        self.addCleanup(self.removed)

    def removed(self):
        """The scratch folder removed once the cores the launchers left behind have ended (they hold their program)."""
        import shutil
        import time
        until = time.monotonic() + CORE_SECONDS + 20
        while True:
            try:
                shutil.rmtree(self.scratch)
                return
            except OSError:
                if time.monotonic() > until:
                    raise
                time.sleep(0.5)

    def profile(self, name: str) -> Path:
        folder = self.scratch / name
        folder.mkdir()
        return folder

    def sleeper(self, folder: Path) -> bytes:
        """A program that runs CORE_SECONDS whatever it is handed, and writes nothing."""
        (folder / "Sleeper.cs").write_text(SLEEPER, encoding="utf-8")
        exe = folder / "sleeper.exe"
        done = subprocess.run([str(CSC), "-nologo", "-target:exe", "-platform:x64", "-out:" + str(exe),
                               str(folder / "Sleeper.cs")],
                              capture_output=True, encoding="locale", errors="replace", creationflags=NO_WINDOW)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        return exe.read_bytes()

    def ended(self, exe: Path, home: Path, profile: Path) -> str:
        """Codex's side: the launcher started with its pipes, ended once its core runs, then its output read to the end."""
        import time
        environment = reference.scratch_environment(profile)
        environment["CODEX_AUTO_RESUME_PLUGIN_HOME"] = str(home)
        environment.pop("CODEX_AUTO_RESUME_HOME", None)
        launcher = subprocess.Popen([str(exe)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                    env=environment, cwd=str(profile), creationflags=NO_WINDOW)
        time.sleep(2)
        self.assertIsNone(launcher.poll(), "the launcher ended on its own")
        launcher.kill()
        launcher.wait(timeout=60)
        killed = time.monotonic()
        launcher.stdout.read()
        waited = time.monotonic() - killed
        launcher.stdin.close()
        launcher.stdout.close()
        return "at once" if waited < CORE_SECONDS / 2 else "when the core ended"

    def test_codex_reads_the_end_when_the_launcher_ends_first(self):
        rust = core.target_dir() / "release" / "codex-auto-resume-mcp.exe"
        self.assertTrue(rust.is_file(), "not built: %s (run.py --build)" % rust)
        built = self.profile("built")
        exe = McpStartDiff.reference_launcher(self, built)
        sleeper = self.sleeper(built)
        home = self.profile("installation") / "home"
        for program in McpStartDiff.installation(self, home, False):
            program.write_bytes(sleeper)
        want = self.ended(exe, home, self.profile("reference"))
        got = self.ended(rust, home, self.profile("rust"))
        intended.held(self, "a launcher ended while its core runs", want, got)
        RECORD.append("W5: Codex reads the end of a launcher it ended (reference: %s; rust: %s)" % (want, got))


if __name__ == "__main__":
    unittest.main()
