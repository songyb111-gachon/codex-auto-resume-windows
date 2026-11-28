"""Seat portfixa: the port differences REVIEW-adv and the audit left open in car-adv and car-engine, each held to the
v0.6.26 tag by the same scenario on both sides (outputs/plans/v0627-rust/REVIEW-adv.md F1-F3, N1, N3, N4; AUDIT-v0628
:178, :224).

The reference runs under the tag's own advanced edition (`advref.run`, on the bundled 3.14.10), the Rust side is car-adv's
example `advportfix` (advanced/rust/crates/car-adv/examples/advportfix); every home is a scratch folder, no window is
shown, and nothing reaches the network but a test's own loopback.

    python -X utf8 tests/rustdiff/run.py --build --reference v0.6.26 --reference-python bundled -k PortFixA
"""
from __future__ import annotations

import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from rustdiff import advref, advreport

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
EXAMPLE = "advportfix"


def rust(cases: list) -> list:
    """`advportfix`'s answers to `cases` ([op, arg, ...] each)."""
    exe = advreport.binary(EXAMPLE)
    if not exe.is_file():
        advreport.build(EXAMPLE)
    done = subprocess.run([str(exe)], input=json.dumps({"cases": cases}).encode("utf-8"), capture_output=True,
                          creationflags=NO_WINDOW, timeout=900)
    if done.returncode != 0:
        raise AssertionError("advportfix failed (%d): %s" % (done.returncode, done.stderr[-3000:].decode("utf-8", "replace")))
    return json.loads(done.stdout.decode("utf-8"))["results"]


def reference(script: str, *arguments) -> dict:
    """The tag's answer: the script prints one JSON value."""
    done = advref.run(script, *arguments)
    if done.returncode != 0:
        raise AssertionError("the reference failed (%d): %s" % (done.returncode, done.stderr[-3000:].decode("utf-8", "replace")))
    return json.loads(done.stdout.decode("utf-8"))


GIL = r'''
import json, sys, threading, time, sqlite3
from pathlib import Path
from codex_auto_resume import config
from codex_auto_resume.domain.plug import DEFER, Surface
from codex_auto_resume_advanced import policy
from codex_auto_resume_advanced.plug import AdvancedPlug
from codex_auto_resume_advanced.registry import REGISTRY

NOW = 1800000000.0
home = Path(sys.argv[1])
plug = AdvancedPlug(config.Paths(home), registry=REGISTRY, clock=lambda: NOW, policy=lambda: policy.NONE,
                    view=lambda: {}, measured=lambda: {})
def said(value):
    if value is DEFER:
        return "DEFER"
    return str(value) if hasattr(value, "value") else value
def ceiling(hourly, generation):
    return {"command": "advanced-ceiling", "argument": {"global_hourly": hourly, "generation": generation}}
def surface(facts):
    try:
        return said(plug.surface(Surface.BRIDGE, facts))
    except Exception:
        return "raised"
made = surface(ceiling(5, plug.runtime.state.meta()["generation"]))
core = sqlite3.connect(home / "core.sqlite", timeout=10, isolation_level=None, check_same_thread=False)
attached = plug.runtime.state.attach(core)
core.execute("BEGIN IMMEDIATE")
following = plug.runtime.state.meta()["generation"]
out = {}
writer = threading.Thread(target=lambda: out.update(write=surface(ceiling(4, following))))
writer.start()
time.sleep(0.3)
record = {"interruption_id": "a" * 64, "thread_id": "0a1b2c3d-0001-7000-8000-000000000001", "state": "waiting",
          "category": "usage_limit"}
started = time.monotonic()
try:
    claimed = said(plug.claim_ledger(core, record, NOW, frozenset()))
except Exception:
    claimed = "raised"
waited = time.monotonic() - started
core.execute("COMMIT")
writer.join()
after = plug.runtime.state.meta()["global_hourly"]
plug.runtime.state.close()
core.close()
print(json.dumps({"made": made, "attached": bool(attached), "claim": claimed,
                  "claim_came": "at once" if waited < 2 else "late", "write": out["write"], "global_hourly": after}))
'''


class PortFixAGilDiff(unittest.TestCase):
    """a1 (REVIEW-adv F1): a claim through the plug while another thread's plug call waits on SQLite for that claim."""

    def test_the_claim_goes_on_while_the_other_write_waits(self):
        with tempfile.TemporaryDirectory(prefix="portfixa-gil-") as scratch:
            theirs, mine = Path(scratch) / "reference", Path(scratch) / "rust"
            theirs.mkdir()
            mine.mkdir()
            expected = reference(GIL, str(theirs))
            [actual] = rust([["gil", str(mine)]])
        self.assertEqual(actual, {"ok": expected})
        self.assertEqual(expected["claim_came"], "at once")
        self.assertEqual(expected["write"].get("generation"), 2)
