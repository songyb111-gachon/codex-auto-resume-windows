"""The advanced proxy's ledger has no row for a file D8 retired (Integration 14, item l).

S7.3d2 retired the Python version card (D8, the maintainer's Q1 (a)): `src/advanced/gui/AdvancedPythons.cs` and the six
`src/advanced/tests/test_advanced_python_*` files left this tree. The reference tag still has them, so
`tests/rustdiff/advproxy/ledger.py` listed them as waiting (for S6.2a, S7.3b or "retired") - rows for a subject the Rust
edition does not have and no seat will unlock. `ledger.RETIRED_D8` drops them: the list is exactly the tag's
test_advanced_python_* files, none of them is in this tree, none has a row, and every other file of the tag still has one.
"""
from __future__ import annotations

import importlib.util
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / "tests")]
TAG = "v0.6.26"


def _ledger():
    spec = importlib.util.spec_from_file_location("rustdiff_advproxy_ledger_retired",
                                                  ROOT / "tests" / "rustdiff" / "advproxy" / "ledger.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class RetiredRowsTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.ledger = _ledger()
        cls.tag_files = sorted(name for name in cls.ledger.advledger.files(TAG) if name.startswith("test_"))
        cls.rows = cls.ledger.rows(TAG)

    def test_the_list_is_the_tags_python_card_files_and_this_tree_has_none_of_them(self):
        tags = sorted(name for name in self.tag_files if name.startswith("test_advanced_python_"))
        self.assertEqual(sorted(self.ledger.RETIRED_D8), tags)
        here = sorted(path.name for path in (ROOT / "src" / "advanced" / "tests").glob("test_advanced_python_*.py"))
        self.assertEqual(here, [], "a retired file came back: its row with it")

    def test_no_retired_file_has_a_row_and_every_other_one_does(self):
        listed = [row["file"] for row in self.rows]
        self.assertEqual(sorted(set(listed) & set(self.ledger.RETIRED_D8)), [])
        self.assertEqual(sorted(listed), [name for name in self.tag_files if name not in self.ledger.RETIRED_D8])

    def test_no_green_or_waiting_entry_names_a_retired_file(self):
        named = set(self.ledger.GREEN) | set(self.ledger.RUN_WAITS) | set(self.ledger.NO_CODE)
        self.assertEqual(sorted(named & set(self.ledger.RETIRED_D8)), [])


if __name__ == "__main__":
    unittest.main()
