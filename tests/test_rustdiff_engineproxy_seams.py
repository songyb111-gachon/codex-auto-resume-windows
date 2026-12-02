"""The scenario proxy's test seams (tests/rustdiff/engineproxy.py, seat proxy5f2): a test's own `_record_problem` set on
the engine is said to car-harness with every call (`_sync`'s "record_problem"), so car-engine asks that one in its own
look's place (car-engine `Engine::record_problem_replaced`) - and the engine's own bound method put back is its own again.
Nothing here starts car-harness: the engine is made without its constructor.

    PYTHONPATH="src;tests" python -m unittest tests.test_rustdiff_engineproxy_seams
"""
from __future__ import annotations

import unittest


def _engine():
    from rustdiff import shim
    proxy = shim.engine_proxy()
    engine = object.__new__(proxy.Engine)
    # What `_sync` reads, as the engine's `_open` sets it (proxy5a3's `managed`, proxy5h2's `open_store`, coreharness's
    # `policy_values` and `_loaded_cache` were added to the sync after this helper was written).
    from codex_auto_resume import managed as admin, settings as policy
    for name, value in (("options", {}), ("retiring", False), ("once_words", None), ("home_key", ""),
                        ("managed", admin.NONE), ("open_store", None), ("policy_values", policy.defaults()),
                        ("_loaded_cache", {})):
        object.__setattr__(engine, name, value)
    return proxy, engine


class RecordProblemSeamTests(unittest.TestCase):
    def test_none_set_none_is_asked(self):
        _proxy, engine = _engine()
        self.assertIs(engine._sync()["record_problem"], False)

    def test_a_planted_replacement_is_said_and_its_answer_is_what_car_engine_is_handed(self):
        from codex_auto_resume.domain.plug import RecordMove
        _proxy, engine = _engine()
        asked = []

        def planted(record, app):
            asked.append((record, app))
            return RecordMove.RELEASED, "consent", "released_before_send"
        engine._record_problem = planted
        self.assertIs(engine._sync()["record_problem"], True)
        self.assertEqual(engine._asked("engine.record_problem", [{"thread_id": "t"}, "app"]),
                         ["released", "consent", "released_before_send"])
        self.assertEqual(asked, [({"thread_id": "t"}, "app")])

    def test_a_planted_none_sends_and_a_raise_is_raised(self):
        _proxy, engine = _engine()
        engine._record_problem = lambda record, app: None
        self.assertIsNone(engine._asked("engine.record_problem", [{}, None]))

        def broken(record, app):
            raise RuntimeError("Codex's state could not be read")
        engine._record_problem = broken
        with self.assertRaises(RuntimeError):
            engine._asked("engine.record_problem", [{}, None])

    def test_the_engines_own_method_put_back_is_its_own_again(self):
        proxy, engine = _engine()
        real = engine._record_problem
        engine._record_problem = lambda record, app: None
        engine._record_problem = real
        self.assertIs(engine._sync()["record_problem"], False)
        other = object.__new__(proxy.Engine)
        engine._record_problem = other._record_problem
        self.assertIs(engine._sync()["record_problem"], True, "another engine's own is a replacement here")


if __name__ == "__main__":
    unittest.main()
