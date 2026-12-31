"""Which test modules are window modules: every test in them needs the settings window compiled (the maintainer, 2026-12-08).

The maintainer's decision of 2026-12-08 ("하나로 줄이자"): the test modules that compile or start the settings window run on ONE
Python per edition - 3.13, the quick run's - instead of on 3.13, 3.14 and 3.15; every other module still runs on all
three. The window is C#, compiled by the in-box csc into the same bytes whichever Python runs the test, and the product
has no Python since the Rust core. tests/data/window_modules.json is the list (scripts/test_parts.py reads it: its
--window-modules without leaves them out of 3.14's and 3.15's parts), and tests/test_window_modules.py holds that list to
what this finds, both ways.

A module is a window module only if EVERY test it holds needs the window's build. A test needs it when the window is
compiled - a csc start whose sources include the window's (anything under src/gui/: guiscan's lists, a path into src/gui/), or a
run of scripts/build/make_gui.ps1 - by something the test cannot run without: its module's setUpModule, its class's setUpClass or
setUp, or the test itself, through every function, method (super()'s too) and helper class those call. Only what is
called counts: a test that names a build without making it does not need it. A module with one test that needs
none of it stays on every Python, however slow the rest is (a split candidate). A csc start that compiles something
else - a stand-in core, a probe of its own, a reproducibility program - is not the window's build.

The tests are what the loader finds, as discover finds them, in a fresh interpreter with the environment of the lane
that runs the suite (each edition's, SCANS); only the files that can reach a csc or make_gui start at all are imported
(candidates: by their text and the modules of tests they import, wider than the window modules); what each one
reaches is read from the source of the functions it runs, names resolved as the running module resolves them. Nothing
is run but imports: no test, fixture or compile.

    python tests/windowscan.py --suites tests           # this environment's answer for the suites named, as JSON
    python tests/windowscan.py --report                 # every suite in each edition's environment: window and mixed
    python tests/windowscan.py --write                  # the same scan: the list, written
"""
from __future__ import annotations

import argparse
import ast
import inspect
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import types
import unittest
import warnings

ROOT = Path(__file__).resolve().parents[1]
LIST = ROOT / "tests" / "data" / "window_modules.json"
GUI = os.path.normcase(str(ROOT / "src" / "gui")) + os.sep
SUITES = ("tests", "src/advanced/tests")
# Where the functions read live: a function from anywhere else (the standard library, src/) is not followed.
FOLLOWED = tuple(os.path.normcase(str(ROOT / suite)) + os.sep for suite in SUITES)
RUNNERS = frozenset({"run", "Popen", "check_call", "check_output", "call"})
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
# The environment of each lane that runs a suite (scripts/test_parts.py LANES): tests/ runs in both editions' lanes.
ENVIRONMENTS = {
    "standard": {"PYTHONPATH": "src", "CODEX_AR_EDITION": "standard"},
    "advanced": {"PYTHONPATH": os.pathsep.join(("src", "src/advanced/src")), "CODEX_AR_EDITION": "advanced"},
}
# Each edition's environment and the suites its lane runs: tests/ in both, src/advanced/tests/ in the advanced one.
SCANS = (("standard", ("tests",)), ("advanced", ("tests", "src/advanced/tests")))
# A path into src/gui/ named in a function's own text: `ROOT / "src" / "gui" / ...`, "gui/x.cs", guiscan's lists.
GUI_TEXT = re.compile(r"""\bguiscan\b|["']gui["']|["'](?:src/(?:advanced/)?)?gui[/\\]|host\.sources|window\.sources""")


class Reach:
    """What each function reaches, read from its source: a window build, or nothing."""

    def __init__(self):
        self.trees: dict[str, dict] = {}
        self.memo: dict = {}
        self.built: dict = {}

    # --- the function's source ---------------------------------------------------------------------
    def node(self, function):
        """The ast of a function of tests/ or src/advanced/tests/, found by its file and first line; None for any other."""
        function = inspect.unwrap(function)
        code = getattr(function, "__code__", None)
        if code is None:
            return None
        filename = os.path.normcase(os.path.abspath(code.co_filename))
        if not filename.startswith(FOLLOWED):
            return None
        index = self.trees.get(filename)
        if index is None:
            index = {}
            try:
                tree = parsed(Path(code.co_filename).read_text(encoding="utf-8"))
            except (OSError, SyntaxError, ValueError):
                tree = ast.Module(body=[], type_ignores=[])
            for found in ast.walk(tree):
                if isinstance(found, (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda)):
                    lines = [found.lineno] + [item.lineno for item in getattr(found, "decorator_list", [])]
                    for line in lines:
                        index.setdefault((line, getattr(found, "name", "<lambda>")), found)
            self.trees[filename] = index
        return index.get((code.co_firstlineno, code.co_name)) or next(
            (found for (line, name), found in index.items() if name == code.co_name and line == code.co_firstlineno),
            None)

    # --- names, resolved as the running function resolves them ------------------------------------
    @staticmethod
    def value(function, name: str):
        namespace = getattr(inspect.unwrap(function), "__globals__", {})
        if name in namespace:
            return namespace[name]
        return getattr(__builtins__, name, None) if not isinstance(__builtins__, dict) else __builtins__.get(name)

    def resolve(self, function, expression, owner):
        """The object an expression of names and attributes stands for (`x`, `mod.f`, `self.m`, `cls.m`), or None."""
        if isinstance(expression, ast.Name):
            if expression.id in ("self", "cls") and owner is not None:
                return owner
            return self.value(function, expression.id)
        if isinstance(expression, ast.Attribute):
            base = self.resolve(function, expression.value, owner)
            if base is None:
                return None
            try:
                found = inspect.getattr_static(base, expression.attr)
            except AttributeError:
                return None
            return found
        return None

    @staticmethod
    def callable_of(found):
        """The Python function behind what a name resolved to: a function, a method, a classmethod, a staticmethod, a
        property's getter. A class stands for its __init__ (a helper made with it runs it)."""
        if isinstance(found, (classmethod, staticmethod)):
            found = found.__func__
        if isinstance(found, property):
            found = found.fget
        if isinstance(found, types.MethodType):
            found = found.__func__
        if isinstance(found, type):
            found = found.__dict__.get("__init__")
        return found if isinstance(found, types.FunctionType) else None

    def texts(self, function, tree) -> list[str]:
        """The function's own text, and every module-level str or path value it names."""
        found = [ast.unparse(tree)]
        for item in ast.walk(tree):
            if isinstance(item, ast.Name):
                value = self.value(function, item.id)
                values = value if isinstance(value, (list, tuple)) else [value]
                for each in values:
                    if isinstance(each, (str, os.PathLike)):
                        found.append(os.fspath(each))
        return found

    def window_evidence(self, function, tree, depth: int = 0) -> bool:
        """Whether a csc start in this function compiles the window's sources: the function, or a module-level value or
        a function of tests it names (two calls deep), names a path into src/gui/ or guiscan's lists."""
        for text in self.texts(function, tree):
            if GUI_TEXT.search(text) or (os.path.normcase(text) + os.sep).startswith(GUI):
                return True
        if depth >= 2:
            return False
        for item in ast.walk(tree):
            if isinstance(item, (ast.Name, ast.Attribute)):
                target = self.callable_of(self.resolve(function, item, None))
                inner = self.node(target) if target is not None else None
                if inner is not None and inner is not tree and self.window_evidence(target, inner, depth + 1):
                    return True
        return False

    def is_csc(self, function, tree, argument) -> bool:
        local_csc = "csc.exe" in ast.unparse(tree).lower()
        for item in ast.walk(argument):
            if isinstance(item, ast.Constant) and isinstance(item.value, str) and item.value.lower().endswith("csc.exe"):
                return True
            if isinstance(item, (ast.Name, ast.Attribute)):
                value = self.resolve(function, item, None)
                if isinstance(value, (str, os.PathLike)) and os.fspath(value).lower().endswith("csc.exe"):
                    return True
                if value is None and isinstance(item, ast.Name) and "csc" in item.id.lower() and local_csc:
                    return True
        return False

    def is_make_gui(self, function, argument) -> bool:
        for item in ast.walk(argument):
            if isinstance(item, ast.Constant) and isinstance(item.value, str) and "make_gui" in item.value:
                return True
            if isinstance(item, (ast.Name, ast.Attribute)):
                value = self.resolve(function, item, None)
                if isinstance(value, (str, os.PathLike)) and "make_gui" in os.fspath(value):
                    return True
        return False

    def builds(self, function, tree) -> bool:
        """Whether the function itself starts a window build: csc on the window's sources, or make_gui.ps1."""
        for item in ast.walk(tree):
            if not isinstance(item, ast.Call) or not item.args:
                continue
            name = item.func.attr if isinstance(item.func, ast.Attribute) else getattr(item.func, "id", None)
            if name not in RUNNERS:
                continue
            argument = item.args[0]
            if self.is_make_gui(function, argument):
                return True
            if self.is_csc(function, tree, argument) and self.window_evidence(function, tree):
                return True
        return False

    @staticmethod
    def is_super(item) -> bool:
        """`super().name`, as a method calls the next class's."""
        return (isinstance(item, ast.Attribute) and isinstance(item.value, ast.Call)
                and isinstance(item.value.func, ast.Name) and item.value.func.id == "super" and not item.value.args)

    @staticmethod
    def after(function, owner, name):
        """What `super().name` stands for in `function`, a method of a class in `owner`'s MRO: `name` on the classes after
        the one whose own dict holds the function."""
        if not isinstance(owner, type):
            return None
        mro = owner.__mro__
        for index, cls in enumerate(mro):
            if any(Reach.callable_of(value) is function for value in vars(cls).values()):
                for later in mro[index + 1:]:
                    if name in vars(later):
                        return vars(later)[name]
                return None
        return None

    def reaches(self, function, owner=None) -> bool:
        """Whether running `function` (a method of `owner`, a class, when it is one) can start a window build."""
        function = self.callable_of(function) or function
        if not isinstance(function, types.FunctionType):
            return False
        tree = self.node(function)
        if tree is None:
            return False
        key = (tree, owner)
        if key in self.memo:
            return self.memo[key]
        self.memo[key] = False          # a cycle reaches nothing new
        if tree not in self.built:
            self.built[tree] = self.builds(function, tree)
        answer = self.built[tree]
        if not answer:
            # What the function calls - a function, a method of its class, a helper class made (its __init__), the next
            # class's method through super() - and nothing it only names: a test that names a build without making it
            # does not need it, and a build handed on uncalled is left out, which leaves its module on every Python.
            for call in ast.walk(tree):
                if not isinstance(call, ast.Call):
                    continue
                item = call.func
                if self.is_super(item):
                    found = self.after(function, owner, item.attr)
                elif isinstance(item, (ast.Name, ast.Attribute)):
                    found = self.resolve(function, item, owner)
                else:
                    continue
                if found is None:
                    continue
                target = self.callable_of(found)
                if target is None:
                    continue
                cls = found if isinstance(found, type) else (
                    owner if self.is_super(item) or isinstance(item, ast.Attribute) and isinstance(item.value, ast.Name)
                    and item.value.id in ("self", "cls") else None)
                if self.reaches(target, cls):
                    answer = True
                    break
        self.memo[key] = answer
        return answer

    def module_body_builds(self, module) -> bool:
        """Whether a module builds the window while it is imported (code outside every function)."""
        path = getattr(module, "__file__", None)
        if not path or not os.path.normcase(os.path.abspath(path)).startswith(FOLLOWED):
            return False
        if path not in self.built:
            try:
                tree = parsed(Path(path).read_text(encoding="utf-8"))
            except (OSError, SyntaxError, ValueError):
                tree = ast.Module(body=[], type_ignores=[])
            body = ast.Module(body=[item for item in tree.body if not isinstance(
                item, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef))], type_ignores=[])
            shim = types.FunctionType((lambda: None).__code__, vars(module))
            self.built[path] = self.builds(shim, body)
        return self.built[path]


DEFAULTS = {name: getattr(unittest.TestCase, name) for name in ("setUpClass", "setUp")}


def tests_of(suite) -> list:
    found = []
    for item in suite:
        if isinstance(item, unittest.TestSuite):
            found.extend(tests_of(item))
        else:
            found.append(item)
    return found


def needs(reach: Reach, test) -> bool:
    """Whether a test cannot run without a window build: its module's setUpModule (or the module's import), its class's
    setUpClass or setUp, or the test itself reaches one."""
    cls = type(test)
    if cls.__module__.startswith("unittest"):
        return False            # a file the loader could not import, or a stand-in: never a window test
    module = sys.modules.get(cls.__module__)
    if module is not None:
        if reach.reaches(getattr(module, "setUpModule", None)) or reach.module_body_builds(module):
            return True
    for name, default in DEFAULTS.items():
        found = inspect.getattr_static(cls, name, None)
        function = Reach.callable_of(found)
        if function is not None and function is not Reach.callable_of(default) and reach.reaches(function, cls):
            return True
    method = inspect.getattr_static(cls, test._testMethodName, None)
    return reach.reaches(method, cls)


# A file that could start a window build at all: it starts programs, and names make_gui, or csc and a path into gui/.
STARTS = re.compile(r"\bsubprocess\b|\bPopen\b")
MAKE_GUI = re.compile(r"make_gui")
CSC_TEXT = re.compile(r"csc", re.IGNORECASE)


def parsed(text: str):
    """The text's ast, without the SyntaxWarnings an old escape in a test's string would print."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", SyntaxWarning)
        return ast.parse(text)


def static_imports(path: Path) -> set[str]:
    """The top-level names of the modules a file imports anywhere in it (`import x`, `from x import y`)."""
    try:
        tree = parsed(path.read_text(encoding="utf-8"))
    except (OSError, SyntaxError, ValueError):
        return set()
    found = set()
    for item in ast.walk(tree):
        if isinstance(item, ast.Import):
            found.update(alias.name.split(".")[0] for alias in item.names)
        elif isinstance(item, ast.ImportFrom) and item.module and not item.level:
            found.add(item.module.split(".")[0])
    return found


def candidates() -> dict[str, list[str]]:
    """For each suite, its test files that can reach a window build at all: the file, or a module under tests/ or
    src/advanced/tests/ it imports (to the end), starts programs and names make_gui, or csc and a path into gui/. Read from the text alone, wider
    than the window modules and never narrower - a file no such module is imported by cannot run a window build - so
    only these are imported for the scan, which keeps it to a fraction of the suite's imports."""
    files = {}
    for suite in SUITES:
        # The helpers below a suite (tests/rustdiff's probes among them) too: a test reaches a build through them.
        for path in sorted((ROOT / suite).rglob("*.py"), key=lambda found: (len(found.parts), str(found))):
            files.setdefault(path.stem, path)
    graph = {stem: static_imports(path) & set(files) for stem, path in files.items()}
    reaching = set()
    for stem, path in files.items():
        text = path.read_text(encoding="utf-8")
        if STARTS.search(text) and (MAKE_GUI.search(text) or (CSC_TEXT.search(text) and GUI_TEXT.search(text))):
            reaching.add(stem)
    grown = True
    while grown:
        grown = False
        for stem, imported in graph.items():
            if stem not in reaching and imported & reaching:
                reaching.add(stem)
                grown = True
    return {suite: [path.name for path in sorted((ROOT / suite).glob("test*.py")) if path.stem in reaching]
            for suite in SUITES}


def scan(suites) -> dict:
    """For each candidate file of `suites`, as discover loads it in this interpreter: how many tests, and how many need
    the window. A file that is no candidate needs none of it and is not imported."""
    sys.path[0] = os.getcwd()
    sys.path.insert(1, str(ROOT / "tests"))
    from scripts.build import ref26
    ref26.reference_path()
    loader = unittest.TestLoader()
    reach = Reach()
    answer = {}
    chosen = candidates()
    for suite in suites:
        for name in chosen[suite]:
            tests = tests_of(loader.discover(suite, pattern=name))
            answer["%s/%s" % (suite, name)] = {"tests": len(tests), "window": sum(needs(reach, test) for test in tests)}
    return answer


def scan_everywhere() -> dict:
    """Every suite in every lane environment that runs it (SCANS), one fresh interpreter for each environment, the two
    at once: {environment: answer}."""
    started = []
    for lane, suites in SCANS:
        environment = dict(os.environ)
        environment.update(ENVIRONMENTS[lane])
        handle, errors = tempfile.TemporaryFile(), tempfile.TemporaryFile()
        child = subprocess.Popen([sys.executable, str(Path(__file__).resolve()), "--suites", *suites], cwd=str(ROOT),
                                 env=environment, stdin=subprocess.DEVNULL, stdout=handle, stderr=errors,
                                 creationflags=NO_WINDOW)
        started.append((lane, suites, child, handle, errors))
    answers = {}
    try:
        for lane, suites, child, handle, errors in started:
            child.wait(timeout=1800)
            handle.seek(0)
            errors.seek(0)
            lines = handle.read().decode("utf-8", "replace").strip().splitlines()
            if child.returncode != 0 or not lines:
                raise RuntimeError("the scan of %s (%s) failed: %s" % (" and ".join(suites), lane,
                                                                       errors.read().decode("utf-8", "replace")[-3000:]))
            answers[lane] = json.loads(lines[-1])
    finally:
        for _, _, child, handle, errors in started:
            if child.poll() is None:
                child.kill()
                child.wait()
            handle.close()
            errors.close()
    return answers


def window_modules(answers: dict) -> list[str]:
    """The files whose every test needs the window in every environment that runs them."""
    verdicts: dict[str, bool] = {}
    for answer in answers.values():
        for name, counts in answer.items():
            whole = counts["tests"] > 0 and counts["window"] == counts["tests"]
            verdicts[name] = verdicts.get(name, True) and whole
    return sorted(name for name, whole in verdicts.items() if whole)


def mixed_modules(answers: dict) -> list[str]:
    """The files with some tests that need the window and some that do not: split candidates."""
    found = set()
    for answer in answers.values():
        for name, counts in answer.items():
            if 0 < counts["window"] < counts["tests"]:
                found.add(name)
    return sorted(found)


ABOUT = ("The window modules (the maintainer, 2026-12-08): every test in each needs the settings window compiled, so they run on "
         "Python 3.13 alone in each edition's lane and scripts/test_parts.py --window-modules without leaves them out "
         "of the 3.14 and 3.15 parts. Written by `python tests/windowscan.py --write`; tests/test_window_modules.py "
         "holds it to what tests/windowscan.py finds.")


def write(path: Path = LIST) -> list[str]:
    modules = window_modules(scan_everywhere())
    path.write_text(json.dumps({"about": ABOUT, "modules": modules}, indent=1) + "\n", encoding="utf-8")
    return modules


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    which = parser.add_mutually_exclusive_group(required=True)
    which.add_argument("--suites", nargs="+", choices=SUITES, help="this environment's answer for these suites, as JSON")
    which.add_argument("--write", action="store_true", help="scan every suite in every lane environment, write the list")
    which.add_argument("--report", action="store_true", help="scan everywhere and print the window and mixed modules")
    options = parser.parse_args(argv)
    if options.suites:
        print(json.dumps(scan(options.suites), sort_keys=True))
        return 0
    if options.write:
        modules = write()
        print("%d window modules written to %s" % (len(modules), LIST))
        return 0
    answers = scan_everywhere()
    print(json.dumps({"window": window_modules(answers), "mixed": mixed_modules(answers)}, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
