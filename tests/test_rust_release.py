"""The Rust-shaped release archive (scripts/build/rust_release.py, seat S8.1), held on archives built here from stand-ins.

What a Rust release may never lose (D9): every published updater takes it - by the compatibility entry (each tag's
Test-Archive accepts it: payload/runtime/python.exe and the content-free stubs) or by the setup handover (v0.6.26's
Read-SetupHandover and Resolve-SetupProgram) - its standard archive holds nothing of the advanced edition, and
the same inputs give the same bytes.

The archives here are built from the tree with stand-in executables (small PE images of the right subsystem), so
nothing needs the Rust toolchain or the C# compiler; the real archives are built and checked the same way by the
scripts themselves. Nothing here reaches the network, an installation or the registry:
every build step writes into a temporary folder, and the bootstraps run only their own function definitions.
"""
from __future__ import annotations

import contextlib
import dataclasses
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
import zipfile

ROOT = Path(__file__).resolve().parents[1]
_BUILD = str(ROOT / "scripts" / "build")
if _BUILD not in sys.path:
    sys.path.insert(0, _BUILD)

import languages  # noqa: E402
import legacy_bootstraps as legacy  # noqa: E402
import make_release  # noqa: E402
import rust_edition_audit  # noqa: E402
import rust_legacy_bootstraps  # noqa: E402
import rust_release  # noqa: E402

# Where the archives and setup programs built here are: rust.yml's package job's, or the ones a release is about to publish
# (tests/release_proofs.py names their folder).
DIST = Path(os.environ.get("CAR_RELEASE_DIST") or rust_release.OUT)
# Later than every tag, so every published bootstrap is one that could update to it.
VERSION = "9.9.9"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def pe(subsystem: int, dll: bool = False, filler: bytes = b"") -> bytes:
    """The smallest image `rust_release.subsystem` and v0.6.26's Resolve-SetupProgram read as a Windows program."""
    image = bytearray(512)
    image[0:2] = b"MZ"
    image[60:64] = (64).to_bytes(4, "little")
    image[64:68] = b"PE\0\0"
    image[64 + 22:64 + 24] = (0x0002 | (0x2000 if dll else 0)).to_bytes(2, "little")
    image[64 + 92:64 + 94] = subsystem.to_bytes(2, "little")
    return bytes(image) + filler


def pe_importing(subsystem: int, dlls=(), delayed=(), dll: bool = False) -> bytes:
    """A PE32+ image of `subsystem` whose import table names `dlls` and whose delay-load table names `delayed`: one
    section at RVA 0x1000 (file offset 0x200) holding both tables and the names (seat crtfix)."""
    image = bytearray(pe(subsystem, dll=dll))
    optional = 64 + 24
    image[64 + 4:64 + 6] = (0x8664).to_bytes(2, "little")
    image[64 + 6:64 + 8] = (1).to_bytes(2, "little")
    image[64 + 20:64 + 22] = (240).to_bytes(2, "little")
    image[optional:optional + 2] = (0x20B).to_bytes(2, "little")
    image[optional + 108:optional + 112] = (16).to_bytes(4, "little")
    base, raw = 0x1000, 0x200
    imports_at = 0
    delayed_at = 20 * (len(dlls) + 1)
    names_at = delayed_at + 32 * (len(delayed) + 1)
    body, names = bytearray(names_at), bytearray()
    for index, name in enumerate(dlls):
        body[20 * index + 12:20 * index + 16] = (base + names_at + len(names)).to_bytes(4, "little")
        names += name.encode("ascii") + b"\0"
    for index, name in enumerate(delayed):
        at = delayed_at + 32 * index
        body[at:at + 4] = (1).to_bytes(4, "little")
        body[at + 4:at + 8] = (base + names_at + len(names)).to_bytes(4, "little")
        names += name.encode("ascii") + b"\0"
    body += names
    directories = optional + 112
    if dlls:
        image[directories + 8:directories + 12] = (base + imports_at).to_bytes(4, "little")
        image[directories + 12:directories + 16] = (20 * (len(dlls) + 1)).to_bytes(4, "little")
    if delayed:
        image[directories + 8 * 13:directories + 8 * 13 + 4] = (base + delayed_at).to_bytes(4, "little")
        image[directories + 8 * 13 + 4:directories + 8 * 13 + 8] = (32 * (len(delayed) + 1)).to_bytes(4, "little")
    section = optional + 240
    image[section:section + 8] = b".idata\0\0"
    for start, value in ((8, len(body)), (12, base), (16, len(body)), (20, raw)):
        image[section + start:section + start + 4] = value.to_bytes(4, "little")
    return bytes(image[:raw]) + bytes(body)


def stand_ins(folder: Path, edition: str, extra: dict | None = None) -> dict:
    """Stand-in binaries for one edition: the private inputs to stage_edition. `extra` maps a file name to bytes put at its end."""
    extra = extra or {}
    bins, legacy_bins = folder / ("bins-" + edition), folder / "legacy"
    bins.mkdir(parents=True, exist_ok=True)
    legacy_bins.mkdir(parents=True, exist_ok=True)
    tag = edition.encode("ascii")
    files = {bins / "codex-auto-resume.exe": pe(3, filler=b"core " + tag),
             bins / "codex-auto-resume-setup.exe": pe(2, filler=b"setup " + tag),
             bins / "car_core.dll": pe(2, dll=True, filler=b"dll " + tag),
             bins / "codex-auto-resume-measure.exe": pe(2, filler=b"measure " + tag),
             legacy_bins / "python.exe": pe(3, filler=b"car-legacy console"),
             legacy_bins / "pythonw.exe": pe(2, filler=b"car-legacy windowless"),
             legacy_bins / "codex-auto-resume-link.exe": pe(2, filler=b"link handler"),
             folder / ("window-" + edition + ".exe"): pe(2, filler=b"window " + tag),
             folder / "launcher.exe": pe(3, filler=b"launcher"),
             folder / "host.exe": pe(2, filler=b"watcher host")}
    for path, data in files.items():
        path.write_bytes(data + extra.get(path.name, b""))
    return {"bins": bins, "legacy": legacy_bins, "window": folder / ("window-" + edition + ".exe"),
            "launcher": folder / "launcher.exe", "host": folder / "host.exe"}


def build(folder: Path, edition: str, version: str = VERSION, extra: dict | None = None, after=None) -> Path:
    """One edition's archive in folder/dist; `after(stage)` may change the stage before it is packed."""
    given = stand_ins(folder / "in", edition, extra)
    stage = rust_release.stage_edition(folder / ("stage-" + edition), edition, version, bins=given["bins"],
                                       legacy=given["legacy"], window=given["window"], launcher=given["launcher"], host=given["host"])
    if after:
        after(stage)
    return make_release.write_archive(stage, folder / "dist" / rust_release.archive_name(edition, version))


# The two clean archives, built once for the module (CI-SPEED-PLAN #21: four classes each built the same pair, eight
# clean builds where two do): every class that only reads them shares them; a test that changes a stage builds its own.
# They are read-only files in a folder nothing else writes into, removed by tearDownModule.
CLEAN = {}


def clean_archives() -> tuple:
    """(standard, advanced): the clean archives of this module, built on first use."""
    if not CLEAN:
        work = tempfile.TemporaryDirectory(prefix="car-rust-release-clean-")
        folder = Path(work.name)
        built = (build(folder, "standard"), build(folder, "advanced"))
        for archive in built:
            os.chmod(archive, stat.S_IREAD)
        CLEAN.update(work=work, archives=built)
    return CLEAN["archives"]


def tearDownModule():
    work = CLEAN.pop("work", None)
    CLEAN.clear()
    if work is not None:
        for archive in Path(work.name).rglob("*.zip"):
            os.chmod(archive, stat.S_IREAD | stat.S_IWRITE)
        work.cleanup()


def names(archive: Path) -> list:
    with zipfile.ZipFile(archive) as bundle:
        return bundle.namelist()


def read(archive: Path, entry: str) -> bytes:
    with zipfile.ZipFile(archive) as bundle:
        return bundle.read(entry)


def required_entries() -> set:
    """Every entry any published Test-Archive requires, from each tag's own list (git, not the working tree)."""
    import re
    found = set()
    for tag in legacy.published(ROOT, VERSION):
        text = legacy.lift(ROOT, tag).script.decode("utf-8", "replace")
        listed = re.search(r"\$required = @\((.*?)\)", text, re.S)
        found |= set(re.findall(r"'([^']+)'", listed.group(1)))
    return found


def tags_present() -> bool:
    try:
        return bool(legacy.published(ROOT, VERSION))
    except SystemExit:
        return False


class CheckedArchiveTests(unittest.TestCase):
    def test_loss_of_a_watcher_file_after_staging_cannot_publish_a_partial_zip(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            stage = rust_release.stage_edition(root / "stage", "standard", VERSION,
                                                **stand_ins(root / "in", "standard"))
            target = root / "out" / "release.zip"
            rust_release.write_checked_archive(stage, target, "standard")
            complete = target.read_bytes()
            for entry in (rust_release.HOST, rust_release.EDITION_BINARIES["car_core.dll"]):
                file = stage / entry
                contents = file.read_bytes()
                file.unlink()
                with self.assertRaisesRegex(SystemExit, "missing or empty"):
                    rust_release.write_checked_archive(stage, target, "standard")
                self.assertEqual(target.read_bytes(), complete)
                file.write_bytes(b"")
                with self.assertRaisesRegex(SystemExit, "missing or empty"):
                    rust_release.write_checked_archive(stage, target, "standard")
                self.assertEqual(target.read_bytes(), complete)
                file.write_bytes(contents)


class NamedStageTests(unittest.TestCase):
    """--stage names a folder that may hold somebody's files: a run stages inside it and removes nothing it did not make."""

    def test_what_a_named_stage_folder_held_is_there_after_a_failed_run_and_the_next_one(self):
        with tempfile.TemporaryDirectory(prefix="car-rust-release-") as work:
            work = Path(work)
            theirs = work / "stage" / "payload" / "notes.txt"
            theirs.parent.mkdir(parents=True)
            theirs.write_text("mine", encoding="utf-8")
            given = stand_ins(work / "in", "standard")
            staged, real = [], rust_release.stage_edition

            def stage_edition(stage, edition, release, **_ours):
                staged.append(stage)
                return real(stage, edition, release, bins=given["bins"], legacy=given["legacy"], window=given["window"],
                            launcher=given["launcher"], host=given["host"])

            run = ["--stage", str(work / "stage"), "--output", str(work / "out"), "--version", VERSION]
            core = given["bins"] / "car_core.dll"
            image = core.read_bytes()
            with unittest.mock.patch.object(rust_release, "stage_edition", stage_edition), \
                    contextlib.redirect_stdout(io.StringIO()) as said:
                core.unlink()
                with self.assertRaises((SystemExit, OSError)):
                    rust_release.main(run)
                self.assertEqual(theirs.read_text(encoding="utf-8"), "mine")
                core.write_bytes(image)
                self.assertEqual(rust_release.main(run), 0)
            self.assertEqual(theirs.read_text(encoding="utf-8"), "mine")
            self.assertEqual({stage.parent for stage in staged}, {work / "stage"})
            self.assertEqual(len(set(staged)), 2)
            self.assertIn(str(staged[1]), said.getvalue())


class LowestWindowsTests(unittest.TestCase):
    """What is said of the Windows it needs is what its programs need: icuuc.dll came with Windows 10 version 1703."""

    def test_the_lowest_windows_named_is_the_first_with_every_dll_the_setup_program_loads(self):
        import winget_manifests
        late = (ROOT / "src/rust/crates/car-installer/build.rs").read_text(encoding="utf-8")
        self.assertIn('"icuuc.dll"', late, "no longer loaded: the lowest Windows may be an earlier one")
        self.assertIn("icuuc.dll", rust_release.SYSTEM_DLLS)
        release = {"owner": "ExampleUser", "repo": "example", "setup": {}, "setup_asset": {}}
        release = json.loads((ROOT / "scripts" / "release.json").read_text(encoding="utf-8")) | release
        for edition in rust_release.EDITIONS:
            with unittest.mock.patch.object(winget_manifests, "installer_url", lambda *_: "https://example.invalid/x.exe"):
                made = winget_manifests.installer_manifest(release, edition, VERSION, "0" * 64)
            self.assertEqual(made["MinimumOSVersion"], "10.0.15063.0")
        english = ["src/setup/python/README.txt", "README.md", "docs/GUIDE.md"]
        korean = [name for name in ("README.ko.md", "docs/GUIDE.ko.md") if (ROOT / name).is_file()]
        if languages.generated_ko_branch():  # there the pages of these names are the Korean ones
            english, korean = english[:1], english[1:]
        for said, pages in (("version 1703 or later", english), ("버전 1703 이상", korean)):
            for name in pages:
                self.assertIn(said, (ROOT / name).read_text(encoding="utf-8"), name)


class LayoutTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.standard, cls.advanced = clean_archives()

    def test_the_marker_is_the_one_bridge_md_describes_at_the_archive_root(self):
        for archive, edition in ((self.standard, "standard"), (self.advanced, "advanced")):
            listed = [name for name in names(archive) if name.lower().endswith("setup-handover.json")]
            self.assertEqual(listed, ["setup-handover.json"])
            said = json.loads(read(archive, "setup-handover.json"))
            self.assertEqual(said, {"format": "codex-auto-resume/setup-handover/1", "version": VERSION,
                                    "edition": edition, "setup": "payload/app/bin/codex-auto-resume-setup.exe"})
            self.assertIn(said["setup"], names(archive))
            self.assertLessEqual(len(read(archive, "setup-handover.json")), 65536)

    def test_every_carried_catalog_is_the_one_compiled_into_the_windows(self):
        catalogs = ROOT / "src/rust/crates/car-words/locales"
        for archive in (self.standard, self.advanced):
            with zipfile.ZipFile(archive) as bundle:
                for catalog in catalogs.glob("*.json"):
                    self.assertEqual(bundle.read("payload/app/src/codex_auto_resume/locales/" + catalog.name),
                                     catalog.read_bytes(), catalog.name)

    def test_the_payload_root_holds_the_window_and_its_icon_alone(self):
        for archive in (self.standard, self.advanced):
            root = sorted(name for name in names(archive) if name.count("/") == 1 and name.startswith("payload/"))
            self.assertEqual(root, ["payload/CodexAutoResumeSettings.exe", "payload/codex-auto-resume.ico"])

    def test_every_entry_this_trees_test_archive_requires_is_there(self):
        import re
        listed = re.search(r"\$required = @\((.*?)\)", (ROOT / "scripts" / "bootstrap.ps1").read_text(encoding="utf-8"),
                           re.S)
        for archive in (self.standard, self.advanced):
            for entry in re.findall(r"'([^']+)'", listed.group(1)):
                self.assertIn(entry, names(archive))

    @unittest.skipUnless(tags_present(), "no tag from v0.5.2 in this checkout")
    def test_every_entry_any_published_test_archive_requires_is_there(self):
        wanted = required_entries()
        self.assertIn("payload/runtime/python.exe", wanted)
        for archive in (self.standard, self.advanced):
            self.assertEqual(wanted - set(names(archive)), set())

    def test_the_only_python_files_are_the_content_free_stubs(self):
        stubs = set(rust_release.STUBS)
        self.assertEqual({name for name in names(self.standard) if name.endswith(".py")}, stubs)
        self.assertEqual({name for name in names(self.advanced) if name.endswith(".py")},
                         stubs | {rust_release.ADVANCED_STUB[0]})
        for entry in stubs:
            self.assertEqual(read(self.standard, entry), read(self.advanced, entry))
            self.assertTrue(all(line.startswith("#") for line in read(self.standard, entry).decode().splitlines()))
        self.assertTrue(read(self.advanced, rust_release.ADVANCED_STUB[0]).startswith(b"# ADVANCED-EDITION-CODE"))

    def test_car_legacy_is_the_same_in_both_editions_and_the_runtime_holds_nothing_else(self):
        for archive in (self.standard, self.advanced):
            runtime = sorted(name for name in names(archive) if name.startswith("payload/runtime/"))
            self.assertEqual(runtime, ["payload/runtime/python.exe", "payload/runtime/pythonw.exe"])
        for entry in ("payload/runtime/python.exe", "payload/runtime/pythonw.exe"):
            self.assertEqual(read(self.standard, entry), read(self.advanced, entry))

    def test_the_link_program_is_in_both_archives_the_same_and_windowless(self):
        """Seat instfix note 3 (Integration 15): setup names app/bin/codex-auto-resume-link.exe as the link handler
        where it is there, so both archives carry it - the standard workspace's one file, a Windows program."""
        self.assertEqual(rust_release.LINK, "payload/app/bin/codex-auto-resume-link.exe")
        self.assertIn(rust_release.LINK, rust_release.RUST_BUILT)
        self.assertIn(rust_release.LINK, rust_release.BINARIES)
        for archive in (self.standard, self.advanced):
            self.assertIn(rust_release.LINK, names(archive))
            self.assertEqual(rust_release.subsystem(read(archive, rust_release.LINK)), 2)
        self.assertEqual(read(self.standard, rust_release.LINK), read(self.advanced, rust_release.LINK))

    def test_the_manifest_is_this_product_at_the_version_built(self):
        manifest = json.loads(read(self.standard, "payload/app/.codex-plugin/plugin.json"))
        self.assertEqual((manifest["name"], manifest["version"], manifest["mcpServers"]),
                         ("codex-auto-resume", VERSION, "./.mcp.json"))

    def test_a_program_of_the_wrong_subsystem_stops_the_build(self):
        with tempfile.TemporaryDirectory(prefix="car-rust-release-") as work:
            given = stand_ins(Path(work), "standard")
            (given["bins"] / "codex-auto-resume-setup.exe").write_bytes(pe(3))
            with self.assertRaisesRegex(SystemExit, "codex-auto-resume-setup.exe is of subsystem 3, not 2"):
                rust_release.stage_edition(Path(work) / "stage", "standard", VERSION, bins=given["bins"],
                                           legacy=given["legacy"], window=given["window"], launcher=given["launcher"], host=given["host"])

    def test_a_console_link_program_or_a_windowless_mcp_launcher_stops_the_build(self):
        """The link handler is started by the shell (a console one opens a window), the MCP launcher by Codex, which
        reads its streams: each is held to its subsystem in the archive, whichever folder it came from."""
        for name, image, said in (("codex-auto-resume-link.exe", pe(3), "codex-auto-resume-link.exe is of subsystem 3, not 2"),
                                  ("launcher.exe", pe(2), "codex-auto-resume-mcp.exe is of subsystem 2, not 3")):
            with self.subTest(name), tempfile.TemporaryDirectory(prefix="car-rust-release-") as work:
                given = stand_ins(Path(work), "standard")
                place = given["launcher"] if name == "launcher.exe" else given["legacy"] / name
                place.write_bytes(image)
                with self.assertRaisesRegex(SystemExit, said):
                    rust_release.stage_edition(Path(work) / "stage", "standard", VERSION, bins=given["bins"],
                                               legacy=given["legacy"], window=given["window"], launcher=given["launcher"],
                                               host=given["host"])

    def test_a_proof_registry_build_of_any_rust_binary_stops_the_build(self):
        """Seat instfix H1 (Integration 15): the installer proofs' core, whose registry is a scratch hive
        (car-proof-registry-build), never reaches an archive - planted in each cargo-built binary in turn."""
        self.assertEqual(rust_release.PROOF_REGISTRY, b"car-proof-registry-build")
        for edition, name in (("standard", "codex-auto-resume.exe"), ("standard", "codex-auto-resume-setup.exe"),
                              ("standard", "car_core.dll"), ("advanced", "codex-auto-resume-measure.exe"),
                              ("standard", "python.exe"), ("standard", "pythonw.exe"),
                              ("standard", "codex-auto-resume-link.exe"), ("standard", "launcher.exe"),
                              ("standard", "window-standard.exe"), ("advanced", "window-advanced.exe"),
                              ("standard", "host.exe")):
            with self.subTest(name), tempfile.TemporaryDirectory(prefix="car-rust-release-") as work:
                given = stand_ins(Path(work), edition)
                place = {given[k].name: given[k] for k in ("launcher", "host", "window")}.get(name) or next(
                    folder / name for folder in (given["bins"], given["legacy"]) if (folder / name).is_file())
                place.write_bytes(place.read_bytes() + b"\0" + rust_release.PROOF_REGISTRY + b"\0")
                with self.assertRaisesRegex(SystemExit, r"the installer proofs' build \(car-proof-registry-build\)"):
                    rust_release.stage_edition(Path(work) / "stage", edition, VERSION, bins=given["bins"],
                                               legacy=given["legacy"], window=given["window"], launcher=given["launcher"],
                                               host=given["host"])

    def test_a_program_built_for_the_soak_stops_the_build(self):
        """The soak's host hides its icon from the person, and its core writes numbers where a variable says."""
        for name in ("host.exe", "car_core.dll"):
            with self.subTest(name), tempfile.TemporaryDirectory(prefix="car-rust-release-") as work:
                given = stand_ins(Path(work), "standard", {name: b"\0CAR_SOAK_KEEP_ICONS\0"})
                with self.assertRaisesRegex(SystemExit, "the soak's build"):
                    rust_release.stage_edition(Path(work) / "stage", "standard", VERSION, **given)

    def test_a_core_with_the_test_forward_that_is_not_the_stub_stops_the_build(self):
        """Review 9, note 8: the installer proofs' forward (CODEX_AUTO_RESUME_TEST_CORE) never reaches a release."""
        with tempfile.TemporaryDirectory(prefix="car-rust-release-") as work:
            given = stand_ins(Path(work), "standard")
            core = given["bins"] / "codex-auto-resume.exe"
            core.write_bytes(core.read_bytes() + rust_release.TEST_HOOK)
            with self.assertRaisesRegex(SystemExit, "carries the installer proofs' test forward"):
                rust_release.stage_edition(Path(work) / "stage", "standard", VERSION, bins=given["bins"],
                                           legacy=given["legacy"], window=given["window"], launcher=given["launcher"], host=given["host"])
            # The stub core may carry it: it is never a release.
            core.write_bytes(core.read_bytes() + rust_release.STUB_CORE)
            rust_release.stage_edition(Path(work) / "stage", "standard", VERSION, bins=given["bins"],
                                       legacy=given["legacy"], window=given["window"], launcher=given["launcher"], host=given["host"])

    def test_the_same_inputs_give_the_same_bytes_in_another_folder(self):
        with tempfile.TemporaryDirectory(prefix="car-rust-release-again-") as work:
            again = build(Path(work) / "elsewhere", "standard")
            self.assertEqual(again.read_bytes(), self.standard.read_bytes())

    def test_the_installer_is_the_rust_payloads_and_parses(self):
        # S8.2's installer, as the tree has it; it is run only with its reach outside the home stood in
        # (tests/test_rust_install.py): run whole here it would look for this PC's Codex.
        for archive in (self.standard, self.advanced):
            self.assertEqual(read(archive, "install/install.ps1"), rust_release.INSTALLER.read_bytes())
        check = ("$errors = $null; $null = [System.Management.Automation.Language.Parser]::ParseFile($env:CAR_SCRIPT, "
                 "[ref]$null, [ref]$errors); if ($errors -and $errors.Count) { $errors | ForEach-Object { $_.Message }; "
                 "exit 1 }")
        done = subprocess.run([str(legacy.POWERSHELL), "-NoProfile", "-NonInteractive", "-Command", check],
                              capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=120,
                              creationflags=NO_WINDOW, stdin=subprocess.DEVNULL,
                              env=dict(os.environ, CAR_SCRIPT=str(rust_release.INSTALLER)))
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)


@unittest.skipUnless(legacy.POWERSHELL.is_file(), "the published bootstraps are Windows PowerShell")
@unittest.skipUnless(tags_present(), "no tag from v0.5.2 in this checkout")
class PublishedUpdaterTests(unittest.TestCase):
    """D9's proof: every published bootstrap takes both Rust-shaped archives, and the ways it would refuse one are
    caught."""

    @classmethod
    def setUpClass(cls):
        cls.standard, cls.advanced = clean_archives()
        cls.dist = cls.standard.parent

    def bridge(self):
        """A bootstrap that knows the handover: a tag's from v0.6.26, else this checkout's dev branch, else none."""
        for tag in reversed(legacy.published(ROOT, VERSION)):
            bootstrap = legacy.lift(ROOT, tag)
            if rust_legacy_bootstraps.knows_handover(bootstrap):
                return bootstrap
        try:
            bootstrap = rust_legacy_bootstraps.lift_ref("dev")
        except SystemExit:
            return None
        return bootstrap if rust_legacy_bootstraps.knows_handover(bootstrap) else None

    def test_every_published_bootstrap_takes_both_archives(self):
        bridge = self.bridge()
        # Stand-in binaries cannot run: (c) is EntryRunTests', on the cargo build.
        found, means = rust_legacy_bootstraps.run(self.dist, VERSION, entry=False)
        self.assertEqual(found, [])
        self.assertEqual(set(means), set(legacy.published(ROOT, VERSION)))
        if bridge is not None:
            self.assertEqual(rust_legacy_bootstraps.check_handover([bridge], VERSION, self.standard, self.advanced), [])

    def test_an_archive_without_a_stub_is_refused_by_the_compatibility_entry(self):
        def drop(stage):
            (stage / "payload" / "app" / "scripts" / "plugin_setup.py").unlink()
        with tempfile.TemporaryDirectory(prefix="car-rust-legacy-") as work:
            broken = build(Path(work), "standard", after=drop)
            # The newest tag: v0.5.2's list, the first, did not name plugin_setup.py yet.
            newest = legacy.lift(ROOT, legacy.published(ROOT, VERSION)[-1])
            found = legacy.check([newest], VERSION, broken, self.advanced)
        self.assertEqual(len(found), 1)
        self.assertIn("payload/app/scripts/plugin_setup.py", found[0])

    def test_a_marker_for_the_other_edition_or_a_console_setup_is_refused_by_the_handover(self):
        bridge = self.bridge()
        if bridge is None:
            self.skipTest("no bootstrap of v0.6.26 (tag or dev branch) in this checkout")

        def other_edition(stage):
            (stage / "setup-handover.json").write_bytes(rust_release.marker("advanced", VERSION))
        with tempfile.TemporaryDirectory(prefix="car-rust-legacy-") as work:
            wrong = build(Path(work) / "edition", "standard", after=other_edition)
            console = build(Path(work) / "console", "standard",
                            after=lambda stage: (stage / rust_release.SETUP).write_bytes(pe(3)))
            found = rust_legacy_bootstraps.check_handover([bridge], VERSION, wrong, self.advanced)
            self.assertEqual(len(found), 1)
            self.assertIn("for the advanced edition, not the standard one", found[0])
            found = rust_legacy_bootstraps.check_handover([bridge], VERSION, console, self.advanced)
            self.assertEqual(len(found), 1)
            self.assertIn("is not a Windows program", found[0])


class EntryRunTests(unittest.TestCase):
    """(c) of the bootstrap proof on the cargo build: each published bootstrap's own runtime\\python.exe lines, run by
    its own Invoke-InstalledSetup (or its repair branch's call operator), reach the core through car-legacy."""

    @classmethod
    def setUpClass(cls):
        release = ROOT / "src" / "rust" / "target" / "release"
        # The stub core (car-core-proof.exe), as the release proof's own entry run takes it (entry_from_archive): since
        # codex-auto-resume.exe is the real core, its setup and the rest would write this PC's HKCU (the Run value, the
        # AUMID, the link handler), which no scratch profile redirects - and it answers them, so no line reads REACHED.
        cls.legacy, cls.core = release / "python.exe", release / rust_legacy_bootstraps.PROOF_CORE
        if not (cls.legacy.is_file() and cls.core.is_file()):
            raise unittest.SkipTest("not built: cargo build --release --manifest-path src/rust/Cargo.toml")
        if not tags_present():
            raise unittest.SkipTest("no published tag in this checkout")
        cls.bootstraps = [legacy.lift(ROOT, tag) for tag in legacy.published(ROOT, VERSION)]
        # And this tree's own, which has no tag yet: v0.6.29-beta.4's was first asked by its own release run.
        cls.bootstraps.append(legacy.Bootstrap("this tree", (ROOT / "scripts/bootstrap.ps1").read_bytes(),
                                               (ROOT / "scripts/release.json").read_bytes()))

    def test_every_bootstrap_line_reaches_the_core(self):
        self.assertEqual(rust_legacy_bootstraps.check_entry(self.bootstraps, self.legacy, self.core), [])

    def test_a_refusing_entry_is_found(self):
        # car-legacy given as the core too refuses every line handed to it (it is not in a runtime folder): code 2.
        found = rust_legacy_bootstraps.check_entry(self.bootstraps[-1:], self.legacy, self.legacy)
        self.assertTrue(found and all("refused by car-legacy" in line for line in found), found)


_TREE = []


def advanced_tree():
    """The repository's advanced tree as the audit reads it, once for the module."""
    if not _TREE:
        _TREE.append(rust_edition_audit.inventory(ROOT))
    return _TREE[0]


class AuditTests(unittest.TestCase):
    """The edition audit over the Rust payload: nothing of the advanced edition in the standard archive, the
    allowances only where the Python audit makes the same one."""

    @classmethod
    def setUpClass(cls):
        cls.work = tempfile.TemporaryDirectory(prefix="car-rust-audit-")
        cls.folder = Path(cls.work.name)
        cls.standard, cls.advanced = clean_archives()
        cls.tree = advanced_tree()
        cls.core = rust_edition_audit.core(ROOT)
        # The advanced window's literals the standard product does not declare (with a space, so no plain word): what
        # a leak would carry. Read from the sources, as the audit reads them.
        spaced = sorted(literal for literal in cls.tree.literals
                        if literal.isascii() and " " in literal.strip() and not rust_edition_audit.plain_word(literal))
        spaced = spaced[::max(1, len(spaced) // 200)]      # enough of them: each is looked for in every locked crate
        ours = cls.core.rust_all(spaced)
        cls.leaks = [literal for literal in spaced if literal not in ours]

    @classmethod
    def tearDownClass(cls):
        cls.work.cleanup()

    def test_the_clean_archives_pass(self):
        found, used = rust_edition_audit.run(self.standard, self.advanced, VERSION, rebuild=False, tree=self.tree)
        self.assertEqual(found, [])
        self.assertIn(("payload/app/scripts/bootstrap.ps1", rust_edition_audit.audit.PACKAGE), used)
        self.assertLessEqual(used, set(rust_edition_audit.audit.ALLOWED) | set(rust_edition_audit.RUST_EXECUTABLE_ALLOWED))

    def test_each_allowance_is_one_the_python_audit_makes(self):
        audit = rust_edition_audit.audit
        for (entry, name), reason in rust_edition_audit.RUST_EXECUTABLE_ALLOWED.items():
            self.assertEqual(name, audit.PACKAGE, entry)
            self.assertTrue(reason.endswith((audit.INSTALLER_WINDOW, rust_edition_audit.EDITION_LOOK)), entry)
        self.assertNotIn("payload/runtime/python.exe", {entry for entry, _ in rust_edition_audit.RUST_EXECUTABLE_ALLOWED})

    def test_the_package_name_is_allowed_in_the_core_and_found_in_car_legacy(self):
        package = rust_edition_audit.audit.PACKAGE.encode("utf-8")
        standard = build(self.folder / "named", "standard",
                         extra={"codex-auto-resume.exe": package, "pythonw.exe": package})
        found, used = rust_edition_audit.check_executables(rust_edition_audit.audit.entries(standard), self.tree)
        self.assertIn(("payload/app/bin/codex-auto-resume.exe", rust_edition_audit.audit.PACKAGE), used)
        self.assertEqual([line for line in found if line.startswith("(d)")],
                         ["(d) payload/runtime/pythonw.exe holds %s" % rust_edition_audit.audit.PACKAGE])

    def test_the_mcp_launcher_is_read_as_every_other_rust_binary(self):
        # D18: the launcher is car-bin's, and carries the standard library's messages ("capacity overflow") as the core
        # does. A one-plain-word literal of the advanced window is left out of both; any other literal and any advanced
        # name is still found in the launcher, which no allowance covers.
        audit = rust_edition_audit.audit
        self.assertIn(rust_release.MCP_LAUNCHER, rust_edition_audit.RUST_EXECUTABLES)
        self.assertIn(rust_release.MCP_LAUNCHER, rust_release.RUST_BUILT)
        words = sorted(literal for literal in self.tree.literals if rust_edition_audit.plain_word(literal))[:5]
        other = self.leaks[0]
        std = " ".join(words).encode("ascii")
        standard = build(self.folder / "launcher", "standard",
                         extra={"codex-auto-resume.exe": std, "launcher.exe": std})
        found, _ = rust_edition_audit.check_executables(audit.entries(standard), self.tree)
        self.assertEqual([line for line in found if line.startswith("(d)")], [])
        planted = build(self.folder / "launcher-planted", "standard",
                        extra={"launcher.exe": std + b" " + other.encode("ascii") + b" " + audit.PACKAGE.encode("ascii")})
        found, used = rust_edition_audit.check_executables(audit.entries(planted), self.tree)
        launcher = [line for line in found if line.startswith("(d) %s " % rust_release.MCP_LAUNCHER)]
        self.assertIn("(d) %s holds %s" % (rust_release.MCP_LAUNCHER, audit.PACKAGE), launcher)
        self.assertIn("(d) %s holds the literal %r" % (rust_release.MCP_LAUNCHER, other), launcher)
        self.assertFalse([line for line in launcher for word in words if line.endswith("literal %r" % word)], launcher)
        self.assertNotIn((rust_release.MCP_LAUNCHER, audit.PACKAGE), used)

    def test_a_literal_the_standard_core_declares_is_the_cores_in_every_binary_that_carries_it(self):
        # Use shared literals that still reach the audit's Rust inventory.
        audit = rust_edition_audit.audit
        declared = ["CODEX_AUTO_RESUME_PROGRESS_LINES", "CodexAutoResumeSettings.exe", "PRAGMA trusted_schema=OFF",
                    "pending.col_conversation", "responseTooManyFailedAttempts", "The update check did not finish.",
                    "{:04}-{:02}-{:02} {:02}:{:02}"]
        for literal in declared:
            self.assertIn(literal, self.tree.literals, literal)
        self.assertEqual(self.core.rust_all(declared), set(declared))
        self.assertTrue({"car-window", "car-tray", "car-installer"} <= set(self.core.crates))
        carried = "\0".join(declared).encode("utf-8")
        self.assertEqual(set(rust_edition_audit.held_literals(carried, declared)), set(declared))
        standard = build(self.folder / "declared", "standard",
                         extra={name: carried for name in ["car_core.dll", "codex-auto-resume.exe", "launcher.exe",
                                                           "host.exe", "window-standard.exe"]})
        found, _ = rust_edition_audit.check_executables(audit.entries(standard), self.tree, self.core)
        self.assertEqual(found, [])
        # No C# metadata exemption. A unique literal in either GUI binary is a finding, even inside a longer string.
        tree = dataclasses.replace(self.tree, literals=self.tree.literals | {"uniqueTimeoutMs"})
        for entry in (rust_release.WINDOW, rust_release.HOST):
            entries = audit.entries(standard)
            entries[entry] += b"prefixUnique uniqueTimeoutMsSuffix"
            found, _ = rust_edition_audit.check_executables(entries, tree, self.core)
            self.assertEqual(found, ["(d) %s holds the literal 'uniqueTimeoutMs'" % entry])

    def test_a_literal_only_the_advanced_tree_declares_is_found_in_every_executable(self):
        audit = rust_edition_audit.audit
        command = "advanced-prompts-clear-done"
        self.assertIn(command, self.tree.literals)
        self.assertGreater(len(self.leaks), 10, self.leaks)
        leak = self.leaks[-1]
        planted = (leak + "\0" + command).encode("utf-8")
        standard = build(self.folder / "leaked", "standard", extra={
            "car_core.dll": planted, "codex-auto-resume.exe": planted.decode("utf-8").encode("utf-16-le"),
            "codex-auto-resume-setup.exe": planted, "python.exe": planted, "pythonw.exe": planted,
            "codex-auto-resume-link.exe": planted, "launcher.exe": planted,
            "host.exe": planted, "window-standard.exe": planted})
        found, _ = rust_edition_audit.check_executables(audit.entries(standard), self.tree, self.core)
        for entry in rust_edition_audit.RUST_EXECUTABLES:
            for literal in (leak, command):
                self.assertIn("(d) %s holds the literal %r" % (entry, literal), found)

    def test_the_core_is_read_from_the_shipped_crates_and_their_locked_dependencies(self):
        self.assertTrue(set(rust_edition_audit.SHIPPED_CRATES) <= set(self.core.crates))
        self.assertIn("car-words", self.core.crates)
        self.assertNotIn("car-harness", self.core.crates)
        self.assertIn("libsqlite3-sys", {name for name, _ in self.core.packages})
        self.assertIn("rusqlite", {name for name, _ in self.core.packages})

    def test_a_rust_source_is_read_for_its_literals_alone(self):
        # Comments are no literal, escapes and raw strings are read as rustc reads them, a line continuation drops the
        # break and the indent, the embedded files are found (a concat! with a macro's name is a pattern), and nothing
        # under #[cfg(test)] counts: a test module's strings never reach a shipped binary.
        source = r'''// a comment says "commented"
/* a block /* nested "nested" */ still */
const A: &str = "one\ttab \u{e9} \x41 \"quoted\"";
const B: &str = r#"raw "inside" raw"#;
const C: &[u8] = b"bytes";
fn f<'a>(x: &'a str) -> char { 'x' }
const D: &str = "joined \
        line";
const E: &str = include_str!("../assets/panel.css");
macro_rules! m { ($l:literal) => { include_str!(concat!("../locales/", $l, ".json")) } }
#[cfg(test)]
mod tests { const T: &str = "only in a test"; fn g() { let _ = "nor this"; } }
#[cfg(test)]
const U: &str = "a test constant";
const AFTER: &str = "after the tests";
'''
        literals, embedded = rust_edition_audit.rust_source(source, Path("crate/src"))
        self.assertEqual(literals, {"one\ttab é A \"quoted\"", 'raw "inside" raw', "bytes", "joined line",
                                    "../assets/panel.css", "../locales/", ".json", "after the tests"})
        self.assertEqual(embedded, [Path("crate/src/../assets/panel.css"), Path("crate/src/../locales/*.json")])

    def test_a_file_of_the_advanced_rust_under_another_name_is_found_in_either_line_ending(self):
        source = (ROOT / "src/advanced/rust/crates/car-adv-window/src/main.rs").read_bytes().replace(b"\r\n", b"\n")
        for data in (source, source.replace(b"\n", b"\r\n")):
            def leak(stage, data=data):
                (stage / "payload/app/src/codex_auto_resume/data/extra.txt").write_bytes(data)
            standard = build(self.folder / "rust-file", "standard", after=leak)
            found = rust_edition_audit.audit.check_digests(rust_edition_audit.audit.entries(standard), self.tree)
            self.assertEqual(found, ["(b) payload/app/src/codex_auto_resume/data/extra.txt has the bytes of a file of the "
                                     "advanced tree"])

    def test_what_only_the_advanced_rust_declares_is_found_in_text_and_in_every_rust_program(self):
        audit = rust_edition_audit.audit
        before = audit.inventory(ROOT, without=())
        names = sorted(name for name in self.tree.names - before.names if name.startswith("car_adv_"))
        self.assertIn("car_adv_window", names)
        found, _ = audit.check_names({"payload/app/docs/x.md": b"a word, car_adv_window::Advanced"}, self.tree)
        self.assertEqual(found, ["(c) payload/app/docs/x.md spells car_adv_window"])
        literal = next(each for each in self.leaks if each not in before.literals and len(each) > 30)
        for form in ("utf-8", "utf-16-le"):
            standard = build(self.folder / "rust-literal", "standard", extra={
                name: b"\0" + literal.encode(form) + b"\0" for name in ("codex-auto-resume.exe", "window-standard.exe")})
            found, _ = rust_edition_audit.check_executables(audit.entries(standard), self.tree, self.core)
            for entry in (rust_edition_audit.CORE, rust_release.WINDOW):
                self.assertIn("(d) %s holds the literal %r" % (entry, literal), found)

    def test_the_audit_reads_the_rust_tree_when_the_csharp_windows_are_gone(self):
        with tempfile.TemporaryDirectory(prefix="car-rust-audit-tree-", ignore_cleanup_errors=True) as work:
            root = Path(work)
            files = {"src/advanced/src/codex_auto_resume_advanced/__init__.py": "# ADVANCED-EDITION-CODE\n",
                     "src/advanced/skills/codex-auto-resume-advanced/SKILL.md": "# ADVANCED-EDITION-CODE\n",
                     "src/advanced/rust/deny.toml": "both = 1\n", "src/rust/deny.toml": "both = 1\n",
                     "src/advanced/rust/crates/car-adv-x/src/lib.rs":
                         'pub fn only_here() -> String { format!("a sentence of ours that counts {} times over", 1) }\n'
                         'pub fn shared_word() {}\n#[cfg(test)]\nmod tests { fn only_tested() { "a sentence that no program ever holds"; } }\n',
                     "src/advanced/rust/crates/car-adv-x/tests/t.rs": "fn only_in_tests() {}\n",
                     "src/rust/crates/car-x/src/lib.rs": "pub fn shared_word() {}\n",
                     "src/codex_auto_resume/a.py": "x = 1\n", "src/auto_resume.py": "x = 1\n", "scripts/a.py": "x = 1\n",
                     "src/setup/python/README.txt": "x\n"}
            for name, text in files.items():
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text(text, encoding="utf-8")
            for command in (("init", "-q"), ("add", "-A")):
                subprocess.run(["git", *command], cwd=root, check=True, capture_output=True, creationflags=NO_WINDOW)
            tree = rust_edition_audit.inventory(root)
            self.assertLessEqual({"only_here", "car_adv_x"}, tree.names)
            self.assertFalse({"shared_word", "only_tested", "only_in_tests"} & tree.names)
            self.assertIn("a sentence of ours that counts ", tree.literals)
            self.assertNotIn("a sentence that no program ever holds", tree.literals)
            digest = hashlib.sha256(b"both = 1\n").hexdigest()
            self.assertNotIn(digest, tree.digests, "a file both workspaces have is no sign of either")
            # A tree that must be there is still asked for loudly.
            shutil.rmtree(root / "src/advanced/skills")
            subprocess.run(["git", "add", "-A"], cwd=root, check=True, capture_output=True, creationflags=NO_WINDOW)
            with self.assertRaisesRegex(SystemExit, "git lists nothing under src/advanced/skills"):
                rust_edition_audit.inventory(root)

    def test_the_sentinel_anywhere_in_the_standard_archive_is_found(self):
        def leak(stage):
            target = stage / "payload" / "app" / "src" / "codex_auto_resume" / "data" / "extra.json"
            target.write_text('{"x": "%s"}' % rust_edition_audit.audit.SENTINEL, encoding="utf-8")
        standard = build(self.folder / "leak", "standard", after=leak)
        entries = rust_edition_audit.audit.entries(standard)
        found, _ = rust_edition_audit.audit.check_names(
            {name: data for name, data in entries.items() if name.endswith(".json")}, self.tree)
        self.assertTrue(any("extra.json spells %s" % rust_edition_audit.audit.SENTINEL in line for line in found), found)

    def test_the_editions_may_differ_only_where_each_builds_its_own(self):
        found = rust_edition_audit.check_superset(
            {"payload/app/bin/codex-auto-resume.exe": b"a", "payload/app/docs/x.md": b"same",
             "setup-handover.json": rust_release.marker("standard", VERSION)},
            {"payload/app/bin/codex-auto-resume.exe": b"b", "payload/app/docs/x.md": b"other",
             "setup-handover.json": rust_release.marker("advanced", VERSION),
             rust_edition_audit.REQUIRED_ADVANCED[0]: b"#", "payload/app/extra.txt": b"x"})
        self.assertEqual(found, ["(f) payload/app/docs/x.md differs in the advanced archive",
                                 "(f) the advanced archive adds payload/app/extra.txt outside its own places"])

    def test_only_the_window_is_per_edition_and_the_host_is_shared(self):
        standard = {rust_release.WINDOW: b"standard", rust_release.HOST: b"shared"}
        advanced = {**standard, rust_edition_audit.REQUIRED_ADVANCED[0]: b"#"}
        self.assertEqual(rust_edition_audit.check_superset(standard, advanced),
                         ["(f) the advanced archive carries the standard window"])
        advanced[rust_release.WINDOW] = b"advanced"
        advanced[rust_release.HOST] = b"other"
        self.assertEqual(rust_edition_audit.check_superset(standard, advanced),
                         ["(f) %s differs in the advanced archive" % rust_release.HOST])

    def test_an_advanced_archive_with_the_standard_core_is_refused(self):
        """Seat relsmoke: the core and the DLL link car-adv in the advanced build; the standard bytes there are an
        advanced archive without the advanced edition."""
        cores = ("payload/app/bin/codex-auto-resume.exe", "payload/app/bin/car_core.dll")
        standard = {name: b"standard " + name.encode() for name in cores}
        advanced = dict(standard, **{rust_edition_audit.REQUIRED_ADVANCED[0]: b"#"})
        found = rust_edition_audit.check_superset(standard, advanced)
        self.assertEqual(found, ["(f) the advanced archive's %s is the standard edition's: it carries no car-adv" % name
                                 for name in cores])
        advanced = {name: b"advanced" for name in standard}
        advanced[rust_edition_audit.REQUIRED_ADVANCED[0]] = b"#"
        self.assertEqual(rust_edition_audit.check_superset(standard, advanced), [])


class AdvancedOnlyTests(unittest.TestCase):
    """MW's helper program (car-adv-bin's codex-auto-resume-measure.exe, Integration 14): packed in the advanced archive
    alone, windowless, and refused by the edition audit wherever a standard archive carries it."""

    ENTRY = "payload/app/bin/codex-auto-resume-measure.exe"

    @classmethod
    def setUpClass(cls):
        cls.work = tempfile.TemporaryDirectory(prefix="car-rust-advonly-")
        cls.folder = Path(cls.work.name)
        cls.standard, cls.advanced = clean_archives()
        cls.tree = advanced_tree()

    @classmethod
    def tearDownClass(cls):
        cls.work.cleanup()

    def test_the_advanced_archive_alone_carries_mws_helper_program(self):
        self.assertEqual(tuple(rust_release.ADVANCED_BINARIES.values()), (self.ENTRY,))
        self.assertIn(self.ENTRY, names(self.advanced))
        self.assertNotIn(self.ENTRY, names(self.standard))
        self.assertIn(self.ENTRY, rust_release.RUST_BUILT)
        self.assertEqual(rust_release.subsystem(read(self.advanced, self.ENTRY)), 2)

    def test_a_console_helper_stops_the_build(self):
        with tempfile.TemporaryDirectory() as work:
            given = stand_ins(Path(work) / "in", "advanced")
            (given["bins"] / "codex-auto-resume-measure.exe").write_bytes(pe(3))
            with self.assertRaises(SystemExit):
                rust_release.stage_edition(Path(work) / "stage", "advanced", VERSION, bins=given["bins"],
                                           legacy=given["legacy"], window=given["window"], launcher=given["launcher"],
                                           host=given["host"])

    def planted(self, label: str, where: str):
        helper = read(self.advanced, self.ENTRY)

        def plant(stage):
            target = stage / where
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(helper)
        standard = build(self.folder / label, "standard", after=plant)
        found, _ = rust_edition_audit.run(standard, self.advanced, VERSION, rebuild=False, tree=self.tree)
        return found

    def test_a_planted_copy_in_the_standard_archive_is_refused(self):
        self.assertIn("(a) the standard archive carries %s, the advanced edition's alone" % self.ENTRY,
                      self.planted("at-its-place", self.ENTRY))

    def test_a_planted_copy_under_another_folder_or_name_is_refused(self):
        elsewhere = "payload/runtime/codex-auto-resume-measure.exe"
        self.assertIn("(a) the standard archive carries %s, the advanced edition's alone" % elsewhere,
                      self.planted("elsewhere", elsewhere))
        renamed = "payload/app/bin/helper.exe"
        self.assertIn("(a) %s has the bytes of the advanced edition's %s" % (renamed, self.ENTRY),
                      self.planted("renamed", renamed))

    def test_an_advanced_archive_without_it_is_refused(self):
        advanced = rust_edition_audit.audit.entries(self.advanced)
        advanced.pop(self.ENTRY)
        self.assertEqual(rust_edition_audit.check_advanced_only(rust_edition_audit.audit.entries(self.standard), advanced),
                         ["(f) the advanced archive has no %s" % self.ENTRY])


def built_programs(edition: str) -> dict:
    """Where each cargo-built program of `edition`'s archive is in the workspaces' target/release, by its archive entry:
    the edition's own from its workspace, car-legacy, the link program and the MCP launcher from the standard one."""
    found = {entry: rust_release.built(edition) / name for name, entry in rust_release.edition_binaries(edition).items()}
    for name, entry in tuple(rust_release.LEGACY_BINARIES.items()) + tuple(rust_release.LINK_BINARIES.items()):
        found[entry] = rust_release.built("standard") / name
    found[rust_release.MCP_LAUNCHER] = rust_release.built("standard") / make_release.MCP_EXE
    found[rust_release.HOST] = rust_release.built("standard") / rust_release.HOST_EXE
    found[rust_release.WINDOW] = rust_release.built(edition) / rust_release.WINDOW_EXES[edition]
    return found


class ImportTests(unittest.TestCase):
    """Seat crtfix: every program cargo builds for an archive imports Windows' own DLLs alone - never the Visual C++
    runtime a clean Windows lacks (VCRUNTIME140.dll: the Rust programs link the C runtime statically, +crt-static in
    both workspaces' tools/rustflags.sh and .cargo/config.toml) - and no program of the standard edition imports a
    networking DLL. rust_release refuses such a program while it stages an archive; where the workspaces are built (the
    package job of rust.yml), the real programs are read too."""

    def stage(self, edition: str, name: str, image: bytes) -> None:
        with tempfile.TemporaryDirectory(prefix="car-rust-imports-") as work:
            given = stand_ins(Path(work) / "in", edition)
            place = {given[k].name: given[k] for k in ("launcher", "host", "window")}.get(name) or next(
                folder / name for folder in (given["bins"], given["legacy"]) if (folder / name).is_file())
            place.write_bytes(image)
            rust_release.stage_edition(Path(work) / "stage", edition, VERSION, bins=given["bins"], legacy=given["legacy"],
                                       window=given["window"], launcher=given["launcher"], host=given["host"])

    # Each cargo-built stand-in by its file name, its edition and its subsystem.
    PROGRAMS = (("standard", "codex-auto-resume.exe", 3, False), ("standard", "codex-auto-resume-setup.exe", 2, False),
                ("standard", "car_core.dll", 2, True), ("advanced", "codex-auto-resume-measure.exe", 2, False),
                ("standard", "python.exe", 3, False), ("standard", "pythonw.exe", 2, False),
                ("standard", "codex-auto-resume-link.exe", 2, False), ("standard", "launcher.exe", 3, False),
                ("standard", "window-standard.exe", 2, False), ("advanced", "window-advanced.exe", 2, False),
                ("standard", "host.exe", 2, False))

    def test_the_graphics_imports_are_only_for_the_programs_that_draw(self):
        for program, dll in (("car_core.dll", "d2d1.dll"), ("codex-auto-resume.exe", "d3d11.dll"),
                             ("host.exe", "d3d11.dll")):
            with self.subTest(program=program), self.assertRaisesRegex(SystemExit, dll):
                self.stage("standard", program, pe_importing(3 if program.endswith("-resume.exe") else 2, [dll],
                                                            dll=program.endswith(".dll")))

    def test_both_windows_and_the_shared_host_refuse_a_console(self):
        for edition, name in (("standard", "window-standard.exe"), ("advanced", "window-advanced.exe"),
                              ("standard", "host.exe"), ("advanced", "host.exe")):
            with self.subTest(edition=edition, name=name), self.assertRaisesRegex(SystemExit, "subsystem 3, not 2"):
                self.stage(edition, name, pe(3))

    def test_the_reader_names_the_import_and_the_delay_load_tables(self):
        image = pe_importing(3, ["KERNEL32.dll", "VCRUNTIME140.dll"], ["WINHTTP.dll"])
        self.assertEqual(rust_release.imports(image), ["kernel32.dll", "vcruntime140.dll", "winhttp.dll"])
        self.assertEqual(rust_release.imports(pe(3)), [])
        self.assertEqual(rust_release.imports(b"not a program"), [])
        self.assertEqual(rust_release.foreign_imports(pe_importing(3, ["kernel32.dll", "api-ms-win-core-synch-l1-2-0.dll",
                                                                       "api-ms-win-crt-runtime-l1-1-0.dll"])), [])
        # The package manager's API set car-platform's kernel imports for NU8's Store-package signer.
        self.assertEqual(rust_release.foreign_imports(pe_importing(3, ["api-ms-win-appmodel-runtime-l1-1-1.dll"])), [])
        self.assertEqual(rust_release.foreign_imports(pe_importing(3, ["api-ms-win-appmodel-other-l1-1-0.dll"])),
                         ["api-ms-win-appmodel-other-l1-1-0.dll (not one of Windows' own DLLs)"])

    def test_windows_own_dlls_pass_in_every_program(self):
        for edition, name, kind, dll in self.PROGRAMS:
            with self.subTest(name):
                self.stage(edition, name, pe_importing(kind, ["kernel32.dll", "ntdll.dll", "rstrtmgr.dll"], dll=dll))

    def test_the_visual_cpp_runtime_in_any_rust_program_stops_the_build(self):
        for runtime in ("VCRUNTIME140.dll", "vcruntime140_1.dll", "MSVCP140.dll", "ucrtbased.dll", "msvcr120.dll"):
            for edition, name, kind, dll in self.PROGRAMS:
                with self.subTest(runtime=runtime, program=name):
                    with self.assertRaisesRegex(SystemExit, "imports what a shipped program may not: %s \\(the Visual C\\+\\+"
                                                % runtime.lower().replace(".", "\\.")):
                        self.stage(edition, name, pe_importing(kind, ["kernel32.dll", runtime], dll=dll))

    def test_a_dll_that_is_not_windows_own_stops_the_build_even_delay_loaded(self):
        with self.assertRaisesRegex(SystemExit, r"car_core\.dll imports .*libssl-3-x64\.dll \(not one of Windows' own"):
            self.stage("standard", "car_core.dll", pe_importing(2, ["kernel32.dll"], ["libssl-3-x64.dll"], dll=True))

    def test_a_networking_dll_stops_every_standard_program_and_only_the_advanced_editions_own_may_import_one(self):
        for network in ("winhttp.dll", "WS2_32.dll", "wininet.dll", "websocket.dll", "dnsapi.dll"):
            for edition, name, kind, dll in self.PROGRAMS:
                if edition == "advanced":
                    continue
                with self.subTest(network=network, program=name):
                    with self.assertRaisesRegex(SystemExit, r"%s \(a networking DLL\)" % network.lower().replace(".", r"\.")):
                        self.stage("standard", name, pe_importing(kind, ["kernel32.dll"], [network], dll=dll))
        # The advanced edition's own programs (its courier is in the core) may; car-legacy, the link program and the MCP
        # launcher are the standard workspace's in both archives and may not.
        for name, kind, dll in (("codex-auto-resume.exe", 3, False), ("codex-auto-resume-setup.exe", 2, False),
                                ("car_core.dll", 2, True), ("codex-auto-resume-measure.exe", 2, False)):
            with self.subTest(advanced=name):
                self.stage("advanced", name, pe_importing(kind, ["kernel32.dll", "ws2_32.dll", "winhttp.dll"], dll=dll))
        for name, kind in (("python.exe", 3), ("pythonw.exe", 2), ("codex-auto-resume-link.exe", 2), ("launcher.exe", 3)):
            with self.subTest(advanced_archive=name):
                with self.assertRaisesRegex(SystemExit, r"winhttp\.dll \(a networking DLL\)"):
                    self.stage("advanced", name, pe_importing(kind, ["kernel32.dll", "winhttp.dll"]))

    def test_the_built_programs_import_windows_own_dlls_alone(self):
        programs = {edition: built_programs(edition) for edition in ("standard", "advanced")}
        missing = [str(path) for found in programs.values() for path in found.values() if not path.is_file()]
        if missing:
            self.skipTest("the Rust workspaces are not built here (%s)" % missing[0])
        own = set(rust_release.edition_binaries("advanced").values())
        for edition, found in programs.items():
            for entry, path in sorted(found.items()):
                with self.subTest(edition=edition, program=entry):
                    image = path.read_bytes()
                    self.assertIn("kernel32.dll", rust_release.imports(image), "the import table was not read")
                    self.assertEqual(rust_release.foreign_imports(image, network=edition == "advanced" and entry in own),
                                     [], path)


class SearchedFirstTests(unittest.TestCase):
    """A setup program lies in Downloads: what Windows loads before its first line is a KnownDLL, every one."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.system = Path(folder.name)
        for name, dlls, late in (("shell32.dll", ["win32u.dll", "api-ms-win-core-x-l1-1-0.dll"], ["sspicli.dll"]),
                                 ("win32u.dll", [], []), ("wtsapi32.dll", ["sspicli.dll"], []), ("sspicli.dll", [], [])):
            (self.system / name).write_bytes(pe_importing(2, dlls, late, dll=True))

    def found(self, dlls, late=(), known=("win32u.dll",)):
        return rust_release.searched_first(pe_importing(2, dlls, late), self.system, set(known))

    def test_known_dlls_and_late_ones_pass(self):
        self.assertEqual(self.found(["KERNEL32.dll", "shell32.dll", "api-ms-win-core-synch-l1-2-0.dll"], ["wtsapi32.dll"]), [])

    def test_one_that_is_not_known_everywhere_is_named_and_so_is_what_comes_with_it(self):
        self.assertEqual(self.found(["wtsapi32.dll"], known=("wtsapi32.dll",)),
                         ["wtsapi32.dll (the program)", "sspicli.dll (wtsapi32.dll)"])
        self.assertEqual(self.found(["shell32.dll"], known=()), ["win32u.dll (shell32.dll)"])
        self.assertEqual(self.found(["api-ms-win-crt-math-l1-1-0.dll"]), ["api-ms-win-crt-math-l1-1-0.dll (the program)"])

    def test_this_windows_knows_what_every_windows_does(self):
        self.assertLessEqual(rust_release.KNOWN_EVERYWHERE, rust_release.known_here())

    def test_both_setup_programs_built_here(self):
        import make_setup
        for edition in rust_release.EDITIONS:
            path = DIST / make_setup.setup_name(edition, rust_release.version())
            with self.subTest(edition):
                if not path.is_file():
                    self.skipTest("not built here: " + path.name)
                self.assertEqual(rust_release.searched_first(path.read_bytes()), [])


class LinkedWindowTests(unittest.TestCase):
    """Read the Cargo artifacts without starting a program or loading its DLLs."""

    def test_the_bootstrap_check_refuses_a_missing_or_console_window_or_host(self):
        with tempfile.TemporaryDirectory() as folder:
            archive = Path(folder) / "programs.zip"
            for entry in (rust_release.WINDOW, rust_release.HOST):
                for kind in (None, 2, 3):
                    with zipfile.ZipFile(archive, "w") as bundle:
                        for name in (rust_release.WINDOW, rust_release.HOST):
                            if name != entry or kind is not None:
                                bundle.writestr(name, pe(kind if name == entry else 2))
                    problems = rust_legacy_bootstraps.check_windows(archive)
                    if kind == 2:
                        self.assertEqual(problems, [])
                    else:
                        self.assertEqual(len(problems), 1)
                        self.assertIn(entry, problems[0])

    def test_the_linked_windows_have_their_own_resources_and_loader_policy(self):
        for edition, name in (("standard", rust_release.HOST_EXE), *rust_release.WINDOW_EXES.items()):
            with self.subTest(edition=edition, name=name):
                path = rust_release.built(edition) / name
                if not path.is_file():
                    self.skipTest("not built here: " + name)
                image = rust_release.WindowImage(path.read_bytes())
                host = name == rust_release.HOST_EXE
                image.check(rust_release.HOST_EXE if host else make_release.GUI_EXE,
                            "Codex Auto Resume watcher host" if host else
                            "Codex Auto Resume settings (%s edition)" % edition.title(),
                            rust_release.version(),
                            ROOT / "src/rust/crates/car-bin" / ("host.manifest" if host else "app.manifest"),
                            ROOT / "assets/codex-auto-resume.ico")
                manifest = image.read(24, 1)
                self.assertIn(b'level="asInvoker" uiAccess="false"', manifest)
                self.assertIn(b">true</longPathAware>", manifest)
                self.assertEqual(manifest.count(b"<supportedOS "), 2)
                self.assertEqual(b"<dpiAware" in manifest, not host)
                self.assertEqual(b">permonitorv2,permonitor</dpiAwareness>" in manifest, not host)
                self.assertEqual(b">SegmentHeap</heapType>" in manifest, host)
                self.assertNotIn("mscoree.dll", rust_release.imports(image.data))

    def test_the_release_carriers_hold_the_correct_zip_and_digest(self):
        import hashlib
        import make_setup
        import winget_manifests
        version = rust_release.version()
        for edition in ("standard", "advanced"):
            with self.subTest(edition=edition):
                path = DIST / make_setup.setup_name(edition, version)
                if not path.is_file():
                    self.skipTest("not built here: " + path.name)
                data = path.read_bytes()
                image = rust_release.WindowImage(data)
                image.check(path.name, "Codex Auto Resume setup (%s edition)" % edition.title(),
                            version, ROOT / make_setup.NATIVE_MANIFEST, ROOT / make_setup.ICON)
                manifest = image.read(24, 1)
                self.assertIn(b'level="asInvoker" uiAccess="false"', manifest)
                self.assertIn(b">true</longPathAware>", manifest)
                self.assertIn(b">permonitorv2,permonitor</dpiAwareness>", manifest)
                self.assertEqual(manifest.count(b"<supportedOS "), 1)
                self.assertNotIn("mscoree.dll", rust_release.imports(data))
                self.assertEqual(rust_release.foreign_imports(data), [])
                archive = path.parent / rust_release.archive_name(edition, version)
                start, end = make_setup.carried_span(data)
                self.assertEqual(image.resource(10, 101), (start, end))
                self.assertEqual(archive.read_bytes(), data[start:end])
                outside = data[:start] + data[end:]
                self.assertIn(archive.name.encode("utf-8"), outside)
                self.assertIn(hashlib.sha256(archive.read_bytes()).hexdigest().encode("ascii"), outside)
                self.assertEqual(winget_manifests.read_sidecar(path.parent, edition, version),
                                 hashlib.sha256(data).hexdigest())
                with self.assertRaises(ValueError):
                    make_setup.carried(data[:end - 1])
                with self.assertRaises(ValueError):
                    image.resource(10, 102)
                # The exact data extent excludes both alignment and anything appended to a PE.
                self.assertEqual(make_setup.carried(data + b"PK\x03\x04decoy"), archive.read_bytes())
                with zipfile.ZipFile(archive) as bundle:
                    self.assertEqual(rust_legacy_bootstraps.check_windows(archive), [])
                    # Every program packed is the one built here, which is what the other proofs start.
                    for entry, program in built_programs(edition).items():
                        self.assertEqual(bundle.read(entry), program.read_bytes(), entry)


class NativeCarrierLoaderTests(unittest.TestCase):
    """The release carrier's read-only module hook verifies and extracts the ZIP but never calls Install.cmd."""

    def test_both_carriers_load_no_dll_from_downloads_or_the_current_directory(self):
        import make_setup
        import shutil
        from test_setup import PLANTED, same, system32

        for edition in rust_release.EDITIONS:
            source = DIST / make_setup.setup_name(edition, rust_release.version())
            with self.subTest(edition=edition), tempfile.TemporaryDirectory() as folder:
                if not source.is_file():
                    self.skipTest("not built here: " + source.name)
                root = Path(folder)
                home, current, temp = root / "Downloads", root / "current", root / "temp"
                for directory in (home, current, temp, root / "profile", root / "local", root / "codex"):
                    directory.mkdir()
                exe = home / source.name
                shutil.copyfile(source, exe)
                # Every DLL the program names, at the start or late, and all that come with them (an API set's hosts too).
                hosts = ["kernelbase.dll", "ucrtbase.dll", "shcore.dll"]
                named = rust_release.imports(source.read_bytes()) + hosts + [name.lower() for name in PLANTED]
                planted = [name for name in rust_release.closure(named) if (system32() / name).is_file()]
                self.assertLessEqual({"sspicli.dll", "wtsapi32.dll", "dcomp.dll", "icuuc.dll"}, set(planted))
                if (system32() / "microsoft.internal.warppal.dll").is_file():       # dcomp.dll's, on newer Windows
                    self.assertIn("microsoft.internal.warppal.dll", planted)
                for name in planted:
                    for directory in (home, current):
                        shutil.copyfile(system32() / name, directory / name)
                for name in ("bcrypt.dll", "profapi.dll", "CRYPTSP.dll", "CRYPTBASE.dll", "mscoree.dll"):
                    for directory in (home, current):
                        self.assertTrue((directory / name).is_file(), name)
                env = dict(os.environ, TEMP=str(temp), TMP=str(temp), USERPROFILE=str(root / "profile"),
                           LOCALAPPDATA=str(root / "local"), CODEX_HOME=str(root / "codex"),
                           CAR_NO_REAL_REGISTRY=str(root / "registry"))
                for cwd in (home, current):
                    done = subprocess.run([str(exe), "--loaded-modules"], cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                                          capture_output=True, timeout=180, creationflags=NO_WINDOW)
                    self.assertEqual((done.returncode, done.stderr), (0, b""))
                    modules = [Path(path) for path in json.loads(done.stdout.decode("utf-8"))]
                    nearby = [path for path in modules if same(path.parent, home) or same(path.parent, current)]
                    self.assertEqual(nearby, [exe])
                    names = [path.name.lower() for path in modules]
                    self.assertIn("bcrypt.dll", names)
                    self.assertIn("kernel32.dll", names)
                    self.assertNotIn("mscoree.dll", names)
                    # Each late one was loaded in this run, not only spared.
                    late = {name for name in rust_release.imports(source.read_bytes(), (rust_release.LATE,))
                            if not name.startswith("api-ms-")}
                    self.assertIn("wtsapi32.dll", late)
                    self.assertLessEqual(late, set(names))
                    for name in planted:
                        taken = [path for path in modules if path.name.lower() == name.lower()]
                        self.assertLessEqual(len(taken), 1, name)
                        for path in taken:
                            self.assertTrue(same(path.parent, system32()), path)
                    self.assertEqual(list(temp.iterdir()), [])
                # The same read-only hook must reject a damaged resource before extracting any file.
                damaged = bytearray(source.read_bytes())
                start, end = make_setup.carried_span(damaged)
                damaged[(start + end) // 2] ^= 1
                broken = home / "damaged.exe"
                broken.write_bytes(damaged)
                done = subprocess.run([str(broken), "--loaded-modules"], cwd=current, env=env,
                                      stdin=subprocess.DEVNULL, capture_output=True, timeout=180,
                                      creationflags=NO_WINDOW)
                self.assertEqual((done.returncode, done.stdout), (43, b""))
                self.assertIn(b"SHA-256", done.stderr)
                self.assertEqual(list(temp.iterdir()), [])
                # A Windows without one of the late DLLs, or with one that lacks a function: a sentence and 40, never the
                # exception a late import ends in.
                for there, gone in ((b"dcomp.dll\0", b"dcomq.dll\0"), (b"\0D2D1CreateFactory\0", b"\0D2D1CreateFactorz\0")):
                    with self.subTest(gone=gone):
                        image = source.read_bytes()
                        start, end = make_setup.carried_span(image)
                        self.assertEqual((image[:start] + image[end:]).count(there), 1)
                        lacking = home / "lacking.exe"
                        lacking.write_bytes(image[:start].replace(there, gone) + image[start:end]
                                            + image[end:].replace(there, gone))
                        done = subprocess.run([str(lacking), "--loaded-modules"], cwd=current, env=env,
                                              stdin=subprocess.DEVNULL, capture_output=True, timeout=180,
                                              creationflags=NO_WINDOW)
                        self.assertEqual((done.returncode, done.stdout), (40, b""))
                        self.assertIn(b"dcomq.dll" if b"dcom" in gone else b"d2d1.dll", done.stderr.lower())
                        self.assertEqual(list(temp.iterdir()), [])


@unittest.skipUnless(tags_present(), "no tag from v0.5.2 in this checkout")
class PublishedLinesTests(unittest.TestCase):
    def test_car_legacys_list_is_what_the_tags_say(self):
        done = subprocess.run([sys.executable, str(ROOT / "src" / "rust" / "tools" / "legacy_lines.py"), "--check"],
                              capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=600,
                              creationflags=NO_WINDOW, env=dict(os.environ, PYTHONIOENCODING="utf-8"))
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)

    def test_a_rust_releases_tag_is_not_a_published_python_version(self):
        """car-legacy stands in for the published PYTHON versions' runtime programs: a v0.6.27 tag (a Rust release) is
        not one of them. Read with it, the list only moved its "last tag" and count columns, and v0.6.27-alpha's release
        run - the first to see that tag - failed on test_car_legacys_list_is_what_the_tags_say (run 47170753151)."""
        import importlib.util
        spec = importlib.util.spec_from_file_location("legacy_lines_under_test", ROOT / "src" / "rust" / "tools" / "legacy_lines.py")
        lines = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(lines)
        listed = "v0.5.1 v0.5.2 v0.6.26-beta.2 v0.6.26 v0.6.27-alpha v0.6.27-beta v0.6.27 v0.6.28 not-a-tag"
        original = lines.git
        lines.git = lambda *arguments: listed if arguments[:1] == ("tag",) else original(*arguments)
        try:
            self.assertEqual(lines.tags(), ["v0.5.2", "v0.6.26-beta.2", "v0.6.26"])
        finally:
            lines.git = original


if __name__ == "__main__":
    unittest.main()
