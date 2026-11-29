"""A capability whose `make` raises (Integration 14, item k): the watcher's log line and the capability's row after a
tick, the reference tag's on its own and car-adv's through the advanced proxy, line by line (advmake.py says how)."""
from __future__ import annotations

import unittest

from rustdiff import advmake


class AdvMakeRaisedDiff(unittest.TestCase):
    """Nine raising makes (eight classes, one chained from OSError), each its own home, on the bundled reference Python."""

    def test_the_raising_make_is_said_with_its_own_class(self):
        python, python_error, python_rc = advmake.run(False)
        rust, rust_error, rust_rc = advmake.run(True)
        self.assertEqual(python_rc, 0, python_error)
        self.assertEqual(rust_rc, 0, rust_error)
        self.assertEqual(len([line for line in python if " said " in line]), 9, "every make was asked")
        for number, (want, got) in enumerate(zip(python, rust), 1):
            self.assertEqual(want, got, "line %d" % number)
        self.assertEqual(len(python), len(rust))


if __name__ == "__main__":
    unittest.main()
