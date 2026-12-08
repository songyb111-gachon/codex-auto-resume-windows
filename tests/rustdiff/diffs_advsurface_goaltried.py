"""#70's Goal try as a person sees it (v0.6.27 beta, seat GF3): goal_continuation's statement, the listing and Diagnostics,
the reference tag's on its own and car-adv's through the advanced proxy in a world that CAN try - the only place they
differ from v0.6.26, each difference an intended one (intended.json, DECISIONS.md "Goal continuation on unmeasured
engines: try, verify, fall back").

The scenario runs twice on the reference's Python (advsurface.py's way): as the tag ships, and with tests/rustdiff/shim.py
under CODEX_AR_CORE=rust over advserve started with CAR_ADVSERVE_GOAL_TRIES (a goaltries.json document: advserve's
AskEdges then answers `goal_try` true and `goal_tries` from it). Every other diff's advserve has no such variable, so
there the world cannot try and every answer stays the tag's (advsurface, the proxy).

Each answer is cut in two. The beta's part - the statement's `tried`, warning ids and `check`; the listing item's `tried`,
warning ids, `check` and `measurements`; Diagnostics' `goal_tries` and (seat goaldiag, beta.2) the status's, which the
Dashboard's Diagnostics page shows - goes through `intended.held` case by case. The rest (every field text, the revision,
the other capabilities' items whole, the rest of Diagnostics and of the status) must be equal line by line.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import unittest

from rustdiff import advref, advsurface, intended

ENGINE = "codex-cli 0.168.0-alpha.2"
NEVER = "codex-cli 0.169.0-alpha.1"
OTHER = "codex-cli 0.167.0-alpha.3.2"
NOW = 1_800_000_000.0

# The world's tries: two engines' results (the statement shows only the one in force; Diagnostics every one).
TRIES = {"format": "car-goal-tries/1",
         "engines": [{"engine": OTHER, "worked": 0, "did_not": 0, "unknown": 1, "last": "unknown", "last_at": NOW - 7200.0},
                     {"engine": ENGINE, "worked": 2, "did_not": 1, "unknown": 0, "last": "did_not", "last_at": NOW - 90.5}],
         "pending": []}

PRELUDE_RUST = r'''
import importlib.util, os, sys
os.environ["CODEX_AR_CORE"] = "rust"
os.environ["CODEX_AR_ADVSERVE_EXE"] = sys.argv[2]
os.environ["CAR_ADVSERVE_GOAL_TRIES"] = sys.argv[3]
spec = importlib.util.spec_from_file_location("rustdiff_shim", sys.argv[1])
shim = importlib.util.module_from_spec(spec)
sys.modules["rustdiff_shim"] = shim
spec.loader.exec_module(shim)
assert shim.install()
'''

SCRIPT = r'''
import enum, json, os, sys
os.environ["CODEX_AUTO_RESUME_LANG"] = "en"
from pathlib import Path

from codex_auto_resume import config
from codex_auto_resume.domain.plug import DEFER, Surface
from codex_auto_resume_advanced import policy, registry, statement, surfaces
from codex_auto_resume_advanced.registry import Registry
from codex_auto_resume_advanced.runtime import Runtime
from codex_auto_resume_advanced.vocabulary import Measurement, Verdict
from codex_auto_resume_advanced.control import opencodex as _opencodex


def _no_registry(root, path, value):
    raise OSError("the surface diff reads no registry")


_opencodex._read_registry = _no_registry

NOW = 1_800_000_000.0
ENGINE = "codex-cli 0.168.0-alpha.2"
NEVER = "codex-cli 0.169.0-alpha.1"
OTHER = "codex-cli 0.167.0-alpha.3.2"
GOAL = "goal_continuation"
ABSENT = "<absent>"


def plain(value):
    if value is DEFER:
        return "DEFER"
    if isinstance(value, enum.Enum):
        return plain(value.value)
    if isinstance(value, dict):
        return {plain(key) if not isinstance(key, str) else key: plain(item) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [plain(item) for item in value]
    if isinstance(value, (set, frozenset)):
        return sorted(plain(item) for item in value)
    return value


def say(kind, label, value):
    print(json.dumps([kind, label, plain(value)], ensure_ascii=False), flush=True)


SHIPPED = {each.id: each for each in registry.REGISTRY}
DEFINITIONS = tuple(SHIPPED[name] for name in (GOAL, "queue_for_open", "reset_credit") if name in SHIPPED)


def view(engine):
    found = {"found": True, "version": engine} if engine else {"found": False}
    return {"status": "ok", "engine": found,
            "capabilities": {each.compat: {"state": "COMPATIBLE", "reason": "local_checks_passed"}
                             for each in DEFINITIONS if each.compat}}


def make(home, engine, table):
    paths = config.Paths(home)
    paths.ensure()
    return Runtime(paths, registry=Registry(DEFINITIONS), clock=lambda: NOW, policy=lambda: policy.NONE,
                   view=lambda: view(engine), measured=lambda: dict(table), catalogs=statement.CATALOGS)


def bridge(runtime, command, argument):
    return plain(surfaces.answer(runtime, Surface.BRIDGE, {"command": command, "argument": argument}))


def ids(items):
    return [item.get("warning") if isinstance(item, dict) else item for item in (items or [])]


profile = Path(os.environ["CODEX_HOME"])
SCENARIOS = (
    # M2b never made on the engine in force, which was never tried either.
    ("never tried", NEVER, {Measurement.M2: (Verdict.PASS, NEVER)}),
    # M2b never made on the engine in force, which the world's tries name.
    ("tried", ENGINE, {Measurement.M2: (Verdict.PASS, ENGINE)}),
    # A PASS on another Codex is unsettled: tried, as v0.6.26 would have deferred.
    ("passed elsewhere", ENGINE, {Measurement.M2: (Verdict.PASS, ENGINE), Measurement.M2B: (Verdict.PASS, OTHER)}),
    # A PASS on this very Codex: v0.6.26's channel, nothing to try.
    ("passed here", ENGINE, {Measurement.M2: (Verdict.PASS, ENGINE), Measurement.M2B: (Verdict.PASS, ENGINE)}),
    # A FAIL made on the engine in force narrows, as v0.6.26.
    ("failed here", ENGINE, {Measurement.M2: (Verdict.PASS, ENGINE), Measurement.M2B: (Verdict.FAIL, ENGINE)}),
    # beta.2 (seat nt-c, Q-B "and M2b"): a FAIL made only on another Codex no longer narrows: tried, its block shown.
    ("failed elsewhere", ENGINE, {Measurement.M2: (Verdict.PASS, ENGINE), Measurement.M2B: (Verdict.FAIL, OTHER)}),
    # Codex cannot be told.
    ("engine unknown", None, {Measurement.M2: (Verdict.PASS, ENGINE)}),
)
for number, (name, engine, table) in enumerate(SCENARIOS, 1):
    runtime = make(profile / ("s%d" % number), engine, table)
    found = bridge(runtime, "advanced-statement", {"capability": GOAL, "locale": "en"})
    warnings = dict(found.get("warnings") or {})
    say("beta", "statement " + name, {"tried": found.get("tried", ABSENT), "warnings": ids(warnings.get("items")),
                                      "check": found.get("check")})
    warnings.pop("items", None)
    rest = {key: value for key, value in found.items() if key not in ("tried", "check", "warnings")}
    say("same", "statement rest " + name, dict(rest, warnings=warnings))
    for other in ("queue_for_open", "reset_credit"):
        say("same", "statement %s %s" % (other, name),
            bridge(runtime, "advanced-statement", {"capability": other, "locale": "en"}))
    listing = bridge(runtime, "advanced-list", {})
    for item in listing.get("capabilities") or []:
        if item.get("id") == GOAL:
            say("beta", "listing " + name, {"tried": item.get("tried", ABSENT), "warnings": item.get("warnings"),
                                            "check": item.get("check"), "measurements": item.get("measurements")})
            rest = {key: value for key, value in item.items()
                    if key not in ("tried", "warnings", "check", "measurements")}
            say("same", "listing rest " + name, rest)
        else:
            say("same", "listing %s %s" % (item.get("id"), name), item)
    say("same", "listing top " + name, {key: value for key, value in listing.items() if key != "capabilities"})
    if number == 1:
        shown = plain(surfaces.answer(runtime, Surface.DIAGNOSTICS, {}))
        say("beta", "diagnostics", {"goal_tries": shown.get("goal_tries", ABSENT)})
        say("same", "diagnostics rest", {key: value for key, value in shown.items() if key != "goal_tries"})
        # Seat goaldiag (beta.2): the status the Dashboard reads carries the same record, for its Diagnostics page.
        shown = plain(surfaces.answer(runtime, Surface.STATUS, {}))
        say("beta", "status", {"goal_tries": shown.get("goal_tries", ABSENT)})
        say("same", "status rest", {key: value for key, value in shown.items() if key != "goal_tries"})
'''

def run(rust: bool):
    """The lines one lane printed, as (kind, label, value)."""
    if rust:
        script = PRELUDE_RUST + SCRIPT
        arguments = (str(advsurface.SHIM), str(advsurface.advserve()), json.dumps(TRIES))
    else:
        script, arguments = SCRIPT, ()
    done = advref.run(script, *arguments, timeout=900, private_temp=True)
    lines = [json.loads(line) for line in done.stdout.decode("utf-8", "replace").splitlines() if line.startswith("[")]
    return lines, done.stderr.decode("utf-8", "replace")[-4000:], done.returncode


class GoalTriedDiff(unittest.TestCase):
    """The beta's statement, listing and Diagnostics where the world can try; everything else equal to the tag."""

    @classmethod
    def setUpClass(cls):
        advref.ensure()
        cls.python = run(False)
        cls.rust = run(True)
        dump = os.environ.get("CAR_GF3_DUMP")
        if dump:
            Path(dump).write_text(json.dumps({"python": cls.python[0], "rust": cls.rust[0]}, ensure_ascii=False,
                                             indent=1), encoding="utf-8")

    def lines(self):
        (python, python_error, python_rc), (rust, rust_error, rust_rc) = self.python, self.rust
        self.assertEqual(python_rc, 0, python_error)
        self.assertEqual(rust_rc, 0, rust_error)
        self.assertEqual([line[:2] for line in python], [line[:2] for line in rust], "the same steps on both lanes")
        self.assertGreaterEqual(len(python), 7 * 8, "every scenario ran to its end")
        return list(zip(python, rust))

    def held(self, part: str):
        reached = 0
        for want, got in self.lines():
            kind, label = want[0], want[1]
            if not label.startswith(part):
                continue
            reached += 1
            if kind == "same":
                self.assertEqual(want[2], got[2], label)
            else:
                intended.held(self, label, want[2], got[2])
        self.assertGreater(reached, 0, part)

    def test_the_statement(self):
        self.held("statement")

    def test_the_listing(self):
        self.held("listing")

    def test_diagnostics(self):
        self.held("diagnostics")

    def test_status(self):
        self.held("status")


if __name__ == "__main__":
    unittest.main()
