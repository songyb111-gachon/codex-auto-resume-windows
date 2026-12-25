"""tests/guibuild.py: one CI job's compiled-window cache (CI-SPEED-PLAN S1).

What it may serve (a compile of the whole window, one /out:, nothing written or read beside it), what it must pass to
csc (the host built twice by test_reproducible, a probe's own program, a compile writing a pdb), that its key follows
every input and not the /out: folder, that a hit hands back a copy and the CompletedProcess the compile gave, that a
failed compile is never kept, that the part's next worker finds what the first kept - and, with the real compiler, that
the exe it serves is the program csc makes from the same sources (equal once normalised, scripts/build/normalize_pe.py).

    PYTHONPATH="src;tests" python -m unittest test_guibuild
"""
from __future__ import annotations

import importlib.util
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts" / "build"))

import guibuild  # noqa: E402
import guiscan  # noqa: E402

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
CSC = guibuild.CSC
REFERENCES = ["/reference:System.dll", "/reference:System.Drawing.dll", "/reference:System.Windows.Forms.dll"]


def window_argv(out: Path, *extra: str) -> list:
    """The window's compile as the tests' compile_window copies spell it (test_gui_theme.compile_window)."""
    return [str(CSC), "/nologo", "/target:winexe", "/platform:x64", "/out:" + str(out), *REFERENCES,
            *[str(path) for path in guiscan.sources()], *extra]


class Fake:
    """subprocess.run as csc would answer it: writes /out: (its bytes say which compile it was) and returns 0, or 1."""

    def __init__(self, code: int = 0):
        self.calls, self.code = [], code

    def __call__(self, argv, **kwargs):
        self.calls.append(list(argv))
        out = next((item[5:] for item in argv if str(item).startswith("/out:")), None)
        if out and self.code == 0:
            Path(out).write_bytes(b"MZ compile %d" % len(self.calls))
        return subprocess.CompletedProcess(list(argv), self.code, b"said %d" % len(self.calls), b"")


@unittest.skipUnless(CSC.is_file(), "the in-box C# compiler is not available")
class KeyTests(unittest.TestCase):
    def setUp(self):
        self.work = Path(tempfile.mkdtemp(prefix="guibuild-key-"))
        self.addCleanup(shutil.rmtree, self.work, True)

    def test_a_window_compile_has_a_key_and_its_out_path(self):
        out = self.work / "a" / "CodexAutoResumeSettings.exe"
        key, named = guibuild.key_of(window_argv(out), {"capture_output": True})
        self.assertEqual(len(key), 64)
        self.assertEqual(named, str(out))

    def test_the_out_folder_is_not_in_the_key_but_its_name_is(self):
        first = guibuild.key_of(window_argv(self.work / "a" / "W.exe"), {})[0]
        self.assertEqual(guibuild.key_of(window_argv(self.work / "b" / "W.exe"), {})[0], first)
        self.assertNotEqual(guibuild.key_of(window_argv(self.work / "a" / "X.exe"), {})[0], first,
                            "the file name is the assembly's name")

    def test_every_argument_and_how_the_output_is_taken_are_in_the_key(self):
        out = self.work / "W.exe"
        first = guibuild.key_of(window_argv(out), {"capture_output": True})[0]
        self.assertNotEqual(guibuild.key_of(window_argv(out, "/main:Other"), {"capture_output": True})[0], first)
        self.assertNotEqual(guibuild.key_of(window_argv(out), {"capture_output": True, "text": True})[0], first)
        self.assertNotEqual(guibuild.key_of(window_argv(out), {"capture_output": True, "cwd": str(self.work)})[0],
                            first)

    def test_the_bytes_of_every_file_an_argument_names_are_in_the_key(self):
        sources = []
        for name in ("A.cs", "B.cs"):
            path = self.work / name
            path.write_text("class %s {}" % name[0], encoding="utf-8")
            sources.append(str(path))
        manifest = self.work / "app.manifest"
        manifest.write_text("<assembly/>", encoding="utf-8")
        argv = [str(CSC), "/out:" + str(self.work / "W.exe"), "/win32manifest:" + str(manifest), *sources]
        first = guibuild.key_of(argv, {}, frozenset(sources))[0]
        Path(sources[1]).write_text("class B { int x; }", encoding="utf-8")
        second = guibuild.key_of(argv, {}, frozenset(sources))[0]
        self.assertNotEqual(second, first, "a source's bytes")
        manifest.write_text("<assembly manifestVersion='1.0'/>", encoding="utf-8")
        self.assertNotEqual(guibuild.key_of(argv, {}, frozenset(sources))[0], second, "the manifest's bytes")

    def test_a_compile_that_is_not_the_whole_window_is_not_served(self):
        out = self.work / "W.exe"
        host = [str(CSC), "/nologo", "/target:winexe", "/out:" + str(out),
                *[str(ROOT / name) for name in guiscan.SEPARATE]]
        self.assertIsNone(guibuild.key_of(host, {}), "the host: test_reproducible builds it twice to see them differ")
        self.assertIsNone(guibuild.key_of(window_argv(out)[:-1], {}), "one source short")
        self.assertIsNone(guibuild.key_of([str(CSC), "/out:" + str(out), str(self.work / "Program.cs")], {}))

    def test_a_compile_that_writes_or_reads_beside_it_is_not_served(self):
        out = self.work / "W.exe"
        for extra in ("/debug+", "/pdb:" + str(self.work / "W.pdb"), "/doc:" + str(self.work / "W.xml"),
                      "/deterministic", "/out:" + str(self.work / "Y.exe"), "@" + str(self.work / "csc.rsp"),
                      str(self.work / "*.cs")):
            with self.subTest(extra):
                self.assertIsNone(guibuild.key_of(window_argv(out, extra), {}))
        with open(self.work / "log.txt", "wb") as log:
            self.assertIsNone(guibuild.key_of(window_argv(out), {"stdout": log}), "a file it writes csc's words to")
        self.assertIsNone(guibuild.key_of(window_argv(out), {"input": b"x"}))
        self.assertIsNone(guibuild.key_of(window_argv(out), {"shell": True}))


@unittest.skipUnless(CSC.is_file(), "the in-box C# compiler is not available")
class ServeTests(unittest.TestCase):
    def setUp(self):
        self.work = Path(tempfile.mkdtemp(prefix="guibuild-serve-"))
        self.addCleanup(shutil.rmtree, self.work, True)
        self.fake = Fake()
        self.cache = guibuild.Cache(self.work / "cache", self.fake)

    def compile(self, folder: str, cache=None, **kwargs):
        (self.work / folder).mkdir(exist_ok=True)
        out = self.work / folder / "CodexAutoResumeSettings.exe"
        return (cache or self.cache).run(window_argv(out), capture_output=True, **kwargs), out

    def test_the_second_compile_is_a_copy_of_the_first_with_what_csc_said(self):
        first, one = self.compile("a", check=True)
        second, two = self.compile("b", check=True)
        self.assertEqual(len(self.fake.calls), 1, "csc started once")
        self.assertEqual(two.read_bytes(), one.read_bytes())
        self.assertEqual((second.returncode, second.stdout, second.stderr), (0, first.stdout, first.stderr))
        self.assertEqual(self.cache.counts, {"compiled": 1, "served": 1, "passed": 0})
        two.write_bytes(b"changed by its module")
        third, three = self.compile("c")
        self.assertEqual(three.read_bytes(), one.read_bytes(), "a module's copy is its own")

    def test_a_failed_compile_is_not_kept(self):
        failing = guibuild.Cache(self.work / "cache", Fake(code=1))
        self.assertEqual(self.compile("a", failing)[0].returncode, 1)
        self.assertEqual(self.compile("b", failing)[0].returncode, 1)
        self.assertEqual(failing.counts, {"compiled": 2, "served": 0, "passed": 0})

    def test_the_next_worker_of_the_job_finds_what_the_first_kept(self):
        self.compile("a")
        later = guibuild.Cache(self.work / "cache", Fake())
        done, out = self.compile("b", later)
        self.assertEqual(later.counts, {"compiled": 0, "served": 1, "passed": 0})
        self.assertEqual(done.stdout, b"said 1")
        self.assertEqual(out.read_bytes(), b"MZ compile 1")

    def test_other_children_and_other_compiles_go_to_the_real_run(self):
        self.cache.run(["git", "--version"])
        self.cache.run("csc.exe /out:x.exe a.cs")
        self.assertEqual(self.cache.counts["passed"], 0, "not csc started as a list")
        self.cache.run([str(CSC), "/out:" + str(self.work / "p.exe"), str(self.work / "Program.cs")])
        self.cache.run([str(CSC), "/out:" + str(self.work / "p.exe"), str(self.work / "Program.cs")])
        self.assertEqual(self.cache.counts, {"compiled": 0, "served": 0, "passed": 2})
        self.assertEqual(len(self.fake.calls), 4)


def part_runner():
    """scripts/test_parts.py under a name of its own, as test_durations_refresh loads it."""
    spec = importlib.util.spec_from_file_location("test_parts_for_the_window_cache", ROOT / "scripts" / "test_parts.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class RunnerTests(unittest.TestCase):
    """scripts/test_parts.py names the job's folder once, for every worker it starts; "off" turns the cache off."""

    def test_the_runner_names_one_folder_for_the_job(self):
        test_parts = part_runner()
        with mock.patch.dict(os.environ, {}, clear=False):
            os.environ.pop(test_parts.GUI_CACHE, None)
            with mock.patch("atexit.register") as later:
                folder = test_parts.gui_cache_folder()
                self.addCleanup(shutil.rmtree, folder, True)
                self.assertEqual(os.environ[test_parts.GUI_CACHE], folder)
                self.assertTrue(Path(folder).is_dir())
                self.assertEqual(test_parts.gui_cache_folder(), folder, "once")
                later.assert_called_once()
            os.environ[test_parts.GUI_CACHE] = "off"
            self.assertIsNone(test_parts.gui_cache_folder())
            self.assertIsNone(test_parts.gui_cache(), "nothing installed")
            os.environ.pop(test_parts.GUI_CACHE)
            self.assertIsNone(test_parts.gui_cache(), "a module run alone compiles as it always did")


@unittest.skipUnless(CSC.is_file(), "the in-box C# compiler is not available")
class RealCompilerTests(unittest.TestCase):
    """The exe the cache serves is the program csc makes from the same sources: equal to a fresh compile once the
    timestamp and MVID are normalised away, as the release's make_gui normalises every executable."""

    def test_a_served_window_is_the_window_csc_makes(self):
        import normalize_pe
        work = Path(tempfile.mkdtemp(prefix="guibuild-real-"))
        self.addCleanup(shutil.rmtree, work, True)
        cache = guibuild.Cache(work / "cache", subprocess.run)
        outs = []
        for folder in ("a", "b"):
            (work / folder).mkdir()
            outs.append(work / folder / "CodexAutoResumeSettings.exe")
            cache.run(window_argv(outs[-1]), check=True, capture_output=True, timeout=300, creationflags=NO_WINDOW)
        self.assertEqual(cache.counts, {"compiled": 1, "served": 1, "passed": 0})
        (work / "fresh").mkdir()
        fresh = work / "fresh" / "CodexAutoResumeSettings.exe"
        subprocess.run(window_argv(fresh), check=True, capture_output=True, timeout=300, creationflags=NO_WINDOW)
        self.assertEqual(normalize_pe.normalise(outs[1].read_bytes()), normalize_pe.normalise(fresh.read_bytes()))


if __name__ == "__main__":
    unittest.main()
