"""P12's pooled sends through the scenario proxy (seat proxy5h2): car-engine's workers send through the test's backend.

Each case runs one scenario twice in this process, on two worlds built alike (test_engine's Harness: a Store, a codexsim
home, the real LocalSource and SimBackend, one clock) with a plug that answers P12 (`partition`: 2 sends may wait for
their receipts at once) and counts at P11 what each claim carries: once with the checkout's Python Engine, whose
LaunchPool sends from Python threads, and once with car-engine through the scenario proxy (engineproxy.py), whose
workers are Rust threads asking the test's backend and worker store on Python threads of their own (car-harness
`workers.rs`, engineworkers.py). After every step the two worlds must be equal: whether it raised, every record's state,
error and counters, the engine's log, the notifications, the backend's sends (in thread order: two workers race) and
what every claim carried (CONCURRENCY for each pooled one).

The cases: two conversations pooled and accepted; pooled with an unknown fate (not sent again); and a worker store that
cannot be opened (`worker_store_unavailable`: nothing launched). Before seat proxy5h2 car-harness's backend handed no
worker send and its engine no store opener, so nothing pooled: CONCURRENCY was never carried and the first case differs.
"""
from __future__ import annotations

from pathlib import Path
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
TESTS = HERE.parent
if str(TESTS) not in sys.path:
    sys.path.insert(0, str(TESTS))

RECORD: list[str] = []
T1 = "11111111-1111-7111-8111-111111111111"
T2 = "22222222-2222-7222-8222-222222222222"
TURN = "aaaaaaaa-aaaa-7aaa-8aaa-aaaaaaaaaaaa"
# codexsim's ids are random in each world: a recovery turn is compared by whether there is one.
FIELDS = ("thread_id", "turn_id", "state", "last_error", "attempt_count", "retry_count", "withdraw_reason")


def proxy():
    from rustdiff import shim
    return shim.engine_proxy()


def pool_plug(workers):
    """A plug that answers P12 with `workers` and notes, at P11, what each claim carries."""
    from codex_auto_resume.domain.plug import DEFER, Plug, Point

    class PoolPlug(Plug):
        __slots__ = ("workers", "carried")

        def __init__(self):
            self.workers, self.carried = workers, []

        def wants(self, point):
            return point in (Point.CONCURRENCY, Point.CLAIM_LEDGER)

        def partition(self, records):
            return self.workers

        def claim_ledger(self, connection, record, now, carried):
            self.carried.append((record.get("thread_id"), sorted(str(getattr(each, "value", each)) for each in carried)))
            return DEFER

    return PoolPlug()


class World:
    """test_engine's Harness on one side: `rust` builds car-engine (the proxy) over the same objects."""

    def __init__(self, case, rust: bool, *, workers=2, opens=True):
        import test_engine
        from codex_auto_resume.codex import rollout
        from codex_auto_resume.store import Store
        for kept in ("_SPLITS", "_ASKED", "_RELISTED", "_META", "_TRIGGERS"):
            if hasattr(rollout, kept):
                getattr(rollout, kept).clear()
        temp = tempfile.TemporaryDirectory()
        case.addCleanup(temp.cleanup)
        h = self.h = test_engine.Harness(Path(temp.name) / "state")
        case.addCleanup(h.close)
        self.plug = pool_plug(workers)

        def open_store():
            if not opens:
                raise OSError("the worker's store cannot be opened here")
            return Store(h.root, check=False)
        maker = proxy().Engine if rust else type(h.engine)
        h.engine = maker(h.store, h.source, h.backend, clock=lambda: h.now, log=lambda *args: h.logs.append(args),
                         options=h.options, notify=lambda *args: h.notifications.append(args), plug=self.plug,
                         open_store=open_store)
        h.enable()

    def step(self, what):
        try:
            what(self.h)
            raised = None
        except Exception as error:
            raised = type(error).__name__
        rows = [dict({name: row.get(name) for name in FIELDS}, turn_started=row.get("recovery_turn_id") is not None)
                for row in self.h.store.all_records()]
        logs = sorted((str(entry[0]), str(entry[1])) for entry in self.h.logs)
        notes = [entry[0] for entry in self.h.notifications]
        return {"raised": raised, "rows": sorted(rows, key=lambda row: row["thread_id"]), "logs": logs, "notes": notes,
                "sends": sorted(thread for thread, _prompt in self.h.backend.send_calls),
                "carried": sorted(self.plug.carried)}


def due(outcome="accepted"):
    """Two conversations' usage-limited turns, detected, loaded, and past their reset (test_advanced_parallel's `due`)."""
    from codexsim import RESET

    def detected(h):
        for thread in (T1, T2):
            h.backend.loaded_map[thread] = "loaded"
            h.home.fail_usage(thread, TURN)
        h.tick()

    def past(h):
        h.now = RESET + 61
        h.backend.default_outcome = outcome
    return [detected, past]


class EnginePoolDiff(unittest.TestCase):
    maxDiff = None

    def run_both(self, name, steps, **world):
        traces = []
        for rust in (False, True):
            built = World(self, rust, **world)
            traces.append([built.step(each) for each in steps])
        reference, rust = traces
        for index, (want, got) in enumerate(zip(reference, rust)):
            self.assertEqual(want, got, "%s, step %d: the reference's pool and car-engine's differ" % (name, index))
        RECORD.append("engine pool: %s, %d steps equal" % (name, len(reference)))
        return reference

    def test_two_pooled_sends_each_carry_concurrency(self):
        found = self.run_both("two pooled, accepted", due() + [lambda h: h.tick(), lambda h: h.tick(advance=1)])
        self.assertEqual(found[2]["sends"], [T1, T2], "each sent once")
        self.assertEqual([carried for _thread, carried in found[2]["carried"]].count(["concurrency"]), 2,
                         "each pooled claim carried CONCURRENCY")

    def test_a_pooled_send_of_unknown_fate_is_never_sent_again(self):
        found = self.run_both("two pooled, unknown", due("unknown") + [lambda h: h.tick(), lambda h: h.tick(advance=1),
                                                                       lambda h: h.tick(advance=900)])
        self.assertEqual(found[-1]["sends"], [T1, T2], "never again")

    def test_a_worker_store_that_cannot_be_opened_launches_nothing(self):
        found = self.run_both("worker store unavailable", due() + [lambda h: h.tick(), lambda h: h.tick(advance=1)],
                              opens=False)
        self.assertEqual(found[2]["sends"], [], "nothing launched")


if __name__ == "__main__":
    unittest.main()
