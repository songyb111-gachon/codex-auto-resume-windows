"""How rust.yml deals its parts, and how the deal is refreshed (seat ciopt): tests/rustdiff/rust_deal.py, tests/data/rust_durations.json,
tests/rustdiff/rust_lanes.py's --proxy --part, --plan and --refresh-seconds, and .github/workflows/rust-durations.yml.

rust-core's parts were dealt by the Python lanes' seconds and took 18 to 58 minutes; rust-proxy was one job of 86 minutes. Held here:
every file of each lane runs once however the lane is dealt (the union of the parts is the lane, no file twice), the same inputs give
the same parts, a part is dealt by the Rust table's figure and by the Python lane's for a file the table lacks, no part is longer than
the plan says (so a deal that stops balancing, or a table that is dropped, fails), the refresh's rules (only enough of a gain or a
stale figure writes, only a whole run, never the Python tables, only `seconds.json`), and the refresh workflow's guards, which are
durations.yml's.

Nothing here runs a workflow, builds Rust or runs the suite.
"""
from __future__ import annotations

import contextlib
import importlib.util
import io
import json
from pathlib import Path
import re
import statistics
import sys
import tempfile
import unittest
import unittest.mock

ROOT = Path(__file__).resolve().parents[1]
WORKFLOWS = ROOT / ".github" / "workflows"
GUARD = "github.repository == 'songyb111-gachon/codex-auto-resume-windows'"
TRAILER = "Refreshed-by: .github/workflows/rust-durations.yml"


def _load(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


lanes = _load("rust_ci_deal_rust_lanes", ROOT / "tests" / "rustdiff" / "rust_lanes.py")
deal = lanes.deal


def _text(name: str) -> str:
    return (WORKFLOWS / name).read_text(encoding="utf-8").replace("\r\n", "\n")


def _declared(job: str, matrix: bool = True) -> int:
    """The parts rust.yml's job deals into: its PARTS, held equal to the matrix's list."""
    source = re.search(r"(?m)^  %s:\n(.*?)(?=^  [A-Za-z0-9_-]+:\n|\Z)" % re.escape(job), _text("rust.yml").split("\njobs:\n", 1)[1],
                       re.S).group(1)
    listed = [int(each) for each in re.search(r"(?m)^        part: \[([\d, ]+)\]\s*$", source).group(1).split(",")]
    count = int(re.search(r'(?m)^          PARTS: "(\d+)"\s*$', source).group(1))
    assert listed == list(range(1, count + 1)), (job, listed, count)
    return count


COUNTS = {"standard": _declared("rust-core"), "advanced": _declared("rust-core"), "proxy": _declared("rust-proxy")}


def _table(**by_lane) -> dict:
    return {"about": "x", "lanes": {lane: by_lane.get(lane, {}) for lane in deal.LANES}}


class TheTableTests(unittest.TestCase):
    def test_the_tracked_table_has_the_three_lanes_and_only_numbers(self):
        document = json.loads((ROOT / "tests" / "data" / "rust_durations.json").read_text(encoding="utf-8"))
        self.assertEqual(sorted(document), ["about", "lanes"])
        self.assertEqual(sorted(document["lanes"]), ["advanced", "proxy", "standard"])
        for lane, table in document["lanes"].items():
            for key, value in table.items():
                with self.subTest(lane=lane, key=key):
                    self.assertIsInstance(value, (int, float))
                    self.assertGreaterEqual(value, 0)

    def test_every_file_a_core_lane_runs_has_a_rust_figure(self):
        table = deal.read_table()
        for lane in deal.CORE_LANES:
            with self.subTest(lane=lane):
                lacking = [name for name in deal.lane_files(lane) if name not in table[lane]]
                self.assertLessEqual(len(lacking), 5, "%s - run python -X utf8 tests/rustdiff/rust_lanes.py --estimate-missing "
                                                      "in the commit that adds a test file" % lacking[:5])

    def test_the_table_keeps_to_files_the_lane_runs(self):
        table = deal.read_table()
        for lane in deal.LANES:
            with self.subTest(lane=lane):
                self.assertEqual(sorted(set(table[lane]) - set(deal.lane_files(lane))), [])

    def test_the_python_tables_are_not_the_rust_ones(self):
        """test.yml's durations stay Python's: the Rust lanes read them for what the Rust table lacks and never write them."""
        parts = deal.parts_module()
        plain = _load("rust_ci_deal_plain_test_parts", ROOT / "scripts" / "test_parts.py")
        file = deal.lane_files("standard")[0]
        with tempfile.TemporaryDirectory() as scratch:
            path = Path(scratch) / "rust.json"
            path.write_text(json.dumps(_table(standard={file: 12345.0})), encoding="utf-8")
            self.assertEqual(deal.core_durations("standard", path)[file], 12345.0)
            self.assertNotEqual(plain.load_durations("standard").get(file), 12345.0)
        # test_parts' own function is the Python table's alone; the copy the Rust lanes run answers with the Rust figures
        self.assertEqual(plain.load_durations("standard"), parts.python_load_durations("standard"))
        self.assertNotEqual(parts.load_durations("standard"), plain.load_durations("standard"))
        self.assertEqual(parts.load_durations("release"), plain.load_durations("release"))


class TheDealTests(unittest.TestCase):
    def test_each_core_lane_is_dealt_whole_once_into_the_workflows_parts(self):
        for lane in deal.CORE_LANES:
            with self.subTest(lane=lane):
                dealt = deal.deal(lane, COUNTS[lane])
                self.assertEqual(len(dealt), COUNTS[lane])
                self.assertTrue(all(dealt))
                self.assertEqual(sorted(name for part in dealt for name in part), sorted(lanes.files(lane)))
                self.assertEqual(dealt, deal.deal(lane, COUNTS[lane]), "the same inputs give the same parts")

    def test_the_union_of_the_proxys_parts_is_the_green_list_and_no_file_runs_twice(self):
        green = sorted(deal.ledger().GREEN)
        self.assertGreater(len(green), 200)
        dealt = [lanes.proxy_files((index, COUNTS["proxy"])) for index in range(1, COUNTS["proxy"] + 1)]
        everything = [name for part in dealt for name in part]
        self.assertEqual(len(everything), len(set(everything)), "a file in two parts")
        self.assertEqual(sorted(everything), green)
        self.assertEqual(dealt, [lanes.proxy_files((index, COUNTS["proxy"])) for index in range(1, COUNTS["proxy"] + 1)])
        self.assertEqual(lanes.proxy_files(None), green)

    def test_the_proxys_window_modules_weigh_nothing_and_the_real_launcher_check_is_not_among_its_files(self):
        found = deal.ledger()
        weights = deal.proxy_durations()
        windows = [name for name in deal.green() if found.page_file(name)]
        self.assertTrue(windows)
        for name in windows:
            self.assertEqual(weights[deal.PROXY_PREFIX + name], 0.0)
        self.assertNotIn("test_advanced_page_standard.py", deal.green())

    def test_a_file_is_dealt_by_the_rust_figure_over_the_python_one(self):
        heavy = deal.lane_files("standard")[0]
        with tempfile.TemporaryDirectory() as scratch:
            path = Path(scratch) / "rust.json"
            path.write_text(json.dumps(_table(standard={heavy: 99999.0})), encoding="utf-8")
            dealt = deal.deal("standard", COUNTS["standard"], path)
        alone = [part for part in dealt if heavy in part]
        self.assertEqual(alone, [[heavy]], "a file longer than a part's share is a part of its own")

    def test_a_file_the_rust_table_lacks_is_dealt_by_its_python_figure_then_by_the_median(self):
        parts = deal.parts_module()
        python = parts.python_load_durations("standard")
        lacking = next(name for name in deal.lane_files("standard") if name in python and python[name] > 100)
        with tempfile.TemporaryDirectory() as scratch:
            empty = Path(scratch) / "none.json"
            empty.write_text(json.dumps(_table()), encoding="utf-8")
            figures = deal.core_durations("standard", empty)
            self.assertEqual(figures[lacking], python[lacking])
            # the proxy: twice the advanced lane's figure and the spawn
            advanced = parts.python_load_durations("advanced")
            weights = deal.proxy_durations(empty)
        some = next(key for key in weights if weights[key] > 0)
        self.assertEqual(weights[some], 2 * advanced[some] + deal.SPAWN)
        # a file with no figure at all gets the median of those the lane has
        self.assertEqual(deal.filled(["a", "b", "c"], {"a": 1.0, "b": 9.0})["c"], 5.0)
        self.assertEqual(deal.filled(["a"], {})["a"], 1.0)

    def test_no_part_is_longer_than_the_plan_says(self):
        """The mutation check of the deal: the tracked table, dealt in the workflow's counts, keeps every part under the
        longest of the heaviest single file and 1.15 times an even share - a deal that ignores the table, a table that is
        dropped, or a part count that is lowered, all break it."""
        for lane in deal.LANES:
            with self.subTest(lane=lane):
                dealt = deal.deal(lane, COUNTS[lane])
                figures = deal.filled(deal.lane_files(lane), deal.durations(lane))
                totals = [sum(figures[name] for name in part) for part in dealt]
                even = sum(totals) / len(totals)
                heaviest = max(figures.values())
                self.assertLessEqual(max(totals), max(heaviest, 1.15 * even) + 1, [round(each) for each in totals])
                # and the plan's own ceiling: no part past 40 minutes with its start-up
                self.assertLessEqual(max(totals) + deal.SETUP, 40 * 60, [round(each) for each in totals])

    def test_dealing_by_the_python_seconds_makes_the_longest_part_longer(self):
        """What the table is for: the advanced lane dealt by the Python seconds, in the parts the workflow runs and valued by
        Rust, has a longest part so much longer than the table's own deal that a refresh would be made for less. Measured
        against the same seconds and the deal itself, never against a number of minutes or a bound beside it: the seconds
        follow how fast the runners are that week, and one more small test file deals every part anew."""
        parts = deal.parts_module()
        files = deal.lane_files("advanced")
        valued = deal.filled(files, deal.durations("advanced"))
        old, new = ([sum(valued[name] for name in part) for part in parts.deal(files, COUNTS["advanced"], seconds)]
                    for seconds in (deal.filled(files, parts.python_load_durations("advanced")), valued))
        self.assertTrue(parts.worth_refreshing(max(old), max(new)), ([round(each) for each in old], [round(each) for each in new]))

    def test_the_plan_names_every_lane_every_part_and_the_wall(self):
        said = deal.plan(COUNTS)
        for lane in deal.LANES:
            self.assertEqual(sum(1 for line in said if line.startswith("lane %s" % lane)), 1)
        self.assertEqual(sum(1 for line in said if line.startswith("  part ")), sum(COUNTS.values()))
        self.assertTrue(said[-1].startswith("expected wall of rust.yml"))
        before = deal.plan({"standard": 8, "advanced": 8, "proxy": 1}, before=True)
        self.assertIn("(before:", " ".join(before))

    def test_every_check_runs_once_the_files_of_each_lane_before_and_after(self):
        """The count the brief asks for: tests/ in each edition's lane, and the proxy's GREEN files plus the one window test."""
        for lane in deal.CORE_LANES:
            self.assertEqual(sum(len(part) for part in deal.deal(lane, COUNTS[lane])), len(lanes.files(lane)))
        self.assertEqual(sum(len(part) for part in deal.deal("proxy", COUNTS["proxy"])), len(deal.green()))


class TheProxyRunTests(unittest.TestCase):
    def test_a_part_runs_its_files_and_writes_its_seconds_for_the_refresh(self):
        seen = {}

        def run(names, debug, pages=False, seconds=None):
            seen["names"] = list(names)
            for name in names:
                seconds[deal.PROXY_PREFIX + name] = 1.5
            return 0

        with tempfile.TemporaryDirectory() as scratch:
            seconds, report = str(Path(scratch) / "seconds.json"), str(Path(scratch) / "report.txt")
            ledger = deal.ledger()
            with unittest.mock.patch.object(ledger, "run", run), unittest.mock.patch.object(ledger.refpython, "select"), \
                    unittest.mock.patch.dict("os.environ", {"GITHUB_RUN_ID": "77"}):
                self.assertEqual(lanes.main(["--proxy", "--part", "2/4", "--report", report, "--seconds", seconds]), 0)
            written = json.loads(Path(seconds).read_text(encoding="utf-8"))
            # a seconds file the refresh reads: only keys test_parts' --seconds writes
            self.assertEqual(sorted(set(written) - deal.parts_module().SECONDS_KEYS), [])
            self.assertEqual((written["lane"], written["part"], written["parts"], written["run"]), ("proxy", "2/4", 4, "77"))
            self.assertEqual(sorted(written["seconds"]), sorted(deal.PROXY_PREFIX + name for name in seen["names"]))
            self.assertEqual(seen["names"], lanes.proxy_files((2, 4)))

    def test_a_part_that_fails_fails_and_still_writes_its_seconds(self):
        ledger = deal.ledger()

        def run(names, debug, pages=False, seconds=None):
            seconds[deal.PROXY_PREFIX + names[0]] = 2.0
            return 1

        with tempfile.TemporaryDirectory() as scratch:
            seconds = str(Path(scratch) / "seconds.json")
            with unittest.mock.patch.object(ledger, "run", run), unittest.mock.patch.object(ledger.refpython, "select"):
                self.assertEqual(lanes.main(["--proxy", "--part", "1/4", "--seconds", seconds]), 1)
            self.assertTrue(Path(seconds).is_file())

    def test_the_runs_prints_are_flushed_so_the_log_has_each_files_time(self):
        source = (ROOT / "tests" / "rustdiff" / "advproxy" / "ledger.py").read_text(encoding="utf-8")
        run = source[source.index("def run(files"):source.index("def main()")]
        self.assertEqual(run.count("print("), run.count("flush=True"))


class TheRefreshTests(unittest.TestCase):
    """rust_deal.refresh_seconds against a table and a folder of seconds files in a scratch folder."""

    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory()
        self.folder = Path(self.scratch.name)
        self.addCleanup(self.scratch.cleanup)
        self.table = self.folder / "rust.json"
        self.files = {lane: deal.lane_files(lane) for lane in deal.LANES}
        # a table that holds every file at 10 s
        self.heavy = self.files["standard"][0]
        self.write_table({lane: {name: 10.0 for name in names} for lane, names in self.files.items()})
        self.counts = {"standard": 7, "advanced": 7, "proxy": 3}

    def write_table(self, lanes_, over=None):
        lanes_ = {lane: dict(table) for lane, table in lanes_.items()}
        lanes_["standard"].update(over or {})
        self.table.write_text(json.dumps({"about": "x", "lanes": lanes_}), encoding="utf-8")

    def seconds(self, name, lane, table, part=None):
        folder = self.folder / "run" / name
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "seconds.json").write_text(json.dumps(
            {"lane": lane, "parts": 7, "part": part or "1/7", "run": "99", "seconds": table}), encoding="utf-8")
        # the outcomes beside it, as the artifact holds them: never read
        (folder / "outcomes.json").write_text(json.dumps({"lane": lane, "seconds": {"junk": 1}, "outcomes": {}}), encoding="utf-8")

    def everything(self, scale=1.0):
        for lane in deal.LANES:
            figures = deal.durations(lane, self.table)
            self.seconds("rust-%s-1" % lane, lane, {name: round(figures.get(name, 10.0) * scale, 1)
                                                    for name in self.files[lane] if figures.get(name) != 0.0 or lane != "proxy"})

    def refresh(self):
        return deal.refresh_seconds([self.folder / "run"], self.counts, self.table)

    def test_seconds_that_agree_with_the_table_leave_it_alone(self):
        self.everything()
        before = self.table.read_bytes()
        written, lines = self.refresh()
        self.assertFalse(written)
        self.assertEqual(self.table.read_bytes(), before)
        self.assertTrue(all(line.startswith("lane ") for line in lines), lines)

    def test_a_lane_whose_longest_part_would_shrink_writes_the_table_in_the_words_durations_yml_greps_for(self):
        self.everything()
        # the file the table has at 10 s took 1000: dealt as it is, its part is twice what an even deal makes of it
        figures = {name: 10.0 for name in self.files["standard"]}
        figures[self.heavy] = 1000.0
        self.seconds("rust-standard-1", "standard", figures)
        written, lines = self.refresh()
        self.assertTrue(written, lines)
        self.assertTrue(any(line.startswith("lane standard:") and line.endswith(" - enough") for line in lines), lines)
        pattern = re.search(r"grep -E '([^']+)'", _text("rust-durations.yml")).group(1)
        for line in lines:
            if line.startswith("lane "):
                self.assertRegex(line, pattern)
        self.assertEqual(deal.read_table(self.table)["standard"][self.heavy], 1000.0)
        document = json.loads(self.table.read_text(encoding="utf-8"))
        self.assertEqual(sorted(document), ["about", "lanes"])
        self.assertNotIn(b"\r\n", self.table.read_bytes())

    def test_a_file_dealt_by_a_figure_far_from_what_it_took_is_written_whatever_the_gain(self):
        self.everything()
        some = self.files["advanced"][5]
        figures = {name: 10.0 for name in self.files["advanced"]}
        figures[some] = 400.0
        self.seconds("rust-advanced-1", "advanced", figures)
        written, lines = self.refresh()
        self.assertTrue(written, lines)
        self.assertTrue(any(line.startswith("stale: lane advanced: %s" % some) for line in lines), lines)

    def test_a_file_the_table_lacks_is_written_whatever_it_took(self):
        """A new file's few seconds were never far enough from its Python figure, so the table never took it and new files
        piled up until the cap turned every lane red (dev CI 48670091107, 49147490774)."""
        new = self.files["standard"][3]
        document = json.loads(self.table.read_text(encoding="utf-8"))
        del document["lanes"]["standard"][new]
        self.table.write_text(json.dumps(document), encoding="utf-8")
        self.everything()   # every file took what it is dealt by: the new one its Python figure
        written, lines = self.refresh()
        self.assertTrue(written, lines)
        self.assertTrue(any(line.startswith("stale: lane standard: %s" % new) and "(its Rust table has none)" in line
                            for line in lines), lines)
        self.assertIn(new, deal.read_table(self.table)["standard"])
        self.assertEqual(deal.missing(self.table)["standard"], [])
        # and once it has a figure, the same seconds leave the table alone again
        before = self.table.read_bytes()
        self.assertFalse(self.refresh()[0])
        self.assertEqual(self.table.read_bytes(), before)

    def test_a_run_that_lost_parts_never_rewrites_the_table(self):
        self.everything()
        names = self.files["standard"]
        self.seconds("rust-standard-1", "standard", {name: 400.0 for name in names[: len(names) // 2]})
        before = self.table.read_bytes()
        written, lines = self.refresh()
        self.assertFalse(written)
        self.assertEqual(self.table.read_bytes(), before)
        self.assertTrue(any(line.startswith("refused: incomplete: lane standard") for line in lines), lines)

    def test_only_seconds_files_are_read_and_a_file_of_another_kind_refuses(self):
        self.everything()
        junk = self.folder / "run" / "rust-x" / "seconds.json"
        junk.parent.mkdir(parents=True)
        junk.write_text(json.dumps({"lane": "standard", "seconds": {}, "outcomes": {}}), encoding="utf-8")
        with self.assertRaises(SystemExit):
            self.refresh()
        junk.write_text(json.dumps({"lane": "release", "seconds": {}}), encoding="utf-8")
        with self.assertRaises(SystemExit):
            self.refresh()

    def test_a_refresh_writes_the_rust_table_alone_and_keeps_the_other_lanes(self):
        self.everything()
        before = (ROOT / "tests" / "data" / "durations.json").read_bytes()
        self.seconds("rust-standard-1", "standard", dict({name: 10.0 for name in self.files["standard"]}, **{self.heavy: 1000.0}))
        advanced = deal.read_table(self.table)["advanced"]
        self.assertTrue(self.refresh()[0])
        self.assertEqual((ROOT / "tests" / "data" / "durations.json").read_bytes(), before)
        self.assertEqual(deal.read_table(self.table)["advanced"], advanced)

    def test_the_tracked_table_is_never_the_one_a_test_wrote(self):
        self.assertNotEqual(self.table, deal.TABLE)
        self.assertEqual(deal.TABLE, ROOT / "tests" / "data" / "rust_durations.json")

    def test_a_file_the_lane_no_longer_runs_is_dropped_from_the_table(self):
        self.everything()
        document = json.loads(self.table.read_text(encoding="utf-8"))
        document["lanes"]["standard"]["tests/test_gone.py"] = 5.0
        self.table.write_text(json.dumps(document), encoding="utf-8")
        self.seconds("rust-standard-1", "standard", dict({name: 10.0 for name in self.files["standard"]}, **{self.heavy: 1000.0}))
        self.assertTrue(self.refresh()[0])
        self.assertNotIn("tests/test_gone.py", deal.read_table(self.table)["standard"])


class TheEstimateTests(unittest.TestCase):
    """`rust_lanes.py --estimate-missing [--check]`: a new test file's Rust figure in the commit that adds it."""

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.table = Path(scratch.name) / "rust.json"
        self.files = {lane: deal.lane_files(lane) for lane in deal.LANES}
        lanes_ = {lane: {name: float(index % 9) for index, name in enumerate(names)} for lane, names in self.files.items()}
        self.gone = {"standard": self.files["standard"][2:4], "advanced": self.files["advanced"][7:8]}
        for lane, names in self.gone.items():
            for name in names:
                del lanes_[lane][name]
        self.medians = {lane: round(statistics.median(lanes_[lane].values()), 1) for lane in deal.CORE_LANES}
        self.table.write_text(json.dumps({"about": "x", "lanes": lanes_}), encoding="utf-8")

    def cli(self, *argv):
        out = io.StringIO()
        with unittest.mock.patch.object(deal, "TABLE", self.table), contextlib.redirect_stdout(out):
            code = lanes.main(["--estimate-missing", *argv])
        return code, out.getvalue()

    def test_each_file_the_table_lacks_gets_its_lanes_median_and_the_rest_stay(self):
        before = deal.read_table(self.table)
        self.assertEqual(deal.missing(self.table), self.gone)
        lines = deal.estimate_missing(self.table)
        self.assertEqual(len(lines), 3, lines)
        after = deal.read_table(self.table)
        for lane in deal.CORE_LANES:
            for name in self.gone[lane]:
                self.assertEqual(after[lane][name], self.medians[lane])
            self.assertEqual({key: value for key, value in after[lane].items() if key not in self.gone[lane]}, before[lane])
        self.assertEqual(after["proxy"], before["proxy"])
        self.assertEqual(deal.missing(self.table), {"standard": [], "advanced": []})

    def test_a_second_estimate_writes_nothing(self):
        deal.estimate_missing(self.table)
        written = self.table.read_bytes()
        self.assertEqual(deal.estimate_missing(self.table), [])
        self.assertEqual(self.table.read_bytes(), written)

    def test_check_names_the_lacking_files_and_writes_nothing(self):
        before = self.table.read_bytes()
        code, out = self.cli("--check")
        self.assertEqual(code, 1)
        for lane, names in self.gone.items():
            for name in names:
                self.assertIn("missing: lane %s: %s has no Rust figure" % (lane, name), out)
        self.assertIn("--estimate-missing", out)
        self.assertEqual(self.table.read_bytes(), before)
        self.assertEqual(self.cli()[0], 0)
        self.assertEqual(self.cli("--check"), (0, ""))


class TheRefreshWorkflowTests(unittest.TestCase):
    """rust-durations.yml is durations.yml's guards for rust.yml's jobs' runs - from v0.6.27-beta.3 (seat gate; the maintainer's
    T1 of 2026-12-06) the tests runs, which call rust.yml on dev (its own push trigger no longer names dev), so a called
    workflow's artifacts are the caller run's."""

    def setUp(self):
        self.source = _text("rust-durations.yml")
        self.measure = self.source[self.source.index("\n  measure:"):self.source.index("\n  write:")]
        self.write = self.source[self.source.index("\n  write:"):]

    def test_it_wakes_only_on_a_finished_rust_run_on_dev_from_here_that_is_not_its_own_refresh(self):
        on = self.source[self.source.index("\non:"):self.source.index("\npermissions:")]
        self.assertEqual(re.findall(r"(?m)^  ([a-z_]+):", on), ["workflow_run"])
        self.assertIn('workflows: ["tests"]', on)
        self.assertIn("name: tests\n", _text("test.yml"))
        # dev's Rust jobs run in test.yml's run, and nowhere else on dev
        self.assertIn("    uses: ./.github/workflows/rust.yml\n", _text("test.yml"))
        push = re.search(r"(?m)^  push:\n    branches: \[([^\]]*)\]", _text("rust.yml")).group(1)
        self.assertNotIn("dev", [branch.strip().strip('"') for branch in push.split(",")])
        self.assertIn("branches: [dev]", on)
        guard = self.measure[self.measure.index("if: >-"):self.measure.index("runs-on:")]
        for condition in (GUARD, "github.event.workflow_run.conclusion == 'success'",
                          "github.event.workflow_run.head_branch == 'dev'",
                          "github.event.workflow_run.head_repository.full_name == github.repository",
                          "!contains(github.event.workflow_run.head_commit.message, '%s')" % TRAILER,
                          # nor a run of durations.yml's refresh: both wake on the same tests run from beta.3
                          "!contains(github.event.workflow_run.head_commit.message, "
                          "'Refreshed-by: .github/workflows/durations.yml')"):
            self.assertIn(condition, guard)
        self.assertIn("grep -qx '%s'" % TRAILER, self.measure)
        other = _text("durations.yml")
        self.assertIn("!contains(github.event.workflow_run.head_commit.message, '%s')" % TRAILER,
                      other[other.index("if: >-"):other.index("runs-on:")])
        self.assertIn('if [ "$dev" != "$HEAD_SHA" ]; then', self.measure)

    def test_nothing_at_the_top_and_exactly_these_grants_and_bounds(self):
        self.assertRegex(self.source, r"(?m)^permissions: \{\}\s*$")
        grants = lambda block: re.findall(r"(?m)^      ([a-z-]+): (read|write|none)\s*$", block)  # noqa: E731
        self.assertEqual(grants(self.measure), [("contents", "read"), ("actions", "read")])
        self.assertEqual(grants(self.write), [("contents", "write"), ("actions", "write")])
        self.assertIn("concurrency:\n  group: rust-durations\n  cancel-in-progress: false", self.source)
        self.assertIn("timeout-minutes: 15", self.measure)
        self.assertIn("timeout-minutes: 10", self.write)
        self.assertIn(GUARD, self.write)

    def test_the_token_is_only_where_python_never_runs(self):
        for block, names in ((self.measure, ("Ask whether it was a whole run", "Read the run's seconds")), (self.write, ("Commit to dev and test it",))):
            for name in names:
                step = re.search(r"      - name: %s\n(.*?)(?=\n      - |\n\n|\Z)" % re.escape(name), block, re.S).group(1)
                self.assertIn("secrets.GITHUB_TOKEN", step)
                for code in ("python", ".py", "unittest", "pip install", "eval", "scripts/"):
                    self.assertNotIn(code, step)
        self.assertEqual(self.source.count("secrets.GITHUB_TOKEN"), 3)
        self.assertNotIn("actions/checkout", self.write)

    def test_it_reads_what_rust_yml_keeps_and_deals_as_many_parts_as_rust_yml_runs(self):
        self.assertIn("-p 'rust-outcomes-*' -p 'rust-proxy-*'", self.measure)
        self.assertNotIn("seconds-*", self.source)
        call = re.search(r"python tests/rustdiff/rust_lanes\.py --refresh-seconds \"\$RUNNER_TEMP/seconds\" --parts (\S+)", self.measure)
        self.assertEqual(deal.parse_counts(call.group(1)), COUNTS)
        rust = _text("rust.yml")
        self.assertIn("name: rust-outcomes-${{ matrix.edition }}-${{ matrix.part }}", rust)
        self.assertIn("name: rust-proxy-${{ matrix.part }}", rust)

    def test_it_writes_the_rust_table_alone_commits_forward_only_and_asks_for_a_rust_run(self):
        self.assertIn("table=tests/data/rust_durations.json", self.write)
        self.assertNotIn("tests/data/durations.json", self.source)
        self.assertIn('api -X PATCH "repos/$repo/git/refs/heads/dev" -f sha="$1" -F force=false', self.write)
        self.assertEqual(self.write.count('move "$commit"'), 2)
        self.assertEqual(self.source.count("git/refs/heads/"), 1)
        for forbidden in ("git push", "--force", "force=true", "-X DELETE", "-X PUT", "heads/main", "heads/ko", "--ref main"):
            self.assertNotIn(forbidden, self.source)
        self.assertTrue(self.write.rstrip().endswith('"$gh" workflow run test.yml --ref dev'))
        self.assertRegex(_text("test.yml"), r"(?m)^on:\n(?:  .*\n|\s*#.*\n)*  workflow_dispatch:")
        self.assertIn("\\n\\n%s' \"$RUN\"" % TRAILER, self.write)

    def test_what_it_greps_for_is_what_the_refresh_prints(self):
        pattern = re.search(r"grep -E '([^']+)'", self.write).group(1)
        for line in ("lane proxy: longest of 4 parts 27.5 min under the current table, 20.1 min under the fresh one - enough",
                     "lane standard: longest of 7 parts 28.9 min under the current table, 28.8 min under the fresh one"):
            self.assertRegex(line, pattern)

    def test_the_report_written_on_windows_is_read_without_its_carriage_returns(self):
        # measure runs on windows-latest, where the refresh's print ends each line in CR LF; write runs on ubuntu-latest,
        # where grep's $ never matches before a CR. Until 2026-12-14 no run ever got past "names no lane's longest part".
        self.assertIn("runs-on: windows-latest", self.source[:self.source.index("\n  write:")])
        self.assertIn("runs-on: ubuntu-latest", self.write)
        reads = [line.strip() for line in self.write.splitlines() if line.strip().startswith("mapfile -t lines")]
        self.assertEqual(len(reads), 1, reads)
        pattern = re.search(r"grep -E '([^']+)'", self.write).group(1)
        # the CRs go before grep, and grep reads only what tr hands it (Git for Windows' grep matches $ before a CR, so
        # a run on this PC cannot show it; only the Ubuntu runner does: the line is held exactly)
        self.assertEqual(reads[0], """mapfile -t lines < <(tr -d '\\r' < "$refresh/report.txt" | grep -E '%s' || true)""" % pattern)
        report = ("lane standard: longest of 7 parts 39.6 min under the current table, 34.8 min under the fresh one - enough\r\n"
                  "lane proxy: longest of 4 parts 25.1 min under the current table, 22.4 min under the fresh one\r\n"
                  "stale: lane proxy: x.py is dealt by 10 s and took 9 s\r\n")
        as_ubuntu_grep_sees_it = report.split("\n")[:-1]
        self.assertFalse([line for line in as_ubuntu_grep_sees_it if re.search(pattern, line)], "the CRs alone hide every line")
        self.assertEqual(len([line for line in report.replace("\r", "").split("\n") if re.search(pattern, line)]), 2)

    def test_every_action_is_pinned_by_full_sha_and_the_checkout_keeps_no_token(self):
        uses = re.findall(r"(?m)^\s*(?:-\s*)?uses:\s*([^\s#]+)", self.source)
        self.assertEqual(len(uses), 4)
        for ref in uses:
            self.assertRegex(ref, r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_./-]+@[0-9a-f]{40}$")
        self.assertEqual(self.source.count("persist-credentials: false"), 1)


class ThePythonShareTests(unittest.TestCase):
    """rust_lanes.py --python-share (seat gate; the maintainer's answer of 2026-12-07, option 3): of a tests run, only what was
    measured on the Python core reaches the standard and advanced lanes' Python tables - a rust-core part's file every test
    of which reached no Rust (reach PYTHON or CORE-INDEPENDENT), and the release lane's rest. A file one test of which
    reached Rust, was skipped or was not recorded, a part with no reach beside its seconds, and the proxy's seconds never
    do: ciopt's rule that Rust seconds are never merged into the Python tables stands."""

    def write(self, folder: Path, name: str, document: dict) -> None:
        folder.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(json.dumps(document), encoding="utf-8")

    def part(self, root: Path, edition: str, number: int, seconds: dict, classes: dict, reach: bool = True) -> None:
        folder = root / ("rust-outcomes-%s-%d" % (edition, number))
        self.write(folder, "seconds.json", {"lane": edition, "parts": 7, "part": number, "python": "3.14.10", "run": "9",
                                            "seconds": seconds})
        if reach:
            tests = {}
            for file, kinds in classes.items():
                for index, kind in enumerate(kinds):
                    tests["%s.Case.test_%d" % (Path(file).stem, index)] = {"file": file, "outcome": "ok", "class": kind}
            self.write(folder, "reach.json", {"reach": 1, "lane": edition, "files": sorted(classes), "tests": tests})

    def share(self, build) -> tuple:
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            build(root)
            share, lines, runs = deal.python_share([root / "rust"], [root / "seconds"])
            out = root / "share"
            written = deal.write_share(share, runs, out)
            documents = {path.name: json.loads(path.read_text(encoding="utf-8")) for path in written}
        return share, lines, documents

    def test_only_files_whose_every_test_ran_no_rust_are_taken(self):
        def build(root):
            self.part(root / "rust", "standard", 1,
                      {"tests/test_py.py": 10.0, "tests/test_ci.py": 4.0, "tests/test_mixed.py": 20.0,
                       "tests/test_rust.py": 30.0, "tests/test_skip.py": 5.0, "tests/test_unrecorded.py": 6.0},
                      {"tests/test_py.py": ["PYTHON", "PYTHON"], "tests/test_ci.py": ["CORE-INDEPENDENT", "PYTHON"],
                       "tests/test_mixed.py": ["PYTHON", "MIXED"], "tests/test_rust.py": ["RUST"],
                       "tests/test_skip.py": ["PYTHON", "SKIPPED"]})
        share, lines, documents = self.share(build)
        self.assertEqual(share, {"standard": {"tests/test_ci.py": 4.0, "tests/test_py.py": 10.0}})
        self.assertIn("share: lane standard, rust-outcomes-standard-1: 2 files ran no Rust, 4 reached it or were not "
                      "recorded", lines)
        self.assertEqual(sorted(documents), ["python-share-standard.json"])
        document = documents["python-share-standard.json"]
        self.assertEqual(document["lane"], "standard")
        self.assertEqual(document["run"], "9")
        self.assertLessEqual(set(document), set(deal.parts_module().SECONDS_KEYS))

    def test_a_part_without_its_reach_gives_nothing_and_the_proxy_is_never_read(self):
        def build(root):
            self.part(root / "rust", "advanced", 2, {"tests/test_py.py": 10.0}, {"tests/test_py.py": ["PYTHON"]},
                      reach=False)
            proxy = root / "rust" / "rust-proxy-1"
            self.write(proxy, "seconds.json", {"lane": "proxy", "seconds": {"src/advanced/tests/test_advanced_x.py": 50.0}})
            self.write(proxy, "reach.json", {"lane": "proxy", "tests": {
                "test_advanced_x.Case.test_0": {"file": "src/advanced/tests/test_advanced_x.py", "class": "PYTHON"}}})
        share, lines, documents = self.share(build)
        self.assertEqual(share, {})
        self.assertEqual(documents, {})
        self.assertIn("share: rust-outcomes-advanced-2 has no reach.json beside it: none of its files is taken", lines)

    def test_the_rest_is_the_python_core_and_goes_to_each_files_own_lane(self):
        def build(root):
            for tree, factor in (("dev", 1.0), ("main", 3.0)):
                self.write(root / "seconds" / ("seconds-release-rest-%s-1" % tree), "seconds.json", {
                    "lane": "release", "parts": 2, "part": 1, "python": "3.14.10", "run": "9",
                    "seconds": {"src/advanced/tests/test_advanced_page_x.py": 100.0 * factor, "tests/test_build_y.py": 8.0}})
            self.part(root / "rust", "advanced", 1, {"tests/test_py.py": 12.0}, {"tests/test_py.py": ["PYTHON"]})
        share, _, documents = self.share(build)
        self.assertEqual(share, {"advanced": {"src/advanced/tests/test_advanced_page_x.py": 200.0, "tests/test_py.py": 12.0},
                                 "standard": {"tests/test_build_y.py": 8.0}})
        self.assertEqual(sorted(documents), ["python-share-advanced.json", "python-share-standard.json"])

    def test_a_reach_of_another_lane_is_refused(self):
        def build(root):
            self.part(root / "rust", "standard", 1, {"tests/test_py.py": 10.0}, {"tests/test_py.py": ["PYTHON"]})
            reach = root / "rust" / "rust-outcomes-standard-1" / "reach.json"
            document = json.loads(reach.read_text(encoding="utf-8"))
            document["lane"] = "advanced"
            reach.write_text(json.dumps(document), encoding="utf-8")
        with self.assertRaises(deal.parts_module().Refused):
            self.share(build)

    def test_the_share_refreshes_the_python_tables_and_never_the_rust_one(self):
        """Through test_parts' own refresh, as durations.yml calls it: the files the share holds take its figures, every
        other file of the lane keeps its last Python-core figure, and tests/data/rust_durations.json is not touched."""
        parts = deal.parts_module()
        rust_before = deal.TABLE.read_bytes()
        _, tables = parts.read_durations()
        standard = dict(tables["standard"])
        names = sorted(standard, key=lambda name: (standard[name], name))[:2]
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            table = root / "durations.json"
            table.write_bytes((ROOT / "tests" / "data" / "durations.json").read_bytes())
            took = {names[0]: standard[names[0]] * 3 + 120, names[1]: standard[names[1]] * 3 + 120}
            self.part(root / "rust", "standard", 1, took, {names[0]: ["PYTHON"], names[1]: ["MIXED"]})
            share, _, runs = deal.python_share([root / "rust"], [])
            deal.write_share(share, runs, root / "share")
            parts.refresh_seconds([root / "share"], {"standard": 4, "advanced": 6, "release": 2}, table)
            _, after = parts.read_durations(table)
        self.assertEqual(after["standard"][names[0]], round(took[names[0]], 1))
        self.assertEqual(after["standard"][names[1]], standard[names[1]], "a file that reached Rust keeps its figure")
        self.assertEqual({key: value for key, value in after["standard"].items() if key != names[0]},
                         {key: value for key, value in standard.items() if key != names[0]})
        self.assertEqual(deal.TABLE.read_bytes(), rust_before)

    def test_the_command_line_writes_the_share_where_it_is_told(self):
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            self.part(root / "rust", "standard", 1, {"tests/test_py.py": 10.0}, {"tests/test_py.py": ["PYTHON"]})
            with unittest.mock.patch("sys.stdout") as out:
                code = lanes.main(["--python-share", str(root / "rust"), "--rest", str(root / "seconds"),
                                   "--out", str(root / "share")])
            self.assertEqual(code, 0)
            self.assertTrue((root / "share" / "python-share-standard.json").is_file())
            self.assertTrue(any("written: " in str(call) for call in out.write.call_args_list))


if __name__ == "__main__":
    unittest.main()
