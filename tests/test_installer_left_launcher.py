"""The installation removes the watcher launcher a Python version left in the home (beta.3's live check, V4 note 4).

After an update from v0.6.26 to v0.6.27-beta.3 the home still held v0.6.26's `watcher-launcher.py` (36,829 bytes); a home
made fresh by beta.2 or beta.3 has none. Nothing of this version reads it: car-control's start paths take it only where
there is no host (`rust_installed` - the host and runtime.json - is the rule in a Rust home), and the uninstall already
removes it. Going back to v0.6.26 does not need it kept: that installer's plugin_setup.install_launcher copies it on every
install. So the installation takes it away once the new setup has been accepted, on every update and repair, and a
version that is put back still has its own.

Proofs: where car-deploy retires it (that it goes with an accepted setup and stays with a version put back is run in
car-deploy, `the_launcher_a_python_version_left_goes_with_it_and_stays_where_it_is_put_back`); that the Rust code reads
the file nowhere but in the Python-version branches; and that the tag's own installer writes its launcher again.

    PYTHONPATH="src;tests" python -m unittest test_installer_left_launcher

Nothing here touches the real install, the registry or a watcher: the home is a scratch folder.
"""
from __future__ import annotations

import os
from pathlib import Path
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[1]
DEPLOY = ROOT / "src" / "rust" / "crates" / "car-deploy" / "src"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
NAME = "watcher-launcher.py"


class LeftLauncherTests(unittest.TestCase):
    def test_the_installation_retires_it_once_the_new_setup_is_accepted_and_nowhere_else(self):
        named = [path.relative_to(DEPLOY).as_posix() for path in sorted(DEPLOY.rglob("*.rs"))
                 if NAME in path.read_text(encoding="utf-8")]
        self.assertEqual(named, ["forward/setup.rs", "removal/programs.rs"], "no other phase and no way back names it")
        setup = (DEPLOY / "forward" / "setup.rs").read_text(encoding="utf-8")
        commit = setup.index("fn commit(")
        self.assertGreater(setup.index('Records::retire(self.home, "%s")' % NAME), setup.index("self.begin(Committing", commit),
                           "after the new setup has run and its result is kept")
        self.assertEqual(setup.count(NAME), 1)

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
