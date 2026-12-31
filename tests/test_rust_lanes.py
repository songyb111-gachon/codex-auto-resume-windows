"""rust.yml's Rust-core lanes (gate check 2, seat gate2ci) and tests/rustdiff/rust_lanes.py, which they run.

Gate check 2 (DECISIONS.md "When the port may go to dev and main") asks the existing tests unedited on Rust: the whole
standard suite and the advanced files left after D8 by the advanced proxy. rust.yml has three jobs for it: one release
build of both workspaces, the standard suite in each edition's lane on it in parts, and the proxy's GREEN files - and from
v0.6.27-beta.3 (seat gate) they are test.yml's suite on dev, main and pull requests, with main's view of the same (the
standard lane and the proxy on main's tree), where the Python core's lanes ran until then. Held here: the lanes'
shape (parts, the build before the suite, the tags fetched, the token not left, the guard), and the script's rules (which
files a lane runs, with what, and that a test which skips only without a cargo build fails the lane where it skips).

Nothing here runs a workflow, builds Rust or runs the suite.
"""
from __future__ import annotations

import fnmatch
import importlib.util
import json
import os
from pathlib import Path
import re
import sys
import tempfile
import unittest
import unittest.mock

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github" / "workflows" / "rust.yml"
GUARD = "github.repository == 'songyb111-gachon/codex-auto-resume-windows'"


def _load(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


lanes = _load("rust_lanes_under_test", ROOT / "tests" / "rustdiff" / "rust_lanes.py")


def _text() -> str:
    return WORKFLOW.read_text(encoding="utf-8").replace("\r\n", "\n")


def _jobs() -> dict:
    body = _text().split("\njobs:\n", 1)[1]
    return {found.group(1): found.group(2)
            for found in re.finditer(r"^  ([A-Za-z0-9_-]+):\n(.*?)(?=^  [A-Za-z0-9_-]+:\n|\Z)", body, re.M | re.S)}


def _step(job: str, name: str) -> str:
    found = re.search(r"      - name: %s\n(.*?)(?=\n      - |\Z)" % re.escape(name), job, re.S)
    assert found is not None, "no step %r" % name
    return found.group(1)


def _run(step: str) -> str:
    found = re.search(r"(?m)^        run: (.*)$", step)
    assert found is not None
    return found.group(1)


class TheLanesInRustYmlTests(unittest.TestCase):
    def setUp(self):
        self.jobs = _jobs()

    def test_there_is_one_build_and_both_runs_wait_for_it(self):
        for name in ("builds", "rust-build", "rust-core", "rust-proxy"):
            with self.subTest(job=name):
                self.assertIn(name, self.jobs)
                # And never in the short run of a push that changed only documents (tests/test_documents.py).
                self.assertEqual(_if(self.jobs[name]), GUARD + " && !inputs.documents")
        for name in ("rust-core", "rust-proxy"):
            with self.subTest(job=name):
                self.assertRegex(self.jobs[name], r"(?m)^    needs: rust-build\s*$")

    def test_the_build_is_both_workspaces_release_locked_and_the_proxys_server(self):
        step = _step(self.jobs["builds"], "Build both workspaces (release, the checked flags) and the advanced proxy's server")
        for line in ("(cd src/rust && . tools/rustflags.sh release && cargo build --release --locked)",
                     "(cd src/advanced/rust && . tools/rustflags.sh release && cargo build --release --locked)",
                     "(cd src/rust && . tools/rustflags.sh release && cargo build --release --locked -p car-tray "
                     "--example surface_probe)",
                     "(cd src/advanced/rust && . tools/rustflags.sh release && cargo build --release --locked -p car-adv "
                     "--example advserve)",
                     # seat coreharness: the advanced lane's stub, with the advanced edition's plug
                     "(cd src/advanced/rust && . tools/rustflags.sh release && cargo build --release --locked -p car-adv-bin "
                     "--example car-core-stub)",
                     # The installers' tests' reader and stand-ins, and the two proof cores as their own tests say.
                     *("(cd src/rust && . tools/rustflags.sh release && cargo build --release --locked -p car-platform "
                       "--example %s)" % name for name in ("probe", "standin_host", "standin_console")),
                     *("(cd %s && . tools/rustflags.sh release && CAR_PROOF_REGISTRY_BUILD=1 cargo build --release --locked "
                       "-p %s --bin codex-auto-resume --features car-platform/proof-registry --target-dir target/proofreg)"
                       % each for each in (("src/rust", "car-bin"), ("src/advanced/rust", "car-adv-bin")))):
            self.assertIn(line + "\n", step + "\n")
        self.assertIn("shell: bash", step)

    def test_the_builds_are_joined_whole_under_the_one_name(self):
        """A build nobody joins, or one that keeps less than the lanes read, would show as skipped tests only."""
        builds, joined = self.jobs["builds"], self.jobs["rust-build"]
        listed = re.search(r"(?m)^        build: \[([a-z, -]+)\]\s*$", builds).group(1).split(", ")
        cases = re.findall(r'(?ms)^          ([a-z-]+)\)\n(.*?)            made="([^"]+)" ;;$',
                           _step(builds, "Build both workspaces (release, the checked flags) and the advanced proxy's server"))
        self.assertEqual([name for name, _lines, _made in cases], listed)
        made = []
        for name, lines, kept in cases:
            with self.subTest(build=name):
                folder = "src/rust" if name.startswith("standard") else "src/advanced/rust"
                self.assertEqual(set(re.findall(r"\(cd (\S+) &&", lines)), {folder})
                # Whatever a build keeps, it built: an example by its name, the programs by the build of the whole workspace.
                whole = "cargo build --release --locked)" in lines
                for path in kept.split():
                    if path == folder[len("src/"):] + "/target/proofreg/release/codex-auto-resume.exe":
                        self.assertEqual(lines.count(" --target-dir target/proofreg)"), 1)
                        made.append("src/" + path)
                        continue
                    self.assertTrue(path.startswith(folder[len("src/"):] + "/target/release/"), path)
                    self.assertTrue("--example %s)" % Path(path).stem in lines if "/examples/" in path else whole, path)
                    made.append("src/" + path)
        upload = _step(joined, "Keep the binaries for the lanes")
        self.assertEqual(sorted(made), sorted(re.findall(r"(?m)^            (\S+)$", upload.split("path: |", 1)[1])))
        self.assertIn("          name: rust-part-${{ matrix.build }}\n          path: part\n",
                      _step(builds, "Keep this build's programs"))
        taken = _step(joined, "Take the builds")
        self.assertIn("          pattern: rust-part-*\n          merge-multiple: true\n          path: src", taken)
        self.assertRegex(joined, r"(?m)^    needs: builds\s*$")
        self.assertIn("fail-fast: false", builds)
        for block in (builds, joined, self.jobs["package"], self.jobs["rebuild"]):
            self.assertNotIn("actions/cache", block, "what a run tests and packs is what it compiled")

    def test_what_the_build_keeps_is_what_the_lanes_read(self):
        upload = _step(self.jobs["rust-build"], "Keep the binaries for the lanes")
        globs = re.findall(r"(?m)^            (\S+)$", upload.split("path: |", 1)[1])
        self.assertIn("if-no-files-found: error", upload)
        # The shim's binary, the engine's and the surface's harness, the hook launcher, the MCP launcher, advserve.
        read = ["src/rust/target/release/car-core-stub.exe", "src/rust/target/release/car-harness.exe",
                "src/rust/target/release/examples/surface_probe.exe",
                "src/advanced/rust/target/release/examples/advserve.exe",
                "src/advanced/rust/target/release/examples/car-core-stub.exe",
                *(build for builds in lanes.MUST_RUN.values() for build in builds)]
        for path in read:
            with self.subTest(path=path):
                self.assertTrue(any(fnmatch.fnmatch(path, each) for each in globs), globs)
        for name in ("rust-core", "rust-proxy"):
            with self.subTest(job=name):
                taken = _step(self.jobs[name], "Take the Rust build")
                self.assertIn("name: rust-release-build", taken)
                self.assertIn("path: src\n", taken + "\n")

    def test_the_tray_s_painter_is_there_before_the_tests_start(self):
        """An icon waits five seconds for its first words: a build on its first question made three tests red on GitHub."""
        with tempfile.TemporaryDirectory() as folder:
            probe = Path(folder) / "release" / "examples" / "surface_probe.exe"
            probe.parent.mkdir(parents=True)
            probe.touch()
            with unittest.mock.patch.dict(os.environ, {"GITHUB_ACTIONS": "true", "CARGO_TARGET_DIR": folder}):
                os.environ.pop("CODEX_AR_TRAY_PROBE_EXE", None)
                self.assertEqual(lanes.surface_probe(), probe.resolve())
        asked = []
        with unittest.mock.patch.object(lanes, "surface_probe", lambda: "painter"), unittest.mock.patch.dict(os.environ), \
                unittest.mock.patch.object(lanes, "run_lane", lambda *given: asked.append(os.environ["CODEX_AR_TRAY_PROBE_EXE"]) or 0), \
                unittest.mock.patch.object(lanes, "run_files", lambda *given: asked.append(os.environ["CODEX_AR_TRAY_PROBE_EXE"]) or 0):
            self.assertEqual(lanes.main(["--lane", "standard", "--part", "1/7"]), 0)
            self.assertEqual(lanes.main(["--lane", "standard", "--files", "tests/test_tray_cards.py"]), 0)
        self.assertEqual(asked, ["painter", "painter"])
        # Another program answers the pictures' questions: one name for the two gave the motion tests this one (12-29).
        spoken = [path.read_text(encoding="utf-8") for path in (lanes.HERE / "rust_lanes.py", lanes.HERE / "surfacehost.py")]
        self.assertFalse([text for text in spoken if "CODEX_AR_SURFACE_EXE" in text])

    def test_every_part_of_each_lane_runs(self):
        core = self.jobs["rust-core"]
        self.assertRegex(core, r"(?m)^        edition: \[standard, advanced\]\s*$")
        parts = [int(each) for each in re.search(r"(?m)^        part: \[([\d, ]+)\]\s*$", core).group(1).split(",")]
        declared = int(re.search(r'(?m)^          PARTS: "(\d+)"\s*$', core).group(1))
        self.assertEqual(parts, list(range(1, declared + 1)))
        self.assertNotIn("exclude:", core)
        self.assertIn("fail-fast: false", core)
        # Every part is a deal of the lane's own files: none of them empty, every file once.
        for lane in lanes.LANES:
            with self.subTest(lane=lane):
                tp = lanes.parts_module()
                dealt = tp.deal(lanes.files(lane), declared, tp.load_durations(lane))
                self.assertTrue(all(dealt))
                self.assertEqual(sorted(name for part in dealt for name in part), sorted(lanes.files(lane)))

    def test_the_suite_step_is_this_parts_run_on_rust_with_what_reads_a_build_held_to_run(self):
        step = _step(self.jobs["rust-core"], "Run the suite on the Rust core, this part")
        self.assertIn("CODEX_AR_EDITION: ${{ matrix.edition }}", step)
        self.assertIn("PART: ${{ matrix.part }}", step)
        run = _run(step)
        self.assertTrue(run.startswith('python tests/rustdiff/rust_lanes.py --lane $env:CODEX_AR_EDITION '
                                       '--part "$env:PART/$env:PARTS" -v --annotate '), run)
        self.assertIn('--outcomes "$env:RUNNER_TEMP\\outcomes.json"', run)
        self.assertIn('--seconds "$env:RUNNER_TEMP\\seconds.json"', run)
        self.assertTrue(run.endswith(" --must-run built"), run)
        self.assertLess(self.jobs["rust-core"].index("Take the Rust build"), self.jobs["rust-core"].index(
            "Run the suite on the Rust core, this part"))

    def test_the_proxy_job_runs_every_green_file_in_parts_and_the_real_launcher_check_once(self):
        proxy = self.jobs["rust-proxy"]
        self.assertRegex(proxy, r"(?m)^        part: \[1, 2, 3\]\s*$")
        parts = [int(each) for each in re.search(r"(?m)^        part: \[([\d, ]+)\]\s*$", proxy).group(1).split(",")]
        declared = int(re.search(r'(?m)^          PARTS: "(\d+)"\s*$', proxy).group(1))
        self.assertEqual(parts, list(range(1, declared + 1)))
        self.assertIn("fail-fast: false", proxy)
        self.assertNotIn("exclude:", proxy)
        step = _step(proxy, "The advanced proxy's GREEN files, on the reference and on Rust, this part")
        self.assertIn("PART: ${{ matrix.part }}", step)
        self.assertEqual(_run(step), 'python tests/rustdiff/rust_lanes.py --proxy --part "$env:PART/$env:PARTS" '
                                     '--reference-python bundled --report "$env:RUNNER_TEMP\\proxy-report.txt" '
                                     '--seconds "$env:RUNNER_TEMP\\seconds.json" '
                                     '--outcomes "$env:RUNNER_TEMP\\proxy-outcomes.json"')
        # test.yml's advanced lane's schema opt-in (seat gate) runs here, not skip.
        self.assertIn("CODEX_AR_SCHEMA_DIR: ${{ github.workspace }}/src/advanced/tests/data/app-server-schema", step)
        page = _step(proxy, "The advanced window test that reads the real MCP launcher")
        # once in the run: in the last part only
        self.assertIn("if: always() && matrix.part == %d" % declared, page)
        run = _run(page)
        self.assertIn("--lane advanced --files src/advanced/tests/test_advanced_page_standard.py", run)
        self.assertIn("--must-run src/advanced/tests/test_advanced_page_standard.py", run)

    def test_what_each_run_found_is_kept_under_a_name_durations_never_merges(self):
        for name, step in (("rust-core", "Keep this part's outcomes and seconds"),
                           ("rust-proxy", "Keep this part's report and seconds")):
            with self.subTest(job=name):
                kept = _step(self.jobs[name], step)
                self.assertIn("if: always()", kept)
                self.assertRegex(kept, r"(?m)^          name: rust-[a-z]+(-\$\{\{ matrix\.[a-z]+ \}\})+$")
        self.assertNotRegex(_text(), r"(?m)^          name: seconds-")

    def test_each_run_checks_out_the_tags_and_leaves_no_token(self):
        for name in ("rust-core", "rust-proxy"):
            with self.subTest(job=name):
                job = self.jobs[name]
                self.assertEqual(job.count("uses: actions/checkout@"), 1)
                self.assertIn("persist-credentials: false", job)
                self.assertIn("fetch-depth: 0", job)
                self.assertIn('python-version: "3.14.10"', job)
                self.assertNotIn("secrets.", job)

    def test_the_lanes_are_bounded(self):
        for name, minutes in (("builds", 90), ("rust-build", 15), ("rust-core", 90), ("rust-proxy", 90)):
            with self.subTest(job=name):
                self.assertRegex(self.jobs[name], r"(?m)^    timeout-minutes: %d\s*$" % minutes)


class WhichFilesALaneRunsTests(unittest.TestCase):
    def test_each_lane_is_the_standard_suite_as_test_parts_finds_it(self):
        tp = lanes.parts_module()
        self.assertEqual(lanes.files("standard"), tp.lane_files("standard"))
        self.assertEqual(lanes.files("advanced"), [name for name in tp.lane_files("advanced") if name.startswith("tests/")])
        self.assertGreater(len(lanes.files("standard")), 500)

    def test_each_lane_runs_with_its_editions_environment(self):
        tp = lanes.parts_module()
        self.assertEqual(lanes.suites("standard"), (("tests", tp.STANDARD),))
        self.assertEqual(lanes.suites("advanced"), (("tests", tp.ADVANCED),))

    def test_the_rust_core_is_asked_for_and_the_rust_sides_guards_are_set(self):
        self.assertEqual(lanes.ENVIRONMENT, {"CODEX_AR_CORE": "rust", "CAR_NO_REAL_ENGINE": "1", "CAR_NO_POWER_ACTION": "1",
                                             "CAR_NO_REAL_POWER": "1", "CAR_NO_REAL_LAUNCH": "1",
                                             "CAR_NO_REAL_SECRETS": "1", "CAR_NO_REAL_NETWORK": "1"})

    def test_a_part_runs_through_test_parts_with_the_rust_core_and_the_lanes_own_suites(self):
        tp = lanes.parts_module()
        seen = {}

        def main(argv):
            seen.update(argv=list(argv), core=os.environ.get("CODEX_AR_CORE"), lanes=dict(tp.LANES))
            record = argv[argv.index("--outcomes") + 1]
            Path(record).write_text(json.dumps({"files": [], "outcomes": {}}), encoding="utf-8")
            return 0

        original = tp.LANES
        try:
            with unittest.mock.patch.object(tp, "main", main), unittest.mock.patch.dict(os.environ, {}):
                self.assertEqual(lanes.run_lane("advanced", (2, 6), ["-v"], None, []), 0)
        finally:
            tp.LANES = original
        self.assertEqual(seen["core"], "rust")
        self.assertEqual(seen["argv"][:2], ["--lane", "advanced"])
        self.assertIn("--part", seen["argv"])
        self.assertEqual(seen["argv"][seen["argv"].index("--part") + 1], "2/6")
        self.assertEqual(seen["lanes"]["advanced"], (("tests", tp.ADVANCED),))
        # The standard and release lanes of the copy are test_parts' own.
        self.assertEqual(seen["lanes"]["release"], original["release"])


class MustRunTests(unittest.TestCase):
    HOOK = "tests/test_hook_launcher.py"
    # Tests of a skip that says so, and this file: no test of theirs reads a build.
    PLANTED = {"tests/test_release_rust_payload.py", "tests/test_rust_lanes.py"}

    def setUp(self):
        self.jobs = _jobs()

    def test_a_skip_for_want_of_a_build_fails_the_run_whatever_the_file(self):
        """As the lane meets it: planted files, each through the worker every part starts."""
        plants = {"says": ("not built: D:/x/examples/probe.exe (cargo build)", 1), "has": ("cargo has not built x.exe", 1),
                  "none": ("cargo has built no release program in here", 1), "class": ("the core is not built", 1),
                  "sub": ("not built here: x.exe", 1), "other": ("no Windows PowerShell", 0),
                  "twin": ("a check the Rust core cannot be asked; twin: src/rust/x.rs", 0)}
        bodies = {"class": "    @classmethod\n    def setUpClass(cls):\n        raise unittest.SkipTest(%r)\n"
                           "    def test_it(self):\n        pass\n",
                  "sub": "    def test_it(self):\n        with self.subTest(name='x'):\n            self.skipTest(%r)\n"}
        with tempfile.TemporaryDirectory(prefix="car-lanes-") as folder:
            root = Path(folder).resolve()
            for part in ("tests/rustdiff", "tests/data", "scripts"):
                (root / part).mkdir(parents=True)
            tp = lanes.parts_module()
            (root / "scripts" / "test_parts.py").write_bytes((ROOT / "scripts" / "test_parts.py").read_bytes())
            for name, (reason, _code) in plants.items():
                body = bodies.get(name, "    def test_it(self):\n        self.skipTest(%r)\n") % reason
                (root / "tests" / ("test_%s.py" % name)).write_text(
                    "import unittest\nclass T(unittest.TestCase):\n%s    def test_runs(self):\n        pass\n" % body, encoding="utf-8")
            said = []
            environment = {name: value for name, value in os.environ.items() if name != "CODEX_AR_CORE"}
            with unittest.mock.patch.dict(os.environ, environment, clear=True), \
                    unittest.mock.patch.object(lanes, "ENVIRONMENT", {}), \
                    unittest.mock.patch.object(tp, "ROOT", root), \
                    unittest.mock.patch.object(tp, "__file__", str(root / "scripts" / "test_parts.py")), \
                    unittest.mock.patch.object(tp, "write_out", lambda data: None), \
                    unittest.mock.patch.object(tp, "say", said.append):
                for name, (reason, code) in plants.items():
                    for lane in lanes.LANES:
                        with self.subTest(plant=name, lane=lane):
                            said.clear()
                            self.assertEqual(lanes.run_files(lane, ["tests/test_%s.py" % name], None, False, []), code)
                            self.assertEqual(sum(reason in line for line in said if line.startswith("::error ")), code)

    def test_a_part_of_a_lane_fails_by_the_same_look(self):
        tp = lanes.parts_module()
        for reason, code in (("not built: probe.exe", 1), ("no Windows PowerShell", 0)):
            def main(argv):
                Path(argv[argv.index("--outcomes") + 1]).write_text(json.dumps({
                    "files": ["tests/test_x.py"], "outcomes": {"test_x.T.test_a": "skip"}, "skips": {"test_x.T.test_a": reason}}),
                    encoding="utf-8")
                return 0
            with self.subTest(reason), unittest.mock.patch.object(tp, "LANES", tp.LANES), unittest.mock.patch.object(tp, "main", main), \
                    unittest.mock.patch.object(tp, "say"), unittest.mock.patch.dict(os.environ, {}):
                self.assertEqual(lanes.run_lane("standard", (1, 7), [], None, []), code)

    def test_only_what_the_package_job_proves_may_say_so(self):
        setup = "not built here: CodexAutoResume-Advanced-Setup-v0.6.30.exe"
        record = "x.exe was not built by cargo in this checkout (no x.d)"
        for test, reason, fails in (("test_rust_release.A.test_b (edition='advanced')", setup, 0), ("test_x.A.test_b", setup, 1),
                                    ("test_rust_release.A.test_b", "not built here: codex-auto-resume.exe", 1),
                                    ("test_launcher_provenance.A.test_b", record, 0),
                                    ("test_launcher_provenance.A.test_b", "x.exe is not built here", 1),
                                    ("setUpClass (test_rust_release.A)", "not built: cargo build --release", 1)):
            with self.subTest(test=test, reason=reason):
                self.assertEqual(len(lanes.unbuilt({"skips": {test: reason}})), fails)

    def test_the_word_for_all_of_them_is_every_file_that_reads_a_build(self):
        with unittest.mock.patch.object(lanes, "missing", lambda must: []), unittest.mock.patch.dict(os.environ), \
                unittest.mock.patch.object(lanes, "surface_probe", lambda: "painter"), \
                unittest.mock.patch.object(lanes, "run_lane", return_value=0) as run:
            self.assertEqual(lanes.main(["--lane", "standard", "--part", "1/7", "--must-run", "built"]), 0)
        self.assertEqual(run.call_args.args[4], sorted(lanes.MUST_RUN))

    def test_a_skip_in_a_file_of_this_part_fails_it(self):
        document = {"files": [self.HOOK], "outcomes": {"test_hook_launcher.SourceTests.test_a": "pass",
                                                        "test_hook_launcher.BuiltTests.test_b": "skip"}}
        found = lanes.unrun(document, [self.HOOK])
        self.assertEqual(len(found), 1)
        self.assertIn("1 of its 2 tests skipped", found[0])

    def test_a_file_whose_tests_all_ran_passes_and_another_parts_file_is_not_asked(self):
        ran = {"files": [self.HOOK], "outcomes": {"test_hook_launcher.BuiltTests.test_b": "pass",
                                                   "test_hook_launcherx.Other.test_c": "skip"}}
        self.assertEqual(lanes.unrun(ran, [self.HOOK]), [])
        self.assertEqual(lanes.unrun({"files": ["tests/test_other.py"], "outcomes": {}}, [self.HOOK]), [])

    def test_a_file_of_this_part_with_no_test_run_fails_it(self):
        self.assertEqual(lanes.unrun({"files": [self.HOOK], "outcomes": {}}, [self.HOOK]),
                         ["%s: no test of it ran" % self.HOOK])

    def test_a_lane_whose_part_skipped_one_ends_with_one(self):
        tp = lanes.parts_module()

        def main(argv):
            record = argv[argv.index("--outcomes") + 1]
            Path(record).write_text(json.dumps({"files": [self.HOOK], "outcomes": {
                "test_hook_launcher.BuiltTests.test_b": "skip"}}), encoding="utf-8")
            return 0

        original = tp.LANES
        try:
            with unittest.mock.patch.object(tp, "main", main), unittest.mock.patch.object(tp, "say"), \
                    unittest.mock.patch.dict(os.environ, {}):
                self.assertEqual(lanes.run_lane("standard", (1, 6), [], None, [self.HOOK]), 1)
        finally:
            tp.LANES = original

    def test_each_must_run_file_names_the_build_it_reads_and_a_missing_build_is_named(self):
        for path, builds in lanes.MUST_RUN.items():
            with self.subTest(path=path):
                self.assertTrue((ROOT / path).is_file())
                self.assertTrue(builds)
                for built in builds:
                    self.assertRegex(built, r"^src/(advanced/)?rust/target/(proofreg/)?release/")
        # Every file that can skip for want of a build is one of them, or one the package job runs whole.
        texts = {path.relative_to(ROOT).as_posix(): path.read_text(encoding="utf-8") for path in (ROOT / "tests").glob("test_*.py")}
        skips = {name for name, text in texts.items()
                 if re.search(r"proofs\.SKIP|(?:[Ss]kip\w*|return)\b.*\b(?:not built|built no)\b", text)}
        while more := {name for name, text in texts.items() if name not in skips
                       and any("tests/%s.py" % each in skips for each in re.findall(r"(?m)^import (test_\w+)", text))}:
            skips |= more
        self.assertEqual(skips - {path for path, _said in lanes.IN_PACKAGE} - self.PLANTED, {
            path for path in lanes.MUST_RUN if path.startswith("tests/")})
        package = " ".join(_run(_step(self.jobs["package"], step)) for step in (
            "The installer's proofs on scratch homes", "The programs cargo built here are this tree's")).split()
        for path, _said in lanes.IN_PACKAGE:
            self.assertIn(Path(path).stem, package)
        with tempfile.TemporaryDirectory() as scratch:
            with unittest.mock.patch.object(lanes, "ROOT", Path(scratch)):
                found = lanes.missing([self.HOOK])
                every = lanes.missing(sorted(lanes.MUST_RUN))
        self.assertEqual(len(found), 1)
        self.assertIn("codex-auto-resume-hook.exe", found[0])
        self.assertEqual(len(every), sum(len(builds) for builds in lanes.MUST_RUN.values()))
        self.assertEqual(lanes.missing(["tests/test_other.py"]), [])

    def test_the_command_refuses_before_running_where_a_build_is_missing(self):
        with tempfile.TemporaryDirectory() as scratch:
            (Path(scratch) / "tests").mkdir()
            (Path(scratch) / self.HOOK).write_text("", encoding="utf-8")
            with unittest.mock.patch.object(lanes, "ROOT", Path(scratch)), \
                    unittest.mock.patch.object(lanes, "run_lane") as run, \
                    unittest.mock.patch("builtins.print"):
                self.assertEqual(lanes.main(["--lane", "standard", "--part", "1/6", "--must-run", self.HOOK]), 1)
            run.assert_not_called()


class ProxyTests(unittest.TestCase):
    def test_every_green_file_is_run_once_however_it_is_dealt(self):
        ledger = lanes._load("rustdiff_advproxy_ledger", ROOT / "tests" / "rustdiff" / "advproxy" / "ledger.py")
        everything = lanes.proxy_files(None)
        self.assertEqual(everything, sorted(ledger.GREEN))
        self.assertGreater(len(everything), 50)
        dealt = [lanes.proxy_files((index, 3)) for index in (1, 2, 3)]
        self.assertEqual(sorted(name for part in dealt for name in part), everything)

    def test_the_proxy_runs_in_the_parts_of_the_workflow_and_the_deal_is_the_same_every_time(self):
        declared = int(re.search(r'(?m)^          PARTS: "(\d+)"\s*$', _jobs()["rust-proxy"]).group(1))
        dealt = [lanes.proxy_files((index, declared)) for index in range(1, declared + 1)]
        self.assertEqual(dealt, [lanes.proxy_files((index, declared)) for index in range(1, declared + 1)])
        self.assertTrue(all(dealt))

    def test_the_proxy_takes_no_suite_option(self):
        for extra in (["--files", "tests/test_x.py"], ["--must-run", "tests/test_hook_launcher.py"]):
            with self.subTest(extra=extra):
                with self.assertRaises(SystemExit), unittest.mock.patch("sys.stderr"):
                    lanes.main(["--proxy", *extra])


# --- the Rust gate: test.yml's call, main's view, the Rust CLI smoke (seat gate, v0.6.27-beta.3) -------------------------

MAIN_VIEW = ("rust-main-view", "rust-main-view-proxy")
TESTS = ROOT / ".github" / "workflows" / "test.yml"
STRIP = "Take every Korean source off, as a promotion to main does"


class MainViewTests(unittest.TestCase):
    """test.yml's main-tree job ran the release lane on dev's tree with every Korean source taken off; on the Rust core
    that is rust.yml's two main-view jobs (the standard lane and the proxy) and the main-tree half of test.yml's `rest`.
    Held here: they run only where test.yml asks, on rust-build's build, every part of each, the Korean taken off the
    index before the suite, the tree named main, and the same run lines as the lanes they mirror."""

    def setUp(self):
        self.jobs = _jobs()

    def test_they_run_only_in_test_yml_s_call_and_on_the_one_build(self):
        for name in MAIN_VIEW:
            with self.subTest(job=name):
                job = self.jobs[name]
                self.assertRegex(job, r"(?m)^    needs: rust-build\s*$")
                self.assertEqual(_if(job), GUARD + " && !inputs.documents && inputs.main_view")
                for values, runs in (({"inputs.main_view": True}, True), ({"inputs.main_view": False}, False),
                                     ({"inputs.main_view": None}, False),
                                     ({"inputs.main_view": True, "github.repository": "someone/fork"}, False)):
                    self.assertEqual(bool(conditions.evaluate(_if(job), dict({"github.repository": PUBLIC, "inputs.documents": None}, **values))),
                                     runs, values)
                taken = _step(job, "Take the Rust build")
                self.assertIn("name: rust-release-build", taken)
                self.assertEqual(job.count("uses: actions/checkout@"), 1)
                for line in ("persist-credentials: false", "fetch-depth: 0", 'python-version: "3.14.10"',
                             "fail-fast: false", "timeout-minutes: 90"):
                    self.assertIn(line, job)
                self.assertNotIn("secrets.", job)
        on = re.search(r"(?ms)^on:\n(.*?)(?=^\S)", _text()).group(1)
        call = on[on.index("  workflow_call:\n"):]
        for name in ("gate", "documents", "main_view"):
            self.assertRegex(call, r"(?m)^      %s:\n(?:        .*\n)*?        type: boolean\n" % name)
            self.assertRegex(call, r"(?m)^      %s:\n(?:        .*\n)*?        default: false\n" % name)

    def test_every_part_of_each_runs_as_the_lane_it_mirrors_counts_it(self):
        for name, mirror in (("rust-main-view", "rust-core"), ("rust-main-view-proxy", "rust-proxy")):
            with self.subTest(job=name):
                listed = re.search(r"(?m)^        part: \[([\d, ]+)\]\s*$", self.jobs[name]).group(1)
                declared = re.search(r'(?m)^          PARTS: "(\d+)"\s*$', self.jobs[name]).group(1)
                self.assertEqual([int(each) for each in listed.split(",")], list(range(1, int(declared) + 1)))
                self.assertEqual(declared, re.search(r'(?m)^          PARTS: "(\d+)"\s*$', self.jobs[mirror]).group(1))
                self.assertNotIn("exclude:", self.jobs[name])

    def test_the_korean_comes_off_the_index_before_the_suite_and_the_tree_is_named_main(self):
        for name, suites in (("rust-main-view", ("Run the standard lane on main's tree on the Rust core, this part",)),
                             ("rust-main-view-proxy", ("The advanced proxy's GREEN files on main's tree, on the reference "
                                                       "and on Rust, this part",
                                                       "The advanced window test that reads the real MCP launcher, on "
                                                       "main's tree"))):
            job = self.jobs[name]
            strip = _step(job, STRIP)
            self.assertIn("git rm -q --ignore-unmatch -- '*.ko.md'", strip)
            self.assertIn("test -z \"$(git ls-files -- '*.ko.md')\"", strip)
            for suite in suites:
                with self.subTest(job=name, step=suite):
                    self.assertLess(job.index("- name: " + STRIP), job.index("- name: " + suite))
                    self.assertIn("CODEX_AR_TREE: main", _step(job, suite))
        for name in ("rust-core", "rust-proxy"):
            self.assertNotIn("CODEX_AR_TREE", self.jobs[name], "dev's tree is dev's")

    def test_the_run_lines_are_the_lanes_own(self):
        core = _run(_step(self.jobs["rust-main-view"], "Run the standard lane on main's tree on the Rust core, this part"))
        self.assertEqual(core, 'python tests/rustdiff/rust_lanes.py --lane standard --part "$env:PART/$env:PARTS" -v '
                               '--annotate --outcomes "$env:RUNNER_TEMP\\outcomes.json" --must-run built')
        proxy = self.jobs["rust-main-view-proxy"]
        run = _run(_step(proxy, "The advanced proxy's GREEN files on main's tree, on the reference and on Rust, this part"))
        self.assertEqual(run, 'python tests/rustdiff/rust_lanes.py --proxy --part "$env:PART/$env:PARTS" '
                              '--reference-python bundled --report "$env:RUNNER_TEMP\\proxy-report.txt" '
                              '--outcomes "$env:RUNNER_TEMP\\proxy-outcomes.json"')
        page = _step(proxy, "The advanced window test that reads the real MCP launcher, on main's tree")
        self.assertIn("if: always() && matrix.part == 3", page, "the last part")
        self.assertEqual(re.findall(r"--files (\S+)", _run(page)), list(lanes.FILES_STEP))
        self.assertIn("--must-run src/advanced/tests/test_advanced_page_standard.py", _run(page))

    def test_no_proxy_step_opts_into_the_live_wmi_test(self):
        """The proxy forwards wmi_escape.probe to car-adv, which makes no job or process there
        (tests/rustdiff/advproxy/proxy5d_wmi.py): under CODEX_AR_LIVE_WMI=1 its live test can only fail on Rust (run
        47680504022, both proxy jobs' part 4). It skips on both lanes; tests/held_ledger.json names what holds it."""
        for name, title in (("rust-proxy", "The advanced proxy's GREEN files, on the reference and on Rust, this part"),
                            ("rust-main-view-proxy", "The advanced proxy's GREEN files on main's tree, on the reference "
                                                     "and on Rust, this part")):
            with self.subTest(job=name):
                self.assertNotRegex(self.jobs[name], r"(?m)^\s+CODEX_AR_LIVE_WMI:")
                self.assertIn("CODEX_AR_SCHEMA_DIR: ${{ github.workspace }}/src/advanced/tests/data/app-server-schema",
                              _step(self.jobs[name], title))
        self.assertNotRegex(_text(), r"(?m)^\s+CODEX_AR_LIVE_WMI:", "no Rust job runs the live chain through the proxy")

    def test_what_they_keep_is_never_read_as_seconds(self):
        for name in MAIN_VIEW:
            with self.subTest(job=name):
                names = re.findall(r"(?m)^          name: (.+?)\s*$", self.jobs[name])
                self.assertEqual(names, ["rust-release-build", name + "-${{ matrix.part }}"])
                self.assertNotIn("seconds.json", self.jobs[name])
        durations = (ROOT / ".github" / "workflows" / "rust-durations.yml").read_text(encoding="utf-8")
        self.assertIn("-p 'rust-outcomes-*' -p 'rust-proxy-*'", durations, "rust-main-view-* is matched by neither")

    def test_test_yml_calls_this_file_with_its_own_group_and_main_s_view_where_the_tree_is_not_main_s(self):
        tests = TESTS.read_text(encoding="utf-8").replace("\r\n", "\n")
        call = re.search(r"(?ms)^  rust:\n(.*?)(?=^  [A-Za-z0-9_-]+:\n|\Z)", tests).group(1)
        self.assertIn("    uses: ./.github/workflows/rust.yml\n", call)
        self.assertIn("      gate: true\n", call)
        self.assertNotIn("release:", call)
        self.assertNotIn("secrets", call)
        view = re.search(r"(?m)^      main_view: \$\{\{(.*)\}\}\s*$", call).group(1)
        for ref, base, wanted in (("refs/heads/dev", "", True), ("refs/heads/main", "", False),
                                  ("refs/pull/7/merge", "dev", True), ("refs/pull/7/merge", "main", False),
                                  ("refs/heads/wip/gate", "", True)):
            with self.subTest(ref=ref, base=base):
                self.assertIs(bool(conditions.evaluate(view, {"github.ref": ref, "github.base_ref": base})), wanted)


class RustSmokeTests(unittest.TestCase):
    """test.yml's lanes ran `python src\\auto_resume.py --home <scratch> --quiet` install, status, install, uninstall,
    uninstall, once per lane; from the gate (v0.6.27-beta.3) the program each edition ships runs them, in rust-core's first
    part of that edition, with every command's exit code counted and the real-world guards set."""

    STEP = "CLI smoke test in an isolated home, the edition's Rust program"

    def setUp(self):
        self.core = _jobs()["rust-core"]
        self.step = _step(self.core, self.STEP)

    def test_it_runs_once_per_edition_after_the_build_is_taken(self):
        self.assertIn("if: matrix.part == 1", self.step)
        self.assertRegex(self.core, r"(?m)^        edition: \[standard, advanced\]\s*$")
        self.assertLess(self.core.index("Take the Rust build"), self.core.index(self.STEP))
        self.assertIn("shell: pwsh", self.step)

    def test_it_runs_the_editions_own_program(self):
        cli = re.search(r"(?m)^          CLI: \$\{\{(.*)\}\}\s*$", self.step).group(1)
        for edition, wanted in (("standard", "src\\rust\\target\\release\\codex-auto-resume.exe"),
                                ("advanced", "src\\advanced\\rust\\target\\release\\codex-auto-resume.exe")):
            self.assertEqual(conditions.evaluate(cli, {"matrix.edition": edition}), wanted)
        build = _step(_jobs()["rust-build"], "Keep the binaries for the lanes")
        for glob in ("src/rust/target/release/*.exe", "src/advanced/rust/target/release/*.exe"):
            self.assertIn(glob, build)

    def test_every_command_counts_and_the_guards_are_set(self):
        script = self.step.split("run: |", 1)[1]
        self.assertIn("foreach ($verb in 'install', 'status', 'install', 'uninstall', 'uninstall') {", script)
        self.assertIn("& $env:CLI --home $home_dir --quiet $verb", script)
        self.assertIn("if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }", script)
        self.assertLess(script.index("& $env:CLI"), script.index("if ($LASTEXITCODE -ne 0)"))
        self.assertIn('$home_dir = "${{ runner.temp }}\\ar-home"', script)
        self.assertIn(r"CAR_NO_REAL_REGISTRY: ${{ runner.temp }}\smoke-registry", self.step)
        for name, value in lanes.ENVIRONMENT.items():
            if name != "CODEX_AR_CORE":
                with self.subTest(guard=name):
                    self.assertIn('%s: "%s"' % (name, value), self.step)


# --- the release run (seat relrust) ------------------------------------------------------------------------------------

RELEASE = ROOT / ".github" / "workflows" / "release.yml"
PUBLIC = "songyb111-gachon/codex-auto-resume-windows"
conditions = _load("workflow_conditions_for_rust_lanes", ROOT / "tests" / "workflow_conditions.py")


def _release_text() -> str:
    return RELEASE.read_text(encoding="utf-8").replace("\r\n", "\n")


def _release_jobs() -> dict:
    body = _release_text().split("\njobs:\n", 1)[1]
    return {found.group(1): found.group(2)
            for found in re.finditer(r"^  ([A-Za-z0-9_-]+):\n(.*?)(?=^  [A-Za-z0-9_-]+:\n|\Z)", body, re.M | re.S)}


def _if(job: str) -> str:
    found = re.search(r"(?m)^    if: (.+)$", job)
    assert found is not None, "the job has no if"
    return found.group(1).strip()


def _needs(job: str) -> list:
    found = re.search(r"(?m)^    needs: \[?([A-Za-z0-9_, -]+?)\]?\s*$", job)
    return [] if found is None else [name.strip() for name in found.group(1).split(",")]


class ReleaseCallTests(unittest.TestCase):
    """From the v0.6.27 first beta (maintainer, 2026-12-04, DECISIONS.md "첫베타") the release run's tests are rust.yml's jobs,
    called by release.yml's `rust` job, and `build` waits for them: one definition of each Rust check on dev and on the tag.
    Each test here fails when the release could build without them, lose a lane, run them in a private copy, or have them
    cancelled."""

    def test_rust_yml_can_be_called_with_the_releases_inputs_and_answers_whether_it_tested(self):
        on = re.search(r"(?ms)^on:\n(.*?)(?=^\S)", _text()).group(1)
        for trigger in ("  push:\n", "  workflow_dispatch:\n", "  workflow_call:\n"):
            self.assertIn(trigger, on)
        call = on[on.index("  workflow_call:\n"):]
        self.assertRegex(call, r"(?m)^      release:\n(?:        .*\n)*?        type: boolean\n")
        self.assertRegex(call, r"(?m)^      release:\n(?:        .*\n)*?        default: false\n")
        self.assertRegex(call, r"(?m)^      ref:\n(?:        .*\n)*?        type: string\n")
        self.assertIn("        value: ${{ jobs.release-gate.outputs.tested }}\n", call)

    def test_the_release_calls_every_rust_job_on_the_commit_its_build_builds(self):
        jobs = _release_jobs()
        rust = jobs["rust"]
        self.assertIn("    uses: ./.github/workflows/rust.yml\n", rust)
        self.assertRegex(rust, r"(?m)^      release: true\s*$")
        self.assertIn("      ref: ${{ github.event.inputs.ref || github.sha }}\n", rust)
        self.assertIn("          ref: ${{ github.event.inputs.ref || github.sha }}\n", jobs["build"])
        self.assertNotIn("secrets", rust, "no Rust job needs a secret")
        text = _text()
        self.assertGreater(text.count("uses: actions/checkout@"), 0)
        self.assertEqual(text.count("          ref: ${{ inputs.ref }}\n"), text.count("uses: actions/checkout@"),
                         "every job of the call checks out the release's commit")

    def test_no_lane_is_left_out_of_the_releases_call(self):
        jobs = _jobs()
        gate = jobs["release-gate"]
        # Every job but main's view (test.yml's alone, MainViewTests) is one the release's word waits for.
        self.assertEqual(sorted(_needs(gate)), sorted(name for name in jobs if name != "release-gate"
                                                     and name not in MAIN_VIEW))
        for name in ("rust", "rust-tests", "rebuild", "package", "builds", "rust-build", "rust-core", "rust-proxy"):
            self.assertIn(name, _needs(gate))
        # Every lane runs on a fresh release. test_release_reuse varies every dependency on both paths.
        values = {"github.repository": PUBLIC, "inputs.release": True, "inputs.reuse": False,
                  "inputs.main_view": None, "inputs.documents": None, "cancelled()": False}
        values.update({f"needs.{name}.result": "success" for name in _needs(gate)})
        for name, block in jobs.items():
            self.assertEqual(bool(conditions.evaluate(_if(block), values)), name not in MAIN_VIEW, name)
        self.assertFalse(conditions.evaluate(_if(gate), values | {"inputs.release": None}))
        self.assertFalse(conditions.evaluate(_if(gate), values | {"github.repository": "someone/fork"}))
        self.assertIn("      tested: ${{ steps.passed.outputs.tested }}\n", gate)
        self.assertIn("          VERDICT: ${{ inputs.reuse && 'main' || 'true' }}\n", gate)
        self.assertIn('        run: echo "tested=$VERDICT" >> "$GITHUB_OUTPUT"\n', gate + "\n")
        self.assertRegex(jobs["rust-core"], r"(?m)^        edition: \[standard, advanced\]\s*$")
        for name in ("rust", "rust-core", "rust-proxy"):
            with self.subTest(matrix=name):
                self.assertIn("fail-fast: false", jobs[name])

    def test_the_build_waits_for_the_rust_jobs_and_their_word(self):
        jobs = _release_jobs()
        build = jobs["build"]
        self.assertIn("rust", _needs(build))
        self.assertIn("test", _needs(build))
        # publish waits for the build, the rustdiff call (tests/test_rust_diff_ci.py ReleaseTests) and the long days
        # (tests/test_long_days.py), which `previous` may have found on main.
        self.assertEqual(_needs(jobs["publish"]), ["previous", "build", "rustdiff", "long-days"])

        def builds(rust, tested, test="success", private=False, cancelled=False):
            return bool(conditions.evaluate(_if(build), {
                "needs.rust.result": rust, "needs.rust.outputs.tested": tested, "needs.test.result": test,
                "github.event.repository.private": private, "cancelled()": cancelled}))

        self.assertTrue(builds("success", "true"))
        for rust, tested in (("success", ""), ("success", None), ("failure", ""), ("cancelled", ""), ("skipped", "")):
            with self.subTest(rust=rust, tested=tested):
                self.assertFalse(builds(rust, tested))
        self.assertFalse(builds("success", "true", test="failure"))
        self.assertFalse(builds("success", "true", cancelled=True))
        self.assertTrue(builds("skipped", "", test="skipped", private=True))
        self.assertFalse(builds("skipped", "", test="skipped", private=False))

    def test_a_private_copy_runs_neither_test_job(self):
        jobs = _release_jobs()
        for name in ("previous", "rust", "test"):
            for private in (True, False):
                values = {"github.event.repository.private": private, "needs.previous.outputs.reuse": "",
                          "needs.previous.result": "success", "cancelled()": False}
                self.assertEqual(conditions.evaluate(_if(jobs[name]), values), not private, name)

    def test_no_release_can_be_cancelled_by_a_later_run(self):
        self.assertRegex(_release_text(), r"(?m)^concurrency:\n  group: release-\$\{\{ github\.ref \}\}\n"
                                          r"  cancel-in-progress: false\s*$")
        found = re.search(r"(?m)^concurrency:\n  group: (.+)\n  cancel-in-progress: (.+)$", _text())
        group, cancel = found.group(1).strip(), found.group(2).strip()
        self.assertNotIn("github.workflow", group, "a called workflow reads its caller's name there")
        # A release's call cancels nothing; a push still stands in for an older push.
        self.assertIs(conditions.evaluate(cancel, {"inputs.release": True}), False)
        self.assertIs(conditions.evaluate(cancel, {"inputs.release": None}), True)

        def rendered(release, ref, gate=None):
            return re.sub(r"\$\{\{(.*?)\}\}", lambda each: str(conditions.evaluate(
                each.group(1), {"inputs.release": release, "inputs.gate": gate, "github.ref": ref})), group)

        for ref in ("refs/tags/v0.6.27-beta", "refs/heads/dev", "refs/heads/main"):
            with self.subTest(ref=ref):
                self.assertEqual(rendered(None, ref), "rust-" + ref)
                self.assertNotEqual(rendered(True, ref), rendered(None, ref), "a push of the same ref would cancel it")
                self.assertNotEqual(rendered(True, ref), "release-" + ref, "release.yml's own group")
                # test.yml's call (seat gate) is a group of its own: a push of a branch rust.yml's trigger takes and a
                # dispatched test.yml run on it never cancel each other, and a release's call is never test.yml's.
                self.assertEqual(rendered(None, ref, gate=True), "rust-gate-" + ref)
                self.assertNotIn(rendered(None, ref, gate=True), (rendered(None, ref), rendered(True, ref),
                                                                  "tests-" + ref))
                self.assertEqual(rendered(True, ref, gate=None), rendered(True, ref, gate=False))

    def test_the_rest_is_every_file_of_the_release_lane_no_rust_job_runs(self):
        release, ran, rest = lanes.release_files(), lanes.rust_jobs(), lanes.release_rest()
        self.assertEqual(release, lanes.parts_module().lane_files("release"))
        # ... but the files T8 retired (RETIRED_T8), which no Rust job runs either and the release leaves out
        retired = {"src/advanced/tests/" + name for name in lanes.RETIRED_T8}
        self.assertLessEqual(retired, set(release) - set(ran))
        self.assertEqual(sorted(set(release) - set(ran) - retired), sorted(rest))
        self.assertEqual(len(rest), len(set(rest)))
        # Every file of tests/ runs in both core lanes; the proxy runs its GREEN files but the window modules.
        for name in release:
            if name.startswith("tests/"):
                self.assertEqual(ran.get(name), ["rust-core standard", "rust-core advanced"], name)
        ledger = lanes.deal.ledger()
        for name in rest:
            self.assertTrue(name.startswith("src/advanced/tests/"), name)
            short = name.split("/")[-1]
            self.assertTrue(ledger.page_file(short) or short not in ledger.GREEN, name)
        for name in lanes.FILES_STEP:
            self.assertNotIn(name, rest)
        # The step of rust.yml that runs FILES_STEP names exactly them.
        page = _step(_jobs()["rust-proxy"], "The advanced window test that reads the real MCP launcher")
        self.assertEqual(re.findall(r"--files (\S+)", _run(page)), list(lanes.FILES_STEP))
        # REFERENCE_ONLY names only files of the rest.
        self.assertLessEqual(set(lanes.REFERENCE_ONLY), {path.split("/")[-1] for path in rest})

    def test_the_rest_runs_as_the_release_lane_ran_it_on_python(self):
        tp = lanes.parts_module()
        calls = []

        def worker(suite, names, environment, verbose):
            calls.append((suite, list(names), dict(environment)))
            return 0, b"", {"ok": True, "counts": {"run": len(names)}}

        with unittest.mock.patch.object(tp, "run_worker", worker), \
                unittest.mock.patch.object(lanes, "release_rest", lambda: ["src/advanced/tests/test_advanced_a.py",
                                                                           "src/advanced/tests/test_advanced_b.py"]), \
                unittest.mock.patch.dict(os.environ, {}, clear=False), unittest.mock.patch.object(tp, "say", lambda text: None):
            os.environ.pop("CODEX_AR_CORE", None)
            self.assertEqual(lanes.main(["--release-rest", "-v"]), 0)
            self.assertNotIn("CODEX_AR_CORE", os.environ, "the Python core, as the release lane ran it")
        self.assertEqual(calls, [("src/advanced/tests", ["test_advanced_a.py", "test_advanced_b.py"], tp.ADVANCED)])
        # A part is a deal of the rest by the release lane's Python seconds, and the parts are the rest, each file once.
        rest = lanes.release_rest()
        dealt = tp.deal(rest, 2, dict(tp.python_load_durations("release")))
        self.assertTrue(all(dealt))
        self.assertEqual(sorted(name for part in dealt for name in part), sorted(rest))
        # And the job runs it in as many parts as its PARTS says.
        test = _release_jobs()["test"]
        parts = [int(each) for each in re.search(r"(?m)^        part: \[([\d, ]+)\]\s*$", test).group(1).split(",")]
        declared = int(re.search(r'(?m)^          PARTS: "(\d+)"\s*$', test).group(1))
        self.assertEqual(parts, list(range(1, declared + 1)))
        self.assertIn('run: python tests/rustdiff/rust_lanes.py --release-rest --part "$env:PART/$env:PARTS" -v '
                      '--annotate', test)

    def test_a_failed_part_of_the_rest_fails_the_job_and_one_that_ran_nothing_too(self):
        tp = lanes.parts_module()
        for record in ({"ok": False, "counts": {"run": 2}}, {"ok": True, "counts": {"run": 0}}, {}):
            with self.subTest(record=record):
                with unittest.mock.patch.object(tp, "run_worker", lambda *_: (0, b"", record)), \
                        unittest.mock.patch.object(lanes, "release_rest", lambda: ["src/advanced/tests/test_advanced_a.py"]), \
                        unittest.mock.patch.object(tp, "say", lambda text: None):
                    self.assertEqual(lanes.run_release_rest(None, False, False), 1)

    def test_the_inventory_counts_every_file_once_and_leaves_none_out(self):
        rows = lanes.inventory()
        self.assertEqual([row[0] for row in rows], lanes.release_files())
        rest = [row for row in rows if row[1] == "release.yml test (Python)"]
        self.assertEqual([row[0] for row in rest], lanes.release_rest())
        self.assertTrue(all(row[3] in ("core-independent", "reference-only") and row[2] for row in rest))
        # What the release leaves out is the retired files (RETIRED_T8) alone, each named, each with its dated entry.
        retired = [row for row in rows if row[3] == "retired"]
        self.assertEqual(sorted(row[0].rsplit("/", 1)[-1] for row in retired), sorted(lanes.RETIRED_T8))
        self.assertTrue(all(row[2] == lanes.RETIRED_T8[row[0].rsplit("/", 1)[-1]] for row in retired))
        self.assertEqual(len(rows), len([row for row in rows if not row[3]]) + len(rest) + len(retired))
        self.assertIn("left out of the release: %d (retired: %s)" % (
            len(retired), ", ".join(row[0].rsplit("/", 1)[-1] for row in retired) or "none"),
            lanes.inventory_lines(False)[2])

    def test_rust_yml_packs_under_the_manifests_version_and_names_no_release(self):
        """The package job ran with `--version 0.6.27-alpha` into the beta, whose manifest was 0.6.27-beta: a release's
        call would have built and audited an "alpha" payload. Each packing script takes .codex-plugin/plugin.json's
        version when given none, so rust.yml gives none, and no workflow names a release's version as a literal."""
        package = _jobs()["package"]
        for command in ("scripts/build/rust_release.py --edition standard", "scripts/build/rust_release.py --edition advanced",
                        "scripts/build/rust_edition_audit.py", "scripts/build/rust_legacy_bootstraps.py"):
            with self.subTest(command):
                found = [line for line in package.splitlines() if "python " + command in line]
                self.assertEqual(len(found), 1, command)
                self.assertNotIn("--version", found[0])
        for script, default in (("rust_release.py", "release = args.version or version()"),
                                ("rust_edition_audit.py", "release = args.version or rust_release.version()"),
                                ("rust_legacy_bootstraps.py", "version = args.version or rust_release.version()")):
            with self.subTest(script):
                source = (ROOT / "scripts" / "build" / script).read_text(encoding="utf-8")
                self.assertIn('parser.add_argument("--version", default=None', source)
                self.assertIn(default, source)
        make_release = (ROOT / "scripts" / "build" / "make_release.py").read_text(encoding="utf-8")
        self.assertIn('json.loads((ROOT / ".codex-plugin" / "plugin.json")', make_release)
        self.assertIn("return make_release.version()", (ROOT / "scripts" / "build" / "rust_release.py").read_text(encoding="utf-8"))
        literal = re.compile(r"--version\s+[\"']?v?\d+\.\d+\.\d+|\b\d+\.\d+\.\d+-(?:alpha|beta)\b")
        for workflow in sorted((ROOT / ".github" / "workflows").glob("*.yml")):
            code = [line for line in workflow.read_text(encoding="utf-8").splitlines()
                    if not line.lstrip().startswith("#")]
            with self.subTest(workflow.name):
                self.assertEqual([line.strip() for line in code if literal.search(line.split(" # ")[0])], [])


class RetiredT8Tests(unittest.TestCase):
    """DECISIONS.md T8 (the maintainer's yes of 2026-12-06, "the 8 reference-only advanced files kept until the final, then
    retired with dated entries"), brought into beta.8 by the maintainer's answer of 2026-12-14 (seat t8). A retired file
    leaves release.yml's `test` and test.yml's `rest` only: it stays in the tree, unedited (test_tag_amendments), and runs
    on in python-lanes.yml's weekly advanced lane on the Python reference; each of its test ids is RETIRED in
    tests/held_ledger.json by the same dated word, so the --held proof finds none of them lost. A reference-only file that
    still covers what car-adv ships is not T8's to retire: it stays in REFERENCE_ONLY until the maintainer says."""

    # Reference-only files whose subject car-adv ships (seat t8): the capability pairs (#42's rule, car-adv's own pairs
    # are not reached), the manual switch and the GitHub report (each waits for a product seam beta.8 may not add).
    KEPT = {"test_advanced_capability_pairs.py", "test_advanced_manual_switch.py", "test_advanced_report_github.py"}
    DATE = re.compile(r"\b20\d\d-\d\d-\d\d\b")

    @staticmethod
    def ids_of(name: str) -> list:
        import ast
        tree = ast.parse((ROOT / "src" / "advanced" / "tests" / name).read_text(encoding="utf-8"))
        return ["%s.%s.%s" % (name[:-3], node.name, item.name) for node in tree.body if isinstance(node, ast.ClassDef)
                for item in node.body if isinstance(item, ast.FunctionDef) and item.name.startswith("test")]

    def test_each_entry_is_dated_cites_the_decision_and_says_why(self):
        self.assertTrue(lanes.RETIRED_T8)
        for name, entry in lanes.RETIRED_T8.items():
            with self.subTest(name):
                self.assertTrue(entry.startswith("2026-12-14, "), "the day it was retired, first")
                self.assertIn("DECISIONS.md T8", entry)
                self.assertIn("the maintainer's yes of 2026-12-06", entry)
                self.assertIn("the maintainer's answer of 2026-12-14", entry)
                reason = entry.split("): ", 1)[1] if "): " in entry else ""
                self.assertGreater(len(reason.split()), 8, "the reason: what it tested and why the product has none")
                self.assertIn("D8", reason)

    def test_a_retired_file_is_in_the_tree_and_the_weekly_reference_lane_and_no_release_job(self):
        release, rest, ran = lanes.release_files(), lanes.release_rest(), lanes.rust_jobs()
        weekly = lanes.parts_module().lane_files("advanced")
        for name in lanes.RETIRED_T8:
            path = "src/advanced/tests/" + name
            with self.subTest(name):
                self.assertTrue((ROOT / path).is_file(), "a retired file stays in the tree, unedited")
                self.assertIn(path, release)
                self.assertIn(path, weekly, "python-lanes.yml's advanced lane runs it on the Python reference")
                self.assertNotIn(path, rest, "release.yml's test and test.yml's rest no longer run it")
                self.assertNotIn(path, ran, "a file a Rust job runs is not reference-only")
                self.assertNotIn(name, lanes.REFERENCE_ONLY, "retired, so no longer one the release still runs")

    def test_only_what_car_adv_does_not_ship_is_retired(self):
        self.assertEqual(set(lanes.RETIRED_T8) & self.KEPT, set())
        self.assertEqual(set(lanes.REFERENCE_ONLY), self.KEPT)
        rest = {path.rsplit("/", 1)[-1] for path in lanes.release_rest()}
        self.assertLessEqual(self.KEPT, rest, "a kept reference-only file still runs in the release")

    def test_every_test_id_of_a_retired_file_is_retired_in_the_held_ledger_by_the_same_word(self):
        ledger = json.loads((ROOT / "tests" / "held_ledger.json").read_text(encoding="utf-8"))
        wanted = set()
        for name in lanes.RETIRED_T8:
            ids = self.ids_of(name)
            self.assertTrue(ids, name)
            wanted.update(ids)
            for test_id in ids:
                with self.subTest(test_id):
                    entry = ledger.get(test_id)
                    self.assertIsInstance(entry, dict, "no held_ledger entry")
                    self.assertEqual(entry["kind"], "RETIRED")
                    self.assertRegex(entry["by"], self.DATE)
                    self.assertIn("T8", entry["by"])
                    self.assertIn("retired 2026-12-14", entry["by"])
                    self.assertIn("RETIRED_T8", entry["by"])
        cited = {test_id for test_id, entry in ledger.items()
                 if isinstance(entry, dict) and "RETIRED_T8" in str(entry.get("by", ""))}
        self.assertEqual(cited, wanted, "a ledger entry citing RETIRED_T8 names a test of a retired file, and only those")


if __name__ == "__main__":
    unittest.main()
