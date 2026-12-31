"""The current brand generator uses the published shape."""
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class ShapeTests(unittest.TestCase):
    def test_what_reads_it(self):
        source = (ROOT / "scripts/build/make_brand.py").read_text(encoding="utf-8")
        self.assertIn("from codex_auto_resume.brand import shape", source)
