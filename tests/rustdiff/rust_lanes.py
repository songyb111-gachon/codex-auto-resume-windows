"""CI's Rust-core lanes (gate check 2, seat gate2ci): v0.6.26's own tests, unedited, with the product's Rust core.

DECISIONS.md "When the port may go to dev and main", gate check 2: the existing tests unedited on Rust - the whole standard
suite, and the advanced test files that remain after D8 (owner 2026-11-29, Q2) by the advanced proxy (P7 Q3 (c)). No lane of
test.yml runs anything with CODEX_AR_CORE=rust (TEST-EDITS.md "Lanes"); rust.yml's `rust-core` and `rust-proxy` jobs run this,
after `cargo build --release --locked` in both workspaces.

    python -X utf8 tests/rustdiff/rust_lanes.py --lane standard --part 2/6 -v --annotate --outcomes F --seconds F
    python -X utf8 tests/rustdiff/rust_lanes.py --lane advanced --part 2/6 ...   # tests/ with the advanced package beside core
    python -X utf8 tests/rustdiff/rust_lanes.py --lane advanced --files advanced/tests/test_advanced_page_standard.py
    python -X utf8 tests/rustdiff/rust_lanes.py --proxy [--part K/N] --report F   # every GREEN file of the advanced proxy

* `--lane standard|advanced --part K/N` - scripts/test_parts.py's own run of one part of tests/, as test.yml's lanes run it
  (the same deal by tests/data/durations.json's lane table, the same workers, outcomes and annotations), with CODEX_AR_CORE=rust
  in every worker's environment, so the shim (tests/rustdiff/shim.py) sends the entry points, the engine, the popup's halves
  and the advanced package to the Rust builds. The advanced lane is test.yml's advanced lane without its second suite: the
  advanced half is the proxy's (`--proxy`), file by file against the reference, which a whole advanced/tests run on Rust would
  not be (most of its files drive Python internals, P7-DESIGN 3.1).
* `--files` - the named files alone, through the same workers (a file the proxy does not cover but whose Rust half must be
  seen: test_advanced_page_standard's real-launcher check).
* `--must-run FILE ...` - those files' tests must RUN where the part has them: a skip there fails the lane. The hook launcher's
  relay tests and the real MCP launcher check skip only without a cargo build (TEST-EDITS "W-d", "Lanes"); here there is one,
  so a skip is a broken lane, not a pass.
* `--proxy` - tests/rustdiff/advproxy/ledger.py's `--run` over its GREEN files (both lanes on the reference's bundled Python,
  test by test, each having to reach car-adv's advserve), with what it prints kept in `--report` for the run's artifact.

Nothing here edits a test or the durations: test_parts' functions are called as they are, and only the lane's table of suites
is the one named above. Not a test module (no `test_` prefix).
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
LANES = ("standard", "advanced")
# What every worker and every child of one is given: the Rust core (the shim), and the Rust side's own guards, which
# tests/sitecustomize.py sets where tests/ is on the path and the lanes' PYTHONPATH=src does not reach.
ENVIRONMENT = {"CODEX_AR_CORE": "rust", "CAR_NO_REAL_ENGINE": "1", "CAR_NO_POWER_ACTION": "1",
               # seat coreharness: car-platform realworld.rs's guards (no power action, no window of ours started);
               # seat guardfix: no Credential Manager of this PC, no network beyond 127.0.0.1 (gh among it)
               "CAR_NO_REAL_POWER": "1", "CAR_NO_REAL_LAUNCH": "1", "CAR_NO_REAL_SECRETS": "1",
               "CAR_NO_REAL_NETWORK": "1"}
# The files whose tests skip, or whose check is left out, only where no cargo build is (rust.yml passes them to
# --must-run), and the build each reads: test_hook_launcher's BuiltTests skip without the hook launcher, and
# test_advanced_page_standard reads the real MCP launcher only when it is there (a test that passes without it).
MUST_RUN = {"tests/test_hook_launcher.py": "advanced/rust/target/release/codex-auto-resume-hook.exe",
            "advanced/tests/test_advanced_page_standard.py": "rust/target/release/codex-auto-resume-mcp.exe"}


def _load(name: str, path: Path):
    found = sys.modules.get(name)
    if found is not None:
        return found
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def parts_module():
    # A copy of its own: the lane table is changed in it (run_lane), never in a test_parts another module loaded.
    return _load("rustdiff_rust_lanes_test_parts", ROOT / "scripts" / "test_parts.py")


def suites(lane: str) -> tuple:
    """The suites this lane runs on Rust, each with test_parts' own environment for it: tests/ alone, as the lane's edition."""
    parts = parts_module()
    return (("tests", parts.STANDARD if lane == "standard" else parts.ADVANCED),)


def files(lane: str) -> list:
    """Every file the lane runs, `<suite>/<name>`: test_parts' discovery of each suite."""
    parts = parts_module()
    return ["%s/%s" % (suite, name) for suite, _ in suites(lane) for name in parts.suite_files(suite)]


def module_of(path: str) -> str:
    return Path(path).stem


def unrun(document: dict, must: list) -> list:
    """The must-run files of this run whose tests did not all run: none recorded, or one skipped. A file the run does not
    hold (another part's) is not asked."""
    ran = set(document.get("files") or [])
    outcomes = document.get("outcomes") or {}
    found = []
    for path in must:
        if path not in ran:
            continue
        mine = {key: word for key, word in outcomes.items() if key.split(".", 1)[0] == module_of(path)}
        skipped = sorted(key for key, word in mine.items() if word == "skip")
        if not mine:
            found.append("%s: no test of it ran" % path)
        elif skipped:
            found.append("%s: %d of its %d tests skipped (%s)" % (path, len(skipped), len(mine), ", ".join(skipped[:4])))
    return found


def missing(must: list) -> list:
    """The builds the must-run files read that are not here: a run without them would pass by skipping."""
    return ["%s needs %s, which is not built (cargo build --release --locked in its workspace)" % (path, MUST_RUN[path])
            for path in must if path in MUST_RUN and not (ROOT / MUST_RUN[path]).is_file()]


def run_lane(lane: str, part, extra: list, outcomes: str | None, must: list) -> int:
    """test_parts' main for one part of the lane's suites, with ENVIRONMENT; then the must-run check."""
    parts = parts_module()
    parts.LANES = dict(parts.LANES, **{lane: suites(lane)})
    os.environ.update(ENVIRONMENT)
    with tempfile.TemporaryDirectory(prefix="car-rust-lane-") as scratch:
        record = outcomes or os.path.join(scratch, "outcomes.json")
        argv = ["--lane", lane, "--outcomes", record] + (["--part", "%d/%d" % part] if part else []) + extra
        code = parts.main(argv)
        try:
            document = json.loads(Path(record).read_text(encoding="utf-8"))
        except (OSError, ValueError):
            document = {}
    if not part:
        document.setdefault("files", files(lane))
    for line in unrun(document, must):
        parts.say("::error title=rust lane %s::%s" % (lane, line))
        code = code or 1
    return code


def run_files(lane: str, names: list, outcomes: str | None, verbose: bool, must: list) -> int:
    """The named files alone, each suite in one of test_parts' workers, with the lane's environment for that suite."""
    parts = parts_module()
    os.environ.update(ENVIRONMENT)
    environment = {"tests": parts.STANDARD if lane == "standard" else parts.ADVANCED, "advanced/tests": parts.ADVANCED}
    merged = {"outcomes": {}, "seconds": {}, "counts": {}, "ok": True, "files": list(names)}
    for suite in ("tests", "advanced/tests"):
        mine = [name.split("/")[-1] for name in names if name.rsplit("/", 1)[0] == suite]
        if not mine:
            continue
        known = set(parts.suite_files(suite))
        for name in mine:
            if name not in known:
                raise SystemExit("%s/%s is not a test file of %s" % (suite, name, suite))
        code, _, record = parts.run_worker(suite, mine, environment[suite], verbose)
        merged["ok"] = merged["ok"] and code == 0 and record.get("ok") is True
        merged["outcomes"].update(record.get("outcomes", {}))
        merged["seconds"].update(record.get("seconds", {}))
        for name, value in record.get("counts", {}).items():
            merged["counts"][name] = merged["counts"].get(name, 0) + value
    if outcomes:
        parts.write_outcomes(outcomes, lane, 1, merged)
    code = 0 if merged["ok"] and merged["counts"].get("run") else 1
    for line in unrun(merged, must):
        parts.say("::error title=rust lane %s::%s" % (lane, line))
        code = 1
    parts.say("files %s: %s" % (", ".join(names), "OK" if code == 0 else "FAILED"))
    return code


class _Tee:
    def __init__(self, stream, copy):
        self.stream, self.copy = stream, copy

    def write(self, text):
        self.stream.write(text)
        self.copy.write(text)
        return len(text)

    def flush(self):
        self.stream.flush()
        self.copy.flush()


def proxy_files(part) -> list:
    """The advanced proxy's GREEN files, or part K of N of them dealt by the advanced lane's durations."""
    ledger = _load("rustdiff_advproxy_ledger", HERE / "advproxy" / "ledger.py")
    names = sorted(ledger.GREEN)
    if not names:
        raise SystemExit("the advanced proxy has no GREEN file")
    if not part:
        return names
    parts = parts_module()
    dealt = parts.deal(["advanced/tests/" + name for name in names], part[1], parts.load_durations("advanced"))
    return [path.split("/")[-1] for path in dealt[part[0] - 1]]


def run_proxy(part, report: str | None, reference_python: str) -> int:
    os.environ.update({name: value for name, value in ENVIRONMENT.items() if name != "CODEX_AR_CORE"})
    ledger = _load("rustdiff_advproxy_ledger", HERE / "advproxy" / "ledger.py")
    ledger.refpython.select(reference_python)
    names = proxy_files(part)
    if not report:
        return ledger.run(names, False)
    Path(report).parent.mkdir(parents=True, exist_ok=True)
    with open(report, "w", encoding="utf-8") as copy:
        stdout = sys.stdout
        sys.stdout = _Tee(stdout, copy)
        try:
            print("rust proxy%s: %d GREEN files" % (" part %d/%d" % part if part else "", len(names)))
            return ledger.run(names, False)
        finally:
            sys.stdout = stdout


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    which = parser.add_mutually_exclusive_group(required=True)
    which.add_argument("--lane", choices=LANES)
    which.add_argument("--proxy", action="store_true", help="the advanced proxy's GREEN files on both lanes")
    parser.add_argument("--part", metavar="K/N", help="part K of N")
    parser.add_argument("--files", nargs="+", metavar="SUITE/FILE", help="with --lane: these files alone")
    parser.add_argument("--must-run", nargs="*", default=[], metavar="SUITE/FILE",
                        help="files whose tests must run, not skip, where this run holds them")
    parser.add_argument("--outcomes", metavar="FILE", help="every test id's outcome, as test_parts writes it")
    parser.add_argument("--seconds", metavar="FILE", help="this run's seconds per file, as test_parts writes them")
    parser.add_argument("--report", metavar="FILE", help="with --proxy: what the run printed, kept")
    parser.add_argument("--reference-python", default="bundled", metavar="bundled|system|PATH")
    parser.add_argument("--annotate", action="store_true")
    parser.add_argument("-v", "--verbose", action="store_true")
    args = parser.parse_args(argv)
    part = parts_module().parse_part(args.part) if args.part else None
    for path in args.must_run:
        if not (ROOT / path).is_file():
            parser.error("--must-run %s: no such file" % path)
    for line in missing(args.must_run):
        print("::error title=rust lane::" + line)
        return 1
    if args.proxy:
        if args.files or args.must_run or args.outcomes or args.seconds:
            parser.error("--proxy takes --part, --report and --reference-python only")
        return run_proxy(part, args.report, args.reference_python)
    if args.files:
        if part or args.seconds:
            parser.error("--files runs the files named, not a part")
        return run_files(args.lane, args.files, args.outcomes, args.verbose, args.must_run)
    extra = (["-v"] if args.verbose else []) + (["--annotate"] if args.annotate else []) + (
        ["--seconds", args.seconds] if args.seconds else [])
    return run_lane(args.lane, part, extra, args.outcomes, args.must_run)


if __name__ == "__main__":
    sys.exit(main())
