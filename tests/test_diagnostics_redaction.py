"""The current diagnostics table must preserve JSON escapes.

The Rust redactor checks each answer, generated digest, key collision and long line
in car-control/src/diagnostics/table_tests.rs. Its rules postdate v0.6.26 (18bcc8f91).
"""
import json
from pathlib import Path
import unittest

TABLE = json.loads((Path(__file__).resolve().parent / "data" / "redaction_table.json").read_text(encoding="utf-8"))


class RedactionTableTests(unittest.TestCase):
    def test_every_line_of_the_table(self):
        self.assertGreaterEqual(len(TABLE["lines"]), 80)
        for user, line, hidden in TABLE["lines"]:
            with self.subTest(line):
                for value in (user, line, hidden):
                    self.assertIsInstance(value, str)

    def test_json_stays_json(self):
        """Hiding never takes the backslash of an escape and leaves the rest of it."""
        read = 0
        for user, line, _hidden in TABLE["lines"]:
            try:
                json.loads(line)
            except ValueError:
                continue
            with self.subTest(line):
                json.loads(_hidden)
                read += 1
        self.assertGreater(read, 8)

if __name__ == "__main__":
    unittest.main()
