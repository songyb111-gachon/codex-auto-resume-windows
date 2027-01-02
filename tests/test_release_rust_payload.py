"""release.yml builds the Rust payload (v0.6.27, S8), and a private repository's run builds and checks only.

The release run's build job used to pack the Python archive with scripts/build/make_release.py; since v0.6.27 the product is the Rust
core, so the job builds both Rust workspaces as rust.yml's package job does (the pinned toolchain, tools/rustflags.sh
release, --locked), packs both editions with scripts/build/rust_release.py and their one-file setup programs with it, says what both
weigh, and proves them with scripts/build/rust_edition_audit.py ((e)'s rebuild and (h) included) and
scripts/build/rust_legacy_bootstraps.py. The archives keep the names, folder and sidecars the publish job reads.

The commands stay v0.6.26's: make_release.py,
edition_audit.py and legacy_bootstraps.py, each with --rust, which hands the rest of its line to the rust_*.py module beside
it; without --rust each is what it was (EntryPointTests).

In
the private repository that builds the v0.6.27 pre-releases, the release run does not repeat the suite - the public
repository's CI runs it on the same commit - and builds and checks only; in the public repository (the final) the suite's
suite must pass here or on main at this commit. Both are held here, the conditions evaluated as the runner reads them.

Nothing here runs a workflow, builds Rust or reaches the network.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github" / "workflows" / "release.yml"
_BUILD = str(ROOT / "scripts" / "build")
if _BUILD not in sys.path:
    sys.path.insert(0, _BUILD)

sys.path.insert(0, str(ROOT / "tests"))
import make_release  # noqa: E402
import workflow_conditions  # noqa: E402
import make_setup  # noqa: E402
import rust_release  # noqa: E402


def _text() -> str:
    return WORKFLOW.read_text(encoding="utf-8").replace("\r\n", "\n")


def _jobs() -> dict:
    body = _text().split("\njobs:\n", 1)[1]
    return {found.group(1): found.group(2)
            for found in re.finditer(r"^  ([A-Za-z0-9_-]+):\n(.*?)(?=^  [A-Za-z0-9_-]+:\n|\Z)", body, re.M | re.S)}


def _step(job: str, name: str) -> str:
    found = re.search(r"      - name: %s\n(.*?)(?=\n      - |\n      #|\Z)" % re.escape(name), job, re.S)
    assert found is not None, "no step %r" % name
    return found.group(1)


def _condition(job: str) -> str | None:
    """The job's own `if:`, without its ${{ }} where it has them."""
    found = re.search(r"^    if: (.*)\n", job, re.M)
    if found is None:
        return None
    condition = found.group(1).strip()
    return condition[3:-2].strip() if condition.startswith("${{") and condition.endswith("}}") else condition


def _evaluate(condition: str, private=False, test="success", build="success", cancelled=False, event="push",
              tagged=True, rust="success", tested="true", rustdiff=None, rustdiff_tested=None, reuse="") -> bool:
    """A job condition as the runner reads it (tests/workflow_conditions.py: read, never run as code), for the values
    given: the repository's `private`, the needed jobs' results, whether the run was cancelled, the event, whether
    the ref is a v-tag, and the Rust call's result and its `tested` word (rust.yml's release-gate)."""
    values = {"needs.previous.outputs.reuse": reuse, "needs.previous.result": "success",
              "github.event.repository.private": private, "needs.test.result": test, "needs.build.result": build,
              "cancelled()": cancelled, "github.event_name": event,
              "github.ref": "refs/tags/v1.2.3" if tagged else "refs/heads/main",
              "needs.rust.result": rust, "needs.rust.outputs.tested": tested,
              # The rustdiff call, which publish waits for: unless a test says otherwise it ran and passed
              # where the repository is public, and was skipped in a private one, where it does not run.
              "needs.rustdiff.result": rustdiff if rustdiff is not None else ("skipped" if private else "success"),
              "needs.rustdiff.outputs.tested": (rustdiff_tested if rustdiff_tested is not None
                                                else ("" if private else "true")),
              # The long days (tests/test_long_days.py) passed, or did not run in a private repository.
              "needs.long-days.result": "skipped" if private else "success",
              "needs.long-days.outputs.tested": "" if private else "true", "needs.previous.outputs.days": ""}
    return bool(workflow_conditions.evaluate(condition, values))


class TheBuildJobBuildsTheRustPayloadTests(unittest.TestCase):
    def setUp(self):
        self.text = _text()
        self.build = _jobs()["build"]

    def test_the_pinned_toolchain_is_installed_for_both_workspaces(self):
        step = _step(self.build, "Install the pinned Rust toolchain")
        self.assertIn("(cd src/rust && rustup toolchain install", step)
        self.assertIn("(cd src/advanced/rust && rustup toolchain install)", step)
        # One pin: both workspaces' files are the same, so the two installs are one toolchain.
        self.assertEqual((ROOT / "src" / "rust" / "rust-toolchain.toml").read_bytes(),
                         (ROOT / "src" / "advanced" / "rust" / "rust-toolchain.toml").read_bytes())

    def test_both_workspaces_are_built_as_every_checked_build_is(self):
        for name, folder in (("Build the standard Rust workspace", "src/rust"),
                             ("Build the advanced Rust workspace", "src/advanced/rust")):
            with self.subTest(step=name):
                step = _step(self.build, name)
                self.assertIn("working-directory: %s\n" % folder, step)
                self.assertIn("run: . tools/rustflags.sh release && cargo build --release --locked\n", step)
                self.assertIn("shell: bash", step)

    def test_each_edition_is_packed_by_the_rust_builder_with_its_setup_program(self):
        for name, edition in (("Build the release archive", "standard"),
                              ("Build the advanced edition's release archive", "advanced")):
            with self.subTest(step=name):
                step = _step(self.build, name)
                self.assertIn("VERSION: ${{ steps.version.outputs.version }}", step)
                self.assertIn('run: python scripts/build/make_release.py --edition %s --rust --version "$env:VERSION" '
                              '--output build/dist --setup\n' % edition, step)

    def test_the_python_archive_is_neither_built_nor_audited_here(self):
        # Every run of the three v0.6.26 commands is the Rust payload's (--rust); the sizes are rust_release.py's own to say.
        for script in ("make_release", "edition_audit", "legacy_bootstraps"):
            with self.subTest(script=script):
                runs = re.findall(r"(?m)^\s+run: python scripts/build/%s\.py(.*)$" % script, self.text)
                self.assertEqual(len(runs), 2 if script == "make_release" else 1, runs)
                for rest in runs:
                    self.assertIn(" --rust ", rest + " ")
        self.assertEqual(re.findall(r"(?m)^\s+run: (python scripts/build/rust_[a-z_]+\.py[^\n]*)", self.text),
                         ['python scripts/build/rust_release.py --weigh --version "$env:VERSION" --output build/dist'])

    def test_the_audit_is_the_rust_payloads_with_its_rebuild_and_the_setup_programs(self):
        step = _step(self.build, "Prove the standard archive holds none of the advanced edition")
        self.assertIn('run: python scripts/build/edition_audit.py --rust --dist build/dist --version "$env:VERSION" '
                      '--rebuild --setups\n', step)

    def test_the_build_job_says_what_both_archives_weigh(self):
        step = _step(self.build, "Say what both archives weigh")
        self.assertIn('run: python scripts/build/rust_release.py --weigh --version "$env:VERSION" --output build/dist\n',
                      step)

    def test_every_published_bootstrap_is_held_to_the_rust_archives(self):
        step = _step(self.build, "Check every published bootstrap takes the archive")
        self.assertIn('run: python scripts/build/legacy_bootstraps.py --rust --dist build/dist --version "$env:VERSION" '
                      '--ref v0.6.26\n', step)

    def test_the_steps_come_in_the_order_each_needs(self):
        order = [self.build.index(marker) for marker in (
            "- name: Work out the version",
            "- name: Install the pinned Rust toolchain",
            "- name: Build the standard Rust workspace",
            "- name: Build the advanced Rust workspace",
            "- name: Build each edition's settings window again with the shared host and MCP launcher",
            "- name: Check the executables are reproducible",
            "- name: Build the release archive",
            "- name: Build the advanced edition's release archive",
            "- name: Say what both archives weigh",
            "- name: Check the setup program carries the archive and is reproducible",
            "- name: Check the advanced setup program carries its archive and is reproducible",
            "- name: Check each archive is what it claims to be",
            "- name: Prove the standard archive holds none of the advanced edition",
            "- name: Check every published bootstrap takes the archive",
            "- name: Keep the archives even when nothing is published")]
        self.assertEqual(order, sorted(order))

    def test_the_archive_check_lists_the_rust_payload(self):
        """The step that opens each archive asks for every program of the Rust
        payload and the handover marker by name, besides what the published Test-Archives require; the advanced one
        for MW's helper too."""
        step = _step(self.build, "Check each archive is what it claims to be")
        listed = step[step.index("foreach ($required in @("):step.index("if ($names -notcontains $required)")]
        required = set(re.findall(r"'([^']+)'", listed))
        wanted = (set(rust_release.BINARIES) | {rust_release.SETUP, rust_release.MCP_LAUNCHER, rust_release.MARKER,
                                                rust_release.LINK})
        self.assertEqual(wanted - required, set())
        for entry in rust_release.ADVANCED_BINARIES.values():
            self.assertNotIn(entry, required)
            self.assertRegex(step, r"\$helper = '%s'\s+if \(\$edition -eq 'advanced' -and \$names -notcontains \$helper\)"
                             % re.escape(entry))

    def test_the_reproducibility_step_wants_the_one_list_of_cargo_programs(self):
        step = _step(self.build, "Check the executables are reproducible")
        self.assertIn("$wanted = @(python scripts/build/rust_release.py --gui-executables | Sort-Object)\n"
                      "          if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }\n", step)
        self.assertIn("if (($found -join '|') -cne ($wanted -join '|') -or ($firstBuild -join '|') -cne ($secondBuild -join '|')) {", step)
        self.assertNotRegex(step, r"\$first\.Count -ne \d")

    def test_the_builder_writes_what_the_later_steps_and_the_publish_job_read(self):
        # build/dist under the bootstraps' names, with a .sha256 beside each archive and setup program: what
        # make_setup.py --check (its default --dist), the archive check, the upload and the publish job read.
        self.assertEqual(make_release.OUT, ROOT / "build" / "dist")
        for edition in ("standard", "advanced"):
            self.assertEqual(rust_release.archive_name(edition, "1.2.3"), make_release.archive_name(edition, "1.2.3"))
        source = (ROOT / "scripts" / "build" / "rust_release.py").read_text(encoding="utf-8")
        checked = source[source.index("def write_checked_archive("):source.index("def main(")]
        # The sidecar must describe a ZIP that passed the payload check and was published at the final path.
        publication = [checked.index(marker) for marker in ("candidate = make_release.write_archive(",
                                                           "with zipfile.ZipFile(candidate)",
                                                           "archive.read(entry)",
                                                           "candidate.replace(target)")]
        self.assertEqual(publication, sorted(publication))
        body = source[source.index("def main("):]
        order = [body.index(marker) for marker in ("target = write_checked_archive(",
                                                   "digest = make_release.write_sidecar(target)",
                                                   "setup = make_setup.build(target, Path(args.output), args.edition, release)",
                                                   "make_release.write_sidecar(setup)")]
        self.assertEqual(order, sorted(order))
        for pattern in ("build/dist/*.zip", "build/dist/*.exe", "build/dist/*.sha256"):
            self.assertIn("            %s\n" % pattern, self.build)
        publish = _jobs()["publish"]
        for edition, variable in (("standard", "STANDARD_SETUP"), ("advanced", "ADVANCED_SETUP")):
            self.assertIn("      %s: dist/%s\n" % (variable, make_setup.setup_name(edition, "${{ needs.build.outputs.version }}")),
                          publish)


class GuiExecutablesTests(unittest.TestCase):
    """An independent Cargo build has exactly the shipped targets, byte for byte."""

    def test_each_is_one_the_archive_ships(self):
        self.assertEqual(rust_release.GUI_EXECUTABLES, {
            "src/rust/target/release/CodexAutoResumeSettings.exe": "payload/CodexAutoResumeSettings.exe",
            "src/advanced/rust/target/release/CodexAutoResumeSettingsAdvanced.exe": "payload/CodexAutoResumeSettings.exe",
            "src/rust/target/release/CodexAutoResume.exe": rust_release.HOST,
            "src/rust/target/release/codex-auto-resume-mcp.exe": rust_release.MCP_LAUNCHER,
        })
        for workflow in (_text(), (WORKFLOW.parent / "rust.yml").read_text(encoding="utf-8")):
            self.assertNotIn("make_gui.ps1", workflow)
        repeat = _step(_jobs()["build"], "Build each edition's settings window again with the shared host and MCP launcher")
        for name in rust_release.GUI_EXECUTABLES:
            workspace = name.split("/target/")[0]
            self.assertIn('--target-dir "$repeat/%s/target"' % workspace, repeat)
            self.assertIn("cd %s && . tools/rustflags.sh release && cargo build --release --locked" % workspace, repeat)
            self.assertNotIn("--bin ", repeat)

    def test_the_command_prints_the_list_and_builds_nothing(self):
        import contextlib
        import io
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            self.assertEqual(rust_release.main(["--gui-executables"]), 0)
        self.assertEqual(printed.getvalue().splitlines(), list(rust_release.GUI_EXECUTABLES))

    def _run_step(self, files, changed=None):
        import shutil
        import subprocess
        shell = shutil.which("pwsh") or shutil.which("powershell")
        if not shell:
            self.skipTest("no PowerShell on this machine")
        script = _step(_jobs()["build"], "Check the executables are reproducible")
        body = script.split("run: |\n", 1)[1]
        lines = [line[10:] if line.startswith("          ") else line for line in body.split("\n")]
        with tempfile.TemporaryDirectory() as scratch:
            work = Path(scratch)
            (work / "scripts" / "build").mkdir(parents=True)
            (work / "scripts" / "build" / "rust_release.py").write_text(
                "for name in %r:\n    print(name)\n" % (list(rust_release.GUI_EXECUTABLES),), encoding="utf-8")
            for name in rust_release.GUI_EXECUTABLES:
                (work / name).parent.mkdir(parents=True, exist_ok=True)
                (work / name).write_bytes(b"MZ " + name.encode("ascii"))
            for name in files:
                path = work / "build" / "repeat" / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"different" if name == changed else b"MZ " + name.encode("ascii"))
            for name in rust_release.GUI_EXECUTABLES:
                (work / "build" / "repeat" / name).parent.mkdir(parents=True, exist_ok=True)
            (work / "step.ps1").write_text("$ErrorActionPreference = 'stop'\n" + "\n".join(lines) + "\n",
                                           encoding="utf-8")
            env = dict(os.environ)
            env["PATH"] = str(Path(sys.executable).parent) + os.pathsep + env.get("PATH", "")
            done = subprocess.run([shell, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File",
                                   "step.ps1"], cwd=work, env=env, capture_output=True, text=True, encoding="utf-8",
                                  errors="replace", timeout=120, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
            return done.returncode, done.stdout + done.stderr

    def test_the_step_passes_on_exactly_the_list(self):
        code, output = self._run_step(list(rust_release.GUI_EXECUTABLES))
        self.assertEqual(code, 0, output)
        self.assertEqual(output.count(" reproducible: "), len(rust_release.GUI_EXECUTABLES), output)

    def test_the_step_refuses_one_missing_or_one_more(self):
        names = list(rust_release.GUI_EXECUTABLES)
        for files in (names[:-1], [each for each in names if "mcp" not in each], names + ["src/rust/target/release/stray.exe"]):
            with self.subTest(files=files):
                code, output = self._run_step(files)
                self.assertNotEqual(code, 0, output)
                self.assertIn("--gui-executables lists", output)

    def test_the_step_refuses_a_changed_window(self):
        names = list(rust_release.GUI_EXECUTABLES)
        code, output = self._run_step(names, changed=names[-1])
        self.assertNotEqual(code, 0, output)
        self.assertIn("differs", output)


class ThePublishedFilesAreProvenTests(unittest.TestCase):
    """The loader's and the installer's proofs run on the files the publish job takes, not only on the package job's."""

    def test_the_proofs_read_the_folder_the_publish_job_takes_before_it_is_kept(self):
        build = _jobs()["build"]
        step = _step(build, "Prove the loader and the installer on the files to publish")
        self.assertIn("run: python tests/release_proofs.py --dist build/dist\n", step)
        self.assertNotIn("if:", step)
        order = [build.index(name) for name in ("- name: Build the advanced edition's release archive", "--example probe",
                                                "- name: Prove the loader and the installer", "- name: Keep the archives")]
        self.assertEqual(order, sorted(order))

    def test_they_are_the_package_jobs_proofs_that_read_built_files(self):
        import release_proofs
        package = (ROOT / ".github" / "workflows" / "rust.yml").read_text(encoding="utf-8")
        there = re.search(r"run: python -m unittest (test_rust_release .*)", package).group(1).split()
        self.assertEqual({name.split(".")[0] for name in release_proofs.PROOFS}, set(there))

    def test_every_proof_loads_the_way_the_step_starts_them(self):
        # As a script: Python puts its own folder on the path and not the checkout's root, and the step sets no PYTHONPATH.
        # A test module that could not be imported there stopped the release at its last step.
        asked = ("import sys, unittest; sys.path[0] = sys.argv[1]; import release_proofs\n"
                 "def every(suite):\n"
                 "    for test in suite:\n"
                 "        yield from every(test) if isinstance(test, unittest.TestSuite) else (test,)\n"
                 "for test in every(release_proofs.load()): print(type(test).__module__, test.id())\n")
        environment = {name: value for name, value in os.environ.items() if name.upper() != "PYTHONPATH"}
        with tempfile.TemporaryDirectory() as elsewhere:
            said = subprocess.run([sys.executable, "-X", "utf8", "-c", asked, str(ROOT / "tests")], cwd=elsewhere, env=environment,
                                  capture_output=True, text=True, encoding="utf-8", timeout=300,
                                  creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        self.assertEqual(said.returncode, 0, said.stderr)
        loaded = [line.split(" ", 1) for line in said.stdout.splitlines()]
        self.assertEqual([name for module, name in loaded if module == "unittest.loader"], [])
        import release_proofs
        self.assertEqual({module for module, _ in loaded}, {name.split(".")[0] for name in release_proofs.PROOFS})

    def test_a_proof_that_fails_or_is_skipped_stops_the_release(self):
        import contextlib
        import io
        import types
        import unittest.mock
        import release_proofs
        for proof, ended in ((lambda case: case.assertTrue(os.environ["CAR_RELEASE_DIST"].endswith("dist")), 0),
                             (lambda case: case.fail(), 1), (lambda case: case.skipTest("not built here"), 1)):
            module = types.ModuleType("release_proof_stand_in")
            module.Proof = type("Proof", (unittest.TestCase,), {"test": proof})
            with unittest.mock.patch.dict(sys.modules, {module.__name__: module}), unittest.mock.patch.dict(os.environ), \
                    contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(release_proofs.main(["--dist", "dist"], proofs=(module.__name__,)), ended)


class ThePrivateRunBuildsAndChecksOnlyTests(unittest.TestCase):
    """No suite in the private repository's release run; the suite first in the public one's."""

    def setUp(self):
        self.jobs = _jobs()

    def test_the_suite_runs_only_in_the_public_repository(self):
        # From the v0.6.27 first beta the suite is rust.yml's jobs (`rust`) and the rest of the release lane (`test`).
        for name in ("rust", "test"):
            with self.subTest(job=name):
                condition = _condition(self.jobs[name])
                suffix = " && !(needs.previous.result == 'success' && needs.previous.outputs.reuse == 'true')" if name == "test" else ""
                self.assertEqual(condition, "!cancelled() && github.event.repository.private != true" + suffix)
                self.assertEqual(_evaluate(condition, reuse="true"), name == "rust")
                self.assertFalse(_evaluate(condition, private=True, reuse="true"))
                self.assertTrue(_evaluate(condition, private=False))
                self.assertFalse(_evaluate(condition, private=True))
        self.assertIn("part: [1, 2]", self.jobs["test"])
        self.assertIn('python tests/rustdiff/rust_lanes.py --release-rest --part "$env:PART/$env:PARTS" -v --annotate',
                      self.jobs["test"])
        self.assertIn("    uses: ./.github/workflows/rust.yml\n", self.jobs["rust"])

    def test_the_build_waits_for_every_part_in_the_public_repository_and_for_none_in_a_private_one(self):
        self.assertIn("    needs: [rust, test]\n", self.jobs["build"])
        condition = _condition(self.jobs["build"])
        for private, test, cancelled, builds in (
                (False, "success", False, True), (False, "failure", False, False), (False, "cancelled", False, False),
                (False, "skipped", False, False), (False, "success", True, False),
                (True, "success", False, True), (True, "failure", False, False)):
            with self.subTest(private=private, test=test, cancelled=cancelled):
                self.assertEqual(_evaluate(condition, private=private, test=test, cancelled=cancelled), builds)
        # The Rust call: its result and its gate's word, both (a call whose jobs were all skipped succeeds, saying nothing).
        for private, rust, tested, test, cancelled, builds in (
                (False, "success", "true", "success", False, True),
                (False, "success", "", "success", False, False),
                (False, "failure", "", "success", False, False),
                (False, "cancelled", "", "success", False, False),
                (False, "skipped", "", "skipped", False, False),
                (False, "skipped", "", "success", False, False),
                (False, "success", "true", "skipped", False, False),
                (False, "success", "main", "skipped", False, True),
                (False, "success", "main", "skipped", True, False),
                (False, "success", "main", "failure", False, False),
                (False, "failure", "main", "skipped", False, False),
                (False, "success", "", "skipped", False, False),
                (True, "skipped", "", "skipped", False, True),
                (True, "skipped", "", "skipped", True, False),
                (True, "failure", "", "skipped", False, False),
                (True, "skipped", "", "failure", False, False)):
            with self.subTest(private=private, rust=rust, tested=tested, test=test, cancelled=cancelled):
                self.assertEqual(_evaluate(condition, private=private, test=test, cancelled=cancelled, rust=rust,
                                           tested=tested), builds)

    def test_publishing_still_needs_a_tag_push_and_a_build_that_passed(self):
        # And the rustdiff call (tests/test_rust_diff_ci.py ReleaseTests holds its own cases).
        self.assertIn("    needs: [previous, build, rustdiff, long-days]\n", self.jobs["publish"])
        condition = _condition(self.jobs["publish"])
        for private, build, event, tagged, cancelled, publishes in (
                (False, "success", "push", True, False, True), (True, "success", "push", True, False, True),
                (True, "failure", "push", True, False, False), (True, "skipped", "push", True, False, False),
                (False, "success", "workflow_dispatch", True, False, False),
                (False, "success", "push", False, False, False), (True, "success", "push", True, True, False)):
            with self.subTest(private=private, build=build, event=event, tagged=tagged, cancelled=cancelled):
                self.assertEqual(_evaluate(condition, private=private, build=build, event=event, tagged=tagged,
                                           cancelled=cancelled), publishes)

    def test_the_private_run_still_makes_every_check_of_the_build(self):
        # What the maintainer kept for the private run: the Rust build, both archives and setup programs, the edition audit,
        # the sizes and the digests. None of those steps is gated on the repository.
        build = self.jobs["build"]
        for name in ("Install the pinned Rust toolchain", "Build the standard Rust workspace",
                     "Build the advanced Rust workspace", "Build each edition's settings window again with the shared host and MCP launcher",
                     "Check the executables are reproducible", "Build the release archive",
                     "Build the advanced edition's release archive", "Say what both archives weigh",
                     "Check the setup program carries the archive and is reproducible",
                     "Check the advanced setup program carries its archive and is reproducible",
                     "Check each archive is what it claims to be",
                     "Prove the standard archive holds none of the advanced edition",
                     "Check every published bootstrap takes the archive"):
            with self.subTest(step=name):
                self.assertNotIn("private", _step(build, name))
                self.assertNotRegex(_step(build, name), r"(?m)^        if:")
        self.assertIn("(Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()", build)


class EntryPointTests(unittest.TestCase):
    """make_release.py, edition_audit.py and legacy_bootstraps.py with --rust run the rust_*.py module beside them on the
    rest of the line; without it, each is v0.6.26's."""

    PAIRS = (("make_release", "rust_release"), ("edition_audit", "rust_edition_audit"),
             ("legacy_bootstraps", "rust_legacy_bootstraps"))

    def _module(self, name):
        import importlib
        return importlib.import_module(name)

    def test_with_rust_the_rest_of_the_line_goes_to_the_rust_module(self):
        import unittest.mock
        for entry, payload in self.PAIRS:
            with self.subTest(entry=entry):
                called = []
                with unittest.mock.patch.object(self._module(payload), "main",
                                                side_effect=lambda argv: called.append(argv) or 7):
                    code = self._module(entry).main(["--edition", "advanced", "--rust", "--version", "1.2.3", "--setup"])
                self.assertEqual(code, 7)
                self.assertEqual(called, [["--edition", "advanced", "--version", "1.2.3", "--setup"]])

    def test_without_rust_the_rust_module_is_not_run_and_the_line_is_read_as_before(self):
        import contextlib
        import io
        import unittest.mock
        for entry, payload in self.PAIRS:
            with self.subTest(entry=entry):
                with unittest.mock.patch.object(self._module(payload), "main") as rust:
                    with self.assertRaises(SystemExit) as refused, contextlib.redirect_stderr(io.StringIO()):
                        self._module(entry).main(["--version", "1.2.3"])     # an argument v0.6.26's parser did not take
                rust.assert_not_called()
                self.assertEqual(refused.exception.code, 2)

    def test_the_flag_is_one_word_in_all_three(self):
        for entry, _ in self.PAIRS:
            with self.subTest(entry=entry):
                self.assertEqual(self._module(entry).RUST, "--rust")


class ConditionReaderTests(unittest.TestCase):
    """tests/workflow_conditions.py reads what the conditions above say, and refuses what it cannot read."""

    def test_it_reads_the_operators_the_conditions_use(self):
        values = {"a": True, "b": False, "s": "Skipped", "cancelled()": False, "github.ref": "refs/tags/v1"}
        for condition, expected in (("a && !b", True), ("${{ a && b }}", False), ("b || (a && s == 'skipped')", True),
                                    ("s != 'skipped'", False), ("!cancelled() && a", True),
                                    ("startsWith(github.ref, 'refs/tags/v')", True), ("a == true", True),
                                    ("b == true", False), ("b != true", True)):
            with self.subTest(condition=condition):
                self.assertEqual(workflow_conditions.evaluate(condition, values), expected)

    def test_a_name_or_a_function_it_is_not_given_is_refused(self):
        for condition in ("unknown && true", "success()", "a ** b", "a && "):
            with self.subTest(condition=condition), self.assertRaises(ValueError):
                workflow_conditions.evaluate(condition, {"a": True, "b": True})


class WeighCommandTests(unittest.TestCase):
    """`rust_release.py --weigh`: what the release run says of the archives' sizes, on two small archives made here."""

    def archives(self, folder: Path, filler: int, app: int = 64 * 1024, mcp: int = 1) -> tuple:
        """Both archives: every binary that is weighed, and an app of `app` bytes that do not pack (the same in
        both editions, so the advanced edition adds nothing to the app)."""
        import random
        made = []
        for edition in ("standard", "advanced"):
            path = folder / rust_release.archive_name(edition, "9.9.9")
            with zipfile.ZipFile(path, "w") as bundle:
                for entry in (tuple(rust_release.edition_binaries(edition).values())
                              + tuple(rust_release.LEGACY_BINARIES.values()) + tuple(rust_release.LINK_BINARIES.values())
                              + (rust_release.WINDOW, rust_release.HOST, rust_release.MCP_LAUNCHER)):
                    bundle.writestr(entry, bytes(range(256)) * (mcp if entry == rust_release.MCP_LAUNCHER else filler))
                bundle.writestr("payload/app/assets/weight.bin", random.Random(7).randbytes(app))
            made.append(path)
        return tuple(made)

    def weigh(self, folder: Path) -> tuple:
        import contextlib
        import io
        with contextlib.redirect_stdout(io.StringIO()) as said:
            code = rust_release.main(["--weigh", "--version", "9.9.9", "--output", str(folder)])
        return code, said.getvalue()

    def test_every_size_is_said_and_none_stops_the_run(self):
        """No size limit (STANDARDS I15, the maintainer's 2026-12-26): an app far over the old 1.6 MiB is only said."""
        with tempfile.TemporaryDirectory(prefix="car-rust-weigh-") as work:
            folder = Path(work)
            self.archives(folder, 4, app=3 * 1024 * 1024)
            code, said = self.weigh(folder)
            self.assertEqual(code, 0, said)
            self.assertRegex(said, r"(?m)^  the standard app: 3\.00\d MiB \(\d+ bytes\)$")
            for label in ("what the advanced edition adds to the app", "the standard binaries with car-legacy",
                          "what the advanced binaries weigh over the standard ones", "the standard archive",
                          "the advanced archive", "the standard Dashboard", "the advanced Dashboard",
                          "the shared watcher host"):
                self.assertRegex(said, r"(?m)^  %s: -?\d+\.\d{3} MiB \(-?\d+ bytes\)$" % label)

    def test_the_app_is_weighed_as_the_archives_carry_it_not_as_the_tree_stages_it(self):
        """The binaries cargo built (app/bin, the MCP launcher) are not the
        app's."""
        with tempfile.TemporaryDirectory(prefix="car-rust-weigh-") as work:
            standard, _advanced = self.archives(Path(work), 1, app=1024, mcp=4096)
            with zipfile.ZipFile(standard) as bundle:
                self.assertLess(rust_release.archive_app_weight(bundle), 2048)
                self.assertGreater(rust_release.archive_app_weight(bundle), 1000)

    def test_an_archive_that_is_missing_or_lacks_a_binary_is_a_finding(self):
        with tempfile.TemporaryDirectory(prefix="car-rust-weigh-") as work:
            folder = Path(work)
            standard, advanced = self.archives(folder, 1)
            missing = folder / "none.zip"
            self.assertEqual(rust_release.weigh(missing, advanced), ["missing %s" % missing])
            with zipfile.ZipFile(advanced, "w") as bundle:
                bundle.writestr("payload/app/bin/codex-auto-resume.exe", b"MZ")
            found = rust_release.weigh(standard, advanced)
            self.assertEqual(len(found), 1)
            self.assertIn("has no payload/app/bin/", found[0])
            code, said = self.weigh(folder)
            self.assertEqual(code, 1, said)
            self.assertIn("has no payload/app/bin/", said)


if __name__ == "__main__":
    unittest.main()
