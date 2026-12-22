"""The one-command baseline (RUSTIFY-DESIGN 5; seat r0base): `tests/rustdiff/baseline_all.py` and `baseline_sheet.py`, held by tests
that start no watcher, need no build and no quiet PC.

* the spread of a measure over its rounds (nearest rank, the rule of the other baseline tools) and the gain between two sides;
* the rounds' order (swapped every round, so neither side always runs first) and what a start's memory reading waits for;
* the sheet: its rows, its gain column, the load line, the soak rows of a paired 24-hour report, the sizes and the abort table;
* the safety rails: the guards in every child's environment, no real home as an output, a console-less child everywhere, and
  the `panic = "abort"` build made by environment variable in a target of its own - never by a change of the tree's profile.

Nothing here starts the real Codex, reads the real home or the registry, or reaches the network.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile
import unittest
from unittest import mock
import zlib

ROOT = Path(__file__).resolve().parents[1]
for _folder in (str(ROOT / "tests"), str(ROOT / "src"), str(ROOT / "tests" / "rustdiff")):
    if _folder not in sys.path:
        sys.path.insert(0, _folder)

from rustdiff import baseline_all, baseline_common, baseline_sheet  # noqa: E402


class Scratch(unittest.TestCase):
    def setUp(self):
        self.base = Path(tempfile.mkdtemp(prefix="car-baseline-run-test-"))
        self.addCleanup(shutil.rmtree, self.base, True)


def sample(private, handles=200, threads=8, cpu=1.0, t=0.0):
    return {"private": private, "working_set": private + 1000, "handles": handles, "threads": threads, "cpu_seconds": cpu,
            "children": [], "t": t}


def report(engine, rise, events=4):
    """A 24-hour soak report in the shape soak.py writes: a sample a minute, the private commit rising by `rise` bytes in all."""
    samples = [sample(10_000_000 + int(rise * minute / 1440.0), t=minute * 60.0 + 60.0, cpu=minute * 2.0) for minute in range(1440)]
    return {"engine": engine, "hours": 24.0, "started_utc": "2026-12-12T14:42:17Z", "samples": samples,
            "queue": {"continuations_sent": events, "deletes": 0},
            "events": [{"kind": "usage_limit", "ok": True, "answered_s": 100.0 + number} for number in range(events)]}


def rounds_report():
    found = baseline_all.empty_report(mock.Mock(reference=None, rounds=2, out="out"))
    found["host"]["python"]["started"] = [3.0, 3.2, 3.4, 3.6]
    found["host"]["rust"]["started"] = [0.5, 0.6, 0.7, 0.8]
    found["cli"]["python"]["bridge"] = [600.0, 640.0]
    found["cli"]["rust"]["bridge"] = [20.0, 22.0]
    found["memory_start"]["python"] = [sample(28 * 1048576), sample(29 * 1048576)]
    found["memory_start"]["rust"] = [sample(11 * 1048576), sample(12 * 1048576)]
    row = lambda records, p50, p99, allocs=None: {"measure": "tick", "records": records, "samples": 20, "p50": p50, "p99": p99,  # noqa: E731
                                                  "allocs": allocs, "alloc_bytes": None if allocs is None else allocs * 80}
    found["tick"] = [{"python": [row(10, 1000.0, 1500.0)], "rust": [row(10, 10.0, 15.0, 40000)]},
                     {"python": [row(10, 1100.0, 1600.0)], "rust": [row(10, 12.0, 18.0, 42000)]}]
    found["core"] = [{"rows": {"surfaces": 5.0, "start": 20.0, "bridge_p50": 0.2}}, {"rows": {"surfaces": 6.0, "start": 22.0, "bridge_p50": 0.3}}]
    found["loads"] = [{"cpu_percent": 20.0, "memory_percent": 50.0, "busy": {"rustc": 4}}, {"cpu_percent": 60.0, "memory_percent": 54.0, "busy": {"rustc": 2, "cargo": 1}}]
    return found


class SpreadTests(unittest.TestCase):
    def test_spread_is_nearest_rank_like_the_other_baseline_tools(self):
        found = baseline_sheet.spread(range(1, 101))
        self.assertEqual((found["n"], found["median"], found["p10"], found["p90"], found["min"], found["max"]), (100, 50, 10, 90, 1, 100))
        self.assertEqual(found["median"], baseline_common.summary(range(1, 101))["median"])

    def test_spread_of_nothing_and_of_missing_values(self):
        self.assertEqual(baseline_sheet.spread([])["n"], 0)
        self.assertEqual(baseline_sheet.spread([None, 2.0, None])["n"], 1)

    def test_ratio_is_the_reference_over_rust(self):
        self.assertEqual(baseline_sheet.ratio(3.0, 1.0), 3.0)
        self.assertIsNone(baseline_sheet.ratio(3.0, 0))
        self.assertIsNone(baseline_sheet.ratio(None, 1.0))

    def test_cell_names_median_range_and_count(self):
        self.assertEqual(baseline_sheet.cell(baseline_sheet.spread([1.0, 2.0, 3.0]), 1, 1), "2.0 (1.0-3.0, n=3)")
        self.assertEqual(baseline_sheet.cell(baseline_sheet.spread([]), 1, 1), "-")


class RoundTests(unittest.TestCase):
    def test_the_order_swaps_every_round(self):
        self.assertEqual(baseline_all.order_of(0), ("python", "rust"))
        self.assertEqual(baseline_all.order_of(1), ("rust", "python"))
        self.assertEqual(baseline_all.order_of(2), baseline_all.order_of(0))
        firsts = [baseline_all.order_of(number)[0] for number in range(10)]
        self.assertEqual(firsts.count("python"), firsts.count("rust"))

    def test_a_start_is_sampled_the_wanted_seconds_after_it_said_started(self):
        slept, taken = [], []

        class World:
            home = Path("unused")

            def __init__(self):
                self.stopped = False

            def start_watcher(self):
                return mock.Mock(pid=4242, poll=lambda: None, returncode=0, wait=lambda timeout=None: 0)

            def signal_stop(self):
                self.stopped = True

        clock = iter([100.0, 102.0, 102.0, 111.0, 111.0, 111.0]).__next__
        with mock.patch.object(baseline_all.host, "log_size", return_value=0), \
                mock.patch.object(baseline_all.host, "watch_marks", return_value={"started": 1.5, "heartbeat": 2.5}), \
                mock.patch.object(baseline_all.memory, "sample", side_effect=lambda pid, since: taken.append((pid, since)) or {"private": 1}):
            world = World()
            found = baseline_all.start_and_sample(world, None, 10.0, pause=slept.append, clock=clock)
        # started 1.5 s after t0; 10 s after that is 11.5 s; the clock says 2.0 s have passed: wait 9.5 s
        self.assertEqual(slept, [9.5])
        self.assertEqual(taken, [(4242, 101.5)])
        self.assertTrue(world.stopped)
        self.assertEqual(found["sample"], {"private": 1})
        self.assertEqual((found["started"], found["heartbeat"]), (1.5, 2.5))

    def test_no_sample_where_the_watcher_never_said_started(self):
        class World:
            def start_watcher(self):
                return mock.Mock(pid=1, poll=lambda: 3, returncode=3)

        with mock.patch.object(baseline_all.host, "log_size", return_value=0), \
                mock.patch.object(baseline_all.host, "watch_marks", return_value={"started": None, "heartbeat": None}), \
                mock.patch.object(baseline_all.memory, "sample") as read:
            found = baseline_all.start_and_sample(World(), None, 10.0, pause=lambda _s: None)
        read.assert_not_called()
        self.assertIsNone(found["sample"])

    def test_a_round_times_the_big_sizes_once_and_the_small_ones_often(self):
        options = baseline_all.parse(["--out", "x"])
        plans = baseline_all.tick_plans(options)
        self.assertEqual([plan[0] for plan in plans], ["10,100", "1000"])
        self.assertEqual((plans[1][1], plans[1][2]), (1, 0))
        self.assertGreater(plans[0][1], 1)
        none = baseline_all.parse(["--out", "x", "--big-records", ""])
        self.assertEqual(len(baseline_all.tick_plans(none)), 1)

    def test_tick_cpu_samples_are_labelled_and_match_wall_sample_count(self):
        rows = [{"records": 10, "samples": 2}]
        before, after = {"cpu_percent": 10}, {"cpu_percent": 20}
        self.assertEqual(baseline_all.tick_cpu_samples("CPU corrected 10 [1, 2]", rows, "corrected", before, after),
                         [{"records": 10, "world": "corrected", "cpu_ns": [1, 2], "load_before": before, "load_after": after}])
        for bad in ("CPU corrected 10 [1]", "CPU stale-path-control 10 [1,2]", "CPU corrected 100 [1,2]", ""):
            with self.subTest(bad=bad), self.assertRaises(RuntimeError):
                baseline_all.tick_cpu_samples(bad, rows, "corrected", before, after)

    def test_core_rows_read_the_three_rows_of_bench_host(self):
        rows = baseline_all.core_rows({"rows": [{"measure": "surfaces", "p50": 5.5}, {"measure": "start", "p50": 21.0},
                                                {"measure": "bridge", "p50": 0.25}, {"measure": "other", "p50": 9.0}]})
        self.assertEqual(rows, {"surfaces": 5.5, "start": 21.0, "bridge_p50": 0.25})

    def test_busy_programs_counts_only_the_names_that_mean_work(self):
        listing = 'cargo.exe\nrustc.exe\nRustc.EXE\nnotepad.exe\npython.exe\n'
        self.assertEqual(baseline_all.busy_programs(listing), {"cargo": 1, "rustc": 2, "python": 1})

    def test_the_process_list_is_read_without_starting_a_program(self):
        names = baseline_all.process_names().lower().splitlines()
        self.assertIn("python.exe", names)
        text = (ROOT / "tests" / "rustdiff" / "baseline_all.py").read_text(encoding="utf-8")
        self.assertNotIn("tasklist", text.replace("`tasklist` hung", ""))

    def test_the_load_readings_are_numbers_of_the_whole_pc(self):
        found = baseline_all.read_load("now")
        self.assertTrue(0.0 <= found["cpu_percent"] <= 100.0)
        self.assertTrue(0.0 < found["memory_percent"] <= 100.0)
        self.assertEqual(found["cpus"], os.cpu_count())


class SummaryTests(unittest.TestCase):
    def test_rounds_summary_pools_every_sample_of_every_round(self):
        found = rounds_report()
        summary = baseline_sheet.rounds_summary(found)
        self.assertEqual(summary["host started"]["python"]["n"], 4)
        self.assertEqual(summary["host started"]["rust"]["median"], 0.6)
        self.assertEqual(summary["cli bridge"]["python"]["max"], 640.0)
        self.assertEqual(summary["start private"]["rust"]["median"], 11 * 1048576)
        self.assertEqual(summary["core start"]["rust"]["n"], 2)
        self.assertEqual(summary["core bridge"]["rust"]["max"], 0.3)

    def test_the_hour_row_takes_each_watchers_last_reading(self):
        found = rounds_report()
        found["memory_hour"] = {"python": [[sample(1, t=10), sample(30 * 1048576, t=3600)], [sample(31 * 1048576, t=3600)]],
                                "rust": [[sample(9 * 1048576, t=3600)]]}
        summary = baseline_sheet.rounds_summary(found)
        self.assertEqual(summary["hour private"]["python"]["n"], 2)
        self.assertEqual(summary["hour private"]["python"]["max"], 31 * 1048576)
        self.assertEqual(summary["hour private"]["rust"]["median"], 9 * 1048576)

    def test_tick_summary_is_over_the_rounds_p50_and_p99(self):
        ticks = baseline_sheet.tick_summary(rounds_report())
        self.assertEqual([each["records"] for each in ticks], [10])
        self.assertEqual(ticks[0]["python"]["p50"]["min"], 1000.0)
        self.assertEqual(ticks[0]["python"]["p99"]["max"], 1600.0)
        self.assertEqual(ticks[0]["rust"]["allocs"]["max"], 42000)
        self.assertEqual(ticks[0]["python"]["samples"], [20, 20])

    def test_soak_rows_of_a_paired_report(self):
        rust, python = baseline_sheet.soak_rows(report("rust", 7_000_000)), baseline_sheet.soak_rows(report("python", 3_000_000))
        self.assertEqual((rust["samples"], python["samples"]), (1440, 1440))
        self.assertTrue(rust["rise"] > python["rise"] > 0)
        self.assertEqual(rust["events_answered"], 4)
        self.assertEqual(rust["handles_max"], 200)
        self.assertEqual(rust["cpu_seconds"], 2878.0)
        self.assertEqual(rust["cpu_seconds_per_hour"], round(2878.0 / 24.0, 1))
        self.assertGreater(rust["slope_bytes_per_day"], python["slope_bytes_per_day"])

    def test_soak_rows_of_a_report_with_no_samples_say_so_and_do_not_fail(self):
        found = baseline_sheet.soak_rows({"engine": "rust", "samples": [], "events": []})
        self.assertEqual(found["samples"], 0)
        self.assertIsNone(found["last_private"])

    def test_read_soak_finds_the_reference_beside_the_rust_report(self):
        base = Path(tempfile.mkdtemp(prefix="car-baseline-soak-test-"))
        self.addCleanup(shutil.rmtree, base, True)
        (base / "soak-x.json").write_text(json.dumps(report("rust", 7_000_000)), encoding="utf-8")
        (base / "soak-x-reference.json").write_text(json.dumps(report("python", 3_000_000)), encoding="utf-8")
        found = baseline_all.read_soak(base / "soak-x.json")
        self.assertEqual((found["rust"]["engine"], found["python"]["engine"]), ("rust", "python"))


class SheetTests(Scratch):
    def test_the_sheet_has_a_row_with_both_sides_and_the_gain(self):
        text = baseline_sheet.sheet(dict(rounds_report(), rounds=2))
        line = next(each for each in text.splitlines() if each.startswith("| host start: process to 'watcher started'"))
        self.assertIn("3.200 (3.000-3.600, n=4)", line)
        self.assertIn("0.600 (0.500-0.800, n=4)", line)
        self.assertTrue(line.rstrip().endswith("5.3x |"), line)

    def test_the_sheet_names_the_load_and_the_tick_table(self):
        text = baseline_sheet.sheet(dict(rounds_report(), rounds=2))
        self.assertIn("CPU busy median", text)
        self.assertIn("most at once: cargo 1, rustc 4", text)
        self.assertIn("| 10 records |", text)

    def test_a_missing_section_leaves_no_empty_row(self):
        found = baseline_all.empty_report(mock.Mock(reference=None, rounds=0, out="out"))
        text = baseline_sheet.sheet(found)
        self.assertNotIn("private memory after 1 h", text)
        self.assertNotIn("tick latency", text)

    def test_the_load_line_over_nothing_does_not_fail(self):
        self.assertIn("0 readings", baseline_sheet.load_line([]))

    def test_the_sizes_and_the_abort_table(self):
        found = rounds_report()
        found["sizes"] = {"binaries": {"standard": {"car_core.dll": 11_000_000, "codex-auto-resume.exe": None}},
                          "archives": {"v0626": {"standard zip": {"name": "a.zip", "bytes": 12_870_080, "sha256": "x"}, "standard setup": None},
                                       "tree": {"standard zip": {"name": "b.zip", "bytes": 13_212_889, "sha256": "y"}, "standard setup": None}}}
        found["abort"] = {"files": {"standard car_core.dll": {"unwind": 1000, "abort": 900, "unwind_deflated": 500, "abort_deflated": 460},
                                    "standard missing.exe": {"unwind": None, "abort": 5}}}
        text = baseline_sheet.sheet(found)
        self.assertIn("11,000,000", text)
        self.assertIn("| standard zip | 12.27 MiB | 12.60 MiB | at most 5 MiB |", text)
        self.assertIn("| standard car_core.dll | 1,000 | 900 | 100 (10.0 %) | 40 |", text)
        self.assertIn("| standard missing.exe | None | 5 | - | - |", text)

    def test_the_soak_rows_come_from_both_runs(self):
        found = rounds_report()
        found["soak"] = {"run": "soak-x", "python": baseline_sheet.soak_rows(report("python", 3_000_000)),
                         "rust": baseline_sheet.soak_rows(report("rust", 7_000_000))}
        text = baseline_sheet.sheet(found)
        self.assertIn("| CPU seconds in 24 h | 2878 | 2878 | |", text)
        self.assertIn("24 h soak (paired run soak-x)", text)

    def test_only_sheet_rewrites_the_markdown_from_the_raw_json(self):
        out = self.base / "out"
        out.mkdir()
        (out / "baseline.json").write_text(json.dumps(dict(rounds_report(), rounds=2)), encoding="utf-8")
        with mock.patch("builtins.print"):
            self.assertEqual(baseline_all.main(["--out", str(out), "--only", "sheet"]), 0)
        self.assertIn("| host start", (out / "BASELINE.md").read_text(encoding="utf-8"))

    def test_a_note_goes_to_the_sheet_and_the_raw_json_once(self):
        out = self.base / "out"
        out.mkdir()
        (out / "baseline.json").write_text(json.dumps(dict(rounds_report(), rounds=2)), encoding="utf-8")
        with mock.patch("builtins.print"):
            for _ in range(2):
                baseline_all.main(["--out", str(out), "--only", "sheet", "--note", "the PC was busy"])
        self.assertEqual((out / "BASELINE.md").read_text(encoding="utf-8").count("* the PC was busy"), 1)
        self.assertEqual(json.loads((out / "baseline.json").read_text(encoding="utf-8"))["notes"], ["the PC was busy"])

    def test_the_real_install_is_refused_as_an_output(self):
        real = Path(os.environ.get("USERPROFILE", str(self.base))) / ".codex-auto-resume" / "baseline"
        with self.assertRaises(SystemExit):
            baseline_all.main(["--out", str(real), "--only", "sheet"])


class AbortTests(Scratch):
    def test_savings_are_the_difference_of_the_two_builds_raw_and_deflated(self):
        folders = {}
        for label, scale in (("unwind", 4), ("abort", 3)):
            for edition in ("standard", "advanced"):
                folder = self.base / label / edition
                folder.mkdir(parents=True)
                for name in ("car_core.dll", "codex-auto-resume.exe"):
                    (folder / name).write_bytes(bytes(range(256)) * (100 * scale))
                folders[(label, edition)] = folder
        found = baseline_all.abort_savings({edition: folders[("unwind", edition)] for edition in ("standard", "advanced")},
                                           {edition: folders[("abort", edition)] for edition in ("standard", "advanced")})
        entry = found["files"]["standard car_core.dll"]
        self.assertEqual((entry["unwind"], entry["abort"]), (102_400, 76_800))
        self.assertEqual(entry["unwind_deflated"], len(zlib.compress(bytes(range(256)) * 400, 9)))
        self.assertEqual(len(found["files"]), 4)

    def test_a_missing_binary_is_none_not_a_failure(self):
        empty = self.base / "empty"
        empty.mkdir()
        found = baseline_all.abort_savings({"standard": empty, "advanced": empty}, {"standard": empty, "advanced": empty})
        self.assertIsNone(found["files"]["standard car_core.dll"]["unwind"])

    def test_the_abort_build_is_an_environment_variable_in_a_target_of_its_own(self):
        calls = []

        def fake(arguments, **options):
            calls.append((arguments, options))
            return mock.Mock(returncode=0, stdout="", stderr="")

        with mock.patch.object(baseline_all.subprocess, "run", side_effect=fake):
            built = baseline_all.build_abort(self.base / "abort", say=lambda _t: None)
        self.assertEqual(sorted(built), ["advanced", "standard"])
        self.assertEqual(len(calls), 2)
        for arguments, options in calls:
            environment = options["env"]
            self.assertEqual(environment["CARGO_PROFILE_RELEASE_PANIC"], "abort")
            self.assertTrue(environment["CARGO_TARGET_DIR"].startswith(str(self.base / "abort")))
            self.assertIn("tools/rustflags.sh release", arguments[-1])
            self.assertIn("--locked", arguments[-1])
            self.assertTrue(options["creationflags"] == baseline_common.NO_WINDOW)

    def test_the_builds_run_in_gits_bash_not_a_launcher_of_wsl(self):
        bash = baseline_all.git_bash()
        self.assertTrue(bash.lower().endswith("bash.exe"), bash)
        self.assertNotIn("system32", bash.lower())
        text = (ROOT / "tests" / "rustdiff" / "baseline_all.py").read_text(encoding="utf-8")
        self.assertNotIn('["bash"', text)

    def test_a_failed_abort_build_is_an_error_not_a_number(self):
        with mock.patch.object(baseline_all.subprocess, "run", return_value=mock.Mock(returncode=1, stdout="", stderr="no")):
            with self.assertRaises(RuntimeError):
                baseline_all.build_abort(self.base / "abort", say=lambda _t: None)

    def test_the_tree_s_profiles_are_never_edited_by_the_baseline_tools(self):
        for name in ("baseline_all.py", "baseline_sheet.py"):
            text = (ROOT / "tests" / "rustdiff" / name).read_text(encoding="utf-8")
            self.assertNotIn("Cargo.toml", text, name)
            self.assertNotIn("config.toml", text, name)


class SafetyTests(unittest.TestCase):
    def test_every_child_is_started_with_the_guards_and_no_real_codex_home(self):
        with mock.patch.dict(os.environ, {"CODEX_HOME": "C:/real", "CODEX_AUTO_RESUME_HOME": "C:/real2", "CAR_NO_REAL_ENGINE": "0"}):
            found = baseline_all.safe_environment()
        self.assertNotIn("CODEX_HOME", found)
        self.assertNotIn("CODEX_AUTO_RESUME_HOME", found)
        self.assertEqual(found["CAR_NO_REAL_ENGINE"], "1")
        for name in ("CAR_NO_REAL_POWER", "CAR_NO_REAL_LAUNCH", "CAR_NO_REAL_PROCESSES", "CAR_NO_REAL_SECRETS", "CAR_NO_REAL_NETWORK"):
            self.assertEqual(found[name], "1", name)
        self.assertTrue(found["CODEX_AUTO_RESUME_CODEX_EXE"].lower().endswith("codex.exe"))
        self.assertFalse(Path(found["CODEX_AUTO_RESUME_CODEX_EXE"]).exists())

    def test_every_program_the_baseline_tools_start_has_no_console_window(self):
        for name in ("baseline_all.py", "baseline_sheet.py"):
            text = (ROOT / "tests" / "rustdiff" / name).read_text(encoding="utf-8")
            for match in re.finditer(r"subprocess\.(?:run|Popen)\(", text):
                call = text[match.start():match.start() + 900]
                call = call[:call.find("\n\n")] if "\n\n" in call else call
                self.assertIn("creationflags", call, "%s: a child without CREATE_NO_WINDOW near %r" % (name, call[:80]))

    def test_no_tool_signals_a_process_it_did_not_start(self):
        text = (ROOT / "tests" / "rustdiff" / "baseline_all.py").read_text(encoding="utf-8")
        for forbidden in ("taskkill", "os.kill(", "Stop-Process", ".terminate()", "pkill"):
            self.assertNotIn(forbidden, text)

    def test_the_tools_read_no_real_state(self):
        for name in ("baseline_all.py", "baseline_sheet.py"):
            text = (ROOT / "tests" / "rustdiff" / name).read_text(encoding="utf-8")
            for forbidden in ("winreg", "reg add", "reg delete", "HKCU", ".codex-auto-resume\"", "gh ", "git push", "urlopen", "requests"):
                self.assertNotIn(forbidden, text, name)

    def test_the_hour_run_keeps_every_watcher_on_a_scratch_tree_of_its_own(self):
        bases = []

        class Fake:
            def __init__(self, name):
                self.name, self.stopped = name, 0
                self.home = Path("x")

            def start_watcher(self):
                return mock.Mock(pid=1, poll=lambda: None, wait=lambda timeout=None: 0)

            def signal_stop(self):
                self.stopped += 1

            def end_all(self):
                return []

        class FakeWorlds:
            def make(self, engine):
                bases.append(engine)
                return Fake(engine), Path("b%d" % len(bases))

        clock = [0.0]
        with mock.patch.object(baseline_all.host, "log_size", return_value=0), \
                mock.patch.object(baseline_all.memory, "wait_started", return_value=0.1), \
                mock.patch.object(baseline_all.memory, "sample", side_effect=lambda pid, since: {"private": 1, "t": since}):
            series = baseline_all.hour_run(FakeWorlds(), 3, 120.0, 60.0, 10.0, say=lambda _t: None,
                                           clock=lambda: clock[0], pause=lambda seconds: clock.__setitem__(0, clock[0] + max(seconds, 0.5)))
        self.assertEqual(sorted(bases), ["python"] * 3 + ["rust"] * 3)
        self.assertEqual((len(series["python"]), len(series["rust"])), (3, 3))
        self.assertEqual(series["left_running"], [])
        self.assertTrue(all(len(each) == 3 for each in series["python"]))     # 10 s, 70 s and the last at 120 s


if __name__ == "__main__":
    unittest.main()
