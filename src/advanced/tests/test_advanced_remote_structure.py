"""Drive the edition through real store methods. The Rust proxy must not claim a recovery."""
from __future__ import annotations

import inspect
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))

import advancedcase as ac  # noqa: E402
from codex_auto_resume import control as core_control, store as core_store  # noqa: E402
from codex_auto_resume.store import claims as store_claims, plugclaims  # noqa: E402
from codex_auto_resume_advanced.control import remote  # noqa: E402

class DrivenTests(ac.AdvancedCase):
    def setUp(self):
        super().setUp()
        self.paths.ensure()
        self.layer = core_control.Control(self.paths)
        patcher = patch.object(core_control.Control, "watcher_running", return_value=True)
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_every_read_and_action_there_is_touches_no_claim(self):
        """A spy on each method of store/claims.py and store/plugclaims.py, on core's real store: pause, list, cancel,
        status and metrics never call one. Fails where any of them starts a claim."""
        touched = []
        spies = []
        for mixin in (store_claims, plugclaims):
            for _name, cls in inspect.getmembers(mixin, inspect.isclass):
                if cls.__module__ != mixin.__name__:
                    continue
                for name, function in vars(cls).items():
                    if callable(function) and not name.startswith("__"):
                        def spy(*arguments, _name=name, _function=function, **keywords):
                            touched.append(_name)
                            return _function(*arguments, **keywords)
                        spies.append(patch.object(cls, name, spy))
        self.assertGreater(len(spies), 3, "the spies found the claim methods")
        with self.layer._open() as store:
            store.set_enabled(True, 100.0)
            store.register(dict(thread_id=ac.THREAD, turn_id=ac.OTHER_THREAD, completed_at=110.0, started_at=105.0,
                                ordinal=2, interruption_id=ac.KEY, reset_at=150.0, limit_type="codex.primary",
                                uncertain=False, category="usage_limit"), 100.0)
        for each in spies:
            each.start()
            self.addCleanup(each.stop)
        document = remote.status_document(self.layer, ac.NOW)
        remote.metrics(document)
        listed = remote.pending(self.layer)
        self.assertEqual(len(listed["pending"]), 1)
        remote.pause(self.layer)
        remote.cancel(self.layer, "task 1", listed["snapshot"])
        self.assertEqual(touched, [])
        self.assertIsNotNone(core_store.Store)


if __name__ == "__main__":
    unittest.main()
