"""No document holds a garbled character."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CONTROL = re.compile(rb"[\x00-\x08\x0b-\x1f\x7f]")


def garbled(data: bytes) -> list:
    """The lines of a document that hold a control character, a line's own end aside."""
    text = data.replace(b"\r\n", b"\n")
    return [text.count(b"\n", 0, found.start()) + 1 for found in CONTROL.finditer(text)]


class DocumentCharacterTests(unittest.TestCase):
    """A path written through a string literal can lose its backslash. The one before `rust` in `src\\advanced\\rust` became a
    carriage return in VERIFY: the reader saw `advancedust`, and git took the whole page for a binary file."""

    def test_no_document_holds_a_control_character(self):
        docs = ROOT / "docs"
        # Keep the relocated Rust records outside the original document scan.
        documents = sorted([*ROOT.glob("*.md"), *(path for path in docs.rglob("*.md")
                                                  if not path.is_relative_to(docs / "rust"))])
        self.assertIn(ROOT / "docs" / "VERIFY.md", documents)
        self.assertEqual([(path.name, line) for path in documents for line in garbled(path.read_bytes())], [])

    def test_the_check_sees_the_one_that_was_there(self):
        self.assertEqual(garbled(b"run in `rust\\` and in\r\n`src\\advanced\rust\\`\r\n"), [2])
        self.assertEqual(garbled(b"run in `rust\\` and in\r\n`src\\advanced\\rust\\`\r\n"), [])


if __name__ == "__main__":
    unittest.main()
