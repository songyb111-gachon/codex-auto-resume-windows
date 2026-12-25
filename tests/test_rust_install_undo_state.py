"""A failed migration's put-back gives the Python version a state it reads (seat migundo; GROUNDWORK portfixb b3 :138).

The Rust setup opens the state, which raises an older schema to 5 (car-bin cli.rs cmd_install, `open_state`), and the
advanced core opens the advanced settings on form 9; where that setup then fails, Undo-Migration puts the Python version
back. A version on schema 4 or older refuses a schema-5 state (v0.6.10's watcher ends with 4, EXIT_SCHEMA_NEWER), and an
advanced one before v0.6.17, or on a form below 7, cannot read form 9 (every advanced feature off). So Undo-Migration
converts the state first, through the new core's `downgrade-state --to <that version's schema> --stop-watcher`, as
scripts/bootstrap.ps1's Convert-StateForOlder does before an older version is installed (keeping the Rust version where
that fails), and puts the advanced settings back from a copy taken before the Rust setup ran.

Every scenario runs the installers whole on a scratch home, as tests/test_rust_install.py and
tests/test_review9_install.py do - their Scratch, stages and stand-ins - with the review-9 wrapper's `setup-fails-after`
(v0.6.26's cmd_setup when its `install` step fails: it registers, starts the watcher, and returns 1). This module's
wrapper adds what the Rust setup does to the two states before it fails - the state raised by v0.6.26's own store (the
migration the core keeps, D13), the advanced settings opened on form 9, every advanced feature turned off when the
edition is entered - and answers `downgrade-state` with the REAL core (src/rust/target/release/codex-auto-resume.exe), on the
scratch home only, with no Codex reachable. The put-back Python watcher is an older version's where the test says so
(install_double's CAR_DOUBLE_WATCHER_SCHEMA: it ends with 4 over a newer state). The states are written and read by the
tagged releases' own stores (tests/released.py).

Nothing here shows a window, touches the real install, its registry values or its watcher, or reaches the network.
"""
from __future__ import annotations

from contextlib import closing
import json
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
_TESTS = str(ROOT / "tests")
if _TESTS not in sys.path:
    sys.path.insert(0, _TESTS)

import released  # noqa: E402
import test_rust_install as proofs  # noqa: E402

REAL_CORE = proofs.RELEASE["standard"] / "codex-auto-resume.exe"

WRAPPER = r'''import os, sqlite3, subprocess, sys, time
sys.path.insert(0, %(tests)r)
import install_double
words = sys.argv[1:]
mode = os.environ.get("CAR_UNDO_MODE", "").split(",")
home = install_double.home_path()
config = home / "config"
if words[:1] == ["setup"]:
    # What the Rust setup does to the two states before it fails. Its `install` step opens the state, which raises an
    # older schema to 5: here v0.6.26's own store, whose migration the core keeps (D13). A state on 5 is left alone.
    state = config / "state.sqlite"
    db = sqlite3.connect(state) if state.is_file() else None
    older = db is not None and db.execute("PRAGMA user_version").fetchone()[0] < 5
    if db is not None:
        db.close()
    if older:
        sys.path.insert(0, os.environ["CAR_DOUBLE_REFERENCE"])
        from codex_auto_resume.store import Store
        with Store(config, migrate=True):
            pass
    # The advanced core opens the advanced settings on its own form (9) and writes to them; entering the advanced
    # edition from the standard one turns every advanced feature off (car-adv plug.rs edition_changed).
    advanced = config / "advanced" / "advanced.sqlite"
    if install_double.edition_of(home) == "advanced" and advanced.is_file():
        db = sqlite3.connect(advanced)
        db.execute("CREATE TABLE IF NOT EXISTS opened_by_rust (at REAL)")
        db.execute("INSERT INTO opened_by_rust VALUES (?)", (time.time(),))
        if "--edition-from" in words:
            db.execute("UPDATE capabilities SET armed = 0")
        if db.execute("PRAGMA user_version").fetchone()[0] < 9:
            db.execute("PRAGMA user_version = 9")
        db.commit()
        db.close()
    code = install_double.main(words)
    print("error: the state could not be prepared (v0.6.26's `incomplete`, after registering and starting)")
    sys.exit(1)
if words[:1] == ["downgrade-state"]:
    with open(os.environ["CAR_UNDO_CALLS"], "a", encoding="utf-8") as calls:
        calls.write(" ".join(words) + "\n")
    if "downgrade-fails" in mode:
        print("downgrade: failed")
        sys.exit(1)
    if "downgrade-busy" in mode:
        print("downgrade: watcher-running")
        sys.exit(3)
    # The real core's own answer, on this scratch home (CODEX_AUTO_RESUME_PLUGIN_HOME), with no Codex to reach.
    environment = {name: value for name, value in os.environ.items()
                   if not name.upper().startswith("CODEX_AUTO_RESUME_TEST_CORE")}
    environment.update(CODEX_AUTO_RESUME_CODEX_EXE=str(home / "no-codex" / "codex.exe"), CAR_NO_REAL_ENGINE="1")
    done = subprocess.run([os.environ["CAR_UNDO_REAL_CORE"]] + words, env=environment, capture_output=True,
                          stdin=subprocess.DEVNULL, timeout=180, creationflags=install_double.NO_WINDOW)
    sys.stdout.write(done.stdout.decode("utf-8", "replace"))
    sys.stderr.write(done.stderr.decode("utf-8", "replace"))
    sys.exit(done.returncode)
sys.exit(install_double.main(words))
'''

# One waiting record, written through a tagged release's own store; and what that store makes of the state.
_WRITE = r'''
import json, sys
from pathlib import Path
from codex_auto_resume.store import Store
root = Path(sys.argv[1])
with Store(root) as store:
    store.set_enabled(True, 100.0)
    store.register({"thread_id": sys.argv[2], "turn_id": sys.argv[3], "completed_at": 110.0, "started_at": 105.0,
                    "ordinal": 0, "interruption_id": sys.argv[4], "reset_at": None, "limit_type": "x",
                    "uncertain": False, "category": "server_5xx"}, 100.0)
    print(json.dumps({"version": store.schema_version(),
                      "records": {row["interruption_id"]: row["state"] for row in store.all_records()}}))
'''
_READ = r'''
import json, sys
from pathlib import Path
from codex_auto_resume.store import Store
try:
    store = Store(Path(sys.argv[1]))
except Exception as exc:
    print(json.dumps({"refused": type(exc).__name__}))
    raise SystemExit(0)
with store:
    print(json.dumps({"version": store.schema_version(),
                      "records": {row["interruption_id"]: row["state"] for row in store.all_records()}}))
'''
KEY = released.key(0)


def user_version(path: Path) -> int:
    connection = sqlite3.connect("file:%s?mode=ro" % path.as_posix(), uri=True)
    try:
        return connection.execute("PRAGMA user_version").fetchone()[0]
    finally:
        connection.close()


def folder_bytes(folder: Path) -> dict:
    return {path.relative_to(folder).as_posix(): path.read_bytes() for path in sorted(folder.rglob("*")) if path.is_file()}


@unittest.skipIf(proofs.SKIP, proofs.SKIP or "")
class UndoStateProofs(unittest.TestCase):
    said = proofs.InstallerProofs.said

    def setUp(self):
        self.work = tempfile.TemporaryDirectory(prefix="car-undo-state-")
        self.scratch = proofs.Scratch(Path(self.work.name))
        self.addCleanup(self.work.cleanup)
        self.addCleanup(self.scratch.stop)
        self.wrapper = self.scratch.folder / "undo_state_core.py"
        self.wrapper.write_text(WRAPPER % {"tests": _TESTS}, encoding="utf-8")
        self.calls = self.scratch.folder / "downgrade-calls.txt"
        self.config = self.scratch.home / "config"

    def core(self, mode: str = "", **extra) -> dict:
        environment = {"CODEX_AUTO_RESUME_TEST_CORE_SCRIPT": str(self.wrapper), "CAR_UNDO_MODE": mode,
                       "CAR_UNDO_CALLS": str(self.calls), "CAR_UNDO_REAL_CORE": str(REAL_CORE)}
        environment.update(extra)
        return environment

    def python_installed(self, edition: str, version: str) -> Path:
        """A Python version `version` installed by v0.6.26's own installer (the stage's manifest says which), its
        watcher running."""
        stage = proofs.python_stage(self.scratch.folder, edition, self.scratch.lock)
        (stage / "payload" / "app" / ".codex-plugin" / "plugin.json").write_text(
            json.dumps({"name": "codex-auto-resume", "version": version}), encoding="utf-8")
        done = self.scratch.install(stage, "-Silent")
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertEqual(self.scratch.running_as(), "python", self.said(done))
        return stage

    def tagged_state(self, tag: str) -> dict:
        written = released.run(tag, _WRITE, self.config, released.THREAD, released.turn(1), KEY)
        self.assertEqual(written["records"], {KEY: written["records"][KEY]})
        return written

    def downgrades(self) -> list:
        return self.calls.read_text(encoding="utf-8").splitlines() if self.calls.is_file() else []

    def assert_setup_ran(self, done) -> None:
        """The Rust setup was reached and failed as the wrapper makes it fail - not the wrapper's own error."""
        self.assertTrue([call for call in self.scratch.calls("core") if call.startswith("setup --keep-state")],
                        self.said(done))
        self.assertIn("error: the state could not be prepared", done.stdout, self.said(done))

    def assert_python_back(self, done) -> None:
        self.assert_setup_ran(done)
        home = self.scratch.home
        self.assertTrue((home / "app" / "src" / "codex_auto_resume" / "__init__.py").is_file(), self.said(done))
        self.assertFalse((home / "app" / "bin").exists())
        self.assertEqual(self.scratch.running_as(), "python",
                         "the put-back watcher is not running:\n" + self.said(done))

    def assert_rust_kept(self, done) -> None:
        self.assert_setup_ran(done)
        home = self.scratch.home
        self.assertTrue((home / "app" / "bin" / "codex-auto-resume.exe").is_file(), self.said(done))
        self.assertFalse((home / "app" / "src" / "codex_auto_resume" / "__init__.py").exists(), self.said(done))
        self.assertIn("This version stays installed", done.stdout)
        self.assertEqual([path.name for path in home.iterdir() if ".old-" in path.name or "journal" in path.name], [])

    def back_to_schema(self, tag: str, version: str, schema: int) -> None:
        """The state a tagged release on schema `schema` wrote; the Rust setup raises it and fails; it is that
        release's schema again, its record there and its store reading it, the core's copy of the raised state beside
        it, and the put-back watcher - that version's, which refuses a newer state - running."""
        self.python_installed("standard", version)
        written = self.tagged_state(tag)
        self.assertEqual(written["version"], schema)
        rust = proofs.rust_stage(self.scratch.folder, "standard", self.scratch.lock)
        done = self.scratch.install(rust, "-Silent", **self.core("", CAR_DOUBLE_WATCHER_SCHEMA=str(schema)))
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertEqual(self.downgrades(), ["downgrade-state --to %d --stop-watcher" % schema], self.said(done))
        self.assertIn("[ok] The state was converted for v%s, which is put back" % version, done.stdout)
        self.assertIn("Nothing was changed: the version that was installed is installed again.", done.stdout)
        self.assertEqual(user_version(self.config / "state.sqlite"), schema)
        read = released.run(tag, _READ, self.config)
        self.assertNotIn("refused", read, read)
        self.assertEqual(set(read["records"]), {KEY})
        copies = sorted(self.config.glob("state.v5-backup-*.sqlite"))
        self.assertEqual(len(copies), 1, sorted(path.name for path in self.config.iterdir()))
        self.assertEqual(user_version(copies[0]), 5)
        self.assert_python_back(done)

    # ---------------------------------------------------------------- the state
    def test_a_v0610_home_gets_its_schema_3_state_back_and_its_watcher_runs(self):
        self.back_to_schema("v0.6.10", "0.6.10", 3)

    def test_a_v0615_home_gets_its_schema_4_state_back_and_its_watcher_runs(self):
        """v0.6.15: schema 4, between v0.6.15-beta's row and v0.6.16-beta's, which are both 5."""
        self.back_to_schema("v0.6.15", "0.6.15", 4)

    def test_a_failed_conversion_keeps_the_rust_version(self):
        self.python_installed("standard", "0.6.10")
        self.tagged_state("v0.6.10")
        rust = proofs.rust_stage(self.scratch.folder, "standard", self.scratch.lock)
        done = self.scratch.install(rust, "-Silent", **self.core("downgrade-fails", CAR_DOUBLE_WATCHER_SCHEMA="3"))
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertIn("The state could not be converted for the Python version that was installed", done.stdout)
        self.assert_rust_kept(done)
        self.assertEqual(user_version(self.config / "state.sqlite"), 5, "the state is as the Rust version left it")

    def test_a_refused_conversion_keeps_the_rust_version(self):
        self.python_installed("standard", "0.6.10")
        self.tagged_state("v0.6.10")
        rust = proofs.rust_stage(self.scratch.folder, "standard", self.scratch.lock)
        done = self.scratch.install(rust, "-Silent", **self.core("downgrade-busy", CAR_DOUBLE_WATCHER_SCHEMA="3"))
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertIn("A watcher held the state when it was to be converted", done.stdout)
        self.assert_rust_kept(done)

    def test_a_version_on_the_rust_schema_is_put_back_without_a_conversion(self):
        self.python_installed("standard", "0.6.26")
        proofs.write_store(self.config / "state.sqlite", 5, "CREATE TABLE pending (thread TEXT)")
        rust = proofs.rust_stage(self.scratch.folder, "standard", self.scratch.lock)
        done = self.scratch.install(rust, "-Silent", **self.core())
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertEqual(self.downgrades(), [])
        self.assertIn("Nothing was changed: the version that was installed is installed again.", done.stdout)
        self.assert_python_back(done)

    # ---------------------------------------------------------------- the advanced settings
    def advanced_settings(self, form: int) -> dict:
        folder = self.config / "advanced"
        folder.mkdir(parents=True, exist_ok=True)
        proofs.write_store(folder / "advanced.sqlite", form, "CREATE TABLE capabilities (name TEXT, armed INTEGER)",
                           "INSERT INTO capabilities VALUES ('example-capability', 1)")
        (folder / "notes.json").write_text('{"kept": true}', encoding="utf-8")
        return folder_bytes(folder)

    def leftovers(self) -> list:
        return sorted(path.name for path in self.scratch.home.rglob("*")
                      if path.name.endswith(".migrating") or ".old-" in path.name)

    def test_an_advanced_version_on_an_older_form_gets_its_advanced_settings_back(self):
        """v0.6.16: form 7, and no reader of the readable-from mark (from v0.6.17): form 9 is not its own."""
        self.python_installed("advanced", "0.6.16")
        proofs.write_store(self.config / "state.sqlite", 5, "CREATE TABLE pending (thread TEXT)")
        before = self.advanced_settings(7)
        rust = proofs.rust_stage(self.scratch.folder, "advanced", self.scratch.lock)
        done = self.scratch.install(rust, "-Silent", **self.core())
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertIn("[ok] Its advanced settings were put back as they were", done.stdout)
        self.assertEqual(folder_bytes(self.config / "advanced"), before)
        aside = sorted(self.config.glob("advanced.rust-*"))
        self.assertEqual(len(aside), 1, sorted(path.name for path in self.config.iterdir()))
        self.assertEqual(user_version(aside[0] / "advanced.sqlite"), 9)
        self.assertEqual(self.leftovers(), [])
        self.assertEqual(self.downgrades(), [])
        self.assert_python_back(done)

    def test_an_advanced_version_that_reads_form_9_keeps_what_the_rust_version_wrote(self):
        self.python_installed("advanced", "0.6.26")
        proofs.write_store(self.config / "state.sqlite", 5, "CREATE TABLE pending (thread TEXT)")
        self.advanced_settings(9)
        rust = proofs.rust_stage(self.scratch.folder, "advanced", self.scratch.lock)
        done = self.scratch.install(rust, "-Silent", **self.core())
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertNotIn("Its advanced settings were put back", done.stdout)
        with closing(sqlite3.connect(self.config / "advanced" / "advanced.sqlite")) as db:
            self.assertEqual(db.execute("SELECT COUNT(*) FROM opened_by_rust").fetchone()[0], 1)
        self.assertEqual(sorted(self.config.glob("advanced.rust-*")), [])
        self.assertEqual(self.leftovers(), [])
        self.assert_python_back(done)

    def test_entering_the_advanced_edition_is_undone_with_the_standard_version(self):
        """A standard v0.6.26 with the advanced settings an earlier advanced installation left: the Rust advanced
        archive, asked to change the edition, enters it (`--edition-from standard`: every feature off) and fails."""
        self.python_installed("standard", "0.6.26")
        proofs.write_store(self.config / "state.sqlite", 5, "CREATE TABLE pending (thread TEXT)")
        before = self.advanced_settings(9)
        rust = proofs.rust_stage(self.scratch.folder, "advanced", self.scratch.lock)
        done = self.scratch.install(rust, "-Silent", "-AllowEditionChange", **self.core())
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertIn("setup --keep-state --edition-from standard", self.scratch.calls("core"))
        self.assertEqual(folder_bytes(self.config / "advanced"), before, self.said(done))
        aside = sorted(self.config.glob("advanced.rust-*"))
        self.assertEqual(len(aside), 1)
        with closing(sqlite3.connect(aside[0] / "advanced.sqlite")) as db:
            self.assertEqual(db.execute("SELECT armed FROM capabilities").fetchall(), [(0,)])
        self.assertEqual(self.leftovers(), [])
        self.assertFalse((self.scratch.home / "app" / "src" / "codex_auto_resume_advanced").exists())
        self.assert_python_back(done)


class CopiedTablesTests(unittest.TestCase):
    """The put-back's tables and version functions are scripts/bootstrap.ps1's at v0.6.26, line for line."""

    LINES = ("$StateSchemaSince = ", "$AdvancedStateSince = ", "$AdvancedReadableFrom = ", "$AdvancedMarkSince = ")
    FUNCTIONS = ("Get-VersionParts", "Compare-ProductVersion", "Get-SinceValue")

    @classmethod
    def setUpClass(cls):
        shown = subprocess.run(["git", "-C", str(ROOT), "show", proofs.REFERENCE + ":scripts/bootstrap.ps1"],
                               capture_output=True, creationflags=proofs.NO_WINDOW)
        if shown.returncode != 0:
            raise unittest.SkipTest("%s is not in this checkout" % proofs.REFERENCE)
        cls.tag = shown.stdout.decode("utf-8").replace("\r\n", "\n")
        cls.ours = (ROOT / "src" / "setup" / "rust" / "install.ps1").read_bytes().decode("utf-8").replace("\r\n", "\n")

    @staticmethod
    def statement(text: str, start: str) -> str:
        """The assignment that starts a line with `start`, with the lines that continue it (indented)."""
        lines = text.split("\n")
        found = [index for index, line in enumerate(lines) if line.startswith(start)]
        if len(found) != 1:
            raise AssertionError("%r starts %d lines" % (start, len(found)))
        index = found[0]
        taken = [lines[index]]
        while lines[index + 1].startswith(" " * 8) and not lines[index + 1].lstrip().startswith("#"):
            index += 1
            taken.append(lines[index])
        return "\n".join(taken)

    def test_every_table_is_the_tags(self):
        for start in self.LINES:
            self.assertEqual(self.statement(self.ours, start), self.statement(self.tag, start), start)

    def test_every_function_that_reads_them_is_the_tags(self):
        for name in self.FUNCTIONS:
            self.assertEqual(proofs.function_text(self.ours, name), proofs.function_text(self.tag, name), name)


@unittest.skipUnless(proofs.POWERSHELL.is_file(), "Windows PowerShell")
class ConvertStateForPutBackTests(unittest.TestCase):
    """Convert-StateForPutBack alone, with the core stood in: which schema each Python version is converted to, and how
    the one `downgrade:` line is read (Convert-StateForOlder's rule)."""

    @classmethod
    def setUpClass(cls):
        cls.text = (ROOT / "src" / "setup" / "rust" / "install.ps1").read_bytes().decode("utf-8").replace("\r\n", "\n")
        cls.tables = "\n".join(CopiedTablesTests.statement(cls.text, start)
                               for start in CopiedTablesTests.LINES + ("$StateSchemaBefore = ",))
        cls.functions = "\n".join(proofs.function_text(cls.text, name) for name in
                                  CopiedTablesTests.FUNCTIONS + ("Convert-StateForPutBack",))

    def convert(self, version: str, lines=("downgrade: converted 1 0 0 0 0",), code: int = 0, state: bool = True):
        with tempfile.TemporaryDirectory(prefix="car-undo-state-convert-") as folder:
            home = Path(folder)
            (home / "config").mkdir()
            if state:
                (home / "config" / "state.sqlite").write_bytes(b"")
            core = home / "core.exe"
            core.write_bytes(b"")
            said = "".join("$script:SetupLines.Add('%s')\n" % line.replace("'", "''") for line in lines)
            script = ("Set-StrictMode -Version 2.0\n$ErrorActionPreference = 'Stop'\n" + self.tables + "\n"
                      + self.functions + "\n"
                      + "$OwnedHome = '%s'\n$Core = '%s'\n" % (home, core)
                      + "function Invoke-Setup {\n    param([string[]]$Arguments)\n"
                      + "    Write-Host ('asked ' + (@($Arguments) -join ' '))\n"
                      + "    $script:SetupLines = New-Object System.Collections.Generic.List[string]\n"
                      + said + "    return %d\n}\n" % code
                      + "Write-Host ('answer ' + (Convert-StateForPutBack -Version '%s'))\n" % version)
            done = subprocess.run([str(proofs.POWERSHELL), "-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy",
                                   "Bypass", "-Command", script], capture_output=True, encoding="utf-8",
                                  errors="replace", timeout=120, creationflags=proofs.NO_WINDOW,
                                  stdin=subprocess.DEVNULL)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        asked = [line[len("asked "):] for line in done.stdout.splitlines() if line.startswith("asked ")]
        answer = [line[len("answer "):] for line in done.stdout.splitlines() if line.startswith("answer ")]
        return asked, answer[0]

    def test_each_version_is_converted_to_its_own_schema(self):
        cases = {"0.5.2": 2, "0.5.7": 2, "0.6.0": 3, "0.6.10": 3, "0.6.11-alpha": 3, "0.6.11-alpha.2": 3,
                 "0.6.11-beta": 4, "0.6.14": 4, "0.6.15": 4, "0.6.16-alpha": 4}
        for version, schema in cases.items():
            asked, answer = self.convert(version)
            self.assertEqual(asked, ["downgrade-state --to %d --stop-watcher" % schema], version)
            self.assertEqual(answer, "converted 1 0 0 0 0", version)

    def test_a_version_on_schema_5_asks_nothing(self):
        for version in ("0.6.15-beta", "0.6.16-beta", "0.6.16", "0.6.20-beta.3", "0.6.26"):
            self.assertEqual(self.convert(version), ([], "kept"), version)

    def test_no_state_or_an_unread_version_asks_nothing(self):
        self.assertEqual(self.convert("0.6.10", state=False), ([], "kept"))
        for version in ("", "0.6", "0.6.10-dev", "v0.6.10"):
            self.assertEqual(self.convert(version), ([], "unread"), version)

    def test_the_line_is_read_as_the_bootstrap_reads_it(self):
        cases = [
            (("downgrade: converted 007 1 2 3 1",), 0, "converted 7 1 2 3 1"),
            (("downgrade: nothing",), 0, "nothing"),
            (("downgrade: watcher-running",), 3, "watcher-running"),
            (("downgrade: failed",), 1, "failed"),
            (("downgrade: nothing",), 1, "failed"),
            (("downgrade: watcher-running",), 0, "failed"),
            (("downgrade: converted 1 0 0 0 0",), 2, "failed"),
            (("downgrade: converted 1 0 0 0 2",), 0, "failed"),
            (("downgrade: converted 1 0 0 0",), 0, "failed"),
            (("downgrade: nothing", "downgrade: nothing"), 0, "failed"),
            ((), 0, "failed"),
            (("state rewritten as schema 3",), 0, "failed"),
            (("Downgrade: nothing",), 0, "failed"),
        ]
        for lines, code, answer in cases:
            self.assertEqual(self.convert("0.6.10", lines=lines, code=code)[1], answer, (lines, code))


if __name__ == "__main__":
    unittest.main()
