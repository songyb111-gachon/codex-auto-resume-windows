"""rust.yml's Rust-core lanes (gate check 2, seat gate2ci) and tests/rustdiff/rust_lanes.py, which they run.

Gate check 2 (DECISIONS.md "When the port may go to dev and main") asks the existing tests unedited on Rust: the whole
standard suite and the advanced files left after D8 by the advanced proxy. No lane of test.yml runs anything with
CODEX_AR_CORE=rust (plans/v0627-rust/TEST-EDITS.md "Lanes"), so rust.yml has three jobs for it: one release build of both
workspaces, the standard suite in each edition's lane on it in parts, and the proxy's GREEN files. Held here: the lanes'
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
        for name in ("rust-build", "rust-core", "rust-proxy"):
            with self.subTest(job=name):
                self.assertIn(name, self.jobs)
                self.assertRegex(self.jobs[name], r"(?m)^    if: %s\s*$" % re.escape(GUARD))
        for name in ("rust-core", "rust-proxy"):
            with self.subTest(job=name):
                self.assertRegex(self.jobs[name], r"(?m)^    needs: rust-build\s*$")

    def test_the_build_is_both_workspaces_release_locked_and_the_proxys_server(self):
        step = _step(self.jobs["rust-build"], "Build both workspaces (release, the checked flags) and the advanced proxy's server")
        for line in ("(cd rust && . tools/rustflags.sh release && cargo build --release --locked)",
                     "(cd advanced/rust && . tools/rustflags.sh release && cargo build --release --locked)",
                     "(cd advanced/rust && . tools/rustflags.sh release && cargo build --release --locked -p car-adv "
                     "--example advserve)",
                     # seat coreharness: the advanced lane's stub, with the advanced edition's plug
                     "(cd advanced/rust && . tools/rustflags.sh release && cargo build --release --locked -p car-adv-bin "
                     "--example car-core-stub)"):
            self.assertIn(line + "\n", step + "\n")
        self.assertIn("shell: bash", step)

    def test_what_the_build_keeps_is_what_the_lanes_read(self):
        upload = _step(self.jobs["rust-build"], "Keep the binaries for the lanes")
        globs = re.findall(r"(?m)^            (\S+)$", upload.split("path: |", 1)[1])
        self.assertIn("if-no-files-found: error", upload)
        # The shim's binary, the engine's and the surface's harness, the hook launcher, the MCP launcher, advserve.
        read = ["rust/target/release/car-core-stub.exe", "rust/target/release/car-harness.exe",
                "advanced/rust/target/release/examples/advserve.exe",
                "advanced/rust/target/release/examples/car-core-stub.exe", *lanes.MUST_RUN.values()]
        for path in read:
            with self.subTest(path=path):
                self.assertTrue(any(fnmatch.fnmatch(path, each) for each in globs), globs)
        for name in ("rust-core", "rust-proxy"):
            with self.subTest(job=name):
                taken = _step(self.jobs[name], "Take the Rust build")
                self.assertIn("name: rust-release-build", taken)
                self.assertIn("path: .\n", taken + "\n")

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

    def test_the_suite_step_is_this_parts_run_on_rust_with_the_hook_launcher_held_to_run(self):
        step = _step(self.jobs["rust-core"], "Run the suite on the Rust core, this part")
        self.assertIn("CODEX_AR_EDITION: ${{ matrix.edition }}", step)
        self.assertIn("PART: ${{ matrix.part }}", step)
        run = _run(step)
        self.assertTrue(run.startswith('python tests/rustdiff/rust_lanes.py --lane $env:CODEX_AR_EDITION '
                                       '--part "$env:PART/$env:PARTS" -v --annotate '), run)
        self.assertIn('--outcomes "$env:RUNNER_TEMP\\outcomes.json"', run)
        self.assertIn('--seconds "$env:RUNNER_TEMP\\seconds.json"', run)
        self.assertIn("--must-run tests/test_hook_launcher.py", run)
        self.assertLess(self.jobs["rust-core"].index("Take the Rust build"), self.jobs["rust-core"].index(
            "Run the suite on the Rust core, this part"))

    def test_the_proxy_job_runs_every_green_file_in_parts_and_the_real_launcher_check_once(self):
        proxy = self.jobs["rust-proxy"]
        self.assertRegex(proxy, r"(?m)^        part: \[1, 2, 3, 4\]\s*$")
        parts = [int(each) for each in re.search(r"(?m)^        part: \[([\d, ]+)\]\s*$", proxy).group(1).split(",")]
        declared = int(re.search(r'(?m)^          PARTS: "(\d+)"\s*$', proxy).group(1))
        self.assertEqual(parts, list(range(1, declared + 1)))
        self.assertIn("fail-fast: false", proxy)
        self.assertNotIn("exclude:", proxy)
        step = _step(proxy, "The advanced proxy's GREEN files, on the reference and on Rust, this part")
        self.assertIn("PART: ${{ matrix.part }}", step)
        self.assertEqual(_run(step), 'python tests/rustdiff/rust_lanes.py --proxy --part "$env:PART/$env:PARTS" '
                                     '--reference-python bundled --report "$env:RUNNER_TEMP\\proxy-report.txt" '
                                     '--seconds "$env:RUNNER_TEMP\\seconds.json"')
        page = _step(proxy, "The advanced window test that reads the real MCP launcher")
        # once in the run: in the last part only
        self.assertIn("if: always() && matrix.part == %d" % declared, page)
        run = _run(page)
        self.assertIn("--lane advanced --files advanced/tests/test_advanced_page_standard.py", run)
        self.assertIn("--must-run advanced/tests/test_advanced_page_standard.py", run)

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
        for name, minutes in (("rust-build", 90), ("rust-core", 90), ("rust-proxy", 90)):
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
        self.assertEqual(sorted(lanes.MUST_RUN), ["advanced/tests/test_advanced_page_standard.py", self.HOOK])
        for path, built in lanes.MUST_RUN.items():
            with self.subTest(path=path):
                self.assertTrue((ROOT / path).is_file())
                self.assertTrue(built.startswith(("rust/target/release/", "advanced/rust/target/release/")))
        with tempfile.TemporaryDirectory() as scratch:
            with unittest.mock.patch.object(lanes, "ROOT", Path(scratch)):
                found = lanes.missing([self.HOOK])
        self.assertEqual(len(found), 1)
        self.assertIn("codex-auto-resume-hook.exe", found[0])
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
        for extra in (["--files", "tests/test_x.py"], ["--outcomes", "x.json"]):
            with self.subTest(extra=extra):
                with self.assertRaises(SystemExit), unittest.mock.patch("sys.stderr"):
                    lanes.main(["--proxy", *extra])


if __name__ == "__main__":
    unittest.main()
