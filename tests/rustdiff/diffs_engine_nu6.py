"""v0.6.27 beta:
an error tag Codex gives that this version does not know counts as a
usage limit when the usage at the failure's time shows a window spent; the recovery waits for the reset as any other.

Both sides run the same scenarios (v0.6.26 on the bundled 3.14.10 behind refguard, car-engine through car-harness), each a
failed turn of a person's conversation with the tag `weeklyLimitReached` and the rollout events Codex writes before it - the
rate-limit snapshot and the turn's own task_complete with its error - built with the tag's own codexsim:

* EQUAL, trace for trace: no snapshot, a snapshot at 80 %, a spent window whose reset went by before the failure, a
  conversation switched off, a tag CODES names (usageLimitExceeded, serverOverloaded) with the same snapshot - every one is
  v0.6.26's, and no usage is read for it.
* INTENDED (`NU6-*` entries): a snapshot at 100 % with its reset after the failure - v0.6.26 passes the turn over, car-engine
  registers a usage limit that waits for the reset and recovers after it; a snapshot at 90 % or more and a live reading
  with the window spent - the same, after one usage reading; that snapshot and a live reading with the window not spent -
  one usage reading more, and nothing registered, as in v0.6.26.
"""
from __future__ import annotations

import json
import re
import time
import unittest

from rustdiff import diffs_engine, intended
from rustdiff.diffs_engine import BASE, RESET, T1, TURN_A, Scenario

RECORD: list[str] = []
NEW_TAG = '{"codexErrorInfo": "weeklyLimitReached"}'
DONE = int(BASE + 10)


def failed(s: Scenario, used=None, reset=RESET, error_json=NEW_TAG, ended=True) -> Scenario:
    """The failed turn: the snapshot Codex wrote (a used percent, or none), its task_complete, then the turn."""
    s.home("add_thread", T1)
    events = []
    if used is not None:
        events.append({"type": "event_msg", "payload": {"type": "token_count", "rate_limits": {
            "limit_id": "codex", "primary": {"used_percent": used, "resets_at": reset}}}})
    if ended:
        events.append({"type": "event_msg", "payload": {"type": "task_complete", "turn_id": TURN_A,
                                                        "error": {"codex_error_info": "weekly_limit_reached"}}})
    if events:
        s.home("_append", T1, events)
    return s.home("add_turn", T1, TURN_A, "failed", completed=DONE, error_json=error_json, progress=False)


def spent_reading(available=False, used=100):
    return {"available": available, "reset_at": RESET if not available else None,
            "limit_type": "300m" if not available else "exposed_windows", "reason": "ok",
            "windows": [{"bucket": "codex", "window": "primary", "used_percent": used, "window_minutes": 300,
                         "reset_at": RESET}]}


def equal_scenarios() -> dict:
    found = {}
    for name, kwargs in (("nu6_no_snapshot", {}),
                         ("nu6_snapshot_low", {"used": 80}),
                         ("nu6_snapshot_spent_before_the_failure", {"used": 100, "reset": DONE - 1}),
                         ("nu6_no_error_on_task_complete", {"used": 100, "ended": False}),
                         ("nu6_known_usage_tag", {"used": 100, "error_json": '{"codexErrorInfo": "usageLimitExceeded"}'}),
                         ("nu6_known_transient_tag", {"used": 100, "error_json": '{"codexErrorInfo": "serverOverloaded"}'})):
        s = Scenario(name).enable().backend(usage_result=spent_reading())
        failed(s, **kwargs).loaded(T1).tick().adv(61).tick().at(RESET + 61).tick().adv(11).tick()
        found.update([s.done()])
    s = Scenario("nu6_conversation_off").enable().store("set_thread_enabled", T1, False)
    failed(s, used=100).loaded(T1).tick().at(RESET + 61).tick()
    found.update([s.done()])
    return found


def intended_scenarios() -> dict:
    found = {}
    s = Scenario("nu6_snapshot_spent").enable()
    failed(s, used=100).loaded(T1).tick().adv(61).tick().at(RESET + 61).tick().adv(11).tick()
    found.update([s.done()])
    s = Scenario("nu6_snapshot_high_reading_spent").enable().backend(usage_result=spent_reading())
    failed(s, used=95).loaded(T1).tick().adv(61).tick().backend(usage_result=spent_reading(True, 10))
    s.at(RESET + 61).tick().adv(11).tick()
    found.update([s.done()])
    s = Scenario("nu6_snapshot_high_reading_not_spent").enable().backend(usage_result=spent_reading(True, 40))
    failed(s, used=95).loaded(T1).tick().adv(61).tick().at(RESET + 61).tick()
    found.update([s.done()])
    return found


WORD = re.compile(r"[a-z][a-z0-9_]*(:[a-z0-9_:]+)?\Z")


def records(trace) -> list:
    """Each record's words (its category, state, reason and limit type: every text cell that is a plain word) and the
    reset it waits for (an int cell equal to RESET) - the store's rows carry types, not column names."""
    rows = (trace[-1]["state"]["tables"] or {}).get("interruptions", [])
    return [[cell[1] for cell in row if (cell[0] == "str" and WORD.match(cell[1]))
             or (cell[0] == "int" and cell[1] == int(RESET))] for row in rows]


def count(trace, name) -> int:
    return sum(1 for step in trace for call in step["calls"] if call[0] == name)


def logged(trace) -> list:
    words = []
    for step in trace:
        for line in step["log"]:
            text = json.dumps(line)
            for word in ("usageLimitExceeded_detected", "reset_expected", "blocking_limit_uncertain",
                         "continuation_submitted", "not_taken_up"):
                if word in text and word not in words:
                    words.append(word)
    return words


def summary(trace) -> dict:
    return {"records": records(trace), "usage_reads": count(trace, "usage"), "sends": count(trace, "send"),
            "logged": logged(trace)}


class UnknownTagCorroborationDiff(unittest.TestCase):
    maxDiff = None

    def test_an_unknown_tag_is_a_usage_limit_only_where_the_usage_shows_a_window_spent(self):
        started = time.monotonic()
        same, changed = equal_scenarios(), intended_scenarios()
        expected, actual = diffs_engine.traces(dict(same, **changed))
        for name in same:
            theirs, ours = expected[name], actual[name]
            self.assertNotIsInstance(theirs, dict, theirs)
            self.assertNotIsInstance(ours, dict, ours)
            # Equal, or different only in a column intended.json names for this scenario (the first reset a live reading
            # gives a limit that came with none is kept), as the corpus is judged.
            found = diffs_engine.first_difference(theirs, ours)
            if found and not diffs_engine.links_only(self, name, theirs, ours):
                self.fail("%s: %s" % (name, (found,)))
            self.assertEqual(count(ours, "usage"), count(theirs, "usage"), name)
        said = []
        for name in changed:
            theirs, ours = expected[name], actual[name]
            self.assertNotIsInstance(theirs, dict, theirs)
            self.assertNotIsInstance(ours, dict, ours)
            self.assertIsNotNone(diffs_engine.first_difference(theirs, ours), name)
            # v0.6.26 never registers the unknown tag, and never reads usage for it
            self.assertEqual(records(theirs), [], name)
            ref, rust = summary(theirs), summary(ours)
            said.append("%s v0.6.26 %s, rust %s" % (name, ref, rust))
            intended.held(self, "%s: what is registered and sent" % name, ref, rust)
        RECORD.append("engine unknown tags (NU6): %d equal, %d intended; %s; %.0f s" % (
            len(same), len(changed), "; ".join(said), time.monotonic() - started))


if __name__ == "__main__":
    unittest.main()
