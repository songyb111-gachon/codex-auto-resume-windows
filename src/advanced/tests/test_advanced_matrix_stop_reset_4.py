"""The fifth check of v0.6.26 - every combination of the advanced forced stop, the reset message and the stop's own
continuation after the reset - share 4 of 4: both windows stopped, the person changing the message while held, and
Continue after the reset off; and the shares' own check.

test_advanced_matrix_stop_reset holds the matrix (its cases, World, Expectation, MatrixCase and its checks) and share 1;
this file only sweeps its share of the cases through the same MatrixCase, so a case asserts here exactly what it
asserted there (seat cifast, CI-SPEED-PLAN #17: the one file took 2,794 s in rust.yml's proxy part).
ShareTests below hold that the four shares sweep every case exactly once.

    CODEX_AR_EDITION=advanced PYTHONPATH="src;src/advanced/src;src/advanced/tests;tests" python -B -m unittest test_advanced_matrix_stop_reset_4
"""
from __future__ import annotations

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import test_advanced_matrix_stop_reset as matrix  # noqa: E402

SHARES = ("test_advanced_matrix_stop_reset", "test_advanced_matrix_stop_reset_2", "test_advanced_matrix_stop_reset_3",
          "test_advanced_matrix_stop_reset_4")
# Every test the one file had at v0.6.26, as Class.test: each is in exactly one share now.
TAGGED = {"%s.%s" % (name, test) for name in ("NoStop", "FiveHourStop", "WeeklyStop", "BothStop")
          for test in ("test_five_first", "test_weekly_first", "test_same", "test_sleep")} | {
    "AroundTheReset.test_restarts_and_a_start_not_received",
    "TimeWhileHeld.test_the_app_closed_and_old_messages", "TimeWhileHeld.test_the_person_changes_the_message",
    "TimeWhileHeld.test_resume_before_the_reset", "TimeWhileHeld.test_pause_observe_and_quiet_hours",
    "TimeWhileHeld.test_continue_after_the_reset_off",
    "CodexQueue.test_the_persons_item_and_an_older_versions_item",
    "Pruned.test_a_message_never_repeats_and_a_weekly_one_is_for_the_next_reset_only"}


class BothStop(matrix.MatrixCase):
    def test_five_first(self):
        self.sweep(matrix.base_cases("both", "five_first"))

    def test_weekly_first(self):
        self.sweep(matrix.base_cases("both", "weekly_first"))

    def test_same(self):
        self.sweep(matrix.base_cases("both", "same"))

    def test_sleep(self):
        self.sweep(matrix.base_cases("both", "sleep"))


class TimeWhileHeld(matrix.MatrixCase):
    def test_the_person_changes_the_message(self):
        self.sweep(matrix.variant_cases(("turned_off", "deleted", "replaced", "held_then_deleted")))

    def test_continue_after_the_reset_off(self):
        self.sweep(matrix.variant_cases(("continue_off",)))


class Recorder:
    """A stand-in for a MatrixCase that keeps the cases a test would sweep, and runs none of them."""

    def __init__(self):
        self.cases = []

    def sweep(self, cases):
        self.cases.extend(cases)


class ShareTests(unittest.TestCase):
    """The four shares are the matrix: every test it had once, every case once, none left out and none added."""

    @classmethod
    def setUpClass(cls):
        import importlib
        cls.tests, cls.swept = {}, []
        for share in SHARES:
            module = importlib.import_module(share)
            for name, value in sorted(vars(module).items()):
                if not (isinstance(value, type) and issubclass(value, unittest.TestCase)
                        and value.__module__ == module.__name__):
                    continue
                for test in sorted(item for item in vars(value) if item.startswith("test_")):
                    cls.tests.setdefault("%s.%s" % (name, test), []).append(share)
                    if issubclass(value, matrix.MatrixCase) and name != "Pruned":
                        recorder = Recorder()
                        getattr(value, test)(recorder)
                        cls.swept += recorder.cases

    def test_every_test_of_the_one_file_is_in_exactly_one_share(self):
        mine = {key for key in self.tests if not key.startswith("ShareTests.")}
        self.assertEqual(mine, TAGGED)
        self.assertEqual({key: shares for key, shares in self.tests.items() if len(shares) != 1}, {})

    def test_the_shares_sweep_every_case_of_the_matrix_exactly_once(self):
        variants = matrix.AROUND + matrix.TIMES + tuple("queue_" + queue for queue in matrix.QUEUES)
        every = [matrix.Case(stop, messages, order, usage) for stop in matrix.STOPS for messages in matrix.MESSAGES
                 for order in matrix.ORDERS for usage in matrix.USAGES]
        every += [matrix.Case(stop, messages, "five_first", "available", variant) for variant in variants
                  for stop in ("five", "weekly", "both") for messages in ("none", "own", "other")]
        self.assertEqual(len(self.swept), len(set(self.swept)), "a case swept twice")
        self.assertEqual(set(self.swept), set(every))
        # What the docstring of the one file counts: 403 cases run, 61 pruned.
        self.assertEqual(sum(matrix.pruned(case) is None for case in self.swept), 403)
        self.assertEqual(sum(matrix.pruned(case) is not None for case in self.swept), 61)


if __name__ == "__main__":
    unittest.main()
