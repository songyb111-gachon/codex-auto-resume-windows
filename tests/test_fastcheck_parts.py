"""rust.yml's `fast-check` jobs are the whole fast check, each step once (v0.6.29-beta.3).

One job ran every step until its two hours were not enough. Split, a step nobody names would leave the verdict that stands in
for the 24-hour run without anyone seeing it: so the jobs' own command lines are read here and put together again."""
from __future__ import annotations

import re
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests"))
import fastcheck  # noqa: E402

RUST = ROOT / ".github" / "workflows" / "rust.yml"
# What the suites run themselves (tests/fastcheck.py's docstring).
ELSEWHERE = ("actions",)


def job() -> str:
    found = re.search(r"(?ms)^  fast-check:\n(.*?)(?=^  [a-z-]+:\n)", RUST.read_text(encoding="utf-8"))
    return found.group(1)


def asked(line: str) -> list:
    """The steps a job's options stand for, as (part, edition, name), read as fastcheck.py reads them."""
    words = line.split()
    said = {"--part": [], "--edition": []}
    for option, value in zip(words[::2], words[1::2]):
        said[option].append(value)
    every = fastcheck.steps(said["--part"] or fastcheck.PARTS, said["--edition"] or fastcheck.EDITIONS, Path("keep"), False)
    return [(step.part, step.edition, step.name) for step in every]


class FastCheckPartsTests(unittest.TestCase):
    def setUp(self):
        self.job = job()
        self.runs = dict(re.findall(r"(?m)^          - \{part: ([a-z-]+), runs: (.+)\}\s*$", self.job))

    def test_the_jobs_together_run_every_step_once(self):
        whole = fastcheck.steps([part for part in fastcheck.PARTS if part not in ELSEWHERE], fastcheck.EDITIONS, Path("keep"), False)
        together = [step for line in self.runs.values() for step in asked(line)]
        self.assertEqual(sorted(together), sorted((step.part, step.edition, step.name) for step in whole))
        self.assertEqual({part for part, _edition, _name in together} | set(ELSEWHERE), set(fastcheck.PARTS))

    def test_every_job_of_the_list_has_its_own_line_and_its_own_report(self):
        listed = re.search(r"(?m)^        part: \[([a-z, -]+)\]\s*$", self.job).group(1).split(", ")
        self.assertEqual(listed, list(self.runs))
        self.assertIn("fail-fast: false", self.job)
        self.assertEqual(re.findall(r"(?m)^        run: python .*$", self.job),
                         ['        run: python -X utf8 tests/fastcheck.py ${{ matrix.runs }} --keep "$env:RUNNER_TEMP\\fastcheck"'])
        self.assertIn("name: rust-fastcheck-${{ matrix.part }}\n", self.job)

    def test_the_release_waits_for_it(self):
        gate = RUST.read_text(encoding="utf-8").split("\n  release-gate:\n", 1)[1]
        self.assertRegex(gate, r"(?m)^    needs: \[[a-z, -]*\bfast-check\b[a-z, -]*\]\s*$")


if __name__ == "__main__":
    unittest.main()
