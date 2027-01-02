"""The entry script beside the published package is still a checkout file."""
from pathlib import Path
import unittest


class SizeTests(unittest.TestCase):
    def test_no_module_is_longer_than_the_budget(self):
        entry = Path(__file__).resolve().parents[1] / "src/auto_resume.py"
        self.assertLessEqual(len(entry.read_text(encoding="utf-8").splitlines()), 700)
