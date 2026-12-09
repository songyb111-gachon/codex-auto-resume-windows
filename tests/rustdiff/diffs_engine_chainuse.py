"""Seat chainuse (v0.6.27 beta.2; issue #73, the maintainer's decision of 2026-12-05 "표준판도 바꾸자", both editions; STANDARDS
A21 amended): a usage limit that ends a turn after it made progress spends no continuation of its chain.

The reporter's run, on both sides (v0.6.26 on the bundled 3.14.10 behind refguard, car-engine through car-harness): one
conversation whose every continuation works until the next usage limit, twelve times, with no cooldown and no daily cap
of the scenario's own so only the budgets can stop it. v0.6.26 stops it at the default cap of 6 (`retry_budget_exhausted`
/ `chain_cap`, six sends); car-engine sends the first continuation and one after each of the twelve limits, the
thirteenth waiting in Codex's queue, every record at one link - the named intended difference `NU73-chain-usage-progress`. Beside it, EQUAL on both sides: the same chain with turns that make no progress
(it stops at the no-progress budget), a transient chain with progress (it stops at a cap of 3), and a chain whose
transient continuations spent its cap of 3 before a usage limit after progress (born stopped at the cap).
"""
from __future__ import annotations

import time
import unittest

from rustdiff import diffs_engine, intended
from rustdiff.diffs_engine import T1, Scenario, ready_after_reset

RECORD: list[str] = []
UNPACED = {"thread_cooldown_seconds": 0, "max_submissions_per_thread_per_day": 1000}


def hop(s: Scenario, *, usage: bool, progress: bool) -> Scenario:
    """The continuation sent (it waits in the queue), Codex runs it, and the turn fails; then the next is sent. A usage
    limit's next waits for its reset ten minutes on; a transient failure's for its ladder (5 s to 120 s), looked at every
    15 s - each well inside the 180 s a queued continuation is given to be delivered."""
    if usage:
        reset = s.now + 600
        s.helper("dispatch_and_fail", T1, usage=True, progress=progress, reset=reset)
        s.watch().tick().adv(11).tick()
        return s.at(reset + 61).tick(2)
    s.helper("dispatch_and_fail", T1, progress=progress, code="serverOverloaded")
    s.watch().tick().adv(11).tick()
    for _ in range(9):
        s.adv(15).tick()
    return s


def chain(name: str, kinds, *, progress: bool, **policy) -> tuple:
    s = Scenario(name, options=dict(UNPACED, **policy)).enable().backend(after_accept="queue")
    ready_after_reset(s).tick(2)
    for usage in kinds:
        hop(s, usage=usage, progress=progress)
    return s.done()


def scenarios() -> dict:
    return dict([
        chain("nu73_usage_after_progress_twelve", [True] * 12, progress=True),
        chain("nu73_usage_no_progress", [True] * 6, progress=False, max_no_progress=3),
        chain("nu73_transient_after_progress", [False] * 5, progress=True, max_chain_continuations=3,
              max_recovery_attempts=10),
        chain("nu73_at_cap_then_usage_after_progress", [False, False, True, True], progress=True,
              max_chain_continuations=3, max_recovery_attempts=10),
    ])


def summary(trace) -> dict:
    """What a person sees of a chain: how many continuations went, each record's count, and how the last one stands."""
    last = diffs_engine._interruptions(trace[-1])
    columns = [column["name"] for column in
               diffs_engine._SCHEMA["fresh"]["tables"]["interruptions"]["columns"]]
    state, error = columns.index("state"), columns.index("last_error")
    return {"sends": sum(1 for step in trace for call in step["calls"] if call[0] == "send"),
            "chain_continuations": [row[diffs_engine.CHAIN_COLUMN][1] for row in last],
            "last": [last[-1][state][1], last[-1][error][1]] if last else None}


class ChainUsageProgressDiff(unittest.TestCase):
    maxDiff = None

    def test_a_usage_limit_after_progress_spends_no_continuation(self):
        started = time.monotonic()
        made = scenarios()
        expected, actual = diffs_engine.traces(made)
        said = []
        for name in made:
            theirs, ours = expected[name], actual[name]
            self.assertNotIsInstance(theirs, dict, theirs)
            self.assertNotIsInstance(ours, dict, ours)
            verdict = intended.held(self, "%s: the chain" % name, summary(theirs), summary(ours))
            said.append("%s %s v0.6.26 %s, rust %s" % (name, verdict, summary(theirs), summary(ours)))
        # The reporter's shape: v0.6.26 stopped at the cap, car-engine went on.
        theirs = summary(expected["nu73_usage_after_progress_twelve"])
        ours = summary(actual["nu73_usage_after_progress_twelve"])
        self.assertEqual(theirs["last"], ["retry_budget_exhausted", "chain_cap"])
        self.assertEqual(ours["sends"], 13)
        self.assertEqual(ours["last"], ["queued", None])
        self.assertEqual(ours["chain_continuations"], [1] * 13)
        # The equal ones each reach the stop they are there for, on both sides (never a chain that simply ran out).
        for name, last in (("nu73_usage_no_progress", ["no_progress_exhausted", "no_progress_budget"]),
                           ("nu73_transient_after_progress", ["retry_budget_exhausted", "chain_cap"]),
                           ("nu73_at_cap_then_usage_after_progress", ["retry_budget_exhausted", "chain_cap"])):
            for side in (expected, actual):
                self.assertEqual(summary(side[name])["last"], last, name)
                self.assertEqual(summary(side[name])["sends"], 3, name)
        RECORD.append("engine chain usage after progress (#73): %s; %.0f s" % ("; ".join(said),
                                                                                time.monotonic() - started))


if __name__ == "__main__":
    unittest.main()
