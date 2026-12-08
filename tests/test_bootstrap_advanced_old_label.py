"""The bootstrap's account of the advanced data it fetches says what the advanced edition does with it since the
no-upkeep plan's NU7 (v0.6.27 beta.2; DECISIONS.md "The no-upkeep plan's questions" Q4): a valid, newer download that has
expired is kept as an 'old' label - its FAILs still narrow on the Codex in force, its PASSes lapse - while what it has
is not fresh, and is no longer only removed. The comment is the only place in the bootstrap that says what happens to the
file after it lands (the body never parses it), so a reader of scripts/bootstrap.ps1 must not be told v0.6.26's rule.
Text only: nothing runs.
"""
from __future__ import annotations

from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
BOOTSTRAP = ROOT / "scripts" / "bootstrap.ps1"


def comment() -> str:
    text = BOOTSTRAP.read_text(encoding="utf-8-sig")
    start = text.index("function Update-AdvancedCompatibilityData")
    body = text[start:text.index("#>", start)]
    return re.sub(r"\s+", " ", body)


class OldLabelCommentTests(unittest.TestCase):
    def test_the_comment_says_an_expired_newer_download_is_kept_as_old(self):
        said = comment()
        self.assertIn("valid, unexpired and newer", said, "the standard half of the rule stays named")
        self.assertRegex(said, r"keeps[^.]*expired[^.]*'old'", "NU7: an expired newer download is kept as 'old'")
        self.assertRegex(said, r"FAILs[^.]*PASSes lapse", "what an old label keeps and what lapses")

    def test_the_comment_no_longer_says_only_an_unexpired_one_is_adopted(self):
        self.assertNotIn("adopts only when it is valid, unexpired and newer", comment())


if __name__ == "__main__":
    unittest.main()
