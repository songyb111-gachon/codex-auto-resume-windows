"""window_anchor across a watcher restart in the middle of a weekly wait, on the v0.6.26 final and on car-adv.

A reset seen under a full weekly window is held open until a window's length past that weekly reset, in the watcher's
memory alone; only its next look is stamped (`anchor_next_look`, for wake_for_reset). On the maintainer's PC a watcher
started again in those days (2026-12-18 14:24:27, the PC just started) failed its first usage read: the span counted
from the old reset was over at once, the occasion ended (`anchor.skip_unreadable`), and nothing started when the weekly limit
reset on 12-19. car-adv takes the wait up from the stamped look.

Each case is a fresh watcher (advtime's `an`) whose state holds a reset seen four days ago and, where the case says, the next
look the earlier one stamped; its first usage read fails.

* the weekly reset still ahead, and the PC off through it - the reference ends the occasion; car-adv holds it and starts
  the window: the INTENDED difference anchor-left-look (AUDIT-v0628.md, "Intended differences the maintainer accepted");
* that wait's own span over, and no next look stamped - both end it at once: EQUAL.

Alone: `python -X utf8 tests/rustdiff/run.py --build --reference v0.6.26 --reference-python bundled -k AnchorLeft`.
"""
from __future__ import annotations

import json
import sys
import unittest

from rustdiff import advtime, diffs, intended
from rustdiff.diffs_advtime_anchor_claim import sides
from rustdiff.diffs_advtime_anchor_code import CHILD, limits

CAPABILITY = "window_anchor"
NOW = advtime.NOW
DAY = 86400
BROKEN = {"raise": "RuntimeError"}


def starting(at: float) -> list:
    """The window idle at `at`, read twice, then running: what a start reads."""
    week = int(at) + 6 * DAY
    running = limits(1.0, int(at) + 18025, 3.0, week)
    return [limits(0.0, int(at) + 18000, 3.0, week), limits(0.0, int(at) + 18025, 3.0, week), running, running]


def start_at(at: float) -> list:
    """The steps of a look at `at`, its second read, the request and its check."""
    return [["clock", at], ["tick"], ["run"], ["clock", at + 25], ["tick"], ["run"], ["tick"], ["run"],
            ["clock", at + 50], ["tick"], ["run"], ["tick"], ["run"]]


def restarted(look, reads: list, steps: list) -> dict:
    """A watcher just started: a reset seen four days ago, `look` the next look an earlier watcher stamped (None: none)."""
    setup = [["stamp", [CAPABILITY, "anchor_seen_reset", int(NOW) - 4 * DAY], {}]]
    if look is not None:
        setup.append(["stamp", [CAPABILITY, "anchor_next_look", int(look)], {}])
    return {"op": "an", "capability": CAPABILITY, "now": NOW, "steps": [["tick"], ["run"]] + steps, "setup": setup,
            "script": {"call:account/read": [{"account": {"type": "chatgpt"}}],
                       "call:account/rateLimits/read": [BROKEN] + reads},
            "files": {"out.txt": json.dumps({"type": "thread.started"}) + "\n" + json.dumps(
                {"type": "turn.completed", "usage": {"input_tokens": 24000, "cached_input_tokens": 12000,
                                                     "output_tokens": 5}}), "err.txt": "", "codex/config.toml": ""},
            "python": sys.executable, "child": CHILD, "armed": [CAPABILITY], "left": ["argv.txt"]}


def outcome(side: dict) -> dict:
    """What a person sees: whether the request began and ran, and the capability's own journal words."""
    log = (side["result"].get("ok") or {}).get("log") or []
    words = [cell for row in (side["dump"] or {}).get("journal", ()) for cell in row
             if isinstance(cell, str) and cell.startswith("anchor.")]
    return {"began": sum(1 for each in log if each == ["begin"]), "ran": side["left"].get("argv.txt") is not None,
            "journal": words}


class AnchorLeftDiff(unittest.TestCase):
    def test_a_restart_in_a_weekly_wait(self):
        reset, retry = NOW + DAY, NOW + 301
        look = reset + 300
        full = limits(0.0, int(NOW) + 18000, week=100.0, week_reset=int(reset))
        again = restarted(None, starting(retry), start_at(retry))
        cases = {
            "the weekly reset still ahead": restarted(
                look, [full] + starting(look), [["clock", retry], ["tick"], ["run"]] + start_at(look)),
            "the PC off through the weekly reset": restarted(NOW - 3600, starting(retry), start_at(retry)),
            "the wait's span over": restarted(NOW - 18000 + 300, starting(retry), start_at(retry)),
            "no next look left": again,
        }
        expected, actual = sides(list(cases.values()))
        for index, name in enumerate(cases):
            if index < 2:
                intended.held(self, name, outcome(expected[index]), outcome(actual[index]))
            elif diffs.encode(expected[index]) != diffs.encode(actual[index]):
                self.fail("%s differs at %s" % (name, advtime.first_difference(expected[index], actual[index])))
            else:
                self.assertEqual(outcome(expected[index]),
                                 {"began": 0, "ran": False, "journal": ["anchor.skip_unreadable"]})


if __name__ == "__main__":
    unittest.main()
