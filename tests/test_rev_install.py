"""What a second reading of the installer found (REV-INST-1 to REV-INST-12): folders that are somebody's, an edition entered
with features still armed, an uninstall that stops half way, and the start at sign-in a person switched off.

Every test runs install.ps1 whole on a scratch home, as tests/test_bughunt_install.py does, with its stand-ins. Nothing here
shows a window, touches the real install, its registry values or its watcher, or reaches the network.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import sys
import tempfile
import unittest

_TESTS = str(Path(__file__).resolve().parent)
if _TESTS not in sys.path:
    sys.path.insert(0, _TESTS)

import test_bughunt_install as bughunt  # noqa: E402
import test_installer_signin_kept as signin  # noqa: E402
import test_rust_install as proofs  # noqa: E402

COPIED = "if ($plan.Count -gt 0) { Write-CopyJournal -Path $Journal -Root $OwnedHome -Entries $plan -Copied }"


class Installs(bughunt.Installs):
    def ok(self, stage: Path, *switches: str, **env):
        done = self.scratch.install(stage, "-Silent", *switches, **env)
        self.assertEqual(done.returncode, 0, self.said(done))
        return done

    def cut_after(self, stage: Path, anchor: str, *switches: str, **env):
        """The run ends right after the line that starts with `anchor`, without its `finally`: the power goes."""
        script = stage / "install" / "install.ps1"
        whole = script.read_bytes()
        lines = whole.splitlines(keepends=True)
        hits = [at for at, line in enumerate(lines) if line.strip().startswith(anchor.encode())]
        self.assertEqual(len(hits), 1, anchor)
        lines.insert(hits[0] + 1, b"        [Environment]::Exit(86)\r\n")
        try:
            script.write_bytes(b"".join(lines))
            cut = self.scratch.install(stage, "-Silent", *switches, **env)
        finally:
            script.write_bytes(whole)
        self.assertEqual(cut.returncode, 86, self.said(cut))
        return cut

    def words(self, name: str) -> list:
        return [words for words in self.scratch.calls("core") if words.split(" ")[0] == name]


class SomebodysFolder(Installs):
    """REV-INST-1: a home that holds a folder named as Windows would open ours is refused, and nothing in it goes."""

    def test_a_folder_the_installer_would_replace_or_delete_is_refused(self):
        stage = self.stage("standard")
        home = self.scratch.home
        for name in ("App", "runtimes"):
            with self.subTest(name):
                theirs = home / name / "notes.txt"
                theirs.parent.mkdir(parents=True)
                theirs.write_text("somebody's", encoding="ascii")
                done = self.scratch.install(stage, "-Silent")
                self.assertEqual(done.returncode, 1, self.said(done))
                self.assertIn("nothing was installed", done.stdout)
                self.assertEqual([str(path.relative_to(home)) for path in home.rglob("*") if path.is_file()],
                                 [os.path.join(name, "notes.txt")])
                theirs.unlink()
                theirs.parent.rmdir()


class AdvancedEntered(Installs):
    """REV-INST-2 and REV-INST-4: what an earlier advanced installation left armed is off before a file of the advanced
    edition is in place, so nothing that starts it - the next sign-in, an uninstall and a reinstall - finds it on."""

    def setUp(self):
        super().setUp()
        self.standard, self.advanced = self.stage("standard"), self.stage("advanced")
        self.armed = self.scratch.home / "config" / "advanced" / "armed"

    def arm(self):
        self.armed.parent.mkdir(parents=True, exist_ok=True)
        self.armed.write_text("on", encoding="ascii")

    def test_a_restart_between_the_copy_and_setup_finds_every_feature_off(self):
        self.ok(self.standard)
        self.arm()
        self.cut_after(self.advanced, COPIED, "-AllowEditionChange")
        self.assertTrue(self.scratch.registered()["run"], "the sign-in value starts what is in app\\bin now")
        self.assertFalse(self.armed.exists(), "the advanced watcher would run what was left armed")

    def test_an_uninstall_after_that_restart_does_not_bring_them_back(self):
        self.ok(self.standard)
        self.arm()
        self.cut_after(self.advanced, COPIED, "-AllowEditionChange")
        self.ok(self.advanced, "-Uninstall")
        self.assertEqual((self.scratch.home / "config/edition-left.txt").read_text(encoding="ascii").strip(), "advanced")
        self.ok(self.advanced)
        self.assertFalse(self.armed.exists())

    def test_over_kept_data_of_the_standard_edition_too(self):
        self.ok(self.standard)
        self.arm()
        self.ok(self.standard, "-Uninstall")
        self.cut_after(self.advanced, COPIED)
        self.assertFalse(self.armed.exists())

    def test_where_they_cannot_be_turned_off_nothing_is_installed(self):
        self.ok(self.standard)
        self.arm()
        before = self.scratch.snapshot()
        done = self.scratch.install(self.advanced, "-Silent", "-AllowEditionChange", CAR_DOUBLE_FAIL="core:enter-edition")
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertIn("nothing was installed", done.stdout)
        proofs.InstallerProofs.assert_rust_installed(self, "standard", self.standard)
        self.assertEqual(self.scratch.snapshot(), before)
        self.assertEqual(self.scratch.running_as(), "rust", "the watcher that was stopped runs again")
        self.ok(self.advanced, "-AllowEditionChange")
        self.assertFalse(self.armed.exists())

    def test_the_same_edition_keeps_its_choices(self):
        self.ok(self.advanced)
        self.arm()
        self.ok(self.advanced)
        self.assertTrue(self.armed.exists(), "a repair")
        self.ok(self.advanced, "-Uninstall")
        self.ok(self.advanced)
        self.assertTrue(self.armed.exists(), "the same edition coming back (K2)")
        self.assertEqual(self.words("enter-edition"), [])


if __name__ == "__main__":
    unittest.main()
