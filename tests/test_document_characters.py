"""No document holds a garbled character, and none is a working record of the people building the project."""

from __future__ import annotations

import re
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CONTROL = re.compile(rb"[\x00-\x08\x0b-\x1f\x7f]")

# What only a working record says: the port's records' old folder, the name of one of the pieces the work was dealt into, a
# path of one computer, the plans kept outside the repository. A home directory with a made-up name is an example, not a path.
RECORD_MARKS = re.compile(r"\bdocs/rust\b"
                          r"|\bseat (?!of\b|and\b|or\b|in\b)[A-Za-z]\w*"
                          r"|\b[Dd]:[/\\]"
                          r"|\b[Cc]:[/\\]Users[/\\](?!Example|<)"
                          r"|\boutputs[/\\]plans\b", re.IGNORECASE)


def garbled(data: bytes) -> list:
    """The lines of a document that hold a control character, a line's own end aside."""
    text = data.replace(b"\r\n", b"\n")
    return [text.count(b"\n", 0, found.start()) + 1 for found in CONTROL.finditer(text)]


class DocumentCharacterTests(unittest.TestCase):
    """A path written through a string literal can lose its backslash. The one before `rust` in `src\\advanced\\rust` became a
    carriage return in VERIFY: the reader saw `advancedust`, and git took the whole page for a binary file."""

    def test_no_document_holds_a_control_character(self):
        documents = sorted([*ROOT.glob("*.md"), *(ROOT / "docs").rglob("*.md")])
        self.assertIn(ROOT / "docs" / "VERIFY.md", documents)
        self.assertEqual([(path.name, line) for path in documents for line in garbled(path.read_bytes())], [])

    def test_the_check_sees_the_one_that_was_there(self):
        self.assertEqual(garbled(b"run in `rust\\` and in\r\n`src\\advanced\rust\\`\r\n"), [2])
        self.assertEqual(garbled(b"run in `rust\\` and in\r\n`src\\advanced\\rust\\`\r\n"), [])


class WorkingRecordTests(unittest.TestCase):
    """A document is for people who use, check or contribute to the project. Five records of the Rust port, 25,000 lines of
    commands and their output, stood under docs/ for anyone to open and explained nothing to a reader."""

    def test_no_document_carries_the_marks_of_a_working_record(self):
        listed = subprocess.run(["git", "-C", str(ROOT), "ls-files", "-z", "--", "docs", "*.md"], capture_output=True,
                                check=True, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0)).stdout
        found, read = [], 0
        for name in filter(None, listed.decode("utf-8").split("\0")):
            path = ROOT / name
            try:
                text = path.read_text(encoding="utf-8")
            except (UnicodeDecodeError, FileNotFoundError):
                continue  # a picture, or a file deleted and not committed yet
            read += 1
            found += ["%s:%d %s" % (name, number, mark.group(0)) for number, line in enumerate(text.splitlines(), 1)
                      for mark in RECORD_MARKS.finditer(line)]
        self.assertGreater(read, 20, "the scan read almost nothing, so an empty list proves nothing")
        self.assertEqual(found, [], "\n" + "\n".join(found[:40]))

    def test_the_check_sees_each_mark_and_leaves_an_example_alone(self):
        for text in ("see docs/rust/NOTES.md", "## Seat alpha: what it did", "(seat S6.1)", "ran in D:/work/tree",
                     r"kept in C:\Users\someone\notes", "outputs/plans/NOTES.md"):
            with self.subTest(text):
                self.assertTrue(RECORD_MARKS.search(text))
        for text in (r"a path under C:\Users\Example User\ has a space", "src/rust/crates", "a seat of its own", "the seats"):
            with self.subTest(text):
                self.assertIsNone(RECORD_MARKS.search(text))


if __name__ == "__main__":
    unittest.main()
