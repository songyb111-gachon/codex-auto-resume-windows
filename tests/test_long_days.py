"""The advanced edition's twenty-four simulated days have a workflow of their own, and a release still asks for them.

* DaysTests - long-days.yml runs exactly the days, on every push to dev and main, by hand and in a release's call; a run that
  has begun is never cut, by a newer push or by anything else.
* LookupTests - release.yml's `previous`, run on made-up lists of runs: only main's own green push run on exactly the tagged
  commit, in which the job `days` itself passed, is an answer. The days take well over an hour, so a tag put on soon after
  the push finds none, and the release runs them.
* ReleaseTests - publish waits for the days: they passed in this run, or `previous` found them. Each condition is also read
  with that part taken out, and then lets a release without them through: so it is that part which stops it."""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import textwrap
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests"))
import fastcheck  # noqa: E402
import workflow_conditions as conditions  # noqa: E402

WORKFLOWS = ROOT / ".github" / "workflows"
REPO = "songyb111-gachon/codex-auto-resume-windows"
SHA = "a" * 40
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def text(name: str) -> str:
    return (WORKFLOWS / name).read_text(encoding="utf-8")


def job(name: str, key: str) -> str:
    body = text(name).split("\njobs:\n", 1)[1]
    found = re.search(r"(?ms)^  %s:\n(.*?)(?=^  [A-Za-z0-9_-]+:\n|\Z)" % re.escape(key), body)
    assert found is not None, key
    return found.group(1)


def condition(block: str) -> str:
    return re.search(r"(?m)^    if: (.+)$", block).group(1)


class DaysTests(unittest.TestCase):
    def test_it_runs_on_every_push_to_dev_and_main_by_hand_and_for_a_release(self):
        source = text("long-days.yml")
        on = source[source.index("\non:"):source.index("\npermissions:")]
        self.assertEqual(re.findall(r"(?m)^  ([a-z_]+):", on), ["push", "workflow_dispatch", "workflow_call"])
        self.assertIn("  push:\n    branches: [main, dev]\n  workflow_dispatch:", on)
        self.assertNotIn("paths", on, "a push of any kind")
        self.assertTrue(source.startswith("name: long days\n"))
        self.assertRegex(source, r"(?m)^permissions:\n  contents: read\n")
        self.assertNotIn("secrets", source)

    def test_it_runs_the_days_and_the_run_tests_does_not(self):
        days = job("long-days.yml", "days")
        line = re.search(r"(?m)^        run: python -X utf8 tests/fastcheck\.py (.+) --keep ", days).group(1)
        self.assertEqual(line, "--edition advanced --part days")
        self.assertEqual([step.name for step in fastcheck.steps(["days"], ["advanced"], Path("keep"), False)], ["repeat_days"])
        self.assertIn("          ref: ${{ inputs.ref }}\n", days)
        self.assertEqual(condition(days), "github.repository == '%s'" % REPO)
        self.assertNotRegex(days, r"(?m)^    name:", "release.yml finds the job by its key")
        for name in ("test.yml", "rust.yml"):
            self.assertNotIn("long-days", re.sub(r"(?m)^\s*#.*$", "", text(name)))
        for line in re.findall(r"(?m)^          - \{part: [a-z-]+, runs: (.+)\}$", job("rust.yml", "fast-check")):
            self.assertFalse("--edition advanced" in line and "--part days" in line, line)

    def test_a_run_that_has_begun_is_never_cut_and_a_release_waits_for_no_push(self):
        found = re.search(r"(?m)^concurrency:\n  group: (.+)\n  cancel-in-progress: (.+)$", text("long-days.yml"))
        self.assertEqual(found.group(2), "false")
        for release, ref, group in ((None, "refs/heads/dev", "long-days-refs/heads/dev"),
                                    (None, "refs/heads/main", "long-days-refs/heads/main"),
                                    (True, "refs/tags/v1", "long-days-release-refs/tags/v1")):
            values = {"inputs.release": release, "github.ref": ref}
            self.assertEqual(re.sub(r"\$\{\{(.*?)\}\}", lambda each: str(conditions.evaluate(each.group(1), values)),
                                    found.group(1)), group)

    def test_its_word_is_said_only_when_the_days_passed(self):
        gate = job("long-days.yml", "release-gate")
        self.assertEqual(condition(gate), "github.repository == '%s' && inputs.release" % REPO)
        self.assertIn("    needs: [days]\n", gate)
        for function in ("always()", "failure()", "cancelled()", "success()"):
            self.assertNotIn(function, gate, "with none, the gate is skipped unless the days succeeded")
        self.assertIn('        run: echo "tested=true" >> "$GITHUB_OUTPUT"', gate)
        self.assertIn("        value: ${{ jobs.release-gate.outputs.tested }}\n", text("long-days.yml"))


def lookup() -> str:
    return textwrap.dedent(job("release.yml", "previous").split("        run: |\n", 1)[1].split("\n\n  #", 1)[0])


# gh's stand-in: the answers by what was asked, and `error` for a call that failed.
STAND_IN = """import json, os, subprocess
def answer(command, **options):
    assert command[:2] == ['gh', 'api'], command
    assert options['timeout'] <= 60
    answers = json.loads(os.environ['ANSWERS'])
    for asked, said in answers.items():
        if asked in command[2]:
            if said == 'error':
                raise subprocess.CalledProcessError(1, command)
            return said if isinstance(said, str) else json.dumps(said)
    raise subprocess.CalledProcessError(1, command)
subprocess.check_output = answer
"""


def found(answers: dict, script: str | None = None) -> set:
    """The outputs `previous` gives for these answers."""
    with tempfile.TemporaryDirectory() as folder:
        output = Path(folder) / "output"
        output.touch()
        env = dict(os.environ, GITHUB_OUTPUT=str(output), ANSWERS=json.dumps(answers), GITHUB_REPOSITORY=REPO, GITHUB_SHA=SHA)
        subprocess.run([sys.executable, "-"], input=STAND_IN + (script or lookup()), encoding="utf-8", check=True, env=env,
                       capture_output=True, timeout=30, creationflags=NO_WINDOW)
        return set(output.read_text(encoding="utf-8").split())


def run(file: str, **changed) -> dict:
    return {"id": 7, "head_sha": SHA, "event": "push", "head_branch": "main", "status": "completed", "conclusion": "success",
            "path": ".github/workflows/" + file, "head_repository": {"full_name": REPO}, "run_attempt": 1} | changed


class LookupTests(unittest.TestCase):
    LIST, JOBS = "workflows/long-days.yml/runs?head_sha=%s&branch=main&event=push" % SHA, "runs/7/jobs"
    PASSED = {"jobs": [{"name": "days", "conclusion": "success"}, {"name": "release-gate", "conclusion": "skipped"}]}

    def days(self, runs, jobs=None) -> bool:
        return "days=true" in found({self.LIST: runs, self.JOBS: self.PASSED if jobs is None else jobs})

    def test_main_s_green_run_on_exactly_the_tagged_commit_is_an_answer(self):
        for attempt in (1, 2):
            self.assertTrue(self.days({"workflow_runs": [run("long-days.yml", run_attempt=attempt)]}))
        self.assertTrue(self.days({"workflow_runs": [run("long-days.yml", conclusion="failure"), run("long-days.yml")]}))

    def test_anything_else_is_none(self):
        for changed in ({"head_sha": "b" * 40}, {"head_branch": "dev"}, {"event": "workflow_dispatch"}, {"event": "schedule"},
                        {"status": "in_progress", "conclusion": None}, {"status": "queued", "conclusion": None},
                        {"conclusion": "failure"}, {"conclusion": "cancelled"}, {"conclusion": "skipped"},
                        {"conclusion": "timed_out"}, {"head_repository": None}, {"head_repository": {"full_name": "other/fork"}},
                        {"path": ".github/workflows/test.yml"}, {"id": 8}):
            with self.subTest(changed):
                self.assertFalse(self.days({"workflow_runs": [run("long-days.yml", **changed)]}))
        for raw in ("error", "{", "{}", "[]", '{"workflow_runs": []}', '{"workflow_runs": [{}]}'):
            with self.subTest(raw):
                self.assertFalse(self.days(raw))

    def test_the_job_itself_must_have_passed(self):
        green = {"workflow_runs": [run("long-days.yml")]}
        for jobs in ({"jobs": []}, {"jobs": [{"name": "days", "conclusion": "skipped"}]},
                     {"jobs": [{"name": "days", "conclusion": None}]}, {"jobs": [{"name": "other", "conclusion": "success"}]},
                     {"jobs": [{"name": "days", "conclusion": "success"}, {"name": "days", "conclusion": "failure"}]},
                     "error", "{", "{}"):
            with self.subTest(jobs):
                self.assertFalse(self.days(green, jobs))

    def test_neither_answer_stands_for_the_other(self):
        days = {self.LIST: {"workflow_runs": [run("long-days.yml")]}, self.JOBS: self.PASSED}
        self.assertEqual(found(days), {"days=true"})
        tests = "workflows/test.yml/runs?head_sha=%s&branch=main&event=push" % SHA
        self.assertEqual(found(days | {tests: "error"}), {"days=true"})


class ReleaseTests(unittest.TestCase):
    PASSED = "needs.long-days.outputs.tested == 'true'"

    def values(self, **changed) -> dict:
        names = {"previous": "needs.previous.result", "found": "needs.previous.outputs.days", "days": "needs.long-days.result",
                 "tested": "needs.long-days.outputs.tested", "private": "github.event.repository.private", "cancelled": "cancelled()"}
        given = {"previous": "success", "found": "", "days": "success", "tested": "true", "private": False, "cancelled": False}
        return {names[key]: value for key, value in (given | changed).items()} | {
            "github.event_name": "push", "github.ref": "refs/tags/v1.2.3", "needs.build.result": "success",
            "needs.rustdiff.result": "skipped" if changed.get("private") else "success",
            "needs.rustdiff.outputs.tested": "" if changed.get("private") else "true"}

    def test_the_days_run_here_unless_they_were_found(self):
        call = job("release.yml", "long-days")
        self.assertIn("    needs: previous\n", call)
        self.assertIn("    uses: ./.github/workflows/long-days.yml\n    with:\n      release: true\n"
                      "      ref: ${{ github.event.inputs.ref || github.sha }}\n", call)
        self.assertRegex(call, r"(?m)^    permissions:\n      contents: read\n")
        self.assertNotIn("secrets", call)
        self.assertIn("      days: ${{ steps.lookup.outputs.days }}\n", job("release.yml", "previous"))
        for changed, runs in (({}, True), ({"found": "true"}, False), ({"previous": "failure", "found": "true"}, True),
                              ({"previous": "skipped"}, True), ({"previous": "cancelled", "found": "true"}, True),
                              ({"private": True}, False), ({"cancelled": True}, False)):
            with self.subTest(changed):
                self.assertEqual(bool(conditions.evaluate(condition(call), self.values(**changed))), runs)

    WITHOUT = ({"days": "failure", "tested": ""}, {"days": "cancelled", "tested": ""}, {"days": "skipped", "tested": ""},
               {"tested": ""}, {"tested": None}, {"days": "skipped", "previous": "failure", "found": "true", "tested": ""},
               {"days": "failure", "found": "true", "tested": ""}, {"days": "failure", "private": True, "tested": ""})

    def test_nothing_is_published_without_them(self):
        publish = job("release.yml", "publish")
        self.assertIn("    needs: [previous, build, rustdiff, long-days]\n", publish)
        asked = condition(publish)
        for changed in ({}, {"days": "skipped", "found": "true", "tested": ""}, {"days": "skipped", "private": True, "tested": ""}):
            with self.subTest(changed):
                self.assertTrue(conditions.evaluate(asked, self.values(**changed)))
        for changed in self.WITHOUT:
            with self.subTest(changed):
                self.assertFalse(conditions.evaluate(asked, self.values(**changed)))

    def test_it_is_that_part_of_the_condition_which_stops_it(self):
        asked = condition(job("release.yml", "publish"))
        without = asked[:asked.index(" && ((needs.long-days.result == 'success'")]
        self.assertNotIn("long-days", without)
        for changed in self.WITHOUT:
            with self.subTest(changed):
                self.assertTrue(conditions.evaluate(without, self.values(**changed)))
        # And the job's own look inside the run: without it a run that skipped the days would be an answer.
        looked = 'if [job["conclusion"]'
        self.assertIn(looked, lookup())
        skipped = {LookupTests.LIST: {"workflow_runs": [run("long-days.yml")]}, LookupTests.JOBS: {"jobs": []}}
        self.assertEqual(found(skipped), set())
        self.assertEqual(found(skipped, lookup().replace(looked, 'if True or [job["conclusion"]')), {"days=true"})


if __name__ == "__main__":
    unittest.main()
