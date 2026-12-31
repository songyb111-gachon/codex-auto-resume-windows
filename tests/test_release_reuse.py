"""Run the release's lookup with a local answer and exercise both paths through its gates.

The path without an answer is the usual one: a promotion changes only documents, so main's push has a short run and the
release does everything itself. The other is taken only where main's own push had a whole run."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import textwrap
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import workflow_conditions as conditions

WORKFLOWS = Path(__file__).resolve().parents[1] / ".github/workflows"
REPO = "songyb111-gachon/codex-auto-resume-windows"
SHA = "a" * 40


def job(file, name):
    source = (WORKFLOWS / file).read_text(encoding="utf-8")
    body = source.split("\n  " + name + ":\n", 1)[1]
    return re.split(r"(?m)^  \S", body, 1)[0]


def runs(block, values):
    return bool(conditions.evaluate(re.search(r"(?m)^    if: (.+)$", block)[1], values))


class ReuseTests(unittest.TestCase):
    def test_only_a_completed_push_to_this_main_at_the_tag_counts(self):
        lookup = job("release.yml", "previous")
        self.assertIn("    permissions:\n      actions: read\n", lookup)
        self.assertIn("        shell: python", lookup)
        self.assertIn("          GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}", lookup)
        self.assertNotIn("write", lookup.split("    steps:")[0])
        self.assertNotIn("checkout", lookup)
        self.assertIn("      reuse: ${{ steps.lookup.outputs.reuse }}", lookup)
        self.assertIn("        continue-on-error: true", lookup)
        script = textwrap.dedent(lookup.split("        run: |\n", 1)[1])
        good = dict(id=7, head_sha=SHA, event="push", head_branch="main", status="completed", conclusion="success",
                    path=".github/workflows/test.yml", head_repository={"full_name": REPO}, run_attempt=2)
        prefix = """import subprocess, os
def answer(command, **options):
    repo, sha = os.environ['GITHUB_REPOSITORY'], os.environ['GITHUB_SHA']
    assert command[:2] == ['gh', 'api']
    if '/long-days.yml/runs?' in command[2]:
        raise subprocess.CalledProcessError(1, command)     # its own question (tests/test_long_days.py)
    if '/actions/runs/7/jobs?' in command[2]:
        return os.environ['JOBS']
    assert command[2].startswith(f'repos/{repo}/actions/workflows/test.yml/runs?')
    assert all(field in command[2] for field in ('head_sha=' + sha, 'branch=main', 'event=push'))
    if os.environ['ANSWER'] == 'error':
        raise subprocess.CalledProcessError(1, command)
    return os.environ['ANSWER']
subprocess.check_output = answer
"""

        whole = json.dumps({"jobs": [{"name": "whole run", "conclusion": "success"}, {"name": "documents only", "conclusion": "skipped"}]})

        def accepts(raw, jobs=whole, script=script):
            with tempfile.TemporaryDirectory() as folder:
                output = Path(folder) / "output"
                output.touch()
                env = dict(os.environ, GITHUB_OUTPUT=str(output), ANSWER=raw, JOBS=jobs, GITHUB_REPOSITORY=REPO, GITHUB_SHA=SHA)
                subprocess.run([sys.executable, "-"], input=prefix + script, encoding="utf-8", errors="replace", check=True,
                               env=env, capture_output=True, timeout=30)
                return "reuse=true" in output.read_text(encoding="utf-8").splitlines()

        for attempt in (1, 2):
            self.assertTrue(accepts(json.dumps({"workflow_runs": [good | {"run_attempt": attempt}]})))
        for change in [{"head_sha": "b" * 40}, {"head_branch": "dev"},
                       {"event": "pull_request"}, {"event": "workflow_dispatch"}, {"status": "in_progress"},
                       {"conclusion": "failure"}, {"conclusion": "cancelled"}, {"head_repository": None},
                       {"head_repository": {"full_name": "other/fork"}}, {"path": ".github/workflows/rust.yml"}]:
            with self.subTest(change=change):
                self.assertFalse(accepts(json.dumps({"workflow_runs": [good | change]})))
        for raw in ["error", "{", "{}", '{"workflow_runs":[]}', '{"workflow_runs":[{}]}']:
            self.assertFalse(accepts(raw))
        # A push that changed only documents ran only the tests that read one (test.yml's `decide`): green, and not this. A
        # promotion is such a push, so this is what a release usually meets.
        green = json.dumps({"workflow_runs": [good]})
        short = json.dumps({"jobs": [{"name": "documents only", "conclusion": "success"}, {"name": "whole run", "conclusion": "skipped"}]})
        for jobs in (short, '{"jobs":[]}', "{", json.dumps({"jobs": [{"name": "whole run", "conclusion": "failure"}]})):
            self.assertFalse(accepts(green, jobs), jobs)
        # It is the look inside the run that tells them apart: with the line gone, the short run would do.
        looked = 'if [job["conclusion"]'
        self.assertEqual(script.count(looked), 1)
        self.assertTrue(accepts(green, short, script.replace(looked, 'if True or [job["conclusion"]')))

    def test_a_failed_lookup_cannot_skip_either_suite_even_with_a_stale_output(self):
        rust = job("release.yml", "rust")
        test = job("release.yml", "test")
        for block in (rust, test):
            self.assertIn("    if: ${{ !cancelled() && ", block)
        for result in ("success", "failure", "cancelled", "skipped"):
            for output in ("", "true"):
                for cancelled in (False, True):
                    values = {"needs.previous.result": result, "needs.previous.outputs.reuse": output,
                              "github.event.repository.private": False, "cancelled()": cancelled}
                    reuse = result == "success" and output == "true"
                    self.assertEqual(runs(rust, values), not cancelled)
                    self.assertEqual(runs(test, values), not cancelled and not reuse)
                    supplied = re.search(r"(?m)^      reuse: (.+)$", rust)[1]
                    self.assertEqual(conditions.evaluate(supplied, values), reuse)

    def test_dispatch_and_the_two_release_paths(self):
        lookup = job("release.yml", "previous")
        source = (WORKFLOWS / "release.yml").read_text(encoding="utf-8")
        self.assertRegex(source, r"  workflow_dispatch:\n    inputs:\n      full:\n        description: .*\n"
                                 r"        type: boolean\n        default: true")
        guard = re.search(r"(?m)^        if: (.+)$", lookup)[1]
        for full, ref, tag, wanted in [(False, "", True, True), (True, "", True, False),
                                       (False, "dev", True, False), (False, "", False, False)]:
            self.assertEqual(conditions.evaluate(guard, {"inputs.full": full, "inputs.ref": ref,
                             "github.ref": "refs/tags/v1" if tag else "refs/heads/main"}), wanted)
        rust = job("release.yml", "rust")
        self.assertIn("    needs: previous", rust)
        self.assertIn("      reuse: ${{ needs.previous.result == 'success' && needs.previous.outputs.reuse == 'true' }}", rust)
        self.assertIn("    needs: previous", job("release.yml", "test"))
        self.assertIn("    uses: ./.github/workflows/rust.yml", job("test.yml", "rust"))
        self.assertNotIn("reuse:", job("test.yml", "rust"))
        self.assertNotIn("reuse", job("release.yml", "rustdiff"))
        checks = job("rust.yml", "rust")
        self.assertIn("      - name: cargo test\n        if: ${{ !inputs.reuse && !cancelled() && ", checks)
        self.assertIn("        if: ${{ inputs.reuse && matrix.workspace == 'src/rust' && !cancelled() && "
                      "steps.flags.outcome == 'success' }}\n"
                      "        run: cargo test --locked -p car-platform --test golden", checks)
        gate = job("rust.yml", "release-gate")
        for reuse in (False, True):
            inputs = {"github.repository": REPO, "inputs.release": True, "inputs.reuse": reuse, "cancelled()": False,
                      "inputs.documents": None}
            for name in ("rust", "rust-tests", "rebuild", "package", "builds", "rust-build", "rust-core", "rust-proxy", "fast-check"):
                expected = not reuse or name not in ("fast-check", "rust-tests")
                self.assertEqual(runs(job("rust.yml", name), inputs), expected, name)
                inputs[f"needs.{name}.result"] = "success" if expected else "skipped"
            self.assertTrue(runs(gate, inputs))
            for key, value in inputs.items():
                if key.startswith("needs."):
                    for other in {"success", "skipped", "failure", "cancelled"} - {value}:
                        self.assertFalse(runs(gate, inputs | {key: other}), (key, other))
            self.assertFalse(runs(gate, inputs | {"cancelled()": True}))
            self.assertFalse(runs(gate, inputs | {"github.repository": "other/fork"}))
            self.assertFalse(runs(gate, inputs | {"inputs.release": False}))
