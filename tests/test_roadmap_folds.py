"""The roadmap opens on what is ahead: every version that is out waits behind one fold."""

from __future__ import annotations

import json
from pathlib import Path
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests"))

import languages  # noqa: E402
from test_korean import skip_if_generated, version_key  # noqa: E402


class RoadmapFoldTests(unittest.TestCase):

    def setUp(self):
        skip_if_generated()
        self.english = (ROOT / "docs" / "ROADMAP.md").read_text(encoding="utf-8")
        self.korean = (None if languages.english_only()
                       else (ROOT / "docs" / "ROADMAP.ko.md").read_text(encoding="utf-8"))

    def test_finished_versions_are_folded_and_the_rest_is_open(self):
        """A person who opens the roadmap sees what is ahead; what is out waits behind a fold."""
        pinned = json.loads((ROOT / "scripts" / "release.json").read_text(encoding="utf-8"))["sha256"]
        newest = max((version for version in pinned if "-" not in version), key=version_key)
        for name, text in (("ROADMAP.md", self.english), ("ROADMAP.ko.md", self.korean)):
            if text is None:
                continue
            depth, wrong, seen = 0, [], 0
            for line in text.splitlines():
                depth += line.count("<details>") - line.count("</details>")
                self.assertGreaterEqual(depth, 0, f"docs/{name} closes a fold it never opened")
                heading = re.match(r"## v(\d+\.\d+\.\d+)\b", line)
                if heading:
                    seen += 1
                    if (depth > 0) != (version_key(heading[1]) <= version_key(newest)):
                        wrong.append(heading[1])
            self.assertEqual(depth, 0, f"docs/{name} leaves a fold open")
            self.assertGreater(seen, 1)
            self.assertEqual(wrong, [], f"docs/{name}: v{newest} and every version before it belong inside the fold of "
                                        "the finished versions, a later one outside it")
            self.assertIn(f"v{newest}", next(line for line in text.splitlines() if line.startswith("<summary><b>")),
                          f"docs/{name}: the fold's title names the newest finished version")


if __name__ == "__main__":
    unittest.main()
