"""CODEX_AR_CORE=rust: the product's entry points, started as the Rust binary instead of run in Python.

With the variable set, `install()` puts one finder first on sys.meta_path. When a test (or a child Python the
test starts with tests/ on its path) imports one of ENTRY_POINTS, the module loads as always and then its
`main` is replaced by a function that runs car-core-stub (core.py; codex-auto-resume.exe once car-bin
exists) with the entry point's name and the same argv, hands it the test's stdin when the command reads it
(`serve`, an argument given as `-`, the MCP server), writes what it printed to the test's stdout and stderr,
and returns its exit code. The module itself, its other names and its loader are left as they are, so a test
that reads them reads Python's; a test that fails on Rust only for that goes in LEDGER, with its reason.

Installed by tests/sitecustomize.py (runs with tests/ on PYTHONPATH, and their child Pythons) and by
scripts/test_parts.py's lanes (PYTHONPATH=src: sitecustomize is not on their path). Without the variable
neither imports this file: a strict no-op.

S4.2: `codex_auto_resume.engine` passes the same finder, and as it loads its `Engine` becomes engineproxy.py's
(loaded by path, beside this file): car-engine in a `car-harness serve` of its own, whose store, source and backend
are the test's own Python objects, asked back over the pipe. The Store and LocalSource stay Python's: what the
engine decides is Rust's, what it reads and writes is the test's.

S7.2a3 (maintainer Q3 (c)): every `codex_auto_resume_advanced.*` module passes the same finder too, and as it loads the
advanced proxy (tests/rustdiff/advproxy/, loaded by path as `rustdiff_advproxy`) replaces the names its table forwards
to car-adv's `advserve`; a module the table does not forward is the reference's own.

Seat corefix: what the stub and the proxies start is the lane's, never the product's. Their own process start is
`subprocess.Popen` as subprocess loads (`lane_popen()`, before any test runs), so a test that patches `subprocess.Popen` to
refuse, count or stand in for the product's starts (wiregolden's ProcessRefused) patches the product's alone, as on the
Python lane where the entry point, the engine and the popup are calls, not processes. And the stub runs on a machine
of its own (`stub_environment`): a test's stand-ins for `winreg`, the toast, the shortcuts and the default homes are
Python patches the Rust core cannot see, so where they would reach this PC the stub is given a private registry
(car-platform `registry::private_for_this_process`), a refusing toast (car-platform `pwsh::NO_REAL_TOAST`, each
refusal handed to tests/no_real_toast.py, which fails the test as it does on the Python lane), the Desktop's IPC
refused, and scratch folders for the Codex home, the product's home, the roaming AppData and the Desktop, wherever
the test has not named its own.
Seat ui5: `codex_auto_resume.app` passes the same finder, and as it loads its `App` becomes appproxy.py's: the reference's
class with the settings' adoption, the engine's gate, the announce and the card inbox asked of car-watcher's own App
(CODEX_AR_APPPROXY=0 leaves it the reference's).

Seat coreproxy-store (TESTS-RUST-DESIGN 8 row 3a): every module tests/rustdiff/coreproxy/table.py names passes the same
finder too, and as it loads the core proxy (coreproxy/, loaded by path as `rustdiff_coreproxy`) replaces the names its row
forwards (the store's `Store`: car-store over `car-harness serve`) - OPT-IN: only where CODEX_AR_COREPROXY=1 (coreproxy/
ledger.py's Rust lanes set it); unset or anything else leaves them the reference's, so the rust-core and rust-proxy lanes
run the store as they did before the proxy (dev 192e56166: a default of on took every store test, the proxy's limits too).

Not yet here (later seats, PLAN 4.2): a `serve` that streams a live pipe line by line (the whole input is read first, which a test's StringIO
allows); `python -m codex_auto_resume.<entry>`, which runs the module as __main__ and so never passes the
finder (no test starts the product that way today). Self-contained: stdlib only, nothing else of rustdiff,
so it loads by path before anything is on sys.path.
"""
from __future__ import annotations

import importlib.abc
import os
import re
from pathlib import Path
import sys

VARIABLE, VALUE = "CODEX_AR_CORE", "rust"
# Seat coreharness, for seat coreport2's guards: car-platform realworld.rs refuses a power action (CAR_NO_REAL_POWER) and a
# launch of a window of ours (CAR_NO_REAL_LAUNCH) wherever either is set, and appends what it refused to the file either
# names - for the stub, these files of its machine folder, beside the toasts' (the proxies' servers and the lane's
# workers are given "1": refused, nothing kept). Seat guardfix (REVIEW-gate2 FIX 3): the same for this PC's Credential
# Manager (CAR_NO_REAL_SECRETS) and the network beyond 127.0.0.1, gh among it (CAR_NO_REAL_NETWORK), which the advanced
# lane's stub reaches through car-adv's plug.
REAL_WORLD = {"CAR_NO_REAL_POWER": "power.txt", "CAR_NO_REAL_LAUNCH": "launches.txt",
              "CAR_NO_REAL_SECRETS": "secrets.txt", "CAR_NO_REAL_NETWORK": "network.txt"}
# The stand-in process list's variable (car-platform realworld.rs NO_REAL_PROCESSES): an input of the stub, not a record.
PROCESSES = "CAR_NO_REAL_PROCESSES"
# Module -> the stub's entry point. mcpserver re-exports mcp.server's main; both are replaced.
ENTRY_POINTS = {"codex_auto_resume.controlcli": "bridge", "codex_auto_resume.mcpserver": "mcp",
                "codex_auto_resume.mcp.server": "mcp", "codex_auto_resume.cli": "cli"}
# S4.2: the package whose `Engine` becomes the proxy (engineproxy.py).
ENGINE = "codex_auto_resume.engine"
# S7.2a3: the advanced package, each of whose modules the advanced proxy patches as it loads (advproxy/table.py).
ADVANCED = "codex_auto_resume_advanced"
# S6.4: the popup's pure half (words and view model), as car-surface (surfaceproxy.py).
SURFACE = ("codex_auto_resume.ui.popup.words", "codex_auto_resume.ui.popup.model", "codex_auto_resume.ui.words",
           "codex_auto_resume.ui.tray.model", "codex_auto_resume.ui.tray.words", "codex_auto_resume.ui.tray.menu", "codex_auto_resume.ui.tray.motion",
           "codex_auto_resume.ui.tray.dashboard")
# S6.4f: the drawing half's plans and motion, as the C# host's (planproxy.py, loaded by path); patched after SURFACE's.
PLAN = ("codex_auto_resume.ui.tray.motion", "codex_auto_resume.ui.popup.motion", "codex_auto_resume.ui.popup.placement",
        "codex_auto_resume.ui.popup.elevation", "codex_auto_resume.ui.popup.layout", "codex_auto_resume.ui.popup.renderer", "codex_auto_resume.notice_card",
        "codex_auto_resume.ui.popup.fonts", "codex_auto_resume.ui.popup.theme", "codex_auto_resume.ui.popup.layers", "codex_auto_resume.ui.popup.gdiplus", "codex_auto_resume.ui.tray.tipcard",
        "codex_auto_resume.ui.popup.menuwindow", "codex_auto_resume.ui.tray.tipplan", "codex_auto_resume.ui.popup.menuplan")
# Seat ui5: the watcher's App of the front module, as car-watcher's own App decides it (appproxy.py, loaded by path).
APP = "codex_auto_resume.app"
STDIN_ARGUMENT = "-"
NO_WINDOW = 0x08000000                  # subprocess.CREATE_NO_WINDOW, without importing subprocess here
# The lane's own process start (seat corefix), taken as subprocess loads - before any test can patch it - as
# advproxy/pipe.py takes its own: the stub's and the proxies' servers are started with it, so a test's patch of
# subprocess.Popen is the product's alone. This file imports no subprocess itself (tests/test_no_real_toast.py holds
# that a run imports nothing the toast guard guards before it is imported): the finder below records Popen as
# subprocess's own import runs, and install() takes it where subprocess is already loaded.
_LANE = {"popen": None}


def lane_popen():
    """subprocess.Popen as subprocess loaded (or as install() found it)."""
    if _LANE["popen"] is None:
        import subprocess
        _LANE["popen"] = subprocess.Popen
    return _LANE["popen"]
# The roaming AppData this process began with (this PC's own on a local run): where a test has not moved it, the stub
# is given a scratch one, so a Start-menu shortcut it makes lands there.
_APPDATA = os.environ.get("APPDATA", "")
_MACHINE = {"folder": None, "toasts": 0, "records": {}}
CRATE = Path(__file__).resolve().parents[2] / "src" / "rust" / "crates" / "car-harness"


def wanted() -> bool:
    return os.environ.get(VARIABLE) == VALUE


def executable() -> Path:
    """The binary the entry points become: CODEX_AR_CORE_EXE, else the harness crate's release build - or, in the
    advanced lane (CODEX_AR_EDITION=advanced, test_parts' ADVANCED), the advanced workspace's stub of the same body with
    the advanced edition's plug (seat coreharness: src/advanced/rust/crates/car-adv-bin/examples/car-core-stub.rs), as the
    advanced edition's codex-auto-resume.exe hands car-bin car-adv's factory where the standard one hands NULL."""
    named = os.environ.get("CODEX_AR_CORE_EXE")
    if named:
        return Path(named)
    if os.environ.get("CODEX_AR_EDITION") == "advanced":
        return CRATE.parents[2] / "advanced" / "rust" / "target" / "release" / "examples" / "car-core-stub.exe"
    target = Path(os.environ["CARGO_TARGET_DIR"]) if os.environ.get("CARGO_TARGET_DIR") else CRATE.parents[1] / "target"
    return target / "release" / "car-core-stub.exe"


def _stdin_bytes() -> bytes:
    stream = sys.stdin
    if stream is None:
        return b""
    buffer = getattr(stream, "buffer", None)
    data = buffer.read() if buffer is not None else stream.read()
    return data if isinstance(data, bytes) else data.encode("utf-8")


def _write(stream, data: bytes) -> None:
    """The child's bytes onto the test's stream: as bytes where it has a buffer (no newline translation, the
    wire's own "\\n"), else as UTF-8 text (a test's StringIO)."""
    if stream is None or not data:
        return
    buffer = getattr(stream, "buffer", None)
    if buffer is not None:
        stream.flush()
        buffer.write(data)
        buffer.flush()
    else:
        stream.write(data.decode("utf-8", "replace"))


def _machine_folder() -> Path:
    """The scratch folder of this process's stub runs, made once and removed as the process ends."""
    if _MACHINE["folder"] is None:
        import atexit
        import shutil
        import tempfile
        folder = Path(tempfile.mkdtemp(prefix="car-shim-machine-"))
        _MACHINE["folder"] = folder
        atexit.register(shutil.rmtree, str(folder), True)
    return _MACHINE["folder"]


def stub_environment(arguments, environ=None) -> dict:
    """The environment the stub runs in: the test's, with this PC's per-user state out of its reach (module docstring).
    A value the test set itself is kept; only what would be this PC's own is replaced."""
    environment = dict(os.environ if environ is None else environ)
    folder = _machine_folder()
    environment["CAR_NO_REAL_REGISTRY"] = str(folder / "registry")
    environment["CAR_NO_REAL_TOAST"] = str(folder / "toasts.txt")
    # Seat coreport2's guards (car-platform realworld.rs): no power action of this PC, and no window or program of ours
    # started where the core reaches them - the test's patches of powerdown, the Dashboard's opener and subprocess are
    # Python's, which the stub cannot see. CAR_NO_REAL_LAUNCH refuses (seat guardfix) the Dashboard's hand-over, its and
    # the chat's opener (start_inheriting_nothing), every start that outlives its caller (start_detached: the watcher of
    # `start-watcher`, the Dashboard's Start and setup, the launcher's child, the link handler's core, MW's helper) and a
    # card's link (launch); NOT the helpers the core waits for or reads (start_listed/start_listed_guarded/run:
    # Codex's engine, PowerShell - whose toast CAR_NO_REAL_TOAST refuses -, the MCP and hook launchers' relay, the
    # installer, the test double). A file the test named itself is kept; anything else (unset, empty - which would be no guard - or the
    # lane's own "1", which keeps no record) becomes the machine folder's file.
    for name, record in REAL_WORLD.items():
        if not os.path.isabs(environment.get(name) or ""):
            environment[name] = str(folder / record)
    # Seat guardfix (after seat coreharness round 3): the process lookups of discovery, the pairing and the doctor answer
    # from a stand-in list, never this PC's processes (the doctor read the maintainer's open ChatGPT app): the machine
    # folder's processes.txt, which nothing writes - nothing runs - unless the test named a list of its own.
    if not os.path.isabs(environment.get(PROCESSES) or ""):
        environment[PROCESSES] = str(folder / "processes.txt")
    environment["CAR_NO_REAL_IPC"] = "1"
    environment["CAR_NO_REAL_ENGINE"] = "1"
    # The installation the stub answers for is this repository (car-harness corestub.rs `project_root`), named here:
    # where target/ is a junction (a seat's build on D:), the program's own folder is not under the repository.
    if not environment.get("CODEX_AR_PROJECT_ROOT"):
        environment["CODEX_AR_PROJECT_ROOT"] = str(CRATE.parents[2])
    if not environment.get("CODEX_HOME"):
        environment["CODEX_HOME"] = str(folder / "codex")
    named = any(argument == "--home" or argument.startswith("--home=") for argument in arguments)
    if not named and not environment.get("CODEX_AUTO_RESUME_HOME") and not environment.get("CODEX_AUTO_RESUME_PLUGIN_HOME"):
        environment["CODEX_AUTO_RESUME_HOME"] = str(folder / "home")
    if not environment.get("APPDATA") or environment.get("APPDATA") == _APPDATA:
        environment["APPDATA"] = str(folder / "AppData" / "Roaming")
    if not environment.get("CODEX_AUTO_RESUME_DESKTOP"):
        environment["CODEX_AUTO_RESUME_DESKTOP"] = str(folder / "Desktop")
    return environment


def _refused_toasts() -> None:
    """Each toast the stub was refused since the last look, handed to tests/no_real_toast.py as an attempt of the
    running test's (which then fails it, as a real toast reached from Python does). Seat guardfix (REVIEW-gate2 NOTE 3):
    so is each power action, start of a program of ours, secret and network reach the stub was refused (REAL_WORLD's
    records) - a test that reached one went through to this PC but for the guard, as a toast it did not patch away
    does; each is also said on stderr, by its recorded line, since no_real_toast's failure names only the toast."""
    guard = sys.modules.get("no_real_toast")
    hits = getattr(guard, "_hits", None)
    for key, name in (("toasts", "toasts.txt"), *((record, record) for record in sorted(REAL_WORLD.values()))):
        try:
            lines = (_machine_folder() / name).read_text(encoding="utf-8").splitlines()
        except OSError:
            continue
        seen = _MACHINE.get(key, 0) if key == "toasts" else _MACHINE["records"].get(key, 0)
        if key == "toasts":
            _MACHINE["toasts"] = len(lines)
        else:
            _MACHINE["records"][key] = len(lines)
        for line in lines[seen:]:
            if key != "toasts":
                sys.stderr.write("car-core-stub was refused %r (tests/rustdiff/shim.py REAL_WORLD): the test reached "
                                 "this PC through the Rust core, and fails as for a real toast\n" % (line,))
            if isinstance(hits, list):
                hits.append({"where": None, "claimed": False})
            else:
                sys.stderr.write("car-core-stub was refused a real %s, and no_real_toast is not loaded to fail the "
                                 "test\n" % ("toast" if key == "toasts" else "action"))


# Seat coreharness (round 3): the package's bundled data a test may point elsewhere by patching the module constant that
# names it, and where the Rust core reads that file below its installation (car-control host.rs `compat_view`:
# `<project root>/src/codex_auto_resume/data/<name>`). Module -> (constant, the file's name in data/).
BUNDLED_DATA = {"codex_auto_resume.compat.reported": ("BUNDLED", "reported.json")}

# Seat core5: the advanced lane's stub is told which plug the test's own `edition.plug` answers (car-adv-bin's example
# car-core-stub.rs STUB_PLUG), as the reference's command line asks it. Not patched: "installation", the reference's
# `edition.load` over the core's src - NULL in the repository, which holds no advanced package beside the core's -; a
# test's NULL: "null"; any other answer (a test's advanced plug, or a stand-in the stub cannot see): "advanced".
STUB_PLUG = "CAR_STUB_PLUG"


def stub_plug() -> str:
    module = sys.modules.get("codex_auto_resume.edition")
    if module is None:
        return "installation"
    current = getattr(module, "plug", None)
    if getattr(current, "__module__", None) == module.__name__ and getattr(current, "__name__", None) == "plug":
        return "installation"
    # A Mock's answer, read without calling it: a test may count the calls (test_plug_points' `found`).
    if getattr(current, "return_value", None) is getattr(module, "NULL", object()):
        return "null"
    return "advanced"


def _data_patched() -> dict:
    """{data file name: the path a test named} for each bundled data file whose module constant a test has patched away
    from the package's own file (a module not loaded is not patched)."""
    found = {}
    data = CRATE.parents[2] / "src" / "codex_auto_resume" / "data"
    for module, (constant, name) in BUNDLED_DATA.items():
        named = getattr(sys.modules.get(module), constant, None)
        if named is not None and Path(named) != data / name:
            found[name] = Path(named)
    return found


def _junction(target: Path, link: Path) -> None:
    import _winapi
    _winapi.CreateJunction(str(target), str(link))


def _place(source: Path, at: Path) -> None:
    """`source` at `at`, read through at use time: a junction for a folder, a hard link for a file (a copy where the
    two are on different volumes); nothing where `source` is not there (the Rust core then finds no file, as Python
    would)."""
    import shutil
    if source.is_dir():
        _junction(source, at)
    elif source.is_file():
        try:
            os.link(source, at)
        except OSError:
            shutil.copy2(source, at)


def overlay_root(patched: dict) -> Path:
    """An installation for the stub that is this repository but for the data files a test patched (seat coreharness,
    round 3): every top-level entry, every entry of `src/` and of the package, and every data file a junction or a link
    to the repository's own, and each patched data file the test's own file instead. The test's patch names the file the
    product reads; this is the same file where the Rust core reads it. A fresh folder of the machine folder each run."""
    import tempfile
    repository = CRATE.parents[2]
    root = Path(tempfile.mkdtemp(prefix="root-", dir=str(_machine_folder())))
    for entry in repository.iterdir():
        if entry.name != "src":
            _place(entry, root / entry.name)
    (root / "src").mkdir()
    for entry in (repository / "src").iterdir():
        if entry.name != "codex_auto_resume":
            _place(entry, root / "src" / entry.name)
    package = root / "src" / "codex_auto_resume"
    package.mkdir()
    for entry in (repository / "src" / "codex_auto_resume").iterdir():
        if entry.name != "data":
            _place(entry, package / entry.name)
    (package / "data").mkdir()
    for entry in (repository / "src" / "codex_auto_resume" / "data").iterdir():
        if entry.name not in patched:
            _place(entry, package / "data" / entry.name)
    for name, source in patched.items():
        _place(source, package / "data" / name)
    return root


def run_stub(argv, stdin: bytes = b""):
    """One run of the stub, started by the lane's own Popen, in stub_environment. No thread of this process takes part:
    its two streams go to files of the machine folder, its input is written whole and closed, and then it is waited
    for - a test that patches `threading.Thread` (test_start_with_codex's capture) would otherwise leave
    `communicate`'s readers doing nothing and the run waiting for ever."""
    import subprocess
    import tempfile
    command = [str(executable()), *argv]
    folder = _machine_folder()
    environment = stub_environment([str(each) for each in argv[1:]])
    if not environment.get(STUB_PLUG):
        environment[STUB_PLUG] = stub_plug()
    patched, overlay = _data_patched(), None
    if patched:
        # Seat coreharness (round 3): a test pointed a bundled data file elsewhere; the stub answers for an installation
        # whose file it is (overlay_root), the rest the repository's. Removed after the run (shutil.rmtree takes a
        # junction away without following it).
        overlay = overlay_root(patched)
        environment["CODEX_AR_PROJECT_ROOT"] = str(overlay)
    with tempfile.TemporaryFile(dir=str(folder)) as out, tempfile.TemporaryFile(dir=str(folder)) as err:
        process = lane_popen()(command, stdin=subprocess.PIPE, stdout=out, stderr=err,
                             env=environment, creationflags=NO_WINDOW)
        try:
            if stdin:
                process.stdin.write(stdin)
        except OSError:
            pass                            # it ended without reading all of it, as a closed pipe tells the writer
        finally:
            try:
                process.stdin.close()
            except OSError:
                pass
        code = process.wait()
        if overlay is not None:
            import shutil
            shutil.rmtree(str(overlay), ignore_errors=True)
        out.seek(0)
        err.seek(0)
        done = subprocess.CompletedProcess(command, code, out.read(), err.read())
    _refused_toasts()
    return done


def rust_main(entry: str, python_main):
    """The `main` a module of ENTRY_POINTS gets: the same signature, run as the Rust binary."""
    def main(argv=None) -> int:
        arguments = [str(argument) for argument in (sys.argv[1:] if argv is None else argv)]
        reads_stdin = entry == "mcp" or "serve" in arguments or STDIN_ARGUMENT in arguments
        done = run_stub([entry, *arguments], _stdin_bytes() if reads_stdin else b"")
        _write(sys.stdout, done.stdout)
        _write(sys.stderr, done.stderr)
        if entry == "bridge" and done.returncode == 2:
            # (proxy4b) the reference's controlcli answers 0 or 1 and leaves with 2 only through argparse's
            # SystemExit(2) - a one-shot command its parser does not know (test_advanced_surfaces): raised the same
            raise SystemExit(2)
        return done.returncode

    main.__wrapped__ = python_main
    main.rust_core = entry
    main.__doc__ = "CODEX_AR_CORE=rust: %s's main, run as %s %s" % (python_main.__module__, executable().name, entry)
    return main


def engine_proxy():
    """engineproxy.py, loaded by path once."""
    found = sys.modules.get("rustdiff_engineproxy")
    if found is None:
        import importlib.util
        spec = importlib.util.spec_from_file_location("rustdiff_engineproxy", Path(__file__).resolve().with_name(
            "engineproxy.py"))
        found = importlib.util.module_from_spec(spec)
        sys.modules["rustdiff_engineproxy"] = found
        spec.loader.exec_module(found)
    return found


def advanced_proxy():
    """advproxy/, loaded by path once as the package `rustdiff_advproxy`."""
    found = sys.modules.get("rustdiff_advproxy")
    if found is None:
        import importlib.util
        directory = Path(__file__).resolve().with_name("advproxy")
        spec = importlib.util.spec_from_file_location("rustdiff_advproxy", directory / "__init__.py",
                                                      submodule_search_locations=[str(directory)])
        found = importlib.util.module_from_spec(spec)
        sys.modules["rustdiff_advproxy"] = found
        spec.loader.exec_module(found)
    return found


def surface_proxy():
    """surfaceproxy.py, loaded by path once."""
    found = sys.modules.get("rustdiff_surfaceproxy")
    if found is None:
        import importlib.util
        spec = importlib.util.spec_from_file_location("rustdiff_surfaceproxy", Path(__file__).resolve().with_name(
            "surfaceproxy.py"))
        found = importlib.util.module_from_spec(spec)
        sys.modules["rustdiff_surfaceproxy"] = found
        spec.loader.exec_module(found)
    return found


def _by_path(name: str, file: str):
    """A module beside this file, loaded by path once."""
    found = sys.modules.get(name)
    if found is None:
        import importlib.util
        spec = importlib.util.spec_from_file_location(name, Path(__file__).resolve().with_name(file))
        found = importlib.util.module_from_spec(spec)
        sys.modules[name] = found
        spec.loader.exec_module(found)
    return found


_CORE = {"names": None}


def core(name: str) -> bool:
    """A module the core proxy forwards names of (coreproxy/table.py MODULES, read alone: the package itself loads only as
    such a module does), only where it is asked for: CODEX_AR_COREPROXY=1 (opt-in; unset or anything else is off)."""
    if os.environ.get("CODEX_AR_COREPROXY") != "1":
        return False
    if _CORE["names"] is None:
        _CORE["names"] = frozenset()            # while the table loads, its own imports are asked here too
        table = sys.modules.get("rustdiff_coreproxy_table")
        if table is None:
            import importlib.util
            spec = importlib.util.spec_from_file_location("rustdiff_coreproxy_table", Path(__file__).resolve().parent
                                                          / "coreproxy" / "table.py")
            table = importlib.util.module_from_spec(spec)
            sys.modules["rustdiff_coreproxy_table"] = table
            spec.loader.exec_module(table)
        _CORE["names"] = frozenset(table.MODULES)
    return name in _CORE["names"]


def core_proxy():
    """coreproxy/, loaded by path once as the package `rustdiff_coreproxy`."""
    found = sys.modules.get("rustdiff_coreproxy")
    if found is None:
        import importlib.util
        directory = Path(__file__).resolve().with_name("coreproxy")
        spec = importlib.util.spec_from_file_location("rustdiff_coreproxy", directory / "__init__.py",
                                                      submodule_search_locations=[str(directory)])
        found = importlib.util.module_from_spec(spec)
        sys.modules["rustdiff_coreproxy"] = found
        spec.loader.exec_module(found)
    return found


def advanced(name: str) -> bool:
    """A module of the advanced package, while the advanced proxy is wanted (CODEX_AR_ADVPROXY=0 leaves the advanced
    edition the reference's under CODEX_AR_CORE=rust: core's proxies alone, to tell which side a difference is on)."""
    if os.environ.get("CODEX_AR_ADVPROXY", "1") == "0":
        return False
    return name == ADVANCED or name.startswith(ADVANCED + ".")


# A tagged release's package (seat corefix): tests/released.py takes a tag's `src` out of git into a folder of its own,
# `released-<tag>-*`, and test_released_calls runs it as the reference in a child that inherits CODEX_AR_CORE. That
# package is left the reference it is: only this tree's product is what the Rust core stands for.
TAGGED = re.compile(r"^released-v\d")


def tagged(origin) -> bool:
    """Whether a module file is inside a tagged release's package that tests/released.py extracted."""
    if not origin:
        return False
    return any(TAGGED.match(part) for part in Path(origin).parts)


def patch(module) -> None:
    if tagged(getattr(module, "__file__", None)):
        return
    if module.__name__ in PLAN:
        _by_path("rustdiff_planproxy", "planproxy.py").install(module)
    if module.__name__ in SURFACE:
        surface_proxy().install(module)
        return
    if module.__name__ in PLAN:
        return
    if advanced(module.__name__):
        advanced_proxy().patch(module)
        return
    if core(module.__name__):
        core_proxy().patch(module)
        return
    if module.__name__ == ENGINE:
        engine_proxy().install(module)
        return
    if module.__name__ == APP:
        _by_path("rustdiff_appproxy", "appproxy.py").install(module)
        return
    entry = ENTRY_POINTS[module.__name__]
    current = getattr(module, "main", None)
    if current is not None and not getattr(current, "rust_core", None):
        module.main = rust_main(entry, current)


class _Loader(importlib.abc.Loader):
    """The module's own loader, and then `patch`. Everything else is asked of the real loader."""

    def __init__(self, real):
        self.real = real

    def create_module(self, spec):
        return self.real.create_module(spec)

    def exec_module(self, module):
        self.real.exec_module(module)
        if module.__name__ == "subprocess":
            _LANE["popen"] = _LANE["popen"] or module.Popen
            return
        patch(module)

    def __getattr__(self, name):
        return getattr(self.real, name)


class Finder(importlib.abc.MetaPathFinder):
    # The names this finder is asking the others about now: another finder that asks every finder in turn
    # (tests/no_real_toast.py's, for subprocess) asks this one again, and is answered None, not asked back.
    _asking: set = set()

    def find_spec(self, name, path, target=None):
        if (name not in ENTRY_POINTS and name not in (ENGINE, APP) and name not in SURFACE and name not in PLAN
                and not advanced(name) and not core(name)
                and not (name == "subprocess" and _LANE["popen"] is None)):
            return None
        if name in Finder._asking:
            return None
        Finder._asking.add(name)
        try:
            for finder in sys.meta_path:
                if finder is self or not hasattr(finder, "find_spec"):
                    continue
                spec = finder.find_spec(name, path, target)
                if spec is not None:
                    if spec.loader is not None and not isinstance(spec.loader, _Loader):
                        spec.loader = _Loader(spec.loader)
                    return spec
            return None
        finally:
            Finder._asking.discard(name)


def install() -> bool:
    """Route the entry points to Rust when CODEX_AR_CORE=rust; True when that is now so. Idempotent."""
    if not wanted():
        return False
    if "subprocess" in sys.modules and _LANE["popen"] is None:
        _LANE["popen"] = sys.modules["subprocess"].Popen
    if not any(isinstance(finder, Finder) for finder in sys.meta_path):
        sys.meta_path.insert(0, Finder())
    for name in (*ENTRY_POINTS, ENGINE, APP, *SURFACE, *PLAN):
        if name in sys.modules:
            patch(sys.modules[name])
    for name in [loaded for loaded in list(sys.modules) if advanced(loaded) or core(loaded)]:
        patch(sys.modules[name])
    return True

