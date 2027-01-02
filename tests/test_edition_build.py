"""Each edition's build: the standard one as it always was, the advanced one that and its own.

scripts/build/make_release.py builds either edition from the same code (v0.6.11, decision C1). These
build both in a temporary directory, with a stub runtime and stub executables standing in for
the ones a release downloads and compiles, and hold what the pair has to be:

* the standard archive is the same file whether the repository's src/advanced/ tree is there or not,
  because the standard build only ever adds and nothing it adds is under src/advanced/;
* each archive is named by its edition's template in scripts/release.json, the one file every
  bootstrap builds the name it downloads from, and each is staged in a directory of its own;
* each payload root holds exactly the two files every bootstrap requires there, and each archive
  every entry a bootstrap requires;
* the advanced archive is the standard one plus the package, the skill, a window of its own and
  one display name - which scripts/build/edition_audit.py, run on the pair, confirms.

And the installer and the bootstrap say which edition they install, by the one fact the product
reads itself, so the three cannot disagree about an installation.

Nothing here touches an installation, the registry or a real home: the builds write only into
their own temporary directories, and the two PowerShell functions are lifted out of the scripts
and run on folders made for them.
"""
from __future__ import annotations

import contextlib
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
import zipfile

ROOT = Path(__file__).resolve().parents[1]
_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)        # editions lives next to this file
_BUILD = str(ROOT / "scripts" / "build")
if _BUILD not in sys.path:
    sys.path.insert(0, _BUILD)

import editions  # noqa: E402
import edition_audit  # noqa: E402
import gui_stamp  # noqa: E402
import make_setup  # noqa: E402
import ref26  # noqa: E402
from codex_auto_resume import edition  # noqa: E402

BOOTSTRAP = ROOT / "scripts" / "bootstrap.ps1"
INSTALLER = ROOT / "src" / "setup" / "python" / "install.ps1"
import rust_release  # noqa: E402
POWERSHELL = (Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32"
              / "WindowsPowerShell" / "v1.0" / "powershell.exe")
# What stands in for what a release downloads and compiles. Each edition's window is its own.
STANDARD_WINDOW = b"MZ the standard window"
ADVANCED_WINDOW = b"MZ the advanced window"
LAUNCHER = b"MZ the MCP launcher"


def load_builder(name: str):
    """A fresh copy of make_release, so a test can point it at its own directories without
    reaching the one every other test imports."""
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / "build" / "make_release.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def window_inputs(root, edition, kind):
    """Use the same stamp reader and writer with the fixture's native sources.

    The real native release checks Cargo dep-info. The archive fixture has
    no compiler output, so hash the window inputs directly for this test.
    """
    if kind != "window":
        raise AssertionError(kind)
    files = ["scripts/build/rust_release.py", gui_stamp.ICON]
    for workspace in ["src/rust"] + (["src/advanced/rust"] if edition == "advanced" else []):
        files.extend([workspace + "/Cargo.toml", workspace + "/Cargo.lock"])
        trees = ["car-adv-window"] if workspace.startswith("src/advanced") else ["car-window", "car-installer", "car-ui"]
        for name in trees:
            crate = Path(root) / workspace / "crates" / name
            files.append((crate / "Cargo.toml").relative_to(root).as_posix())
            files.extend(f.relative_to(root).as_posix() for f in sorted((crate / "src").rglob("*")) if f.is_file())
    return files


def stand_in(builder, work: Path, root: Path = ROOT) -> None:
    """Point a builder at `root` for its sources and at `work` for everything it writes or reads
    that a release would download or compile: the runtime, the executables and the stages."""
    runtime = io.BytesIO()
    with zipfile.ZipFile(runtime, "w") as bundle:
        bundle.writestr("python.exe", b"MZ a stand-in interpreter")
        bundle.writestr("python313._pth", "python313.zip\n.\n")
    cache = work / "cache"
    cache.mkdir(parents=True, exist_ok=True)
    (cache / builder.PYTHON_ZIP).write_bytes(runtime.getvalue())
    built = work / "built"
    (built / "advanced").mkdir(parents=True, exist_ok=True)
    (built / builder.GUI_EXE).write_bytes(STANDARD_WINDOW)
    (built / "advanced" / builder.GUI_EXE).write_bytes(ADVANCED_WINDOW)
    # v0.6.27: the MCP launcher is car-bin's, from the standard Rust workspace's build (D18), not make_gui.ps1's.
    rust = work / "rust-release"
    rust.mkdir(parents=True, exist_ok=True)
    (rust / builder.MCP_EXE).write_bytes(LAUNCHER)
    builder.RUST_BUILT = rust
    with mock.patch.object(gui_stamp, "inputs", window_inputs):
        gui_stamp.write(built / builder.GUI_EXE, root, "standard", "window")
        if (root / "src/advanced/rust/crates/car-adv-window/Cargo.toml").is_file():
            gui_stamp.write(built / "advanced" / builder.GUI_EXE, root, "advanced", "window")
    builder.ROOT = root
    builder.CACHE = cache
    builder.BUILT = built
    builder.STAGES = work / "stage"
    builder.PYTHON_SHA256 = hashlib.sha256(runtime.getvalue()).hexdigest()
    # The stand-in interpreter cannot run the courier's start; the stage each build would check is recorded instead
    # (the check itself, under an interpreter that ignores the environment: tests/test_courier_start_build.py).
    builder.checked = []
    builder.check_courier_starts = lambda stage: builder.checked.append(Path(stage).name)
    # Nor can it be trimmed or asked to import anything: both are held under the real runtime and a stand-in of their
    # own (tests/test_release_size.py).
    builder.trim_runtime = lambda stage: []
    builder.check_trimmed_runtime = lambda stage, removed: None


def build(builder, edition_name: str, output: Path) -> Path:
    # The build puts its source tree on the path to validate the bundled data with; a copy's is
    # a temporary directory, and is taken off again rather than left for every later test.
    path = list(sys.path)
    try:
        with contextlib.redirect_stdout(io.StringIO()), mock.patch.object(gui_stamp, "inputs", window_inputs):
            builder.main(["--edition", edition_name, "--output", str(output)])
    finally:
        sys.path[:] = path
    return output / builder.archive_name(edition_name, builder.version())


def standard_sources(target: Path) -> Path:
    """What the standard build reads, copied as it is on disk, and nothing of advanced/. The Python package it packs is
    v0.6.26's, the last one that had it: this tree keeps the data beside it."""
    builder = load_builder("make_release_sources")
    ignored = shutil.ignore_patterns("__pycache__", "*.pyc")

    def skip(folder, names):
        skipped = ignored(folder, names)
        if Path(folder) == ROOT / "scripts":
            skipped.add("build")
        return skipped

    for tree in builder.APP_TREES:
        if (ROOT / tree).is_dir():
            shutil.copytree(ROOT / tree, target / tree, ignore=skip)
    for name in builder.APP_FILES:
        source = builder.APP_SOURCES.get(name, name)
        (target / source).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / source, target / source)
    shutil.copytree(ROOT / "src" / "setup" / "python", target / "src" / "setup" / "python")
    for name in window_inputs(ROOT, "standard", "window"):
        (target / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, target / name)
    published_package(target, "src/codex_auto_resume")
    return target


def published_package(target: Path, package: str) -> None:
    """v0.6.26's modules of `package` in a copy that holds this tree's data for it."""
    published = ref26.source(package)
    for module in sorted(published.rglob("*.py")):
        placed = target / package / module.relative_to(published)
        placed.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(module, placed)


def both_sources(target: Path) -> Path:
    """The same copy with src/advanced/ beside it: what the advanced build adds, and its window's inputs."""
    standard_sources(target)
    builder = load_builder("make_release_both_sources")
    for tree, _placed in builder.ADVANCED_TREES:
        shutil.copytree(ROOT / tree, target / tree, ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
    for name in window_inputs(ROOT, "advanced", "window"):
        (target / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, target / name)
    published_package(target, builder.ADVANCED_TREES[0][0])
    return target


def required_by_bootstrap() -> list:
    """The entries every bootstrap requires of an archive before it installs it (Test-Archive)."""
    text = BOOTSTRAP.read_text(encoding="utf-8")
    listed = re.search(r"\$required = @\((.*?)\)", text, re.S)
    assert listed, "Test-Archive has no $required list"
    return re.findall(r"'([^']+)'", listed.group(1))


class EditionBuildTests(unittest.TestCase):
    """Both editions built once, the standard one twice: from a copy of the repository's sources with src/advanced/ in
    it, and from a copy of what it reads with no src/advanced/ beside it."""

    @classmethod
    def setUpClass(cls):
        cls.work = Path(tempfile.mkdtemp(prefix="edition-build-"))
        cls.builder = load_builder("make_release_editions")
        stand_in(cls.builder, cls.work / "here", both_sources(cls.work / "with"))
        cls.standard = build(cls.builder, "standard", cls.work / "dist")
        cls.advanced = build(cls.builder, "advanced", cls.work / "dist")
        without = load_builder("make_release_without")
        stand_in(without, cls.work / "there", standard_sources(cls.work / "without"))
        compile_setup = without.build_setup

        def setup_around(archive, edition_name, release):
            """The setup program is compiled from this tree whatever the copy holds, for minutes: around the same archive
            byte for byte it is the one just made."""
            if archive.read_bytes() != cls.standard.read_bytes():
                return compile_setup(archive, edition_name, release)
            name = make_setup.setup_name(edition_name, release)
            return Path(shutil.copyfile(cls.standard.parent / name, archive.parent / name))
        without.build_setup = setup_around
        cls.without = build(without, "standard", cls.work / "dist-without")
        cls.ours = edition_audit.entries(cls.standard)
        cls.theirs = edition_audit.entries(cls.advanced)

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.work, ignore_errors=True)

    def test_the_standard_archive_does_not_depend_on_the_advanced_tree(self):
        """The by-construction proof, here: the same bytes with src/advanced/ beside the build and
        without it. scripts/build/edition_audit.py's (e) makes it again from the commit at release."""
        self.assertFalse((self.work / "without" / "src" / "advanced").exists())
        self.assertEqual(self.standard.read_bytes(), self.without.read_bytes())

    def test_each_archive_is_named_by_its_editions_template(self):
        templates = json.loads((ROOT / "scripts" / "release.json").read_text(encoding="utf-8"))
        release = self.builder.version()
        self.assertEqual(self.standard.name, templates["archive"].replace("{version}", release))
        self.assertEqual(self.advanced.name, templates["advanced"]["archive"].replace("{version}", release))
        for archive in (self.standard, self.advanced):
            with self.subTest(archive.name):
                sidecar = (archive.parent / (archive.name + ".sha256")).read_text(encoding="utf-8")
                self.assertEqual(sidecar, "%s  %s\n" % (hashlib.sha256(archive.read_bytes()).hexdigest(),
                                                         archive.name))

    def test_each_edition_is_staged_on_its_own(self):
        """Building the advanced edition after the standard one left the standard stage alone."""
        stages = self.work / "here" / "stage"
        self.assertEqual(sorted(path.name for path in stages.iterdir()), ["advanced", "standard"])
        self.assertTrue((stages / "standard" / "payload" / self.builder.GUI_EXE).is_file())
        self.assertFalse((stages / "standard" / "payload" / "app" / "src" / editions.PACKAGE).exists())

    def test_only_the_advanced_build_checks_its_courier_starts_and_before_it_writes_the_archive(self):
        self.assertEqual(self.builder.checked, ["advanced"])
        main = (ROOT / "scripts" / "build" / "make_release.py").read_text(encoding="utf-8")
        body = main[main.index("def main("):]
        self.assertLess(body.index("check_courier_starts(stage)"), body.index("write_archive("))

    def test_each_payload_root_holds_the_two_files_every_bootstrap_requires_there(self):
        for entries in (self.ours, self.theirs):
            root = {name for name in entries if re.fullmatch(r"payload/[^/]+", name)}
            self.assertEqual(root, {"payload/CodexAutoResumeSettings.exe", "payload/codex-auto-resume.ico"})

    def test_both_carry_every_entry_a_bootstrap_requires(self):
        required = required_by_bootstrap()
        self.assertGreater(len(required), 5)
        for label, entries in (("standard", self.ours), ("advanced", self.theirs)):
            with self.subTest(label):
                self.assertEqual([name for name in required if name not in entries], [])

    def test_the_advanced_archive_adds_the_package_and_the_skill_and_the_standard_neither(self):
        added = sorted(set(self.theirs) - set(self.ours))
        expected = []
        for tree, placed in self.builder.ADVANCED_TREES:
            for path in sorted((self.builder.ROOT / tree).rglob("*")):
                if path.is_file() and self.builder._wanted(path.relative_to(self.builder.ROOT)):
                    expected.append("payload/app/%s/%s" % (placed,
                                                           path.relative_to(self.builder.ROOT / tree).as_posix()))
        self.assertIn("payload/app/src/%s/plug.py" % editions.PACKAGE, expected)
        self.assertIn("payload/app/skills/%s/SKILL.md" % self.builder.ADVANCED_SKILL, expected)
        self.assertEqual(added, sorted(expected))
        for name in self.ours:
            self.assertNotIn(editions.PACKAGE, name)
            self.assertNotIn(self.builder.ADVANCED_SKILL, name)

    def test_the_manifests_differ_only_in_the_display_name(self):
        ours = json.loads(self.ours[edition_audit.MANIFEST])
        theirs = json.loads(self.theirs[edition_audit.MANIFEST])
        self.assertEqual((theirs["name"], theirs["version"]), (ours["name"], ours["version"]))
        self.assertEqual(ours["interface"]["displayName"], "Codex Auto Resume")
        self.assertEqual(theirs["interface"]["displayName"], "Codex Auto Resume Advanced")
        theirs["interface"]["displayName"] = ours["interface"]["displayName"]
        self.assertEqual(list(theirs.items()), list(ours.items()))

    def test_each_edition_ships_its_own_window_and_the_one_launcher(self):
        launcher = "payload/app/mcp/" + self.builder.MCP_EXE
        self.assertEqual(self.ours[edition_audit.WINDOW], STANDARD_WINDOW)
        self.assertEqual(self.theirs[edition_audit.WINDOW], ADVANCED_WINDOW)
        self.assertEqual((self.ours[launcher], self.theirs[launcher]), (LAUNCHER, LAUNCHER))

    def test_the_audit_finds_nothing_in_the_pair(self):
        """(a)-(d), (f) and (g) on the two archives this build made; (e) needs a commit to
        rebuild from and is held in tests/test_edition_audit.py."""
        tree = edition_audit.inventory()
        opened = edition_audit.expand(self.ours)
        # The one allowance more that v0.6.26's packages need, whose core looks for the advanced one by its name.
        allowed = mock.patch.dict(edition_audit.ALLOWED, {
            ("payload/app/src/codex_auto_resume/edition.py", edition_audit.PACKAGE): "v0.6.26's own"})
        allowed.start()
        self.addCleanup(allowed.stop)
        found = (edition_audit.check_paths(opened) + edition_audit.check_digests(opened, tree)
                 + edition_audit.check_names(opened, tree)[0]
                 + edition_audit.check_executables(self.ours, tree)
                 + edition_audit.check_binaries(opened)
                 + edition_audit.check_superset(self.ours, self.theirs))
        self.assertEqual(found, [])


class CommandLineTests(unittest.TestCase):
    def test_the_edition_is_one_of_the_two_and_standard_unless_said(self):
        builder = load_builder("make_release_arguments")
        self.assertEqual(builder.EDITIONS, ("standard", "advanced"))
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            builder.main(["--edition", "premium"])
        source = (ROOT / "scripts" / "build" / "make_release.py").read_text(encoding="utf-8")
        self.assertIn('default="standard"', source)

    def test_the_build_list_is_only_ever_added_to(self):
        """No tree the standard build copies is src/advanced/, and the advanced build adds its trees
        after the standard ones rather than choosing among them."""
        builder = load_builder("make_release_lists")
        self.assertNotIn("src/advanced", builder.APP_TREES)
        for tree, placed in builder.ADVANCED_TREES:
            with self.subTest(tree):
                self.assertTrue(tree.startswith("src/advanced/"))
                self.assertTrue((ROOT / tree).is_dir())
                self.assertTrue(placed.startswith(("src/", "skills/")))
        main = (ROOT / "scripts" / "build" / "make_release.py").read_text(encoding="utf-8")
        body = main[main.index("def main("):]
        self.assertLess(body.index("collect_app(stage)"), body.index("collect_advanced(stage)"))
        self.assertEqual(main.count("collect_advanced(stage)"), 1)


class WindowBuildScriptTests(unittest.TestCase):
    def setUp(self):
        self.script = Path(rust_release.__file__).read_text(encoding="utf-8")

    def test_it_takes_the_two_editions_and_builds_the_standard_one_unless_told(self):
        self.assertEqual(set(rust_release.EDITIONS), {"standard", "advanced"})
        self.assertIn('parser.add_argument("--edition", choices=EDITIONS, default="standard")', self.script)

    def test_the_overlay_is_read_only_for_the_advanced_window(self):
        build = self.script.split("def build(edition: str)", 1)[1].split("\ndef ", 1)[0]
        standard = build.index('standard_build(WORKSPACES["standard"])')
        guard = build.index('if edition == "standard":\n        return')
        overlay = build.index("workspace = WORKSPACES[edition]")
        self.assertLess(standard, guard)
        self.assertLess(guard, overlay)
        self.assertIn('host = host or built("standard") / HOST_EXE', self.script)
        self.assertNotIn("car-adv-window", (ROOT / "src/rust/Cargo.toml").read_text(encoding="utf-8"))

    def test_the_advanced_window_goes_where_the_release_build_takes_it(self):
        self.assertEqual(rust_release.built("advanced"), ROOT / "src/advanced/rust/target/release")
        self.assertEqual(rust_release.built("standard"), ROOT / "src/rust/target/release")
        self.assertEqual(rust_release.WINDOW_EXES, {"standard": "CodexAutoResumeSettings.exe",
                                                     "advanced": "CodexAutoResumeSettingsAdvanced.exe"})
        self.assertIn("window = window or built(edition) / WINDOW_EXES[edition]", self.script)
        self.assertIn("check_cargo_built(built(edition) / WINDOW_EXES[edition], WORKSPACES[edition])", self.script)

    def test_it_compiles_no_launcher_and_places_cargos_since_the_rust_build(self):
        self.assertIn('launcher = launcher or (legacy or built("standard")) / make_release.MCP_EXE', self.script)
        self.assertEqual(self.script.count("copy(launcher, stage, MCP_LAUNCHER)"), 1)
        self.assertNotIn("McpLauncher.cs", self.script)
        self.assertIn("cargo build --release --locked", self.script)


LIFT = r"""
$ErrorActionPreference = 'Stop'
$errors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile($env:CAR_SCRIPT, [ref]$null, [ref]$errors)
if ($errors -and $errors.Count) { throw 'the script does not parse' }
$found = $false
foreach ($node in $ast.FindAll({ param($n)
        $n -is [System.Management.Automation.Language.FunctionDefinitionAst] }, $true)) {
    if ($node.Name -eq 'Get-Edition') { Invoke-Expression $node.Extent.Text; $found = $true }
}
if (-not $found) { throw 'the script has no Get-Edition' }
foreach ($src in ($env:CAR_CASES -split '\|')) { Write-Output (Get-Edition -Src $src) }
"""


class EditionWordTests(unittest.TestCase):
    """The installer and the bootstrap say which edition they install, by the fact the product
    reads (src/codex_auto_resume/edition.py, name()): the package beside core, with its
    `__init__.py`."""

    @classmethod
    def setUpClass(cls):
        cls.work = Path(tempfile.mkdtemp(prefix="edition-word-"))
        cases = {"absent": [], "present": ["%s/__init__.py" % editions.PACKAGE],
                 # A directory of that name with no __init__.py is no package, and no edition.
                 "only_a_cache": ["%s/__pycache__/plug.cpython-313.pyc" % editions.PACKAGE],
                 "init_is_a_folder": ["%s/__init__.py/placeholder" % editions.PACKAGE],
                 # Python finds a package by its directory's own name, case and all.
                 "other_case": ["%s/__init__.py" % editions.PACKAGE.upper()]}
        cls.cases = {}
        for name, files in cases.items():
            src = cls.work / name / "src"
            (src / "codex_auto_resume").mkdir(parents=True)
            for relative in files:
                (src / relative).parent.mkdir(parents=True, exist_ok=True)
                (src / relative).write_text("# a stand-in\n", encoding="utf-8")
            cls.cases[name] = src

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.work, ignore_errors=True)

    def answers(self, script: Path) -> dict:
        done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-Command", LIFT],
                              capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=120,
                              env=dict(os.environ, CAR_SCRIPT=str(script),
                                       CAR_CASES="|".join(str(src) for src in self.cases.values())))
        self.assertEqual(done.returncode, 0, done.stderr[-2000:])
        return dict(zip(self.cases, done.stdout.split()))

    @unittest.skipUnless(POWERSHELL.is_file(), "needs Windows PowerShell")
    def test_the_bootstrap_the_installer_and_the_product_agree(self):
        product = {name: str(edition.name(src)) for name, src in self.cases.items()}
        self.assertEqual(product, {"absent": "standard", "present": "advanced",
                                   "only_a_cache": "standard", "init_is_a_folder": "standard",
                                   "other_case": "standard"})
        for script in (BOOTSTRAP, INSTALLER):
            with self.subTest(script.name):
                self.assertEqual(self.answers(script), product)

    def test_the_installer_says_it_before_anything_is_moved(self):
        text = INSTALLER.read_text(encoding="utf-8")
        read = text.index("$edition = Get-Edition -Src (Join-Path $Payload 'app\\src')")
        said = text.index("Write-Host ('edition: ' + $edition)")
        self.assertLess(text.index("if (-not (Test-Path -LiteralPath $Payload))"), read)
        self.assertLess(read, said)
        self.assertLess(said, text.index("$upgrade = Test-Path -LiteralPath $AppDir"))
        self.assertEqual(text.count(editions.PACKAGE), 1, "the package is spelled once, in Get-Edition")

    def test_the_bootstrap_says_it_before_it_asks_or_fetches_anything(self):
        """Once, as soon as the edition is settled - the one the run installs, checks over or
        asks about - and before github.com is asked, the repair branch is reached or anything
        is downloaded. A run refused for the other edition names the installed one instead."""
        text = BOOTSTRAP.read_text(encoding="utf-8")
        said = text.index("Write-Host ('edition: ' + $targetEdition)")
        self.assertLess(text.index("$plan = Resolve-Edition"), said)
        for later in ("Step 'Asking github.com", "$standing = $null", "Downloading v"):
            with self.subTest(later):
                self.assertLess(said, text.index(later))
        refused = text.index("Write-Host ('edition: ' + $installedEdition)")
        self.assertLess(refused, text.index("exit $ExitOtherEdition"))
        self.assertEqual(text.count("Write-Host ('edition: '"), 2)
        # Only the `update:` line is read by the window (src/gui/DashboardMaintenance.cs); this one is
        # a line of its own and changes none that is read.
        self.assertNotIn("update: edition", text)

    def test_the_bootstrap_spells_the_package_only_where_it_reads_an_edition(self):
        """In Get-Edition, for an installed tree, and in Test-Archive, for an archive not yet
        unpacked: the two places that tell one edition from the other."""
        text = BOOTSTRAP.read_text(encoding="utf-8")
        spans = []
        for name in ("Get-Edition", "Test-Archive"):
            first = text.index("function %s {" % name)
            spans.append((first, text.index("\n}\n", first)))
        places = [match.start() for match in re.finditer(re.escape(editions.PACKAGE), text)]
        self.assertEqual(len(places), 2)
        for place in places:
            self.assertTrue(any(first < place < last for first, last in spans), text[place - 80:place])


if __name__ == "__main__":
    unittest.main()
