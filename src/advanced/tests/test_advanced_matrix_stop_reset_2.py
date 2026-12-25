"""The fifth check of v0.6.26 - every combination of the advanced forced stop, the reset message and the stop's own
continuation after the reset - share 2 of 4: the 5-hour stop, Codex's queue, and the app closed or a message written
long ago while held.

test_advanced_matrix_stop_reset holds the matrix (its cases, World, Expectation, MatrixCase and its checks) and share 1;
this file only sweeps its share of the cases through the same MatrixCase, so a case asserts here exactly what it
asserted there (seat cifast, CI-SPEED-PLAN #17: the one file took 2,794 s in rust.yml's proxy part).
test_advanced_matrix_stop_reset_4's ShareTests hold that the four shares sweep every case exactly once.

    CODEX_AR_EDITION=advanced PYTHONPATH="src;src/advanced/src;src/advanced/tests;tests" python -B -m unittest test_advanced_matrix_stop_reset_2
"""
from __future__ import annotations

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import test_advanced_matrix_stop_reset as matrix  # noqa: E402


class FiveHourStop(matrix.MatrixCase):
    def test_five_first(self):
        self.sweep(matrix.base_cases("five", "five_first"))

    def test_weekly_first(self):
        self.sweep(matrix.base_cases("five", "weekly_first"))

    def test_same(self):
        self.sweep(matrix.base_cases("five", "same"))

    def test_sleep(self):
        self.sweep(matrix.base_cases("five", "sleep"))


class CodexQueue(matrix.MatrixCase):
    def test_the_persons_item_and_an_older_versions_item(self):
        self.sweep(matrix.variant_cases(("queue_person", "queue_core")))


class TimeWhileHeld(matrix.MatrixCase):
    def test_the_app_closed_and_old_messages(self):
        self.sweep(matrix.variant_cases(("app_closed_two_days", "written_six_days_ago")))


if __name__ == "__main__":
    unittest.main()
