"""Twin tests (seat covcases): v0.6.26's own engine scenarios made a diff - each named test run twice, once on the
reference's Engine and once on car-engine through the scenario proxy, and everything the product would use recorded after
every step of every harness on both sides.

This file is run as a script in two interpreters, by `diffs_covcases_engine.py`:

* the reference's: the tag's own `src` (released.package) on the reference Python (refpython.py, the bundled 3.14.10 by
  default), with this checkout's `tests/` beside it for the scenarios themselves (test_engine's Harness, codexsim, and the
  test modules named) - the scenario is the driver, the tag's Engine, Store and LocalSource are what run;
* the Rust side's: this checkout's `src` (which is the tag's, `diffs_covcases_engine.same_source` holds that) with
  CODEX_AR_CORE=rust, so tests/sitecustomize.py's shim makes `codex_auto_resume.engine.Engine` the scenario proxy's
  (engineproxy.py: car-engine in `car-harness serve`, the store, source, backend and the test's own plug asked back).

What is recorded (`snapshot`), after every `Harness.tick` and `Harness.watch` (raised or not) and once more when the test
lets its harness go: whether the step raised and what; the clock; every table of the state store and of the simulated Codex
home's databases, row by row; the engine's new log lines and notifications; the backend's new sends and queue deletions; the
new questions the test's plug was asked and the moves it was told (`asked`, `moves`, where the plug keeps them). Then each
test's outcome (ok, fail, error, skip). Ids are random on each side (codexsim's `new_id`, the product's own): every UUID
(and every sha256 digest and continuation marker) is replaced by its order of first appearance in the test's trace, and the scratch folders
by `<root>`, so two traces equal
exactly when both sides did the same things in the same order.

    python twintests.py OUT.json test_route_unheld test_plug_points.UnloadedTests ...

Not a test module (no `test_` prefix): the lanes never collect it.
"""
from __future__ import annotations

from contextlib import closing
import enum
import json
from pathlib import Path
import re
import sqlite3
import sys
import traceback
import unittest

UUID = re.compile(r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}")
# a sha256 digest in a log line (a prompt's, an id's): random wherever what it digests holds a random id
DIGEST = re.compile(r"(?<![0-9a-f])[0-9a-f]{64}(?![0-9a-f])")
# a continuation's marker (ids.short_marker of its interruption id), as random as the id it is cut from
MARKER = re.compile(r"(?<=codex-auto-resume:)[0-9a-f]{16}(?![0-9a-f])")
PLAIN = (str, int, float, bool, type(None))
KEPT = ("asked", "moves")           # what a test's plug keeps of what it was asked and told (test_plug_points, _records)


class Trace:
    """The test being run, and the harnesses it built (each with what was seen of it so far)."""

    def __init__(self):
        self.current = None
        self.harnesses = []
        self.roots = []
        self.engines = set()

    def start(self, test_id):
        self.current, self.harnesses = test_id, []

    def adopt(self, harness):
        record = {"harness": harness, "steps": [], "seen": {}}
        self.harnesses.append(record)
        self.roots.append(str(Path(harness.root).parent))
        return record


TRACE = Trace()


def tables(path: Path):
    """Every table of one SQLite file, rows in rowid order, each value with its type."""
    if not path.exists():
        return None
    found = {}
    with closing(sqlite3.connect("file:%s?mode=ro" % path.as_posix(), uri=True)) as db:
        for (name,) in db.execute("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name"):
            try:
                rows = db.execute('SELECT * FROM "%s" ORDER BY rowid' % name).fetchall()
            except sqlite3.OperationalError:
                rows = db.execute('SELECT * FROM "%s"' % name).fetchall()
            found[name] = [[[type(v).__name__, repr(v) if isinstance(v, float) else
                             (v.hex() if isinstance(v, bytes) else v)] for v in row] for row in rows]
        found["@user_version"] = db.execute("PRAGMA user_version").fetchone()[0]
    return found


def plain(value, depth=0):
    """A value as both sides can hold it: containers kept, an enum as its value, any other object by `<object>` (a view, a
    connection or a guard is the proxy's own class on one side and the reference's on the other)."""
    if depth > 12:
        return "<deep>"
    if isinstance(value, enum.Enum):
        return plain(value.value, depth + 1)
    if isinstance(value, PLAIN):
        return value
    if isinstance(value, dict):
        return {str(key): plain(item, depth + 1) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [plain(item, depth + 1) for item in value]
    if isinstance(value, (set, frozenset)):
        return sorted((plain(item, depth + 1) for item in value), key=lambda item: json.dumps(item, sort_keys=True))
    if isinstance(value, bytes):
        return value.hex()
    if isinstance(value, Exception):
        return "<%s>" % type(value).__name__
    return "<object>"


def new(record, name, items):
    """The entries of `items` past what the last snapshot saw."""
    items = list(items or [])
    seen = record["seen"].get(name, 0)
    if len(items) < seen:
        seen = 0                       # the list was replaced or cleared: all of it is new
    record["seen"][name] = len(items)
    return [plain(item) for item in items[seen:]]


def raw_plug(engine):
    guarded = getattr(engine, "plug", None)
    return getattr(guarded, "plug", guarded)


def snapshot(record, at, raised=None):
    h = record["harness"]
    # the proxy's class is named as the reference's (engineproxy.install); what it wraps says which it is
    TRACE.engines.add("proxy" if type(h.engine).__dict__.get("__wrapped__") is not None else "python")
    codex = {}
    home_root = Path(getattr(h.home, "root", h.root))
    for found in sorted(home_root.rglob("*.sqlite")):
        codex[found.relative_to(home_root).as_posix()] = tables(found)
    step = {"at": at, "raised": raised, "now": plain(h.now),
            "state": tables(Path(h.root) / "state.sqlite"), "codex": codex,
            "logs": new(record, "logs", h.logs), "notes": new(record, "notes", h.notifications),
            "sends": new(record, "sends", getattr(h.backend, "send_calls", None)),
            "deleted": new(record, "deleted", getattr(h.backend, "deleted", None))}
    plug = raw_plug(h.engine)
    for name in KEPT:
        kept = getattr(plug, name, None)
        if isinstance(kept, list):
            step["plug_" + name] = new(record, "plug_" + name, kept)
    record["steps"].append(step)


def install():
    """Harness's steps recorded: after every tick and watch, and before close."""
    import test_engine
    harness = test_engine.Harness
    made, tick, watch, close = harness.__init__, harness.tick, harness.watch, harness.close

    def __init__(self, *args, **kwargs):
        made(self, *args, **kwargs)
        self._twin = TRACE.adopt(self)

    def stepped(original, label):
        def step(self, *args, **kwargs):
            try:
                found = original(self, *args, **kwargs)
            except BaseException as error:
                if getattr(self, "_twin", None) is not None:
                    snapshot(self._twin, label, type(error).__name__)
                raise
            if getattr(self, "_twin", None) is not None:
                snapshot(self._twin, label)
            return found
        return step

    def closing_(self):
        if getattr(self, "_twin", None) is not None and not self._twin.get("closed"):
            self._twin["closed"] = True
            try:
                snapshot(self._twin, "close")
            except Exception as error:                   # said in the trace, never in the way of the test's own end
                self._twin["steps"].append({"at": "close", "snapshot_failed": type(error).__name__})
        return close(self)

    harness.__init__, harness.tick, harness.watch, harness.close = (
        __init__, stepped(tick, "tick"), stepped(watch, "watch"), closing_)


def canonical(trace, roots):
    """Every UUID by its order of first appearance, every scratch root as `<root>`."""
    names = {}

    def ids(match):
        found = match.group(0).lower()
        if found not in names:
            names[found] = "<id %d>" % (len(names) + 1)
        return names[found]

    def digests(match):
        found = "#" + match.group(0)
        if found not in names:
            names[found] = "<digest %d>" % (len(names) + 1)
        return names[found]

    def markers(match):
        found = "@" + match.group(0)
        if found not in names:
            names[found] = "<marker %d>" % (len(names) + 1)
        return names[found]

    def walk(value):
        if isinstance(value, str):
            for root in roots:
                for spelling in (root, root.replace("\\", "/"), root.replace("\\", "\\\\")):
                    value = value.replace(spelling, "<root>")
            return MARKER.sub(markers, DIGEST.sub(digests, UUID.sub(ids, value)))
        if isinstance(value, list):
            return [walk(item) for item in value]
        if isinstance(value, dict):
            return {walk(key): walk(item) for key, item in value.items()}
        return value
    return walk(trace)


class Result(unittest.TestResult):
    def __init__(self):
        super().__init__()
        self.found = {}

    def startTest(self, test):
        super().startTest(test)
        TRACE.start(test.id())

    def stopTest(self, test):
        if test.id() not in self.found:
            self._done(test, "subtests_failed")      # a failed subtest calls neither addSuccess nor addFailure
        super().stopTest(test)

    def _done(self, test, outcome, detail=None):
        traces = []
        for record in TRACE.harnesses:
            harness = record["harness"]
            if not record.get("closed"):
                try:
                    snapshot(record, "end")
                except Exception as error:
                    record["steps"].append({"at": "end", "snapshot_failed": type(error).__name__})
            traces.append(record["steps"])
            del harness
        self.found[test.id()] = {"outcome": outcome, "detail": detail,
                                 "harnesses": canonical(traces, TRACE.roots)}
        TRACE.harnesses = []

    def addSuccess(self, test):
        super().addSuccess(test)
        self._done(test, "ok")

    def addFailure(self, test, err):
        super().addFailure(test, err)
        self._done(test, "fail", "".join(traceback.format_exception_only(err[0], err[1]))[-2000:])

    def addError(self, test, err):
        super().addError(test, err)
        self._done(test, "error", "".join(traceback.format_exception(*err))[-3000:])

    def addSkip(self, test, reason):
        super().addSkip(test, reason)
        self._done(test, "skip", reason)

    def addExpectedFailure(self, test, err):
        super().addExpectedFailure(test, err)
        self._done(test, "expected_failure")

    def addUnexpectedSuccess(self, test):
        super().addUnexpectedSuccess(test)
        self._done(test, "unexpected_success")

    def addSubTest(self, test, subtest, err):
        super().addSubTest(test, subtest, err)
        if err is not None:
            self.found.setdefault(test.id() + "#subtests", []).append(
                [str(subtest._subDescription()), "".join(traceback.format_exception_only(err[0], err[1]))[-600:]])


def main(argv):
    out, names = Path(argv[0]), argv[1:]
    install()
    import codex_auto_resume
    suite = unittest.TestSuite(unittest.defaultTestLoader.loadTestsFromName(name) for name in names)
    result = Result()
    suite.run(result)
    subtests = {key: value for key, value in result.found.items() if key.endswith("#subtests")}
    tests = {key: value for key, value in result.found.items() if not key.endswith("#subtests")}
    out.write_text(json.dumps({"product": str(Path(codex_auto_resume.__file__).resolve().parent),
                               "python": sys.version.split()[0], "engines": sorted(TRACE.engines),
                               "tests": tests, "subtests": subtests}, ensure_ascii=False, sort_keys=True),
                   encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
