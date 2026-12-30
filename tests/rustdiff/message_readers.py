"""Take the messages the current writer left at every stage of a send through archived versions and back.

PYTHONPATH=tests python -X utf8 -m unittest rustdiff.message_readers

The current version writes one scratch ledger: messages returned with a wait of their own, one claimed, one at its
launch, one whose end is unknown. Each older version reads its own copy, does what its watcher would, and the current
version takes the copy over again. No message is lost, and none that may have left is offered again.
"""
from pathlib import Path
import shutil
import tempfile
import unittest

from rustdiff import advref
from rustdiff.cloud_readers import ROOT, TARGET, archive, probe

CLIENT = Path(__file__).with_suffix(".rs")
OLD = """
import sqlite3
import sys
from codex_auto_resume.config import Paths
from codex_auto_resume.domain.plug import DEFER
from codex_auto_resume_advanced.ledger import ClaimLedger
from codex_auto_resume_advanced.registry import REGISTRY
from codex_auto_resume_advanced.state import AdvancedState

NOW = 1_800_000_000.0
state = AdvancedState(Paths(sys.argv[1]), registry=REGISTRY, clock=lambda: NOW + 1000)
core = sqlite3.connect(":memory:", isolation_level=None)
core.row_factory = sqlite3.Row
core.execute("CREATE TABLE interruptions(thread_id,state,queue_id,attempt_count,submitted_at,last_claim_at)")
assert state.attach(core)
ledger = ClaimLedger(state)

def key(n):
    return str(n) * 64

def ask(n, phase, at):
    core.execute("BEGIN")
    said = ledger.record(core, {"record_id": key(n), "thread_id": "%d" % n * 8 + "-1111-4111-8111-111111111111",
                                "phase": phase}, at)
    core.execute("COMMIT")
    return said is DEFER

assert [p["words"] for p in state.prompts(pending=True)] == ["prompt 1", "prompt 2", "prompt 3"]
state.release_unlaunched_prompts(600, at=NOW + 1000)
for n in (3, 4):
    assert not ask(n, "claim", NOW + 1000), n
assert ask(1, "claim", NOW + 1000) and ask(1, "launch", NOW + 1000)
assert state.prompt_moved(key(1), "not_started", at=NOW + 1001)
assert ask(2, "claim", NOW + 1000)
assert ask(5, "claim", NOW + 1000) and ask(5, "launch", NOW + 1000)
state.chat_moved(key(5), "sent", at=NOW + 1001)
state.chat_moved(key(5), "delivered", at=NOW + 1002)
state.close()
"""


class MessageReaders(unittest.TestCase):
    def test_no_version_loses_a_message_the_current_one_left(self):
        TARGET.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=TARGET) as scratch:
            folder = Path(scratch)
            written = folder / "written"
            written.mkdir()
            client = folder / "client"
            client.mkdir()
            probe(client, ROOT, written, "write", CLIENT)
            for tag in ("v0.6.26", "v0.6.29", "v0.6.30"):
                with self.subTest(tag=tag):
                    home = folder / f"home-{tag}"
                    shutil.copytree(written, home)
                    if tag == "v0.6.26":
                        result = advref.run(OLD, str(home), profile=home, tag=tag)
                        self.assertEqual(result.returncode, 0, result.stderr)
                    else:
                        root = folder / tag
                        archive(tag, root)
                        probe(client, root, home, "older", CLIENT)
                    probe(client, ROOT, home, "again", CLIENT)
