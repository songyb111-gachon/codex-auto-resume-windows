"""Stage 0 of the Rust-centred tests (plans/v0627-rust/TESTS-RUST-DESIGN.md section 5): what each test really reaches.

The design's classes (its section 1) are read from each file's imports; this measures them, test id by test id, in the run
itself. For every test it records

* the Rust core's calls it made, as tests/rustdiff/shim.py routes them (ROUTES): the stub's entry points (shim `run_stub`:
  bridge, mcp, cli), the engine's, the watcher App's and the popup's pure half's proxies (`car-harness serve`: engineproxy,
  appproxy, surfaceproxy), the core proxy (coreproxy/: the store's Store, car-store), the advanced proxy (car-adv's `advserve`: advproxy/pipe.py); and a Rust program or DLL of this
  tree's builds the test started or loaded itself (a process start whose program is a Rust build - by its folder, or by its
  bytes where a test copied or installed it - and ctypes' load of a Rust DLL);
* the functions of the product's Python it executed: every function, method, lambda and generator whose code is in `src/`
  (codex_auto_resume, auto_resume.py) or `src/advanced/src` (codex_auto_resume_advanced), by sys.monitoring's PY_START (Python
  3.12+), each with how many times it started; and a Python child it started whose command names the product;
* as evidence only, the C# host's calls (planproxy's PlanProbe and surfacehost's HostProbe: src/gui/*.cs, which ships, but is
  not the Rust core) and every other program it started.

and gives the test one class:

    RUST              Rust calls, and no product Python ran
    MIXED             Rust calls, and product Python ran too
    PYTHON            product Python ran, and no Rust call
    CORE-INDEPENDENT  neither (the C# window and host, tooling, data)
    SKIPPED           the test did not run: nothing was measured (a skip is not a reach)

A test's own record is what ran between its result's startTest and stopTest (setUp, the test, tearDown, cleanups), and also
its class's and module's fixtures (setUpClass/tearDownClass, setUpModule/tearDownModule), which run for it. What a product
module's body ran while it was imported is kept apart, under `import:<module>`, and is no test's: the first test to import a
module would otherwise carry its module-level calls; so is a module's own `__getattr__` (the import system asks it on
`from package import submodule`). What ran outside any test (a test file's import at discovery, a thread
left running between tests) is kept under `import:<test module>` or `outside`.

Cost: PY_START is turned off for good, code object by code object, at the first start of anything that is not the
product's or a route (sys.monitoring.DISABLE); the product's functions stay on, since the count is per test. PY_UNWIND is on
for everything (a module whose import raised); PY_RETURN only on the product's module bodies.

    python -X utf8 tests/rustdiff/reach.py --worker OUT -- SCRIPT ARGS...    # SCRIPT run as __main__, its reach into OUT
    python -X utf8 tests/rustdiff/reach.py --merge DIR_OR_FILE... --out REACH.md [--json ALL.json]

`--worker` is what tests/rustdiff/rust_lanes.py's `--reach FILE` starts in place of each `scripts/test_parts.py --worker`
(test_parts runs unchanged, as __main__, under the recorder); rust_lanes writes one JSON per part (`part_document`).
`--merge` reads every such JSON (a folder: every *.json under it carrying "reach") and writes the REACH.md tables:
totals by edition lane, the product's Python modules and the Rust entries by how many tests reach them, per file, per test id.

Not seen (stated, not guessed): what a child process does inside itself - a Python child that names the product counts as
the product's Python even where its own shim (tests/sitecustomize.py under CODEX_AR_CORE=rust) sends its entry point to Rust,
so it can only make a test look less Rust than it is, never more; one whose command does not name the product (a helper
script that imports it) is not counted at all -; a test that only reads a product module's values (no function of it runs)
is CORE-INDEPENDENT here; a value a product function computed in an earlier test and kept (a cache) is that earlier test's.
Self-contained: stdlib only, loaded by path.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FORMAT = 1
CLASSES = ("RUST", "MIXED", "PYTHON", "CORE-INDEPENDENT", "SKIPPED")
# The variable rust.yml's steps name the part's JSON by (rust_lanes.py reads it as --reach's default, then takes it out of
# the environment the tests get).
VARIABLE = "CODEX_AR_REACH"
# Each route of the shim and the proxies: (its file under tests/rustdiff, the function's qualified name) -> (the side it
# reaches, its label, the local whose value names the call). "rust" is the Rust core; "host" is the C# host (not Rust).
ROUTES = {
    ("shim.py", "run_stub"): ("rust", "stub", "argv"),
    ("engineproxy.py", "_Pipe.request"): ("rust", "engine", "call"),
    ("appproxy.py", "_Pipe.request"): ("rust", "app", "call"),
    ("surfaceproxy.py", "Pipe.ask"): ("rust", "surface", "case"),
    ("advproxy/pipe.py", "Pipe.request"): ("rust", "adv", "call"),
    # seat coreproxy-store: the core proxy's pipe (coreproxy/__init__.py), car-store's Store over `car-harness serve`
    ("coreproxy/__init__.py", "Pipe.request"): ("rust", "core", "call"),
    ("planproxy.py", "Probe.ask"): ("host", "plan", "op"),
    ("surfacehost.py", "Serve.ask"): ("host", "host", "name"),
}
# The product's Python: every file under these folders of the tree.
PRODUCT = ("src", "src/advanced/src")
# The Rust builds: a program or DLL in one of these folders is Rust; one elsewhere is when its bytes are one of theirs.
RUST_TARGETS = ("src/rust/target", "src/advanced/rust/target")
RUST_NAMED = ("CODEX_AR_CORE_EXE", "CODEX_AR_HARNESS_EXE", "CODEX_AR_ADVSERVE_EXE")
PYTHON_PROGRAM = re.compile(r"^(python|pythonw|py)(\d+(\.\d+)?)?(_d)?\.exe$", re.IGNORECASE)
PRODUCT_WORDS = re.compile(r"codex_auto_resume|(^|[\\/\s])auto_resume\.py")
CO_NEWLOCALS = 0x0002
# Modules whose functions are the product's words and vocabulary (car-words holds their catalogs equal to the Python's,
# tests/test_pyword_scan.py): a MIXED or PYTHON test whose product Python is only these is marked `words_only`.
WORDS_MODULES = ("codex_auto_resume.l10n", "codex_auto_resume.domain", "codex_auto_resume.edition",
                 "codex_auto_resume.brand")


def _norm(path) -> str:
    return os.path.normcase(os.path.realpath(str(path)))


def _evidence() -> dict:
    return {"rust": {}, "python": {}, "children": {}, "host": {}, "processes": {}}


def _add(table: dict, key: str, count: int = 1) -> None:
    table[key] = table.get(key, 0) + count


# A command's word (`status`, `set-config`): an option, its value and a path are none - nor anything personal.
COMMAND = re.compile(r"^[a-z][a-z0-9_-]{0,40}$")


def _command(words) -> list:
    return [str(each) for each in words if COMMAND.match(str(each))][:1]


def _call_word(kind: str, label: str, value) -> str:
    """`label:<the call>` from the route's local: the stub's argv is `[entry, command, ...]`, the popup's case `[name, ...]`."""
    if kind == "rust" and label == "stub" and isinstance(value, (list, tuple)) and value:
        return "stub:" + " ".join([str(value[0])] + _command(value[1:]))
    if label == "surface" and isinstance(value, (list, tuple)) and value:
        value = value[0]
    return "%s:%s" % (label, value if isinstance(value, str) else type(value).__name__)


class Reach:
    """The recorder: sys.monitoring's PY_START over the product's code and the routes, an audit hook over process starts
    and DLL loads, and `begin`/`end` around each test (`install_unittest_hooks` calls them in a worker)."""

    def __init__(self, root=ROOT, product=None, routes=None, rust_targets=None, tests=None, route_root=None):
        self.root = Path(root)
        self.product = [(_norm(self.root / each) + os.sep, each) for each in (PRODUCT if product is None else product)]
        here = _norm(route_root or (self.root / "tests" / "rustdiff"))
        self.routes = {(os.path.normcase(os.path.join(here, *file.split("/"))), name): route
                       for (file, name), route in (ROUTES if routes is None else routes).items()}
        targets = [self.root / each for each in (RUST_TARGETS if rust_targets is None else rust_targets)]
        for name in RUST_NAMED:
            if os.environ.get(name):
                targets.append(Path(os.environ[name]).parent)
        if os.environ.get("CARGO_TARGET_DIR"):
            targets.append(Path(os.environ["CARGO_TARGET_DIR"]))
        self.rust_targets = [_norm(each) + os.sep for each in targets]
        self.tests = [_norm(self.root / each) + os.sep for each in (tests or ("tests", "src/advanced/tests"))]
        self.records = {}
        self.current = None
        self.depth = 0
        self.importing = []                 # the product module bodies running now, outermost first
        self.tool = None
        self.active = False
        # id(code) -> (kind, data, code): ("py", name) | ("module", name) | ("route", route). Keyed by id, not by the code
        # object, whose hash is computed from its contents at every lookup; the entry holds the code, so its id stays its.
        self._codes = {}
        self._files = {}                    # co_filename -> (product module, product root) | "route" | None
        self._py = None
        self._rust_bytes = None
        self._hashes = {}
        # The reach's own fault switch, for its mutation checks (GROUNDWORK "reach"): CAR_REACH_MUTATE=no-python records
        # no product function, so a MIXED test must come out RUST and a PYTHON one CORE-INDEPENDENT.
        self.mutations = set(filter(None, os.environ.get("CAR_REACH_MUTATE", "").split(",")))

    # --- the code objects ----------------------------------------------------------------------------------------------
    def _file(self, filename: str):
        found = self._files.get(filename, False)
        if found is not False:
            return found
        normal = _norm(filename) if filename and not filename.startswith("<") else ""
        found = None
        for folder, tree in self.product:
            if normal.startswith(folder):
                relative = normal[len(folder):].replace(os.sep, "/")
                if tree == "src" and relative.startswith(("advanced/", "gui/", "rust/")):
                    continue  # The advanced package has its own root. Its tests and Rust tools are not product code.
                if relative.endswith(".py"):
                    parts = relative[:-3].split("/")
                    if parts[-1] == "__init__":
                        parts = parts[:-1]
                    found = ("product", ".".join(parts))
                break
        if found is None and any(key[0] == normal for key in self.routes):
            found = ("route", normal)
        self._files[filename] = found
        return found

    def _code(self, code):
        where = self._file(code.co_filename)
        if where is None:
            return None
        if where[0] == "route":
            route = self.routes.get((where[1], code.co_qualname))
            return ("route", route) if route else None
        if code.co_name == "<module>":
            return ("module", where[1])
        if not code.co_flags & CO_NEWLOCALS:
            return None                     # a class body: it runs once, as its module is imported
        if "no-python" in self.mutations:
            return None
        if code.co_qualname in ("__getattr__", "__dir__"):
            # a module's own __getattr__ is the import system's: `from codex_auto_resume import store` asks it first,
            # and its AttributeError sends the import on; what it computes when it answers (config.version) is recorded
            return ("lazy", where[1])
        return ("py", "%s:%s" % (where[1], code.co_qualname))

    # --- the events ----------------------------------------------------------------------------------------------------
    def _start(self, code, offset):
        found = self._codes.get(id(code))
        if found is None:
            found = self._code(code)
            if found is None:
                return sys.monitoring.DISABLE
            found = self._codes[id(code)] = found + (code,)
        kind, data = found[0], found[1]
        if kind == "py":
            if self.importing:
                _add(self._record("import:" + self.importing[0])["python"], data)
            elif self._py is not None:
                _add(self._py, data)
            else:
                _add(self._record(self._outside())["python"], data)
        elif kind == "lazy":
            _add(self._record("import:" + data)["python"], data + ":" + code.co_qualname)
        elif kind == "module":
            self.importing.append(data)
            sys.monitoring.set_local_events(self.tool, code, sys.monitoring.events.PY_RETURN)
        else:
            side, label, local = data
            frame = sys._getframe(1)
            word = _call_word(side, label, frame.f_locals.get(local))
            _add(self._here()["rust" if side == "rust" else "host"], word)
        return None

    def _module_return(self, code, offset, value):
        self._unwind(code, offset, value)

    def _unwind(self, code, offset, exception):
        if self.importing:
            found = self._codes.get(id(code))
            if found is not None and found[0] == "module" and found[1] == self.importing[-1]:
                self.importing.pop()

    def _record(self, key: str) -> dict:
        found = self.records.get(key)
        if found is None:
            found = self.records[key] = _evidence()
        return found

    def _here(self) -> dict:
        """The record a call made now belongs to: the running test's (a route's call during an import still is: the
        route is the test's, not the module body's), else outside."""
        if self.current is not None:
            return self._record(self.current)
        return self._record(self._outside())

    def _outside(self) -> str:
        """`import:<test module>` when a test file of the tree is on the stack (its import at discovery), else `outside`."""
        frame = sys._getframe(2)
        while frame is not None:
            filename = frame.f_code.co_filename
            if filename.endswith(".py") and any(_norm(filename).startswith(folder) for folder in self.tests):
                stem = Path(filename).stem
                if stem.startswith("test"):
                    return "import:" + stem
            frame = frame.f_back
        return "outside"

    # --- the tests -----------------------------------------------------------------------------------------------------
    def begin(self, key: str) -> None:
        self.current = key
        self._py = self._record(key)["python"]

    def end(self) -> None:
        self.current = None
        self._py = None

    # --- processes and DLLs (the audit hook) ---------------------------------------------------------------------------
    def _rust_files(self) -> dict:
        """{size: [path]} of every program and DLL of the Rust builds, read once."""
        if self._rust_bytes is None:
            found = {}
            for folder in self.rust_targets:
                base = Path(folder.rstrip(os.sep))
                for pattern in ("release/*.exe", "release/*.dll", "release/examples/*.exe", "debug/*.exe",
                                "debug/*.dll", "debug/examples/*.exe", "*.exe", "*.dll"):
                    for path in base.glob(pattern):
                        try:
                            found.setdefault(path.stat().st_size, []).append(path)
                        except OSError:
                            pass
            self._rust_bytes = found
        return self._rust_bytes

    def _digest(self, path) -> str:
        key = _norm(path)
        try:
            stat = os.stat(key)
        except OSError:
            return ""
        cached = self._hashes.get(key)
        if cached and cached[0] == (stat.st_size, stat.st_mtime_ns):
            return cached[1]
        digest = hashlib.sha256()
        with open(key, "rb") as handle:
            for block in iter(lambda: handle.read(1 << 20), b""):
                digest.update(block)
        self._hashes[key] = ((stat.st_size, stat.st_mtime_ns), digest.hexdigest())
        return digest.hexdigest()

    def is_rust(self, path) -> bool:
        """A program or DLL of the Rust builds: in a target folder, or the same bytes as one there."""
        if not path:
            return False
        normal = _norm(path)
        if any(normal.startswith(folder) for folder in self.rust_targets):
            return True
        try:
            size = os.stat(normal).st_size
        except OSError:
            return False
        same = self._rust_files().get(size)
        if not same:
            return False
        mine = self._digest(normal)
        return bool(mine) and any(self._digest(each) == mine for each in same)

    def _on_route(self) -> bool:
        """Whether a route's function is on the stack: its own process start is the route's, already counted."""
        frame = sys._getframe(2)
        while frame is not None:
            found = self._codes.get(id(frame.f_code))
            if found is not None and found[0] == "route":
                return True
            frame = frame.f_back
        return False

    def process(self, executable, arguments) -> None:
        if isinstance(arguments, (bytes, str, os.PathLike)):
            text = os.fsdecode(arguments) if not isinstance(arguments, str) else arguments
            words = _split(text)
        else:
            words = [os.fsdecode(each) if isinstance(each, (bytes, os.PathLike)) else str(each)
                     for each in (arguments or [])]
            text = " ".join(words)
        program = os.fsdecode(executable) if executable else (words[0] if words else "")
        if not program or self._on_route():
            return
        path = program if os.path.dirname(program) else (shutil.which(program) or program)
        name = os.path.basename(path)
        record = self._here()
        if self.is_rust(path):
            _add(record["rust"], "exe:" + " ".join([name] + _command(words[1:])))
        elif PYTHON_PROGRAM.match(name) and (PRODUCT_WORDS.search(text) or any(
                folder.rstrip(os.sep) in _norm_text(text) for folder, _ in self.product)):
            _add(record["children"], "python:" + _child_word(words))
        else:
            _add(record["processes"], name.lower())

    def audit(self, event, arguments) -> None:
        if not self.active:
            return
        try:
            if event == "subprocess.Popen":
                self.process(arguments[0], arguments[1])
            elif event == "ctypes.dlopen" and arguments and arguments[0]:
                if self.is_rust(arguments[0]):
                    _add(self._here()["rust"], "dll:" + os.path.basename(os.fsdecode(arguments[0])))
            elif event == "os.startfile":
                _add(self._here()["processes"], "startfile")
        except Exception:                   # the recorder never fails a test
            _add(self._record("outside")["processes"], "reach-audit-error")

    # --- on and off ----------------------------------------------------------------------------------------------------
    def start(self) -> None:
        monitoring = sys.monitoring
        for tool in (3, 4):
            if monitoring.get_tool(tool) is None:
                self.tool = tool
                break
        else:
            raise RuntimeError("sys.monitoring has no free tool id for the reach (3 and 4 are taken)")
        monitoring.use_tool_id(self.tool, "car-reach")
        events = monitoring.events
        monitoring.register_callback(self.tool, events.PY_START, self._start)
        monitoring.register_callback(self.tool, events.PY_RETURN, self._module_return)
        monitoring.register_callback(self.tool, events.PY_UNWIND, self._unwind)
        monitoring.set_events(self.tool, events.PY_START | events.PY_UNWIND)
        self.active = True

    def stop(self) -> None:
        self.active = False
        if self.tool is None:
            return
        monitoring = sys.monitoring
        monitoring.set_events(self.tool, 0)
        for found in self._codes.values():
            if found[0] == "module":
                monitoring.set_local_events(self.tool, found[2], 0)
        for event in (monitoring.events.PY_START, monitoring.events.PY_RETURN, monitoring.events.PY_UNWIND):
            monitoring.register_callback(self.tool, event, None)
        monitoring.free_tool_id(self.tool)
        self.tool = None

    def document(self) -> dict:
        return {"reach": FORMAT, "python": sys.version.split()[0], "records": self.records}


def _split(text: str) -> list:
    """A Windows command line's words (subprocess's list2cmdline joined them): quotes taken off, backslashes kept."""
    return [each[1:-1] if len(each) > 1 and each[0] == each[-1] == '"' else each
            for each in re.findall(r'"[^"]*"|\S+', text)]


def _norm_text(text: str) -> str:
    return os.path.normcase(text)


def _child_word(words: list) -> str:
    """What a Python child runs: `-m module`, `-c`, or its script's name."""
    for index, word in enumerate(words[1:], 1):
        if word == "-m" and index + 1 < len(words):
            return "-m " + words[index + 1]
        if word == "-c":
            return "-c"
        if not word.startswith("-"):
            return os.path.basename(word)      # a script's name, never its folder
    return "?"


def install_unittest_hooks(reach: Reach):
    """`begin`/`end` around each test of the run - the outermost: a test that runs a suite of its own inside it keeps its
    inner tests' reach - and around each class and module fixture of the run (unittest.suite's own steps). Returns the
    function that puts unittest back as it was."""
    import unittest.result
    import unittest.suite

    result = unittest.result.TestResult
    start, stop = result.startTest, result.stopTest
    kept = [(result, "startTest", start), (result, "stopTest", stop)]

    def start_test(self, test):
        reach.depth += 1
        if reach.depth == 1:
            reach.begin(test.id())
        return start(self, test)

    def stop_test(self, test):
        try:
            return stop(self, test)
        finally:
            if reach.depth == 1:
                reach.end()
            reach.depth = max(0, reach.depth - 1)

    result.startTest, result.stopTest = start_test, stop_test

    def named(cls) -> str:
        return "%s.%s" % (cls.__module__, cls.__qualname__)

    def previous(result_):
        return getattr(result_, "_previousTestClass", None)

    keys = {
        "_handleClassSetUp": lambda test, result_: "class:" + named(test.__class__),
        "_tearDownPreviousClass": lambda test, result_: "class:" + named(previous(result_)) if previous(result_) else None,
        "_handleModuleFixture": lambda test, result_: "module:" + test.__class__.__module__,
        "_handleModuleTearDown": lambda result_: "module:" + previous(result_).__module__ if previous(result_) else None,
    }
    for name, key_of in keys.items():
        original = getattr(unittest.suite.TestSuite, name, None)
        if original is None:
            continue

        def wrapped(self, *arguments, _original=original, _key_of=key_of):
            if reach.depth or reach.current is not None:
                return _original(self, *arguments)
            try:
                key = _key_of(*arguments)
            except Exception:
                key = None
            if key is None:
                return _original(self, *arguments)
            reach.begin(key)
            try:
                return _original(self, *arguments)
            finally:
                reach.end()

        kept.append((unittest.suite.TestSuite, name, original))
        setattr(unittest.suite.TestSuite, name, wrapped)

    def undo():
        for owner, name, original_ in reversed(kept):
            setattr(owner, name, original_)
    return undo


def worker(out: str, script: str, arguments: list) -> int:
    """SCRIPT run as __main__ with ARGS (scripts/test_parts.py --worker ...), under the recorder; its reach into OUT. The
    script's exit code is this one's."""
    reach = Reach()
    install_unittest_hooks(reach)
    sys.addaudithook(reach.audit)
    reach.start()
    sys.argv = [script, *arguments]
    # what `python SCRIPT` (or refpython's boot of it) puts on the path for its own folder, this file's folder gave
    folder = _norm(HERE)
    sys.path[:] = [str(Path(script).resolve().parent) if entry and _norm(entry) == folder else entry for entry in sys.path]
    code = 0
    try:
        runpy.run_path(script, run_name="__main__")
    except SystemExit as stop:
        code = stop.code
    finally:
        reach.stop()
        Path(out).parent.mkdir(parents=True, exist_ok=True)
        Path(out).write_text(json.dumps(reach.document(), sort_keys=True), encoding="utf-8")
    if code is None:
        return 0
    if isinstance(code, int):
        return code
    print(code, file=sys.stderr)
    return 1


# --- one part's document, and the classes --------------------------------------------------------------------------------

def classify(evidence: dict) -> str:
    rust = bool(evidence.get("rust"))
    python = bool(evidence.get("python")) or bool(evidence.get("children"))
    if rust and python:
        return "MIXED"
    if rust:
        return "RUST"
    if python:
        return "PYTHON"
    return "CORE-INDEPENDENT"


def owner_of(test_id: str) -> tuple:
    """(the test's own key, its class's fixture key, its module's fixture key) for a test id as test_parts records it: a
    subtest's `m.C.t (x=1)` is its test's; a failed fixture's `setUpClass (m.C)` is the fixture's."""
    found = re.fullmatch(r"(setUpClass|tearDownClass|setUpModule|tearDownModule) \((.+)\)", test_id)
    if found:
        name = found.group(2)
        if found.group(1).endswith("Module"):
            return None, None, "module:" + name
        return None, "class:" + name, "module:" + name.split(".", 1)[0]
    own = test_id.split(" (", 1)[0]
    cls = own.rsplit(".", 1)[0]
    return own, "class:" + cls, "module:" + own.split(".", 1)[0]


def merged(records: dict, keys) -> tuple:
    together, used = _evidence(), []
    for key in keys:
        found = records.get(key) if key else None
        if not found or not any(found.values()):
            continue
        used.append(key)
        for side, table in found.items():
            for name, count in table.items():
                _add(together.setdefault(side, {}), name, count)
    return together, used


def file_of(test_id: str, stems: dict) -> str:
    """The run's file a test id came from (its module's, `stems`: {module: file}), else the module's name."""
    found = re.fullmatch(r"(?:setUpClass|tearDownClass|setUpModule|tearDownModule) \((.+)\)", test_id)
    name = found.group(1) if found else test_id.split(" (", 1)[0]
    if name.startswith("unittest.loader._FailedTest."):
        module = name.rsplit(".", 1)[-1]
    else:
        module = name.split(".", 1)[0]
    return stems.get(module, module)


def words_only(python: dict) -> bool:
    return bool(python) and all(name.split(":", 1)[0] in WORDS_MODULES for name in python)


def part_document(workers: list, outcomes: dict, lane: str, part: str | None, files: list) -> dict:
    """One part's reach: every test id of its outcomes with its class and evidence (each Python function by its index in
    `functions`), and the records no test owns (imports, outside)."""
    records = {}
    for each in workers:
        for key, evidence in (each.get("records") or {}).items():
            target = records.setdefault(key, _evidence())
            for side, table in evidence.items():
                for name, count in table.items():
                    _add(target.setdefault(side, {}), name, count)
    functions, index = [], {}

    def numbered(table: dict) -> dict:
        out = {}
        for name, count in sorted(table.items()):
            if name not in index:
                index[name] = len(functions)
                functions.append(name)
            out[str(index[name])] = count
        return out

    tests, owned = {}, set()
    stems = {Path(name).stem: name for name in files}
    for test_id, outcome in sorted(outcomes.items()):
        keys = owner_of(test_id)
        evidence, used = merged(records, keys)
        owned.update(used)
        kind = "SKIPPED" if outcome == "skip" else classify(evidence)
        entry = {"file": file_of(test_id, stems), "outcome": outcome, "class": kind}
        for side in ("rust", "host", "children", "processes"):
            if evidence.get(side):
                entry[side] = dict(sorted(evidence[side].items()))
        if evidence.get("python"):
            entry["python"] = numbered(evidence["python"])
            if words_only(evidence["python"]):
                entry["words_only"] = True
        fixtures = [key for key in used if key != keys[0]]
        if fixtures:
            entry["fixtures"] = fixtures
        tests[test_id] = entry
    rest = {}
    for key in sorted(set(records) - owned):
        if not any(records[key].values()):
            continue                        # a test or fixture that reached nothing at all, whose id no outcome holds
        evidence = records[key]
        rest[key] = {side: (numbered(table) if side == "python" else dict(sorted(table.items())))
                     for side, table in evidence.items() if table}
    document = {"reach": FORMAT, "lane": lane, "python": sys.version.split()[0], "files": list(files),
                "functions": functions, "tests": tests, "unowned": rest,
                "counts": {kind: sum(1 for each in tests.values() if each["class"] == kind) for kind in CLASSES}}
    if part:
        document["part"] = part
    if os.environ.get("GITHUB_RUN_ID"):
        document["run"] = os.environ["GITHUB_RUN_ID"]
    return document


def write_part(path: str, document: dict) -> None:
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(json.dumps(document, indent=0, sort_keys=True) + "\n", encoding="utf-8")


# --- the merge: REACH.md ---------------------------------------------------------------------------------------------------

def documents(paths) -> list:
    """Every part document under `paths` (files, or folders searched at any depth), in a stable order."""
    found = []
    for each in paths:
        path = Path(each)
        candidates = sorted(path.rglob("*.json")) if path.is_dir() else [path]
        for candidate in candidates:
            try:
                document = json.loads(candidate.read_text(encoding="utf-8"))
            except (OSError, ValueError):
                continue
            if isinstance(document, dict) and document.get("reach") == FORMAT and "tests" in document:
                document["_source"] = str(candidate)
                found.append(document)
    return found


def _functions(document: dict, table: dict) -> dict:
    names = document.get("functions") or []
    return {names[int(key)]: count for key, count in (table or {}).items()}


def _module(function: str) -> str:
    return function.split(":", 1)[0]


def _top(table: dict, most: int = 3) -> str:
    if not table:
        return ""
    ordered = sorted(table.items(), key=lambda item: (-item[1], item[0]))
    shown = ", ".join("`%s` %d" % (name, count) for name, count in ordered[:most])
    return shown + (" (+%d)" % (len(ordered) - most) if len(ordered) > most else "")


def rows(found: list) -> list:
    """(lane, test id, entry with `python` named) for every test of every document; a test id met twice in one lane (a
    rerun) keeps its first."""
    seen, out = set(), []
    for document in found:
        lane = document.get("lane") or "?"
        for test_id, entry in sorted(document["tests"].items()):
            if (lane, test_id) in seen:
                continue
            seen.add((lane, test_id))
            named = dict(entry)
            named["python"] = _functions(document, entry.get("python"))
            out.append((lane, test_id, named))
    return out


def markdown(found: list) -> list:
    table = rows(found)
    lanes = sorted({lane for lane, _, _ in table})
    lines = ["# What each test reaches (tests/rustdiff/reach.py)", "",
             "From %d part document(s)%s, Python %s. Classes: RUST (Rust calls, no product Python), MIXED (both), PYTHON "
             "(product Python, no Rust call), CORE-INDEPENDENT (neither), SKIPPED (not run: nothing measured). Fixtures' "
             "reach is their tests'; a product module's import is no test's." % (
                 len(found), "" if not any(each.get("run") for each in found) else " of run " + ", ".join(
                     sorted({str(each["run"]) for each in found if each.get("run")})),
                 ", ".join(sorted({each.get("python", "?") for each in found}))), "",
             "## Totals by edition lane", "",
             "| lane | files | tests | " + " | ".join(CLASSES) + " | MIXED/PYTHON words only | Python only by a child | "
             "C# host calls |",
             "|---|---:|---:|" + "---:|" * len(CLASSES) + "---:|---:|---:|"]
    for lane in lanes + ["all"]:
        mine = [entry for each, _, entry in table if lane in ("all", each)]
        lines.append("| %s | %d | %d | %s | %d | %d | %d |" % (
            lane, len({entry["file"] for entry in mine}), len(mine),
            " | ".join(str(sum(1 for entry in mine if entry["class"] == kind)) for kind in CLASSES),
            sum(1 for entry in mine if entry.get("words_only")),
            sum(1 for entry in mine if entry.get("children") and not entry["python"]),
            sum(1 for entry in mine if entry.get("host"))))
    modules, entries = {}, {}
    for lane, test_id, entry in table:
        for module in {_module(name) for name in entry["python"]}:
            modules.setdefault(module, {}).setdefault(lane, set()).add(test_id)
        for word in entry.get("rust") or {}:
            entries.setdefault(word.split(":", 1)[0], {}).setdefault(lane, set()).add(test_id)
    lines += ["", "## The product's Python modules, by the tests that ran them", "",
              "| module | " + " | ".join(lanes) + " |", "|---|" + "---:|" * len(lanes)]
    for module in sorted(modules, key=lambda name: (-sum(len(each) for each in modules[name].values()), name)):
        lines.append("| `%s` | %s |" % (module, " | ".join(str(len(modules[module].get(lane, ()))) for lane in lanes)))
    lines += ["", "## Rust entries, by the tests that made them", "",
              "| entry | " + " | ".join(lanes) + " |", "|---|" + "---:|" * len(lanes)]
    for word in sorted(entries):
        lines.append("| %s | %s |" % (word, " | ".join(str(len(entries[word].get(lane, ()))) for lane in lanes)))
    lines += ["", "## Per file", "",
              "| lane | file | tests | RUST | MIXED | PYTHON | CORE-IND. | SKIPPED | Rust entries | Python modules |",
              "|---|---|---:|---:|---:|---:|---:|---:|---|---|"]
    by_file = {}
    for lane, test_id, entry in table:
        by_file.setdefault((lane, entry["file"]), []).append(entry)
    for (lane, name), mine in sorted(by_file.items()):
        rust, modules_ = {}, {}
        for entry in mine:
            for word, count in (entry.get("rust") or {}).items():
                _add(rust, word.split(" ", 1)[0], count)
            for function in entry["python"]:
                _add(modules_, _module(function))
        lines.append("| %s | `%s` | %d | %s | %s | %s |" % (
            lane, name, len(mine), " | ".join(str(sum(1 for entry in mine if entry["class"] == kind)) for kind in CLASSES),
            _top(rust), _top(modules_)))
    lines += ["", "## Per test id", "",
              "| lane | test id | class | outcome | Rust entries | Python functions |", "|---|---|---|---|---|---|"]
    for lane, test_id, entry in table:
        python = entry["python"]
        lines.append("| %s | `%s` | %s%s | %s | %s | %s |" % (
            lane, test_id.replace("|", "/"), entry["class"], " (words)" if entry.get("words_only") else "",
            entry["outcome"], _top(entry.get("rust") or {}),
            ("%d: " % len(python) + _top(python)) if python else ""))
    return lines


def summary(found: list) -> dict:
    """{lane: {class: tests}} and {lane: {file: {class: tests}}} of the documents."""
    by_lane, by_file = {}, {}
    for lane, _, entry in rows(found):
        _add(by_lane.setdefault(lane, {}), entry["class"])
        _add(by_file.setdefault(lane, {}).setdefault(entry["file"], {}), entry["class"])
    return {"lanes": by_lane, "files": by_file}


def main(argv=None) -> int:
    argv = list(sys.argv[1:] if argv is None else argv)
    if argv[:1] == ["--worker"]:
        if len(argv) < 4 or argv[2] != "--":
            raise SystemExit("usage: reach.py --worker OUT -- SCRIPT ARGS...")
        return worker(argv[1], argv[3], argv[4:])
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--merge", nargs="+", required=True, metavar="PATH", help="part documents, or folders holding them")
    parser.add_argument("--out", metavar="MD", help="REACH.md's tables")
    parser.add_argument("--json", metavar="FILE", help="the totals by lane and by file, as JSON")
    args = parser.parse_args(argv)
    found = documents(args.merge)
    if not found:
        print("no reach document under %s" % ", ".join(args.merge), file=sys.stderr)
        return 1
    counted = summary(found)
    for lane, classes in sorted(counted["lanes"].items()):
        print("%-10s %s" % (lane, "  ".join("%s %d" % (kind, classes.get(kind, 0)) for kind in CLASSES)))
    if args.out:
        Path(args.out).write_text("\n".join(markdown(found)) + "\n", encoding="utf-8")
        print("written: %s" % args.out)
    if args.json:
        Path(args.json).write_text(json.dumps(counted, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
