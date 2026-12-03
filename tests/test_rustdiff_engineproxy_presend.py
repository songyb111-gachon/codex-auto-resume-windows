"""The scenario proxy's pre-send seam (tests/rustdiff/engineproxy.py, seat proxy5j2): a test's own `presend_problem` set
on the engine (`engine.presend_problem = lambda claim: ...`) is said to car-harness with every call (`_call`'s sync,
"presend_problem"), so car-engine asks that one in its own last look's place (car-engine
`Engine::presend_problem_replaced`) - called as the reference's dispatch calls it, `forced=True` only where forced - and
the engine's own bound method put back is its own again. Nothing here starts car-harness: the engine is made without its
constructor.

    PYTHONPATH="src;tests" python -m unittest tests.test_rustdiff_engineproxy_presend
"""
from __future__ import annotations

import unittest


def _engine():
    from rustdiff import shim
    proxy = shim.engine_proxy()
    engine = object.__new__(proxy.Engine)
    for name, value in (("options", {}), ("retiring", False), ("once_words", None), ("home_key", "")):
        object.__setattr__(engine, name, value)
    return proxy, engine


class PresendProblemSeamTests(unittest.TestCase):
    def test_none_set_none_is_asked(self):
        _proxy, engine = _engine()
        self.assertIs(engine._presend_problem_replaced(), False)

    def test_a_planted_one_argument_look_is_said_and_called_as_dispatch_calls_it(self):
        _proxy, engine = _engine()
        asked = []

        def planted(claim):
            asked.append(claim)
            return "waiting_retry", "released_before_send", 5
        engine.presend_problem = planted
        self.assertIs(engine._presend_problem_replaced(), True)
        self.assertEqual(engine._asked("engine.presend_problem", [{"key": "k"}, False]),
                         ["waiting_retry", "released_before_send", 5])
        self.assertEqual(asked, [{"key": "k"}])

    def test_forced_is_said_by_keyword_and_none_sends(self):
        _proxy, engine = _engine()
        seen = []

        def planted(claim, forced=False):
            seen.append((claim, forced))
            return None
        engine.presend_problem = planted
        self.assertIsNone(engine._asked("engine.presend_problem", [None, True]))
        self.assertEqual(seen, [(None, True)])

    def test_a_raise_is_raised(self):
        _proxy, engine = _engine()

        def broken(claim):
            raise RuntimeError("the look could not be made")
        engine.presend_problem = broken
        with self.assertRaises(RuntimeError):
            engine._asked("engine.presend_problem", [{}, False])

    def test_the_engines_own_method_put_back_is_its_own_again(self):
        proxy, engine = _engine()
        real = engine.presend_problem
        engine.presend_problem = lambda claim: None
        engine.presend_problem = real
        self.assertIs(engine._presend_problem_replaced(), False)
        other = object.__new__(proxy.Engine)
        engine.presend_problem = other.presend_problem
        self.assertIs(engine._presend_problem_replaced(), True, "another engine's own is a replacement here")


if __name__ == "__main__":
    unittest.main()
