"""A pass of scripts/build/make_motion.py (scripts/build/motion_pass.py): which plans it draws, and how many at once.

Nothing here draws: the renderer, the window, its fidelity check and what each picture is made from
(make_motion.render_input, which hashes the working tree) are stood in for, and the committed pictures are only read.
`StaleTests` hold the pass's "current" to the record tests/test_motion_fidelity.py MadeTests hold a made picture to -
by running MadeTests on the same manifests. `ScheduleTests` hold the manifest to the same bytes however many plans
ran at once, and to no write at all when one failed.
"""
from __future__ import annotations

import contextlib
import copy
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import threading
import time
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
for _path in (str(ROOT / "src"), str(ROOT / "scripts" / "build"), str(ROOT / "tests")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import make_motion  # noqa: E402
import motion_pass  # noqa: E402


def made_from(plan: dict) -> str:
    """What a plan is made from, stood in for: make_motion.render_input reads the whole working tree."""
    return "made from %s" % plan["name"]


def current_manifest() -> dict:
    """A manifest by which every committed motion picture is current: its bytes, its size and its inputs recorded."""
    manifest = {"inputs": {}, "images": {}, "fidelity": {"en/overview": {"passed": True}, "window": "w"}}
    for name in make_motion.ALL_PLANS:
        plan = make_motion.load(name)
        output = ROOT / plan["output"]
        if not output.is_file():
            continue
        manifest["inputs"][make_motion.input_key(plan)] = made_from(plan)
        manifest["images"][make_motion.image_key(plan)] = {
            "sha256": make_motion.picture_digest(output), "bytes": output.stat().st_size, "size": "1x1",
            "frames": 1, "ms": 1, "scenes": {}}
    return manifest


class Inputs(unittest.TestCase):
    def setUp(self):
        patcher = mock.patch.object(make_motion, "render_input", side_effect=made_from)
        patcher.start()
        self.addCleanup(patcher.stop)
        self.manifest = current_manifest()
        self.present = [name for name in make_motion.ALL_PLANS
                        if (ROOT / make_motion.load(name)["output"]).is_file()]

    def chosen(self, argv, manifest=None):
        with contextlib.redirect_stdout(io.StringIO()) as said:
            entries, kept = motion_pass.chosen(motion_pass.parse(argv), self.manifest if manifest is None else manifest)
        return [plan["name"] for _source, plan in entries], dict(kept), said.getvalue()


class StaleTests(Inputs):
    def test_every_current_picture_is_kept_with_its_reason(self):
        drawn, kept, _said = self.chosen([])
        self.assertEqual(drawn, [name for name in make_motion.ALL_PLANS if name not in self.present])
        self.assertEqual(sorted(kept), sorted(self.present))
        self.assertTrue(all("current" in why for why in kept.values()))

    def test_a_moved_input_draws_that_plan_alone_and_says_why(self):
        manifest = copy.deepcopy(self.manifest)
        manifest["inputs"]["<motion:readme-ko>"] = "moved"
        drawn, kept, said = self.chosen([], manifest)
        self.assertEqual(drawn, ["readme-ko"])
        self.assertNotIn("readme-ko", kept)
        self.assertIn("readme-ko", said)
        self.assertIn("what it is made from moved", said)

    def test_a_moved_picture_an_oversized_record_and_an_unheld_window_are_stale(self):
        cases = {"sha": ("card-en", ["card-en"]), "bytes": ("logo-dark", ["logo-dark"]),
                 "missing": ("popup-ko", ["popup-ko"]), "fidelity": (None, ["readme-en", "readme-ko"])}
        for case, (name, expected) in cases.items():
            manifest = copy.deepcopy(self.manifest)
            if case == "fidelity":
                manifest["fidelity"]["en/overview"]["passed"] = False
            else:
                key = make_motion.image_key(make_motion.load(name))
                if case == "sha":
                    manifest["images"][key]["sha256"] = "0" * 64
                elif case == "bytes":
                    manifest["images"][key]["bytes"] = make_motion.load(name)["budget"]["cap"] + 1
                else:
                    del manifest["images"][key]
            with self.subTest(case):
                self.assertEqual(self.chosen([], manifest)[0], expected)

    def test_all_and_named_plans_are_drawn_whatever_the_manifest_says(self):
        self.assertEqual(self.chosen(["--all"])[0], list(make_motion.ALL_PLANS))
        self.assertEqual(self.chosen(["logo-dark", "card-en", "logo-dark"])[0], ["logo-dark", "card-en"])
        self.assertEqual(self.chosen(["--fidelity"])[0], list(make_motion.PLAN_NAMES))
        self.assertEqual(self.chosen(["--all"])[1], {})

    def test_the_pass_calls_current_exactly_what_the_suite_calls_made(self):
        """MadeTests (tests/test_motion_fidelity.py) run on each manifest: it fails exactly where the pass would draw."""
        import test_motion_fidelity
        mutations = {"as made": lambda manifest: None,
                     "input": lambda manifest: manifest["inputs"].update({"<motion:card-ko>": "moved"}),
                     "bytes of the picture": lambda manifest: manifest["images"]["assets/logo-motion.png"].update(
                         {"sha256": "1" * 64}),
                     "over the cap": lambda manifest: manifest["images"]["docs/images/readme-motion.png"].update(
                         {"bytes": 10 ** 9}),
                     "window not held": lambda manifest: manifest["fidelity"]["en/overview"].update({"passed": False})}
        for label, mutate in mutations.items():
            manifest = copy.deepcopy(self.manifest)
            mutate(manifest)
            result = unittest.TestResult()
            with mock.patch.object(make_motion, "read_manifest", return_value=manifest):
                test_motion_fidelity.MadeTests(
                    "test_a_made_picture_is_the_bytes_its_manifest_records_from_the_inputs_it_records").run(result)
            drawn = self.chosen([], manifest)[0]
            with self.subTest(label):
                self.assertEqual(result.errors, [])
                self.assertEqual(bool(result.failures), bool(drawn), (label, drawn))
                self.assertEqual(drawn == [], result.wasSuccessful())

    def test_the_pass_reads_what_a_picture_is_made_from_from_the_manifest_writer(self):
        plan = make_motion.load("card-en")
        with mock.patch.object(make_motion, "render_input", return_value="elsewhere"):
            self.assertEqual(motion_pass.stale(plan, self.manifest), "what it is made from moved")
        self.assertIsNone(motion_pass.stale(plan, self.manifest))


class CommandLineTests(Inputs):
    def test_help_prints_the_usage_and_draws_nothing(self):
        with mock.patch.object(motion_pass, "chosen") as chosen, \
                contextlib.redirect_stdout(io.StringIO()) as said:
            self.assertEqual(make_motion.main(["--help"]), 0)
        chosen.assert_not_called()
        self.assertIn("--jobs", said.getvalue())

    def test_a_flag_it_does_not_know_stops_the_pass_before_anything_is_read(self):
        for argv in (["--x"], ["--x", "readme-en"], ["--jobs"], ["--jobs", "0"], ["--jobs", "9"], ["--jobs=two"]):
            with self.subTest(argv), mock.patch.object(motion_pass, "chosen") as chosen, \
                    self.assertRaises(SystemExit):
                make_motion.main(argv)
            chosen.assert_not_called()
        self.assertEqual(motion_pass.parse(["--jobs=3", "card-en"]).jobs, 3)
        self.assertEqual(motion_pass.parse([]).jobs, motion_pass.JOBS_DEFAULT)
        self.assertEqual(motion_pass.JOBS_DEFAULT, 4)
        self.assertEqual(motion_pass.parse(["--jobs", "1"]).jobs, 1)

    def test_a_dry_run_lists_only_what_would_be_drawn(self):
        manifest = copy.deepcopy(self.manifest)
        manifest["inputs"]["<motion:logo-light>"] = "moved"
        with mock.patch.object(make_motion, "read_manifest", return_value=manifest), \
                contextlib.redirect_stdout(io.StringIO()) as said:
            self.assertEqual(make_motion.main(["--dry-run"]), 0)
        text = said.getvalue()
        self.assertIn("logo-light -> assets/logo-motion.png", text)
        self.assertNotIn("readme-en -> ", text)
        self.assertIn("kept     readme-en", text)

    def test_nothing_stale_draws_nothing_and_compiles_nothing(self):
        with mock.patch.object(make_motion, "read_manifest", return_value=self.manifest), \
                mock.patch.object(motion_pass, "draw_plans") as drawing, \
                contextlib.redirect_stdout(io.StringIO()) as said:
            self.assertEqual(make_motion.main([]), 0)
        drawing.assert_not_called()
        self.assertIn("nothing to draw", said.getvalue())


class ScheduleTests(Inputs):
    """The whole pass with the window, its check and the drawing stood in for."""

    def drawn(self, plan):
        return {"size": "2x2", "bytes": len(plan["name"]), "frames": 3, "ms": 40, "scenes": {"a": 1, "b": 2},
                "over_target": False}

    def run_pass(self, argv, fail=None, delays=None):
        """(manifest bytes after, what drawing was called with) for `argv`, the manifest starting as the real one."""
        calls = []
        lock = threading.Lock()

        def here(plan, _exe, _work):
            with lock:
                calls.append(("here", plan["name"]))
            if plan["name"] == fail:
                raise RuntimeError("it failed")
            return self.drawn(plan)

        class FakeWorkers:
            def __init__(this, exe, work):
                this.stopped = False

            def draw(this, _source, plan):
                time.sleep((delays or {}).get(plan["name"], 0))
                with lock:
                    calls.append(("there", plan["name"]))
                if plan["name"] == fail:
                    raise RuntimeError("it failed")
                return json.loads(json.dumps(self.drawn(plan)))

            def stop(this):
                this.stopped = True

            def close(this):
                pass

        import make_screenshots as shots
        import motion_fidelity
        import motion_window
        with tempfile.TemporaryDirectory() as name:
            manifest_path = Path(name) / "motion.json"
            manifest_path.write_bytes((ROOT / "assets" / "motion.json").read_bytes())
            before = manifest_path.read_bytes()
            with mock.patch.object(make_motion, "MANIFEST", manifest_path), \
                    mock.patch.object(motion_pass, "stills_problem", return_value=None), \
                    mock.patch.object(motion_window, "compile_window", return_value=Path(name) / "w.exe"), \
                    mock.patch.object(motion_window, "answers", return_value=[]), \
                    mock.patch.object(motion_fidelity, "check", return_value={
                        "en/overview": {"passed": True, "exact": 1.0, "worst": 0, "outside": 0, "light": 0}}), \
                    mock.patch.object(shots, "window_digest", return_value="window"), \
                    mock.patch.object(motion_pass, "prepare_surfaces"), \
                    mock.patch.object(motion_pass, "Workers", FakeWorkers), \
                    mock.patch.object(make_motion, "draw_one", side_effect=here), \
                    contextlib.redirect_stdout(io.StringIO()):
                try:
                    make_motion.main(argv)
                    failed = None
                except (SystemExit, Exception) as error:          # one job: the plan's own error
                    failed = error
            after = manifest_path.read_bytes()
        return after, calls, failed, before

    def test_the_manifest_is_the_same_bytes_for_one_job_and_three(self):
        one, calls_one, failed_one, _before = self.run_pass(["--all", "--jobs", "1"])
        # The last plan in the manifest's order finishes first, the first last.
        delays = {name: 0.02 * (len(make_motion.ALL_PLANS) - at) for at, name in enumerate(make_motion.ALL_PLANS)}
        three, calls_three, failed_three, _before = self.run_pass(["--all", "--jobs", "3"], delays=delays)
        self.assertIsNone(failed_one)
        self.assertIsNone(failed_three)
        self.assertEqual([call for call in calls_one], [("here", name) for name in make_motion.ALL_PLANS])
        self.assertEqual(sorted(name for _where, name in calls_three), sorted(make_motion.ALL_PLANS))
        self.assertTrue(all(where == "there" for where, _name in calls_three))
        self.assertNotEqual([name for _where, name in calls_three], list(make_motion.ALL_PLANS))
        self.assertEqual(one, three)
        recorded = json.loads(one)
        for name in make_motion.ALL_PLANS:
            plan = make_motion.load(name)
            self.assertEqual(recorded["inputs"][make_motion.input_key(plan)], made_from(plan))
            self.assertEqual(recorded["images"][make_motion.image_key(plan)]["bytes"], len(name))

    def test_a_plan_that_fails_fails_the_pass_and_writes_no_manifest(self):
        for argv in (["--all", "--jobs", "1"], ["--all", "--jobs", "3"]):
            with self.subTest(argv):
                after, calls, failed, before = self.run_pass(argv, fail="card-ko")
                self.assertIsNotNone(failed)
                self.assertEqual(after, before)
                if argv[-1] != "1":
                    # The others ran on: each is a picture of its own.
                    self.assertEqual(sorted(name for _where, name in calls), sorted(make_motion.ALL_PLANS))

    def test_one_job_draws_in_this_process_and_more_start_their_own(self):
        seen = []

        def there(source, plan):
            seen.append(threading.current_thread() is threading.main_thread())
            return plan["name"]

        entries = [(name, {"name": name}) for name in ("a", "b", "c")]
        self.assertEqual(motion_pass.draw_plans(entries, 1, lambda source, plan: plan["name"], None),
                         {"a": "a", "b": "b", "c": "c"})
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(motion_pass.draw_plans(entries, 2, None, there), {"a": "a", "b": "b", "c": "c"})
        self.assertEqual(seen, [False, False, False])

    def test_plans_at_once_all_run_and_one_that_failed_fails_the_pass(self):
        ran = []

        def there(_source, plan):
            ran.append(plan["name"])
            if plan["name"] == "b":
                raise RuntimeError("it failed")
            return plan["name"]

        entries = [(name, {"name": name}) for name in ("a", "b", "c")]
        with self.assertRaises(SystemExit) as stopped, contextlib.redirect_stdout(io.StringIO()) as said:
            motion_pass.draw_plans(entries, 2, None, there)
        self.assertIn("b", str(stopped.exception))
        self.assertIn("failed   b", said.getvalue())
        self.assertEqual(sorted(ran), ["a", "b", "c"])

    def test_a_stopped_pass_ends_what_it_started(self):
        stopped = []
        entries = [(name, {"name": name}) for name in ("a", "b")]
        with self.assertRaises(KeyboardInterrupt), contextlib.redirect_stdout(io.StringIO()):
            motion_pass.draw_plans(entries, 2, None, lambda source, plan: (_ for _ in ()).throw(KeyboardInterrupt),
                                   lambda: stopped.append(True))
        self.assertEqual(stopped, [True])


class OnePlanTests(unittest.TestCase):
    def logo(self, folder):
        output = Path(folder) / "logo.png"
        output.write_bytes(b"before")
        return {"kind": "logo", "name": "logo-x", "output": str(output), "size": 2}, output

    def test_a_picture_is_put_in_place_whole_once_it_is_drawn(self):
        import motion_apng
        import motion_logo

        def make(plan):
            Path(plan["output"]).write_bytes(b"after")
            return motion_apng.Report(5, 2, 80, {"a": 5}, False)

        with tempfile.TemporaryDirectory() as folder:
            plan, output = self.logo(folder)
            with mock.patch.object(motion_logo, "make", side_effect=make):
                said = make_motion.draw_one(plan, None, Path(folder))
            self.assertEqual(output.read_bytes(), b"after")
            self.assertEqual(sorted(path.name for path in Path(folder).iterdir()), ["logo.png"])
        self.assertEqual(said, {"size": "2x2", "bytes": 5, "frames": 2, "ms": 80, "scenes": {"a": 5},
                                "over_target": False})

    def test_a_picture_that_fails_half_way_leaves_the_one_that_was_there(self):
        import motion_logo

        def make(plan):
            Path(plan["output"]).write_bytes(b"half")
            raise RuntimeError("stopped half way")

        with tempfile.TemporaryDirectory() as folder:
            plan, output = self.logo(folder)
            with mock.patch.object(motion_logo, "make", side_effect=make), self.assertRaises(RuntimeError):
                make_motion.draw_one(plan, None, Path(folder))
            self.assertEqual(output.read_bytes(), b"before")
            self.assertEqual(sorted(path.name for path in Path(folder).iterdir()), ["logo.png"])

    def test_a_worker_draws_its_plan_and_says_so_last(self):
        said = {"size": "2x2", "bytes": 5, "frames": 2, "ms": 80, "scenes": {}, "over_target": False}
        with mock.patch.object(make_motion, "draw_one", return_value=said) as draw, \
                contextlib.redirect_stdout(io.StringIO()) as out:
            self.assertEqual(make_motion.main([motion_pass.WORKER, "logo-dark", "--exe", "-", "--work", "w"]), 0)
        self.assertEqual(draw.call_args[0][0]["name"], "logo-dark")
        self.assertIsNone(draw.call_args[0][1])
        last = out.getvalue().splitlines()[-1]
        self.assertEqual(json.loads(last[len(motion_pass.RESULT):]), said)
        command = motion_pass.worker_command("card-en", None, "w")
        self.assertEqual(command[0], sys.executable)
        self.assertEqual(Path(command[3]), ROOT / "scripts" / "build" / "make_motion.py")
        self.assertEqual(command[4:], [motion_pass.WORKER, "card-en", "--exe", "-", "--work", "w"])

    def test_a_worker_process_hands_over_its_last_line_and_a_failure_raises(self):
        workers = motion_pass.Workers(None, "w")
        try:
            for code, expected in ((0, {"bytes": 1}), (3, None)):
                script = "print('a line'); print(%r); raise SystemExit(%d)" % (
                    motion_pass.RESULT + json.dumps({"bytes": 1}), code)
                with self.subTest(code), mock.patch.object(motion_pass, "worker_command",
                                                           return_value=[sys.executable, "-c", script]), \
                        contextlib.redirect_stdout(io.StringIO()) as out:
                    if expected is None:
                        with self.assertRaises(RuntimeError):
                            workers.draw("x", {"name": "x"})
                    else:
                        self.assertEqual(workers.draw("x", {"name": "x"}), expected)
                        self.assertIn("a line", out.getvalue())
        finally:
            workers.close()


class InstallStaleTests(unittest.TestCase):
    """scripts/build/make_install_motion.py keeps a current picture by the record tests/test_install_motion.py MadeTests hold
    it to, and stops on a flag it does not know."""

    def setUp(self):
        import make_install_motion as install
        self.install = install
        patcher = mock.patch.object(install, "render_input", side_effect=made_from)
        patcher.start()
        self.addCleanup(patcher.stop)
        self.manifest = {"inputs": {}, "images": {}, "fidelity": {"en": {"passed": True}}}
        for name in install.PLAN_NAMES:
            plan = install.load(name)
            output = ROOT / plan["output"]
            self.manifest["inputs"]["<install-motion:%s>" % name] = made_from(plan)
            self.manifest["images"][plan["output"]] = {"sha256": make_motion.picture_digest(output),
                                                       "bytes": output.stat().st_size}

    def kept(self, manifest):
        plans = [self.install.load(name) for name in self.install.PLAN_NAMES]
        with contextlib.redirect_stdout(io.StringIO()):
            return [plan["name"] for plan in self.install.only_stale(plans, manifest)]

    def test_the_install_pictures_are_drawn_exactly_where_the_suite_calls_them_not_made(self):
        import test_install_motion
        mutations = {"as made": lambda manifest: None,
                     "input": lambda manifest: manifest["inputs"].update({"<install-motion:install-ko>": "moved"}),
                     "bytes of the picture": lambda manifest: manifest["images"]["docs/images/install-motion.png"]
                     .update({"sha256": "2" * 64}),
                     "over the cap": lambda manifest: manifest["images"]["docs/images/install-motion.png"].update(
                         {"bytes": 10 ** 9}),
                     "window not held": lambda manifest: manifest["fidelity"]["en"].update({"passed": False})}
        expected = {"as made": [], "input": ["install-ko"], "bytes of the picture": ["install-en"],
                    "over the cap": ["install-en"], "window not held": ["install-en", "install-ko"]}
        for label, mutate in mutations.items():
            manifest = copy.deepcopy(self.manifest)
            mutate(manifest)
            result = unittest.TestResult()
            with mock.patch.object(self.install, "read_manifest", return_value=manifest):
                test_install_motion.MadeTests(
                    "test_a_made_picture_is_the_bytes_its_manifest_records_from_the_inputs_it_records").run(result)
            with self.subTest(label):
                self.assertEqual(result.errors, [])
                self.assertEqual(self.kept(manifest), expected[label])
                self.assertEqual(result.wasSuccessful(), expected[label] == [])

    def test_with_both_current_nothing_is_compiled_and_a_stale_one_is_drawn(self):
        class Compiled(Exception):
            pass

        moved = copy.deepcopy(self.manifest)
        moved["inputs"]["<install-motion:install-en>"] = "moved"
        for manifest, compiles in ((self.manifest, False), (moved, True)):
            with self.subTest(compiles=compiles), \
                    mock.patch.object(self.install, "read_manifest", return_value=manifest), \
                    mock.patch.object(self.install, "compile_shim", side_effect=Compiled) as compiled, \
                    contextlib.redirect_stdout(io.StringIO()) as said:
                if compiles:
                    with self.assertRaises(Compiled):
                        self.install.main([])
                    self.assertIn("stale    install-en", said.getvalue())
                    self.assertIn("kept     install-ko", said.getvalue())
                else:
                    self.assertEqual(self.install.main([]), 0)
                    compiled.assert_not_called()
                    self.assertIn("nothing to draw", said.getvalue())
        with mock.patch.object(self.install, "read_manifest", return_value=self.manifest), \
                mock.patch.object(self.install, "compile_shim", side_effect=Compiled), self.assertRaises(Compiled), \
                contextlib.redirect_stdout(io.StringIO()):
            self.install.main(["--all"])

    def test_a_flag_it_does_not_know_stops_it_and_help_draws_nothing(self):
        with mock.patch.object(self.install, "compile_shim") as compiled:
            for argv in (["--x"], ["--help-me", "install-en"]):
                with self.subTest(argv), self.assertRaises(SystemExit):
                    self.install.main(argv)
            with contextlib.redirect_stdout(io.StringIO()) as said:
                self.assertEqual(self.install.main(["--help"]), 0)
        compiled.assert_not_called()
        self.assertIn("--all", said.getvalue())


if __name__ == "__main__":
    unittest.main()
