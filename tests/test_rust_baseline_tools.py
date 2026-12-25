"""The baseline's tools (RUSTIFY-DESIGN 3.3 and 5, seat R0): the Python side of `car-harness bench`, the stage-4 scripts and
the rules they stand on, held by tests that need no baseline and no quiet PC.

* the statistics - one nearest-rank rule in Python (`bench_reference`, `baseline_common`) and in Rust (`car-harness bench
  stats`), the row's keys on both sides, the comparison table;
* the size reader on a fixture folder (the four files, the sidecars, a missing file, the goals);
* the measuring helpers on stand-ins: the watcher marks (the log's NEW text only, the heartbeat after it, a process that
  ends), the command line's two timings against stand-in programs, `soak.sample_process` on a child of this test;
* the safety rails: every program of ours runs on a scratch PC with the real engine off and the power guard on, the
  Python side goes through refguard, the tag's build is offline, no tool may be pointed at the real install;
* (needs a car-harness build and the bundled runtime) one fixture of three records made by the reference, ticked by both
  sides: the same keys, the same records, the same waiting, no backend question and no send.

Nothing here starts a real Codex, reads the real home or the real registry, or touches the network.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
for _folder in (str(ROOT / "tests"), str(ROOT / "src")):
    if _folder not in sys.path:
        sys.path.insert(0, _folder)

from rustdiff import baseline_cli, baseline_common, baseline_host, baseline_sizes, bench_reference  # noqa: E402
from rustdiff import soak  # noqa: E402

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def harness_binary() -> Path | None:
    """A built car-harness: CODEX_AR_HARNESS_EXE, then the release build, then the debug one."""
    named = os.environ.get("CODEX_AR_HARNESS_EXE")
    candidates = [Path(named)] if named else []
    target = Path(os.environ["CARGO_TARGET_DIR"]) if os.environ.get("CARGO_TARGET_DIR") else ROOT / "src" / "rust" / "target"
    candidates += [target / "release" / "car-harness.exe", target / "debug" / "car-harness.exe"]
    return next((path for path in candidates if path.is_file()), None)


class Scratch(unittest.TestCase):
    def setUp(self):
        self.base = Path(tempfile.mkdtemp(prefix="car-baseline-test-"))
        self.addCleanup(shutil.rmtree, self.base, True)


# ---------------------------------------------------------------------------------------------------- the statistics
class StatisticsTests(unittest.TestCase):
    def test_nearest_rank_is_the_one_rule_of_both_sides(self):
        ordered = list(range(1, 201))
        for percent, expected in ((50, 100), (90, 180), (99, 198), (100, 200), (1, 2)):
            self.assertEqual(baseline_common.percentile(ordered, percent), expected, percent)
            self.assertEqual(bench_reference.percentile(ordered, percent), expected, percent)
        self.assertEqual(baseline_common.percentile([], 50), 0)
        self.assertEqual(baseline_common.percentile([7], 99), 7)
        # unsorted input is sorted first; three samples: p50 the middle, p99 the last
        self.assertEqual(baseline_common.percentile([3, 1, 2], 50), 2)
        self.assertEqual(baseline_common.percentile([3, 1, 2], 99), 3)

    def test_a_summary_has_median_p90_and_the_extremes(self):
        found = baseline_common.summary([5.0, 1.0, 3.0, 2.0, 4.0, 10.0, 9.0, 8.0, 7.0, 6.0])
        self.assertEqual(found, {"n": 10, "median": 5.0, "p90": 9.0, "min": 1.0, "max": 10.0})
        self.assertEqual(baseline_common.summary([]), {"n": 0, "median": 0, "p90": 0, "min": 0, "max": 0})

    def test_a_tick_row_has_the_keys_in_the_order_both_sides_write(self):
        row = bench_reference.row_of(10, [3_000_000, 1_000_000, 2_000_000], 4.0, 10)
        self.assertEqual(tuple(row), bench_reference.ROW_KEYS)
        self.assertEqual((row["p50"], row["p90"], row["p99"], row["min"], row["max"], row["mean"]),
                         (2.0, 3.0, 3.0, 1.0, 3.0, 2.0))
        self.assertEqual((row["samples"], row["records"], row["waiting"], row["backend_calls"]), (3, 10, 10, 4.0))
        self.assertIsNone(row["allocs"])
        self.assertIsNone(row["alloc_bytes"])

    def test_the_rust_side_writes_the_same_row_for_the_same_samples(self):
        exe = harness_binary()
        if exe is None:
            self.skipTest("no car-harness build (cargo build -p car-harness): the Rust side's row is not compared here")
        samples = [3_000_000, 1_000_000, 2_000_000, 9_500_000, 400_000, 7_250_000, 12_000_000, 6_000_000, 5_000_001, 100]
        done = subprocess.run([str(exe), "bench", "stats", ",".join(map(str, samples))], capture_output=True,
                              creationflags=NO_WINDOW, timeout=120, env=dict(os.environ, CAR_NO_REAL_ENGINE="1"))
        self.assertEqual(done.returncode, 0, done.stderr)
        rust = json.loads(done.stdout)["row"]
        python = bench_reference.row_of(0, samples, 0.0, 0)
        self.assertEqual(list(rust), list(python))
        for key in ("measure", "samples", "unit", "p50", "p90", "p99", "min", "max", "mean"):
            self.assertAlmostEqual(rust[key], python[key], places=6, msg=key) if isinstance(rust[key], float) \
                else self.assertEqual(rust[key], python[key], key)

    def test_the_comparison_puts_the_rows_side_by_side_with_the_ratio(self):
        reference = {"rows": [{"measure": "tick", "records": 10, "p50": 100.0, "p99": 200.0},
                              {"measure": "tick", "records": 100, "p50": 1000.0, "p99": 1500.0}]}
        rust = {"rows": [{"measure": "tick", "records": 10, "p50": 4.0, "p99": 10.0}]}
        text = bench_reference.compare(reference, rust)
        lines = text.splitlines()
        self.assertEqual(len(lines), 3, text)
        self.assertIn("25.0", lines[1])
        self.assertIn("20.0", lines[1])
        self.assertIn("no row", lines[2])

    def test_a_table_aligns_its_columns(self):
        text = baseline_common.table("T", ["a", "bb"], [["x", 1], ["yyyy", 22222]])
        lines = text.splitlines()
        self.assertEqual(lines[0], "T")
        self.assertEqual(len({len(line) for line in lines[1:]}), 1, text)
        self.assertEqual(baseline_common.mib(1048576), "1.00 MiB")
        self.assertEqual(baseline_common.mib(None), "-")


# ------------------------------------------------------------------------------------------------------- the sizes
class SizesTests(Scratch):
    def dist(self, advanced_setup=True) -> Path:
        folder = self.base / "dist"
        folder.mkdir()
        for name, size in (("CodexAutoResume-v0.6.27-win-x64.zip", 1000), ("CodexAutoResume-Setup-v0.6.27.exe", 1100),
                           ("CodexAutoResume-Advanced-v0.6.27-win-x64.zip", 2000),
                           ("CodexAutoResume-Advanced-Setup-v0.6.27.exe", 2100)):
            if "Advanced-Setup" in name and not advanced_setup:
                continue
            (folder / name).write_bytes(b"x" * size)
            (folder / (name + ".sha256")).write_text("%s  %s\n" % ("ab" * 32, name), encoding="utf-8")
        (folder / "notes.txt").write_text("not a release file", encoding="utf-8")
        return folder

    def test_the_four_files_are_found_by_name_with_their_bytes_and_digests(self):
        found = baseline_sizes.archives(self.dist())
        self.assertEqual({key: each["bytes"] for key, each in found.items()},
                         {"standard zip": 1000, "standard setup": 1100, "advanced zip": 2000, "advanced setup": 2100})
        self.assertEqual(found["standard zip"]["sha256"], "ab" * 32)
        self.assertEqual(found["advanced setup"]["name"], "CodexAutoResume-Advanced-Setup-v0.6.27.exe")

    def test_a_missing_file_is_none_not_a_guess(self):
        found = baseline_sizes.archives(self.dist(advanced_setup=False))
        self.assertIsNone(found["advanced setup"])
        self.assertIsNotNone(found["advanced zip"])
        self.assertEqual(set(baseline_sizes.archives(self.base / "nowhere").values()), {None})

    def test_names_are_told_apart_by_edition_and_kind(self):
        classify = baseline_sizes.classify
        self.assertEqual(classify("CodexAutoResume-v0.6.26-win-x64.zip"), "standard zip")
        self.assertEqual(classify("CodexAutoResume-Advanced-v0.6.26-win-x64.zip"), "advanced zip")
        self.assertEqual(classify("CodexAutoResume-Setup-v0.6.26.exe"), "standard setup")
        self.assertEqual(classify("CodexAutoResume-Advanced-Setup-v0.6.26.exe"), "advanced setup")
        self.assertIsNone(classify("CodexAutoResume-v0.6.26-win-x64.zip.sha256"))
        self.assertIsNone(classify("codex-auto-resume.exe"))

    def test_the_binaries_are_raw_bytes_of_the_two_files_per_edition(self):
        standard, advanced = self.base / "std", self.base / "adv"
        standard.mkdir(), advanced.mkdir()
        (standard / "car_core.dll").write_bytes(b"d" * 3000)
        (standard / "codex-auto-resume.exe").write_bytes(b"e" * 2000)
        (advanced / "car_core.dll").write_bytes(b"d" * 4000)
        found = baseline_sizes.binaries(standard, advanced)
        self.assertEqual(found["standard"], {"car_core.dll": 3000, "codex-auto-resume.exe": 2000})
        self.assertEqual(found["advanced"], {"car_core.dll": 4000, "codex-auto-resume.exe": None})

    def test_the_goals_name_what_is_missed(self):
        mib = baseline_common.MIB
        alpha = {"standard zip": {"bytes": 6 * mib}, "advanced zip": {"bytes": 6 * mib}}
        sizes = {"standard": {"car_core.dll": 7 * mib, "codex-auto-resume.exe": 5 * mib},
                 "advanced": {"car_core.dll": None, "codex-auto-resume.exe": 6 * mib}}
        missed = baseline_sizes.over_goal(alpha, sizes)
        self.assertEqual(len(missed), 2, missed)
        self.assertTrue(any("standard zip" in line for line in missed), missed)
        self.assertTrue(any("car_core.dll" in line and "standard" in line for line in missed), missed)
        # exactly at a goal is not over it
        self.assertEqual(baseline_sizes.over_goal({"standard zip": {"bytes": 5 * mib}}, {}), [])

    def test_the_sheet_has_a_row_for_every_file(self):
        before = baseline_sizes.archives(self.dist())
        text = baseline_sizes.sheet(before, {key: None for key in before}, {})
        for key in ("standard zip", "standard setup", "advanced zip", "advanced setup", "car_core.dll",
                    "codex-auto-resume.exe"):
            self.assertIn(key, text)

    def test_the_published_pin_of_v0_6_26_is_read_from_the_update_checks_table(self):
        pins = baseline_sizes.pinned("0.6.26")
        self.assertEqual(set(pins), {"standard zip", "advanced zip"})
        for value in pins.values():
            self.assertRegex(value, "^[0-9a-f]{64}$")
        self.assertEqual(baseline_sizes.pinned("0.0.0"), {})

    def test_a_build_is_compared_by_size_and_by_the_pin(self):
        built = {"standard zip": {"name": "a.zip", "bytes": 1010, "sha256": "aa" * 32}, "advanced zip": None}
        published = {"standard zip": {"name": "a.zip", "bytes": 1000, "sha256": "bb" * 32}}
        same = baseline_sizes.comparison(built, published, {"standard zip": "aa" * 32})
        self.assertEqual(len(same), 1)
        self.assertIn("+10 bytes", same[0])
        self.assertIn("IS the pinned one", same[0])
        other = baseline_sizes.comparison(built, published, {"standard zip": "cc" * 32})
        self.assertIn("not the pinned one", other[0])
        self.assertNotIn("pinned", baseline_sizes.comparison(built, {}, {})[0])

    def test_the_tags_build_is_offline_and_leaves_no_bytecode(self):
        environment = baseline_sizes.offline_environment()
        for name in ("HTTP_PROXY", "HTTPS_PROXY", "http_proxy", "https_proxy", "ALL_PROXY"):
            self.assertEqual(environment[name], baseline_sizes.DEAD_PROXY, name)
        self.assertNotIn("NO_PROXY", {name.upper() for name in environment})
        self.assertEqual(environment["PYTHONDONTWRITEBYTECODE"], "1")

    def test_a_tag_that_is_not_in_the_checkout_stops_the_build_before_anything_is_made(self):
        with self.assertRaises(SystemExit) as stopped:
            baseline_sizes.extract_tag("v0.0.0-not-a-tag", self.base / "tree")
        self.assertIn("not in this checkout", str(stopped.exception))

    def test_the_tag_tree_is_taken_out_of_git_without_a_checkout(self):
        baseline_sizes.extract_tag("v0.6.26", self.base / "tree")
        self.assertTrue((self.base / "tree" / "build" / "make_release.py").is_file())
        self.assertTrue((self.base / "tree" / ".codex-plugin" / "plugin.json").is_file())
        manifest = json.loads((self.base / "tree" / ".codex-plugin" / "plugin.json").read_text(encoding="utf-8-sig"))
        self.assertEqual(manifest["version"], "0.6.26")


# ------------------------------------------------------------------------------------------------------ measuring
class FakeState:
    def __init__(self, process, after: float):
        self.process, self.after, self.born = process, after, time.time()

    def beat(self):
        if time.time() - self.born < self.after:
            return None
        return {"at": time.time(), "pid": self.process.pid, "ok": 1}


class FakeProcess:
    def __init__(self, pid=4242, ends_at=None):
        self.pid, self.ends_at = pid, ends_at

    def poll(self):
        return 0 if self.ends_at is not None and time.perf_counter() >= self.ends_at else None


class FakeWorld:
    def __init__(self, home: Path):
        self.home = home
        (home / "logs").mkdir(parents=True)
        self.log = home / "logs" / "auto-resume.log"


class MarksTests(Scratch):
    def write_later(self, world, delay, text):
        def write():
            time.sleep(delay)
            with open(world.log, "a", encoding="utf-8") as stream:
                stream.write(text)
        threading.Thread(target=write, daemon=True).start()

    def test_the_marks_are_the_new_logs_first_words_then_the_first_heartbeat(self):
        world = FakeWorld(self.base / "home")
        world.log.write_text("old line: watcher started (pid 1)\n", encoding="utf-8")
        offset = world.log.stat().st_size
        process = FakeProcess()
        self.write_later(world, 0.25, "watcher started (pid 4242, state x)\n")
        state = FakeState(process, after=0.6)
        t0 = time.perf_counter()
        marks = baseline_host.watch_marks(world, state, process, t0, offset, time.time(), limit=10.0)
        self.assertIsNotNone(marks["started"])
        self.assertGreaterEqual(marks["started"], 0.2, "the old line before the offset is not the mark")
        self.assertLess(marks["started"], 0.6)
        self.assertGreaterEqual(marks["heartbeat"], 0.55)
        self.assertGreater(marks["heartbeat"], marks["started"])

    def test_an_old_line_alone_is_never_a_start(self):
        world = FakeWorld(self.base / "home")
        world.log.write_text("watcher started (pid 1)\n", encoding="utf-8")
        process = FakeProcess()
        marks = baseline_host.watch_marks(world, FakeState(process, 0.0), process, time.perf_counter(),
                                          world.log.stat().st_size, time.time(), limit=0.4)
        self.assertEqual(marks, {"started": None, "heartbeat": None})

    def test_a_heartbeat_of_another_process_is_not_this_ones(self):
        world = FakeWorld(self.base / "home")
        process = FakeProcess(pid=1)
        world.log.write_text("watcher started (pid 1)\n", encoding="utf-8")
        other = FakeProcess(pid=2)
        marks = baseline_host.watch_marks(world, FakeState(other, 0.0), process, time.perf_counter(), 0, time.time(),
                                          limit=0.4)
        self.assertIsNotNone(marks["started"])
        self.assertIsNone(marks["heartbeat"])

    def test_a_process_that_ends_stops_the_wait(self):
        world = FakeWorld(self.base / "home")
        process = FakeProcess(ends_at=time.perf_counter() + 0.2)
        t0 = time.perf_counter()
        marks = baseline_host.watch_marks(world, FakeState(process, 99), process, t0, 0, time.time(), limit=30.0)
        self.assertEqual(marks, {"started": None, "heartbeat": None})
        self.assertLess(time.perf_counter() - t0, 5.0)

    def test_a_rust_world_without_the_core_is_refused_before_anything_is_built(self):
        with self.assertRaises(SystemExit) as stopped:
            baseline_host.make_world("rust", self.base / "no-core", None, self.base)
        self.assertIn("car_core.dll", str(stopped.exception))
        self.assertEqual(list(self.base.glob("car-baseline-*")), [], "no scratch tree was left behind")

    def test_a_process_this_test_started_can_be_read_and_one_that_ended_cannot(self):
        child = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"], creationflags=NO_WINDOW,
                                 stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.addCleanup(lambda: child.poll() is None and child.kill())
        time.sleep(0.5)
        taken = soak.sample_process(child.pid)
        self.assertIsNotNone(taken)
        self.assertGreater(taken["private"], 1 << 20)
        self.assertGreater(taken["handles"], 5)
        self.assertGreaterEqual(taken["threads"], 1)
        child.kill()
        child.wait()
        self.assertIsNone(soak.sample_process(child.pid))


# ---------------------------------------------------------------------------------------------- the command line
class CommandLineTests(Scratch):
    def program(self, body: str) -> list:
        path = self.base / "program.py"
        path.write_text(body, encoding="utf-8")
        return [sys.executable, str(path)]

    def test_the_rust_commands_are_the_cores_own_words(self):
        commands = baseline_cli.rust_commands(Path("C:/x/codex-auto-resume.exe"), Path("C:/h"))
        self.assertEqual(commands["bridge"], [str(Path("C:/x/codex-auto-resume.exe")), "bridge", "--home", str(Path("C:/h")),
                                              "status"])
        self.assertEqual(commands["mcp"][1:], ["mcp", "--home", str(Path("C:/h"))])

    def test_the_python_commands_all_go_through_the_reference_guard(self):
        from rustdiff import reference
        asked = []
        original = reference.command
        reference.command = lambda script, *arguments, paths, which=None: asked.append((script, arguments)) or ["py", script]
        self.addCleanup(setattr, reference, "command", original)
        import released
        package = released.package
        released.package = lambda tag: Path("C:/tag-src")
        self.addCleanup(setattr, released, "package", package)
        commands, source = baseline_cli.python_commands(self.base, "v0.6.26")
        self.assertEqual(set(commands), {"bridge", "mcp", "boot"})
        self.assertEqual(len(asked), 3, "each of the three starts is built by reference.command (refguard's boot)")
        self.assertEqual(source, Path("C:/tag-src"))

    def test_a_bridge_that_answers_ok_is_timed(self):
        argv = self.program("import sys; sys.stdout.write('{\"ok\": true, \"x\": 1}')")
        elapsed = baseline_cli.run_bridge(argv, dict(os.environ), self.base)
        self.assertGreater(elapsed, 0.0)

    def test_a_bridge_that_fails_or_does_not_say_ok_is_an_error_not_a_number(self):
        with self.assertRaises(RuntimeError):
            baseline_cli.run_bridge(self.program("import sys; sys.exit(3)"), dict(os.environ), self.base)
        with self.assertRaises(RuntimeError):
            baseline_cli.run_bridge(self.program("print('{\"ok\": false}')"), dict(os.environ), self.base)

    def test_the_mcp_first_reply_is_timed_from_before_the_process(self):
        argv = self.program("import sys, json, time\nline = sys.stdin.readline()\ntime.sleep(0.3)\n"
                            "sys.stdout.write(json.dumps({'jsonrpc': '2.0', 'id': 1, 'result': {}}) + '\\n')\n"
                            "sys.stdout.flush()\nsys.stdin.read()\n")
        elapsed = baseline_cli.run_mcp(argv, dict(os.environ), self.base)
        self.assertGreaterEqual(elapsed, 0.3)
        self.assertLess(elapsed, 30.0)

    def test_an_mcp_server_that_says_nothing_or_no_result_is_an_error(self):
        with self.assertRaises(RuntimeError):
            baseline_cli.run_mcp(self.program("import sys; sys.stdin.readline()"), dict(os.environ), self.base)
        with self.assertRaises(RuntimeError):
            baseline_cli.run_mcp(self.program("import sys; sys.stdin.readline(); print('{\"error\": 1}')"),
                                 dict(os.environ), self.base)

    def test_a_missing_program_stops_the_run_before_it_starts_anything(self):
        with self.assertRaises(SystemExit):
            baseline_cli.measure("rust", 1, 0, self.base / "no.exe", None)


# ----------------------------------------------------------------------------------------------- the safety rails
class SafetyTests(Scratch):
    def test_a_program_of_ours_runs_on_a_scratch_pc_with_the_guards_on(self):
        environment = baseline_common.scratch_environment(self.base, {"X": "1"})
        for name in ("USERPROFILE", "HOME", "LOCALAPPDATA", "APPDATA", "CODEX_HOME"):
            self.assertTrue(Path(environment[name]).is_relative_to(self.base), name)
        self.assertEqual(environment["CAR_NO_REAL_ENGINE"], "1")
        self.assertEqual(environment["CAR_NO_POWER_ACTION"], "1")
        self.assertTrue(Path(environment["CODEX_AUTO_RESUME_CODEX_EXE"]).is_relative_to(self.base))
        self.assertFalse(Path(environment["CODEX_AUTO_RESUME_CODEX_EXE"]).exists())
        self.assertEqual(environment["X"], "1")

    def test_no_program_of_ours_can_reach_this_pcs_registry_toast_or_desktop_pipe(self):
        # Seat corefix: a stub core wrote the real HKCU protocol handler once; every program these tools start carries the
        # guards, over folders of the scratch tree.
        guards = baseline_common.guards(self.base)
        self.assertEqual(set(guards), {"CAR_NO_REAL_REGISTRY", "CAR_NO_REAL_TOAST", "CAR_NO_REAL_IPC", "CAR_NO_REAL_ENGINE",
                                       "CODEX_AUTO_RESUME_DESKTOP"})
        for name in ("CAR_NO_REAL_REGISTRY", "CAR_NO_REAL_TOAST", "CODEX_AUTO_RESUME_DESKTOP"):
            self.assertTrue(Path(guards[name]).is_absolute() and Path(guards[name]).is_relative_to(self.base), name)
        self.assertEqual((guards["CAR_NO_REAL_IPC"], guards["CAR_NO_REAL_ENGINE"]), ("1", "1"))
        environment = baseline_common.scratch_environment(self.base)
        for name, value in guards.items():
            self.assertEqual(environment[name], value, name)
        # the soak's scratch world, as the host and memory tools use it, and the reference's and the Rust host's own
        world = baseline_host.GuardedWorld(self.base / "world", "python", Path("none"), None)
        for name, value in baseline_common.guards(world.base).items():
            self.assertEqual(world.environment()[name], value, name)
        reference_environment = bench_reference.environment(self.base / "ref", self.base)
        self.assertEqual(reference_environment["CAR_NO_REAL_IPC"], "1")
        self.assertTrue(Path(reference_environment["CAR_NO_REAL_REGISTRY"]).is_relative_to(self.base))
        host = (ROOT / "src" / "rust" / "crates" / "car-harness" / "src" / "bench" / "host.rs").read_text(encoding="utf-8")
        for name in guards:
            if name != "CAR_NO_REAL_ENGINE":
                self.assertIn('"%s"' % name, host, name)

    def test_what_points_at_a_real_home_is_dropped_from_the_environment(self):
        saved = {name: os.environ.get(name) for name in ("CODEX_AUTO_RESUME_HOME", "CODEX_HOME", "CAR_CORE_X")}
        os.environ.update(CODEX_AUTO_RESUME_HOME="C:\\real", CODEX_HOME="C:\\real-codex", CAR_CORE_X="1")
        try:
            environment = baseline_common.scratch_environment(self.base)
        finally:
            for name, value in saved.items():
                os.environ.pop(name, None) if value is None else os.environ.__setitem__(name, value)
        self.assertNotIn("CODEX_AUTO_RESUME_HOME", environment)
        self.assertNotIn("CAR_CORE_X", environment)
        self.assertNotEqual(environment["CODEX_HOME"], "C:\\real-codex")

    def test_the_real_install_and_the_real_codex_home_are_known_when_named(self):
        profile = os.environ.get("USERPROFILE", "")
        self.assertTrue(profile)
        self.assertTrue(baseline_common.is_real_home(Path(profile) / ".codex-auto-resume"))
        self.assertTrue(baseline_common.is_real_home(Path(profile) / ".codex" / "sessions"))
        self.assertFalse(baseline_common.is_real_home(self.base))

    def test_the_references_default_is_the_final_tag(self):
        self.assertEqual(baseline_common.REFERENCE, "v0.6.26")
        self.assertEqual(bench_reference.REFERENCE, "v0.6.26")
        saved = os.environ.pop("CODEX_AR_REFERENCE", None)
        try:
            self.assertEqual(baseline_common.reference_tag(None), "v0.6.26")
            self.assertEqual(baseline_common.reference_tag("v0.6.25"), "v0.6.25")
        finally:
            if saved is not None:
                os.environ["CODEX_AR_REFERENCE"] = saved

    def test_no_tool_reads_the_real_home_by_name(self):
        # The only mention of the real folders is the one that refuses them (baseline_common.is_real_home).
        for name in ("baseline_host.py", "baseline_cli.py", "baseline_memory.py", "baseline_sizes.py", "bench_reference.py"):
            text = (ROOT / "tests" / "rustdiff" / name).read_text(encoding="utf-8")
            self.assertNotIn(".codex-auto-resume", text, name)


# ------------------------------------------------------------------------------------- one fixture, both sides ticked
class TickParityTests(Scratch):
    def test_the_reference_and_rust_tick_the_same_fixture_to_the_same_shape(self):
        exe = harness_binary()
        if exe is None:
            self.skipTest("no car-harness build (cargo build -p car-harness): the Rust tick is not run here")
        from rustdiff import refpython
        try:
            refpython.interpreter()
        except (SystemExit, OSError, RuntimeError) as why:
            self.skipTest("no bundled runtime for the reference: %s" % why)
        fixtures = self.base / "fixtures"
        made = bench_reference.make_fixtures(fixtures, (3,), bench_reference.REFERENCE)
        self.assertEqual((made[0]["records"], made[0]["waiting"], made[0]["sends"]), (3, 3, 0))
        rows = bench_reference.tick_rows(fixtures, (3,), 3, 1, bench_reference.REFERENCE, 30.0)
        out = self.base / "rust.json"
        profile = self.base / "rust-profile"
        profile.mkdir()
        env = bench_reference.environment(profile, ROOT / "src")
        env.update(TEMP=str(profile), TMP=str(profile))
        done = subprocess.run([str(exe), "bench", "tick", "--fixtures", str(fixtures), "--records", "3", "--samples", "3",
                               "--warmup", "1", "--budget", "30", "--json", str(out)], capture_output=True,
                              creationflags=NO_WINDOW, timeout=900, env=env)
        self.assertEqual(done.returncode, 0, done.stderr)
        rust = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual((rust["schema"], rust["side"]), (bench_reference.SCHEMA, "rust"))
        self.assertEqual(list(rust["rows"][0]), list(rows[0]), "the same keys in the same order")
        for key in ("measure", "records", "waiting", "backend_calls", "unit"):
            self.assertEqual(rust["rows"][0][key], rows[0][key], key)
        self.assertEqual(rust["rows"][0]["waiting"], 3)
        self.assertGreater(rust["rows"][0]["allocs"], 0)
        self.assertIsNone(rows[0]["allocs"])
        self.assertTrue(fixtures.joinpath("records-3", "fixture.json").is_file())
        control = bench_reference.tick_rows(fixtures, (3,), 1, 0, bench_reference.REFERENCE, 30.0, stale=True)[0]
        done = subprocess.run([str(exe), "bench", "tick", "--fixtures", str(fixtures), "--records", "3", "--samples", "1",
                               "--warmup", "0", "--json", str(out), "--stale-path-control"], capture_output=True,
                              creationflags=NO_WINDOW, timeout=900, env=env)
        self.assertEqual(done.returncode, 0, done.stderr)
        rust_control = json.loads(out.read_text(encoding="utf-8"))["rows"][0]
        self.assertEqual(rust_control["measure"], "tick-stale-path-control")
        for key in ("measure", "records", "waiting", "backend_calls"):
            self.assertEqual(rust_control[key], control[key])
        # Retry now creates a real usage request, while leaving the record waiting. Both
        # benchmarks must reject this world even if the final waiting count would match.
        setup = bench_reference.SCRIPT.partition('\nif mode == "make":')[0] + r'''
store = Store(folder / "state", clock=lambda: CLOCK)
try:
    row = store.all_records()[0]
    accepted, why = store.request_retry_now(row["interruption_id"], CLOCK)
    asked = store.ask_usage_check(row["interruption_id"], CLOCK)
    print(json.dumps({"accepted": accepted and asked, "why": why}))
finally:
    store.close()
'''
        request = self.base / "request"
        request.mkdir()
        self.assertTrue(bench_reference.run_reference(bench_reference.REFERENCE, request, "request",
                        fixtures / "records-3", script=setup)["accepted"])
        with self.assertRaisesRegex(SystemExit, "waiting fixture made a backend question or send"):
            bench_reference.tick_rows(fixtures, (3,), 1, 0, bench_reference.REFERENCE, 30.0)
        rejected = subprocess.run([str(exe), "bench", "tick", "--fixtures", str(fixtures), "--records", "3", "--samples", "1",
                                   "--warmup", "0"], capture_output=True, creationflags=NO_WINDOW, timeout=900, env=env)
        self.assertNotEqual(rejected.returncode, 0)
        self.assertIn(b"waiting fixture made a backend question or send", rejected.stderr)


class TickFixtureGuards(Scratch):
    THREAD = "0a1b2c3d-0000-7000-8000-000000000001"

    def fixture(self):
        folder = self.base / "fixture"
        sessions = folder / "codex-home" / "sessions"
        sessions.mkdir(parents=True)
        path = sessions / f"rollout-{self.THREAD}.jsonl"
        path.write_text(json.dumps({"type": "session_meta", "payload": {"id": self.THREAD}}) + "\n", encoding="utf-8")
        (folder / "fixture.json").write_text(json.dumps({"records": 1, "threads": [self.THREAD]}), encoding="utf-8")
        self.sql(folder, "CREATE TABLE threads(id TEXT, rollout_path TEXT)")
        self.sql(folder, "INSERT INTO threads VALUES (?,?)", (self.THREAD, str(path)))
        return folder, path

    @staticmethod
    def sql(folder, statement, params=()):
        db = sqlite3.connect(folder / "codex-home" / "state_5.sqlite")
        try:
            rows = db.execute(statement, params).fetchall()
            db.commit()
            return rows
        finally:
            db.close()

    def test_final_copy_rebases_and_stale_control_preserves_paths(self):
        fixture, path = self.fixture()
        corrected, stale = self.base / "corrected", self.base / "stale"
        shutil.copytree(fixture, corrected)
        shutil.copytree(fixture, stale)
        bench_reference.rebase_rollouts(corrected, 1)
        bench_reference.rebase_rollouts(stale, 1, stale=True)
        self.assertEqual(self.sql(corrected, "SELECT rollout_path FROM threads")[0][0],
                         str((corrected / "codex-home" / "sessions" / path.name).resolve()))
        for folder in (stale, fixture):
            self.assertEqual(self.sql(folder, "SELECT rollout_path FROM threads")[0][0], str(path))

    def test_wrong_requested_count_is_refused(self):
        fixture, _ = self.fixture()
        (fixture / "fixture.json").write_text(json.dumps({"records": 2, "threads": [self.THREAD]}), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "record count"):
            bench_reference.rebase_rollouts(fixture, 1)

    def test_wrong_thread_set_is_refused(self):
        fixture, path = self.fixture()
        other = "0a1b2c3d-0000-7000-8000-000000000002"
        self.sql(fixture, "UPDATE threads SET id=?", (other,))
        path.write_text(json.dumps({"type": "session_meta", "payload": {"id": other}}), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "thread set"):
            bench_reference.rebase_rollouts(fixture, 1)

    def test_rollout_escape_is_refused(self):
        fixture, path = self.fixture()
        outside = path.parent.parent / "outside.jsonl"
        shutil.copyfile(path, outside)
        self.sql(fixture, "UPDATE threads SET rollout_path=?", (str(path.parent / ".." / outside.name),))
        with self.assertRaisesRegex(ValueError, "escapes copied sessions"):
            bench_reference.rebase_rollouts(fixture, 1)

    def test_wrong_meta_is_refused(self):
        fixture, path = self.fixture()
        path.write_text(json.dumps({"type": "session_meta", "payload": {"id": "wrong"}}), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "session_meta mismatch"):
            bench_reference.rebase_rollouts(fixture, 1)


class TickChangingWorldTests(Scratch):
    def test_both_engines_keep_the_recorded_ordered_changing_world_observations(self):
        self.check_worlds(wal=False)

    def test_live_wal_keeps_the_same_changing_world_observations(self):
        self.check_worlds(wal=True)

    def check_worlds(self, wal):
        from rustdiff import refpython, tick_world
        exe = harness_binary()
        if exe is None:
            self.skipTest("no car-harness build")
        try:
            refpython.interpreter()
        except (SystemExit, OSError, RuntimeError) as why:
            self.skipTest(f"no bundled runtime: {why}")
        fixtures = self.base / "fixtures"
        bench_reference.make_fixtures(fixtures, (2,), bench_reference.REFERENCE)
        expected = json.loads(tick_world.CORPUS.read_text(encoding="utf-8"))
        actual = tick_world.measure_worlds(exe, fixtures, wal=wal)
        self.assertEqual(set(actual), set(tick_world.SCENARIOS))
        for action in actual:
            with self.subTest(action=action, engine="rust"):
                self.assertEqual(json.dumps(actual[action]["rust"], ensure_ascii=False),
                                 json.dumps(expected[action]["rust"], ensure_ascii=False))
            self.assertEqual(len(expected[action]["reference"]), 2, "both released set orders are frozen")
            for order, observed in actual[action]["reference"].items():
                with self.subTest(action=action, engine="reference", first=order):
                    self.assertEqual(json.dumps(observed, ensure_ascii=False),
                                     json.dumps(expected[action]["reference"][order], ensure_ascii=False))


class TickProbeAnchorTests(unittest.TestCase):
    def test_count_probe_keeps_resolve_body_and_restores_on_bad_anchor(self):
        from unittest.mock import patch
        from rustdiff import tick_time
        original_read = Path.read_bytes
        changed = {}

        def read(path):
            return changed[path] if path in changed else original_read(path)

        def write(path, value):
            changed[path] = value
            return len(value)

        with patch.object(Path, "read_bytes", read), patch.object(Path, "write_bytes", write):
            originals = tick_time.instrument()
            resolve = tick_time.CRATES / "car-codex/src/source/mod.rs"
            self.assertNotIn(b"tick_probe::cached", changed[resolve])
            tick_time.restore(originals)
            self.assertEqual(changed, originals)
            experimental = tick_time.instrument(experimental_cache=True)
            self.assertIn(b"tick_probe::cached", changed[resolve])
            tick_time.restore(experimental)
            self.assertEqual(changed, originals)
            broken = tick_time.CRATES / "car-codex/src/rollout/scan.rs"
            changed[broken] = original_read(broken).replace(b"fn readline", b"fn moved_readline")
            before = dict(changed)
            with self.assertRaisesRegex(RuntimeError, "function anchor"):
                tick_time.instrument()
            for path, contents in changed.items():
                self.assertEqual(contents, before[path] if path in before else original_read(path), str(path))


if __name__ == "__main__":
    unittest.main()
