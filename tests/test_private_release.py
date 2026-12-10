"""The release flow runs in any repository, and the product keeps naming the public one (v0.6.27).

The pre-releases of 0.6.27 are built and published by a private repository's own run of release.yml; the final publishes
everything in the public repository. What that asks of the files:

* the release workflow names no repository: the release is made in `github.repository`, the notes link to that release's own
  assets, the tag is read against the checkout's own main (no second fetch: a private repository refuses it without the
  token that is not left on disk), and build provenance is made where a repository can have it;
* nothing in the private run needs a secret the public one lacks: the one secret is the run's own token;
* every other workflow does nothing outside the public repository;
* what the PRODUCT carries is the public repository whatever repository built it: the update check, the bootstrap's lists, the
  compatibility data, the documents inside the archive, and the Rust sources read no repository from the run.

Nothing here touches the network or GitHub.
"""
from __future__ import annotations

import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
import unittest.mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import workflow_conditions  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
WORKFLOWS = ROOT / ".github" / "workflows"
PUBLIC = "songyb111-gachon/codex-auto-resume-windows"
PUBLIC_URL = "https://github.com/" + PUBLIC
GUARD = "github.repository == '%s'" % PUBLIC
PRIVATE = "someone-else/private-prereleases"


def _load(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def _text(name: str) -> str:
    return (WORKFLOWS / name).read_text(encoding="utf-8").replace("\r\n", "\n")


def _jobs(name: str) -> dict:
    """{job name: its text} of a workflow, read as text."""
    source = _text(name)
    body = source.split("\njobs:\n", 1)[1]
    return {found.group(1): found.group(2)
            for found in re.finditer(r"^  ([A-Za-z0-9_-]+):\n(.*?)(?=^  [A-Za-z0-9_-]+:\n|\Z)", body, re.M | re.S)}


def _condition(job: str):
    """The job's own `if`, folded onto one line, or None."""
    found = re.search(r"^    if: (>-\n(?:      .*\n)+|.*\n)", job, re.M)
    return None if found is None else " ".join(found.group(1).replace(">-", "").split())


def _step(workflow: str, name: str) -> str:
    found = re.search(r"      - name: %s\n(.*?)(?=\n      - |\n      #|\Z)" % re.escape(name), workflow, re.S)
    assert found is not None, "no step %r" % name
    return found.group(1)


class NotesLinkToTheirOwnRepositoryTests(unittest.TestCase):
    def setUp(self):
        self.notes = _load("release_notes_private", ROOT / "build" / "release_notes.py")
        self.changelog = (ROOT / "docs" / "CHANGELOG.md").read_text(encoding="utf-8")
        self.version = json.loads((ROOT / ".codex-plugin" / "plugin.json").read_text(encoding="utf-8"))["version"]

    def test_without_a_repository_the_links_are_the_public_ones_as_before(self):
        block = self.notes.download_block("0.6.27-alpha")
        self.assertEqual(block.count(PUBLIC_URL), 3)
        self.assertEqual(self.notes.REPO, PUBLIC_URL)

    def test_with_a_repository_every_link_of_the_block_is_that_repositorys(self):
        block = self.notes.download_block("v0.6.27-alpha", PRIVATE)
        self.assertNotIn("songyb111", block)
        self.assertEqual(block.count("https://github.com/%s/" % PRIVATE), 3)
        setup = _load("make_setup_private", ROOT / "build" / "make_setup.py")
        for edition in ("standard", "advanced"):
            self.assertIn("(https://github.com/%s/releases/download/v0.6.27-alpha/%s)"
                          % (PRIVATE, setup.setup_name(edition, "0.6.27-alpha")), block)

    def test_the_rest_of_the_notes_is_the_same_in_any_repository(self):
        public = self.notes.notes(self.changelog, self.version)
        private = self.notes.notes(self.changelog, self.version, PRIVATE)
        self.assertEqual(public.split("\n", 2)[2], private.split("\n", 2)[2])

    def test_a_value_that_is_not_owner_slash_name_is_refused(self):
        for bad in ("", "owner", "owner/", "/name", "a/b/c", "a b/c", "a/b c", "a/b)](https://example.invalid", "a/b\n",
                    "a/..", "-a/b", "a/b#x", "a/b?x", "a\\b", "http://x/y", "a/b‮"):
            with self.subTest(bad=bad):
                with self.assertRaises(ValueError):
                    self.notes.download_block(self.version, bad)
                with self.assertRaises(ValueError):
                    self.notes.notes(self.changelog, self.version, bad)

    def _run(self, *extra):
        return subprocess.run([sys.executable, str(ROOT / "build" / "release_notes.py"), self.version, *extra],
                              capture_output=True, text=True, encoding="utf-8", cwd=str(ROOT),
                              env=dict(os.environ, GITHUB_REPOSITORY="not/consulted"))

    def test_the_command_takes_the_repository_from_its_flag_only(self):
        with_flag = self._run("--repository", PRIVATE)
        self.assertEqual(with_flag.returncode, 0, with_flag.stderr)
        self.assertIn("https://github.com/%s/releases/download/v%s/" % (PRIVATE, self.version), with_flag.stdout)
        # The run's environment is the workflow's to pass on (--repository "$env:REPOSITORY"); the script reads none, so
        # a build on a developer's machine that happens to have it set writes the public notes.
        without = self._run()
        self.assertEqual(without.returncode, 0, without.stderr)
        self.assertIn(PUBLIC_URL + "/releases/download/", without.stdout)
        self.assertNotIn("not/consulted", without.stdout)

    def test_the_command_refuses_a_malformed_repository(self):
        done = self._run("--repository", "a/b)](x")
        self.assertNotEqual(done.returncode, 0)
        self.assertEqual(done.stdout, "")

    def test_the_title_does_not_depend_on_the_repository(self):
        self.assertEqual(self._run("--title").stdout, self._run("--title", "--repository", PRIVATE).stdout)


class NotesWithNoRepositoryAreTheReferenceTagsTests(unittest.TestCase):
    """The port rule for the one script that changed: asked for no repository, it writes what v0.6.26's wrote."""

    TAG = "v0.6.26"

    def _git(self, *args):
        return subprocess.run(["git", *args], cwd=str(ROOT), capture_output=True, encoding="utf-8", errors="replace")

    def test_every_entry_of_the_tags_changelog_gives_the_tags_notes(self):
        script = self._git("show", "%s:build/release_notes.py" % self.TAG)
        log = self._git("show", "%s:docs/CHANGELOG.md" % self.TAG)
        if script.returncode != 0 or log.returncode != 0:
            self.fail("%s is not here (CI fetches the tags, fetch-depth: 0): %s" % (self.TAG, script.stderr or log.stderr))
        # The tag's script, run as the file it was: its imports and its root are this tree's build/ folder.
        namespace = {"__name__": "release_notes_tag", "__file__": str(ROOT / "build" / "release_notes.py")}
        sys.modules.pop("release_notes_tag", None)
        exec(compile(script.stdout, str(ROOT / "build" / "release_notes.py"), "exec"), namespace)
        current = _load("release_notes_current", ROOT / "build" / "release_notes.py")
        versions = re.findall(r"(?m)^## v(\d+\.\d+\.\d+(?:-[\w.]+)?)\b", log.stdout)
        self.assertGreater(len(versions), 50)
        compared = 0
        for version in versions:
            with self.subTest(version=version):
                try:
                    old = namespace["notes"](log.stdout, version)
                except (ValueError, SystemExit) as refused:
                    # A body the tag's rules refuse is refused now with the same words.
                    with self.assertRaises(type(refused)) as caught:
                        current.notes(log.stdout, version)
                    self.assertEqual(str(caught.exception), str(refused))
                    continue
                self.assertEqual(current.notes(log.stdout, version), old)
                compared += 1
        self.assertGreater(compared, 40)


class ReleaseWorkflowNamesNoRepositoryTests(unittest.TestCase):
    def setUp(self):
        self.source = _text("release.yml")
        self.jobs = _jobs("release.yml")

    def test_no_repository_is_written_in_it(self):
        self.assertNotIn("songyb111", self.source)
        self.assertNotRegex(self.source, r"github\.com/[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+")
        self.assertNotRegex(self.source, r"api\.github\.com/repos")

    def test_the_release_is_made_in_the_repository_the_run_is_in(self):
        self.assertIn("GH_REPO: ${{ github.repository }}", self.jobs["publish"])
        for command in ("gh release view", "gh release create"):
            self.assertIn(command, self.jobs["publish"])
        self.assertNotRegex(self.jobs["publish"], r"--repo\b")
        self.assertNotRegex(self.jobs["publish"], r"gh (release|attestation) [^\n]*--repo")

    def test_the_notes_are_made_for_the_repository_the_run_is_in(self):
        step = _step(self.jobs["build"], "Extract the release notes")
        self.assertIn("REPOSITORY: ${{ github.repository }}", step)
        self.assertIn('--repository "$env:REPOSITORY"', step)
        # Only the notes carry it: the archives, setup programs and title are what they are in any repository.
        for name in ("Build the release archive", "Build the advanced edition's release archive",
                     "Check the setup program carries the archive and is reproducible",
                     "Take the release title from the entry"):
            with self.subTest(step=name):
                self.assertNotIn("repository", _step(self.jobs["build"], name).lower())

    def test_the_tags_fetch_carries_the_jobs_own_token_in_gits_environment_only(self):
        # v0.6.26's fetch line, kept (the tag's tests/test_build_tooling_audit.py reads it): a checkout that leaves no token
        # cannot fetch from a private repository, so the job's own read-only token goes to this one git command through
        # GIT_CONFIG_* - never into .git/config, never a secret (the build job reads none).
        step = _step(self.jobs["build"], "Refuse a tag that is not on main")
        self.assertIn("git fetch --no-tags origin main\n", step)
        self.assertIn("git merge-base --is-ancestor HEAD FETCH_HEAD", step)
        self.assertIn("FETCH_TOKEN: ${{ github.token }}", step)
        self.assertIn('export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0="http.https://github.com/.extraheader" '
                      'GIT_CONFIG_VALUE_0="$header"', step)
        self.assertIn("""header="AUTHORIZATION: basic $(printf 'x-access-token:%s' "$FETCH_TOKEN" | base64 -w0)\"""", step)
        self.assertIn('echo "::add-mask::$header"', step)
        self.assertLess(step.index("export GIT_CONFIG_COUNT"), step.index("git fetch"))
        self.assertNotIn("git config", step)
        self.assertNotIn("secrets.", self.jobs["build"])
        self.assertIn("fetch-depth: 0", self.jobs["build"].split("Refuse a tag that is not on main")[0])
        self.assertEqual(self.source.count("persist-credentials: false"), self.source.count("actions/checkout@"))
        # The only fetch of the workflow, and the only use of the token outside the publish job.
        self.assertEqual(self.source.count("git fetch"), 1)
        for name, block in self.jobs.items():
            with self.subTest(job=name):
                self.assertNotIn("git ls-remote", block)
                if name != "build":
                    self.assertNotIn("git fetch", block)
                    self.assertNotIn("github.token", block)

    def test_the_one_secret_is_the_runs_own_token(self):
        self.assertEqual(set(re.findall(r"secrets\.([A-Za-z0-9_]+)", self.source)), {"GITHUB_TOKEN"})
        self.assertEqual(set(re.findall(r"\bvars\.([A-Za-z0-9_]+)", self.source)), {"ATTEST_PRIVATE"})
        # And every action is GitHub's own, so a repository that allows only those runs it.
        # The one other is this repository's own rust.yml, called as the release's test gate (seat relrust), whose actions
        # are GitHub's own too.
        for used in re.findall(r"uses: (\S+)", self.source):
            if used == "./.github/workflows/rust.yml":
                for inner in re.findall(r"uses: (\S+)", _text("rust.yml")):
                    self.assertTrue(inner.startswith("actions/"), inner)
                continue
            self.assertTrue(used.startswith("actions/"), used)

    def test_no_job_but_the_publish_job_has_a_token_that_writes(self):
        for name in ("rust", "test", "build"):
            with self.subTest(job=name):
                self.assertIn("    permissions:\n      contents: read\n", self.jobs[name])
                self.assertNotRegex(self.jobs[name], r"(?m)^\s+[a-z-]+: write\s*$")
        self.assertIn("contents: write", self.jobs["publish"])
        self.assertIn("attestations: write", self.jobs["publish"])

    def test_build_provenance_is_made_in_a_public_repository_always_and_in_a_private_one_by_a_variable(self):
        step = _step(self.jobs["publish"], "Attest the archives")
        self.assertIn("if: ${{ github.event.repository.private != true || vars.ATTEST_PRIVATE == 'true' }}", step)
        for subject in ("STANDARD_ZIP", "ADVANCED_ZIP", "STANDARD_SETUP", "ADVANCED_SETUP"):
            self.assertIn("${{ env.%s }}" % subject, step)

    def test_the_condition_attests_where_it_must_and_not_where_it_cannot(self):
        """The `if` as the runner reads it, for the four cases a run can be in."""
        step = _step(self.jobs["publish"], "Attest the archives")
        condition = re.search(r"if: \$\{\{ (.*) \}\}", step).group(1)
        # Read by tests/workflow_conditions.py, not run as code (test_listing_scan: no code file may call eval).
        for private, variable, attests in ((False, "", True), (False, "false", True), (True, "", False),
                                           (True, "false", False), (True, "true", True)):
            with self.subTest(private=private, variable=variable):
                values = {"github.event.repository.private": private, "vars.ATTEST_PRIVATE": variable}
                self.assertEqual(workflow_conditions.evaluate(condition, values), attests)
        # The step that says it did not attest runs exactly when that one does not.
        said = _step(self.jobs["publish"], "Say when the release goes out without build provenance")
        self.assertIn("if: ${{ github.event.repository.private == true && vars.ATTEST_PRIVATE != 'true' }}", said)
        self.assertIn("GITHUB_STEP_SUMMARY", said)

    def test_the_release_is_published_after_the_attestation_step_and_never_gated_on_it(self):
        publish = self.jobs["publish"]
        self.assertLess(publish.index("Attest the archives"), publish.index("Publish the GitHub release"))
        self.assertNotIn("if:", _step(publish, "Publish the GitHub release"))

    def test_a_pre_release_still_never_becomes_the_latest_release(self):
        self.assertIn('prerelease=(--prerelease --latest=false)', self.jobs["publish"])

    def test_it_is_still_a_tag_push_only(self):
        self.assertIn("if: github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')", self.jobs["publish"])


class EveryOtherWorkflowStaysInThePublicRepositoryTests(unittest.TestCase):
    GUARDED = ["community-file.yml", "community-report.yml", "durations.yml", "ko-watch.yml", "rerun-once.yml",
               "rust-durations.yml", "rust.yml", "sync-ko.yml"]
    # Turned off in the private repository's own settings instead (the maintainer, 2026-11-29, DECISIONS.md "Gate check 2 and
    # the tag's edited tests", Q5: the main session disables it with gh when that repository is made), so the file keeps
    # v0.6.26's shape and the tag's tests/test_split_runs.py reads it unedited.
    DISABLED = ["test.yml"]
    TAG = "v0.6.26"
    # The one thing test.yml adds to the tag's text (the main session, 2026-11-29, for seat ui4's make_gui): the MCP launcher
    # make_gui.ps1 places, restored from the cache or built before the suite, in each of its two jobs.
    ADDED = ("Restore the MCP launcher make_gui places", "Build the MCP launcher make_gui places where the cache has none")

    # What test.yml changes in the tag's text by a later decision: onewindowpython (2026-12-08, the maintainer: "하나로
    # 줄이자"; tests/tag_amendments.json's decision of that name) runs the window modules on Python 3.13 alone - the matrix's
    # comments and exclude, PARTS, WINDOW_MODULES, the run line's --window-modules and the comment above that step. Each
    # entry is (the tag's text, test.yml's text) with a line of context on each side; the comparison puts each back, found
    # exactly once, so any other edit to test.yml still fails it. The last four: maintainerword (2026-12-08, the
    # maintainer: "owner" -> "maintainer", wording only; tests/tag_amendments.json's decision of that name) in four
    # comments that name the maintainer.
    AMENDED = (
        ('    # the 37 a run may take.\n'
         '    strategy:\n',
         '    # the 37 a run may take.\n'
         '    #\n'
         '    # The window modules on Python 3.13 alone (2026-12-08, the maintainer: "하나로 줄이자" - one Pytho'
         'n per edition for them).\n'
         '    # A window module is a test file every test of which needs the settings window compiled (tes'
         'ts/data/window_modules.json,\n'
         '    # held exact by tests/test_window_modules.py through tests/windowscan.py): the window is C#,'
         ' compiled by the in-box csc\n'
         '    # into the same bytes whichever Python runs the test, and the product has no Python since th'
         'e Rust core. So 3.13, the\n'
         "    # quick run's Python, runs each edition's whole lane (`--window-modules with`), and 3.14 and"
         ' 3.15 deal only the rest\n'
         '    # (`--window-modules without`); every test id still runs at least once in each edition, and '
         'every module with a test\n'
         '    # that does not need the window still runs on all three (scripts/test_parts.py --check prove'
         's both shapes). By\n'
         '    # tests/data/durations.json as run 47821199258 left it, the window modules are 1833 s of the'
         " standard lane's 10172 s and\n"
         "    # 2715 s of the advanced lane's 13053 s. The longest part of a run stays the standard lane's"
         ' on 3.13 (4 parts, 2544 s):\n'
         '    # without its window modules the standard lane in 4 parts is 2086 s (in 3, 2781 s - longer t'
         'han that, so it keeps 4),\n'
         '    # and the advanced lane in 5 parts is 2068 s (in 4, 2586 s), so 3.14 and 3.15 run the advanc'
         'ed lane in 5 parts, not 6.\n'
         '    # A dev run is 10 + 9 + 9 + 6 = 34 jobs, and about 9100 suite-seconds (152 job-minutes) fewe'
         'r.\n'
         '    strategy:\n'),
        ('        edition: [standard, advanced]\n'
         "        # The longest lane's parts; PARTS below is this list for the advanced lane and two fewer"
         ' for the\n'
         "        # standard, whose parts 5 and 6 are excluded. tests/test_split_runs.py holds each lane's"
         ' list (this one\n'
         '        # without what is excluded) to 1..its PARTS, so no part of a lane can be dropped by chan'
         'ging one of them.\n'
         '        part: [1, 2, 3, 4, 5, 6]\n',
         '        edition: [standard, advanced]\n'
         "        # The longest lane's parts; PARTS below is this list for the advanced lane on 3.13 and f"
         'ewer for the others,\n'
         "        # whose parts above their PARTS are excluded. tests/test_split_runs.py holds each lane's"
         ' list on each Python (this\n'
         '        # one without what is excluded) to 1..its PARTS, so no part of a lane can be dropped by '
         'changing one of them.\n'
         '        part: [1, 2, 3, 4, 5, 6]\n'),
        ('        part: [1, 2, 3, 4, 5, 6]\n'
         '        # The standard lane has no parts 5 and 6 (see its four parts above). A quick run (workfl'
         'ow_dispatch input\n'
         '        # `quick`) keeps 3.13 alone: 3.14 and 3.15 are excluded as well. Without the input only '
         'the standard\n'
         '        # parts 5 and 6 are.\n'
         '        exclude: \'${{ fromJSON(inputs.quick && \'\'[{"python-version":"3.14"},{"python-version":"3'
         '.15"},{"edition":"standard","part":5},{"edition":"standard","part":6}]\'\' || \'\'[{"edition":"stand'
         'ard","part":5},{"edition":"standard","part":6}]\'\') }}\'\n'
         '        # There is no `include` block and no experimental lane: the newest Python released is a '
         'blocking lane\n',
         '        part: [1, 2, 3, 4, 5, 6]\n'
         '        # The standard lane has no parts 5 and 6 (see its four parts above), and the advanced la'
         'ne on 3.14 and 3.15 no\n'
         '        # part 6 (its five parts without the window modules, above). A quick run (workflow_dispa'
         'tch input `quick`) keeps\n'
         '        # 3.13 alone: 3.14 and 3.15 are excluded as well. Without the input only those parts are'
         '.\n'
         '        exclude: \'${{ fromJSON(inputs.quick && \'\'[{"python-version":"3.14"},{"python-version":"3'
         '.15"},{"edition":"standard","part":5},{"edition":"standard","part":6}]\'\' || \'\'[{"edition":"stand'
         'ard","part":5},{"edition":"standard","part":6},{"python-version":"3.14","edition":"advanced","pa'
         'rt":6},{"python-version":"3.15","edition":"advanced","part":6}]\'\') }}\'\n'
         '        # There is no `include` block and no experimental lane: the newest Python released is a '
         'blocking lane\n'),
        ('        # next step to keep.\n'
         '        shell: pwsh\n',
         '        # next step to keep.\n'
         '        #\n'
         '        # --window-modules: 3.13 runs the whole lane (with), 3.14 and 3.15 the lane less its win'
         'dow modules (without) -\n'
         "        # the matrix's comment says why. So a window module's seconds come from the 3.13 jobs al"
         'one; --merge-seconds takes\n'
         "        # each file's median over the jobs that timed it, and keeps the figure of a file no job "
         'timed.\n'
         '        shell: pwsh\n'),
        ('          PART: ${{ matrix.part }}\n'
         "          # The standard lane's four parts and the advanced lane's six (the matrix's `exclude`)."
         '\n'
         "          PARTS: ${{ matrix.edition == 'standard' && '4' || '6' }}\n"
         '        run: python scripts/test_parts.py --lane $env:CODEX_AR_EDITION --part "$env:PART/$env:PA'
         'RTS" -v --annotate --seconds "$env:RUNNER_TEMP\\seconds.json"\n'
         '\n',
         '          PART: ${{ matrix.part }}\n'
         "          # On 3.13 the standard lane's four parts and the advanced lane's six; on 3.14 and 3.15"
         ', without the window\n'
         "          # modules, four and five (the matrix's `exclude`).\n"
         "          PARTS: ${{ matrix.python-version == '3.13' && (matrix.edition == 'standard' && '4' || "
         "'6') || (matrix.edition == 'standard' && '4' || '5') }}\n"
         "          # The window modules on the quick run's Python alone (the matrix's comment).\n"
         "          WINDOW_MODULES: ${{ matrix.python-version == '3.13' && 'with' || 'without' }}\n"
         '        run: python scripts/test_parts.py --lane $env:CODEX_AR_EDITION --part "$env:PART/$env:PA'
         'RTS" --window-modules $env:WINDOW_MODULES -v --annotate --seconds "$env:RUNNER_TEMP\\seconds.json'
         '"\n'
         '\n'),
        ('    #\n'
         '    # Four standard parts and six advanced (2026-10-24). The owner dropped Python 3.12 from CI and k'
         'ept 3.13 and\n'
         "    # 3.14 blocking and 3.15 advisory, which frees the 8 jobs of 3.12's lanes; the jobs freed went t"
         'o more\n',
         '    #\n'
         '    # Four standard parts and six advanced (2026-10-24). The maintainer dropped Python 3.12 from CI '
         'and kept 3.13 and\n'
         "    # 3.14 blocking and 3.15 advisory, which frees the 8 jobs of 3.12's lanes; the jobs freed went t"
         'o more\n'),
        ('    #\n'
         '    # Python 3.15 is a blocking lane (2026-10-31, the owner: the CI for source runs must run the new'
         'est Python;\n'
         '    # asked how, "only the newest line required"), no longer the advisory one. The job count stays 3'
         '6: 4 standard\n',
         '    #\n'
         '    # Python 3.15 is a blocking lane (2026-10-31, the maintainer: the CI for source runs must run th'
         'e newest Python;\n'
         '    # asked how, "only the newest line required"), no longer the advisory one. The job count stays 3'
         '6: 4 standard\n'),
        ('        with:\n'
         '          # Every lane runs the newest release of its line (the owner, 2026-10-31: the CI always on '
         'the newest, the\n'
         '          # bundle pinned until we move it): check-latest looks past whatever the runner image cache'
         'd. The Python a\n',
         '        with:\n'
         '          # Every lane runs the newest release of its line (the maintainer, 2026-10-31: the CI alway'
         's on the newest, the\n'
         '          # bundle pinned until we move it): check-latest looks past whatever the runner image cache'
         'd. The Python a\n'),
        ("          # The release's own Python, to the patch: this job is the release lane on main's tree, so "
         'it runs what\n'
         "          # release.yml runs (the owner, 2026-10-31: main the same as the release); the test job's l"
         'anes take the newest.\n'
         '          python-version: "3.14.10"\n',
         "          # The release's own Python, to the patch: this job is the release lane on main's tree, so "
         'it runs what\n'
         '          # release.yml runs (the maintainer, 2026-10-31: main the same as the release); the test jo'
         "b's lanes take the newest.\n"
         '          python-version: "3.14.10"\n'),
    )

    @staticmethod
    def _without_amended(text: str, blocks) -> str:
        """`text` with each block's text put back to the tag's: refused unless each is found exactly once."""
        for old, new in blocks:
            count = text.count(new)
            if count != 1:
                raise AssertionError("an amended block of test.yml is there %d times, not once: %r" % (count, new[:160]))
            text = text.replace(new, old)
        return text

    def _tag_text(self, name: str) -> str:
        tag = subprocess.run(["git", "show", "%s:.github/workflows/%s" % (self.TAG, name)], cwd=str(ROOT),
                             capture_output=True, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        if tag.returncode != 0:
            self.fail("%s is not here (CI fetches the tags, fetch-depth: 0)" % self.TAG)
        return tag.stdout.decode("utf-8").replace("\r\n", "\n")

    def _as_the_tag(self, text: str):
        return self._without_added(self._without_amended(text, self.AMENDED), self.ADDED).splitlines()

    @staticmethod
    def _without_added(text: str, names) -> str:
        """`text` with each named step taken out: from its comment lines above it to the blank line after it."""
        for name in names:
            while True:
                found = re.search(r"(?m)(^      #[^\n]*\n)*^      - name: %s\n(?:^        [^\n]*\n|^          [^\n]*\n)*\n"
                                  % re.escape(name), text)
                if found is None:
                    break
                text = text[:found.start()] + text[found.end():]
        return text

    def test_every_workflow_is_either_the_release_or_guarded(self):
        found = sorted(path.name for path in WORKFLOWS.glob("*.y*ml"))
        self.assertEqual(found, sorted(self.GUARDED + self.DISABLED + ["release.yml"]),
                         "a new workflow is decided here: guarded, disabled in the private repository, or the release")

    def test_the_workflow_the_private_repository_disables_is_the_tags_but_the_launchers_steps(self):
        """The tag's text but the launcher's two steps (ADDED) and onewindowpython's blocks (AMENDED)."""
        for name in self.DISABLED:
            with self.subTest(workflow=name):
                self.assertEqual(self._as_the_tag(_text(name)), self._tag_text(name).splitlines())
                for job, block in _jobs(name).items():
                    self.assertNotIn("github.repository", _condition(block) or "", "%s's %s" % (name, job))

    def test_a_stray_edit_to_a_scratch_copy_of_test_yml_is_still_caught(self):
        """The blocks put back only what onewindowpython changed: one more edit anywhere fails the comparison."""
        tag = self._tag_text("test.yml").splitlines()
        text = _text("test.yml")
        self.assertEqual(self._as_the_tag(text), tag)
        strays = {
            "a setting outside the blocks": text.replace("      fail-fast: false\n", "      fail-fast: true\n", 1),
            "a comment line outside the blocks": "# one more line\n" + text,
            "a line after the last block": text + "# one more line\n",
        }
        for what, scratch in strays.items():
            with self.subTest(stray=what):
                self.assertNotEqual(scratch, text)
                self.assertNotEqual(self._as_the_tag(scratch), tag)

    def test_an_amended_block_edited_doubled_or_gone_is_refused(self):
        text = _text("test.yml")
        window = "WINDOW_MODULES: ${{ matrix.python-version == '3.13' && 'with' || 'without' }}"
        self.assertEqual(text.count(window), 1)
        for what, scratch in (("edited", text.replace(window, window.replace("'3.13'", "'3.14'"))),
                              ("doubled", text + self.AMENDED[-1][1]),
                              ("gone", text.replace(self.AMENDED[0][1], self.AMENDED[0][0]))):
            with self.subTest(block=what):
                with self.assertRaisesRegex(AssertionError, "an amended block of test.yml is there"):
                    self._without_amended(scratch, self.AMENDED)

    def test_the_launcher_is_made_before_the_suite_in_both_jobs_and_only_where_the_cache_has_none(self):
        for job in ("test", "main-tree"):
            with self.subTest(job=job):
                block = _jobs("test.yml")[job]
                restore, build = (block.index("- name: " + each) for each in self.ADDED)
                suite = block.index("python scripts/test_parts.py")
                self.assertLess(restore, build)
                self.assertLess(build, suite)
                cached = _step(block, self.ADDED[0])
                self.assertIn("uses: actions/cache@", cached)
                self.assertIn("rust/target/release/codex-auto-resume-mcp.exe", cached)
                self.assertIn("key: mcp-launcher-${{ hashFiles('rust/Cargo.toml', 'rust/Cargo.lock', "
                              "'rust/rust-toolchain.toml', 'rust/.cargo/config.toml', 'rust/tools/rustflags.sh', "
                              "'rust/crates/**', '.codex-plugin/plugin.json') }}", cached)
                # The launcher carries a version resource made from the manifest (car-bin/build.rs): a version bump
                # must miss the cache, or a lane tests last version's launcher (dev CI 48425337082, beta.4).
                made = _step(block, self.ADDED[1])
                self.assertIn("if [ ! -f rust/Cargo.toml ] || [ -f rust/target/release/codex-auto-resume-mcp.exe ]; "
                              "then exit 0; fi", made)
                self.assertIn(". tools/rustflags.sh release", made)
                self.assertIn("cargo build --release --locked -p car-bin --bin codex-auto-resume-mcp", made)
                # No step condition: the tag's tests/test_split_runs.py holds the list of the job's `if:`s.
                self.assertNotRegex(cached + made, r"(?m)^        if:")

    def test_every_job_of_every_other_workflow_does_nothing_outside_the_public_repository(self):
        for name in self.GUARDED:
            for job, block in _jobs(name).items():
                with self.subTest(workflow=name, job=job):
                    condition = _condition(block)
                    if condition is None:
                        # A job that is not guarded itself waits for one that is, and runs only after it.
                        needed = re.search(r"^    needs: \[?([A-Za-z0-9_, -]+)\]?\s*$", block, re.M)
                        self.assertIsNotNone(needed, "%s's %s has no guard and waits for nothing" % (name, job))
                        for each in re.split(r"[ ,]+", needed.group(1).strip()):
                            self.assertIn(GUARD, _condition(_jobs(name)[each]) or "", "%s's %s" % (name, each))
                    else:
                        self.assertTrue(condition.startswith(GUARD), condition)

    def test_the_guard_is_a_condition_on_the_repository_and_nothing_else_alone(self):
        # `startswith`: a trigger's own conditions follow it with `&&`, never with `||` outside the parentheses.
        for name in self.GUARDED:
            for job, block in _jobs(name).items():
                condition = _condition(block)
                if condition is None:
                    continue
                with self.subTest(workflow=name, job=job):
                    rest = condition[len(GUARD):].strip()
                    self.assertTrue(rest == "" or rest.startswith("&&"), condition)

    def test_the_test_workflows_do_not_run_the_suite_in_the_private_repository_twice(self):
        # test.yml and rust.yml are the public repository's CI. The maintainer, 2026-11-28 (DECISIONS.md "Audit draft
        # answers and the private release run"): release.yml's suite runs in the public repository only, and a private
        # run builds and checks without it - by the repository's own `private`, as the attestation reads it, never by
        # a slug (tests/test_release_rust_payload.py evaluates both conditions). test.yml is off in the private
        # repository's settings (DISABLED above); rust.yml's every job carries the guard.
        for name in ("rust.yml",):
            for job, block in _jobs(name).items():
                with self.subTest(workflow=name, job=job):
                    self.assertIn(GUARD, _condition(block))
        # From the v0.6.27 first beta the release's tests are rust.yml's jobs (`rust`) and the rest of the release lane
        # (`test`): both are the public repository's only, and the build in a private one waits for neither.
        for name in ("rust", "test"):
            with self.subTest(job=name):
                self.assertEqual(_condition(_jobs("release.yml")[name]), "${{ github.event.repository.private != true }}")
        self.assertEqual(_condition(_jobs("release.yml")["build"]),
                         "${{ !cancelled() && ((needs.rust.result == 'success' && needs.rust.outputs.tested == 'true' "
                         "&& needs.test.result == 'success') || (needs.rust.result == 'skipped' && needs.test.result == "
                         "'skipped' && github.event.repository.private == true)) }}")


class TheProductNamesThePublicRepositoryWhereverItWasBuiltTests(unittest.TestCase):
    """A pre-release built in another repository still points users at the public one."""

    def test_the_update_check_and_the_bootstraps_lists_are_the_public_repositorys(self):
        release = json.loads((ROOT / "scripts" / "release.json").read_text(encoding="utf-8"))
        self.assertEqual((release["owner"], release["repo"]), tuple(PUBLIC.split("/")))
        for key in ("download", "latest", "releases", "release_pages"):
            with self.subTest(key=key):
                self.assertTrue(release[key].startswith(("https://github.com/%s/" % PUBLIC,
                                                        "https://api.github.com/repos/%s/" % PUBLIC)), release[key])

    def test_the_compatibility_data_is_read_from_the_public_repository(self):
        bootstrap = (ROOT / "scripts" / "bootstrap.ps1").read_text(encoding="utf-8")
        found = re.findall(r"https://raw\.githubusercontent\.com/([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)/", bootstrap)
        self.assertGreaterEqual(len(found), 2)
        self.assertEqual(set(found), {PUBLIC})

    def test_the_archives_documents_link_to_the_public_repository_in_any_run(self):
        env = dict(os.environ, GITHUB_REPOSITORY=PRIVATE, GH_REPO=PRIVATE)
        with unittest.mock.patch.dict(os.environ, env):
            make = _load("make_release_private", ROOT / "build" / "make_release.py")
            self.assertEqual(make.REPOSITORY_URL, PUBLIC_URL)
            self.assertTrue(make.CHANGELOG_PAGE.startswith(PUBLIC_URL + "/blob/main/"))
            made = make.absolute_links("[guide](docs/GUIDE.md) ![card](docs/images/card.png)", "0.6.27-alpha", set())
        self.assertIn("(%s/blob/v0.6.27-alpha/docs/GUIDE.md)" % PUBLIC_URL, made)
        self.assertIn("(%s/raw/v0.6.27-alpha/docs/images/card.png)" % PUBLIC_URL, made)
        self.assertNotIn(PRIVATE, made)

    def test_nothing_that_makes_the_archives_reads_the_runs_repository(self):
        # What the archive carries must not depend on where it was built: the digest of one commit is the same in the
        # private repository and the public one (the final may copy the private bytes or rebuild them).
        paths = [ROOT / "build" / name for name in ("make_release.py", "make_setup.py", "make_gui.ps1", "edition_audit.py",
                                                    "legacy_bootstraps.py", "smoke_archive.py", "rust_release.py",
                                                    "rust_edition_audit.py", "rust_legacy_bootstraps.py")]
        paths += sorted((ROOT / "build" / "setup").glob("*")) + sorted((ROOT / "build" / "rust_install").glob("*"))
        paths += [ROOT / "scripts" / "bootstrap.ps1", ROOT / "scripts" / "release.json"]
        seen = 0
        for path in paths:
            if not path.is_file():
                continue
            seen += 1
            source = path.read_text(encoding="utf-8", errors="replace")
            with self.subTest(file=path.relative_to(ROOT).as_posix()):
                for word in ("GITHUB_REPOSITORY", "GH_REPO", "github.repository", "GITHUB_SERVER_URL", "GITHUB_REF"):
                    self.assertNotIn(word, source)
        self.assertGreater(seen, 8)

    def test_no_rust_source_reads_the_repository_a_run_is_in(self):
        seen = 0
        for workspace in ("rust", "advanced/rust"):
            for folder, names, files in os.walk(str(ROOT / workspace)):
                names[:] = [name for name in names if name not in ("target", ".git")]
                for file in files:
                    if not file.endswith((".rs", ".toml")):
                        continue
                    path = Path(folder) / file
                    seen += 1
                    source = path.read_text(encoding="utf-8", errors="replace")
                    words = ["GITHUB_REPOSITORY", "option_env!(\"GITHUB", "env!(\"GITHUB"]
                    # The reporter drops GH_REPO from a child's environment (report/github.rs); that is the one mention.
                    if path.name != "github.rs":
                        words.append("GH_REPO")
                    for word in words:
                        with self.subTest(file=path.relative_to(ROOT).as_posix(), word=word):
                            self.assertNotIn(word, source)
        self.assertGreater(seen, 50)


if __name__ == "__main__":
    unittest.main()
