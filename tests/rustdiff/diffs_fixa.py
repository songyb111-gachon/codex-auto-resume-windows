r"""Seat fixa (stage 2, the audit): the FIX groups of AUDIT-CLASSIFY-draft.md whose difference from v0.6.26 no other family
shows - each as a case an entry of intended.json names, with the reference's old answer and Rust's new one.

* F9Diff - the shipped installer script: v0.6.26's src/setup/python/install.ps1 carries a BEL byte (0x07) in a comment (an
  `\a` read as an escape when the line was written); the Rust installer's comment is written as meant.

Every other group of seat fixa is shown in the family that already diffs its code (diffs_watcher_loop, diffs_watcher_launcher,
diffs_bridge_acting, diffs_classify_*, diffs_settings_*, diffs_codex_*), through `intended.held`.
"""
from __future__ import annotations

from pathlib import Path
import subprocess

from rustdiff import diffs, intended, reference

ROOT = Path(__file__).resolve().parents[2]
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
RECORD: list[str] = []


def control_bytes(data: bytes) -> list:
    """The C0 control bytes of a script other than TAB, CR and LF, by value, in order of appearance."""
    return [byte for byte in data if byte < 32 and byte not in (9, 10, 13)]


class F9Diff(diffs.Base):
    def test_the_installer_script_holds_no_control_byte(self):
        shown = subprocess.run(["git", "show", "%s:build/install/install.ps1" % reference.TAG], capture_output=True,
                               cwd=str(ROOT), creationflags=NO_WINDOW)
        self.assertEqual(shown.returncode, 0, shown.stderr)
        ours = (ROOT / "src" / "setup" / "rust" / "install.ps1").read_bytes()
        intended.held(self, "src/setup/python/install.ps1's control bytes", control_bytes(shown.stdout), control_bytes(ours))
        self.assertEqual(control_bytes(ours), [], "the Rust installer script holds a control byte")
        RECORD.append("fixa F9: the installer script's control bytes - reference %s, rust none"
                      % control_bytes(shown.stdout))
