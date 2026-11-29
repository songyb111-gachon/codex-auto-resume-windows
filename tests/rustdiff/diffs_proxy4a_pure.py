"""Seat proxy4a2: the pure functions the advanced proxy forwards for the engine families against the v0.6.26 tag's, one
case each - engine/chat's `handed`, `watched` and `paused_by_stop` and engine/resetmessage's `handed` on rows missing
the keys they read (a port difference fixed here: car-adv read a missing key as None where the reference raises
KeyError), engine/analytics' `pace`, engine/wrapwords' `check_custom` and engine/usage's `acting`, with their edges
(rows and stops of the wrong type, values Python cannot order, empty and huge inputs, unicode).

    python -X utf8 tests/rustdiff/run.py --build --reference v0.6.26 --reference-python bundled -k Proxy4aPureDiff
"""
from __future__ import annotations

from rustdiff.advdiff import AdvDiff

SCRIPT = r'''
import itertools, random
from codex_auto_resume_advanced.engine import analytics, chat, resetmessage, usage, wrapwords
rng = random.Random(4242)
T, U = "0a1b2c3d-0001-7000-8000-000000000001", "0a1b2c3d-0001-7000-8000-000000000002"
KEY = "%064x" % 7
cases = []

def check_custom(text):
    try:
        return wrapwords.check_custom(text)
    except wrapwords.WordingError as error:
        return {"wording_error": error.code}

ops = {"proxy4a.chat.paused_by_stop": chat.paused_by_stop, "proxy4a.chat.handed": chat.handed,
       "proxy4a.chat.watched": chat.watched, "proxy4a.resetmessage.handed": resetmessage.handed,
       "proxy4a.analytics.pace": analytics.pace, "proxy4a.wrapwords.check_custom": check_custom,
       "proxy4a.usage.acting": usage.acting}

# ---- chat.paused_by_stop
def stop(**more):
    base = {"capability": "usage_pause", "kind": "after_reset", "thread_id": T, "finished_at": None}
    base.update(more)
    return base

ROWS = [{"thread_id": T, "sent_at": 100}, {"thread_id": T, "sent_at": 100.5}, {"thread_id": U, "sent_at": 100},
        {"sent_at": 100}, {"thread_id": T}, {}, {"thread_id": T, "sent_at": None}, {"thread_id": T, "sent_at": "100"},
        {"thread_id": T, "sent_at": True}, [], None, "x", 5]
STOPS = [stop(), stop(finished_at=50), stop(finished_at=100), stop(finished_at=150), stop(finished_at=100.0),
         stop(finished_at="x"), stop(finished_at="200"), stop(finished_at=True), stop(finished_at=[1]),
         stop(capability="usage_wrap_up"), stop(kind="other"), stop(thread_id=U), stop(thread_id=None),
         {"capability": "usage_pause"}, {}, 5, None, "x", [], stop(capability=5), stop(kind=None)]
for row in ROWS:
    cases.append(["proxy4a.chat.paused_by_stop", row, []])
    for each in STOPS:
        cases.append(["proxy4a.chat.paused_by_stop", row, [each]])
    for pair in itertools.combinations(STOPS, 2):
        if rng.random() < 0.08:
            cases.append(["proxy4a.chat.paused_by_stop", row, list(pair)])

# ---- chat.handed and chat.watched
def chat_row(**more):
    base = {"record_id": KEY, "thread_id": T, "state": "in_flight", "sent_at": 1000, "words": "go on"}
    base.update(more)
    return base

CHAT_ROWS = [chat_row(), chat_row(state="waiting"), chat_row(state="waiting", words=""), chat_row(state="other"),
             chat_row(state=5), chat_row(sent_at=None), chat_row(sent_at="x"), chat_row(sent_at=1000.5),
             chat_row(record_id="%063x" % 7), chat_row(record_id=None), chat_row(record_id="é" * 64),
             chat_row(words=["x"]), chat_row(state="waiting", words=None)]
for missing in ("record_id", "thread_id", "state", "sent_at", "words"):
    for state in ("in_flight", "waiting"):
        row = chat_row(state=state)
        del row[missing]
        CHAT_ROWS.append(row)
CHAT_ROWS += [[], None, "x", 5, {}]
for row in CHAT_ROWS:
    cases.append(["proxy4a.chat.handed", row])
    for now in (1000.0, 1179.0, 1180.0, 5000.0):
        cases.append(["proxy4a.chat.watched", row, now, []])
        cases.append(["proxy4a.chat.watched", row, now, [stop()]])
        cases.append(["proxy4a.chat.watched", row, now, [stop(finished_at=10)]])
        cases.append(["proxy4a.chat.watched", row, now, [5]])

# ---- resetmessage.handed
def rule(**more):
    base = {"record_id": KEY, "thread_id": T, "record_state": "in_flight", "sent_at": 1000, "queue_id": None,
            "withdraw": 0, "state": "ready", "words": "hello"}
    base.update(more)
    return base

RULES = [rule(), rule(withdraw=1), rule(queue_id="q"), rule(record_state="waiting"),
         rule(record_state="waiting", words=""), rule(record_state="waiting", state="counting"),
         rule(record_state="other"), rule(record_id=5), rule(record_id="short")]
for missing in ("record_id", "thread_id", "record_state", "sent_at", "queue_id", "withdraw", "state", "words"):
    for state in ("in_flight", "waiting"):
        each = rule(record_state=state)
        del each[missing]
        RULES.append(each)
RULES += [{}, [], None, "x"]
for each in RULES:
    cases.append(["proxy4a.resetmessage.handed", each])

# ---- analytics.pace
NOW = 1_800_000_000
RESET = NOW + 4 * 3600

def prow(used, reset=RESET, minutes=300, bucket="codex"):
    return {"bucket": bucket, "minutes": minutes, "used_percent": used, "reset_at": reset}

def sample(ago, used, reset=RESET, minutes=300, bucket="codex"):
    return {"bucket": bucket, "minutes": minutes, "at": NOW - ago, "used_percent": used, "reset_at": reset}

PACES = [
    ([sample(1800, 50.0), sample(900, 55.0), sample(0, 60.0)], prow(60.0)),
    ([sample(1800, 40.0), sample(1200, 46.0), sample(600, 44.0), sample(0, 52.0)], prow(52.0)),
    ([sample(1800, 50.0), sample(0, 60.0)], prow(60.0)),
    ([sample(800, 50.0), sample(400, 55.0), sample(0, 60.0)], prow(60.0)),
    ([sample(1800, 50.0, reset=NOW + 3600), sample(900, 51.0, reset=NOW + 3600), sample(0, 52.0, reset=NOW + 3600)],
     prow(52.0, reset=NOW + 3600)),
    ([sample(1800, 50.0), sample(900, 50.0), sample(0, 50.0)], prow(50.0)),
    ([sample(1800, 60.0), sample(900, 55.0), sample(0, 50.0)], prow(50.0)),
    ([], prow(None, reset=None)), ([], prow(60)), ([sample(0, 60)], prow(60, reset=None)),
    ([sample(1800, 50), sample(900, 55), sample(0, 60)], prow(60, minutes=None)),
    ([sample(1800, 50), sample(900, 55), sample(0, 60)], prow("x")),
    ([sample(1800, 50), sample(900, 55), sample(0, 60)], prow(True)),
    ([sample(1800, 50), sample(900, 55), sample(0, 99.9)], prow(99.9)),
    ([sample(1800, 50), sample(900, 55), sample(0, 60)], prow(150.0)),
    ([dict(sample(1800, 50), at=None)], prow(60)),
    ([{"bucket": "codex", "minutes": 300, "used_percent": 50}], prow(60)),
    ([5], prow(60)), ([sample(1800, "x"), sample(900, 55), sample(0, 60)], prow(60)),
    ([sample(1800, 50), sample(900, 55), sample(0, 60)], {}),
    ([sample(1800, 50, minutes=10080), sample(900, 55, minutes=10080), sample(0, 60, minutes=10080)],
     prow(60, minutes=10080, reset=NOW + 6 * 86400)),
]
for samples, row in PACES:
    cases.append(["proxy4a.analytics.pace", samples, row, NOW])
    cases.append(["proxy4a.analytics.pace", samples, row, NOW + 0.5])

# ---- wrapwords.check_custom
for text in ("Stop at {stop_at}% of {window}; {percent} used, resets {reset}.", "", "   ", None, 5, "x" * 2000,
             "x" * 2001, "a\x00b", "a\tb\nc\r", "a\x7fb", "see [codex-auto-resume:00ff]", "{prompt}", "a { b",
             "a } b", "{{percent}}", "{percent", "éè {window} \U0001f600", "​", "{}", "{ percent }"):
    cases.append(["proxy4a.wrapwords.check_custom", text])

# ---- usage.acting
keys = list(usage.WINDOW_OPTIONS.values())
for values in itertools.product([None, 1, 2, "1", 1.0, True, 0], repeat=len(keys)):
    options = {str(key): value for key, value in zip(keys, values) if value is not None}
    cases.append(["proxy4a.usage.acting", options])
cases.append(["proxy4a.usage.acting", {}])
cases.append(["proxy4a.usage.acting", {"other": 2}])
cases.append(["proxy4a.usage.acting", []])
cases.append(["proxy4a.usage.acting", None])

finish(cases, ops)
'''


class Proxy4aPureDiff(AdvDiff):
    def test_the_forwarded_engine_functions_answer_as_the_tag(self):
        done = self.family(SCRIPT, label="proxy4a-pure", expect_ops=900)
        ops = {case[0] for case in done["cases"]}
        self.assertEqual(len(ops), 7, ops)
        # the missing-key rows reach both ends: a KeyError is among the reference's answers of each fixed function
        for name in ("proxy4a.chat.paused_by_stop", "proxy4a.chat.handed", "proxy4a.resetmessage.handed"):
            errors = {result.get("error") for case, result in zip(done["cases"], done["results"]) if case[0] == name}
            self.assertIn("KeyError", errors, name)
