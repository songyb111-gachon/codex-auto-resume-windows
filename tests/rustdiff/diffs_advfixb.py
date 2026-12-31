"""Runtime and surface failures (advfixb.py says how) - every line through the intended differences' rails, named
by its label: the tag's old answer and car-adv's new one are entries of intended.json, every other line equal."""
from __future__ import annotations

import unittest

from rustdiff import advfixb, intended


class AdvFixbDiff(unittest.TestCase):
    """Two ticks and the surface refusals, the reference lane and the advanced proxy, on the bundled reference Python."""

    def test_the_audit_fixes_and_nothing_else(self):
        python, python_error, python_rc = advfixb.run(False)
        rust, rust_error, rust_rc = advfixb.run(True)
        self.assertEqual(python_rc, 0, python_error)
        self.assertEqual(rust_rc, 0, rust_error)
        want = [advfixb.split(line) for line in python]
        got = [advfixb.split(line) for line in rust]
        self.assertEqual([label for label, _ in want], [label for label, _ in got], "the same lines, in order")
        self.assertEqual(want[-1][0] if want else None, "END", "the scenarios ran to their end")
        answers = dict(want)
        self.assertIn("F20.follow.no-home", answers)
        self.assertFalse(answers["F20.follow.waiting"].startswith("RAISED "))
        for surface in ("status", "tray"):
            key = "F20.meter." + surface
            self.assertIn(key + ".bad", answers)
            self.assertNotEqual(answers[key + ".valid"], "null")
            self.assertFalse(answers[key + ".valid"].startswith("RAISED "))
        for (label, reference), (_, rust_said) in zip(want, got):
            intended.held(self, label, reference, rust_said)


if __name__ == "__main__":
    unittest.main()
