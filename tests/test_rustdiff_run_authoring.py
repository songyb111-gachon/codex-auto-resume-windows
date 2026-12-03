"""tests/rustdiff/run.py refuses intended.py's authoring aid unless it is asked for (seat guardfix, REVIEW-gate2 NOTE 4).

With CAR_INTENDED_COLLECT set, intended.py (seat fixa) writes a difference that no intended entry names to the file the
variable names and lets its case pass - an authoring aid for new entries, said only in a comment to be "never set on
CI". So run.py, the diffs' one entry point (CI's rustdiff job and every rediff command), refuses to run with it set
(exit 2, before anything is imported or built) unless --authoring is given, refuses it on CI whatever is given, and ends
an authoring run that collected a difference with 1, never 0.

    PYTHONPATH="src;tests" python -m unittest test_rustdiff_run_authoring
"""
from __future__ import annotations

import contextlib
import importlib.util
import io
import os
from pathlib import Path
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]


def _run_module():
    spec = importlib.util.spec_from_file_location("rustdiff_run_authoring", ROOT / "tests" / "rustdiff" / "run.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


run = _run_module()
QUIET = {"CAR_INTENDED_COLLECT": "", "GITHUB_ACTIONS": "", "CI": ""}


class AuthoringTests(unittest.TestCase):
    def test_without_the_variable_nothing_is_refused(self):
        self.assertIsNone(run.authoring_refusal(False, {}))
        self.assertIsNone(run.authoring_refusal(False, {"CAR_INTENDED_COLLECT": ""}))

    def test_the_variable_is_refused_without_the_flag_and_on_ci_always(self):
        named = {"CAR_INTENDED_COLLECT": r"C:\scratch\collected.jsonl"}
        self.assertIn("--authoring", run.authoring_refusal(False, named))
        self.assertIsNone(run.authoring_refusal(True, named))
        for ci in ({"GITHUB_ACTIONS": "true"}, {"CI": "true"}):
            with self.subTest(ci=ci):
                self.assertIn("never on CI", run.authoring_refusal(True, dict(named, **ci)))
                self.assertIn("never on CI", run.authoring_refusal(False, dict(named, **ci)))

    def test_main_ends_with_2_before_anything_runs(self):
        """No build, no import of the harness, no diff: the refusal is the first thing main does."""
        said = io.StringIO()
        with tempfile.TemporaryDirectory(prefix="car-run-authoring-") as folder, \
                mock.patch.dict(os.environ, dict(QUIET, CAR_INTENDED_COLLECT=str(Path(folder) / "c.jsonl"))), \
                mock.patch.dict("sys.modules", {"rustdiff.core": None}), contextlib.redirect_stderr(said):
            self.assertEqual(run.main(["--build", "-k", "Nothing"]), 2)
            self.assertEqual(run.main(["--build", "-k", "Nothing"]), 2)
            with mock.patch.dict(os.environ, {"GITHUB_ACTIONS": "true"}):
                self.assertEqual(run.main(["--authoring", "--build"]), 2)
        self.assertIn("CAR_INTENDED_COLLECT", said.getvalue())

    def test_an_authoring_run_that_collected_a_difference_is_not_a_pass(self):
        with tempfile.TemporaryDirectory(prefix="car-run-authoring-") as folder:
            file = Path(folder) / "collected.jsonl"
            environ = {"CAR_INTENDED_COLLECT": str(file)}
            self.assertEqual(run.collected(environ), 0)
            file.write_text('{"case": "one"}\n', encoding="utf-8")
            before = run.collected(environ)
            with contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(run.authored(0, before, environ), 0, "nothing new collected")
                file.write_text('{"case": "one"}\n{"case": "two"}\n', encoding="utf-8")
                self.assertEqual(run.authored(0, before, environ), 1)
                self.assertEqual(run.authored(1, before, environ), 1)
            self.assertEqual(run.authored(0, 0, {}), 0)


if __name__ == "__main__":
    unittest.main()
