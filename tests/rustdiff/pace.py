"""PROM-10 (v0.6.29): the word of a wait for a conversation's spacing or its five a day.

The reference says of every such wait that continuations went to the conversation (`thread_submission_cooldown`,
`daily_submission_cap`), also where the claim it counts did not go: its launch did not start, or it was taken back out of
Codex's queue. Rust says `not_due` there. `aside` takes that one word out of two traces and holds it to intended.json (case
"<name>: pace words", each side's words step by step), after `wrong` has read Rust's own trace: an entry says only what the
word was, so a wrong word could be written down as well as a right one. What `wrong` goes by is the journal of the state
(a claim, and the return to a waiting state of one that did not go or was taken back), not the columns Rust chooses the
word by.
"""
from __future__ import annotations

import json
import re
from pathlib import Path

from rustdiff import intended

COOLDOWN, DAY, NOT_DUE = "thread_submission_cooldown", "daily_submission_cap", "not_due"
PER_DAY = 5                 # what the sentence of DAY says went to the conversation
CLAIMED = ("submitting", "withdrawn_unconfirmed")   # what a claim that did not go, or was taken back, returns from
_PACE = re.compile(r'(attempt_budget\W+WAIT\W+)(%s|%s|%s)\b' % (COOLDOWN, DAY, NOT_DUE))
_TABLES = json.loads((Path(__file__).resolve().parents[1] / "fixtures" / "schema.json").read_text(
    encoding="utf-8"))["fresh"]["tables"]


def words(trace) -> list:
    """[step, the pace words in it] at every step that has one."""
    found = [[index, [word for _, word in _PACE.findall(json.dumps(step))]] for index, step in enumerate(trace)]
    return [each for each in found if each[1]]


def _rows(tables, name) -> list:
    """The rows of one table of a step's state by column name; enginerun writes a float as its repr."""
    names = [column["name"] for column in _TABLES[name]["columns"]]
    return [{key: float(cell[1]) if cell[0] == "float" else cell[1] for key, cell in zip(names, row)}
            for row in tables.get(name) or []]


def _tables(step) -> dict:
    """The tables of one step's state: enginerun keeps them under "tables", twintests as they are."""
    state = step.get("state") if isinstance(step, dict) else None
    return (state.get("tables", state) if isinstance(state, dict) else None) or {}


def wrong(trace) -> list:
    """Every wait of Rust's trace whose word is not what its journal says went to the conversation before it."""
    found, seen = [], set()
    for index, step in enumerate(trace):
        tables = _tables(step)
        rows = _rows(tables, "interruptions")
        for row in rows:
            word = (json.loads(row["gate_eval"]) if row["gate_eval"] else {}).get("attempt_budget") or [None, None]
            at = row["gate_eval_at"]
            if word[0] != "WAIT" or word[1] not in (COOLDOWN, DAY, NOT_DUE) or (row["interruption_id"], at) in seen:
                continue
            seen.add((row["interruption_id"], at))
            went = {each["interruption_id"]: [] for each in rows if each["thread_id"] == row["thread_id"]}
            for event in _rows(tables, "events"):
                claims = went.get(event["interruption_id"])
                if claims is None or event["at"] > at:
                    continue
                if event["code"] == "claim":
                    claims.append(event["at"])
                elif event["from_state"] in CLAIMED and str(event["to_state"]).startswith("waiting_") and claims:
                    claims.pop()
            ages = [at - each for claims in went.values() for each in claims]
            # The spacing in force is the wait's own length: a wait of the spacing is as long as the spacing.
            spaced = [age for age in ages if row["next_retry_at"] is not None and age < row["next_retry_at"] - at]
            day = [age for age in ages if age < 86400.0]
            right = {COOLDOWN: bool(spaced), DAY: len(day) >= PER_DAY, NOT_DUE: not spaced and len(day) < PER_DAY}
            if not right[word[1]]:
                found.append("step %d, %s at %r: %s, and what went before it did so %s s earlier"
                             % (index, row["interruption_id"][:12], at, word[1], sorted(ages)))
    return found


def aside(test, name: str, expected: list, actual: list) -> tuple:
    """The two traces with the word taken out, each side's words held to intended.json where they differ; the traces as
    they are where they do not. Fails `test` where Rust's word is wrong."""
    if not (isinstance(expected, list) and isinstance(actual, list)) or words(expected) == words(actual):
        return expected, actual
    test.assertEqual(wrong(actual), [], "%s: a wait says what its own journal does not" % name)
    intended.held(test, "%s: pace words" % name, words(expected), words(actual))
    return tuple(json.loads(_PACE.sub(r"\1paced", json.dumps(trace))) for trace in (expected, actual))


def aside_on_the_tags_store(test, name: str, expected: list, actual: list) -> tuple:
    """`aside` where Rust's engine writes into the tag's own store (engineproxy: the tag's tests, whose store stays theirs).
    That store takes no word it does not know for a retry's own pacing, so it starts the chain's counted time later by a
    wait that says `not_due`; car-store knows the word and does not (car-policy's PACING), which the engine's own diff
    holds, each side on its own store. The one column that writes is held to intended.json the same way, and only in a
    trace whose word differs."""
    if words(expected) == words(actual):
        return expected, actual
    expected, actual = aside(test, name, expected, actual)
    names = [column["name"] for column in _TABLES["interruptions"]["columns"]]
    at, sides = names.index("chain_first_detected_at"), []
    for trace in (expected, actual):
        found = []
        for index, step in enumerate(trace):
            rows = _tables(step).get("interruptions") or []
            now = [row[at][1] for row in rows]
            if now and (not found or found[-1][1] != now):
                found.append([index, now])
            for row in rows:
                row[at] = None
        sides.append(found)
    if sides[0] != sides[1]:
        intended.held(test, "%s: chain_first_detected_at" % name, *sides)
    return expected, actual
