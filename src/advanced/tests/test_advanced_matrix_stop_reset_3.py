"""The fifth check of v0.6.26 - every combination of the advanced forced stop, the reset message and the stop's own
continuation after the reset - share 3 of 4: the weekly stop, and pause, observe-only and quiet hours while held.

test_advanced_matrix_stop_reset holds the matrix (its cases, World, Expectation, MatrixCase and its checks) and share 1;
this file only sweeps its share of the cases through the same MatrixCase, so a case asserts here exactly what it
asserted there (seat cifast, CI-SPEED-PLAN #17: the one file took 2,794 s in rust.yml's proxy part).
test_advanced_matrix_stop_reset_4's ShareTests hold that the four shares sweep every case exactly once.

    CODEX_AR_EDITION=advanced PYTHONPATH="src;src/advanced/src;src/advanced/tests;tests" python -B -m unittest test_advanced_matrix_stop_reset_3
"""
from __future__ import annotations

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import test_advanced_matrix_stop_reset as matrix  # noqa: E402


class WeeklyStop(matrix.MatrixCase):
    def test_five_first(self):
        self.sweep(matrix.base_cases("weekly", "five_first"))

    def test_weekly_first(self):
        self.sweep(matrix.base_cases("weekly", "weekly_first"))

    def test_same(self):
        self.sweep(matrix.base_cases("weekly", "same"))

    def test_sleep(self):
        self.sweep(matrix.base_cases("weekly", "sleep"))


class TimeWhileHeld(matrix.MatrixCase):
    def test_pause_observe_and_quiet_hours(self):
        self.sweep(matrix.variant_cases(("pause", "observe_only", "quiet_hours")))


if __name__ == "__main__":
    unittest.main()
