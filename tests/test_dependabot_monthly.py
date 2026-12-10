"""Dependabot looks once a month and brings one pull request for the ecosystem (NO-UPKEEP-PLAN Q10, maintainer's decision).

Every ecosystem the file covers is still covered, a person still merges (tests/test_workflow_pins.py holds the file to
having no auto-merge and the artifact pair to being proposed together), and the rest of what the ecosystem proposes is
one group, so a month's updates cost one review. The file is read as text: the project is stdlib only.
"""
from __future__ import annotations

from pathlib import Path
import re
import unittest

CONFIG = Path(__file__).resolve().parents[1] / ".github" / "dependabot.yml"


def uncommented() -> str:
    return "\n".join(line for line in CONFIG.read_text(encoding="utf-8").splitlines() if not line.lstrip().startswith("#"))


class DependabotMonthlyTests(unittest.TestCase):
    def test_every_ecosystem_looks_once_a_month(self):
        text = uncommented()
        intervals = re.findall(r'^\s*interval:\s*"?([a-z]+)"?\s*$', text, re.M)
        ecosystems = re.findall(r'^\s*-\s*package-ecosystem:\s*"([^"]+)"', text, re.M)
        self.assertEqual(ecosystems, ["github-actions"], "no ecosystem or directory dropped")
        self.assertEqual(intervals, ["monthly"] * len(ecosystems))
        self.assertIn('directory: "/"', text)

    def test_what_is_not_the_artifact_pair_comes_in_one_pull_request(self):
        groups = uncommented().split("groups:", 1)[1]
        names = re.findall(r"^      ([a-z-]+):\s*$", groups, re.M)
        self.assertEqual(names, ["artifact-handoff", "actions"], "the pair first: a group takes its dependencies in order")
        catch_all = groups[groups.index("      actions:"):]
        self.assertIn('- "*"', catch_all)
        self.assertNotIn('"actions/upload-artifact"', catch_all, "the pair is not in the catch-all group")

    def test_nothing_merges_by_itself(self):
        self.assertNotIn("automerge", CONFIG.read_text(encoding="utf-8").lower())


if __name__ == "__main__":
    unittest.main()
