"""An advanced uninstall that keeps the data, then an advanced reinstall, keeps the armed capabilities.

v0.6.26's uninstall notes the edition it took away, beside the state it keeps (`config\\edition-left.txt`,
commands/install.py `_note_edition_left`: the RUNNING edition's name, text mode, so `advanced\\r\\n`), and the installer
reads it: an advanced installation that comes back over its own advanced state is the same edition, and its choices stay
as an update keeps them (K2, as the maintainer amended it on 2026-10-18); the standard edition's word, or no note, means the
advanced edition is entered, and the installer tells setup `--edition-from standard`, which turns every capability
off. The Rust core wrote `standard\\r\\n` whatever edition ran, so on the advanced edition every capability would have
started off after such a reinstall.

Each proof runs src/setup/rust/install.ps1 whole on a scratch home, in Windows PowerShell 5.1 under Set-StrictMode
2.0 as the bootstrap runs an installer, with test_rust_install's Scratch, stage and stand-ins (the stub core hands every
command to tests/install_double.py). This module's wrapper makes two of the stub core's answers real:

* `uninstall` (what `-Uninstall` asks of the installed core) also runs the REAL advanced core's `uninstall`, which is
  what notes the edition: the advanced core built with car-platform's `proof-registry` feature into
  src/advanced/rust/target/proofreg (a registry that is the scratch hive CAR_PROOF_REGISTRY_HIVE names, never HKCU or HKLM),
  copied into a scratch app\\bin with the advanced package's marker beside it in app\\src - where the core looks for the
  edition it runs as - and its Start-menu, Desktop and Codex folders the scratch's;
* `setup --edition-from <edition>` turns every capability of the advanced settings off, as the advanced core's setup does
  when the edition is entered (car-adv plug.rs `edition_changed`, as test_rust_install_undo_state's wrapper stands it in).

Nothing here shows a window, touches the real install, its registry values or its watcher, starts or reads this PC's
Codex, or reaches the network.
"""
from __future__ import annotations

from contextlib import closing
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
_TESTS = str(ROOT / "tests")
if _TESTS not in sys.path:
    sys.path.insert(0, _TESTS)

import test_rust_install as proofs  # noqa: E402
from rustdiff import refguard  # noqa: E402

PROOF = ROOT / "src" / "advanced" / "rust" / "target" / "proofreg" / "release" / "codex-auto-resume.exe"
PROOF_BUILD = ("CAR_PROOF_REGISTRY_BUILD=1 cargo build --release --locked -p car-adv-bin --bin codex-auto-resume "
               "--features car-platform/proof-registry --target-dir target/proofreg (in src/advanced/rust/, after "
               ". tools/rustflags.sh release in src/rust/)")
MARK = b"car-proof-registry-build"
NOTE = "config/edition-left.txt"
SIGN_IN_NOTE = "config/sign-in-left.txt"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)

WRAPPER = r'''import os, sqlite3, subprocess, sys
sys.path.insert(0, %(tests)r)
import install_double
import native_install_core
words = sys.argv[1:]
home = install_double.home_path()
if words[:1] == ["setup"]:
    # The advanced core's setup, asked to enter the edition: every capability off (car-adv plug.rs edition_changed).
    advanced = home / "config" / "advanced" / "advanced.sqlite"
    if "--edition-from" in words and install_double.edition_of(home) == "advanced" and advanced.is_file():
        db = sqlite3.connect(advanced)
        db.execute("UPDATE capabilities SET armed = 0")
        db.commit()
        db.close()
    sys.exit(native_install_core.main(words))
if words[:1] == ["uninstall"]:
    code = native_install_core.main(words)
    if code != 0:
        sys.exit(code)
    # The REAL advanced core's own uninstall, on this scratch home, its registry the scratch hive (never HKCU).
    environment = {name: value for name, value in os.environ.items()
                   if not name.upper().startswith(("CODEX_AUTO_RESUME_TEST_CORE", "CAR_DOUBLE"))}
    environment.update(CODEX_AUTO_RESUME_CODEX_EXE=str(home / "no-codex" / "codex.exe"), CAR_NO_REAL_ENGINE="1",
                       CAR_PROOF_REGISTRY_HIVE=os.environ["CAR_EDFIX_HIVE"],
                       CODEX_AUTO_RESUME_DESKTOP=os.environ["CAR_EDFIX_DESKTOP"])
    done = subprocess.run([os.environ["CAR_EDFIX_REAL_CORE"]] + words, env=environment, capture_output=True,
                          stdin=subprocess.DEVNULL, timeout=180, creationflags=install_double.NO_WINDOW)
    sys.stdout.write(done.stdout.decode("utf-8", "replace"))
    sys.stderr.write(done.stderr.decode("utf-8", "replace"))
    sys.exit(done.returncode)
sys.exit(native_install_core.main(words))
'''


def missing_build() -> str | None:
    if sys.platform != "win32":
        return "the installers are Windows PowerShell"
    if proofs.SKIP:
        return proofs.SKIP
    if not PROOF.is_file():
        return "not built: %s (%s)" % (PROOF, PROOF_BUILD)
    return None


SKIP = missing_build()


@unittest.skipIf(SKIP, SKIP or "")
class EditionLeftProofs(unittest.TestCase):
    said = proofs.InstallerProofs.said

    def setUp(self):
        self.work = tempfile.TemporaryDirectory(prefix="car-edition-left-")
        self.scratch = proofs.Scratch(Path(self.work.name))
        self.addCleanup(self.work.cleanup)
        self.addCleanup(self.scratch.stop)
        folder = self.scratch.folder
        self.wrapper = folder / "edition_left_core.py"
        self.wrapper.write_text(WRAPPER % {"tests": _TESTS}, encoding="utf-8")
        self.config = self.scratch.home / "config"
        # The real core where an advanced installation has it: app\bin\codex-auto-resume.exe with the advanced package's
        # marker in app\src, which is where the core looks for the edition it runs as.
        self.real = folder / "real-core" / "app" / "bin" / "codex-auto-resume.exe"
        self.real.parent.mkdir(parents=True)
        shutil.copyfile(PROOF, self.real)
        marker = folder / "real-core" / "app" / "src" / "codex_auto_resume_advanced" / "__init__.py"
        marker.parent.mkdir(parents=True)
        marker.write_text("", encoding="utf-8")
        (folder / "desktop").mkdir()
        self.hive = folder / "registry.hive"

    def core(self, **extra) -> dict:
        environment = {"CODEX_AUTO_RESUME_TEST_CORE_SCRIPT": str(self.wrapper), "CAR_EDFIX_REAL_CORE": str(self.real),
                       "CAR_EDFIX_HIVE": str(self.hive), "CAR_EDFIX_DESKTOP": str(self.scratch.folder / "desktop")}
        environment.update(extra)
        environment.update({"CAR_NO_REAL_ENGINE": "1", refguard.ENGINE_VARIABLE: refguard.NO_CODEX})
        return environment

    def armed(self) -> list:
        with closing(sqlite3.connect(self.config / "advanced" / "advanced.sqlite")) as db:
            return db.execute("SELECT name, armed FROM capabilities ORDER BY name").fetchall()

    def advanced_installed(self):
        """The Rust advanced edition installed by its own installer, then a person's settings with two capabilities
        armed (written after the install, as a person's choices are)."""
        rust = proofs.rust_stage(self.scratch.folder, "advanced", self.scratch.lock)
        done = self.scratch.install(rust, "-Silent", **self.core())
        self.assertEqual(done.returncode, 0, self.said(done))
        proofs.add_state(self.scratch, "advanced")
        advanced = self.config / "advanced" / "advanced.sqlite"
        advanced.unlink()
        proofs.write_store(advanced, 9, "CREATE TABLE capabilities (name TEXT, armed INTEGER)",
                           "INSERT INTO capabilities VALUES ('example-one', 1)",
                           "INSERT INTO capabilities VALUES ('example-two', 1)")
        return rust

    def uninstall_keeping_the_data(self, rust: Path) -> None:
        done = self.scratch.install(rust, "-Uninstall", "-Silent", **self.core())
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertIn("Removed. Settings and pending recoveries were kept.", done.stdout)
        # The real core ran: its own words of the uninstall are in what the installer printed, and nothing is left running.
        self.assertFalse(self.scratch.running())
        self.assertEqual(self.armed(), [("example-one", 1), ("example-two", 1)], "the uninstall kept the settings")

    def setup_calls(self) -> list:
        return [call for call in self.scratch.calls("core") if call.split(" ")[0] == "setup"]

    def test_the_proof_core_is_marked_and_nothing_here_reaches_hkcu(self):
        self.assertIn(MARK, PROOF.read_bytes())
        self.assertNotIn(MARK, (proofs.RELEASE["advanced"] / "codex-auto-resume.exe").read_bytes())

    def test_an_advanced_uninstall_notes_advanced_and_the_reinstall_keeps_the_armed_capabilities(self):
        rust = self.advanced_installed()
        self.uninstall_keeping_the_data(rust)
        # The note is the real core's: the edition that ran, as v0.6.26 writes it in text mode on Windows.
        self.assertEqual((self.scratch.home / NOTE).read_bytes(), b"advanced\r\n")
        done = self.scratch.install(rust, "-Silent", **self.core())
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertIn("Installed and running.", done.stdout)
        # The installer read the note, took the reinstall for the same edition coming back, and told setup nothing about
        # an edition change: the capabilities are as they were.
        self.assertEqual(len(self.setup_calls()), 2, self.setup_calls())
        self.assertTrue(all("--edition-from" not in call for call in self.setup_calls()), self.setup_calls())
        self.assertEqual(self.armed(), [("example-one", 1), ("example-two", 1)])

    def reinstalled_over(self, note: bytes | None):
        """An advanced uninstall that keeps the data, the note it left replaced by `note` (None: taken away, as an
        uninstall by an older version leaves none), and the reinstall."""
        rust = self.advanced_installed()
        self.uninstall_keeping_the_data(rust)
        note_file = self.scratch.home / NOTE
        self.assertEqual(note_file.read_bytes(), b"advanced\r\n")
        # The start at sign-in was off in the registry the real core reads - the scratch hive, where the stand-in's setup
        # wrote none - and the reinstall keeps it so.
        self.assertEqual((self.scratch.home / SIGN_IN_NOTE).read_bytes(), b"off\r\n")
        if note is None:
            note_file.unlink()
        else:
            note_file.write_bytes(note)
        done = self.scratch.install(rust, "-Silent", **self.core())
        self.assertEqual(done.returncode, 0, self.said(done))
        return done

    def test_the_note_the_core_used_to_write_makes_the_reinstall_start_every_capability_off(self):
        r"""What an advanced uninstall left previously (`standard\r\n`): the installer enters the edition from the
        standard one, as it does where no note was written (an uninstall by an older version)."""
        self.reinstalled_over(b"standard\r\n")
        self.assertEqual(self.setup_calls()[-1], "setup --edition-from standard --no-startup", self.setup_calls())
        self.assertEqual(self.armed(), [("example-one", 0), ("example-two", 0)])

    def test_no_note_at_all_is_the_cautious_reading(self):
        self.reinstalled_over(None)
        self.assertEqual(self.setup_calls()[-1], "setup --edition-from standard --no-startup", self.setup_calls())
        self.assertEqual(self.armed(), [("example-one", 0), ("example-two", 0)])


if __name__ == "__main__":
    unittest.main()
