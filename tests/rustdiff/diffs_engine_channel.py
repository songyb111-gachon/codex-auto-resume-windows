"""Seat GF1 (v0.6.27 beta, #70's try, verify and fall back): P23 through car-engine's real watch, store and reader, and
a v0.6.26 reader settling the row it leaves.

No reference has P23, so what is compared here is the part after it. A scripted plug that wants `verify` answers
NOT_CONFIRMED (car-harness `plugscript.rs`; no tag scenario wants the point, so `diffs_engine_plug`'s traces stay the
tag's) for a continuation core queued, and car-engine takes it back: `channel_not_taken` shown, `not_delivered_on_open`
stored (the beta table, car-machine `vocab_beta.rs`). That world - Rust's state.sqlite and the Codex home - is then
copied twice and taken up by two readers over the same steps: v0.6.26's own Engine, Store and LocalSource (the tag on
the bundled Python, behind refguard - the downgrade), and car-engine with the NULL plug. Their traces must be equal
step for step (calls, log, notifications, the whole store), and they must say what the design says: released to waiting
after the settle window (the claim refunded), then exactly one ordinary continuation, never a second.

Rust alone also runs the whole scenario with the plug throughout (the beta advanced edition): one take-back, one
release, one ordinary send in all.

Seat GF2 (DECISIONS.md "GF2's F2 question", pick (a)): car-store's release of that take-back - a `channel_not_taken`
row, which only the beta writes - also clears `recovery_client_id`; v0.6.26 keeps it (on every release). The two traces
are equal up to that release, at the release equal but for that one column, and what follows - the ordinary
continuation's receipt, `ambiguous_receipt` on v0.6.26 where codexsim tags every queue item, correlated on Rust - is the
named intended difference `GF2-release-clears-client-id`.
"""
from __future__ import annotations

from contextlib import closing
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile
import time
import unittest

import released
from rustdiff import core, diffs_engine, intended, reference

HERE = Path(__file__).resolve().parent
RECORD = diffs_engine.RECORD
T1, RESET = diffs_engine.T1, diffs_engine.RESET
enginerun = diffs_engine.enginerun
channelrun = diffs_engine.load(HERE / "channelrun.py", "rustdiff_channelrun")

SCRIPT = r'''
import importlib.util, sys
loaded = importlib.util.spec_from_file_location("channelrun", sys.argv[3])
channelrun = importlib.util.module_from_spec(loaded)
loaded.loader.exec_module(channelrun)
channelrun.reference_main(sys.argv[1], sys.argv[2], sys.argv[4])
'''

# P23 answered by the script: DEFER at the first look (skip 1), NOT_CONFIRMED once - the design's E3 at core level.
VERIFY = {"wants": ["verify"], "rules": {"verify": [{"answer": "not_confirmed", "skip": 1, "times": 1}]}}


def taken_back() -> diffs_engine.Scenario:
    """Up to the take-back: one usage limit, its continuation queued in Codex and never taken, P23 at +150 s."""
    s = diffs_engine.Scenario("gf1_taken_back", plug=VERIFY)
    s.enable().backend(after_accept="queue")
    diffs_engine.ready_after_reset(s).tick().watch().adv(150).watch()
    return s


def settled(s: diffs_engine.Scenario) -> diffs_engine.Scenario:
    """After it: the settle window, the release, the ordinary continuation (taken at once), and a day of looks."""
    s.backend(after_accept="dispatch").loaded(T1)
    s.adv(1).watch().adv(298).watch().adv(1).watch()
    s.adv(1).tick().facts().watch().adv(11).tick().watch().adv(900).tick().watch().adv(86400).tick().watch()
    return s


def row(state_dir: Path) -> dict:
    with closing(sqlite3.connect("file:%s?mode=ro" % (state_dir / "state.sqlite").as_posix(), uri=True)) as db:
        db.row_factory = sqlite3.Row
        found = db.execute("SELECT * FROM interruptions WHERE thread_id=? ORDER BY detected_at", (T1,)).fetchall()
        events = db.execute("SELECT code, reason FROM events ORDER BY event_id").fetchall()
    return {"rows": [dict(each) for each in found], "events": [tuple(each) for each in events]}


def moved(source: Path, target: Path):
    """A copy of a world: the state and the Codex home, the threads' rollout paths renamed to the copy's own (the
    reader takes a rollout under its home only)."""
    shutil.copytree(source, target)
    with closing(sqlite3.connect(target / "codex-home" / "state_5.sqlite")) as db:
        db.execute("UPDATE threads SET rollout_path = replace(rollout_path, ?, ?)", (str(source), str(target)))
        db.commit()
        left = db.execute("SELECT count(*) FROM threads WHERE instr(rollout_path, ?) > 0", (str(source),)).fetchone()
    assert left == (0,), left


def sends(trace) -> int:
    return sum(1 for step in trace for call in step["calls"] if call[0] == "send")


def deletes(trace) -> int:
    return sum(1 for step in trace for call in step["calls"] if call[0] == "delete_queue")


class ChannelTakeBack(unittest.TestCase):
    def test_not_confirmed_is_taken_back_and_v0626_settles_it_as_the_beta_does(self):
        started = time.monotonic()
        with tempfile.TemporaryDirectory(prefix="rustdiff-gf1-") as scratch:
            scratch = Path(scratch)
            sim_path = diffs_engine.tag_codexsim(reference.TAG, scratch)
            codexsim = diffs_engine.load(sim_path, "rustdiff_codexsim_gf1")
            profile = scratch / "profile"
            profile.mkdir()
            prefix = taken_back()
            name, spec = prefix.done()
            whole_spec = dict(settled(taken_back()).done()[1])
            tail = settled(diffs_engine.Scenario("gf1_settled", clock=prefix.now)).done()[1]
            tail.pop("plug", None)
            harness = subprocess.Popen([str(core.binary("car-harness")), "serve"], stdin=subprocess.PIPE,
                                       stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                       env=reference.scratch_environment(profile), creationflags=core.NO_WINDOW)
            try:
                first = channelrun.part(enginerun, spec, codexsim, scratch / "beta", enginerun.RustSide,
                                        harness=harness, session=1)
                left = row(scratch / "beta" / "state")
                for copy in ("ref", "rust"):
                    moved(scratch / "beta", scratch / copy)
                ours = channelrun.part(enginerun, tail, codexsim, scratch / "rust", enginerun.RustSide,
                                       resume=first, harness=harness, session=2)
                whole = channelrun.part(enginerun, whole_spec, codexsim, scratch / "whole", enginerun.RustSide,
                                        harness=harness, session=3)
            finally:
                harness.stdin.close()
                harness.wait(timeout=60)
                os.environ.pop(enginerun.LANG, None)
            request, out = scratch / "request.json", scratch / "reference.json"
            request.write_text(json.dumps({"codexsim": str(sim_path), "parts": {
                "settled": {"spec": tail, "root": str(scratch / "ref"), "resume": first}}}), encoding="utf-8")
            source = released.package(reference.TAG)
            environment = reference.scratch_environment(profile, PYTHONPATH=str(source), TZ="UTC0")
            ran = subprocess.run(reference.command(SCRIPT, request, out, HERE / "channelrun.py", HERE / "enginerun.py",
                                                   paths=[source]),
                                 capture_output=True, env=environment, cwd=str(profile),
                                 creationflags=core.NO_WINDOW, timeout=1800)
            self.assertEqual(ran.returncode, 0, ran.stderr.decode("utf-8", "replace")[-3000:])
            theirs = json.loads(out.read_text(encoding="utf-8"))["settled"]
            self.assertNotIn("failed", theirs, theirs)
            settled_ref, settled_rust = row(scratch / "ref" / "state"), row(scratch / "rust" / "state")
            settled_whole = row(scratch / "whole" / "state")

        # The take-back as the beta writes it: one delete, the shown reason and the stored word, deleted true.
        trace = first["trace"]
        self.assertEqual(sends(trace), 1)
        self.assertEqual(deletes(trace), 1)
        asked = [call for step in trace for call in step["calls"] if call[:2] == ["plug", "verify"]]
        self.assertEqual([call[-1] for call in asked], [None, "not_confirmed"], asked)
        self.assertEqual(asked[-1][2]["now"], prefix.now)          # handed core's row with core's clock
        (taken,) = left["rows"]
        self.assertEqual((taken["state"], taken["withdraw_reason"], taken["last_error"], taken["withdraw_deleted"]),
                         ("withdrawn_unconfirmed", "not_delivered_on_open", "channel_not_taken", 1))
        self.assertIn(("withdraw", "channel_not_taken"), left["events"])

        # v0.6.26 and the beta's NULL reader take the same world up the same way, step for step, to the release; there
        # Rust gives up the try's client id (GF2), and v0.6.26 keeps it.
        column = list(settled_ref["rows"][0]).index("recovery_client_id")
        difference = diffs_engine.first_difference(theirs["trace"], ours["trace"])
        self.assertIsNotNone(difference, "the release kept the try's client id on Rust (GF2)")
        at = int(difference[0][1:difference[0].index("]")])
        self.assertIn("/state/tables/interruptions[0][%d]" % column, difference[0], difference)
        self.assertIn("release_withdrawn", json.dumps(ours["trace"][at]), "the first difference is not the release's")
        masked = [json.loads(json.dumps(trace[at])) for trace in (theirs["trace"], ours["trace"])]
        for step in masked:
            step["state"]["tables"]["interruptions"][0][column] = "<recovery_client_id>"
        again = diffs_engine.first_difference(masked[0], masked[1])
        self.assertIsNone(again, again and "at the release, besides recovery_client_id: %s" % (again,))

        def released_then(trace, end):
            client = trace[at]["state"]["tables"]["interruptions"][0][column][1]
            return {"recovery_client_id": "kept" if client else None,
                    "end": [end["state"], end["last_error"], end["attempt_count"]]}
        intended.held(self, "the take-back released, then the ordinary continuation",
                      released_then(theirs["trace"], settled_ref["rows"][0]),
                      released_then(ours["trace"], settled_rust["rows"][0]))
        # ... and as the design says: released after the window (claim refunded), then one ordinary continuation.
        self.assertIn(("release_withdrawn", "not_delivered_on_open"), settled_whole["events"],
                      json.dumps([settled_whole, [(step["op"], step["log"]) for step in whole["trace"]]])[:4000])
        self.assertIn(("release_withdrawn", "not_delivered_on_open"), settled_ref["events"],
                      json.dumps([settled_ref["events"], [(step["op"], step["log"]) for step in theirs["trace"]]])[:4000])
        self.assertEqual(sends(theirs["trace"]), 1)
        self.assertEqual(deletes(theirs["trace"]), 0)
        (done,) = settled_ref["rows"]
        self.assertIsNone(done["withdraw_reason"])
        # What the ordinary continuation then comes to on v0.6.26 (a downgrade): in codexsim's world every queue item
        # carries a client id, and v0.6.26's release keeps the first send's `recovery_client_id`, so the second send's
        # receipt is `ambiguous_receipt` - unknown, never sent again (AUDIT-v0628, 2026-12-01, seat GF1: kept).
        self.assertEqual((done["state"], done["last_error"], done["attempt_count"]),
                         ("submission_unknown", "ambiguous_receipt", 2), done)
        # The beta's own release gave it up (GF2): the ordinary continuation is correlated, never ambiguous, on Rust with
        # the NULL plug and with the plug throughout alike.
        for rows in (settled_rust["rows"], settled_whole["rows"]):
            (end,) = rows
            self.assertNotEqual(end["last_error"], "ambiguous_receipt", end)
            self.assertNotEqual(end["state"], "submission_unknown", end)

        # The beta's advanced edition throughout: one take-back, one release, two sends in all - never a third.
        self.assertEqual(sends(whole["trace"]), 2)
        self.assertEqual(deletes(whole["trace"]), 1)
        self.assertEqual(sum(1 for step in whole["trace"] for call in step["calls"] if call[:2] == ["plug", "verify"]
                             and call[-1] == "not_confirmed"), 1)
        RECORD.append("engine channel (GF1): P23 NOT_CONFIRMED taken back as not_delivered_on_open; v0.6.26 (%s) and "
                      "car-engine settle the beta's world equal over %d steps (%d send) but for GF2's release of the try's "
                      "client id and what follows it (INTENDED); whole run %d sends, %.0f s"
                      % (reference.TAG, len(theirs["trace"]), sends(theirs["trace"]), sends(whole["trace"]),
                         time.monotonic() - started))


if __name__ == "__main__":
    unittest.main()
