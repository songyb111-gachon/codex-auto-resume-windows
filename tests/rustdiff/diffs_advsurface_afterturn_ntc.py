"""Seat nt-c (v0.6.27 beta.2; NARROW-TRY-DESIGN 2.3 "PQ", DECISIONS.md "The seven narrowed capabilities" Q-A/Q-B):
prompt_queue's After this turn mark as a person sees it (`advanced-prompts`), the reference tag's on its own and car-adv's
through the advanced proxy in a world that KEEPS local evidence - the only place they differ from v0.6.26.

The scenario runs twice on the reference's Python (advsurface.py's way): as the tag ships, and with tests/rustdiff/shim.py
under CODEX_AR_CORE=rust over advserve started with CAR_ADVSERVE_LOCAL_PROOFS (a localproof.json document: advserve's
AskEdges then answers `local_proofs` from it). Every other diff's advserve has no such variable, so there the world keeps
no evidence and every answer stays the tag's (advsurface, the proxy, diffs_advsurface_goaltried).

Each card is cut in two: the beta's part (`after_turn_unproven`, `after_turn_failed`, `after_turn_local`) goes through
`intended.held` case by case; the rest must be equal line by line.

    python -X utf8 tests/rustdiff/run.py --build --reference v0.6.26 --reference-python bundled -k afterturn_ntc -k Intended
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import unittest

from rustdiff import advref, advsurface, intended

ENGINE = "codex-cli 0.171.0"
OTHER = "codex-cli 0.167.0-alpha.3.2"
NOW = 1_800_000_000.0


def record(engine, verified, unknown, contradicted=0):
    return {"route": "prompt_queue.after_turn", "engine": engine, "verified": verified, "contradicted": contradicted,
            "unknown": unknown, "streak": 0 if unknown or contradicted else verified,
            "last": "verified" if verified else ("unknown" if unknown else None), "last_at": NOW - 60.0}


# What this PC has seen: three delivered and one unconfirmed on the engine in force; two on another engine.
PROOFS = {"format": "car-local-proof/1",
          "records": [record(OTHER, 2, 0), record(ENGINE, 3, 1)],
          "pending": []}

PRELUDE_RUST = r"""
import importlib.util, os, sys
os.environ["CODEX_AR_CORE"] = "rust"
os.environ["CODEX_AR_ADVSERVE_EXE"] = sys.argv[2]
os.environ["CAR_ADVSERVE_LOCAL_PROOFS"] = sys.argv[3]
spec = importlib.util.spec_from_file_location("rustdiff_shim", sys.argv[1])
shim = importlib.util.module_from_spec(spec)
sys.modules["rustdiff_shim"] = shim
spec.loader.exec_module(shim)
assert shim.install()
"""

SCRIPT = r"""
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
ENGINE = "codex-cli 0.171.0"
OTHER = "codex-cli 0.167.0-alpha.3.2"
BETA = ("after_turn_unproven", "after_turn_failed", "after_turn_local")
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
DEFINITIONS = tuple(SHIPPED[name] for name in ("prompt_queue",) if name in SHIPPED)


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


profile = Path(os.environ["CODEX_HOME"])
SCENARIOS = (
    ("unmeasured", ENGINE, {}),
    ("failed elsewhere", ENGINE, {Measurement.MT: (Verdict.FAIL, OTHER)}),
    ("passed elsewhere", ENGINE, {Measurement.MT: (Verdict.PASS, OTHER)}),
    ("failed here", ENGINE, {Measurement.MT: (Verdict.FAIL, ENGINE)}),
    ("passed here", ENGINE, {Measurement.MT: (Verdict.PASS, ENGINE)}),
    ("never seen", "codex-cli 0.173.0", {}),
    ("engine unknown", None, {Measurement.MT: (Verdict.FAIL, OTHER)}),
)
for number, (name, engine, table) in enumerate(SCENARIOS, 1):
    runtime = make(profile / ("s%d" % number), engine, table)
    found = plain(surfaces.answer(runtime, Surface.BRIDGE, {"command": "advanced-prompts", "argument": {}}))
    say("beta", "card " + name, {key: found.get(key, ABSENT) for key in BETA})
    say("same", "card rest " + name, {key: value for key, value in found.items() if key not in BETA})
"""


def run(rust: bool):
    """The lines one lane printed, as (kind, label, value)."""
    if rust:
        script = PRELUDE_RUST + SCRIPT
        arguments = (str(advsurface.SHIM), str(advsurface.advserve()), json.dumps(PROOFS))
    else:
        script, arguments = SCRIPT, ()
    done = advref.run(script, *arguments, timeout=900, private_temp=True)
    lines = [json.loads(line) for line in done.stdout.decode("utf-8", "replace").splitlines() if line.startswith("[")]
    return lines, done.stderr.decode("utf-8", "replace")[-4000:], done.returncode


class AfterTurnDiff(unittest.TestCase):
    """The beta's After this turn mark where the world keeps local evidence; everything else equal to the tag."""

    @classmethod
    def setUpClass(cls):
        advref.ensure()
        cls.python = run(False)
        cls.rust = run(True)
        dump = os.environ.get("CAR_NTC_DUMP")
        if dump:
            Path(dump).write_text(json.dumps({"python": cls.python[0], "rust": cls.rust[0]}, ensure_ascii=False,
                                             indent=1), encoding="utf-8")

    def test_the_card(self):
        (python, python_error, python_rc), (rust, rust_error, rust_rc) = self.python, self.rust
        self.assertEqual(python_rc, 0, python_error)
        self.assertEqual(rust_rc, 0, rust_error)
        self.assertEqual([line[:2] for line in python], [line[:2] for line in rust], "the same steps on both lanes")
        self.assertEqual(len(python), 7 * 2, "every scenario ran to its end")
        for want, got in zip(python, rust):
            if want[0] == "same":
                self.assertEqual(want[2], got[2], want[1])
            else:
                intended.held(self, want[1], want[2], got[2])


if __name__ == "__main__":
    unittest.main()
