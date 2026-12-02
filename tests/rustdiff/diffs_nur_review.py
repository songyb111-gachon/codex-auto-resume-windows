"""Seat nur (a reproducing review of nu-a, nu-b and nu-c before beta.2): NU6 (seat nu-a, car-engine `detect.rs`
`corroborated`) against v0.6.26, on scenarios the seat's own diff (`diffs_engine_nu6`) does not run.

Every scenario is a person's conversation whose turn failed with an error tag this version does not know
(`weeklyLimitReached`), a rate-limit snapshot at 95 % before it and a live reading that shows the window spent - the case
NU6 registers as a usage limit after one usage reading. Each test FAILS where car-engine does something v0.6.26 never did
outside the intended entries `NU6-*`:

* `test_no_usage_is_read_where_nothing_would_be_sent`: Observe only, the administrator's "disable automatic resume" and
  the usage-limit category switched off - v0.6.26 reads no usage for anything there; car-engine reads it inside
  `collect` (`detect.rs` `corroborated` -> `self.usage()`), and in the product a reading starts `codex app-server --stdio`
  (car-codex `appserver.rs` `Protocol::open`).
* `test_a_recovered_failure_is_not_also_logged_as_passed_over`: the corroborated failure is registered and recovered, and
  the same tick also logs it `not_taken_up` (`say_passed_over`: the history still calls its turn unknown).
* `test_a_long_reading_does_not_stop_every_other_detection`: a reading whose limit type is long (many windows of
  distinct lengths) makes `corroborated:<limit type>` longer than the store's 160 characters (car-store `validate.rs`
  `limit_type`); the register raises, `collect` returns the error, and a usage limit Codex named on another conversation
  in the same read is not registered while the reading lasts (each tick, for up to CORROBORATION_SECONDS).

Each test reproduced a finding of plans/v0627-rust/REVIEW-nu.md; seat nufix fixed them (NUR-2, NUR-3, NUR-6) and the
class runs by default now - CAR_NUR_FINDINGS=1 changes nothing:

    python -X utf8 tests/rustdiff/run.py --reference v0.6.26 --reference-python bundled -k diffs_nur_review
"""
from __future__ import annotations

import unittest

from rustdiff import diffs_engine
from rustdiff.diffs_engine import BASE, RESET, T1, T2, TURN_A, TURN_B, Scenario
from rustdiff.diffs_engine_inputs import managed
from rustdiff.diffs_engine_nu6 import DONE, NEW_TAG, failed, logged, records, spent_reading

RECORD: list[str] = []


def count(trace, name) -> int:
    return sum(1 for step in trace for call in step["calls"] if call[0] == name)


def snapshot_event(bucket: str, used: int) -> dict:
    return {"type": "event_msg", "payload": {"type": "token_count", "rate_limits": {
        "limit_id": bucket, "primary": {"used_percent": used, "resets_at": RESET}}}}


def complete_event(turn: str, error: bool) -> dict:
    payload = {"type": "task_complete", "turn_id": turn}
    if error:
        payload["error"] = {"codex_error_info": "weekly_limit_reached"}
    return {"type": "event_msg", "payload": payload}


def foreign_scenarios() -> dict:
    """Seat nufix (REVIEW-nu NUR-5, NUR-N4): a snapshot a later turn ran past, another model's spent window in the
    snapshot, and another model's spent window in the live reading - each passed over exactly as v0.6.26 passes it."""
    found = {}
    other = {"available": False, "reset_at": RESET, "limit_type": "10080m",
             "reason": "one_or_more_exposed_windows_exhausted_blocking_bucket_not_attributed",
             "windows": [{"bucket": "codex", "window": "primary", "used_percent": 20, "window_minutes": 300,
                          "reset_at": RESET},
                         {"bucket": "other", "window": "primary", "used_percent": 100, "window_minutes": 10_080,
                          "reset_at": RESET}]}
    for name, events, reading in (
            ("nufix_snapshot_a_later_turn_ran_past",
             [snapshot_event("codex", 100), complete_event("turn-that-ran-on", False)], spent_reading()),
            ("nufix_snapshot_of_another_bucket",
             [snapshot_event("codex", 20), snapshot_event("codex_other_model", 100)], other),
            ("nufix_reading_of_another_bucket", [snapshot_event("codex", 95)], other)):
        s = Scenario(name).enable().backend(usage_result=reading)
        s.home("add_thread", T1)
        s.home("_append", T1, events + [complete_event(TURN_A, True)])
        s.home("add_turn", T1, TURN_A, "failed", completed=DONE, error_json=NEW_TAG, progress=False)
        s.loaded(T1).tick().adv(61).tick().at(RESET + 61).tick().adv(11).tick()
        found.update([s.done()])
    return found


def quiet_scenarios() -> dict:
    found = {}
    s = Scenario("nur_observe_only").enable().store("set_observe_only", True).backend(usage_result=spent_reading())
    failed(s, used=95).loaded(T1).tick().adv(61).tick()
    found.update([s.done()])
    s = Scenario("nur_admin_disable_auto_resume").enable().backend(usage_result=spent_reading())
    s._(op="policy", values={}, managed=managed(disable_auto_resume=True))
    failed(s, used=95).loaded(T1).tick().adv(61).tick()
    found.update([s.done()])
    s = Scenario("nur_usage_limit_category_off",
                 options={"recoverable_categories": ["network_transient", "timeout", "rate_limit_transient",
                                                     "server_5xx", "stream_interrupted"]})
    s.enable().backend(usage_result=spent_reading())
    failed(s, used=95).loaded(T1).tick().adv(61).tick()
    found.update([s.done()])
    return found


def long_reading() -> dict:
    """A reading as car-codex `usage::parse_usage` makes it of a reply with 24 spent windows of distinct lengths: its
    limit type joins their minutes ("10001m,10002m,..."), 167 characters. The first is the codex bucket's (seat nufix:
    since NUR-N4 only the codex window corroborates, so it is the one that speaks)."""
    minutes = [10_001 + each for each in range(24)]
    windows = [{"bucket": "codex" if each == 0 else "other", "window": "primary" if each % 2 == 0 else "secondary",
                "used_percent": 100, "window_minutes": m, "reset_at": RESET} for each, m in enumerate(minutes)]
    kinds = ",".join(sorted("%dm" % m for m in minutes))
    return {"available": False, "reset_at": RESET, "limit_type": kinds,
            "reason": "one_or_more_exposed_windows_exhausted_blocking_bucket_not_attributed", "windows": windows}


class CorroborationReviewDiff(unittest.TestCase):
    maxDiff = None

    def test_no_usage_is_read_where_nothing_would_be_sent(self):
        scenarios = quiet_scenarios()
        expected, actual = diffs_engine.traces(scenarios)
        wrong = []
        for name in scenarios:
            theirs, ours = expected[name], actual[name]
            self.assertNotIsInstance(theirs, dict, theirs)
            self.assertNotIsInstance(ours, dict, ours)
            said = "%s: usage reads v0.6.26 %d, rust %d; records v0.6.26 %s, rust %s" % (
                name, count(theirs, "usage"), count(ours, "usage"), records(theirs), records(ours))
            RECORD.append(said)
            if count(ours, "usage") != count(theirs, "usage"):
                wrong.append(said)
        self.assertEqual(wrong, [], "car-engine reads usage (starts an app-server) where v0.6.26 reads none")

    def test_a_recovered_failure_is_not_also_logged_as_passed_over(self):
        s = Scenario("nur_snapshot_spent_logged").enable()
        failed(s, used=100).loaded(T1).tick().adv(61).tick().at(RESET + 61).tick().adv(11).tick()
        name, spec = s.done()
        _, actual = diffs_engine.traces({name: spec})
        ours = actual[name]
        self.assertNotIsInstance(ours, dict, ours)
        words = logged(ours)
        RECORD.append("%s: rust logged %s, records %s" % (name, words, records(ours)))
        self.assertIn("continuation_submitted", words)
        self.assertNotIn("not_taken_up", words,
                         "the turn recovered as a usage limit is also told as not taken up (passed over)")

    def test_a_long_reading_does_not_stop_every_other_detection(self):
        s = Scenario("nur_long_reading").enable().backend(usage_result=long_reading())
        failed(s, used=95)
        s.home("fail_usage", T2, TURN_B).loaded(T1).loaded(T2).tick().adv(61).tick()
        name, spec = s.done()
        expected, actual = diffs_engine.traces({name: spec})
        theirs, ours = expected[name], actual[name]
        self.assertNotIsInstance(theirs, dict, theirs)
        self.assertNotIsInstance(ours, dict, ours)
        RECORD.append("%s: records v0.6.26 %s, rust %s" % (name, records(theirs), records(ours)))
        self.assertTrue(records(theirs), "v0.6.26 registers the usage limit Codex named on the other conversation")
        self.assertGreaterEqual(len(records(ours)), len(records(theirs)),
                                "the other conversation's usage limit is not registered")

    def test_a_contradicted_or_foreign_window_is_passed_over_as_in_v0626(self):
        """Seat nufix (NUR-5, NUR-N4): what is registered, sent and logged equals v0.6.26 (the reading of another
        bucket's window still costs the one reading NU6 asks at 95 % - entry NU6-reading-not-spent's kind)."""
        scenarios = foreign_scenarios()
        expected, actual = diffs_engine.traces(scenarios)
        for name in scenarios:
            theirs, ours = expected[name], actual[name]
            self.assertNotIsInstance(theirs, dict, theirs)
            self.assertNotIsInstance(ours, dict, ours)
            RECORD.append("%s: usage reads v0.6.26 %d, rust %d; records v0.6.26 %s, rust %s; logged %s" % (
                name, count(theirs, "usage"), count(ours, "usage"), records(theirs), records(ours), logged(ours)))
            with self.subTest(case=name):
                self.assertEqual(
                    (records(ours), count(ours, "send"), logged(ours)),
                    (records(theirs), count(theirs, "send"), logged(theirs)))
                if name != "nufix_reading_of_another_bucket":
                    self.assertEqual(count(ours, "usage"), count(theirs, "usage"))


if __name__ == "__main__":
    unittest.main()
