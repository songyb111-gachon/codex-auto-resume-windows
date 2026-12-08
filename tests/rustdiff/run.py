"""The harness's one entry point, for CI's rustdiff job (PLAN 7, S0.1's workflow) and for a person:

    python -X utf8 tests/rustdiff/run.py --build      # cargo build the harness crate, then every diff
    python -X utf8 tests/rustdiff/run.py              # every diff, on binaries already built
    python -X utf8 tests/rustdiff/run.py --reference v0.6.26 -v
    python -X utf8 tests/rustdiff/run.py -k Ids              # only the tests whose name has Ids (unittest's -k)
    python -X utf8 tests/rustdiff/run.py --reference-python system   # the reference on this Python, not the bundled one

From the repository root, on any PYTHONPATH (it sets its own). Exit 0 when every diff is identical or an intended
difference (intended.py), 1 when one differs, fails or an intended entry is stale, 2 when the binaries are missing. The reference tag must be in the checkout (CI: fetch the
tags; a missing tag on CI fails, as tests/released.py has it). CARGO_BUILD_JOBS defaults to 4.

CAR_INTENDED_COLLECT (seat fixa's authoring aid in intended.py: an unnamed difference is written to the file it names
and its case passes) makes this refuse to run (exit 2) unless --authoring is given, and on CI always (seat guardfix,
REVIEW-gate2 NOTE 4); an authoring run that collected a difference ends with 1, never as a pass.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
# intended.py's authoring aid: set, a difference no entry names is collected instead of failing its test.
COLLECT = "CAR_INTENDED_COLLECT"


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
    args = parser.parse_args(argv)
    refusal = authoring_refusal(args.authoring)
    if refusal:
        print(refusal, file=sys.stderr)
        return 2
    before = collected()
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
    # `diffs` (S0.4's proof), every `diffs_*.py` beside it (S1.1, S1.2: diffs_leaves_machine, diffs_store, ...) and every
    # `*_diffs.py` (S3.1: platform_diffs, ...): each seat's cases are a module of their own with its own RECORD, and none
    # edits another's.
    modules = [importlib.import_module("rustdiff." + name)
               for name in ["diffs"] + sorted(path.stem for path in HERE.glob("diffs_*.py"))
               + sorted(path.stem for path in HERE.glob("*_diffs.py"))]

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
    print("reference %s on %s; rust %s" % (reference.TAG, python, shown), flush=True)
    suite = unittest.TestSuite(unittest.defaultTestLoader.loadTestsFromModule(module) for module in modules)
    if args.pattern:
        unittest.defaultTestLoader.testNamePatterns = ["*%s*" % each for each in args.pattern]
        suite = unittest.TestSuite(unittest.defaultTestLoader.loadTestsFromModule(module) for module in modules)
    outcomes: dict = {}

    class Kept(unittest.TextTestResult):
        """Each test's outcome, for the intended differences' report (intended.py): pass, fail or skip."""

        def addSuccess(self, test):
            super().addSuccess(test)
            outcomes.setdefault(test.id(), "pass")

        def addFailure(self, test, err):
            super().addFailure(test, err)
            outcomes[test.id()] = "fail"

        def addError(self, test, err):
            super().addError(test, err)
            outcomes[test.id()] = "fail"

        def addSkip(self, test, reason):
            super().addSkip(test, reason)
            outcomes[test.id()] = "skip"

        def addSubTest(self, test, subtest, err):
            super().addSubTest(test, subtest, err)
            if err is not None:
                outcomes[test.id()] = "fail"

        def addUnexpectedSuccess(self, test):
            super().addUnexpectedSuccess(test)
            outcomes[test.id()] = "fail"

    result = unittest.TextTestRunner(verbosity=2 if args.verbose else 1, resultclass=Kept).run(suite)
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
    return authored(0 if result.wasSuccessful() and holds else 1, before)


if __name__ == "__main__":
    sys.exit(main())
