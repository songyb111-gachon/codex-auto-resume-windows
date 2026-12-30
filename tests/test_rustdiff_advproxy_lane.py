"""The advanced proxy's lanes never resolve a home outside the run (seat proxy4a2; tests/rustdiff/refguard.py is the
model): ledger.py's `lane_environment` puts every variable a home or an installation root is read from inside the run's
own temp tree, for both lanes, so no default the reference or car-adv falls back to is this PC's Codex home, its
installation, a CODEX_HOME of the user's environment or a real engine; and the asked worlds' `_inside_run` refuses a
default that escaped anyway.

Held by the environment itself, by the reference's own resolution run under it (config.codex_home, Path.home, the
advanced edition's inuse.home, the official engine's folder), and by `_inside_run` on planted paths. Nothing here reads a
real home or starts anything but the reference's Python on a probe that only prints paths.
"""
from __future__ import annotations

import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "tests")]

from rustdiff import refpython  # noqa: E402

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
ADVPROXY = ROOT / "tests" / "rustdiff" / "advproxy"


def _ledger():
    spec = importlib.util.spec_from_file_location("advproxy_ledger_lane", ADVPROXY / "ledger.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def _worlds():
    package = sys.modules.get("rustdiff_advproxy")
    if package is None:
        spec = importlib.util.spec_from_file_location("rustdiff_advproxy", ADVPROXY / "__init__.py",
                                                      submodule_search_locations=[str(ADVPROXY)])
        package = importlib.util.module_from_spec(spec)
        sys.modules["rustdiff_advproxy"] = package
        spec.loader.exec_module(package)
    return importlib.import_module("rustdiff_advproxy.worlds")


def _inside(path, root) -> bool:
    path, root = os.path.normcase(os.path.realpath(path)), os.path.normcase(os.path.realpath(root))
    return path == root or path.startswith(root.rstrip("\\/") + os.sep)


PROBE = r'''
import json, os
from pathlib import Path
from codex_auto_resume import config
from codex_auto_resume_advanced.codex import inuse
found = {"codex_home": str(config.codex_home()), "home": str(Path.home()), "tilde": os.path.expanduser("~"),
         "inuse_home": str(inuse.home(None)), "bin": str(config.codex_bin_dir())}
for name in ("USERPROFILE", "HOME", "CODEX_HOME", "LOCALAPPDATA", "APPDATA", "ProgramFiles", "ProgramData"):
    found["env:" + name] = os.environ.get(name)
print(json.dumps(found))
'''


class PatchedTests(unittest.TestCase):
    def test_a_forwarder_is_not_a_patch_even_when_renamed(self):
        from types import ModuleType
        from unittest.mock import Mock

        module = ModuleType("example")
        worlds = _worlds()

        def forward():
            raise AssertionError("must not run")

        module.run = forward
        forward.__advproxy_reference__ = lambda: None
        self.assertIsNone(worlds._patched(module, "run"))
        module.run = Mock()
        self.assertIs(worlds._patched(module, "run"), module.run)
        module.run.assert_not_called()


class LaneEnvironmentTests(unittest.TestCase):
    def setUp(self):
        self.ledger = _ledger()
        self.root = Path(tempfile.mkdtemp(prefix="car-advproxy-lane-"))
        self.addCleanup(__import__("shutil").rmtree, self.root, True)
        self.profile = self.root / "profile"
        # a user's own environment: every home elsewhere, a CODEX_HOME of its own
        elsewhere = str(ROOT)
        self.base = dict(os.environ, CODEX_HOME=elsewhere, USERPROFILE=elsewhere, HOME=elsewhere,
                         LOCALAPPDATA=elsewhere, APPDATA=elsewhere, HOMEDRIVE="C:", HOMEPATH="\\Users\\ExampleUser")

    def test_every_home_and_root_lies_inside_the_run(self):
        """Fails with the guard reverted: the lanes started with the user's own homes."""
        environment = self.ledger.lane_environment(self.base, self.profile)
        for name in self.ledger.LANE_HOMES:
            self.assertTrue(_inside(environment[name], self.root), (name, environment[name]))
        for name in ("USERPROFILE", "HOME", "CODEX_HOME", "LOCALAPPDATA", "APPDATA"):
            self.assertIn(name, self.ledger.LANE_HOMES)
        self.assertNotIn("HOMEDRIVE", environment)
        self.assertNotIn("HOMEPATH", environment)
        self.assertFalse(Path(environment["CODEX_HOME"]).exists(), "a default Codex home is a folder that is not there")

    def test_a_scratch_codex_home_the_caller_gave_is_kept(self):
        """A caller may set CODEX_HOME at a scratch folder that is not there; the guard
        keeps it (not `<profile>\\.codex`, which car-adv's guards refuse as %USERPROFILE%\\.codex) - and still replaces
        one that is there, one outside the temp tree, and one inside the caller's own .codex."""
        missing = self.root / "no-codex"
        kept = self.ledger.lane_environment(dict(self.base, CODEX_HOME=str(missing)), self.profile)
        self.assertEqual(Path(kept["CODEX_HOME"]), missing.resolve())
        self.assertFalse(Path(kept["CODEX_HOME"]).exists())
        there = self.root / "there"
        there.mkdir()
        own = self.root / "own"
        for given, base in ((str(there), self.base), (str(ROOT / "no-codex-here"), self.base),
                            (str(own / ".codex" / "inner"), dict(self.base, USERPROFILE=str(own)))):
            with self.subTest(given=given):
                replaced = self.ledger.lane_environment(dict(base, CODEX_HOME=given), self.profile)
                # the lane's own default (Integration 15 part 2): a scratch folder beside the profile, never in it
                self.assertEqual(Path(replaced["CODEX_HOME"]),
                                 self.profile.resolve().parent / (self.profile.name + "-codex-home"))

    def test_the_reference_resolves_every_default_inside_the_run(self):
        """The reference's own resolution under the lane's environment: its Codex home, the profile, the advanced
        edition's told-or-default home and the official engine's folder all inside the run."""
        environment = self.ledger.lane_environment(self.base, self.profile)
        environment.pop("CODEX_AR_CORE", None)
        script = self.root / "probe.py"
        script.write_text(PROBE, encoding="utf-8")
        done = subprocess.run(refpython.script_command(script, paths=[ROOT / "src", ROOT / "src" / "advanced" / "src"]),
                              cwd=str(ROOT), env=environment, capture_output=True, creationflags=NO_WINDOW, timeout=300)
        self.assertEqual(done.returncode, 0, done.stderr.decode("utf-8", "replace")[-2000:])
        found = json.loads(done.stdout.decode("utf-8").strip().splitlines()[-1])
        for key, value in found.items():
            self.assertIsNotNone(value, key)
            self.assertTrue(_inside(value, self.root), (key, value))

    def test_the_ledger_lanes_take_the_guarded_environment(self):
        """The source: `_lane` builds its environment through `lane_environment`, a profile of each lane's own."""
        source = (ADVPROXY / "ledger.py").read_text(encoding="utf-8")
        lane = source[source.index("def _lane("):source.index("def _outcomes(")]
        self.assertIn("lane_environment(", lane)
        self.assertIn("profile-rust", lane)
        self.assertIn("profile-python", lane)


class WhyItFailedTests(unittest.TestCase):
    """A file that is not GREEN says why in the run's own log: until v0.6.29 it named the test alone, and what failed in
    it had to be guessed (test_advanced_fleet on main, 2026-12-23)."""

    def setUp(self):
        spec = importlib.util.spec_from_file_location("advproxy_ledger_why", ADVPROXY / "ledger.py")
        self.ledger = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(self.ledger)

    def test_the_failed_tests_own_blocks_are_what_is_said(self):
        said = ("test_a ... ok\r\ntest_b ... FAIL\r\n\r\n======\r\nFAIL: test_b (m.T.test_b)\r\n------\r\n"
                "Traceback (most recent call last):\r\nAssertionError: 1.25 not less than 1.0 : the tick\r\n\r\n------\r\n"
                "Ran 2 tests in 3.1s\r\n\r\nFAILED (failures=1)\r\n")
        self.assertEqual(self.ledger.failures(said), ["FAIL: test_b (m.T.test_b)", "------",
                                                      "Traceback (most recent call last):",
                                                      "AssertionError: 1.25 not less than 1.0 : the tick", "------"])

    def test_a_worker_that_died_says_its_last_lines_and_a_long_answer_is_cut(self):
        self.assertEqual(self.ledger.failures("\n".join("line %d" % n for n in range(30)))[-1], "line 29")
        self.assertEqual(len(self.ledger.failures("\n".join("line %d" % n for n in range(30)))), 12)
        long = "ERROR: test_c\n" + "\n".join("  row %d" % n for n in range(100))
        self.assertEqual((len(self.ledger.failures(long)), self.ledger.failures(long)[-1]), (61, "(41 more lines)"))


class InsideRunTests(unittest.TestCase):
    def test_a_default_outside_the_run_that_is_there_is_refused(self):
        inside_run = _worlds()._inside_run
        with self.assertRaises(PermissionError):
            inside_run(str(ROOT), "Codex home")
        with tempfile.TemporaryDirectory() as scratch:
            self.assertEqual(inside_run(scratch, "Codex home"), scratch)
        missing = "C:/nonexistent/codex.exe"
        self.assertEqual(inside_run(missing, "engine"), missing, "a path that is not there reaches nothing")
        self.assertIsNone(inside_run(None, "engine"))


if __name__ == "__main__":
    unittest.main()
