"""Interrupted removals and uninstaller ownership on scratch homes with the installer doubles."""
from __future__ import annotations

from pathlib import Path
import sys
import tempfile
import unittest

_TESTS = str(Path(__file__).resolve().parent)
if _TESTS not in sys.path:
    sys.path.insert(0, _TESTS)

import test_rev_install as rev  # noqa: E402

from codex_auto_resume import diagnostics  # noqa: E402


class UninstallThenInstall(rev.Installs):
    """An uninstall that keeps the data stops half way, and the person installs again instead of finishing it."""

    kept = rev.UninstallCutShort.kept

    def assert_as_before(self, done):
        said = self.said(done)
        self.assertTrue(self.scratch.registered().get("run"), "the start at sign-in was on before the uninstall: " + said)
        self.assertEqual(self.scratch.running_as(), "rust", "nothing is recovered: " + said)

    def test_after_a_held_file(self):
        stage = self.stage("standard")
        self.ok(stage)
        with open(self.scratch.home / "app" / "LICENSE", "rb"):
            stopped = self.scratch.install(stage, "-Silent", "-Uninstall")
        self.assertEqual(stopped.returncode, 1, self.said(stopped))
        self.assertEqual((self.scratch.home / "config/sign-in-left.txt").read_text(encoding="ascii").strip(), "on")
        done = self.scratch.install(stage, "-Silent")
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assert_as_before(done)

    def test_silent_keeps_sign_in_off_after_a_held_file(self):
        stage = self.stage("advanced")
        self.ok(stage)
        rev.SignInChoice.switch_off(self)
        with open(self.scratch.home / "app" / "LICENSE", "rb"):
            stopped = self.scratch.install(stage, "-Silent", "-Uninstall")
        self.assertEqual(stopped.returncode, 1, self.said(stopped))
        self.ok(stage)
        self.assertFalse(self.scratch.registered().get("run"))
        self.assertEqual(self.scratch.running_as(), "rust")

    def cut(self, edition):
        stage = self.stage(edition)
        self.ok(stage)
        kept = self.scratch.home / "uninstall" / "install.ps1"
        whole = kept.read_bytes()
        anchor = b"            if ($stuck.Count -gt 0 -and $retryNeeds -contains $programEntry.Name) { continue }\r\n"
        kept.write_bytes(whole.replace(
            anchor, b"            if ($programEntry.Name -eq 'bin') { $null = Remove-OwnedItem $programEntry.FullName; "
            b"[Environment]::Exit(86) }\r\n" + anchor))
        cut = self.kept()
        self.assertEqual(cut.returncode, 86, self.said(cut))
        done = self.scratch.install(stage, "-Silent")
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assert_as_before(done)

    def test_after_a_restart(self):
        self.cut("standard")

    def test_after_a_restart_advanced(self):
        self.cut("advanced")


class InterruptedCopy(unittest.TestCase):
    def check_copy(self, contents):
        from test_installer_signin_kept import run_ps
        with tempfile.TemporaryDirectory(prefix="car-v0629-fixbeta2-copy-") as root:
            home = Path(root)
            folder = home / "uninstall"
            folder.mkdir()
            (folder / "install.ps1.writing").write_bytes(contents)
            code, output = run_ps("Get-NotOurs $OwnedHome", home)
            self.assertEqual((code, output.strip()), (0, ""))
            (folder / "install.ps1").write_bytes(contents)
            code, output = run_ps("Get-NotOurs $OwnedHome", home)
            self.assertEqual((code, output.strip()), (0, r"uninstall\install.ps1"))

    def test_empty_copy(self):
        self.check_copy(b"")

    def test_cut_off_copy(self):
        self.check_copy(b"<#\r\n    Instal")


class SomebodysUninstallFolder(rev.Installs):
    """A folder that holds a person's own uninstall\\install.ps1 and nothing else the installer knows. A marker can already exist."""

    def test_their_script_is_not_written_over(self):
        stage = self.stage("standard")
        home = self.scratch.home
        theirs = home / "uninstall" / "install.ps1"
        theirs.parent.mkdir(parents=True)
        theirs.write_text("# somebody's own script", encoding="ascii")
        (home / ".owned-by-codex-auto-resume").write_text("Created by codex-auto-resume.", encoding="ascii")
        done = self.scratch.install(stage, "-Silent")
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertIn(r"uninstall\install.ps1", done.stdout)
        self.assertEqual(theirs.read_text(encoding="utf-8-sig")[:23], "# somebody's own script")


class SecondWebAddress(unittest.TestCase):
    """The Rust redactor hides the same (its `diagnostics` command was run on these lines)."""

    def test_the_name_and_password_of_a_second_address_are_hidden(self):
        redact = diagnostics.Redactor()
        redact._user = "ExampleUser"
        for line in ("HTTP_PROXY=http://a.example:80;HTTPS_PROXY=http://ana:secret1@10.0.0.2:3128",
                     "NO: http://a.example:80,http://ana:secret1@10.0.0.2:80",
                     "error for url (https://a.example/cb?redirect=https://ana:secret1@10.0.0.2/)"):
            with self.subTest(line):
                self.assertNotIn("secret1", redact.text(line))


if __name__ == "__main__":
    unittest.main()
