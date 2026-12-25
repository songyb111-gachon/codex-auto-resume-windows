"""scripts/build/rust_smoke_archive.py smokes a Rust-shaped archive, and scripts/build/smoke_archive.py hands it one (seat relsmoke).

The release's verification runs `python scripts/build/smoke_archive.py <zip> <version>` on both published archives. From
v0.6.27 they are Rust-shaped: no interpreter to drive. smoke_archive.py tells the shape by what the archive holds and
hands a Rust one to rust_smoke_archive.py, whose checks keep v0.6.26's meaning the Rust way. These tests hold:

* the shape rule and the hand-over, both ways (a Python archive is never handed over; a Rust one always is);
* the environment every child gets: every per-user folder in the workspace, every guard set, nothing of the calling
  shell's for the product or the guards, a codex.exe that does not exist - and a child is refused otherwise;
* each check's rule on planted inputs: the version resource, the subsystem, the README's and the CHANGELOG's links, a
  console window that appears, an answer that says "not ported";
* a planted bad archive is refused with the tripwire's verdict and leaves nothing behind;
* the run never asks for the commands that write the user-wide registrations (install, uninstall, setup, activate).

Nothing here starts a program of an archive, writes the registry or shows a window: the tripwire's reads are stubbed
in the end-to-end tests, and the only programs read are this interpreter's own files (their PE headers).
"""
from __future__ import annotations

import ast
import contextlib
import importlib.util
import io
import os
from pathlib import Path
import re
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch
import zipfile

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "scripts" / "build"
SCRIPT = BUILD / "rust_smoke_archive.py"
if str(BUILD) not in sys.path:
    sys.path.insert(0, str(BUILD))

import rust_smoke_archive as rsmoke  # noqa: E402
import smoke_archive as smoke  # noqa: E402

RUST_NAMES = ["Install.cmd", "Uninstall.cmd", "README.txt", "setup-handover.json", rsmoke.CORE,
              "payload/runtime/python.exe", "payload/app/src/codex_auto_resume/mcpserver.py"]
PYTHON_NAMES = ["Install.cmd", "payload/runtime/python.exe", "payload/app/src/auto_resume.py"]


def _zip(folder: Path, name: str, members) -> Path:
    path = folder / name
    with zipfile.ZipFile(path, "w") as bundle:
        for member in members:
            bundle.writestr(member, b"")
    return path


class ShapeTests(unittest.TestCase):
    def test_the_shape_is_told_by_what_the_archive_holds(self):
        self.assertTrue(rsmoke.rust_shaped(RUST_NAMES))
        self.assertFalse(rsmoke.rust_shaped(PYTHON_NAMES))
        self.assertFalse(rsmoke.rust_shaped([n for n in RUST_NAMES if n != "setup-handover.json"]),
                         "a core without the handover marker is not a release's Rust archive")
        self.assertFalse(rsmoke.rust_shaped(RUST_NAMES + [rsmoke.SCRIPT]), "both payloads at once is neither")
        self.assertFalse(rsmoke.rust_shaped([]))

    def test_smoke_archive_and_the_rust_harness_agree_on_the_rule(self):
        with tempfile.TemporaryDirectory() as folder:
            for members in (RUST_NAMES, PYTHON_NAMES, RUST_NAMES[:3], RUST_NAMES + [rsmoke.SCRIPT]):
                archive = _zip(Path(folder), "a.zip", members)
                self.assertEqual(smoke._rust_shaped(archive), rsmoke.rust_shaped(archive), members)
            self.assertFalse(smoke._rust_shaped(Path(folder) / "missing.zip"))
            (Path(folder) / "not.zip").write_bytes(b"not a zip")
            self.assertFalse(smoke._rust_shaped(Path(folder) / "not.zip"))

    def test_smoke_archive_hands_a_rust_archive_over_and_keeps_a_python_one(self):
        with tempfile.TemporaryDirectory() as folder:
            rust = _zip(Path(folder), "rust.zip", RUST_NAMES)
            python = _zip(Path(folder), "python.zip", PYTHON_NAMES)
            with patch.object(sys, "argv", ["smoke_archive.py", str(rust), "0.6.27-alpha"]), \
                    patch.object(rsmoke, "main", return_value=7) as handed, \
                    patch.object(smoke, "machine_state", side_effect=AssertionError("the Python run started")):
                self.assertEqual(smoke.main(), 7)
            handed.assert_called_once_with([str(rust), "0.6.27-alpha"])
            out = io.StringIO()
            with patch.object(sys, "argv", ["smoke_archive.py", str(python), "0.6.26"]), \
                    patch.object(rsmoke, "main", side_effect=AssertionError("handed over")), \
                    patch.object(smoke, "machine_state", return_value={}), \
                    patch.object(smoke, "run", side_effect=AssertionError("stop here")), \
                    contextlib.redirect_stdout(out):
                self.assertEqual(smoke.main(), 1)
            self.assertIn("the bundled interpreter is there", out.getvalue())


class EnvironmentTests(unittest.TestCase):
    BASE = {"PATH": r"C:\Windows", "SystemRoot": r"C:\Windows", "TEMP": r"C:\t", "TMP": r"C:\t",
            "USERPROFILE": r"C:\Users\ExampleUser", "APPDATA": r"C:\Users\ExampleUser\AppData\Roaming",
            "LOCALAPPDATA": r"C:\Users\ExampleUser\AppData\Local", "CODEX_HOME": r"C:\c",
            "CODEX_AUTO_RESUME_HOME": r"C:\Users\ExampleUser\.codex-auto-resume",
            "CAR_NO_REAL_REGISTRY": r"C:\elsewhere", "car_no_real_engine": ""}

    def test_every_child_runs_in_the_workspace_with_every_guard(self):
        with tempfile.TemporaryDirectory() as workspace:
            env = rsmoke.environment(workspace, self.BASE)
            self.assertEqual(rsmoke.environment_problems(env, workspace), [])
            for name in rsmoke.REDIRECTED:
                self.assertTrue(smoke._inside(env[name], workspace), name)
            for name in rsmoke.SWITCHES:
                self.assertEqual(env[name], "1", name)
            self.assertFalse(Path(env[rsmoke.CODEX_EXE]).exists())
            self.assertNotIn("CODEX_AUTO_RESUME_HOME", env)
            self.assertNotIn("car_no_real_engine", env, "the calling shell's guards are dropped, ours set")
            self.assertEqual(env["PATH"], self.BASE["PATH"])
        self.assertEqual(self.BASE["CAR_NO_REAL_REGISTRY"], r"C:\elsewhere", "the caller's mapping is not changed")

    def test_a_child_is_refused_an_environment_that_reaches_out(self):
        with tempfile.TemporaryDirectory() as workspace:
            good = rsmoke.environment(workspace, self.BASE)
            for name in rsmoke.REDIRECTED:
                with self.subTest(name=name):
                    self.assertTrue(rsmoke.environment_problems(dict(good, **{name: r"C:\Users\ExampleUser"}),
                                                                workspace))
                    self.assertTrue(rsmoke.environment_problems({k: v for k, v in good.items() if k != name},
                                                                workspace))
            for name in rsmoke.SWITCHES:
                with self.subTest(name=name):
                    self.assertTrue(rsmoke.environment_problems({k: v for k, v in good.items() if k != name},
                                                                workspace))
            real = Path(workspace) / "codex.exe"
            real.write_bytes(b"")
            self.assertTrue(rsmoke.environment_problems(dict(good, **{rsmoke.CODEX_EXE: str(real)}), workspace),
                            "a codex.exe that exists is never handed to the product")
            run = rsmoke.Run(Path(workspace), "0.6.27-alpha")
            with patch.object(rsmoke.subprocess, "run", side_effect=AssertionError("started")):
                with self.assertRaises(RuntimeError):
                    run.program([sys.executable], dict(good, USERPROFILE=r"C:\Users\ExampleUser"))

    def test_only_the_link_program_runs_without_the_launch_guard_and_without_it_alone(self):
        """Integration 16: seat guardfix's CAR_NO_REAL_LAUNCH refuses the link handler's start of the core, so the
        smoke runs the link under it (refused, recorded) and once with that one guard lifted - for the link alone."""
        with tempfile.TemporaryDirectory() as workspace:
            good = rsmoke.environment(workspace, self.BASE)
            lifted = {k: v for k, v in good.items() if k != rsmoke.LIFTABLE}
            self.assertEqual(rsmoke.environment_problems(lifted, workspace, (rsmoke.LIFTABLE,)), [])
            self.assertTrue(rsmoke.environment_problems(lifted, workspace), "lifted without saying so")
            self.assertTrue(rsmoke.environment_problems(good, workspace, (rsmoke.LIFTABLE,)), "lifted but set")
            for name in rsmoke.SWITCHES:
                if name != rsmoke.LIFTABLE:
                    with self.subTest(name=name):
                        bare = {k: v for k, v in good.items() if k != name}
                        self.assertTrue(rsmoke.environment_problems(bare, workspace, (name,)), "only LIFTABLE")
            run = rsmoke.Run(Path(workspace), "0.6.27-alpha")
            with patch.object(rsmoke.subprocess, "run", side_effect=AssertionError("started")):
                for program in (Path(workspace) / "codex-auto-resume.exe", Path(workspace) / "CodexAutoResume.exe"):
                    with self.subTest(program=program.name), self.assertRaises(RuntimeError):
                        run.program([program], lifted, lifted=(rsmoke.LIFTABLE,))
            started = []

            def recorded(argv, **_keywords):
                started.append(argv)
                return SimpleNamespace(returncode=0, stdout=b"", stderr=b"")
            with patch.object(rsmoke.subprocess, "run", side_effect=recorded):
                run.program([Path(workspace) / rsmoke.LINK_PROGRAM, "status"], lifted, lifted=(rsmoke.LIFTABLE,))
            self.assertEqual(len(started), 1)


class CheckRuleTests(unittest.TestCase):
    GOOD = ("0.6.27.0", "0.6.27-alpha", "Codex Auto Resume", "songyb111-gachon")

    def test_the_version_resource(self):
        self.assertIsNone(rsmoke.version_problem(self.GOOD, "0.6.27-alpha"))
        self.assertIsNone(rsmoke.version_problem(("0.6.26.0", "0.6.26", "Codex Auto Resume", "songyb111-gachon"),
                                                 "0.6.26"))
        self.assertEqual(rsmoke.version_problem(None, "0.6.27-alpha"), "no version resource")
        self.assertEqual(rsmoke.version_problem(("", "", "", ""), "0.6.27-alpha"), "no version resource")
        for index, wrong in enumerate(("0.6.26.0", "0.6.26", "Something", "someone")):
            fields = list(self.GOOD)
            fields[index] = wrong
            with self.subTest(field=index):
                self.assertTrue(rsmoke.version_problem(tuple(fields), "0.6.27-alpha"))

    def test_the_subsystem_is_read_from_the_pe_header(self):
        console = Path(sys.executable)
        windowless = console.with_name("pythonw.exe")
        self.assertEqual(rsmoke.subsystem(console), (rsmoke.CONSOLE, False))
        if windowless.is_file():
            self.assertEqual(rsmoke.subsystem(windowless), (rsmoke.GUI, False))
        with tempfile.TemporaryDirectory() as folder:
            planted = Path(folder) / "x.exe"
            planted.write_bytes(b"not a program")
            with self.assertRaises(ValueError):
                rsmoke.subsystem(planted)

    def test_every_windowless_program_is_listed_as_one(self):
        self.assertEqual(rsmoke.PROGRAMS[rsmoke.CORE][0], rsmoke.CONSOLE)
        for name in ("payload/app/bin/codex-auto-resume-link.exe", "payload/app/bin/codex-auto-resume-setup.exe",
                     "payload/app/bin/CodexAutoResume.exe", "payload/runtime/pythonw.exe"):
            self.assertEqual(rsmoke.PROGRAMS[name][0], rsmoke.GUI, name)

    def test_the_readme_links(self):
        carried = {"payload/app/LICENSE", "payload/app/docs/PRIVACY.md", "payload/app/assets/x.png"}
        url = rsmoke.REPOSITORY_URL
        text = ("[l](LICENSE) [p](docs/PRIVACY.md#top) ![i](assets/x.png) [a](#here) [w](https://example.com/x) "
                "[m](%s/blob/main/docs/GUIDE.md) [t](%s/blob/v0.6.27-alpha/README.md)" % (url, url))
        self.assertEqual(rsmoke.link_problems(text, "payload/app", carried, "0.6.27-alpha", ROOT), [])
        self.assertEqual(len(rsmoke.link_problems("[g](docs/GUIDE.md)", "payload/app", carried, "0.6.27-alpha")), 1)
        self.assertEqual(len(rsmoke.link_problems("[o](%s/blob/v0.6.26/README.md)" % url, "payload/app", carried,
                                                  "0.6.27-alpha")), 1, "a link at another tag")
        self.assertEqual(len(rsmoke.link_problems("[n](%s/blob/v0.6.27-alpha/docs/NOPE.md)" % url, "payload/app",
                                                  carried, "0.6.27-alpha", ROOT)), 1, "a path the tree lacks")
        self.assertEqual(rsmoke.link_problems("[up](../LICENSE)", "payload/app/docs", carried, "0.6.27-alpha"), [])

    def test_the_changelog_is_this_releases_entry(self):
        self.assertIsNone(rsmoke.changelog_problem("# Changelog\n\n## v0.6.27-alpha\n\ntext\n", "0.6.27-alpha"))
        self.assertTrue(rsmoke.changelog_problem("# Changelog\n\n## v0.6.26\n", "0.6.27-alpha"))
        self.assertTrue(rsmoke.changelog_problem("## v0.6.27-alpha\n## v0.6.26\n", "0.6.27-alpha"))

    def test_a_window_that_appears_is_seen(self):
        before = {1: (10, "Shell_TrayWnd", "")}
        self.assertEqual(rsmoke.new_windows(before, dict(before), {42}), [])
        self.assertEqual(len(rsmoke.new_windows(before, {**before, 2: (42, "X", "t")}, {42})), 1)
        self.assertEqual(len(rsmoke.new_windows(before, {**before, 3: (7, "ConsoleWindowClass", "")}, set())),
                         1, "a console window, whoever owns it")
        self.assertEqual(rsmoke.new_windows(before, {**before, 4: (7, "Notepad", "")}, {42}), [],
                         "another program's window is not the run's")

    def test_an_answer_that_is_not_there_yet_is_seen(self):
        for line in ("codex.exe : FAIL (engine_discovery_not_ported)", "error: compatio.live_view is not wired into "
                     "this host", "`run` is not ported yet (stub core)"):
            self.assertTrue(rsmoke.NOT_THERE.search(line), line)
        self.assertFalse(rsmoke.NOT_THERE.search("codex.exe        : C:\\x\\codex.exe"))


class RunTests(unittest.TestCase):
    """A planted bad archive: refused, the tripwire's verdict printed, nothing left behind. The reads are stubbed."""

    def run_main(self, archive, states):
        out = io.StringIO()
        with patch.object(rsmoke, "machine_state", side_effect=states), \
                patch.object(rsmoke, "version_resources", return_value={}), \
                contextlib.redirect_stdout(out):
            code = rsmoke.main([str(archive), "0.6.27-alpha"])
        return code, out.getvalue()

    def test_a_planted_archive_without_programs_is_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            archive = Path(folder) / "planted.zip"
            with zipfile.ZipFile(archive, "w") as bundle:
                for name in RUST_NAMES:
                    if name != rsmoke.MARKER:
                        bundle.writestr(name, b"")
                bundle.writestr(rsmoke.MARKER, '{"version": "0.6.27-alpha", "edition": "standard"}')
                bundle.writestr(rsmoke.MANIFEST, '{"version": "0.6.27-alpha"}')
                bundle.writestr(rsmoke.README, "[g](docs/GUIDE.md)")
                bundle.writestr(rsmoke.CHANGELOG, "## v0.6.27-alpha\n")
            code, out = self.run_main(archive, [{"a": 1}, {"a": 1}])
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"every program of ours is in the payload\s+FAILED")
        self.assertRegex(out, r"the README links only to what the archive carries or to the tag\s+FAILED")
        self.assertIn("FAILED the run stopped on an unexpected error", out)
        self.assertIn("this machine's registrations: unchanged (a)", out)
        self.assertNotIn("all smoke checks passed", out)
        left = re.search(r"state left behind on this machine: none \((.+) is removed\)", out)
        self.assertIsNotNone(left, out)
        self.assertFalse(Path(left.group(1)).exists())

    def test_a_changed_machine_fails_however_the_run_ended(self):
        with tempfile.TemporaryDirectory() as folder:
            code, out = self.run_main(Path(folder) / "missing.zip", [{"a": 1}, {"a": 2}])
        self.assertEqual(code, 1)
        self.assertIn("this machine's registrations: CHANGED", out)
        self.assertIn("FAILED this machine's a changed during the run: was 1, now 2", out)

    def test_the_tripwire_reads_the_apps_entries_too(self):
        with patch.object(rsmoke, "_BASE_MACHINE_STATE", return_value={"sign-in autostart": None}):
            state = rsmoke.machine_state()
        self.assertEqual(sorted(state), sorted(["sign-in autostart"] + ["Apps entry " + n for n in rsmoke.APPS_KEYS]))


class NoRegistrationWriterTests(unittest.TestCase):
    def test_the_run_never_asks_for_a_command_that_writes_the_registrations(self):
        tree = ast.parse(SCRIPT.read_text(encoding="utf-8"))
        words = {node.value for node in ast.walk(tree) if isinstance(node, ast.Constant) and isinstance(node.value, str)}
        main = next(node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name == "main")
        asked = {node.value for node in ast.walk(main) if isinstance(node, ast.Constant) and isinstance(node.value, str)}
        for command in ("install", "uninstall", "setup", "activate", "claim-home", "remove-entry",
                        "desktop-shortcut", "startup", "enable"):
            self.assertNotIn(command, asked, command)
        self.assertIn("status", words)


if __name__ == "__main__":
    unittest.main()
