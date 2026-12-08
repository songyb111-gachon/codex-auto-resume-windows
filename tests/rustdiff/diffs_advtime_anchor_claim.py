"""Seat fix72 (issue #72): window_anchor's start after a recovery claim, on the v0.6.26 final and on car-adv.

With "Start the 5-hour window early" on, the v0.6.26 anchor started its window until the watcher's first recovery claim;
from then on every start was refused `(state)`. Core's claim asks the plug's ledger on core's own connection, and the
ledger ATTACHes advanced.sqlite there for the rest of the process (state/session.py `attach`); from then on every
BEGIN IMMEDIATE core takes on that connection reserves advanced.sqlite too. The anchor's start is made inside core's
errand guard - one such transaction - and stamps its start on the advanced state's OWN connection, which waits out its
10 s busy time on a lock its own thread holds: "database is locked", the stamp is None, the start refused "state".

Each case is the whole path of `diffs_advtime_anchor_code`'s `full()` (a reset seen gone by, two idle reads, the start,
the request - a child the test starts - and two running reads) with core's REAL errand guard (`store.errand_guard` on a
store in the case's scratch home, recovery on: advtime's `core`), and, where the case says, core's claim of a record of
the plug's own first (`store.reserve_record` with the plug as its ledger: the ledger attaches advanced.sqlite and holds
the unknown record). No case reads a real home or starts a real Codex.

* before any claim - both sides start the window: every answer, call, row and file EQUAL;
* after a claim, then a Pause that commits first - both refuse it at the guard: EQUAL;
* after a claim - the reference refuses the start "state" (#72); car-adv starts it, as before a claim: the INTENDED
  difference fix72-anchor-after-claim (AUDIT-v0628.md, "Intended differences the maintainer accepted").

Alone: `python -X utf8 tests/rustdiff/run.py --build --reference v0.6.26 --reference-python bundled -k AnchorClaim`.
"""
from __future__ import annotations

import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest

from rustdiff import advtime, diffs, intended
from rustdiff.diffs_advtime_anchor_code import CHILD, limits

CAPABILITY = "window_anchor"
NOW = advtime.NOW
CLAIMED = "f72f72f72f72f72f72f72f72f72f72f72f72f72f72f72f72f72f72f72f72f72a"
THREAD = "0a1b2c3d-0001-7000-8000-000000000001"
CLAIM = ["claim", CLAIMED, THREAD]


def full(before: list) -> dict:
    """`diffs_advtime_anchor_code`'s `full()` with core's own errand guard; `before` are the steps taken first."""
    steps = before + [["tick"], ["run"], ["clock", NOW + 25], ["tick"], ["run"], ["tick"], ["run"], ["clock", NOW + 50],
                      ["tick"], ["run"], ["tick"], ["run"]]
    return {"op": "an", "capability": CAPABILITY, "now": NOW, "steps": steps, "core": True,
            "setup": [["stamp", [CAPABILITY, "anchor_seen_reset", int(NOW) - 120], {}]],
            "script": {"call:account/read": [{"account": {"type": "chatgpt"}}],
                       "call:account/rateLimits/read": [limits(0.0, int(NOW) + 18000), limits(0.0, int(NOW) + 18025),
                                                        limits(1.0, int(NOW) + 18025), limits(1.0, int(NOW) + 18025)]},
            "files": {"out.txt": json.dumps({"type": "thread.started"}) + "\n" + json.dumps(
                {"type": "turn.completed", "usage": {"input_tokens": 24000, "cached_input_tokens": 12000,
                                                     "output_tokens": 5}}), "err.txt": "",
                      "codex/config.toml": '[mcp_servers.alpha]\ncommand = "x"\n'},
            "python": sys.executable, "child": CHILD, "armed": [CAPABILITY], "left": ["argv.txt"]}


def sides(cases: list) -> tuple[list, list]:
    """Both sides' results of `cases` over the same folders (advtime.Scene's way, without its assertion)."""
    root = Path(tempfile.mkdtemp(prefix="advtime-fix72-"))
    try:
        for index, case in enumerate(cases):
            case["home"] = str(root / ("case%04d" % index))
        found = []
        for runner in (advtime.run_reference, advtime.run_rust):
            for case in cases:
                advtime.seed(Path(case["home"]), case.get("files"))
            answered = runner(cases, root)
            found.append([{"result": result, "dump": advtime.dump(Path(case["home"])),
                           "left": advtime.left(Path(case["home"]), case.get("left", ()))}
                          for case, result in zip(cases, answered)])
        return found[0], found[1]
    finally:
        shutil.rmtree(root, ignore_errors=True)


def outcome(side: dict) -> dict:
    """What a person sees of the start: the claim's answer, the guard, whether the request began and ran, and the
    capability's own journal words."""
    result = side["result"].get("ok") or {}
    log = result.get("log") or []
    words = [cell for row in (side["dump"] or {}).get("journal", ()) for cell in row
             if isinstance(cell, str) and cell.startswith("anchor.")]
    return {"claim": (result.get("answers") or [None])[0], "guards": [each for each in log if each[:1] == ["guard"]],
            "began": sum(1 for each in log if each == ["begin"]), "ran": side["left"].get("argv.txt") is not None,
            "journal": words}


class AnchorClaimDiff(unittest.TestCase):
    def test_the_start_after_a_claim(self):
        cases = [full([]), full([CLAIM, ["enabled", False]]), full([CLAIM])]
        expected, actual = sides(cases)
        for index, label in ((0, "before any claim"), (1, "after a claim, paused")):
            if diffs.encode(expected[index]) != diffs.encode(actual[index]):
                self.fail("%s differs at %s" % (label, advtime.first_difference(expected[index], actual[index])))
        self.assertEqual(outcome(expected[0])["began"], 1, outcome(expected[0]))
        self.assertEqual(outcome(expected[1])["guards"], [["guard", False]], outcome(expected[1]))
        reference, rust = outcome(expected[2]), outcome(actual[2])
        self.assertEqual(reference["claim"], [False, "submission_safe", "held"], reference)
        intended.held(self, "the anchor's start after a claim", reference, rust)


if __name__ == "__main__":
    unittest.main()
