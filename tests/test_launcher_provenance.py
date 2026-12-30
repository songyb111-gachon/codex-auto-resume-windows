"""The release refuses a launcher its tree's cargo build did not make from the sources as they are (v0.6.27).

The Rust twin of v0.6.26's tests/test_tooling_round2.py `test_a_launcher_built_before_its_source_changed_is_refused`
(test_tooling_round2: a check
a W-d edit dropped gets a Rust twin). There a launcher make_gui.ps1 had built was refused by its stamp once a source it was
compiled from changed. The MCP launcher is car-bin's and the hook launcher is car-adv-bin's: cargo builds
both, and its dep-info file beside each binary names every source it was compiled from. scripts/build/rust_release.py's
check_cargo_built reads that record; stage_edition runs it (check_launchers) on the launchers it takes from the workspaces'
own builds - the release run's case - before anything is staged. Since v0.6.29 it runs it on every program and DLL taken so:
a core DLL built before car-adv-host's source changed used to be packed beside launchers that were checked.

Each case is a small tree of its own (stand-in executables and records; the file times set by hand), and the real build
here where cargo made one. Nothing here runs cargo.
"""
from __future__ import annotations

import os
from pathlib import Path
import sys
import tempfile
import unittest
import unittest.mock

ROOT = Path(__file__).resolve().parents[1]
_BUILD = str(ROOT / "scripts" / "build")
if _BUILD not in sys.path:
    sys.path.insert(0, _BUILD)

import make_release  # noqa: E402
import rust_release  # noqa: E402

MCP = make_release.MCP_EXE
HOOK = rust_release.HOOK_LAUNCHER
OLD, BUILT, LATER = 1_700_000_000, 1_700_000_600, 1_700_001_200


def _escaped(path: Path) -> str:
    return str(path).replace(" ", "\\ ")


class Tree:
    """root/rust (car-bin's launcher) and root/advanced/rust (car-adv-bin's), each with a release build of its launcher,
    the record cargo writes beside it, and the workspace's inputs: every source OLD, every binary BUILT."""

    def __init__(self, base: Path):
        self.root = base / "a tree"            # a space, as a profile path may have one
        self.workspaces = {"standard": self.root / "src" / "rust", "advanced": self.root / "src" / "advanced" / "rust"}
        self.sources = {"standard": [self.root / "src" / "rust" / "crates" / "car-bin" / "src" / name
                                     for name in ("launcher.rs", "lib.rs", "bin/mcp.rs")],
                        "advanced": [self.root / "src" / "advanced" / "rust" / "crates" / "car-adv-bin" / "src" / name
                                     for name in ("hook_launcher.rs", "bin/hook.rs")]
                        + [self.root / "src" / "rust" / "crates" / "car-platform" / "src" / "lib.rs"]}
        for edition, workspace in self.workspaces.items():
            for name in rust_release.WORKSPACE_INPUTS:
                self.write(workspace / name, "# %s\n" % name)
            for source in self.sources[edition]:
                self.write(source, "// %s\n" % source.name)
        for edition, name in (("standard", MCP), ("advanced", HOOK)):
            exe = self.exe(edition)
            exe.parent.mkdir(parents=True, exist_ok=True)
            exe.write_bytes(b"MZ " + name.encode("ascii"))
            self.record(edition)
            os.utime(exe, (BUILT, BUILT))
        # And everything else a release takes from the two builds, each from a source of its own.
        self.others = {}
        for edition, name in self.TAKEN:
            exe = self.workspaces[edition] / "target" / "release" / name
            source = self.workspaces[edition] / "crates" / ("of " + name) / "src" / "main.rs"
            self.write(source, "// %s\n" % name)
            exe.write_bytes(b"MZ " + name.encode("ascii"))
            exe.with_suffix(".d").write_text("%s: %s\n" % (_escaped(exe), _escaped(source)), encoding="utf-8")
            os.utime(exe, (BUILT, BUILT))
            self.others[edition, name] = source

    TAKEN = [("standard", name) for name in ("codex-auto-resume.exe", "codex-auto-resume-setup.exe", "car_core.dll",
                                             "python.exe", "pythonw.exe", "codex-auto-resume-link.exe")]
    TAKEN += [("advanced", name) for name in ("codex-auto-resume.exe", "codex-auto-resume-setup.exe", "car_core.dll",
                                              "codex-auto-resume-measure.exe")]

    @staticmethod
    def write(path: Path, text: str) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        os.utime(path, (OLD, OLD))

    def exe(self, edition: str) -> Path:
        return self.workspaces[edition] / "target" / "release" / (MCP if edition == "standard" else HOOK)

    def record(self, edition: str, target: Path | None = None, files=None) -> Path:
        named = self.sources[edition] if files is None else files
        path = self.exe(edition).with_suffix(".d")
        path.write_text("%s: %s\n" % (_escaped(target or self.exe(edition)), " ".join(_escaped(each) for each in named)),
                        encoding="utf-8")
        return path

    def check(self, edition: str):
        return rust_release.check_cargo_built(self.exe(edition), self.workspaces[edition], self.root)


class CargoRecordTests(unittest.TestCase):
    def setUp(self):
        self._scratch = tempfile.TemporaryDirectory()
        self.addCleanup(self._scratch.cleanup)
        self.tree = Tree(Path(self._scratch.name))

    def refused(self, edition: str = "standard") -> str:
        with self.assertRaises(SystemExit) as caught:
            self.tree.check(edition)
        self.assertIsInstance(caught.exception, rust_release.NotThisTree)
        message = str(caught.exception)
        # Named as the tag named the stale launcher, with what rebuilds it.
        self.assertIn(str(self.tree.exe(edition)), message)
        self.assertIn("cargo build --release --locked", message)
        return message

    def test_a_launcher_built_from_the_sources_as_they_are_is_taken(self):
        for edition in ("standard", "advanced"):
            with self.subTest(edition=edition):
                self.assertIsNone(self.tree.check(edition))

    def test_a_launcher_built_before_its_source_changed_is_refused(self):
        # The tag's case: a source the launcher is compiled from changes after the build.
        for edition in ("standard", "advanced"):
            with self.subTest(edition=edition):
                source = self.tree.sources[edition][0]
                source.write_text("// changed\n", encoding="utf-8")
                os.utime(source, (LATER, LATER))
                self.assertIn("%s changed after it was built" % source, self.refused(edition))
                os.utime(source, (OLD, OLD))
                self.assertIsNone(self.tree.check(edition))

    def test_a_change_to_what_cargo_builds_by_but_does_not_list_is_refused(self):
        for name in rust_release.WORKSPACE_INPUTS:
            with self.subTest(input=name):
                path = self.tree.workspaces["standard"] / name
                os.utime(path, (LATER, LATER))
                self.assertIn("%s changed after it was built" % path, self.refused())
                os.utime(path, (OLD, OLD))

    def test_a_launcher_without_its_cargo_record_is_refused(self):
        self.tree.exe("standard").with_suffix(".d").unlink()
        self.assertIn("there is no cargo record", self.refused())

    def test_a_record_that_is_another_binarys_is_refused(self):
        self.tree.record("standard", target=self.tree.exe("standard").with_name("car-harness.exe"))
        self.assertIn("is another binary's", self.refused())

    def test_a_record_that_cannot_be_read_or_names_nothing_is_refused(self):
        self.tree.exe("standard").with_suffix(".d").write_text("no rule here\n", encoding="utf-8")
        self.assertIn("cannot be read", self.refused())
        self.tree.record("standard", files=[])
        self.assertIn("names no source", self.refused())

    def test_a_launcher_built_from_another_checkout_is_refused(self):
        other = Path(self._scratch.name) / "another tree" / "rust" / "crates" / "car-bin" / "src" / "launcher.rs"
        Tree.write(other, "// theirs\n")
        self.tree.record("standard", files=[other] + self.tree.sources["standard"][1:])
        self.assertIn("it was built from %s, which is not in this tree" % other, self.refused())

    def test_a_source_that_is_gone_is_refused(self):
        self.tree.sources["standard"][1].unlink()
        self.assertIn("which it was built from, is gone", self.refused())

    def test_a_missing_launcher_is_refused_with_how_to_build_it(self):
        self.tree.exe("advanced").unlink()
        message = self.refused("advanced")
        self.assertTrue(message.startswith("missing "), message)

    def test_a_registry_crate_is_cargos_to_keep(self):
        registry = Path(self._scratch.name) / "cargo home"
        crate = registry / "registry" / "src" / "index" / "some-crate-1.0.0" / "src" / "lib.rs"
        Tree.write(crate, "// a dependency\n")
        os.utime(crate, (LATER, LATER))         # its time is cargo's, not this tree's
        self.tree.record("standard", files=self.tree.sources["standard"] + [crate])
        with unittest.mock.patch.dict(os.environ, {"CARGO_HOME": str(registry)}):
            self.assertIsNone(self.tree.check("standard"))
            crate.unlink()
            self.assertIn("which is not in this tree", self.refused())

    def test_the_record_reads_spaces_as_cargo_writes_them(self):
        target, files = rust_release.dep_info(self.tree.exe("standard").with_suffix(".d"))
        self.assertEqual(Path(target), self.tree.exe("standard"))
        self.assertEqual([Path(each) for each in files], self.tree.sources["standard"])
        self.assertIn(" ", str(self.tree.root))


class TheReleaseChecksWhatItTakesTests(unittest.TestCase):
    """stage_edition, as the release run calls it (nothing given in the builds' place), refuses before it stages."""

    def setUp(self):
        self._scratch = tempfile.TemporaryDirectory()
        self.addCleanup(self._scratch.cleanup)
        self.tree = Tree(Path(self._scratch.name))
        patches = (unittest.mock.patch.object(rust_release, "ROOT", self.tree.root),
                   unittest.mock.patch.object(rust_release, "WORKSPACES", dict(self.tree.workspaces)))
        for each in patches:
            each.start()
            self.addCleanup(each.stop)
        self.stage = Path(self._scratch.name) / "stage"

    def stale(self, edition: str) -> None:
        os.utime(self.tree.sources[edition][0], (LATER, LATER))

    def test_a_stale_mcp_launcher_stops_either_editions_release_before_anything_is_staged(self):
        self.stale("standard")
        for edition in ("standard", "advanced"):
            with self.subTest(edition=edition):
                with self.assertRaises(rust_release.NotThisTree) as caught:
                    rust_release.stage_edition(self.stage, edition, "1.2.3")
                self.assertIn(MCP, str(caught.exception))
                self.assertFalse(self.stage.exists())

    def test_a_stale_hook_launcher_stops_the_advanced_release_and_not_the_standard_one(self):
        self.stale("advanced")
        rust_release.check_launchers("standard")
        with self.assertRaises(rust_release.NotThisTree) as caught:
            rust_release.check_launchers("advanced")
        self.assertIn(HOOK, str(caught.exception))
        with self.assertRaises(rust_release.NotThisTree):
            rust_release.stage_edition(self.stage, "advanced", "1.2.3")
        self.assertFalse(self.stage.exists())

    def test_any_program_or_dll_built_before_its_source_changed_stops_the_release(self):
        shared = set(rust_release.LEGACY_BINARIES) | set(rust_release.LINK_BINARIES)
        self.assertEqual({(edition, name) for edition in rust_release.EDITIONS for name in rust_release.edition_binaries(edition)}
                         | {("standard", name) for name in shared}, set(Tree.TAKEN))
        for (edition, name), source in self.tree.others.items():
            os.utime(source, (LATER, LATER))
            for released in ("standard", "advanced"):
                with self.subTest(built=edition, name=name, released=released):
                    if released != edition and name not in shared:
                        rust_release.check_launchers(released)      # the other edition's own is not in this archive
                        continue
                    with self.assertRaises(rust_release.NotThisTree) as caught:
                        rust_release.stage_edition(self.stage, released, "1.2.3")
                    self.assertIn("%s is not this tree's cargo build: %s changed after it was built" % (
                        rust_release.built(edition) / name, source), str(caught.exception))
                    self.assertFalse(self.stage.exists())
            os.utime(source, (OLD, OLD))

    def test_launchers_given_in_the_builds_place_are_the_callers(self):
        # A stand-in (the archive tests') or a folder named on the command line is not a workspace's build.
        self.stale("standard")
        self.stale("advanced")
        given = Path(self._scratch.name) / "given"
        rust_release.check_launchers("standard", launcher=given / MCP)
        rust_release.check_launchers("standard", legacy=given)
        self.tree.others["standard", "python.exe"].unlink()
        rust_release.check_launchers("standard", legacy=given)
        rust_release.check_launchers("advanced", bins=given, legacy=given)
        with self.assertRaises(rust_release.NotThisTree):
            rust_release.check_launchers("advanced", legacy=given)       # the hook launcher is still the build's

    def test_both_windows_and_the_shared_host_must_be_current_before_staging(self):
        for edition in ("standard", "advanced"):
            for folder, name in ((edition, rust_release.WINDOW_EXES[edition]), ("standard", rust_release.HOST_EXE)):
                exe = rust_release.built(folder) / name
                source = self.tree.root / (name + ".rs")
                self.tree.write(source, "input")
                self.tree.write(exe, "binary")
                self.tree.write(exe.with_suffix(".d"), "%s: %s\n" % (_escaped(exe), _escaped(source)))
                os.utime(exe, (BUILT, BUILT))
                self.assertIsNone(rust_release.check_cargo_built(exe, rust_release.WORKSPACES[folder]))
                os.utime(source, (LATER, LATER))
                with self.subTest(edition=edition, name=name), self.assertRaises(rust_release.NotThisTree) as caught:
                    rust_release.stage_edition(self.stage, edition, "1.2.3")
                self.assertIn(name, str(caught.exception))
                self.assertIn("changed after", str(caught.exception))
                self.assertFalse(self.stage.exists())
                os.utime(source, (OLD, OLD))

    def test_the_release_names_both_launchers_and_their_workspaces(self):
        self.assertEqual(rust_release.CARGO_LAUNCHERS, {MCP: "standard", HOOK: "advanced"})
        self.assertEqual(rust_release.HOOK_LAUNCHER, "codex-auto-resume-hook.exe")


class TheBuildHereTests(unittest.TestCase):
    """Where cargo built both workspaces in this checkout, its launchers are this tree's - as long as nothing changed
    since (a source edited after the build is the refusal above, and the test says so instead of failing)."""

    def test_the_launchers_cargo_built_here_are_taken(self):
        for edition, name in (("standard", MCP), ("advanced", HOOK), ("standard", rust_release.HOST_EXE),
                              *rust_release.WINDOW_EXES.items()):
            with self.subTest(edition=edition):
                exe = rust_release.built(edition) / name
                if not exe.is_file():
                    self.skipTest("%s is not built here" % exe)
                if not exe.with_suffix(".d").is_file() and os.environ.get("GITHUB_ACTIONS") == "true":
                    # Taken from elsewhere, not built here: CI's rust-core lanes download the rust job's executables
                    # without cargo's records. That refusal is CargoRecordTests' (a launcher without its record); on
                    # a PC, where cargo built the launcher in this checkout, a missing record still fails here.
                    self.skipTest("%s was not built by cargo in this checkout (no %s)" % (exe, exe.with_suffix(".d").name))
                try:
                    rust_release.check_cargo_built(exe, rust_release.WORKSPACES[edition])
                except rust_release.NotThisTree as stale:
                    if "changed after it was built" in str(stale):
                        self.skipTest("a source changed after this checkout's build: %s" % stale)
                    raise


if __name__ == "__main__":
    unittest.main()
