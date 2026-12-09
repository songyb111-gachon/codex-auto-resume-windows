"""The window modules run on one Python per edition (the maintainer, 2026-12-08: "하나로 줄이자").

tests/data/window_modules.json lists the test files every test of which needs the settings window compiled; test.yml runs
them on Python 3.13 alone - the quick run's Python - in each edition's lane, and 3.14 and 3.15 deal only the rest of the
lane into their parts (scripts/test_parts.py --window-modules without). What is held here:

* ListTests - the list is exactly what tests/windowscan.py finds in each edition's environment: every file whose every
  test needs a window build, and no other. A file with one test that does not need it is not a window module.
* ScannerTests - the scanner, on planted modules: a class fixture (its own or its base's through super()), a setUp, a
  test body, a helper method or an imported compile calling csc on the window's sources (or make_gui.ps1) is a window
  build; csc on a program of its own is not, a build only named is not, and a class that compiles nothing makes its
  module no window module.
* RunnerTests - test_parts' two shapes: the lane less the list, a part of it, the whole of it naming its files, --list,
  the seconds and outcomes it writes, and a list it cannot read.
* WorkflowTests - test.yml: the window modules on the first Python of the axis alone, the quick run's, in both editions
  and every part; every other Python without them; a quick run's 3.13 jobs the whole run's; and the refresh weighs both
  shapes (durations.yml).

That the parts of each shape are exactly the discovered suite, and the suite less the list's tests, for every count a
workflow uses, is scripts/test_parts.py --check's, run by tests/test_split_runs.py DiscoveredSuiteTests.
"""
from __future__ import annotations

import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import textwrap
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests"))

import test_split_runs as split  # noqa: E402
import windowscan  # noqa: E402

WORKFLOWS = ROOT / ".github" / "workflows"


def _runner():
    spec = importlib.util.spec_from_file_location("test_parts_for_window_modules", ROOT / "scripts" / "test_parts.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


parts = _runner()


def listed() -> list[str]:
    return json.loads(windowscan.LIST.read_text(encoding="utf-8"))["modules"]


POLICY = json.loads((ROOT / "scripts" / "python_support.json").read_text(encoding="utf-8"))
WINDOW_PYTHON = POLICY["blocking"][0]


@unittest.skipUnless("%d.%d" % sys.version_info[:2] == WINDOW_PYTHON,
                     "the list is held where the window modules run: Python %s's jobs (WorkflowTests)" % WINDOW_PYTHON)
class ListTests(unittest.TestCase):
    """The list against the scan: two fresh interpreters at once, one in each edition's environment, each importing only
    the files that can reach a window build at all (windowscan.candidates); about two minutes. It runs on the Python that
    runs the window modules (in both editions' lanes on every push), not again on 3.14's and 3.15's: the list is data, the
    same whichever Python reads it, and the scan is a sixth of a lane's imports."""

    @classmethod
    def setUpClass(cls):
        cls.answers = windowscan.scan_everywhere()

    def test_the_list_is_every_module_whose_every_test_needs_the_window_and_no_other(self):
        found = windowscan.window_modules(self.answers)
        self.assertEqual(listed(), found, "the window modules moved: `python tests/windowscan.py --write`, and look at "
                                          "what came on or went off")

    def test_each_edition_saw_every_window_module_it_runs(self):
        self.assertEqual(sorted(self.answers), ["advanced", "standard"])
        for name in listed():
            with self.subTest(name):
                lanes = ["standard", "advanced"] if name.startswith("tests/") else ["advanced"]
                for lane in lanes:
                    counts = self.answers[lane].get(name)
                    self.assertIsNotNone(counts, "%s was not scanned in the %s environment" % (name, lane))
                    self.assertGreater(counts["tests"], 0)
                    self.assertEqual(counts["window"], counts["tests"])

    def test_a_split_candidate_is_no_window_module(self):
        mixed = windowscan.mixed_modules(self.answers)
        self.assertTrue(mixed, "no module mixes window tests with others: the scan reads nothing")
        self.assertFalse(set(mixed) & set(listed()))

    def test_the_list_names_test_files_there_are_once_each_in_order(self):
        names = listed()
        self.assertEqual(names, sorted(set(names)))
        self.assertGreater(len(names), 20, "the list lost most of the window modules")
        for name in names:
            with self.subTest(name):
                self.assertTrue((ROOT / name).is_file())
                self.assertIn(name.rsplit("/", 1)[0], parts.SUITES)
        document = json.loads(windowscan.LIST.read_text(encoding="utf-8"))
        self.assertEqual(sorted(document), ["about", "modules"])
        self.assertIn("2026-12-08", document["about"])


class ScannerTests(unittest.TestCase):
    """windowscan's verdicts on planted modules in a folder of their own, followed as tests/ is."""

    HELPER = '''
        import subprocess
        from pathlib import Path
        CSC = Path(r"C:/Windows/Microsoft.NET/Framework64/v4.0.30319/csc.exe")
        GUI = Path(r"%s")

        def compile_window(folder):
            subprocess.run([str(CSC), "/out:" + str(folder), *[str(path) for path in GUI.glob("*.cs")]])

        def compile_other(folder):
            subprocess.run([str(CSC), "/out:" + str(folder), str(Path(folder) / "Program.cs")])

        def make_gui(folder):
            subprocess.run(["powershell.exe", "-File", str(Path(folder) / "make_gui.ps1")])
    '''
    PLANTED = '''
        import unittest
        import helper_planted as helper
        from helper_planted import compile_window

        class Fixture(unittest.TestCase):
            @classmethod
            def setUpClass(cls):
                cls.exe = compile_window("x")
            def test_a(self):
                pass
            def test_b(self):
                pass

        class EachTime(unittest.TestCase):
            def setUp(self):
                helper.make_gui("x")
            def test_c(self):
                pass

        class Through(unittest.TestCase):
            def build(self):
                return compile_window("x")
            def test_d(self):
                self.build()

        class Other(unittest.TestCase):
            @classmethod
            def setUpClass(cls):
                helper.compile_other("x")
            def test_e(self):
                pass

        class Source(unittest.TestCase):
            def test_f(self):
                self.assertTrue(compile_window)

        class Base(unittest.TestCase):
            @classmethod
            def setUpClass(cls):
                cls.exe = compile_window("x")

        class Later(Base):
            @classmethod
            def setUpClass(cls):
                super().setUpClass()
                cls.more = 1
            def test_g(self):
                pass
    '''

    def setUp(self):
        self.folder = Path(tempfile.mkdtemp(prefix="car-windowscan-"))
        self.addCleanup(shutil.rmtree, self.folder, True)
        gui = ROOT / "gui"
        (self.folder / "helper_planted.py").write_text(textwrap.dedent(self.HELPER % gui), encoding="utf-8")
        (self.folder / "test_planted.py").write_text(textwrap.dedent(self.PLANTED), encoding="utf-8")
        sys.path.insert(0, str(self.folder))
        self.addCleanup(sys.path.remove, str(self.folder))
        self.addCleanup(sys.modules.pop, "helper_planted", None)
        self.addCleanup(sys.modules.pop, "test_planted", None)

    def verdicts(self) -> dict:
        followed = windowscan.FOLLOWED + (os.path.normcase(str(self.folder)) + os.sep,)
        with mock.patch.object(windowscan, "FOLLOWED", followed):
            reach = windowscan.Reach()
            tests = windowscan.tests_of(unittest.TestLoader().discover(str(self.folder), pattern="test_planted.py",
                                                                        top_level_dir=str(self.folder)))
            return {test._testMethodName: windowscan.needs(reach, test) for test in tests}

    def test_what_reaches_a_window_build_and_what_does_not(self):
        # test_f names the build and never makes it; test_g's class makes it through super().
        self.assertEqual(self.verdicts(), {"test_a": True, "test_b": True, "test_c": True, "test_d": True,
                                           "test_e": False, "test_f": False, "test_g": True})

    def test_a_module_with_one_test_that_needs_none_of_it_is_mixed(self):
        answer = {"one": {"tests/test_planted.py": {"tests": 6, "window": 4}, "tests/test_all.py": {"tests": 2, "window": 2},
                          "tests/test_none.py": {"tests": 3, "window": 0}},
                  "two": {"tests/test_all.py": {"tests": 2, "window": 2}}}
        self.assertEqual(windowscan.window_modules(answer), ["tests/test_all.py"])
        self.assertEqual(windowscan.mixed_modules(answer), ["tests/test_planted.py"])
        # A file that is a window module in one environment and not in another is none.
        answer["two"]["tests/test_all.py"] = {"tests": 3, "window": 2}
        self.assertEqual(windowscan.window_modules(answer), [])

    def test_a_file_that_cannot_reach_a_build_is_not_imported(self):
        chosen = windowscan.candidates()
        self.assertEqual(sorted(chosen), sorted(parts.SUITES))
        for name in listed():
            suite, file = name.rsplit("/", 1)
            self.assertIn(file, chosen[suite])
        self.assertLess(len(chosen["tests"]), len(parts.suite_files("tests")), "every file is imported: no filter")


class RunnerTests(unittest.TestCase):
    """scripts/test_parts.py's two shapes of a lane."""

    WINDOW = ["tests/test_b.py", "advanced/tests/test_y.py"]
    FILES = {"tests": ["test_a.py", "test_b.py", "test_c.py"], "advanced/tests": ["test_x.py", "test_y.py"]}

    def setUp(self):
        folder = Path(tempfile.mkdtemp(prefix="car-window-list-"))
        self.addCleanup(shutil.rmtree, folder, True)
        self.list = folder / "window_modules.json"
        self.list.write_text(json.dumps({"about": "planted", "modules": self.WINDOW}), encoding="utf-8")
        for patch in (mock.patch.object(parts, "WINDOW_MODULES", self.list),
                      mock.patch.object(parts, "suite_files", lambda suite: list(self.FILES[suite]))):
            patch.start()
            self.addCleanup(patch.stop)

    def test_the_lane_without_its_window_modules_is_the_lane_less_the_list(self):
        self.assertEqual(parts.lane_files("advanced"), ["tests/test_a.py", "tests/test_b.py", "tests/test_c.py",
                                                         "advanced/tests/test_x.py", "advanced/tests/test_y.py"])
        self.assertEqual(parts.lane_files("advanced", False), ["tests/test_a.py", "tests/test_c.py",
                                                                "advanced/tests/test_x.py"])
        self.assertEqual(parts.lane_files("standard", False), ["tests/test_a.py", "tests/test_c.py"])
        for lane in ("standard", "advanced"):
            with self.subTest(lane):
                whole, rest = parts.lane_files(lane), parts.lane_files(lane, False)
                self.assertEqual(sorted(rest + [name for name in whole if name in self.WINDOW]), sorted(whole))

    def test_a_tree_with_no_list_has_no_window_modules(self):
        self.list.unlink()
        self.assertEqual(parts.window_modules(), frozenset())
        self.assertEqual(parts.lane_files("advanced", False), parts.lane_files("advanced"))

    def test_a_list_it_cannot_read_is_refused(self):
        for wrong in ("{", json.dumps({"modules": "tests/test_b.py"}), json.dumps({"modules": ["tests/helper.py"]}),
                      json.dumps({"modules": ["scripts/test_x.py"]}), json.dumps([1])):
            with self.subTest(wrong):
                self.list.write_text(wrong, encoding="utf-8")
                with self.assertRaises(SystemExit):
                    parts.window_modules()

    def run_part(self, part, count, window):
        seen = []

        def worker(suite, names, env, verbose):
            seen.append((suite, list(names)))
            return 0, b"", {"ok": True, "outcomes": {"%s.T.test" % suite: "pass"}, "counts": {"run": 1}}

        with mock.patch.object(parts, "say"), mock.patch.object(parts, "load_durations", lambda lane: {}):
            merged = parts.run_part("advanced", part, count, worker=worker, window=window)
        return seen, merged

    def test_the_whole_lane_without_its_window_modules_names_its_files(self):
        seen, merged = self.run_part(None, 1, False)
        self.assertEqual(seen, [("tests", ["test_a.py", "test_c.py"]), ("advanced/tests", ["test_x.py"])])
        self.assertEqual(merged["files"], ["tests/test_a.py", "tests/test_c.py", "advanced/tests/test_x.py"])
        self.assertEqual(merged["window"], "without")
        # The whole lane with them is still discover's to find.
        seen, merged = self.run_part(None, 1, True)
        self.assertEqual(seen, [("tests", []), ("advanced/tests", [])])
        self.assertNotIn("window", merged)

    def test_the_parts_without_them_are_the_rest_dealt(self):
        ran = []
        for part in (1, 2):
            seen, merged = self.run_part(part, 2, False)
            self.assertEqual(merged["part"], "%d/2" % part)
            ran += ["%s/%s" % (suite, name) for suite, names in seen for name in names]
        self.assertEqual(sorted(ran), sorted(parts.lane_files("advanced", False)))

    def test_the_seconds_and_outcomes_say_the_shape(self):
        folder = Path(tempfile.mkdtemp(prefix="car-window-seconds-"))
        self.addCleanup(shutil.rmtree, folder, True)
        merged = {"outcomes": {"x": "pass"}, "seconds": {"tests/test_a.py": 1.0}, "counts": {"run": 1}, "part": "1/2",
                  "files": ["tests/test_a.py"], "window": "without"}
        parts.write_seconds(str(folder / "seconds.json"), "advanced", 2, merged)
        parts.write_outcomes(str(folder / "outcomes.json"), "advanced", 2, merged)
        self.assertEqual(json.loads((folder / "seconds.json").read_text(encoding="utf-8"))["window"], "without")
        self.assertEqual(json.loads((folder / "outcomes.json").read_text(encoding="utf-8"))["window"], "without")
        # A seconds file of either shape merges.
        medians, files, _ = parts.read_seconds([folder / "seconds.json"])
        self.assertEqual(medians, {"advanced": {"tests/test_a.py": 1.0}})

    def test_the_list_command_deals_either_shape(self):
        said = []
        with mock.patch.object(parts, "say", said.append), mock.patch.object(parts, "load_durations", lambda lane: {}):
            self.assertEqual(parts.main(["--list", "--lane", "advanced", "--parts", "2", "--window-modules", "without"]), 0)
        shown = [line.strip() for line in said if line.startswith("  ")]
        self.assertEqual(sorted(shown), sorted(parts.lane_files("advanced", False)))
        self.assertTrue(all("without the window modules" in line for line in said if line.startswith("part ")))

    def test_the_refresh_weighs_and_holds_even_the_parts_without_them(self):
        self.assertEqual(parts.parse_parts_without_window("standard=4,advanced=5"), {"standard": 4, "advanced": 5})
        with self.assertRaises(SystemExit):
            parts.parse_parts_without_window("nowhere=3")
        seconds = {"tests/test_a.py": 10.0, "tests/test_b.py": 500.0, "tests/test_c.py": 10.0,
                   "advanced/tests/test_x.py": 10.0, "advanced/tests/test_y.py": 500.0}
        with mock.patch.object(parts, "load_durations", lambda lane, path=None: dict(seconds)):
            # Dealt with the window modules, two parts are 510 and 530 s; without them, 20 and 10.
            self.assertEqual(parts.uneven_lanes({"advanced": [2]}), [])
            self.assertTrue(parts.uneven_lanes({"advanced": [2]}, window=False))
        with mock.patch.object(parts, "read_durations", lambda path=None: ({}, {"advanced": dict(seconds)})):
            fresh = {"advanced": {"tests/test_a.py": 30.0}}
            self.assertEqual(parts.gains(fresh, {"advanced": 2}, window=False), {"advanced": (30.0, 30.0)})
            self.assertEqual(parts.gains(fresh, {"standard": 2}, window=False), {})


class WorkflowTests(unittest.TestCase):
    """test.yml runs the window modules on the quick run's Python alone, in both editions, and the rest everywhere."""

    def setUp(self):
        self.test = split.job(split.workflow("test.yml"), "test")
        self.matrix = self.test[self.test.index("\n    strategy:"):self.test.index("\n    steps:")]
        self.suite = split.step(self.test, "Run the automated test suite")
        self.policy = POLICY

    def test_the_window_modules_run_on_the_quick_runs_python_alone(self):
        jobs = split.matrix_jobs(self.matrix)
        shapes = {(job["python-version"], job["edition"], job["part"]): split.window_shape(self.suite, job) for job in jobs}
        self.assertEqual(set(shapes.values()), {"with", "without"})
        whole = sorted({python for (python, _, _), shape in shapes.items() if shape == "with"})
        quick = sorted({job["python-version"] for job in split.matrix_jobs(self.matrix, quick=True)})
        self.assertEqual(whole, ["3.13"])
        self.assertEqual(whole, [WINDOW_PYTHON], "ListTests runs where the window modules run")
        self.assertEqual(quick, whole, "the window modules' Python is the quick run's")
        self.assertEqual(whole, [self.policy["blocking"][0]], "the oldest Python held to, the first of the axis")
        # Every edition's whole lane, every part of it, on that Python; every other Python without the window modules.
        for edition in split.matrix_axis(self.matrix, "edition"):
            with self.subTest(edition):
                count = split.declared_parts(self.test, edition, "3.13")
                self.assertEqual(sorted(int(part) for (python, name, part), shape in shapes.items()
                                        if python == "3.13" and name == edition and shape == "with"),
                                 list(range(1, count + 1)))
                for python in self.policy["blocking"][1:]:
                    self.assertTrue(all(shape == "without" for (found, name, _), shape in shapes.items()
                                        if found == python and name == edition))
                    split.declared_parts(self.test, edition, python)    # its own parts are 1..its PARTS

    def test_a_quick_run_is_the_whole_runs_jobs_on_its_python(self):
        """A quick run is no reason to run a part the whole matrix leaves out, nor to leave one out it runs."""
        whole = [job for job in split.matrix_jobs(self.matrix) if job["python-version"] == "3.13"]
        self.assertEqual(split.matrix_jobs(self.matrix, quick=True), whole)

    def test_the_part_runner_is_told_the_shape(self):
        self.assertIn("--window-modules $env:WINDOW_MODULES", self.suite)
        self.assertIn("WINDOW_MODULES: ${{ matrix.python-version == '3.13' && 'with' || 'without' }}", self.suite)

    def test_the_expressions_read_as_github_reads_them(self):
        values = {"python-version": "3.14", "edition": "advanced"}
        self.assertEqual(split.evaluate("matrix.python-version == '3.13' && 'with' || 'without'", values), "without")
        self.assertEqual(split.evaluate("matrix.python-version == '3.13' && (matrix.edition == 'standard' && '4' || '6') "
                                        "|| (matrix.edition == 'standard' && '4' || '5')", values), "5")
        self.assertEqual(split.evaluate("matrix.edition == 'standard' && '4' || '6'", {"edition": "standard"}), "4")
        with self.assertRaises(AssertionError):
            split.evaluate("matrix.edition = 'standard'", values)

    def test_the_refresh_weighs_the_parts_of_both_shapes(self):
        durations = (WORKFLOWS / "durations.yml").read_text(encoding="utf-8")
        counts = split.without_window_parts(self.test)
        self.assertIn("--parts-without-window %s" % ",".join("%s=%d" % (lane, counts[lane])
                                                             for lane in ("standard", "advanced")), durations)
        self.assertIn("^lane [a-z]+( without the window modules)?: longest of", durations)


if __name__ == "__main__":
    unittest.main()
