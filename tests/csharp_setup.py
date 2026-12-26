"""The setup window's C# sources, built for the tests that still read them.

No release carries this program since v0.6.29: scripts/build/make_setup.py builds the Rust setup program. The C# sources
(src/setup/window/, src/gui/) stand as the reference of its look and are still what the install pictures are drawn from
(scripts/build/make_install_motion.py), so the tests that call into the window through reflection, never showing it, keep
their subject: they build it here, as make_setup.py built it until then - the same sources, arguments and archive resource.
This file goes with those sources.
"""
from __future__ import annotations

from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
_BUILD = str(ROOT / "scripts" / "build")
if _BUILD not in sys.path:
    sys.path.insert(0, _BUILD)

import make_setup  # noqa: E402
import normalize_pe  # noqa: E402

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def build(archive: Path, out: Path, edition: str, version: str) -> Path:
    """Compile the C# setup window around `archive` into `out`, reproducibly; its path."""
    csc = make_setup.compiler()
    archive, out = Path(archive), Path(out)
    data = archive.read_bytes()
    out.mkdir(parents=True, exist_ok=True)
    exe = out / make_setup.setup_name(edition, version)
    with tempfile.TemporaryDirectory(prefix="setup-exe-") as folder:
        work = Path(folder)
        info = work / "Setup.VersionInfo.cs"
        info.write_bytes(make_setup.version_source(edition, version).encode("ascii"))
        embedded = work / "Setup.Embedded.cs"
        embedded.write_bytes(make_setup.embedded_source(archive.name, data).encode("ascii"))
        manifest = work / "setup.manifest"
        manifest.write_bytes(make_setup.manifest_bytes())
        # csc reads /resource:<file>,<name>: the archive is given from here, under a path with no comma.
        carried = work / make_setup.RESOURCE
        carried.write_bytes(data)
        arguments = [str(csc), "/nologo", "/utf8output", "/target:winexe", "/platform:x64", "/optimize+", "/warn:4",
                     "/warnaserror+", "/out:" + str(exe), "/win32manifest:" + str(manifest),
                     "/win32icon:" + str(ROOT / make_setup.ICON), "/resource:%s,%s" % (carried, make_setup.RESOURCE),
                     "/nowarn:0649"]
        arguments += ["/reference:" + reference for reference in make_setup.REFERENCES]
        arguments += [str(ROOT / name) for name in [make_setup.SOURCE, make_setup.WINDOW] + make_setup.window_sources()]
        arguments += [str(info), str(embedded)]
        done = subprocess.run(arguments, capture_output=True, stdin=subprocess.DEVNULL, timeout=600,
                              creationflags=NO_WINDOW)
    if done.returncode:
        raise AssertionError("%s did not compile:\n%s%s" % (exe.name, make_setup._said(done.stdout),
                                                            make_setup._said(done.stderr)))
    normalize_pe.normalise_file(exe)
    return exe
