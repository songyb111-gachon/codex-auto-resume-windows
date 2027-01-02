"""v0.6.27 beta.2:
a label of Codex's this version does not know
- a `thread_source` or an originator no list names, met on a conversation passed over for its kind - is counted, written in
the self-check note and said in one notice.

The watch loop runs over the scripted world of `diffs_watcher_loop` (the tag's own `App` and `loop` under the bundled
3.14.10 behind refguard; car-watcher's `watchloop::run` through car-harness), the scenarios adding `passed`: the failed turns
the history passed over, which the tag's loop never asks and ignores. What the loop asks of its world, in order, is equal
for every scenario but for the one call Rust adds (`passed_over`, dropped here) and the notice it says; the exit code, the
log, the heartbeat, status.json and selfcheck.json are equal but for the note's label.

* EQUAL, everything: no passed turns; only words every list knows (`user`, `subagent`, `guardian_review`, `codex_exec`) and
  skips that are no label (`source cli`, `archived`); a turn passed over for another reason.
* INTENDED (the `NU5-unknown-label` entry): an unknown `thread_source` over two conversations, and an unknown originator the
  newer of two unknown labels - the note gains `unknown_label` {kind, word, count} and the loop says one notice, however many
  looks see it; v0.6.26 writes and says neither.
"""
from __future__ import annotations

import json
import time
from pathlib import Path

from rustdiff import core, diffs, diffs_watcher_loop as loop, intended, reference

RECORD: list[str] = []
T0 = loop.T0
LOOK = loop.wait(None, 61.0)
STOP = loop.STOP


def row(thread: str, kind: str, at: float, reason: str = "other_kind", turn: int = 1) -> dict:
    return {"thread_id": thread, "turn_id": "turn-%s-%d" % (thread, turn), "reason": reason, "kind": kind,
            "completed_at": T0 - at}


EQUAL = [
    {"name": "nu5 no passed turns", "waits": [LOOK, LOOK, STOP]},
    {"name": "nu5 known words and other skips only", "waits": [LOOK, LOOK, STOP], "passed": [
        row("a", "thread_source user", 300), row("b", "thread_source subagent", 250),
        row("c", "thread_source guardian_review", 200), row("d", "originator codex_exec", 150),
        row("e", "source cli", 100), row("f", "archived", 90), row("g", "thread_source other", 80, "unknown_conversation"),
    ]},
    {"name": "nu5 an unknown word passed over for another reason", "waits": [LOOK, STOP], "passed": [
        row("a", "thread_source brand_new", 300, "not_recovered_kind"), row("b", "originator codex_next", 200, "newer_turn"),
    ]},
]
CHANGED = [
    {"name": "nu5 an unknown thread_source over two conversations, three looks", "waits": [LOOK, LOOK, LOOK, STOP], "passed": [
        row("a", "thread_source brand_new", 300), row("b", "thread_source brand_new", 200),
        row("b", "thread_source brand_new", 100, turn=2), row("c", "thread_source user", 50),
    ]},
    {"name": "nu5 an unknown originator, the newer of two unknown labels", "waits": [LOOK, STOP], "passed": [
        row("a", "thread_source older_one", 300), row("b", "originator codex_next", 100), row("c", "originator codex_next", 90),
    ]},
]


def note(text):
    return json.loads(text) if text else None


class WatcherLabelDiff(diffs.Base):
    maxDiff = None

    def test_unknown_labels_are_counted_written_and_told_once(self):
        started = time.monotonic()
        scenarios = [dict(each, clock=T0) for each in EQUAL + CHANGED]
        base = self.profile("homes").resolve()
        listing = base / "scenarios.json"
        listing.write_text(json.dumps(scenarios), encoding="utf-8")
        made = reference.run(loop.LOOP, str(listing), str(base), profile=self.profile("reference"))
        self.assertEqual(made.returncode, 0, made.stderr[-4000:].decode("utf-8", "replace"))
        expected = json.loads(made.stdout.decode("utf-8"))
        self.assertEqual(len(expected), len(scenarios))
        said = []
        with core.Harness(reference.scratch_environment(self.profile("rust"))) as harness:
            for number, (scenario, want) in enumerate(zip(scenarios, expected)):
                home = base / ("rs-%d" % number)
                home.mkdir()
                # v0.6.30's switch for this notice is off until a person turns it on (notify_needs_you); v0.6.26 has none.
                script = dict(scenario, values=dict(want["values"], notify_needs_you=True), version=want["version"])
                _id, line = harness.call("watcher.loop", home=str(home), script=script)
                reply = json.loads(line.decode("utf-8"))
                self.assertTrue(reply["reply"].get("ok"), line[:600])
                got = reply["reply"]["value"]
                label = scenario["name"]
                self.assertEqual(want["code"], got["code"], label)
                self.assertEqual(want["lines"], got["lines"], label)
                # What the loop asked of its world: the tag's calls, and Rust's but for `passed_over` and the notice it says.
                added = [call for call in got["calls"] if call[0] == "passed_over"]
                notices = [call for call in got["calls"] if call[0] == "notice" and call[1] == "unknown_label"]
                kept = [call for call in got["calls"] if call not in added and call not in notices]
                self.assertEqual(diffs.encode(want["calls"]), diffs.encode(kept), label)
                if "passed" in scenario:
                    self.assertTrue(added, "%s: the loop never asked for the passed turns" % label)
                else:
                    self.assertFalse(added, label)
                py_files, rs_files = loop.files(Path(want["home"])), loop.files(home)
                py_note, rs_note = note(py_files["selfcheck.json"]), note(rs_files["selfcheck.json"])
                found = (rs_note or {}).pop("unknown_label", None)
                # v0.6.30: what was told is remembered over a restart, one receipt for each notice said.
                receipts = (rs_note or {}).pop("warning_receipts", [])
                self.assertEqual(len(receipts), len(notices), label)
                self.assertEqual(py_files["status.json"], rs_files["status.json"], label)
                self.assertEqual(py_files["heartbeat"], rs_files["heartbeat"], label)
                self.assertEqual(py_note, rs_note, label)
                if found is None:
                    self.assertEqual(py_files["selfcheck.json"], rs_files["selfcheck.json"], label)
                ref = {"label": None, "notices": []}
                rust = {"label": found, "notices": [[call[1], call[2], call[3]] for call in notices]}
                if found is not None:
                    said.append("%s: %s, %d notice" % (label, found, len(notices)))
                intended.held(self, label, ref, rust)
        RECORD.append("watch loop labels (NU5): %d scenarios, %d equal, %d intended; %s; %.0f s" % (
            len(scenarios), len(EQUAL), len(CHANGED), "; ".join(said), time.monotonic() - started))


if __name__ == "__main__":
    import unittest
    unittest.main()
