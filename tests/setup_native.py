"""Build the setup carrier around a test archive and read its Rust sources."""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import subprocess
import sys
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
_BUILD = str(ROOT / "scripts" / "build")
if _BUILD not in sys.path:
    sys.path.insert(0, _BUILD)

import make_setup  # noqa: E402

CRATES = ROOT / "src" / "rust" / "crates"
POWERSHELL = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
# The release's own profile links the whole program anew for each archive (fat LTO, one unit), minutes on a runner. The same
# sources and flags are built here without that; the release build's own bytes are held by `make_setup.py --check` in
# release.yml and by tests/test_rust_release.py.
QUICK = {"CARGO_PROFILE_RELEASE_LTO": "off", "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "16", "CARGO_PROFILE_RELEASE_OPT_LEVEL": "1"}


def source(name: str, crate: str = "installer") -> str:
    return (CRATES / ("car-" + crate) / "src" / (name + ".rs")).read_text(encoding="utf-8")


def installs() -> list[str]:
    """Every sentence the installation prints, as car-deploy says it, in the order of its table; `{...}` where a line
    names something."""
    text = source("output", "deploy")
    found = [json.loads('"%s"' % said) for said in re.findall(r'^    \w+(?:\([^\n]*?\))? => "((?:[^"\\]|\\.)*)",$', text, re.M)]
    if len(found) < 100:
        raise AssertionError("the installation's sentences were not read")
    return found


def build(archive: Path, out: Path, edition: str, version: str) -> Path:
    with mock.patch.dict(os.environ, QUICK):
        # The archive holds stand-ins: its Install.cmd installs, or the installation runs under a lock of the test's own.
        return make_setup.build(archive, out, edition, version, proof=True)


def milestones(table: str) -> list[tuple[str, float, str]]:
    """All the Rust progress table's (prefix, position, step) rows in matching order."""
    mode = {"Installing": "Install", "Updating": "Update"}.get(table, table)
    rows = source("progress").split("Mode::%s => &[" % mode, 1)[1].split("],", 1)[0]
    found = re.findall(r'\(\s*"([^"]+)",\s*([0-9.]+),\s*"([a-z_]+)",?\s*\)', rows)
    if not found or len(found) != rows.count("("):
        raise AssertionError("unread milestone in " + mode)
    return [(prefix, float(at), step) for prefix, at, step in found]
