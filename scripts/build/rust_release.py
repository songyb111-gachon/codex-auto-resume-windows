"""Assemble a Rust-shaped release archive: the packaging skeleton (PLAN 6.1, seat S8.1).

The Python release is scripts/build/make_release.py, and nothing here changes it or what it builds. This is the shape every
Rust release keeps, built now on the stub core so the parts that cannot change later - what an installed Python
version's updater requires of an archive, and what v0.6.26's setup handover reads - are proved before the core lands:

  payload/CodexAutoResumeSettings.exe, payload/codex-auto-resume.ico   the window (C#), as today
  payload/app/bin/codex-auto-resume.exe                                the Rust core's console program (car-bin)
  payload/app/bin/codex-auto-resume-setup.exe                          its setup program, GUI subsystem (BRIDGE.md)
  payload/app/bin/car_core.dll                                         the core the watcher host loads (car-host)
  payload/app/bin/codex-auto-resume-link.exe                           the link handler's windowless program (car-bin),
                                                                       one file in both editions
  payload/app/bin/CodexAutoResume.exe                                  the watcher host (C#, make_gui.ps1), one file in
                                                                       both editions (P6-DESIGN Q3)
  payload/app/mcp/codex-auto-resume-mcp.exe, payload/app/.mcp.json     the MCP launcher and its declaration, as today
  payload/app/.codex-plugin, .agents, skills, assets, docs, README...  the plugin tree Codex reads, as today
  payload/app/src/codex_auto_resume/{data,locales,mcp/assets}/...      the data the core reads, at the same paths
  payload/app/scripts/bootstrap.ps1, release.json                      the updater, as today
  payload/runtime/python.exe, pythonw.exe                              car-legacy, the stand-ins (D9 means 1)
  payload/app/src/codex_auto_resume/mcpserver.py                       content-free stubs every published
  payload/app/scripts/plugin_setup.py                                    Test-Archive requires (D9 means 1)
  install/install.ps1, Install.cmd, Uninstall.cmd, README.txt          the installer and its launchers
  setup-handover.json                                                  v0.6.26's marker (D9 means 2, BRIDGE.md)

and in the advanced edition, besides: payload/app/src/codex_auto_resume_advanced/__init__.py (a stub that carries the
sentinel line, which old Test-Archives and edition readers look for), the package's data files at their paths, and
payload/app/skills/codex-auto-resume-advanced/.

`install/install.ps1` is src/setup/rust/install.ps1 (seat S8.2): v0.6.26's installer on the Rust core, with the
migration from a Python installation (PLAN 6.2-6.5). Every route ends in it - an earlier version's updater that accepted
the archive, the one-file Setup exe's Install.cmd, and v0.6.26's setup handover through codex-auto-resume-setup.exe.
The window is
the C# one scripts/build/make_gui.ps1 compiles (`--window` takes another); the MCP launcher is car-bin's codex-auto-resume-mcp.exe
from the standard workspace's cargo build (D18; `--mcp-launcher` takes another); the watcher host
(CodexAutoResume.exe, seat S6.2b) is the C# one make_gui.ps1's standard run compiles (`--host` takes another): the same
bytes in both editions, which the edition audit's (f) holds, since the edition differences are in car_core.dll.

    python scripts/build/rust_release.py --edition standard [--version 0.6.27-alpha] [--build] [--setup] [--output DIR]

`--setup` also builds the one-file Setup exe around the archive just written (seat S8.2's choice): scripts/build/make_setup.py's,
unchanged - the C# setup window around the archive's bytes, which runs the archive's Install.cmd and so the same
install\\install.ps1 every other route ends in. The setup program inside the archive (codex-auto-resume-setup.exe) is
v0.6.26's handover's; the one-file Setup exe is what a person downloads, as for every Python release.

`--check-budget` builds nothing: it holds the two archives already in --output to tests/data/rust_release_budget.json
(the app and the binaries, each as the archives carry them) and ends with 1 when either is over - the
release run's size check, which does not wait for the test suite (a private copy's release run has none).

`--build` builds the edition's workspace first, the way every checked build is made (tools/rustflags.sh release,
--locked); otherwise the binaries are taken from each workspace's target/release. The same inputs give the same bytes:
file order, timestamps and compression are fixed as in make_release, and the Rust binaries are reproducible
(docs/rust/GROUNDWORK.md).
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
import zlib

ROOT = Path(__file__).resolve().parents[2]
_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

import make_release  # noqa: E402

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
# Inside the folders make_release uses (and .gitignore leaves out), never over what it writes there.
OUT = ROOT / "build" / "dist" / "rust"
STAGES = ROOT / "build" / "stage"
EDITIONS = make_release.EDITIONS
WORKSPACES = {"standard": ROOT / "src" / "rust", "advanced": ROOT / "src" / "advanced" / "rust"}

# The marker v0.6.26's bootstrap reads (BRIDGE.md section 1): at the archive's root, beside Install.cmd.
MARKER = "setup-handover.json"
MARKER_FORMAT = "codex-auto-resume/setup-handover/1"
SETUP = "payload/app/bin/codex-auto-resume-setup.exe"

# What each edition's Rust workspace builds into the archive's app/bin (PLAN 1.7): built per edition (D2).
EDITION_BINARIES = {"codex-auto-resume.exe": "payload/app/bin/codex-auto-resume.exe",
                    "codex-auto-resume-setup.exe": SETUP,
                    "car_core.dll": "payload/app/bin/car_core.dll"}
# What only the advanced workspace builds, in the advanced archive alone (seat mwhelper, Integration 14): MW's
# windowless helper and heartbeat program, car-adv-bin's codex-auto-resume-measure.exe, which the advanced core's MW
# looks for beside itself (car-adv product::measuring::role_program) and answers "not started" without. The edition
# audit refuses it in a standard archive (scripts/build/rust_edition_audit.py ADVANCED_ONLY).
ADVANCED_BINARIES = {"codex-auto-resume-measure.exe": "payload/app/bin/codex-auto-resume-measure.exe"}
# car-legacy, from the standard workspace in both editions: one stand-in for every installation (D9).
LEGACY_BINARIES = {"python.exe": "payload/runtime/python.exe", "pythonw.exe": "payload/runtime/pythonw.exe"}
# The link handler's windowless program (seat instfix, review install2 note 3; shipped from Integration 15): car-bin's
# codex-auto-resume-link.exe, from the standard workspace in both editions as car-legacy and the MCP launcher are. Setup
# names it as the `codex-auto-resume:` handler where it is in app\bin (car-bin cli::protocol_command); without it the
# handler is the console core, which the shell starts with a console window of its own while `activate` runs.
LINK_BINARIES = {"codex-auto-resume-link.exe": "payload/app/bin/codex-auto-resume-link.exe"}
LINK = LINK_BINARIES["codex-auto-resume-link.exe"]
# The watcher host (P6-DESIGN 1.7, 1.10, Q3): C#, built once by make_gui.ps1's standard run, the same bytes in both
# editions. It is not one of EDITION_BINARIES: those are what each edition's workspace builds for itself (the edition
# audit's PER_EDITION), and the host is held identical across the two archives instead.
HOST_EXE = "CodexAutoResume.exe"
HOST = "payload/app/bin/" + HOST_EXE
# Every executable of ours among the binaries (the edition audit's (d) reads each).
BINARIES = tuple(EDITION_BINARIES.values()) + tuple(LEGACY_BINARIES.values()) + (LINK, HOST)
# car-bin's MCP launcher, from the standard workspace in both editions like car-legacy (D18): where the C# one was.
MCP_LAUNCHER = "payload/app/mcp/" + make_release.MCP_EXE
# Every executable of the payload that cargo builds (the window is the C# one).
RUST_BUILT = (tuple(EDITION_BINARIES.values()) + tuple(ADVANCED_BINARIES.values()) + tuple(LEGACY_BINARIES.values())
              + (LINK, MCP_LAUNCHER))
# What scripts/build/make_gui.ps1's two runs leave for the release, each by the name release.yml's reproducibility step knows it
# by (`<folder>/<file>`: the two windows share a file name), and where the archive ships it: the standard window, the
# watcher host and car-bin's MCP launcher (placed by the standard run from the standard workspace's build, never
# compiled: seat ui4) in build/, the advanced window in build/advanced/. The one list of them: the step reads it
# (`--gui-executables`) and wants exactly these, built twice to the same bytes.
GUI_EXECUTABLES = {"build/" + make_release.GUI_EXE: "payload/" + make_release.GUI_EXE,
                   "build/" + HOST_EXE: HOST,
                   "build/" + make_release.MCP_EXE: MCP_LAUNCHER,
                   "build/advanced/" + make_release.GUI_EXE: "payload/" + make_release.GUI_EXE}
# The installer proofs' test forward, by the variable it reads, and the stub core, by the line only it says (car-bin).
TEST_HOOK = b"CODEX_AUTO_RESUME_TEST_CORE"
STUB_CORE = b"is not ported yet (stub core); nothing was done"
# The installer proofs' core whose registry is a scratch hive (seat instfix H1: car-platform feature proof-registry,
# registry::proof::MARK). Built only into src/rust/target/proofreg for test_rust_instfix's ProofCoreTests; a binary that
# carries the mark stops the build wherever it comes from, so a proof build never reaches a release archive.
PROOF_REGISTRY = b"car-proof-registry-build"

# The Python trees' files the Rust product still ships: the data the core reads at their paths (PLAN 6.1), and the
# plugin tree Codex reads. Every .py file is left out; the stubs below take the places old updaters require.
DATA_TREES = ("src/codex_auto_resume",)
PLUGIN_TREES = ("skills", ".codex-plugin", ".agents")
SHIPPED_SCRIPTS = ("bootstrap.ps1", "release.json")
ADVANCED_DATA = ("src/advanced/src/" + make_release.ADVANCED_PACKAGE, "src/" + make_release.ADVANCED_PACKAGE)
ADVANCED_SKILL = ("src/advanced/skills/" + make_release.ADVANCED_SKILL, "skills/" + make_release.ADVANCED_SKILL)

# The content-free stubs (D9 means 1): every published Test-Archive requires the first two, and an advanced archive is
# told by the third (Test-Archive -Edition advanced, Get-Edition, src/gui/InstallerFlow.cs EditionOfSource). Nothing runs
# them; car-legacy reads only the path an updater names. The same bytes in both editions.
STUB_NOTE = ("# Codex Auto Resume is not Python from v0.6.27. The updater of every earlier version requires this file in "
             "the archive (D9); nothing reads or runs it.\n")
STUBS = {
    "payload/app/src/codex_auto_resume/mcpserver.py": STUB_NOTE,
    "payload/app/scripts/plugin_setup.py": STUB_NOTE + (
        "# Such an updater starts runtime\\python.exe with this path and a command; runtime\\python.exe is car-legacy, "
        "which hands the command to app\\bin\\codex-auto-resume.exe.\n"),
}
# The sentinel line every shipped advanced file begins with (scripts/build/edition_audit.py SENTINEL), then the stub's note.
ADVANCED_STUB = ("payload/app/src/%s/__init__.py" % make_release.ADVANCED_PACKAGE,
                 "# ADVANCED-EDITION-CODE: in the advanced edition's archive, never the standard one's.\n" + STUB_NOTE)

# The installer (seat S8.2): every route into a Rust archive ends in it, and an earlier version's updater runs it after
# its Test-Archive accepted the archive. Shipped as the working tree has it (CRLF, as .gitattributes checks *.ps1 out).
INSTALLER = ROOT / "src" / "setup" / "rust" / "install.ps1"
LAUNCHERS = ("Install.cmd", "Uninstall.cmd", "README.txt")


def version() -> str:
    return make_release.version()


def archive_name(edition: str, release: str) -> str:
    """The name every bootstrap builds from its release.json: the Python release's, unchanged."""
    return make_release.archive_name(edition, release)


def built(edition: str) -> Path:
    return WORKSPACES[edition] / "target" / "release"


def build(edition: str) -> None:
    """The edition's workspace, and the standard one for car-legacy, built as every checked build is."""
    workspaces = [WORKSPACES["standard"]] + ([WORKSPACES[edition]] if edition != "standard" else [])
    environment = dict(os.environ, CARGO_BUILD_JOBS=os.environ.get("CARGO_BUILD_JOBS", "2"))
    bash = shutil.which("bash")
    if not bash:
        raise SystemExit("bash is needed to source tools/rustflags.sh")
    for workspace in workspaces:
        done = subprocess.run([bash, "-c", ". tools/rustflags.sh release && cargo build --release --locked"],
                              cwd=workspace, env=environment, capture_output=True, text=True, encoding="utf-8",
                              errors="replace", creationflags=NO_WINDOW)
        if done.returncode != 0:
            raise SystemExit("cargo build in %s failed:\n%s" % (workspace, done.stderr[-3000:]))


# The two launchers cargo builds since v0.6.27 (D18: car-bin's MCP launcher, in the standard workspace; P6 Q4: car-adv-bin's
# hook launcher, in the advanced one), each by its workspace. v0.6.26 refused a launcher make_gui.ps1 had built before its
# sources changed, by the stamp beside it (scripts/build/gui_stamp.py). A cargo build keeps that record itself: the dep-info file
# beside each binary (`<name>.d`) names every source file the binary was compiled from. So a launcher taken from a
# workspace's build is refused when that record is missing, is another binary's, names a file outside this tree (a build
# of another checkout) or one that is gone, or when a file it names - or the workspace's manifest, lock, toolchain pin or
# flags, which cargo builds by but does not list - changed after the launcher was built.
HOOK_LAUNCHER = "codex-auto-resume-hook.exe"
CARGO_LAUNCHERS = {make_release.MCP_EXE: "standard", HOOK_LAUNCHER: "advanced"}
WORKSPACE_INPUTS = ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo/config.toml")


class NotThisTree(SystemExit):
    """A launcher this tree's cargo build did not make, or made before its sources changed."""


def dep_info(record: Path) -> tuple:
    """(the binary a cargo dep-info file is for, [the files it names]): one Makefile rule, `target: file file ...`, a
    space in a name written `\\ `. The drive's colon is followed by a backslash, never by a space."""
    text = record.read_text(encoding="utf-8")
    target, separator, files = text.partition(": ")
    if not separator:
        raise ValueError("not a dep-info file")
    names = [each.replace("\\ ", " ") for each in re.findall(r"(?:\\ |[^ \r\n])+", files)]
    return target.strip().replace("\\ ", " "), names


def _same(one: Path, other: Path) -> bool:
    return os.path.normcase(str(Path(one).resolve())) == os.path.normcase(str(Path(other).resolve()))


def _inside(path: Path, folder: Path) -> bool:
    try:
        Path(path).resolve().relative_to(Path(folder).resolve())
        return True
    except ValueError:
        return False


def check_cargo_built(exe: Path, workspace: Path, root: Path | None = None) -> None:
    """Stop, naming the launcher and how to build it, unless `workspace`'s cargo build of this tree (`root`) made it
    from the sources as they are now. A dependency of the registry (CARGO_HOME) is cargo's to keep: it must be there."""
    root = Path(root) if root is not None else ROOT
    rebuild = "(%s: . tools/rustflags.sh release && cargo build --release --locked)" % workspace

    def refuse(reason: str):
        raise NotThisTree("%s is not this tree's cargo build: %s - build it again %s" % (exe, reason, rebuild))

    if not Path(exe).is_file():
        raise NotThisTree("missing %s - build it %s" % (exe, rebuild))
    record = Path(exe).with_suffix(".d")
    if not record.is_file():
        refuse("there is no cargo record of what it was built from (%s)" % record.name)
    try:
        target, files = dep_info(record)
    except (OSError, UnicodeError, ValueError):
        refuse("its cargo record %s cannot be read" % record.name)
    if not target or not _same(Path(target), exe):
        refuse("its cargo record %s is another binary's (%s)" % (record.name, target))
    if not files:
        refuse("its cargo record %s names no source" % record.name)
    built_at = Path(exe).stat().st_mtime
    registry = Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo")
    inputs = [Path(each) for each in files] + [Path(workspace) / each for each in WORKSPACE_INPUTS
                                               if (Path(workspace) / each).is_file()]
    for path in inputs:
        if not _inside(path, root):
            if _inside(path, registry) and path.is_file():
                continue
            refuse("it was built from %s, which is not in this tree" % path)
        if not path.is_file():
            refuse("%s, which it was built from, is gone" % path)
        if path.stat().st_mtime > built_at:
            refuse("%s changed after it was built" % path)


def check_launchers(edition: str, bins=None, legacy=None, launcher=None) -> None:
    """The launchers of `edition`'s release, where they are taken from the workspaces' own builds (nothing given in their
    place, as the release run gives nothing): the MCP launcher in both editions, from the standard workspace, and in the
    advanced one the hook launcher its workspace builds beside the core (not packed yet - GROUNDWORK S6.2a's note for
    S7.3d - so the day it is, no launcher of another tree or of an older source can be)."""
    if launcher is None and legacy is None:
        check_cargo_built(built("standard") / make_release.MCP_EXE, WORKSPACES["standard"])
    if edition == "advanced" and bins is None:
        check_cargo_built(built("advanced") / HOOK_LAUNCHER, WORKSPACES["advanced"])


def copy(source: Path, stage: Path, entry: str) -> None:
    if not source.is_file():
        raise SystemExit("missing %s" % source)
    destination = stage / entry
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, destination)


def write(stage: Path, entry: str, data: bytes) -> None:
    destination = stage / entry
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(data)


def subsystem(image: bytes) -> int | None:
    """The PE image's subsystem (2 GUI, 3 console), or None for no executable image."""
    if len(image) < 64 or image[:2] != b"MZ":
        return None
    offset = int.from_bytes(image[60:64], "little")
    if offset < 64 or offset + 94 > len(image) or image[offset:offset + 4] != b"PE\0\0":
        return None
    return int.from_bytes(image[offset + 92:offset + 94], "little")


def _sections(image: bytes, offset: int) -> list:
    """The section table of the PE image whose signature is at `offset`: (virtual address, virtual size, file offset,
    raw size) for each section."""
    count = int.from_bytes(image[offset + 6:offset + 8], "little")
    table = offset + 24 + int.from_bytes(image[offset + 20:offset + 22], "little")
    found = []
    for index in range(count):
        at = table + 40 * index
        if at + 40 > len(image):
            break
        size, address, raw_size, raw = (int.from_bytes(image[at + start:at + start + 4], "little")
                                        for start in (8, 12, 16, 20))
        found.append((address, max(size, raw_size), raw, raw_size))
    return found


def _file_offset(sections: list, rva: int) -> int | None:
    for address, size, raw, raw_size in sections:
        if address <= rva < address + size and rva - address < raw_size:
            return raw + rva - address
    return None


def _name_at(image: bytes, sections: list, rva: int) -> str | None:
    at = _file_offset(sections, rva)
    if at is None:
        return None
    end = image.find(b"\0", at, at + 260)
    return image[at:end].decode("ascii", "replace") if end > at else None


def imports(image: bytes) -> list:
    """Every DLL the PE image imports - its import table and its delay-load table - lowercased, in table order; an image
    with neither table (or no PE image) imports none. Read here so that no tool beyond Python is needed (seat crtfix)."""
    if len(image) < 64 or image[:2] != b"MZ":
        return []
    offset = int.from_bytes(image[60:64], "little")
    if offset < 64 or offset + 24 > len(image) or image[offset:offset + 4] != b"PE\0\0":
        return []
    optional = offset + 24
    magic = int.from_bytes(image[optional:optional + 2], "little")
    directories = {0x10B: optional + 96, 0x20B: optional + 112}.get(magic)
    if directories is None:
        return []
    count = int.from_bytes(image[directories - 4:directories], "little")
    sections = _sections(image, offset)
    found = []
    # (directory, descriptor size, where the DLL's name RVA is in a descriptor): the import table (IMAGE_IMPORT_DESCRIPTOR,
    # Name at 12) and the delay-load table (IMAGE_DELAYLOAD_DESCRIPTOR, DllNameRVA at 4). Both end with a zero descriptor.
    for index, size, name_at in ((1, 20, 12), (13, 32, 4)):
        if index >= count:
            continue
        rva = int.from_bytes(image[directories + 8 * index:directories + 8 * index + 4], "little")
        at = _file_offset(sections, rva) if rva else None
        while at is not None and at + size <= len(image):
            descriptor = image[at:at + size]
            if not any(descriptor):
                break
            name = _name_at(image, sections, int.from_bytes(descriptor[name_at:name_at + 4], "little"))
            if name:
                found.append(name.lower())
            at += size
    return found


# What a shipped program may import (seat crtfix): Windows' own DLLs, which every Windows 10 and 11 carries in System32,
# and the API sets the loader resolves there. The Visual C++ runtime is not one of them: vcruntime140.dll, msvcp140.dll
# and their kin come with the Visual C++ redistributable, which a clean Windows (Windows Sandbox) lacks, and v0.6.26's
# bundled Python carried its own; the Rust programs link the C runtime statically (target-feature=+crt-static,
# tools/rustflags.sh and .cargo/config.toml in both workspaces) and so import none of it. A DLL outside this list stops
# the build, so a new import is judged before it ships.
SYSTEM_DLLS = frozenset({
    "advapi32.dll", "bcrypt.dll", "bcryptprimitives.dll", "combase.dll", "comctl32.dll", "comdlg32.dll", "crypt32.dll",
    "dbghelp.dll", "dwmapi.dll", "gdi32.dll", "imm32.dll", "kernel32.dll", "kernelbase.dll", "ntdll.dll", "ole32.dll",
    "oleaut32.dll", "powrprof.dll", "propsys.dll", "psapi.dll", "rpcrt4.dll", "secur32.dll", "setupapi.dll",
    "rstrtmgr.dll", "shell32.dll", "shlwapi.dll", "user32.dll", "userenv.dll", "uxtheme.dll", "version.dll",
    "wintrust.dll", "wtsapi32.dll",
})
# api-ms-win-appmodel-runtime-: the package manager's API set (GetPackagesByPackageFamily, GetPackagePathByFullName),
# which car-platform's kernel calls to find the Store-installed Codex app's package and its signer (NU8, seat nu-c);
# Windows 10 and 11 resolve it in System32 (kernel.appcore.dll) as they do the core and C runtime sets.
SYSTEM_API_SETS = ("api-ms-win-core-", "api-ms-win-crt-", "api-ms-win-appmodel-runtime-")
# The C runtime a clean Windows lacks, by name, so that the refusal says what it is.
VC_RUNTIME = re.compile(r"^(?:vcruntime\d|msvcp\d|msvcr\d|ucrtbased|vccorlib|concrt)", re.IGNORECASE)
# Networking DLLs: the standard edition's programs import none (SECURITY.md and PRIVACY.md, "No network code in the
# recovery runtime"); the advanced edition's own programs may (its courier).
NETWORK_DLLS = frozenset({
    "dnsapi.dll", "httpapi.dll", "iphlpapi.dll", "mswsock.dll", "urlmon.dll", "webio.dll", "websocket.dll",
    "winhttp.dll", "wininet.dll", "ws2_32.dll", "wsock32.dll",
})


def foreign_imports(image: bytes, network: bool = False) -> list:
    """The DLLs `image` imports that a clean Windows 10 does not carry, or that are networking DLLs where `network` is
    False; each with why."""
    found = []
    for name in imports(image):
        if VC_RUNTIME.match(name):
            found.append("%s (the Visual C++ runtime, which a clean Windows lacks)" % name)
        elif name in NETWORK_DLLS:
            if not network:
                found.append("%s (a networking DLL)" % name)
        elif name not in SYSTEM_DLLS and not name.startswith(SYSTEM_API_SETS):
            found.append("%s (not one of Windows' own DLLs)" % name)
    return found


def edition_binaries(edition: str) -> dict:
    """What `edition`'s workspace builds into its archive's app/bin: EDITION_BINARIES, and the advanced edition's own."""
    return dict(EDITION_BINARIES, **(ADVANCED_BINARIES if edition == "advanced" else {}))


def collect_binaries(stage: Path, edition: str, bins: Path | None, legacy: Path | None) -> None:
    bins = bins or built(edition)
    legacy = legacy or built("standard")
    for name, entry in edition_binaries(edition).items():
        copy(bins / name, stage, entry)
    for name, entry in LEGACY_BINARIES.items():
        copy(legacy / name, stage, entry)
    for name, entry in LINK_BINARIES.items():
        copy(legacy / name, stage, entry)
    # PLAN 6.7 and BRIDGE.md 2.4: what Windows starts with no console is GUI, what a program reads the streams of is
    # console. A swapped pair would open a console window at sign-in, or be refused by the handover.
    wanted = {SETUP: 2, "payload/runtime/pythonw.exe": 2, "payload/runtime/python.exe": 3,
              "payload/app/bin/codex-auto-resume.exe": 3,
              # The link handler is started by the shell for a notification's button: windowless, or a console opens.
              LINK: 2}
    # MW's helper is started by WMI and the harness with no console: windowless, as the pythonw it replaces.
    wanted.update({entry: 2 for entry in (ADVANCED_BINARIES.values() if edition == "advanced" else ())})
    for entry, kind in wanted.items():
        found = subsystem((stage / entry).read_bytes())
        if found != kind:
            raise SystemExit("%s is of subsystem %s, not %d" % (entry, found, kind))
    # The installer proofs' test forward (car-bin `test_double`, CODEX_AUTO_RESUME_TEST_CORE) is the stub core's alone
    # (review 9, note 8): the stub never ships as a release (it answers every command with 3), and the real core (P5)
    # has no forward. A core that names the forward but is not the stub stops the build, so a test hook can never reach
    # a release archive.
    for name, entry in edition_binaries(edition).items():
        data = (stage / entry).read_bytes()
        if TEST_HOOK in data and STUB_CORE not in data:
            raise SystemExit("%s carries the installer proofs' test forward (%s) and is not the stub core"
                             % (entry, TEST_HOOK.decode("ascii")))


def collect_tree(stage: Path, source: str, placed: str, data_only: bool) -> int:
    """A tracked tree's files under payload/app/<placed>, by make_release's rule of what is wanted; with `data_only`,
    none of its Python."""
    count = 0
    for entry in sorted((ROOT / source).rglob("*")):
        relative = entry.relative_to(ROOT)
        if not entry.is_file() or not make_release._wanted(relative):
            continue
        if data_only and entry.suffix.lower() in (".py", ".pyw"):
            continue
        destination = stage / "payload" / "app" / placed / entry.relative_to(ROOT / source)
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(entry, destination)
        count += 1
    return count


def collect_app(stage: Path, edition: str, release: str) -> None:
    app = stage / "payload" / "app"
    for tree in DATA_TREES:
        collect_tree(stage, tree, tree, data_only=True)
    for tree in PLUGIN_TREES:
        collect_tree(stage, tree, tree, data_only=False)
    for name in make_release.SHIPPED_ASSETS:
        copy(ROOT / "assets" / name, stage, "payload/app/assets/" + name)
    for name in SHIPPED_SCRIPTS:
        copy(ROOT / "scripts" / name, stage, "payload/app/scripts/" + name)
    for name in make_release.APP_FILES:
        if name == "src/auto_resume.py":
            continue
        source = ROOT / make_release.APP_SOURCES.get(name, name)
        if name == make_release.CHANGELOG:
            text = source.read_bytes().decode("utf-8")
            try:
                entry = make_release.newest_changelog(text, release)
            except SystemExit:
                if release == version():
                    raise
                # A skeleton build under another version than the tree's: its own one-line entry.
                entry = "# Changelog\n\n## v%s\n\nA packaging skeleton build on the stub core; not a release.\n" % release
            write(stage, "payload/app/" + name, entry.encode("utf-8"))
        else:
            copy(source, stage, "payload/app/" + name)
    readme = app / "README.md"
    carried = {path.relative_to(app).as_posix() for path in app.rglob("*") if path.is_file()}
    readme.write_bytes(make_release.absolute_links(readme.read_bytes().decode("utf-8"), release, carried).encode("utf-8"))
    for entry, text in STUBS.items():
        write(stage, entry, text.encode("utf-8"))
    if edition == "advanced":
        collect_tree(stage, ADVANCED_DATA[0], ADVANCED_DATA[1], data_only=True)
        collect_tree(stage, ADVANCED_SKILL[0], ADVANCED_SKILL[1], data_only=False)
        write(stage, ADVANCED_STUB[0], ADVANCED_STUB[1].encode("utf-8"))
    for name in make_release.REQUIRED_APP_FILES:
        if not (app / name).is_file():
            raise SystemExit("missing %s in the payload" % name)


def collect_window(stage: Path, edition: str, window: Path | None, launcher: Path | None,
                   legacy: Path | None = None, host: Path | None = None) -> None:
    """The C# window make_gui.ps1 built from this tree (its stamp checked) and car-bin's MCP launcher from the standard
    workspace's build (`legacy`'s folder, where car-legacy is: one launcher for both editions, D18), or the ones given."""
    if window is None:
        window = (make_release.BUILT / "advanced" if edition == "advanced" else make_release.BUILT) / make_release.GUI_EXE
        make_release.check_built_for_this_tree(window, edition, "window")
    if launcher is None:
        launcher = (legacy or built("standard")) / make_release.MCP_EXE
    copy(window, stage, "payload/" + make_release.GUI_EXE)
    copy(ROOT / "assets" / "codex-auto-resume.ico", stage, "payload/codex-auto-resume.ico")
    copy(launcher, stage, MCP_LAUNCHER)
    # Codex starts the MCP launcher and reads its streams: a console program (D18; car-bin's mcp_launcher_image test
    # holds the cargo build, this the file the archive carries, wherever it came from).
    found = subsystem((stage / MCP_LAUNCHER).read_bytes())
    if found != 3:
        raise SystemExit("%s is of subsystem %s, not 3" % (MCP_LAUNCHER, found))
    # The watcher host: make_gui.ps1's standard build for both editions (its stamp checked), a GUI program (PLAN 6.7:
    # what Windows starts with no console is GUI).
    if host is None:
        host = make_release.BUILT / HOST_EXE
        make_release.check_built_for_this_tree(host, "standard", "host")
    copy(host, stage, HOST)
    found = subsystem((stage / HOST).read_bytes())
    if found != 2:
        raise SystemExit("%s is of subsystem %s, not 2" % (HOST, found))


def refuse_proof_builds(stage: Path) -> None:
    """Every executable cargo built for the archive is a release build: one carrying the proof-registry mark (its
    registry a scratch hive, not HKCU) stops the build, as a core with the test forward does."""
    for entry in RUST_BUILT:
        path = stage / entry
        if path.is_file() and PROOF_REGISTRY in path.read_bytes():
            raise SystemExit("%s is the installer proofs' build (%s), not a release build"
                             % (entry, PROOF_REGISTRY.decode("ascii")))


def refuse_foreign_imports(stage: Path, edition: str) -> None:
    """Every executable cargo built for the archive imports Windows' own DLLs alone (SYSTEM_DLLS, seat crtfix): one that
    needs the Visual C++ runtime - which a clean Windows lacks - or any other DLL stops the build, and so does a
    networking DLL in any program but the advanced edition's own (car-bin's core, the setup program and car_core.dll
    built with car-adv, and MW's helper). car-legacy, the link program and the MCP launcher are the standard workspace's
    in both editions, and network-free in both."""
    networked = set(edition_binaries(edition).values()) if edition == "advanced" else set()
    for entry in RUST_BUILT:
        path = stage / entry
        if not path.is_file():
            continue
        found = foreign_imports(path.read_bytes(), network=entry in networked)
        if found:
            raise SystemExit("%s imports what a shipped program may not: %s" % (entry, ", ".join(found)))


def collect_launchers(stage: Path) -> None:
    for name in LAUNCHERS:
        copy(ROOT / "src" / "setup" / "python" / name, stage, name)
    copy(INSTALLER, stage, "install/install.ps1")


def declare(stage: Path, edition: str, release: str) -> None:
    """The payload's manifest as make_release writes it (mcpServers, the advanced display name), at `release`."""
    make_release.declare_mcp_server(stage, edition)
    path = stage / "payload" / "app" / ".codex-plugin" / "plugin.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    if manifest["version"] != release:
        manifest["version"] = release
        path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def marker(edition: str, release: str) -> bytes:
    return (json.dumps({"format": MARKER_FORMAT, "version": release, "edition": edition, "setup": SETUP}) + "\n"
            ).encode("utf-8")


def stage_edition(stage: Path, edition: str, release: str, bins=None, legacy=None, window=None, launcher=None,
                  host=None) -> Path:
    check_launchers(edition, bins, legacy, launcher)
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)
    collect_binaries(stage, edition, bins, legacy)
    collect_app(stage, edition, release)
    collect_window(stage, edition, window, launcher, legacy, host)
    refuse_proof_builds(stage)
    refuse_foreign_imports(stage, edition)
    collect_launchers(stage)
    declare(stage, edition, release)
    write(stage, MARKER, marker(edition, release))
    return stage


def deflated(data: bytes) -> int:
    """What one file weighs in the archive: raw deflate at level 9, as write_archive packs it."""
    packer = zlib.compressobj(9, zlib.DEFLATED, -15)
    return len(packer.compress(data) + packer.flush())


def weights(stage: Path) -> dict:
    """The packed bytes by group: the binaries of the edition (app/bin), car-legacy (runtime), the rest of the app (the
    app payload as release_budget.json counts it, binaries aside), and the archive's root and window."""
    groups = {"binaries": 0, "legacy": 0, "app": 0, "other": 0}
    for path in sorted(stage.rglob("*")):
        if not path.is_file():
            continue
        entry = path.relative_to(stage).as_posix()
        size = deflated(path.read_bytes())
        if entry.startswith("payload/app/bin/"):
            groups["binaries"] += size
        elif entry.startswith("payload/runtime/"):
            groups["legacy"] += size
        elif entry.startswith("payload/app/"):
            groups["app"] += size
        else:
            groups["other"] += size
    return groups


BUDGET = ROOT / "tests" / "data" / "rust_release_budget.json"
MIB = 1024 * 1024


def archive_app_weight(bundle) -> int:
    """The app's packed bytes in an open archive (review install2 note 6: the archive's, not the tree's): every
    payload/app entry but the binaries cargo built (app/bin and the MCP launcher), deflated as write_archive packs it."""
    built_here = set(RUST_BUILT) | {HOST}
    return sum(deflated(bundle.read(entry)) for entry in sorted(bundle.namelist())
               if entry.startswith("payload/app/") and not entry.endswith("/")
               and not entry.startswith("payload/app/bin/") and entry not in built_here)


def budget_findings(standard: Path, advanced: Path, release: str, budget: Path | None = None) -> list:
    """What is over tests/data/rust_release_budget.json (or `budget`), as sentences: the app and the binaries (app/bin
    and car-legacy's runtime), each as the two archives carry them."""
    limits = json.loads((budget or BUDGET).read_text(encoding="utf-8"))
    binaries, apps = {}, {}
    for edition, archive in (("standard", standard), ("advanced", advanced)):
        if not archive.is_file():
            return ["missing %s" % archive]
        with zipfile.ZipFile(archive) as bundle:
            present = set(bundle.namelist())
            wanted = (tuple(edition_binaries(edition).values()) + tuple(LEGACY_BINARIES.values())
                      + tuple(LINK_BINARIES.values()))
            missing = [entry for entry in wanted if entry not in present]
            if missing:
                return ["%s has no %s" % (archive.name, missing[0])]
            binaries[edition] = {entry: deflated(bundle.read(entry)) for entry in wanted}
            apps[edition] = archive_app_weight(bundle)
    # car-legacy and the link program: the standard workspace's, the same in both archives.
    legacy = sum(binaries["standard"][entry] for entry in tuple(LEGACY_BINARIES.values()) + tuple(LINK_BINARIES.values()))
    edition_bins = {edition: sum(sizes[entry] for entry in edition_binaries(edition).values())
                    for edition, sizes in binaries.items()}
    measured = (("the standard app", apps["standard"], "standard_app_mib"),
                ("what the advanced edition adds to the app", apps["advanced"] - apps["standard"], "advanced_extra_mib"),
                ("the standard binaries with car-legacy", edition_bins["standard"] + legacy, "standard_binaries_mib"),
                ("what the advanced binaries weigh over the standard ones",
                 edition_bins["advanced"] - edition_bins["standard"], "advanced_binaries_extra_mib"))
    found = []
    for label, size, key in measured:
        line = "%s: %.3f MiB, budget %s MiB (%s)" % (label, size / MIB, limits[key], key)
        print("  " + line)
        if size > limits[key] * MIB:
            found.append("over the budget: " + line)
    return found


def write_checked_archive(stage: Path, target: Path, edition: str) -> Path:
    """Publish only a complete ZIP. A file may disappear after collect_window checked it."""
    required = (*BINARIES, MCP_LAUNCHER, "payload/" + make_release.GUI_EXE)
    if edition == "advanced":
        required += tuple(ADVANCED_BINARIES.values())
    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as scratch:
        candidate = make_release.write_archive(stage, Path(scratch) / target.name)
        with zipfile.ZipFile(candidate) as archive:
            names = set(archive.namelist())
            for entry in required:
                if entry not in names or not archive.getinfo(entry).file_size:
                    raise SystemExit("Incomplete release archive: missing or empty %s" % entry)
                if archive.read(entry) != (stage / entry).read_bytes():
                    raise SystemExit("Release archive differs from the staged file: %s" % entry)
        candidate.replace(target)
    return target


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description="Build a Rust-shaped release archive (the packaging skeleton).")
    parser.add_argument("--edition", choices=EDITIONS, default="standard")
    parser.add_argument("--version", default=None, help="the release's version (default: .codex-plugin/plugin.json's)")
    parser.add_argument("--output", default=str(OUT))
    parser.add_argument("--stage", default=None, help="where to stage (default: build/stage/rust-<edition>)")
    parser.add_argument("--build", action="store_true", help="build the Rust workspaces first")
    parser.add_argument("--bins", default=None, help="the edition's built binaries (default: its target/release)")
    parser.add_argument("--legacy-bins", default=None, help="car-legacy's (default: src/rust/target/release)")
    parser.add_argument("--window", default=None, help="a settings window other than make_gui.ps1's")
    parser.add_argument("--mcp-launcher", default=None, help="an MCP launcher other than make_gui.ps1's")
    parser.add_argument("--host", default=None, help="a watcher host other than make_gui.ps1's")
    parser.add_argument("--setup", action="store_true",
                        help="also build the one-file Setup exe around the archive (scripts/build/make_setup.py's)")
    parser.add_argument("--check-budget", action="store_true",
                        help="build nothing; hold both archives in --output to tests/data/rust_release_budget.json")
    parser.add_argument("--gui-executables", action="store_true",
                        help="build nothing; print what make_gui.ps1 leaves for the release (GUI_EXECUTABLES), one a line")
    args = parser.parse_args(argv)
    if args.gui_executables:
        for name in GUI_EXECUTABLES:
            print(name)
        return 0
    release = args.version or version()
    if args.check_budget:
        found = budget_findings(Path(args.output) / archive_name("standard", release),
                                Path(args.output) / archive_name("advanced", release), release)
        for line in found:
            print(line)
        if found:
            return 1
        print("both archives of v%s are inside tests/data/rust_release_budget.json" % release)
        return 0
    if args.build:
        build(args.edition)
    stage = Path(args.stage) if args.stage else STAGES / ("rust-" + args.edition)
    stage_edition(stage, args.edition, release,
                  bins=Path(args.bins) if args.bins else None,
                  legacy=Path(args.legacy_bins) if args.legacy_bins else None,
                  window=Path(args.window) if args.window else None,
                  launcher=Path(args.mcp_launcher) if args.mcp_launcher else None,
                  host=Path(args.host) if args.host else None)
    target = write_checked_archive(stage, Path(args.output) / archive_name(args.edition, release), args.edition)
    digest = make_release.write_sidecar(target)
    setup = None
    if args.setup:
        import make_setup  # noqa: E402  (the C# compiler, only where it is asked for)
        setup = make_setup.build(target, Path(args.output), args.edition, release)
        make_release.write_sidecar(setup)
    groups = weights(stage)
    print("version        : %s" % release)
    print("edition        : %s" % args.edition)
    print("archive        : %s" % target)
    print("size           : %d bytes" % target.stat().st_size)
    print("sha256         : %s" % digest)
    if setup is not None:
        print("setup program  : %s (%d bytes)" % (setup, setup.stat().st_size))
    for group, size in groups.items():
        print("packed %-8s: %d bytes (%.3f MiB)" % (group, size, size / 1024 / 1024))
    return 0


if __name__ == "__main__":
    sys.exit(main())
