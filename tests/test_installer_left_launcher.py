"""The Rust installer removes the watcher launcher a Python version left in the home (beta.3's live check, V4 note 4).

After an update from v0.6.26 to v0.6.27-beta.3 the home still held v0.6.26's `watcher-launcher.py` (36,829 bytes); a home
made fresh by beta.2 or beta.3 has none. Nothing of this version reads it: car-control's start paths take it only where
there is no host (`rust_installed` - the host and runtime.json - is the rule in a Rust home), and the Rust uninstall already
removes it. Going back to v0.6.26 does not need it kept: that installer's plugin_setup.install_launcher copies it on every
install. So the installer's new `Remove-LeftLauncher` takes it away once the new setup has run (after Complete-Migration,
so Undo-Migration still finds the Python version whole), on every update and repair.

Proofs: the function itself, run in PowerShell on a scratch home with the installer's own Remove-OwnedItem (it removes the
launcher and nothing else, and is quiet where there is none); where the
installer calls it; that the Rust code reads the file nowhere but in the Python-version branches; and that the tag's own
installer writes its launcher again.

    PYTHONPATH="src;tests" python -m unittest test_installer_left_launcher

Nothing here touches the real install, the registry or a watcher: the home is a scratch folder.
"""
from __future__ import annotations

import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
INSTALLER = (ROOT / "src" / "setup" / "rust" / "install.ps1").read_text(encoding="utf-8")
POWERSHELL = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
NAME = "watcher-launcher.py"


def function_text(name: str) -> str:
    found = re.search(r"^function %s \{.*?^\}\r?$" % re.escape(name), INSTALLER, re.M | re.S)
    if found is None:
        raise AssertionError("the installer has no function %s" % name)
    return found.group(0)


def run_function(home: Path) -> subprocess.CompletedProcess:
    """Remove-LeftLauncher with the installer's own Remove-OwnedItem and its helpers, on a scratch $OwnedHome."""
    script = "\n".join([
        "$ErrorActionPreference = 'Stop'", "Set-StrictMode -Version 2.0",
        "function Warn { param([string]$m) Write-Host ('WARN ' + $m) }",
        function_text("Resolve-Canonical"), function_text("Test-PathInside"), function_text("Remove-OwnedItem"),
        function_text("Remove-LeftLauncher"),
        "$OwnedHome = '%s'" % str(home).replace("'", "''"),
        "Remove-LeftLauncher",
        "Write-Host done",
    ])
    return subprocess.run([str(POWERSHELL), "-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                           "-Command", script], capture_output=True, encoding="utf-8", errors="replace", timeout=120,
                          creationflags=NO_WINDOW, stdin=subprocess.DEVNULL)


class LeftLauncherTests(unittest.TestCase):
    def setUp(self):
        self.folder = Path(tempfile.mkdtemp(prefix="car-left-launcher-"))
        self.addCleanup(shutil.rmtree, self.folder, True)

    def test_the_launcher_a_python_version_left_is_removed_and_nothing_else(self):
        home = self.folder / "home"
        (home / "app" / "bin").mkdir(parents=True)
        (home / "config").mkdir()
        kept = {"runtime.json": "{}", "CodexAutoResumeSettings.exe": "x", "config/state.sqlite": "s",
                "app/bin/CodexAutoResume.exe": "h"}
        for name, text in kept.items():
            (home / name).write_text(text, encoding="utf-8")
        (home / NAME).write_text("# v0.6.26's launcher\n", encoding="utf-8")
        done = run_function(home)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertFalse((home / NAME).exists())
        for name, text in kept.items():
            self.assertEqual((home / name).read_text(encoding="utf-8"), text, name)
        self.assertNotIn("WARN", done.stdout)
        self.assertEqual(done.stdout.split(), ["done"])

    def test_a_home_without_one_is_left_as_it_is_without_a_word(self):
        home = self.folder / "fresh"
        home.mkdir()
        (home / "runtime.json").write_text("{}", encoding="utf-8")
        done = run_function(home)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(done.stdout.split(), ["done"])
        self.assertEqual(sorted(path.name for path in home.iterdir()), ["runtime.json"])

    def test_the_installer_calls_it_after_the_migration_is_completed_and_undo_never_does(self):
        call = INSTALLER.index("    Remove-LeftLauncher\r\n") if "\r\n" in INSTALLER else INSTALLER.index("    Remove-LeftLauncher\n")
        complete = INSTALLER.index("if ($fromPython) { Complete-Migration -Moved $moved }")
        self.assertGreater(call, complete, "after the new setup has run and the migration is completed")
        self.assertEqual(len(re.findall(r"^\s*Remove-LeftLauncher\b", INSTALLER, re.M)), 1)
        self.assertNotIn("Remove-LeftLauncher", function_text("Undo-Migration"))
        self.assertNotIn("Remove-LeftLauncher", function_text("Complete-Migration"))
        # The failure paths that put the Python version back leave before the call.
        self.assertLess(INSTALLER.index("Undo-Migration -Moved $moved -WasRunning $watcherWasRunning"), call)

    def test_the_rust_code_reads_the_launcher_only_where_there_is_no_host(self):
        """What makes removal safe: each reader of the file in car-control is behind the Python-installation branch."""
        lifecycle = (ROOT / "src" / "rust" / "crates" / "car-control" / "src" / "lifecycle.rs").read_text(encoding="utf-8")
        codexstart = (ROOT / "src" / "rust" / "crates" / "car-control" / "src" / "codexstart.rs").read_text(encoding="utf-8")
        host_branch = lifecycle.index("host_program(&home).is_file()")
        self.assertLess(host_branch, lifecycle.index("home.join(LAUNCHER)"), "start_watcher: the host first")
        self.assertIn("if !self.rust_installed() && !self.home_dir().join(LAUNCHER).is_file()", codexstart)
        self.assertIn("if car_platform::startup::host_program(&home).is_file() {", codexstart)

    def test_going_back_to_v0626_writes_its_own_launcher_again(self):
        shown = subprocess.run(["git", "show", "v0.6.26:scripts/plugin_setup.py"], cwd=str(ROOT), capture_output=True,
                               encoding="utf-8", errors="replace", creationflags=NO_WINDOW, stdin=subprocess.DEVNULL)
        if shown.returncode != 0:
            if os.environ.get("CI"):
                self.fail("the tag v0.6.26 is not in the checkout: " + shown.stderr)
            self.skipTest("the tag v0.6.26 is not in this checkout")
        text = shown.stdout
        self.assertIn('shutil.copyfile(PLUGIN_ROOT / "scripts" / "watcher_launcher.py", launcher)', text)
        # Setup installs it unconditionally - whatever the home held before.
        self.assertIn('install_launcher(home, "plugin" if installed_as_plugin() else "local")', text)


if __name__ == "__main__":
    unittest.main()
