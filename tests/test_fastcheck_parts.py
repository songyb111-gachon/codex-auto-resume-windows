"""rust.yml's `fast-check` jobs and long-days.yml are the whole fast check, each step once (v0.6.29-beta.3).

One job ran every step until its two hours were not enough. Split, a step nobody names would leave the verdict that stands in
for the 24-hour run without anyone seeing it: so the jobs' own command lines are read here and put together again."""
from __future__ import annotations

import contextlib
import io
import re
import sys
import tempfile
import tomllib
import unittest
import unittest.mock
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests"))
sys.path.insert(0, str(ROOT / "tests" / "rustdiff"))
sys.path.insert(0, str(ROOT / "tests" / "repeatcheck"))
import fastcheck  # noqa: E402
import repeatrust  # noqa: E402
import soak  # noqa: E402

RUST = ROOT / ".github" / "workflows" / "rust.yml"
LONG_DAYS = ROOT / ".github" / "workflows" / "long-days.yml"
# What the suites run themselves (tests/fastcheck.py's docstring), but for the advanced engine's events, which a plain
# `cargo test` leaves to these jobs as it leaves the simulated days (v0.6.29: 48 of the rust job's 60 minutes), and the
# surfaces of the tray and the windows, read optimized, with the leaks planted in them.
ELSEWHERE = ("actions",)
HERE = [("actions", "advanced", "repeat_engine"), ("actions", "standard", "repeat_tray"), ("actions", "standard", "repeatrust-tray"),
        ("actions", "standard", "repeat_dashboard"), ("actions", "standard", "repeat_setup"), ("actions", "standard", "repeatrust-windows"),
        ("actions", "advanced", "repeat_advanced"), ("actions", "advanced", "repeatrust-windows")]


def job() -> str:
    found = re.search(r"(?ms)^  fast-check:\n(.*?)(?=^  [a-z-]+:\n)", RUST.read_text(encoding="utf-8"))
    return found.group(1)


def asked(line: str) -> list:
    """The steps a job's options stand for, as (part, edition, name), read as fastcheck.py reads them."""
    words = line.split()
    said = {"--part": [], "--edition": [], "--step": []}
    for option, value in zip(words[::2], words[1::2]):
        said[option].append(value)
    every = fastcheck.steps(said["--part"] or (() if said["--step"] else fastcheck.PARTS), said["--edition"] or fastcheck.EDITIONS, Path("keep"), False, said["--step"])
    return [(step.part, step.edition, step.name) for step in every]


class FastCheckPartsTests(unittest.TestCase):
    def setUp(self):
        self.job = job()
        self.runs = dict(re.findall(r"(?m)^          - \{part: ([a-z-]+), runs: (.+)\}\s*$", self.job))
        # The advanced edition's days are a workflow of their own (tests/test_long_days.py).
        self.runs["long-days"] = re.search(r"(?m)^        run: python -X utf8 tests/fastcheck\.py (.+) --keep ",
                                           LONG_DAYS.read_text(encoding="utf-8")).group(1)

    def test_engine_builds_preserve_the_frames_for_bounded_allocations(self):
        for edition, package in (("standard", "car-harness"), ("advanced", "car-adv")):
            with self.subTest(edition):
                step = fastcheck.cargo("actions", edition, "repeat_engine")
                line = ["cargo", "test", "--locked", "-p", package, "--test", "repeat_engine",
                        "--config", "profile.test.package.car-engine.opt-level=0",
                        "--config", "profile.test.package.car-codex.opt-level=0"]
                if edition == "advanced":
                    line += ["--config", "profile.test.package.car-adv.opt-level=0"]
                self.assertEqual(step.build, line + ["--no-run"])
                self.assertEqual(step.command, line + ["--", "--nocapture"])

    def test_the_jobs_together_run_every_step_once(self):
        whole = fastcheck.steps([part for part in fastcheck.PARTS if part not in ELSEWHERE], fastcheck.EDITIONS, Path("keep"), False)
        together = [step for line in self.runs.values() for step in asked(line)]
        self.assertEqual(sorted(together), sorted([(step.part, step.edition, step.name) for step in whole] + HERE))
        self.assertEqual({part for part, _edition, _name in together} | set(ELSEWHERE), set(fastcheck.PARTS))

    def test_no_job_runs_two_of_the_long_steps(self):
        """Each took 19 to 74 minutes in run 52759810459, so two in one job are the hour and more this list was cut for."""
        long = ("repeat_days", "soak --short", "repeat_engine")
        for name, line in self.runs.items():
            with self.subTest(name):
                self.assertEqual(len([step for _part, _edition, step in asked(line) if step in long]), 1)

    def test_a_plain_cargo_test_leaves_out_only_what_these_jobs_run(self):
        together = {(edition, name) for line in self.runs.values() for _part, edition, name in asked(line)}
        for edition, where in fastcheck.WORKSPACE.items():
            left, owners = [], {}
            for manifest in sorted((where / "crates").glob("*/Cargo.toml")):
                for test in tomllib.loads(manifest.read_text(encoding="utf-8")).get("test", ()):
                    if test.get("test") is False:
                        left.append(test["name"])
                        owners.setdefault(manifest.parent.name, []).append(test["name"])
                        self.assertIn((edition, test["name"]), together, manifest)
            self.assertEqual(sorted(left), ["repeat_advanced", "repeat_days", "repeat_engine"] if edition == "advanced"
                             else ["repeat_dashboard", "repeat_days", "repeat_setup", "repeat_tray"])
            # `cargo clippy --all-targets` leaves them out as well, so the lint names each.
            for crate, names in owners.items():
                line = "            cargo clippy --locked -p %s %s -- -D warnings\n" % (crate, " ".join("--test " + name for name in sorted(names)))
                self.assertIn(line, RUST.read_text(encoding="utf-8"))

    def test_the_lint_builds_every_test_without_the_korean_documents_too(self):
        """v0.6.29's first release run stopped on main: a test took CHANGELOG.ko.md in at build time, and main has none."""
        text = RUST.read_text(encoding="utf-8")
        lint = text.index("      - name: cargo clippy\n")
        view = text.index("            git rm -q -- ':(top)*.ko.md'\n            cargo clippy --locked --all-targets -- -D warnings\n"
                          "            git checkout -q HEAD -- ':(top)*.ko.md'\n")
        self.assertLess(lint, view)
        self.assertLess(view, text.index("      - name: cargo test\n"))

    def test_every_job_of_the_list_has_its_own_line_and_its_own_report(self):
        listed = re.search(r"(?m)^        part: \[([a-z, -]+)\]\s*$", self.job).group(1).split(", ")
        self.assertEqual(listed, [name for name in self.runs if name != "long-days"])
        self.assertIn("fail-fast: false", self.job)
        self.assertEqual(re.findall(r"(?m)^        run: python .*$", self.job),
                         ['        run: python -X utf8 tests/fastcheck.py ${{ matrix.runs }} --keep "$env:RUNNER_TEMP\\fastcheck"'])
        self.assertIn("name: rust-fastcheck-${{ matrix.part }}\n", self.job)

    def test_the_release_waits_for_it(self):
        gate = RUST.read_text(encoding="utf-8").split("\n  release-gate:\n", 1)[1]
        self.assertRegex(gate, r"(?m)^    needs: \[[a-z, -]*\bfast-check\b[a-z, -]*\]\s*$")


class PlantTests(unittest.TestCase):
    """A leak that is planted has a place in today's sources: code that moved is found here, not after an hour of a job."""

    def test_each_plant_has_its_one_place(self):
        found = {name: (ROOT / file).read_text(encoding="utf-8").count(there)
                 for name, (_where, _test, _told, file, there, _then, _said) in repeatrust.PLANTS.items()}
        self.assertEqual(found, dict.fromkeys(repeatrust.PLANTS, 1))


@unittest.skipUnless(sys.platform == "win32", "the fast check is Windows'")
class ReportOfThisRunTests(unittest.TestCase):
    """A run is judged by what it wrote itself, and by how it ended."""

    REPORT = ("import json, pathlib, sys; folder, name = sys.argv[1], sys.argv[sys.argv.index('--report-name') + 1]; "
              "pathlib.Path(folder, name + '.json').write_text(json.dumps({'verdict': {'passed': %s, 'no_crash': %s, "
              "'answers': {'failed': [], 'duplicate_sends': []}, 'memory': {'why': 'flat'}}})); sys.exit(%d)")

    def run_main(self, script: str, keep: Path, fault=None) -> tuple:
        def steps(_parts, _editions, folder, _prove, _named=()):
            return [fastcheck.Step("real", "standard", "soak --short", [sys.executable, "-c", script, folder, "--report-name", "real-standard"],
                                   ROOT, fails=fault)]
        with unittest.mock.patch.object(fastcheck, "steps", steps), contextlib.redirect_stdout(io.StringIO()) as said:
            code = fastcheck.main(["--part", "real", "--edition", "standard", "--keep", str(keep)])
        return code, said.getvalue()

    def setUp(self):
        self._scratch = tempfile.TemporaryDirectory(prefix="car-fastcheck-test-")
        self.addCleanup(self._scratch.cleanup)
        self.keep = Path(self._scratch.name) / "keep"

    def test_a_run_that_never_began_is_not_passed_by_the_report_before_it(self):
        self.assertEqual(self.run_main(self.REPORT % ("True", "True", 0), self.keep)[0], 0)
        first = (self.keep / "real-standard.json").read_bytes()
        code, said = self.run_main("import sys; sys.exit(2)", self.keep)
        self.assertEqual(code, 1, said)
        self.assertIn("no report", said)
        self.assertEqual((self.keep / "real-standard.json").read_bytes(), first, "the earlier run's report is still its own")

    def test_a_run_that_fell_after_its_report_is_not_passed_by_it(self):
        code, said = self.run_main(self.REPORT % ("True", "True", 3), self.keep)
        self.assertEqual(code, 1, said)
        self.assertIn("ended with 3", said)

    def test_a_planted_fault_is_found_only_by_a_run_that_failed_for_it(self):
        for ended, wanted in ((1, 0), (0, 1), (2, 1)):
            with self.subTest(ended):
                code, said = self.run_main(self.REPORT % ("False", "False", ended), self.keep / str(ended), "crash")
                self.assertEqual(code, wanted, said)


class PopupOrderTests(unittest.TestCase):
    def test_the_host_has_the_unread_snapshot_before_the_icon_is_pressed(self):
        folder = ROOT / "src/rust/crates/car-tray/tests/repeat"
        popup = (folder / "actions.rs").read_text(encoding="utf-8").split("fn popup(", 1)[1].split("\n}", 1)[0]
        order = ['put(&mut unread, "read", false)', "w.snapshot(i, &unread)", "w.wait_for_unread()",
                 "w.icon(DOUBLE)", "w.shown(POPUP, 1)", 'w.did("opened before the first read")', "w.snapshot(i, &now)"]
        for line in order:
            self.assertIn(line, popup)
            popup = popup.split(line, 1)[1]
        world = (folder / "world.rs").read_text(encoding="utf-8")
        self.assertLess(world.index("self.host.snapshot("), world.index("self.unread.try_send("))


class SecondReadingTests(unittest.TestCase):
    def measure(self, name, first, second, told=None, code=1):
        with tempfile.TemporaryDirectory() as folder:
            keep = Path(folder)
            step = fastcheck.Step("actions", "standard", name, [sys.executable, "-c", """
import os, pathlib, sys
calls = pathlib.Path("calls")
again = calls.exists()
with calls.open("a") as out:
    print(os.getenv("CAR_REPEAT_ONLY"), os.getenv("CAR_REPEAT_SEED"), file=out)
print(sys.argv[2 if again else 1].replace("{action}", os.getenv("CAR_REPEAT_ONLY", "")))
sys.exit((1 if "WRONG" in sys.argv[2] else 0) if again else int(sys.argv[3]))
""", first, second, code], keep, {"CAR_REPEAT_SEED": "7", **(told or {})})
            fastcheck.run(step, keep)
            self.assertIn(first, next(keep.glob("*.log")).read_text(encoding="utf-8"))
            return step, (keep / "calls").read_text(encoding="utf-8").splitlines()

    def test_only_the_named_actions_are_measured_twice_and_both_are_reported(self):
        first = ('    WRONG look: bytes grew by 16416 over 12 repetitions and then by 38584 and 7 (room 2048)\n'
                 '    WRONG popup: never did: opened before the first read\ntray: failed ["popup Ok(1)", "look Ok(1)"]')
        step, calls = self.measure("repeat_tray", first, "{action}    N=6    60.0 s  blocks 4535+5+4+0+1\ntray: failed []")
        self.assertTrue(step.passed, step.said)
        self.assertCountEqual(calls[1:], ["look 8", "popup 8"])
        for report in (step.said, fastcheck.table([step], ["actions"], ["standard"])):
            self.assertIn("look measured twice", report)
            self.assertIn("popup measured twice", report)
            self.assertIn("38584", report)
            self.assertIn("opened before the first read", report)

    def test_an_empty_second_run_does_not_clear_the_first(self):
        first = ('    WRONG mixed: native grew by 4064628 over 2 repetitions and then by 6851702 and -1436452 (room 2097152)\n'
                 'repeat_advanced: failed ["mixed Ok(1)"]')
        step, calls = self.measure("repeat_advanced", first, "repeat_advanced: failed []")
        self.assertFalse(step.passed)
        self.assertEqual(calls[1:], ["mixed 8"])
        self.assertIn("no reading", step.said)

    def test_two_real_plant_readings_still_fail(self):
        for plant, title, reading in (
            ("tray-block", "tray", "blocks grew by 146 over 4 repetitions and then by 20 and 20 (room 4)"),
            ("dash-block", "repeat_dashboard", "blocks grew by 3720 over 4 repetitions and then by 3706 and 3712 (room 24)"),
        ):
            with self.subTest(plant):
                _, name, told, *_ = repeatrust.PLANTS[plant]
                action = told["CAR_REPEAT_ONLY"]
                log = f'    KEPT {reading}\n    WRONG {action}: {reading}\n{title}: failed ["{action} Ok(1)"]'
                step, calls = self.measure(name, log, log, told)
                self.assertFalse(step.passed)
                self.assertEqual(calls, [action + " 7", action + " 8"])
                self.assertEqual(step.said.count(reading), 2)

    def test_a_crash_timeout_missing_verdict_or_missed_plant_stays_red(self):
        wrong = "    WRONG mixed: native grew by 4064628\n"
        failed = 'repeat_advanced: failed ["mixed Ok(1)"]'
        for name, log, code in (
            ("repeat_advanced", wrong + failed, 101),
            ("repeat_advanced", wrong + failed.replace("]", ', "pages Ok(101)"]'), 1),
            ("repeat_advanced", wrong + failed.replace("]", ', "pages Err(TimedOut)"]'), 1),
            ("repeat_advanced", wrong, 1),
            ("repeat_advanced", failed, 1),
            ("repeatrust-windows", "NOT CAUGHT\n" + wrong + failed, 1),
        ):
            with self.subTest(log=log, code=code):
                step, calls = self.measure(name, log, "", code=code)
                self.assertFalse(step.passed)
                self.assertEqual(len(calls), 1)


class RealHostTests(unittest.TestCase):
    """`real` runs the watcher host the archives carry, car-tray's, and what only that host keeps is found."""

    def test_both_editions_start_car_trays_host_built_for_the_soak(self):
        for edition in fastcheck.EDITIONS:
            (step,) = fastcheck.steps(["real"], [edition], Path("keep"), False)
            host = Path(step.command[step.command.index("--host-exe") + 1])
            self.assertEqual(host, fastcheck.WORKSPACE["standard"] / "target" / "soakprobe" / "release" / "CodexAutoResume.exe")
            self.assertEqual(step.host, ["cargo", "build", "--release", "--locked", "-p", "car-tray", "--features", "soak",
                                         "--target-dir", str(host.parents[1])])

    def test_a_host_that_would_show_its_icon_is_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            exe = Path(folder) / "CodexAutoResume.exe"
            for data in (None, b"MZ the shipped host"):
                if data is not None:
                    exe.write_bytes(data)
                with self.assertRaisesRegex(SystemExit, "built with --features soak"):
                    soak.soak_host(exe)
            exe.write_bytes(b"MZ CAR_SOAK_KEEP_ICONS")
            self.assertEqual(soak.soak_host(exe), exe)

    def test_what_the_host_alone_keeps_is_found_from_outside_it(self):
        """The core's numbers stand still while the process's heaps grow: only the host can hold it."""
        def judged(kept: int, committed: int = 20 << 20, drawn: int = 100, gdi=lambda n: 10):
            lines = [{"t": 30.0 * n, "rust_live": 1 << 20, "sqlite_used": 1 << 20, "heaps": [[(3 << 20) + kept * n, committed, 0]]}
                     for n in range(40)]
            samples = [{"t": 10.0 * n, "gdi": gdi(n), "user": 5, "handles": 300, "threads": 9} for n in range(118)]
            host = [{"t": 30.0 * n, "frames": drawn * n} for n in range(1, 40)]
            return soak.short_memory({"events": [], "samples": samples, "tray_light": True}, lines, host)
        self.assertTrue(judged(0)["flat"], judged(0))
        found = judged(32 << 10)                    # 32 KB every half minute: under the 2 MiB `committed` lets by
        self.assertFalse(found["flat"])
        self.assertIn("beside_core rose from", found["why"])
        self.assertNotIn("managed", found["numbers"])
        # One reading in the middle of a frame counts its bitmaps too (13 and 15 beside 111 of 10, a real run); icons kept
        # stand in every one.
        self.assertTrue(judged(0, gdi=lambda n: 15 if n == 110 else 10)["flat"])
        self.assertIn("gdi rose from", judged(0, gdi=lambda n: 10 + n)["why"])
        self.assertIn("gdi rose from", judged(0, gdi=lambda n: min(10000, 10 + 800 * n))["why"], "at Windows' limit since the warm-up")
        # A light at rest makes no icon: that run measured nothing of the host's day.
        self.assertIn("the light did not move", judged(0, drawn=0)["why"])


if __name__ == "__main__":
    unittest.main()
