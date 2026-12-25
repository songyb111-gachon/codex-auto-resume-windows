"""Issue #83. A change of owner behind the same loaded word, and no Desktop."""
import unittest

from rustdiff import diffs_engine, intended
from rustdiff.diffs_engine_plug import Plugged, T1, ready_after_reset, script


class AgentWindowDiff(unittest.TestCase):
    def test_queue_owner(self):
        scenarios = {}
        for name in ("replacement", "pid reused", "both closed", "unknown", "same holder",
                     "Desktop takes over", "SDK changes", "same SDK"):
            s = Plugged(name, plug=script(unloaded=["to_session"])).enable()
            s.backend(after_accept="queue")
            holder = [7, 17.5, "1.2.3"] if "SDK" in name else [7, 17.5]
            s._(op="backend", attrs={"session_holder": holder})
            ready_after_reset(s, loaded=False).loaded(T1, "elsewhere").tick().adv(11).tick().watch()
            if name in ("replacement", "pid reused"):
                s._(op="backend", attrs={"session_holder": [8, 17.5] if name == "replacement" else [7, 18.5]})
            if name == "SDK changes":
                s._(op="backend", attrs={"session_holder": [7, 17.5, "1.2.4"]})
            if name == "Desktop takes over":
                s.loaded(T1, "loaded")
            if name in ("both closed", "unknown"):
                s.backend(app=None)
                s._(op="backend", attrs={"holder": {T1: "none" if name == "both closed" else "unknown"}})
            s.adv(10).watch().adv(400).watch()
            scenarios[name] = s.done()[1]

        before, after = diffs_engine.traces(scenarios)
        for name in scenarios:
            old, new = before[name], after[name]
            self.assertIsInstance(old, list, old)
            self.assertIsInstance(new, list, new)
            self.assertEqual(len(old), len(new))
            if "SDK" not in name:
                self.assertEqual(old[:-3], new[:-3])
            for trace in (old, new):
                self.assertEqual(sum(call[0] == "send" for step in trace for call in step["calls"]), 1)
                self.assertEqual(sum(call[0] == "delete_queue" for step in trace for call in step["calls"]), 1)
            self.assertEqual([c for step in old for c in step["calls"] if c[0] in ("send", "delete_queue")],
                             [c for step in new for c in step["calls"] if c[0] in ("send", "delete_queue")])
            if name == "same holder":
                self.assertEqual(old, new)
                continue
            with self.subTest(name=name):
                intended.held(self, name, self.withdrawals(old), self.withdrawals(new))

    @staticmethod
    def withdrawals(trace):
        return [[index, event[-1]] for index, step in enumerate(trace[-3:])
                for event in step["log"] if "withdrawn_unconfirmed" in event]
