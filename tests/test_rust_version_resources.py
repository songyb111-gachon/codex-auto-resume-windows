"""Every Rust program of ours carries a version resource made from the manifest (Integration 16, seat relsmoke's alpha
blocker: the core, the setup program, the link program, car_core.dll, car-legacy's python.exe and pythonw.exe and the
advanced helpers had none, so Explorer's Properties, SmartScreen and Smart App Control showed them with no version,
product or publisher - what v0.6.26's C# programs never were, scripts/build/make_gui.ps1's Get-VersionInfoSource giving each one).

Read through Windows' own reader (FileVersionInfo, as the tag's tests/test_reproducible.py READ_VERSION and
scripts/build/rust_smoke_archive.py read them) from cargo's release builds in src/rust/target and src/advanced/rust/target; a program
cargo has not built is skipped (rust.yml's package job and the release run build them all). The writer is
src/rust/crates/car-bin/version_resource.rs, which each crate's build.rs includes.

    PYTHONPATH="src;tests" python -m unittest test_rust_version_resources
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[1]
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
POWERSHELL = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
STANDARD = ROOT / "src" / "rust" / "target" / "release"
ADVANCED = ROOT / "src" / "advanced" / "rust" / "target" / "release"
# Each shipped Rust program, where cargo builds it, and the description it carries.
PROGRAMS = {
    STANDARD / "codex-auto-resume.exe": "Codex Auto Resume (standard edition)",
    STANDARD / "codex-auto-resume-setup.exe": "Codex Auto Resume setup (standard edition)",
    STANDARD / "codex-auto-resume-mcp.exe": "Codex Auto Resume MCP launcher",
    STANDARD / "codex-auto-resume-link.exe": "Codex Auto Resume link handler",
    STANDARD / "car_core.dll": "Codex Auto Resume core library (standard edition)",
    STANDARD / "python.exe": "Codex Auto Resume compatibility entry",
    STANDARD / "pythonw.exe": "Codex Auto Resume compatibility entry (windowless)",
    ADVANCED / "codex-auto-resume.exe": "Codex Auto Resume (advanced edition)",
    ADVANCED / "codex-auto-resume-setup.exe": "Codex Auto Resume setup (advanced edition)",
    ADVANCED / "car_core.dll": "Codex Auto Resume core library (advanced edition)",
    ADVANCED / "codex-auto-resume-hook.exe": "Codex Auto Resume Stop hook launcher",
    ADVANCED / "codex-auto-resume-measure.exe": "Codex Auto Resume measuring helper",
}
READ = r"""
$ErrorActionPreference = 'Stop'
$found = @{}
foreach ($path in ($env:CAR_PROGRAMS -split "`n")) {
    if (-not $path) { continue }
    $info = [Diagnostics.FileVersionInfo]::GetVersionInfo($path)
    $found[$path] = @{
        FileVersion     = $info.FileVersion
        ProductVersion  = $info.ProductVersion
        ProductName     = $info.ProductName
        CompanyName     = $info.CompanyName
        LegalCopyright  = $info.LegalCopyright
        FileDescription = $info.FileDescription
        OriginalFilename = $info.OriginalFilename
    }
}
$found | ConvertTo-Json -Compress -Depth 3
"""


def built() -> list[Path]:
    return [path for path in PROGRAMS if path.is_file()]


@unittest.skipUnless(built(), "cargo has built no release program in src/rust/target or src/advanced/rust/target")
class VersionResourceTests(unittest.TestCase):
    """What Explorer's Properties, Details tab, SmartScreen and Smart App Control show for each program."""

    @classmethod
    def setUpClass(cls):
        manifest = json.loads((ROOT / ".codex-plugin" / "plugin.json").read_text(encoding="utf-8"))
        cls.version = manifest["version"]
        cls.publisher = manifest["author"]["name"]
        cls.product = manifest["interface"]["displayName"]
        read = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-Command", READ],
                              capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=300,
                              env=dict(os.environ, CAR_PROGRAMS="\n".join(str(path) for path in built())),
                              creationflags=NO_WINDOW)
        cls.read = read
        cls.found = json.loads(read.stdout) if read.returncode == 0 and read.stdout.strip() else {}

    def test_every_program_carries_this_version_the_product_and_the_publisher(self):
        self.assertTrue(self.found, "the version resources could not be read: " + self.read.stderr[-2000:])
        for path, description in PROGRAMS.items():
            with self.subTest(str(path.relative_to(ROOT))):
                if not path.is_file():
                    self.skipTest("not built")
                fields = self.found.get(str(path)) or {}
                # A version resource holds numbers only: a pre-release's file version is its release's.
                self.assertEqual(fields.get("FileVersion"), self.version.split("-")[0] + ".0")
                self.assertEqual(fields.get("ProductVersion"), self.version)
                self.assertEqual(fields.get("ProductName"), self.product)
                self.assertEqual(fields.get("CompanyName"), self.publisher)
                self.assertEqual(fields.get("LegalCopyright"), "Copyright (c) %s. MIT License." % self.publisher)
                self.assertEqual(fields.get("FileDescription"), description)
                self.assertEqual(fields.get("OriginalFilename"), path.name)


if __name__ == "__main__":
    unittest.main()
