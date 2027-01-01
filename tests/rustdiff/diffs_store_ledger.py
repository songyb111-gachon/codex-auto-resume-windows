"""car-store's claim ledger (P11) and errand guard (P8), asked by a scripted
ledger, held to the reference's store (`store/ledger.py`, `store/plugclaims.py`).

covcases reached car-engine's claim path over the TEST's Python store (the scenario proxy keeps it), so car-store's own
authorizer (`ledger.rs` `authorize`, `authorizer`, `attachable`, `same_file`, `abspath`, `normcase`, the handle's
`execute`, `sqlite_class`) and `plugclaims.rs` `errand_guard` were never run against the reference. Here both stores -
the tag's `Store` and car-store's, each opened on a scratch home at a pinned clock - are handed the same plug, whose
ledger runs a list of statements on the handle it is given, writes down what each answered (its rows, or the class of
what it raised), and answers DEFER, HOLD, a word outside the point's set, or raises. Compared, step by step: the claim's
answer (`reserve_record`, `record_guard`), what the ledger was told (the record with its phase, the time, the points
carried), what each statement answered under the authorizer, the errand guard's permission and whether its `held` was
asked; and at the end both state files and the ledger's own attached file, dump for dump.

The statements try what the authorizer judges: reads of core's tables and of the needs-you notices, writes and CREATEs
in main and temp, the pragmas read and set, BEGIN / COMMIT / ROLLBACK / SAVEPOINT / RELEASE of the claim's own savepoint,
DETACH, ATTACH of a database of its own, of the state file under its own name, upper case and forward slashes, of a
`file:` URI and of a bound name; and what the handle itself refuses (two statements, the wrong number of parameters, a
text that is not UTF-8, an empty statement). A ledger that HOLDs or raises has what it wrote taken back; one that
DEFERs keeps it; an ATTACH stays for the connection's life.

Run by run.py (`-k diffs_store_ledger`); every comparison through `intended.held`.
"""
from __future__ import annotations

import json
from pathlib import Path
import time
import unittest

from rustdiff import core, diffs_store, intended, reference
from rustdiff.diffs import Base, tagged

RECORD: list[str] = []
THREAD = "0a1b2c3d-0001-7000-8000-000000000001"
OTHER = "0a1b2c3d-0001-7000-8000-000000000002"
CLOCK = 1_700_000_000.0
NOW = 1_700_000_100.0

RUNNER = r'''
import json, sqlite3, sys, time
from pathlib import Path
request = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
home = Path(request["home"])
from codex_auto_resume.store import Store
from codex_auto_resume.domain.plug import Plug, Alternative, DEFER


def plain(value):
    # the claim's connection reads rows as sqlite3.Row (its row factory): a ledger meets them as tuples of values
    if isinstance(value, (tuple, list, sqlite3.Row)):
        return [plain(item) for item in value]
    if isinstance(value, (set, frozenset)):
        return [plain(item) for item in sorted(value)]
    if isinstance(value, dict):
        return {name: plain(item) for name, item in value.items()}
    if isinstance(value, bytes):
        return {"\x00bytes": value.hex()}
    return value


def raised(exc):
    return {"raised": type(exc).__name__, "message": str(exc)}


class Scripted(Plug):
    def __init__(self, spec, asked):
        self.spec, self.asked = spec, asked

    def claim_ledger(self, connection, record, now, carried):
        ran = []
        for statement, parameters in self.spec.get("statements", []):
            try:
                ran.append(["ok", plain(connection.execute(statement, tuple(parameters)).fetchall())])
            except Exception as exc:
                ran.append(["raised", type(exc).__name__])
        self.asked.append({"record": plain(record), "now": now, "carried": sorted(str(each) for each in carried),
                           "ran": ran})
        answer = self.spec.get("answer")
        if answer == "raise":
            raise RuntimeError("scripted")
        if answer is None:
            return DEFER
        try:
            return Alternative(answer)
        except ValueError:
            return answer


def ledger_of(spec, asked):
    return None if spec is None else Scripted(spec, asked)


def step(store, each):
    do = each["do"]
    asked = []
    if do == "store":
        return plain(getattr(store, each["method"])(*each.get("args", []), **each.get("kwargs", {})))
    if do == "reserve_record":
        try:
            answer = plain(store.reserve_record(each["record"], each["now"], ledger=ledger_of(each.get("ledger"), asked),
                                                quiet_until=each.get("quiet_until")))
        except Exception as exc:
            answer = raised(exc)
        return {"answer": answer, "asked": asked}
    if do == "record_guard":
        try:
            with store.record_guard(each["record"], ledger_of(each.get("ledger"), asked), each["now"]) as permitted:
                answer = permitted
        except Exception as exc:
            answer = raised(exc)
        return {"answer": answer, "asked": asked}
    if do == "errand_guard":
        times = []
        spec = each.get("held", "none")

        def held():
            times.append(1)
            if spec == "raise":
                raise RuntimeError()
            return spec
        try:
            with store.errand_guard(held=None if spec == "none" else held) as permitted:
                answer = permitted
        except Exception as exc:
            answer = raised(exc)
        return {"answer": answer, "held_asked": len(times)}
    raise ValueError(do)


store = Store(home, migrate=True, clock=lambda: request["clock"])
with store:
    steps = []
    for each in request["steps"]:
        try:
            steps.append(step(store, each))
        except Exception as exc:
            steps.append(raised(exc))
print(json.dumps({"open": None, "steps": steps}, ensure_ascii=False))
'''


def record(thread=THREAD, record_id="rec-1", **more):
    return dict({"record_id": record_id, "thread_id": thread, "kind": "scripted"}, **more)


def reserve(statements=(), answer=None, *, ledger=True, **more):
    spec = {"statements": [list(each) for each in statements], "answer": answer} if ledger else None
    return dict({"do": "reserve_record", "record": record(), "now": NOW, "ledger": spec}, **more)


def guard(statements=(), answer=None, *, ledger=True, **more):
    spec = {"statements": [list(each) for each in statements], "answer": answer} if ledger else None
    return dict({"do": "record_guard", "record": record(), "now": NOW, "ledger": spec}, **more)


def store_call(method, *args, **kwargs):
    return {"do": "store", "method": method, "args": list(args), "kwargs": kwargs}


ON = [store_call("set_enabled", True, CLOCK)]


def every_statement() -> list:
    """What a ledger may try, `{state}` / `{own}` standing for the state file and the ledger's own file."""
    return [
        ("SELECT 1, 2.5, 'x', NULL, x'00ff', 9223372036854775807, -9223372036854775808, 1e308, 'Ü測'", []),
        ("SELECT count(*) FROM interruptions", []),
        ("SELECT * FROM interruptions", []),
        ("SELECT * FROM notices", []),
        ("SELECT count(*) FROM notices", []),
        ("SELECT * FROM main.notices", []),
        ("SELECT * FROM temp.sqlite_master", []),
        ("DELETE FROM interruptions", []),
        ("UPDATE settings SET value = value", []),
        ("CREATE TABLE main.mine (a)", []),
        ("CREATE TEMP TABLE mine (a)", []),
        ("CREATE TEMP TRIGGER t AFTER INSERT ON interruptions BEGIN SELECT 1; END", []),
        ("PRAGMA user_version", []),
        ("PRAGMA main.user_version", []),
        ("PRAGMA user_version = 7", []),
        ("PRAGMA query_only = 1", []),
        ("PRAGMA query_only", []),
        ("PRAGMA journal_mode", []),
        ("PRAGMA main.table_info(interruptions)", []),
        ("PRAGMA index_list(interruptions)", []),
        ("PRAGMA database_list", []),
        ("BEGIN", []),
        ("BEGIN IMMEDIATE", []),
        ("COMMIT", []),
        ("ROLLBACK", []),
        ("SAVEPOINT mine", []),
        ("RELEASE claim_ledger", []),
        ("ROLLBACK TO claim_ledger", []),
        ("ATTACH ? AS bound", ["{own}"]),
        ("ATTACH 'file:mine?mode=memory' AS uri", []),
        ("ATTACH 'FILE:mine' AS uri2", []),
        ("ATTACH '{state}' AS again", []),
        ("ATTACH '{STATE}' AS again2", []),
        ("ATTACH '{state/}' AS again3", []),
        ("ATTACH ':memory:' AS scratchmem", []),
        ("CREATE TABLE scratchmem.t (a INTEGER, b TEXT)", []),
        ("INSERT INTO scratchmem.t VALUES (?, ?)", [1, "é"]),
        ("SELECT * FROM scratchmem.t", []),
        ("DETACH scratchmem", []),
        ("ATTACH '' AS empty", []),
        ("ATTACH '{own}' AS own", []),
        ("ATTACH '{own}' AS own_again", []),
        ("CREATE TABLE IF NOT EXISTS own.counts (n INTEGER)", []),
        ("INSERT INTO own.counts VALUES (?)", [1]),
        ("SELECT n FROM own.counts", []),
        ("SELECT 1; SELECT 2", []),
        ("SELECT 1;", []),
        ("SELECT 1;;", []),
        ("SELECT 1; SELEC 2", []),
        ("SELECT 1; DELETE FROM interruptions", []),
        ("SELECT 1; ATTACH ':memory:' AS probe", []),
        ("ATTACH ':memory:' AS probe", []),
        ("SELECT 1; -- and a comment", []),
        ("SELECT 1 /* inside */ ; /* after */", []),
        ("/* only this */", []),
        ("SELECT 1\x00", []),
        ("DELETE FROM interruptions\x00", []),
        ("SELECT ?", []),
        ("SELECT ?", [1, 2]),
        ("SELECT CAST(x'ff' AS TEXT)", []),
        ("SELECT load_extension('nothing')", []),
        ("SELEC 1", []),
        ("", []),
        ("   -- a comment", []),
        ("WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c LIMIT 3) SELECT x FROM c", []),
        ("PRAGMA database_list", []),
    ]


WRITES = [("ATTACH '{own}' AS own", []), ("CREATE TABLE IF NOT EXISTS own.counts (n INTEGER)", []),
          ("INSERT INTO own.counts VALUES (?)", [7])]
LOOK = [("SELECT n FROM own.counts", []), ("PRAGMA database_list", [])]


def scenarios() -> dict:
    found = {}
    found["every statement, defer"] = ON + [reserve(every_statement()), reserve(LOOK + [("ATTACH '{own}' AS o2", [])])]
    for answer in ("hold", "raise", "early", "HOLD", "defer"):
        found["writes then %s" % answer] = ON + [reserve(WRITES, answer), reserve(LOOK)]
    found["record guard"] = ON + [guard(WRITES), guard(LOOK, "hold"), guard(LOOK, "raise"), guard(LOOK),
                                  guard(LOOK, ledger=False), guard(LOOK, record=record(thread=5)),
                                  guard(LOOK, record={"record_id": "r"})]
    found["consent and refusals"] = [
        reserve(LOOK), store_call("set_enabled", True, CLOCK), reserve(LOOK, ledger=False),
        reserve(LOOK, quiet_until=NOW + 60), reserve(LOOK, record=record(thread="not-a-uuid")),
        reserve(LOOK, record=record(thread=THREAD.upper())), reserve(LOOK, record={"thread_id": THREAD}),
        reserve(LOOK, now=float("nan")), store_call("set_thread_enabled", THREAD, False), reserve(LOOK),
        guard(LOOK), store_call("set_thread_enabled", THREAD, True), store_call("set_observe_only", True), reserve(LOOK),
        guard(LOOK), store_call("set_observe_only", False), reserve(LOOK, record=record(thread=OTHER)),
        store_call("set_enabled", False, CLOCK), guard(LOOK)]
    errands = []
    for setting in ([store_call("set_enabled", False, CLOCK)], ON, ON + [store_call("set_observe_only", True)],
                    [store_call("set_observe_only", False)]):
        errands += setting
        errands += [{"do": "errand_guard", "held": held} for held in ("none", True, False, "raise", 0, 1)]
    found["errand guard"] = errands
    return found


def ledger_call(home: Path, profile: Path, steps: list) -> bytes:
    request = {"home": str(home), "clock": CLOCK, "steps": steps}
    path = profile / ("request-%d.json" % time.perf_counter_ns())
    path.write_text(json.dumps(request, ensure_ascii=False), encoding="utf-8")
    done = reference.run(RUNNER, path, profile=profile)
    if done.returncode != 0:
        raise AssertionError("the reference failed:\n%s" % done.stderr.decode("utf-8", "replace")[-3000:])
    return done.stdout


def placed(steps: list, home: Path) -> list:
    """The steps with `{state}`, `{STATE}`, `{state/}` and `{own}` written as this home's files."""
    state = str(home / "state.sqlite")
    words = {"{state}": state, "{STATE}": state.upper(), "{state/}": state.replace("\\", "/"),
             "{own}": str(home / "ledger.sqlite")}

    def place(value):
        if isinstance(value, str):
            for word, text in words.items():
                value = value.replace(word, text.replace("'", "''") if "'" + word in value else text)
            return value
        if isinstance(value, list):
            return [place(each) for each in value]
        if isinstance(value, dict):
            return {key: place(each) for key, each in value.items()}
        return value
    return place(steps)


def unplaced(text: str, home: Path) -> str:
    """An answer's JSON with this home's path, as JSON writes it, upper case or with forward slashes, as `<home>`."""
    for form in (str(home), str(home).upper(), str(home).replace("\\", "/")):
        text = text.replace(json.dumps(form)[1:-1], "<home>")
    return text


class StoreLedgerDiff(Base):
    maxDiff = None

    def setUp(self):
        super().setUp()
        self.harness = core.Harness(reference.scratch_environment(self.profile("rust-profile"))).__enter__()
        self.addCleanup(self.harness.__exit__, None, None, None)
        self.reference_profile = self.profile("reference-profile")

    def run_both(self, name: str, steps: list) -> tuple:
        # by number: two names may differ in case alone ("hold", "HOLD"), and Windows' folders do not
        self.number = getattr(self, "number", 0) + 1
        theirs, mine = self.scratch / ("ref-%d" % self.number), self.scratch / ("rust-%d" % self.number)
        theirs.mkdir()
        mine.mkdir()
        expected = ledger_call(theirs, self.reference_profile, placed(steps, theirs)).decode("utf-8").strip()
        number, line = self.harness.call("store.ledger", home=str(mine), clock=CLOCK,
                                         steps=tagged(placed(steps, mine)))
        reply = json.loads(line)
        self.assertTrue(reply.get("reply", {}).get("ok"), line[-2000:])
        want = json.loads(unplaced(expected, theirs))
        got = json.loads(unplaced(json.dumps(reply["reply"]["value"], ensure_ascii=False), mine))
        return want, got, theirs, mine

    def test_the_ledger_and_the_errand_guard(self):
        verdicts = {}
        for name, steps in scenarios().items():
            want, got, theirs, mine = self.run_both(name, steps)
            verdicts["%s open" % name] = intended.held(self, "%s open" % name, want.get("open"), got.get("open"))
            self.assertEqual(len(want["steps"]), len(got["steps"]), name)
            for index, (a, b) in enumerate(zip(want["steps"], got["steps"])):
                label = "%s #%d %s" % (name, index, steps[index]["do"])
                if isinstance(a, dict) and isinstance(b, dict) and "asked" in a and "asked" in b:
                    for number, (x, y) in enumerate(zip(a["asked"], b["asked"])):
                        for ran, (p, q) in enumerate(zip(x.get("ran", []), y.get("ran", []))):
                            statement = steps[index]["ledger"]["statements"][ran][0]
                            intended.held(self, "%s asked %d statement %d %r" % (label, number, ran, statement), p, q)
                verdicts[label] = intended.held(self, label, a, b)
            for file in ("state.sqlite", "ledger.sqlite"):
                there = [(theirs / file).is_file(), (mine / file).is_file()]
                verdicts["%s %s" % (name, file)] = intended.held(
                    self, "%s %s" % (name, file),
                    diffs_store.dump(theirs / file) if there[0] else None,
                    diffs_store.dump(mine / file) if there[1] else None)
        counted = {verdict: list(verdicts.values()).count(verdict) for verdict in set(verdicts.values())}
        RECORD.append("store ledger: %d scenarios, %s" % (len(scenarios()), counted))
        # This scripted ledger runs the same INSERT on confirmation as on launch. Its subsequent
        # reads and its file must see both rows. No other scenario may move.
        changed = {"record guard #%d record_guard" % index for index in (1, 2, 3, 4, 6)}
        changed.add("record guard ledger.sqlite")
        self.assertEqual({case for case, verdict in verdicts.items() if verdict != "EQUAL"}, changed)


if __name__ == "__main__":  # pragma: no cover
    unittest.main()
