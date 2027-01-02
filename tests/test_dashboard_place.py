"""The Dashboard of an installation updates it by itself: no program starts out of the temporary folder, and the first one
of the new version is its core where it stays.

The scratch PC, its archives, its Codex, its watchers and the list of everything that starts are tests/test_native_install.py's;
the whole scripts/bootstrap.ps1 runs over tests/test_setup_handover.py's stubbed network. The Dashboard is the product's own
update (car-window/src/bootstrap.rs) without its window: that crate's test program, which stands where the Dashboard of the
installation stands. Only the installer's lock is the test's.
"""
from __future__ import annotations

import contextlib
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
import unittest
import zipfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import process_starts  # noqa: E402
import test_native_install as native  # noqa: E402
import test_setup_handover as handover  # noqa: E402

proofs = native.proofs
SKIP = native.SKIP or (None if shutil.which("cargo") else "the native installation or a program of its scratch PC is not built")
DASHBOARD = "CodexAutoResumeSettings.exe"
CORE = "codex-auto-resume.exe"
HOST = []


def dashboard() -> Path:
    """car-window's test program, built once."""
    if not HOST:
        done = subprocess.run(["cargo", "test", "-j", "3", "--locked", "--lib", "--no-run", "-p", "car-window",
                               "--message-format=json"], cwd=proofs.ROOT / "src" / "rust", check=True, stdout=subprocess.PIPE,
                              timeout=1800, creationflags=proofs.NO_WINDOW)
        HOST.extend(record["executable"] for record in map(json.loads, done.stdout.splitlines())
                    if record.get("executable") and record["profile"]["test"])
    return Path(HOST[0])


@unittest.skipIf(SKIP, SKIP or "")
class Updates(unittest.TestCase):
    maxDiff = None
    pc = native.Starts.pc

    def installed(self, world) -> dict:
        """The version before this one, running, with that Dashboard in it. What it holds, to be compared afterwards."""
        self.assertEqual(world.step("old", "-Silent", {})["code"], ["0"])
        shutil.copyfile(dashboard(), world.home / DASHBOARD)
        scripts = world.home / "app" / "scripts"
        (scripts / "bootstrap.ps1").rename(scripts / "own.ps1")
        (scripts / "bootstrap.ps1").write_text(handover.RUN, encoding="utf-8-sig")
        return self.holds(world)

    @staticmethod
    def holds(world) -> dict:
        return {name: native.tree(world.home / name, world.lock) for name in ("app", "runtime")}

    def published(self, world, core: bytes | None = None, **marker) -> Path:
        """This version's archive, as it is downloaded, with the proof build of its setup program."""
        stage = world.stage("new")
        said = json.loads((stage / "setup-handover.json").read_text(encoding="utf-8"))
        said.update(marker)
        (stage / "setup-handover.json").write_text(json.dumps({k: v for k, v in said.items() if v is not None}), encoding="utf-8")
        if core is not None:
            (stage / "payload" / "app" / "bin" / CORE).write_bytes(core)
        archive = world.folder / "served.zip"
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=1) as bundle:
            for path in sorted(stage.rglob("*")):
                if path.is_file():
                    bundle.write(path, path.relative_to(stage).as_posix())
        archive.with_suffix(".sum").write_text("%s  served.zip\n" % hashlib.sha256(archive.read_bytes()).hexdigest(),
                                               encoding="utf-8")
        return archive

    def environment(self, world, archive: Path, **more) -> dict:
        return world.env(
            CAR_PROOF_LOCK=world.lock, CAR_PROOF_ANSWERS="1", CODEX_AUTO_RESUME_OUTSIDE="1", CAR_TO=native.NEW,
            CAR_SAID=str(world.folder / "said.tsv"), CAR_SCRIPT=str(world.home / "app" / "scripts" / "own.ps1"),
            CAR_ARGUMENTS=json.dumps({"Update": True, "AskFirst": True}), CAR_LATEST=handover.TAG + "v" + native.NEW,
            CAR_ZIP=str(archive), CAR_SUM=str(archive.with_suffix(".sum")), CAR_REQUESTS=str(world.folder / "requests.txt"),
            **dict({"CODEX_AUTO_RESUME_PLUGIN_HOME": ""}, **more))

    def command(self, world, program: Path | None = None, test: str = "scratch_update") -> list:
        return [str(program or world.home / DASHBOARD), "--ignored", "--exact", "bootstrap::scratch::" + test]

    def again(self, world, archive: Path, **more) -> dict:
        """The unpacked archive put in its place once more, by a Dashboard that stands where no run replaces it."""
        program = world.folder / "again.exe"
        shutil.copyfile(dashboard(), program)
        return self.update(world, archive, (program, "scratch_place"), CAR_STAGE=str(world.stages["new"]),
                           CODEX_AUTO_RESUME_PLUGIN_HOME=str(world.home), **more)

    def update(self, world, archive: Path, test: tuple = (), **more) -> dict:
        """{starts: every program, the Dashboard first; what it said, by kind; asked: each question of a core, and whose}."""
        seen = len(world.records())
        output = world.folder / "host.txt"
        with open(output, "wb") as said:
            code, starts = process_starts.recorded(
                self.command(world, *test), 900, cwd=str(world.folder), stdin=subprocess.DEVNULL, stdout=said,
                stderr=subprocess.STDOUT, creationflags=proofs.NO_WINDOW, env=self.environment(world, archive, **more))
        self.assertEqual(code, 0, output.read_text(encoding="utf-8", errors="replace"))
        found = {"starts": [Path(each) for each in starts], "memory": [], "heard": [], "printed": [], "end": []}
        for line in (world.folder / "said.tsv").read_text(encoding="utf-8").splitlines():
            kind, _, value = line.partition("\t")
            found[kind].append(value)
        found["asked"] = [(self.whose(world, record["core"]), " ".join(record["words"]))
                          for record in world.records()[seen:] if record["role"] == "core" and "core" in record]
        found["said"] = "\n".join([str(each) for each in starts] + [repr(each) for each in found["asked"]] + found["heard"])
        return found

    @staticmethod
    def whose(world, core: str) -> str:
        """The folder a core stood in: `app`, or the one the version before is moved aside to."""
        folder = Path(core).resolve().relative_to(world.home.resolve()).parts[0]
        return "aside" if folder.startswith("app.old-") else folder

    def names(self, world, starts: list) -> list:
        """The programs in the order of their starts, by where they stand; what the stand-ins start themselves, and the
        console Windows gives a program of theirs, are none."""
        named = []
        for each in starts[1:]:
            if each.is_relative_to(world.folder):
                named.append(each.relative_to(world.folder).as_posix())
            elif not each.name.lower().startswith(("python", "probe.", "conhost.")):
                named.append(each.name.lower())
        return named

    def nothing_of_it_ran_elsewhere(self, world, run: dict) -> None:
        self.assertEqual([str(each) for each in run["starts"] if each.is_relative_to(world.folder / "temp")], [], run["said"])
        self.assertEqual([line for line in run["heard"] if line.startswith("setup: start ")], [], run["said"])
        self.assertEqual(list((world.folder / "temp").glob("codex-auto-resume-*")), [], "the download outlived the run")

    def put_back(self, world, before: dict, run: dict) -> None:
        self.nothing_of_it_ran_elsewhere(world, run)
        self.assertEqual(run["end"], ["Done(1)"], run["said"])
        self.assertEqual(self.holds(world), before, run["said"])
        self.assertTrue(world.running(), run["said"])
        self.assertEqual(world.running_as(), "rust", run["said"])
        # From the move to the way back only the version that was there is asked, and only about its watcher.
        first = run["asked"].index(("aside", "watcher-running"))
        back = [each for each in run["asked"][first:] if each[0] == "aside"]
        self.assertEqual(set(back), {("aside", "watcher-running")}, run["said"])
        self.assertNotIn(("app", "watcher-running"), run["asked"][2:first], run["said"])

    def test_an_update_starts_only_what_stands_in_the_installation(self):
        with self.pc() as world:
            self.installed(world)
            run = self.update(world, self.published(world))
            self.nothing_of_it_ran_elsewhere(world, run)
            self.assertEqual(run["end"], ["Done(0)"], run["said"])
            core, codex = "profile/.codex-auto-resume/app/bin/" + CORE, world.engine.relative_to(world.folder).as_posix()
            # The installed core is asked twice: whose the folder is, and to stop its watcher. The next one is the new core,
            # where it stays.
            self.assertEqual(self.names(world, run["starts"]), [
                "powershell.exe", core, codex, core, core, core, "profile/.codex-auto-resume/app/bin/CodexAutoResume.exe", codex, codex,
                core], run["said"])
            self.assertEqual([words.split()[0] for _, words in run["asked"]],
                             ["verify-home", "stop", "verify-home", "setup", "doctor"], run["said"])
            # In KiB. Of the archive nothing is held, and what it took is given back; the largest it has at once is the one
            # program that is saved and replaced as a whole.
            (before, _), (after, most) = (map(int, line.split()) for line in run["memory"])
            self.assertLess(after, before + 8 * 1024)
            self.assertLess(most, before + 4 * dashboard().stat().st_size // 1024 + 16 * 1024)
            self.assertTrue((world.home / "app" / "new-only.txt").is_file(), run["said"])
            self.assertFalse((world.home / "app" / "old-only.txt").exists(), run["said"])
            self.assertTrue(world.running(), run["said"])

    def test_a_new_core_windows_refuses_leaves_the_installed_version_running(self):
        """The file is there and is no program, which Windows refuses as it refuses one a security program holds."""
        with self.pc() as world:
            before = self.installed(world)
            run = self.update(world, self.published(world, b"not a program"))
            self.put_back(world, before, run)
            heard = run["heard"]
            refused = [index for index, line in enumerate(heard) if CORE + ": Windows could not start it" in line]
            self.assertEqual(len(refused), 1, run["said"])
            self.assertIn("Nothing was changed: the version installed here is as it was and goes on.", heard[refused[0] + 1])

    def test_a_new_core_that_says_nothing_is_no_version_to_go_on_with(self):
        with self.pc() as world:
            before = self.installed(world)
            run = self.update(world, self.published(world), CAR_DOUBLE_FAIL="core:verify-home")
            self.put_back(world, before, run)
            self.assertIn("Nothing was changed: the version installed here is as it was and goes on.", run["said"])

    def cut(self, world, archive: Path) -> None:
        """The Dashboard is ended with everything it started while the new core stands in its place and has not answered."""
        with open(world.folder / "host.txt", "wb") as said:
            running = subprocess.Popen(self.command(world), cwd=str(world.folder), stdin=subprocess.DEVNULL, stdout=said,
                                       stderr=subprocess.STDOUT, creationflags=proofs.NO_WINDOW,
                                       env=self.environment(world, archive, CAR_PROOF_CUT="verify-home:before"))
            try:
                deadline = time.monotonic() + 600
                while not world.mark.exists() and running.poll() is None and time.monotonic() < deadline:
                    time.sleep(0.05)
                self.assertTrue(world.mark.exists(), (world.folder / "host.txt").read_text(encoding="utf-8", errors="replace"))
            finally:
                proofs.end(running)
        with contextlib.suppress(OSError):
            os.kill(int(world.mark.read_text(encoding="ascii")), 9)
        self.assertTrue((world.home / "app" / "new-only.txt").is_file(), "the new version stood in its place")

    def by_setup(self, world, archive: Path) -> tuple:
        """The same archive put in its place by its own setup program: the code and the log."""
        setup = world.stages["new"] / "payload" / "app" / "bin" / "codex-auto-resume-setup.exe"
        code = subprocess.run(
            [str(setup), "-Handover", "update", "-Edition", "standard", "-Silent"], cwd=str(world.folder), timeout=900,
            env=self.environment(world, archive, CODEX_AUTO_RESUME_PLUGIN_HOME=str(world.home)),
            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            creationflags=proofs.NO_WINDOW).returncode
        return code, (world.folder / "temp" / "CodexAutoResume-Setup.log").read_text(encoding="utf-8-sig")

    def installed_after_all(self, world, log: str) -> None:
        for name in ("app", "runtime"):
            self.assertIn("[ok] Restored " + str(world.home / name), log)
        self.assertTrue((world.home / "app" / "new-only.txt").is_file(), log)
        self.assertFalse((world.home / "app" / "old-only.txt").exists(), log)
        self.assertTrue(world.running(), log)

    def test_a_cut_at_the_first_start_is_put_right_by_the_next_run(self):
        """It puts the old version back before anything else, and then this one in its place, with its watcher."""
        with self.pc() as world:
            self.installed(world)
            archive = self.published(world)
            self.cut(world, archive)
            code, log = self.by_setup(world, archive)
            self.assertEqual(code, 0, log)
            self.installed_after_all(world, log)

    def test_after_a_cut_an_archive_whose_core_is_no_program_gives_the_version_before_back(self):
        """Whichever program puts it in its place, and it says what it does, never that Codex is in the way."""
        for ran, dashboard_ in ((True, True), (True, False), (False, True)):
            with self.subTest(ran=ran, dashboard=dashboard_), self.pc() as world:
                before = self.installed(world)
                if not ran:
                    world.stop()
                archive = self.published(world)
                self.cut(world, archive)
                (world.stages["new"] / "payload" / "app" / "bin" / CORE).write_bytes(b"not a program")
                if dashboard_:
                    run = self.again(world, archive)
                    ended, log = run["end"] == ["Some(1)"], run["said"]
                else:
                    code, log = self.by_setup(world, archive)
                    ended = code == 1
                self.assertTrue(ended, log)
                self.assertEqual(self.holds(world), before, log)
                self.assertEqual(world.running(), ran, log)
                self.assertIn("Nothing was changed: the version installed here is as it was and goes on.", log)
                self.assertNotIn("Close the ChatGPT/Codex app", log)
                self.assertNotIn("Unreadable", log)

    def test_after_a_cut_nobody_is_told_that_the_version_before_goes_on(self):
        """The Dashboard has nobody to ask: the core that was moved aside does not start either. It changes nothing, and says
        what stands there. Once it starts again, the next run puts it right."""
        with self.pc() as world:
            self.installed(world)
            archive = self.published(world)
            self.cut(world, archive)
            [aside] = world.home.glob("app.old-*")
            core = aside / "bin" / CORE
            whole, was = core.read_bytes(), self.holds(world)
            core.write_bytes(b"not a program")
            run = self.again(world, archive)
            self.assertEqual((run["end"], self.holds(world)), (["Some(1)"], was), run["said"])
            self.assertNotIn("goes on", run["said"])
            self.assertIn("The installed version had already been replaced, so nothing is being recovered now.", run["said"])
            self.assertIn("Run this installer again to finish it.", run["said"])
            core.write_bytes(whole)
            code, log = self.by_setup(world, archive)
            self.assertEqual(code, 0, log)
            self.installed_after_all(world, log)

    def test_after_a_cut_the_version_that_was_moved_aside_is_asked_and_not_the_one_in_its_place(self):
        with self.pc() as world:
            self.installed(world)
            archive = self.published(world)
            self.cut(world, archive)
            run = self.again(world, archive)
            self.assertEqual(run["end"], ["Some(0)"], run["said"])
            self.installed_after_all(world, run["said"])
            asked = run["asked"]
            back = [whose for whose, _ in asked].index("app")
            self.assertEqual(sorted(set(asked[:back])), [("aside", "verify-home"), ("aside", "watcher-running")], run["said"])
            self.assertEqual([str(each) for each in run["starts"] if each.name == CORE and not each.is_relative_to(world.home)], [],
                             run["said"])

    def test_after_a_way_back_a_watcher_runs_as_it_did_before_the_cut(self):
        """The next run's new core says nothing either, so the old version is what stays. Its own core tells a watcher that is
        off from one nobody can tell of."""
        for ran in (True, False):
            with self.subTest(ran=ran), self.pc() as world:
                before = self.installed(world)
                if not ran:
                    world.stop()
                archive = self.published(world)
                self.cut(world, archive)
                self.assertFalse(world.running())
                run = self.again(world, archive, CAR_DOUBLE_FAIL="core:verify-home")
                self.assertEqual(run["end"], ["Some(1)"], run["said"])
                self.assertEqual(self.holds(world), before, run["said"])
                self.assertEqual(world.running(), ran, run["said"])

    def test_an_archive_without_the_word_is_handed_to_its_setup_program_once(self):
        """As every archive is by every updater before this one."""
        for place in (None, "2"):
            with self.subTest(place=place), self.pc() as world:
                self.installed(world)
                run = self.update(world, self.published(world, place=place))
                self.assertEqual(run["end"], ["Done(17)"], run["said"])
                self.assertEqual(run["printed"][-1], "update: handover %s %s 0" % (native.OLD, native.NEW), run["said"])
                self.assertEqual([line for line in run["heard"] if line.startswith("setup: place ")], [])
                self.assertEqual(len([each for each in run["starts"] if each.name == "codex-auto-resume-setup.exe"]), 1, run["said"])
                self.assertTrue((world.home / "app" / "new-only.txt").is_file(), run["said"])


if __name__ == "__main__":
    unittest.main()
