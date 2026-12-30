"""The harness's one entry point, for CI's rustdiff job (PLAN 7, S0.1's workflow) and for a person:

    python -X utf8 tests/rustdiff/run.py --build      # cargo build the harness crate, then every diff
    python -X utf8 tests/rustdiff/run.py              # every diff, on binaries already built
    python -X utf8 tests/rustdiff/run.py --reference v0.6.26 -v
    python -X utf8 tests/rustdiff/run.py -k Ids              # only the tests whose name has Ids (unittest's -k)
    python -X utf8 tests/rustdiff/run.py --reference-python system   # the reference on this Python, not the bundled one
    python -X utf8 tests/rustdiff/run.py --part 2/8 --annotate --report R.json --seconds S.json   # one CI part (rustdiff.yml)
    python -X utf8 tests/rustdiff/run.py --list-parts 8        # how the families are dealt into 8 parts; runs nothing
    python -X utf8 tests/rustdiff/run.py --refresh-seconds S1.json S2.json ...   # the parts' seconds into the table

From the repository root, on any PYTHONPATH (it sets its own). Exit 0 when every diff is identical or an intended
difference (intended.py), 1 when one differs, fails or an intended entry is stale, 2 when the binaries are missing. The reference tag must be in the checkout (CI: fetch the
tags; a missing tag on CI fails, as tests/released.py has it). CARGO_BUILD_JOBS defaults to 4.

CAR_INTENDED_COLLECT (seat fixa's authoring aid in intended.py: an unnamed difference is written to the file it names
and its case passes) makes this refuse to run (exit 2) unless --authoring is given, and on CI always (seat guardfix,
REVIEW-gate2 NOTE 4); an authoring run that collected a difference ends with 1, never as a pass.

Parts (seat diffci; the maintainer's T6 of 2026-12-06): a FAMILY is one module of cases (`diffs`, every `diffs_*.py`, every
`*_diffs.py`), the unit a part takes whole. `--part K/N` runs the K-th of N parts: scripts/test_parts.py's own `deal`
(longest first, each to the lightest part, deterministic) over each family's seconds in tests/data/rustdiff_durations.json,
which `--seconds` (one part's figures) and `--refresh-seconds` (every part's into the table) keep; a family the table lacks
weighs its test count times the measured seconds per test (UNMEASURED_RATE where nothing is measured). Every family
is imported as in a whole run, so a part sees the same import-time setup; only its own families' tests are loaded. Without
`--part` the run is what it always was. .github/workflows/rustdiff.yml runs the parts weekly on dev and in the release run.
On CI only (GITHUB_ACTIONS=true) the few classes in UNGUARDED run after the rest with their own real-world guard lifted.
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import statistics
import sys
import time
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
# intended.py's authoring aid: set, a difference no entry names is collected instead of failing its test.
COLLECT = "CAR_INTENDED_COLLECT"
# Each family's seconds, as the CI parts measured them (`--refresh-seconds`): what `--part` deals by.
DURATIONS = ROOT / "tests" / "data" / "rustdiff_durations.json"
TEST_DEF = re.compile(r"(?m)^\s+def (test\w*)\(")
# Seconds per test where no family is measured yet: the alpha's whole run, 574 tests in 20,085 s (GROUNDWORK, seat alpha's
# B.3) - an estimate, replaced by the parts' own figures at the first --refresh-seconds.
UNMEASURED_RATE = 35.0


def families() -> list[str]:
    """Every family the run loads, in its order: `diffs` (S0.4's proof), every `diffs_*.py` beside it (S1.1, S1.2:
    diffs_leaves_machine, diffs_store, ...) and every `*_diffs.py` (S3.1: platform_diffs, ...). Each seat's cases are a
    module of their own with its own RECORD, and none edits another's."""
    return (["diffs"] + sorted(path.stem for path in HERE.glob("diffs_*.py"))
            + sorted(path.stem for path in HERE.glob("*_diffs.py")))


def parts_module():
    """scripts/test_parts.py, as rust_deal.py loads it: its `deal` and `parse_part` are the ones every CI part uses."""
    sys.path[:] = [entry for entry in sys.path if Path(entry or ".").resolve() != HERE]
    if str(ROOT / "tests") not in sys.path:
        sys.path.insert(0, str(ROOT / "tests"))
    from rustdiff import rust_deal
    return rust_deal.parts_module()


def read_seconds(path: Path | None = None) -> dict:
    """The table's seconds per family (an entry that is not a number of seconds is left out); nothing where the file
    cannot be read."""
    try:
        document = json.loads((path or DURATIONS).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    return parts_module().seconds_table(document.get("seconds") if isinstance(document, dict) else None)


def test_count(family: str) -> int:
    """How many tests the family's file defines (at least one): the weight of a family no part has measured yet."""
    try:
        return max(1, len(TEST_DEF.findall((HERE / (family + ".py")).read_text(encoding="utf-8"))))
    except OSError:
        return 1


def weights(names: list, seconds: dict) -> dict:
    """What each family is dealt by: its measured seconds; else its test count times the median seconds per test of the
    measured families (UNMEASURED_RATE where none is measured)."""
    measured = [seconds[name] / test_count(name) for name in names if name in seconds]
    rate = statistics.median(measured) if measured else UNMEASURED_RATE
    return {name: seconds[name] if name in seconds else test_count(name) * rate for name in names}


def deal(count: int, path: Path | None = None, names: list | None = None) -> list:
    """The families in `count` parts, by test_parts' deal: the same families, count and table always give the same parts."""
    names = families() if names is None else names
    return parts_module().deal(names, count, weights(names, read_seconds(path)))


def list_parts(count: int, path: Path | None = None) -> list[str]:
    """`--list-parts`: each part's expected seconds and its families."""
    names = families()
    figures = weights(names, read_seconds(path))
    lines = []
    for index, part in enumerate(deal(count, path, names), 1):
        total = sum(figures[name] for name in part)
        lines.append("part %d/%d: %d families, about %d s (%.1f min): %s"
                     % (index, count, len(part), round(total), total / 60, " ".join(part)))
    return lines


def refresh_seconds(paths, path: Path | None = None) -> dict:
    """`--refresh-seconds`: every part's `--seconds` file into the table. A family a file names takes that figure; a
    family no file names keeps its old one; a family that is no longer there leaves the table. Returns the table."""
    table = read_seconds(path)
    for each in paths:
        document = json.loads(Path(each).read_text(encoding="utf-8"))
        table.update(parts_module().seconds_table(document.get("seconds")))
    present = set(families())
    table = {name: round(table[name], 1) for name in sorted(table) if name in present}
    (path or DURATIONS).write_text(json.dumps({
        "about": "each rustdiff family's seconds on a CI part (tests/rustdiff/run.py --refresh-seconds over the parts' "
                 "--seconds files): what run.py --part deals by",
        "seconds": table}, indent=2, sort_keys=False) + "\n", encoding="utf-8")
    return table


def family_of(test_id: str) -> str:
    """The family a test id belongs to: `rustdiff.<family>.Class.test`, or a class fixture's `setUpClass
    (rustdiff.<family>.Class)`."""
    found = re.search(r"\brustdiff\.(\w+)", test_id)
    if found:
        return found.group(1)
    return test_id.split(".", 1)[0]


# The cases whose subject IS the act a real-world guard refuses, so that with the guard set the Rust side can only differ
# from the reference (which reads no guard): a program of ours started (car-platform spawn.rs), gh started
# (the network guard), the live process table read (the process guard). A whole run with every guard set had exactly these
# red (GROUNDWORK, the alpha's run of 574 tests: SpawnDiff, OpenerDiff x2, ToastDiff, PortFixAGhDiff, LiveQuestions; green
# rerun without the guards), and MwLiveTests starts the measurement helper through WMI. On CI only (GITHUB_ACTIONS=true:
# a runner that is thrown away after its job) each class runs after the rest with just its own guards taken out of the
# environment, its class fixtures included, and every guard is back before the next; on a person's PC nothing is lifted
# (the house rule: every guard in every run). ToastDiff now uses a recorder and keeps its guard everywhere.
UNGUARDED = {
    "diffs_spawnfix2.SpawnDiff": ("CAR_NO_REAL_LAUNCH",),
    "diffs_ui_opener.OpenerDiff": ("CAR_NO_REAL_LAUNCH",),
    "diffs_portfixa.PortFixAGhDiff": ("CAR_NO_REAL_NETWORK",),
    "platform_live_diffs.LiveQuestions": ("CAR_NO_REAL_PROCESSES",),
    "diffs_advmw.MwLiveTests": ("CAR_NO_REAL_LAUNCH",),
}


def tests_of(suite) -> list:
    """Every test of a suite, in its order (the suites flattened: unittest still runs each class's fixtures once)."""
    found = []
    for item in suite:
        found.extend(tests_of(item) if isinstance(item, unittest.TestSuite) else [item])
    return found


def unguarded_plan(suite, environ=None) -> list:
    """[(guards to lift, suite)]: the run's suite as it is, its guards all set; and on CI only, each UNGUARDED class taken
    out of it into a suite of its own, run after the rest without that class's guards."""
    environ = os.environ if environ is None else environ
    tests = tests_of(suite)
    if environ.get("GITHUB_ACTIONS") != "true":
        return [((), unittest.TestSuite(tests))]
    key = lambda test: "%s.%s" % (type(test).__module__.rsplit(".", 1)[-1], type(test).__name__)  # noqa: E731
    plan = [((), unittest.TestSuite([test for test in tests if key(test) not in UNGUARDED]))]
    for name, guards in UNGUARDED.items():
        taken = [test for test in tests if key(test) == name]
        if taken:
            plan.append((guards, unittest.TestSuite(taken)))
    return plan


class Lifted:
    """`with Lifted(guards):` those guards out of os.environ (each Rust process a diff starts inherits it), and back after."""

    def __init__(self, guards, environ=None):
        self.guards, self.environ, self.held = tuple(guards), (os.environ if environ is None else environ), {}

    def __enter__(self):
        self.held = {name: self.environ.pop(name) for name in self.guards if name in self.environ}
        if self.guards:
            print("on CI without %s: %s" % (", ".join(self.guards), "the case's subject is what the guard refuses"),
                  flush=True)
        return self

    def __exit__(self, *_exc):
        self.environ.update(self.held)


def authoring_refusal(authoring: bool, environ=None) -> str | None:
    """Why this run may not start with CAR_INTENDED_COLLECT set: on CI never, elsewhere only with --authoring."""
    environ = os.environ if environ is None else environ
    if not environ.get(COLLECT):
        return None
    if environ.get("GITHUB_ACTIONS") == "true" or environ.get("CI"):
        return ("%s is set on CI: a difference no intended entry names would pass instead of failing - never on CI"
                % COLLECT)
    if not authoring:
        return ("%s is set: a difference no intended entry names would pass instead of failing; give --authoring to "
                "collect differences for new entries (the run then ends with 1 when it collected one)" % COLLECT)
    return None


def collected(environ=None) -> int:
    """How many differences the authoring aid's file holds now (0 where it is not set or not there)."""
    environ = os.environ if environ is None else environ
    named = environ.get(COLLECT)
    if not named:
        return 0
    try:
        return len(Path(named).read_text(encoding="utf-8").splitlines())
    except OSError:
        return 0


def authored(code: int, before: int, environ=None) -> int:
    """The run's exit code, never 0 where it collected a difference: an authoring run is not a pass."""
    fresh = collected(environ) - before
    if fresh > 0:
        print("%d difference(s) no intended entry names were collected into %s: this authoring run is not a pass"
              % (fresh, (os.environ if environ is None else environ).get(COLLECT)), file=sys.stderr)
        return max(code, 1)
    return code


# Seat rdfix: rustdiff.yml's first run (48893220292) failed parts on two things a GitHub runner has and the PC the families
# were written and gate 1 was run on has not. Every run now has this PC's, before any family is imported, and every process
# either side starts inherits them (reference.scratch_environment copies os.environ):
# * TEMP and TMP in their long form. A runner's are 8.3 short names (the home folder as RUNNER~1), so every scratch
#   folder a family makes was named one way as written and another as resolved: a package folder read as an app moved
#   behind a junction (#75, diffs_finalport PackageEnginesDiff), a route's engine outside every place an engine may be on
#   both sides (diffs_codex_nu11 RouteAutocheckDiff). The long form is the same folder; nothing else of the path changes.
# * PYTHONDONTWRITEBYTECODE=1: no __pycache__ is written into the tag's trees advref extracts (the bundled embeddable
#   runtime honours the variable), which diffs_covadv SameSource holds to be the tag's files, every one.
STEADY = {"PYTHONDONTWRITEBYTECODE": "1"}
TEMP_VARIABLES = ("TEMP", "TMP")


def long_path(path: str) -> str:
    """`path` with every 8.3 short name in it spelled out (GetLongPathNameW); itself where Windows cannot answer."""
    if os.name != "nt" or not path:
        return path
    import ctypes
    from ctypes import wintypes

    call = ctypes.WinDLL("kernel32", use_last_error=True).GetLongPathNameW
    call.argtypes, call.restype = (wintypes.LPCWSTR, wintypes.LPWSTR, wintypes.DWORD), wintypes.DWORD
    size = call(path, None, 0)
    if not size:
        return path
    buffer = ctypes.create_unicode_buffer(size)
    written = call(path, buffer, size)
    return buffer.value if 0 < written < size else path


def steady_environment(environ=None, spell=None) -> dict:
    """Give `environ` (os.environ) this PC's TEMP, TMP and bytecode setting (STEADY); {name: value} of what changed. In
    os.environ, tempfile's folder is looked for again, so the harness's own scratch folders follow."""
    own = environ is None
    environ = os.environ if own else environ
    spell = spell or long_path
    changed = {}
    for name in TEMP_VARIABLES:
        value = environ.get(name)
        if value and spell(value) != value:
            changed[name] = environ[name] = spell(value)
    for name, value in STEADY.items():
        if environ.get(name) != value:
            changed[name] = environ[name] = value
    if own:
        import tempfile

        tempfile.tempdir = None
    return changed


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(prog="tests/rustdiff/run.py", description=__doc__.split("\n\n")[0])
    parser.add_argument("--build", action="store_true",
                        help="cargo build --release --locked the harness crate, the workspace's binaries and the advanced examples first")
    parser.add_argument("--reference", metavar="TAG", help="the reference tag (default: reference.TAG)")
    parser.add_argument("--reference-python", metavar="bundled|system|PATH", default=None,
                        help="the Python the reference runs on: the product's bundled embeddable runtime (default), "
                             "this interpreter, or a python.exe / folder / embeddable .zip (refpython.py)")
    parser.add_argument("-v", "--verbose", action="store_true")
    parser.add_argument("-k", dest="pattern", action="append", help="only tests whose name matches (unittest's -k)")
    parser.add_argument("--authoring", action="store_true",
                        help="allow %s (intended.py's authoring aid); never on CI, and a run that collects ends with 1"
                             % COLLECT)
    parser.add_argument("--part", metavar="K/N", type=lambda text: parts_module().parse_part(text),
                        help="run only the K-th of N parts of the families, dealt by their seconds (rustdiff.yml's parts)")
    parser.add_argument("--list-parts", metavar="N", type=int,
                        help="print how the families are dealt into N parts and their expected seconds; run nothing")
    parser.add_argument("--seconds", metavar="FILE", help="write each family's seconds in this run to FILE (JSON)")
    parser.add_argument("--refresh-seconds", metavar="FILE", nargs="+",
                        help="merge the parts' --seconds files into tests/data/rustdiff_durations.json; run nothing")
    parser.add_argument("--report", metavar="FILE",
                        help="write the run's outcomes, every differing case with its family and error, and the summary "
                             "to FILE (JSON)")
    parser.add_argument("--annotate", action="store_true",
                        help="print a workflow error annotation for each differing case, naming its family and case")
    parser.add_argument("--no-skips", action="store_true",
                        help="fail where a selected test skipped or none ran (a holder that must really run)")
    args = parser.parse_args(argv)
    if args.list_parts is not None:
        for line in list_parts(args.list_parts):
            print(line)
        return 0
    if args.refresh_seconds:
        table = refresh_seconds(args.refresh_seconds)
        print("%d families' seconds in %s" % (len(table), DURATIONS.relative_to(ROOT).as_posix()))
        return 0
    refusal = authoring_refusal(args.authoring)
    if refusal:
        print(refusal, file=sys.stderr)
        return 2
    before = collected()
    for name, value in steady_environment().items():
        print("this run's %s: %s (run.py steady_environment)" % (name, value), flush=True)
    if args.reference:
        os.environ["CODEX_AR_REFERENCE"] = args.reference
    # The script's own folder first on the path would make its modules top-level names; the harness is a
    # package of tests/, beside released.py, and the product is src/.
    sys.path[:] = [entry for entry in sys.path if Path(entry or ".").resolve() != HERE]
    for entry in (ROOT / "src", ROOT / "tests"):
        if str(entry) not in sys.path:
            sys.path.insert(0, str(entry))
    import importlib

    from rustdiff import core, refpython, reference
    if args.reference_python:
        refpython.select(args.reference_python)
    if args.build:
        core.build()
        core.build_rest()
    absent = core.missing()
    if absent:
        print("not built: %s; run with --build" % ", ".join(absent), file=sys.stderr)
        return 2
    built = core.binary("car-core-stub").parent
    shown = built.relative_to(ROOT).as_posix() if built.is_relative_to(ROOT) else built.name
    try:
        python = refpython.describe()
    except RuntimeError as error:
        print("reference Python: %s" % error, file=sys.stderr)
        return 2
    if reference.TAG == reference.STAND_IN:
        reference.ref26.reference_path()
    else:
        sys.path.insert(0, str(reference.raw()))
    # Every family is imported, a part's too, so each sees the import-time setup a whole run has; a part loads the tests
    # of its own families only (`selected`).
    modules = [importlib.import_module("rustdiff." + name) for name in families()]
    if args.part:
        index, count = args.part
        share = set(deal(count)[index - 1])
        selected = [module for module in modules if module.__name__.rsplit(".", 1)[-1] in share]
        print("part %d/%d: %s" % (index, count, " ".join(sorted(share))), flush=True)
    else:
        selected = modules

    print("reference %s on %s; rust %s" % (reference.TAG, python, shown), flush=True)
    if args.pattern:
        unittest.defaultTestLoader.testNamePatterns = ["*%s*" % each for each in args.pattern]
    suite = unittest.TestSuite(unittest.defaultTestLoader.loadTestsFromModule(module) for module in selected)
    outcomes: dict = {}
    differing: list = []  # (test id, error text) of each failing or erring case, for --annotate and --report
    took: dict = {}  # family -> seconds: from the end of one test to the end of the next, its class fixtures in it
    clock = [time.perf_counter()]

    class Kept(unittest.TextTestResult):
        """Each test's outcome, for the intended differences' report (intended.py): pass, fail or skip."""

        def stopTest(self, test):
            super().stopTest(test)
            now = time.perf_counter()
            family = family_of(test.id())
            took[family] = took.get(family, 0.0) + now - clock[0]
            clock[0] = now

        def addSuccess(self, test):
            super().addSuccess(test)
            outcomes.setdefault(test.id(), "pass")

        def addFailure(self, test, err):
            super().addFailure(test, err)
            outcomes[test.id()] = "fail"
            differing.append((test.id(), self._exc_info_to_string(err, test)))

        def addError(self, test, err):
            super().addError(test, err)
            outcomes[test.id()] = "fail"
            differing.append((test.id(), self._exc_info_to_string(err, test)))

        def addSkip(self, test, reason):
            super().addSkip(test, reason)
            outcomes[test.id()] = "skip"

        def addSubTest(self, test, subtest, err):
            super().addSubTest(test, subtest, err)
            if err is not None:
                outcomes[test.id()] = "fail"
                differing.append((subtest.id(), self._exc_info_to_string(err, test)))

        def addUnexpectedSuccess(self, test):
            super().addUnexpectedSuccess(test)
            outcomes[test.id()] = "fail"
            differing.append((test.id(), "an expected failure passed"))

    passed = True
    for guards, share in unguarded_plan(suite):
        with Lifted(guards):
            result = unittest.TextTestRunner(verbosity=2 if args.verbose else 1, resultclass=Kept).run(share)
        passed = passed and result.wasSuccessful()
    shown: set = set()
    for module in modules:
        for line in getattr(module, "RECORD", []):
            if line not in shown:  # the seats' modules may share one list
                shown.add(line)
                print(line)
    # Gate check 1 (DECISIONS.md): every remaining difference is an intended entry resting on the maintainer's word.
    from rustdiff import intended
    lines, holds = intended.report(outcomes)
    for line in lines:
        print(line)
    unrun = no_skips_refusal(outcomes) if args.no_skips else None
    if unrun:
        print(unrun, file=sys.stderr)
    for test_id, error in differing:
        print(annotation(test_id, error) if args.annotate else "DIFFER %s" % case_name(test_id), flush=True)
    if args.annotate and not holds:
        for line in lines:
            if line.strip().startswith("STALE"):
                print("::error title=rustdiff intended::%s" % line.strip())
    code = authored(0 if passed and holds and not unrun else 1, before)
    part = "%d/%d" % args.part if args.part else None
    if args.seconds:
        Path(args.seconds).write_text(json.dumps({"part": part, "seconds": {name: round(value, 1) for name, value
                                                                           in sorted(took.items())}}, indent=1),
                                      encoding="utf-8")
    if args.report:
        Path(args.report).write_text(json.dumps({
            "part": part, "exit": code, "outcomes": outcomes,
            "differing": [{"family": family_of(test_id), "case": case_name(test_id), "error": error}
                          for test_id, error in differing],
            "summary": lines + ([unrun] if unrun else [])}, indent=1, ensure_ascii=False), encoding="utf-8")
    return code


def case_name(test_id: str) -> str:
    """A test id as `family: Class.test` (a subtest keeps its parameters)."""
    family = family_of(test_id)
    rest = test_id.split("rustdiff.%s." % family, 1)[-1] if "rustdiff.%s." % family in test_id else test_id
    return "%s: %s" % (family, rest)


def annotation(test_id: str, error: str) -> str:
    """One workflow error annotation for a differing case: its family in the title, the case and the error's last line
    in the message (newlines escaped as the runner reads them)."""
    last = [line for line in error.strip().splitlines() if line.strip()][-1:] or [""]
    message = "%s differs: %s" % (case_name(test_id), last[0].strip())
    message = message.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
    return "::error title=rustdiff %s::%s" % (family_of(test_id), message)


def no_skips_refusal(outcomes: dict) -> str | None:
    """`--no-skips`: why the run fails though nothing differed - a selected test skipped, or none was selected."""
    if not outcomes:
        return "--no-skips: no test was selected, so nothing that must run ran"
    skipped = sorted(test_id for test_id, outcome in outcomes.items() if outcome == "skip")
    if skipped:
        return "--no-skips: %d selected test(s) skipped: %s" % (len(skipped), ", ".join(skipped))
    return None


if __name__ == "__main__":
    sys.exit(main())
