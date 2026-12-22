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


if __name__ == "__main__":
    unittest.main()
