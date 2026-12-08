"""Seat GF2 (v0.6.27 beta; DECISIONS.md "GFR-1's rule goes core-wide (maintainer, 2026-12-02 ~04:10)"; REVIEW-gf GFR-1): a withdrawn
continuation whose item is back in Codex's queue ends unknown, never released, never sent again.

v0.6.26's settle (reconcile.py:262-270) deletes a returned item again and keeps the delivery window counted from the
FIRST delete, so the row is released - and the ordinary continuation sent a second time - seconds after that second
delete. car-engine ends the row `submission_unknown` / `withdraw_unconfirmed` at the pass that finds the item back.

Two scenarios on both sides (v0.6.26 on the bundled 3.14.10 behind refguard, car-engine through car-harness), each the
corpus's T24/T25 flow where Codex says the first delete succeeded but the item stays (codexsim's `delete_result=True`,
then real deletes): a Pause, and Observe only. The traces must be equal step for step up to the pass that finds the item back; what follows is the named
intended difference `GFR1-returned-item-unknown`: the reference's row released and sent twice beside Rust's unknown and
one send.
"""
from __future__ import annotations

import json
import time
import unittest

from rustdiff import diffs_engine, intended
from rustdiff.diffs_engine import Scenario, ready_after_reset

RECORD: list[str] = []


def scenarios() -> dict:
    found = {}
    s = Scenario("gfr1_pause_item_back").enable().backend(after_accept="queue", delete_result=True)
    ready_after_reset(s).tick().pause().watch().backend(delete_result=None).adv(1).watch().adv(180).watch().adv(1)
    s.watch()
    s.enable().adv(61).tick().adv(1).watch().adv(901).tick().adv(1).watch()
    found.update([s.done()])
    s = Scenario("gfr1_observe_only_item_back").enable().backend(after_accept="queue", delete_result=True)
    ready_after_reset(s).tick().store("set_observe_only", True).watch().backend(delete_result=None).adv(1).watch()
    s.adv(180).watch().adv(1).watch().store("set_observe_only", False).adv(61).tick().adv(1).watch()
    s.adv(901).tick().adv(1).watch()
    found.update([s.done()])
    return found


def rows(step) -> list:
    return [[cell[1] for cell in row] for row in (step["state"]["tables"] or {}).get("interruptions", [])]


def sends(trace) -> int:
    return sum(1 for step in trace for call in step["calls"] if call[0] == "send")


class ReturnedItemDiff(unittest.TestCase):
    maxDiff = None

    def test_a_withdrawn_item_that_comes_back_ends_unknown_never_sent_again(self):
        started = time.monotonic()
        made = scenarios()
        expected, actual = diffs_engine.traces(made)
        summary = {}
        for name in made:
            theirs, ours = expected[name], actual[name]
            self.assertNotIsInstance(theirs, dict, theirs)
            self.assertNotIsInstance(ours, dict, ours)
            difference = diffs_engine.first_difference(theirs, ours)
            self.assertIsNotNone(difference, "%s: Rust settled the returned item as v0.6.26 did" % name)
            at = int(difference[0][1:difference[0].index("]")])
            # Equal step for step to the pass that finds the item back; there both delete it again ...
            deletes = [[call[0] for call in trace[at]["calls"]].count("delete_queue") for trace in (theirs, ours)]
            self.assertEqual(deletes[0], deletes[1], (name, at))
            self.assertGreater(deletes[1], 0, (name, at, ours[at]["calls"]))
            # ... and the reference keeps the row withdrawn, car-engine ends it unknown.
            text = json.dumps(rows(ours[at]))
            self.assertIn('"submission_unknown"', text, (name, at))
            self.assertIn('"withdraw_unconfirmed"', text, (name, at))

            def end(trace):
                return {"returned_at_step": at,
                        "sends": sends(trace),
                        "released": "release_withdrawn" in json.dumps(trace[-1]["state"]["tables"].get("events", []))}
            summary[name] = (end(theirs), end(ours))
            intended.held(self, "%s: the returned item, then" % name, end(theirs), end(ours))
        RECORD.append("engine returned items (GFR-1): %s; %.0f s" % (
            "; ".join("%s v0.6.26 %d sends released %s, rust %d sends released %s" % (
                name, ref["sends"], ref["released"], rust["sends"], rust["released"])
                for name, (ref, rust) in summary.items()), time.monotonic() - started))


if __name__ == "__main__":
    unittest.main()
