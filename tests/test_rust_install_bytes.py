r"""F9 (AUDIT-v0628, seat fixa): the Rust edition's shipped scripts hold no control byte.

v0.6.26's src/setup/python/install.ps1 carries a BEL byte (0x07) in a comment: `app\app.old-<stamp>` was written with an `\a`
that became the control byte. The Rust installer (src/setup/rust/install.ps1) says what the comment meant, and no
script of the Rust payload holds a C0 control other than TAB, CR or LF. The Python tree's installer is frozen at
v0.6.26 and keeps its byte.
"""
from __future__ import annotations

from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
for _folder in (ROOT / "scripts" / "build",):
    if str(_folder) not in sys.path:
        sys.path.insert(0, str(_folder))

import rust_release  # noqa: E402


def controls(data: bytes) -> list:
    return [(at, byte) for at, byte in enumerate(data) if byte < 32 and byte not in (9, 10, 13)]


class ShippedScriptBytesTests(unittest.TestCase):
    def test_no_script_of_the_rust_payload_holds_a_control_byte(self):
        scripts = sorted((ROOT / "src" / "setup" / "rust").glob("*.ps1")) + [rust_release.INSTALLER]
        self.assertTrue(scripts)
        for path in scripts:
            self.assertEqual(controls(path.read_bytes()), [], "%s holds a control byte" % path)

    def test_the_comment_is_written_as_meant(self):
        text = rust_release.INSTALLER.read_text(encoding="utf-8")
        self.assertIn("(app" + chr(92) + "app.old-<stamp>)", text)


if __name__ == "__main__":
    unittest.main()
