"""Two runs of the advanced surfaces' diff never meet in %TEMP% (Integration 14, item n).

advsurface.py's scenario - the tag's own script - makes `tempfile.gettempdir() / "car-surface-fleet-s73a"`, one name in
every worktree: two whole runs at once (portfixa's, beside another seat's) met there, and the reference's mkdir failed
on the folder the other run held. The script is not edited; instead advref.run(..., private_temp=True) gives the
reference's process (and the Rust lane's, which advsurface runs through the same call) a TEMP and TMP that are that
run's own scratch folder, and advsurface asks for it.

Held by the reference itself: a probe that only prints `tempfile.gettempdir()`, run twice, sees two different folders,
each inside its run's tree and neither the machine's TEMP; and advsurface.run hands `private_temp=True` on both lanes.
"""
from __future__ import annotations

import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "tests")]

from rustdiff import advref, advsurface  # noqa: E402

PROBE = "import tempfile, os; print(tempfile.gettempdir()); print(os.environ.get('TMP'))"


class PrivateTempTests(unittest.TestCase):
    def _where(self, **keywords) -> list:
        done = advref.run(PROBE, **keywords)
        self.assertEqual(done.returncode, 0, done.stderr.decode("utf-8", "replace")[-2000:])
        return done.stdout.decode("utf-8", "replace").split()

    def test_two_runs_see_two_temp_folders_of_their_own(self):
        first, first_tmp = self._where(private_temp=True)
        second, second_tmp = self._where(private_temp=True)
        self.assertNotEqual(os.path.normcase(first), os.path.normcase(second))
        machine = os.path.normcase(os.path.realpath(tempfile.gettempdir()))
        for folder, tmp in ((first, first_tmp), (second, second_tmp)):
            with self.subTest(folder=folder):
                self.assertEqual(os.path.normcase(folder), os.path.normcase(tmp))
                self.assertTrue(Path(folder).name.startswith("advref-run-"), folder)
                self.assertNotEqual(os.path.normcase(os.path.realpath(folder)), machine)
        # the run's tree is gone with the run
        self.assertFalse(Path(first).exists())

    def test_without_it_the_run_keeps_the_temp_it_was_given(self):
        folder, _ = self._where()
        self.assertFalse(Path(folder).name.startswith("advref-run-"), folder)

    def test_the_surfaces_diff_asks_for_it_on_both_lanes(self):
        calls = []

        def recorded(script, *arguments, **keywords):
            calls.append(keywords)
            return mock.Mock(stdout=b"", stderr=b"", returncode=0)

        with mock.patch.object(advref, "run", recorded), \
                mock.patch.object(advsurface, "advserve", lambda: Path("advserve.exe")):
            advsurface.run(False)
            advsurface.run(True)
        self.assertEqual([each.get("private_temp") for each in calls], [True, True])


if __name__ == "__main__":
    unittest.main()
